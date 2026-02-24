use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use thiserror::Error;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TemporalEvent {
    pub timestamp: u64,
    pub pid: u64,
    pub container_id: u16,
    pub op_code: u16,
    pub param: u8,
    pub shift_k: u8,
    pub old_state: u8,
    pub new_state: u8,
    pub view_id: u32,
    pub lifted_numeric: bool,
    pub metadata: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Checkpoint {
    pub timestamp: u64,
    pub states: HashMap<u16, u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ViewCursorEntry {
    pub pid: u64,
    pub container_id: u16,
    pub last_timestamp: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ViewCursorCheckpoint {
    pub upto_timestamp: u64,
    pub materialized_views: serde_json::Value,
    pub by_container_last: Vec<ViewCursorEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompactionMetadata {
    pub timestamp_ms: u128,
    pub window_size: u64,
    pub keep_recent_windows: u64,
    pub view_aware: bool,
    pub before_events: usize,
    pub after_events: usize,
    pub last_compacted_ts: u64,
}

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("io error: {0}")]
    Io(String),
    #[error("serde error: {0}")]
    Serde(String),
}

#[derive(Clone)]
pub struct AppendOnlyLog {
    path: Arc<PathBuf>,
    lock: Arc<Mutex<()>>,
}

impl AppendOnlyLog {
    pub fn new(path: impl Into<PathBuf>) -> Result<Self, StorageError> {
        let path = path.into();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| StorageError::Io(e.to_string()))?;
        }
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .map_err(|e| StorageError::Io(e.to_string()))?;

        Ok(Self {
            path: Arc::new(path),
            lock: Arc::new(Mutex::new(())),
        })
    }

    pub fn append_event(&self, event: &TemporalEvent) -> Result<(), StorageError> {
        let _guard = self.lock.lock();
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&*self.path)
            .map_err(|e| StorageError::Io(e.to_string()))?;
        let mut writer = BufWriter::new(file);
        let line = serde_json::to_string(event).map_err(|e| StorageError::Serde(e.to_string()))?;
        writer
            .write_all(line.as_bytes())
            .map_err(|e| StorageError::Io(e.to_string()))?;
        writer
            .write_all(b"\n")
            .map_err(|e| StorageError::Io(e.to_string()))?;
        writer.flush().map_err(|e| StorageError::Io(e.to_string()))?;
        Ok(())
    }

    pub fn read_all(&self) -> Result<Vec<TemporalEvent>, StorageError> {
        let _guard = self.lock.lock();
        if !self.path.exists() {
            File::create(&*self.path).map_err(|e| StorageError::Io(e.to_string()))?;
        }
        let file = OpenOptions::new()
            .read(true)
            .open(&*self.path)
            .map_err(|e| StorageError::Io(e.to_string()))?;

        let reader = BufReader::new(file);
        let mut events = Vec::new();
        for line in reader.lines() {
            let line = line.map_err(|e| StorageError::Io(e.to_string()))?;
            if line.trim().is_empty() {
                continue;
            }
            let event: TemporalEvent =
                serde_json::from_str(&line).map_err(|e| StorageError::Serde(e.to_string()))?;
            events.push(event);
        }
        Ok(events)
    }

    pub fn rewrite(&self, events: &[TemporalEvent]) -> Result<(), StorageError> {
        let _guard = self.lock.lock();
        let file = File::create(&*self.path).map_err(|e| StorageError::Io(e.to_string()))?;
        let mut writer = BufWriter::new(file);
        for event in events {
            let line = serde_json::to_string(event).map_err(|e| StorageError::Serde(e.to_string()))?;
            writer
                .write_all(line.as_bytes())
                .map_err(|e| StorageError::Io(e.to_string()))?;
            writer
                .write_all(b"\n")
                .map_err(|e| StorageError::Io(e.to_string()))?;
        }
        writer.flush().map_err(|e| StorageError::Io(e.to_string()))?;
        Ok(())
    }

    pub fn path(&self) -> &Path {
        self.path.as_ref().as_path()
    }
}

