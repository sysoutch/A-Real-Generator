//! Where the engine programs are, how they are called, and how their progress is read.

use crate::settings::Recipe;
use std::env::consts::EXE_SUFFIX;
use std::path::{Path, PathBuf};
use std::process::Command;

const SIDE: u32 = 1024; // what the 3D engine looks at
const STEPS: u32 = 8; // Z-Image-Turbo is made for few steps
const GUIDANCE: &str = "1.0"; // and for no extra guidance
/// Keeps the object whole and alone, which is what turns into a good model.
const FOR_MODELS: &str = "A single object, fully in view and centered, seen slightly from above at a three-quarter angle. \
    Plain light grey studio background, soft even lighting, no strong shadows, sharp focus, no text.";

/// Where the system looks for the libraries of a program.
const LIBRARY_VARIABLE: &str = if cfg!(windows) { "PATH" } else { "LD_LIBRARY_PATH" };
/// Beside the app in a release. In the project folder it is in `vendor/` instead, where it was built.
const RELEASE_ENGINE: &str = "engine-3d";

#[derive(Clone, Debug)]
pub struct Tools {
    pub picture: PathBuf,
    pub cutout: PathBuf,
    pub shape: PathBuf,
    pub paint: PathBuf,
    pub finish: PathBuf,
    /// Folders the 3D engine loads its libraries from.
    pub libraries: Vec<PathBuf>,
    /// Where the app unpacks what it downloads: the picture engine, and the NVIDIA libraries of both engines.
    pub downloaded: PathBuf,
}

impl Tools {
    /// `root` is the project folder, `programs` the one with our own built programs.
    pub fn in_project(root: &Path, programs: &Path) -> Self {
        let engine = root.join("vendor/trellis-ggml/build");
        let libraries = vec![engine.clone(), engine.join("bin")];
        Self::new(programs, &root.join("vendor/sd-cpp"), &engine.join("examples"), libraries)
    }

    pub fn is_release(programs: &Path) -> bool {
        programs.join(RELEASE_ENGINE).is_dir()
    }

    /// A release brings the 3D engine along, but not the NVIDIA libraries: they are most of its size, and the
    /// picture engine needs the same ones. Both come into `home`. The 3D engine's own folder is searched
    /// first, because the picture engine has other versions of libraries with the same names.
    pub fn in_release(home: &Path, programs: &Path) -> Self {
        let engine = programs.join(RELEASE_ENGINE);
        let downloaded = home.join("engine-pictures");
        Self::new(programs, &downloaded, &engine, vec![engine.clone(), downloaded.clone()])
    }

    fn new(programs: &Path, downloaded: &Path, engine: &Path, libraries: Vec<PathBuf>) -> Self {
        let program = |folder: &Path, name: &str| folder.join(format!("{name}{EXE_SUFFIX}"));
        Self {
            picture: program(downloaded, "sd-cli"),
            cutout: program(programs, "cutout"),
            shape: program(engine, "t2_generate"),
            paint: program(engine, "t2_texture"),
            finish: program(programs, "mesh-finish"),
            libraries,
            downloaded: downloaded.into(),
        }
    }

    /// Our own programs and the 3D engine, which are built and not downloaded.
    pub fn missing_builds(&self) -> Vec<String> {
        [&self.cutout, &self.shape, &self.paint, &self.finish]
            .into_iter()
            .filter(|p| !p.exists())
            .filter_map(|p| Some(p.file_name()?.to_string_lossy().into_owned()))
            .collect()
    }

    fn engine(&self, program: &Path, models: &Path) -> Command {
        let mut command = with_libraries(program, &self.libraries);
        command.arg("--models-dir").arg(models.join("trellis"));
        command
    }

    // File names below are relative: the programs run inside the item's folder, because the
    // engines cannot open paths with letters such as ä.

    pub fn make_picture(&self, models: &Path, prompt: &str, exact: bool, seed: u32) -> Command {
        let models = models.join("image");
        let mut command = with_libraries(&self.picture, std::slice::from_ref(&self.downloaded));
        command
            .arg("--diffusion-model").arg(models.join("z_image_turbo-Q8_0.gguf"))
            .arg("--llm").arg(models.join("Qwen3-4B-Q8_0.gguf"))
            .arg("--vae").arg(models.join("ae.safetensors"))
            .args(["--prompt", &full_prompt(prompt, exact)])
            .args(["--width", &SIDE.to_string(), "--height", &SIDE.to_string()])
            .args(["--steps", &STEPS.to_string(), "--cfg-scale", GUIDANCE, "--seed", &seed.to_string()])
            .args(["--disable-image-metadata", "--output", "picture.png"]);
        command
    }

