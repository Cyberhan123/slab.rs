//! On-disk persistence for the ggml.llama kv-cache.
//!
//! Each agent thread gets a per-(model, session) snapshot directory under the
//! configured kv-cache root. The snapshot is the per-sequence state byte blob
//! (the same `state: Arc<[u8]>` the in-process snapshot path in `runtime.rs`
//! produces/consumes) plus a small JSON sidecar carrying the cached prompt
//! prefix, grammar, `n_past` and worker id.
//!
//! Layout: `<root>/<model_fp>/<sanitized_session_key>/{snapshot.bin, sidecar.json}`
//!
//! All I/O is best-effort: failures are logged and degrade to a cache miss /
//! skipped write. They never fail an inference turn.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use serde::{Deserialize, Serialize};
use slab_llama::LlamaSessionSnapshot;
use tracing::{debug, warn};

const SNAPSHOT_FILE: &str = "snapshot.bin";
const SIDECAR_FILE: &str = "sidecar.json";
/// Best-effort per-model session cap; oldest entries (by mtime) are evicted.
const MAX_SESSIONS_PER_MODEL: usize = 16;
/// Best-effort ceiling for the whole kv-cache root, every model included.
/// Sixteen snapshots of a 9B model with 9k-token threads come to 4.6 GiB; a
/// smaller ceiling would evict a set the per-model cap still allows.
const MAX_KV_CACHE_BYTES: u64 = 8 * 1024 * 1024 * 1024;

/// Stable identity for a loaded model, used as the top-level kv-cache directory.
///
/// Composed from the model path string + parameter count + byte size + the
/// context size and attention mode it was loaded with, reduced to a short hex
/// digest. A collision only ever causes a cache miss.
#[derive(Debug, Clone)]
pub(crate) struct ModelFingerprint(String);

impl ModelFingerprint {
    pub(crate) fn compute(
        model_path: &str,
        n_params: u64,
        model_size: u64,
        n_ctx: u32,
        flash_attn: bool,
    ) -> Self {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};

        let mut hasher = DefaultHasher::new();
        model_path.hash(&mut hasher);
        n_params.hash(&mut hasher);
        model_size.hash(&mut hasher);
        // A snapshot only loads into a context laid out the same way, and `auto`
        // sizing can resolve a different `n_ctx` on every load.
        n_ctx.hash(&mut hasher);
        flash_attn.hash(&mut hasher);
        Self(format!("{:016x}", hasher.finish()))
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

/// A snapshot restored from disk, ready to seed an in-process session binding.
pub(crate) struct CachedSession {
    pub snapshot: LlamaSessionSnapshot,
    /// The prompt prefix already prefilled when the snapshot was taken.
    pub cached_prompt: String,
    pub grammar: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct Sidecar {
    cached_prompt: String,
    grammar: Option<String>,
    n_past: i32,
    worker_id: usize,
}

/// Best-effort on-disk store for kv-cache snapshots.
#[derive(Debug)]
pub(crate) struct KvCacheStore {
    root: PathBuf,
    /// Ceiling for the bytes every stored session takes under `root`.
    max_bytes: u64,
}

impl KvCacheStore {
    pub(crate) fn new(root: PathBuf) -> Self {
        Self { root, max_bytes: MAX_KV_CACHE_BYTES }
    }

    /// A store whose root may hold `max_bytes`.
    #[cfg(test)]
    fn with_budget(root: PathBuf, max_bytes: u64) -> Self {
        Self { root, max_bytes }
    }

    fn session_dir(&self, model_fp: &ModelFingerprint, session_key: &str) -> PathBuf {
        self.root.join(model_fp.as_str()).join(sanitize_segment(session_key))
    }

    /// Load a cached snapshot for the (model, session) pair, if present and
    /// readable. Any I/O or parse error is logged and treated as a miss.
    pub(crate) fn load(
        &self,
        model_fp: &ModelFingerprint,
        session_key: &str,
    ) -> Option<CachedSession> {
        let dir = self.session_dir(model_fp, session_key);

        let blob = read_or_miss(&dir.join(SNAPSHOT_FILE), "snapshot")?;
        let sidecar_bytes = read_or_miss(&dir.join(SIDECAR_FILE), "sidecar")?;
        let sidecar: Sidecar = match serde_json::from_slice(&sidecar_bytes) {
            Ok(value) => value,
            Err(error) => {
                warn!(%error, dir = %dir.display(), "kv-cache: sidecar parse failed; miss");
                return None;
            }
        };

        Some(CachedSession {
            snapshot: LlamaSessionSnapshot {
                worker_id: sidecar.worker_id,
                n_past: sidecar.n_past,
                state: Arc::from(blob),
            },
            cached_prompt: sidecar.cached_prompt,
            grammar: sidecar.grammar,
        })
    }

