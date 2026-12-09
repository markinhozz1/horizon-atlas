//! Horizon WASM mod for Horizon Atlas (`journeymap_webmap`).
//!
//! Combines:
//! 1. Live server-side world, player, entity, biome, surface/cave column, waypoint, and polygon
//!    collection written atomically to `host.data_files()` for the native WebMap HTTP bridge.
//! 2. Native in-game client UI inside Horizon: keybinds (`[J]` Fullscreen Map, `[M]` Minimap HUD,
//!    `[B]` Quick Waypoint), mouse pan/zoom/waypoint management, and live `mod_image` RGBA rendering.

mod client_ui;

use client_ui::{
    ClientMapUi, FULLSCREEN_TEX_H, FULLSCREEN_TEX_W, MOD_ID, MapViewData, TexKind,
    WAYPOINT_COLORS, compute_fullscreen_layout, draw_fullscreen_screen, draw_minimap_hud,
    hit_test_waypoint, modal_swatch_rect, point_in, render_active_texture, viewport_to_world,
};
use journeymap_webmap_core::{
    AllowedMapTypes, BlockPosDto, CaveColumn, EntityDto, MapTypeName, PendingAction, PolygonDto,
    RegionSnapshot, SnapshotEnvelope, SurfaceColumn, TileStore, WaypointDto, WorldData,
    block_to_region, dimension_slug, mob_icons::MOB_ICON_SPECS,
    mob_icons::resolve_mob_icon_index,
};
use mod_api::{
    self, ClientHost, ClientTickPostEvent, Command, CommandArgumentValue, ConfigPath, Corner, Flow,
    GuiRenderPostEvent, Heightmap, Hooks, KeyConflictContext, KeyRegistration, LightLayer,
    MobCategory, PlayerDiedEvent, PlayerLoggedInEvent, RegisterCommandsEvent, Registrar,
    RegistrationContext, RunModCommandEvent, ScreenCharTypedPreEvent, ScreenKeyPressedPreEvent,
    ScreenMouseButtonPressedPreEvent, ScreenMouseButtonReleasedPreEvent,
    ScreenMouseDraggedPreEvent, ScreenMouseScrolledPreEvent, ScreenRenderPostEvent, ServerHost,
    ServerStartedEvent, ServerStoppingEvent, ServerTickEvent, ServerTickPhase, Text,
};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::sync::Mutex;

#[derive(Default)]
struct Mod;

#[derive(Debug, Clone, Hash, PartialEq, Eq)]
struct RegionKey {
    dimension: String,
    rx: i32,
    rz: i32,
}

#[derive(Default)]
struct RegionCache {
    surface: BTreeMap<(i32, i32), SurfaceColumn>,
    caves: BTreeMap<(i32, i32), CaveColumn>,
    slice_y: Option<i32>,
    dirty: bool,
    updated_ms: u64,
}

struct ModRuntime {
    ticks: u64,
    world_loaded: bool,
    is_mapping: bool,
    dedicated: bool,
    current_map_type: MapTypeName,
    allowed_map_types: AllowedMapTypes,
    show_grid: bool,
    automap_running: bool,
    spiral_cursor: usize,
    waypoints: BTreeMap<String, WaypointDto>,
    polygons: Vec<PolygonDto>,
    regions: HashMap<RegionKey, RegionCache>,
    tile_store: TileStore,
    ambient: BTreeMap<String, EntityDto>,
    animals: BTreeMap<String, EntityDto>,
    mobs: BTreeMap<String, EntityDto>,
    players: BTreeMap<String, EntityDto>,
    villagers: BTreeMap<String, EntityDto>,
    logs: VecDeque<String>,
    logs_dirty: bool,
    last_snapshot: Option<SnapshotEnvelope>,
}

impl Default for ModRuntime {
    fn default() -> Self {
        Self {
            ticks: 0,
            world_loaded: false,
            is_mapping: false,
            dedicated: false,
            current_map_type: MapTypeName::Day,
            allowed_map_types: AllowedMapTypes::default(),
            show_grid: false,
            automap_running: false,
            spiral_cursor: 0,
            waypoints: BTreeMap::new(),
            polygons: Vec::new(),
            regions: HashMap::new(),
            tile_store: TileStore::new(),
            ambient: BTreeMap::new(),
            animals: BTreeMap::new(),
            mobs: BTreeMap::new(),
            players: BTreeMap::new(),
            villagers: BTreeMap::new(),
            logs: VecDeque::new(),
            logs_dirty: false,
            last_snapshot: None,
        }
    }
}

impl ModRuntime {
    fn virtual_ms(&self) -> u64 {
        self.ticks.saturating_mul(50)
    }

    fn push_log(&mut self, msg: impl Into<String>) {
        if self.logs.len() >= 250 {
            self.logs.pop_front();
        }
        self.logs.push_back(format!("[tick:{}] {}", self.ticks, msg.into()));
        self.logs_dirty = true;
    }

    fn view_data(&self) -> MapViewData {
        MapViewData {
            waypoints: self.waypoints.clone(),
            polygons: self.polygons.clone(),
            ambient: self.ambient.clone(),
            animals: self.animals.clone(),
            mobs: self.mobs.clone(),
            players: self.players.clone(),
            villagers: self.villagers.clone(),
        }
    }
}

static STATE: Mutex<Option<ModRuntime>> = Mutex::new(None);
static CLIENT_UI: Mutex<Option<ClientMapUi>> = Mutex::new(None);

fn with_state<R>(f: impl FnOnce(&mut ModRuntime) -> R) -> R {
    let mut guard = STATE.lock().unwrap_or_else(|poison| poison.into_inner());
    let rt = guard.get_or_insert_with(ModRuntime::default);
    f(rt)
}