#[derive(Clone)]
pub struct CheckpointStore {
    dir: Arc<PathBuf>,
    lock: Arc<Mutex<()>>,
}

impl CheckpointStore {
    pub fn new(dir: impl Into<PathBuf>) -> Result<Self, StorageError> {
        let dir = dir.into();
        fs::create_dir_all(&dir).map_err(|e| StorageError::Io(e.to_string()))?;
        Ok(Self {
            dir: Arc::new(dir),
            lock: Arc::new(Mutex::new(())),
        })
    }

    pub fn save(&self, checkpoint: &Checkpoint) -> Result<PathBuf, StorageError> {
        let _guard = self.lock.lock();
        let filename = format!("checkpoint_{}.json", checkpoint.timestamp);
        let path = self.dir.join(filename);
        let file = File::create(&path).map_err(|e| StorageError::Io(e.to_string()))?;
        serde_json::to_writer_pretty(file, checkpoint)
            .map_err(|e| StorageError::Serde(e.to_string()))?;
        Ok(path)
    }

    pub fn latest(&self) -> Result<Option<Checkpoint>, StorageError> {
        let _guard = self.lock.lock();
        let mut best: Option<(u64, PathBuf)> = None;

        for entry in fs::read_dir(&*self.dir).map_err(|e| StorageError::Io(e.to_string()))? {
            let entry = entry.map_err(|e| StorageError::Io(e.to_string()))?;
            let path = entry.path();
            if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                if let Some(ts_str) = stem.strip_prefix("checkpoint_") {
                    if let Ok(ts) = ts_str.parse::<u64>() {
                        if best.as_ref().map(|(x, _)| ts > *x).unwrap_or(true) {
                            best = Some((ts, path));
                        }
                    }
                }
            }
        }

        if let Some((_, path)) = best {
            let file = File::open(path).map_err(|e| StorageError::Io(e.to_string()))?;
            let cp = serde_json::from_reader(file).map_err(|e| StorageError::Serde(e.to_string()))?;
            Ok(Some(cp))
        } else {
            Ok(None)
        }
    }
}

#[derive(Clone)]
pub struct ReplayEngine;

impl ReplayEngine {
    pub fn reconstruct(events: &[TemporalEvent], checkpoint: Option<&Checkpoint>) -> HashMap<u16, u8> {
        let mut state = checkpoint
            .map(|cp| cp.states.clone())
            .unwrap_or_default();
        for event in events {
            state.insert(event.container_id, event.new_state);
        }
        state
    }

    pub fn replay_window(events: &[TemporalEvent], from_ts: u64, to_ts: u64) -> Vec<TemporalEvent> {
        events
            .iter()
            .filter(|e| e.timestamp >= from_ts && e.timestamp <= to_ts)
            .cloned()
            .collect()
    }
}

#[derive(Clone)]
pub struct StorageManager {
    base_dir: Arc<PathBuf>,
    log: AppendOnlyLog,
    checkpoints: CheckpointStore,
}

impl StorageManager {
    pub fn new(base_dir: impl Into<PathBuf>) -> Result<Self, StorageError> {
        let base_dir = base_dir.into();
        fs::create_dir_all(&base_dir).map_err(|e| StorageError::Io(e.to_string()))?;
        let log = AppendOnlyLog::new(base_dir.join("events.log"))?;
        let checkpoints = CheckpointStore::new(base_dir.join("checkpoints"))?;
        Ok(Self {
            base_dir: Arc::new(base_dir),
            log,
            checkpoints,
        })
    }

    pub fn append_event(&self, event: &TemporalEvent) -> Result<(), StorageError> {
        self.log.append_event(event)
    }

    pub fn events(&self) -> Result<Vec<TemporalEvent>, StorageError> {
        self.log.read_all()
    }

