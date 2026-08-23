use std::fs;

use anyhow::{Context, Result};

use crate::hash::Hash;
use crate::repo::Repo;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Head {
    Branch(String),
    Detached(Hash),
}

const HEAD_BRANCH_PREFIX: &str = "ref: refs/heads/";

pub fn read_head(repo: &Repo) -> Result<Head> {
    let raw = fs::read_to_string(repo.head_path()).context("reading HEAD")?;
    let raw = raw.trim();
    if let Some(branch) = raw.strip_prefix(HEAD_BRANCH_PREFIX) {
        Ok(Head::Branch(branch.to_string()))
    } else {
        Ok(Head::Detached(
            Hash::from_hex(raw).context("parsing detached HEAD hash")?,
        ))
    }
}

pub fn write_head_branch(repo: &Repo, branch: &str) -> Result<()> {
    fs::write(repo.head_path(), format!("{HEAD_BRANCH_PREFIX}{branch}\n")).context("writing HEAD")
}

pub fn write_head_detached(repo: &Repo, hash: &Hash) -> Result<()> {
    fs::write(repo.head_path(), format!("{}\n", hash.to_hex())).context("writing HEAD")
}

pub fn read_branch_ref(repo: &Repo, name: &str) -> Result<Option<Hash>> {
    let path = repo.branch_ref_path(name);
    if !path.exists() {
        return Ok(None);
    }
    let raw = fs::read_to_string(&path)
        .with_context(|| format!("reading branch ref {}", path.display()))?;
    Ok(Some(Hash::from_hex(raw.trim())?))
}

pub fn write_branch_ref(repo: &Repo, name: &str, hash: &Hash) -> Result<()> {
    let path = repo.branch_ref_path(name);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&path, format!("{}\n", hash.to_hex()))
        .with_context(|| format!("writing branch ref {}", path.display()))
}

/// Resolve HEAD to a concrete commit hash. `None` means an unborn branch (fresh repo,
/// no commits yet) — not an error.
pub fn resolve_head_commit(repo: &Repo) -> Result<Option<Hash>> {
    match read_head(repo)? {
        Head::Branch(name) => read_branch_ref(repo, &name),
        Head::Detached(hash) => Ok(Some(hash)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    fn test_repo() -> (tempfile::TempDir, Repo) {
        let dir = tempdir().unwrap();
        fs::create_dir_all(dir.path().join(".tablit").join("refs").join("heads")).unwrap();
        let repo = Repo::discover(dir.path()).unwrap();
        (dir, repo)
    }

    #[test]
    fn attached_head_round_trip() {
        let (_dir, repo) = test_repo();
        write_head_branch(&repo, "main").unwrap();
        assert_eq!(read_head(&repo).unwrap(), Head::Branch("main".to_string()));
    }

    #[test]
    fn detached_head_round_trip() {
        let (_dir, repo) = test_repo();
        let h = Hash::of(b"some commit payload");
        write_head_detached(&repo, &h).unwrap();
        assert_eq!(read_head(&repo).unwrap(), Head::Detached(h));
    }

    #[test]
    fn unborn_branch_resolves_to_none() {
        let (_dir, repo) = test_repo();
        write_head_branch(&repo, "main").unwrap();
        assert_eq!(resolve_head_commit(&repo).unwrap(), None);
    }

    #[test]
    fn branch_ref_round_trip() {
        let (_dir, repo) = test_repo();
        let h = Hash::of(b"commit contents");
        write_branch_ref(&repo, "main", &h).unwrap();
        assert_eq!(read_branch_ref(&repo, "main").unwrap(), Some(h));
        write_head_branch(&repo, "main").unwrap();
        assert_eq!(resolve_head_commit(&repo).unwrap(), Some(h));
    }
}
