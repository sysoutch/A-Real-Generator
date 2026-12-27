//! Finds the object with BiRefNet (MIT licence) through ONNX Runtime.

use anyhow::{ensure, Context, Result};
use image::imageops::{self, FilterType};
use image::{GrayImage, Luma, RgbaImage};
use ort::session::Session;
use ort::value::Tensor;
use std::path::Path;

/// The network was trained on squares of this size.
const SIDE: u32 = 1024;
/// Mean and spread of its training pictures, for red, green and blue.
const MEAN: [f32; 3] = [0.485, 0.456, 0.406];
const SPREAD: [f32; 3] = [0.229, 0.224, 0.225];

pub struct Cutter(Session);

impl Cutter {
    pub fn load(model: &Path) -> Result<Self> {
        ensure!(model.exists(), "the cutout model is missing: {}", model.display());
        // Everything stays on this computer, so no usage reports either.
        let environment = ort::init().with_telemetry(false).build()?;
        let session =
            Session::builder(&environment)?.commit_from_file(model).context("cannot load the cutout model")?;
        Ok(Self(session))
    }

    /// White where the object is, black elsewhere.
    pub fn mask(&mut self, picture: &RgbaImage) -> Result<GrayImage> {
        let square = imageops::resize(picture, SIDE, SIDE, FilterType::Triangle);
        let input: Vec<f32> = (0..3)
            .flat_map(|c| square.pixels().map(move |p| (p[c] as f32 / 255.0 - MEAN[c]) / SPREAD[c]))
            .collect();
        let shape = [1usize, 3, SIDE as usize, SIDE as usize];
        let outputs = self.0.run(ort::inputs![Tensor::from_array((shape, input))?])?;
        let (_, scores) = outputs[0].try_extract_tensor::<f32>()?;
        ensure!(scores.len() == (SIDE * SIDE) as usize, "the cutout model gave {} values", scores.len());
        Ok(GrayImage::from_fn(SIDE, SIDE, |x, y| {
            let score = scores[(y * SIDE + x) as usize];
            Luma([(255.0 / (1.0 + (-score).exp())).round() as u8])
        }))
    }
}