    pub fn save_checkpoint(&self, checkpoint: &Checkpoint) -> Result<PathBuf, StorageError> {
        self.checkpoints.save(checkpoint)
    }

    pub fn latest_checkpoint(&self) -> Result<Option<Checkpoint>, StorageError> {
        self.checkpoints.latest()
    }

    pub fn reconstruct_state(&self) -> Result<HashMap<u16, u8>, StorageError> {
        let events = self.events()?;
        let cp = self.latest_checkpoint()?;
        Ok(ReplayEngine::reconstruct(&events, cp.as_ref()))
    }

    pub fn compact_by_latest_container_state(&self) -> Result<(), StorageError> {
        let events = self.events()?;
        let mut latest: HashMap<u16, TemporalEvent> = HashMap::new();
        for event in events {
            let take = latest
                .get(&event.container_id)
                .map(|old| event.timestamp >= old.timestamp)
                .unwrap_or(true);
            if take {
                latest.insert(event.container_id, event);
            }
        }

        let mut compacted: Vec<TemporalEvent> = latest.into_values().collect();
        compacted.sort_by_key(|e| e.timestamp);
        self.log.rewrite(&compacted)
    }

    pub fn compact_v2(
        &self,
        window_size: u64,
        keep_recent_windows: u64,
        view_aware: bool,
    ) -> Result<CompactionMetadata, StorageError> {
        let window_size = window_size.max(1);
        let events = self.events()?;
        if events.is_empty() {
            let metadata = CompactionMetadata {
                timestamp_ms: now_ms(),
                window_size,
                keep_recent_windows,
                view_aware,
                before_events: 0,
                after_events: 0,
                last_compacted_ts: 0,
            };
            self.save_compaction_metadata(&metadata)?;
            return Ok(metadata);
        }

        let max_ts = events.iter().map(|e| e.timestamp).max().unwrap_or(0);
        let tail_span = window_size.saturating_mul(keep_recent_windows);
        let tail_floor = max_ts.saturating_sub(tail_span);

        let mut compacted_by_key: HashMap<String, TemporalEvent> = HashMap::new();
        let mut passthrough = Vec::new();

        for event in events {
            if event.timestamp >= tail_floor || event.metadata.get("compaction_pinned") == Some(&"true".to_string()) {
                passthrough.push(event);
                continue;
            }

            let window = event.timestamp / window_size;
            let key = if view_aware {
                format!(
                    "w{window}:v{}:c{}:p{}",
                    event.view_id, event.container_id, event.pid
                )
            } else {
                format!("w{window}:c{}:p{}", event.container_id, event.pid)
            };

            let take = compacted_by_key
                .get(&key)
                .map(|old| event.timestamp >= old.timestamp)
                .unwrap_or(true);
            if take {
                compacted_by_key.insert(key, event);
            }
        }

        let before_events = compacted_by_key.len() + passthrough.len();
        let mut compacted = compacted_by_key.into_values().collect::<Vec<_>>();
        compacted.extend(passthrough);
        compacted.sort_by_key(|e| e.timestamp);

        let metadata = CompactionMetadata {
            timestamp_ms: now_ms(),
            window_size,
            keep_recent_windows,
            view_aware,
            before_events,
            after_events: compacted.len(),
            last_compacted_ts: max_ts,
        };

        self.log.rewrite(&compacted)?;
        self.save_compaction_metadata(&metadata)?;
        Ok(metadata)
    }

    pub fn events_since(&self, timestamp_exclusive: u64) -> Result<Vec<TemporalEvent>, StorageError> {
        let events = self.events()?;
        Ok(events
            .into_iter()
            .filter(|e| e.timestamp > timestamp_exclusive)
            .collect())
    }

