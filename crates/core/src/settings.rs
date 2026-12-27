//! What the user can set. Kept in one JSON file beside the app's data.

use crate::files::write_json;
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Quality {
    Fast,
    Fine,
}

impl Quality {
    /// The engine's own name for it.
    pub fn engine_name(self) -> &'static str {
        match self {
            Quality::Fast => "512",
            Quality::Fine => "1024",
        }
    }
}

/// How a model is made.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Recipe {
    pub quality: Quality,
    /// How many times the colours are painted; the closest to the picture is kept.
    pub versions: u32,
    pub triangles: u32,
    /// Width and height of the textures.
    pub texture: u32,
}

impl Default for Recipe {
    fn default() -> Self {
        Self { quality: Quality::Fast, versions: 4, triangles: 50_000, texture: 2048 }
    }
}

impl Recipe {
    pub fn check(&self) -> Result<()> {
        ensure!((1..=8).contains(&self.versions), "Choose 1 to 8 colour versions");
        ensure!((1_000..=500_000).contains(&self.triangles), "Choose 1,000 to 500,000 triangles");
        ensure!([1024, 2048, 4096].contains(&self.texture), "Textures can be 1024, 2048 or 4096 wide");
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    pub models_folder: PathBuf,
    pub library_folder: PathBuf,
    #[serde(default)]
    pub recipe: Recipe,
}

impl Settings {
    pub fn defaults(home: &Path) -> Self {
        Self { models_folder: home.join("models"), library_folder: home.join("library"), recipe: Recipe::default() }
    }

    /// The saved settings, or the defaults when there are none or the file is damaged.
    pub fn load(home: &Path) -> Self {
        std::fs::read(file(home))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_else(|| Self::defaults(home))
    }

    pub fn save(&self, home: &Path) -> Result<()> {
        self.check()?;
        write_json(&file(home), self)
    }

    pub fn check(&self) -> Result<()> {
        self.recipe.check()?;
        for folder in [&self.models_folder, &self.library_folder] {
            ensure!(folder.is_absolute(), "Choose a full folder path, not {}", folder.display());
            std::fs::create_dir_all(folder).with_context(|| format!("Cannot create the folder {}", folder.display()))?;
        }
        // The engines open files with C functions that only know plain letters. The library
        // is safe: they work inside its folders and never see the full path.
        ensure!(
            self.models_folder.to_str().is_some_and(str::is_ascii),
            "The folder for AI files may only have plain letters in its path (no ä, é or similar): {}",
            self.models_folder.display()
        );
        Ok(())
    }
}

fn file(home: &Path) -> PathBuf {
    home.join("settings.json")
}
