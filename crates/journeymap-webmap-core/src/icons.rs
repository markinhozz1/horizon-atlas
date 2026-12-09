//! Procedural RGBA PNG generators for `/waypoint/{id}/icon`, `/skin/{uuid}`, and `/resources`.

use crate::tile::render::encode_rgba_png;
use std::io::Cursor;

/// Generates a colorized 48x48 RGBA PNG for `/waypoint/{id}/icon`.
/// Matches `Normal` diamond marker or `Death` skull/cross marker tinted by `rgb`.
#[must_use]
pub fn render_waypoint_icon_png(rgb: u32, is_death: bool) -> Vec<u8> {
    let size = 48_u32;
    let mut rgba = vec![0_u8; (size * size * 4) as usize];
    let r = ((rgb >> 16) & 0xFF) as u8;
    let g = ((rgb >> 8) & 0xFF) as u8;
    let b = (rgb & 0xFF) as u8;
    let (tr, tg, tb) = if is_death { (235_u8, 42_u8, 42_u8) } else { (r, g, b) };

    let cx = 23.5_f32;
    let cy = 23.5_f32;

    for y in 0..size {
        for x in 0..size {
            let idx = ((y * size + x) * 4) as usize;
            let dx = (x as f32 - cx).abs();
            let dy = (y as f32 - cy).abs();

            if is_death {
                // Rounded dark-bordered badge with crisp X cross inside.
                let dist = (dx * dx + dy * dy).sqrt();
                if dist <= 16.0 {
                    let diag1 = (dx - dy).abs();
                    let in_cross = diag1 <= 2.8 && dx <= 9.0 && dy <= 9.0;
                    if dist >= 13.5 {
                        rgba[idx..idx + 4].copy_from_slice(&[20, 12, 12, 240]);
                    } else if in_cross {
                        rgba[idx..idx + 4].copy_from_slice(&[255, 248, 248, 255]);
                    } else {
                        rgba[idx..idx + 4].copy_from_slice(&[tr, tg, tb, 235]);
                    }
                }
            } else {
                // Classic JourneyMap diamond pin with white inner highlight & dark border.
                let manhattan = dx + dy;
                if manhattan <= 17.5 {
                    if manhattan >= 15.0 {
                        rgba[idx..idx + 4].copy_from_slice(&[18, 18, 22, 245]);
                    } else if manhattan <= 4.0 {
                        rgba[idx..idx + 4].copy_from_slice(&[255, 255, 255, 255]);
                    } else {
                        let shade = if (x as f32) < cx && (y as f32) < cy {
                            1.12
                        } else {
                            0.92
                        };
                        rgba[idx] = ((tr as f32) * shade).clamp(0.0, 255.0) as u8;
                        rgba[idx + 1] = ((tg as f32) * shade).clamp(0.0, 255.0) as u8;
                        rgba[idx + 2] = ((tb as f32) * shade).clamp(0.0, 255.0) as u8;
                        rgba[idx + 3] = 245;
                    }
                }
            }
        }
    }

    encode_rgba_png(size, size, &rgba).unwrap_or_default()
}

