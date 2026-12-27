mod common;

use common::{is_closed, torn_box, RED};
use finish::{bake, rebuild, simplify, spatial::TriangleGrid, t2mesh, unwrap, Settings};

fn t2mesh_bytes(vertex_count: u32, triangle: [i32; 3]) -> Vec<u8> {
    let mut out = b"T2MESH03".to_vec();
    out.extend(vertex_count.to_le_bytes());
    out.extend(1u32.to_le_bytes());
    let floats = (0..vertex_count * 3)
        .map(|i| i as f32) // positions
        .chain((0..vertex_count * 3).map(|_| 0.0)) // normals
        .chain((0..vertex_count).flat_map(|_| RED));
    floats.for_each(|f| out.extend(f.to_le_bytes()));
    triangle.iter().for_each(|i| out.extend(i.to_le_bytes()));
    out
}

#[test]
fn reads_positions_colours_and_triangles() {
    let mesh = t2mesh::parse(&t2mesh_bytes(3, [0, 1, 2])).unwrap();
    assert_eq!(mesh.positions[1], [3.0, 4.0, 5.0]);
    assert_eq!(mesh.colors[2], RED);
    assert_eq!(mesh.triangles, vec![[0, 1, 2]]);
}

#[test]
fn rejects_a_cut_off_file_and_bad_indices() {
    let good = t2mesh_bytes(3, [0, 1, 2]);
    assert!(t2mesh::parse(&good[..good.len() - 1]).is_err());
    assert!(t2mesh::parse(&t2mesh_bytes(3, [0, 1, 3])).is_err());
    assert!(t2mesh::parse(b"nonsense").is_err());
}

#[test]
fn finds_the_closest_point_on_a_triangle() {
    let positions = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
    let grid = TriangleGrid::new(&positions, &[[0, 1, 2]], 0.25);
    let hit = grid.closest([0.25, 0.25, 0.5], 1.0).unwrap();
    assert!((hit.distance - 0.5).abs() < 1e-5);
    assert!((hit.barycentric[1] - 0.25).abs() < 1e-5);
    let corner = grid.closest([2.0, 0.0, 0.0], 2.0).unwrap();
    assert!((corner.distance - 1.0).abs() < 1e-5);
    assert!(grid.closest([0.0, 0.0, 3.0], 1.0).is_none());
}

#[test]
fn rebuilds_a_torn_mesh_into_one_closed_outer_shell() {
    let shell = rebuild::outer_surface(&torn_box(), 64).unwrap();
    assert!(is_closed(&shell));
    // Nothing is left of the hidden sheet or of an inner wall.
    for p in &shell.positions {
        assert!(p.iter().fold(0.0f32, |m, v| m.max(v.abs())) > 0.45, "inner vertex {p:?}");
    }
}

#[test]
fn simplifies_to_about_the_target_and_stays_closed() {
    let shell = rebuild::outer_surface(&torn_box(), 64).unwrap();
    let small = simplify::to_triangle_count(&shell, 500);
    assert!(small.triangles.len() <= 600, "{}", small.triangles.len());
    assert!(is_closed(&small));
}

#[test]
fn unwraps_a_box_into_a_few_pieces_and_bakes_its_colour() {
    let source = torn_box();
    let shell = simplify::to_triangle_count(&rebuild::outer_surface(&source, 64).unwrap(), 500);
    let unwrapped = unwrap::unwrap(&shell, 256).unwrap();
    assert!(unwrapped.chart_count <= 24, "{}", unwrapped.chart_count);
    assert!(unwrapped.uvs.iter().all(|uv| uv.iter().all(|v| (0.0..=1.0).contains(v))));

    let textures = bake::bake(&unwrapped, &source);
    let uv = unwrapped.triangles[0].map(|i| unwrapped.uvs[i as usize]);
    let x = ((uv[0][0] + uv[1][0] + uv[2][0]) / 3.0 * textures.width as f32) as usize;
    let y = ((uv[0][1] + uv[1][1] + uv[2][1]) / 3.0 * textures.height as f32) as usize;
    let at = (y * textures.width + x) * 3;
    assert_eq!(&textures.base_color[at..at + 3], &[255, 0, 0]);
    // glTF keeps roughness in green and metallic in blue.
    assert_eq!(&textures.metallic_roughness[at + 1..at + 3], &[153, 0]);
}

