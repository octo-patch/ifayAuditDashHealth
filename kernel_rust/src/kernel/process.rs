use crate::kernel::security::{Capability, ProcessSecurityContext, SecurityManager};
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum ProcessState {
    Ready,
    Running,
    Blocked,
    Exited,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThreadInfo {
    pub tid: u64,
    pub state: ProcessState,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Process {
    pub pid: u64,
    pub name: String,
    pub created_at_ms: u128,
    pub state: ProcessState,
    pub threads: Vec<ThreadInfo>,
    pub namespace: String,
}

#[derive(Clone)]
pub struct ProcessManager {
    next_pid: Arc<RwLock<u64>>,
    next_tid: Arc<RwLock<u64>>,
    processes: Arc<RwLock<HashMap<u64, Process>>>,
    security: SecurityManager,
}

impl ProcessManager {
    pub fn new(security: SecurityManager) -> Self {
        Self {
            next_pid: Arc::new(RwLock::new(1000)),
            next_tid: Arc::new(RwLock::new(1)),
            processes: Arc::new(RwLock::new(HashMap::new())),
            security,
        }
    }

    pub fn spawn_process(
        &self,
        name: impl Into<String>,
        namespace: impl Into<String>,
        capabilities: HashSet<Capability>,
    ) -> Process {
        let pid = {
            let mut lock = self.next_pid.write();
            let pid = *lock;
            *lock += 1;
            pid
        };

        let tid = {
            let mut lock = self.next_tid.write();
            let tid = *lock;
            *lock += 1;
            tid
        };

        let process = Process {
            pid,
            name: name.into(),
            created_at_ms: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis(),
            state: ProcessState::Ready,
            threads: vec![ThreadInfo {
                tid,
                state: ProcessState::Ready,
            }],
            namespace: namespace.into(),
        };

        self.security.register_process(ProcessSecurityContext {
            pid,
            capabilities,
            namespace: process.namespace.clone(),
        });

        self.processes.write().insert(pid, process.clone());
        process
    }

    pub fn set_state(&self, pid: u64, state: ProcessState) -> Result<(), String> {
        let mut lock = self.processes.write();
        let process = lock.get_mut(&pid).ok_or_else(|| format!("pid {pid} not found"))?;
        process.state = state;
        for thread in &mut process.threads {
            thread.state = state;
        }
        Ok(())
    }

    pub fn terminate(&self, pid: u64) -> Result<(), String> {
        self.set_state(pid, ProcessState::Exited)?;
        self.security.remove_process(pid);
        Ok(())
    }

    pub fn get(&self, pid: u64) -> Option<Process> {
        self.processes.read().get(&pid).cloned()
    }

    pub fn list(&self) -> Vec<Process> {
        self.processes.read().values().cloned().collect()
    }
}
