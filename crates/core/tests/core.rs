use core3d::catalogue::{self, packs};
use core3d::engines::{engine_progress, picture_progress, EngineRun, Tools};
use core3d::jobs::{Job, Request, Runner, Setup, State};
use core3d::library::Library;
use core3d::settings::{Quality, Recipe, Settings};
use image::{Rgba, RgbaImage};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, Once};
use std::time::{Duration, Instant};
use tempfile::TempDir;

const FAKE: &str = env!("CARGO_BIN_EXE_fake-engine");

/// A folder whose name the real engines could not open.
struct Home {
    folder: TempDir,
}

/// A red box as a picture and as a finished model, which the fake engines hand out.
fn prepare_fakes() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let folder = std::env::temp_dir().join(format!("core3d-fakes-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let picture = folder.join("picture.png");
        red_box_picture().save(&picture).unwrap();
        let glb = folder.join("box.glb");
        let settings = finish::Settings { triangles: 500, texture: 256, grid: 48 };
        std::fs::write(&glb, finish::finish(&box_mesh(), &settings).unwrap().0).unwrap();
        std::env::set_var("FAKE_PICTURE", picture);
        std::env::set_var("FAKE_GLB", glb);
    });
}

fn red_box_picture() -> RgbaImage {
    RgbaImage::from_fn(200, 200, |x, y| {
        let inside = (50..150).contains(&x) && (50..150).contains(&y);
        Rgba(if inside { [255, 0, 0, 255] } else { [0; 4] })
    })
}

fn box_mesh() -> finish::mesh::DenseMesh {
    let corner = |i: usize| [1, 2, 4].map(|bit| if i & bit == 0 { -0.5f32 } else { 0.5 });
    let faces = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
    finish::mesh::DenseMesh {
        positions: (0..8).map(corner).collect(),
        colors: vec![[1.0, 0.0, 0.0, 0.0, 0.6, 1.0]; 8],
        triangles: faces.iter().flat_map(|&[a, b, c, d]| [[a, b, c], [a, c, d]]).collect(),
    }
}

impl Home {
    fn new() -> Self {
        prepare_fakes();
        let folder = tempfile::Builder::new().prefix("core3d").tempdir().unwrap();
        let settings = Settings { library_folder: folder.path().join("Müllers Galerie"), ..Settings::defaults(folder.path()) };
        settings.save(folder.path()).unwrap();
        Self { folder }
    }
    fn path(&self) -> &Path {
        self.folder.path()
    }
    /// Empty files of the right size stand for the real ones, and fake programs for the engines.
    fn with_files(self) -> Self {
        for file in packs().iter().flat_map(|p| &p.files) {
            let path = match file.key_file {
                Some(key_file) => self.engines().join(key_file),
                None => self.path().join("models").join(file.path),
            };
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            if file.key_file.is_some() {
                std::fs::copy(FAKE, path).unwrap();
            } else {
                make_sparse(&path, file.size);
            }
        }
        self
    }
    fn engines(&self) -> PathBuf {
        self.path().join("engines")
    }
    fn runner(&self) -> (Runner, Arc<Mutex<Vec<Vec<Job>>>>) {
        let program = PathBuf::from(FAKE);
        let tools = Tools {
            picture: self.engines().join(format!("sd-cli{}", std::env::consts::EXE_SUFFIX)),
            cutout: program.clone(), shape: program.clone(), paint: program.clone(), finish: program,
            libraries: vec![], downloaded: self.engines(),
        };
        let seen = Arc::new(Mutex::new(vec![]));
        let record = seen.clone();
        let setup = Setup { home: self.path().into(), tools };
        (Runner::start(setup, move |jobs| record.lock().unwrap().push(jobs.to_vec())), seen)
    }
}

/// Takes no real disk space.
fn make_sparse(path: &Path, size: u64) {
    std::fs::File::create(path).unwrap();
    if cfg!(windows) {
        let done = std::process::Command::new("fsutil").args(["sparse", "setflag"]).arg(path).output().unwrap();
        assert!(done.status.success());
    }
    std::fs::OpenOptions::new().write(true).open(path).unwrap().set_len(size).unwrap();
}

fn sentence(text: &str) -> Request {
    Request::Picture { prompt: text.into(), exact: false, seed: 7 }
}

