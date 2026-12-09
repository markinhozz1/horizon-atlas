//! Exact tile-to-chunk coordinate math (`Tiles.class`) and 512x512 RGBA PNG map rendering.

use crate::dto::{CaveColumn, RegionSnapshot, SurfaceColumn};
use crate::status::MapTypeName;
use std::collections::BTreeMap;

/// Region size in blocks (32 chunks * 16 blocks).
pub const REGION_SIZE_BLOCKS: i32 = 512;
/// Chunks per region axis.
pub const REGION_SIZE_CHUNKS: i32 = 32;
/// Standard output tile edge in pixels.
pub const TILE_PIXEL_SIZE: u32 = 512;

/// Exact tile-to-chunk bounding calculation extracted from `Tiles.tilesGet` bytecode:
/// - `scale = 2.0_f64.powi(zoom) as i32`
/// - `chunks_per_tile = 32 / scale`
/// - `start_chunk = (tile_x * chunks_per_tile, tile_z * chunks_per_tile)`
/// - `end_chunk = (start_chunk_x + chunks_per_tile - 1, start_chunk_z + chunks_per_tile - 1)`
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TileChunkBounds {
    pub scale: i32,
    pub chunks_per_tile: i32,
    pub start_chunk_x: i32,
    pub start_chunk_z: i32,
    pub end_chunk_x: i32,
    pub end_chunk_z: i32,
}

impl TileChunkBounds {
    /// Computes chunk bounds for `(tile_x, tile_z, zoom)`. Returns `None` if `zoom` yields invalid scale (`<= 0` or `> 32`).
    #[must_use]
    pub fn from_tile(tile_x: i32, tile_z: i32, zoom: i32) -> Option<Self> {
        if !(0..=5).contains(&zoom) {
            return None;
        }
        let scale = 1_i32 << zoom;
        let chunks_per_tile = REGION_SIZE_CHUNKS / scale;
        if chunks_per_tile <= 0 {
            return None;
        }
        let start_chunk_x = tile_x.saturating_mul(chunks_per_tile);
        let start_chunk_z = tile_z.saturating_mul(chunks_per_tile);
        Some(Self {
            scale,
            chunks_per_tile,
            start_chunk_x,
            start_chunk_z,
            end_chunk_x: start_chunk_x.saturating_add(chunks_per_tile - 1),
            end_chunk_z: start_chunk_z.saturating_add(chunks_per_tile - 1),
        })
    }

    #[must_use]
    pub const fn start_block_x(self) -> i32 {
        self.start_chunk_x * 16
    }

    #[must_use]
    pub const fn start_block_z(self) -> i32 {
        self.start_chunk_z * 16
    }

    #[must_use]
    pub const fn blocks_per_tile(self) -> i32 {
        self.chunks_per_tile * 16
    }
}

/// Converts world block coordinate `(bx, bz)` to JourneyMap 512x512 region `(rx, rz)`.
#[must_use]
pub const fn block_to_region(bx: i32, bz: i32) -> (i32, i32) {
    (bx.div_euclid(REGION_SIZE_BLOCKS), bz.div_euclid(REGION_SIZE_BLOCKS))
}