fn with_ui<R>(f: impl FnOnce(&mut ClientMapUi) -> R) -> R {
    let mut guard = CLIENT_UI
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    let ui = guard.get_or_insert_with(ClientMapUi::default);
    f(ui)
}

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, registrar: &mut dyn Registrar, _: &RegistrationContext) {
        registrar.register_key_mapping(
            KeyRegistration::new("fullscreen_map", "key.keyboard.j")
                .label("key.horizon_atlas.fullscreen_map")
                .category("key.categories.horizon_atlas")
                .context(KeyConflictContext::InGame),
        );
        registrar.register_key_mapping(
            KeyRegistration::new("minimap_toggle", "key.keyboard.m")
                .label("key.horizon_atlas.minimap_toggle")
                .category("key.categories.horizon_atlas")
                .context(KeyConflictContext::InGame),
        );
        registrar.register_key_mapping(
            KeyRegistration::new("new_waypoint", "key.keyboard.b")
                .label("key.horizon_atlas.new_waypoint")
                .category("key.categories.horizon_atlas")
                .context(KeyConflictContext::InGame),
        );
    }

    fn server_started(&self, host: &mut dyn ServerHost, event: &mut ServerStartedEvent) {
        let loaded_wps = read_json_file::<BTreeMap<String, WaypointDto>>(host, "waypoints.json")
            .unwrap_or_default();
        let loaded_polys =
            read_json_file::<Vec<PolygonDto>>(host, "polygons.json").unwrap_or_default();

        with_state(|rt| {
            rt.world_loaded = true;
            rt.is_mapping = true;
            rt.dedicated = event.dedicated;
            rt.waypoints = loaded_wps;
            rt.polygons = loaded_polys;
            rt.push_log("Horizon Atlas WASM mod initialized.");
            let env = build_initial_envelope(rt);
            rt.last_snapshot = Some(env);
        });

        flush_state_and_logs(host);
    }

    fn server_stopping(&self, host: &mut dyn ServerHost, _event: &mut ServerStoppingEvent) {
        let (wps, polys, snap) = with_state(|rt| {
            rt.world_loaded = false;
            rt.is_mapping = false;
            rt.push_log("Horizon Atlas shutting down and saving state.");
            let mut env = rt
                .last_snapshot
                .clone()
                .unwrap_or_else(|| build_initial_envelope(rt));
            env.updated_ms = rt.virtual_ms();
            env.world_loaded = false;
            env.is_mapping = false;
            env.waypoints = rt.waypoints.clone();
            env.polygons = rt.polygons.clone();
            (rt.waypoints.clone(), rt.polygons.clone(), env)
        });

        write_json_file(host, "waypoints.json", &wps);
        write_json_file(host, "polygons.json", &polys);
        write_json_file(host, "state.json", &snap);
        flush_dirty_regions(host, 64);
        flush_logs(host);
    }

    fn player_logged_in(&self, host: &mut dyn ServerHost, event: &mut PlayerLoggedInEvent<'_>) {
        with_state(|rt| {
            rt.push_log(format!("Player {} joined WebMap session.", event.name));
        });
        if let Some(player) = host.player(event.player) {
            let _ = player.tell(
                host,
                Text::literal(
                    "Horizon Atlas ativo: [J] Mapa no jogo | [M] Minimapa | [B] Waypoint | Bridge HTTP :8080.",
                ),
            );
        }
    }

    fn player_died(&self, host: &mut dyn ServerHost, event: &mut PlayerDiedEvent<'_>) {
        let Some(player) = host.player(event.player) else {
            return;
        };
        let Some(loc) = player.last_death_location(host) else {
            return;
        };
        let dim = loc.dimension().to_string();
        let p = loc.pos();
        let pos = [p.x, p.y, p.z];

        let (wp, wps) = with_state(|rt| {
            let guid = format!("death-{}-{}-{}-{}", rt.ticks, p.x, p.y, p.z);
            let name = format!("Morte ({}, {}, {})", p.x, p.y, p.z);
            let wp = WaypointDto::new(guid.clone(), name, "Death", 0xFF3333, pos, dim);
            rt.waypoints.insert(guid, wp.clone());
            rt.push_log(format!(
                "Recorded death waypoint '{}' at ({}, {}, {})",
                wp.name, p.x, p.y, p.z
            ));
            (wp, rt.waypoints.clone())
        });

        write_json_file(host, "waypoints.json", &wps);
        let _ = player.tell(
            host,
            Text::literal(format!(
                "Horizon Atlas: ponto de morte salvo em {}, {}, {}",
                wp.pos.x, wp.pos.y, wp.pos.z
            )),
        );
    }

    fn register_commands(
        &self,
        _host: &mut dyn ServerHost,
        event: &mut RegisterCommandsEvent<'_>,
    ) {
        event.commands.push(Command::new("jmwebmap status"));
        event.commands.push(Command::new("jmwebmap grid"));
        event.commands.push(Command::new("jmwebmap maptype <kind:word>"));
        event.commands.push(Command::new("jmwebmap automap <scope:word>"));
        event.commands.push(Command::new("jmwebmap wp list"));
        event
            .commands
            .push(Command::new("jmwebmap wp add <name:word>"));
        event
            .commands
            .push(Command::new("jmwebmap wp addcolor <name:word> <color:integer> <x:integer> <y:integer> <z:integer>"));
        event
            .commands
            .push(Command::new("jmwebmap wp remove <name:word>"));
        event
            .commands
            .push(Command::new("jmwebmap wp tp <name:word>"));
        event
            .commands
            .push(Command::new("jmwebmap poly add <name:word> <radius:integer>"));
        event.commands.push(Command::new("jmwebmap poly clear"));
    }

    fn run_mod_command(
        &self,
        host: &mut dyn ServerHost,
        event: &mut RunModCommandEvent<'_>,
    ) -> Flow {
        let path = event.command.literals.as_slice();
        if path.first().map(String::as_str) != Some("jmwebmap") {
            return Flow::Continue;
        }
        let sub = path.get(1).map(String::as_str).unwrap_or("");
        let dim = event
            .command
            .dimension
            .id(host)
            .unwrap_or_else(|| "minecraft:overworld".to_string());
        let p = event.command.position;
        let block_pos = [p[0].floor() as i32, p[1].floor() as i32, p[2].floor() as i32];

        match sub {
            "status" => {
                let msg = with_state(|rt| {
                    format!(
                        "Horizon Atlas v1.0.13 | mode={} | grid={} | automap={} | waypoints={} | polygons={} | regions={}",
                        rt.current_map_type,
                        rt.show_grid,
                        rt.automap_running,
                        rt.waypoints.len(),
                        rt.polygons.len(),
                        rt.regions.len()
                    )
                });
                let _ = host.commands().feedback(Text::literal(msg));
                Flow::Cancel
            }
            "grid" => {
                let grid = with_state(|rt| {
                    rt.show_grid = !rt.show_grid;
                    rt.push_log(format!("Toggled grid to {}", rt.show_grid));
                    rt.show_grid
                });
                with_ui(|ui| {
                    ui.show_grid = grid;
                    ui.tex_dirty = true;
                });
                let _ = host
                    .commands()
                    .feedback(Text::literal(format!("Horizon Atlas: grade = {grid}")));
                Flow::Cancel
            }
            "maptype" => {
                let Some(CommandArgumentValue::String(kind)) = event.command.argument("kind") else {
                    return Flow::Continue;
                };
                match kind.parse::<MapTypeName>() {
                    Ok(mt) => {
                        with_state(|rt| {
                            rt.current_map_type = mt;
                            rt.push_log(format!("Changed active map type to {mt}"));
                        });
                        with_ui(|ui| {
                            ui.map_type = mt;
                            ui.tex_dirty = true;
                        });
                        let _ = host.commands().feedback(Text::literal(format!(
                            "Horizon Atlas: modo alterado para {mt}"
                        )));
                    }
                    Err(_) => {
                        let _ = host.commands().feedback(Text::literal(
                            "Modo invalido. Use: day, night, topo ou underground.",
                        ));
                    }
                }
                Flow::Cancel
            }
            "automap" => {
                let Some(CommandArgumentValue::String(scope)) = event.command.argument("scope")
                else {
                    return Flow::Continue;
                };
                let running = with_state(|rt| {
                    let next = scope != "stop";
                    rt.automap_running = next;
                    rt.push_log(format!("AutoMap set to {next} (scope={scope})"));
                    next
                });
                let _ = host.commands().feedback(Text::literal(if running {
                    "Horizon Atlas: automap iniciado."
                } else {
                    "Horizon Atlas: automap parado."
                }));
                Flow::Cancel
            }
            "wp" => handle_wp_command(host, path, &event.command, &dim, block_pos),
            "poly" => handle_poly_command(host, path, &event.command, block_pos),
            _ => Flow::Continue,
        }
    }

    fn server_tick(&self, host: &mut dyn ServerHost, event: &mut ServerTickEvent<'_>) {
        if !matches!(event.phase, ServerTickPhase::ServerTickEnd { .. }) {
            return;
        }
        let ticks = with_state(|rt| {
            rt.ticks = rt.ticks.saturating_add(1);
            rt.ticks
        });

        if !host.server_has_time() {
            return;
        }
        if ticks % 4 == 0 {
            capture_live_entities(host);
        }
        if ticks % 20 != 0 {
            return;
        }

        consume_pending_commands(host);
        capture_live_world_and_tiles(host);
        flush_state_and_logs(host);
        flush_dirty_regions(host, 6);
    }

    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        let mut cam_pos: Option<[f64; 3]> = None;
        let mut cam_yaw: Option<f32> = None;
        let mut cam_dim: Option<String> = None;

        if let Some(cam) = host.camera() {
            cam_pos = Some(cam.position);
            cam_yaw = Some(cam.yaw);
            cam_dim = Some(cam.dimension);
        } else if let Some(ent) = host.camera_entity() {
            cam_pos = ent.position(host);
            cam_yaw = ent.rotation(host).map(|r| r[0]);
        }

        let live_biome = match (cam_pos, cam_dim.as_deref()) {
            (Some(pos), Some(dim)) => {
                let bpos = [
                    pos[0].floor() as i32,
                    pos[1].floor() as i32,
                    pos[2].floor() as i32,
                ];
                host.level(dim).and_then(|lvl| lvl.client_biome(host, bpos))
            }
            _ => None,
        };

        // 1. Sample client-side surface heights incrementally when playing (covers multiplayer too).
        if host.playing()
            && let (Some(pos), Some(dim)) = (cam_pos, cam_dim.as_ref())
        {
            sample_client_terrain(host, dim, pos);
            let server_ticks = with_state(|rt| rt.ticks);
            let client_ticks = with_ui(|ui| ui.client_ticks);
            if server_ticks == 0 && client_ticks % 4 == 0 {
                let self_id = host.camera_entity().map(|e| e.id());
                sample_client_entities(host, dim, pos, self_id);
            }
        }

        // 2. Process keybindings, pending UI opens/closes, and chat commands.
        let toggle_fullscreen = host.consume_click(MOD_ID, "fullscreen_map");
        let toggle_minimap = host.consume_click(MOD_ID, "minimap_toggle");
        let quick_waypoint = host.consume_click(MOD_ID, "new_waypoint");

        let mut want_open = false;
        let mut want_close = false;
        let mut chat_queue = Vec::new();
        let mut minimap_notice: Option<bool> = None;

        with_ui(|ui| {
            ui.client_ticks = ui.client_ticks.saturating_add(1);
            if let Some(pos) = cam_pos {
                ui.live_player_pos = pos;
                if ui.follow_player {
                    ui.center_x = pos[0];
                    ui.center_z = pos[2];
                }
            }
            if let Some(yaw) = cam_yaw {
                ui.live_player_yaw = yaw;
            }
            if let Some(dim) = cam_dim {
                ui.live_dimension = dim;
            }
            if let Some(b) = live_biome {
                ui.live_biome = b;
            }

            if toggle_fullscreen {
                if host.mod_screen() == Some(MOD_ID) {
                    want_close = true;
                } else {
                    if ui.follow_player {
                        ui.center_x = ui.live_player_pos[0];
                        ui.center_z = ui.live_player_pos[2];
                    }
                    ui.tex_dirty = true;
                    want_open = true;
                }
            }
            if toggle_minimap {
                ui.minimap_enabled = !ui.minimap_enabled;
                ui.tex_dirty = true;
                minimap_notice = Some(ui.minimap_enabled);
            }
            if quick_waypoint {
                let bx = ui.live_player_pos[0].floor() as i32;
                let by = ui.live_player_pos[1].floor() as i32;
                let bz = ui.live_player_pos[2].floor() as i32;
                ui.open_waypoint_modal_at([bx, by, bz], format!("WP_{bx}_{bz}"));
                ui.tex_dirty = true;
                want_open = true;
            }

            if ui.pending_open_screen {
                ui.pending_open_screen = false;
                want_open = true;
            }
            if ui.pending_close_screen {
                ui.pending_close_screen = false;
                want_close = true;
            }
            chat_queue = std::mem::take(&mut ui.pending_chat_cmds);
        });

        if let Some(enabled) = minimap_notice {
            let _ = host.chat_line(Text::literal(if enabled {
                "Horizon Atlas: minimapa ativado [M]."
            } else {
                "Horizon Atlas: minimapa oculto [M]."
            }));
        }
        if want_close && host.mod_screen() == Some(MOD_ID) {
            host.mod_screen_close(MOD_ID);
        } else if want_open && host.mod_screen().is_none() {
            let _ = host.mod_screen_open(MOD_ID);
        }
        for cmd in chat_queue {
            let _ = host.send_chat(&cmd);
        }

        // 3. Upload active RGBA viewport into `horizon/modimage` only when needed.
        let fullscreen_open = host.mod_screen() == Some(MOD_ID);
        let should_upload = with_ui(|ui| {
            let target_kind = if fullscreen_open {
                TexKind::Fullscreen
            } else if ui.minimap_enabled && host.playing() && host.observed_screen_id().is_none() {
                TexKind::Minimap
            } else {
                TexKind::None
            };
            if target_kind == TexKind::None {
                return None;
            }
            let interval = if target_kind == TexKind::Fullscreen {
                6
            } else {
                5
            };
            let periodic = ui.client_ticks.saturating_sub(ui.last_upload_tick) >= interval;
            if ui.tex_dirty || ui.tex_kind != target_kind || periodic {
                Some(target_kind == TexKind::Fullscreen)
            } else {
                None
            }
        });

        if let Some(is_full) = should_upload {
            let (kind, w, h, rgba) = with_state(|rt| {
                with_ui(|ui| render_active_texture(ui, &rt.tile_store, is_full))
            });
            if host.mod_image(w, h, &rgba) {
                with_ui(|ui| {
                    ui.tex_kind = kind;
                    ui.tex_size = [w, h];
                    ui.tex_dirty = false;
                    ui.last_upload_tick = ui.client_ticks;
                });
            }
        }
    }

    fn screen_render_post(&self, host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
        if host.mod_screen() != Some(MOD_ID) {
            return;
        }
        let gui_size = event.draw.size();
        let layout = compute_fullscreen_layout(gui_size);
        let data = with_state(|rt| rt.view_data());
        with_ui(|ui| {
            ui.last_gui_size = gui_size;
            draw_fullscreen_screen(event.draw, ui, &data, event.screen.mouse, &layout);
        });
    }

    fn gui_render_post(&self, host: &dyn ClientHost, event: &mut GuiRenderPostEvent<'_>) {
        if event.gui_hidden
            || host.mod_screen().is_some()
            || host.observed_screen_id().is_some()
            || !host.native_corner_shown(Corner::TopRight)
            || host.camera().is_none()
        {
            return;
        }
        let minimap_on = with_ui(|ui| ui.minimap_enabled);
        if !minimap_on {
            return;
        }
        let data = with_state(|rt| rt.view_data());
        with_ui(|ui| {
            draw_minimap_hud(event.batch, ui, &data);
        });
    }

    fn screen_mouse_button_pressed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseButtonPressedPreEvent<'_>,
    ) -> Flow {
        if host.mod_screen() != Some(MOD_ID) {
            return Flow::Continue;
        }
        let mouse = event.screen.mouse;
        let waypoints = with_state(|rt| rt.waypoints.clone());
        let mut selected_to_remove: Option<String> = None;

        let flow = with_ui(|ui| {
            let layout = compute_fullscreen_layout(ui.last_gui_size);

            if let Some(modal) = ui.waypoint_modal.clone() {
                if point_in(layout.modal_cancel_btn, mouse) || !point_in(layout.modal_rect, mouse) {
                    ui.waypoint_modal = None;
                    return Flow::Cancel;
                }
                if point_in(layout.modal_save_btn, mouse) {
                    let color = WAYPOINT_COLORS[modal.color_index.min(WAYPOINT_COLORS.len() - 1)];
                    let clean_name = sanitize_wp_word(&modal.name);
                    if !clean_name.is_empty() {
                        ui.pending_chat_cmds.push(format!(
                            "/jmwebmap wp addcolor {clean_name} {color} {} {} {}",
                            modal.pos[0], modal.pos[1], modal.pos[2]
                        ));
                    }
                    ui.waypoint_modal = None;
                    return Flow::Cancel;
                }
                for idx in 0..WAYPOINT_COLORS.len() {
                    if point_in(modal_swatch_rect(layout.modal_rect, idx), mouse)
                        && let Some(m) = &mut ui.waypoint_modal
                    {
                        m.color_index = idx;
                        return Flow::Cancel;
                    }
                }
                return Flow::Cancel;
            }

            if point_in(layout.close_btn, mouse) {
                ui.pending_close_screen = true;
                return Flow::Cancel;
            }
            for &(rect, mode, _) in &layout.mode_btns {
                if point_in(rect, mouse) {
                    ui.map_type = mode;
                    ui.tex_dirty = true;
                    ui.pending_chat_cmds
                        .push(format!("/jmwebmap maptype {mode}"));
                    return Flow::Cancel;
                }
            }
            if point_in(layout.follow_btn, mouse) {
                ui.follow_player = !ui.follow_player;
                if ui.follow_player {
                    ui.recenter_on_player();
                }
                return Flow::Cancel;
            }
            if point_in(layout.grid_btn, mouse) {
                ui.show_grid = !ui.show_grid;
                ui.tex_dirty = true;
                ui.pending_chat_cmds.push("/jmwebmap grid".to_string());
                return Flow::Cancel;
            }
            if point_in(layout.new_wp_btn, mouse) {
                let pos = [
                    ui.center_x.floor() as i32,
                    ui.live_player_pos[1].floor() as i32,
                    ui.center_z.floor() as i32,
                ];
                ui.open_waypoint_modal_at(pos, format!("WP_{}_{}", pos[0], pos[2]));
                return Flow::Cancel;
            }
            if point_in(layout.zoom_out_btn, mouse) {
                ui.zoom_out();
                return Flow::Cancel;
            }
            if point_in(layout.zoom_in_btn, mouse) {
                ui.zoom_in();
                return Flow::Cancel;
            }
            if point_in(layout.center_btn, mouse) {
                ui.recenter_on_player();
                return Flow::Cancel;
            }

            if let Some(guid) = ui.selected_waypoint.clone()
                && let Some(wp) = waypoints.get(&guid)
                && point_in(layout.wp_bar_rect, mouse)
            {
                if point_in(layout.wp_tp_btn, mouse) {
                    let arg = sanitize_wp_word(&wp.name);
                    ui.pending_chat_cmds.push(format!("/jmwebmap wp tp {arg}"));
                    ui.pending_close_screen = true;
                    return Flow::Cancel;
                }
                if point_in(layout.wp_del_btn, mouse) {
                    selected_to_remove = Some(guid);
                    let arg = sanitize_wp_word(&wp.name);
                    ui.pending_chat_cmds
                        .push(format!("/jmwebmap wp remove {arg}"));
                    ui.selected_waypoint = None;
                    return Flow::Cancel;
                }
                if point_in(layout.wp_close_btn, mouse) {
                    ui.selected_waypoint = None;
                    return Flow::Cancel;
                }
                return Flow::Cancel;
            }

            if point_in(layout.map_rect, mouse) {
                if event.button == 1 {
                    let wpos = viewport_to_world(
                        mouse[0],
                        mouse[1],
                        ui.center_x,
                        ui.center_z,
                        ui.blocks_per_pixel(),
                        FULLSCREEN_TEX_W,
                        FULLSCREEN_TEX_H,
                        layout.map_rect,
                    );
                    let wx = wpos[0].floor() as i32;
                    let wy = ui.live_player_pos[1].floor() as i32;
                    let wz = wpos[1].floor() as i32;
                    ui.open_waypoint_modal_at([wx, wy, wz], format!("WP_{wx}_{wz}"));
                    return Flow::Cancel;
                }
                if let Some(guid) = hit_test_waypoint(ui, &layout, &waypoints, mouse) {
                    ui.selected_waypoint = Some(guid);
                    return Flow::Cancel;
                }
                ui.selected_waypoint = None;
                if event.button == 0 {
                    ui.dragging = true;
                    return Flow::Cancel;
                }
            }

            Flow::Cancel
        });

        if let Some(guid) = selected_to_remove {
            with_state(|rt| {
                rt.waypoints.remove(&guid);
            });
        }
        flow
    }

    fn screen_mouse_button_released_pre(
        &self,
        host: &dyn ClientHost,
        _event: &mut ScreenMouseButtonReleasedPreEvent<'_>,
    ) -> Flow {
        if host.mod_screen() != Some(MOD_ID) {
            return Flow::Continue;
        }
        with_ui(|ui| {
            ui.dragging = false;
        });
        Flow::Cancel
    }

    fn screen_mouse_dragged_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseDraggedPreEvent<'_>,
    ) -> Flow {
        if host.mod_screen() != Some(MOD_ID) {
            return Flow::Continue;
        }
        with_ui(|ui| {
            if !ui.dragging || event.button != 0 {
                return Flow::Cancel;
            }
            let layout = compute_fullscreen_layout(ui.last_gui_size);
            let mr = layout.map_rect;
            let bpp = ui.blocks_per_pixel();
            let world_span_x = bpp * f64::from(FULLSCREEN_TEX_W);
            let world_span_z = bpp * f64::from(FULLSCREEN_TEX_H);
            ui.follow_player = false;
            ui.center_x -= f64::from(event.delta[0]) / f64::from(mr[2].max(1.0)) * world_span_x;
            ui.center_z -= f64::from(event.delta[1]) / f64::from(mr[3].max(1.0)) * world_span_z;
            ui.tex_dirty = true;
            Flow::Cancel
        })
    }

    fn screen_mouse_scrolled_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseScrolledPreEvent<'_>,
    ) -> Flow {
        if host.mod_screen() != Some(MOD_ID) {
            return Flow::Continue;
        }
        with_ui(|ui| {
            if event.scroll[1] > 0.0 {
                ui.zoom_in();
            } else if event.scroll[1] < 0.0 {
                ui.zoom_out();
            }
            Flow::Cancel
        })
    }

    fn screen_key_pressed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenKeyPressedPreEvent<'_>,
    ) -> Flow {
        if host.mod_screen() != Some(MOD_ID) {
            return Flow::Continue;
        }
        with_ui(|ui| {
            if let Some(modal) = &mut ui.waypoint_modal {
                match event.key {
                    "key.keyboard.escape" => {
                        ui.waypoint_modal = None;
                    }
                    "key.keyboard.backspace" => {
                        modal.name.pop();
                    }
                    "key.keyboard.enter" | "key.keyboard.keypad.enter" => {
                        let color =
                            WAYPOINT_COLORS[modal.color_index.min(WAYPOINT_COLORS.len() - 1)];
                        let clean_name = sanitize_wp_word(&modal.name);
                        let pos = modal.pos;
                        ui.waypoint_modal = None;
                        if !clean_name.is_empty() {
                            ui.pending_chat_cmds.push(format!(
                                "/jmwebmap wp addcolor {clean_name} {color} {} {} {}",
                                pos[0], pos[1], pos[2]
                            ));
                        }
                    }
                    _ => {}
                }
                return Flow::Cancel;
            }

            let pan_step = 16.0 * ui.blocks_per_pixel();
            match event.key {
                "key.keyboard.escape" | "key.keyboard.j" => {
                    ui.pending_close_screen = true;
                }
                "key.keyboard.1" => {
                    ui.map_type = MapTypeName::Day;
                    ui.tex_dirty = true;
                    ui.pending_chat_cmds.push("/jmwebmap maptype day".to_string());
                }
                "key.keyboard.2" => {
                    ui.map_type = MapTypeName::Night;
                    ui.tex_dirty = true;
                    ui.pending_chat_cmds.push("/jmwebmap maptype night".to_string());
                }
                "key.keyboard.3" => {
                    ui.map_type = MapTypeName::Topo;
                    ui.tex_dirty = true;
                    ui.pending_chat_cmds.push("/jmwebmap maptype topo".to_string());
                }
                "key.keyboard.4" => {
                    ui.map_type = MapTypeName::Underground;
                    ui.tex_dirty = true;
                    ui.pending_chat_cmds
                        .push("/jmwebmap maptype underground".to_string());
                }
                "key.keyboard.g" => {
                    ui.show_grid = !ui.show_grid;
                    ui.tex_dirty = true;
                    ui.pending_chat_cmds.push("/jmwebmap grid".to_string());
                }
                "key.keyboard.c" | "key.keyboard.space" => {
                    ui.recenter_on_player();
                }
                "key.keyboard.equal" | "key.keyboard.keypad.add" => {
                    ui.zoom_in();
                }
                "key.keyboard.minus" | "key.keyboard.keypad.subtract" => {
                    ui.zoom_out();
                }
                "key.keyboard.w" | "key.keyboard.up" => {
                    ui.follow_player = false;
                    ui.center_z -= pan_step;
                    ui.tex_dirty = true;
                }
                "key.keyboard.s" | "key.keyboard.down" => {
                    ui.follow_player = false;
                    ui.center_z += pan_step;
                    ui.tex_dirty = true;
                }
                "key.keyboard.a" | "key.keyboard.left" => {
                    ui.follow_player = false;
                    ui.center_x -= pan_step;
                    ui.tex_dirty = true;
                }
                "key.keyboard.d" | "key.keyboard.right" => {
                    ui.follow_player = false;
                    ui.center_x += pan_step;
                    ui.tex_dirty = true;
                }
                "key.keyboard.b" => {
                    let pos = [
                        ui.live_player_pos[0].floor() as i32,
                        ui.live_player_pos[1].floor() as i32,
                        ui.live_player_pos[2].floor() as i32,
                    ];
                    ui.open_waypoint_modal_at(pos, format!("WP_{}_{}", pos[0], pos[2]));
                }
                _ => {}
            }
            Flow::Cancel
        })
    }

    fn screen_char_typed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenCharTypedPreEvent<'_>,
    ) -> Flow {
        if host.mod_screen() != Some(MOD_ID) {
            return Flow::Continue;
        }
        with_ui(|ui| {
            if let Some(modal) = &mut ui.waypoint_modal
                && !event.c.is_control()
                && modal.name.len() < 24
            {
                modal.name.push(event.c);
            }
            Flow::Cancel
        })
    }
}

