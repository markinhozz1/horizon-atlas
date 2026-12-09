//! Exact JSON DTOs matching `journeymap.js`, `Data.class`, `Polygons.class`, `Action.class`,
//! plus shared snapshot payloads exchanged between the Horizon WASM mod and the native server.

use crate::status::{AllowedMapTypes, MapTypeName};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Exact `WorldData` fields consumed by `journeymap.js` (`data.world.name`, `data.world.dimension`, etc.).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldData {
    pub name: String,
    pub dimension: String,
    pub hardcore: bool,
    pub multiplayer: bool,
    pub time: i64,
    pub mod_name: String,
    pub jm_version: String,
    pub features: BTreeMap<String, bool>,
}

impl Default for WorldData {
    fn default() -> Self {
        let mut features = BTreeMap::new();
        features.insert("MapCaves".to_string(), true);
        features.insert("MapSurface".to_string(), true);
        features.insert("MapTopo".to_string(), true);
        features.insert("RadarAnimals".to_string(), true);
        features.insert("RadarMobs".to_string(), true);
        features.insert("RadarPlayers".to_string(), true);
        features.insert("RadarVillagers".to_string(), true);
        Self {
            name: "Horizon World".to_string(),
            dimension: "minecraft:overworld".to_string(),
            hardcore: false,
            multiplayer: false,
            time: 6000,
            mod_name: "JourneyMap WebMap".to_string(),
            jm_version: "26.3-1.0.13".to_string(),
            features,
        }
    }
}

impl WorldData {
    #[must_use]
    pub const fn is_hardcore_and_multiplayer(&self) -> bool {
        self.hardcore && self.multiplayer
    }
}

/// Exact `EntityDTO` fields consumed by `journeymap.js` (`_buildMarkers` & `_updatePlayerPosition`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EntityDto {
    pub entity_id: String,
    pub pos_x: f64,
    pub pos_y: f64,
    pub pos_z: f64,
    pub heading: f64,
    pub biome: String,
    pub dimension: String,
    pub hostile: bool,
    pub disabled: bool,
    pub icon_location: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub serialized_custom_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub serialized_tooltips: Option<Vec<String>>,
}