    pub fn save_view_cursor_checkpoint(
        &self,
        checkpoint: &ViewCursorCheckpoint,
    ) -> Result<(), StorageError> {
        let path = self.base_dir.join("view_cursor_checkpoint.json");
        let file = File::create(path).map_err(|e| StorageError::Io(e.to_string()))?;
        serde_json::to_writer_pretty(file, checkpoint)
            .map_err(|e| StorageError::Serde(e.to_string()))
    }

    pub fn load_view_cursor_checkpoint(&self) -> Result<Option<ViewCursorCheckpoint>, StorageError> {
        let path = self.base_dir.join("view_cursor_checkpoint.json");
        if !path.exists() {
            return Ok(None);
        }
        let file = File::open(path).map_err(|e| StorageError::Io(e.to_string()))?;
        let checkpoint =
            serde_json::from_reader(file).map_err(|e| StorageError::Serde(e.to_string()))?;
        Ok(Some(checkpoint))
    }

    pub fn latest_compaction_metadata(&self) -> Result<Option<CompactionMetadata>, StorageError> {
        let path = self.base_dir.join("compaction_meta.json");
        if !path.exists() {
            return Ok(None);
        }
        let file = File::open(path).map_err(|e| StorageError::Io(e.to_string()))?;
        let metadata =
            serde_json::from_reader(file).map_err(|e| StorageError::Serde(e.to_string()))?;
        Ok(Some(metadata))
    }

    fn save_compaction_metadata(&self, metadata: &CompactionMetadata) -> Result<(), StorageError> {
        let path = self.base_dir.join("compaction_meta.json");
        let file = File::create(path).map_err(|e| StorageError::Io(e.to_string()))?;
        serde_json::to_writer_pretty(file, metadata)
            .map_err(|e| StorageError::Serde(e.to_string()))
    }

    pub fn log_path(&self) -> &Path {
        self.log.path()
    }
}

fn now_ms() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        std::env::temp_dir().join(format!("ifay_storage_{name}_{nonce}"))
    }

    #[test]
    fn compaction_v2_persists_metadata() {
        let dir = temp_dir("compaction");
        let storage = StorageManager::new(&dir).expect("storage init");

        for i in 0..5000_u64 {
            let mut metadata = HashMap::new();
            if i % 777 == 0 {
                metadata.insert("compaction_pinned".to_string(), "true".to_string());
            }
            storage
                .append_event(&TemporalEvent {
                    timestamp: i,
                    pid: (i % 4) as u64,
                    container_id: (i % 32) as u16,
                    op_code: (i % 5) as u16,
                    param: 0,
                    shift_k: 0,
                    old_state: 0,
                    new_state: (i % 255) as u8,
                    view_id: (i % 3) as u32,
                    lifted_numeric: false,
                    metadata,
                })
                .expect("append event");
        }

        let metadata = storage
            .compact_v2(250, 2, true)
            .expect("compact v2 should succeed");
        assert!(metadata.after_events > 0);

        let persisted = storage
            .latest_compaction_metadata()
            .expect("read metadata")
            .expect("metadata exists");
        assert_eq!(persisted.window_size, 250);
        assert!(persisted.after_events <= persisted.before_events);
    }

    #[test]
    fn view_cursor_checkpoint_roundtrip() {
        let dir = temp_dir("cursor");
        let storage = StorageManager::new(&dir).expect("storage init");
        let cp = ViewCursorCheckpoint {
            upto_timestamp: 42,
            materialized_views: serde_json::json!({"ok": true}),
            by_container_last: vec![ViewCursorEntry {
                pid: 10,
                container_id: 3,
                last_timestamp: 42,
            }],
        };

        storage
            .save_view_cursor_checkpoint(&cp)
            .expect("save cursor checkpoint");
        let loaded = storage
            .load_view_cursor_checkpoint()
            .expect("load cursor checkpoint")
            .expect("checkpoint should exist");

        assert_eq!(loaded.upto_timestamp, 42);
        assert_eq!(loaded.by_container_last.len(), 1);
    }
}