fn sanitize_wp_word(s: &str) -> String {
    let out: String = s
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    out.trim_matches('_').to_string()
}

fn handle_wp_command(
    host: &mut dyn ServerHost,
    path: &[String],
    invocation: &mod_api::CommandInvocation,
    dim: &str,
    pos: [i32; 3],
) -> Flow {
    let action = path.get(2).map(String::as_str).unwrap_or("");
    let name_arg = invocation.argument("name").and_then(|v| match v {
        CommandArgumentValue::String(s) => Some(s.as_str()),
        _ => None,
    });

    match action {
        "list" => {
            let lines = with_state(|rt| {
                if rt.waypoints.is_empty() {
                    return vec!["Horizon Atlas: nenhum waypoint salvo.".to_string()];
                }
                rt.waypoints
                    .values()
                    .map(|wp| {
                        format!(
                            "[{}] {} -> ({}, {}, {}) em {}",
                            wp.r#type,
                            wp.name,
                            wp.pos.x,
                            wp.pos.y,
                            wp.pos.z,
                            wp.pos.primary_dimension
                        )
                    })
                    .collect()
            });
            for line in lines {
                let _ = host.commands().feedback(Text::literal(line));
            }
            Flow::Cancel
        }
        "add" | "addcolor" => {
            let Some(name) = name_arg else {
                return Flow::Continue;
            };
            let target_pos = match (
                invocation.argument("x"),
                invocation.argument("y"),
                invocation.argument("z"),
            ) {
                (
                    Some(CommandArgumentValue::Integer(x)),
                    Some(CommandArgumentValue::Integer(y)),
                    Some(CommandArgumentValue::Integer(z)),
                ) => [*x, *y, *z],
                _ => pos,
            };
            let custom_color = match invocation.argument("color") {
                Some(CommandArgumentValue::Integer(c)) => Some((*c as u32) & 0x00FF_FFFF),
                _ => None,
            };

            let guid = format!("wp-{}", sanitize_id(name));
            let wps = with_state(|rt| {
                let color = custom_color.unwrap_or_else(|| palette_for_name(name));
                let wp = WaypointDto::new(guid.clone(), name, "Normal", color, target_pos, dim);
                rt.waypoints.insert(guid, wp);
                rt.push_log(format!(
                    "Added waypoint '{}' at ({}, {}, {}) in {}",
                    name, target_pos[0], target_pos[1], target_pos[2], dim
                ));
                rt.waypoints.clone()
            });
            write_json_file(host, "waypoints.json", &wps);
            let _ = host.commands().feedback(Text::literal(format!(
                "Horizon Atlas: waypoint '{}' criado em {}, {}, {}",
                name, target_pos[0], target_pos[1], target_pos[2]
            )));
            Flow::Cancel
        }
        "remove" => {
            let Some(name) = name_arg else {
                return Flow::Continue;
            };
            let (removed, wps) = with_state(|rt| {
                let key = rt
                    .waypoints
                    .iter()
                    .find(|(k, w)| {
                        k.as_str() == name
                            || w.name.eq_ignore_ascii_case(name)
                            || sanitize_wp_word(&w.name).eq_ignore_ascii_case(name)
                    })
                    .map(|(k, _)| k.clone());
                let removed = key.and_then(|k| rt.waypoints.remove(&k));
                if removed.is_some() {
                    rt.push_log(format!("Removed waypoint '{name}'"));
                }
                (removed, rt.waypoints.clone())
            });
            if let Some(wp) = removed {
                write_json_file(host, "waypoints.json", &wps);
                let _ = host.commands().feedback(Text::literal(format!(
                    "Horizon Atlas: waypoint '{}' removido.",
                    wp.name
                )));
            } else {
                let _ = host.commands().feedback(Text::literal(format!(
                    "Horizon Atlas: waypoint '{name}' nao encontrado."
                )));
            }
            Flow::Cancel
        }
        "tp" => {
            let Some(name) = name_arg else {
                return Flow::Continue;
            };
            let wp = with_state(|rt| {
                rt.waypoints
                    .values()
                    .find(|w| {
                        w.name.eq_ignore_ascii_case(name)
                            || w.guid == name
                            || sanitize_wp_word(&w.name).eq_ignore_ascii_case(name)
                    })
                    .cloned()
            });
            let Some(wp) = wp else {
                let _ = host.commands().feedback(Text::literal(format!(
                    "Horizon Atlas: waypoint '{name}' nao encontrado."
                )));
                return Flow::Cancel;
            };
            if let Some(player) = host.players().acting_player() {
                let pname = player
                    .profile(host)
                    .map(|p| p.name)
                    .unwrap_or_else(|| "@s".to_string());
                let cmd = format!(
                    "execute in {} run tp {} {} {} {}",
                    wp.pos.primary_dimension, pname, wp.pos.x, wp.pos.y, wp.pos.z
                );
                let _ = host.commands().run_command(&cmd);
                let _ = host.commands().feedback(Text::literal(format!(
                    "Horizon Atlas: teleportado para '{}' ({}, {}, {})",
                    wp.name, wp.pos.x, wp.pos.y, wp.pos.z
                )));
            }
            Flow::Cancel
        }
        _ => Flow::Continue,
    }
}

