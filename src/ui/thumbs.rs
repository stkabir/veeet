//! Miniaturas de escena: un PNG junto al archivo de cada preset del usuario
//! (`user/<id>.png`), cargado como textura la primera vez que se muestra.

use std::collections::HashMap;
use std::io::{BufReader, BufWriter};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};

/// Texturas ya cargadas (o `None` si el preset no tiene miniatura).
#[derive(Clone, Default)]
struct Cache(HashMap<PathBuf, Option<TextureHandle>>);

fn cache_id() -> egui::Id {
    egui::Id::unique("veeet-thumbnails")
}

/// Miniatura del preset cuyo PNG es `path`, si existe.
pub fn texture(ctx: &egui::Context, path: &Path) -> Option<TextureHandle> {
    let hit = ctx.data_mut(|d| d.get_temp_mut_or_default::<Cache>(cache_id()).0.get(path).cloned());
    if let Some(hit) = hit {
        return hit;
    }
    let loaded = load(path).map(|(size, rgba)| {
        ctx.load_texture(
            path.to_string_lossy(),
            ColorImage::from_rgba_unmultiplied(size, &rgba),
            TextureOptions::LINEAR,
        )
    });
    ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<Cache>(cache_id()).0.insert(path.to_path_buf(), loaded.clone())
    });
    loaded
}

/// Olvida la textura de `path` (cambió en disco).
pub fn forget(ctx: &egui::Context, path: &Path) {
    ctx.data_mut(|d| d.get_temp_mut_or_default::<Cache>(cache_id()).0.remove(path));
}

/// Escribe una miniatura RGBA8 de `size` como PNG.
pub fn save(path: &Path, rgba: &[u8], size: [u32; 2]) -> Result<()> {
    let file =
        std::fs::File::create(path).with_context(|| format!("creando {}", path.display()))?;
    let mut encoder = png::Encoder::new(BufWriter::new(file), size[0], size[1]);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(rgba)?;
    Ok(())
}

/// PNG RGBA8 a píxeles; cualquier otro formato se ignora.
fn load(path: &Path) -> Option<([usize; 2], Vec<u8>)> {
    let file = std::fs::File::open(path).ok()?;
    let mut reader = png::Decoder::new(BufReader::new(file)).read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    if info.color_type != png::ColorType::Rgba || info.bit_depth != png::BitDepth::Eight {
        return None;
    }
    buf.truncate(info.buffer_size());
    Some(([info.width as usize, info.height as usize], buf))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn png_round_trip() {
        let path = std::env::temp_dir().join(format!("veeet-thumb-{}.png", std::process::id()));
        let rgba: Vec<u8> = (0..4 * 3 * 2).map(|i| (i * 10) as u8).collect();
        save(&path, &rgba, [3, 2]).unwrap();
        assert_eq!(load(&path), Some(([3, 2], rgba)));
        let _ = std::fs::remove_file(path);
    }
}
