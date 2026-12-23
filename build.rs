//! Dibuja el icono de OBS Micro y lo incrusta en el ejecutable.
//!
//! El mismo dibujo se genera como .ico multiresolución (Explorador y barra de tareas),
//! RGBA sin comprimir (icono de ventana) y PNG de 256 px.

use std::env;
use std::fs;
use std::path::PathBuf;

/// Renderiza el icono a tamaño `size`×`size` en RGBA con supermuestreo 4×4.
fn render(size: u32) -> Vec<u8> {
    const SS: u32 = 4;
    let s = size as f32;
    let mut out = vec![0u8; (size * size * 4) as usize];
    for y in 0..size {
        for x in 0..size {
            let mut acc = [0f32; 4]; // premultiplicado
            for sy in 0..SS {
                for sx in 0..SS {
                    let px = (x as f32 + (sx as f32 + 0.5) / SS as f32) / s;
                    let py = (y as f32 + (sy as f32 + 0.5) / SS as f32) / s;
                    let [r, g, b, a] = shade(px, py);
                    acc[0] += r * a;
                    acc[1] += g * a;
                    acc[2] += b * a;
                    acc[3] += a;
                }
            }
            let n = (SS * SS) as f32;
            let a = acc[3] / n;
            let i = ((y * size + x) * 4) as usize;
            if a > 0.0 {
                for c in 0..3 {
                    out[i + c] = ((acc[c] / n / a).clamp(0.0, 1.0) * 255.0).round() as u8;
                }
            }
            out[i + 3] = (a * 255.0).round() as u8;
        }
    }
    out
}

/// Color en coordenadas normalizadas: mosaico azul redondeado con anillo blanco y punto rojo.
fn shade(x: f32, y: f32) -> [f32; 4] {
    let (dx, dy) = (x - 0.5, y - 0.5);
    let d = (dx * dx + dy * dy).sqrt();
    if d < 0.2 {
        return [0.90, 0.28, 0.30, 1.0];
    }
    if (0.27..0.33).contains(&d) {
        return [0.95, 0.95, 0.96, 1.0];
    }
    let (m, r) = (0.04, 0.22);
    let qx = (dx.abs() - (0.5 - m - r)).max(0.0);
    let qy = (dy.abs() - (0.5 - m - r)).max(0.0);
    if (qx * qx + qy * qy).sqrt() <= r {
        let t = y;
        return [0.18 - 0.05 * t, 0.33 - 0.07 * t, 0.76 - 0.10 * t, 1.0];
    }
    [0.0, 0.0, 0.0, 0.0]
}

/// Codifica imágenes RGBA como .ico con entradas BMP de 32 bits.
fn ico(sizes: &[u32]) -> Vec<u8> {
    let images: Vec<Vec<u8>> = sizes.iter().map(|&size| bmp_entry(size, &render(size))).collect();
    let mut out = Vec::new();
    out.extend_from_slice(&[0, 0, 1, 0]);
    out.extend_from_slice(&(sizes.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * sizes.len() as u32;
    for (&size, data) in sizes.iter().zip(&images) {
        let dim = if size >= 256 { 0 } else { size as u8 };
        out.extend_from_slice(&[dim, dim, 0, 0, 1, 0, 32, 0]);
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += data.len() as u32;
    }
    for data in images {
        out.extend_from_slice(&data);
    }
    out
}

fn bmp_entry(size: u32, rgba: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(size as i32).to_le_bytes());
    out.extend_from_slice(&(size as i32 * 2).to_le_bytes()); // color + máscara
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&32u16.to_le_bytes());
    out.extend_from_slice(&[0; 24]);
    for y in (0..size).rev() {
        for x in 0..size {
            let i = ((y * size + x) * 4) as usize;
            out.extend_from_slice(&[rgba[i + 2], rgba[i + 1], rgba[i], rgba[i + 3]]);
        }
    }
    let mask_row = size.div_ceil(32) * 4;
    out.resize(out.len() + (mask_row * size) as usize, 0);
    out
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    fs::write(out.join("icon64.rgba"), render(64)).unwrap();
    let ico_path = out.join("icon.ico");
    fs::write(&ico_path, ico(&[16, 24, 32, 48, 64, 256])).unwrap();
    let png = fs::File::create(out.join("icon256.png")).unwrap();
    let mut encoder = png::Encoder::new(png, 256, 256);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().unwrap().write_image_data(&render(256)).unwrap();

    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon(ico_path.to_str().unwrap());
        res.set("FileDescription", "OBS Micro");
        res.set("ProductName", "OBS Micro");
        if let Err(e) = res.compile() {
            println!("cargo:warning=No se incrustaron recursos Win32 (sin rc.exe/windres): {e}");
        }
        // Carga diferida: las ediciones N y KN de Windows no incluyen estas DLLs,
        // y sin ella obs-micro.exe no podría arrancar allí (ver `Media::start`).
        if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
            for dll in ["mfplat.dll", "mf.dll", "mfreadwrite.dll"] {
                println!("cargo:rustc-link-arg-bins=/DELAYLOAD:{dll}");
            }
            println!("cargo:rustc-link-arg-bins=delayimp.lib");
        }
    }
}