fn handle_poly_command(
    host: &mut dyn ServerHost,
    path: &[String],
    invocation: &mod_api::CommandInvocation,
    pos: [i32; 3],
) -> Flow {
    let action = path.get(2).map(String::as_str).unwrap_or("");
    match action {
        "add" => {
            let Some(CommandArgumentValue::String(name)) = invocation.argument("name") else {
                return Flow::Continue;
            };
            let radius = match invocation.argument("radius") {
                Some(CommandArgumentValue::Integer(r)) => (*r).clamp(2, 512),
                _ => 16,
            };
            let [cx, cy, cz] = pos;
            let poly = PolygonDto {
                fill_color: "#22AA44".to_string(),
                fill_opacity: 0.3,
                stroke_color: "#115522".to_string(),
                stroke_opacity: 0.9,
                stroke_width: 2.0,
                image_location: String::new(),
                texture_position_x: 0.0,
                texture_position_y: 0.0,
                texture_scale_x: 1.0,
                texture_scale_y: 1.0,
                font_color: "#FFFFFF".to_string(),
                label: name.clone(),
                holes: Vec::new(),
                points: vec![
                    BlockPosDto {
                        x: cx - radius,
                        y: cy,
                        z: cz - radius,
                    },
                    BlockPosDto {
                        x: cx + radius,
                        y: cy,
                        z: cz - radius,
                    },
                    BlockPosDto {
                        x: cx + radius,
                        y: cy,
                        z: cz + radius,
                    },
                    BlockPosDto {
                        x: cx - radius,
                        y: cy,
                        z: cz + radius,
                    },
                ],
            };
            let polys = with_state(|rt| {
                rt.polygons.push(poly);
                rt.push_log(format!("Added polygon '{name}' radius {radius}"));
                rt.polygons.clone()
            });
            write_json_file(host, "polygons.json", &polys);
            let _ = host.commands().feedback(Text::literal(format!(
                "Horizon Atlas: poligono '{name}' criado (raio {radius})."
            )));
            Flow::Cancel
        }
        "clear" => {
            let polys = with_state(|rt| {
                rt.polygons.clear();
                rt.push_log("Cleared all polygons.");
                rt.polygons.clone()
            });
            write_json_file(host, "polygons.json", &polys);
            let _ = host
                .commands()
                .feedback(Text::literal("Horizon Atlas: poligonos limpos."));
            Flow::Cancel
        }
        _ => Flow::Continue,
    }
}

