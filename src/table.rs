use std::collections::BTreeMap;

use anyhow::{Context, Result};

/// A Table: a plain key -> value map. `BTreeMap` iterates in sorted key order, and
/// `serde_json` preserves that order when serializing a `BTreeMap`, so encoding is
/// deterministic — required since tables are content-addressed (hashed).
pub type Table = BTreeMap<String, String>;

pub fn encode_table(table: &Table) -> Result<Vec<u8>> {
    serde_json::to_vec(table).context("encoding table as JSON")
}

pub fn decode_table(bytes: &[u8]) -> Result<Table> {
    serde_json::from_slice(bytes).context("decoding table from JSON")
}

// --- Directory-table keys: `directory.subdir.<name>` / `directory.file.<name>` ---
//
// The role segment ("subdir" vs "file") tells a walker what kind of object the value
// hash points at, without needing a value-level type tag. `<name>` is the raw path
// component, taken verbatim after the second '.' — never re-split — so a name that
// itself contains a '.' (e.g. "notes.txt") round-trips correctly.

const DIR_PREFIX: &str = "directory";
const DIR_ROLE_SUBDIR: &str = "subdir";
const DIR_ROLE_FILE: &str = "file";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DirEntry<'a> {
    Subdir(&'a str),
    File(&'a str),
}

/// Parse a table key as a directory entry. Returns `None` for keys that aren't
/// `directory.*` keys (e.g. commit fields), so callers can skip non-entry keys.
pub fn parse_dir_key(key: &str) -> Option<DirEntry<'_>> {
    let mut parts = key.splitn(3, '.');
    let prefix = parts.next()?;
    let role = parts.next()?;
    let name = parts.next()?;
    if prefix != DIR_PREFIX || name.is_empty() {
        return None;
    }
    match role {
        DIR_ROLE_SUBDIR => Some(DirEntry::Subdir(name)),
        DIR_ROLE_FILE => Some(DirEntry::File(name)),
        _ => None,
    }
}

pub fn make_dir_key(entry: &DirEntry<'_>) -> String {
    match entry {
        DirEntry::Subdir(name) => format!("{DIR_PREFIX}.{DIR_ROLE_SUBDIR}.{name}"),
        DirEntry::File(name) => format!("{DIR_PREFIX}.{DIR_ROLE_FILE}.{name}"),
    }
}

// --- Commit-table fixed keys ---

pub const COMMIT_TREE: &str = "commit.tree";
pub const COMMIT_PARENT: &str = "commit.parent";
pub const COMMIT_MESSAGE: &str = "commit.message";
pub const COMMIT_AUTHOR: &str = "commit.author";
pub const COMMIT_TIMESTAMP: &str = "commit.timestamp";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_encode_decode_round_trip() {
        let mut t = Table::new();
        t.insert("commit.author".to_string(), "John Doe".to_string());
        t.insert(
            "commit.message".to_string(),
            "Fix overflow bug in multiplication".to_string(),
        );
        let bytes = encode_table(&t).unwrap();
        let decoded = decode_table(&bytes).unwrap();
        assert_eq!(t, decoded);
    }

    #[test]
    fn encoding_is_order_independent() {
        let mut a = Table::new();
        a.insert("b".to_string(), "2".to_string());
        a.insert("a".to_string(), "1".to_string());

        let mut b = Table::new();
        b.insert("a".to_string(), "1".to_string());
        b.insert("b".to_string(), "2".to_string());

        assert_eq!(encode_table(&a).unwrap(), encode_table(&b).unwrap());
    }

    #[test]
    fn dir_key_round_trip_with_dotted_name() {
        let key = make_dir_key(&DirEntry::File("notes.txt"));
        assert_eq!(key, "directory.file.notes.txt");
        assert_eq!(parse_dir_key(&key), Some(DirEntry::File("notes.txt")));

        let key2 = make_dir_key(&DirEntry::Subdir("my.backup.dir"));
        assert_eq!(
            parse_dir_key(&key2),
            Some(DirEntry::Subdir("my.backup.dir"))
        );
    }

    #[test]
    fn non_directory_keys_dont_parse_as_entries() {
        assert_eq!(parse_dir_key(COMMIT_AUTHOR), None);
        assert_eq!(parse_dir_key(COMMIT_TREE), None);
    }
}
