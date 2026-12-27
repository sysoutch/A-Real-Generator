//! What each kind of job does.

use crate::catalogue::{self, Download};
use crate::compare::compare;
use crate::engines::{engine_progress, picture_progress, EngineRun};
use crate::files::{ensure_space, now_ms, size_text};
use crate::jobs::{Context_, Request};
use crate::library::{Item, Model, Version};
use crate::process::run;
use crate::settings::{Quality, Recipe};
use anyhow::{bail, ensure, Context, Result};
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering::Relaxed};
use std::time::Duration;

/// Room the raw meshes of one job may need; they are deleted at the end.
const SCRATCH: u64 = 3_000_000_000;
/// Kept free on the drive after a download.
const SPARE: u64 = 2_000_000_000;
/// Each finishing program already uses several processor cores.
const FINISH_AT_ONCE: usize = 3;
/// How often a download's progress is read.
const DOWNLOAD_CHECK: Duration = Duration::from_millis(400);

pub(crate) fn perform(context: &Context_, request: &Request) -> Result<()> {
    match request {
        Request::Picture { prompt, exact, seed } => picture(context, prompt, *exact, *seed),
        Request::Model { item, recipe, seed } => model(context, item, recipe, *seed),
        Request::Download { pack } => download(context, pack),
    }
}

fn picture(context: &Context_, prompt: &str, exact: bool, seed: u32) -> Result<()> {
    let item = context.library.create(prompt, Some(prompt), exact, seed)?;
    let folder = context.library.path(&item.id)?;
    let result = (|| {
        let mut command = context.tools.make_picture(&context.settings.models_folder, prompt, exact, seed);
        run(command.current_dir(&folder), "The picture engine", &folder.join("picture.log"), context.stop, |line| {
            if let Some(share) = picture_progress(line) {
                context.report.done(share);
            }
        })?;
        ensure!(folder.join("picture.png").exists(), "The picture engine ended without a picture");
        context.library.save(&item)
    })();
    match result {
        Ok(()) => {
            context.report.item(&item.id);
            Ok(())
        }
        Err(error) => {
            // Nothing in it is worth keeping: the folder was made for this picture.
            let _ = std::fs::remove_dir_all(&folder);
            Err(error)
        }
    }
}

const CUT: usize = 0;
const SHAPE: usize = 1;

pub(crate) fn model_steps(recipe: &Recipe) -> Vec<String> {
    let mut steps = vec!["Cutting out the object".to_string(), "Building the shape".into()];
    if recipe.versions > 1 {
        steps.push("Painting more versions".into());
    }
    steps.push("Making the UV map".into());
    steps.push("Comparing colours".into());
    steps
}

/// How long the parts take, in seconds on the RTX 3090, to turn into shares of the whole.
struct Plan {
    cut: f32,
    shape: f32,
    paint: f32,
    finish: f32,
    compare: f32,
}

impl Plan {
    fn new(recipe: &Recipe) -> Self {
        let (shape, paint) = match recipe.quality {
            Quality::Fast => (60.0, 23.0),
            Quality::Fine => (190.0, 70.0),
        };
        let rounds = recipe.versions.div_ceil(FINISH_AT_ONCE as u32) as f32;
        Self { cut: 14.0, shape, paint: paint * (recipe.versions - 1) as f32, finish: 18.0 * rounds, compare: 2.0 }
    }
    fn total(&self) -> f32 {
        self.cut + self.shape + self.paint + self.finish + self.compare
    }
}

fn model(context: &Context_, id: &str, recipe: &Recipe, seed: u32) -> Result<()> {
    let started = now_ms();
    let source = context.library.get(id)?;
    // Another model never replaces the first: it becomes an item of its own, saved once it is done.
    let again = source.model.is_some();
    let item = if again { context.library.copy_picture(&source)? } else { source };
    let folder = context.library.path(&item.id)?;
    let result = build(context, &folder, recipe, seed);
    remove_scratch(&folder);
    match result {
        Ok(mut model) => {
            model.seconds = ((now_ms() - started) / 1000) as u32;
            // Read again: it may have been renamed meanwhile.
            let name = context.library.get(id)?.name;
            context.library.save(&Item { name, model: Some(model), ..item.clone() })?;
            context.report.item(&item.id);
            Ok(())
        }
        Err(error) if again => {
            let _ = std::fs::remove_dir_all(&folder);
            Err(error)
        }
        Err(error) => {
            for version in 0..recipe.versions {
                let _ = std::fs::remove_file(folder.join(format!("{version}.glb")));
                let _ = std::fs::remove_file(folder.join(format!("{version}.png")));
            }
            Err(error)
        }
    }
}