fn consume_pending_commands(host: &mut dyn ServerHost) {
    let Some(actions) = read_json_file::<Vec<PendingAction>>(host, "commands.json") else {
        return;
    };
    if actions.is_empty() {
        return;
    }
    with_state(|rt| {
        for act in actions {
            if act.kind == "automap" {
                let scope = act.scope.as_deref().unwrap_or("stop");
                rt.automap_running = scope != "stop";
                rt.push_log(format!("Processed HTTP action automap (scope={scope})"));
            } else if act.kind == "savemap" {
                rt.push_log("Received HTTP savemap notification");
            }
        }
    });
    let empty: Vec<PendingAction> = Vec::new();
    write_json_file(host, "commands.json", &empty);
}

fn sample_client_terrain(host: &dyn ClientHost, dim: &str, pos: [f64; 3]) {
    let Some(lvl) = host.level(dim) else {
        return;
    };
    let px = pos[0].floor() as i32;
    let pz = pos[2].floor() as i32;
    let radius = 20_i32;
    let side = (radius * 2 + 1) as usize;
    let total = side * side;
    let budget = 24_usize;

    let start = with_ui(|ui| ui.client_sample_cursor);
    let mut cols = Vec::with_capacity(budget);
    for step in 0..budget {
        let idx = (start + step) % total;
        let dx = (idx % side) as i32 - radius;
        let dz = (idx / side) as i32 - radius;
        cols.push((px + dx, pz + dz));
    }

    let Ok(heights) = host.client_surface_heights(&cols, Heightmap::WorldSurface) else {
        return;
    };
    let Ok(floors) = host.client_surface_heights(&cols, Heightmap::OceanFloor) else {
        return;
    };

    let mut samples = Vec::new();
    for (i, &(wx, wz)) in cols.iter().enumerate() {
        let Some(mut surf_y) = heights.get(i).copied().flatten() else {
            continue;
        };
        let mut block_id = lvl
            .block(host, [wx, surf_y, wz])
            .map(|b| b.id(host))
            .unwrap_or_else(|| "minecraft:air".to_string());
        if is_air_block(&block_id)
            && let Some(below) = lvl.block(host, [wx, surf_y - 1, wz])
        {
            let below_id = below.id(host);
            if !is_air_block(&below_id) {
                surf_y -= 1;
                block_id = below_id;
            }
        }
        if is_air_block(&block_id) {
            continue;
        }
        let floor_y = floors.get(i).copied().flatten().unwrap_or(surf_y);
        let water_depth = if is_water_block(&block_id) && surf_y >= floor_y {
            (surf_y - floor_y + 1).clamp(1, 255) as u8
        } else {
            0
        };
        let biome_id = lvl
            .client_biome(host, [wx, surf_y, wz])
            .unwrap_or_else(|| "minecraft:plains".to_string());
        let sky_light = lvl
            .brightness(host, LightLayer::Sky, [wx, surf_y + 1, wz])
            .unwrap_or(15)
            .clamp(0, 15) as u8;
        let block_light = lvl
            .brightness(host, LightLayer::Block, [wx, surf_y + 1, wz])
            .unwrap_or(0)
            .clamp(0, 15) as u8;

        samples.push(SurfaceColumn {
            x: wx,
            z: wz,
            y: surf_y,
            block_id,
            biome_id,
            tint_rgb: None,
            water_depth,
            sky_light,
            block_light,
        });
    }

    with_ui(|ui| {
        ui.client_sample_cursor = (start + budget) % total;
        if !samples.is_empty() {
            ui.tex_dirty = true;
        }
    });

    if !samples.is_empty() {
        with_state(|rt| {
            let now_ms = rt.virtual_ms();
            for col in samples {
                rt.tile_store.upsert_surface(dim, col.clone(), now_ms);
                let (rx, rz) = block_to_region(col.x, col.z);
                let key = RegionKey {
                    dimension: dim.to_string(),
                    rx,
                    rz,
                };
                let entry = rt.regions.entry(key).or_default();
                entry.surface.insert((col.x, col.z), col);
                entry.dirty = true;
                entry.updated_ms = now_ms;
            }
        });
    }
}

