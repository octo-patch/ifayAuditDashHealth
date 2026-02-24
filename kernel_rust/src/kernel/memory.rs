use crate::kernel::storage::{
    Checkpoint, CompactionMetadata, ReplayEngine, StorageError, StorageManager, TemporalEvent,
};
use crate::kernel::numeric::ApScalar;
use memmap2::{Mmap, MmapMut, MmapOptions};
use parking_lot::{Mutex, RwLock};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;
use thiserror::Error;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum PageAccess {
    ReadOnly,
    ReadWrite,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VirtualPage {
    pub base: u64,
    pub size: usize,
    pub access: PageAccess,
}

#[derive(Clone)]
pub struct VirtualMemoryManager {
    next_base: Arc<Mutex<u64>>,
    regions: Arc<RwLock<HashMap<u64, VirtualRegion>>>,
    container_pages: Arc<RwLock<HashMap<u16, u64>>>,
}

enum RegionBacking {
    Mmap(MmapMut),
    Heap(Vec<u8>),
}

struct VirtualRegion {
    page: VirtualPage,
    backing: RegionBacking,
}

impl VirtualRegion {
    fn as_slice(&self) -> &[u8] {
        match &self.backing {
            RegionBacking::Mmap(m) => &m[..],
            RegionBacking::Heap(v) => v.as_slice(),
        }
    }

    fn as_mut_slice(&mut self) -> &mut [u8] {
        match &mut self.backing {
            RegionBacking::Mmap(m) => &mut m[..],
            RegionBacking::Heap(v) => v.as_mut_slice(),
        }
    }
}

impl VirtualMemoryManager {
    pub fn new() -> Self {
        Self {
            next_base: Arc::new(Mutex::new(0x1000_0000)),
            regions: Arc::new(RwLock::new(HashMap::new())),
            container_pages: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub fn allocate(&self, size: usize, access: PageAccess) -> VirtualPage {
        let mut base_lock = self.next_base.lock();
        let base = *base_lock;
        *base_lock += size as u64 + 0x1000;

        let page = VirtualPage { base, size, access };

        let backing = if size == 0 {
            RegionBacking::Heap(Vec::new())
        } else {
            match MmapOptions::new().len(size).map_anon() {
                Ok(mmap) => RegionBacking::Mmap(mmap),
                Err(_) => RegionBacking::Heap(vec![0; size]),
            }
        };

        self.regions.write().insert(
            base,
            VirtualRegion {
                page: page.clone(),
                backing,
            },
        );
        page
    }

    pub fn allocate_for_container(&self, container_id: u16, size: usize, access: PageAccess) -> VirtualPage {
        let page = self.allocate(size, access);
        self.container_pages.write().insert(container_id, page.base);
        page
    }

    pub fn container_base(&self, container_id: u16) -> Option<u64> {
        self.container_pages.read().get(&container_id).copied()
    }

    pub fn write(&self, base: u64, offset: usize, data: &[u8]) -> Result<(), String> {
        let mut regions = self.regions.write();
        let region = regions
            .get_mut(&base)
            .ok_or_else(|| format!("page {base:#x} not found"))?;
        let page = region.page.clone();

        if matches!(page.access, PageAccess::ReadOnly) {
            return Err("page is read-only".to_string());
        }
        if offset + data.len() > page.size {
            return Err("write out of bounds".to_string());
        }

        let raw = region.as_mut_slice();
        raw[offset..offset + data.len()].copy_from_slice(data);

        if let RegionBacking::Mmap(mmap) = &mut region.backing {
            mmap.flush().map_err(|e| format!("flush failed for {base:#x}: {e}"))?;
        }
        Ok(())
    }

    pub fn read(&self, base: u64, offset: usize, len: usize) -> Result<Vec<u8>, String> {
        let regions = self.regions.read();
        let region = regions
            .get(&base)
            .ok_or_else(|| format!("page {base:#x} not found"))?;
        let page = region.page.clone();

        if offset + len > page.size {
            return Err("read out of bounds".to_string());
        }

        let raw = region.as_slice();
        Ok(raw[offset..offset + len].to_vec())
    }

    pub fn mapped_region_count(&self) -> usize {
        self.regions.read().len()
    }

    pub fn mapped_total_bytes(&self) -> usize {
        self.regions
            .read()
            .values()
            .map(|r| r.page.size)
            .sum()
    }

    pub fn mapped_bytes_by_container(&self) -> HashMap<u16, usize> {
        let regions = self.regions.read();
        self.container_pages
            .read()
            .iter()
            .filter_map(|(container_id, base)| {
                regions
                    .get(base)
                    .map(|region| (*container_id, region.page.size))
            })
            .collect()
    }

    pub fn mapped_unowned_bytes(&self) -> usize {
        let container_pages = self.container_pages.read();
        let owned_bases: HashSet<u64> = container_pages.values().copied().collect();
        self.regions
            .read()
            .iter()
            .filter(|(base, _)| !owned_bases.contains(base))
            .map(|(_, region)| region.page.size)
            .sum()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum KernelObject {
    Scalar(ApScalar),
    Vector(Vec<ApScalar>),
    Matrix {
        rows: usize,
        cols: usize,
        values: Vec<ApScalar>,
    },
    Tensor {
        shape: Vec<usize>,
        values: Vec<ApScalar>,
    },
    Text(String),
    Binary(Vec<u8>),
    Assoc(HashMap<String, String>),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ObjectRecord {
    pub object_id: u64,
    pub owner_pid: u64,
    pub class_name: String,
    pub object: KernelObject,
}

#[derive(Clone)]
pub struct ObjectModel {
    next_id: Arc<Mutex<u64>>,
    objects: Arc<RwLock<HashMap<u64, ObjectRecord>>>,
}

impl ObjectModel {
    pub fn new() -> Self {
        Self {
            next_id: Arc::new(Mutex::new(1)),
            objects: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub fn create(&self, owner_pid: u64, class_name: impl Into<String>, object: KernelObject) -> u64 {
        let mut lock = self.next_id.lock();
        let object_id = *lock;
        *lock += 1;

        self.objects.write().insert(
            object_id,
            ObjectRecord {
                object_id,
                owner_pid,
                class_name: class_name.into(),
                object,
            },
        );
        object_id
    }

    pub fn get(&self, object_id: u64) -> Option<ObjectRecord> {
        self.objects.read().get(&object_id).cloned()
    }

    pub fn update(&self, object_id: u64, object: KernelObject) -> Result<(), String> {
        let mut lock = self.objects.write();
        let rec = lock
            .get_mut(&object_id)
            .ok_or_else(|| format!("object {object_id} not found"))?;
        rec.object = object;
        Ok(())
    }
}

#[derive(Debug, Error)]
pub enum MemoryError {
    #[error("storage error: {0}")]
    Storage(String),
    #[error("io error: {0}")]
    Io(String),
}

#[derive(Clone)]
pub struct WarmMmapStore {
    path: Arc<PathBuf>,
    map: Arc<RwLock<Option<Mmap>>>,
    lock: Arc<Mutex<()>>,
}

const WARM_RECORD_SIZE: usize = 32;

impl WarmMmapStore {
    pub fn new(path: impl Into<PathBuf>) -> Result<Self, MemoryError> {
        let path = path.into();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| MemoryError::Io(e.to_string()))?;
        }

        OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .map_err(|e| MemoryError::Io(e.to_string()))?;

        let store = Self {
            path: Arc::new(path),
            map: Arc::new(RwLock::new(None)),
            lock: Arc::new(Mutex::new(())),
        };
        store.refresh_map()?;
        Ok(store)
    }

    fn encode_record(event: &TemporalEvent) -> [u8; WARM_RECORD_SIZE] {
        let mut out = [0u8; WARM_RECORD_SIZE];
        out[0..8].copy_from_slice(&event.timestamp.to_le_bytes());
        out[8..16].copy_from_slice(&event.pid.to_le_bytes());
        out[16..18].copy_from_slice(&event.container_id.to_le_bytes());
        out[18..20].copy_from_slice(&event.op_code.to_le_bytes());
        out[20] = event.param;
        out[21] = event.shift_k;
        out[22] = event.old_state;
        out[23] = event.new_state;
        out[24..28].copy_from_slice(&event.view_id.to_le_bytes());
        out[28] = u8::from(event.lifted_numeric);
        out
    }

    fn decode_record(bytes: &[u8]) -> TemporalEvent {
        let timestamp = u64::from_le_bytes(bytes[0..8].try_into().expect("slice len"));
        let pid = u64::from_le_bytes(bytes[8..16].try_into().expect("slice len"));
        let container_id = u16::from_le_bytes(bytes[16..18].try_into().expect("slice len"));
        let op_code = u16::from_le_bytes(bytes[18..20].try_into().expect("slice len"));
        let param = bytes[20];
        let shift_k = bytes[21];
        let old_state = bytes[22];
        let new_state = bytes[23];
        let view_id = u32::from_le_bytes(bytes[24..28].try_into().expect("slice len"));
        let lifted_numeric = bytes[28] != 0;

        TemporalEvent {
            timestamp,
            pid,
            container_id,
            op_code,
            param,
            shift_k,
            old_state,
            new_state,
            view_id,
            lifted_numeric,
            metadata: HashMap::new(),
        }
    }

    pub fn append(&self, event: &TemporalEvent) -> Result<(), MemoryError> {
        let guard = self.lock.lock();
        let mut file = OpenOptions::new()
            .append(true)
            .open(&*self.path)
            .map_err(|e| MemoryError::Io(e.to_string()))?;
        let record = Self::encode_record(event);
        file.write_all(&record)
            .map_err(|e| MemoryError::Io(e.to_string()))?;
        file.flush().map_err(|e| MemoryError::Io(e.to_string()))?;
        drop(file);
        drop(guard);
        self.refresh_map()?;
        Ok(())
    }

    pub fn refresh_map(&self) -> Result<(), MemoryError> {
        let _guard = self.lock.lock();
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&*self.path)
            .map_err(|e| MemoryError::Io(e.to_string()))?;

        let len = file
            .metadata()
            .map_err(|e| MemoryError::Io(e.to_string()))?
            .len();

        let map = if len == 0 {
            None
        } else {
            let mmap = unsafe { MmapOptions::new().map(&file).map_err(|e| MemoryError::Io(e.to_string()))? };
            Some(mmap)
        };

        *self.map.write() = map;
        Ok(())
    }

    pub fn read_recent(&self, limit: usize) -> Vec<TemporalEvent> {
        let lock = self.map.read();
        let Some(map) = lock.as_ref() else {
            return Vec::new();
        };

        let count = map.len() / WARM_RECORD_SIZE;
        let start = count.saturating_sub(limit);
        let mut out = Vec::new();
        for i in start..count {
            let off = i * WARM_RECORD_SIZE;
            let slice = &map[off..off + WARM_RECORD_SIZE];
            out.push(Self::decode_record(slice));
        }
        out
    }
}

#[derive(Clone)]
pub struct TemporalMemorySpace {
    hot_capacity: usize,
    hot_cache: Arc<RwLock<VecDeque<TemporalEvent>>>,
    warm_store: WarmMmapStore,
    storage: StorageManager,
}

impl TemporalMemorySpace {
    pub fn new(base_dir: impl Into<PathBuf>, hot_capacity: usize) -> Result<Self, MemoryError> {
        let base_dir = base_dir.into();
        fs::create_dir_all(&base_dir).map_err(|e| MemoryError::Io(e.to_string()))?;
        let warm_store = WarmMmapStore::new(base_dir.join("warm_events.bin"))?;
        let storage = StorageManager::new(base_dir.join("cold"))
            .map_err(|e| MemoryError::Storage(e.to_string()))?;

        Ok(Self {
            hot_capacity,
            hot_cache: Arc::new(RwLock::new(VecDeque::with_capacity(hot_capacity))),
            warm_store,
            storage,
        })
    }

    pub fn record_event(&self, event: TemporalEvent) -> Result<(), MemoryError> {
        {
            let mut hot = self.hot_cache.write();
            if hot.len() >= self.hot_capacity {
                hot.pop_front();
            }
            hot.push_back(event.clone());
        }

        self.warm_store.append(&event)?;
        self.storage
            .append_event(&event)
            .map_err(|e| MemoryError::Storage(e.to_string()))?;
        Ok(())
    }

    pub fn hot_recent(&self, limit: usize) -> Vec<TemporalEvent> {
        self.hot_cache
            .read()
            .iter()
            .rev()
            .take(limit)
            .cloned()
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect()
    }

    pub fn warm_recent(&self, limit: usize) -> Vec<TemporalEvent> {
        self.warm_store.read_recent(limit)
    }

    pub fn cold_all(&self) -> Result<Vec<TemporalEvent>, MemoryError> {
        self.storage
            .events()
            .map_err(|e| MemoryError::Storage(e.to_string()))
    }

    pub fn cold_count(&self) -> Result<usize, MemoryError> {
        Ok(self.cold_all()?.len())
    }

    pub fn replay_window(&self, from_ts: u64, to_ts: u64) -> Result<Vec<TemporalEvent>, MemoryError> {
        let events = self
            .storage
            .events()
            .map_err(|e| MemoryError::Storage(e.to_string()))?;
        Ok(ReplayEngine::replay_window(&events, from_ts, to_ts))
    }

    pub fn checkpoint(&self, timestamp: u64) -> Result<(), MemoryError> {
        let state = self
            .storage
            .reconstruct_state()
            .map_err(|e| MemoryError::Storage(e.to_string()))?;
        let checkpoint = Checkpoint {
            timestamp,
            states: state,
        };
        self.storage
            .save_checkpoint(&checkpoint)
            .map_err(|e| MemoryError::Storage(e.to_string()))?;
        Ok(())
    }

    pub fn replay_reconstruct(&self) -> Result<HashMap<u16, u8>, MemoryError> {
        self.storage
            .reconstruct_state()
            .map_err(|e| MemoryError::Storage(e.to_string()))
    }

    pub fn compact(&self) -> Result<(), MemoryError> {
        self.compact_v2(10_000, 3, true)?;

        Ok(())
    }

    pub fn compact_v2(
        &self,
        window_size: u64,
        keep_recent_windows: u64,
        view_aware: bool,
    ) -> Result<CompactionMetadata, MemoryError> {
        let metadata = self
            .storage
            .compact_v2(window_size, keep_recent_windows, view_aware)
            .map_err(|e| MemoryError::Storage(e.to_string()))?;

        let latest = self
            .storage
            .events()
            .map_err(|e| MemoryError::Storage(e.to_string()))?;
        {
            let mut hot = self.hot_cache.write();
            hot.clear();
            for event in latest.iter().rev().take(self.hot_capacity).rev() {
                hot.push_back(event.clone());
            }
        }
        self.warm_store.refresh_map()?;
        Ok(metadata)
    }

    pub fn latest_compaction_metadata(&self) -> Result<Option<CompactionMetadata>, MemoryError> {
        self.storage
            .latest_compaction_metadata()
            .map_err(|e| MemoryError::Storage(e.to_string()))
    }

    pub fn storage_manager(&self) -> &StorageManager {
        &self.storage
    }
}

impl From<StorageError> for MemoryError {
    fn from(value: StorageError) -> Self {
        MemoryError::Storage(value.to_string())
    }
}
