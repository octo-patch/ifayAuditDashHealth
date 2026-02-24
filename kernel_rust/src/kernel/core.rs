use crate::kernel::abi::{
    BatchTransitionRequest, CayleyTableBuffer, CayleyTableMode, ContainerPlanRequest,
    ContainerStepRequest, ContainerStepResult, ExtendedInitRequest, IfayCppBridge,
    KernelShiftConfig, PlanOperation, RuntimeProblemProfile, SessionHandle, SessionTemporalState,
    TransitionApi,
};
use crate::kernel::compiler::{CompiledTrace, KernelCompiler, Program};
use crate::kernel::control_plane::{ControlPlane, RunbookThresholdConfig};
use crate::kernel::host::{HostManager, HostPolicyProfile};
use crate::kernel::memory::{KernelObject, ObjectModel, PageAccess, TemporalMemorySpace, VirtualMemoryManager};
use crate::kernel::numeric::{ApScalar, DenseMatrix, NumericEngine, NumericMode};
use crate::kernel::observability::Observability;
use crate::kernel::process::{Process, ProcessManager};
use crate::kernel::scheduler::{Job, Scheduler};
use crate::kernel::security::{Capability, SecurityManager};
use crate::kernel::storage::TemporalEvent;
use crate::kernel::syscalls::{HostSyscallBackend, SyscallMediator, SyscallRequest, SyscallResponse};
use crate::kernel::views::{MaterializedViews, ViewEngine};
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use thiserror::Error;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum RuntimeProfile {
    Dev,
    Analysis,
    Backtest,
    Prod,
}

