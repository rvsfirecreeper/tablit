use std::env;
use std::fs;
use std::path::Path;

use anyhow::{Result, bail};

use crate::hash::Hash;
use crate::index;
use crate::objects::{self, ObjectKind, read_object};
use crate::refs::{self, Head};
use crate::repo::Repo;
use crate::table::{self, COMMIT_TREE};
use crate::tree;

pub fn run(target: String) -> Result<()> {
    let cwd = env::current_dir()?;
    let repo = Repo::discover(&cwd)?;

    let (commit_hash, new_head) = resolve_target(&repo, &target)?;

    let (kind, payload) = read_object(&repo, &commit_hash)?;
    if kind != ObjectKind::Table {
        bail!("expected a commit table at {commit_hash}, found a blob");
    }
    let commit = table::decode_table(&payload)?;
    let tree_hex = commit
        .get(COMMIT_TREE)
        .ok_or_else(|| anyhow::anyhow!("commit {commit_hash} has no tree"))?;
    let tree_hash = Hash::from_hex(tree_hex)?;

    let desired = tree::walk_tree(&repo, &tree_hash)?;
    let old = index::read_index(&repo)?;

    // Delete tracked files that are absent from the target tree; leave anything
    // tablit doesn't track (untracked/ignored files) alone.
    for path in old.keys() {
        if !desired.contains_key(path) {
            let file_path = repo.root.join(path);
            if file_path.exists() {
                fs::remove_file(&file_path)?;
            }
            prune_empty_parents(&repo.root, &file_path);
        }
    }

    // Unconditionally (re)write every file the target tree contains.
    for (path, blob_hex) in &desired {
        let blob_hash = Hash::from_hex(blob_hex)?;
        let (kind, payload) = read_object(&repo, &blob_hash)?;
        if kind != ObjectKind::Blob {
            bail!("expected a blob at {blob_hash} for {path}, found a table");
        }
        let file_path = repo.root.join(path);
        if let Some(parent) = file_path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&file_path, &payload)?;
    }

    index::write_index(&repo, &desired)?;

    match new_head {
        Head::Branch(name) => refs::write_head_branch(&repo, &name)?,
        Head::Detached(hash) => refs::write_head_detached(&repo, &hash)?,
    }

    Ok(())
}

fn resolve_target(repo: &Repo, target: &str) -> Result<(Hash, Head)> {
    if let Some(hash) = refs::read_branch_ref(repo, target)? {
        return Ok((hash, Head::Branch(target.to_string())));
    }
    let hash = Hash::from_hex(target).map_err(|_| {
        anyhow::anyhow!("{target} is neither a known branch nor a valid commit hash")
    })?;
    if !objects::object_exists(repo, &hash) {
        bail!("no such commit {hash}");
    }
    Ok((hash, Head::Detached(hash)))
}

fn prune_empty_parents(root: &Path, file_path: &Path) {
    let mut dir = file_path.parent().map(|p| p.to_path_buf());
    while let Some(d) = dir {
        if d == *root {
            break;
        }
        let is_empty = fs::read_dir(&d)
            .map(|mut it| it.next().is_none())
            .unwrap_or(false);
        if is_empty {
            let _ = fs::remove_dir(&d);
            dir = d.parent().map(|p| p.to_path_buf());
        } else {
            break;
        }
    }
}