    /// Persist a snapshot atomically (per file: tmp + rename). Best-effort.
    /// After writing, evicts the oldest sessions over the per-model count and
    /// over the byte ceiling of the whole root.
    pub(crate) fn save(
        &self,
        model_fp: &ModelFingerprint,
        session_key: &str,
        snapshot: &LlamaSessionSnapshot,
        cached_prompt: &str,
        grammar: Option<&str>,
    ) {
        let dir = self.session_dir(model_fp, session_key);
        if let Err(error) = fs::create_dir_all(&dir) {
            warn!(%error, dir = %dir.display(), "kv-cache: create_dir_all failed; skipping write");
            return;
        }

        let sidecar = Sidecar {
            cached_prompt: cached_prompt.to_owned(),
            grammar: grammar.map(str::to_owned),
            n_past: snapshot.n_past,
            worker_id: snapshot.worker_id,
        };
        let sidecar_bytes = match serde_json::to_vec(&sidecar) {
            Ok(bytes) => bytes,
            Err(error) => {
                warn!(%error, "kv-cache: sidecar serialize failed; skipping write");
                return;
            }
        };

        if let Err(error) = write_atomic(&dir.join(SNAPSHOT_FILE), snapshot.state.as_ref()) {
            warn!(%error, dir = %dir.display(), "kv-cache: snapshot write failed");
            return;
        }
        if let Err(error) = write_atomic(&dir.join(SIDECAR_FILE), &sidecar_bytes) {
            warn!(%error, dir = %dir.display(), "kv-cache: sidecar write failed");
        }

        self.evict_lru(model_fp);
        self.evict_over_budget(model_fp, session_key);
    }

    /// Best-effort: delete the stored snapshot. A snapshot the context refuses
    /// to load must not be restored again on the next turn.
    pub(crate) fn remove(&self, model_fp: &ModelFingerprint, session_key: &str) {
        let dir = self.session_dir(model_fp, session_key);
        if let Err(error) = fs::remove_dir_all(&dir)
            && error.kind() != io::ErrorKind::NotFound
        {
            warn!(%error, dir = %dir.display(), "kv-cache: remove failed");
        }
    }

    /// Best-effort per-model LRU eviction: keep the newest `MAX_SESSIONS_PER_MODEL`
    /// sessions (by modification time), remove the rest.
    fn evict_lru(&self, model_fp: &ModelFingerprint) {
        let model_dir = self.root.join(model_fp.as_str());
        let Some(mut entries) = collect_sessions_with_mtime(&model_dir) else {
            return;
        };
        if entries.len() <= MAX_SESSIONS_PER_MODEL {
            return;
        }
        entries.sort_by_key(|(_, mtime)| *mtime);
        let to_remove = entries.len().saturating_sub(MAX_SESSIONS_PER_MODEL);
        for (path, _) in entries.into_iter().take(to_remove) {
            if let Err(error) = fs::remove_dir_all(&path) {
                warn!(%error, dir = %path.display(), "kv-cache: evict remove_dir_all failed");
            }
        }
    }

