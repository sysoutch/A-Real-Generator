//! Everything that was made, one folder each: item.json, the pictures and the models.

use crate::files::{now_ms, write_json};
use crate::settings::Recipe;
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

const NAME_LENGTH: usize = 60;

/// One painted version of a model.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Version {
    pub glb: String,
    pub preview: String,
    pub seed: u32,
    /// How far its colour tones are from the picture; 0 is equal, 5 is easy to see.
    pub off: Option<f32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Model {
    pub recipe: Recipe,
    pub versions: Vec<Version>,
    /// The version in use: the closest to the picture until the user picks another.
    pub chosen: usize,
    /// The one the app would pick.
    pub closest: usize,
    pub triangles: usize,
    pub uv_pieces: Option<u32>,
    /// From where the picture shows the object: turn and height in degrees.
    pub view: [f32; 2],
    pub seconds: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub id: String,
    pub name: String,
    pub created: u64,
    /// The sentence it was made from; none for a picture the user brought.
    pub prompt: Option<String>,
    pub exact: bool,
    pub seed: u32,
    pub model: Option<Model>,
}

pub struct Library {
    folder: PathBuf,
}

impl Library {
    pub fn new(folder: impl Into<PathBuf>) -> Self {
        Self { folder: folder.into() }
    }

    /// Refuses anything that is not a plain id, so no request reaches outside the library.
    pub fn path(&self, id: &str) -> Result<PathBuf> {
        ensure!(!id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'), "not a gallery id: {id}");
        Ok(self.folder.join(id))
    }

    /// Newest first. Folders without a readable item.json are left alone and not shown.
    pub fn list(&self) -> Vec<Item> {
        let folders = std::fs::read_dir(&self.folder).into_iter().flatten().flatten();
        let mut items: Vec<Item> = folders.filter_map(|f| self.get(f.file_name().to_str()?).ok()).collect();
        items.sort_by(|a, b| (b.created, &b.id).cmp(&(a.created, &a.id)));
        items
    }

    pub fn get(&self, id: &str) -> Result<Item> {
        let bytes = std::fs::read(self.path(id)?.join("item.json")).with_context(|| format!("{id} is no longer in the gallery"))?;
        let item: Item = serde_json::from_slice(&bytes)?;
        ensure!(item.id == id, "the gallery entry {id} is damaged");
        Ok(item)
    }

    pub fn save(&self, item: &Item) -> Result<()> {
        write_json(&self.path(&item.id)?.join("item.json"), item)
    }

    /// Makes an empty folder for a new item. It appears in the gallery once it is saved.
    pub fn create(&self, name: &str, prompt: Option<&str>, exact: bool, seed: u32) -> Result<Item> {
        static COUNT: AtomicU64 = AtomicU64::new(0);
        let created = now_ms();
        let id = format!("{created}-{}", COUNT.fetch_add(1, Relaxed));
        let folder = self.path(&id)?;
        std::fs::create_dir_all(&folder).with_context(|| format!("cannot create {}", folder.display()))?;
        Ok(Item { id, name: short_name(name), created, prompt: prompt.map(str::to_string), exact, seed, model: None })
    }

    /// Adds a picture the user brought: any common format, turned upright, not larger than needed.
    pub fn add_picture(&self, picture: &Path) -> Result<Item> {
        let pixels = cutout::keep(&cutout::open(picture)?);
        let name = picture.file_stem().map_or("Picture".into(), |s| s.to_string_lossy().into_owned());
        let item = self.create(&name, None, false, 0)?;
        pixels.save(self.path(&item.id)?.join("picture.png")).context("cannot save the picture")?;
        self.save(&item)?;
        Ok(item)
    }

    /// The same picture as a new item, which the gallery shows once it is saved.
    pub fn copy_picture(&self, item: &Item) -> Result<Item> {
        let copy = self.create(&item.name, item.prompt.as_deref(), item.exact, item.seed)?;
        std::fs::copy(self.path(&item.id)?.join("picture.png"), self.path(&copy.id)?.join("picture.png"))
            .context("the picture is missing")?;
        Ok(copy)
    }

    pub fn rename(&self, id: &str, name: &str) -> Result<Item> {
        let mut item = self.get(id)?;
        ensure!(!name.trim().is_empty(), "The name is empty");
        item.name = short_name(name);
        self.save(&item)?;
        Ok(item)
    }

    pub fn choose(&self, id: &str, version: usize) -> Result<Item> {
        let mut item = self.get(id)?;
        let model = item.model.as_mut().context("there is no model yet")?;
        ensure!(version < model.versions.len(), "there is no version {}", version + 1);
        model.chosen = version;
        self.save(&item)?;
        Ok(item)
    }

    /// Into the recycle bin, so a slip can be undone.
    pub fn delete(&self, id: &str) -> Result<()> {
        self.get(id)?;
        trash::delete(self.path(id)?).context("Cannot move it to the recycle bin")
    }

    pub fn export(&self, id: &str, to: &Path) -> Result<()> {
        let item = self.get(id)?;
        let model = item.model.context("there is no model yet")?;
        std::fs::copy(self.path(id)?.join(&model.versions[model.chosen].glb), to)
            .with_context(|| format!("Cannot save to {}", to.display()))?;
        Ok(())
    }
}

/// One line, cut at a word where possible.
fn short_name(text: &str) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.chars().count() <= NAME_LENGTH {
        return text;
    }
    let cut: String = text.chars().take(NAME_LENGTH).collect();
    cut.rsplit_once(' ').map_or(cut.as_str(), |(whole, _)| whole).to_string()
}
