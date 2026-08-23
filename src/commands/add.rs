use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::Result;
use ignore::WalkBuilder;

use crate::index::{self, Index};
use crate::objects::{ObjectKind, write_object};
use crate::repo::{DIR_NAME, Repo};

const TABLITIGNORE: &str = ".tablitignore";

pub fn run(paths: &[PathBuf]) -> Result<()> {
    let cwd = env::current_dir()?;
    let repo = Repo::discover(&cwd)?;
    stage_paths(&repo, &cwd, paths)
}

/// Stage `paths` into the index. Takes `cwd` explicitly (rather than reading
/// `env::current_dir()` itself) so it can be exercised from tests without
/// touching the process's global working directory.
pub(crate) fn stage_paths(repo: &Repo, cwd: &Path, paths: &[PathBuf]) -> Result<()> {
    let mut idx = index::read_index(repo)?;

    for path in paths {
        let abs = if path.is_absolute() {
            path.clone()
        } else {
            cwd.join(path)
        };

        let mut builder = WalkBuilder::new(&abs);
        builder
            // Real git tracks dotfiles unless a pattern explicitly ignores them;
            // don't let `ignore`'s default hidden-file heuristic silently drop them.
            .hidden(false)
            // Honor .gitignore/.git/info/exclude/global-gitignore even when `abs`
            // isn't itself inside a `.git` working tree — tablit repos usually
            // won't have one, and we're borrowing the file *format*, not git.
            .require_git(false)
            // A tablit-native ignore file, recognized at every directory level
            // with the same gitignore syntax and precedence as .gitignore, and
            // (unlike the git_* options above) never gated on git being present.
            .add_custom_ignore_filename(TABLITIGNORE)
            .filter_entry(|e| {
                let name = e.file_name();
                name != DIR_NAME && name != ".git"
            });

        for entry in builder.build() {
            let entry = entry?;
            if entry.file_type().is_some_and(|ft| ft.is_file()) {
                add_file(repo, &mut idx, entry.path())?;
            }
        }
    }

    index::write_index(repo, &idx)?;
    Ok(())
}

fn add_file(repo: &Repo, idx: &mut Index, file_path: &Path) -> Result<()> {
    let bytes = fs::read(file_path)?;
    let hash = write_object(repo, ObjectKind::Blob, &bytes)?;
    let rel = index::normalize_path(&repo.root, file_path)?;
    idx.insert(rel, hash.to_hex());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn test_repo() -> (tempfile::TempDir, Repo) {
        let dir = tempdir().unwrap();
        fs::create_dir_all(dir.path().join(DIR_NAME).join("objects")).unwrap();
        let repo = Repo::discover(dir.path()).unwrap();
        (dir, repo)
    }

    #[test]
    fn gitignore_excludes_matching_files() {
        let (dir, repo) = test_repo();
        let root = dir.path();
        fs::write(root.join(".gitignore"), "ignored.txt\n").unwrap();
        fs::write(root.join("ignored.txt"), "should not be tracked").unwrap();
        fs::write(root.join("kept.txt"), "should be tracked").unwrap();

        stage_paths(&repo, root, &[root.to_path_buf()]).unwrap();

        let idx = index::read_index(&repo).unwrap();
        assert!(idx.contains_key("kept.txt"));
        assert!(!idx.contains_key("ignored.txt"));
    }

    #[test]
    fn dot_git_is_always_skipped_even_without_gitignore_mentioning_it() {
        let (dir, repo) = test_repo();
        let root = dir.path();
        fs::create_dir_all(root.join(".git")).unwrap();
        fs::write(root.join(".git").join("config"), "fake git internals").unwrap();
        fs::write(root.join("kept.txt"), "tracked").unwrap();

        stage_paths(&repo, root, &[root.to_path_buf()]).unwrap();

        let idx = index::read_index(&repo).unwrap();
        assert!(idx.contains_key("kept.txt"));
        assert!(!idx.keys().any(|k| k.starts_with(".git/")));
    }

    #[test]
    fn non_ignored_dotfile_is_still_added() {
        let (dir, repo) = test_repo();
        let root = dir.path();
        fs::write(root.join(".env"), "SECRET=1").unwrap();

        stage_paths(&repo, root, &[root.to_path_buf()]).unwrap();

        let idx = index::read_index(&repo).unwrap();
        assert!(idx.contains_key(".env"));
    }

    #[test]
    fn tablitignore_works_with_no_git_involved_at_all() {
        let (dir, repo) = test_repo();
        let root = dir.path();
        fs::write(root.join(TABLITIGNORE), "ignored.txt\n").unwrap();
        fs::write(root.join("ignored.txt"), "should not be tracked").unwrap();
        fs::write(root.join("kept.txt"), "should be tracked").unwrap();

        stage_paths(&repo, root, &[root.to_path_buf()]).unwrap();

        let idx = index::read_index(&repo).unwrap();
        assert!(idx.contains_key("kept.txt"));
        assert!(!idx.contains_key("ignored.txt"));
    }

    #[test]
    fn gitignore_and_tablitignore_layer_together() {
        let (dir, repo) = test_repo();
        let root = dir.path();
        fs::write(root.join(".gitignore"), "from-gitignore.txt\n").unwrap();
        fs::write(root.join(TABLITIGNORE), "from-tablitignore.txt\n").unwrap();
        fs::write(root.join("from-gitignore.txt"), "a").unwrap();
        fs::write(root.join("from-tablitignore.txt"), "b").unwrap();
        fs::write(root.join("kept.txt"), "c").unwrap();

        stage_paths(&repo, root, &[root.to_path_buf()]).unwrap();

        let idx = index::read_index(&repo).unwrap();
        assert!(idx.contains_key("kept.txt"));
        assert!(!idx.contains_key("from-gitignore.txt"));
        assert!(!idx.contains_key("from-tablitignore.txt"));
    }
}
