use std::collections::BTreeMap;

use anyhow::{Result, bail};

use crate::hash::Hash;
use crate::index::Index;
use crate::objects::{ObjectKind, read_object, write_object};
use crate::repo::Repo;
use crate::table::{DirEntry, Table, decode_table, encode_table, make_dir_key, parse_dir_key};

/// In-memory nested form of a directory, built from the flat index before it's
/// serialized bottom-up into content-addressed Table objects.
enum Node {
    File(String),
    Dir(BTreeMap<String, Node>),
}

fn insert_into(
    dir: &mut BTreeMap<String, Node>,
    parts: &[&str],
    blob_hash_hex: &str,
) -> Result<()> {
    if parts.len() == 1 {
        dir.insert(parts[0].to_string(), Node::File(blob_hash_hex.to_string()));
        return Ok(());
    }
    let entry = dir
        .entry(parts[0].to_string())
        .or_insert_with(|| Node::Dir(BTreeMap::new()));
    match entry {
        Node::Dir(sub) => insert_into(sub, &parts[1..], blob_hash_hex),
        Node::File(_) => bail!(
            "path conflict: {:?} is both a file and a directory prefix",
            parts[0]
        ),
    }
}

fn write_dir(repo: &Repo, dir: &BTreeMap<String, Node>) -> Result<Hash> {
    let mut table = Table::new();
    for (name, node) in dir {
        match node {
            Node::File(hash_hex) => {
                table.insert(make_dir_key(&DirEntry::File(name)), hash_hex.clone());
            }
            Node::Dir(sub) => {
                let sub_hash = write_dir(repo, sub)?;
                table.insert(make_dir_key(&DirEntry::Subdir(name)), sub_hash.to_hex());
            }
        }
    }
    let bytes = encode_table(&table)?;
    write_object(repo, ObjectKind::Table, &bytes)
}

/// Build a (possibly nested) directory Table tree from the flat staged index,
/// writing every level to the object store bottom-up, and return the root hash.
pub fn build_tree_from_index(repo: &Repo, index: &Index) -> Result<Hash> {
    let mut root: BTreeMap<String, Node> = BTreeMap::new();
    for (path, blob_hash_hex) in index {
        let parts: Vec<&str> = path.split('/').collect();
        insert_into(&mut root, &parts, blob_hash_hex)?;
    }
    write_dir(repo, &root)
}

fn walk_tree_into(repo: &Repo, table_hash: &Hash, prefix: &str, out: &mut Index) -> Result<()> {
    let (kind, payload) = read_object(repo, table_hash)?;
    if kind != ObjectKind::Table {
        bail!("expected a Table object at {table_hash}, found a Blob");
    }
    let table = decode_table(&payload)?;
    for (key, value) in &table {
        let Some(entry) = parse_dir_key(key) else {
            continue;
        };
        match entry {
            DirEntry::File(name) => {
                let path = join_path(prefix, name);
                out.insert(path, value.clone());
            }
            DirEntry::Subdir(name) => {
                let sub_hash = Hash::from_hex(value)?;
                let path = join_path(prefix, name);
                walk_tree_into(repo, &sub_hash, &path, out)?;
            }
        }
    }
    Ok(())
}

fn join_path(prefix: &str, name: &str) -> String {
    if prefix.is_empty() {
        name.to_string()
    } else {
        format!("{prefix}/{name}")
    }
}

/// Inverse of `build_tree_from_index`: recursively decode a root tree Table hash
/// back into a flat repo-relative-path -> blob-hash index.
pub fn walk_tree(repo: &Repo, root_hash: &Hash) -> Result<Index> {
    let mut result = Index::new();
    walk_tree_into(repo, root_hash, "", &mut result)?;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    fn test_repo() -> (tempfile::TempDir, Repo) {
        let dir = tempdir().unwrap();
        fs::create_dir_all(dir.path().join(".tablit").join("objects")).unwrap();
        let repo = Repo::discover(dir.path()).unwrap();
        (dir, repo)
    }

    #[test]
    fn build_then_walk_round_trips() {
        let (_dir, repo) = test_repo();
        let mut index = Index::new();
        index.insert("a.txt".to_string(), Hash::of(b"file a").to_hex());
        index.insert("sub/b.txt".to_string(), Hash::of(b"file b").to_hex());
        index.insert(
            "sub/notes.txt".to_string(),
            Hash::of(b"dotted name").to_hex(),
        );
        index.insert("sub/deep/c.txt".to_string(), Hash::of(b"file c").to_hex());

        let root_hash = build_tree_from_index(&repo, &index).unwrap();
        let walked = walk_tree(&repo, &root_hash).unwrap();
        assert_eq!(index, walked);
    }

    #[test]
    fn empty_index_produces_empty_tree() {
        let (_dir, repo) = test_repo();
        let index = Index::new();
        let root_hash = build_tree_from_index(&repo, &index).unwrap();
        let walked = walk_tree(&repo, &root_hash).unwrap();
        assert!(walked.is_empty());
    }
}
