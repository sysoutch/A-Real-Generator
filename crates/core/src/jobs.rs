//! The queue: one job at a time, because each fills the graphics card.

use crate::catalogue::{self, PackState};
use crate::engines::Tools;
use crate::files::now_ms;
use crate::library::Library;
use crate::process::{Cancelled, EngineFailed, Stop};
use crate::settings::{Recipe, Settings};
use crate::work;
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Request {
    /// A sentence to a picture.
    Picture { prompt: String, exact: bool, seed: u32 },
    /// An item's picture to a model.
    Model { item: String, recipe: Recipe, seed: u32 },
    /// Files the app needs.
    Download { pack: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Waiting,
    Working,
    Done,
    Failed,
    Cancelled,
}

#[derive(Clone, Debug, Serialize)]
pub struct Problem {
    pub message: String,
    pub hint: Option<String>,
    /// The engine's last lines.
    pub log: Vec<String>,
}

/// What the window shows about a job.
#[derive(Clone, Debug, Serialize)]
pub struct Job {
    pub id: u64,
    pub kind: &'static str,
    pub title: String,
    /// The gallery item it works on or has made.
    pub item: Option<String>,
    pub state: State,
    pub steps: Vec<String>,
    /// Index of the step under way.
    pub step: usize,
    /// Share of the whole job, 0 to 1.
    pub done: f32,
    pub detail: Option<String>,
    pub started: Option<u64>,
    pub ended: Option<u64>,
    pub problem: Option<Problem>,
}

struct Entry {
    job: Job,
    request: Request,
    stop: Arc<Stop>,
}

pub struct Setup {
    pub home: PathBuf,
    pub tools: Tools,
}

struct Shared {
    entries: Mutex<Vec<Entry>>,
    last_id: AtomicU64,
    wake: Condvar,
    setup: Setup,
    settings: Mutex<Settings>,
    on_change: Box<dyn Fn(&[Job]) + Send + Sync>,
}

#[derive(Clone)]
pub struct Runner(Arc<Shared>);

/// What a job may use while it runs.
pub(crate) struct Context_<'a> {
    pub tools: &'a Tools,
    pub settings: Settings,
    pub library: Library,
    pub stop: &'a Stop,
    pub report: Report<'a>,
}

pub(crate) struct Report<'a> {
    shared: &'a Shared,
    id: u64,
}

impl Report<'_> {
    fn update(&self, change: impl FnOnce(&mut Job)) {
        self.shared.update(self.id, change);
    }
    pub fn item(&self, item: &str) {
        self.update(|job| job.item = Some(item.into()));
    }
    pub fn step(&self, step: usize) {
        self.update(|job| (job.step, job.detail) = (step, None));
    }
    /// Progress only ever moves forward, whatever an engine prints.
    pub fn done(&self, share: f32) {
        self.update(|job| job.done = job.done.max(share.clamp(0.0, 1.0)));
    }
    pub fn detail(&self, text: String) {
        self.update(|job| job.detail = Some(text));
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|broken| broken.into_inner())
}

impl Shared {
    fn update(&self, id: u64, change: impl FnOnce(&mut Job)) {
        let mut entries = lock(&self.entries);
        if let Some(entry) = entries.iter_mut().find(|e| e.job.id == id) {
            change(&mut entry.job);
        }
        self.tell(&entries);
    }
    fn tell(&self, entries: &[Entry]) {
        (self.on_change)(&entries.iter().map(|e| e.job.clone()).collect::<Vec<_>>());
    }

    fn work(&self) {
        loop {
            let (id, request, stop) = {
                let mut entries = lock(&self.entries);
                loop {
                    if let Some(entry) = entries.iter_mut().find(|e| e.job.state == State::Waiting) {
                        (entry.job.state, entry.job.started) = (State::Working, Some(now_ms()));
                        let next = (entry.job.id, entry.request.clone(), entry.stop.clone());
                        self.tell(&entries);
                        break next;
                    }
                    entries = self.wake.wait(entries).unwrap_or_else(|broken| broken.into_inner());
                }
            };
            let settings = lock(&self.settings).clone();
            let library = Library::new(&settings.library_folder);
            let report = Report { shared: self, id };
            let context = Context_ { tools: &self.setup.tools, settings, library, stop: &stop, report };
            // A bug in one job must not end the queue.
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work::perform(&context, &request)))
                .unwrap_or_else(|_| Err(anyhow::anyhow!("Something went wrong inside the app")));
            self.update(id, |job| {
                job.ended = Some(now_ms());
                (job.state, job.problem) = match result {
                    Ok(()) => (State::Done, None),
                    Err(e) if e.is::<Cancelled>() => (State::Cancelled, None),
                    Err(e) => (State::Failed, Some(explain(&e))),
                };
            });
        }
    }
}

fn explain(error: &anyhow::Error) -> Problem {
    let Some(failed) = error.downcast_ref::<EngineFailed>() else {
        return Problem { message: format!("{error:#}"), hint: None, log: vec![] };
    };
    if failed.out_of_memory {
        return Problem {
            message: "The graphics card ran out of memory".into(),
            hint: Some("Close other programs that use it, or choose the Fast quality.".into()),
            log: failed.tail.clone(),
        };
    }
    Problem { message: format!("{failed}"), hint: Some("Your picture is kept, so you can try again.".into()), log: failed.tail.clone() }
}

