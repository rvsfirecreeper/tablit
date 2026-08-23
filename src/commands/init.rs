use std::env;
use std::fs;

use anyhow::Result;

use crate::refs;
use crate::repo::Repo;

pub fn run() -> Result<()> {
    let cwd = env::current_dir()?;
    let repo = Repo::init(&cwd)?;
    fs::create_dir_all(repo.objects_dir())?;
    fs::create_dir_all(repo.refs_heads_dir())?;
    refs::write_head_branch(&repo, "main")?;
    println!(
        "Initialized empty tablit repository in {}",
        repo.tablit_dir().display()
    );
    Ok(())
}
