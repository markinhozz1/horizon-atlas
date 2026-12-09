//! HTTP WebMap server implementing 100% route, header, status-code, and asset parity
//! with `journeymap_webmap` (`WebMap.class` and `journeymap_webmap/routes/*.class`).

use crate::assets::AssetLoader;
use journeymap_webmap_core::icons::{
    extract_skin_face_png, render_default_marker_png, render_default_skin_face_png,
    render_entity_resource_png, render_waypoint_icon_png,
};
use journeymap_webmap_core::tile::render::{
    blank_512x512_png, render_tile_png, stitch_world_map_png,
};
use journeymap_webmap_core::{
    AutoMapResponse, DataType, MapTypeName, SaveMapResponse, WebMapState, dimension_slug,
};
use std::collections::HashMap;
use std::io;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
use std::thread::{self, JoinHandle};
use std::time::{SystemTime, UNIX_EPOCH};
use tiny_http::{Header, Method, Request, Response, Server, StatusCode};
use uuid::Uuid;

pub const WEBMAP_SERVICE_VERSION: &str = "1.0.10";
const ALLOWED_RESOURCE_EXTENSIONS: &[&str] = &["png"];

#[derive(Debug, Clone)]
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
    pub assets_root: Option<PathBuf>,
    pub skins_dir: Option<PathBuf>,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            host: "127.0.0.1".to_string(),
            port: 8080,
            assets_root: std::env::var_os("JOURNEYMAP_WEBMAP_ASSETS_ROOT").map(PathBuf::from),
            skins_dir: None,
        }
    }
}

pub struct WebMapServer {
    port: u16,
    stop_flag: Arc<AtomicBool>,
    server: Arc<Server>,
    handle: Option<JoinHandle<()>>,
}

impl WebMapServer {
    /// Binds the configured port, falling back to ephemeral port `0` on bind failure (`WebMap.findPort`).
    pub fn find_available_listener(host: &str, configured_port: u16) -> io::Result<(TcpListener, u16)> {
        let primary = format!("{host}:{configured_port}");
        match TcpListener::bind(&primary) {
            Ok(listener) => {
                let actual = listener.local_addr()?.port();
                Ok((listener, actual))
            }
            Err(_) => {
                let fallback = format!("{host}:0");
                let listener = TcpListener::bind(&fallback)?;
                let actual = listener.local_addr()?.port();
                Ok((listener, actual))
            }
        }
    }

    pub fn start(config: ServerConfig, state: Arc<RwLock<WebMapState>>) -> io::Result<Self> {
        let (listener, actual_port) = Self::find_available_listener(&config.host, config.port)?;
        let server = Arc::new(
            Server::from_listener(listener, None)
                .map_err(|e| io::Error::other(format!("Failed to start tiny_http server: {e}")))?,
        );
        let assets = AssetLoader::new(config.assets_root.clone());
        let skins_dir = config.skins_dir.clone();
        let stop_flag = Arc::new(AtomicBool::new(false));
        let stop_clone = Arc::clone(&stop_flag);
        let server_clone = Arc::clone(&server);
        let state_clone = Arc::clone(&state);

        let handle = thread::Builder::new()
            .name("jm-webmap-http".to_string())
            .spawn(move || {
                while !stop_clone.load(Ordering::Relaxed) {
                    match server_clone.recv() {
                        Ok(req) => {
                            if stop_clone.load(Ordering::Relaxed) {
                                break;
                            }
                            handle_request(req, &state_clone, &assets, skins_dir.as_deref());
                        }
                        Err(_) => break,
                    }
                }
            })?;

        if let Ok(mut guard) = state.write() {
            guard.push_log(format!(
                "[INFO] WebMap is now listening on http://{}:{actual_port}",
                config.host
            ));
        }

        Ok(Self {
            port: actual_port,
            stop_flag,
            server,
            handle: Some(handle),
        })
    }

    #[must_use]
    pub const fn port(&self) -> u16 {
        self.port
    }