    /// Best-effort: brings the whole root under `max_bytes`, removing the
    /// oldest sessions first. The session just written is never removed.
    fn evict_over_budget(&self, model_fp: &ModelFingerprint, session_key: &str) {
        let Some(mut sessions) = collect_stored_sessions(&self.root) else {
            return;
        };
        let total: u64 = sessions.iter().map(|session| session.bytes).sum();
        if total <= self.max_bytes {
            return;
        }

        // Oldest first; the path breaks a tie between two sessions written
        // within one modification-time tick.
        sessions.sort_by(|a, b| a.path.cmp(&b.path));
        sessions.sort_by_key(|session| session.mtime);
        let just_written = self.session_dir(model_fp, session_key);
        let mut over = total - self.max_bytes;
        for session in sessions {
            if over == 0 {
                break;
            }
            if session.path == just_written {
                continue;
            }
            match fs::remove_dir_all(&session.path) {
                Ok(()) => {
                    debug!(
                        dir = %session.path.display(),
                        bytes = session.bytes,
                        "evicted kv-cache session over the byte budget"
                    );
                    over = over.saturating_sub(session.bytes);
                }
                Err(error) => {
                    warn!(%error, dir = %session.path.display(), "kv-cache: evict remove_dir_all failed");
                }
            }
        }
    }
}

/// A session directory under the kv-cache root.
struct StoredSession {
    path: PathBuf,
    mtime: SystemTime,
    bytes: u64,
}

/// Every stored session under `root`, every model included, with its
/// modification time and size.
fn collect_stored_sessions(root: &Path) -> Option<Vec<StoredSession>> {
    let read = match fs::read_dir(root) {
        Ok(read) => read,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return None,
        Err(error) => {
            warn!(%error, dir = %root.display(), "kv-cache: read_dir of the root for eviction failed");
            return None;
        }
    };

    let mut sessions = Vec::new();
    for model in read.flatten() {
        if !model.path().is_dir() {
            continue;
        }
        if let Some(entries) = collect_sessions_with_mtime(&model.path()) {
            sessions.extend(entries.into_iter().map(|(path, mtime)| StoredSession {
                bytes: dir_bytes(&path),
                path,
                mtime,
            }));
        }
    }
    Some(sessions)
}

/// Bytes of the files directly under `dir`.
fn dir_bytes(dir: &Path) -> u64 {
    fs::read_dir(dir)
        .map(|read| {
            read.flatten()
                .filter_map(|entry| entry.metadata().ok())
                .map(|metadata| metadata.len())
                .sum()
        })
        .unwrap_or(0)
}

/// Read a file fully, returning `None` (miss) on NotFound / any read error
/// (after logging the non-NotFound errors).
fn read_or_miss(path: &Path, label: &str) -> Option<Vec<u8>> {
    match fs::read(path) {
        Ok(bytes) => Some(bytes),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => {
            warn!(%error, path = %path.display(), label, "kv-cache: {label} read failed; miss");
            None
        }
    }
}

fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    fs::write(&tmp, bytes)?;
    fs::rename(&tmp, path)?;
    Ok(())
}

fn collect_sessions_with_mtime(dir: &Path) -> Option<Vec<(PathBuf, SystemTime)>> {
    let mut out = Vec::new();
    let read = match fs::read_dir(dir) {
        Ok(r) => r,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return None,
        Err(error) => {
            warn!(%error, dir = %dir.display(), "kv-cache: read_dir for eviction failed");
            return None;
        }
    };
    for entry in read.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        match metadata.modified() {
            Ok(mtime) => out.push((path, mtime)),
            Err(_) => continue,
        }
    }
    Some(out)
}