/// Converts world block coordinate `(bx, bz)` to local offset `(lx, lz)` in `0..512`.
#[must_use]
pub const fn block_to_region_local(bx: i32, bz: i32) -> (usize, usize) {
    (
        bx.rem_euclid(REGION_SIZE_BLOCKS) as usize,
        bz.rem_euclid(REGION_SIZE_BLOCKS) as usize,
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredSurfaceCell {
    pub y: i32,
    pub block_id: String,
    pub biome_id: String,
    pub tint_rgb: Option<u32>,
    pub water_depth: u8,
    pub sky_light: u8,
    pub block_light: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredCaveCell {
    pub y: i32,
    pub block_id: String,
    pub block_light: u8,
}

/// Stores surface and underground slice columns grouped by `(dimension, region_x, region_z)`.
#[derive(Debug, Clone, Default)]
pub struct TileStore {
    /// `(dimension, region_x, region_z) -> local_index(lz * 512 + lx) -> StoredSurfaceCell`
    surface_regions: BTreeMap<(String, i32, i32), BTreeMap<usize, StoredSurfaceCell>>,
    /// `(dimension, slice_y, region_x, region_z) -> local_index(lz * 512 + lx) -> StoredCaveCell`
    cave_regions: BTreeMap<(String, i32, i32, i32), BTreeMap<usize, StoredCaveCell>>,
    /// `(dimension, region_x, region_z) -> last update timestamp in ms`
    region_updated_ms: BTreeMap<(String, i32, i32), u64>,
}

impl TileStore {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn upsert_surface(&mut self, dimension: &str, col: SurfaceColumn, now_ms: u64) {
        let (rx, rz) = block_to_region(col.x, col.z);
        let (lx, lz) = block_to_region_local(col.x, col.z);
        let idx = lz * (REGION_SIZE_BLOCKS as usize) + lx;
        let key = (dimension.to_string(), rx, rz);
        let entry = self.surface_regions.entry(key.clone()).or_default();
        entry.insert(
            idx,
            StoredSurfaceCell {
                y: col.y,
                block_id: col.block_id,
                biome_id: col.biome_id,
                tint_rgb: col.tint_rgb,
                water_depth: col.water_depth,
                sky_light: col.sky_light,
                block_light: col.block_light,
            },
        );
        self.region_updated_ms
            .entry(key)
            .and_modify(|ts| *ts = (*ts).max(now_ms))
            .or_insert(now_ms);
    }

    pub fn upsert_cave(&mut self, dimension: &str, slice_y: i32, col: CaveColumn, now_ms: u64) {
        let (rx, rz) = block_to_region(col.x, col.z);
        let (lx, lz) = block_to_region_local(col.x, col.z);
        let idx = lz * (REGION_SIZE_BLOCKS as usize) + lx;
        let region_key = (dimension.to_string(), rx, rz);
        let cave_key = (dimension.to_string(), slice_y, rx, rz);
        self.cave_regions.entry(cave_key).or_default().insert(
            idx,
            StoredCaveCell {
                y: col.y,
                block_id: col.block_id,
                block_light: col.block_light,
            },
        );
        self.region_updated_ms
            .entry(region_key)
            .and_modify(|ts| *ts = (*ts).max(now_ms))
            .or_insert(now_ms);
    }

    pub fn apply_region_snapshot(&mut self, snap: RegionSnapshot) {
        let dim = snap.dimension;
        let ts = snap.updated_ms;
        for col in snap.surface_columns {
            self.upsert_surface(&dim, col, ts);
        }
        if let Some(slice_y) = snap.slice_y {
            for col in snap.cave_columns {
                self.upsert_cave(&dim, slice_y, col, ts);
            }
        }
    }

    /// Returns `[rx, rz]` pairs for the active dimension modified strictly after `since_ms` (or all if `since_ms == 0`).
    #[must_use]
    pub fn regions_since(&self, dimension: &str, since_ms: u64) -> Vec<[i32; 2]> {
        self.region_updated_ms
            .iter()
            .filter_map(|((dim, rx, rz), &ts)| {
                if dim == dimension && ts > since_ms {
                    Some([*rx, *rz])
                } else {
                    None
                }
            })
            .collect()
    }

    #[must_use]
    pub fn region_keys_for_dimension(&self, dimension: &str) -> Vec<(i32, i32)> {
        self.region_updated_ms
            .keys()
            .filter_map(|(dim, rx, rz)| if dim == dimension { Some((*rx, *rz)) } else { None })
            .collect()
    }

    #[must_use]
    pub fn explored_columns_count(&self) -> usize {
        self.surface_regions.values().map(BTreeMap::len).sum()
    }

    #[must_use]
    pub fn get_surface_at(&self, dimension: &str, bx: i32, bz: i32) -> Option<&StoredSurfaceCell> {
        let (rx, rz) = block_to_region(bx, bz);
        let (lx, lz) = block_to_region_local(bx, bz);
        let idx = lz * (REGION_SIZE_BLOCKS as usize) + lx;
        self.surface_regions
            .get(&(dimension.to_string(), rx, rz))
            .and_then(|m| m.get(&idx))
    }

    #[must_use]
    pub fn get_cave_at(
        &self,
        dimension: &str,
        slice_y: i32,
        bx: i32,
        bz: i32,
    ) -> Option<&StoredCaveCell> {
        let (rx, rz) = block_to_region(bx, bz);
        let (lx, lz) = block_to_region_local(bx, bz);
        let idx = lz * (REGION_SIZE_BLOCKS as usize) + lx;
        self.cave_regions
            .get(&(dimension.to_string(), slice_y, rx, rz))
            .and_then(|m| m.get(&idx))
    }
}

/// Canonical Minecraft block base RGB color lookup used by Day, Night, Topo, and Underground renderers.
#[must_use]
pub fn base_rgb_for_block(block_id: &str) -> [u8; 3] {
    let b = block_id.strip_prefix("minecraft:").unwrap_or(block_id);
    if b.contains("water") || b == "bubble_column" || b == "kelp" || b == "seagrass" {
        return [48, 96, 210];
    }
    if b.contains("lava") {
        return [240, 100, 24];
    }
    if b == "grass_block" || b == "short_grass" || b == "tall_grass" || b == "fern" {
        return [109, 165, 72];
    }
    if b.contains("leaves") || b == "vine" || b == "moss_block" || b == "moss_carpet" {
        return [68, 128, 52];
    }
    if b.contains("spruce_leaves") || b.contains("pine") {
        return [48, 92, 56];
    }
    if b.contains("birch_leaves") {
        return [112, 152, 76];
    }
    if b.contains("cherry_leaves") || b.contains("pink_petals") {
        return [229, 152, 186];
    }
    if b.contains("sand") && !b.contains("sandstone") && !b.contains("soul") {
        return [219, 211, 160];
    }
    if b.contains("red_sand") {
        return [190, 102, 33];
    }
    if b.contains("sandstone") {
        return [216, 203, 155];
    }
    if b.contains("snow") || b == "powder_snow" {
        return [240, 244, 248];
    }
    if b.contains("ice") {
        return [154, 198, 244];
    }
    if b.contains("terracotta") {
        return [152, 92, 68];
    }
    if b == "dirt" || b == "coarse_dirt" || b == "rooted_dirt" || b == "farmland" {
        return [134, 96, 67];
    }
    if b == "podzol" || b == "mud" || b == "soul_sand" || b == "soul_soil" {
        return [92, 68, 48];
    }
    if b == "mycelium" {
        return [122, 102, 114];
    }
    if b == "clay" {
        return [158, 164, 178];
    }
    if b.contains("gravel") {
        return [132, 127, 126];
    }
    if b.contains("deepslate") || b == "bedrock" || b == "obsidian" {
        return [64, 66, 74];
    }
    if b.contains("netherrack") || b.contains("nether_bricks") || b.contains("crimson_nylium") {
        return [116, 48, 48];
    }
    if b.contains("warped_nylium") {
        return [44, 124, 116];
    }
    if b.contains("basalt") || b.contains("blackstone") {
        return [58, 56, 64];
    }
    if b.contains("end_stone") {
        return [220, 224, 162];
    }
    if b.contains("diamond_ore") {
        return [78, 212, 216];
    }
    if b.contains("gold_ore") {
        return [226, 192, 64];
    }
    if b.contains("iron_ore") {
        return [184, 152, 134];
    }
    if b.contains("coal_ore") {
        return [72, 72, 74];
    }
    if b.contains("redstone_ore") {
        return [196, 44, 44];
    }
    if b.contains("emerald_ore") {
        return [60, 200, 96];
    }
    if b.contains("lapis_ore") {
        return [52, 92, 192];
    }
    if b.contains("copper_ore") {
        return [184, 116, 86];
    }
    if b.contains("log") || b.contains("wood") || b.contains("planks") || b.contains("fence") {
        return [142, 108, 68];
    }
    if b.contains("cobblestone") || b.contains("stone") || b.contains("andesite") || b.contains("granite") || b.contains("diorite") || b.contains("tuff") {
        return [125, 125, 125];
    }
    if b.contains("torch") || b.contains("lantern") || b.contains("glowstone") || b.contains("sea_lantern") {
        return [248, 220, 120];
    }
    if b == "air" || b == "cave_air" || b == "void_air" {
        return [16, 18, 24];
    }
    [136, 136, 136]
}

/// Applies biome tinting to grass/foliage/water when the engine didn't provide an explicit `tint_rgb`.
#[must_use]
pub fn apply_biome_tint(base: [u8; 3], block_id: &str, biome_id: &str, tint_rgb: Option<u32>) -> [u8; 3] {
    let b = block_id.strip_prefix("minecraft:").unwrap_or(block_id);
    if let Some(rgb) = tint_rgb
        && (b == "grass_block" || b.contains("leaves") || b.contains("water"))
    {
        let tr = ((rgb >> 16) & 0xFF) as f32 / 255.0;
        let tg = ((rgb >> 8) & 0xFF) as f32 / 255.0;
        let tb = (rgb & 0xFF) as f32 / 255.0;
        if b.contains("water") {
            return [
                (70.0 * tr).clamp(0.0, 255.0) as u8,
                (125.0 * tg).clamp(0.0, 255.0) as u8,
                (235.0 * tb).clamp(0.0, 255.0) as u8,
            ];
        }
        return [
            (180.0 * tr).clamp(0.0, 255.0) as u8,
            (205.0 * tg).clamp(0.0, 255.0) as u8,
            (130.0 * tb).clamp(0.0, 255.0) as u8,
        ];
    }

    let biome = biome_id.strip_prefix("minecraft:").unwrap_or(biome_id);
    if b == "grass_block" || b.contains("leaves") {
        if biome.contains("desert") || biome.contains("savanna") || biome.contains("badlands") {
            return [154, 152, 82];
        }
        if biome.contains("swamp") || biome.contains("mangrove") {
            return [84, 108, 66];
        }
        if biome.contains("jungle") {
            return [78, 178, 56];
        }
        if biome.contains("taiga") || biome.contains("snow") || biome.contains("grove") || biome.contains("peaks") {
            return [92, 134, 92];
        }
        if biome.contains("dark_forest") {
            return [74, 118, 54];
        }
    }
    if b.contains("water") && biome.contains("swamp") {
        return [78, 102, 88];
    }
    base
}

fn shade_channel(c: u8, mul: f32) -> u8 {
    ((c as f32) * mul).clamp(0.0, 255.0) as u8
}

fn hypsometric_topo_color(y: i32, is_water: bool, water_depth: u8) -> [u8; 3] {
    if is_water {
        let d = (water_depth as f32).min(24.0) / 24.0;
        return [
            (86.0 - d * 42.0) as u8,
            (148.0 - d * 68.0) as u8,
            (218.0 - d * 56.0) as u8,
        ];
    }
    // Classic topographic elevation ramp from sea level (62) up to 256.
    let t = ((y - 62) as f32 / 140.0).clamp(-0.3, 1.0);
    if t < 0.0 {
        [114, 158, 108]
    } else if t < 0.25 {
        let k = t / 0.25;
        [
            (128.0 + k * 64.0) as u8,
            (186.0 + k * 24.0) as u8,
            (104.0 - k * 14.0) as u8,
        ]
    } else if t < 0.6 {
        let k = (t - 0.25) / 0.35;
        [
            (192.0 - k * 22.0) as u8,
            (210.0 - k * 62.0) as u8,
            (90.0 - k * 12.0) as u8,
        ]
    } else {
        let k = (t - 0.6) / 0.4;
        [
            (170.0 + k * 72.0) as u8,
            (148.0 + k * 94.0) as u8,
            (78.0 + k * 164.0) as u8,
        ]
    }
}

/// Computes the RGBA8 pixel color of a single block column `(bx, bz)` for any map mode.
#[must_use]
pub fn sample_map_rgba(
    store: &TileStore,
    dimension: &str,
    map_type: MapTypeName,
    slice_y: i32,
    bx: i32,
    bz: i32,
) -> Option<[u8; 4]> {
    match map_type {
        MapTypeName::Underground => {
            let cell = store.get_cave_at(dimension, slice_y, bx, bz)?;
            let base = base_rgb_for_block(&cell.block_id);
            let light_mul = 0.35 + (cell.block_light as f32 / 15.0) * 0.65;
            let north_y = store
                .get_cave_at(dimension, slice_y, bx, bz - 1)
                .map_or(cell.y, |c| c.y);
            let slope = if cell.y > north_y {
                1.12
            } else if cell.y < north_y {
                0.84
            } else {
                1.0
            };
            let mul = light_mul * slope;
            Some([
                shade_channel(base[0], mul),
                shade_channel(base[1], mul),
                shade_channel(base[2], mul),
                255,
            ])
        }
        MapTypeName::Day | MapTypeName::Night | MapTypeName::Topo => {
            let cell = store.get_surface_at(dimension, bx, bz)?;
            let north = store.get_surface_at(dimension, bx, bz - 1);
            let west = store.get_surface_at(dimension, bx - 1, bz);
            let ny = north.map_or(cell.y, |c| c.y);
            let wy = west.map_or(cell.y, |c| c.y);
            let mut slope = 1.0_f32;
            if cell.y > ny || cell.y > wy {
                slope = 1.14;
            } else if cell.y < ny || cell.y < wy {
                slope = 0.84;
            }

            let is_water = cell.block_id.contains("water");
            match map_type {
                MapTypeName::Day => {
                    let base = base_rgb_for_block(&cell.block_id);
                    let mut rgb = apply_biome_tint(
                        base,
                        &cell.block_id,
                        &cell.biome_id,
                        cell.tint_rgb,
                    );
                    if is_water && cell.water_depth > 0 {
                        let depth_mul = (1.0 - (cell.water_depth as f32 * 0.028)).max(0.45);
                        rgb = [
                            shade_channel(rgb[0], depth_mul),
                            shade_channel(rgb[1], depth_mul),
                            shade_channel(rgb[2], depth_mul),
                        ];
                    }
                    Some([
                        shade_channel(rgb[0], slope),
                        shade_channel(rgb[1], slope),
                        shade_channel(rgb[2], slope),
                        255,
                    ])
                }
                MapTypeName::Night => {
                    let base = base_rgb_for_block(&cell.block_id);
                    let rgb = apply_biome_tint(
                        base,
                        &cell.block_id,
                        &cell.biome_id,
                        cell.tint_rgb,
                    );
                    let torch = (cell.block_light as f32 / 15.0).clamp(0.0, 1.0);
                    let moon = 0.34_f32;
                    let r_mul = (moon * 0.78 + torch * 0.75) * slope;
                    let g_mul = (moon * 0.85 + torch * 0.68) * slope;
                    let b_mul = (moon * 1.18 + torch * 0.42) * slope;
                    Some([
                        shade_channel(rgb[0], r_mul),
                        shade_channel(rgb[1], g_mul),
                        shade_channel(rgb[2], b_mul),
                        255,
                    ])
                }
                MapTypeName::Topo => {
                    let mut rgb = hypsometric_topo_color(cell.y, is_water, cell.water_depth);
                    let contour = (cell.y.rem_euclid(8) == 0)
                        && (north.is_some_and(|n| n.y != cell.y)
                            || west.is_some_and(|w| w.y != cell.y));
                    if contour {
                        rgb = [
                            shade_channel(rgb[0], 0.58),
                            shade_channel(rgb[1], 0.58),
                            shade_channel(rgb[2], 0.58),
                        ];
                    } else {
                        rgb = [
                            shade_channel(rgb[0], slope),
                            shade_channel(rgb[1], slope),
                            shade_channel(rgb[2], slope),
                        ];
                    }
                    Some([rgb[0], rgb[1], rgb[2], 255])
                }
                MapTypeName::Underground => unreachable!(),
            }
        }
    }
}

/// Renders an RGBA8 buffer (`width * height * 4`) centered on `(center_x, center_z)` for the
/// in-game Horizon map UI and minimap HUD (available on WASM without `png`).
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn render_viewport_rgba(
    store: &TileStore,
    dimension: &str,
    map_type: MapTypeName,
    slice_y: i32,
    center_x: f64,
    center_z: f64,
    blocks_per_pixel: f64,
    width: u32,
    height: u32,
    show_grid: bool,
) -> Vec<u8> {
    let mut rgba = vec![0_u8; (width as usize) * (height as usize) * 4];
    let half_w = (width as f64) * 0.5;
    let half_h = (height as f64) * 0.5;
    let bpp = blocks_per_pixel.max(0.0625);

    for py in 0..height {
        let wz = center_z + ((py as f64) + 0.5 - half_h) * bpp;
        let bz = wz.floor() as i32;
        let cz = bz.div_euclid(16);
        let lz = bz.rem_euclid(16);
        let reg_border_z = bz.rem_euclid(512) == 0;

        for px in 0..width {
            let wx = center_x + ((px as f64) + 0.5 - half_w) * bpp;
            let bx = wx.floor() as i32;
            let cx = bx.div_euclid(16);
            let lx = bx.rem_euclid(16);
            let idx = ((py * width + px) * 4) as usize;

            let mut pixel = sample_map_rgba(store, dimension, map_type, slice_y, bx, bz).unwrap_or_else(|| {
                if ((cx + cz) & 1) == 0 {
                    [18, 22, 28, 255]
                } else {
                    [22, 27, 34, 255]
                }
            });

            if show_grid {
                let reg_border_x = bx.rem_euclid(512) == 0;
                if reg_border_x || reg_border_z {
                    pixel[0] = ((pixel[0] as u16 * 3 + 220) / 4) as u8;
                    pixel[1] = ((pixel[1] as u16 * 3 + 170) / 4) as u8;
                    pixel[2] = ((pixel[2] as u16 * 3 + 60) / 4) as u8;
                } else if lx == 0 || lz == 0 {
                    pixel[0] = ((pixel[0] as u16 * 4 + 90) / 5) as u8;
                    pixel[1] = ((pixel[1] as u16 * 4 + 95) / 5) as u8;
                    pixel[2] = ((pixel[2] as u16 * 4 + 110) / 5) as u8;
                }
            }

            rgba[idx..idx + 4].copy_from_slice(&pixel);
        }
    }

    rgba
}

#[cfg(feature = "render")]
pub mod render {
    use super::*;
    use std::io::Cursor;

    /// Encodes an RGBA8 buffer (`width * height * 4`) to PNG bytes.
    pub fn encode_rgba_png(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>, String> {
        let mut buf = Vec::new();
        {
            let mut encoder = png::Encoder::new(Cursor::new(&mut buf), width, height);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
            writer.write_image_data(rgba).map_err(|e| e.to_string())?;
        }
        Ok(buf)
    }

    /// Returns a transparent 512x512 RGBA PNG (used for unexplored tiles and hardcore-multiplayer cave guard).
    #[must_use]
    pub fn blank_512x512_png() -> Vec<u8> {
        let rgba = vec![0_u8; (TILE_PIXEL_SIZE * TILE_PIXEL_SIZE * 4) as usize];
        encode_rgba_png(TILE_PIXEL_SIZE, TILE_PIXEL_SIZE, &rgba).unwrap_or_default()
    }

    /// Renders a 512x512 RGBA PNG for `/tiles/tile.png`.
    #[must_use]
    #[allow(clippy::too_many_arguments)]
    pub fn render_tile_png(
        store: &TileStore,
        dimension: &str,
        map_type: MapTypeName,
        slice_y: i32,
        tile_x: i32,
        tile_z: i32,
        zoom: i32,
        show_grid: bool,
    ) -> Vec<u8> {
        let Some(bounds) = TileChunkBounds::from_tile(tile_x, tile_z, zoom) else {
            return blank_512x512_png();
        };

        let start_bx = bounds.start_block_x();
        let start_bz = bounds.start_block_z();
        let blocks_per_tile = bounds.blocks_per_tile();
        let scale = bounds.scale.max(1);
        let mut rgba = vec![0_u8; (TILE_PIXEL_SIZE * TILE_PIXEL_SIZE * 4) as usize];

        for py in 0..TILE_PIXEL_SIZE as i32 {
            let bz = start_bz + py / scale;
            for px in 0..TILE_PIXEL_SIZE as i32 {
                let bx = start_bx + px / scale;
                let pixel_idx = ((py as u32 * TILE_PIXEL_SIZE + px as u32) * 4) as usize;

                let color = sample_map_rgba(store, dimension, map_type, slice_y, bx, bz);

                if let Some([r, g, b, a]) = color {
                    rgba[pixel_idx] = r;
                    rgba[pixel_idx + 1] = g;
                    rgba[pixel_idx + 2] = b;
                    rgba[pixel_idx + 3] = a;

                    // Optional chunk grid overlay (`FullMapProperties.showGrid`).
                    if show_grid && blocks_per_tile >= 16 {
                        let chunk_px = 16 * scale;
                        if px % chunk_px == 0 || py % chunk_px == 0 {
                            rgba[pixel_idx] = ((r as u16 * 3 + 40) / 4) as u8;
                            rgba[pixel_idx + 1] = ((g as u16 * 3 + 40) / 4) as u8;
                            rgba[pixel_idx + 2] = ((b as u16 * 3 + 40) / 4) as u8;
                        }
                    }
                }
            }
        }

        encode_rgba_png(TILE_PIXEL_SIZE, TILE_PIXEL_SIZE, &rgba)
            .unwrap_or_else(|_| blank_512x512_png())
    }

    /// Stitches all explored regions for `dimension` into a full map PNG (`Action.saveMap` parity).
    pub fn stitch_world_map_png(
        store: &TileStore,
        dimension: &str,
        map_type: MapTypeName,
        depth: i32,
        show_grid: bool,
    ) -> Result<Vec<u8>, String> {
        let regions = store.region_keys_for_dimension(dimension);
        if regions.is_empty() {
            return Err("No image files to save".to_string());
        }
        let min_rx = regions.iter().map(|r| r.0).min().unwrap_or(0);
        let max_rx = regions.iter().map(|r| r.0).max().unwrap_or(0);
        let min_rz = regions.iter().map(|r| r.1).min().unwrap_or(0);
        let max_rz = regions.iter().map(|r| r.1).max().unwrap_or(0);

        // Cap stitched dimensions to 4x4 regions (2048x2048) to stay fast and memory-bounded.
        let cols = (max_rx - min_rx + 1).clamp(1, 4) as u32;
        let rows = (max_rz - min_rz + 1).clamp(1, 4) as u32;
        let width = cols * TILE_PIXEL_SIZE;
        let height = rows * TILE_PIXEL_SIZE;
        let mut canvas = vec![0_u8; (width * height * 4) as usize];

        for rz_off in 0..rows as i32 {
            for rx_off in 0..cols as i32 {
                let rx = min_rx + rx_off;
                let rz = min_rz + rz_off;
                let tile_png = render_tile_png(store, dimension, map_type, depth, rx, rz, 0, show_grid);
                let decoder = png::Decoder::new(Cursor::new(&tile_png));
                let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
                let mut tile_buf = vec![0_u8; reader.output_buffer_size()];
                let info = reader.next_frame(&mut tile_buf).map_err(|e| e.to_string())?;
                let stride = (width * 4) as usize;
                let tile_stride = (info.width * 4) as usize;
                for y in 0..info.height as usize {
                    let dst_y = (rz_off as usize) * (TILE_PIXEL_SIZE as usize) + y;
                    let dst_x = (rx_off as usize) * (TILE_PIXEL_SIZE as usize) * 4;
                    let src_off = y * tile_stride;
                    canvas[dst_y * stride + dst_x..dst_y * stride + dst_x + tile_stride]
                        .copy_from_slice(&tile_buf[src_off..src_off + tile_stride]);
                }
            }
        }

        encode_rgba_png(width, height, &canvas)
    }
}
