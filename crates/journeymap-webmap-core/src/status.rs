//! Status, map-type enums, and `/status` payload matching `WebmapStatus.class` and `Status.class`.

use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

/// Exact status string values from `journeymap_webmap.WebmapStatus`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WebmapStatus {
    Ready,
    Disabled,
    NoWorld,
    Starting,
}

impl WebmapStatus {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ready => "ready",
            Self::Disabled => "disabled",
            Self::NoWorld => "no_world",
            Self::Starting => "starting",
        }
    }
}

impl fmt::Display for WebmapStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Exact `journeymap.client.model.map.MapType$Name` values used across `/status`, `/tiles/tile.png`, and `/action/savemap`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MapTypeName {
    Day,
    Night,
    Topo,
    Underground,
}

impl MapTypeName {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Day => "day",
            Self::Night => "night",
            Self::Topo => "topo",
            Self::Underground => "underground",
        }
    }

    #[must_use]
    pub const fn is_underground(self) -> bool {
        matches!(self, Self::Underground)
    }
}

impl fmt::Display for MapTypeName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for MapTypeName {
    type Err = String;

    /// Strict case-sensitive match like Java `MapType$Name.valueOf`.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "day" => Ok(Self::Day),
            "night" => Ok(Self::Night),
            "topo" => Ok(Self::Topo),
            "underground" => Ok(Self::Underground),
            other => Err(other.to_string()),
        }
    }
}

/// Exact `allowedMapTypes` object returned by `Status.statusGet`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AllowedMapTypes {
    pub cave: bool,
    pub surface: bool,
    pub topo: bool,
}

impl Default for AllowedMapTypes {
    fn default() -> Self {
        Self {
            cave: true,
            surface: true,
            topo: true,
        }
    }
}

impl AllowedMapTypes {
    #[must_use]
    pub const fn any_allowed(self) -> bool {
        self.cave || self.surface || self.topo
    }
}

/// JSON body returned by `GET /status`, matching `Status.statusGet` bytecode.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusResponse {
    pub status: WebmapStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub map_type: Option<MapTypeName>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub allowed_map_types: Option<AllowedMapTypes>,
}

impl StatusResponse {
    /// Builds a `StatusResponse` reproducing `Status.statusGet` branch logic:
    /// - `!world_loaded` => `{ status: "no_world" }`
    /// - `!is_mapping` => `{ status: "starting" }`
    /// - otherwise includes `mapType` and `allowedMapTypes`, and downgrades `status` to `"disabled"`
    ///   if none of `cave`, `surface`, or `topo` is allowed.
    #[must_use]
    pub fn build(
        world_loaded: bool,
        is_mapping: bool,
        map_type: MapTypeName,
        allowed: AllowedMapTypes,
    ) -> Self {
        if !world_loaded {
            return Self {
                status: WebmapStatus::NoWorld,
                map_type: None,
                allowed_map_types: None,
            };
        }
        if !is_mapping {
            return Self {
                status: WebmapStatus::Starting,
                map_type: None,
                allowed_map_types: None,
            };
        }
        let status = if allowed.any_allowed() {
            WebmapStatus::Ready
        } else {
            WebmapStatus::Disabled
        };
        Self {
            status,
            map_type: Some(map_type),
            allowed_map_types: Some(allowed),
        }
    }
}
