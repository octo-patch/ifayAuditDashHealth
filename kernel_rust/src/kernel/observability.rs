use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tracing::info;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ObsEvent {
    pub timestamp_ms: u128,
    pub name: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ObservabilitySnapshot {
    pub counters: HashMap<String, u64>,
    pub timings_ns: HashMap<String, u128>,
    pub event_count: usize,
}

#[derive(Clone)]
pub struct Observability {
    counters: Arc<RwLock<HashMap<String, u64>>>,
    timings_ns: Arc<RwLock<HashMap<String, u128>>>,
    events: Arc<RwLock<Vec<ObsEvent>>>,
}

impl Default for Observability {
    fn default() -> Self {
        Self::new()
    }
}

impl Observability {
    pub fn new() -> Self {
        Self {
            counters: Arc::new(RwLock::new(HashMap::new())),
            timings_ns: Arc::new(RwLock::new(HashMap::new())),
            events: Arc::new(RwLock::new(Vec::new())),
        }
    }

    pub fn increment(&self, key: &str, value: u64) {
        let mut lock = self.counters.write();
        let entry = lock.entry(key.to_string()).or_insert(0);
        *entry += value;
    }

    pub fn record_timing(&self, key: &str, duration: Duration) {
        let mut lock = self.timings_ns.write();
        lock.insert(key.to_string(), duration.as_nanos());
    }

    pub fn event(&self, name: impl Into<String>, detail: impl Into<String>) {
        let event = ObsEvent {
            timestamp_ms: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis(),
            name: name.into(),
            detail: detail.into(),
        };
        info!(event_name = %event.name, detail = %event.detail, "kernel event");
        self.events.write().push(event);
    }

    pub fn recent_events(&self, limit: usize) -> Vec<ObsEvent> {
        let lock = self.events.read();
        lock.iter().rev().take(limit).cloned().collect()
    }

    pub fn snapshot(&self) -> ObservabilitySnapshot {
        ObservabilitySnapshot {
            counters: self.counters.read().clone(),
            timings_ns: self.timings_ns.read().clone(),
            event_count: self.events.read().len(),
        }
    }

    pub fn span<T>(&self, key: &str, f: impl FnOnce() -> T) -> T {
        let start = Instant::now();
        let out = f();
        self.record_timing(key, start.elapsed());
        out
    }
}
