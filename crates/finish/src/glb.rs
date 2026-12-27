//! Writes the finished model as a binary glTF file with its textures inside.

use crate::bake::Textures;
use crate::mesh::{bounds, Vec3};
use crate::unwrap::Unwrapped;
use anyhow::Result;
use serde_json::{json, Value};

const FLOAT: u32 = 5126;
const UNSIGNED_INT: u32 = 5125;
const VERTEX_DATA: u32 = 34962;
const INDEX_DATA: u32 = 34963;

/// The binary part of the file, and the list of where each piece of it sits.
#[derive(Default)]
struct Binary {
    bytes: Vec<u8>,
    views: Vec<Value>,
}

impl Binary {
    fn add(&mut self, data: impl IntoIterator<Item = u8>, target: Option<u32>) -> usize {
        let offset = self.bytes.len();
        self.bytes.extend(data);
        let mut view =
            json!({ "buffer": 0, "byteOffset": offset, "byteLength": self.bytes.len() - offset });
        if let Some(target) = target {
            view["target"] = json!(target);
        }
        pad(&mut self.bytes, 0);
        self.views.push(view);
        self.views.len() - 1
    }
}

fn pad(bytes: &mut Vec<u8>, with: u8) {
    bytes.resize(bytes.len().next_multiple_of(4), with);
}

fn floats(rows: &[impl AsRef<[f32]>]) -> Vec<u8> {
    rows.iter().flat_map(|r| r.as_ref().iter().flat_map(|v| v.to_le_bytes())).collect()
}

/// The engine's up is z; glTF's is y.
fn y_up(v: &Vec3) -> Vec3 {
    [v[0], v[2], -v[1]]
}

fn png(width: usize, height: usize, rgb: &[u8]) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, width as u32, height as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(rgb)?;
    Ok(out)
}

pub fn write(model: &Unwrapped, textures: &Textures) -> Result<Vec<u8>> {
    let positions: Vec<Vec3> = model.positions.iter().map(y_up).collect();
    let normals: Vec<Vec3> = model.normals.iter().map(y_up).collect();
    let (lo, hi) = bounds(&positions);

    let mut binary = Binary::default();
    let position = binary.add(floats(&positions), Some(VERTEX_DATA));
    let normal = binary.add(floats(&normals), Some(VERTEX_DATA));
    let uv = binary.add(floats(&model.uvs), Some(VERTEX_DATA));
    let index = binary.add(
        model.triangles.iter().flatten().flat_map(|i| i.to_le_bytes()),
        Some(INDEX_DATA),
    );
    let color = binary.add(png(textures.width, textures.height, &textures.base_color)?, None);
    let material =
        binary.add(png(textures.width, textures.height, &textures.metallic_roughness)?, None);

    let vertices = positions.len();
    let document = json!({
        "asset": { "version": "2.0", "generator": "a-real-3d-model-generator" },
        "scene": 0,
        "scenes": [{ "nodes": [0] }],
        "nodes": [{ "mesh": 0 }],
        "meshes": [{ "primitives": [{
            "attributes": { "POSITION": 0, "NORMAL": 1, "TEXCOORD_0": 2 },
            "indices": 3, "material": 0
        }] }],
        "accessors": [
            { "bufferView": position, "componentType": FLOAT, "count": vertices, "type": "VEC3", "min": lo, "max": hi },
            { "bufferView": normal, "componentType": FLOAT, "count": vertices, "type": "VEC3" },
            { "bufferView": uv, "componentType": FLOAT, "count": vertices, "type": "VEC2" },
            { "bufferView": index, "componentType": UNSIGNED_INT, "count": model.triangles.len() * 3, "type": "SCALAR" }
        ],
        "materials": [{ "pbrMetallicRoughness": {
            "baseColorTexture": { "index": 0 }, "metallicRoughnessTexture": { "index": 1 }
        } }],
        "textures": [{ "source": 0, "sampler": 0 }, { "source": 1, "sampler": 0 }],
        "samplers": [{}],
        "images": [
            { "bufferView": color, "mimeType": "image/png" },
            { "bufferView": material, "mimeType": "image/png" }
        ],
        "bufferViews": binary.views,
        "buffers": [{ "byteLength": binary.bytes.len() }]
    });

    let mut text = serde_json::to_vec(&document)?;
    pad(&mut text, b' ');
    let total = 12 + 8 + text.len() + 8 + binary.bytes.len();
    let mut out = Vec::with_capacity(total);
    out.extend(b"glTF");
    out.extend(2u32.to_le_bytes());
    out.extend((total as u32).to_le_bytes());
    for (kind, chunk) in [(b"JSON", &text), (b"BIN\0", &binary.bytes)] {
        out.extend((chunk.len() as u32).to_le_bytes());
        out.extend(kind);
        out.extend(chunk);
    }
    Ok(out)
}