/// The raw meshes are 40 to 300 MB each and not needed once the model is finished.
fn remove_scratch(folder: &Path) {
    for file in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        if file.path().extension().is_some_and(|e| e == "t2mesh" || e == "t2grid") {
            let _ = std::fs::remove_file(file.path());
        }
    }
}

fn build(context: &Context_, folder: &Path, recipe: &Recipe, seed: u32) -> Result<Model> {
    ensure_space(folder, SCRATCH)?;
    let Context_ { tools, stop, report, .. } = context;
    let models = &context.settings.models_folder;
    let plan = Plan::new(recipe);
    let mut before = 0.0;
    let share = |before: f32, length: f32, part: f32| report.done((before + length * part) / plan.total());

    report.step(CUT);
    run(tools.cut_out(models).current_dir(folder), "The background removal", &folder.join("cutout.log"), stop, |_| {})?;
    before += plan.cut;
    share(before, 0.0, 0.0);

    report.step(SHAPE);
    let quality = if recipe.quality == Quality::Fast { EngineRun::Fast } else { EngineRun::Fine };
    run(tools.make_shape(models, recipe, seed).current_dir(folder), "The 3D engine", &folder.join("shape.log"), stop, |line| {
        if let Some(part) = engine_progress(line, quality) {
            share(before, plan.shape, part);
        }
    })?;
    before += plan.shape;
    share(before, 0.0, 0.0);

    let mut step = SHAPE;
    if recipe.versions > 1 {
        step += 1;
        report.step(step);
    }
    let each = plan.paint / (recipe.versions - 1).max(1) as f32;
    for version in 1..recipe.versions {
        report.detail(format!("{} of {}", version + 1, recipe.versions));
        let mut command = tools.paint(models, recipe, version, seed.wrapping_add(version));
        run(command.current_dir(folder), "The 3D engine", &folder.join(format!("paint{version}.log")), stop, |line| {
            if let Some(part) = engine_progress(line, EngineRun::Paint) {
                share(before, each, part);
            }
        })?;
        before += each;
        share(before, 0.0, 0.0);
    }

    step += 1;
    report.step(step);
    let uv_pieces = finish_all(context, folder, recipe, |finished| {
        share(before, plan.finish, finished as f32 / recipe.versions as f32);
    })?;

    step += 1;
    report.step(step);
    stop.check()?;
    let glbs: Vec<_> = (0..recipe.versions).map(|v| folder.join(format!("{v}.glb"))).collect();
    let compared = compare(&folder.join("object.png"), &glbs)?;
    let versions = compared.off.iter().enumerate().map(|(v, &off)| Version {
        glb: format!("{v}.glb"),
        preview: format!("{v}.png"),
        seed: seed.wrapping_add(v as u32),
        off,
    });
    report.done(1.0);
    Ok(Model {
        recipe: recipe.clone(),
        versions: versions.collect(),
        chosen: compared.closest(),
        closest: compared.closest(),
        triangles: compared.triangles,
        uv_pieces,
        view: compared.view,
        seconds: 0,
    })
}

/// Finishes all versions, a few at a time. Returns the number of UV pieces, which they share.
fn finish_all(context: &Context_, folder: &Path, recipe: &Recipe, on_finished: impl Fn(usize) + Sync) -> Result<Option<u32>> {
    let (next, finished, pieces) = (AtomicU32::new(0), AtomicUsize::new(0), AtomicU32::new(0));
    let work = || -> Result<()> {
        loop {
            let version = next.fetch_add(1, Relaxed);
            if version >= recipe.versions {
                return Ok(());
            }
            let mut command = context.tools.finish(recipe, version);
            let log = folder.join(format!("finish{version}.log"));
            run(command.current_dir(folder), "The UV step", &log, context.stop, |line| {
                if let Some(count) = uv_pieces(line) {
                    pieces.store(count, Relaxed);
                }
            })?;
            on_finished(finished.fetch_add(1, Relaxed) + 1);
        }
    };
    std::thread::scope(|scope| {
        let workers: Vec<_> = (0..FINISH_AT_ONCE).map(|_| scope.spawn(work)).collect();
        workers.into_iter().try_for_each(|w| w.join().unwrap_or_else(|_| bail!("Something went wrong inside the app")))
    })?;
    Ok(Some(pieces.into_inner()).filter(|&count| count > 0))
}

