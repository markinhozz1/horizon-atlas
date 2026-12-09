//! In-game Horizon UI for JourneyMap WebMap:
//! - Fullscreen interactive map screen (`[J]`) with pan, zoom, mode switching (`day`/`night`/`topo`/`underground`),
//!   chunk/region grid toggle, live radar, polygons, waypoint pins, and teleport/remove actions.
//! - Quick Waypoint modal (`[B]` or right-click on the map) with custom name and color swatches.
//! - Corner Minimap HUD (`[M]`) with compass markers, radar dots, waypoints, player arrow, and coordinates.

use journeymap_webmap_core::{
    EntityDto, MapTypeName, PolygonDto, TileStore, WaypointDto,
    mob_icons::{mob_face_8x8, mob_icon_uv, resolve_mob_icon_index},
    render_viewport_rgba,
};
use mod_api::{DrawContext, Text};
use std::collections::BTreeMap;

pub const MOD_ID: &str = "horizon_atlas";
pub const MOD_IMAGE_SPRITE: &str = "horizon/modimage";
pub const MOB_ICONS_SPRITE: &str = "horizon_atlas:gui/mob_icons";
pub const FULLSCREEN_TEX_W: u32 = 512;
pub const FULLSCREEN_TEX_H: u32 = 320;
pub const MINIMAP_TEX_SIZE: u32 = 128;

pub const ZOOM_LEVELS: [f64; 6] = [0.25, 0.5, 1.0, 2.0, 4.0, 8.0];
pub const DEFAULT_ZOOM_INDEX: usize = 2;