fn sample_client_entities(
    host: &dyn ClientHost,
    dim: &str,
    pos: [f64; 3],
    self_entity_id: Option<u32>,
) {
    let Some(lvl) = host.level(dim) else {
        return;
    };
    let min = [pos[0] - 96.0, pos[1] - 64.0, pos[2] - 96.0];
    let max = [pos[0] + 96.0, pos[1] + 64.0, pos[2] + 96.0];
    let Some(entities) = lvl.entities_in(host, min, max) else {
        return;
    };

    let mut mobs_map = BTreeMap::new();
    let mut animals_map = BTreeMap::new();
    let mut villagers_map = BTreeMap::new();
    let mut ambient_map = BTreeMap::new();

    for ent in entities {
        if self_entity_id == Some(ent.id()) {
            continue;
        }
        let Some(epos) = ent.position(host) else {
            continue;
        };
        let name = ent.name(host).unwrap_or_default();
        if name.is_empty() {
            continue;
        }
        let rot = ent.rotation(host).unwrap_or([0.0, 0.0]);
        let idx = resolve_mob_icon_index(&name, false);
        let slug = MOB_ICON_SPECS
            .get(usize::from(idx))
            .map_or("mob", |s| s.slug);
        let hostile = idx < 32 || idx == 63;
        let key = format!("cli-{}", ent.id());
        let dto = EntityDto {
            entity_id: key.clone(),
            pos_x: epos[0],
            pos_y: epos[1],
            pos_z: epos[2],
            heading: f64::from(rot[0]),
            biome: "minecraft:plains".to_string(),
            dimension: dim.to_string(),
            hostile,
            disabled: false,
            icon_location: format!("minecraft:textures/entity_icon/{slug}/{slug}.png"),
            username: None,
            serialized_custom_name: Some(name),
            serialized_tooltips: None,
        };
        if idx == 57 || idx == 58 {
            villagers_map.insert(key, dto);
        } else if idx == 56 {
            ambient_map.insert(key, dto);
        } else if hostile {
            mobs_map.insert(key, dto);
        } else {
            animals_map.insert(key, dto);
        }
    }

    with_state(|rt| {
        rt.ambient = ambient_map;
        rt.animals = animals_map;
        rt.mobs = mobs_map;
        rt.villagers = villagers_map;
    });
}