/// From "Report { triangles: 50000, charts: 54, ... }".
fn uv_pieces(line: &str) -> Option<u32> {
    line.split_once("charts: ")?.1.split(',').next()?.trim().parse().ok()
}

fn download(context: &Context_, id: &str) -> Result<()> {
    let models = &context.settings.models_folder;
    let engine = &context.tools.picture;
    let pack = catalogue::packs().into_iter().find(|p| p.id == id).context("unknown download")?;
    let state = catalogue::state(&pack, models, engine);
    ensure_space(models, state.missing + SPARE)?;
    let total = pack.files.iter().map(|f| f.size).sum::<u64>();
    let mut before = 0;
    for file in &pack.files {
        if !catalogue::is_ready(file, models, engine) {
            fetch(context, file, before, total)?;
        }
        before += file.size;
    }
    let archives: Vec<&Download> = pack.files.iter().filter(|f| f.archive).collect();
    if !archives.is_empty() && !engine.exists() {
        unpack(context, &archives, engine)?;
    }
    context.report.done(1.0);
    Ok(())
}

/// Downloads one file, continuing where an earlier try stopped, and checks it before use.
fn fetch(context: &Context_, file: &Download, before: u64, total: u64) -> Result<()> {
    let models = &context.settings.models_folder;
    let part = catalogue::part_path(file, models);
    let folder = part.parent().context("no folder")?;
    std::fs::create_dir_all(folder)?;
    let have = || part.metadata().map_or(0, |m| m.len());
    let tell = || {
        let now = before + have();
        context.report.detail(format!("{} of {}", size_text(now), size_text(total)));
        context.report.done(now as f32 / total as f32);
    };
    if have() < file.size {
        let log = models.join("download.log");
        // curl comes with Windows. It prints nothing here, so the file itself shows the progress.
        let mut curl = Command::new("curl.exe");
        curl.args(["-sSL", "--fail", "--retry", "5", "--retry-delay", "5", "-C", "-", "-o"]).arg(&part).arg(&file.url);
        std::thread::scope(|scope| {
            let (ended, wait) = std::sync::mpsc::channel::<()>();
            scope.spawn(move || {
                while wait.recv_timeout(DOWNLOAD_CHECK) == Err(std::sync::mpsc::RecvTimeoutError::Timeout) {
                    tell();
                }
            });
            let result = run(&mut curl, "The download", &log, context.stop, |_| {});
            drop(ended);
            result
        })
        .map_err(|error| match error.downcast::<crate::process::EngineFailed>() {
            Ok(failed) => anyhow::anyhow!(
                "The download stopped: {}. Start it again to continue where it left off",
                failed.tail.last().map_or("no answer", String::as_str)
            ),
            Err(other) => other,
        })?;
    }
    context.report.detail("Checking the file".into());
    if have() != file.size || checksum(context, &part)? != file.sha256 {
        std::fs::remove_file(&part)?;
        bail!("A downloaded file was damaged and has been removed. Start the download again");
    }
    let finished = part.with_extension(""); // drops ".part"
    std::fs::rename(&part, &finished).with_context(|| format!("cannot write {}", finished.display()))
}

fn checksum(context: &Context_, path: &Path) -> Result<String> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; 1 << 20];
    loop {
        context.stop.check()?;
        match file.read(&mut buffer)? {
            0 => break,
            count => hasher.update(&buffer[..count]),
        }
    }
    Ok(format!("{:x}", hasher.finalize()))
}

/// Unpacks into a new folder first, so the engine folder is either complete or not there.
fn unpack(context: &Context_, archives: &[&Download], engine: &Path) -> Result<()> {
    context.report.detail("Unpacking".into());
    let target = engine.parent().context("no folder")?;
    let fresh = target.with_extension("new");
    if fresh.exists() {
        std::fs::remove_dir_all(&fresh)?;
    }
    std::fs::create_dir_all(&fresh)?;
    for archive in archives {
        let zip = catalogue::part_path(archive, &context.settings.models_folder).with_extension("");
        let mut tar = Command::new("tar.exe"); // Windows' own, which reads zip files
        tar.arg("-xf").arg(&zip).arg("-C").arg(&fresh);
        run(&mut tar, "Unpacking", &fresh.join("unpack.log"), context.stop, |_| {})?;
        std::fs::remove_file(&zip)?;
    }
    std::fs::rename(&fresh, target).with_context(|| format!("cannot write {}", target.display()))?;
    ensure!(engine.exists(), "The picture engine is missing after unpacking");
    Ok(())
}
