use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Capability {
    Filesystem,
    Network,
    Process,
    Device,
    HighPrecisionNumeric,
    KernelAdmin,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcessSecurityContext {
    pub pid: u64,
    pub capabilities: HashSet<Capability>,
    pub namespace: String,
}

impl ProcessSecurityContext {
    pub fn has(&self, capability: Capability) -> bool {
        self.capabilities.contains(&capability)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyscallPolicy {
    pub required_capability: Option<Capability>,
    pub allow: bool,
    pub audit: bool,
}

#[derive(Clone)]
pub struct SecurityManager {
    process_ctx: Arc<RwLock<HashMap<u64, ProcessSecurityContext>>>,
    syscall_policy: Arc<RwLock<HashMap<String, SyscallPolicy>>>,
}

impl Default for SecurityManager {
    fn default() -> Self {
        Self::new()
    }
}

impl SecurityManager {
    pub fn new() -> Self {
        Self {
            process_ctx: Arc::new(RwLock::new(HashMap::new())),
            syscall_policy: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub fn register_process(&self, context: ProcessSecurityContext) {
        self.process_ctx.write().insert(context.pid, context);
    }

    pub fn remove_process(&self, pid: u64) {
        self.process_ctx.write().remove(&pid);
    }

    pub fn set_syscall_policy(&self, name: impl Into<String>, policy: SyscallPolicy) {
        self.syscall_policy.write().insert(name.into(), policy);
    }

    pub fn load_default_policy(&self) {
        let mut lock = self.syscall_policy.write();
        lock.clear();

        lock.insert(
            "fs.read".to_string(),
            SyscallPolicy {
                required_capability: Some(Capability::Filesystem),
                allow: true,
                audit: true,
            },
        );
        lock.insert(
            "fs.write".to_string(),
            SyscallPolicy {
                required_capability: Some(Capability::Filesystem),
                allow: true,
                audit: true,
            },
        );
        lock.insert(
            "net.send".to_string(),
            SyscallPolicy {
                required_capability: Some(Capability::Network),
                allow: true,
                audit: true,
            },
        );
        lock.insert(
            "proc.spawn".to_string(),
            SyscallPolicy {
                required_capability: Some(Capability::Process),
                allow: true,
                audit: true,
            },
        );
        lock.insert(
            "kernel.global.panel".to_string(),
            SyscallPolicy {
                required_capability: Some(Capability::KernelAdmin),
                allow: true,
                audit: true,
            },
        );
        lock.insert(
            "kernel.global.apply_once".to_string(),
            SyscallPolicy {
                required_capability: Some(Capability::KernelAdmin),
                allow: true,
                audit: true,
            },
        );
        lock.insert(
            "kernel.global.set_default".to_string(),
            SyscallPolicy {
                required_capability: Some(Capability::KernelAdmin),
                allow: true,
                audit: true,
            },
        );
        lock.insert(
            "kernel.global.reset".to_string(),
            SyscallPolicy {
                required_capability: Some(Capability::KernelAdmin),
                allow: true,
                audit: true,
            },
        );
        lock.insert(
            "kernel.profile.plan".to_string(),
            SyscallPolicy {
                required_capability: Some(Capability::KernelAdmin),
                allow: true,
                audit: true,
            },
        );
        lock.insert(
            "kernel.container.init_extended".to_string(),
            SyscallPolicy {
                required_capability: Some(Capability::KernelAdmin),
                allow: true,
                audit: true,
            },
        );
        lock.insert(
            "kernel.temporal.query".to_string(),
            SyscallPolicy {
                required_capability: Some(Capability::Process),
                allow: true,
                audit: true,
            },
        );
        lock.insert(
            "kernel.cayley.generate".to_string(),
            SyscallPolicy {
                required_capability: Some(Capability::KernelAdmin),
                allow: true,
                audit: true,
            },
        );
        lock.insert(
            "kernel.tensor.pack_unpack".to_string(),
            SyscallPolicy {
                required_capability: Some(Capability::Process),
                allow: true,
                audit: true,
            },
        );

        lock.insert(
            "host.proc.list".to_string(),
            SyscallPolicy {
                required_capability: Some(Capability::Process),
                allow: false,
                audit: true,
            },
        );
        lock.insert(
            "host.proc.inspect".to_string(),
            SyscallPolicy {
                required_capability: Some(Capability::Process),
                allow: false,
                audit: true,
            },
        );
        lock.insert(
            "host.proc.spawn".to_string(),
            SyscallPolicy {
                required_capability: Some(Capability::KernelAdmin),
                allow: false,
                audit: true,
            },
        );
        lock.insert(
            "host.proc.spawn_async".to_string(),
            SyscallPolicy {
                required_capability: Some(Capability::KernelAdmin),
                allow: false,
                audit: true,
            },
        );
        lock.insert(
            "host.proc.terminate".to_string(),
            SyscallPolicy {
                required_capability: Some(Capability::KernelAdmin),
                allow: false,
                audit: true,
            },
        );
    }

    pub fn set_host_readonly_enabled(&self, enabled: bool) {
        let mut lock = self.syscall_policy.write();
        for syscall in ["host.proc.list", "host.proc.inspect"] {
            if let Some(policy) = lock.get_mut(syscall) {
                policy.allow = enabled;
            }
        }
    }

    pub fn set_host_control_enabled(&self, enabled: bool) {
        let mut lock = self.syscall_policy.write();
        for syscall in ["host.proc.spawn", "host.proc.spawn_async", "host.proc.terminate"] {
            if let Some(policy) = lock.get_mut(syscall) {
                policy.allow = enabled;
            }
        }
    }

    pub fn check_syscall(&self, pid: u64, syscall: &str) -> Result<SyscallPolicy, String> {
        let process_lock = self.process_ctx.read();
        let context = process_lock
            .get(&pid)
            .ok_or_else(|| format!("unknown pid {pid}"))?;

        let policy_lock = self.syscall_policy.read();
        let policy = policy_lock
            .get(syscall)
            .cloned()
            .unwrap_or(SyscallPolicy {
                required_capability: None,
                allow: false,
                audit: true,
            });

        if !policy.allow {
            return Err(format!("syscall {syscall} denied by policy"));
        }

        if let Some(capability) = policy.required_capability {
            if !context.has(capability) {
                return Err(format!("syscall {syscall} requires capability {capability:?}"));
            }
        }

        Ok(policy)
    }

    pub fn list_process_contexts(&self) -> Vec<ProcessSecurityContext> {
        self.process_ctx.read().values().cloned().collect()
    }

    pub fn list_syscall_policies(&self) -> HashMap<String, SyscallPolicy> {
        self.syscall_policy.read().clone()
    }
}
