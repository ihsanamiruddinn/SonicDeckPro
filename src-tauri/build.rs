// File: SonicDeckPro/src-tauri/build.rs

use std::env;
use std::fs;
use std::path::Path;

fn main() {
    generate_studio_icons();
    tauri_build::build();
}

/// Generates crisp RGBA studio PNG icons and a multi-resolution Windows ICO file
/// inside `src-tauri/icons/` so the window, taskbar, and .exe display a custom icon.
fn generate_studio_icons() {
    let manifest_dir = env::var("CARGO_MANIFEST_DIR").unwrap_or_else(|_| ".".into());
    let icons_dir = Path::new(&manifest_dir).join("icons");
    let _ = fs::create_dir_all(&icons_dir);

    let png_32 = render_studio_icon_png(32);
    let png_128 = render_studio_icon_png(128);
    let png_256 = render_studio_icon_png(256);

    let _ = fs::write(icons_dir.join("32x32.png"), &png_32);
    let _ = fs::write(icons_dir.join("128x128.png"), &png_128);
    let _ = fs::write(icons_dir.join("128x128@2x.png"), &png_256);
    let _ = fs::write(icons_dir.join("icon.png"), &png_256);

    let ico_bytes = build_multi_png_ico(&[(32, &png_32), (128, &png_128), (256, &png_256)]);
    let _ = fs::write(icons_dir.join("icon.ico"), ico_bytes);
}

fn render_studio_icon_png(size: u32) -> Vec<u8> {
    let mut raw_scanlines = Vec::with_capacity((size * (1 + size * 4)) as usize);
    let s = size as f32;
    let half = s * 0.5;
    let radius = s * 0.22;
    let box_half = s * 0.44;

    // 5 equalizer bar heights normalized
    let bar_heights = [0.34_f32, 0.62, 0.86, 0.56, 0.38];

    for y in 0..size {
        raw_scanlines.push(0); // PNG filter type 0 (None)
        let py = (y as f32 + 0.5) - half;

        for x in 0..size {
            let px = (x as f32 + 0.5) - half;

            // Signed distance field for rounded squircle badge
            let qx = px.abs() - (box_half - radius);
            let qy = py.abs() - (box_half - radius);
            let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
            let inside = qx.max(qy).min(0.0);
            let sdf = outside + inside - radius;

            if sdf > 1.0 {
                raw_scanlines.extend_from_slice(&[0, 0, 0, 0]);
                continue;
            }

            let alpha = ((1.0 - sdf).clamp(0.0, 1.0) * 255.0) as u8;

            // Base obsidian gradient (#0D0F12 -> #18202A)
            let t_diag = ((x as f32 + y as f32) / (2.0 * s)).clamp(0.0, 1.0);
            let mut r = 13.0 + t_diag * 14.0;
            let mut g = 16.0 + t_diag * 20.0;
            let mut b = 22.0 + t_diag * 26.0;

            // Subtle ambient emerald/cyan glow in center
            let dist_norm = ((px * px + py * py).sqrt() / (s * 0.45)).clamp(0.0, 1.0);
            let glow = (1.0 - dist_norm).powi(2) * 0.28;
            r += 16.0 * glow;
            g += 185.0 * glow;
            b += 155.0 * glow;

            // Crisp emerald-cyan rim highlight near border
            if sdf > -s * 0.032 {
                let rim = 1.0 - (sdf.abs() / (s * 0.032)).clamp(0.0, 1.0);
                r += rim * (16.0 + t_diag * 10.0);
                g += rim * 175.0;
                b += rim * (140.0 + t_diag * 60.0);
            }

            // 5-bar studio audio waveform emblem
            let nx = (x as f32 + 0.5) / s;
            let ny = ((y as f32 + 0.5) - half).abs() / (s * 0.32);
            for (idx, &bh) in bar_heights.iter().enumerate() {
                let bar_center = 0.26 + idx as f32 * 0.12;
                let bar_half_w = 0.034;
                if (nx - bar_center).abs() <= bar_half_w && ny <= bh {
                    // Emerald (#10B981) -> Cyan (#06B6D4) gradient across bars
                    let bt = idx as f32 / 4.0;
                    r = 16.0 * (1.0 - bt) + 6.0 * bt;
                    g = 185.0 * (1.0 - bt) + 182.0 * bt;
                    b = 129.0 * (1.0 - bt) + 212.0 * bt;
                }
            }

            raw_scanlines.extend_from_slice(&[
                r.clamp(0.0, 255.0) as u8,
                g.clamp(0.0, 255.0) as u8,
                b.clamp(0.0, 255.0) as u8,
                alpha,
            ]);
        }
    }

    encode_rgba_png(size, size, &raw_scanlines)
}

