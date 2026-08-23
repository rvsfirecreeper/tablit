use std::path::{Path, PathBuf};

use anyhow::{Result, bail};

use crate::hash::Hash;

pub const DIR_NAME: &str = ".tablit";

/// A discovered tablit repository: the working-tree root and its `.tablit` dir.
pub struct Repo {
    /// Working-tree root (parent of `.tablit`).
    pub root: PathBuf,
}

impl Repo {
    /// Walk upward from `start` looking for a `.tablit` directory, like git.
    pub fn discover(start: &Path) -> Result<Repo> {
        let mut dir = start.canonicalize()?;
        loop {
            if dir.join(DIR_NAME).is_dir() {
                return Ok(Repo { root: dir });
            }
            if !dir.pop() {
                bail!("not a tablit repository (or any parent directory)");
            }
        }
    }

    pub fn init(start: &Path) -> Result<Repo> {
        let root = start.canonicalize()?;
        let tablit_dir = root.join(DIR_NAME);
        if tablit_dir.exists() {
            bail!(
                "tablit repository already exists at {}",
                tablit_dir.display()
            );
        }
        Ok(Repo { root })
    }

    pub fn tablit_dir(&self) -> PathBuf {
        self.root.join(DIR_NAME)
    }

    pub fn objects_dir(&self) -> PathBuf {
        self.tablit_dir().join("objects")
    }

    pub fn object_path(&self, hash: &Hash) -> PathBuf {
        let hex = hash.to_hex();
        self.objects_dir().join(&hex[0..2]).join(&hex[2..])
    }

    pub fn refs_heads_dir(&self) -> PathBuf {
        self.tablit_dir().join("refs").join("heads")
    }

    pub fn branch_ref_path(&self, name: &str) -> PathBuf {
        self.refs_heads_dir().join(name)
    }

    pub fn head_path(&self) -> PathBuf {
        self.tablit_dir().join("HEAD")
    }

    pub fn index_path(&self) -> PathBuf {
        self.tablit_dir().join("index")
    }
}
