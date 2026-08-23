use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::Result;
use walkdir::WalkDir;

use crate::index::{self, Index};
use crate::objects::{ObjectKind, write_object};
use crate::repo::{DIR_NAME, Repo};

pub fn run(paths: Vec<PathBuf>) -> Result<()> {
    let cwd = env::current_dir()?;
    let repo = Repo::discover(&cwd)?;
    let mut idx = index::read_index(&repo)?;

    for path in &paths {
        let abs = if path.is_absolute() {
            path.clone()
        } else {
            cwd.join(path)
        };
        let walker = WalkDir::new(&abs).into_iter().filter_entry(|e| {
            e.file_name()
                .to_str()
                .map(|n| n != DIR_NAME)
                .unwrap_or(true)
        });
        for entry in walker {
            let entry = entry?;
            if entry.file_type().is_file() {
                add_file(&repo, &mut idx, entry.path())?;
            }
        }
    }

    index::write_index(&repo, &idx)?;
    Ok(())
}

fn add_file(repo: &Repo, idx: &mut Index, file_path: &Path) -> Result<()> {
    let bytes = fs::read(file_path)?;
    let hash = write_object(repo, ObjectKind::Blob, &bytes)?;
    let rel = index::normalize_path(&repo.root, file_path)?;
    idx.insert(rel, hash.to_hex());
    Ok(())
}