fn capture_live_entities(host: &mut dyn ServerHost) -> Option<(mod_api::LevelRef, String, EntityDto, BTreeMap<String, EntityDto>, Vec<[i32; 3]>)> {
    let levels = host.levels().list_levels();
    if levels.is_empty() {
        return None;
    }

    let mut chosen_level = levels[0];
    let mut chosen_players = Vec::new();
    for lvl in &levels {
        let online = lvl.online_players(host).unwrap_or_default();
        if !online.is_empty() {
            chosen_level = *lvl;
            chosen_players = online;
            break;
        }
        if lvl.in_place(host) {
            chosen_level = *lvl;
        }
    }

    let dim = chosen_level
        .dimension()
        .id(host)
        .unwrap_or_else(|| "minecraft:overworld".to_string());

    let mut primary_player = EntityDto::default();
    primary_player.dimension = dim.clone();
    let mut players_map: BTreeMap<String, EntityDto> = BTreeMap::new();
    let mut player_centers: Vec<[i32; 3]> = Vec::new();

    for (idx, p) in chosen_players.iter().enumerate() {
        let ent = p.entity();
        let pos = ent.position(host).unwrap_or([0.0, 64.0, 0.0]);
        let rot = ent.rotation(host).unwrap_or([0.0, 0.0]);
        let bx = pos[0].floor() as i32;
        let by = pos[1].floor() as i32;
        let bz = pos[2].floor() as i32;
        let biome = chosen_level
            .biome_at(host, [bx, by, bz])
            .unwrap_or_else(|| "minecraft:plains".to_string());
        let uuid_str = format_uuid(p.uuid());
        let username = p
            .profile(host)
            .map(|prof| prof.name)
            .unwrap_or_else(|| "Player".to_string());

        let dto = EntityDto {
            entity_id: uuid_str.clone(),
            pos_x: pos[0],
            pos_y: pos[1],
            pos_z: pos[2],
            heading: f64::from(rot[0]),
            biome,
            dimension: dim.clone(),
            hostile: false,
            disabled: false,
            icon_location: "minecraft:textures/entity_icon/player/player.png".to_string(),
            username: Some(username),
            serialized_custom_name: None,
            serialized_tooltips: None,
        };

        if idx == 0 {
            primary_player = dto.clone();
        }
        players_map.insert(uuid_str, dto);
        player_centers.push([bx, by, bz]);
    }

    let mut ambient_map = BTreeMap::new();
    let mut animals_map = BTreeMap::new();
    let mut mobs_map = BTreeMap::new();
    let mut villagers_map = BTreeMap::new();

    if let Some(entities) = chosen_level.all_entities(host) {
        for ent in entities {
            let Some(cat) = ent.classification(host) else {
                continue;
            };
            if matches!(cat, MobCategory::Misc) {
                continue;
            }
            let Some(kind_key) = ent.kind(host) else {
                continue;
            };
            let kind_id = kind_key.id(host);
            if kind_id == "minecraft:player" {
                continue;
            }
            let Some(pos) = ent.position(host) else {
                continue;
            };
            let rot = ent.rotation(host).unwrap_or([0.0, 0.0]);
            let bx = pos[0].floor() as i32;
            let by = pos[1].floor() as i32;
            let bz = pos[2].floor() as i32;
            let biome = chosen_level
                .biome_at(host, [bx, by, bz])
                .unwrap_or_else(|| "minecraft:plains".to_string());
            let ent_id = ent
                .uuid(host)
                .map(format_uuid)
                .unwrap_or_else(|| format!("entity-{}", ent.id()));
            let custom_name = ent.name(host).filter(|n| !n.is_empty());
            let hostile = matches!(cat, MobCategory::Monster);
            let icon_location = entity_icon_location(&kind_id);

            let dto = EntityDto {
                entity_id: ent_id.clone(),
                pos_x: pos[0],
                pos_y: pos[1],
                pos_z: pos[2],
                heading: f64::from(rot[0]),
                biome,
                dimension: dim.clone(),
                hostile,
                disabled: false,
                icon_location,
                username: None,
                serialized_custom_name: custom_name,
                serialized_tooltips: None,
            };

            if kind_id.contains("villager") || kind_id == "minecraft:wandering_trader" {
                villagers_map.insert(ent_id, dto);
            } else {
                match cat {
                    MobCategory::Monster => {
                        mobs_map.insert(ent_id, dto);
                    }
                    MobCategory::Ambient | MobCategory::WaterAmbient => {
                        ambient_map.insert(ent_id, dto);
                    }
                    _ => {
                        animals_map.insert(ent_id, dto);
                    }
                }
            }
        }
    }

    with_state(|rt| {
        rt.ambient = ambient_map;
        rt.animals = animals_map;
        rt.mobs = mobs_map;
        rt.players = players_map.clone();
        rt.villagers = villagers_map;
    });

    Some((chosen_level, dim, primary_player, players_map, player_centers))
}

fn capture_live_world_and_tiles(host: &mut dyn ServerHost) {
    let Some((chosen_level, dim, primary_player, players_map, player_centers)) =
        capture_live_entities(host)
    else {
        return;
    };
    let day_time = chosen_level.day_time(host).unwrap_or(6000);
    let world_time = day_time.rem_euclid(24_000);

    let (automap_running, start_cursor) = with_state(|rt| (rt.automap_running, rt.spiral_cursor));
    if chosen_level.in_place(host) && !player_centers.is_empty() {
        let radius = if automap_running { 80 } else { 28 };
        let budget = if automap_running { 144 } else { 64 };
        let side = (radius * 2 + 1) as usize;
        let total = side * side;
        let mut coords: Vec<(i32, i32, i32)> = Vec::with_capacity(budget);
        let mut seen: HashSet<(i32, i32)> = HashSet::new();

        for step in 0..budget {
            let idx = (start_cursor + step) % total;
            let dx = (idx % side) as i32 - radius;
            let dz = (idx / side) as i32 - radius;
            for &[px, py, pz] in &player_centers {
                let wx = px + dx;
                let wz = pz + dz;
                if seen.insert((wx, wz)) {
                    coords.push((wx, py, wz));
                }
            }
        }

        let flat_cols: Vec<(i32, i32)> = coords.iter().map(|&(x, _, z)| (x, z)).collect();
        let top_heights = host
            .surface_heights(&dim, &flat_cols, Heightmap::WorldSurface)
            .ok();
        let floor_heights = host
            .surface_heights(&dim, &flat_cols, Heightmap::OceanFloor)
            .ok();

        if let Some(tops) = top_heights {
            let mut surface_updates: Vec<SurfaceColumn> = Vec::new();
            let mut cave_updates: Vec<(i32, CaveColumn)> = Vec::new();

            for (i, &(wx, py, wz)) in coords.iter().enumerate() {
                let Some(mut surf_y) = tops.get(i).copied().flatten() else {
                    continue;
                };
                let mut block_id = chosen_level
                    .block(host, [wx, surf_y, wz])
                    .map(|b| b.id(host))
                    .unwrap_or_else(|| "minecraft:air".to_string());
                if is_air_block(&block_id)
                    && let Some(below) = chosen_level.block(host, [wx, surf_y - 1, wz])
                {
                    let below_id = below.id(host);
                    if !is_air_block(&below_id) {
                        surf_y -= 1;
                        block_id = below_id;
                    }
                }
                if is_air_block(&block_id) {
                    continue;
                }

                let floor_y = floor_heights
                    .as_ref()
                    .and_then(|v| v.get(i).copied().flatten())
                    .unwrap_or(surf_y);
                let water_depth = if is_water_block(&block_id) && surf_y >= floor_y {
                    (surf_y - floor_y + 1).clamp(1, 255) as u8
                } else {
                    0
                };

                let biome_id = chosen_level
                    .biome_at(host, [wx, surf_y, wz])
                    .unwrap_or_else(|| "minecraft:plains".to_string());
                let sky_light = chosen_level
                    .brightness(host, LightLayer::Sky, [wx, surf_y + 1, wz])
                    .unwrap_or(15)
                    .clamp(0, 15) as u8;
                let block_light = chosen_level
                    .brightness(host, LightLayer::Block, [wx, surf_y + 1, wz])
                    .unwrap_or(0)
                    .clamp(0, 15) as u8;

                surface_updates.push(SurfaceColumn {
                    x: wx,
                    z: wz,
                    y: surf_y,
                    block_id,
                    biome_id,
                    tint_rgb: None,
                    water_depth,
                    sky_light,
                    block_light,
                });

                let slice_y = py >> 4;
                let min_slice_y = slice_y * 16;
                let max_slice_y = min_slice_y + 15;
                if let Some((cy, cblock, clight)) =
                    sample_cave_column(host, chosen_level, wx, wz, min_slice_y, max_slice_y)
                {
                    cave_updates.push((
                        slice_y,
                        CaveColumn {
                            x: wx,
                            z: wz,
                            y: cy,
                            block_id: cblock,
                            block_light: clight,
                        },
                    ));
                }
            }

            let had_updates = !surface_updates.is_empty() || !cave_updates.is_empty();
            with_state(|rt| {
                rt.spiral_cursor = (start_cursor + budget) % total;
                let now_ms = rt.virtual_ms();
                for col in surface_updates {
                    rt.tile_store.upsert_surface(&dim, col.clone(), now_ms);
                    let (rx, rz) = block_to_region(col.x, col.z);
                    let key = RegionKey {
                        dimension: dim.clone(),
                        rx,
                        rz,
                    };
                    let entry = rt.regions.entry(key).or_default();
                    entry.surface.insert((col.x, col.z), col);
                    entry.dirty = true;
                    entry.updated_ms = now_ms;
                }
                for (slice_y, cave) in cave_updates {
                    rt.tile_store
                        .upsert_cave(&dim, slice_y, cave.clone(), now_ms);
                    let (rx, rz) = block_to_region(cave.x, cave.z);
                    let key = RegionKey {
                        dimension: dim.clone(),
                        rx,
                        rz,
                    };
                    let entry = rt.regions.entry(key).or_default();
                    entry.slice_y = Some(slice_y);
                    entry.caves.insert((cave.x, cave.z), cave);
                    entry.dirty = true;
                    entry.updated_ms = now_ms;
                }
            });
            if had_updates {
                with_ui(|ui| {
                    ui.tex_dirty = true;
                });
            }
        }
    }

    with_state(|rt| {
        let ambient_map = rt.ambient.clone();
        let animals_map = rt.animals.clone();
        let mobs_map = rt.mobs.clone();
        let villagers_map = rt.villagers.clone();

        let mut features = BTreeMap::new();
        features.insert("MapCaves".to_string(), rt.allowed_map_types.cave);
        features.insert("MapSurface".to_string(), rt.allowed_map_types.surface);
        features.insert("MapTopo".to_string(), rt.allowed_map_types.topo);
        features.insert("RadarAnimals".to_string(), true);
        features.insert("RadarMobs".to_string(), true);
        features.insert("RadarPlayers".to_string(), true);
        features.insert("RadarVillagers".to_string(), true);

        let world = WorldData {
            name: if rt.dedicated {
                "Dedicated Server".to_string()
            } else {
                "Horizon World".to_string()
            },
            dimension: dim.clone(),
            hardcore: false,
            multiplayer: rt.dedicated || players_map.len() > 1,
            time: world_time,
            mod_name: "Horizon Atlas".to_string(),
            jm_version: "26.3-1.0.13".to_string(),
            features,
        };

        rt.last_snapshot = Some(SnapshotEnvelope {
            updated_ms: rt.virtual_ms(),
            world_loaded: rt.world_loaded,
            is_mapping: rt.is_mapping,
            current_map_type: rt.current_map_type,
            allowed_map_types: rt.allowed_map_types,
            show_grid: rt.show_grid,
            automap_running: rt.automap_running,
            world,
            player: primary_player,
            ambient: ambient_map,
            animals: animals_map,
            mobs: mobs_map,
            players: players_map,
            villagers: villagers_map,
            waypoints: rt.waypoints.clone(),
            polygons: rt.polygons.clone(),
        });
    });
}

