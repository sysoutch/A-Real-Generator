//! Shows what the UV pieces of one mesh are made of: cargo run --release --example inspect_pieces -- IN.t2mesh [grid] [triangles]
use finish::mesh::{cross, dot, normalize, sub, Vec3};
use finish::unwrap::unwrap;
use finish::{rebuild, simplify, t2mesh, Settings};
use std::collections::HashMap;

#[path = "../tests/common/inside_out.rs"]
mod inside_out;
#[path = "../tests/common/uv_check.rs"]
mod uv_check;

fn root(parent: &mut [u32], mut i: u32) -> u32 {
    while parent[i as usize] != i {
        parent[i as usize] = parent[parent[i as usize] as usize];
        i = parent[i as usize];
    }
    i
}

/// (triangles, area, area of the summed normal) of every connected part, largest area first.
fn parts(positions: &[Vec3], triangles: &[[u32; 3]]) -> Vec<(usize, f32, f32)> {
    let mut parent: Vec<u32> = (0..positions.len() as u32).collect();
    for t in triangles {
        for k in 1..3 {
            let (a, b) = (root(&mut parent, t[0]), root(&mut parent, t[k]));
            parent[a as usize] = b;
        }
    }
    let mut found: HashMap<u32, (usize, f32, Vec3)> = HashMap::new();
    for t in triangles {
        let [a, b, c] = t.map(|i| positions[i as usize]);
        let n = cross(sub(b, a), sub(c, a));
        let entry = found.entry(root(&mut parent, t[0])).or_insert((0, 0.0, [0.0; 3]));
        entry.0 += 1;
        entry.1 += dot(n, n).sqrt() / 2.0;
        entry.2 = [entry.2[0] + n[0] / 2.0, entry.2[1] + n[1] / 2.0, entry.2[2] + n[2] / 2.0];
    }
    let mut list: Vec<_> = found.into_values().map(|(n, a, v)| (n, a, dot(v, v).sqrt())).collect();
    list.sort_by(|x, y| y.1.total_cmp(&x.1));
    list
}

fn main() -> anyhow::Result<()> {
    let number = |n: usize, default: usize| std::env::args().nth(n).map_or(default, |v| v.parse().expect("a number"));
    let defaults = Settings::default();
    let (grid, triangles) = (number(2, defaults.grid as usize) as u32, number(3, defaults.triangles));
    let source = t2mesh::parse(&std::fs::read(std::env::args().nth(1).expect("a .t2mesh file"))?)?;
    let shell = rebuild::outer_surface(&source, grid)?;
    let mesh = simplify::to_triangle_count(&shell, triangles);
    println!("inside out before simplifying: {:.3}%", 100.0 * inside_out::inside_out_share(&shell, 1000));
    println!("inside out: {:.3}%", 100.0 * inside_out::inside_out_share(&mesh, 1000));
    let bodies = parts(&mesh.positions, &mesh.triangles);
    println!("separate bodies: {}, under 100 triangles: {}", bodies.len(), bodies.iter().filter(|b| b.0 < 100).count());

    // How sharp are the folds between neighbouring triangles?
    let normal = |t: &[u32; 3]| {
        let [a, b, c] = t.map(|i| mesh.positions[i as usize]);
        normalize(cross(sub(b, a), sub(c, a)))
    };
    let mut edges: HashMap<(u32, u32), Vec<usize>> = HashMap::new();
    for (i, t) in mesh.triangles.iter().enumerate() {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            edges.entry((a.min(b), a.max(b))).or_default().push(i);
        }
    }
    let folds: Vec<f32> = edges.values().filter(|e| e.len() == 2)
        .map(|e| dot(normal(&mesh.triangles[e[0]]), normal(&mesh.triangles[e[1]])).clamp(-1.0, 1.0).acos().to_degrees()).collect();
    for limit in [30.0, 60.0, 90.0, 135.0] {
        println!("folds over {limit} degrees: {:.1}%", 100.0 * folds.iter().filter(|&&f| f > limit).count() as f32 / folds.len() as f32);
    }
    println!("edges shared by other than two triangles: {}", edges.values().filter(|e| e.len() != 2).count());

    let clock = std::time::Instant::now();
    let result = unwrap(&mesh, 2048)?;
    let uv = uv_check::check(&result);
    println!("unwrap {:.1}s, {} pieces, {}x{}, overlap {:.4}%, texture used {:.0}%, stretch {:.2} for 99% of the surface, worst {:.2}",
        clock.elapsed().as_secs_f32(), result.chart_count, result.width, result.height, 100.0 * uv.overlap, 100.0 * uv.filled, uv.stretch_99, uv.stretch_worst);
    let pieces = parts(&result.positions, &result.triangles);
    let area: f32 = pieces.iter().map(|p| p.1).sum();
    for top in [50, 100, 300, 1000] {
        println!("{top} biggest pieces cover {:.1}% of the surface", 100.0 * pieces.iter().take(top).map(|p| p.1).sum::<f32>() / area);
    }
    for (name, range) in [("1", 1..2), ("2-4", 2..5), ("5-20", 5..21), ("over 20", 21..usize::MAX)] {
        let group: Vec<_> = pieces.iter().filter(|p| range.contains(&p.0)).collect();
        println!("pieces with {name} triangles: {}, {:.2}% of the surface", group.len(), 100.0 * group.iter().map(|p| p.1).sum::<f32>() / area);
    }
    Ok(())
}
