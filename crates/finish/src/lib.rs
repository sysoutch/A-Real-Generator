//! Turns the 3D engine's raw mesh into a game-ready GLB.
//!
//! The raw mesh is millions of triangles with torn, doubled walls, which no UV
//! unwrapper can handle. So the outer surface is rebuilt as one closed shell,
//! simplified, unwrapped, and the original colours are baked onto it.

pub mod bake;
mod flatten;
pub mod glb;
pub mod merge;
pub mod mesh;
mod pack;
mod pinch;
pub mod rebuild;
mod rooms;
pub mod simplify;
pub mod spatial;
pub mod t2mesh;
pub mod unwrap;

use mesh::DenseMesh;

#[derive(Clone, Debug)]
pub struct Settings {
    /// Triangles to aim for in the finished model.
    pub triangles: usize,
    /// Width and height to aim for in the textures, in pixels.
    pub texture: u32,
    /// Cells along the longest side when rebuilding the surface. More cells keep finer
    /// gaps open, but the extra folds shatter the UV map: on the sample typewriter,
    /// 160 gives 1,579 pieces and 256 gives 3,820 for nearly the same look.
    pub grid: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self { triangles: 50_000, texture: 2048, grid: 160 }
    }
}

#[derive(Clone, Debug)]
pub struct Report {
    pub triangles: usize,
    pub charts: u32,
    pub texture_width: usize,
    pub texture_height: usize,
}

pub fn finish(source: &DenseMesh, settings: &Settings) -> anyhow::Result<(Vec<u8>, Report)> {
    let shell = rebuild::outer_surface(source, settings.grid)?;
    let simple = simplify::to_triangle_count(&shell, settings.triangles);
    let unwrapped = unwrap::unwrap(&simple, settings.texture)?;
    let textures = bake::bake(&unwrapped, source);
    let report = Report {
        triangles: unwrapped.triangles.len(),
        charts: unwrapped.chart_count,
        texture_width: textures.width,
        texture_height: textures.height,
    };
    Ok((glb::write(&unwrapped, &textures)?, report))
}
