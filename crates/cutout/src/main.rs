//! cutout MODEL.onnx IN OUT.png

use anyhow::{bail, Context, Result};
use cutout::{apply_mask, crop_to_object, fit, is_cut_out, keep, open, Cutter};
use image::DynamicImage;
use std::path::PathBuf;
use std::time::Instant;

fn main() -> Result<()> {
    let files: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let [model, input, output] = files.as_slice() else {
        bail!("usage: cutout MODEL.onnx IN OUT.png");
    };
    let start = Instant::now();
    let picture = keep(&open(input)?);
    let (result, how) = if is_cut_out(&picture) {
        (picture, "kept the picture's own transparency")
    } else {
        let mask = Cutter::load(model)?.mask(&fit(&DynamicImage::ImageRgba8(picture.clone())))?;
        (apply_mask(&picture, &mask)?, "removed the background")
    };
    // Only now, so a small object in a big photo is not blurred first.
    let result = fit(&DynamicImage::ImageRgba8(crop_to_object(&result)));
    result.save(output).with_context(|| format!("cannot write {}", output.display()))?;
    println!("{how}, {}x{}, {:.1}s", result.width(), result.height(), start.elapsed().as_secs_f32());
    Ok(())
}