fn wait_for(runner: &Runner, id: u64, wanted: impl Fn(&Job) -> bool) -> Job {
    let start = Instant::now();
    loop {
        let job = runner.jobs().into_iter().find(|j| j.id == id).unwrap();
        if wanted(&job) {
            return job;
        }
        assert!(start.elapsed() < Duration::from_secs(30), "still {job:?}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn ended(job: &Job) -> bool {
    !matches!(job.state, State::Waiting | State::Working)
}

#[test]
fn a_sentence_becomes_a_picture_and_then_a_model() {
    let home = Home::new().with_files();
    let (runner, seen) = home.runner();
    let id = runner.submit(sentence("Ein rotes Kästchen")).unwrap();
    let job = wait_for(&runner, id, ended);
    assert_eq!(job.state, State::Done, "{:?}", job.problem);
    let item = runner.library().get(&job.item.unwrap()).unwrap();
    assert_eq!((item.name.as_str(), item.seed), ("Ein rotes Kästchen", 7));

    let recipe = Recipe { versions: 3, ..Recipe::default() };
    let id = runner.submit(Request::Model { item: item.id.clone(), recipe, seed: 5 }).unwrap();
    let job = wait_for(&runner, id, ended);
    assert_eq!(job.state, State::Done, "{:?}", job.problem);
    assert_eq!(job.item.as_ref(), Some(&item.id));
    let model = runner.library().get(&item.id).unwrap().model.unwrap();
    assert_eq!(model.versions.iter().map(|v| v.seed).collect::<Vec<_>>(), [5, 6, 7]);
    assert_eq!(model.uv_pieces, Some(6));
    assert!(model.triangles > 0 && model.versions.iter().all(|v| v.off.is_some_and(f32::is_finite)), "{model:?}");

    let folder = runner.library().path(&item.id).unwrap();
    let saved = home.path().join("Gespeichert ü.glb");
    runner.library().choose(&item.id, 1).unwrap();
    runner.library().export(&item.id, &saved).unwrap();
    assert_eq!(std::fs::read(saved).unwrap(), std::fs::read(folder.join("1.glb")).unwrap());
    assert!(folder.join("2.glb").exists() && folder.join("2.png").exists());
    let raw = std::fs::read_dir(&folder).unwrap().flatten().filter(|f| f.path().extension().is_some_and(|e| e == "t2mesh" || e == "t2grid"));
    assert_eq!(raw.count(), 0, "raw meshes are left behind");
    // Progress never goes backwards.
    let shares: Vec<f32> = seen.lock().unwrap().iter().flatten().filter(|j| j.id == id).map(|j| j.done).collect();
    assert!(shares.windows(2).all(|w| w[0] <= w[1]) && shares.last() == Some(&1.0));
}

#[test]
fn another_model_of_the_same_picture_is_a_new_item() {
    let home = Home::new().with_files();
    let (runner, _) = home.runner();
    let id = runner.submit(sentence("box")).unwrap();
    let item = wait_for(&runner, id, ended).item.unwrap();
    let request = || Request::Model { item: item.clone(), recipe: Recipe { versions: 1, ..Recipe::default() }, seed: 1 };
    let first = runner.submit(request()).unwrap();
    assert!(runner.submit(request()).is_err(), "the same picture twice at once");
    wait_for(&runner, first, ended);
    let second = runner.submit(request()).unwrap();
    let job = wait_for(&runner, second, ended);
    assert_ne!(job.item.unwrap(), item);
    assert_eq!(runner.library().list().iter().filter(|i| i.model.is_some()).count(), 2);
}

#[test]
fn a_failed_second_model_leaves_nothing_behind() {
    let home = Home::new().with_files();
    let (runner, seen) = home.runner();
    let id = runner.submit(sentence("box")).unwrap();
    let item = wait_for(&runner, id, ended).item.unwrap();
    let request = || Request::Model { item: item.clone(), recipe: Recipe { versions: 1, ..Recipe::default() }, seed: 1 };
    let id = runner.submit(request()).unwrap();
    wait_for(&runner, id, ended);
    let folder = runner.library().path(&item).unwrap();
    let first = runner.library().get(&item).unwrap();
    // The stand-in for the cut-out program copies the picture, so this one is empty for the comparison.
    RgbaImage::new(64, 64).save(folder.join("picture.png")).unwrap();
    let id = runner.submit(request()).unwrap();
    assert_eq!(wait_for(&runner, id, ended).state, State::Failed);
    assert_eq!(runner.library().list(), [first]);
    assert_eq!(std::fs::read_dir(runner.settings().library_folder).unwrap().count(), 1);
    let working = seen.lock().unwrap().iter().flatten().filter(|j| j.id == id).all(|j| j.item.as_ref() == Some(&item));
    assert!(working, "the window must see the work on the picture it was started from");
}

#[test]
fn cancelling_ends_the_program_and_the_next_job_runs() {
    let home = Home::new().with_files();
    let (runner, _) = home.runner();
    let hanging = runner.submit(sentence("HANG")).unwrap();
    let waiting = runner.submit(sentence("never made")).unwrap();
    let last = runner.submit(sentence("made")).unwrap();
    let library = runner.settings().library_folder;
    let pid = || {
        let item = std::fs::read_dir(&library).ok()?.flatten().next()?;
        std::fs::read_to_string(item.path().join("pid")).ok()?.parse::<u32>().ok()
    };
    let start = Instant::now();
    let pid = loop {
        if let Some(pid) = pid() {
            break pid;
        }
        assert!(start.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(10));
    };
    assert_eq!(runner.jobs()[1].state, State::Waiting, "only one job may run at a time");
    runner.cancel(waiting);
    runner.cancel(hanging);
    assert_eq!(wait_for(&runner, hanging, ended).state, State::Cancelled);
    assert_eq!(wait_for(&runner, waiting, ended).state, State::Cancelled);
    assert_eq!(wait_for(&runner, last, ended).state, State::Done);
    assert!(!is_running(pid), "the program is still running");
    assert_eq!(runner.library().list().len(), 1);
    assert_eq!(std::fs::read_dir(&library).unwrap().count(), 1, "folders of cancelled pictures are left behind");
}

#[test]
fn failures_are_explained() {
    let home = Home::new().with_files();
    let (runner, _) = home.runner();
    let crash = runner.submit(sentence("CRASH")).unwrap();
    let memory = runner.submit(sentence("MEMORY")).unwrap();
    let problem = wait_for(&runner, crash, ended).problem.unwrap();
    assert!(problem.message.contains("picture engine"), "{problem:?}");
    assert!(problem.log.last().unwrap().contains("something odd"));
    let problem = wait_for(&runner, memory, ended).problem.unwrap();
    assert!(problem.message.contains("out of memory") && problem.hint.unwrap().contains("Fast"));
}

#[test]
fn nothing_starts_without_its_files_or_with_an_empty_prompt() {
    let home = Home::new();
    let (runner, _) = home.runner();
    assert!(runner.submit(sentence("box")).unwrap_err().to_string().contains("not downloaded"));
    let home = home.with_files();
    let (runner, _) = home.runner();
    assert!(runner.submit(sentence("  ")).is_err());
    assert!(runner.submit(Request::Model { item: "../..".into(), recipe: Recipe::default(), seed: 0 }).is_err());
    let too_many = Recipe { versions: 99, ..Recipe::default() };
    let item = runner.library().create("x", None, false, 0).unwrap();
    runner.library().save(&item).unwrap();
    assert!(runner.submit(Request::Model { item: item.id, recipe: too_many, seed: 0 }).is_err());
}

#[test]
fn half_a_file_is_not_ready_and_only_the_rest_is_missing() {
    let home = Home::new();
    let pack = packs().into_iter().find(|p| p.id == "cutout").unwrap();
    let models = home.path().join("models");
    let state = || catalogue::state(&pack, &models, &home.engines());
    assert_eq!((state().ready, state().missing), (false, 489666272));
    std::fs::create_dir_all(models.join("cutout")).unwrap();
    std::fs::write(catalogue::part_path(&pack.files[0], &models), [0; 1000]).unwrap();
    assert_eq!((state().ready, state().missing), (false, 489665272));
    std::fs::write(models.join(pack.files[0].path), [0; 1000]).unwrap();
    assert!(!state().ready, "a file of the wrong size counts as ready");
}

#[test]
fn nothing_is_downloaded_twice() {
    let packs = packs();
    let mut files: Vec<&str> = packs.iter().flat_map(|p| &p.files).map(|f| f.path).collect();
    files.sort();
    let all = files.len();
    files.dedup();
    assert_eq!(files.len(), all);
}

/// The libraries of the graphics card belong to both engines, and an older version of the app may have fetched them.
#[test]
fn both_engines_wait_for_the_graphics_card_libraries() {
    let home = Home::new().with_files();
    let (runner, _) = home.runner();
    let graphics = packs().into_iter().find(|p| p.id == "graphics").unwrap();
    let ready = || runner.packs().iter().find(|p| p.id == "graphics").unwrap().ready;
    let item = runner.library().create("x", None, false, 0).unwrap();
    runner.library().save(&item).unwrap();
    let model = || Request::Model { item: item.id.clone(), recipe: Recipe::default(), seed: 0 };
    assert!(ready());
    std::fs::remove_file(home.engines().join(graphics.files[0].key_file.unwrap())).unwrap();
    assert!(!ready());
    for request in [sentence("a box"), model()] {
        let error = runner.submit(request).unwrap_err().to_string();
        assert!(error.contains(graphics.name), "{error}");
    }
}

/// Everything is there but the content is wrong, so no network is needed.
#[test]
fn a_damaged_download_is_removed_and_never_used() {
    let home = Home::new();
    let (runner, _) = home.runner();
    let file = &packs().into_iter().find(|p| p.id == "cutout").unwrap().files[0];
    let models = home.path().join("models");
    let part = catalogue::part_path(file, &models);
    std::fs::create_dir_all(part.parent().unwrap()).unwrap();
    make_sparse(&part, file.size);
    let id = runner.submit(Request::Download { pack: "cutout".into() }).unwrap();
    let job = wait_for(&runner, id, ended);
    assert_eq!(job.state, State::Failed);
    assert!(job.problem.unwrap().message.contains("damaged"));
    assert!(!part.exists() && !models.join(file.path).exists());
}

#[test]
fn low_disk_space_is_refused_with_the_missing_amount() {
    let error = core3d::files::ensure_space(&std::env::temp_dir(), u64::MAX / 2).unwrap_err().to_string();
    assert!(error.contains("GB more is needed"), "{error}");
}

#[test]
fn settings_survive_a_restart_and_reject_what_the_engines_cannot_open() {
    let home = Home::new();
    let mut settings = Settings::load(home.path());
    settings.recipe = Recipe { quality: Quality::Fine, versions: 2, triangles: 20_000, texture: 1024 };
    settings.save(home.path()).unwrap();
    assert_eq!(Settings::load(home.path()), settings);
    settings.models_folder = home.path().join("Modelle für alle");
    assert!(settings.save(home.path()).unwrap_err().to_string().contains("plain letters"));
    std::fs::write(home.path().join("settings.json"), "{broken").unwrap();
    assert_eq!(Settings::load(home.path()), Settings::defaults(home.path()));
}

#[test]
fn the_gallery_adds_renames_chooses_and_exports() {
    let home = Home::new();
    let library = Library::new(home.path().join("Galerie"));
    let photo = home.path().join("Mein Stuhl ü.png");
    red_box_picture().save(&photo).unwrap();
    let item = library.add_picture(&photo).unwrap();
    assert_eq!(item.name, "Mein Stuhl ü");
    let long = "a very long sentence about a thing ".repeat(9);
    let renamed = library.rename(&item.id, &long).unwrap();
    assert!(renamed.name.chars().count() <= 60 && !renamed.name.ends_with(' '));
    assert!(library.rename(&item.id, "  ").is_err());
    assert!(library.choose(&item.id, 0).is_err() && library.export(&item.id, &home.path().join("x.glb")).is_err());
    std::fs::create_dir_all(home.path().join("Galerie/broken")).unwrap();
    assert_eq!(library.list(), [renamed]);
    let not_a_picture = home.path().join("notes.png");
    std::fs::write(&not_a_picture, "hello").unwrap();
    assert!(library.add_picture(&not_a_picture).is_err());
    assert_eq!(library.list().len(), 1);
}

#[test]
fn forgetting_a_failure_keeps_the_others_and_never_reuses_its_number() {
    let home = Home::new().with_files();
    let (runner, _) = home.runner();
    let ids = [0, 1].map(|_| runner.submit(sentence("CRASH")).unwrap());
    ids.iter().for_each(|&id| drop(wait_for(&runner, id, ended)));
    runner.forget(ids[1]);
    assert_eq!(runner.jobs().iter().map(|j| j.id).collect::<Vec<_>>(), [ids[0]]);
    let next = runner.submit(sentence("HANG")).unwrap();
    assert!(next > ids[1], "a number was used twice");
    runner.forget(next);
    assert_eq!(runner.jobs().len(), 2, "work under way may not be forgotten");
    runner.cancel(next);
    wait_for(&runner, next, ended);
}

#[test]
fn engines_end_when_the_app_is_killed() {
    let folder = tempfile::tempdir().unwrap();
    let mut app = std::process::Command::new(FAKE).arg("app").current_dir(folder.path()).spawn().unwrap();
    let start = Instant::now();
    let pid = loop {
        if let Ok(pid) = std::fs::read_to_string(folder.path().join("pid")).unwrap_or_default().parse::<u32>() {
            break pid;
        }
        assert!(start.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(10));
    };
    app.kill().unwrap();
    app.wait().unwrap();
    std::thread::sleep(Duration::from_millis(500));
    let ended = !is_running(pid);
    let (program, force): (_, &[&str]) = if cfg!(windows) { ("taskkill", &["/F", "/PID"]) } else { ("kill", &["-9"]) };
    let _ = std::process::Command::new(program).args(force).arg(pid.to_string()).output();
    assert!(ended, "the engine outlived the app");
}

#[cfg(not(windows))]
fn is_running(pid: u32) -> bool {
    // A program that has ended may stay listed, without its command line, until someone asks how it ended.
    std::fs::read(format!("/proc/{pid}/cmdline")).is_ok_and(|line| !line.is_empty())
}

#[cfg(windows)]
fn is_running(pid: u32) -> bool {
    let list = std::process::Command::new("tasklist").args(["/FI", &format!("PID eq {pid}")]).output().unwrap();
    String::from_utf8_lossy(&list.stdout).contains("fake-engine")
}

#[test]
fn unpacking_keeps_programs_runnable() {
    let folder = tempfile::tempdir().unwrap();
    let archive = folder.path().join("engine.zip");
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&archive).unwrap());
    zip.start_file("lib/tool", zip::write::SimpleFileOptions::default().unix_permissions(0o755)).unwrap();
    std::io::Write::write_all(&mut zip, b"program").unwrap();
    #[cfg(unix)]
    zip.add_symlink("lib/link", "tool", zip::write::SimpleFileOptions::default()).unwrap();
    zip.finish().unwrap();
    core3d::files::unzip(&archive, &folder.path().join("ä")).unwrap();
    let tool = folder.path().join("ä/lib/tool");
    assert_eq!(std::fs::read(&tool).unwrap(), b"program");
    #[cfg(unix)]
    assert_eq!(std::fs::read(tool.with_file_name("link")).unwrap(), b"program", "the engine finds its libraries through links");
    #[cfg(unix)]
    assert_eq!(std::os::unix::fs::PermissionsExt::mode(&tool.metadata().unwrap().permissions()) & 0o111, 0o111);
    assert!(core3d::files::unzip(&tool, folder.path()).unwrap_err().to_string().contains("cannot unpack"));
}

