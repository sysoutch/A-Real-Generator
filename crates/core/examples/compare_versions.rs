//! Scores finished models against their picture: compare_versions <cut-out picture.png> <a.glb> ...
//! Also draws each to a PNG beside it.

use std::path::{Path, PathBuf};

fn main() -> anyhow::Result<()> {
    let mut files = std::env::args().skip(1).map(PathBuf::from);
    let picture = files.next().unwrap_or_default();
    let versions: Vec<PathBuf> = files.collect();
    let start = std::time::Instant::now();
    let result = core3d::compare::compare(Path::new(&picture), &versions)?;
    println!("view {:?} off {:.2?} closest {} in {:.1}s", result.view, result.off, result.closest(), start.elapsed().as_secs_f32());
    Ok(())
}
