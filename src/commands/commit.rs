use std::env;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Result, bail};

use crate::index;
use crate::objects::{ObjectKind, write_object};
use crate::refs::{self, Head};
use crate::repo::Repo;
use crate::table::{
    self, COMMIT_AUTHOR, COMMIT_MESSAGE, COMMIT_PARENT, COMMIT_TIMESTAMP, COMMIT_TREE, Table,
};
use crate::tree;

pub fn run(message: String) -> Result<()> {
    let cwd = env::current_dir()?;
    let repo = Repo::discover(&cwd)?;
    let idx = index::read_index(&repo)?;
    if idx.is_empty() {
        bail!("nothing to commit (index is empty — did you run `tablit add`?)");
    }

    let tree_hash = tree::build_tree_from_index(&repo, &idx)?;
    let parent = refs::resolve_head_commit(&repo)?;

    let mut commit = Table::new();
    commit.insert(COMMIT_TREE.to_string(), tree_hash.to_hex());
    if let Some(parent_hash) = &parent {
        commit.insert(COMMIT_PARENT.to_string(), parent_hash.to_hex());
    }
    commit.insert(COMMIT_MESSAGE.to_string(), message);
    commit.insert(COMMIT_AUTHOR.to_string(), author());
    commit.insert(COMMIT_TIMESTAMP.to_string(), timestamp());

    let bytes = table::encode_table(&commit)?;
    let commit_hash = write_object(&repo, ObjectKind::Table, &bytes)?;

    match refs::read_head(&repo)? {
        Head::Branch(name) => refs::write_branch_ref(&repo, &name, &commit_hash)?,
        Head::Detached(_) => refs::write_head_detached(&repo, &commit_hash)?,
    }

    println!("{commit_hash}");
    Ok(())
}

fn author() -> String {
    env::var("TABLIT_AUTHOR")
        .or_else(|_| env::var("USER"))
        .or_else(|_| env::var("USERNAME"))
        .unwrap_or_else(|_| "unknown".to_string())
}

fn timestamp() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
        .to_string()
}
