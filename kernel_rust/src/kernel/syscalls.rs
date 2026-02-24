use crate::kernel::observability::Observability;
use crate::kernel::security::SecurityManager;
use crate::kernel::host::{HostManager, HostSpawnMode, HostSpawnRequest};
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;
use thiserror::Error;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyscallRequest {
    pub pid: u64,
    pub name: String,
    pub args: Vec<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyscallResponse {
    pub ok: bool,
    pub value: Value,
    pub audit_required: bool,
}

#[derive(Debug, Error)]
pub enum SyscallError {
    #[error("permission denied: {0}")]
    PermissionDenied(String),
    #[error("unhandled syscall: {0}")]
    Unhandled(String),
    #[error("backend error: {0}")]
    Backend(String),
}

pub trait SyscallBackend: Send + Sync {
    fn execute(&self, request: &SyscallRequest) -> Result<Value, String>;
}

type Handler = Arc<dyn Fn(&SyscallRequest) -> Result<Value, String> + Send + Sync>;

#[derive(Clone)]
pub struct SyscallMediator {
    security: SecurityManager,
    backend: Arc<dyn SyscallBackend>,
    handlers: Arc<RwLock<HashMap<String, Handler>>>,
    observability: Observability,
}

impl SyscallMediator {
    pub fn new(
        security: SecurityManager,
        backend: Arc<dyn SyscallBackend>,
        observability: Observability,
    ) -> Self {
        Self {
            security,
            backend,
            handlers: Arc::new(RwLock::new(HashMap::new())),
            observability,
        }
    }

    pub fn register_handler(
        &self,
        name: impl Into<String>,
        handler: impl Fn(&SyscallRequest) -> Result<Value, String> + Send + Sync + 'static,
    ) {
        self.handlers.write().insert(name.into(), Arc::new(handler));
    }

    pub fn mediate(&self, request: SyscallRequest) -> Result<SyscallResponse, SyscallError> {
        let policy = self
            .security
            .check_syscall(request.pid, &request.name)
            .map_err(|e| {
                self.observability.increment("syscalls.denied", 1);
                self.observability
                    .event("syscall.denied", format!("pid={} name={} decision=deny args={} reason={}", request.pid, request.name, request.args.len(), e));
                SyscallError::PermissionDenied(e)
            })?;

        self.observability.increment("syscalls.total", 1);
        self.observability
            .event("syscall.request", format!("pid={} name={} args={}", request.pid, request.name, request.args.len()));

        let value = if let Some(handler) = self.handlers.read().get(&request.name) {
            handler(&request).map_err(|e| {
                self.observability.increment("syscalls.backend_error", 1);
                SyscallError::Backend(e)
            })?
        } else {
            self.backend
                .execute(&request)
                .map_err(|e| {
                    if e == "no backend handler" {
                        self.observability.increment("syscalls.unhandled", 1);
                        SyscallError::Unhandled(format!("{} ({e})", request.name))
                    } else {
                        self.observability.increment("syscalls.backend_error", 1);
                        SyscallError::Backend(format!("{} ({e})", request.name))
                    }
                })?
        };

        self.observability.increment("syscalls.success", 1);
        self.observability
            .event("syscall.result", format!("pid={} name={} decision=allow audit={}", request.pid, request.name, policy.audit));

        Ok(SyscallResponse {
            ok: true,
            value,
            audit_required: policy.audit,
        })
    }
}

pub struct DefaultSyscallBackend;

impl SyscallBackend for DefaultSyscallBackend {
    fn execute(&self, request: &SyscallRequest) -> Result<Value, String> {
        match request.name.as_str() {
            "kernel.ping" => Ok(Value::String("pong".to_string())),
            "time.now_ms" => Ok(Value::Number(
                serde_json::Number::from(
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map_err(|e| e.to_string())?
                        .as_millis() as u64,
                ),
            )),
            _ => Err("no backend handler".to_string()),
        }
    }
}

#[derive(Clone)]
pub struct HostSyscallBackend {
    host: HostManager,
}

impl HostSyscallBackend {
    pub fn new(host: HostManager) -> Self {
        Self { host }
    }
}

impl SyscallBackend for HostSyscallBackend {
    fn execute(&self, request: &SyscallRequest) -> Result<Value, String> {
        match request.name.as_str() {
            "kernel.ping" => Ok(Value::String("pong".to_string())),
            "time.now_ms" => Ok(Value::Number(
                serde_json::Number::from(
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map_err(|e| e.to_string())?
                        .as_millis() as u64,
                ),
            )),
            "host.proc.list" => {
                let limit = request
                    .args
                    .first()
                    .and_then(|v| v.as_u64())
                    .unwrap_or(128) as usize;
                let rows = self.host.list_processes(request.pid, limit)?;
                serde_json::to_value(rows).map_err(|e| e.to_string())
            }
            "host.proc.inspect" => {
                let pid = request
                    .args
                    .first()
                    .and_then(|v| v.as_u64())
                    .ok_or_else(|| "host.proc.inspect requires pid arg".to_string())? as u32;
                let row = self.host.inspect_process(request.pid, pid)?;
                serde_json::to_value(row).map_err(|e| e.to_string())
            }
            "host.proc.spawn" => {
                let payload = request
                    .args
                    .first()
                    .ok_or_else(|| "host.proc.spawn requires request payload arg".to_string())?;
                let req: HostSpawnRequest = serde_json::from_value(payload.clone())
                    .map_err(|e| format!("invalid spawn payload: {e}"))?;
                let result = self.host.spawn_process(request.pid, req)?;
                serde_json::to_value(result).map_err(|e| e.to_string())
            }
            "host.proc.spawn_async" => {
                let payload = request
                    .args
                    .first()
                    .ok_or_else(|| "host.proc.spawn_async requires request payload arg".to_string())?;
                let mut req: HostSpawnRequest = serde_json::from_value(payload.clone())
                    .map_err(|e| format!("invalid async spawn payload: {e}"))?;
                req.mode = HostSpawnMode::AsyncDetached;
                let result = self.host.spawn_process(request.pid, req)?;
                serde_json::to_value(result).map_err(|e| e.to_string())
            }
            "host.proc.terminate" => {
                let pid = request
                    .args
                    .first()
                    .and_then(|v| v.as_u64())
                    .ok_or_else(|| "host.proc.terminate requires pid arg".to_string())? as u32;
                self.host.terminate_process(request.pid, pid)?;
                Ok(serde_json::json!({"terminated": true, "pid": pid}))
            }
            _ => Err("no backend handler".to_string()),
        }
    }
}

#[cfg(all(test, target_os = "windows"))]
mod tests {
    use super::*;
    use crate::kernel::host::HostManager;
    use crate::kernel::observability::Observability;
    use crate::kernel::security::{Capability, ProcessSecurityContext};
    use serde_json::json;
    use std::collections::HashSet;
    use std::path::Path;

    fn mediator_with_actor(
        capabilities: HashSet<Capability>,
        readonly_enabled: bool,
        control_enabled: bool,
    ) -> (SyscallMediator, HostManager, SecurityManager, u64) {
        let security = SecurityManager::new();
        security.load_default_policy();
        security.set_host_readonly_enabled(readonly_enabled);
        security.set_host_control_enabled(control_enabled);

        let actor_pid = 4242_u64;
        security.register_process(ProcessSecurityContext {
            pid: actor_pid,
            capabilities,
            namespace: "tests".to_string(),
        });

        let host = HostManager::new();
        host.set_readonly_enabled(readonly_enabled);
        host.set_control_enabled(control_enabled);

        let mediator = SyscallMediator::new(
            security.clone(),
            Arc::new(HostSyscallBackend::new(host.clone())),
            Observability::new(),
        );

        (mediator, host, security, actor_pid)
    }

    fn actor_caps_process() -> HashSet<Capability> {
        let mut caps = HashSet::new();
        caps.insert(Capability::Process);
        caps
    }

    fn actor_caps_admin() -> HashSet<Capability> {
        let mut caps = HashSet::new();
        caps.insert(Capability::Process);
        caps.insert(Capability::KernelAdmin);
        caps
    }

    #[test]
    fn host_list_denied_when_readonly_disabled() {
        let (mediator, _host, _security, actor_pid) =
            mediator_with_actor(actor_caps_process(), false, false);
        let err = mediator
            .mediate(SyscallRequest {
                pid: actor_pid,
                name: "host.proc.list".to_string(),
                args: vec![json!(16)],
            })
            .expect_err("list should be denied");
        assert!(matches!(err, SyscallError::PermissionDenied(_)));
    }

    #[test]
    fn host_list_allowed_when_readonly_enabled() {
        let (mediator, _host, security, actor_pid) =
            mediator_with_actor(actor_caps_process(), true, false);
        assert!(security.check_syscall(actor_pid, "host.proc.list").is_ok());
        let result = mediator
            .mediate(SyscallRequest {
                pid: actor_pid,
                name: "host.proc.list".to_string(),
                args: vec![json!(8)],
            })
            .expect("list should be allowed");

        assert!(result.ok);
        assert!(result.value.is_array());
    }

    #[test]
    fn host_inspect_denied_when_readonly_disabled() {
        let (mediator, _host, _security, actor_pid) =
            mediator_with_actor(actor_caps_process(), false, false);
        let err = mediator
            .mediate(SyscallRequest {
                pid: actor_pid,
                name: "host.proc.inspect".to_string(),
                args: vec![json!(std::process::id())],
            })
            .expect_err("inspect should be denied");
        assert!(matches!(err, SyscallError::PermissionDenied(_)));
    }

    #[test]
    fn host_inspect_allowed_when_readonly_enabled() {
        let (mediator, _host, security, actor_pid) =
            mediator_with_actor(actor_caps_process(), true, false);
        assert!(security.check_syscall(actor_pid, "host.proc.inspect").is_ok());
        let result = mediator
            .mediate(SyscallRequest {
                pid: actor_pid,
                name: "host.proc.inspect".to_string(),
                args: vec![json!(std::process::id())],
            })
            .expect("inspect should be allowed");

        assert!(result.ok);
        assert!(result.value.get("pid").is_some());
    }

    #[test]
    fn host_spawn_denied_when_control_disabled() {
        let (mediator, _host, _security, actor_pid) =
            mediator_with_actor(actor_caps_admin(), true, false);

        let request = json!({
            "executable": "C:/Windows/System32/cmd.exe",
            "args": ["/C", "echo", "ifay"],
            "working_dir": serde_json::Value::Null,
            "env": {}
        });

        let err = mediator
            .mediate(SyscallRequest {
                pid: actor_pid,
                name: "host.proc.spawn".to_string(),
                args: vec![request],
            })
            .expect_err("spawn should be denied");

        assert!(matches!(err, SyscallError::PermissionDenied(_)));
    }

    #[test]
    fn host_spawn_allowed_with_control_and_allowlist() {
        let (mediator, host, security, actor_pid) =
            mediator_with_actor(actor_caps_admin(), true, true);
        assert!(security.check_syscall(actor_pid, "host.proc.spawn").is_ok());
        host.allow_spawn_binary("C:/Windows/System32/cmd.exe");

        let request = json!({
            "executable": "C:/Windows/System32/cmd.exe",
            "args": ["/C", "echo", "ifay"],
            "working_dir": serde_json::Value::Null,
            "env": {}
        });

        let result = mediator
            .mediate(SyscallRequest {
                pid: actor_pid,
                name: "host.proc.spawn".to_string(),
                args: vec![request],
            })
            .expect("spawn should be allowed");

        assert!(result.ok);
        assert!(result.value.get("status").is_some());
        assert!(result.value.get("exit_code").is_some());
    }

    #[test]
    fn host_spawn_backend_denied_when_not_allowlisted() {
        let (mediator, _host, security, actor_pid) =
            mediator_with_actor(actor_caps_admin(), true, true);
        assert!(security.check_syscall(actor_pid, "host.proc.spawn").is_ok());

        let request = json!({
            "executable": "C:/Windows/System32/cmd.exe",
            "args": ["/C", "echo", "ifay"],
            "working_dir": serde_json::Value::Null,
            "env": {}
        });

        let err = mediator
            .mediate(SyscallRequest {
                pid: actor_pid,
                name: "host.proc.spawn".to_string(),
                args: vec![request],
            })
            .expect_err("spawn should fail backend allowlist check");

        assert!(matches!(err, SyscallError::Backend(_)), "unexpected error: {err:?}");
    }

    #[test]
    fn host_terminate_denied_when_control_disabled() {
        let (mediator, _host, _security, actor_pid) =
            mediator_with_actor(actor_caps_admin(), true, false);

        let err = mediator
            .mediate(SyscallRequest {
                pid: actor_pid,
                name: "host.proc.terminate".to_string(),
                args: vec![json!(999_999_u64)],
            })
            .expect_err("terminate should be denied");

        assert!(matches!(err, SyscallError::PermissionDenied(_)));
    }

    #[test]
    fn host_terminate_reaches_backend_when_control_enabled() {
        let (mediator, _host, security, actor_pid) =
            mediator_with_actor(actor_caps_admin(), true, true);
        assert!(security.check_syscall(actor_pid, "host.proc.terminate").is_ok());

        let result = mediator
            .mediate(SyscallRequest {
                pid: actor_pid,
                name: "host.proc.terminate".to_string(),
                args: vec![json!(999_999_u64)],
            });

        match result {
            Ok(resp) => assert!(resp.ok),
            Err(err) => assert!(matches!(err, SyscallError::Backend(_)), "unexpected error: {err:?}"),
        }
    }

    #[test]
    fn host_spawn_denied_by_workdir_allowlist() {
        let (mediator, host, security, actor_pid) =
            mediator_with_actor(actor_caps_admin(), true, true);
        assert!(security.check_syscall(actor_pid, "host.proc.spawn").is_ok());
        host.allow_spawn_binary("C:/Windows/System32/cmd.exe");
        host.allow_working_dir_prefix("C:/SafeRoot");

        let request = json!({
            "executable": "C:/Windows/System32/cmd.exe",
            "args": ["/C", "echo", "ifay"],
            "working_dir": "C:/NotAllowed",
            "env": {}
        });

        let err = mediator
            .mediate(SyscallRequest {
                pid: actor_pid,
                name: "host.proc.spawn".to_string(),
                args: vec![request],
            })
            .expect_err("spawn should be denied by workdir allowlist");

        assert!(matches!(err, SyscallError::Backend(_)), "unexpected error: {err:?}");
    }

    #[test]
    fn host_spawn_denied_by_env_allowlist() {
        let (mediator, host, security, actor_pid) =
            mediator_with_actor(actor_caps_admin(), true, true);
        assert!(security.check_syscall(actor_pid, "host.proc.spawn").is_ok());
        host.allow_spawn_binary("C:/Windows/System32/cmd.exe");
        host.allow_env_key("SAFE_KEY");

        let request = json!({
            "executable": "C:/Windows/System32/cmd.exe",
            "args": ["/C", "echo", "ifay"],
            "working_dir": serde_json::Value::Null,
            "env": {"BAD_KEY": "1"}
        });

        let err = mediator
            .mediate(SyscallRequest {
                pid: actor_pid,
                name: "host.proc.spawn".to_string(),
                args: vec![request],
            })
            .expect_err("spawn should be denied by env key allowlist");

        assert!(matches!(err, SyscallError::Backend(_)), "unexpected error: {err:?}");

    }

    #[test]
    fn unknown_syscall_is_unhandled() {
        let (mediator, _host, security, actor_pid) =
            mediator_with_actor(actor_caps_process(), true, true);

        security.set_syscall_policy(
            "host.proc.unknown",
            crate::kernel::security::SyscallPolicy {
                required_capability: Some(Capability::Process),
                allow: true,
                audit: true,
            },
        );

        let err = mediator
            .mediate(SyscallRequest {
                pid: actor_pid,
                name: "host.proc.unknown".to_string(),
                args: vec![],
            })
            .expect_err("unknown syscall should be unhandled");

        assert!(matches!(err, SyscallError::Unhandled(_)));
    }

    #[test]
    fn cmd_exists_for_spawn_test() {
        assert!(Path::new("C:/Windows/System32/cmd.exe").exists());
    }
}
