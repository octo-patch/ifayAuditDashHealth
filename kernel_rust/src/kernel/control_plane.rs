use crate::kernel::memory::{TemporalMemorySpace, VirtualMemoryManager};
use crate::kernel::compiler::{KernelCompiler, TraceCacheStats};
use crate::kernel::host::{HostProcessInfo, HostSnapshot, HostManager};
use crate::kernel::abi::TransitionApi;
use crate::kernel::core::{
    CayleyGenerationState, GlobalOperationInvocation, GlobalOperationState, PlannerDecisionState,
    TemporalQueryState,
};
use crate::kernel::numeric::NumericEngine;
use crate::kernel::observability::{Observability, ObservabilitySnapshot};
use crate::kernel::process::{Process, ProcessManager};
use crate::kernel::scheduler::{Job, Scheduler, SchedulingPolicy};
use crate::kernel::security::{ProcessSecurityContext, SecurityManager, SyscallPolicy};
use crate::kernel::storage::TemporalEvent;
use crate::kernel::views::{MaterializedViews, ViewEngine};
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunbookThresholdConfig {
    pub backend_error_threshold: u64,
    pub denied_threshold: u64,
    pub execution_latency_ns_threshold: u128,
}

impl Default for RunbookThresholdConfig {
    fn default() -> Self {
        Self {
            backend_error_threshold: 10,
            denied_threshold: 25,
            execution_latency_ns_threshold: 150_000_000,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ControlPlaneStatus {
    pub runtime_name: String,
    pub process_count: usize,
    pub pending_jobs: usize,
    pub observability: ObservabilitySnapshot,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryTierSnapshot {
    pub hot: Vec<TemporalEvent>,
    pub warm: Vec<TemporalEvent>,
    pub cold_total: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeHealthPanel {
    pub runtime_name: String,
    pub abi_version: String,
    pub process_count: usize,
    pub pending_jobs: usize,
    pub module_registry: Vec<String>,
    pub observability: ObservabilitySnapshot,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SchedulerPanel {
    pub policy: SchedulingPolicy,
    pub pending_jobs: usize,
    pub queued_jobs: Vec<Job>,
    pub dispatch_count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SecuritySyscallPanel {
    pub process_contexts: Vec<ProcessSecurityContext>,
    pub syscall_policies: HashMap<String, SyscallPolicy>,
    pub syscall_total: u64,
    pub syscall_success: u64,
    pub syscall_denied: u64,
    pub syscall_unhandled: u64,
    pub syscall_backend_error: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AbiExecutionPanel {
    pub abi_version: String,
    pub total_transitions: u64,
    pub kernel_shift_runs: u64,
    pub non_kernel_runs: u64,
    pub contract_rejected: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompilerPanel {
    pub trace_cache: TraceCacheStats,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NumericPanel {
    pub mode: String,
    pub precision_digits: u32,
    pub max_precision_digits: u32,
    pub hard_op_limit: u32,
    pub tile_size: usize,
    pub lift_calls: u64,
    pub matmul_calls: u64,
    pub last_matmul_ns: u128,
    pub last_effective_precision: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecoveryPanel {
    pub latest_checkpoint_ts: Option<u64>,
    pub reconstructed_state_size: usize,
    pub cold_event_count: usize,
    pub latest_view_cursor_ts: Option<u64>,
    pub latest_compaction_ts: Option<u64>,
    pub compaction_after_events: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditPanel {
    pub recent_obs_events: Vec<crate::kernel::observability::ObsEvent>,
    pub recent_temporal_events: Vec<TemporalEvent>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ControlPlaneAggregateSnapshot {
    pub runtime: RuntimeHealthPanel,
    pub scheduler: SchedulerPanel,
    pub security_syscalls: SecuritySyscallPanel,
    pub abi_execution: AbiExecutionPanel,
    pub compiler: CompilerPanel,
    pub numeric: NumericPanel,
    pub recovery: RecoveryPanel,
    pub audit: AuditPanel,
    pub memory_tiers: MemoryTierSnapshot,
    pub virtual_memory: VirtualMemoryPanel,
    pub host: HostInteractionPanel,
    pub runbook_thresholds: RunbookThresholdPanel,
    pub global_operations: GlobalOperationsPanel,
    pub planner: PlannerPanel,
    pub temporal_query: TemporalQueryPanel,
    pub cayley: CayleyPanel,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HostInteractionPanel {
    pub snapshot: HostSnapshot,
    pub sample_processes: Vec<HostProcessInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VirtualMemoryPanel {
    pub mapped_region_count: usize,
    pub mapped_total_bytes: usize,
    pub mapped_unowned_bytes: usize,
    pub mapped_bytes_per_container: HashMap<u16, usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunbookThresholdPanel {
    pub backend_error_threshold: u64,
    pub denied_threshold: u64,
    pub execution_latency_ns_threshold: u128,
    pub backend_error_current: u64,
    pub denied_current: u64,
    pub execution_latency_ns_current: u128,
    pub backend_error_alert: bool,
    pub denied_alert: bool,
    pub execution_latency_alert: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlobalOperationsPanel {
    pub default_op: String,
    pub default_param: u8,
    pub pending_once: Option<(String, u8)>,
    pub history: Vec<GlobalOperationInvocation>,
    pub total_applied: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlannerPanel {
    pub planner_enabled: bool,
    pub last_profile: Option<u8>,
    pub last_plan_len: usize,
    pub total_plans_generated: u64,
    pub total_extended_inits: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TemporalQueryPanel {
    pub temporal_query_enabled: bool,
    pub total_queries: u64,
    pub last_query_ts: Option<u64>,
    pub last_result_size: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CayleyPanel {
    pub cayley_enabled: bool,
    pub total_generations: u64,
    pub last_mode: Option<u8>,
    pub last_rows: usize,
    pub last_cols: usize,
    pub last_duration_ms: u128,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ControlPlaneDiffSnapshot {
    pub changed_panels: Vec<String>,
    pub counter_deltas: HashMap<String, i64>,
    pub previous_event_count: usize,
    pub current_event_count: usize,
}

#[derive(Clone)]
pub struct ControlPlane {
    runtime_name: String,
    process_manager: ProcessManager,
    scheduler: Scheduler,
    security: SecurityManager,
    observability: Observability,
    temporal_memory: TemporalMemorySpace,
    virtual_memory: VirtualMemoryManager,
    view_engine: ViewEngine,
    compiler: KernelCompiler,
    abi: Arc<dyn TransitionApi>,
    numeric_engine: NumericEngine,
    host: HostManager,
    global_ops_state: Arc<RwLock<GlobalOperationState>>,
    planner_state: Arc<RwLock<PlannerDecisionState>>,
    temporal_query_state: Arc<RwLock<TemporalQueryState>>,
    cayley_state: Arc<RwLock<CayleyGenerationState>>,
    previous_aggregate: Arc<RwLock<Option<ControlPlaneAggregateSnapshot>>>,
    runbook_thresholds: RunbookThresholdConfig,
}

impl ControlPlane {
    pub fn new(
        runtime_name: impl Into<String>,
        process_manager: ProcessManager,
        scheduler: Scheduler,
        security: SecurityManager,
        observability: Observability,
        temporal_memory: TemporalMemorySpace,
        virtual_memory: VirtualMemoryManager,
        view_engine: ViewEngine,
        compiler: KernelCompiler,
        abi: Arc<dyn TransitionApi>,
        numeric_engine: NumericEngine,
        host: HostManager,
        runbook_thresholds: RunbookThresholdConfig,
        global_ops_state: Arc<RwLock<GlobalOperationState>>,
        planner_state: Arc<RwLock<PlannerDecisionState>>,
        temporal_query_state: Arc<RwLock<TemporalQueryState>>,
        cayley_state: Arc<RwLock<CayleyGenerationState>>,
    ) -> Self {
        Self {
            runtime_name: runtime_name.into(),
            process_manager,
            scheduler,
            security,
            observability,
            temporal_memory,
            virtual_memory,
            view_engine,
            compiler,
            abi,
            numeric_engine,
            host,
            global_ops_state,
            planner_state,
            temporal_query_state,
            cayley_state,
            previous_aggregate: Arc::new(RwLock::new(None)),
            runbook_thresholds,
        }
    }

    pub fn status(&self) -> ControlPlaneStatus {
        ControlPlaneStatus {
            runtime_name: self.runtime_name.clone(),
            process_count: self.process_manager.list().len(),
            pending_jobs: self.scheduler.pending_jobs(),
            observability: self.observability.snapshot(),
        }
    }

    pub fn reload_policy_defaults(&self) {
        self.security.load_default_policy();
        self.observability.event("control.policy", "default policy reloaded");
    }

    pub fn set_scheduler_policy(&self, policy: SchedulingPolicy) {
        self.scheduler.set_policy(policy);
        self.observability
            .event("control.scheduler", format!("policy set to {policy:?}"));
    }

    pub fn list_processes(&self) -> Vec<Process> {
        self.process_manager.list()
    }

    pub fn memory_tiers(&self, limit: usize) -> Result<MemoryTierSnapshot, String> {
        let hot = self.temporal_memory.hot_recent(limit);
        let warm = self.temporal_memory.warm_recent(limit);
        let cold_total = self
            .temporal_memory
            .cold_count()
            .map_err(|e| e.to_string())?;

        Ok(MemoryTierSnapshot {
            hot,
            warm,
            cold_total,
        })
    }

    pub fn replay_window(&self, from_ts: u64, to_ts: u64) -> Result<Vec<TemporalEvent>, String> {
        self.temporal_memory
            .replay_window(from_ts, to_ts)
            .map_err(|e| e.to_string())
    }

    pub fn trigger_checkpoint(&self, timestamp: u64) -> Result<(), String> {
        self.temporal_memory
            .checkpoint(timestamp)
            .map_err(|e| e.to_string())?;
        self.observability
            .event("control.checkpoint", format!("timestamp={timestamp}"));
        Ok(())
    }

    pub fn trigger_compaction(&self) -> Result<(), String> {
        self.temporal_memory
            .compact()
            .map_err(|e| e.to_string())?;
        let events = self
            .temporal_memory
            .cold_all()
            .map_err(|e| e.to_string())?;
        self.view_engine.rebuild(&events);
        self.observability.event("control.compact", "completed");
        Ok(())
    }

    pub fn materialized_views(&self) -> MaterializedViews {
        self.view_engine.snapshot()
    }

    pub fn temporal_view_window(&self, from_ts: u64, to_ts: u64) -> Vec<TemporalEvent> {
        self.view_engine.query_temporal_window(from_ts, to_ts)
    }

    pub fn relational_view(&self, view_id: u32) -> HashMap<u16, u8> {
        self.view_engine.query_relational_view(view_id)
    }

    pub fn causal_successors(&self, pid: u64, container_id: u16, from_ts: u64) -> Vec<u64> {
        self.view_engine.causal_successors(pid, container_id, from_ts)
    }

    pub fn runtime_health_panel(&self) -> RuntimeHealthPanel {
        let version = self.abi.abi_version();
        RuntimeHealthPanel {
            runtime_name: self.runtime_name.clone(),
            abi_version: format!("{}.{}", version.major, version.minor),
            process_count: self.process_manager.list().len(),
            pending_jobs: self.scheduler.pending_jobs(),
            module_registry: vec![
                "kernel.core".to_string(),
                "kernel.process".to_string(),
                "kernel.scheduler".to_string(),
                "kernel.syscalls".to_string(),
                "kernel.security".to_string(),
                "kernel.memory".to_string(),
                "kernel.storage".to_string(),
                "kernel.views".to_string(),
                "kernel.compiler".to_string(),
                "kernel.numeric".to_string(),
                "kernel.abi".to_string(),
            ],
            observability: self.observability.snapshot(),
        }
    }

    pub fn scheduler_panel(&self, limit: usize) -> SchedulerPanel {
        let snapshot = self.observability.snapshot();
        SchedulerPanel {
            policy: self.scheduler.current_policy(),
            pending_jobs: self.scheduler.pending_jobs(),
            queued_jobs: self.scheduler.queued_jobs(limit),
            dispatch_count: *snapshot.counters.get("scheduler.dispatch").unwrap_or(&0),
        }
    }

    pub fn security_syscall_panel(&self) -> SecuritySyscallPanel {
        let snapshot = self.observability.snapshot();
        SecuritySyscallPanel {
            process_contexts: self.security.list_process_contexts(),
            syscall_policies: self.security.list_syscall_policies(),
            syscall_total: *snapshot.counters.get("syscalls.total").unwrap_or(&0),
            syscall_success: *snapshot.counters.get("syscalls.success").unwrap_or(&0),
            syscall_denied: *snapshot.counters.get("syscalls.denied").unwrap_or(&0),
            syscall_unhandled: *snapshot.counters.get("syscalls.unhandled").unwrap_or(&0),
            syscall_backend_error: *snapshot.counters.get("syscalls.backend_error").unwrap_or(&0),
        }
    }

    pub fn abi_execution_panel(&self) -> AbiExecutionPanel {
        let version = self.abi.abi_version();
        let snapshot = self.observability.snapshot();
        AbiExecutionPanel {
            abi_version: format!("{}.{}", version.major, version.minor),
            total_transitions: *snapshot.counters.get("abi.transitions").unwrap_or(&0),
            kernel_shift_runs: *snapshot.counters.get("abi.kernel_shift_runs").unwrap_or(&0),
            non_kernel_runs: *snapshot.counters.get("abi.non_kernel_runs").unwrap_or(&0),
            contract_rejected: *snapshot.counters.get("abi.contract_rejected").unwrap_or(&0),
        }
    }

    pub fn compiler_panel(&self) -> CompilerPanel {
        CompilerPanel {
            trace_cache: self.compiler.stats(),
        }
    }

    pub fn numeric_panel(&self) -> NumericPanel {
        let snapshot = self.observability.snapshot();
        let policy = self.numeric_engine.precision_policy_snapshot();
        NumericPanel {
            mode: format!("{:?}", self.numeric_engine.mode()),
            precision_digits: self.numeric_engine.precision_digits(),
            max_precision_digits: policy.max_precision_digits,
            hard_op_limit: policy.hard_op_limit,
            tile_size: self.numeric_engine.tile_size(),
            lift_calls: *snapshot.counters.get("numeric.lift_calls").unwrap_or(&0),
            matmul_calls: *snapshot.counters.get("numeric.matmul_calls").unwrap_or(&0),
            last_matmul_ns: *snapshot.timings_ns.get("numeric.matmul").unwrap_or(&0),
            last_effective_precision: policy.last_effective_precision,
        }
    }

    pub fn recovery_panel(&self) -> Result<RecoveryPanel, String> {
        let storage = self.temporal_memory.storage_manager();
        let latest_checkpoint_ts = self
            .temporal_memory
            .storage_manager()
            .latest_checkpoint()
            .map_err(|e| e.to_string())?
            .map(|cp| cp.timestamp);
        let latest_view_cursor_ts = storage
            .load_view_cursor_checkpoint()
            .map_err(|e| e.to_string())?
            .map(|cp| cp.upto_timestamp);
        let latest_compaction = storage
            .latest_compaction_metadata()
            .map_err(|e| e.to_string())?;
        let reconstructed_state_size = self
            .temporal_memory
            .replay_reconstruct()
            .map_err(|e| e.to_string())?
            .len();
        let cold_event_count = self.temporal_memory.cold_count().map_err(|e| e.to_string())?;

        Ok(RecoveryPanel {
            latest_checkpoint_ts,
            reconstructed_state_size,
            cold_event_count,
            latest_view_cursor_ts,
            latest_compaction_ts: latest_compaction.as_ref().map(|m| m.last_compacted_ts),
            compaction_after_events: latest_compaction.map(|m| m.after_events),
        })
    }

    pub fn runbook_threshold_panel(&self) -> RunbookThresholdPanel {
        let snapshot = self.observability.snapshot();
        let backend_error_current = *snapshot.counters.get("syscalls.backend_error").unwrap_or(&0);
        let denied_current = *snapshot.counters.get("syscalls.denied").unwrap_or(&0);
        let execution_latency_ns_current = *snapshot.timings_ns.get("numeric.matmul").unwrap_or(&0);

        let backend_error_threshold = self.runbook_thresholds.backend_error_threshold;
        let denied_threshold = self.runbook_thresholds.denied_threshold;
        let execution_latency_ns_threshold = self.runbook_thresholds.execution_latency_ns_threshold;

        RunbookThresholdPanel {
            backend_error_threshold,
            denied_threshold,
            execution_latency_ns_threshold,
            backend_error_current,
            denied_current,
            execution_latency_ns_current,
            backend_error_alert: backend_error_current >= backend_error_threshold,
            denied_alert: denied_current >= denied_threshold,
            execution_latency_alert: execution_latency_ns_current >= execution_latency_ns_threshold,
        }
    }

    pub fn global_operations_panel(&self) -> GlobalOperationsPanel {
        let state = self.global_ops_state.read().clone();
        GlobalOperationsPanel {
            default_op: state.default_op.as_str().to_string(),
            default_param: state.default_param,
            pending_once: state
                .pending_once
                .map(|(op, param)| (op.as_str().to_string(), param)),
            history: state.history.iter().cloned().rev().take(64).collect::<Vec<_>>().into_iter().rev().collect(),
            total_applied: state.history.len() as u64,
        }
    }

    pub fn planner_panel(&self) -> PlannerPanel {
        let state = self.planner_state.read();
        PlannerPanel {
            planner_enabled: state.planner_enabled,
            last_profile: state.last_profile.map(|p| p.code()),
            last_plan_len: state.last_plan_len,
            total_plans_generated: state.total_plans_generated,
            total_extended_inits: state.total_extended_inits,
        }
    }

    pub fn temporal_query_panel(&self) -> TemporalQueryPanel {
        let state = self.temporal_query_state.read();
        TemporalQueryPanel {
            temporal_query_enabled: state.temporal_query_enabled,
            total_queries: state.total_queries,
            last_query_ts: state.last_query_ts,
            last_result_size: state.last_result_size,
        }
    }

    pub fn cayley_panel(&self) -> CayleyPanel {
        let state = self.cayley_state.read();
        CayleyPanel {
            cayley_enabled: state.cayley_enabled,
            total_generations: state.total_generations,
            last_mode: state.last_mode.map(|m| m.code()),
            last_rows: state.last_rows,
            last_cols: state.last_cols,
            last_duration_ms: state.last_duration_ms,
        }
    }

    pub fn audit_panel(&self, obs_limit: usize, event_limit: usize) -> Result<AuditPanel, String> {
        Ok(AuditPanel {
            recent_obs_events: self.observability.recent_events(obs_limit),
            recent_temporal_events: self.temporal_memory.cold_all().map_err(|e| e.to_string())?
                .into_iter()
                .rev()
                .take(event_limit)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect(),
        })
    }

    pub fn aggregate_snapshot(
        &self,
        queue_limit: usize,
        obs_limit: usize,
        event_limit: usize,
    ) -> Result<ControlPlaneAggregateSnapshot, String> {
        Ok(ControlPlaneAggregateSnapshot {
            runtime: self.runtime_health_panel(),
            scheduler: self.scheduler_panel(queue_limit),
            security_syscalls: self.security_syscall_panel(),
            abi_execution: self.abi_execution_panel(),
            compiler: self.compiler_panel(),
            numeric: self.numeric_panel(),
            recovery: self.recovery_panel()?,
            audit: self.audit_panel(obs_limit, event_limit)?,
            memory_tiers: self.memory_tiers(event_limit)?,
            virtual_memory: self.virtual_memory_panel(),
            host: self.host_panel(32, 64)?,
            runbook_thresholds: self.runbook_threshold_panel(),
            global_operations: self.global_operations_panel(),
            planner: self.planner_panel(),
            temporal_query: self.temporal_query_panel(),
            cayley: self.cayley_panel(),
        })
    }

    pub fn diff_snapshot(
        &self,
        queue_limit: usize,
        obs_limit: usize,
        event_limit: usize,
    ) -> Result<ControlPlaneDiffSnapshot, String> {
        let current = self.aggregate_snapshot(queue_limit, obs_limit, event_limit)?;
        let snapshot = self.observability.snapshot();
        let previous = self.previous_aggregate.read().clone();

        let mut changed_panels = Vec::new();
        let mut counter_deltas = HashMap::new();
        let mut previous_event_count = 0usize;

        if let Some(prev) = previous {
            previous_event_count = prev.runtime.observability.event_count;
            let curr_json = serde_json::to_value(&current).map_err(|e| e.to_string())?;
            let prev_json = serde_json::to_value(&prev).map_err(|e| e.to_string())?;

            if let (Some(curr_obj), Some(prev_obj)) = (curr_json.as_object(), prev_json.as_object()) {
                for (name, curr_value) in curr_obj {
                    let changed = prev_obj.get(name).map(|v| v != curr_value).unwrap_or(true);
                    if changed {
                        changed_panels.push(name.clone());
                    }
                }
            }

            for (key, current_value) in &snapshot.counters {
                let prev_value = prev
                    .runtime
                    .observability
                    .counters
                    .get(key)
                    .copied()
                    .unwrap_or(0);
                counter_deltas.insert(key.clone(), (*current_value as i64) - (prev_value as i64));
            }
        } else {
            changed_panels.push("all".to_string());
            for (key, current_value) in &snapshot.counters {
                counter_deltas.insert(key.clone(), *current_value as i64);
            }
        }

        *self.previous_aggregate.write() = Some(current.clone());

        Ok(ControlPlaneDiffSnapshot {
            changed_panels,
            counter_deltas,
            previous_event_count,
            current_event_count: current.runtime.observability.event_count,
        })
    }

    pub fn virtual_memory_panel(&self) -> VirtualMemoryPanel {
        VirtualMemoryPanel {
            mapped_region_count: self.virtual_memory.mapped_region_count(),
            mapped_total_bytes: self.virtual_memory.mapped_total_bytes(),
            mapped_unowned_bytes: self.virtual_memory.mapped_unowned_bytes(),
            mapped_bytes_per_container: self.virtual_memory.mapped_bytes_by_container(),
        }
    }

    pub fn host_panel(&self, process_limit: usize, action_limit: usize) -> Result<HostInteractionPanel, String> {
        let sample_processes = self.host.list_processes(0, process_limit).unwrap_or_default();
        Ok(HostInteractionPanel {
            snapshot: self.host.snapshot(action_limit),
            sample_processes,
        })
    }
}
