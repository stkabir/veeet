//! La imagen de la escena Imagen: un PNG chico que viaja como texto dentro del
//! archivo del preset.

use std::sync::Arc;

use anyhow::{Context, Result, bail};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Lado más largo que se guarda. Con más puntos no se vería mejor, y así el
/// preset pesa pocos KB.
pub const MAX_SIDE: u32 = 128;
/// Archivos que se pueden elegir.
#[cfg(feature = "editor")]
pub const EXTENSIONS: [&str; 4] = ["png", "jpg", "jpeg", "webp"];

/// PNG RGBA de máximo [`MAX_SIDE`] por lado, en base64. Vacío es sin imagen.
/// Clonarlo es barato: la escena se copia seguido.
///
/// Al leerlo de un archivo se decodifica entero: uno dañado o más grande hace
/// inválido el preset en vez de llegar al render.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct ImageData(Arc<str>);

/// La imagen ya abierta: RGBA de 8 bits, sin premultiplicar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pixels {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl std::fmt::Debug for ImageData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ImageData({} caracteres)", self.0.len())
    }
}

impl Serialize for ImageData {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for ImageData {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let data = Self(String::deserialize(deserializer)?.into());
        if !data.is_empty() {
            data.pixels().map_err(|err| serde::de::Error::custom(format!("{err:#}")))?;
        }
        Ok(data)
    }
}

impl ImageData {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Es la misma imagen. Casi siempre basta con ver que es la misma copia.
    pub fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || self.0 == other.0
    }

    /// Guarda píxeles RGBA. El PNG sale limpio: sin fecha, lugar ni cámara.
    pub fn from_pixels(pixels: &Pixels) -> Result<Self> {
        let Pixels { width, height, rgba } = pixels;
        check_size(*width, *height)?;
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, *width, *height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::High);
        let mut writer = encoder.write_header()?;
        writer.write_image_data(rgba)?;
        writer.finish()?;
        Ok(Self(STANDARD.encode(bytes).into()))
    }

    pub fn pixels(&self) -> Result<Pixels> {
        let bytes = STANDARD.decode(&*self.0).context("la imagen está dañada")?;
        let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
        decoder.set_ignore_text_chunk(true);
        let mut reader = decoder.read_info().context("la imagen está dañada")?;
        // El tamaño se revisa antes de reservar la memoria que pide.
        let (width, height) = reader.info().size();
        check_size(width, height)?;
        if reader.output_color_type() != (png::ColorType::Rgba, png::BitDepth::Eight) {
            bail!("la imagen no es un PNG RGBA de 8 bits");
        }
        let mut rgba = vec![0; (width * height * 4) as usize];
        reader.next_frame(&mut rgba).context("la imagen está dañada")?;
        Ok(Pixels { width, height, rgba })
    }

    /// Abre un archivo del usuario: lo endereza, lo reduce y conserva la
    /// transparencia.
    #[cfg(feature = "editor")]
    pub fn open(path: &std::path::Path) -> Result<Self> {
        use image::{DynamicImage, ImageDecoder, ImageReader};
        let mut reader = ImageReader::open(path)
            .with_context(|| format!("leyendo {}", path.display()))?
            .with_guessed_format()?;
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(16_384);
        limits.max_image_height = Some(16_384);
        reader.limits(limits);
        let mut decoder =
            reader.into_decoder().context("no es una imagen que Veeet pueda abrir")?;
        // Las fotos del celular vienen acostadas y con una nota de cómo girarlas.
        let orientation = decoder.orientation()?;
        let mut picture = DynamicImage::from_decoder(decoder).context("la imagen está dañada")?;
        picture.apply_orientation(orientation);

        // Se reduce con el color ya multiplicado por la transparencia: si no,
        // lo invisible mancha las orillas.
        let mut soft = picture.into_rgba16();
        for pixel in soft.pixels_mut() {
            let alpha = pixel[3] as u32;
            for c in 0..3 {
                pixel[c] = (pixel[c] as u32 * alpha / 0xffff) as u16;
            }
        }
        let mut soft = DynamicImage::ImageRgba16(soft);
        if soft.width().max(soft.height()) > MAX_SIDE {
            soft = soft.resize(MAX_SIDE, MAX_SIDE, image::imageops::FilterType::Triangle);
        }
        let soft = soft.into_rgba16();
        let (width, height) = soft.dimensions();
        let rgba = soft
            .pixels()
            .flat_map(|pixel| {
                let alpha = pixel[3] as u32;
                let clean = |c: u16| ((c as u32 * 0xff + alpha / 2) / alpha.max(1)).min(0xff) as u8;
                [clean(pixel[0]), clean(pixel[1]), clean(pixel[2]), (alpha / 257) as u8]
            })
            .collect();
        Self::from_pixels(&Pixels { width, height, rgba })
    }
}

fn check_size(width: u32, height: u32) -> Result<()> {
    if width == 0 || height == 0 || width > MAX_SIDE || height > MAX_SIDE {
        bail!("la imagen mide {width}×{height}; el máximo es {MAX_SIDE}×{MAX_SIDE}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(width: u32, height: u32) -> String {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&vec![90; (width * height * 4) as usize]).unwrap();
        writer.finish().unwrap();
        STANDARD.encode(bytes)
    }

    #[test]
    fn keeps_every_pixel_and_its_alpha() {
        let rgba: Vec<u8> = (0..128 * 60 * 4).map(|i| (i * 7 % 256) as u8).collect();
        let pixels = Pixels { width: 128, height: 60, rgba };
        assert_eq!(ImageData::from_pixels(&pixels).unwrap().pixels().unwrap(), pixels);
    }

    #[test]
    fn rejects_damaged_or_big_images() {
        let read = |text: String| toml::Value::String(text).try_into::<ImageData>();
        assert!(read(String::new()).unwrap().is_empty());
        assert!(read(png(MAX_SIDE, 2)).is_ok());
        assert!(read(png(MAX_SIDE + 1, 2)).is_err());
        assert!(read("no es base64".to_string()).is_err());
        assert!(read(STANDARD.encode("no es un png")).is_err());
        let half = png(64, 64);
        assert!(read(half[..half.len() / 2 / 4 * 4].to_string()).is_err());
        // Dice medir 4 mil millones por lado: se rechaza sin reservar memoria.
        let mut huge = STANDARD.decode(png(2, 2)).unwrap();
        huge[16..24].fill(0x7f);
        assert!(read(STANDARD.encode(huge)).is_err());
    }

    #[cfg(feature = "editor")]
    #[test]
    fn opening_shrinks_and_keeps_transparency() {
        let path = std::env::temp_dir().join(format!("veeet-picture-{}.png", std::process::id()));
        // Mitad izquierda roja; la derecha, negra pero invisible.
        image::RgbaImage::from_fn(600, 300, |x, _| {
            image::Rgba(if x < 300 { [255, 0, 0, 255] } else { [0, 0, 0, 0] })
        })
        .save(&path)
        .unwrap();
        let pixels = ImageData::open(&path).unwrap().pixels().unwrap();
        let _ = std::fs::remove_file(path);
        assert_eq!((pixels.width, pixels.height), (128, 64));
        assert_eq!(pixels.rgba[..4], [255, 0, 0, 255]);
        assert_eq!(pixels.rgba[127 * 4 + 3], 0);
        // En la orilla se transparenta, pero no se oscurece.
        for pixel in pixels.rgba.chunks(4).filter(|p| p[3] > 8) {
            assert!(pixel[0] > 245, "{pixel:?}");
        }
    }
}