#[test]
fn writes_a_glb_with_two_textures() {
    let settings = Settings { triangles: 500, texture: 256, grid: 64 };
    let (glb, report) = finish::finish(&torn_box(), &settings).unwrap();
    assert_eq!(&glb[..4], b"glTF");
    assert_eq!(u32::from_le_bytes(glb[8..12].try_into().unwrap()) as usize, glb.len());
    let json_length = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
    let json: serde_json::Value = serde_json::from_slice(&glb[20..20 + json_length]).unwrap();
    assert_eq!(json["images"].as_array().unwrap().len(), 2);
    assert!(report.triangles <= 600 && report.charts > 0);
    assert_eq!((report.texture_width, report.texture_height), (256, 256));
}

#[test]
fn a_tangled_mesh_is_closed_after_rebuilding() {
    let shell = rebuild::outer_surface(&common::tangle(), 48).unwrap();
    assert_eq!(common::bad_edges(&shell), 0);
}

#[test]
fn the_rebuilt_shell_is_not_fatter_than_the_original() {
    let grid = 64;
    let shell = rebuild::outer_surface(&torn_box(), grid).unwrap();
    for p in &shell.positions {
        let reach = p.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        assert!((reach - 0.5).abs() < 0.25 / grid as f32, "off by {} cells", (reach - 0.5) * grid as f32);
    }
}

#[test]
fn a_thin_page_stays_whole_after_simplifying() {
    let shell = rebuild::outer_surface(&common::page(), 64).unwrap();
    for triangles in [1000, 200, 120] {
        let small = simplify::to_triangle_count(&shell, triangles);
        let flaws = common::inside_out::inside_out_share(&small, 400);
        assert!(flaws < 0.001, "{triangles} triangles: {:.3}% inside out", flaws * 100.0);
    }
}

#[test]
fn a_box_unfolds_into_one_sound_piece() {
    let shell = simplify::to_triangle_count(&rebuild::outer_surface(&torn_box(), 64).unwrap(), 500);
    let result = unwrap::unwrap(&shell, 256).unwrap();
    let uv = common::uv_check::check(&result);
    assert_eq!(uv.overlap, 0.0);
    assert!(result.chart_count <= 2, "{} pieces", result.chart_count);
    assert!(uv.stretch_worst < 2.5, "stretched {} times", uv.stretch_worst);
}

#[test]
fn merging_keeps_a_messy_surface_sound_and_cuts_the_pieces() {
    let shell = simplify::to_triangle_count(&rebuild::outer_surface(&common::tangle(), 48).unwrap(), 6000);
    let before = unwrap::cut(&shell, unwrap::Cutting::default()).unwrap().len() as u32;
    let result = unwrap::unwrap(&shell, 1024).unwrap();
    let uv = common::uv_check::check(&result);
    assert_eq!(uv.overlap, 0.0);
    assert_eq!(result.triangles.len(), shell.triangles.len(), "lost triangles");
    assert!(result.chart_count * 2 < before, "{before} pieces became {}", result.chart_count);
    assert!(uv.stretch_worst < 4.0, "stretched {} times", uv.stretch_worst);
}

/// The engine sometimes tears holes into thin walls, through which one sees the hollow inside.
#[test]
fn a_torn_hole_into_a_hollow_body_is_closed() {
    let cell = 1.0 / 64.0;
    let shell = rebuild::outer_surface(&common::box_with_opening([6.0 * cell; 2], true), 64).unwrap();
    assert!(is_closed(&shell));
    let volume = common::volume(&shell);
    assert!(volume > 0.95, "the inside is open, volume {volume}");
}

#[test]
fn a_real_opening_stays_open() {
    let shell = rebuild::outer_surface(&common::box_with_opening([0.5; 2], true), 64).unwrap();
    assert!(is_closed(&shell));
    let volume = common::volume(&shell);
    assert!(volume < 0.3, "the inside is filled, volume {volume}");
}

/// Like the ironwork of a chair: open air on both sides, so nothing is hidden behind the hole.
#[test]
fn a_hole_through_a_plate_stays_open() {
    let cell = 1.0 / 64.0;
    let shell = rebuild::outer_surface(&common::box_with_opening([6.0 * cell; 2], false), 64).unwrap();
    assert!(is_closed(&shell));
    for p in &shell.positions {
        assert!(p[0].abs().max(p[1].abs()) > 1.5 * cell, "the hole is filled at {p:?}");
    }
}

/// Like the vents of a lantern: an opening that is large for the hollow behind it is meant to be there.
#[test]
fn an_opening_into_a_small_hollow_stays_open() {
    let shell = rebuild::outer_surface(&common::box_with_opening([0.25, 0.9], true), 24).unwrap();
    assert!(is_closed(&shell));
    let volume = common::volume(&shell);
    assert!(volume < 0.5, "the inside is filled, volume {volume}");
}
