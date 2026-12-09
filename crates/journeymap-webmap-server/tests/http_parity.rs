//! End-to-end HTTP parity tests verifying every route, header, status code, and PNG payload.

use journeymap_webmap_core::{
    CaveColumn, EntityDto, PolygonDto, BlockPosDto, SurfaceColumn, WaypointDto, WebMapState,
};
use journeymap_webmap_server::{ServerConfig, WEBMAP_SERVICE_VERSION, WebMapServer};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::{Arc, RwLock};

fn http_get(port: u16, path: &str) -> (u16, String, Vec<u8>) {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    let req = format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n");
    stream.write_all(req.as_bytes()).unwrap();
    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).unwrap();

    let sep = raw.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    let head = String::from_utf8_lossy(&raw[..sep]).to_string();
    let body = raw[sep + 4..].to_vec();
    let status = head
        .lines()
        .next()
        .unwrap()
        .split_whitespace()
        .nth(1)
        .unwrap()
        .parse::<u16>()
        .unwrap();
    (status, head, body)
}

fn populated_state() -> Arc<RwLock<WebMapState>> {
    let mut st = WebMapState {
        world_loaded: true,
        is_mapping: true,
        ..Default::default()
    };
    st.push_log("[INFO] JourneyMap WebMap test session started");

    st.player.pos_x = 12.5;
    st.player.pos_y = 68.0;
    st.player.pos_z = -4.25;
    st.player.heading = 90.0;

    st.mobs.insert(
        "mob-1".into(),
        EntityDto {
            entity_id: "mob-1".into(),
            pos_x: 20.0,
            pos_y: 65.0,
            pos_z: 10.0,
            heading: 180.0,
            biome: "minecraft:plains".into(),
            dimension: "minecraft:overworld".into(),
            hostile: true,
            disabled: false,
            icon_location: "minecraft:textures/entity_icon/creeper/creeper.png".into(),
            username: None,
            serialized_custom_name: None,
            serialized_tooltips: None,
        },
    );

    let wp = WaypointDto::new(
        "wp-base",
        "Base",
        "Normal",
        0x33AAFF,
        [12, 68, -4],
        "minecraft:overworld",
    );
    st.waypoints.insert(wp.guid.clone(), wp);

    st.polygons.push(PolygonDto {
        fill_color: "#22AA44".into(),
        fill_opacity: 0.3,
        stroke_color: "#115522".into(),
        stroke_opacity: 0.9,
        stroke_width: 2.0,
        image_location: "".into(),
        texture_position_x: 0.0,
        texture_position_y: 0.0,
        texture_scale_x: 1.0,
        texture_scale_y: 1.0,
        font_color: "#FFFFFF".into(),
        label: "Spawn Claim".into(),
        holes: vec![],
        points: vec![
            BlockPosDto { x: 0, y: 64, z: 0 },
            BlockPosDto { x: 16, y: 64, z: 0 },
            BlockPosDto { x: 16, y: 64, z: 16 },
        ],
    });

    for z in 0..16 {
        for x in 0..16 {
            st.tiles.upsert_surface(
                "minecraft:overworld",
                SurfaceColumn {
                    x,
                    z,
                    y: 65,
                    block_id: "minecraft:grass_block".into(),
                    biome_id: "minecraft:plains".into(),
                    tint_rgb: None,
                    water_depth: 0,
                    sky_light: 15,
                    block_light: 0,
                },
                1234,
            );
            st.tiles.upsert_cave(
                "minecraft:overworld",
                4,
                CaveColumn {
                    x,
                    z,
                    y: 64,
                    block_id: "minecraft:stone".into(),
                    block_light: 10,
                },
                1234,
            );
        }
    }

    Arc::new(RwLock::new(st))
}