pub const WAYPOINT_COLORS: [u32; 6] = [
    0x33AAFF, 0x44DD66, 0xFFAA22, 0xFF4444, 0xDD55CC, 0xEEEEEE,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TexKind {
    #[default]
    None,
    Fullscreen,
    Minimap,
}

#[derive(Debug, Clone)]
pub struct WaypointModal {
    pub name: String,
    pub pos: [i32; 3],
    pub dimension: String,
    pub color_index: usize,
}

#[derive(Debug, Clone)]
pub struct ClientMapUi {
    pub minimap_enabled: bool,
    pub follow_player: bool,
    pub center_x: f64,
    pub center_z: f64,
    pub zoom_index: usize,
    pub map_type: MapTypeName,
    pub show_grid: bool,
    pub dragging: bool,
    pub last_gui_size: [f32; 2],
    pub client_ticks: u64,
    pub last_upload_tick: u64,
    pub tex_kind: TexKind,
    pub tex_size: [u32; 2],
    pub tex_dirty: bool,
    pub live_player_pos: [f64; 3],
    pub live_player_yaw: f32,
    pub live_dimension: String,
    pub live_biome: String,
    pub client_sample_cursor: usize,
    pub selected_waypoint: Option<String>,
    pub waypoint_modal: Option<WaypointModal>,
    pub pending_open_screen: bool,
    pub pending_close_screen: bool,
    pub pending_chat_cmds: Vec<String>,
}

impl Default for ClientMapUi {
    fn default() -> Self {
        Self {
            minimap_enabled: true,
            follow_player: true,
            center_x: 0.0,
            center_z: 0.0,
            zoom_index: DEFAULT_ZOOM_INDEX,
            map_type: MapTypeName::Day,
            show_grid: false,
            dragging: false,
            last_gui_size: [480.0, 270.0],
            client_ticks: 0,
            last_upload_tick: 0,
            tex_kind: TexKind::None,
            tex_size: [MINIMAP_TEX_SIZE, MINIMAP_TEX_SIZE],
            tex_dirty: true,
            live_player_pos: [0.0, 64.0, 0.0],
            live_player_yaw: 0.0,
            live_dimension: "minecraft:overworld".to_string(),
            live_biome: "minecraft:plains".to_string(),
            client_sample_cursor: 0,
            selected_waypoint: None,
            waypoint_modal: None,
            pending_open_screen: false,
            pending_close_screen: false,
            pending_chat_cmds: Vec::new(),
        }
    }
}

impl ClientMapUi {
    #[must_use]
    pub fn blocks_per_pixel(&self) -> f64 {
        ZOOM_LEVELS[self.zoom_index.min(ZOOM_LEVELS.len() - 1)]
    }

    pub fn zoom_in(&mut self) {
        if self.zoom_index > 0 {
            self.zoom_index -= 1;
            self.tex_dirty = true;
        }
    }

    pub fn zoom_out(&mut self) {
        if self.zoom_index + 1 < ZOOM_LEVELS.len() {
            self.zoom_index += 1;
            self.tex_dirty = true;
        }
    }

    pub fn recenter_on_player(&mut self) {
        self.follow_player = true;
        self.center_x = self.live_player_pos[0];
        self.center_z = self.live_player_pos[2];
        self.tex_dirty = true;
    }

    pub fn open_waypoint_modal_at(&mut self, pos: [i32; 3], default_name: String) {
        self.waypoint_modal = Some(WaypointModal {
            name: default_name,
            pos,
            dimension: self.live_dimension.clone(),
            color_index: 0,
        });
    }
}

/// Snapshot view passed into UI drawing helpers so locks don't overlap.
pub struct MapViewData {
    pub waypoints: BTreeMap<String, WaypointDto>,
    pub polygons: Vec<PolygonDto>,
    pub ambient: BTreeMap<String, EntityDto>,
    pub animals: BTreeMap<String, EntityDto>,
    pub mobs: BTreeMap<String, EntityDto>,
    pub players: BTreeMap<String, EntityDto>,
    pub villagers: BTreeMap<String, EntityDto>,
}

#[derive(Clone, Copy)]
pub struct FullscreenLayout {
    pub gui_size: [f32; 2],
    pub map_rect: [f32; 4],
    pub mode_btns: [([f32; 4], MapTypeName, &'static str); 4],
    pub follow_btn: [f32; 4],
    pub grid_btn: [f32; 4],
    pub new_wp_btn: [f32; 4],
    pub zoom_out_btn: [f32; 4],
    pub zoom_in_btn: [f32; 4],
    pub center_btn: [f32; 4],
    pub close_btn: [f32; 4],
    pub footer_rect: [f32; 4],
    pub modal_rect: [f32; 4],
    pub modal_save_btn: [f32; 4],
    pub modal_cancel_btn: [f32; 4],
    pub wp_bar_rect: [f32; 4],
    pub wp_tp_btn: [f32; 4],
    pub wp_del_btn: [f32; 4],
    pub wp_close_btn: [f32; 4],
}

#[must_use]
pub fn compute_fullscreen_layout(gui_size: [f32; 2]) -> FullscreenLayout {
    let gw = gui_size[0].max(320.0);
    let gh = gui_size[1].max(200.0);

    let y_top = 6.0;
    let btn_h = 16.0;
    let mode_btns = [
        ([8.0, y_top, 30.0, btn_h], MapTypeName::Day, "Dia"),
        ([41.0, y_top, 38.0, btn_h], MapTypeName::Night, "Noite"),
        ([82.0, y_top, 36.0, btn_h], MapTypeName::Topo, "Topo"),
        ([121.0, y_top, 48.0, btn_h], MapTypeName::Underground, "Caverna"),
    ];

    let follow_btn = [175.0, y_top, 42.0, btn_h];
    let grid_btn = [220.0, y_top, 40.0, btn_h];
    let new_wp_btn = [263.0, y_top, 32.0, btn_h];

    let close_btn = [gw - 24.0, y_top, 16.0, btn_h];
    let center_btn = [gw - 74.0, y_top, 46.0, btn_h];
    let zoom_in_btn = [gw - 94.0, y_top, 16.0, btn_h];
    let zoom_out_btn = [gw - 113.0, y_top, 16.0, btn_h];

    let map_rect = [8.0, 26.0, (gw - 16.0).max(64.0), (gh - 52.0).max(64.0)];
    let footer_rect = [8.0, gh - 22.0, gw - 16.0, 16.0];

    let mw = 216.0;
    let mh = 120.0;
    let mx = ((gw - mw) * 0.5).floor();
    let my = ((gh - mh) * 0.5).floor();
    let modal_rect = [mx, my, mw, mh];
    let modal_save_btn = [mx + 12.0, my + mh - 24.0, 88.0, 16.0];
    let modal_cancel_btn = [mx + mw - 100.0, my + mh - 24.0, 88.0, 16.0];

    let wp_bar_rect = [14.0, gh - 48.0, 286.0, 22.0];
    let wp_tp_btn = [164.0, gh - 45.0, 56.0, 16.0];
    let wp_del_btn = [224.0, gh - 45.0, 52.0, 16.0];
    let wp_close_btn = [280.0, gh - 45.0, 16.0, 16.0];

    FullscreenLayout {
        gui_size: [gw, gh],
        map_rect,
        mode_btns,
        follow_btn,
        grid_btn,
        new_wp_btn,
        zoom_out_btn,
        zoom_in_btn,
        center_btn,
        close_btn,
        footer_rect,
        modal_rect,
        modal_save_btn,
        modal_cancel_btn,
        wp_bar_rect,
        wp_tp_btn,
        wp_del_btn,
        wp_close_btn,
    }
}

#[must_use]
pub fn point_in(rect: [f32; 4], p: [f32; 2]) -> bool {
    p[0] >= rect[0]
        && p[0] <= rect[0] + rect[2]
        && p[1] >= rect[1]
        && p[1] <= rect[1] + rect[3]
}

#[must_use]
pub fn modal_swatch_rect(modal_rect: [f32; 4], idx: usize) -> [f32; 4] {
    [
        modal_rect[0] + 12.0 + (idx as f32) * 24.0,
        modal_rect[1] + 68.0,
        18.0,
        14.0,
    ]
}

#[must_use]
pub fn world_to_viewport(
    wx: f64,
    wz: f64,
    center_x: f64,
    center_z: f64,
    bpp: f64,
    tex_w: u32,
    tex_h: u32,
    rect: [f32; 4],
) -> [f32; 2] {
    let nx = 0.5 + (wx - center_x) / (bpp * f64::from(tex_w));
    let ny = 0.5 + (wz - center_z) / (bpp * f64::from(tex_h));
    [
        rect[0] + (nx as f32) * rect[2],
        rect[1] + (ny as f32) * rect[3],
    ]
}

#[must_use]
pub fn viewport_to_world(
    sx: f32,
    sy: f32,
    center_x: f64,
    center_z: f64,
    bpp: f64,
    tex_w: u32,
    tex_h: u32,
    rect: [f32; 4],
) -> [f64; 2] {
    let nx = f64::from((sx - rect[0]) / rect[2].max(1.0));
    let ny = f64::from((sy - rect[1]) / rect[3].max(1.0));
    [
        center_x + (nx - 0.5) * (bpp * f64::from(tex_w)),
        center_z + (ny - 0.5) * (bpp * f64::from(tex_h)),
    ]
}

pub fn hit_test_waypoint(
    ui: &ClientMapUi,
    layout: &FullscreenLayout,
    waypoints: &BTreeMap<String, WaypointDto>,
    mouse: [f32; 2],
) -> Option<String> {
    if !point_in(layout.map_rect, mouse) {
        return None;
    }
    let bpp = ui.blocks_per_pixel();
    for (guid, wp) in waypoints {
        if !wp.settings.enable {
            continue;
        }
        if !wp.dimensions.is_empty() && !wp.dimensions.iter().any(|d| d == &ui.live_dimension) {
            continue;
        }
        let pos = world_to_viewport(
            f64::from(wp.pos.x) + 0.5,
            f64::from(wp.pos.z) + 0.5,
            ui.center_x,
            ui.center_z,
            bpp,
            FULLSCREEN_TEX_W,
            FULLSCREEN_TEX_H,
            layout.map_rect,
        );
        let dx = (pos[0] - mouse[0]).abs();
        let dy = (pos[1] - mouse[1]).abs();
        if dx <= 7.0 && dy <= 7.0 {
            return Some(guid.clone());
        }
    }
    None
}

fn pretty_entity_label(ent: &EntityDto) -> String {
    if let Some(u) = ent.username.as_deref()
        && !u.is_empty()
    {
        return u.to_string();
    }
    if let Some(c) = ent.serialized_custom_name.as_deref()
        && !c.is_empty()
    {
        return c.to_string();
    }
    let leaf = ent
        .icon_location
        .strip_suffix(".png")
        .unwrap_or(&ent.icon_location)
        .rsplit('/')
        .next()
        .unwrap_or("mob");
    leaf.split('_')
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut ch = w.chars();
            match ch.next() {
                Some(first) => format!("{}{}", first.to_ascii_uppercase(), ch.as_str()),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn hit_test_entity<'a>(
    ui: &ClientMapUi,
    layout: &FullscreenLayout,
    data: &'a MapViewData,
    mouse: [f32; 2],
) -> Option<(&'static str, &'a EntityDto)> {
    if !point_in(layout.map_rect, mouse) {
        return None;
    }
    let bpp = ui.blocks_per_pixel();
    for (category, entities) in [
        ("Jogador", &data.players),
        ("Hostil", &data.mobs),
        ("Aldeao", &data.villagers),
        ("Animal", &data.animals),
        ("Ambiente", &data.ambient),
    ] {
        for ent in entities.values() {
            let p = world_to_viewport(
                ent.pos_x,
                ent.pos_z,
                ui.center_x,
                ui.center_z,
                bpp,
                FULLSCREEN_TEX_W,
                FULLSCREEN_TEX_H,
                layout.map_rect,
            );
            if (p[0] - mouse[0]).abs() <= 7.0 && (p[1] - mouse[1]).abs() <= 7.0 {
                return Some((category, ent));
            }
        }
    }
    None
}

fn draw_mob_face_icon(
    draw: &mut dyn DrawContext,
    center: [f32; 2],
    size: f32,
    border_argb: u32,
    ent: &EntityDto,
    draw_heading: bool,
) {
    let half = size * 0.5;
    let x = (center[0] - half).round();
    let y = (center[1] - half).round();

    if draw_heading {
        let rad = (ent.heading as f32).to_radians();
        let fx = -rad.sin();
        let fy = rad.cos();
        let hx = center[0] + fx * (half + 2.0);
        let hy = center[1] + fy * (half + 2.0);
        draw.fill([hx - 1.5, hy - 1.5, 3.0, 3.0], border_argb);
    }

    draw.fill([x - 1.0, y - 1.0, size + 2.0, size + 2.0], border_argb);
    draw.fill([x, y, size, size], 0xFF101318);

    let key = if ent.username.is_some() {
        "minecraft:player"
    } else if !ent.icon_location.is_empty() {
        ent.icon_location.as_str()
    } else {
        ent.serialized_custom_name.as_deref().unwrap_or("mob")
    };
    let idx = resolve_mob_icon_index(key, ent.hostile);
    let uv = mob_icon_uv(idx);

    if !draw.sprite(MOB_ICONS_SPRITE, uv, [x, y, size, size], None) {
        let face = mob_face_8x8(idx);
        let cell = size / 8.0;
        for fy in 0..8_usize {
            for fx in 0..8_usize {
                let rgb = face[fy * 8 + fx];
                let argb = 0xFF00_0000
                    | (u32::from(rgb[0]) << 16)
                    | (u32::from(rgb[1]) << 8)
                    | u32::from(rgb[2]);
                draw.fill([x + (fx as f32) * cell, y + (fy as f32) * cell, cell, cell], argb);
            }
        }
    }
}

fn draw_button(draw: &mut dyn DrawContext, rect: [f32; 4], label: &str, active: bool, hovered: bool) {
    let border = if active {
        0xFF5FA8FF
    } else if hovered {
        0xFF7B89A6
    } else {
        0xFF394254
    };
    let bg = if active {
        0xFF234A7C
    } else if hovered {
        0xFF2C3444
    } else {
        0xFF1A202B
    };
    draw.fill([rect[0] - 1.0, rect[1] - 1.0, rect[2] + 2.0, rect[3] + 2.0], border);
    draw.fill(rect, bg);
    let tw = draw.text_width(label);
    let tx = rect[0] + ((rect[2] - tw) * 0.5).max(2.0);
    let ty = rect[1] + ((rect[3] - 8.0) * 0.5).max(1.0);
    draw.text(label, [tx, ty], 0xFFFFFFFF, true);
}

fn draw_player_arrow(draw: &mut dyn DrawContext, center: [f32; 2], yaw_deg: f32, scale: f32) {
    // Minecraft yaw: 0 = +Z (South/down), 90 = -X (West/left), 180 = -Z (North/up), -90 = +X (East/right)
    let rad = yaw_deg.to_radians();
    let fx = -rad.sin();
    let fy = rad.cos();
    let rx = -fy;
    let ry = fx;

    let tip = [center[0] + fx * (5.5 * scale), center[1] + fy * (5.5 * scale)];
    let left = [
        center[0] - fx * (3.5 * scale) + rx * (3.6 * scale),
        center[1] - fy * (3.5 * scale) + ry * (3.6 * scale),
    ];
    let notch = [center[0] - fx * (1.2 * scale), center[1] - fy * (1.2 * scale)];
    let right = [
        center[0] - fx * (3.5 * scale) - rx * (3.6 * scale),
        center[1] - fy * (3.5 * scale) - ry * (3.6 * scale),
    ];

    let outline_tip = [center[0] + fx * (7.0 * scale), center[1] + fy * (7.0 * scale)];
    let outline_left = [
        center[0] - fx * (4.6 * scale) + rx * (4.6 * scale),
        center[1] - fy * (4.6 * scale) + ry * (4.6 * scale),
    ];
    let outline_right = [
        center[0] - fx * (4.6 * scale) - rx * (4.6 * scale),
        center[1] - fy * (4.6 * scale) - ry * (4.6 * scale),
    ];
    draw.quad([outline_tip, outline_left, notch, outline_right], 0xFF101318);
    draw.quad([tip, left, notch, right], 0xFFFFFFFF);
}

fn draw_line_box_segment(draw: &mut dyn DrawContext, a: [f32; 2], b: [f32; 2], argb: u32) {
    let steps = ((a[0] - b[0]).abs().max((a[1] - b[1]).abs()) / 3.0).ceil().max(1.0) as usize;
    let steps = steps.min(64);
    for i in 0..=steps {
        let t = (i as f32) / (steps as f32);
        let x = a[0] + (b[0] - a[0]) * t;
        let y = a[1] + (b[1] - a[1]) * t;
        draw.fill([x - 0.75, y - 0.75, 1.5, 1.5], argb);
    }
}

fn draw_map_overlays(
    draw: &mut dyn DrawContext,
    ui: &ClientMapUi,
    data: &MapViewData,
    center_x: f64,
    center_z: f64,
    rect: [f32; 4],
    tex_w: u32,
    tex_h: u32,
    bpp: f64,
    show_labels: bool,
) {
    // 1. Polygons
    for poly in &data.polygons {
        if poly.points.len() < 2 {
            continue;
        }
        let mut sx_sum = 0.0_f32;
        let mut sy_sum = 0.0_f32;
        for i in 0..poly.points.len() {
            let p0 = &poly.points[i];
            let p1 = &poly.points[(i + 1) % poly.points.len()];
            let a = world_to_viewport(
                f64::from(p0.x),
                f64::from(p0.z),
                center_x,
                center_z,
                bpp,
                tex_w,
                tex_h,
                rect,
            );
            let b = world_to_viewport(
                f64::from(p1.x),
                f64::from(p1.z),
                center_x,
                center_z,
                bpp,
                tex_w,
                tex_h,
                rect,
            );
            sx_sum += a[0];
            sy_sum += a[1];
            draw_line_box_segment(draw, a, b, 0xCC44DD66);
        }
        if show_labels && !poly.label.is_empty() {
            let cx = sx_sum / (poly.points.len() as f32);
            let cy = sy_sum / (poly.points.len() as f32);
            draw.text(&poly.label, [cx - 12.0, cy - 4.0], 0xFFCCFFCC, true);
        }
    }

    // 2. Radar entities with 2D JourneyMap mob face icons
    let base_mob_size = if show_labels { 12.0_f32 } else { 8.0_f32 };
    let player_icon_size = if show_labels { 14.0_f32 } else { 10.0_f32 };
    for (entities, border_color, is_player) in [
        (&data.ambient, 0xFF1B2028_u32, false),
        (&data.animals, 0xFF1D3A24_u32, false),
        (&data.villagers, 0xFF422854_u32, false),
        (&data.mobs, 0xFFD03838_u32, false),
        (&data.players, 0xFF2B9EE0_u32, true),
    ] {
        let icon_size = if is_player { player_icon_size } else { base_mob_size };
        for ent in entities.values() {
            let p = world_to_viewport(
                ent.pos_x,
                ent.pos_z,
                center_x,
                center_z,
                bpp,
                tex_w,
                tex_h,
                rect,
            );
            if !point_in(rect, p) {
                continue;
            }
            draw_mob_face_icon(draw, p, icon_size, border_color, ent, show_labels);
            if show_labels && let Some(name) = ent.username.as_deref() {
                let tw = draw.text_width(name);
                draw.fill(
                    [p[0] - tw * 0.5 - 2.0, p[1] + icon_size * 0.5 + 2.0, tw + 4.0, 10.0],
                    0xA010141C,
                );
                draw.text(
                    name,
                    [p[0] - tw * 0.5, p[1] + icon_size * 0.5 + 3.0],
                    0xFF99EEFF,
                    false,
                );
            }
        }
    }

    // 3. Waypoints
    for (guid, wp) in &data.waypoints {
        if !wp.settings.enable {
            continue;
        }
        if !wp.dimensions.is_empty() && !wp.dimensions.iter().any(|d| d == &ui.live_dimension) {
            continue;
        }
        let mut p = world_to_viewport(
            f64::from(wp.pos.x) + 0.5,
            f64::from(wp.pos.z) + 0.5,
            center_x,
            center_z,
            bpp,
            tex_w,
            tex_h,
            rect,
        );
        // On minimap, clamp offscreen waypoints onto the inner edge just like JourneyMap.
        if !show_labels {
            p[0] = p[0].clamp(rect[0] + 4.0, rect[0] + rect[2] - 4.0);
            p[1] = p[1].clamp(rect[1] + 4.0, rect[1] + rect[3] - 4.0);
        } else if !point_in(rect, p) {
            continue;
        }

        let argb = 0xFF00_0000 | (wp.color & 0x00FF_FFFF);
        let selected = ui.selected_waypoint.as_deref() == Some(guid.as_str());
        if selected {
            draw.fill([p[0] - 5.5, p[1] - 5.5, 11.0, 11.0], 0xFFFFFFFF);
        }
        draw.fill([p[0] - 4.0, p[1] - 4.0, 8.0, 8.0], 0xFF10131A);
        draw.fill([p[0] - 3.0, p[1] - 3.0, 6.0, 6.0], argb);
        if wp.r#type == "Death" {
            draw.text("X", [p[0] - 2.5, p[1] - 3.5], 0xFFFFFFFF, false);
        }

        if show_labels {
            let tw = draw.text_width(&wp.name);
            draw.fill([p[0] - tw * 0.5 - 2.0, p[1] + 5.0, tw + 4.0, 10.0], 0xA010141C);
            draw.text(&wp.name, [p[0] - tw * 0.5, p[1] + 6.0], 0xFFFFFFFF, false);
        }
    }
}

pub fn draw_fullscreen_screen(
    draw: &mut dyn DrawContext,
    ui: &ClientMapUi,
    data: &MapViewData,
    mouse: [f32; 2],
    layout: &FullscreenLayout,
) {
    let [gw, gh] = layout.gui_size;
    draw.fill([0.0, 0.0, gw, gh], 0xEC0C1016);

    // Top toolbar buttons
    for &(rect, mode, label) in &layout.mode_btns {
        draw_button(draw, rect, label, ui.map_type == mode, point_in(rect, mouse));
    }
    draw_button(
        draw,
        layout.follow_btn,
        "Seguir",
        ui.follow_player,
        point_in(layout.follow_btn, mouse),
    );
    draw_button(
        draw,
        layout.grid_btn,
        "Grade",
        ui.show_grid,
        point_in(layout.grid_btn, mouse),
    );
    draw_button(
        draw,
        layout.new_wp_btn,
        "+WP",
        ui.waypoint_modal.is_some(),
        point_in(layout.new_wp_btn, mouse),
    );

    draw_button(
        draw,
        layout.zoom_out_btn,
        "-",
        false,
        point_in(layout.zoom_out_btn, mouse),
    );
    draw_button(
        draw,
        layout.zoom_in_btn,
        "+",
        false,
        point_in(layout.zoom_in_btn, mouse),
    );
    draw_button(
        draw,
        layout.center_btn,
        "Centro",
        false,
        point_in(layout.center_btn, mouse),
    );
    draw_button(
        draw,
        layout.close_btn,
        "X",
        false,
        point_in(layout.close_btn, mouse),
    );

    // Map viewport frame + uploaded terrain texture
    let mr = layout.map_rect;
    draw.fill([mr[0] - 1.0, mr[1] - 1.0, mr[2] + 2.0, mr[3] + 2.0], 0xFF394254);
    draw.fill(mr, 0xFF12161C);
    if ui.tex_kind == TexKind::Fullscreen {
        let _ = draw.sprite(
            MOD_IMAGE_SPRITE,
            [0.0, 0.0, FULLSCREEN_TEX_W as f32, FULLSCREEN_TEX_H as f32],
            mr,
            None,
        );
    }

    let bpp = ui.blocks_per_pixel();
    let clipped = draw.push_clip(mr).is_ok();
    draw_map_overlays(
        draw,
        ui,
        data,
        ui.center_x,
        ui.center_z,
        mr,
        FULLSCREEN_TEX_W,
        FULLSCREEN_TEX_H,
        bpp,
        true,
    );
    let player_pt = world_to_viewport(
        ui.live_player_pos[0],
        ui.live_player_pos[2],
        ui.center_x,
        ui.center_z,
        bpp,
        FULLSCREEN_TEX_W,
        FULLSCREEN_TEX_H,
        mr,
    );
    if point_in(mr, player_pt) {
        draw_player_arrow(draw, player_pt, ui.live_player_yaw, 1.35);
    }
    if clipped {
        let _ = draw.pop_clip();
    }

    // Selected waypoint action bar
    if let Some(guid) = ui.selected_waypoint.as_deref()
        && let Some(wp) = data.waypoints.get(guid)
    {
        let wb = layout.wp_bar_rect;
        draw.fill([wb[0] - 1.0, wb[1] - 1.0, wb[2] + 2.0, wb[3] + 2.0], 0xFF5FA8FF);
        draw.fill(wb, 0xE6141922);
        let summary = format!("{} ({}, {}, {})", wp.name, wp.pos.x, wp.pos.y, wp.pos.z);
        draw.text(&summary, [wb[0] + 6.0, wb[1] + 7.0], 0xFFFFFFFF, true);
        draw_button(
            draw,
            layout.wp_tp_btn,
            "Teleportar",
            false,
            point_in(layout.wp_tp_btn, mouse),
        );
        draw_button(
            draw,
            layout.wp_del_btn,
            "Remover",
            false,
            point_in(layout.wp_del_btn, mouse),
        );
        draw_button(
            draw,
            layout.wp_close_btn,
            "x",
            false,
            point_in(layout.wp_close_btn, mouse),
        );
    }

    // Footer status bar
    let fr = layout.footer_rect;
    draw.fill(fr, 0xD0131820);
    let px = ui.live_player_pos[0].floor() as i32;
    let py = ui.live_player_pos[1].floor() as i32;
    let pz = ui.live_player_pos[2].floor() as i32;
    let zoom_factor = 1.0 / bpp;
    let footer_left = if point_in(mr, mouse) {
        let cursor_w = viewport_to_world(
            mouse[0],
            mouse[1],
            ui.center_x,
            ui.center_z,
            bpp,
            FULLSCREEN_TEX_W,
            FULLSCREEN_TEX_H,
            mr,
        );
        format!(
            "Pos: {px}, {py}, {pz} | Cursor: {}, {} | {} | {zoom_factor:.2}x",
            cursor_w[0].floor() as i32,
            cursor_w[1].floor() as i32,
            ui.live_biome,
        )
    } else {
        format!(
            "Pos: {px}, {py}, {pz} | {} | {} | Zoom: {zoom_factor:.2}x",
            ui.live_biome, ui.live_dimension
        )
    };
    draw.text(&footer_left, [fr[0] + 5.0, fr[1] + 4.0], 0xFFD9E2EC, false);
    let hint = "Arraste: Mover | Scroll: Zoom | Dir: +WP | [J/Esc]: Sair";
    let hw = draw.text_width(hint);
    if fr[2] > hw + 180.0 {
        draw.text(hint, [fr[0] + fr[2] - hw - 6.0, fr[1] + 4.0], 0xFF8FA2B8, false);
    }

    // New Waypoint modal
    if let Some(modal) = &ui.waypoint_modal {
        let r = layout.modal_rect;
        draw.fill([0.0, 0.0, gw, gh], 0x70000000);
        draw.fill([r[0] - 1.0, r[1] - 1.0, r[2] + 2.0, r[3] + 2.0], 0xFF5FA8FF);
        draw.fill(r, 0xF5151A24);
        draw.text("Novo Waypoint", [r[0] + 10.0, r[1] + 8.0], 0xFFFFE082, true);
        let coords = format!(
            "Local: {}, {}, {} ({})",
            modal.pos[0], modal.pos[1], modal.pos[2], modal.dimension
        );
        draw.text(&coords, [r[0] + 10.0, r[1] + 24.0], 0xFF9FB0C6, false);

        // Name field
        let box_rect = [r[0] + 10.0, r[1] + 40.0, r[2] - 20.0, 18.0];
        draw.fill([box_rect[0] - 1.0, box_rect[1] - 1.0, box_rect[2] + 2.0, box_rect[3] + 2.0], 0xFF5FA8FF);
        draw.fill(box_rect, 0xFF0C0F14);
        let name_text = format!("{}_", modal.name);
        draw.text(&name_text, [box_rect[0] + 5.0, box_rect[1] + 5.0], 0xFFFFFFFF, false);

        // Color swatches
        for (idx, &rgb) in WAYPOINT_COLORS.iter().enumerate() {
            let sw = modal_swatch_rect(r, idx);
            let border = if idx == modal.color_index { 0xFFFFFFFF } else { 0xFF394254 };
            draw.fill([sw[0] - 1.0, sw[1] - 1.0, sw[2] + 2.0, sw[3] + 2.0], border);
            draw.fill(sw, 0xFF00_0000 | rgb);
        }

        draw_button(
            draw,
            layout.modal_save_btn,
            "Salvar",
            true,
            point_in(layout.modal_save_btn, mouse),
        );
        draw_button(
            draw,
            layout.modal_cancel_btn,
            "Cancelar",
            false,
            point_in(layout.modal_cancel_btn, mouse),
        );
    } else if let Some(guid) = hit_test_waypoint(ui, layout, &data.waypoints, mouse)
        && let Some(wp) = data.waypoints.get(&guid)
    {
        let dx = (f64::from(wp.pos.x) - ui.live_player_pos[0]).round() as i64;
        let dz = (f64::from(wp.pos.z) - ui.live_player_pos[2]).round() as i64;
        let dist = ((dx * dx + dz * dz) as f64).sqrt().round() as i64;
        let lines = [
            Text::literal(format!("{} [{}]", wp.name, wp.r#type)),
            Text::literal(format!("Coords: {}, {}, {} ({dist}m)", wp.pos.x, wp.pos.y, wp.pos.z)),
            Text::literal("Clique para selecionar / teleportar"),
        ];
        let _ = draw.gui_tooltip(&lines, mouse);
    } else if let Some((category, ent)) = hit_test_entity(ui, layout, data, mouse) {
        let label = pretty_entity_label(ent);
        let ex = ent.pos_x.round() as i32;
        let ey = ent.pos_y.round() as i32;
        let ez = ent.pos_z.round() as i32;
        let lines = [
            Text::literal(format!("{label} [{category}]")),
            Text::literal(format!("Pos: {ex}, {ey}, {ez}")),
        ];
        let _ = draw.gui_tooltip(&lines, mouse);
    }
}

pub fn draw_minimap_hud(draw: &mut dyn DrawContext, ui: &ClientMapUi, data: &MapViewData) {
    let [gw, _gh] = draw.size();
    let size = 92.0_f32;
    let x = (gw - size - 8.0).max(4.0);
    let y = 8.0_f32;
    let mr = [x, y, size, size];

    draw.fill([x - 2.0, y - 2.0, size + 4.0, size + 4.0], 0xD02A3342);
    draw.fill([x - 1.0, y - 1.0, size + 2.0, size + 2.0], 0xFF5FA8FF);
    draw.fill(mr, 0xEE11151C);

    if ui.tex_kind == TexKind::Minimap {
        let _ = draw.sprite(
            MOD_IMAGE_SPRITE,
            [0.0, 0.0, MINIMAP_TEX_SIZE as f32, MINIMAP_TEX_SIZE as f32],
            mr,
            None,
        );
    }

    let clipped = draw.push_clip(mr).is_ok();
    draw_map_overlays(
        draw,
        ui,
        data,
        ui.live_player_pos[0],
        ui.live_player_pos[2],
        mr,
        MINIMAP_TEX_SIZE,
        MINIMAP_TEX_SIZE,
        1.0,
        false,
    );
    draw_player_arrow(draw, [x + size * 0.5, y + size * 0.5], ui.live_player_yaw, 1.05);
    if clipped {
        let _ = draw.pop_clip();
    }

    // Compass directions
    draw.text("N", [x + size * 0.5 - 2.5, y + 2.0], 0xFFFFE082, true);
    draw.text("S", [x + size * 0.5 - 2.5, y + size - 10.0], 0xFFCFD8E3, true);
    draw.text("O", [x + 3.0, y + size * 0.5 - 4.0], 0xFFCFD8E3, true);
    draw.text("L", [x + size - 8.0, y + size * 0.5 - 4.0], 0xFFCFD8E3, true);

    // Coordinates & hotkey bar under minimap
    let info_y = y + size + 3.0;
    draw.fill([x - 1.0, info_y, size + 2.0, 22.0], 0xB80E1219);
    let px = ui.live_player_pos[0].floor() as i32;
    let py = ui.live_player_pos[1].floor() as i32;
    let pz = ui.live_player_pos[2].floor() as i32;
    let pos_str = format!("{px}, {py}, {pz}");
    let pw = draw.text_width(&pos_str);
    draw.text(&pos_str, [x + (size - pw) * 0.5, info_y + 2.0], 0xFFFFFFFF, true);

    let biome_short = ui.live_biome.split(':').nth(1).unwrap_or(&ui.live_biome);
    let sub = format!("{biome_short} | [J]");
    let sw = draw.text_width(&sub);
    draw.text(
        &sub,
        [x + ((size - sw) * 0.5).max(1.0), info_y + 12.0],
        0xFF9FB4CC,
        false,
    );
}

pub fn render_active_texture(ui: &ClientMapUi, tiles: &TileStore, fullscreen_open: bool) -> (TexKind, u32, u32, Vec<u8>) {
    let slice_y = (ui.live_player_pos[1].floor() as i32) >> 4;
    if fullscreen_open {
        let rgba = render_viewport_rgba(
            tiles,
            &ui.live_dimension,
            ui.map_type,
            slice_y,
            ui.center_x,
            ui.center_z,
            ui.blocks_per_pixel(),
            FULLSCREEN_TEX_W,
            FULLSCREEN_TEX_H,
            ui.show_grid,
        );
        (TexKind::Fullscreen, FULLSCREEN_TEX_W, FULLSCREEN_TEX_H, rgba)
    } else {
        let rgba = render_viewport_rgba(
            tiles,
            &ui.live_dimension,
            ui.map_type,
            slice_y,
            ui.live_player_pos[0],
            ui.live_player_pos[2],
            1.0,
            MINIMAP_TEX_SIZE,
            MINIMAP_TEX_SIZE,
            ui.show_grid,
        );
        (TexKind::Minimap, MINIMAP_TEX_SIZE, MINIMAP_TEX_SIZE, rgba)
    }
}