    #[must_use]
    pub const fn version() -> &'static str {
        WEBMAP_SERVICE_VERSION
    }

    pub fn stop(&mut self) {
        self.stop_flag.store(true, Ordering::Relaxed);
        self.server.unblock();
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

impl Drop for WebMapServer {
    fn drop(&mut self) {
        self.stop();
    }
}

fn common_headers(content_type: &str) -> Vec<Header> {
    let mut headers = Vec::with_capacity(3);
    if let Ok(h) = Header::from_bytes("Access-Control-Allow-Origin", "*") {
        headers.push(h);
    }
    if let Ok(h) = Header::from_bytes("Cache-Control", "no-cache") {
        headers.push(h);
    }
    if let Ok(h) = Header::from_bytes("Content-Type", content_type) {
        headers.push(h);
    }
    headers
}

fn respond_bytes(req: Request, status: u16, content_type: &str, body: Vec<u8>, extra: Vec<Header>) {
    let mut resp = Response::from_data(body).with_status_code(StatusCode(status));
    for h in common_headers(content_type) {
        resp.add_header(h);
    }
    for h in extra {
        resp.add_header(h);
    }
    let _ = req.respond(resp);
}

fn respond_text(req: Request, status: u16, body: impl Into<String>) {
    respond_bytes(req, status, "text/plain; charset=utf-8", body.into().into_bytes(), Vec::new());
}

fn respond_json<T: serde::Serialize>(req: Request, status: u16, value: &T) {
    match serde_json::to_vec_pretty(value) {
        Ok(bytes) => respond_bytes(req, status, "application/json; charset=utf-8", bytes, Vec::new()),
        Err(e) => respond_text(req, 500, format!("JSON serialization error: {e}")),
    }
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2]))
        {
            out.push((hi << 4) | lo);
            i += 3;
            continue;
        }
        if bytes[i] == b'+' {
            out.push(b' ');
        } else {
            out.push(bytes[i]);
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

const fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn split_path_query(raw_url: &str) -> (&str, HashMap<String, String>) {
    let (path, query) = match raw_url.split_once('?') {
        Some((p, q)) => (p, Some(q)),
        None => (raw_url, None),
    };
    let mut params = HashMap::new();
    if let Some(q) = query {
        for pair in q.split('&') {
            if pair.is_empty() {
                continue;
            }
            let (k, v) = match pair.split_once('=') {
                Some((k, v)) => (percent_decode(k), percent_decode(v)),
                None => (percent_decode(pair), String::new()),
            };
            params.insert(k, v);
        }
    }
    (path, params)
}

fn handle_request(
    req: Request,
    state: &Arc<RwLock<WebMapState>>,
    assets: &AssetLoader,
    skins_dir: Option<&Path>,
) {
    if req.method() == &Method::Options {
        respond_bytes(req, 204, "text/plain; charset=utf-8", Vec::new(), Vec::new());
        return;
    }

    let raw_url = req.url().to_string();
    let (path, query) = split_path_query(&raw_url);

    if path == "/status" {
        handle_status(req, state);
    } else if let Some(data_type) = path.strip_prefix("/data/") {
        handle_data(req, state, &percent_decode(data_type), &query);
    } else if path == "/tiles/tile.png" {
        handle_tiles(req, state, &query);
    } else if path == "/polygons" {
        handle_polygons(req, state);
    } else if let Some(rest) = path.strip_prefix("/waypoint/")
        && let Some(id) = rest.strip_suffix("/icon")
    {
        handle_waypoint_icon(req, state, &percent_decode(id));
    } else if let Some(uuid_str) = path.strip_prefix("/skin/") {
        handle_skin(req, &percent_decode(uuid_str), skins_dir);
    } else if path == "/resources" {
        handle_resources(req, state, assets, &query);
    } else if path == "/logs" {
        handle_logs(req, state);
    } else if let Some(action_type) = path.strip_prefix("/action/") {
        handle_action(req, state, &percent_decode(action_type), &query);
    } else if let Some((bytes, mime)) = assets.read_asset(path) {
        respond_bytes(req, 200, mime, bytes, Vec::new());
    } else {
        respond_text(req, 404, format!("Not found: {path}"));
    }
}

fn handle_status(req: Request, state: &Arc<RwLock<WebMapState>>) {
    let status = state
        .read()
        .map(|g| g.status_response())
        .unwrap_or_else(|_| {
            journeymap_webmap_core::StatusResponse::build(
                false,
                false,
                MapTypeName::Day,
                Default::default(),
            )
        });
    respond_json(req, 200, &status);
}

fn handle_data(
    req: Request,
    state: &Arc<RwLock<WebMapState>>,
    type_str: &str,
    query: &HashMap<String, String>,
) {
    let images_since_raw = query.get("images.since").map(String::as_str);
    let Ok(dtype) = DataType::from_str(type_str) else {
        respond_text(req, 400, format!("Unknown data type '{type_str}'"));
        return;
    };

    if dtype.requires_images_since() && images_since_raw.is_none() {
        respond_text(
            req,
            400,
            format!("Data type '{type_str}' requires 'images.since' parameter."),
        );
        return;
    }

    let since: u64 = match images_since_raw {
        Some(raw) => match raw.parse::<i64>() {
            Ok(v) => v.max(0) as u64,
            Err(_) => {
                respond_text(req, 400, format!("Invalid 'images.since' value '{raw}'"));
                return;
            }
        },
        None => 0,
    };

    let Ok(guard) = state.read() else {
        respond_text(req, 500, "State lock poisoned");
        return;
    };

    match dtype {
        DataType::All => respond_json(req, 200, &guard.all_data(since)),
        DataType::Ambient => respond_json(req, 200, &guard.ambient),
        DataType::Animals => respond_json(req, 200, &guard.animals),
        DataType::Mobs => respond_json(req, 200, &guard.mobs),
        DataType::Images => respond_json(req, 200, &guard.images_data(since)),
        DataType::Player => respond_json(req, 200, &guard.player),
        DataType::Players => respond_json(req, 200, &guard.players),
        DataType::World => respond_json(req, 200, &guard.world),
        DataType::Villagers => respond_json(req, 200, &guard.villagers),
        DataType::Waypoints => respond_json(req, 200, &guard.waypoints),
    }
}

fn handle_tiles(
    req: Request,
    state: &Arc<RwLock<WebMapState>>,
    query: &HashMap<String, String>,
) {
    let x = query
        .get("x")
        .and_then(|v| v.parse::<i32>().ok())
        .unwrap_or(0);
    let mut y = query
        .get("y")
        .and_then(|v| v.parse::<i32>().ok())
        .unwrap_or(0);
    let z = query
        .get("z")
        .and_then(|v| v.parse::<i32>().ok())
        .unwrap_or(0);
    let dimension = query
        .get("dimension")
        .cloned()
        .unwrap_or_else(|| "minecraft:overworld".to_string());
    let map_type_str = query
        .get("mapTypeString")
        .map(String::as_str)
        .unwrap_or("day");
    let zoom = query
        .get("zoom")
        .and_then(|v| v.parse::<i32>().ok())
        .unwrap_or(0);

    let Ok(guard) = state.read() else {
        respond_text(req, 500, "State lock poisoned");
        return;
    };

    if !guard.world_loaded {
        respond_text(req, 400, "World not loaded");
        return;
    }
    if !guard.is_mapping {
        respond_text(req, 400, "JourneyMap is still starting");
        return;
    }
    if let Some(dir) = &guard.world_dir
        && !dir.is_dir()
    {
        respond_text(req, 404, "World not found");
        return;
    }

    let Ok(map_type) = MapTypeName::from_str(map_type_str) else {
        respond_text(req, 400, format!("Invalid map type: {map_type_str}"));
        return;
    };

    if map_type != MapTypeName::Underground {
        y = 0;
    }

    if map_type.is_underground() && guard.world.is_hardcore_and_multiplayer() {
        respond_bytes(req, 200, "image/png", blank_512x512_png(), Vec::new());
        return;
    }

    let png_bytes = render_tile_png(
        &guard.tiles,
        &dimension,
        map_type,
        y,
        x,
        z,
        zoom,
        guard.show_grid,
    );
    respond_bytes(req, 200, "image/png", png_bytes, Vec::new());
}

fn handle_polygons(req: Request, state: &Arc<RwLock<WebMapState>>) {
    let polygons = state
        .read()
        .map(|g| g.polygons.clone())
        .unwrap_or_default();
    respond_json(req, 200, &polygons);
}

fn handle_waypoint_icon(req: Request, state: &Arc<RwLock<WebMapState>>, id: &str) {
    let (rgb, is_death) = state
        .read()
        .ok()
        .and_then(|g| {
            g.waypoints
                .get(id)
                .map(|wp| (wp.color, wp.r#type == "Death"))
        })
        .unwrap_or((0x33AAFF, false));
    let bytes = render_waypoint_icon_png(rgb, is_death);
    respond_bytes(req, 200, "image/png", bytes, Vec::new());
}

fn handle_skin(req: Request, uuid_str: &str, skins_dir: Option<&Path>) {
    if Uuid::parse_str(uuid_str).is_err() {
        // Skin.class parses UUID; invalid UUID returns 24x24 blank/fallback safely.
        respond_bytes(
            req,
            200,
            "image/png",
            render_default_skin_face_png(uuid_str),
            Vec::new(),
        );
        return;
    }

    if let Some(dir) = skins_dir {
        let hex_no_dash = uuid_str.replace('-', "");
        let candidates = [
            dir.join(format!("{uuid_str}.png")),
            dir.join(format!("{hex_no_dash}.png")),
            dir.join(&hex_no_dash[..2.min(hex_no_dash.len())]).join(&hex_no_dash),
        ];
        for cand in candidates {
            if cand.is_file()
                && let Ok(bytes) = std::fs::read(&cand)
                && let Ok(face) = extract_skin_face_png(&bytes)
            {
                respond_bytes(req, 200, "image/png", face, Vec::new());
                return;
            }
        }
    }

    respond_bytes(
        req,
        200,
        "image/png",
        render_default_skin_face_png(uuid_str),
        Vec::new(),
    );
}

fn handle_resources(
    req: Request,
    state: &Arc<RwLock<WebMapState>>,
    assets: &AssetLoader,
    query: &HashMap<String, String>,
) {
    let resource = query.get("resource").map(String::as_str);
    let ready = state
        .read()
        .map(|g| g.world_loaded && g.is_mapping)
        .unwrap_or(false);

    if !ready || resource.is_none() || resource == Some("undefined") {
        respond_text(req, 200, "");
        return;
    }

    let resource = resource.unwrap_or_default();
    let mut ext = resource
        .rsplit_once('.')
        .map(|(_, e)| e)
        .unwrap_or("png");
    if let Some((left, _)) = ext.split_once(':') {
        ext = left;
    }

    if !ALLOWED_RESOURCE_EXTENSIONS.contains(&ext) {
        let fallback = assets
            .read_asset("img/waypoint.png")
            .map(|(b, _)| b)
            .unwrap_or_else(render_default_marker_png);
        respond_bytes(req, 404, "image/png", fallback, Vec::new());
        return;
    }

    // Check embedded/local web assets if resource maps into `img/...`
    if let Some((_, rel)) = resource.split_once(':')
        && let Some((bytes, _)) = assets.read_asset(rel.trim_start_matches('/'))
    {
        respond_bytes(req, 200, &format!("image/{ext}"), bytes, Vec::new());
        return;
    }

    let png_bytes = render_entity_resource_png(resource);
    respond_bytes(req, 200, &format!("image/{ext}"), png_bytes, Vec::new());
}

fn handle_logs(req: Request, state: &Arc<RwLock<WebMapState>>) {
    let Ok(guard) = state.read() else {
        respond_text(req, 500, "State lock poisoned");
        return;
    };

    let bytes = if let Some(path) = &guard.log_file
        && path.is_file()
        && let Ok(data) = std::fs::read(path)
    {
        data
    } else if !guard.logs.is_empty() {
        guard.render_logs_text().into_bytes()
    } else {
        let missing = guard
            .log_file
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "journeymap.log".to_string());
        respond_text(req, 404, format!("Not found:{missing}"));
        return;
    };

    let mut extra = Vec::new();
    if let Ok(h) = Header::from_bytes("Content-Disposition", "inline; filename=\"journeymap.log\"") {
        extra.push(h);
    }
    respond_bytes(req, 200, "text/plain; charset=utf-8", bytes, extra);
}

fn handle_action(
    req: Request,
    state: &Arc<RwLock<WebMapState>>,
    action_type: &str,
    query: &HashMap<String, String>,
) {
    let Ok(mut guard) = state.write() else {
        respond_text(req, 500, "State lock poisoned");
        return;
    };

    if !guard.world_loaded {
        respond_text(req, 400, "World not loaded");
        return;
    }
    if !guard.is_mapping {
        respond_text(req, 400, "JourneyMap is still starting");
        return;
    }

    match action_type {
        "automap" => {
            let scope = query.get("scope").map(String::as_str);
            let msg = guard.handle_automap(scope);
            respond_json(
                req,
                200,
                &AutoMapResponse {
                    message: msg.to_string(),
                },
            );
        }
        "savemap" => {
            let dim = query
                .get("dim")
                .cloned()
                .unwrap_or_else(|| "minecraft:overworld".to_string());
            let map_type_str = query.get("mapType").map(String::as_str).unwrap_or("day");
            let Ok(map_type) = MapTypeName::from_str(map_type_str) else {
                respond_text(req, 400, format!("Invalid map type '{map_type_str}'"));
                return;
            };
            let depth = if map_type == MapTypeName::Underground {
                query
                    .get("depth")
                    .and_then(|v| v.parse::<i32>().ok())
                    .unwrap_or(0)
            } else {
                0
            };

            if map_type.is_underground() && guard.world.hardcore {
                respond_text(req, 400, "Cave mapping is not allowed on hardcore servers");
                return;
            }

            let png_bytes = match stitch_world_map_png(
                &guard.tiles,
                &dim,
                map_type,
                depth,
                guard.show_grid,
            ) {
                Ok(b) => b,
                Err(err) => {
                    respond_text(req, 400, err);
                    return;
                }
            };

            let ts = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let filename = format!(
                "{}_{}_{}_{}.png",
                dimension_slug(&guard.world.name),
                dimension_slug(&dim),
                map_type.as_str(),
                ts
            );
            if let Some(dir) = &guard.world_dir {
                let screenshots = dir.join("screenshots");
                let _ = std::fs::create_dir_all(&screenshots);
                let _ = std::fs::write(screenshots.join(&filename), &png_bytes);
            }
            respond_json(req, 200, &SaveMapResponse { filename });
        }
        other => {
            respond_text(req, 400, format!("Unknown action type '{other}'"));
        }
    }
}
