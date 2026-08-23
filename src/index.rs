use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result, bail};

use crate::repo::Repo;

/// Repo-relative, forward-slash-normalized path -> hex blob hash of its staged content.
/// Plain mutable state, not a content-addressed object.
pub type Index = BTreeMap<String, String>;

pub fn read_index(repo: &Repo) -> Result<Index> {
    let path = repo.index_path();
    if !path.exists() {
        return Ok(Index::new());
    }
    let bytes = fs::read(&path).with_context(|| format!("reading index at {}", path.display()))?;
    serde_json::from_slice(&bytes).context("decoding index JSON")
}

pub fn write_index(repo: &Repo, index: &Index) -> Result<()> {
    let bytes = serde_json::to_vec(index).context("encoding index JSON")?;
    fs::write(repo.index_path(), bytes).context("writing index")
}

/// Normalize an absolute or relative filesystem path into a repo-relative,
/// forward-slash path suitable for use as an index/tree key.
pub fn normalize_path(repo_root: &Path, path: &Path) -> Result<String> {
    let abs = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()?.join(path)
    };
    let abs = abs
        .canonicalize()
        .with_context(|| format!("resolving path {}", path.display()))?;
    let rel = abs
        .strip_prefix(repo_root)
        .with_context(|| format!("{} is outside the repository", abs.display()))?;
    let mut parts = Vec::new();
    for component in rel.components() {
        match component {
            std::path::Component::Normal(part) => parts.push(part.to_string_lossy().into_owned()),
            other => bail!("unexpected path component {other:?} in {}", rel.display()),
        }
    }
    if parts.is_empty() {
        bail!("path resolves to the repository root, not a file");
    }
    Ok(parts.join("/"))
}