/// Turn an arbitrary session_key into a single safe path segment.
fn sanitize_segment(key: &str) -> String {
    key.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot(n_past: i32, state: &[u8]) -> LlamaSessionSnapshot {
        LlamaSessionSnapshot { worker_id: 0, n_past, state: Arc::from(state) }
    }

    #[test]
    fn fingerprint_is_deterministic_and_sensitive() {
        let a = ModelFingerprint::compute("/models/x.gguf", 1_000, 5_000, 4096, true);
        let a2 = ModelFingerprint::compute("/models/x.gguf", 1_000, 5_000, 4096, true);
        assert_eq!(a.as_str(), a2.as_str(), "same inputs -> same fingerprint");

        let b = ModelFingerprint::compute("/models/x.gguf", 1_001, 5_000, 4096, true);
        assert_ne!(a.as_str(), b.as_str(), "n_params changes the fingerprint");

        let c = ModelFingerprint::compute("/models/y.gguf", 1_000, 5_000, 4096, true);
        assert_ne!(a.as_str(), c.as_str(), "path changes the fingerprint");

        // A snapshot only loads into a context laid out the same way.
        let d = ModelFingerprint::compute("/models/x.gguf", 1_000, 5_000, 8192, true);
        assert_ne!(a.as_str(), d.as_str(), "n_ctx changes the fingerprint");
        let e = ModelFingerprint::compute("/models/x.gguf", 1_000, 5_000, 4096, false);
        assert_ne!(a.as_str(), e.as_str(), "flash attention changes the fingerprint");

        assert!(a.as_str().chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn remove_deletes_the_stored_snapshot() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let store = KvCacheStore::new(tmp.path().to_path_buf());
        let fp = ModelFingerprint::compute("/models/x.gguf", 100, 500, 4096, true);
        store.save(&fp, "agent:k", &snapshot(1, &[1]), "p", None);

        store.remove(&fp, "agent:k");

        assert!(store.load(&fp, "agent:k").is_none(), "a removed snapshot is a miss");
        // Nothing left to remove is not an error.
        store.remove(&fp, "agent:k");
    }

    #[test]
    fn sanitize_replaces_unsafe_chars() {
        assert_eq!(sanitize_segment("agent:thread-1"), "agent_thread-1");
        assert_eq!(sanitize_segment("a/b\\c"), "a_b_c");
        assert_eq!(sanitize_segment("ok_123"), "ok_123");
    }

    #[test]
    fn save_and_load_round_trip() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let store = KvCacheStore::new(tmp.path().to_path_buf());
        let fp = ModelFingerprint::compute("/models/x.gguf", 100, 500, 4096, true);

        assert!(store.load(&fp, "agent:thread-1").is_none(), "no snapshot before save");

        store.save(
            &fp,
            "agent:thread-1",
            &snapshot(42, &[1, 2, 3, 4]),
            "prefilled-prefix",
            Some("grammar"),
        );

        let cached = store.load(&fp, "agent:thread-1").expect("snapshot should load after save");
        assert_eq!(cached.snapshot.n_past, 42);
        assert_eq!(cached.snapshot.state.as_ref(), &[1, 2, 3, 4]);
        assert_eq!(cached.snapshot.worker_id, 0);
        assert_eq!(cached.cached_prompt, "prefilled-prefix");
        assert_eq!(cached.grammar.as_deref(), Some("grammar"));
    }

    #[test]
    fn different_sessions_are_isolated() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let store = KvCacheStore::new(tmp.path().to_path_buf());
        let fp = ModelFingerprint::compute("/models/x.gguf", 100, 500, 4096, true);

        store.save(&fp, "agent:a", &snapshot(1, &[1]), "pa", None);
        store.save(&fp, "agent:b", &snapshot(2, &[2, 2]), "pb", None);

        let a = store.load(&fp, "agent:a").expect("a present");
        let b = store.load(&fp, "agent:b").expect("b present");
        assert_eq!(a.snapshot.state.as_ref(), &[1]);
        assert_eq!(b.snapshot.state.as_ref(), &[2, 2]);
    }

    #[test]
    fn different_models_are_isolated() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let store = KvCacheStore::new(tmp.path().to_path_buf());
        let fp1 = ModelFingerprint::compute("/models/a.gguf", 100, 500, 4096, true);
        let fp2 = ModelFingerprint::compute("/models/b.gguf", 100, 500, 4096, true);

        store.save(&fp1, "agent:x", &snapshot(1, &[1]), "p", None);
        assert!(store.load(&fp2, "agent:x").is_none(), "different model -> miss");
        assert!(store.load(&fp1, "agent:x").is_some());
    }

    #[test]
    fn load_treats_corrupt_sidecar_as_miss() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let store = KvCacheStore::new(tmp.path().to_path_buf());
        let fp = ModelFingerprint::compute("/models/x.gguf", 100, 500, 4096, true);
        let dir = store.session_dir(&fp, "agent:c");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(SNAPSHOT_FILE), b"bytes").unwrap();
        fs::write(dir.join(SIDECAR_FILE), b"not json").unwrap();

        assert!(store.load(&fp, "agent:c").is_none(), "corrupt sidecar should be a miss");
    }

    #[test]
    fn save_overwrites_previous_snapshot() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let store = KvCacheStore::new(tmp.path().to_path_buf());
        let fp = ModelFingerprint::compute("/models/x.gguf", 100, 500, 4096, true);

        store.save(&fp, "agent:k", &snapshot(1, &[1]), "p1", None);
        store.save(&fp, "agent:k", &snapshot(9, &[9, 9, 9]), "p2", Some("g"));

        let cached = store.load(&fp, "agent:k").expect("present after overwrite");
        assert_eq!(cached.snapshot.n_past, 9);
        assert_eq!(cached.snapshot.state.as_ref(), &[9, 9, 9]);
        assert_eq!(cached.cached_prompt, "p2");
    }

    #[test]
    fn evict_lru_keeps_newest_sessions() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let store = KvCacheStore::new(tmp.path().to_path_buf());
        let fp = ModelFingerprint::compute("/models/x.gguf", 100, 500, 4096, true);

        // Write MAX+2 sessions; each save triggers an eviction pass.
        for index in 0..(MAX_SESSIONS_PER_MODEL + 2) {
            store.save(
                &fp,
                &format!("agent:{index}"),
                &snapshot(index as i32, &[index as u8]),
                "p",
                None,
            );
        }

        // Eviction caps the per-model session count at MAX (modulo mtime
        // resolution ties — assert the upper bound, not an exact count).
        let model_dir = tmp.path().join(fp.as_str());
        let remaining = fs::read_dir(&model_dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.path().is_dir())
            .count();
        assert!(
            remaining <= MAX_SESSIONS_PER_MODEL,
            "eviction should cap sessions per model at {MAX_SESSIONS_PER_MODEL}, got {remaining}"
        );

        // The newest session must always survive eviction.
        let last = MAX_SESSIONS_PER_MODEL + 1;
        assert!(store.load(&fp, &format!("agent:{last}")).is_some());
    }

    /// Bytes of every file under `dir`.
    fn tree_bytes(dir: &Path) -> u64 {
        match fs::read_dir(dir) {
            Ok(read) => read.flatten().map(|entry| tree_bytes(&entry.path())).sum(),
            Err(_) => fs::metadata(dir).map(|metadata| metadata.len()).unwrap_or(0),
        }
    }

    /// Sessions stored under the root, every model included.
    fn session_count(root: &Path) -> usize {
        fs::read_dir(root)
            .expect("root readable")
            .flatten()
            .filter(|model| model.path().is_dir())
            .map(|model| {
                fs::read_dir(model.path())
                    .expect("model dir readable")
                    .flatten()
                    .filter(|session| session.path().is_dir())
                    .count()
            })
            .sum()
    }

    // A session is its snapshot plus a sidecar of some 60 bytes.
    #[test]
    fn sessions_over_the_byte_budget_go_from_the_oldest() {
        let tmp = tempfile::tempdir().expect("tempdir");
        // Two sessions fit under the budget, three do not.
        let store = KvCacheStore::with_budget(tmp.path().to_path_buf(), 400);
        let fp = ModelFingerprint::compute("/models/x.gguf", 100, 500, 4096, true);

        store.save(&fp, "agent:a", &snapshot(1, &[0; 100]), "p", None);
        store.save(&fp, "agent:b", &snapshot(2, &[0; 100]), "p", None);
        assert_eq!(session_count(tmp.path()), 2, "under the budget nothing is removed");

        store.save(&fp, "agent:c", &snapshot(3, &[0; 100]), "p", None);

        assert!(store.load(&fp, "agent:c").is_some(), "the session just written stays");
        assert_eq!(session_count(tmp.path()), 2, "one of the two older sessions had to go");
        assert!(tree_bytes(tmp.path()) <= 400, "the root is back under the budget");
    }

    #[test]
    fn a_session_alone_over_the_budget_stays() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let store = KvCacheStore::with_budget(tmp.path().to_path_buf(), 100);
        let fp = ModelFingerprint::compute("/models/x.gguf", 100, 500, 4096, true);

        store.save(&fp, "agent:a", &snapshot(1, &[0; 100]), "p", None);
        assert!(store.load(&fp, "agent:a").is_some(), "nothing else to remove");

        store.save(&fp, "agent:b", &snapshot(2, &[0; 100]), "p", None);
        assert!(store.load(&fp, "agent:a").is_none(), "the older session goes");
        assert!(store.load(&fp, "agent:b").is_some());
    }

    #[test]
    fn the_byte_budget_spans_every_model() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let store = KvCacheStore::with_budget(tmp.path().to_path_buf(), 400);
        let fp1 = ModelFingerprint::compute("/models/a.gguf", 100, 500, 4096, true);
        let fp2 = ModelFingerprint::compute("/models/b.gguf", 100, 500, 4096, true);

        store.save(&fp1, "agent:x", &snapshot(1, &[0; 100]), "p", None);
        store.save(&fp2, "agent:y", &snapshot(2, &[0; 100]), "p", None);
        store.save(&fp2, "agent:z", &snapshot(3, &[0; 100]), "p", None);

        assert!(store.load(&fp2, "agent:z").is_some(), "the session just written stays");
        assert_eq!(session_count(tmp.path()), 2, "the budget counts both models together");
        assert!(tree_bytes(tmp.path()) <= 400);
    }
}
