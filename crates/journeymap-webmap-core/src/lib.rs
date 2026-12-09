//! Pure Rust core for JourneyMap WebMap (Horizon 26.3 port).

#![forbid(unsafe_code)]

pub mod dto;
#[cfg(feature = "render")]
pub mod icons;
pub mod mob_icons;
pub mod state;
pub mod status;
pub mod tile;

pub use dto::*;
pub use state::{DataType, WebMapState};
pub use status::{AllowedMapTypes, MapTypeName, StatusResponse, WebmapStatus};
pub use tile::{
    TileChunkBounds, TileStore, apply_biome_tint, base_rgb_for_block, block_to_region,
    block_to_region_local, render_viewport_rgba, sample_map_rgba,
};

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn status_response_matches_java_branches() {
        let no_world = StatusResponse::build(false, false, MapTypeName::Day, AllowedMapTypes::default());
        assert_eq!(no_world.status, WebmapStatus::NoWorld);
        assert!(no_world.map_type.is_none());
        let json = serde_json::to_string(&no_world).unwrap();
        assert_eq!(json, r#"{"status":"no_world"}"#);

        let starting = StatusResponse::build(true, false, MapTypeName::Day, AllowedMapTypes::default());
        assert_eq!(serde_json::to_string(&starting).unwrap(), r#"{"status":"starting"}"#);

        let disabled = StatusResponse::build(
            true,
            true,
            MapTypeName::Day,
            AllowedMapTypes {
                cave: false,
                surface: false,
                topo: false,
            },
        );
        assert_eq!(disabled.status, WebmapStatus::Disabled);
        assert!(disabled.allowed_map_types.is_some());

        let ready = StatusResponse::build(true, true, MapTypeName::Topo, AllowedMapTypes::default());
        assert_eq!(ready.status, WebmapStatus::Ready);
        assert_eq!(ready.map_type, Some(MapTypeName::Topo));
    }

    #[test]
    fn tile_chunk_bounds_match_tiles_class_bytecode() {
        let b0 = TileChunkBounds::from_tile(0, 0, 0).unwrap();
        assert_eq!(b0.scale, 1);
        assert_eq!(b0.chunks_per_tile, 32);
        assert_eq!((b0.start_chunk_x, b0.start_chunk_z), (0, 0));
        assert_eq!((b0.end_chunk_x, b0.end_chunk_z), (31, 31));

        let b1 = TileChunkBounds::from_tile(-1, 2, 1).unwrap();
        assert_eq!(b1.scale, 2);
        assert_eq!(b1.chunks_per_tile, 16);
        assert_eq!((b1.start_chunk_x, b1.start_chunk_z), (-16, 32));
        assert_eq!((b1.end_chunk_x, b1.end_chunk_z), (-1, 47));

        let b2 = TileChunkBounds::from_tile(3, -1, 2).unwrap();
        assert_eq!(b2.scale, 4);
        assert_eq!(b2.chunks_per_tile, 8);
        assert_eq!((b2.start_chunk_x, b2.start_chunk_z), (24, -8));
        assert_eq!((b2.end_chunk_x, b2.end_chunk_z), (31, -1));
    }

    #[test]
    fn region_dirty_tracking_respects_since() {
        let mut store = TileStore::new();
        store.upsert_surface(
            "minecraft:overworld",
            SurfaceColumn {
                x: -1,
                z: -1,
                y: 64,
                block_id: "minecraft:grass_block".into(),
                biome_id: "minecraft:plains".into(),
                tint_rgb: None,
                water_depth: 0,
                sky_light: 15,
                block_light: 0,
            },
            1000,
        );
        store.upsert_surface(
            "minecraft:overworld",
            SurfaceColumn {
                x: 10,
                z: 10,
                y: 70,
                block_id: "minecraft:stone".into(),
                biome_id: "minecraft:plains".into(),
                tint_rgb: None,
                water_depth: 0,
                sky_light: 15,
                block_light: 0,
            },
            2000,
        );
        assert_eq!(store.regions_since("minecraft:overworld", 0), vec![[-1, -1], [0, 0]]);
        assert_eq!(store.regions_since("minecraft:overworld", 1500), vec![[0, 0]]);
        assert!(store.regions_since("minecraft:overworld", 2000).is_empty());
    }

    #[test]
    fn renders_all_four_map_modes_as_512x512_png() {
        let mut store = TileStore::new();
        for z in 0..32 {
            for x in 0..32 {
                store.upsert_surface(
                    "minecraft:overworld",
                    SurfaceColumn {
                        x,
                        z,
                        y: 64 + ((x + z) % 16),
                        block_id: if x < 10 {
                            "minecraft:water".into()
                        } else {
                            "minecraft:grass_block".into()
                        },
                        biome_id: "minecraft:plains".into(),
                        tint_rgb: None,
                        water_depth: if x < 10 { 6 } else { 0 },
                        sky_light: 15,
                        block_light: if x == 16 && z == 16 { 14 } else { 0 },
                    },
                    500,
                );
                store.upsert_cave(
                    "minecraft:overworld",
                    2,
                    CaveColumn {
                        x,
                        z,
                        y: 36,
                        block_id: "minecraft:stone".into(),
                        block_light: 8,
                    },
                    500,
                );
            }
        }

        for mode in [
            MapTypeName::Day,
            MapTypeName::Night,
            MapTypeName::Topo,
            MapTypeName::Underground,
        ] {
            let bytes = tile::render::render_tile_png(
                &store,
                "minecraft:overworld",
                mode,
                2,
                0,
                0,
                0,
                true,
            );
            assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
            let dec = png::Decoder::new(Cursor::new(&bytes));
            let reader = dec.read_info().unwrap();
            assert_eq!(reader.info().width, 512);
            assert_eq!(reader.info().height, 512);
        }

        let stitched =
            tile::render::stitch_world_map_png(&store, "minecraft:overworld", MapTypeName::Day, 0, false)
                .unwrap();
        assert_eq!(&stitched[..8], b"\x89PNG\r\n\x1a\n");
    }

    #[test]
    fn waypoint_and_skin_icons_produce_valid_pngs() {
        let wp = WaypointDto::new(
            "wp-1",
            "Base",
            "Normal",
            0x33AAFF,
            [12, 68, -4],
            "minecraft:overworld",
        );
        assert_eq!(wp.pos.x, 12);
        let wp_normal = icons::render_waypoint_icon_png(0x33AAFF, false);
        assert_eq!(&wp_normal[..8], b"\x89PNG\r\n\x1a\n");
        let wp_death = icons::render_waypoint_icon_png(0xFF0000, true);
        assert_eq!(&wp_death[..8], b"\x89PNG\r\n\x1a\n");

        let default_face = icons::render_default_skin_face_png("00000000-0000-0000-0000-000000000000");
        let dec = png::Decoder::new(Cursor::new(&default_face));
        let info = dec.read_info().unwrap().info().clone();
        assert_eq!((info.width, info.height), (24, 24));

        // Feed a valid 64x64 RGBA skin into extract_skin_face_png
        let skin_rgba = vec![128_u8; 64 * 64 * 4];
        let skin_png = tile::render::encode_rgba_png(64, 64, &skin_rgba).unwrap();
        let cropped = icons::extract_skin_face_png(&skin_png).unwrap();
        let dec2 = png::Decoder::new(Cursor::new(&cropped));
        let info2 = dec2.read_info().unwrap().info().clone();
        assert_eq!((info2.width, info2.height), (24, 24));
    }

    #[test]
    fn renders_viewport_rgba_for_all_map_modes() {
        let mut store = TileStore::new();
        for z in -16..16 {
            for x in -16..16 {
                store.upsert_surface(
                    "minecraft:overworld",
                    SurfaceColumn {
                        x,
                        z,
                        y: 64 + ((x + z).abs() % 8),
                        block_id: if x < 0 {
                            "minecraft:water".into()
                        } else {
                            "minecraft:grass_block".into()
                        },
                        biome_id: "minecraft:plains".into(),
                        tint_rgb: None,
                        water_depth: if x < 0 { 5 } else { 0 },
                        sky_light: 15,
                        block_light: 8,
                    },
                    100,
                );
                store.upsert_cave(
                    "minecraft:overworld",
                    4,
                    CaveColumn {
                        x,
                        z,
                        y: 66,
                        block_id: "minecraft:stone".into(),
                        block_light: 12,
                    },
                    100,
                );
            }
        }

        for mode in [
            MapTypeName::Day,
            MapTypeName::Night,
            MapTypeName::Topo,
            MapTypeName::Underground,
        ] {
            for grid in [false, true] {
                let buf = render_viewport_rgba(
                    &store,
                    "minecraft:overworld",
                    mode,
                    4,
                    0.0,
                    0.0,
                    1.0,
                    64,
                    48,
                    grid,
                );
                assert_eq!(buf.len(), 64 * 48 * 4);
                assert!(buf
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .any(|px| *px != [18, 22, 28, 255] && *px != [22, 27, 34, 255]));
            }
        }
    }

    #[test]
    fn mob_icons_resolve_and_render_sheet() {
        let creeper = mob_icons::resolve_mob_icon_index("minecraft:creeper", true);
        let pig = mob_icons::resolve_mob_icon_index("minecraft:textures/entity_icon/pig/pig.png", false);
        let zumbi = mob_icons::resolve_mob_icon_index("Zumbi", true);
        let cow = mob_icons::resolve_mob_icon_index("minecraft:cow", false);
        let villager = mob_icons::resolve_mob_icon_index("minecraft:villager", false);
        let enderman = mob_icons::resolve_mob_icon_index("minecraft:enderman", true);

        assert_eq!(creeper, 0);
        assert_eq!(pig, 32);
        assert_eq!(zumbi, 1);
        assert_eq!(cow, 33);
        assert_eq!(villager, 57);
        assert_eq!(enderman, 5);
        assert_ne!(mob_icons::mob_face_8x8(creeper), mob_icons::mob_face_8x8(pig));

        let sheet = mob_icons::render_mob_sheet_rgba();
        assert_eq!(
            sheet.len(),
            (mob_icons::MOB_SHEET_W * mob_icons::MOB_SHEET_H * 4) as usize
        );
        assert_eq!(mob_icons::mob_icon_uv(creeper), [0.0, 0.0, 16.0, 16.0]);
        assert_eq!(mob_icons::mob_icon_uv(pig), [0.0, 64.0, 16.0, 16.0]);
    }
}