/// Extracts and scales the 8x8 face (+ 8x8 hat overlay) of a standard 64x64 or 64x32 Minecraft skin PNG
/// into a 24x24 RGBA PNG matching `Skin.class` (`NativeImage(24, 24, false)`).
pub fn extract_skin_face_png(skin_png_bytes: &[u8]) -> Result<Vec<u8>, String> {
    let decoder = png::Decoder::new(Cursor::new(skin_png_bytes));
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let mut buf = vec![0_u8; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;

    if info.width < 64 || info.height < 32 {
        return Err(format!("Unexpected skin dimensions: {}x{}", info.width, info.height));
    }

    let bpp = match info.color_type {
        png::ColorType::Rgba => 4,
        png::ColorType::Rgb => 3,
        other => return Err(format!("Unsupported skin color type: {other:?}")),
    };

    let sample = |sx: u32, sy: u32| -> [u8; 4] {
        let off = ((sy * info.width + sx) as usize) * bpp;
        if bpp == 4 {
            [buf[off], buf[off + 1], buf[off + 2], buf[off + 3]]
        } else {
            [buf[off], buf[off + 1], buf[off + 2], 255]
        }
    };

    let out_size = 24_u32;
    let mut out = vec![0_u8; (out_size * out_size * 4) as usize];
    for py in 0..out_size {
        let sy = 8 + (py / 3);
        for px in 0..out_size {
            let sx = 8 + (px / 3);
            let mut px_rgba = sample(sx, sy);
            // Overlay hat layer at (40, 8, 8, 8) when alpha > 0
            let hat = sample(40 + (px / 3), sy);
            if hat[3] > 0 {
                let a = hat[3] as f32 / 255.0;
                px_rgba[0] = ((hat[0] as f32) * a + (px_rgba[0] as f32) * (1.0 - a)) as u8;
                px_rgba[1] = ((hat[1] as f32) * a + (px_rgba[1] as f32) * (1.0 - a)) as u8;
                px_rgba[2] = ((hat[2] as f32) * a + (px_rgba[2] as f32) * (1.0 - a)) as u8;
                px_rgba[3] = 255;
            } else {
                px_rgba[3] = 255;
            }
            let idx = ((py * out_size + px) * 4) as usize;
            out[idx..idx + 4].copy_from_slice(&px_rgba);
        }
    }

    encode_rgba_png(out_size, out_size, &out)
}

/// Renders a crisp 24x24 Steve-style fallback face PNG when a player's skin texture is unavailable.
#[must_use]
pub fn render_default_skin_face_png(uuid_str: &str) -> Vec<u8> {
    let size = 24_u32;
    let mut rgba = vec![0_u8; (size * size * 4) as usize];
    let hash = uuid_str
        .bytes()
        .fold(0_u32, |acc, b| acc.wrapping_mul(31).wrapping_add(b as u32));
    let skin = [196_u8, 150, 122, 255];
    let hair = [
        68_u8.wrapping_add((hash % 40) as u8),
        46_u8.wrapping_add(((hash >> 4) % 30) as u8),
        30,
        255,
    ];
    let eye = [72, 108, 198, 255];
    let white = [245, 245, 245, 255];

    for py in 0..size {
        let gy = py / 3;
        for px in 0..size {
            let gx = px / 3;
            let color = if gy < 2 || (gy == 2 && !(1..=6).contains(&gx)) {
                hair
            } else if gy == 4 && (gx == 1 || gx == 6) {
                white
            } else if gy == 4 && (gx == 2 || gx == 5) {
                eye
            } else if gy == 6 && (3..=4).contains(&gx) {
                [142, 92, 74, 255]
            } else {
                skin
            };
            let idx = ((py * size + px) * 4) as usize;
            rgba[idx..idx + 4].copy_from_slice(&color);
        }
    }

    encode_rgba_png(size, size, &rgba).unwrap_or_default()
}

/// Renders a crisp 24x24 pixel-art mob face PNG for `/resources?resource=...` entity icons.
#[must_use]
pub fn render_entity_resource_png(resource: &str) -> Vec<u8> {
    let idx = crate::mob_icons::resolve_mob_icon_index(resource, false);
    let size = 24_u32;
    let rgba = crate::mob_icons::render_mob_icon_rgba(idx, size, false);
    encode_rgba_png(size, size, &rgba).unwrap_or_default()
}

/// Default 32x32 fallback marker dot matching `Resources.getDefaultImage()` (`marker-dot-160.png`).
#[must_use]
pub fn render_default_marker_png() -> Vec<u8> {
    let size = 32_u32;
    let mut rgba = vec![0_u8; (size * size * 4) as usize];
    let c = 15.5_f32;
    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 - c;
            let dy = y as f32 - c;
            let dist = (dx * dx + dy * dy).sqrt();
            let idx = ((y * size + x) * 4) as usize;
            if dist <= 13.0 {
                if dist >= 10.5 {
                    rgba[idx..idx + 4].copy_from_slice(&[30, 30, 34, 255]);
                } else {
                    rgba[idx..idx + 4].copy_from_slice(&[224, 224, 232, 255]);
                }
            }
        }
    }
    encode_rgba_png(size, size, &rgba).unwrap_or_default()
}
