//! JourneyMap WebMap HTTP bridge for Horizon (`horizon-mod-data/journeymap_webmap`)
//! and standalone `--preview` mode.

use journeymap_webmap_core::{
    AllowedMapTypes, BlockPosDto, CaveColumn, EntityDto, MapTypeName, PolygonDto, SurfaceColumn,
    WaypointDto, WebMapState,
};
use journeymap_webmap_server::{DataDirWatcher, ServerConfig, WebMapServer};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

fn default_horizon_data_dir() -> PathBuf {
    let appdata = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    appdata
        .join("horizon")
        .join("horizon-mod-data")
        .join("horizon_atlas")
}

fn default_horizon_skins_dir() -> PathBuf {
    let appdata = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    appdata.join("horizon").join("assets").join("skins")
}

fn populate_preview_world(state: &mut WebMapState) {
    state.world_loaded = true;
    state.is_mapping = true;
    state.current_map_type = MapTypeName::Day;
    state.allowed_map_types = AllowedMapTypes::default();
    state.show_grid = true;
    state.world.name = "Horizon Preview World".to_string();
    state.world.dimension = "minecraft:overworld".to_string();
    state.push_log("[INFO] JourneyMap WebMap Preview started");
    state.push_log("[INFO] Rendering synthetic terrain (512x512 region + cave slice)");

    state.player = EntityDto {
        entity_id: "11111111-1111-4111-8111-111111111111".to_string(),
        pos_x: 128.5,
        pos_y: 72.0,
        pos_z: 96.5,
        heading: 45.0,
        biome: "minecraft:plains".to_string(),
        dimension: "minecraft:overworld".to_string(),
        hostile: false,
        disabled: false,
        icon_location: "minecraft:textures/entity_icon/player/player.png".to_string(),
        username: Some("Player".to_string()),
        serialized_custom_name: None,
        serialized_tooltips: None,
    };

    state.players.insert(
        "22222222-2222-4222-8222-222222222222".to_string(),
        EntityDto {
            entity_id: "22222222-2222-4222-8222-222222222222".to_string(),
            pos_x: 152.0,
            pos_y: 70.0,
            pos_z: 112.0,
            heading: 210.0,
            biome: "minecraft:forest".to_string(),
            dimension: "minecraft:overworld".to_string(),
            hostile: false,
            disabled: false,
            icon_location: "minecraft:textures/entity_icon/player/player.png".to_string(),
            username: Some("Alex".to_string()),
            serialized_custom_name: None,
            serialized_tooltips: None,
        },
    );

    state.animals.insert(
        "animal-pig-1".to_string(),
        EntityDto {
            entity_id: "animal-pig-1".to_string(),
            pos_x: 118.0,
            pos_y: 69.0,
            pos_z: 92.0,
            heading: 90.0,
            biome: "minecraft:plains".to_string(),
            dimension: "minecraft:overworld".to_string(),
            hostile: false,
            disabled: false,
            icon_location: "minecraft:textures/entity_icon/pig/pig.png".to_string(),
            username: None,
            serialized_custom_name: None,
            serialized_tooltips: None,
        },
    );

    state.mobs.insert(
        "mob-creeper-1".to_string(),
        EntityDto {
            entity_id: "mob-creeper-1".to_string(),
            pos_x: 170.0,
            pos_y: 74.0,
            pos_z: 84.0,
            heading: 315.0,
            biome: "minecraft:forest".to_string(),
            dimension: "minecraft:overworld".to_string(),
            hostile: true,
            disabled: false,
            icon_location: "minecraft:textures/entity_icon/creeper/creeper.png".to_string(),
            username: None,
            serialized_custom_name: None,
            serialized_tooltips: None,
        },
    );

    state.villagers.insert(
        "villager-1".to_string(),
        EntityDto {
            entity_id: "villager-1".to_string(),
            pos_x: 140.0,
            pos_y: 68.0,
            pos_z: 104.0,
            heading: 180.0,
            biome: "minecraft:plains".to_string(),
            dimension: "minecraft:overworld".to_string(),
            hostile: false,
            disabled: false,
            icon_location: "minecraft:textures/entity_icon/villager/librarian.png".to_string(),
            username: None,
            serialized_custom_name: None,
            serialized_tooltips: None,
        },
    );

    state.ambient.insert(
        "ambient-bat-1".to_string(),
        EntityDto {
            entity_id: "ambient-bat-1".to_string(),
            pos_x: 132.0,
            pos_y: 52.0,
            pos_z: 100.0,
            heading: 20.0,
            biome: "minecraft:plains".to_string(),
            dimension: "minecraft:overworld".to_string(),
            hostile: false,
            disabled: false,
            icon_location: "minecraft:textures/entity_icon/bat.png".to_string(),
            username: None,
            serialized_custom_name: None,
            serialized_tooltips: None,
        },
    );

    let wp1 = WaypointDto::new(
        "preview-base",
        "Base Principal",
        "Normal",
        0x33AAFF,
        [128, 72, 96],
        "minecraft:overworld",
    );
    let wp2 = WaypointDto::new(
        "preview-death",
        "Death 17:30",
        "Death",
        0xFF2222,
        [172, 66, 82],
        "minecraft:overworld",
    );
    state.waypoints.insert(wp1.guid.clone(), wp1);
    state.waypoints.insert(wp2.guid.clone(), wp2);

    state.polygons.push(PolygonDto {
        fill_color: "#22AA66".to_string(),
        fill_opacity: 0.25,
        stroke_color: "#117744".to_string(),
        stroke_opacity: 0.85,
        stroke_width: 2.0,
        image_location: String::new(),
        texture_position_x: 0.0,
        texture_position_y: 0.0,
        texture_scale_x: 1.0,
        texture_scale_y: 1.0,
        font_color: "#FFFFFF".to_string(),
        label: "Vila Inicial".to_string(),
        holes: vec![],
        points: vec![
            BlockPosDto { x: 112, y: 70, z: 80 },
            BlockPosDto { x: 160, y: 70, z: 80 },
            BlockPosDto { x: 160, y: 70, z: 128 },
            BlockPosDto { x: 112, y: 70, z: 128 },
        ],
    });

    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(1);

    for z in 0_i32..256 {
        for x in 0_i32..256 {
            let dx = (x - 128) as f64;
            let dz = (z - 128) as f64;
            let hill = (dx * 0.05).sin() * 12.0 + (dz * 0.04).cos() * 10.0;
            let river = (z as f64 - (128.0 + (x as f64 * 0.05).sin() * 26.0)).abs();
            let raw_y = (68.0 + hill) as i32;
            let (y, block_id, biome_id, water_depth) = if river < 8.0 {
                (58, "minecraft:water", "minecraft:river", (10.0 - river) as u8)
            } else if x > 180 {
                (raw_y + 14, "minecraft:snow_block", "minecraft:snowy_peaks", 0)
            } else if z < 60 {
                (raw_y, "minecraft:sand", "minecraft:desert", 0)
            } else if x < 70 {
                (raw_y + 4, "minecraft:oak_leaves", "minecraft:forest", 0)
            } else {
                (raw_y, "minecraft:grass_block", "minecraft:plains", 0)
            };
            let block_light = if (x - 128).abs() < 4 && (z - 96).abs() < 4 {
                14
            } else {
                0
            };
            state.tiles.upsert_surface(
                "minecraft:overworld",
                SurfaceColumn {
                    x,
                    z,
                    y,
                    block_id: block_id.to_string(),
                    biome_id: biome_id.to_string(),
                    tint_rgb: None,
                    water_depth,
                    sky_light: 15,
                    block_light,
                },
                now_ms,
            );
            state.tiles.upsert_cave(
                "minecraft:overworld",
                4,
                CaveColumn {
                    x,
                    z,
                    y: 66,
                    block_id: if river < 10.0 {
                        "minecraft:lava".to_string()
                    } else {
                        "minecraft:deepslate".to_string()
                    },
                    block_light: 10,
                },
                now_ms,
            );
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut port: u16 = 8080;
    let mut preview = false;
    let mut data_dir = default_horizon_data_dir();
    let mut skins_dir = default_horizon_skins_dir();
    let mut once_print_and_exit = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--port" if i + 1 < args.len() => {
                port = args[i + 1].parse().unwrap_or(8080);
                i += 2;
            }
            "--data-dir" if i + 1 < args.len() => {
                data_dir = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            "--skins-dir" if i + 1 < args.len() => {
                skins_dir = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            "--preview" => {
                preview = true;
                i += 1;
            }
            "--check-start" => {
                once_print_and_exit = true;
                i += 1;
            }
            "--export-mob-sheet" if i + 1 < args.len() => {
                let out_path = PathBuf::from(&args[i + 1]);
                if let Some(parent) = out_path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let rgba = journeymap_webmap_core::mob_icons::render_mob_sheet_rgba();
                let png_bytes = journeymap_webmap_core::tile::render::encode_rgba_png(
                    journeymap_webmap_core::mob_icons::MOB_SHEET_W,
                    journeymap_webmap_core::mob_icons::MOB_SHEET_H,
                    &rgba,
                )
                .expect("Failed to encode mob sheet PNG");
                std::fs::write(&out_path, &png_bytes).expect("Failed to write mob sheet PNG");
                println!(
                    "Exported {} bytes to {}",
                    png_bytes.len(),
                    out_path.display()
                );
                return;
            }
            _ => {
                i += 1;
            }
        }
    }

    let state = Arc::new(RwLock::new(WebMapState::default()));
    let mut _watcher: Option<DataDirWatcher> = None;

    if preview {
        if let Ok(mut guard) = state.write() {
            populate_preview_world(&mut guard);
        }
        println!("JourneyMap WebMap running in PREVIEW mode.");
    } else {
        let _ = std::fs::create_dir_all(&data_dir);
        _watcher = Some(DataDirWatcher::start(data_dir.clone(), Arc::clone(&state)));
        println!("JourneyMap WebMap watching Horizon mod-data: {}", data_dir.display());
    }

    let mut server = WebMapServer::start(
        ServerConfig {
            host: "127.0.0.1".to_string(),
            port,
            assets_root: std::env::var_os("JOURNEYMAP_WEBMAP_ASSETS_ROOT").map(PathBuf::from),
            skins_dir: Some(skins_dir),
        },
        Arc::clone(&state),
    )
    .expect("Failed to start WebMap HTTP server");

    println!(
        "WebMap listening at http://127.0.0.1:{} (Service v{})",
        server.port(),
        WebMapServer::version()
    );

    if once_print_and_exit {
        server.stop();
        return;
    }

    let running = Arc::new(AtomicBool::new(true));
    while running.load(Ordering::Relaxed) {
        thread::sleep(Duration::from_millis(500));
        if preview && let Ok(mut guard) = state.write() {
            guard.player.heading = (guard.player.heading + 3.0) % 360.0;
        }
    }
}