fn encode_rgba_png(width: u32, height: u32, raw_scanlines: &[u8]) -> Vec<u8> {
    let mut png = Vec::with_capacity(raw_scanlines.len() + 128);
    png.extend_from_slice(&[137, 80, 78, 71, 13, 10, 26, 10]); // PNG signature

    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]); // 8-bit RGBA
    write_png_chunk(&mut png, b"IHDR", &ihdr);

    // Zlib stream with uncompressed DEFLATE stored blocks (max 65535 bytes per block)
    let mut zlib = Vec::with_capacity(raw_scanlines.len() + 64);
    zlib.extend_from_slice(&[0x78, 0x01]);
    let chunks: Vec<&[u8]> = raw_scanlines.chunks(65535).collect();
    for (i, chunk) in chunks.iter().enumerate() {
        let is_last = if i + 1 == chunks.len() { 1u8 } else { 0u8 };
        let len = chunk.len() as u16;
        let nlen = !len;
        zlib.push(is_last);
        zlib.extend_from_slice(&len.to_le_bytes());
        zlib.extend_from_slice(&nlen.to_le_bytes());
        zlib.extend_from_slice(chunk);
    }
    let adler = adler32(raw_scanlines);
    zlib.extend_from_slice(&adler.to_be_bytes());

    write_png_chunk(&mut png, b"IDAT", &zlib);
    write_png_chunk(&mut png, b"IEND", &[]);
    png
}

fn write_png_chunk(out: &mut Vec<u8>, chunk_type: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(chunk_type);
    out.extend_from_slice(data);
    let mut crc_input = Vec::with_capacity(4 + data.len());
    crc_input.extend_from_slice(chunk_type);
    crc_input.extend_from_slice(data);
    out.extend_from_slice(&crc32(&crc_input).to_be_bytes());
}

fn build_multi_png_ico(entries: &[(u32, &[u8])]) -> Vec<u8> {
    let count = entries.len() as u16;
    let mut ico = Vec::new();
    ico.extend_from_slice(&0u16.to_le_bytes()); // Reserved
    ico.extend_from_slice(&1u16.to_le_bytes()); // Type 1 = ICO
    ico.extend_from_slice(&count.to_le_bytes());

    let mut offset = 6u32 + (entries.len() as u32) * 16;
    for &(dim, png_data) in entries {
        let b_dim = if dim >= 256 { 0u8 } else { dim as u8 };
        ico.push(b_dim);
        ico.push(b_dim);
        ico.push(0); // Color count
        ico.push(0); // Reserved
        ico.extend_from_slice(&1u16.to_le_bytes()); // Planes
        ico.extend_from_slice(&32u16.to_le_bytes()); // BitCount
        ico.extend_from_slice(&(png_data.len() as u32).to_le_bytes());
        ico.extend_from_slice(&offset.to_le_bytes());
        offset += png_data.len() as u32;
    }

    for &(_, png_data) in entries {
        ico.extend_from_slice(png_data);
    }
    ico
}

fn adler32(data: &[u8]) -> u32 {
    let mut a: u32 = 1;
    let mut b: u32 = 0;
    for &byte in data {
        a = (a + byte as u32) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &byte in data {
        crc ^= byte as u32;
        for _ in 0..8 {
            crc = if (crc & 1) != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}