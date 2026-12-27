//! Compares unwrap settings on one mesh: cargo run --release --example compare_cutting -- IN.t2mesh
use finish::unwrap::{unwrap_with, Cutting};
use finish::{rebuild, simplify, t2mesh, Settings};
use std::time::Instant;

fn main() -> anyhow::Result<()> {
    let path = std::env::args().nth(1).expect("a .t2mesh file");
    let settings = Settings::default();
    let mut clock = Instant::now();
    let mut lap = |name: &str| {
        println!("{name}: {:.1}s", clock.elapsed().as_secs_f32());
        clock = Instant::now();
    };
    let source = t2mesh::parse(&std::fs::read(path)?)?;
    lap("read");
    let shell = rebuild::outer_surface(&source, settings.grid)?;
    lap("rebuild");
    let mesh = simplify::to_triangle_count(&shell, settings.triangles);
    lap("simplify");

    let base = Cutting::default();
    let cases = [
        base,
        Cutting { iterations: 1, ..base },
        Cutting { straightness: 1.0, iterations: 1, ..base },
        Cutting { straightness: 0.0, iterations: 1, ..base },
        Cutting { normal_deviation: 2.0, straightness: 1.0, iterations: 1, ..base },
        Cutting { normal_deviation: 0.5, straightness: 1.0, iterations: 1, ..base },
        Cutting { straightness: 1.0, max_cost: 32.0, iterations: 1, ..base },
        Cutting { roundness: 0.0, straightness: 1.0, iterations: 1, ..base },
    ];
    // Two at a time: the unwrapper already uses several threads itself.
    for pair in cases.chunks(2) {
        std::thread::scope(|scope| {
            for &cutting in pair {
                let mesh = &mesh;
                scope.spawn(move || {
                    let start = Instant::now();
                    let result = unwrap_with(mesh, settings.texture, cutting).unwrap();
                    println!("{:5} pieces {:5.1}s  {cutting:?}", result.chart_count, start.elapsed().as_secs_f32());
                });
            }
        });
    }
    Ok(())
}
