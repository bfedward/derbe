//! Profile pictures: stored as two square JPEGs, never as the original upload.

use std::{io::Cursor, str::FromStr};

use derbe_core::{error::AppError, storage::MediaStore};
use image::{
    DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits, Rgb, RgbImage,
    codecs::jpeg::JpegEncoder, imageops::FilterType,
};
use uuid::Uuid;

pub const MAX_BYTES: usize = 5 * 1024 * 1024;
pub const TOO_LARGE: &str = "Profile pictures can be up to 5 MB.";
/// Larger than any phone camera, small enough to keep decoding memory in check.
const MAX_DIMENSION: u32 = 10_000;
const JPEG_QUALITY: u8 = 85;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
    Small,
    Large,
}

impl Size {
    const ALL: [Size; 2] = [Size::Small, Size::Large];

    fn pixels(self) -> u32 {
        match self {
            Size::Small => 96,
            Size::Large => 400,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Size::Small => "small",
            Size::Large => "large",
        }
    }
}

impl FromStr for Size {
    type Err = ();
    fn from_str(name: &str) -> Result<Self, ()> {
        Size::ALL
            .into_iter()
            .find(|size| size.name() == name)
            .ok_or(())
    }
}

/// The bucket key for one size of a picture. The fixed prefix means this can only ever
/// name a profile picture, never an attachment.
pub fn key(id: Uuid, size: Size) -> String {
    format!("profile-pictures/{id}/{}.jpg", size.name())
}

/// Both sizes of a picture, as JPEG bytes.
pub struct Resized {
    pub small: Vec<u8>,
    pub large: Vec<u8>,
}

/// Checks the upload is a JPEG, PNG or WebP image within the limits, and makes both sizes.
/// Decoding and resizing are CPU-heavy, so they run off the async threads.
pub async fn resize(bytes: Vec<u8>) -> Result<Resized, AppError> {
    if bytes.len() > MAX_BYTES {
        return Err(AppError::PayloadTooLarge(TOO_LARGE.to_owned()));
    }
    tokio::task::spawn_blocking(move || resize_blocking(&bytes))
        .await
        .map_err(|_| AppError::ValidationFailed("The image could not be processed.".to_owned()))?
}

fn resize_blocking(bytes: &[u8]) -> Result<Resized, AppError> {
    let unsupported = || {
        AppError::UnsupportedMediaType(
            "Profile pictures must be JPEG, PNG or WebP images.".to_owned(),
        )
    };
    let unreadable = || AppError::ValidationFailed("The image could not be read.".to_owned());

    // Decide the type from the file's first bytes, not its name or the browser's word.
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| unreadable())?;
    match reader.format() {
        Some(ImageFormat::Jpeg | ImageFormat::Png | ImageFormat::WebP) => {}
        _ => return Err(unsupported()),
    }

    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_DIMENSION);
    limits.max_image_height = Some(MAX_DIMENSION);
    reader.limits(limits);

    let mut decoder = reader.into_decoder().map_err(|_| unreadable())?;
    let orientation = decoder.orientation().map_err(|_| unreadable())?;
    let mut image = DynamicImage::from_decoder(decoder).map_err(|_| unreadable())?;
    // Phones store photos sideways with a tag saying which way is up.
    image.apply_orientation(orientation);

    Ok(Resized {
        small: square_jpeg(&image, Size::Small.pixels())?,
        large: square_jpeg(&image, Size::Large.pixels())?,
    })
}

/// Crops to a centred square, resizes, and encodes as JPEG. Re-encoding drops all of the
/// original's metadata, such as where a photo was taken.
fn square_jpeg(image: &DynamicImage, pixels: u32) -> Result<Vec<u8>, AppError> {
    let square = image.resize_to_fill(pixels, pixels, FilterType::Lanczos3);
    let mut out = Vec::new();
    JpegEncoder::new_with_quality(&mut out, JPEG_QUALITY)
        .encode_image(&on_white(&square))
        .map_err(|_| AppError::ValidationFailed("The image could not be processed.".to_owned()))?;
    Ok(out)
}

/// JPEG has no transparency, so transparent pixels are laid over white rather than black.
fn on_white(image: &DynamicImage) -> RgbImage {
    let rgba = image.to_rgba8();
    RgbImage::from_fn(rgba.width(), rgba.height(), |x, y| {
        let [r, g, b, a] = rgba.get_pixel(x, y).0;
        let blend = |channel: u8| {
            ((u32::from(channel) * u32::from(a) + 255 * (255 - u32::from(a))) / 255) as u8
        };
        Rgb([blend(r), blend(g), blend(b)])
    })
}

pub async fn store(media: &MediaStore, id: Uuid, resized: Resized) -> Result<(), AppError> {
    media
        .put(&key(id, Size::Small), resized.small, "image/jpeg", "inline")
        .await?;
    media
        .put(&key(id, Size::Large), resized.large, "image/jpeg", "inline")
        .await?;
    Ok(())
}

/// Best effort: a failure only leaves an unused file in the bucket, so it's logged, not returned.
pub async fn delete_files(media: &MediaStore, id: Uuid) {
    for size in Size::ALL {
        if let Err(error) = media.delete(&key(id, size)).await {
            tracing::warn!(%id, ?size, %error, "could not delete a profile picture file");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Rgba};

    fn png(width: u32, height: u32) -> Vec<u8> {
        let image = ImageBuffer::from_pixel(width, height, Rgba([200u8, 50, 50, 255]));
        let mut out = Vec::new();
        DynamicImage::ImageRgba8(image)
            .write_to(&mut Cursor::new(&mut out), ImageFormat::Png)
            .unwrap();
        out
    }

    fn dimensions(jpeg: &[u8]) -> (u32, u32) {
        let image = image::load_from_memory_with_format(jpeg, ImageFormat::Jpeg).unwrap();
        (image.width(), image.height())
    }

    #[tokio::test]
    async fn a_landscape_png_becomes_two_square_jpegs() {
        let resized = resize(png(800, 300)).await.unwrap();
        assert_eq!(dimensions(&resized.small), (96, 96));
        assert_eq!(dimensions(&resized.large), (400, 400));
    }

    #[tokio::test]
    async fn a_file_that_is_not_an_allowed_image_is_refused() {
        for bytes in [
            b"%PDF-1.7 not an image".to_vec(),
            b"<svg xmlns=\"\"/>".to_vec(),
        ] {
            let error = resize(bytes).await.err().unwrap();
            assert!(
                matches!(error, AppError::UnsupportedMediaType(_)),
                "{error:?}"
            );
        }
    }

    #[tokio::test]
    async fn a_file_over_5_mb_is_refused_before_decoding() {
        let error = resize(vec![0; MAX_BYTES + 1]).await.err().unwrap();
        assert!(matches!(error, AppError::PayloadTooLarge(_)));
    }

    #[tokio::test]
    async fn an_image_beyond_the_dimension_limit_is_refused() {
        // A small file, but it claims to be 12,000 pixels wide.
        let error = resize(png(12_000, 1)).await.err().unwrap();
        assert!(matches!(error, AppError::ValidationFailed(_)), "{error:?}");
    }

    #[test]
    fn transparent_pixels_become_white() {
        let clear = DynamicImage::ImageRgba8(ImageBuffer::from_pixel(1, 1, Rgba([0, 0, 0, 0])));
        assert_eq!(on_white(&clear).get_pixel(0, 0).0, [255, 255, 255]);
    }
}