#[test]
fn all_routes_and_static_assets_match_contract() {
    assert_eq!(WebMapServer::version(), WEBMAP_SERVICE_VERSION);
    let state = populated_state();
    let mut srv = WebMapServer::start(
        ServerConfig {
            port: 0,
            ..Default::default()
        },
        Arc::clone(&state),
    )
    .unwrap();
    let port = srv.port();

    // 1. Static assets
    let (s, h, body) = http_get(port, "/");
    assert_eq!(s, 200);
    assert!(h.to_ascii_lowercase().contains("access-control-allow-origin: *"));
    assert!(h.to_ascii_lowercase().contains("cache-control: no-cache"));
    assert!(String::from_utf8_lossy(&body).contains("<title>JourneyMap</title>"));

    let (s, _, body) = http_get(port, "/bundled/bundle.js");
    assert_eq!(s, 200);
    assert!(body.len() > 100_000);

    let (s, _, _) = http_get(port, "/bundled/main.css");
    assert_eq!(s, 200);

    // 2. /status
    let (s, _, body) = http_get(port, "/status");
    assert_eq!(s, 200);
    let v: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(v["status"], "ready");
    assert_eq!(v["mapType"], "day");

    // 3. /data/{type}
    let (s, _, body) = http_get(port, "/data/all");
    assert_eq!(s, 400);
    assert_eq!(
        String::from_utf8_lossy(&body),
        "Data type 'all' requires 'images.since' parameter."
    );

    let (s, _, body) = http_get(port, "/data/all?images.since=0");
    assert_eq!(s, 200);
    let all: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(all["images"]["regions"], serde_json::json!([[0, 0]]));
    assert_eq!(all["waypoints"]["wp-base"]["name"], "Base");

    let (s, _, body) = http_get(port, "/data/bogus");
    assert_eq!(s, 400);
    assert_eq!(String::from_utf8_lossy(&body), "Unknown data type 'bogus'");

    for dt in ["ambient", "animals", "mobs", "images?images.since=0", "player", "players", "world", "villagers", "waypoints"] {
        let (s, _, _) = http_get(port, &format!("/data/{dt}"));
        assert_eq!(s, 200, "failed /data/{dt}");
    }

    // 4. /tiles/tile.png
    let (s, _, body) = http_get(
        port,
        "/tiles/tile.png?x=0&z=0&y=4&dimension=minecraft:overworld&mapTypeString=day&zoom=0",
    );
    assert_eq!(s, 200);
    assert_eq!(&body[..8], b"\x89PNG\r\n\x1a\n");

    let (s, _, body) = http_get(port, "/tiles/tile.png?mapTypeString=invalid");
    assert_eq!(s, 400);
    assert_eq!(String::from_utf8_lossy(&body), "Invalid map type: invalid");

    // 5. /polygons, /waypoint/{id}/icon, /skin/{uuid}, /resources, /logs, /action/*
    let (s, _, body) = http_get(port, "/polygons");
    assert_eq!(s, 200);
    let polys: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(polys[0]["label"], "Spawn Claim");

    let (s, _, body) = http_get(port, "/waypoint/wp-base/icon");
    assert_eq!(s, 200);
    assert_eq!(&body[..8], b"\x89PNG\r\n\x1a\n");

    let (s, _, body) = http_get(port, "/skin/00000000-0000-0000-0000-000000000000");
    assert_eq!(s, 200);
    assert_eq!(&body[..8], b"\x89PNG\r\n\x1a\n");

    let (s, _, body) = http_get(
        port,
        "/resources?resource=minecraft%3Atextures%2Fentity_icon%2Fcreeper%2Fcreeper.png",
    );
    assert_eq!(s, 200);
    assert_eq!(&body[..8], b"\x89PNG\r\n\x1a\n");

    let (s, h, _) = http_get(port, "/logs");
    assert_eq!(s, 200);
    assert!(h.contains("journeymap.log"));

    let (s, _, body) = http_get(port, "/action/automap?scope=all");
    assert_eq!(s, 200);
    let am: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(am["message"], "automap_started");

    let (s, _, body) = http_get(port, "/action/savemap?dim=minecraft:overworld&mapType=day");
    assert_eq!(s, 200);
    let sm: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert!(sm["filename"].as_str().unwrap().ends_with(".png"));

    srv.stop();
}

#[test]
fn watcher_normalizes_wasm_tick_timestamps_to_host_epoch() {
    use journeymap_webmap_core::RegionSnapshot;
    use journeymap_webmap_server::watcher::sync_once;
    use std::collections::HashMap;
    use std::time::SystemTime;

    let tmp = std::env::temp_dir().join(format!(
        "jm_webmap_watcher_test_{}_{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos())
    ));
    let reg_dir = tmp.join("regions").join("minecraft__overworld");
    std::fs::create_dir_all(&reg_dir).unwrap();

    let snap = RegionSnapshot {
        dimension: "minecraft:overworld".into(),
        region_x: 0,
        region_z: 0,
        updated_ms: 500, // WASM tick timestamp (< 1e12)
        surface_columns: vec![SurfaceColumn {
            x: 1,
            z: 2,
            y: 64,
            block_id: "minecraft:stone".into(),
            biome_id: "minecraft:plains".into(),
            tint_rgb: None,
            water_depth: 0,
            sky_light: 15,
            block_light: 0,
        }],
        slice_y: None,
        cave_columns: vec![],
    };
    std::fs::write(reg_dir.join("0_0.json"), serde_json::to_vec(&snap).unwrap()).unwrap();

    let state = Arc::new(RwLock::new(WebMapState::default()));
    let mut mtimes = HashMap::new();
    sync_once(&tmp, &state, &mut mtimes);

    let guard = state.read().unwrap();
    assert_eq!(
        guard.images_data(1_700_000_000_000).regions,
        vec![[0, 0]]
    );
    drop(guard);
    let _ = std::fs::remove_dir_all(&tmp);
}