impl Runner {
    pub fn start(setup: Setup, on_change: impl Fn(&[Job]) + Send + Sync + 'static) -> Self {
        let settings = Mutex::new(Settings::load(&setup.home));
        let (entries, wake) = (Mutex::default(), Condvar::new());
        let shared = Arc::new(Shared { entries, last_id: AtomicU64::new(0), wake, setup, settings, on_change: Box::new(on_change) });
        let worker = shared.clone();
        std::thread::spawn(move || worker.work());
        Self(shared)
    }

    pub fn settings(&self) -> Settings {
        lock(&self.0.settings).clone()
    }

    pub fn change_settings(&self, new: Settings) -> Result<()> {
        let mut settings = lock(&self.0.settings);
        let moved = new.models_folder != settings.models_folder || new.library_folder != settings.library_folder;
        ensure!(!moved || !self.is_busy(), "Wait until the current work is finished before changing folders");
        new.save(&self.0.setup.home)?;
        *settings = new;
        Ok(())
    }

    pub fn library(&self) -> Library {
        Library::new(self.settings().library_folder)
    }

    pub fn packs(&self) -> Vec<PackState> {
        let models = self.settings().models_folder;
        catalogue::packs().iter().map(|p| catalogue::state(p, &models, &self.0.setup.tools.downloaded)).collect()
    }

    pub fn missing_builds(&self) -> Vec<String> {
        self.0.setup.tools.missing_builds()
    }

    pub fn jobs(&self) -> Vec<Job> {
        lock(&self.0.entries).iter().map(|e| e.job.clone()).collect()
    }

    pub fn is_busy(&self) -> bool {
        self.jobs().iter().any(|j| matches!(j.state, State::Waiting | State::Working))
    }

    pub fn submit(&self, request: Request) -> Result<u64> {
        let (kind, title, item, steps) = self.describe(&request)?;
        let mut entries = lock(&self.0.entries);
        let id = self.0.last_id.fetch_add(1, Relaxed) + 1;
        let job = Job {
            id, kind, title, item, steps, state: State::Waiting,
            step: 0, done: 0.0, detail: None, started: None, ended: None, problem: None,
        };
        entries.push(Entry { job, request, stop: Arc::default() });
        self.0.tell(&entries);
        self.0.wake.notify_all();
        Ok(id)
    }

    /// Checks a request before it waits in line, so mistakes show at once.
    #[allow(clippy::type_complexity)]
    fn describe(&self, request: &Request) -> Result<(&'static str, String, Option<String>, Vec<String>)> {
        Ok(match request {
            Request::Picture { prompt, .. } => {
                ensure!(!prompt.trim().is_empty(), "Describe what you want to make");
                self.ensure_ready("graphics")?;
                self.ensure_ready("picture")?;
                ("picture", prompt.trim().to_string(), None, vec!["Making the picture".into()])
            }
            Request::Model { item, recipe, .. } => {
                recipe.check()?;
                let missing = self.missing_builds();
                ensure!(missing.is_empty(), "The 3D engine is not built yet: {} missing", missing.join(", "));
                self.ensure_ready("graphics")?;
                self.ensure_ready("cutout")?;
                self.ensure_ready("shape")?;
                let item = self.library().get(item)?;
                let twice = self.jobs().iter().any(|j| {
                    j.kind == "model" && j.item.as_ref() == Some(&item.id) && matches!(j.state, State::Waiting | State::Working)
                });
                ensure!(!twice, "This picture is already being made into a model");
                ("model", item.name, Some(item.id), work::model_steps(recipe))
            }
            Request::Download { pack } => {
                let pack = catalogue::packs().into_iter().find(|p| p.id == pack).context("unknown download")?;
                ("download", pack.name.into(), None, vec!["Downloading".into()])
            }
        })
    }

    fn ensure_ready(&self, id: &str) -> Result<()> {
        let pack = self.packs().into_iter().find(|p| p.id == id).context("unknown pack")?;
        ensure!(pack.ready, "“{}” is not downloaded yet", pack.name);
        Ok(())
    }

    /// Stops a job that is running, or takes a waiting one out of the line.
    pub fn cancel(&self, id: u64) {
        let mut entries = lock(&self.0.entries);
        if let Some(entry) = entries.iter_mut().find(|e| e.job.id == id) {
            entry.stop.now();
            if entry.job.state == State::Waiting {
                (entry.job.state, entry.job.ended) = (State::Cancelled, Some(now_ms()));
            }
        }
        self.0.tell(&entries);
    }

    pub fn cancel_all(&self) {
        self.jobs().iter().for_each(|j| self.cancel(j.id));
    }

    /// Forgets a job that has ended.
    pub fn forget(&self, id: u64) {
        let mut entries = lock(&self.0.entries);
        entries.retain(|e| e.job.id != id || matches!(e.job.state, State::Waiting | State::Working));
        self.0.tell(&entries);
    }
}
