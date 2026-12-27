//! Draws a finished model without a graphics card, standing in even white light.

use anyhow::{Context, Result};
use image::RgbaImage;
use std::path::Path;

pub type Rgba = [f32; 4];

/// Share of light any non-metal reflects when seen head on.
const REFLECTED: f32 = 0.04;

pub struct Solid {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    pub triangles: Vec<[u32; 3]>,
    colours: Texture,
    metal: Texture,
    centre: [f32; 3],
    radius: f32,
}

struct Texture {
    width: usize,
    height: usize,
    pixels: Vec<[f32; 3]>,
}

impl Texture {
    fn at(&self, uv: [f32; 2]) -> [f32; 3] {
        let texel = |v: f32, limit: usize| ((v * limit as f32).max(0.0) as usize).min(limit - 1);
        self.pixels[texel(uv[1], self.height) * self.width + texel(uv[0], self.width)]
    }

    /// Half as wide and high, each pixel the mean of four.
    fn halved(&self) -> Self {
        let (width, height) = ((self.width / 2).max(1), (self.height / 2).max(1));
        let at = |x: usize, y: usize| self.pixels[y.min(self.height - 1) * self.width + x.min(self.width - 1)];
        let pixels = (0..width * height)
            .map(|i| {
                let (x, y) = (i % width * 2, i / width * 2);
                let four = [at(x, y), at(x + 1, y), at(x, y + 1), at(x + 1, y + 1)];
                std::array::from_fn(|c| four.iter().map(|p| p[c]).sum::<f32>() / 4.0)
            })
            .collect();
        Self { width, height, pixels }
    }
}

impl Solid {
    /// Reads one of our own GLB files, with its textures brought down to `texture` wide.
    pub fn load(path: &Path, texture: usize) -> Result<Self> {
        let bytes = std::fs::read(path).with_context(|| format!("cannot read {}", path.display()))?;
        let gltf::Gltf { document, blob } = gltf::Gltf::from_slice(&bytes)?;
        let blob = blob.context("the model has no data")?;
        let primitive = document.meshes().next().and_then(|m| m.primitives().next()).context("the model is empty")?;
        let reader = primitive.reader(|_| Some(&blob));
        let positions: Vec<[f32; 3]> = reader.read_positions().context("no positions")?.collect();
        let uvs = reader.read_tex_coords(0).context("no UV map")?.into_f32().collect();
        let corners: Vec<u32> = reader.read_indices().context("no triangles")?.into_u32().collect();
        let normals = reader.read_normals().context("no normals")?.collect();
        let picture = |info: Option<gltf::texture::Info>| -> Result<Texture> {
            let source = info.context("the model has no textures")?.texture().source().source();
            let gltf::image::Source::View { view, .. } = source else {
                anyhow::bail!("the textures are not inside the file");
            };
            let pixels = image::load_from_memory(&blob[view.offset()..view.offset() + view.length()])?.to_rgb8();
            let mut picture = Texture {
                width: pixels.width() as usize,
                height: pixels.height() as usize,
                pixels: pixels.pixels().map(|p| p.0.map(|v| v as f32 / 255.0)).collect(),
            };
            while picture.width > texture {
                picture = picture.halved();
            }
            Ok(picture)
        };
        let material = primitive.material().pbr_metallic_roughness();
        let colours = picture(material.base_color_texture())?;
        let metal = picture(material.metallic_roughness_texture())?;
        let bound = |k: usize, pick: fn(f32, f32) -> f32| positions.iter().map(|p| p[k]).reduce(pick).unwrap_or(0.0);
        let (lo, hi): ([f32; 3], [f32; 3]) =
            (std::array::from_fn(|k| bound(k, f32::min)), std::array::from_fn(|k| bound(k, f32::max)));
        Ok(Self {
            uvs,
            triangles: corners.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect(),
            normals,
            colours,
            metal,
            centre: std::array::from_fn(|k| (lo[k] + hi[k]) / 2.0),
            radius: (0..3).map(|k| (hi[k] - lo[k]).powi(2)).sum::<f32>().sqrt() / 2.0,
            positions,
        })
    }

