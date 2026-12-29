//! Cuts the object out of any picture, so the 3D engine sees nothing but the object.
//!
//! The engine trusts transparency, so the result is a transparent picture. Placing it on
//! black instead would swallow the edges of dark objects.

#[cfg(windows)]
mod system;
#[cfg(feature = "model")]
mod model;
#[cfg(feature = "model")]
pub use model::Cutter;

use anyhow::{ensure, Context, Result};
use image::imageops::{self, FilterType};
use image::{DynamicImage, GrayImage, ImageDecoder, ImageError, ImageReader, Rgba, RgbaImage};
use std::path::Path;

/// The 3D engine never looks at more than this.
pub const LONGEST_SIDE: u32 = 1024;
/// What is kept of a photo, so that an object filling half of it still fills `LONGEST_SIDE`.
pub const KEPT_SIDE: u32 = 2 * LONGEST_SIDE;
/// Clear space left around the object, as a share of its longer side.
const MARGIN: f32 = 0.05;
/// A picture with at least this share of clear pixels has been cut out already.
const CLEAR_SHARE: f64 = 0.01;
/// The object must fill at least this share of the picture.
const SMALLEST_OBJECT: f64 = 0.001;
/// Alpha from which a pixel shows the object alone, without background mixed in.
const SOLID: u8 = 250;
/// How far the object's colour is carried into its soft edge, in pixels.
const EDGE_REACH: usize = 8;

/// Reads a picture whatever its file ending says, and turns phone photos upright.
pub fn open(path: &Path) -> Result<DynamicImage> {
    let file = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy();
    ensure!(!path.is_dir(), "\"{file}\" is a folder, not a picture");
    let name = || format!("Can't open \"{file}\"");
    let reader = ImageReader::open(path).with_context(name)?.with_guessed_format().with_context(name)?;
    let mut decoder = match reader.into_decoder() {
        Ok(decoder) => decoder,
        #[cfg(windows)]
        Err(ImageError::Unsupported(_)) => return system::open(path).with_context(name),
        #[cfg(not(windows))]
        Err(ImageError::Unsupported(_)) => return Err(unknown_format(path)).with_context(name),
        Err(error) => return Err(error).with_context(name),
    };
    let orientation = decoder.orientation().with_context(name)?;
    let mut picture = DynamicImage::from_decoder(decoder).with_context(name)?;
    picture.apply_orientation(orientation);
    Ok(picture)
}

/// HEIC and AVIF files name their kind after a fixed mark. Reading them needs libraries that not every Linux has.
#[cfg(not(windows))]
fn unknown_format(path: &Path) -> anyhow::Error {
    let mut start = [0; 8];
    let read = std::fs::File::open(path).and_then(|mut file| std::io::Read::read_exact(&mut file, &mut start));
    if read.is_ok() && &start[4..] == b"ftyp" {
        return anyhow::anyhow!("HEIC and AVIF pictures only open on Windows; save it as JPG or PNG first");
    }
    anyhow::anyhow!("this is not a picture, or its format is unknown")
}

/// Shrinks a big picture to what the 3D engine can use. Small ones stay as they are.
pub fn fit(picture: &DynamicImage) -> RgbaImage {
    shrink(picture, LONGEST_SIDE)
}

/// Shrinks a big photo to what is worth keeping until its object is cut out.
pub fn keep(picture: &DynamicImage) -> RgbaImage {
    shrink(picture, KEPT_SIDE)
}

fn shrink(picture: &DynamicImage, longest: u32) -> RgbaImage {
    if picture.width().max(picture.height()) <= longest {
        return picture.to_rgba8();
    }
    picture.resize(longest, longest, FilterType::Lanczos3).to_rgba8()
}

/// Leaves out the empty surroundings of a cut-out object.
pub fn crop_to_object(cut: &RgbaImage) -> RgbaImage {
    let seen = || cut.enumerate_pixels().filter(|(_, _, p)| p[3] > 0);
    let span = |values: &mut dyn Iterator<Item = u32>| values.fold((u32::MAX, 0), |(low, high), v| (low.min(v), high.max(v)));
    let (left, right) = span(&mut seen().map(|(x, _, _)| x));
    let (top, bottom) = span(&mut seen().map(|(_, y, _)| y));
    if left > right {
        return cut.clone();
    }
    let margin = ((right - left).max(bottom - top) as f32 * MARGIN).ceil() as u32;
    let (x, y) = (left.saturating_sub(margin), top.saturating_sub(margin));
    let (width, height) = ((right + margin + 1).min(cut.width()) - x, (bottom + margin + 1).min(cut.height()) - y);
    imageops::crop_imm(cut, x, y, width, height).to_image()
}

pub fn is_cut_out(picture: &RgbaImage) -> bool {
    let clear = picture.pixels().filter(|p| p[3] == 0).count();
    clear as f64 >= CLEAR_SHARE * picture.pixels().len() as f64
}

/// Makes everything outside the mask transparent. The mask may have any size.
pub fn apply_mask(picture: &RgbaImage, mask: &GrayImage) -> Result<RgbaImage> {
    let (width, height) = picture.dimensions();
    let mask = imageops::resize(mask, width, height, FilterType::Triangle);
    let covered: f64 = mask.pixels().map(|p| p[0] as f64 / 255.0).sum();
    ensure!(
        covered >= SMALLEST_OBJECT * (width as f64 * height as f64),
        "found no object in this picture; try one with a single, clearly visible object"
    );
    let mut cut = picture.clone();
    for (pixel, alpha) in cut.pixels_mut().zip(mask.pixels()) {
        pixel[3] = alpha[0];
    }
    clean_edges(&mut cut);
    Ok(cut)
}

/// Soft edge pixels still carry some background colour, which would end up on the model.
/// They take the colour of the nearest solid pixels instead.
fn clean_edges(cut: &mut RgbaImage) {
    let (width, height) = cut.dimensions();
    let mut known: Vec<bool> = cut.pixels().map(|p| p[3] >= SOLID).collect();
    let mut waiting: Vec<(u32, u32)> =
        cut.enumerate_pixels().filter(|(_, _, p)| p[3] > 0 && p[3] < SOLID).map(|(x, y, _)| (x, y)).collect();
    let index = |x: u32, y: u32| (y * width + x) as usize;
    for _ in 0..EDGE_REACH {
        let mut found = vec![];
        waiting.retain(|&(x, y)| {
            let (mut sum, mut count) = ([0u32; 3], 0);
            for ny in y.saturating_sub(1)..=(y + 1).min(height - 1) {
                for nx in x.saturating_sub(1)..=(x + 1).min(width - 1) {
                    if known[index(nx, ny)] {
                        let near = cut.get_pixel(nx, ny);
                        (0..3).for_each(|c| sum[c] += near[c] as u32);
                        count += 1;
                    }
                }
            }
            if count > 0 {
                found.push((x, y, sum.map(|s| (s / count) as u8)));
            }
            count == 0
        });
        for (x, y, [r, g, b]) in found {
            let alpha = cut.get_pixel(x, y)[3];
            cut.put_pixel(x, y, Rgba([r, g, b, alpha]));
            known[index(x, y)] = true;
        }
    }
}