    pub fn cut_out(&self, models: &Path) -> Command {
        let mut command = Command::new(&self.cutout);
        command.arg(models.join("cutout/birefnet_fp16.onnx")).args(["picture.png", "object.png"]);
        command
    }

    pub fn make_shape(&self, models: &Path, recipe: &Recipe, seed: u32) -> Command {
        let mut command = self.engine(&self.shape, models);
        command
            .args(["--input", "object.png", "--out-mesh", "0.t2mesh", "--save-grid", "shape.t2grid"])
            .args(["--quality", recipe.quality.engine_name(), "--seed", &seed.to_string()]);
        command
    }

    /// Paints the shape of version 0 again with another seed.
    pub fn paint(&self, models: &Path, recipe: &Recipe, version: u32, seed: u32) -> Command {
        let mut command = self.engine(&self.paint, models);
        command
            .args(["--input", "object.png", "--mesh", "0.t2mesh", "--grid", "shape.t2grid"])
            .args(["--out-mesh", &format!("{version}.t2mesh")])
            .args(["--quality", recipe.quality.engine_name(), "--seed", &seed.to_string()]);
        command
    }

    pub fn finish(&self, recipe: &Recipe, version: u32) -> Command {
        let mut command = Command::new(&self.finish);
        command
            .args([format!("{version}.t2mesh"), format!("{version}.glb")])
            .args(["--triangles", &recipe.triangles.to_string(), "--texture", &recipe.texture.to_string()]);
        command
    }
}

fn with_libraries(program: &Path, folders: &[PathBuf]) -> Command {
    let mut command = Command::new(program);
    let inherited = std::env::var_os(LIBRARY_VARIABLE);
    let inherited = inherited.iter().flat_map(std::env::split_paths);
    if let Ok(all) = std::env::join_paths(folders.iter().cloned().chain(inherited)) {
        command.env(LIBRARY_VARIABLE, all);
    }
    command
}

fn full_prompt(prompt: &str, exact: bool) -> String {
    let prompt = prompt.trim();
    if exact { prompt.into() } else { format!("{}. {FOR_MODELS}", prompt.trim_end_matches('.')) }
}

/// Share of the picture that is done. Loading also draws bars, but counts bytes per second.
pub fn picture_progress(line: &str) -> Option<f32> {
    if line.contains("vae_decode completed") {
        return Some(0.98);
    }
    if !line.contains("it/s") && !line.contains("s/it") {
        return None;
    }
    let (done, total) = line.rsplit_once('|')?.1.split_once(" -")?.0.trim().split_once('/')?;
    let share = done.trim().parse::<f32>().ok()? / total.trim().parse::<f32>().ok()?;
    Some(0.15 + 0.8 * share)
}

/// Where each stage of the 3D engine begins and ends, as shares of its running time.
/// Measured on the RTX 3090: the dragon (fast) and the chair (fine).
const FAST: &[(u32, f32, f32)] = &[(2, 0.12, 0.49), (4, 0.55, 0.71), (10, 0.76, 0.94)];
const FINE: &[(u32, f32, f32)] = &[(2, 0.03, 0.13), (4, 0.15, 0.19), (8, 0.20, 0.51), (10, 0.63, 0.91)];
/// Painting only has the last stage.
const PAINT: &[(u32, f32, f32)] = &[(10, 0.45, 0.85)];

#[derive(Clone, Copy)]
pub enum EngineRun {
    Fast,
    Fine,
    Paint,
}

/// Reads lines such as "stage 2  step 5/12".
pub fn engine_progress(line: &str, run: EngineRun) -> Option<f32> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let ["stage", stage, "step", step] = words.as_slice() else { return None };
    let (done, total) = step.split_once('/')?;
    let (done, total): (f32, f32) = (done.parse().ok()?, total.parse().ok()?);
    let stage: u32 = stage.parse().ok()?;
    let stages = match run {
        EngineRun::Fast => FAST,
        EngineRun::Fine => FINE,
        EngineRun::Paint => PAINT,
    };
    let &(_, from, to) = stages.iter().find(|s| s.0 == stage)?;
    (total > 0.0).then(|| from + (to - from) * done / total)
}
