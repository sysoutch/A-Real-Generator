//! Checks the UV map of finished engine meshes: cargo run --release --example check_uv -- <a.t2mesh> ...
#[path = "../tests/common/uv_check.rs"]
mod uv_check;

use finish::{rebuild, simplify, t2mesh, unwrap, Settings};

fn main() -> anyhow::Result<()> {
    let settings = Settings::default();
    for file in std::env::args().skip(1) {
        let source = t2mesh::parse(&std::fs::read(&file)?)?;
        let shell = rebuild::outer_surface(&source, settings.grid)?;
        let simple = simplify::to_triangle_count(&shell, settings.triangles);
        let result = unwrap::unwrap(&simple, settings.texture)?;
        let uv = uv_check::check(&result);
        println!(
            "{file}: pieces {} overlap {:.4}% filled {:.0}% stretch {:.2} worst {:.2}",
            result.chart_count, uv.overlap * 100.0, uv.filled * 100.0, uv.stretch_99, uv.stretch_worst
        );
    }
    Ok(())
}
