use crate::kernel::storage::TemporalEvent;
use crate::kernel::storage::{ViewCursorCheckpoint, ViewCursorEntry};
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TemporalView {
    pub by_timestamp: BTreeMap<u64, Vec<TemporalEvent>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CausalEdge {
    pub from_timestamp: u64,
    pub to_timestamp: u64,
    pub container_id: u16,
    pub pid: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CausalView {
    pub edges: Vec<CausalEdge>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RelationalView {
    pub by_view: HashMap<u32, HashMap<u16, u8>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MaterializedViews {
    pub temporal: TemporalView,
    pub causal: CausalView,
    pub relational: RelationalView,
}

impl MaterializedViews {
    pub fn from_events(events: &[TemporalEvent]) -> Self {
        let mut by_timestamp: BTreeMap<u64, Vec<TemporalEvent>> = BTreeMap::new();
        let mut by_container_last: HashMap<(u64, u16), u64> = HashMap::new();
        let mut edges = Vec::new();
        let mut by_view: HashMap<u32, HashMap<u16, u8>> = HashMap::new();

        for event in events {
            by_timestamp
                .entry(event.timestamp)
                .or_default()
                .push(event.clone());

            let key = (event.pid, event.container_id);
            if let Some(prev_ts) = by_container_last.get(&key) {
                edges.push(CausalEdge {
                    from_timestamp: *prev_ts,
                    to_timestamp: event.timestamp,
                    container_id: event.container_id,
                    pid: event.pid,
                });
            }
            by_container_last.insert(key, event.timestamp);

            by_view
                .entry(event.view_id)
                .or_default()
                .insert(event.container_id, event.new_state);
        }

        Self {
            temporal: TemporalView { by_timestamp },
            causal: CausalView { edges },
            relational: RelationalView { by_view },
        }
    }
}

#[derive(Clone)]
pub struct ViewEngine {
    views: Arc<RwLock<MaterializedViews>>,
    by_container_last: Arc<RwLock<HashMap<(u64, u16), u64>>>,
}

impl ViewEngine {
    pub fn new() -> Self {
        Self {
            views: Arc::new(RwLock::new(MaterializedViews {
                temporal: TemporalView {
                    by_timestamp: BTreeMap::new(),
                },
                causal: CausalView { edges: Vec::new() },
                relational: RelationalView {
                    by_view: HashMap::new(),
                },
            })),
            by_container_last: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub fn rebuild(&self, events: &[TemporalEvent]) {
        *self.views.write() = MaterializedViews::from_events(events);
        let mut by_container_last = HashMap::new();
        for event in events {
            by_container_last.insert((event.pid, event.container_id), event.timestamp);
        }
        *self.by_container_last.write() = by_container_last;
    }

    pub fn apply_event(&self, event: &TemporalEvent) {
        self.apply_events(std::slice::from_ref(event));
    }

    pub fn apply_events(&self, events: &[TemporalEvent]) {
        if events.is_empty() {
            return;
        }

        let mut ordered = events.to_vec();
        ordered.sort_by_key(|e| (e.timestamp, e.view_id, e.pid, e.container_id));

        let mut by_container_last = self.by_container_last.write();
        let mut views = self.views.write();

        for event in &ordered {
            let key = (event.pid, event.container_id);
            let prev_ts = by_container_last.get(&key).copied();
            by_container_last.insert(key, event.timestamp);

            views
                .temporal
                .by_timestamp
                .entry(event.timestamp)
                .or_default()
                .push(event.clone());

            if let Some(from_timestamp) = prev_ts {
                views.causal.edges.push(CausalEdge {
                    from_timestamp,
                    to_timestamp: event.timestamp,
                    container_id: event.container_id,
                    pid: event.pid,
                });
            }

            views
                .relational
                .by_view
                .entry(event.view_id)
                .or_default()
                .insert(event.container_id, event.new_state);
        }
    }

    pub fn export_cursor_checkpoint(&self) -> Result<ViewCursorCheckpoint, String> {
        let views = self.views.read().clone();
        let by_container_last = self
            .by_container_last
            .read()
            .iter()
            .map(|((pid, container_id), last_timestamp)| ViewCursorEntry {
                pid: *pid,
                container_id: *container_id,
                last_timestamp: *last_timestamp,
            })
            .collect::<Vec<_>>();

        let upto_timestamp = views
            .temporal
            .by_timestamp
            .keys()
            .next_back()
            .copied()
            .unwrap_or(0);

        let materialized_views =
            serde_json::to_value(&views).map_err(|e| format!("view cursor serialize failed: {e}"))?;

        Ok(ViewCursorCheckpoint {
            upto_timestamp,
            materialized_views,
            by_container_last,
        })
    }

    pub fn restore_from_cursor_checkpoint(&self, checkpoint: &ViewCursorCheckpoint) -> Result<(), String> {
        let views: MaterializedViews = serde_json::from_value(checkpoint.materialized_views.clone())
            .map_err(|e| format!("view cursor deserialize failed: {e}"))?;

        let by_container_last = checkpoint
            .by_container_last
            .iter()
            .map(|entry| ((entry.pid, entry.container_id), entry.last_timestamp))
            .collect::<HashMap<_, _>>();

        *self.views.write() = views;
        *self.by_container_last.write() = by_container_last;
        Ok(())
    }

    pub fn snapshot(&self) -> MaterializedViews {
        self.views.read().clone()
    }

    pub fn query_temporal_window(&self, from_ts: u64, to_ts: u64) -> Vec<TemporalEvent> {
        let lock = self.views.read();
        lock.temporal
            .by_timestamp
            .range(from_ts..=to_ts)
            .flat_map(|(_, events)| events.clone())
            .collect()
    }

    pub fn query_relational_view(&self, view_id: u32) -> HashMap<u16, u8> {
        self.views
            .read()
            .relational
            .by_view
            .get(&view_id)
            .cloned()
            .unwrap_or_default()
    }

    pub fn causal_successors(&self, pid: u64, container_id: u16, from_ts: u64) -> Vec<u64> {
        self.views
            .read()
            .causal
            .edges
            .iter()
            .filter(|e| e.pid == pid && e.container_id == container_id && e.from_timestamp >= from_ts)
            .map(|e| e.to_timestamp)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synth_events(count: usize) -> Vec<TemporalEvent> {
        (0..count)
            .map(|i| TemporalEvent {
                timestamp: i as u64,
                pid: (i % 7) as u64,
                container_id: (i % 128) as u16,
                op_code: (i % 8) as u16,
                param: (i % 4) as u8,
                shift_k: 0,
                old_state: (i % 256) as u8,
                new_state: ((i + 1) % 256) as u8,
                view_id: (i % 5) as u32,
                lifted_numeric: false,
                metadata: HashMap::new(),
            })
            .collect()
    }

    #[test]
    fn batch_apply_matches_full_rebuild_for_large_stream() {
        let events = synth_events(25_000);
        let full = MaterializedViews::from_events(&events);

        let engine = ViewEngine::new();
        engine.apply_events(&events);
        let incremental = engine.snapshot();

        assert_eq!(full.temporal.by_timestamp.len(), incremental.temporal.by_timestamp.len());
        assert_eq!(full.causal.edges.len(), incremental.causal.edges.len());
        assert_eq!(full.relational.by_view, incremental.relational.by_view);
    }

    #[test]
    fn cursor_checkpoint_restore_then_tail_apply_is_consistent() {
        let events = synth_events(12_000);
        let split = 8_000;

        let source = ViewEngine::new();
        source.apply_events(&events[..split]);
        let checkpoint = source
            .export_cursor_checkpoint()
            .expect("checkpoint export failed");

        let recovered = ViewEngine::new();
        recovered
            .restore_from_cursor_checkpoint(&checkpoint)
            .expect("checkpoint restore failed");
        recovered.apply_events(&events[split..]);

        let full = ViewEngine::new();
        full.apply_events(&events);

        assert_eq!(recovered.snapshot().relational.by_view, full.snapshot().relational.by_view);
        assert_eq!(
            recovered.snapshot().causal.edges.len(),
            full.snapshot().causal.edges.len()
        );
    }
}
