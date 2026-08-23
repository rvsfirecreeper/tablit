use std::env;

use anyhow::{Result, bail};

use crate::hash::Hash;
use crate::objects::{ObjectKind, read_object};
use crate::refs;
use crate::repo::Repo;
use crate::table::{self, COMMIT_AUTHOR, COMMIT_MESSAGE, COMMIT_PARENT, COMMIT_TIMESTAMP};

pub fn run() -> Result<()> {
    let cwd = env::current_dir()?;
    let repo = Repo::discover(&cwd)?;
    let mut current = refs::resolve_head_commit(&repo)?;
    if current.is_none() {
        println!("no commits yet");
        return Ok(());
    }

    while let Some(hash) = current {
        let (kind, payload) = read_object(&repo, &hash)?;
        if kind != ObjectKind::Table {
            bail!("expected a commit table at {hash}, found a blob");
        }
        let commit = table::decode_table(&payload)?;

        println!("commit {hash}");
        if let Some(author) = commit.get(COMMIT_AUTHOR) {
            println!("Author: {author}");
        }
        if let Some(ts) = commit.get(COMMIT_TIMESTAMP) {
            println!("Date:   {ts}");
        }
        println!();
        if let Some(msg) = commit.get(COMMIT_MESSAGE) {
            for line in msg.lines() {
                println!("    {line}");
            }
        }
        println!();

        current = match commit.get(COMMIT_PARENT) {
            Some(parent_hex) => Some(Hash::from_hex(parent_hex)?),
            None => None,
        };
    }

    Ok(())
}