fn zip_of(path: &Path, files: &[(&str, &str)]) {
    let mut zip = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    for (name, content) in files {
        zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
        std::io::Write::write_all(&mut zip, content.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
}

#[test]
fn an_archive_joins_what_is_already_in_the_engine_folder() {
    let folder = tempfile::tempdir().unwrap();
    let (archive, engines) = (folder.path().join("a.zip"), folder.path().join("engines"));
    zip_of(&archive, &[("key", "new"), ("library", "new")]);
    // Left behind by a run that was cut off.
    std::fs::create_dir_all(folder.path().join("engines.new")).unwrap();
    std::fs::write(folder.path().join("engines.new/half"), "").unwrap();
    std::fs::create_dir(&engines).unwrap();
    std::fs::write(engines.join("other engine"), "kept").unwrap();
    std::fs::write(engines.join("library"), "old").unwrap();

    core3d::files::unzip_into(&archive, &engines, "key").unwrap();
    let mut names: Vec<_> = std::fs::read_dir(&engines).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    assert_eq!(names, ["key", "library", "other engine"]);
    assert_eq!(std::fs::read_to_string(engines.join("library")).unwrap(), "new");
    assert!(!folder.path().join("engines.new").exists());
}

/// The key file tells that an engine is complete, so it may only appear after everything else.
#[test]
fn a_failed_unpacking_never_looks_complete() {
    let folder = tempfile::tempdir().unwrap();
    let (archive, engines) = (folder.path().join("a.zip"), folder.path().join("engines"));
    zip_of(&archive, &[("a key", "1"), ("library", "1")]);
    // A folder that is not empty cannot be replaced by a file, so moving the library fails.
    std::fs::create_dir_all(engines.join("library/in the way")).unwrap();
    assert!(core3d::files::unzip_into(&archive, &engines, "a key").is_err());
    assert!(!engines.join("a key").exists());
    zip_of(&archive, &[("library", "1")]);
    assert!(core3d::files::unzip_into(&archive, &folder.path().join("fresh"), "a key").unwrap_err().to_string().contains("a key"));
}

/// Over 1 GB, so only the release build runs it. The engine cannot start without NVIDIA's driver, which
/// the build machines lack, so there it only has to arrive whole and in the right place.
#[test]
#[ignore]
fn the_downloaded_picture_engine_starts_here() {
    let folder = tempfile::tempdir().unwrap();
    let tools = Tools::in_release(folder.path(), Path::new("app"));
    for file in packs().iter().flat_map(|p| &p.files) {
        let Some(key_file) = file.key_file else { continue };
        let archive = folder.path().join(file.path);
        let fetched = std::process::Command::new("curl").args(["-sSL", "--fail", "-o"]).arg(&archive).arg(&file.url).status();
        assert!(fetched.unwrap().success(), "{}", file.url);
        let bytes = std::fs::read(&archive).unwrap();
        assert_eq!(bytes.len() as u64, file.size);
        assert_eq!(format!("{:x}", <sha2::Sha256 as sha2::Digest>::digest(&bytes)), file.sha256);
        core3d::files::unzip_into(&archive, &tools.downloaded, key_file).unwrap();
        std::fs::remove_file(&archive).unwrap();
    }
    assert!(tools.picture.is_file());
    if std::process::Command::new("nvidia-smi").output().is_err() {
        println!("no NVIDIA driver here, so the engine was not started");
        return;
    }
    let mut help = tools.make_picture(folder.path(), "", true, 1);
    let answer = help.arg("--help").output().unwrap();
    assert!(answer.status.success(), "{}", String::from_utf8_lossy(&answer.stderr));
}

#[test]
fn a_release_finds_its_engine_beside_the_app() {
    let folder = tempfile::tempdir().unwrap();
    let (home, programs) = (Path::new("home"), folder.path());
    assert!(!Tools::is_release(programs));
    std::fs::create_dir(programs.join("engine-3d")).unwrap();
    assert!(Tools::is_release(programs));
    let tools = Tools::in_release(home, programs);
    assert_eq!(tools.shape.parent(), Some(programs.join("engine-3d").as_path()));
    assert!(tools.picture.starts_with(home) && tools.cutout.starts_with(programs));
    // Its own libraries come first: the picture engine has others with the same names.
    assert_eq!(tools.libraries, [programs.join("engine-3d"), tools.downloaded.clone()]);
    assert_eq!(tools.picture.parent(), Some(tools.downloaded.as_path()));
}

/// Lines copied from real logs.
#[test]
fn reads_the_engines_progress() {
    assert_eq!(picture_progress("|####| 86/386 -   2.39GB/s"), None);
    let start = picture_progress("|======>    | 1/8 -   2.40s/it - ETA 00:16").unwrap();
    let end = picture_progress("|===========| 8/8 -   1.45it/s").unwrap();
    assert!(0.0 < start && start < end && end < 1.0);
    let line = |text| engine_progress(text, EngineRun::Fast);
    assert_eq!(line("  stage 0  step 0/0"), None);
    assert!(line("  stage 2  step 3/12").unwrap() < line("  stage 4  step 1/12").unwrap());
    assert!(line("stage 4  step 12/12").unwrap() < line("stage 10  step 1/12").unwrap());
    assert!(engine_progress("  stage 8  step 6/12", EngineRun::Fine).is_some());
}