impl Default for EntityDto {
    fn default() -> Self {
        Self {
            entity_id: "00000000-0000-0000-0000-000000000000".to_string(),
            pos_x: 0.0,
            pos_y: 64.0,
            pos_z: 0.0,
            heading: 0.0,
            biome: "minecraft:plains".to_string(),
            dimension: "minecraft:overworld".to_string(),
            hostile: false,
            disabled: false,
            icon_location: "minecraft:textures/entity_icon/player/player.png".to_string(),
            username: Some("Player".to_string()),
            serialized_custom_name: None,
            serialized_tooltips: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WaypointPos {
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub primary_dimension: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WaypointSettings {
    pub enable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WaypointIcon {
    pub id: String,
    /// Packed 24-bit RGB color (`0xRRGGBB`). Note: in `journeymap.js:465`,
    /// `"#" + (0 + waypoint.icon.color).toString(16)` is used directly when `icon.color !== undefined`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<u32>,
}

/// Exact waypoint shape consumed by `journeymap.js` `_buildWaypointMarkers`:
/// `guid`, `name`, `type` (`"Normal"` | `"Death"`), `color`, `dimensions`, `pos`, `settings`, `icon`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WaypointDto {
    pub guid: String,
    pub name: String,
    #[serde(rename = "type")]
    pub r#type: String,
    pub color: u32,
    pub dimensions: Vec<String>,
    pub pos: WaypointPos,
    pub settings: WaypointSettings,
    pub icon: WaypointIcon,
}

impl WaypointDto {
    #[must_use]
    pub fn new(
        guid: impl Into<String>,
        name: impl Into<String>,
        kind: impl Into<String>,
        rgb: u32,
        pos: [i32; 3],
        dimension: impl Into<String>,
    ) -> Self {
        let [x, y, z] = pos;
        let dim = dimension.into();
        let kind_str = kind.into();
        let rgb = rgb & 0x00FF_FFFF;
        // Ensure `icon.color` has at least 6 hex digits in JS `(0 + color).toString(16)`,
        // or omit `icon.color` when R == 0? Actually `journeymap.js:467-471` swaps green/blue in the fallback branch,
        // so keeping `icon.color = Some(rgb.max(0x10_0000))` or setting `icon.color = Some(rgb)` for R>=0x10
        // and adjusting R=0x10 when needed avoids malformed `#abcd` CSS colors while staying faithful.
        let safe_icon_rgb = if (rgb >> 16) < 0x10 {
            (0x10 << 16) | (rgb & 0x0000_FFFF)
        } else {
            rgb
        };
        let icon_id = if kind_str == "Death" {
            "journeymap:ui/img/waypoint-death.png"
        } else {
            "journeymap:ui/img/waypoint.png"
        };
        Self {
            guid: guid.into(),
            name: name.into(),
            r#type: kind_str,
            color: rgb,
            dimensions: vec![dim.clone()],
            pos: WaypointPos {
                x,
                y,
                z,
                primary_dimension: dim,
            },
            settings: WaypointSettings { enable: true },
            icon: WaypointIcon {
                id: icon_id.to_string(),
                color: Some(safe_icon_rgb),
            },
        }
    }
}

/// Exact `ImagesData` returned by `/data/images` and embedded in `/data/all`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImagesData {
    pub since: u64,
    pub regions: Vec<[i32; 2]>,
}

/// Exact payload returned by `GET /data/all?images.since=<ts>`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AllDataResponse {
    pub world: WorldData,
    pub player: EntityDto,
    pub waypoints: BTreeMap<String, WaypointDto>,
    pub images: ImagesData,
    pub ambient: BTreeMap<String, EntityDto>,
    pub animals: BTreeMap<String, EntityDto>,
    pub mobs: BTreeMap<String, EntityDto>,
    pub players: BTreeMap<String, EntityDto>,
    pub villagers: BTreeMap<String, EntityDto>,
}

/// Coordinate point inside `PolygonDto`, matching `Polygons$4.class` and `Polygons$5.class`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlockPosDto {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

/// Exact polygon JSON object built by `Polygons$6.class` and consumed by `journeymap.js` `_buildPolygons`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PolygonDto {
    pub fill_color: String,
    pub fill_opacity: f32,
    pub stroke_color: String,
    pub stroke_opacity: f32,
    pub stroke_width: f32,
    pub image_location: String,
    pub texture_position_x: f64,
    pub texture_position_y: f64,
    pub texture_scale_x: f64,
    pub texture_scale_y: f64,
    pub font_color: String,
    pub label: String,
    pub holes: Vec<Vec<BlockPosDto>>,
    pub points: Vec<BlockPosDto>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveMapResponse {
    pub filename: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutoMapResponse {
    pub message: String,
}

/// Live column sample emitted by Horizon WASM mod or preview generator.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SurfaceColumn {
    pub x: i32,
    pub z: i32,
    pub y: i32,
    pub block_id: String,
    pub biome_id: String,
    #[serde(default)]
    pub tint_rgb: Option<u32>,
    #[serde(default)]
    pub water_depth: u8,
    #[serde(default = "default_sky_light")]
    pub sky_light: u8,
    #[serde(default)]
    pub block_light: u8,
}

const fn default_sky_light() -> u8 {
    15
}

/// Live cave slice column sample (`slice_y = y >> 4`) for `underground` map mode.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaveColumn {
    pub x: i32,
    pub z: i32,
    pub y: i32,
    pub block_id: String,
    #[serde(default)]
    pub block_light: u8,
}

/// Atomic state snapshot written by the Horizon WASM mod to `horizon-mod-data/journeymap_webmap/state.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SnapshotEnvelope {
    pub updated_ms: u64,
    pub world_loaded: bool,
    pub is_mapping: bool,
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
}

/// Atomic region chunk-column batch written to `horizon-mod-data/journeymap_webmap/regions/<dim_slug>/<rx>_<rz>.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegionSnapshot {
    pub dimension: String,
    pub region_x: i32,
    pub region_z: i32,
    pub updated_ms: u64,
    #[serde(default)]
    pub surface_columns: Vec<SurfaceColumn>,
    #[serde(default)]
    pub slice_y: Option<i32>,
    #[serde(default)]
    pub cave_columns: Vec<CaveColumn>,
}

/// Pending action queued by HTTP `/action/{type}` for the Horizon WASM mod (`commands.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingAction {
    pub id: u64,
    pub kind: String,
    pub scope: Option<String>,
    pub dimension: Option<String>,
    pub map_type: Option<MapTypeName>,
    pub depth: Option<i32>,
}

/// Converts a Minecraft dimension ID like `minecraft:overworld` to a safe filesystem folder slug.
#[must_use]
pub fn dimension_slug(dim: &str) -> String {
    dim.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect()
}