fn sample_cave_column(
    host: &dyn ServerHost,
    level: mod_api::LevelRef,
    x: i32,
    z: i32,
    min_y: i32,
    max_y: i32,
) -> Option<(i32, String, u8)> {
    let mut saw_air = false;
    let mut y = max_y;
    while y >= min_y {
        let block = level
            .block(host, [x, y, z])
            .map(|b| b.id(host))
            .unwrap_or_else(|| "minecraft:air".to_string());
        if is_air_block(&block) {
            saw_air = true;
        } else if saw_air {
            let light = level
                .brightness(host, LightLayer::Block, [x, y + 1, z])
                .unwrap_or(0)
                .clamp(0, 15) as u8;
            return Some((y, block, light));
        }
        y -= 1;
    }
    None
}

fn build_initial_envelope(rt: &ModRuntime) -> SnapshotEnvelope {
    SnapshotEnvelope {
        updated_ms: rt.virtual_ms(),
        world_loaded: rt.world_loaded,
        is_mapping: rt.is_mapping,
        current_map_type: rt.current_map_type,
        allowed_map_types: rt.allowed_map_types,
        show_grid: rt.show_grid,
        automap_running: rt.automap_running,
        world: WorldData {
            multiplayer: rt.dedicated,
            ..WorldData::default()
        },
        player: EntityDto::default(),
        ambient: BTreeMap::new(),
        animals: BTreeMap::new(),
        mobs: BTreeMap::new(),
        players: BTreeMap::new(),
        villagers: BTreeMap::new(),
        waypoints: rt.waypoints.clone(),
        polygons: rt.polygons.clone(),
    }
}

fn flush_state_and_logs(host: &dyn ServerHost) {
    let snap = with_state(|rt| rt.last_snapshot.clone());
    if let Some(env) = snap {
        write_json_file(host, "state.json", &env);
    }
    flush_logs(host);
}

fn flush_logs(host: &dyn ServerHost) {
    let log_text = with_state(|rt| {
        if !rt.logs_dirty {
            return None;
        }
        rt.logs_dirty = false;
        Some(rt.logs.iter().cloned().collect::<Vec<_>>().join("\n"))
    });
    if let Some(text) = log_text
        && let Ok(path) = ConfigPath::new("journeymap.log")
    {
        let _ = host.data_files().write(&path, text.as_bytes());
    }
}

fn flush_dirty_regions(host: &dyn ServerHost, max_regions: usize) {
    let batches: Vec<(String, RegionSnapshot)> = with_state(|rt| {
        let mut out = Vec::new();
        for (key, cache) in &mut rt.regions {
            if !cache.dirty {
                continue;
            }
            cache.dirty = false;
            let rel_path = format!(
                "regions/{}/{}_{}.json",
                dimension_slug(&key.dimension),
                key.rx,
                key.rz
            );
            let snap = RegionSnapshot {
                dimension: key.dimension.clone(),
                region_x: key.rx,
                region_z: key.rz,
                updated_ms: cache.updated_ms,
                surface_columns: cache.surface.values().cloned().collect(),
                slice_y: cache.slice_y,
                cave_columns: cache.caves.values().cloned().collect(),
            };
            out.push((rel_path, snap));
            if out.len() >= max_regions {
                break;
            }
        }
        out
    });

    for (rel_path, snap) in batches {
        write_json_file(host, &rel_path, &snap);
    }
}

fn read_json_file<T: serde::de::DeserializeOwned>(host: &dyn ServerHost, path: &str) -> Option<T> {
    let cfg_path = ConfigPath::new(path).ok()?;
    let bytes = host.data_files().read(&cfg_path).ok()?;
    serde_json::from_slice(&bytes).ok()
}

fn write_json_file<T: serde::Serialize>(host: &dyn ServerHost, path: &str, value: &T) {
    let Ok(cfg_path) = ConfigPath::new(path) else {
        return;
    };
    let Ok(bytes) = serde_json::to_vec(value) else {
        return;
    };
    let _ = host.data_files().write(&cfg_path, &bytes);
}

fn format_uuid(u: u128) -> String {
    let a = ((u >> 96) & 0xFFFF_FFFF) as u32;
    let b = ((u >> 80) & 0xFFFF) as u16;
    let c = ((u >> 64) & 0xFFFF) as u16;
    let d = ((u >> 48) & 0xFFFF) as u16;
    let e = u & 0xFFFF_FFFF_FFFF;
    format!("{a:08x}-{b:04x}-{c:04x}-{d:04x}-{e:012x}")
}

fn entity_icon_location(kind_id: &str) -> String {
    let (ns, raw_path) = kind_id.split_once(':').unwrap_or(("minecraft", kind_id));
    let leaf = raw_path.rsplit('/').next().unwrap_or(raw_path);
    format!("{ns}:textures/entity_icon/{leaf}/{leaf}.png")
}

fn is_air_block(id: &str) -> bool {
    matches!(
        id,
        "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air" | "air"
    )
}

fn is_water_block(id: &str) -> bool {
    id.contains("water") || id.contains("kelp") || id.contains("seagrass")
}

fn sanitize_id(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect()
}

fn palette_for_name(s: &str) -> u32 {
    let mut hash: u32 = 2166136261;
    for b in s.as_bytes() {
        hash ^= u32::from(*b);
        hash = hash.wrapping_mul(16777619);
    }
    let palette = [0x33AAFF, 0x44DD66, 0xFFAA22, 0xDD55CC, 0x55EEEE, 0xFF6644];
    palette[(hash as usize) % palette.len()]
}