impl RuntimeProfile {
    pub fn parse(input: &str) -> Option<Self> {
        match input.to_ascii_lowercase().as_str() {
            "dev" => Some(Self::Dev),
            "analysis" => Some(Self::Analysis),
            "backtest" => Some(Self::Backtest),
            "prod" => Some(Self::Prod),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KernelCoreConfig {
    pub runtime_name: String,
    pub trace_cache_capacity: usize,
    pub memory_hot_capacity: usize,
    pub storage_dir: PathBuf,
    pub numeric_tile_size: usize,
    pub numeric_mode: String,
    pub numeric_precision_digits: u32,
    pub compaction_window_size: u64,
    pub compaction_keep_recent_windows: u64,
    pub runbook_backend_error_threshold: u64,
    pub runbook_denied_threshold: u64,
    pub runbook_execution_latency_ns_threshold: u128,
    pub planner_enabled: bool,
    pub extended_init_enabled: bool,
    pub temporal_query_enabled: bool,
    pub cayley_enabled: bool,
    pub torch_odu_enabled: bool,
    pub cayley_max_cells: usize,
    pub cayley_timeout_ms: u64,
    pub workload_max_inflight: usize,
}

impl Default for KernelCoreConfig {
    fn default() -> Self {
        Self {
            runtime_name: "ifay-rust-kernel".to_string(),
            trace_cache_capacity: 1024,
            memory_hot_capacity: 2048,
            storage_dir: PathBuf::from("runtime_data"),
            numeric_tile_size: 32,
            numeric_mode: "exact-rational".to_string(),
            numeric_precision_digits: 128,
            compaction_window_size: 10_000,
            compaction_keep_recent_windows: 3,
            runbook_backend_error_threshold: 10,
            runbook_denied_threshold: 25,
            runbook_execution_latency_ns_threshold: 150_000_000,
            planner_enabled: true,
            extended_init_enabled: true,
            temporal_query_enabled: true,
            cayley_enabled: true,
            torch_odu_enabled: false,
            cayley_max_cells: 2048 * 2048,
            cayley_timeout_ms: 2_500,
            workload_max_inflight: 8,
        }
    }
}

impl KernelCoreConfig {
    pub fn for_profile(profile: RuntimeProfile) -> Self {
        let mut config = Self::default();
        match profile {
            RuntimeProfile::Dev => {
                config.trace_cache_capacity = 512;
                config.compaction_window_size = 5_000;
                config.compaction_keep_recent_windows = 2;
                config.runbook_backend_error_threshold = 25;
                config.runbook_denied_threshold = 50;
            }
            RuntimeProfile::Analysis => {
                config.numeric_precision_digits = 256;
                config.compaction_window_size = 20_000;
                config.compaction_keep_recent_windows = 4;
                config.runbook_execution_latency_ns_threshold = 400_000_000;
            }
            RuntimeProfile::Backtest => {
                config.trace_cache_capacity = 4096;
                config.memory_hot_capacity = 8192;
                config.numeric_precision_digits = 192;
                config.compaction_window_size = 25_000;
                config.compaction_keep_recent_windows = 6;
                config.runbook_backend_error_threshold = 5;
                config.runbook_denied_threshold = 10;
                config.runbook_execution_latency_ns_threshold = 250_000_000;
            }
            RuntimeProfile::Prod => {
                config.trace_cache_capacity = 2048;
                config.memory_hot_capacity = 4096;
                config.compaction_window_size = 15_000;
                config.compaction_keep_recent_windows = 5;
                config.runbook_backend_error_threshold = 3;
                config.runbook_denied_threshold = 8;
                config.runbook_execution_latency_ns_threshold = 200_000_000;
            }
        }
        config
    }

    pub fn validate(&self) -> Result<(), KernelError> {
        if self.trace_cache_capacity == 0 {
            return Err(KernelError::Memory("trace_cache_capacity must be > 0".to_string()));
        }
        if self.memory_hot_capacity == 0 {
            return Err(KernelError::Memory("memory_hot_capacity must be > 0".to_string()));
        }
        if self.numeric_tile_size == 0 {
            return Err(KernelError::Numeric("numeric_tile_size must be > 0".to_string()));
        }
        if self.numeric_precision_digits < 8 || self.numeric_precision_digits > 4096 {
            return Err(KernelError::Numeric(
                "numeric_precision_digits must be in [8, 4096]".to_string(),
            ));
        }
        if self.compaction_window_size == 0 || self.compaction_keep_recent_windows == 0 {
            return Err(KernelError::Memory(
                "compaction_window_size and compaction_keep_recent_windows must be > 0".to_string(),
            ));
        }
        if self.runbook_execution_latency_ns_threshold == 0 {
            return Err(KernelError::Memory(
                "runbook_execution_latency_ns_threshold must be > 0".to_string(),
            ));
        }
        if self.cayley_max_cells < (256 * 256) {
            return Err(KernelError::Memory(
                "cayley_max_cells must be at least 65536".to_string(),
            ));
        }
        if self.cayley_timeout_ms == 0 {
            return Err(KernelError::Memory("cayley_timeout_ms must be > 0".to_string()));
        }
        if self.workload_max_inflight == 0 {
            return Err(KernelError::Memory("workload_max_inflight must be > 0".to_string()));
        }
        Ok(())
    }
}

#[derive(Debug, Error)]
pub enum KernelError {
    #[error("compiler error: {0}")]
    Compiler(String),
    #[error("abi error: {0}")]
    Abi(String),
    #[error("syscall error: {0}")]
    Syscall(String),
    #[error("memory error: {0}")]
    Memory(String),
    #[error("numeric error: {0}")]
    Numeric(String),
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum GlobalOperator {
    Derivative = 0,
    Integration = 1,
    Persistence = 2,
    RelationalMap = 3,
}

impl GlobalOperator {
    pub fn parse(input: &str) -> Option<Self> {
        match input.to_ascii_lowercase().as_str() {
            "derivative" | "diff" => Some(Self::Derivative),
            "integration" | "integrate" => Some(Self::Integration),
            "persistence" | "persist" => Some(Self::Persistence),
            "relational_map" | "relmap" | "relational" => Some(Self::RelationalMap),
            _ => None,
        }
    }

    pub fn from_code(code: u8) -> Option<Self> {
        match code {
            0 => Some(Self::Derivative),
            1 => Some(Self::Integration),
            2 => Some(Self::Persistence),
            3 => Some(Self::RelationalMap),
            _ => None,
        }
    }

    pub fn code(self) -> u8 {
        self as u8
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Derivative => "derivative",
            Self::Integration => "integration",
            Self::Persistence => "persistence",
            Self::RelationalMap => "relational_map",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlobalOperationInvocation {
    pub op: GlobalOperator,
    pub param: u8,
    pub source: String,
    pub trace_id: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlobalOperationState {
    pub default_op: GlobalOperator,
    pub default_param: u8,
    pub pending_once: Option<(GlobalOperator, u8)>,
    pub history: Vec<GlobalOperationInvocation>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlannerDecisionState {
    pub planner_enabled: bool,
    pub last_profile: Option<RuntimeProblemProfile>,
    pub last_plan_len: usize,
    pub total_plans_generated: u64,
    pub total_extended_inits: u64,
}

impl Default for PlannerDecisionState {
    fn default() -> Self {
        Self {
            planner_enabled: true,
            last_profile: None,
            last_plan_len: 0,
            total_plans_generated: 0,
            total_extended_inits: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TemporalQueryState {
    pub temporal_query_enabled: bool,
    pub total_queries: u64,
    pub last_query_ts: Option<u64>,
    pub last_result_size: usize,
}

impl Default for TemporalQueryState {
    fn default() -> Self {
        Self {
            temporal_query_enabled: true,
            total_queries: 0,
            last_query_ts: None,
            last_result_size: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CayleyGenerationState {
    pub cayley_enabled: bool,
    pub total_generations: u64,
    pub last_mode: Option<CayleyTableMode>,
    pub last_rows: usize,
    pub last_cols: usize,
    pub last_duration_ms: u128,
}

impl Default for CayleyGenerationState {
    fn default() -> Self {
        Self {
            cayley_enabled: true,
            total_generations: 0,
            last_mode: None,
            last_rows: 0,
            last_cols: 0,
            last_duration_ms: 0,
        }
    }
}

impl Default for GlobalOperationState {
    fn default() -> Self {
        Self {
            default_op: GlobalOperator::Derivative,
            default_param: 0,
            pending_once: None,
            history: Vec::new(),
        }
    }
}

#[derive(Clone)]
pub struct KernelCore {
    config: KernelCoreConfig,
    process_manager: ProcessManager,
    scheduler: Scheduler,
    security: SecurityManager,
    observability: Observability,
    control_plane: ControlPlane,
    compiler: KernelCompiler,
    abi: Arc<dyn TransitionApi>,
    syscall_mediator: SyscallMediator,
    host: HostManager,
    virtual_memory: VirtualMemoryManager,
    object_model: ObjectModel,
    temporal_memory: TemporalMemorySpace,
    view_engine: ViewEngine,
    numeric_engine: NumericEngine,
    global_ops_state: Arc<RwLock<GlobalOperationState>>,
    planner_state: Arc<RwLock<PlannerDecisionState>>,
    temporal_query_state: Arc<RwLock<TemporalQueryState>>,
    cayley_state: Arc<RwLock<CayleyGenerationState>>,
    workload_inflight: Arc<RwLock<HashMap<u8, usize>>>,
}

impl KernelCore {
    pub fn bootstrap(config: KernelCoreConfig) -> Result<Self, KernelError> {
        let abi: Arc<dyn TransitionApi> = Arc::new(IfayCppBridge::new());
        Self::bootstrap_with_api(config, abi)
    }

    pub fn bootstrap_with_api(
        config: KernelCoreConfig,
        abi: Arc<dyn TransitionApi>,
    ) -> Result<Self, KernelError> {
        config.validate()?;
        let observability = Observability::new();

        tracing_subscriber::fmt()
            .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
            .with_target(false)
            .try_init()
            .ok();

        let security = SecurityManager::new();
        security.load_default_policy();

        let process_manager = ProcessManager::new(security.clone());
        let scheduler = Scheduler::new(process_manager.clone());
        let compiler = KernelCompiler::new(config.trace_cache_capacity);
        let host = HostManager::new();
        let virtual_memory = VirtualMemoryManager::new();
        let object_model = ObjectModel::new();
        let temporal_memory = TemporalMemorySpace::new(&config.storage_dir, config.memory_hot_capacity)
            .map_err(|e| KernelError::Memory(e.to_string()))?;
        let view_engine = ViewEngine::new();
        let storage = temporal_memory.storage_manager();
        let mut restored_cursor = false;
        if let Some(cursor) = storage
            .load_view_cursor_checkpoint()
            .map_err(|e| KernelError::Memory(e.to_string()))?
        {
            if view_engine.restore_from_cursor_checkpoint(&cursor).is_ok() {
                let tail = storage
                    .events_since(cursor.upto_timestamp)
                    .map_err(|e| KernelError::Memory(e.to_string()))?;
                view_engine.apply_events(&tail);
                restored_cursor = true;
                observability.event(
                    "recovery.cursor",
                    format!("restored=true upto_ts={} tail={}", cursor.upto_timestamp, tail.len()),
                );
            }
        }
        if !restored_cursor {
            let bootstrap_events = temporal_memory
                .cold_all()
                .map_err(|e| KernelError::Memory(e.to_string()))?;
            view_engine.rebuild(&bootstrap_events);
            observability.event("recovery.cursor", "restored=false full_rebuild=true");
        }
        let numeric_engine = NumericEngine::new(
            config.numeric_tile_size,
            NumericMode::parse(&config.numeric_mode),
            config.numeric_precision_digits,
        );
        numeric_engine.configure_precision_policy(
            (config.numeric_precision_digits.saturating_mul(2)).min(4096),
            5_000_000,
        );
        let syscall_mediator = SyscallMediator::new(
            security.clone(),
            Arc::new(HostSyscallBackend::new(host.clone())),
            observability.clone(),
        );
        let global_ops_state = Arc::new(RwLock::new(GlobalOperationState::default()));
        let planner_state = Arc::new(RwLock::new(PlannerDecisionState {
            planner_enabled: config.planner_enabled,
            ..PlannerDecisionState::default()
        }));
        let temporal_query_state = Arc::new(RwLock::new(TemporalQueryState {
            temporal_query_enabled: config.temporal_query_enabled,
            ..TemporalQueryState::default()
        }));
        let cayley_state = Arc::new(RwLock::new(CayleyGenerationState {
            cayley_enabled: config.cayley_enabled,
            ..CayleyGenerationState::default()
        }));
        let workload_inflight = Arc::new(RwLock::new(HashMap::new()));

        {
            let state = global_ops_state.clone();
            syscall_mediator.register_handler("kernel.global.panel", move |_request| {
                serde_json::to_value(state.read().clone()).map_err(|e| e.to_string())
            });
        }
        {
            let state = global_ops_state.clone();
            let obs = observability.clone();
            syscall_mediator.register_handler("kernel.global.apply_once", move |request| {
                let op_name = request
                    .args
                    .first()
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| "kernel.global.apply_once requires op name arg".to_string())?;
                let op = GlobalOperator::parse(op_name)
                    .ok_or_else(|| format!("invalid global op {op_name}"))?;
                let param = request.args.get(1).and_then(|v| v.as_u64()).unwrap_or(0) as u8;
                state.write().pending_once = Some((op, param));
                obs.event(
                    "global.api",
                    format!("pid={} cmd=apply_once op={} param={param}", request.pid, op.as_str()),
                );
                Ok(json!({"ok": true, "op": op.as_str(), "param": param}))
            });
        }
        {
            let state = global_ops_state.clone();
            let obs = observability.clone();
            syscall_mediator.register_handler("kernel.global.set_default", move |request| {
                let op_name = request
                    .args
                    .first()
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| "kernel.global.set_default requires op name arg".to_string())?;
                let op = GlobalOperator::parse(op_name)
                    .ok_or_else(|| format!("invalid global op {op_name}"))?;
                let param = request.args.get(1).and_then(|v| v.as_u64()).unwrap_or(0) as u8;
                let mut lock = state.write();
                lock.default_op = op;
                lock.default_param = param;
                obs.event(
                    "global.api",
                    format!("pid={} cmd=set_default op={} param={param}", request.pid, op.as_str()),
                );
                Ok(json!({"ok": true, "op": op.as_str(), "param": param}))
            });
        }
        {
            let state = global_ops_state.clone();
            let obs = observability.clone();
            syscall_mediator.register_handler("kernel.global.reset", move |request| {
                let mut lock = state.write();
                lock.default_op = GlobalOperator::Derivative;
                lock.default_param = 0;
                lock.pending_once = None;
                lock.history.clear();
                obs.event("global.api", format!("pid={} cmd=reset", request.pid));
                Ok(json!({"ok": true}))
            });
        }
        {
            let abi = abi.clone();
            let planner_state = planner_state.clone();
            let obs = observability.clone();
            syscall_mediator.register_handler("kernel.profile.plan", move |request| {
                let profile_code = request
                    .args
                    .first()
                    .and_then(|v| v.as_u64())
                    .ok_or_else(|| "kernel.profile.plan requires profile code arg".to_string())?
                    as u8;
                let profile = RuntimeProblemProfile::from_code(profile_code)
                    .ok_or_else(|| format!("invalid profile code {profile_code}"))?;
                let base_param = request.args.get(1).and_then(|v| v.as_u64()).unwrap_or(0) as u8;
                let plan = abi
                    .generate_profile_operation_plan(profile, base_param)
                    .map_err(|e| e.to_string())?;
                {
                    let mut lock = planner_state.write();
                    lock.last_profile = Some(profile);
                    lock.last_plan_len = plan.len();
                    lock.total_plans_generated = lock.total_plans_generated.saturating_add(1);
                }
                obs.event(
                    "planner.api",
                    format!("pid={} profile={} ops={}", request.pid, profile_code, plan.len()),
                );
                serde_json::to_value(plan).map_err(|e| e.to_string())
            });
        }
        {
            let abi = abi.clone();
            let planner_state = planner_state.clone();
            let obs = observability.clone();
            syscall_mediator.register_handler("kernel.container.init_extended", move |request| {
                let profile_code = request
                    .args
                    .first()
                    .and_then(|v| v.as_u64())
                    .ok_or_else(|| "kernel.container.init_extended requires profile code".to_string())?
                    as u8;
                let profile = RuntimeProblemProfile::from_code(profile_code)
                    .ok_or_else(|| format!("invalid profile code {profile_code}"))?;
                let shift_k = request.args.get(1).and_then(|v| v.as_u64()).unwrap_or(0) as u8;
                let depth = request.args.get(2).and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                let base_param = request.args.get(3).and_then(|v| v.as_u64()).unwrap_or(0) as u8;
                let timestamp = request.args.get(4).and_then(|v| v.as_u64()).unwrap_or(0);
                let count = request.args.get(5).and_then(|v| v.as_u64()).unwrap_or(256) as usize;
                let op_stride = request.args.get(6).and_then(|v| v.as_u64()).unwrap_or(64) as usize;

                let req = ExtendedInitRequest {
                    profile,
                    shift_k,
                    depth,
                    base_param,
                    timestamp,
                    count,
                    op_stride,
                };

                let plans = abi
                    .initialize_extended_container_plan(&req)
                    .map_err(|e| e.to_string())?;
                {
                    let mut lock = planner_state.write();
                    lock.last_profile = Some(profile);
                    lock.last_plan_len = plans.first().map(|p| p.operations.len()).unwrap_or(0);
                    lock.total_extended_inits = lock.total_extended_inits.saturating_add(1);
                }
                obs.event(
                    "planner.api",
                    format!("pid={} init_extended profile={} containers={}", request.pid, profile_code, plans.len()),
                );
                serde_json::to_value(plans).map_err(|e| e.to_string())
            });
        }
        {
            let abi = abi.clone();
            let temporal_state = temporal_query_state.clone();
            let obs = observability.clone();
            syscall_mediator.register_handler("kernel.temporal.query", move |request| {
                let handle = request
                    .args
                    .first()
                    .and_then(|v| v.as_u64())
                    .ok_or_else(|| "kernel.temporal.query requires session handle".to_string())?;
                let query_t = request
                    .args
                    .get(1)
                    .and_then(|v| v.as_u64())
                    .ok_or_else(|| "kernel.temporal.query requires query timestamp".to_string())?;
                let states = abi
                    .session_query_state_at_or_before(SessionHandle(handle), query_t)
                    .map_err(|e| e.to_string())?;
                {
                    let mut lock = temporal_state.write();
                    lock.total_queries = lock.total_queries.saturating_add(1);
                    lock.last_query_ts = Some(query_t);
                    lock.last_result_size = states.len();
                }
                obs.event(
                    "temporal.api",
                    format!("pid={} handle={} ts={} results={}", request.pid, handle, query_t, states.len()),
                );
                serde_json::to_value(states).map_err(|e| e.to_string())
            });
        }
        {
            let abi = abi.clone();
            let cayley_state = cayley_state.clone();
            let obs = observability.clone();
            let cayley_max_cells = config.cayley_max_cells;
            let cayley_timeout_ms = config.cayley_timeout_ms;
            syscall_mediator.register_handler("kernel.cayley.generate", move |request| {
                let mode_code = request
                    .args
                    .first()
                    .and_then(|v| v.as_u64())
                    .ok_or_else(|| "kernel.cayley.generate requires mode".to_string())? as u8;
                let mode = match mode_code {
                    0 => CayleyTableMode::Extended256,
                    1 => CayleyTableMode::FullShift2048,
                    _ => return Err(format!("invalid cayley mode {mode_code}")),
                };
                let depth = request.args.get(1).and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                let shift_k = request.args.get(2).and_then(|v| v.as_u64()).unwrap_or(0) as u8;
                let max_cells = request
                    .args
                    .get(3)
                    .and_then(|v| v.as_u64())
                    .map(|v| v as usize)
                    .unwrap_or(cayley_max_cells)
                    .min(cayley_max_cells);

                let started = std::time::Instant::now();
                let table = abi
                    .generate_cayley_table_buffer(mode, depth, shift_k, max_cells)
                    .map_err(|e| e.to_string())?;
                let elapsed = started.elapsed().as_millis();
                if elapsed > cayley_timeout_ms as u128 {
                    return Err(format!("cayley generation exceeded timeout {}ms", cayley_timeout_ms));
                }

                {
                    let mut lock = cayley_state.write();
                    lock.total_generations = lock.total_generations.saturating_add(1);
                    lock.last_mode = Some(mode);
                    lock.last_rows = table.rows;
                    lock.last_cols = table.cols;
                    lock.last_duration_ms = elapsed;
                }
                obs.event(
                    "cayley.api",
                    format!("pid={} mode={} rows={} cols={} elapsed_ms={}", request.pid, mode_code, table.rows, table.cols, elapsed),
                );
                serde_json::to_value(table).map_err(|e| e.to_string())
            });
        }
        {
            let abi = abi.clone();
            let obs = observability.clone();
            syscall_mediator.register_handler("kernel.tensor.pack_unpack", move |request| {
                let action = request
                    .args
                    .first()
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| "kernel.tensor.pack_unpack requires action (pack|unpack)".to_string())?;
                match action {
                    "pack" => {
                        let bits_vec = request
                            .args
                            .get(1)
                            .and_then(|v| v.as_array())
                            .ok_or_else(|| "pack requires [8] bit array".to_string())?;
                        if bits_vec.len() != 8 {
                            return Err("pack requires exactly 8 bits".to_string());
                        }
                        let mut bits = [0u8; 8];
                        for (i, bit) in bits_vec.iter().enumerate() {
                            bits[i] = bit.as_u64().unwrap_or(0) as u8;
                        }
                        let packed = abi.pack_bits4x2_to_u8(bits).map_err(|e| e.to_string())?;
                        obs.event("tensor.api", format!("pid={} action=pack", request.pid));
                        Ok(json!({"packed": packed}))
                    }
                    "unpack" => {
                        let packed = request
                            .args
                            .get(1)
                            .and_then(|v| v.as_u64())
                            .ok_or_else(|| "unpack requires packed u8".to_string())?
                            as u8;
                        let bits = abi.unpack_u8_to_bits4x2(packed).map_err(|e| e.to_string())?;
                        obs.event("tensor.api", format!("pid={} action=unpack", request.pid));
                        Ok(json!({"bits": bits}))
                    }
                    _ => Err("action must be pack|unpack".to_string()),
                }
            });
        }

        security.set_host_readonly_enabled(false);
        security.set_host_control_enabled(false);
        host.set_readonly_enabled(false);
        host.set_control_enabled(false);

        let host_backend_ready = host.backend_available();
        if !host_backend_ready {
            observability.event(
                "startup.degrade",
                "host backend unavailable; host syscalls remain disabled",
            );
        }

        let control_plane = ControlPlane::new(
            config.runtime_name.clone(),
            process_manager.clone(),
            scheduler.clone(),
            security.clone(),
            observability.clone(),
            temporal_memory.clone(),
            virtual_memory.clone(),
            view_engine.clone(),
            compiler.clone(),
            abi.clone(),
            numeric_engine.clone(),
            host.clone(),
            RunbookThresholdConfig {
                backend_error_threshold: config.runbook_backend_error_threshold,
                denied_threshold: config.runbook_denied_threshold,
                execution_latency_ns_threshold: config.runbook_execution_latency_ns_threshold,
            },
            global_ops_state.clone(),
            planner_state.clone(),
            temporal_query_state.clone(),
            cayley_state.clone(),
        );

        Ok(Self {
            config,
            process_manager,
            scheduler,
            security,
            observability,
            control_plane,
            compiler,
            abi,
            syscall_mediator,
            host,
            virtual_memory,
            object_model,
            temporal_memory,
            view_engine,
            numeric_engine,
            global_ops_state,
            planner_state,
            temporal_query_state,
            cayley_state,
            workload_inflight,
        })
    }

    pub fn startup_diagnostics(&self) -> Vec<String> {
        let mut diagnostics = Vec::new();
        if self.host.backend_available() {
            diagnostics.push("host backend probe: ok".to_string());
        } else {
            diagnostics.push("host backend probe: unavailable (degraded host ops)".to_string());
        }

        diagnostics.push(format!(
            "numeric policy: mode={:?} base_precision={} hard_limit={}",
            self.numeric_engine.mode(),
            self.numeric_engine.precision_digits(),
            self.numeric_engine.precision_policy_snapshot().hard_op_limit
        ));

        diagnostics.push(format!(
            "compaction defaults: window={} keep_recent_windows={}",
            self.config.compaction_window_size, self.config.compaction_keep_recent_windows
        ));
        diagnostics
    }

    pub fn control_plane(&self) -> &ControlPlane {
        &self.control_plane
    }

    pub fn set_default_global_operation(&self, op: GlobalOperator, param: u8) {
        let mut state = self.global_ops_state.write();
        state.default_op = op;
        state.default_param = param;
        self.observability
            .event("global.policy", format!("default op={} param={param}", op.as_str()));
    }

    pub fn apply_global_operation_once(&self, op: GlobalOperator, param: u8) {
        let mut state = self.global_ops_state.write();
        state.pending_once = Some((op, param));
        self.observability
            .event("global.policy", format!("pending_once op={} param={param}", op.as_str()));
    }

    pub fn reset_global_operation_policy(&self) {
        let mut state = self.global_ops_state.write();
        state.default_op = GlobalOperator::Derivative;
        state.default_param = 0;
        state.pending_once = None;
        state.history.clear();
        self.observability.event("global.policy", "reset defaults");
    }

    pub fn global_operation_state(&self) -> GlobalOperationState {
        self.global_ops_state.read().clone()
    }

    fn profile_from_dynamic_ctx(&self, dynamic_ctx: &HashMap<String, i64>) -> Option<RuntimeProblemProfile> {
        let code = dynamic_ctx.get("problem_profile").copied()?;
        if code < 0 {
            return None;
        }
        RuntimeProblemProfile::from_code(code as u8)
    }

    fn apply_profile_plan_to_containers(
        &self,
        dynamic_ctx: &HashMap<String, i64>,
        container_plans: &mut [ContainerPlanRequest],
    ) -> Result<(), KernelError> {
        if !self.config.planner_enabled {
            return Ok(());
        }

        let Some(profile) = self.profile_from_dynamic_ctx(dynamic_ctx) else {
            return Ok(());
        };

        let base_param = dynamic_ctx
            .get("profile_base_param")
            .copied()
            .unwrap_or(0)
            .max(0) as u8;

        {
            let mut inflight = self.workload_inflight.write();
            let slot = inflight.entry(profile.code()).or_insert(0);
            if *slot >= self.config.workload_max_inflight {
                return Err(KernelError::Syscall(format!(
                    "workload profile {} exceeded inflight budget {}",
                    profile.code(),
                    self.config.workload_max_inflight
                )));
            }
            *slot += 1;
        }

        let result = (|| -> Result<(), KernelError> {
        let plan = self
            .abi
            .generate_profile_operation_plan(profile, base_param)
            .map_err(|e| KernelError::Abi(e.to_string()))?;

        let plan_ops: Vec<PlanOperation> = plan
            .iter()
            .map(|op| PlanOperation {
                op_code: op.op_code,
                op_param: op.op_param,
                op_active: op.op_active,
            })
            .collect();

        let mut planned_ops_by_container = vec![Vec::<PlanOperation>::new(); container_plans.len()];
        let workers = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1)
            .min(self.config.workload_max_inflight)
            .max(1);
        let chunk = (container_plans.len() + workers - 1) / workers;

        std::thread::scope(|scope| {
            for chunk_slice in planned_ops_by_container.chunks_mut(chunk.max(1)) {
                let ops = plan_ops.clone();
                scope.spawn(move || {
                    for slot in chunk_slice {
                        *slot = ops.clone();
                    }
                });
            }
        });

        for (container, planned) in container_plans.iter_mut().zip(planned_ops_by_container.into_iter()) {
            container.operations.extend(planned);
        }

        {
            let mut lock = self.planner_state.write();
            lock.last_profile = Some(profile);
            lock.last_plan_len = plan.len();
            lock.total_plans_generated = lock.total_plans_generated.saturating_add(1);
        }
        self.observability.increment("planner.generated", 1);
        self.observability.event(
            "planner.profile",
            format!("profile={} plan_len={} targets={}", profile.code(), plan.len(), container_plans.len()),
        );

        Ok(())
        })();

        {
            let mut inflight = self.workload_inflight.write();
            if let Some(slot) = inflight.get_mut(&profile.code()) {
                *slot = slot.saturating_sub(1);
            }
        }

        result
    }

    pub fn initialize_extended_container_plans(
        &self,
        req: ExtendedInitRequest,
    ) -> Result<Vec<ContainerPlanRequest>, KernelError> {
        if !self.config.extended_init_enabled {
            return Err(KernelError::Syscall(
                "extended initializer disabled by config".to_string(),
            ));
        }

        let plans = self
            .abi
            .initialize_extended_container_plan(&req)
            .map_err(|e| KernelError::Abi(e.to_string()))?;
        {
            let mut lock = self.planner_state.write();
            lock.last_profile = Some(req.profile);
            lock.last_plan_len = plans.first().map(|p| p.operations.len()).unwrap_or(0);
            lock.total_extended_inits = lock.total_extended_inits.saturating_add(1);
        }
        self.observability.increment("planner.extended_init", 1);
        Ok(plans)
    }

    pub fn query_session_state_at_or_before(
        &self,
        handle: SessionHandle,
        query_t: u64,
    ) -> Result<Vec<SessionTemporalState>, KernelError> {
        if !self.config.temporal_query_enabled {
            return Err(KernelError::Syscall(
                "temporal query disabled by config".to_string(),
            ));
        }

        let states = self
            .abi
            .session_query_state_at_or_before(handle, query_t)
            .map_err(|e| KernelError::Abi(e.to_string()))?;
        {
            let mut lock = self.temporal_query_state.write();
            lock.total_queries = lock.total_queries.saturating_add(1);
            lock.last_query_ts = Some(query_t);
            lock.last_result_size = states.len();
        }
        self.observability.increment("temporal.query", 1);
        Ok(states)
    }

    pub fn generate_cayley_table(
        &self,
        mode: CayleyTableMode,
        depth: i32,
        shift_k: u8,
        max_cells: usize,
    ) -> Result<CayleyTableBuffer, KernelError> {
        if !self.config.cayley_enabled {
            return Err(KernelError::Syscall(
                "cayley generation disabled by config".to_string(),
            ));
        }

        let effective_cap = max_cells.min(self.config.cayley_max_cells);
        let started = std::time::Instant::now();
        let table = self
            .abi
            .generate_cayley_table_buffer(mode, depth, shift_k, effective_cap)
            .map_err(|e| KernelError::Abi(e.to_string()))?;
        let elapsed = started.elapsed().as_millis();
        if elapsed > self.config.cayley_timeout_ms as u128 {
            return Err(KernelError::Memory(format!(
                "cayley generation exceeded timeout {}ms",
                self.config.cayley_timeout_ms
            )));
        }

        {
            let mut lock = self.cayley_state.write();
            lock.total_generations = lock.total_generations.saturating_add(1);
            lock.last_mode = Some(mode);
            lock.last_rows = table.rows;
            lock.last_cols = table.cols;
            lock.last_duration_ms = elapsed;
        }
        self.observability.increment("cayley.generated", 1);
        Ok(table)
    }

    pub fn pack_bits4x2_to_u8(&self, bits: [u8; 8]) -> Result<u8, KernelError> {
        self.abi
            .pack_bits4x2_to_u8(bits)
            .map_err(|e| KernelError::Abi(e.to_string()))
    }

    pub fn unpack_u8_to_bits4x2(&self, packed: u8) -> Result<[u8; 8], KernelError> {
        self.abi
            .unpack_u8_to_bits4x2(packed)
            .map_err(|e| KernelError::Abi(e.to_string()))
    }

    fn resolve_global_operation_from_ctx(
        &self,
        dynamic_ctx: &HashMap<String, i64>,
        compiled: &CompiledTrace,
    ) -> Result<(GlobalOperator, u8, String), KernelError> {
        if dynamic_ctx.contains_key("global_op") {
            let code = dynamic_ctx.get("global_op").copied().unwrap_or(0).max(0) as u8;
            let op = GlobalOperator::from_code(code)
                .ok_or_else(|| KernelError::Abi(format!("invalid global_op code {code}")))?;
            let param = dynamic_ctx.get("global_param").copied().unwrap_or(0).max(0) as u8;
            return Ok((op, param, "dynamic_ctx".to_string()));
        }

        if let Some(plan) = compiled.global_ops.last() {
            let op = GlobalOperator::from_code(plan.op_code)
                .ok_or_else(|| KernelError::Compiler(format!("invalid compiler global op {}", plan.op_code)))?;
            return Ok((op, plan.param, "compiled_trace".to_string()));
        }

        let mut state = self.global_ops_state.write();
        if let Some((op, param)) = state.pending_once.take() {
            return Ok((op, param, "pending_once".to_string()));
        }

        Ok((state.default_op, state.default_param, "default_policy".to_string()))
    }

    fn record_global_operation_invocation(
        &self,
        op: GlobalOperator,
        param: u8,
        source: String,
        trace_id: Option<u64>,
    ) {
        let mut state = self.global_ops_state.write();
        state.history.push(GlobalOperationInvocation {
            op,
            param,
            source,
            trace_id,
        });
        if state.history.len() > 256 {
            let overflow = state.history.len() - 256;
            state.history.drain(0..overflow);
        }
    }

    pub fn create_process(
        &self,
        name: impl Into<String>,
        namespace: impl Into<String>,
        capabilities: HashSet<Capability>,
        priority: u8,
    ) -> Process {
        let process = self
            .process_manager
            .spawn_process(name, namespace, capabilities);
        self.scheduler.enqueue(Job {
            pid: process.pid,
            priority,
            quantum_ticks: 1,
        });
        self.observability
            .event("process.spawn", format!("pid={}", process.pid));
        process
    }

    pub fn run_program(
        &self,
        trace_id: u64,
        program: &Program,
        dynamic_ctx: &HashMap<String, i64>,
    ) -> Result<CompiledTrace, KernelError> {
        let kernel_debug = std::env::var("IFAY_KERNEL_DEBUG")
            .map(|value| {
                let normalized = value.trim().to_ascii_lowercase();
                normalized == "1" || normalized == "true" || normalized == "yes"
            })
            .unwrap_or(false);
        if kernel_debug {
            eprintln!("[kernel::run_program] start trace={trace_id}");
        }

        let compiled = self
            .compiler
            .lower(trace_id, program, dynamic_ctx)
            .map_err(|e| KernelError::Compiler(e.to_string()))?;
        if kernel_debug {
            eprintln!("[kernel::run_program] compiler.lower done plans={}", compiled.plans.len());
        }

        let primary_op = compiled
            .plans
            .first()
            .map(|p| p.transition.op_code)
            .unwrap_or(0);
        let resolved_precision = self
            .numeric_engine
            .resolve_precision(trace_id, primary_op, compiled.plans.len() as u32)
            .map_err(|e| KernelError::Numeric(e.to_string()))?;
        if kernel_debug {
            eprintln!("[kernel::run_program] resolve_precision done digits={resolved_precision}");
        }
        self.observability
            .event("numeric.policy", format!("trace={trace_id} op={primary_op} digits={resolved_precision}"));

        let pid = dynamic_ctx.get("pid").copied().unwrap_or(0).max(0) as u64;
        let ts_base = dynamic_ctx
            .get("timestamp")
            .copied()
            .unwrap_or(0)
            .max(0) as u64;
        let view_id = dynamic_ctx.get("view_id").copied().unwrap_or(0).max(0) as u32;

        let (global_op, global_param, global_source) =
            self.resolve_global_operation_from_ctx(dynamic_ctx, &compiled)?;
        let global_contract_ok = self
            .abi
            .global_operation_contract_ok(global_op.code(), global_param)
            .map_err(|e| KernelError::Abi(e.to_string()))?;
        if !global_contract_ok {
            return Err(KernelError::Abi(format!(
                "global operation contract rejected for op={} param={}",
                global_op.code(),
                global_param
            )));
        }
        let use_kernel_shift = dynamic_ctx.get("use_kernel_shift").copied().unwrap_or(0) != 0;
        let enable_local_ops = dynamic_ctx.get("enable_local_ops").copied().unwrap_or(1) != 0;
        let shift_mode = dynamic_ctx.get("shift_mode").copied().unwrap_or(0).max(0) as u8;
        let shift_seed = dynamic_ctx.get("shift_seed").copied().unwrap_or(0).max(0) as u8;
        let use_shared_buffer = dynamic_ctx.get("use_shared_buffer").copied().unwrap_or(0) != 0;
        let abi_safe_mode = dynamic_ctx.get("abi_safe_mode").copied().unwrap_or(0) != 0;
        self.record_global_operation_invocation(global_op, global_param, global_source.clone(), Some(trace_id));
        if kernel_debug {
            eprintln!("[kernel::run_program] global op contract done op={} param={}", global_op.code(), global_param);
        }
        self.observability.event(
            "global.operation",
            format!(
                "trace={} op={} param={} source={}",
                trace_id,
                global_op.as_str(),
                global_param,
                global_source
            ),
        );

        let mut container_plans: Vec<ContainerPlanRequest> = Vec::new();
        let mut container_index: HashMap<u16, usize> = HashMap::new();
        for (idx, plan) in compiled.plans.iter().enumerate() {
            let contract_ok = self
                .abi
                .operation_contract_ok(
                    plan.transition.op_code,
                    plan.transition.state,
                    plan.transition.param,
                )
                .map_err(|e| KernelError::Abi(e.to_string()))?;

            if !contract_ok {
                self.observability.increment("abi.contract_rejected", 1);
                return Err(KernelError::Abi(format!(
                    "operation contract rejected at plan index {idx} for op_code {}",
                    plan.transition.op_code
                )));
            }

            let pos = container_index.get(&plan.container_id).copied();
            let plan_idx = match pos {
                Some(existing) => existing,
                None => {
                    let next = container_plans.len();
                    container_index.insert(plan.container_id, next);
                    container_plans.push(ContainerPlanRequest {
                        container_id: plan.container_id,
                        state: plan.transition.state,
                        prev_state: plan.transition.state,
                        shift_k: plan.transition.shift_k,
                        timestamp: ts_base + idx as u64,
                        operations: Vec::new(),
                    });
                    next
                }
            };

            container_plans[plan_idx].operations.push(PlanOperation {
                op_code: plan.transition.op_code,
                op_param: plan.transition.param,
                op_active: true,
            });
        }
        if kernel_debug {
            eprintln!("[kernel::run_program] contract checks + container plans done containers={}", container_plans.len());
        }

        if self.config.extended_init_enabled
            && dynamic_ctx.get("use_extended_init").copied().unwrap_or(0) != 0
        {
            let profile = self
                .profile_from_dynamic_ctx(dynamic_ctx)
                .unwrap_or(RuntimeProblemProfile::General);
            let req = ExtendedInitRequest {
                profile,
                shift_k: dynamic_ctx
                    .get("init_shift_k")
                    .copied()
                    .unwrap_or(0)
                    .max(0) as u8,
                depth: dynamic_ctx.get("init_depth").copied().unwrap_or(0) as i32,
                base_param: dynamic_ctx
                    .get("profile_base_param")
                    .copied()
                    .unwrap_or(0)
                    .max(0) as u8,
                timestamp: ts_base,
                count: dynamic_ctx.get("init_count").copied().unwrap_or(256).max(1) as usize,
                op_stride: dynamic_ctx.get("init_op_stride").copied().unwrap_or(64).max(1) as usize,
            };
            container_plans = self.initialize_extended_container_plans(req)?;
        } else {
            self.apply_profile_plan_to_containers(dynamic_ctx, &mut container_plans)?;
        }

        let mut result_by_container: HashMap<u16, ContainerStepResult> =
            HashMap::with_capacity(container_plans.len());

        let transition_count = if abi_safe_mode {
            if kernel_debug {
                eprintln!("[kernel::run_program] abi_safe_mode=true transition_batch start entries={}", compiled.plans.len());
            }
            let batch = BatchTransitionRequest {
                entries: compiled
                    .plans
                    .iter()
                    .map(|p| p.transition.clone())
                    .collect(),
            };
            let batch_result = self
                .abi
                .transition_batch(&batch)
                .map_err(|e| KernelError::Abi(e.to_string()))?;
            if kernel_debug {
                eprintln!("[kernel::run_program] transition_batch done entries={}", batch_result.entries.len());
            }

            for (idx, (plan, out)) in compiled
                .plans
                .iter()
                .zip(batch_result.entries.iter())
                .enumerate()
            {
                result_by_container.insert(
                    plan.container_id,
                    ContainerStepResult {
                        state: out.new_state,
                        prev_state: plan.transition.state,
                        shift_k: plan.transition.shift_k,
                        timestamp: ts_base + idx as u64,
                    },
                );
            }

            batch_result.entries.len()
        } else {
            if kernel_debug {
                eprintln!("[kernel::run_program] abi_safe_mode=false container execution path start");
            }
            let can_use_simple_timestep = container_plans
                .iter()
                .all(|plan| plan.operations.len() == 1);

            let container_results = if use_kernel_shift {
                self.observability.increment("abi.kernel_shift_runs", 1);
                if use_shared_buffer {
                    self.observability.increment("abi.shared_buffer_runs", 1);
                    self.abi
                        .container_plan_timestep_buffer(
                            &container_plans,
                            global_op.code(),
                            global_param,
                            true,
                            &KernelShiftConfig {
                                enable_local_ops,
                                shift_mode,
                                shift_seed,
                            },
                        )
                        .map_err(|e| KernelError::Abi(e.to_string()))?
                } else if can_use_simple_timestep {
                    let step_inputs: Vec<ContainerStepRequest> = container_plans
                        .iter()
                        .map(|plan| ContainerStepRequest {
                            state: plan.state,
                            prev_state: plan.prev_state,
                            op_code: plan.operations[0].op_code,
                            op_param: plan.operations[0].op_param,
                            op_active: plan.operations[0].op_active,
                            shift_k: plan.shift_k,
                            timestamp: plan.timestamp,
                        })
                        .collect();

                    self.abi
                        .container_timestep_with_kernel(
                            &step_inputs,
                            global_op.code(),
                            global_param,
                            &KernelShiftConfig {
                                enable_local_ops,
                                shift_mode,
                                shift_seed,
                            },
                        )
                        .map_err(|e| KernelError::Abi(e.to_string()))?
                } else {
                    self.abi
                        .container_plan_timestep_with_kernel(
                            &container_plans,
                            global_op.code(),
                            global_param,
                            &KernelShiftConfig {
                                enable_local_ops,
                                shift_mode,
                                shift_seed,
                            },
                        )
                        .map_err(|e| KernelError::Abi(e.to_string()))?
                }
            } else {
                self.observability.increment("abi.non_kernel_runs", 1);
                if use_shared_buffer {
                    self.observability.increment("abi.shared_buffer_runs", 1);
                    self.abi
                        .container_plan_timestep_buffer(
                            &container_plans,
                            global_op.code(),
                            global_param,
                            false,
                            &KernelShiftConfig {
                                enable_local_ops,
                                shift_mode,
                                shift_seed,
                            },
                        )
                        .map_err(|e| KernelError::Abi(e.to_string()))?
                } else if can_use_simple_timestep {
                    let step_inputs: Vec<ContainerStepRequest> = container_plans
                        .iter()
                        .map(|plan| ContainerStepRequest {
                            state: plan.state,
                            prev_state: plan.prev_state,
                            op_code: plan.operations[0].op_code,
                            op_param: plan.operations[0].op_param,
                            op_active: plan.operations[0].op_active,
                            shift_k: plan.shift_k,
                            timestamp: plan.timestamp,
                        })
                        .collect();

                    self.abi
                        .container_timestep(&step_inputs, global_op.code(), global_param)
                        .map_err(|e| KernelError::Abi(e.to_string()))?
                } else {
                    self.abi
                        .container_plan_timestep(&container_plans, global_op.code(), global_param)
                        .map_err(|e| KernelError::Abi(e.to_string()))?
                }
            };

            for (plan, result) in container_plans.iter().zip(container_results.iter()) {
                result_by_container.insert(plan.container_id, result.clone());
            }

            container_results.len()
        };
        if kernel_debug {
            eprintln!("[kernel::run_program] execution path done transition_count={transition_count}");
        }

        let mut new_events = Vec::with_capacity(compiled.plans.len());
        for (idx, plan) in compiled.plans.iter().enumerate() {
            let result = result_by_container.get(&plan.container_id).ok_or_else(|| {
                KernelError::Abi(format!(
                    "missing container result for container_id {}",
                    plan.container_id
                ))
            })?;
            let mut metadata = HashMap::new();
            metadata.insert("trace_id".to_string(), trace_id.to_string());
            metadata.insert("plan_index".to_string(), idx.to_string());
            metadata.insert("use_kernel_shift".to_string(), use_kernel_shift.to_string());
            metadata.insert("use_shared_buffer".to_string(), use_shared_buffer.to_string());
            metadata.insert("shift_mode".to_string(), shift_mode.to_string());
            metadata.insert("shift_seed".to_string(), shift_seed.to_string());
            metadata.insert("global_op".to_string(), global_op.as_str().to_string());
            metadata.insert("global_param".to_string(), global_param.to_string());
            metadata.insert("global_source".to_string(), global_source.clone());

            let event = TemporalEvent {
                timestamp: ts_base + idx as u64,
                pid,
                container_id: plan.container_id,
                op_code: plan.transition.op_code,
                param: plan.transition.param,
                shift_k: plan.transition.shift_k,
                old_state: plan.transition.state,
                new_state: result.state,
                view_id,
                lifted_numeric: false,
                metadata,
            };

            self.temporal_memory
                .record_event(event.clone())
                .map_err(|e| KernelError::Memory(e.to_string()))?;
            if kernel_debug {
                eprintln!("[kernel::run_program] record_event idx={idx} done");
            }

            new_events.push(event);
        }

        self.view_engine.apply_events(&new_events);
        self.persist_view_cursor_checkpoint();
        if kernel_debug {
            eprintln!("[kernel::run_program] views + cursor checkpoint done");
        }

        self.observability
            .increment("abi.transitions", transition_count as u64);
        self.observability.event(
            "runtime.execute",
            format!("trace={} transitions={}", trace_id, transition_count),
        );
        if kernel_debug {
            eprintln!("[kernel::run_program] completed trace={trace_id}");
        }

        Ok(compiled)
    }

    pub fn mediate_syscall(&self, request: SyscallRequest) -> Result<SyscallResponse, KernelError> {
        self.syscall_mediator
            .mediate(request)
            .map_err(|e| KernelError::Syscall(e.to_string()))
    }

    pub fn scheduler_tick(&self) {
        if let Some(job) = self.scheduler.dispatch_next() {
            self.observability.increment("scheduler.dispatch", 1);
            self.observability
                .event("scheduler.dispatch", format!("pid={} prio={}", job.pid, job.priority));
            self.scheduler.complete(job.pid);
        }
    }

    pub fn runtime_name(&self) -> &str {
        &self.config.runtime_name
    }

    pub fn security(&self) -> &SecurityManager {
        &self.security
    }

    pub fn enable_host_readonly(&self, enabled: bool) {
        self.security.set_host_readonly_enabled(enabled);
        self.host.set_readonly_enabled(enabled);
        self.observability
            .event("host.policy", format!("readonly={enabled}"));
    }

    pub fn enable_host_control(&self, enabled: bool) {
        self.security.set_host_control_enabled(enabled);
        self.host.set_control_enabled(enabled);
        self.observability
            .event("host.policy", format!("control={enabled}"));
    }

    pub fn allow_host_spawn_binary(&self, executable: impl Into<String>) {
        self.host.allow_spawn_binary(executable);
        self.observability.event("host.allowlist", "added binary");
    }

    pub fn allow_host_spawn_prefix(&self, prefix: impl Into<String>) {
        self.host.allow_spawn_prefix(prefix);
        self.observability.event("host.allowlist", "added prefix");
    }

    pub fn allow_host_working_dir_prefix(&self, prefix: impl Into<String>) {
        self.host.allow_working_dir_prefix(prefix);
        self.observability
            .event("host.allowlist", "added working_dir prefix");
    }

    pub fn allow_host_env_key(&self, key: impl Into<String>) {
        self.host.allow_env_key(key);
        self.observability.event("host.allowlist", "added env key");
    }

    pub fn apply_host_policy_profile(&self, profile: HostPolicyProfile) {
        self.host.apply_profile(profile);
        let policy = self.host.snapshot(8).policy;
        self.security.set_host_readonly_enabled(policy.enable_readonly);
        self.security.set_host_control_enabled(policy.enable_control);
        self.observability
            .event("host.profile", format!("applied={profile:?}"));
    }

    pub fn allocate_virtual_page(&self, size: usize) -> u64 {
        let page = self.virtual_memory.allocate(size, PageAccess::ReadWrite);
        page.base
    }

    pub fn allocate_container_virtual_page(&self, container_id: u16, size: usize) -> u64 {
        let page = self
            .virtual_memory
            .allocate_for_container(container_id, size, PageAccess::ReadWrite);
        page.base
    }

    pub fn container_virtual_base(&self, container_id: u16) -> Option<u64> {
        self.virtual_memory.container_base(container_id)
    }

    pub fn create_object(&self, owner_pid: u64, class_name: impl Into<String>, object: KernelObject) -> u64 {
        self.object_model.create(owner_pid, class_name, object)
    }

    pub fn checkpoint_memory(&self, timestamp: u64) -> Result<(), KernelError> {
        self.temporal_memory
            .checkpoint(timestamp)
            .map_err(|e| KernelError::Memory(e.to_string()))
    }

    pub fn compact_memory(&self) -> Result<(), KernelError> {
        self.temporal_memory
            .compact_v2(
                self.config.compaction_window_size,
                self.config.compaction_keep_recent_windows,
                true,
            )
            .map_err(|e| KernelError::Memory(e.to_string()))?;
        Ok(())
    }

    pub fn compact_memory_v2(
        &self,
        window_size: u64,
        keep_recent_windows: u64,
        view_aware: bool,
    ) -> Result<(), KernelError> {
        self.temporal_memory
            .compact_v2(window_size, keep_recent_windows, view_aware)
            .map_err(|e| KernelError::Memory(e.to_string()))?;
        self.observability.event(
            "memory.compact_v2",
            format!(
                "window={} keep_recent={} view_aware={}",
                window_size, keep_recent_windows, view_aware
            ),
        );
        Ok(())
    }

    pub fn reconstruct_state(&self) -> Result<HashMap<u16, u8>, KernelError> {
        self.temporal_memory
            .replay_reconstruct()
            .map_err(|e| KernelError::Memory(e.to_string()))
    }

    pub fn materialized_views(&self) -> MaterializedViews {
        self.view_engine.snapshot()
    }

    pub fn lift_and_multiply(
        &self,
        left_states: &[u8],
        right_states: &[u8],
    ) -> Result<DenseMatrix, KernelError> {
        let estimated_ops = (left_states.len() as u32)
            .saturating_mul(8)
            .saturating_mul(right_states.len() as u32);
        let effective_precision = self
            .numeric_engine
            .resolve_precision(0, 0, estimated_ops)
            .map_err(|e| KernelError::Numeric(e.to_string()))?;

        let numeric = NumericEngine::new(
            self.numeric_engine.tile_size(),
            self.numeric_engine.mode(),
            effective_precision,
        );

        self.observability.increment("numeric.lift_calls", 2);
        let left = numeric.lift_states_to_matrix(left_states);
        let right = numeric.lift_states_to_matrix(right_states);

        let right_t = transpose(&right);
        self.observability.increment("numeric.matmul_calls", 1);
        self.observability
            .span("numeric.matmul", || numeric.matmul_high_precision(&left, &right_t))
            .map_err(|e| KernelError::Numeric(e.to_string()))
    }

    pub fn set_trace_precision_override(&self, trace_id: u64, precision_digits: u32) {
        self.numeric_engine
            .set_trace_precision_override(trace_id, precision_digits);
        self.observability
            .event("numeric.policy", format!("trace_override trace={trace_id} digits={precision_digits}"));
    }

    pub fn set_op_precision_floor(&self, op_code: u16, precision_digits: u32) {
        self.numeric_engine
            .set_op_min_precision(op_code, precision_digits);
        self.observability
            .event("numeric.policy", format!("op_floor op={op_code} digits={precision_digits}"));
    }

    pub fn set_precision_hard_limit(&self, hard_op_limit: u32) {
        self.numeric_engine.set_hard_op_limit(hard_op_limit);
        self.observability
            .event("numeric.policy", format!("hard_limit ops={hard_op_limit}"));
    }

    pub fn create_native_session(
        &self,
        compiled: &CompiledTrace,
        timestamp_base: u64,
    ) -> Result<SessionHandle, KernelError> {
        let plans = self.build_container_plans(compiled, timestamp_base)?;
        self.abi
            .session_create(&plans)
            .map_err(|e| KernelError::Abi(e.to_string()))
    }

    pub fn step_native_session(
        &self,
        handle: SessionHandle,
        global_op: u8,
        global_param: u8,
        use_kernel_shift: bool,
        shift: KernelShiftConfig,
    ) -> Result<Vec<crate::kernel::abi::ContainerStepResult>, KernelError> {
        self.abi
            .session_step(handle, global_op, global_param, use_kernel_shift, &shift)
            .map_err(|e| KernelError::Abi(e.to_string()))?;
        self.abi
            .session_snapshot(handle)
            .map_err(|e| KernelError::Abi(e.to_string()))
    }

    pub fn destroy_native_session(&self, handle: SessionHandle) -> Result<(), KernelError> {
        self.abi
            .session_destroy(handle)
            .map_err(|e| KernelError::Abi(e.to_string()))
    }

    fn build_container_plans(
        &self,
        compiled: &CompiledTrace,
        ts_base: u64,
    ) -> Result<Vec<ContainerPlanRequest>, KernelError> {
        let mut container_plans: Vec<ContainerPlanRequest> = Vec::new();
        let mut container_index: HashMap<u16, usize> = HashMap::new();

        for (idx, plan) in compiled.plans.iter().enumerate() {
            let contract_ok = self
                .abi
                .operation_contract_ok(
                    plan.transition.op_code,
                    plan.transition.state,
                    plan.transition.param,
                )
                .map_err(|e| KernelError::Abi(e.to_string()))?;

            if !contract_ok {
                self.observability.increment("abi.contract_rejected", 1);
                return Err(KernelError::Abi(format!(
                    "operation contract rejected at plan index {idx} for op_code {}",
                    plan.transition.op_code
                )));
            }

            let pos = container_index.get(&plan.container_id).copied();
            let plan_idx = match pos {
                Some(existing) => existing,
                None => {
                    let next = container_plans.len();
                    container_index.insert(plan.container_id, next);
                    container_plans.push(ContainerPlanRequest {
                        container_id: plan.container_id,
                        state: plan.transition.state,
                        prev_state: plan.transition.state,
                        shift_k: plan.transition.shift_k,
                        timestamp: ts_base + idx as u64,
                        operations: Vec::new(),
                    });
                    next
                }
            };

            container_plans[plan_idx].operations.push(PlanOperation {
                op_code: plan.transition.op_code,
                op_param: plan.transition.param,
                op_active: true,
            });
        }

        Ok(container_plans)
    }

    fn persist_view_cursor_checkpoint(&self) {
        if let Ok(checkpoint) = self.view_engine.export_cursor_checkpoint() {
            if let Err(err) = self
                .temporal_memory
                .storage_manager()
                .save_view_cursor_checkpoint(&checkpoint)
            {
                self.observability
                    .event("recovery.cursor.persist", format!("ok=false error={err}"));
            }
        }
    }
}

fn transpose(input: &DenseMatrix) -> DenseMatrix {
    let mut out = DenseMatrix {
        rows: input.cols,
        cols: input.rows,
        mode: input.mode,
        data: vec![ApScalar::zero_for(input.mode); input.rows * input.cols],
    };
    for r in 0..input.rows {
        for c in 0..input.cols {
            out.data[c * out.cols + r] = input.data[r * input.cols + c].clone();
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kernel::abi::{
        AbiError, AbiVersion, BatchTransitionRequest, BatchTransitionResult, CayleyTableBuffer,
        CayleyTableMode, ContainerPlanRequest, ContainerStepRequest, ContainerStepResult,
        ExtendedInitRequest, KernelShiftConfig, ProfilePlanEntry, RuntimeProblemProfile,
        SessionHandle, SessionTemporalState, TransitionApi, TransitionRequest, TransitionResult,
    };
    use crate::kernel::compiler::{BasicBlock, Instruction, Program};
    use parking_lot::RwLock;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::Arc;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[derive(Default)]
    struct MockTransitionApi {
        sessions: RwLock<HashMap<u64, Vec<ContainerStepResult>>>,
        handle_seq: AtomicU64,
    }

    impl MockTransitionApi {
        fn advance_state(
            &self,
            state: u8,
            operations: &[(u16, u8, bool)],
            global_op: u8,
            global_param: u8,
            kernel_shift: Option<&KernelShiftConfig>,
        ) -> u8 {
            let mut next = state;
            for (op_code, op_param, active) in operations {
                if *active {
                    next = next
                        .wrapping_add(*op_code as u8)
                        .wrapping_add(*op_param)
                        .wrapping_add(global_op)
                        .wrapping_add(global_param);
                }
            }
            if let Some(shift) = kernel_shift {
                next = next
                    .wrapping_add(shift.shift_mode)
                    .wrapping_add(shift.shift_seed)
                    .wrapping_add(u8::from(shift.enable_local_ops));
            }
            next
        }
    }

    impl TransitionApi for MockTransitionApi {
        fn abi_version(&self) -> AbiVersion {
            AbiVersion { major: 1, minor: 0 }
        }

        fn transition_single(&self, req: &TransitionRequest) -> Result<TransitionResult, AbiError> {
            Ok(TransitionResult {
                new_state: req
                    .state
                    .wrapping_add(req.op_code as u8)
                    .wrapping_add(req.param)
                    .wrapping_add(req.shift_k),
            })
        }

        fn transition_batch(&self, req: &BatchTransitionRequest) -> Result<BatchTransitionResult, AbiError> {
            let entries = req
                .entries
                .iter()
                .map(|entry| self.transition_single(entry))
                .collect::<Result<Vec<_>, _>>()?;
            Ok(BatchTransitionResult { entries })
        }

        fn operation_contract_ok(&self, _op_code: u16, _state: u8, _param: u8) -> Result<bool, AbiError> {
            Ok(true)
        }

        fn global_operation_contract_ok(&self, global_op: u8, _global_param: u8) -> Result<bool, AbiError> {
            Ok(global_op <= 3)
        }

        fn container_timestep(
            &self,
            containers: &[ContainerStepRequest],
            global_op: u8,
            global_param: u8,
        ) -> Result<Vec<ContainerStepResult>, AbiError> {
            Ok(containers
                .iter()
                .map(|container| ContainerStepResult {
                    state: self.advance_state(
                        container.state,
                        &[(container.op_code, container.op_param, container.op_active)],
                        global_op,
                        global_param,
                        None,
                    ),
                    prev_state: container.state,
                    shift_k: container.shift_k,
                    timestamp: container.timestamp,
                })
                .collect())
        }

        fn container_timestep_with_kernel(
            &self,
            containers: &[ContainerStepRequest],
            global_op: u8,
            global_param: u8,
            shift: &KernelShiftConfig,
        ) -> Result<Vec<ContainerStepResult>, AbiError> {
            Ok(containers
                .iter()
                .map(|container| ContainerStepResult {
                    state: self.advance_state(
                        container.state,
                        &[(container.op_code, container.op_param, container.op_active)],
                        global_op,
                        global_param,
                        Some(shift),
                    ),
                    prev_state: container.state,
                    shift_k: container.shift_k,
                    timestamp: container.timestamp,
                })
                .collect())
        }

        fn container_plan_timestep(
            &self,
            plans: &[ContainerPlanRequest],
            global_op: u8,
            global_param: u8,
        ) -> Result<Vec<ContainerStepResult>, AbiError> {
            Ok(plans
                .iter()
                .map(|plan| {
                    let operations = plan
                        .operations
                        .iter()
                        .map(|op| (op.op_code, op.op_param, op.op_active))
                        .collect::<Vec<_>>();
                    ContainerStepResult {
                        state: self.advance_state(plan.state, &operations, global_op, global_param, None),
                        prev_state: plan.state,
                        shift_k: plan.shift_k,
                        timestamp: plan.timestamp,
                    }
                })
                .collect())
        }

        fn container_plan_timestep_with_kernel(
            &self,
            plans: &[ContainerPlanRequest],
            global_op: u8,
            global_param: u8,
            shift: &KernelShiftConfig,
        ) -> Result<Vec<ContainerStepResult>, AbiError> {
            Ok(plans
                .iter()
                .map(|plan| {
                    let operations = plan
                        .operations
                        .iter()
                        .map(|op| (op.op_code, op.op_param, op.op_active))
                        .collect::<Vec<_>>();
                    ContainerStepResult {
                        state: self.advance_state(plan.state, &operations, global_op, global_param, Some(shift)),
                        prev_state: plan.state,
                        shift_k: plan.shift_k,
                        timestamp: plan.timestamp,
                    }
                })
                .collect())
        }

        fn container_plan_timestep_buffer(
            &self,
            plans: &[ContainerPlanRequest],
            global_op: u8,
            global_param: u8,
            use_kernel_shift: bool,
            shift: &KernelShiftConfig,
        ) -> Result<Vec<ContainerStepResult>, AbiError> {
            if use_kernel_shift {
                self.container_plan_timestep_with_kernel(plans, global_op, global_param, shift)
            } else {
                self.container_plan_timestep(plans, global_op, global_param)
            }
        }

        fn session_create(&self, plans: &[ContainerPlanRequest]) -> Result<SessionHandle, AbiError> {
            let handle = self.handle_seq.fetch_add(1, Ordering::SeqCst).max(1);
            let initial = plans
                .iter()
                .map(|plan| ContainerStepResult {
                    state: plan.state,
                    prev_state: plan.prev_state,
                    shift_k: plan.shift_k,
                    timestamp: plan.timestamp,
                })
                .collect::<Vec<_>>();
            self.sessions.write().insert(handle, initial);
            Ok(SessionHandle(handle))
        }

        fn session_step(
            &self,
            handle: SessionHandle,
            global_op: u8,
            global_param: u8,
            use_kernel_shift: bool,
            shift: &KernelShiftConfig,
        ) -> Result<(), AbiError> {
            let mut sessions = self.sessions.write();
            let Some(entries) = sessions.get_mut(&handle.0) else {
                return Err(AbiError::InvalidTransition("unknown mock session handle".to_string()));
            };

            for entry in entries.iter_mut() {
                entry.prev_state = entry.state;
                entry.state = self.advance_state(
                    entry.state,
                    &[(0, 0, true)],
                    global_op,
                    global_param,
                    if use_kernel_shift { Some(shift) } else { None },
                );
                entry.timestamp = entry.timestamp.saturating_add(1);
            }
            Ok(())
        }

        fn session_snapshot(&self, handle: SessionHandle) -> Result<Vec<ContainerStepResult>, AbiError> {
            let sessions = self.sessions.read();
            sessions
                .get(&handle.0)
                .cloned()
                .ok_or_else(|| AbiError::InvalidTransition("unknown mock session handle".to_string()))
        }

        fn session_destroy(&self, handle: SessionHandle) -> Result<(), AbiError> {
            self.sessions.write().remove(&handle.0);
            Ok(())
        }

        fn runtime_profile_contract_ok(&self, _profile: RuntimeProblemProfile) -> Result<bool, AbiError> {
            Ok(true)
        }

        fn generate_profile_operation_plan(
            &self,
            profile: RuntimeProblemProfile,
            base_param: u8,
        ) -> Result<Vec<ProfilePlanEntry>, AbiError> {
            let op_code = match profile {
                RuntimeProblemProfile::General => 0,
                RuntimeProblemProfile::LinearAlgebra => 1,
                RuntimeProblemProfile::SignalDynamics => 2,
                RuntimeProblemProfile::Trigonometric => 3,
                RuntimeProblemProfile::ShiftHeavy => 4,
            };
            Ok(vec![ProfilePlanEntry {
                op_code,
                op_param: base_param,
                op_active: true,
            }])
        }

        fn initialize_extended_container_plan(
            &self,
            req: &ExtendedInitRequest,
        ) -> Result<Vec<ContainerPlanRequest>, AbiError> {
            let plan = self.generate_profile_operation_plan(req.profile, req.base_param)?;
            Ok((0..req.count)
                .map(|i| ContainerPlanRequest {
                    container_id: i as u16,
                    state: (i as u8).wrapping_add(req.shift_k),
                    prev_state: (i as u8).wrapping_add(req.shift_k),
                    shift_k: req.shift_k,
                    timestamp: req.timestamp,
                    operations: plan
                        .iter()
                        .take(req.op_stride.max(1))
                        .map(|p| crate::kernel::abi::PlanOperation {
                            op_code: p.op_code,
                            op_param: p.op_param,
                            op_active: p.op_active,
                        })
                        .collect(),
                })
                .collect())
        }

        fn session_query_state_at_or_before(
            &self,
            handle: SessionHandle,
            _query_t: u64,
        ) -> Result<Vec<SessionTemporalState>, AbiError> {
            let entries = self.session_snapshot(handle)?;
            Ok(entries
                .into_iter()
                .map(|e| SessionTemporalState {
                    state: e.state,
                    shift_k: e.shift_k,
                })
                .collect())
        }

        fn generate_cayley_table_buffer(
            &self,
            mode: CayleyTableMode,
            _depth: i32,
            _shift_k: u8,
            max_cells: usize,
        ) -> Result<CayleyTableBuffer, AbiError> {
            let (rows, cols) = match mode {
                CayleyTableMode::Extended256 => (256usize, 256usize),
                CayleyTableMode::FullShift2048 => (2048usize, 2048usize),
            };
            let required = rows * cols;
            if max_cells < required {
                return Err(AbiError::InvalidTransition("max_cells too small".to_string()));
            }
            let mut values = vec![0i32; required];
            for (idx, slot) in values.iter_mut().enumerate() {
                *slot = idx as i32;
            }
            Ok(CayleyTableBuffer { rows, cols, values })
        }

        fn pack_bits4x2_to_u8(&self, bits: [u8; 8]) -> Result<u8, AbiError> {
            let mut packed = 0u8;
            for (i, bit) in bits.iter().enumerate() {
                packed |= (bit & 1) << i;
            }
            Ok(packed)
        }

        fn unpack_u8_to_bits4x2(&self, packed: u8) -> Result<[u8; 8], AbiError> {
            let mut bits = [0u8; 8];
            for i in 0..8 {
                bits[i] = (packed >> i) & 1;
            }
            Ok(bits)
        }
    }

    fn test_kernel() -> KernelCore {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock drift")
            .as_nanos();
        let mut cfg = KernelCoreConfig::default();
        cfg.storage_dir = std::env::temp_dir().join(format!("ifay_kernel_test_{nonce}"));
        let abi: Arc<dyn TransitionApi> = Arc::new(MockTransitionApi::default());
        KernelCore::bootstrap_with_api(cfg, abi).expect("kernel bootstrap failed")
    }

    fn sample_program() -> Program {
        Program {
            entry_block: 0,
            blocks: vec![BasicBlock {
                id: 0,
                instructions: vec![
                    Instruction::ContainerOp {
                        container_id: 10,
                        state: 3,
                        op_code: 0,
                        param: 0,
                        shift_k: 0,
                    },
                    Instruction::ContainerOp {
                        container_id: 10,
                        state: 3,
                        op_code: 0,
                        param: 0,
                        shift_k: 0,
                    },
                    Instruction::ContainerOp {
                        container_id: 20,
                        state: 5,
                        op_code: 0,
                        param: 0,
                        shift_k: 0,
                    },
                    Instruction::Return,
                ],
            }],
        }
    }

    fn state_map_for_run(kernel: &KernelCore) -> HashMap<u16, u8> {
        let tiers = kernel
            .control_plane()
            .memory_tiers(256)
            .expect("memory tiers failed");
        let mut states = HashMap::new();
        for event in tiers.hot {
            states.insert(event.container_id, event.new_state);
        }
        states
    }

    #[test]
    #[ignore = "run manually: core integration path can stall in shared Windows CI shell"]
    fn parity_core_vs_direct_plan_path() {
        let kernel = test_kernel();
        let program = sample_program();

        let mut ctx = HashMap::new();
        ctx.insert("pid".to_string(), 1);
        ctx.insert("timestamp".to_string(), 100);
        ctx.insert("global_op".to_string(), 1);
        ctx.insert("global_param".to_string(), 2);
        ctx.insert("use_kernel_shift".to_string(), 0);
        ctx.insert("use_shared_buffer".to_string(), 0);

        let compiled = kernel
            .compiler
            .lower(9001, &program, &ctx)
            .expect("compile failed");
        let plans = kernel
            .build_container_plans(&compiled, 100)
            .expect("build plans failed");

        let direct = kernel
            .abi
            .container_plan_timestep(&plans, 1, 2)
            .expect("direct plan timestep failed");

        kernel
            .run_program(9001, &program, &ctx)
            .expect("kernel run failed");

        let observed = state_map_for_run(&kernel);
        for (plan, result) in plans.iter().zip(direct.iter()) {
            assert_eq!(
                observed.get(&plan.container_id).copied(),
                Some(result.state),
                "container {} state mismatch",
                plan.container_id
            );
        }
    }

    #[test]
    #[ignore = "run manually: core integration path can stall in shared Windows CI shell"]
    fn parity_shared_buffer_kernel_shift_and_session_lifecycle() {
        let kernel = test_kernel();
        let program = sample_program();

        let mut ctx = HashMap::new();
        ctx.insert("pid".to_string(), 2);
        ctx.insert("timestamp".to_string(), 200);
        ctx.insert("global_op".to_string(), 2);
        ctx.insert("global_param".to_string(), 1);
        ctx.insert("use_kernel_shift".to_string(), 1);
        ctx.insert("enable_local_ops".to_string(), 1);
        ctx.insert("shift_mode".to_string(), 2);
        ctx.insert("shift_seed".to_string(), 7);
        ctx.insert("use_shared_buffer".to_string(), 1);

        let compiled = kernel
            .compiler
            .lower(9002, &program, &ctx)
            .expect("compile failed");
        let plans = kernel
            .build_container_plans(&compiled, 200)
            .expect("build plans failed");

        let shift = KernelShiftConfig {
            enable_local_ops: true,
            shift_mode: 2,
            shift_seed: 7,
        };

        let direct = kernel
            .abi
            .container_plan_timestep_buffer(&plans, 2, 1, true, &shift)
            .expect("direct buffer timestep failed");

        kernel
            .run_program(9002, &program, &ctx)
            .expect("kernel run failed");

        let observed = state_map_for_run(&kernel);
        for (plan, result) in plans.iter().zip(direct.iter()) {
            assert_eq!(
                observed.get(&plan.container_id).copied(),
                Some(result.state),
                "container {} state mismatch",
                plan.container_id
            );
        }

        let session = kernel
            .create_native_session(&compiled, 200)
            .expect("session create failed");
        let snapshot = kernel
            .step_native_session(session, 2, 1, true, shift)
            .expect("session step failed");
        assert_eq!(snapshot.len(), plans.len());
        kernel
            .destroy_native_session(session)
            .expect("session destroy failed");
    }

    #[test]
    #[ignore = "run manually: core integration path can stall in shared Windows CI shell"]
    fn large_stream_bootstrap_recovery_uses_cursor_and_matches_state() {
        let kernel = test_kernel();
        let mut events = Vec::new();
        for i in 0..64_u64 {
            events.push(TemporalEvent {
                timestamp: i,
                pid: (i % 5) as u64,
                container_id: (i % 64) as u16,
                op_code: (i % 8) as u16,
                param: 0,
                shift_k: 0,
                old_state: (i % 255) as u8,
                new_state: ((i + 1) % 255) as u8,
                view_id: (i % 7) as u32,
                lifted_numeric: false,
                metadata: HashMap::new(),
            });
        }

        for event in &events {
            kernel
                .temporal_memory
                .record_event(event.clone())
                .expect("record event");
        }
        kernel.view_engine.rebuild(&events);
        kernel.persist_view_cursor_checkpoint();

        let expected = kernel.materialized_views().relational.by_view;

        let storage = kernel.temporal_memory.storage_manager();
        let cursor = storage
            .load_view_cursor_checkpoint()
            .expect("load cursor checkpoint")
            .expect("cursor checkpoint must exist");
        let tail = storage
            .events_since(cursor.upto_timestamp)
            .expect("load tail events");

        let recovered_views = {
            let engine = ViewEngine::new();
            engine
                .restore_from_cursor_checkpoint(&cursor)
                .expect("restore from cursor checkpoint");
            engine.apply_events(&tail);
            engine.snapshot().relational.by_view
        };

        let observed = recovered_views;
        assert_eq!(expected, observed);
    }

    #[test]
    #[ignore = "run manually: core integration path can stall in shared Windows CI shell"]
    fn smoke_boot_run_checkpoint_restart_replay_verify() {
        let kernel = test_kernel();
        let program = sample_program();

        let mut ctx = HashMap::new();
        ctx.insert("pid".to_string(), 7);
        ctx.insert("timestamp".to_string(), 500);
        ctx.insert("view_id".to_string(), 11);
        ctx.insert("global_op".to_string(), 1);
        ctx.insert("global_param".to_string(), 1);

        kernel
            .run_program(777, &program, &ctx)
            .expect("initial run should succeed");
        kernel
            .checkpoint_memory(999)
            .expect("checkpoint should succeed");

        let expected_state = kernel
            .reconstruct_state()
            .expect("state reconstruct should succeed");
        let expected_views = kernel.materialized_views().relational.by_view;

        let restart_cfg = kernel.config.clone();
        drop(kernel);

        let restarted = KernelCore::bootstrap_with_api(
            restart_cfg,
            Arc::new(MockTransitionApi::default()),
        )
        .expect("restart bootstrap should succeed");

        let replay_state = restarted
            .reconstruct_state()
            .expect("replay reconstruct should succeed");
        let replay_views = restarted.materialized_views().relational.by_view;

        assert_eq!(expected_state, replay_state, "replayed state should match");
        assert_eq!(expected_views, replay_views, "replayed views should match");
    }
}