    /// The model seen from a turn and height in degrees; turn 0 looks at its front.
    /// `rim` is how strongly the edges shine: 1 is what a camera would see.
    pub fn draw(&self, view: [f32; 2], size: usize, rim: f32) -> Vec<Rgba> {
        let ([sin_a, sin_e], [cos_a, cos_e]) = (view.map(|v| v.to_radians().sin()), view.map(|v| v.to_radians().cos()));
        let right = [cos_a, 0.0, -sin_a];
        let up = [-sin_a * sin_e, cos_e, -cos_a * sin_e];
        let towards = [sin_a * cos_e, sin_e, cos_a * cos_e];
        let scale = size as f32 / 2.0 / self.radius;
        let seen: Vec<[f32; 3]> = self
            .positions
            .iter()
            .map(|p| {
                let along = |axis: [f32; 3]| (0..3).map(|k| (p[k] - self.centre[k]) * axis[k]).sum::<f32>();
                let half = size as f32 / 2.0;
                [half + along(right) * scale, half - along(up) * scale, along(towards)]
            })
            .collect();

        let mut nearest = vec![f32::MIN; size * size];
        let mut picture = vec![[0.0; 4]; size * size];
        for t in &self.triangles {
            let [a, b, c] = t.map(|i| seen[i as usize]);
            let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
            if area.abs() < 1e-9 {
                continue;
            }
            let span = |k: usize| {
                let lo = a[k].min(b[k]).min(c[k]).max(0.0) as usize;
                lo..(a[k].max(b[k]).max(c[k]).ceil().max(0.0) as usize).min(size)
            };
            for y in span(1) {
                for x in span(0) {
                    let p = [x as f32 + 0.5, y as f32 + 0.5];
                    let wb = ((p[0] - a[0]) * (c[1] - a[1]) - (p[1] - a[1]) * (c[0] - a[0])) / area;
                    let wc = ((b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])) / area;
                    let w = [1.0 - wb - wc, wb, wc];
                    let depth = w[0] * a[2] + w[1] * b[2] + w[2] * c[2];
                    let i = y * size + x;
                    if w.iter().any(|&v| v < 0.0) || depth <= nearest[i] {
                        continue;
                    }
                    nearest[i] = depth;
                    let uv = [0, 1].map(|k| (0..3).map(|n| self.uvs[t[n] as usize][k] * w[n]).sum::<f32>());
                    let normal = [0, 1, 2].map(|k| (0..3).map(|n| self.normals[t[n] as usize][k] * w[n]).sum::<f32>());
                    let facing = (0..3).map(|k| normal[k] * towards[k]).sum::<f32>().clamp(0.0, 1.0);
                    let [r, g, b] = in_white_light(self.colours.at(uv), self.metal.at(uv)[2], facing, rim);
                    picture[i] = [r, g, b, 1.0];
                }
            }
        }
        picture
    }
}

/// Paint, plus the white light its surface reflects: little head on, more at the edges.
fn in_white_light(colour: [f32; 3], metal: f32, facing: f32, rim: f32) -> [f32; 3] {
    let edge = rim * (1.0 - facing).powi(5);
    colour.map(|c| {
        let paint = to_linear(c);
        let head_on = REFLECTED + (paint - REFLECTED) * metal;
        let reflected = head_on + (1.0 - head_on) * edge;
        to_srgb(reflected + (1.0 - reflected) * paint * (1.0 - metal))
    })
}

pub fn to_linear(v: f32) -> f32 {
    if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

fn to_srgb(v: f32) -> f32 {
    if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }
}

pub fn save(picture: &[Rgba], size: usize, path: &Path) -> Result<()> {
    let image = RgbaImage::from_fn(size as u32, size as u32, |x, y| {
        image::Rgba(picture[y as usize * size + x as usize].map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8))
    });
    image.save(path).with_context(|| format!("cannot write {}", path.display()))
}
