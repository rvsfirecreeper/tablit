use std::fs;
use std::io::Write;

use anyhow::{Context, Result, bail};

use crate::hash::Hash;
use crate::repo::Repo;

const MAGIC: &[u8; 4] = b"TBLO";
const VERSION: u8 = 1;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ObjectKind {
    Blob = 1,
    Table = 2,
}

impl ObjectKind {
    fn from_byte(b: u8) -> Result<ObjectKind> {
        match b {
            1 => Ok(ObjectKind::Blob),
            2 => Ok(ObjectKind::Table),
            other => bail!("unknown object kind byte {other:#04x}"),
        }
    }
}

/// Build the plaintext frame: magic(4) + version(1) + kind(1) + `payload_len` (8 bytes, LE) + payload.
fn frame_encode(kind: ObjectKind, payload: &[u8]) -> Vec<u8> {
    let mut frame = Vec::with_capacity(14 + payload.len());
    frame.extend_from_slice(MAGIC);
    frame.push(VERSION);
    frame.push(kind as u8);
    frame.extend_from_slice(&(payload.len() as u64).to_le_bytes());
    frame.extend_from_slice(payload);
    frame
}

fn frame_decode(frame: &[u8]) -> Result<(ObjectKind, &[u8])> {
    if frame.len() < 14 {
        bail!("object frame too short ({} bytes)", frame.len());
    }
    if &frame[0..4] != MAGIC {
        bail!("not a tablit object (bad magic)");
    }
    let version = frame[4];
    if version != VERSION {
        bail!("unsupported object version {version} — future format, upgrade tablit");
    }
    let kind = ObjectKind::from_byte(frame[5])?;
    let payload_len_raw = u64::from_le_bytes(frame[6..14].try_into().unwrap());
    let payload_len =
        usize::try_from(payload_len_raw).context("object payload length overflows usize")?;
    let payload = &frame[14..];
    if payload.len() != payload_len {
        bail!(
            "object payload length mismatch: header says {payload_len}, frame has {}",
            payload.len()
        );
    }
    Ok((kind, payload))
}

/// Hash `payload` (raw, uncompressed), then frame + zstd-compress it and write it to the
/// content-addressed store, atomically. A no-op if the object already exists (dedup).
pub fn write_object(repo: &Repo, kind: ObjectKind, payload: &[u8]) -> Result<Hash> {
    let hash = Hash::of(payload);
    let dest = repo.object_path(&hash);
    if dest.exists() {
        return Ok(hash);
    }

    let shard_dir = dest.parent().unwrap();
    fs::create_dir_all(shard_dir)
        .with_context(|| format!("creating object shard dir {}", shard_dir.display()))?;

    let frame = frame_encode(kind, payload);
    let compressed = zstd::encode_all(frame.as_slice(), 3).context("compressing object")?;

    let tmp_path = shard_dir.join(format!(".tmp-{}", hash.to_hex()));
    {
        let mut tmp = fs::File::create(&tmp_path)
            .with_context(|| format!("creating temp object file {}", tmp_path.display()))?;
        tmp.write_all(&compressed)?;
        tmp.sync_all()?;
    }
    fs::rename(&tmp_path, &dest)
        .with_context(|| format!("renaming temp object into place at {}", dest.display()))?;

    Ok(hash)
}

pub fn read_object(repo: &Repo, hash: &Hash) -> Result<(ObjectKind, Vec<u8>)> {
    let path = repo.object_path(hash);
    let compressed = fs::read(&path)
        .with_context(|| format!("reading object {} at {}", hash, path.display()))?;
    let frame = zstd::decode_all(compressed.as_slice())
        .with_context(|| format!("decompressing object {hash}"))?;
    let (kind, payload) =
        frame_decode(&frame).with_context(|| format!("parsing object frame for {hash}"))?;
    Ok((kind, payload.to_vec()))
}

pub fn object_exists(repo: &Repo, hash: &Hash) -> bool {
    repo.object_path(hash).exists()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn test_repo() -> (tempfile::TempDir, Repo) {
        let dir = tempdir().unwrap();
        fs::create_dir_all(dir.path().join(".tablit").join("objects")).unwrap();
        let repo = Repo::discover(dir.path()).unwrap();
        (dir, repo)
    }

    #[test]
    fn round_trip_blob() {
        let (_dir, repo) = test_repo();
        let hash = write_object(&repo, ObjectKind::Blob, b"hello world").unwrap();
        let (kind, payload) = read_object(&repo, &hash).unwrap();
        assert_eq!(kind, ObjectKind::Blob);
        assert_eq!(payload, b"hello world");
    }

    #[test]
    fn dedup_writes_once() {
        let (_dir, repo) = test_repo();
        let h1 = write_object(&repo, ObjectKind::Blob, b"same content").unwrap();
        let h2 = write_object(&repo, ObjectKind::Blob, b"same content").unwrap();
        assert_eq!(h1, h2);
        let path = repo.object_path(&h1);
        assert!(path.exists());
        // No leftover temp files from the second (skipped) write.
        let shard = path.parent().unwrap();
        let leftover_tmp = fs::read_dir(shard)
            .unwrap()
            .filter_map(Result::ok)
            .any(|e| e.file_name().to_string_lossy().starts_with(".tmp-"));
        assert!(!leftover_tmp);
    }

    #[test]
    fn corrupt_magic_is_rejected() {
        let (_dir, repo) = test_repo();
        let hash = write_object(&repo, ObjectKind::Blob, b"data").unwrap();
        let path = repo.object_path(&hash);
        // Overwrite with garbage that isn't even valid zstd.
        fs::write(&path, b"not a valid object at all").unwrap();
        assert!(read_object(&repo, &hash).is_err());
    }
}
