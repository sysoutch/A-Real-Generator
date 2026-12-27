//! cutout MODEL.onnx IN OUT.png

use anyhow::{bail, Context, Result};
use cutout::{apply_mask, fit, is_cut_out, open, Cutter};
use std::path::PathBuf;
use std::time::Instant;

fn main() -> Result<()> {
    let files: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let [model, input, output] = files.as_slice() else {
        bail!("usage: cutout MODEL.onnx IN OUT.png");
    };
    let start = Instant::now();
    let picture = fit(&open(input)?);
    let (result, how) = if is_cut_out(&picture) {
        (picture, "kept the picture's own transparency")
    } else {
        let mask = Cutter::load(model)?.mask(&picture)?;
        (apply_mask(&picture, &mask)?, "removed the background")
    };
    result.save(output).with_context(|| format!("cannot write {}", output.display()))?;
    println!("{how}, {}x{}, {:.1}s", result.width(), result.height(), start.elapsed().as_secs_f32());
    Ok(())
}
