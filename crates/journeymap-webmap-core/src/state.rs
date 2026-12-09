//! Thread-safe `WebMapState` holding live world, entity, waypoint, polygon, log, and tile state.

use crate::dto::{
    AllDataResponse, EntityDto, ImagesData, PendingAction, PolygonDto, RegionSnapshot,
    SnapshotEnvelope, WaypointDto, WorldData,
};
use crate::status::{AllowedMapTypes, MapTypeName, StatusResponse};
use crate::tile::TileStore;
use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::str::FromStr;

const MAX_LOG_LINES: usize = 500;

/// Exact `/data/{type}` variants from `Data.class` (`dataGet`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataType {
    All,
    Ambient,
    Animals,
    Mobs,
    Images,
    Player,
    Players,
    World,
    Villagers,
    Waypoints,
}

impl DataType {
    #[must_use]
    pub const fn requires_images_since(self) -> bool {
        matches!(self, Self::All | Self::Images)
    }
}

impl FromStr for DataType {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "all" => Ok(Self::All),
            "ambient" => Ok(Self::Ambient),
            "animals" => Ok(Self::Animals),
            "mobs" => Ok(Self::Mobs),
            "images" => Ok(Self::Images),
            "player" => Ok(Self::Player),
            "players" => Ok(Self::Players),
            "world" => Ok(Self::World),
            "villagers" => Ok(Self::Villagers),
            "waypoints" => Ok(Self::Waypoints),
            other => Err(other.to_string()),
        }
    }
}

/// Complete live state backing the HTTP WebMap routes.
#[derive(Debug, Clone)]
pub struct WebMapState {
    pub world_loaded: bool,
    pub is_mapping: bool,
    pub world_dir: Option<PathBuf>,
    pub log_file: Option<PathBuf>,
    pub current_map_type: MapTypeName,
    pub allowed_map_types: AllowedMapTypes,
    pub show_grid: bool,
    pub automap_running: bool,
    pub world: WorldData,
    pub player: EntityDto,
    pub ambient: BTreeMap<String, EntityDto>,
    pub animals: BTreeMap<String, EntityDto>,
    pub mobs: BTreeMap<String, EntityDto>,
    pub players: BTreeMap<String, EntityDto>,
    pub villagers: BTreeMap<String, EntityDto>,
    pub waypoints: BTreeMap<String, WaypointDto>,
    pub polygons: Vec<PolygonDto>,
    pub tiles: TileStore,
    pub logs: VecDeque<String>,
    pub pending_actions: Vec<PendingAction>,
    pub next_action_id: u64,
}

impl Default for WebMapState {
    fn default() -> Self {
        Self {
            world_loaded: false,
            is_mapping: false,
            world_dir: None,
            log_file: None,
            current_map_type: MapTypeName::Day,
            allowed_map_types: AllowedMapTypes::default(),
            show_grid: false,
            automap_running: false,
            world: WorldData::default(),
            player: EntityDto::default(),
            ambient: BTreeMap::new(),
            animals: BTreeMap::new(),
            mobs: BTreeMap::new(),
            players: BTreeMap::new(),
            villagers: BTreeMap::new(),
            waypoints: BTreeMap::new(),
            polygons: Vec::new(),
            tiles: TileStore::new(),
            logs: VecDeque::new(),
            pending_actions: Vec::new(),
            next_action_id: 1,
        }
    }
}

impl WebMapState {
    #[must_use]
    pub fn status_response(&self) -> StatusResponse {
        StatusResponse::build(
            self.world_loaded,
            self.is_mapping,
            self.current_map_type,
            self.allowed_map_types,
        )
    }

    #[must_use]
    pub fn images_data(&self, since: u64) -> ImagesData {
        ImagesData {
            since,
            regions: self.tiles.regions_since(&self.world.dimension, since),
        }
    }

    #[must_use]
    pub fn all_data(&self, since: u64) -> AllDataResponse {
        AllDataResponse {
            world: self.world.clone(),
            player: self.player.clone(),
            waypoints: self.waypoints.clone(),
            images: self.images_data(since),
            ambient: self.ambient.clone(),
            animals: self.animals.clone(),
            mobs: self.mobs.clone(),
            players: self.players.clone(),
            villagers: self.villagers.clone(),
        }
    }

    pub fn push_log(&mut self, line: impl Into<String>) {
        if self.logs.len() >= MAX_LOG_LINES {
            self.logs.pop_front();
        }
        self.logs.push_back(line.into());
    }

    #[must_use]
    pub fn render_logs_text(&self) -> String {
        self.logs.iter().cloned().collect::<Vec<_>>().join("\n")
    }

    pub fn apply_snapshot(&mut self, env: SnapshotEnvelope) {
        self.world_loaded = env.world_loaded;
        self.is_mapping = env.is_mapping;
        self.current_map_type = env.current_map_type;
        self.allowed_map_types = env.allowed_map_types;
        self.show_grid = env.show_grid;
        self.automap_running = env.automap_running;
        self.world = env.world;
        self.player = env.player;
        self.ambient = env.ambient;
        self.animals = env.animals;
        self.mobs = env.mobs;
        self.players = env.players;
        self.villagers = env.villagers;
        self.waypoints = env.waypoints;
        self.polygons = env.polygons;
    }

    pub fn apply_region_snapshot(&mut self, snap: RegionSnapshot) {
        self.tiles.apply_region_snapshot(snap);
    }

    /// Executes `Action.autoMap` state transition, returning the exact message string from `Action.class`.
    pub fn handle_automap(&mut self, scope: Option<&str>) -> &'static str {
        let scope = scope.unwrap_or("stop");
        if scope == "stop" && self.automap_running {
            self.automap_running = false;
            let id = self.next_action_id;
            self.next_action_id += 1;
            self.pending_actions.push(PendingAction {
                id,
                kind: "automap".to_string(),
                scope: Some("stop".to_string()),
                dimension: None,
                map_type: None,
                depth: None,
            });
            "automap_complete"
        } else if !self.automap_running {
            self.automap_running = true;
            let id = self.next_action_id;
            self.next_action_id += 1;
            self.pending_actions.push(PendingAction {
                id,
                kind: "automap".to_string(),
                scope: Some(scope.to_string()),
                dimension: None,
                map_type: None,
                depth: None,
            });
            "automap_started"
        } else {
            "automap_already_started"
        }
    }
}
