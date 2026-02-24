use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HostProcessInfo {
    pub pid: u32,
    pub name: String,
    pub image_name: Option<String>,
    pub command_line: Option<String>,
    pub memory_kb: Option<u64>,
    pub session_name: Option<String>,
    pub session_num: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HostSpawnRequest {
    pub executable: String,
    pub args: Vec<String>,
    pub working_dir: Option<String>,
    pub env: HashMap<String, String>,
    #[serde(default)]
    pub mode: HostSpawnMode,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum HostSpawnMode {
    #[default]
    SyncWait,
    AsyncDetached,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HostSpawnResult {
    pub pid: Option<u32>,
    pub status: String,
    pub stdout: String,
    pub stderr: String,
    pub exit_code: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrackedHostProcess {
    pub pid: u32,
    pub executable: String,
    pub started_ms: u128,
    pub running: bool,
    pub terminated_by_kernel: bool,
    pub last_exit_code: Option<i32>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum HostPolicyProfile {
    Dev,
    Ci,
    Prod,
}

impl HostPolicyProfile {
    pub fn parse(input: &str) -> Option<Self> {
        match input.to_ascii_lowercase().as_str() {
            "dev" => Some(Self::Dev),
            "ci" => Some(Self::Ci),
            "prod" => Some(Self::Prod),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HostActionRecord {
    pub timestamp_ms: u128,
    pub actor_pid: u64,
    pub action: String,
    pub target: String,
    pub allowed: bool,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HostPolicy {
    pub enable_readonly: bool,
    pub enable_control: bool,
    pub allowed_spawn_binaries: Vec<String>,
    pub allowed_spawn_prefixes: Vec<String>,
    pub allowed_working_dir_prefixes: Vec<String>,
    pub allowed_env_keys: Vec<String>,
    pub max_args: usize,
    pub max_arg_len: usize,
    pub max_env_entries: usize,
    pub max_env_key_len: usize,
    pub max_env_value_len: usize,
}

impl Default for HostPolicy {
    fn default() -> Self {
        Self {
            enable_readonly: true,
            enable_control: false,
            allowed_spawn_binaries: Vec::new(),
            allowed_spawn_prefixes: Vec::new(),
            allowed_working_dir_prefixes: Vec::new(),
            allowed_env_keys: Vec::new(),
            max_args: 16,
            max_arg_len: 256,
            max_env_entries: 16,
            max_env_key_len: 64,
            max_env_value_len: 512,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct HostStats {
    pub list_calls: u64,
    pub inspect_calls: u64,
    pub spawn_calls: u64,
    pub terminate_calls: u64,
    pub denied_calls: u64,
    pub failed_calls: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HostSnapshot {
    pub policy: HostPolicy,
    pub stats: HostStats,
    pub recent_actions: Vec<HostActionRecord>,
    pub tracked_processes: Vec<TrackedHostProcess>,
}

#[derive(Clone)]
pub struct HostManager {
    policy: Arc<RwLock<HostPolicy>>,
    stats: Arc<RwLock<HostStats>>,
    recent_actions: Arc<RwLock<Vec<HostActionRecord>>>,
    tracked: Arc<RwLock<HashMap<u32, TrackedHostProcess>>>,
}

impl HostManager {
    pub fn new() -> Self {
        Self {
            policy: Arc::new(RwLock::new(HostPolicy::default())),
            stats: Arc::new(RwLock::new(HostStats::default())),
            recent_actions: Arc::new(RwLock::new(Vec::new())),
            tracked: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub fn snapshot(&self, action_limit: usize) -> HostSnapshot {
        let policy = self.policy.read().clone();
        let stats = self.stats.read().clone();
        let actions = self.recent_actions.read();
        let recent_actions = actions
            .iter()
            .rev()
            .take(action_limit)
            .cloned()
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        let tracked_processes = self.list_tracked_processes();
        HostSnapshot {
            policy,
            stats,
            recent_actions,
            tracked_processes,
        }
    }

    pub fn apply_profile(&self, profile: HostPolicyProfile) {
        let mut policy = self.policy.write();
        match profile {
            HostPolicyProfile::Dev => {
                policy.enable_readonly = true;
                policy.enable_control = true;
                policy.allowed_spawn_prefixes = vec!["C:/Windows/System32".to_string()];
                policy.allowed_spawn_binaries.clear();
                policy.allowed_working_dir_prefixes.clear();
                policy.allowed_env_keys.clear();
            }
            HostPolicyProfile::Ci => {
                policy.enable_readonly = true;
                policy.enable_control = false;
                policy.allowed_spawn_prefixes.clear();
                policy.allowed_spawn_binaries.clear();
                policy.allowed_working_dir_prefixes.clear();
                policy.allowed_env_keys.clear();
                policy.max_args = 8;
                policy.max_env_entries = 8;
            }
            HostPolicyProfile::Prod => {
                policy.enable_readonly = true;
                policy.enable_control = false;
                policy.allowed_spawn_prefixes.clear();
                policy.allowed_spawn_binaries.clear();
                policy.allowed_working_dir_prefixes.clear();
                policy.allowed_env_keys.clear();
                policy.max_args = 4;
                policy.max_env_entries = 4;
            }
        }
    }

    pub fn set_readonly_enabled(&self, enabled: bool) {
        self.policy.write().enable_readonly = enabled;
    }

    pub fn set_control_enabled(&self, enabled: bool) {
        self.policy.write().enable_control = enabled;
    }

    pub fn backend_available(&self) -> bool {
        #[cfg(target_os = "windows")]
        {
            return Command::new("tasklist")
                .args(["/?"])
                .output()
                .map(|out| out.status.success())
                .unwrap_or(false);
        }

        #[cfg(not(target_os = "windows"))]
        {
            false
        }
    }

    pub fn allow_spawn_binary(&self, executable: impl Into<String>) {
        let executable = normalize_path(&executable.into());
        let mut lock = self.policy.write();
        if !lock.allowed_spawn_binaries.iter().any(|b| b.eq_ignore_ascii_case(&executable)) {
            lock.allowed_spawn_binaries.push(executable);
        }
    }

    pub fn allow_spawn_prefix(&self, prefix: impl Into<String>) {
        let prefix = normalize_path(&prefix.into());
        let mut lock = self.policy.write();
        if !lock.allowed_spawn_prefixes.iter().any(|p| p.eq_ignore_ascii_case(&prefix)) {
            lock.allowed_spawn_prefixes.push(prefix);
        }
    }

    pub fn allow_working_dir_prefix(&self, prefix: impl Into<String>) {
        let prefix = normalize_path(&prefix.into());
        let mut lock = self.policy.write();
        if !lock
            .allowed_working_dir_prefixes
            .iter()
            .any(|p| p.eq_ignore_ascii_case(&prefix))
        {
            lock.allowed_working_dir_prefixes.push(prefix);
        }
    }

    pub fn allow_env_key(&self, key: impl Into<String>) {
        let key = key.into().to_ascii_uppercase();
        let mut lock = self.policy.write();
        if !lock.allowed_env_keys.iter().any(|k| k.eq_ignore_ascii_case(&key)) {
            lock.allowed_env_keys.push(key);
        }
    }

    pub fn list_processes(&self, actor_pid: u64, limit: usize) -> Result<Vec<HostProcessInfo>, String> {
        if !self.policy.read().enable_readonly {
            self.record_action(actor_pid, "host.proc.list", "*", false, "readonly mode disabled");
            self.stats.write().denied_calls += 1;
            return Err("host read-only operations are disabled".to_string());
        }

        self.stats.write().list_calls += 1;

        #[cfg(target_os = "windows")]
        {
            let output = Command::new("tasklist")
                .args(["/FO", "CSV", "/NH"])
                .output()
                .map_err(|e| format!("failed to run tasklist: {e}"))?;

            if !output.status.success() {
                self.stats.write().failed_calls += 1;
                let stderr = String::from_utf8_lossy(&output.stderr).to_string();
                return Err(format!("tasklist failed: {stderr}"));
            }

            let text = String::from_utf8_lossy(&output.stdout);
            let mut rows = Vec::new();
            for line in text.lines() {
                if line.trim().is_empty() {
                    continue;
                }
                let cols = parse_csv_line(line);
                if cols.len() < 5 {
                    continue;
                }

                let pid = cols[1].replace(',', "").parse::<u32>().ok();
                let mem_kb = cols[4]
                    .replace([',', 'K', ' '], "")
                    .parse::<u64>()
                    .ok();
                if let Some(pid) = pid {
                    rows.push(HostProcessInfo {
                        pid,
                        name: cols[0].clone(),
                        image_name: Some(cols[0].clone()),
                        command_line: None,
                        memory_kb: mem_kb,
                        session_name: Some(cols[2].clone()),
                        session_num: cols[3].parse::<u32>().ok(),
                    });
                }
            }

            rows.sort_by_key(|p| p.pid);
            let limited = rows.into_iter().take(limit.max(1)).collect::<Vec<_>>();
            self.record_action(actor_pid, "host.proc.list", "*", true, "ok");
            return Ok(limited);
        }

        #[cfg(not(target_os = "windows"))]
        {
            let _ = limit;
            self.stats.write().failed_calls += 1;
            Err("host.proc.list only implemented on windows".to_string())
        }
    }

    pub fn inspect_process(&self, actor_pid: u64, pid: u32) -> Result<HostProcessInfo, String> {
        if !self.policy.read().enable_readonly {
            self.record_action(actor_pid, "host.proc.inspect", &pid.to_string(), false, "readonly mode disabled");
            self.stats.write().denied_calls += 1;
            return Err("host read-only operations are disabled".to_string());
        }

        self.stats.write().inspect_calls += 1;

        #[cfg(target_os = "windows")]
        {
            let cmd = format!(
                "Get-CimInstance Win32_Process -Filter \"ProcessId={pid}\" | Select-Object ProcessId,Name,ExecutablePath,CommandLine,WorkingSetSize,SessionId | ConvertTo-Json -Compress"
            );
            let output = Command::new("powershell")
                .args(["-NoProfile", "-Command", &cmd])
                .output()
                .map_err(|e| format!("failed to run powershell inspect: {e}"))?;

            if !output.status.success() {
                self.stats.write().failed_calls += 1;
                let stderr = String::from_utf8_lossy(&output.stderr).to_string();
                return Err(format!("inspect failed: {stderr}"));
            }

            let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if text.is_empty() || text == "null" {
                self.stats.write().failed_calls += 1;
                return Err(format!("process {pid} not found"));
            }

            let value: serde_json::Value = serde_json::from_str(&text)
                .map_err(|e| format!("invalid inspect json: {e}"))?;

            let out = HostProcessInfo {
                pid: value.get("ProcessId").and_then(|v| v.as_u64()).unwrap_or(pid as u64) as u32,
                name: value
                    .get("Name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("unknown")
                    .to_string(),
                image_name: value.get("ExecutablePath").and_then(|v| v.as_str()).map(ToString::to_string),
                command_line: value.get("CommandLine").and_then(|v| v.as_str()).map(ToString::to_string),
                memory_kb: value
                    .get("WorkingSetSize")
                    .and_then(|v| v.as_str())
                    .and_then(|s| s.parse::<u64>().ok())
                    .map(|b| b / 1024),
                session_name: None,
                session_num: value.get("SessionId").and_then(|v| v.as_u64()).map(|x| x as u32),
            };
            self.record_action(actor_pid, "host.proc.inspect", &pid.to_string(), true, "ok");
            return Ok(out);
        }

        #[cfg(not(target_os = "windows"))]
        {
            self.stats.write().failed_calls += 1;
            Err("host.proc.inspect only implemented on windows".to_string())
        }
    }

    pub fn spawn_process(&self, actor_pid: u64, request: HostSpawnRequest) -> Result<HostSpawnResult, String> {
        self.stats.write().spawn_calls += 1;
        self.validate_spawn(&request, actor_pid)?;

        #[cfg(target_os = "windows")]
        {
            let mode = request.mode;
            let executable = request.executable.clone();
            let mut command = Command::new(&executable);
            command.args(&request.args);
            if let Some(dir) = &request.working_dir {
                command.current_dir(dir);
            }
            for (k, v) in &request.env {
                command.env(k, v);
            }

            if mode == HostSpawnMode::AsyncDetached {
                let child = command.spawn().map_err(|e| {
                    self.stats.write().failed_calls += 1;
                    format!("spawn failed: {e}")
                })?;

                let pid = child.id();
                self.tracked.write().insert(
                    pid,
                    TrackedHostProcess {
                        pid,
                        executable: executable.clone(),
                        started_ms: now_ms(),
                        running: true,
                        terminated_by_kernel: false,
                        last_exit_code: None,
                    },
                );

                let result = HostSpawnResult {
                    pid: Some(pid),
                    status: "spawned_async".to_string(),
                    stdout: String::new(),
                    stderr: String::new(),
                    exit_code: None,
                };
                self.record_action(actor_pid, "host.proc.spawn_async", &request.executable, true, "spawned");
                return Ok(result);
            }

            let output = command
                .output()
                .map_err(|e| {
                    self.stats.write().failed_calls += 1;
                    format!("spawn failed: {e}")
                })?;

            let result = HostSpawnResult {
                pid: None,
                status: if output.status.success() { "ok".to_string() } else { "error".to_string() },
                stdout: String::from_utf8_lossy(&output.stdout).to_string(),
                stderr: String::from_utf8_lossy(&output.stderr).to_string(),
                exit_code: output.status.code(),
            };
            self.record_action(actor_pid, "host.proc.spawn", &request.executable, true, "spawned");
            return Ok(result);
        }

        #[cfg(not(target_os = "windows"))]
        {
            Err("host.proc.spawn only implemented on windows".to_string())
        }
    }

    pub fn terminate_process(&self, actor_pid: u64, pid: u32) -> Result<(), String> {
        if !self.policy.read().enable_control {
            self.record_action(actor_pid, "host.proc.terminate", &pid.to_string(), false, "control mode disabled");
            self.stats.write().denied_calls += 1;
            return Err("host control operations are disabled".to_string());
        }

        self.stats.write().terminate_calls += 1;

        #[cfg(target_os = "windows")]
        {
            let output = Command::new("taskkill")
                .args(["/PID", &pid.to_string(), "/F"])
                .output()
                .map_err(|e| format!("taskkill spawn failed: {e}"))?;

            if !output.status.success() {
                self.stats.write().failed_calls += 1;
                let stderr = String::from_utf8_lossy(&output.stderr).to_string();
                self.record_action(actor_pid, "host.proc.terminate", &pid.to_string(), false, &stderr);
                return Err(format!("taskkill failed: {stderr}"));
            }

            self.record_action(actor_pid, "host.proc.terminate", &pid.to_string(), true, "terminated");
            if let Some(entry) = self.tracked.write().get_mut(&pid) {
                entry.running = false;
                entry.terminated_by_kernel = true;
            }
            return Ok(());
        }

        #[cfg(not(target_os = "windows"))]
        {
            Err("host.proc.terminate only implemented on windows".to_string())
        }
    }

    fn validate_spawn(&self, request: &HostSpawnRequest, actor_pid: u64) -> Result<(), String> {
        let policy = self.policy.read().clone();
        if !policy.enable_control {
            self.stats.write().denied_calls += 1;
            self.record_action(actor_pid, "host.proc.spawn", &request.executable, false, "control mode disabled");
            return Err("host control operations are disabled".to_string());
        }

        if request.args.len() > policy.max_args {
            self.stats.write().denied_calls += 1;
            self.record_action(actor_pid, "host.proc.spawn", &request.executable, false, "too many args");
            return Err(format!("spawn denied: too many args ({}/{})", request.args.len(), policy.max_args));
        }

        if request.args.iter().any(|a| a.len() > policy.max_arg_len) {
            self.stats.write().denied_calls += 1;
            self.record_action(actor_pid, "host.proc.spawn", &request.executable, false, "arg too long");
            return Err(format!("spawn denied: argument exceeds {} bytes", policy.max_arg_len));
        }

        if request.env.len() > policy.max_env_entries {
            self.stats.write().denied_calls += 1;
            self.record_action(actor_pid, "host.proc.spawn", &request.executable, false, "too many env vars");
            return Err(format!(
                "spawn denied: too many env entries ({}/{})",
                request.env.len(),
                policy.max_env_entries
            ));
        }

        for (k, v) in &request.env {
            if k.len() > policy.max_env_key_len {
                self.stats.write().denied_calls += 1;
                self.record_action(actor_pid, "host.proc.spawn", &request.executable, false, "env key too long");
                return Err(format!("spawn denied: env key exceeds {} bytes", policy.max_env_key_len));
            }
            if v.len() > policy.max_env_value_len {
                self.stats.write().denied_calls += 1;
                self.record_action(actor_pid, "host.proc.spawn", &request.executable, false, "env value too long");
                return Err(format!("spawn denied: env value exceeds {} bytes", policy.max_env_value_len));
            }

            if !policy.allowed_env_keys.is_empty()
                && !policy
                    .allowed_env_keys
                    .iter()
                    .any(|allowed| allowed.eq_ignore_ascii_case(k))
            {
                self.stats.write().denied_calls += 1;
                self.record_action(actor_pid, "host.proc.spawn", &request.executable, false, "env key not allowlisted");
                return Err(format!("spawn denied: env key '{}' not allowlisted", k));
            }
        }

        if let Some(dir) = &request.working_dir {
            let dir_norm = normalize_path(dir);
            if !policy.allowed_working_dir_prefixes.is_empty() {
                let allowed = policy
                    .allowed_working_dir_prefixes
                    .iter()
                    .any(|prefix| dir_norm.to_ascii_lowercase().starts_with(&prefix.to_ascii_lowercase()));
                if !allowed {
                    self.stats.write().denied_calls += 1;
                    self.record_action(actor_pid, "host.proc.spawn", &request.executable, false, "working dir not allowlisted");
                    return Err("spawn denied: working_dir not in allowlist".to_string());
                }
            }
        }

        let exe_norm = normalize_path(&request.executable);
        let exact_allowed = policy
            .allowed_spawn_binaries
            .iter()
            .any(|b| b.eq_ignore_ascii_case(&exe_norm));
        let prefix_allowed = policy
            .allowed_spawn_prefixes
            .iter()
            .any(|prefix| exe_norm.to_ascii_lowercase().starts_with(&prefix.to_ascii_lowercase()));

        if !exact_allowed && !prefix_allowed {
            self.stats.write().denied_calls += 1;
            self.record_action(actor_pid, "host.proc.spawn", &request.executable, false, "not allowlisted");
            return Err("spawn denied: executable not in allowlist".to_string());
        }

        Ok(())
    }

    pub fn list_tracked_processes(&self) -> Vec<TrackedHostProcess> {
        self.refresh_tracked_lifecycle();
        self.tracked
            .read()
            .values()
            .cloned()
            .collect::<Vec<_>>()
    }

    pub fn refresh_tracked_lifecycle(&self) {
        #[cfg(target_os = "windows")]
        {
            let mut lock = self.tracked.write();
            for proc in lock.values_mut() {
                if proc.running {
                    proc.running = windows_pid_exists(proc.pid);
                }
            }
        }
    }

    fn record_action(&self, actor_pid: u64, action: &str, target: &str, allowed: bool, reason: &str) {
        let mut lock = self.recent_actions.write();
        lock.push(HostActionRecord {
            timestamp_ms: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis(),
            actor_pid,
            action: action.to_string(),
            target: target.to_string(),
            allowed,
            reason: reason.to_string(),
        });
        if lock.len() > 512 {
            let drop_n = lock.len() - 512;
            lock.drain(0..drop_n);
        }
    }
}

fn normalize_path(path: &str) -> String {
    if path.is_empty() {
        return path.to_string();
    }
    let p = Path::new(path);
    p.to_string_lossy().replace('\\', "/")
}

fn now_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}

#[cfg(target_os = "windows")]
fn windows_pid_exists(pid: u32) -> bool {
    let output = Command::new("tasklist")
        .args(["/FI", &format!("PID eq {pid}"), "/FO", "CSV", "/NH"])
        .output();
    if let Ok(output) = output {
        if !output.status.success() {
            return false;
        }
        let text = String::from_utf8_lossy(&output.stdout);
        return text.lines().any(|line| line.contains(&format!(",\"{pid}\",")));
    }
    false
}

fn parse_csv_line(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;

    for ch in line.chars() {
        match ch {
            '"' => {
                in_quotes = !in_quotes;
            }
            ',' if !in_quotes => {
                out.push(cur.clone());
                cur.clear();
            }
            _ => cur.push(ch),
        }
    }
    out.push(cur);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spawn_allowlist_blocks_non_allowlisted() {
        let host = HostManager::new();
        host.set_control_enabled(true);

        let req = HostSpawnRequest {
            executable: "C:/Windows/System32/notepad.exe".to_string(),
            args: vec![],
            working_dir: None,
            env: HashMap::new(),
            mode: HostSpawnMode::SyncWait,
        };

        let err = host.validate_spawn(&req, 1000).expect_err("should be denied");
        assert!(err.contains("allowlist"));
    }

    #[test]
    fn spawn_allowlist_allows_exact_binary() {
        let host = HostManager::new();
        host.set_control_enabled(true);
        host.allow_spawn_binary("C:/Windows/System32/notepad.exe");

        let req = HostSpawnRequest {
            executable: "C:/Windows/System32/notepad.exe".to_string(),
            args: vec!["file.txt".to_string()],
            working_dir: None,
            env: HashMap::new(),
            mode: HostSpawnMode::SyncWait,
        };

        host.validate_spawn(&req, 1000).expect("should be allowed");
    }

    #[test]
    fn spawn_denied_when_control_disabled() {
        let host = HostManager::new();

        let req = HostSpawnRequest {
            executable: "C:/Windows/System32/notepad.exe".to_string(),
            args: vec![],
            working_dir: None,
            env: HashMap::new(),
            mode: HostSpawnMode::SyncWait,
        };

        let err = host.validate_spawn(&req, 1000).expect_err("should be denied");
        assert!(err.contains("control operations are disabled"));
    }

    #[test]
    fn spawn_denied_for_unallowlisted_env_key() {
        let host = HostManager::new();
        host.set_control_enabled(true);
        host.allow_spawn_binary("C:/Windows/System32/notepad.exe");
        host.allow_env_key("SAFE_ENV");

        let mut env = HashMap::new();
        env.insert("UNSAFE_ENV".to_string(), "1".to_string());

        let req = HostSpawnRequest {
            executable: "C:/Windows/System32/notepad.exe".to_string(),
            args: vec![],
            working_dir: None,
            env,
            mode: HostSpawnMode::SyncWait,
        };

        let err = host.validate_spawn(&req, 1000).expect_err("should be denied");
        assert!(err.contains("not allowlisted"));
    }

    #[test]
    fn spawn_denied_for_unallowlisted_working_dir() {
        let host = HostManager::new();
        host.set_control_enabled(true);
        host.allow_spawn_binary("C:/Windows/System32/notepad.exe");
        host.allow_working_dir_prefix("C:/SafeRoot");

        let req = HostSpawnRequest {
            executable: "C:/Windows/System32/notepad.exe".to_string(),
            args: vec![],
            working_dir: Some("C:/OtherDir".to_string()),
            env: HashMap::new(),
            mode: HostSpawnMode::SyncWait,
        };

        let err = host.validate_spawn(&req, 1000).expect_err("should be denied");
        assert!(err.contains("working_dir"));
    }
}
