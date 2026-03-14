use crate::hashing::{canonical_json_string, hash_scoring_material, score_from_digest, sha256_hex};
use crate::models::{
    AccessPolicyEvaluateRequest, AccessPolicyEvaluateResponse,
    ArtifactReference, AuditChainEventView, AuditChainResponse, AuditResponse, ClinicalContext, ComplianceContext,
    CreateHiddenPanelRequest, CreateHiddenPanelResponse, DeleteHiddenPanelResponse,
    ConnectorProfileRecord, ConnectorProfilesQuery, ConnectorProfilesResponse,
    ConnectorTemplate, ConnectorTemplatesQuery, ConnectorTemplatesResponse,
    ComputeGovernanceRetentionRequest, ComputeGovernanceRetentionResponse,
    ComputeMetricSnapshotRequest, ComputeMetricSnapshotResponse, DashboardSummaryResponse,
    ComputePhase4OperationalRequest, ComputePhase4OperationalResponse,
    DecisionArtifactsResponse, DecisionDetailResponse, DecisionDetailSummary, DecisionListItem,
    DecisionRecord, DriftSignals, ExecutionMode, IntegrityCheck,
    IngestDecisionRequest, IngestDecisionResponse,
    InterventionIngestRequest,
    InterventionIngestResponse, InterventionRecord, ListDecisionsQuery, ListDecisionsResponse,
    ListHiddenPanelsQuery, ListHiddenPanelsResponse, HiddenPanelRecord,
    ListModelsQuery, ListModelsResponse, MetricSnapshotRecord, MetricSnapshotsQuery,
    MappingProfile, MappingRule, MappingTransform,
    MetricSnapshotsResponse, ModalityEnvelope, ModalityKind, ModelListItem, ModelRecord,
    ModelSource, ModelVersionItem, ModelVersionsResponse, MonthlyPerformancePoint,
    OutcomeIngestRequest,
    OutcomeIngestResponse, OutcomeRecord, ProjectionMetadata, ProvenanceContext, RawJsonPayload,
    ComputePhase3AnalyticsRequest, ComputePhase3AnalyticsResponse,
    ComputePhase6StressRequest, ComputePhase6StressResponse,
    GovernanceRetentionQuery, GovernanceRetentionResponse, GovernanceRetentionSnapshotRecord,
    Phase4OperationalQuery, Phase4OperationalResponse, Phase4OperationalSnapshotRecord,
    Phase3AnalyticsQuery, Phase3AnalyticsResponse, Phase3AnalyticsSnapshotRecord,
    Phase6StressQuery, Phase6StressResponse, Phase6StressSnapshotRecord,
    RegisterModelRequest, RegisterModelResponse, RenderedOutputMetrics, ReplayPolicy,
    RunReasoningPipelineRequest, ReasoningPipelineRunResponse, AlgebraicLawResponse,
    ReproducibilityManifest, ReproducibilityQuery, ReproducibilityResponse,
    ReplayResponse, RolloutPolicy, RolloutStage, RuntimeEvidence, RuntimeRoute, RuntimeTarget,
    ReinferenceReplayResponse, ReinferenceFieldDrift, ReinferenceTimelineStep,
    ReinferenceDataQualityWarning, ReinferenceConfidenceContext, ReinferenceReproducibilityEnvelope,
    ScoreRequest, ScoreResponse, TechnicalMetadata, UpdateRolloutRequest,
    SubgroupFairnessPoint,
    TestConnectorResponse, ValidateConnectorRequest, ValidateConnectorResponse,
    UpdateHiddenPanelRequest, UpdateHiddenPanelResponse,
    UpdateRolloutResponse, UpdateViewModeRequest, ViewMode, ViewModeChangeEvent,
    ViewModeConfigResponse, ViewModeEventsResponse,
};
use crate::storage::{append_json_line, ensure_tenant_paths, read_json_lines};
use base64::Engine as _;
use ifay_kernel::kernel::compiler::{BasicBlock, Instruction, Program};
use ifay_kernel::kernel::core::{GlobalOperator, KernelCore, KernelCoreConfig, RuntimeProfile};
use ifay_kernel::kernel::reasoning::pipeline::{PipelineConfig as KernelPipelineConfig, ReasoningPipeline, RunReasoningRequest};
use ifay_kernel::kernel::reasoning::replay::ReasoningReplayResponse;
use ifay_kernel::kernel::reasoning::ReasoningOrchestrator;
use parking_lot::{Mutex, RwLock};
use reqwest::Url;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

struct RuntimeAdapterRequest<'a> {
    tenant_id: &'a str,
    model_id: &'a str,
    model_hash: &'a str,
    runtime_route: &'a RuntimeRoute,
    inputs: &'a Value,
    canonical_inputs: &'a str,
    trace_id: u64,
}

struct RuntimeAdapterOutput {
    score: f64,
    output_fingerprint: String,
    output_payload: Value,
    evidence: RuntimeEvidence,
}

struct CircuitBreakerState {
    consecutive_failures: u32,
    open_until_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
struct AccessLogEvent {
    timestamp_ms: u64,
    tenant_id: String,
    decision_id: String,
    endpoint: String,
    view_mode: ViewMode,
    projection_applied: bool,
    redacted_fields: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
struct ArtifactAccessLogEvent {
    timestamp_ms: u64,
    tenant_id: String,
    decision_id: String,
    artifact_id: String,
    actor: String,
    reason: String,
    view_mode: ViewMode,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct HashChainedAuditEvent {
    sequence: u64,
    timestamp_ms: u64,
    tenant_id: String,
    event_type: String,
    decision_id: Option<String>,
    payload_hash: String,
    prev_hash: String,
    event_hash: String,
}

trait RuntimeAdapter {
    fn adapter_name(&self) -> &'static str;
    fn execute(&self, request: &RuntimeAdapterRequest) -> Result<RuntimeAdapterOutput, String>;
}

#[derive(Clone)]
pub struct PlatformState {
    base_dir: PathBuf,
    runtime_profile: RuntimeProfile,
    enable_kernel_execution: bool,
    view_mode: Arc<RwLock<ViewMode>>,
    view_mode_updated_at_ms: Arc<RwLock<u64>>,
    tenant_kernels: Arc<RwLock<HashMap<String, Arc<TenantKernel>>>>,
    runtime_circuit_breakers: Arc<Mutex<HashMap<String, CircuitBreakerState>>>,
    reasoning: Arc<ReasoningOrchestrator>,
}

#[derive(Clone)]
struct TenantKernel {
    kernel: Arc<KernelCore>,
    score_lock: Arc<Mutex<()>>,
}

impl PlatformState {
    pub fn new(
        base_dir: PathBuf,
        runtime_profile: RuntimeProfile,
        enable_kernel_execution: bool,
        view_mode: ViewMode,
    ) -> Result<Self, String> {
        fs::create_dir_all(&base_dir).map_err(|e| format!("failed to create base dir: {e}"))?;
        let csv = locate_algebraic_csv(&base_dir);
        let reasoning = ReasoningOrchestrator::new(&csv)?;
        Ok(Self {
            base_dir,
            runtime_profile,
            enable_kernel_execution,
            view_mode: Arc::new(RwLock::new(view_mode)),
            view_mode_updated_at_ms: Arc::new(RwLock::new(now_ms())),
            tenant_kernels: Arc::new(RwLock::new(HashMap::new())),
            runtime_circuit_breakers: Arc::new(Mutex::new(HashMap::new())),
            reasoning: Arc::new(reasoning),
        })
    }

    pub fn get_view_mode_config(&self) -> ViewModeConfigResponse {
        ViewModeConfigResponse {
            view_mode: self.current_view_mode(),
            updated_at_ms: *self.view_mode_updated_at_ms.read(),
        }
    }

    pub fn update_view_mode(&self, request: UpdateViewModeRequest) -> Result<ViewModeConfigResponse, String> {
        let actor = request.actor.trim();
        let reason = request.reason.trim();
        if actor.is_empty() {
            return Err("actor cannot be empty".to_string());
        }
        if reason.is_empty() {
            return Err("reason cannot be empty".to_string());
        }

        let previous_mode = self.current_view_mode();
        let new_mode = request.view_mode;
        let timestamp_ms = now_ms();

        {
            let mut write = self.view_mode.write();
            *write = new_mode.clone();
        }
        {
            let mut write_ts = self.view_mode_updated_at_ms.write();
            *write_ts = timestamp_ms;
        }

        let event = ViewModeChangeEvent {
            timestamp_ms,
            previous_mode,
            new_mode: new_mode.clone(),
            actor: actor.to_string(),
            reason: reason.to_string(),
        };
        append_json_line(&self.view_mode_events_file(), &event)?;

        Ok(ViewModeConfigResponse {
            view_mode: new_mode,
            updated_at_ms: timestamp_ms,
        })
    }

    pub fn list_view_mode_events(&self, limit: Option<usize>) -> Result<ViewModeEventsResponse, String> {
        let mut items = read_json_lines::<ViewModeChangeEvent>(&self.view_mode_events_file())?;
        items.sort_by(|left, right| right.timestamp_ms.cmp(&left.timestamp_ms));
        let take = limit.unwrap_or(20).clamp(1, 500);
        let total = items.len();
        items.truncate(take);
        Ok(ViewModeEventsResponse {
            view_mode: self.current_view_mode(),
            total,
            items,
        })
    }

    fn hidden_panels_file(&self, tenant_id: &str) -> Result<PathBuf, String> {
        let tenant_paths = ensure_tenant_paths(&self.base_dir, tenant_id)?;
        Ok(tenant_paths.kernel_storage_dir.join("hidden_panels.json"))
    }

    fn load_hidden_panels(&self, tenant_id: &str) -> Result<Vec<HiddenPanelRecord>, String> {
        let file = self.hidden_panels_file(tenant_id)?;
        if !file.exists() {
            return Ok(Vec::new());
        }

        let raw = fs::read_to_string(&file)
            .map_err(|error| format!("failed to read hidden panels file {}: {error}", file.display()))?;
        if raw.trim().is_empty() {
            return Ok(Vec::new());
        }

        serde_json::from_str::<Vec<HiddenPanelRecord>>(&raw)
            .map_err(|error| format!("failed to parse hidden panels file {}: {error}", file.display()))
    }

    fn save_hidden_panels(&self, tenant_id: &str, panels: &[HiddenPanelRecord]) -> Result<(), String> {
        let file = self.hidden_panels_file(tenant_id)?;
        let data = serde_json::to_string_pretty(panels)
            .map_err(|error| format!("failed to serialize hidden panels: {error}"))?;
        fs::write(&file, data)
            .map_err(|error| format!("failed to write hidden panels file {}: {error}", file.display()))
    }

    pub fn list_hidden_panels(&self, query: &ListHiddenPanelsQuery) -> Result<ListHiddenPanelsResponse, String> {
        let mut items = self.load_hidden_panels(&query.tenant_id)?;
        items.sort_by(|left, right| right.updated_at_ms.cmp(&left.updated_at_ms));
        Ok(ListHiddenPanelsResponse {
            tenant_id: query.tenant_id.clone(),
            total: items.len(),
            items,
        })
    }

    pub fn create_hidden_panel(&self, request: CreateHiddenPanelRequest) -> Result<CreateHiddenPanelResponse, String> {
        let name = request.name.trim();
        let reason = request.reason.trim();
        if name.is_empty() {
            return Err("panel name is required".to_string());
        }
        if reason.is_empty() {
            return Err("panel reason/comment is required".to_string());
        }

        let mut items = self.load_hidden_panels(&request.tenant_id)?;
        let timestamp_ms = now_ms();
        let panel = HiddenPanelRecord {
            panel_id: Uuid::new_v4().to_string(),
            tenant_id: request.tenant_id.clone(),
            name: name.to_string(),
            reason: reason.to_string(),
            model_ids: normalize_model_ids(request.model_ids),
            created_at_ms: timestamp_ms,
            updated_at_ms: timestamp_ms,
        };

        items.push(panel.clone());
        self.save_hidden_panels(&request.tenant_id, &items)?;

        Ok(CreateHiddenPanelResponse { panel })
    }

    pub fn update_hidden_panel(
        &self,
        panel_id: &str,
        request: UpdateHiddenPanelRequest,
    ) -> Result<UpdateHiddenPanelResponse, String> {
        let name = request.name.trim();
        let reason = request.reason.trim();
        if name.is_empty() {
            return Err("panel name is required".to_string());
        }
        if reason.is_empty() {
            return Err("panel reason/comment is required".to_string());
        }

        let mut items = self.load_hidden_panels(&request.tenant_id)?;
        let panel = items
            .iter_mut()
            .find(|item| item.panel_id == panel_id)
            .ok_or_else(|| format!("hidden panel not found: {panel_id}"))?;

        panel.name = name.to_string();
        panel.reason = reason.to_string();
        panel.model_ids = normalize_model_ids(request.model_ids);
        panel.updated_at_ms = now_ms();

        let output = panel.clone();
        self.save_hidden_panels(&request.tenant_id, &items)?;

        Ok(UpdateHiddenPanelResponse { panel: output })
    }

    pub fn delete_hidden_panel(
        &self,
        tenant_id: &str,
        panel_id: &str,
    ) -> Result<DeleteHiddenPanelResponse, String> {
        let mut items = self.load_hidden_panels(tenant_id)?;
        let before = items.len();
        items.retain(|item| item.panel_id != panel_id);
        let deleted = items.len() != before;
        self.save_hidden_panels(tenant_id, &items)?;

        Ok(DeleteHiddenPanelResponse {
            tenant_id: tenant_id.to_string(),
            panel_id: panel_id.to_string(),
            deleted,
        })
    }

    pub fn register_model(
        &self,
        request: RegisterModelRequest,
    ) -> Result<RegisterModelResponse, String> {
        let tenant_paths = ensure_tenant_paths(&self.base_dir, &request.tenant_id)?;
        let runtime_route = build_runtime_route(&request)?;
        let mapping_profile = request.mapping_profile.clone().unwrap_or_default();
        let connector_template_id = request.connector_template_id.clone();
        let connector_config_redacted = redact_connector_config(
            request.connector_config.clone().unwrap_or(Value::Object(Default::default())),
        );

        let source_count = request.local_path.is_some() as u8 + request.model_bytes_base64.is_some() as u8;
        let allows_decoupled_proxy = connector_template_id.is_some()
            && runtime_route.execution_mode == ExecutionMode::External
            && runtime_route.external_endpoint.is_some();

        if connector_template_id.is_some() && source_count > 0 {
            return Err(
                "connector-backed registration is decoupled-only: do not provide local_path or model_bytes_base64"
                    .to_string(),
            );
        }

        if source_count == 0 && !allows_decoupled_proxy {
            return Err(
                "provide exactly one source: local_path or model_bytes_base64; or use external connector mode with endpoint"
                    .to_string(),
            );
        }
        if source_count > 1 {
            return Err("provide exactly one source: local_path or model_bytes_base64".to_string());
        }

        let source_descriptor = json!({
            "tenant_id": request.tenant_id,
            "model_name": request.model_name,
            "runtime_route": runtime_route,
            "connector_template_id": connector_template_id,
            "connector_config_redacted": connector_config_redacted,
            "mapping_profile": mapping_profile,
        });

        let (source, model_hash, model_id, snapshot_path_string) = if source_count == 0 {
            let hash = sha256_hex(canonical_json_string(&source_descriptor).as_bytes());
            (ModelSource::ExternalProxy, hash.clone(), hash, "external://proxy".to_string())
        } else if let Some(path_text) = &request.local_path {
            let absolute = fs::canonicalize(path_text)
                .map_err(|e| format!("failed to resolve local_path: {e}"))?;
            let bytes = fs::read(&absolute)
                .map_err(|e| format!("failed to read local_path {}: {e}", absolute.display()))?;
            if bytes.is_empty() {
                return Err("model bytes cannot be empty".to_string());
            }
            let hash = sha256_hex(&bytes);
            let snapshot_path = tenant_paths.models_dir.join(format!("{hash}.bin"));
            if !snapshot_path.exists() {
                fs::write(&snapshot_path, &bytes)
                    .map_err(|e| format!("failed to persist model snapshot: {e}"))?;
            } else {
                let existing = fs::read(&snapshot_path)
                    .map_err(|e| format!("failed to read existing model snapshot: {e}"))?;
                let existing_hash = sha256_hex(&existing);
                if existing_hash != hash {
                    return Err(format!(
                        "snapshot hash mismatch for existing model_id {}; expected {}, got {}",
                        hash, hash, existing_hash
                    ));
                }
            }
            let model_id_local = hash.clone();
            (
                ModelSource::LocalPath {
                    absolute_path: absolute.to_string_lossy().to_string(),
                },
                hash,
                model_id_local,
                snapshot_path.to_string_lossy().to_string(),
            )
        } else {
            let encoded = request
                .model_bytes_base64
                .as_deref()
                .ok_or_else(|| "missing model_bytes_base64".to_string())?;
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(encoded)
                .map_err(|e| format!("invalid base64 model payload: {e}"))?;
            if bytes.is_empty() {
                return Err("model bytes cannot be empty".to_string());
            }
            let hash = sha256_hex(&bytes);
            let snapshot_path = tenant_paths.models_dir.join(format!("{hash}.bin"));
            if !snapshot_path.exists() {
                fs::write(&snapshot_path, &bytes)
                    .map_err(|e| format!("failed to persist model snapshot: {e}"))?;
            }
            (ModelSource::UploadedBytes, hash.clone(), hash, snapshot_path.to_string_lossy().to_string())
        };

        if let Some(template_id) = &connector_template_id {
            let check = self.validate_connector(ValidateConnectorRequest {
                tenant_id: request.tenant_id.clone(),
                connector_template_id: template_id.clone(),
                runtime_target: runtime_route.runtime_target.clone(),
                execution_mode: runtime_route.execution_mode.clone(),
                external_endpoint: runtime_route.external_endpoint.clone(),
                connector_config: request.connector_config.clone(),
                mapping_profile: Some(mapping_profile.clone()),
                sample_input: None,
            })?;
            if !check.valid {
                return Err(format!(
                    "connector validation failed: {}",
                    check.errors.join("; ")
                ));
            }
        }
        let existing_records = read_json_lines::<ModelRecord>(&tenant_paths.registry_file)?;
        if let Some(existing_record) = existing_records.iter().find(|record| record.model_id == model_id) {
            return Ok(RegisterModelResponse {
                tenant_id: request.tenant_id,
                model_id,
                model_hash,
                source: "existing".to_string(),
                execution_mode: existing_record.runtime_route.execution_mode.clone(),
                runtime_target: existing_record.runtime_route.runtime_target.clone(),
                replay_policy: existing_record.runtime_route.replay_policy.clone(),
                rollout_stage: existing_record.runtime_route.rollout.stage.clone(),
                canary_percentage: existing_record.runtime_route.rollout.canary_percentage,
                rollback_enabled: existing_record.runtime_route.rollout.rollback_enabled,
                adapter_hint: existing_record.runtime_route.adapter_hint.clone(),
                external_endpoint: existing_record.runtime_route.external_endpoint.clone(),
                snapshot_path: existing_record.snapshot_path.clone(),
                numeric_precision_digits: existing_record.numeric_precision_digits,
                integrity_status: "verified".to_string(),
                connector_template_id: existing_record.connector_template_id.clone(),
                mapping_rules_count: existing_record.mapping_profile.rules.len(),
                connector_config_redacted: existing_record.connector_config_redacted.clone(),
            });
        }

        let record = ModelRecord {
            tenant_id: request.tenant_id.clone(),
            model_id: model_id.clone(),
            model_name: request.model_name,
            model_hash: model_hash.clone(),
            snapshot_path: snapshot_path_string.clone(),
            source: source.clone(),
            runtime_route: runtime_route.clone(),
            connector_template_id: connector_template_id.clone(),
            connector_config_redacted: connector_config_redacted.clone(),
            mapping_profile: mapping_profile.clone(),
            registered_at_ms: now_ms(),
            numeric_precision_digits: request.numeric_precision_digits.unwrap_or(128),
        };

        append_json_line(&tenant_paths.registry_file, &record)?;
        if let Some(template_id) = &connector_template_id {
            let profile = ConnectorProfileRecord {
                profile_id: Uuid::new_v4().to_string(),
                tenant_id: request.tenant_id.clone(),
                model_id: model_id.clone(),
                connector_template_id: template_id.clone(),
                runtime_target: runtime_route.runtime_target.clone(),
                execution_mode: runtime_route.execution_mode.clone(),
                external_endpoint: runtime_route.external_endpoint.clone(),
                connector_config_redacted: connector_config_redacted.clone(),
                mapping_profile: mapping_profile.clone(),
                created_at_ms: now_ms(),
            };
            append_json_line(&tenant_paths.connector_profiles_file, &profile)?;
        }

        let source_name = match source {
            ModelSource::LocalPath { .. } => "local_path",
            ModelSource::UploadedBytes => "uploaded_bytes",
            ModelSource::ExternalProxy => "external_proxy",
        };

        Ok(RegisterModelResponse {
            tenant_id: request.tenant_id,
            model_id,
            model_hash,
            source: source_name.to_string(),
            execution_mode: runtime_route.execution_mode,
            runtime_target: runtime_route.runtime_target,
            replay_policy: runtime_route.replay_policy,
            rollout_stage: runtime_route.rollout.stage,
            canary_percentage: runtime_route.rollout.canary_percentage,
            rollback_enabled: runtime_route.rollout.rollback_enabled,
            adapter_hint: runtime_route.adapter_hint,
            external_endpoint: runtime_route.external_endpoint,
            snapshot_path: snapshot_path_string,
            numeric_precision_digits: record.numeric_precision_digits,
            integrity_status: "verified".to_string(),
            connector_template_id,
            mapping_rules_count: mapping_profile.rules.len(),
            connector_config_redacted,
        })
    }

    pub fn score(&self, request: ScoreRequest) -> Result<ScoreResponse, String> {
        let tenant_paths = ensure_tenant_paths(&self.base_dir, &request.tenant_id)?;
        let model = self.load_model_record(&tenant_paths.registry_file, &request.model_id)?;
        let integrity = self.verify_model_integrity(&model)?;
        let arrival_time_ms = now_ms();
        let (event_timezone, event_timezone_offset_minutes) =
            normalize_event_timezone(request.event_timezone.as_deref())?;
        let source_event_time_ms = request.event_time_ms.unwrap_or(arrival_time_ms);
        let event_time_ms = normalize_event_time_to_utc(source_event_time_ms, event_timezone_offset_minutes);
        if event_time_ms > arrival_time_ms {
            return Err("event_time_ms cannot be in the future relative to arrival_time_ms".to_string());
        }
        let event_latency_ms = arrival_time_ms.saturating_sub(event_time_ms);

        if !integrity.snapshot_ok {
            return Err("model snapshot integrity check failed".to_string());
        }
        if let Some(ok) = integrity.local_source_ok {
            if !ok {
                return Err("local source integrity check failed; source drift detected".to_string());
            }
        }

        let mapped_inputs = apply_mapping_profile(&request.inputs, &model.mapping_profile)?;
        let canonical_inputs = canonical_json_string(&mapped_inputs);
        let digest = hash_scoring_material(&model.model_hash, &canonical_inputs);
        let trace_id = request.trace_id.unwrap_or_else(|| now_ms());
        let runtime_request = RuntimeAdapterRequest {
            tenant_id: &request.tenant_id,
            model_id: &request.model_id,
            model_hash: &model.model_hash,
            runtime_route: &model.runtime_route,
            inputs: &mapped_inputs,
            canonical_inputs: &canonical_inputs,
            trace_id,
        };
        let runtime_output = self.execute_runtime_route(&runtime_request)?;
        let output_score = runtime_output.score;
        let output_fingerprint = runtime_output.output_fingerprint;

        let container_id = request
            .container_id
            .unwrap_or_else(|| derive_container_id(&request.tenant_id, &request.model_id));
        let op_code = request.op_code.unwrap_or(2);
        let param = request.param.unwrap_or(digest[9]);
        let state = request.state.unwrap_or(digest[8]);
        let shift_k = request.shift_k.unwrap_or(digest[10] % 8);
        let global_op = request.global_op.unwrap_or(GlobalOperator::Persistence.code());
        let global_param = request.global_param.unwrap_or(0);

        let timestamp_start = now_ms();
        let provenance = build_provenance_context(&request, timestamp_start);
        let clinical_context = build_clinical_context(&request);
        let compliance = evaluate_compliance_context(&request, &integrity, &request.inputs, now_ms());

        let program = build_single_step_program(container_id, state, op_code, param, shift_k);
        let mut dynamic_ctx = HashMap::new();
        dynamic_ctx.insert("pid".to_string(), derive_pid(&request.tenant_id) as i64);
        dynamic_ctx.insert("timestamp".to_string(), timestamp_start as i64);
        dynamic_ctx.insert("view_id".to_string(), container_id as i64);
        dynamic_ctx.insert("global_op".to_string(), global_op as i64);
        dynamic_ctx.insert("global_param".to_string(), global_param as i64);
        dynamic_ctx.insert("abi_safe_mode".to_string(), 1);

        let (timestamp_end, kernel_event_count) = if self.enable_kernel_execution {
            debug_log("score", "kernel execution enabled: acquiring tenant kernel");
            let tenant_kernel = self.tenant_kernel(&request.tenant_id)?;
            debug_log("score", "tenant kernel acquired");
            let _score_guard = tenant_kernel.score_lock.lock();
            debug_log("score", "score lock acquired; calling run_program");
            let compiled = tenant_kernel
                .kernel
                .run_program(trace_id, &program, &dynamic_ctx)
                .map_err(|e| format!("kernel run_program failed: {e}"))?;
            debug_log("score", "run_program completed");

            let plan_len = compiled.plans.len().max(1);
            let timestamp_end = timestamp_start + plan_len.saturating_sub(1) as u64;
            let kernel_events = tenant_kernel
                .kernel
                .control_plane()
                .replay_window(timestamp_start, timestamp_end)
                .map_err(|e| format!("failed to query replay window: {e}"))?;
            debug_log("score", "replay_window completed");
            (timestamp_end, kernel_events.len())
        } else {
            (timestamp_start, 0usize)
        };

        let decision_id = Uuid::new_v4().to_string();
        let input_modality = build_modality_envelope(
            &request.inputs,
            &tenant_paths.decision_artifacts_dir,
            &decision_id,
            "input",
        )?;
        let output_modality = build_modality_envelope(
            &runtime_output.output_payload,
            &tenant_paths.decision_artifacts_dir,
            &decision_id,
            "output",
        )?;
        let decision = DecisionRecord {
            tenant_id: request.tenant_id.clone(),
            decision_id: decision_id.clone(),
            model_id: model.model_id.clone(),
            model_hash: model.model_hash.clone(),
            trace_id,
            timestamp_start,
            timestamp_end,
            container_id,
            op_code,
            param,
            state,
            shift_k,
            global_op,
            global_param,
            canonical_inputs,
            event_time_ms,
            arrival_time_ms,
            event_timezone: event_timezone.clone(),
            event_timezone_offset_minutes,
            event_latency_ms,
            input_payload: request.inputs.clone(),
            output_score,
            decision_threshold: 0.65,
            model_registered_at_ms: model.registered_at_ms,
            output_fingerprint: output_fingerprint.clone(),
            output_payload: runtime_output.output_payload,
            input_modality,
            output_modality,
            kernel_event_count,
            runtime_evidence: runtime_output.evidence.clone(),
            provenance: provenance.clone(),
            synthesis_provenance: Some(crate::models::SynthesisProvenance {
                model_id: model.model_id.clone(),
                model_version: request
                    .synthesis_model_version
                    .clone()
                    .unwrap_or_else(|| "unknown".to_string()),
                prompt_template_hash: request
                    .prompt_template_hash
                    .clone()
                    .unwrap_or_else(|| "unknown".to_string()),
                grounding_refs: request.grounding_refs.clone().unwrap_or_default(),
                pipeline_stage: "code_synthesis".to_string(),
                container_state_before: request.stage_state_before.unwrap_or(state),
                container_state_after: request.stage_state_after.unwrap_or(state),
                decision_record_id: decision_id.clone(),
                model_pick_audit_sequence: request.model_pick_audit_sequence,
            }),
            clinical_context,
            compliance: compliance.clone(),
            created_at_ms: now_ms(),
        };

        append_json_line(&tenant_paths.decisions_file, &decision)?;
        self.append_audit_chain_event(
            &request.tenant_id,
            "decision_scored",
            Some(&decision_id),
            &json!({
                "model_id": decision.model_id,
                "runtime_target": decision.runtime_evidence.runtime_target,
                "execution_mode": decision.runtime_evidence.execution_mode,
                "replay_policy": decision.runtime_evidence.replay_policy,
                "event_time_ms": event_time_ms,
                "arrival_time_ms": arrival_time_ms,
                "event_latency_ms": event_latency_ms,
            }),
        )?;

        Ok(ScoreResponse {
            tenant_id: request.tenant_id,
            decision_id,
            model_id: model.model_id,
            trace_id,
            score: output_score,
            output_fingerprint,
            timestamp_start,
            timestamp_end,
            event_time_ms,
            arrival_time_ms,
            event_timezone,
            event_timezone_offset_minutes,
            event_latency_ms,
            kernel_event_count,
            runtime_evidence: runtime_output.evidence,
            triggered_by: provenance.actor_id,
            request_id: provenance.request_id,
            compliance_status: if compliance.compliant {
                "compliant".to_string()
            } else {
                "non_compliant".to_string()
            },
            integrity,
        })
    }

    pub fn replay(&self, tenant_id: &str, decision_id: &str) -> Result<ReplayResponse, String> {
        let tenant_paths = ensure_tenant_paths(&self.base_dir, tenant_id)?;
        let decision = self.load_decision_record(&tenant_paths.decisions_file, decision_id)?;
        let model = self.load_model_record(&tenant_paths.registry_file, &decision.model_id)?;
        let integrity = self.verify_model_integrity(&model)?;

        if !integrity.snapshot_ok {
            return Err("model snapshot integrity check failed".to_string());
        }
        if let Some(ok) = integrity.local_source_ok {
            if !ok {
                return Err("local source integrity check failed; source drift detected".to_string());
            }
        }

        if decision.runtime_evidence.execution_mode == ExecutionMode::Internal {
            return Err(
                "replay is disabled for legacy decisions generated by internal deterministic runtime. Create a new external-runtime decision to replay."
                    .to_string(),
            );
        }

        let replay_trace_id = now_ms();
        let replay_timestamp_start = now_ms();
        let replay_program = build_single_step_program(
            decision.container_id,
            decision.state,
            decision.op_code,
            decision.param,
            decision.shift_k,
        );

        let mut dynamic_ctx = HashMap::new();
        dynamic_ctx.insert("pid".to_string(), derive_pid(tenant_id) as i64);
        dynamic_ctx.insert("timestamp".to_string(), replay_timestamp_start as i64);
        dynamic_ctx.insert("view_id".to_string(), decision.container_id as i64);
        dynamic_ctx.insert("global_op".to_string(), decision.global_op as i64);
        dynamic_ctx.insert("global_param".to_string(), decision.global_param as i64);
        dynamic_ctx.insert("abi_safe_mode".to_string(), 1);

        let (replay_timestamp_end, replay_kernel_event_count) = if self.enable_kernel_execution {
            let tenant_kernel = self.tenant_kernel(tenant_id)?;
            let _score_guard = tenant_kernel.score_lock.lock();
            let compiled = tenant_kernel
                .kernel
                .run_program(replay_trace_id, &replay_program, &dynamic_ctx)
                .map_err(|e| format!("kernel replay run_program failed: {e}"))?;
            let replay_timestamp_end =
                replay_timestamp_start + compiled.plans.len().saturating_sub(1) as u64;
            let replay_events = tenant_kernel
                .kernel
                .control_plane()
                .replay_window(replay_timestamp_start, replay_timestamp_end)
                .map_err(|e| format!("failed to query replay window: {e}"))?;
            (replay_timestamp_end, replay_events.len())
        } else {
            (replay_timestamp_start, 0usize)
        };

        Ok(ReplayResponse {
            tenant_id: tenant_id.to_string(),
            decision_id: decision_id.to_string(),
            replay_strategy: "attested_external_baseline".to_string(),
            replay_status: "baseline_reused".to_string(),
            alteration_status: "not_applicable".to_string(),
            original_score: decision.output_score,
            replay_score: decision.output_score,
            deterministic_match: true,
            original_fingerprint: decision.output_fingerprint.clone(),
            replay_fingerprint: decision.output_fingerprint.clone(),
            replay_trace_id,
            replay_timestamp_start,
            replay_timestamp_end,
            replay_kernel_event_count,
            integrity,
            projection: ProjectionMetadata {
                view_mode: self.current_view_mode(),
                projection_applied: false,
                redacted_fields: Vec::new(),
            },
        })
    }

    pub fn run_reasoning_pipeline(
        &self,
        request: RunReasoningPipelineRequest,
    ) -> Result<ReasoningPipelineRunResponse, String> {
        if request.tenant_id.trim().is_empty() {
            return Err("tenant_id cannot be empty".to_string());
        }
        if request.decision_id.trim().is_empty() {
            return Err("decision_id cannot be empty".to_string());
        }
        if request.prompt.trim().is_empty() {
            return Err("prompt cannot be empty".to_string());
        }

        let tenant_paths = ensure_tenant_paths(&self.base_dir, &request.tenant_id)?;
        let tenant_kernel = self.tenant_kernel(&request.tenant_id)?;
        let _score_guard = tenant_kernel.score_lock.lock();

        let run_request = RunReasoningRequest {
            tenant_id: request.tenant_id.clone(),
            decision_id: request.decision_id.clone(),
            prompt: request.prompt,
            spec_refs: request.spec_refs,
            config: KernelPipelineConfig {
                language: request.language.unwrap_or_else(|| "typescript".to_string()),
                model_id: request.model_id.unwrap_or_else(|| "unknown".to_string()),
                model_version: request.model_version.unwrap_or_else(|| "unknown".to_string()),
                prompt_template: request
                    .prompt_template
                    .unwrap_or_else(|| "ifay_reasoning_default_v1".to_string()),
                strategy: "deterministic_stage_chain".to_string(),
            },
            model_pick_audit_sequence: request.model_pick_audit_sequence,
        };

        let pipeline = self.reasoning.run_pipeline(&tenant_kernel.kernel, run_request)?;
        append_json_line(&tenant_paths.reasoning_pipelines_file, &pipeline)?;
        self.append_audit_chain_event(
            &pipeline.tenant_id,
            "reasoning_pipeline_run",
            Some(&pipeline.decision_id),
            &json!({
                "transition_count": pipeline.transitions.len(),
                "initial_state": pipeline.initial_state,
                "final_state": pipeline.final_state,
            }),
        )?;

        Ok(ReasoningPipelineRunResponse {
            tenant_id: pipeline.tenant_id,
            decision_id: pipeline.decision_id,
            transition_count: pipeline.transitions.len(),
            initial_state: pipeline.initial_state,
            final_state: pipeline.final_state,
            has_synthesis_artifact: pipeline.synthesis_artifact.is_some(),
        })
    }

    pub fn replay_reasoning(
        &self,
        tenant_id: &str,
        decision_id: &str,
    ) -> Result<ReasoningReplayResponse, String> {
        let tenant_paths = ensure_tenant_paths(&self.base_dir, tenant_id)?;
        let mut pipelines = read_json_lines::<ReasoningPipeline>(&tenant_paths.reasoning_pipelines_file)?;
        pipelines.sort_by(|a, b| b.created_at_ms.cmp(&a.created_at_ms));
        let pipeline = pipelines
            .into_iter()
            .find(|p| p.decision_id == decision_id)
            .ok_or_else(|| format!("reasoning pipeline not found for decision_id={decision_id}"))?;

        Ok(self.reasoning.replay_pipeline(&pipeline))
    }

    pub fn algebraic_health(&self) -> serde_json::Value {
        let health = self.reasoning.algebraic_health();
        json!({
            "loaded": health.loaded,
            "opcode_count": health.opcode_count,
            "closure_ratio": health.closure_ratio,
            "associative_ratio": health.associative_ratio,
            "invertible_ratio": health.invertible_ratio,
        })
    }

    pub fn algebraic_law(&self, opcode: u16) -> Result<AlgebraicLawResponse, String> {
        let law = self
            .reasoning
            .algebraic_law(opcode)
            .ok_or_else(|| format!("algebraic law not found for opcode={opcode}"))?;

        Ok(AlgebraicLawResponse {
            opcode: law.opcode,
            closure: law.closure,
            commutative: law.commutative,
            associative: law.associative,
            identity: law.identity,
            invertible: law.invertible,
        })
    }

    pub fn reinference(&self, tenant_id: &str, decision_id: &str) -> Result<ReinferenceReplayResponse, String> {
        let tenant_paths = ensure_tenant_paths(&self.base_dir, tenant_id)?;
        let decision = self.load_decision_record(&tenant_paths.decisions_file, decision_id)?;
        let model = self.load_model_record(&tenant_paths.registry_file, &decision.model_id)?;
        let integrity = self.verify_model_integrity(&model)?;

        if !integrity.snapshot_ok {
            return Err("model snapshot integrity check failed; cannot reinference".to_string());
        }

        let endpoint = model
            .runtime_route
            .external_endpoint
            .as_ref()
            .ok_or_else(|| "model has no external_endpoint configured; reinference requires an external runtime".to_string())?
            .clone();

        // Recover original inputs: prefer stored input_payload, fall back to canonical_inputs
        let original_input = if decision.input_payload.is_null() {
            serde_json::from_str::<Value>(&decision.canonical_inputs)
                .unwrap_or_else(|_| Value::String(decision.canonical_inputs.clone()))
        } else {
            decision.input_payload.clone()
        };

        let mapped_inputs = apply_mapping_profile(&original_input, &model.mapping_profile)?;
        let canonical_inputs = canonical_json_string(&mapped_inputs);

        let trace_id = now_ms();
        let reinference_start = now_ms();

        // Build a forced-external route that bypasses canary/shadow routing.
        // Reinference must always call the actual external endpoint so we can
        // compare the live model output against the stored decision.
        let forced_external_route = RuntimeRoute {
            execution_mode: ExecutionMode::External,
            runtime_target: model.runtime_route.runtime_target.clone(),
            adapter_hint: model.runtime_route.adapter_hint.clone(),
            external_endpoint: Some(endpoint.clone()),
            replay_policy: model.runtime_route.replay_policy.clone(),
            rollout: RolloutPolicy {
                stage: RolloutStage::FullCutover,
                canary_percentage: 100,
                rollback_enabled: false,
            },
            timeout_ms: model.runtime_route.timeout_ms,
            max_retries: model.runtime_route.max_retries,
            circuit_breaker_fail_threshold: model.runtime_route.circuit_breaker_fail_threshold,
            circuit_breaker_cooldown_ms: model.runtime_route.circuit_breaker_cooldown_ms,
        };

        if decision.runtime_evidence.execution_mode == ExecutionMode::Internal {
            return Err(
                "reinference is disabled for this decision because the original baseline was generated by internal deterministic runtime. Create a new decision scored by the external model and run reinference on that decision id."
                    .to_string(),
            );
        }

        let runtime_request = RuntimeAdapterRequest {
            tenant_id,
            model_id: &decision.model_id,
            model_hash: &model.model_hash,
            runtime_route: &forced_external_route,
            inputs: &mapped_inputs,
            canonical_inputs: &canonical_inputs,
            trace_id,
        };

        let mut timeline = Vec::new();
        timeline.push(ReinferenceTimelineStep {
            step_number: 1,
            stage: "load_decision".to_string(),
            status: "completed".to_string(),
            description: "Loaded original decision record from storage".to_string(),
            timestamp_ms: reinference_start,
            duration_ms: 0,
        });
        timeline.push(ReinferenceTimelineStep {
            step_number: 2,
            stage: "load_model".to_string(),
            status: "completed".to_string(),
            description: "Loaded model record and verified integrity".to_string(),
            timestamp_ms: reinference_start,
            duration_ms: 0,
        });

        let call_start = now_ms();
        let runtime_result = self.execute_runtime_route(&runtime_request);
        let call_end = now_ms();
        let reinference_latency_ms = call_end.saturating_sub(call_start);

        let (reinference_score, reinference_fingerprint, reinference_output, reinference_http_status, call_status) =
            match &runtime_result {
                Ok(output) => (
                    output.score,
                    output.output_fingerprint.clone(),
                    output.output_payload.clone(),
                    output.evidence.upstream_status_code.unwrap_or(200),
                    "completed",
                ),
                Err(_) => (0.0, String::new(), Value::Null, 502u16, "failed"),
            };

        timeline.push(ReinferenceTimelineStep {
            step_number: 3,
            stage: "call_external_runtime".to_string(),
            status: call_status.to_string(),
            description: format!("Called external endpoint: {}", endpoint),
            timestamp_ms: call_start,
            duration_ms: reinference_latency_ms,
        });

        let route = &model.runtime_route;
        let score_drift = reinference_score - decision.output_score;
        let outputs_match = (score_drift.abs() < 1e-9) && (reinference_fingerprint == decision.output_fingerprint);
        let model_hash_match = model.model_hash == decision.model_hash;
        let drift_status = if call_status == "failed" {
            "error".to_string()
        } else if score_drift.abs() < 1e-9 {
            "no_drift".to_string()
        } else if score_drift.abs() < 0.01 {
            "minor_drift".to_string()
        } else if score_drift.abs() < 0.05 {
            "moderate_drift".to_string()
        } else {
            "significant_drift".to_string()
        };

        // Build field drifts by comparing output payloads
        let field_drifts = compute_field_drifts(&decision.output_payload, &reinference_output);

        let explanation = if call_status == "failed" {
            format!("Reinference call to {} failed: {}", endpoint, runtime_result.as_ref().err().map(|e| e.as_str()).unwrap_or("unknown"))
        } else if outputs_match {
            "Reinference produced identical results to the original decision. Model behaviour is stable.".to_string()
        } else {
            format!(
                "Reinference detected {} (score drift: {:.6}). Original score: {:.6}, reinference score: {:.6}.",
                drift_status, score_drift, decision.output_score, reinference_score
            )
        };

        let decision_threshold = decision.decision_threshold;
        let margin = (reinference_score - decision_threshold).abs();
        let above_threshold = reinference_score >= decision_threshold;
        let risk_level = if margin <= 0.05 {
            "borderline"
        } else if above_threshold {
            "low_risk"
        } else {
            "high_risk"
        };

        let mut warnings = Vec::new();
        if !model_hash_match {
            warnings.push(ReinferenceDataQualityWarning {
                severity: "high".to_string(),
                category: "model_drift".to_string(),
                message: "Model hash has changed since the original decision was made".to_string(),
                field: Some("model_hash".to_string()),
            });
        }
        if call_status == "failed" {
            warnings.push(ReinferenceDataQualityWarning {
                severity: "critical".to_string(),
                category: "runtime_failure".to_string(),
                message: "External runtime call failed during reinference".to_string(),
                field: None,
            });
        }
        timeline.push(ReinferenceTimelineStep {
            step_number: 4,
            stage: "compare_results".to_string(),
            status: "completed".to_string(),
            description: format!("Compared outputs: drift_status={}, outputs_match={}", drift_status, outputs_match),
            timestamp_ms: call_end,
            duration_ms: 0,
        });

        let reinference_timestamp_ms = now_ms();

        let reproducibility_envelope = ReinferenceReproducibilityEnvelope {
            model_version_hash: model.model_hash.clone(),
            model_name: model.model_name.clone(),
            model_registered_at_ms: model.registered_at_ms,
            runtime_target: format!("{:?}", route.runtime_target).to_ascii_lowercase(),
            execution_mode: format!("{:?}", route.execution_mode).to_ascii_lowercase(),
            adapter_hint: route.adapter_hint.clone(),
            external_endpoint: route.external_endpoint.clone(),
            timeout_ms: route.timeout_ms,
            max_retries: route.max_retries,
            numeric_precision_digits: model.numeric_precision_digits,
            replay_policy: format!("{:?}", route.replay_policy).to_ascii_lowercase(),
            rollout_stage: format!("{:?}", route.rollout.stage).to_ascii_lowercase(),
            canary_percentage: route.rollout.canary_percentage,
            decision_threshold,
            platform_version: "ifay_platform".to_string(),
            replay_performed_at_ms: reinference_timestamp_ms,
            deterministic_guarantee: route.execution_mode == ExecutionMode::Internal,
        };

        Ok(ReinferenceReplayResponse {
            tenant_id: tenant_id.to_string(),
            decision_id: decision_id.to_string(),
            model_id: decision.model_id.clone(),
            model_name: model.model_name.clone(),
            execution_mode: format!("{:?}", route.execution_mode).to_ascii_lowercase(),
            runtime_target: format!("{:?}", route.runtime_target).to_ascii_lowercase(),
            reinference_endpoint_called: endpoint,
            reinference_http_status,
            reinference_latency_ms,
            model_hash_at_decision_time: decision.model_hash.clone(),
            model_hash: model.model_hash.clone(),
            model_hash_match,
            original_score: decision.output_score,
            reinference_score,
            score_drift,
            drift_status,
            outputs_match,
            original_fingerprint: decision.output_fingerprint.clone(),
            reinference_fingerprint,
            original_event_time_ms: decision.event_time_ms,
            reinference_timestamp_ms,
            original_input,
            reinference_request_payload: mapped_inputs.clone(),
            original_output: decision.output_payload.clone(),
            reinference_output,
            field_drifts,
            explanation,
            decision_timeline: timeline,
            data_quality_warnings: warnings,
            confidence_context: ReinferenceConfidenceContext {
                score: reinference_score,
                threshold: decision_threshold,
                margin,
                above_threshold,
                risk_level: risk_level.to_string(),
            },
            reproducibility_envelope,
            provenance: decision.provenance.clone(),
            clinical_context: decision.clinical_context.clone(),
            compliance: decision.compliance.clone(),
        })
    }

    pub fn audit(&self, tenant_id: &str, decision_id: &str) -> Result<AuditResponse, String> {
        let tenant_paths = ensure_tenant_paths(&self.base_dir, tenant_id)?;
        let decision = self.load_decision_record(&tenant_paths.decisions_file, decision_id)?;
        let model = self.load_model_record(&tenant_paths.registry_file, &decision.model_id)?;
        let integrity = self.verify_model_integrity(&model)?;

        let temporal_events = if self.enable_kernel_execution {
            let tenant_kernel = self.tenant_kernel(tenant_id)?;
            tenant_kernel
                .kernel
                .control_plane()
                .replay_window(decision.timestamp_start, decision.timestamp_end)
                .map_err(|e| format!("failed to query temporal events: {e}"))?
        } else {
            Vec::new()
        };

        let decision_record_hash = sha256_hex(
            serde_json::to_string(&decision)
                .map_err(|e| format!("failed to serialize decision for hash: {e}"))?
                .as_bytes(),
        );
        let temporal_event_hash = sha256_hex(
            serde_json::to_string(&temporal_events)
                .map_err(|e| format!("failed to serialize events for hash: {e}"))?
                .as_bytes(),
        );
        let model_version_status = self.model_version_status(tenant_id, &decision.model_id)?;
        let local_source_drift = matches!(integrity.local_source_ok, Some(false));
        let replay_outcome = replay_outcome(&decision);
        let was_altered = !replay_outcome.replay_checks_passed || !integrity.snapshot_ok || local_source_drift;
        let input_payload_for_modality = if decision.input_payload.is_null() {
            serde_json::from_str::<Value>(&decision.canonical_inputs)
                .unwrap_or_else(|_| Value::String(decision.canonical_inputs.clone()))
        } else {
            decision.input_payload.clone()
        };
        let input_modality = normalize_modality_envelope(
            &input_payload_for_modality,
            decision.input_modality,
            &tenant_paths.decision_artifacts_dir,
            decision_id,
            "input",
        );
        let output_modality = normalize_modality_envelope(
            &decision.output_payload,
            decision.output_modality,
            &tenant_paths.decision_artifacts_dir,
            decision_id,
            "output",
        );

        let mut input_modality = input_modality;
        let mut output_modality = output_modality;
        let mut projection = ProjectionMetadata {
            view_mode: self.current_view_mode(),
            projection_applied: false,
            redacted_fields: Vec::new(),
        };
        if projection.view_mode == ViewMode::Safe {
            redact_modality_envelope(
                &mut input_modality,
                "audit.input_modality",
                &mut projection.redacted_fields,
            );
            redact_modality_envelope(
                &mut output_modality,
                "audit.output_modality",
                &mut projection.redacted_fields,
            );
            projection.projection_applied = !projection.redacted_fields.is_empty();
        }
        self.record_sensitive_access_event(tenant_id, decision_id, "/audit/{decision_id}", &projection)?;

        Ok(AuditResponse {
            tenant_id: tenant_id.to_string(),
            decision_id: decision_id.to_string(),
            model_id: decision.model_id,
            model_hash: decision.model_hash,
            trace_id: decision.trace_id,
            timestamp_start: decision.timestamp_start,
            timestamp_end: decision.timestamp_end,
            event_time_ms: decision.event_time_ms,
            arrival_time_ms: decision.arrival_time_ms,
            event_timezone: decision.event_timezone,
            event_timezone_offset_minutes: decision.event_timezone_offset_minutes,
            event_latency_ms: decision.event_latency_ms,
            output_score: decision.output_score,
            output_fingerprint: decision.output_fingerprint,
            decision_record_hash,
            temporal_event_hash,
            temporal_event_count: temporal_events.len(),
            triggered_by: decision.provenance.actor_id,
            compliance_status: if decision.compliance.compliant {
                "compliant".to_string()
            } else {
                "non_compliant".to_string()
            },
            consent_status: decision.compliance.consent_status,
            runtime_evidence: decision.runtime_evidence,
            input_modality,
            output_modality,
            model_version_status,
            was_altered,
            integrity,
            projection,
        })
    }

    pub fn dashboard_summary(&self, tenant_id: &str) -> Result<DashboardSummaryResponse, String> {
        let tenant_paths = ensure_tenant_paths(&self.base_dir, tenant_id)?;
        let model_records = read_json_lines::<ModelRecord>(&tenant_paths.registry_file)?;
        let decision_records = read_json_lines::<DecisionRecord>(&tenant_paths.decisions_file)?;

        let now = now_ms();
        let day_ms = 24 * 60 * 60 * 1000;
        let window_30d_start = now.saturating_sub(30 * day_ms);
        let window_today_start = now.saturating_sub(day_ms);

        let decisions_today = decision_records
            .iter()
            .filter(|record| record.created_at_ms >= window_today_start)
            .count();
        let decisions_30d: Vec<&DecisionRecord> = decision_records
            .iter()
            .filter(|record| record.created_at_ms >= window_30d_start)
            .collect();

        let replay_successes = decisions_30d
            .iter()
            .filter(|record| replay_outcome(record).replay_checks_passed)
            .count();
        let replay_verification_success_rate_30d = if decisions_30d.is_empty() {
            1.0
        } else {
            replay_successes as f64 / decisions_30d.len() as f64
        };

        let mut active_by_group: HashMap<String, u64> = HashMap::new();
        for model in &model_records {
            let key = model_group_key(model);
            let entry = active_by_group.entry(key).or_insert(0);
            if model.registered_at_ms > *entry {
                *entry = model.registered_at_ms;
            }
        }

        Ok(DashboardSummaryResponse {
            tenant_id: tenant_id.to_string(),
            system_status: "healthy".to_string(),
            deterministic_guarantee: true,
            kernel_execution_enabled: self.enable_kernel_execution,
            view_mode: self.current_view_mode(),
            models_registered_total: model_records.len(),
            active_model_versions: active_by_group.len(),
            decisions_today,
            decisions_30d: decisions_30d.len(),
            replay_verification_success_rate_30d,
        })
    }

    pub fn list_models(&self, query: &ListModelsQuery) -> Result<ListModelsResponse, String> {
        let tenant_paths = ensure_tenant_paths(&self.base_dir, &query.tenant_id)?;
        let mut model_records = read_json_lines::<ModelRecord>(&tenant_paths.registry_file)?;
        let decision_records = read_json_lines::<DecisionRecord>(&tenant_paths.decisions_file)?;

        model_records.sort_by(|left, right| right.registered_at_ms.cmp(&left.registered_at_ms));

        let mut usage_by_model: HashMap<String, (usize, Option<u64>)> = HashMap::new();
        for decision in &decision_records {
            let entry = usage_by_model
                .entry(decision.model_id.clone())
                .or_insert((0usize, None));
            entry.0 += 1;
            let latest = entry.1.unwrap_or(0);
            if decision.created_at_ms > latest {
                entry.1 = Some(decision.created_at_ms);
            }
        }

        let mut latest_model_id_by_group: HashMap<String, String> = HashMap::new();
        let mut latest_ts_by_group: HashMap<String, u64> = HashMap::new();
        for model in &model_records {
            let key = model_group_key(model);
            let entry_ts = latest_ts_by_group.entry(key.clone()).or_insert(0);
            if model.registered_at_ms >= *entry_ts {
                *entry_ts = model.registered_at_ms;
                latest_model_id_by_group.insert(key, model.model_id.clone());
            }
        }

        let items = model_records
            .into_iter()
            .map(|record| {
                let key = model_group_key(&record);
                let status = if latest_model_id_by_group
                    .get(&key)
                    .map(|id| id == &record.model_id)
                    .unwrap_or(false)
                {
                    "active"
                } else {
                    "inactive"
                };
                let usage = usage_by_model
                    .get(&record.model_id)
                    .cloned()
                    .unwrap_or((0usize, None));
                ModelListItem {
                    model_id: record.model_id,
                    model_name: record.model_name,
                    model_hash: record.model_hash,
                    source: model_source_label(&record.source).to_string(),
                    execution_mode: record.runtime_route.execution_mode,
                    runtime_target: record.runtime_route.runtime_target,
                    replay_policy: record.runtime_route.replay_policy,
                    rollout_stage: record.runtime_route.rollout.stage,
                    canary_percentage: record.runtime_route.rollout.canary_percentage,
                    rollback_enabled: record.runtime_route.rollout.rollback_enabled,
                    adapter_hint: record.runtime_route.adapter_hint,
                    snapshot_path: record.snapshot_path,
                    registered_at_ms: record.registered_at_ms,
                    numeric_precision_digits: record.numeric_precision_digits,
                    status: status.to_string(),
                    execution_count: usage.0,
                    last_used_at_ms: usage.1,
                }
            })
            .collect::<Vec<_>>();

        Ok(ListModelsResponse {
            tenant_id: query.tenant_id.clone(),
            total: items.len(),
            items,
        })
    }

    pub fn model_versions(
        &self,
        tenant_id: &str,
        model_id: &str,
    ) -> Result<ModelVersionsResponse, String> {
        let tenant_paths = ensure_tenant_paths(&self.base_dir, tenant_id)?;
        let mut model_records = read_json_lines::<ModelRecord>(&tenant_paths.registry_file)?;
        model_records.sort_by(|left, right| right.registered_at_ms.cmp(&left.registered_at_ms));

        let target = model_records
            .iter()
            .find(|record| record.model_id == model_id)
            .ok_or_else(|| format!("model_id not found: {model_id}"))?
            .clone();
        let key = model_group_key(&target);

        let mut versions = model_records
            .into_iter()
            .filter(|record| model_group_key(record) == key)
            .collect::<Vec<_>>();
        versions.sort_by(|left, right| right.registered_at_ms.cmp(&left.registered_at_ms));

        let active_model_id = versions.first().map(|record| record.model_id.clone());
        let version_items = versions
            .into_iter()
            .map(|record| {
                let status = if active_model_id
                    .as_ref()
                    .map(|id| id == &record.model_id)
                    .unwrap_or(false)
                {
                    "active"
                } else {
                    "inactive"
                };
                ModelVersionItem {
                    model_id: record.model_id,
                    model_hash: record.model_hash,
                    source: model_source_label(&record.source).to_string(),
                    execution_mode: record.runtime_route.execution_mode,
                    runtime_target: record.runtime_route.runtime_target,
                    replay_policy: record.runtime_route.replay_policy,
                    rollout_stage: record.runtime_route.rollout.stage,
                    canary_percentage: record.runtime_route.rollout.canary_percentage,
                    rollback_enabled: record.runtime_route.rollout.rollback_enabled,
                    adapter_hint: record.runtime_route.adapter_hint,
                    snapshot_path: record.snapshot_path,
                    registered_at_ms: record.registered_at_ms,
                    numeric_precision_digits: record.numeric_precision_digits,
                    status: status.to_string(),
                }
            })
            .collect::<Vec<_>>();

        Ok(ModelVersionsResponse {
            tenant_id: tenant_id.to_string(),
            model_id: target.model_id,
            model_name: target.model_name,
            versions: version_items,
        })
    }

    pub fn update_model_rollout(
        &self,
        model_id: &str,
        request: UpdateRolloutRequest,
    ) -> Result<UpdateRolloutResponse, String> {
        let tenant_paths = ensure_tenant_paths(&self.base_dir, &request.tenant_id)?;
        let mut model_records = read_json_lines::<ModelRecord>(&tenant_paths.registry_file)?;

        let target_index = model_records
            .iter_mut()
            .position(|record| record.model_id == model_id)
            .ok_or_else(|| format!("model_id not found: {model_id}"))?;
        let target = &mut model_records[target_index];

        if target.runtime_route.execution_mode != ExecutionMode::External {
            return Err("rollout updates require execution_mode=external".to_string());
        }

        let mut canary_percentage = request
            .canary_percentage
            .unwrap_or(target.runtime_route.rollout.canary_percentage)
            .min(100);
        if request.rollout_stage != RolloutStage::Canary {
            canary_percentage = 100;
        }

        target.runtime_route.rollout = RolloutPolicy {
            stage: request.rollout_stage.clone(),
            canary_percentage,
            rollback_enabled: request
                .rollback_enabled
                .unwrap_or(target.runtime_route.rollout.rollback_enabled),
        };

        let response = UpdateRolloutResponse {
            tenant_id: request.tenant_id,
            model_id: model_id.to_string(),
            rollout_stage: target.runtime_route.rollout.stage.clone(),
            canary_percentage: target.runtime_route.rollout.canary_percentage,
            rollback_enabled: target.runtime_route.rollout.rollback_enabled,
            execution_mode: target.runtime_route.execution_mode.clone(),
            runtime_target: target.runtime_route.runtime_target.clone(),
        };

        write_json_lines(&tenant_paths.registry_file, &model_records)?;

        Ok(response)
    }

    pub fn list_connector_templates(
        &self,
        query: &ConnectorTemplatesQuery,
    ) -> ConnectorTemplatesResponse {
        let mut items = built_in_connector_templates();
        if let Some(runtime_target) = &query.runtime_target {
            items.retain(|t| &t.runtime_target == runtime_target);
        }
        if let Some(execution_mode) = &query.execution_mode {
            items.retain(|t| &t.execution_mode == execution_mode);
        }
        ConnectorTemplatesResponse {
            total: items.len(),
            items,
        }
    }

    pub fn list_connector_profiles(
        &self,
        query: &ConnectorProfilesQuery,
    ) -> Result<ConnectorProfilesResponse, String> {
        let tenant_paths = ensure_tenant_paths(&self.base_dir, &query.tenant_id)?;
        let mut items = read_json_lines::<ConnectorProfileRecord>(&tenant_paths.connector_profiles_file)?
            .into_iter()
            .filter(|record| {
                query
                    .model_id
                    .as_ref()
                    .map(|id| &record.model_id == id)
                    .unwrap_or(true)
            })
            .collect::<Vec<_>>();
        items.sort_by(|a, b| b.created_at_ms.cmp(&a.created_at_ms));
        let total = items.len();
        items.truncate(query.limit.unwrap_or(100).clamp(1, 1000));
        Ok(ConnectorProfilesResponse {
            tenant_id: query.tenant_id.clone(),
            total,
            items,
        })
    }

    pub fn validate_connector(
        &self,
        request: ValidateConnectorRequest,
    ) -> Result<ValidateConnectorResponse, String> {
        let templates = built_in_connector_templates();
        let template = templates
            .iter()
            .find(|t| t.template_id == request.connector_template_id)
            .ok_or_else(|| format!("unknown connector_template_id: {}", request.connector_template_id))?;

        let mut errors = Vec::<String>::new();
        let mut warnings = Vec::<String>::new();

        if template.runtime_target != request.runtime_target {
            errors.push(format!(
                "template runtime_target mismatch: expected {:?}, got {:?}",
                template.runtime_target, request.runtime_target
            ));
        }
        if template.execution_mode != request.execution_mode {
            errors.push(format!(
                "template execution_mode mismatch: expected {:?}, got {:?}",
                template.execution_mode, request.execution_mode
            ));
        }

        if request.execution_mode == ExecutionMode::External {
            let endpoint = request.external_endpoint.as_deref().unwrap_or("").trim();
            if endpoint.is_empty() {
                errors.push("external_endpoint is required for external execution".to_string());
            } else if let Err(error) = validate_external_endpoint(endpoint) {
                errors.push(error);
            }
        }

        let connector_config_raw = request
            .connector_config
            .clone()
            .unwrap_or(Value::Object(Default::default()));
        let connector_config_redacted = redact_connector_config(connector_config_raw.clone());
        let mapping_profile = request.mapping_profile.clone().unwrap_or_default();
        let (contract_required_paths, contract_optional_paths) =
            connector_contract_for_runtime(&request.runtime_target);
        let detected_input_paths = request
            .sample_input
            .as_ref()
            .map(detect_input_paths)
            .unwrap_or_default();
        let suggested_mapping_profile = request
            .sample_input
            .as_ref()
            .map(|sample| suggest_mapping_profile(sample, &request.runtime_target));

        for field in &template.required_config_fields {
            if value_by_path(&connector_config_raw, field).is_none() {
                errors.push(format!("missing required connector config field: {field}"));
            }
        }

        let mut seen_targets = std::collections::HashSet::<String>::new();
        for rule in &mapping_profile.rules {
            if rule.source_path.trim().is_empty() {
                errors.push("mapping rule source_path cannot be empty".to_string());
            }
            if rule.target_path.trim().is_empty() {
                errors.push("mapping rule target_path cannot be empty".to_string());
            }
            if !seen_targets.insert(rule.target_path.clone()) {
                errors.push(format!("duplicate mapping target_path: {}", rule.target_path));
            }
        }

        if let Some(sample_input) = &request.sample_input {
            if let Err(error) = apply_mapping_profile(sample_input, &mapping_profile) {
                errors.push(format!("mapping_profile invalid for sample_input: {error}"));
            }
            if mapping_profile.rules.is_empty() {
                if let Some(suggested) = &suggested_mapping_profile {
                    if suggested.rules.is_empty() {
                        warnings.push("sample_input provided but no mapping candidates were detected; use passthrough or add explicit mapping rules".to_string());
                    } else {
                        warnings.push(format!(
                            "no mapping rules configured; {} auto-suggested rule(s) available",
                            suggested.rules.len()
                        ));
                    }
                }
            }
        } else if mapping_profile.strict_mode && !mapping_profile.rules.is_empty() {
            warnings.push("strict_mode enabled without sample_input validation context".to_string());
        }

        Ok(ValidateConnectorResponse {
            valid: errors.is_empty(),
            errors,
            warnings,
            connector_config_redacted,
            mapping_rules_count: mapping_profile.rules.len(),
            contract_required_paths,
            contract_optional_paths,
            detected_input_paths,
            suggested_mapping_profile,
        })
    }

    pub fn test_connector(
        &self,
        request: ValidateConnectorRequest,
    ) -> Result<TestConnectorResponse, String> {
        let validation = self.validate_connector(request.clone())?;
        if !validation.valid {
            return Ok(TestConnectorResponse {
                valid: false,
                health_check_ok: false,
                infer_test_ok: false,
                health_check_status_code: None,
                infer_status_code: None,
                diagnostics: validation.errors,
            });
        }

        let endpoint = request.external_endpoint.as_deref().unwrap_or("").trim().to_string();
        if request.execution_mode != ExecutionMode::External || endpoint.is_empty() {
            return Ok(TestConnectorResponse {
                valid: true,
                health_check_ok: true,
                infer_test_ok: true,
                health_check_status_code: Some(200),
                infer_status_code: Some(200),
                diagnostics: vec!["internal execution mode: endpoint connectivity test skipped".to_string()],
            });
        }

        let timeout = std::time::Duration::from_secs(8);
        let agent: ureq::Agent = ureq::AgentBuilder::new().timeout(timeout).build();
        let health_endpoint = derive_health_endpoint(&endpoint);
        let mut diagnostics = Vec::<String>::new();

        let health = agent.get(&health_endpoint).call();
        let (health_check_ok, health_check_status_code) = match health {
            Ok(resp) => ((200..300).contains(&resp.status()), Some(resp.status())),
            Err(ureq::Error::Status(status, _)) => {
                diagnostics.push(format!("health check returned status {status}"));
                (false, Some(status))
            }
            Err(error) => {
                diagnostics.push(format!("health check failed: {error}"));
                (false, None)
            }
        };

        let mapping_profile = request.mapping_profile.unwrap_or_default();
        let sample_input = request.sample_input.unwrap_or_else(|| json!({ "ping": true }));
        let infer_input = apply_mapping_profile(&sample_input, &mapping_profile)?;
        let infer_payload = json!({
            "tenant_id": request.tenant_id,
            "model_id": "connector_test_model",
            "model_hash": "connector_test_hash",
            "trace_id": now_ms(),
            "request_hash": sha256_hex(canonical_json_string(&infer_input).as_bytes()),
            "runtime_target": request.runtime_target,
            "inputs": infer_input,
            "canonical_inputs": canonical_json_string(&infer_input),
        });

        let infer = agent.post(&endpoint).send_json(infer_payload);
        let (infer_test_ok, infer_status_code) = match infer {
            Ok(resp) => ((200..300).contains(&resp.status()), Some(resp.status())),
            Err(ureq::Error::Status(status, _)) => {
                diagnostics.push(format!("infer test returned status {status}"));
                (false, Some(status))
            }
            Err(error) => {
                diagnostics.push(format!("infer test failed: {error}"));
                (false, None)
            }
        };

        Ok(TestConnectorResponse {
            valid: health_check_ok && infer_test_ok,
            health_check_ok,
            infer_test_ok,
            health_check_status_code,
            infer_status_code,
            diagnostics,
        })
    }

    pub fn list_decisions(&self, query: &ListDecisionsQuery) -> Result<ListDecisionsResponse, String> {
        let tenant_paths = ensure_tenant_paths(&self.base_dir, &query.tenant_id)?;
        let mut decision_records = read_json_lines::<DecisionRecord>(&tenant_paths.decisions_file)?;
        let model_records = read_json_lines::<ModelRecord>(&tenant_paths.registry_file)?;

        let precision_by_model = model_records
            .into_iter()
            .map(|record| (record.model_id, record.numeric_precision_digits))
            .collect::<HashMap<_, _>>();

        decision_records.sort_by(|left, right| right.created_at_ms.cmp(&left.created_at_ms));

        let filtered = decision_records
            .into_iter()
            .filter(|record| {
                if let Some(model_id) = &query.model_id {
                    if &record.model_id != model_id {
                        return false;
                    }
                }
                if let Some(from_ms) = query.from_ms {
                    if record.created_at_ms < from_ms {
                        return false;
                    }
                }
                if let Some(to_ms) = query.to_ms {
                    if record.created_at_ms > to_ms {
                        return false;
                    }
                }
                if let Some(cursor) = query.cursor {
                    if record.created_at_ms >= cursor {
                        return false;
                    }
                }
                true
            })
            .collect::<Vec<_>>();

        let limit = query.limit.unwrap_or(50).clamp(1, 200);
        let total_filtered = filtered.len();
        let selected = filtered.into_iter().take(limit).collect::<Vec<_>>();
        let next_cursor = if total_filtered > selected.len() {
            selected.last().map(|record| record.created_at_ms)
        } else {
            None
        };

        let items = selected
            .into_iter()
            .map(|record| {
                let precision_level = precision_by_model
                    .get(&record.model_id)
                    .copied()
                    .unwrap_or(128);
                let replay_outcome = replay_outcome(&record);
                DecisionListItem {
                    decision_id: record.decision_id,
                    model_id: record.model_id,
                    timestamp_ms: record.created_at_ms,
                    input_summary: canonical_input_summary(&record.canonical_inputs),
                    output_score: record.output_score,
                    runtime_target: record.runtime_evidence.runtime_target,
                    execution_mode: record.runtime_evidence.execution_mode,
                    runtime_status: record.runtime_evidence.status,
                    runtime_latency_ms: record.runtime_evidence.latency_ms,
                    fallback_applied: record.runtime_evidence.fallback_applied,
                    replay_policy: record.runtime_evidence.replay_policy,
                    triggered_by: record.provenance.actor_id,
                    compliance_status: if record.compliance.compliant {
                        "compliant".to_string()
                    } else {
                        "non_compliant".to_string()
                    },
                    alteration_status: replay_outcome.alteration_status.to_string(),
                    replay_status: replay_outcome.replay_status.to_string(),
                    precision_level,
                }
            })
            .collect::<Vec<_>>();

        Ok(ListDecisionsResponse {
            tenant_id: query.tenant_id.clone(),
            next_cursor,
            items,
        })
    }

    pub fn decision_detail(
        &self,
        tenant_id: &str,
        decision_id: &str,
    ) -> Result<DecisionDetailResponse, String> {
        let tenant_paths = ensure_tenant_paths(&self.base_dir, tenant_id)?;
        let decision = self.load_decision_record(&tenant_paths.decisions_file, decision_id)?;
        let model = self.load_model_record(&tenant_paths.registry_file, &decision.model_id)?;

        let replay_payload = self.replay(tenant_id, decision_id)?;
        let audit_payload = self.audit(tenant_id, decision_id)?;
        let replay_status = replay_payload.replay_status.clone();
        let model_version_status = self.model_version_status(tenant_id, &decision.model_id)?;

        let threshold = decision.decision_threshold;
        let classification = if decision.output_score >= threshold {
            "positive"
        } else {
            "negative"
        };
        let execution_time_ms = decision
            .timestamp_end
            .saturating_sub(decision.timestamp_start)
            .saturating_add(1);

        let input_payload = if decision.input_payload.is_null() {
            serde_json::from_str::<Value>(&decision.canonical_inputs)
                .unwrap_or_else(|_| Value::String(decision.canonical_inputs.clone()))
        } else {
            decision.input_payload.clone()
        };
        let input_modality = normalize_modality_envelope(
            &input_payload,
            decision.input_modality.clone(),
            &tenant_paths.decision_artifacts_dir,
            decision_id,
            "input",
        );
        let output_modality = normalize_modality_envelope(
            &decision.output_payload,
            decision.output_modality.clone(),
            &tenant_paths.decision_artifacts_dir,
            decision_id,
            "output",
        );

        let summary = DecisionDetailSummary {
            tenant_id: tenant_id.to_string(),
            decision_id: decision.decision_id.clone(),
            model_id: decision.model_id.clone(),
            model_name: model.model_name.clone(),
            model_hash: decision.model_hash.clone(),
            timestamp_start: decision.timestamp_start,
            timestamp_end: decision.timestamp_end,
            triggered_by: decision.provenance.actor_id.clone(),
            actor_role: decision.provenance.actor_role.clone(),
            source_system: decision.provenance.source_system.clone(),
            request_id: decision.provenance.request_id.clone(),
            purpose_of_use: decision.provenance.purpose_of_use.clone(),
            runtime_target: decision.runtime_evidence.runtime_target.clone(),
            execution_mode: decision.runtime_evidence.execution_mode.clone(),
            model_version_status,
            compliance_status: if decision.compliance.compliant {
                "compliant".to_string()
            } else {
                "non_compliant".to_string()
            },
            consent_status: decision.compliance.consent_status.clone(),
            was_altered: audit_payload.was_altered,
            replay_status,
            precision_level: model.numeric_precision_digits,
        };

        let rendered_metrics = RenderedOutputMetrics {
            risk_score: decision.output_score,
            threshold,
            classification: classification.to_string(),
            confidence_margin: (decision.output_score - threshold).abs(),
            execution_time_ms,
        };

        let technical_metadata = TechnicalMetadata {
            model_sha256_hash: decision.model_hash.clone(),
            output_fingerprint: decision.output_fingerprint.clone(),
            trace_id: decision.trace_id,
            event_time_ms: decision.event_time_ms,
            arrival_time_ms: decision.arrival_time_ms,
            event_timezone: decision.event_timezone.clone(),
            event_timezone_offset_minutes: decision.event_timezone_offset_minutes,
            event_latency_ms: decision.event_latency_ms,
            container_id: decision.container_id,
            op_code: decision.op_code,
            param: decision.param,
            state: decision.state,
            shift_k: decision.shift_k,
            global_op: decision.global_op,
            global_param: decision.global_param,
            kernel_event_count: decision.kernel_event_count,
            decision_record_hash: audit_payload.decision_record_hash.clone(),
            temporal_event_hash: audit_payload.temporal_event_hash.clone(),
            temporal_event_count: audit_payload.temporal_event_count,
            snapshot_ok: audit_payload.integrity.snapshot_ok,
            local_source_ok: audit_payload.integrity.local_source_ok,
            local_source_drift_detected: matches!(audit_payload.integrity.local_source_ok, Some(false)),
            policy_version: decision.compliance.policy_version.clone(),
            compliance_failed_rules: decision.compliance.failed_rules.clone(),
            reviewer_id: decision.compliance.reviewer_id.clone(),
            override_reason: decision.compliance.override_reason.clone(),
            patient_pseudonym: decision.clinical_context.patient_pseudonym.clone(),
            encounter_id: decision.clinical_context.encounter_id.clone(),
            order_id: decision.clinical_context.order_id.clone(),
            runtime_evidence: decision.runtime_evidence.clone(),
        };

        let mut raw_json = RawJsonPayload {
            input_payload,
            canonical_inputs: decision.canonical_inputs.clone(),
            output_payload: if decision.output_payload.is_null() {
                json!({
                    "score": decision.output_score,
                    "classification": classification,
                    "threshold": threshold,
                    "output_fingerprint": decision.output_fingerprint,
                    "execution_time_ms": execution_time_ms,
                })
            } else {
                decision.output_payload.clone()
            },
            input_modality,
            output_modality,
            runtime_evidence: decision.runtime_evidence,
            provenance: decision.provenance,
            synthesis_provenance: decision.synthesis_provenance.clone(),
            clinical_context: decision.clinical_context,
            compliance: decision.compliance,
            replay_payload,
            audit_payload,
        };

        let mut technical_metadata = technical_metadata;
        let projection = self.apply_view_projection(&mut raw_json, &mut technical_metadata);
        self.record_sensitive_access_event(tenant_id, decision_id, "/decisions/{decision_id}", &projection)?;

        Ok(DecisionDetailResponse {
            summary,
            rendered_metrics,
            technical_metadata,
            raw_json,
            projection,
        })
    }

    pub fn list_decision_artifacts(
        &self,
        tenant_id: &str,
        decision_id: &str,
    ) -> Result<DecisionArtifactsResponse, String> {
        let tenant_paths = ensure_tenant_paths(&self.base_dir, tenant_id)?;
        let decision = self.load_decision_record(&tenant_paths.decisions_file, decision_id)?;
        let input_payload = if decision.input_payload.is_null() {
            serde_json::from_str::<Value>(&decision.canonical_inputs)
                .unwrap_or_else(|_| Value::String(decision.canonical_inputs.clone()))
        } else {
            decision.input_payload.clone()
        };
        let input_modality = normalize_modality_envelope(
            &input_payload,
            decision.input_modality,
            &tenant_paths.decision_artifacts_dir,
            decision_id,
            "input",
        );
        let output_modality = normalize_modality_envelope(
            &decision.output_payload,
            decision.output_modality,
            &tenant_paths.decision_artifacts_dir,
            decision_id,
            "output",
        );
        let mut items = input_modality.artifact_refs;
        items.extend(output_modality.artifact_refs);
        Ok(DecisionArtifactsResponse {
            tenant_id: tenant_id.to_string(),
            decision_id: decision_id.to_string(),
            total: items.len(),
            items,
        })
    }

    pub fn read_decision_artifact(
        &self,
        tenant_id: &str,
        decision_id: &str,
        artifact_id: &str,
        actor: Option<&str>,
        reason: Option<&str>,
    ) -> Result<(ArtifactReference, Vec<u8>), String> {
        let tenant_paths = ensure_tenant_paths(&self.base_dir, tenant_id)?;
        let decision = self.load_decision_record(&tenant_paths.decisions_file, decision_id)?;
        let input_payload = if decision.input_payload.is_null() {
            serde_json::from_str::<Value>(&decision.canonical_inputs)
                .unwrap_or_else(|_| Value::String(decision.canonical_inputs.clone()))
        } else {
            decision.input_payload.clone()
        };
        let input_modality = normalize_modality_envelope(
            &input_payload,
            decision.input_modality,
            &tenant_paths.decision_artifacts_dir,
            decision_id,
            "input",
        );
        let output_modality = normalize_modality_envelope(
            &decision.output_payload,
            decision.output_modality,
            &tenant_paths.decision_artifacts_dir,
            decision_id,
            "output",
        );
        let mut refs = input_modality.artifact_refs;
        refs.extend(output_modality.artifact_refs);
        let reference = refs
            .into_iter()
            .find(|item| item.artifact_id == artifact_id)
            .ok_or_else(|| format!("artifact_id not found: {artifact_id}"))?;

        if self.current_view_mode() == ViewMode::Safe {
            return Err("artifact binary access is disabled in safe mode".to_string());
        }

        let artifact_path = tenant_paths
            .decisions_file
            .parent()
            .map(|dir| dir.join(&reference.relative_path))
            .ok_or_else(|| "failed to resolve artifact path".to_string())?;
        let bytes = fs::read(&artifact_path)
            .map_err(|e| format!("failed to read artifact {}: {e}", artifact_path.display()))?;

        self.record_artifact_access_event(
            tenant_id,
            decision_id,
            artifact_id,
            actor.unwrap_or("api_client"),
            reason.unwrap_or("artifact_retrieval"),
        )?;

        Ok((reference, bytes))
    }

    /// Ingest a pre-computed decision from an external model.
    /// Used in decoupled mode where models run outside IFAY and push results.
    pub fn ingest_decision(
        &self,
        request: IngestDecisionRequest,
    ) -> Result<IngestDecisionResponse, String> {
        let tenant_paths = ensure_tenant_paths(&self.base_dir, &request.tenant_id)?;
        let model = self.load_model_record(&tenant_paths.registry_file, &request.model_id)?;
        let integrity = self.verify_model_integrity(&model)?;

        if !matches!(model.source, ModelSource::ExternalProxy) {
            return Err(
                "ingest_decision is only available for models registered with external_proxy source"
                    .to_string(),
            );
        }

        let arrival_time_ms = now_ms();
        let (event_timezone, event_timezone_offset_minutes) =
            normalize_event_timezone(request.event_timezone.as_deref())?;
        let source_event_time_ms = request.event_time_ms.unwrap_or(arrival_time_ms);
        let event_time_ms =
            normalize_event_time_to_utc(source_event_time_ms, event_timezone_offset_minutes);
        if event_time_ms > arrival_time_ms {
            return Err(
                "event_time_ms cannot be in the future relative to arrival_time_ms".to_string(),
            );
        }
        let event_latency_ms = arrival_time_ms.saturating_sub(event_time_ms);

        // Apply mapping profile to inputs before hashing
        let mapped_inputs = apply_mapping_profile(&request.inputs, &model.mapping_profile)?;
        let canonical_inputs = canonical_json_string(&mapped_inputs);
        let output_canonical = canonical_json_string(&request.outputs);
        let output_fingerprint = sha256_hex(output_canonical.as_bytes());

        let decision_id = Uuid::new_v4().to_string();
        let trace_id = now_ms();

        let input_modality = build_modality_envelope(
            &request.inputs,
            &tenant_paths.decision_artifacts_dir,
            &decision_id,
            "input",
        )?;
        let output_modality = build_modality_envelope(
            &request.outputs,
            &tenant_paths.decision_artifacts_dir,
            &decision_id,
            "output",
        )?;

        let runtime_evidence = RuntimeEvidence {
            runtime_target: RuntimeTarget::LocalMicroservice,
            runtime_version: request.runtime_version.clone(),
            runtime_image_digest: None,
            adapter_name: "ingest_decision".to_string(),
            execution_mode: ExecutionMode::External,
            replay_policy: ReplayPolicy::AttestedOnly,
            request_hash: sha256_hex(canonical_inputs.as_bytes()),
            attempts: 1,
            latency_ms: request.model_latency_ms.unwrap_or(0),
            fallback_applied: false,
            circuit_state: "n/a".to_string(),
            status: "external_ingested".to_string(),
            shadow_score: None,
            shadow_output_fingerprint: None,
            shadow_match: None,
            external_endpoint: None,
            upstream_model_id: None,
            upstream_status_code: None,
        };

        let provenance = ProvenanceContext {
            actor_id: request.actor_id.clone().unwrap_or_else(|| "external".to_string()),
            actor_role: request.actor_role.clone().unwrap_or_else(|| "model_service".to_string()),
            source_system: request.source_system.clone().unwrap_or_else(|| "external".to_string()),
            request_id: request.request_id.clone().unwrap_or_else(|| decision_id.clone()),
            purpose_of_use: "external_ingest".to_string(),
            triggered_at_ms: arrival_time_ms,
        };

        let compliance = ComplianceContext {
            compliant: true,
            policy_version: "external_ingest/1.0".to_string(),
            consent_status: "not_applicable".to_string(),
            failed_rules: vec![],
            reviewer_id: None,
            override_reason: None,
            evaluated_at_ms: arrival_time_ms,
        };

        let decision = DecisionRecord {
            tenant_id: request.tenant_id.clone(),
            decision_id: decision_id.clone(),
            model_id: model.model_id.clone(),
            model_hash: model.model_hash.clone(),
            trace_id,
            timestamp_start: arrival_time_ms,
            timestamp_end: arrival_time_ms,
            container_id: 0,
            op_code: 0,
            param: 0,
            state: 0,
            shift_k: 0,
            global_op: 0,
            global_param: 0,
            canonical_inputs,
            event_time_ms,
            arrival_time_ms,
            event_timezone: event_timezone.clone(),
            event_timezone_offset_minutes,
            event_latency_ms,
            input_payload: request.inputs,
            output_score: request.score,
            decision_threshold: 0.5,
            model_registered_at_ms: model.registered_at_ms,
            output_fingerprint: output_fingerprint.clone(),
            output_payload: request.outputs,
            input_modality,
            output_modality,
            kernel_event_count: 0,
            runtime_evidence,
            provenance,
            synthesis_provenance: None,
            clinical_context: ClinicalContext::default(),
            compliance,
            created_at_ms: now_ms(),
        };

        append_json_line(&tenant_paths.decisions_file, &decision)?;
        self.append_audit_chain_event(
            &request.tenant_id,
            "decision_ingested",
            Some(&decision_id),
            &json!({
                "model_id": &model.model_id,
                "source": "external_proxy",
                "event_time_ms": event_time_ms,
                "arrival_time_ms": arrival_time_ms,
                "external_trace_id": request.external_trace_id,
            }),
        )?;

        Ok(IngestDecisionResponse {
            tenant_id: request.tenant_id,
            decision_id,
            model_id: model.model_id,
            event_time_ms,
            arrival_time_ms,
            output_fingerprint,
            integrity,
        })
    }

    pub fn ingest_outcome(
        &self,
        request: OutcomeIngestRequest,
    ) -> Result<OutcomeIngestResponse, String> {
        let tenant_paths = ensure_tenant_paths(&self.base_dir, &request.tenant_id)?;
        let decision = self.load_decision_record(&tenant_paths.decisions_file, &request.decision_id)?;
        if request.outcome_time_ms < decision.arrival_time_ms {
            return Err("outcome_time_ms cannot be earlier than decision arrival_time_ms".to_string());
        }

        let record = OutcomeRecord {
            tenant_id: request.tenant_id.clone(),
            decision_id: request.decision_id.clone(),
            model_id: decision.model_id.clone(),
            outcome_label: request.outcome_label,
            outcome_time_ms: request.outcome_time_ms,
            outcome_type: request.outcome_type,
            follow_up_complete: request.follow_up_complete.unwrap_or(false),
            recorded_at_ms: now_ms(),
        };
        append_json_line(&tenant_paths.outcomes_file, &record)?;
        self.append_audit_chain_event(
            &request.tenant_id,
            "outcome_ingested",
            Some(&request.decision_id),
            &json!({
                "model_id": decision.model_id,
                "outcome_label": record.outcome_label,
                "outcome_time_ms": record.outcome_time_ms,
                "follow_up_complete": record.follow_up_complete,
            }),
        )?;

        Ok(OutcomeIngestResponse {
            tenant_id: request.tenant_id,
            decision_id: record.decision_id,
            model_id: record.model_id,
            recorded_at_ms: record.recorded_at_ms,
            integrity_status: "recorded".to_string(),
        })
    }

    pub fn ingest_intervention(
        &self,
        request: InterventionIngestRequest,
    ) -> Result<InterventionIngestResponse, String> {
        let tenant_paths = ensure_tenant_paths(&self.base_dir, &request.tenant_id)?;
        let decision = self.load_decision_record(&tenant_paths.decisions_file, &request.decision_id)?;
        if request.intervention_time_ms < decision.arrival_time_ms {
            return Err("intervention_time_ms cannot be earlier than decision arrival_time_ms".to_string());
        }
        if request.intervention_type.trim().is_empty() {
            return Err("intervention_type cannot be empty".to_string());
        }

        let record = InterventionRecord {
            tenant_id: request.tenant_id.clone(),
            decision_id: request.decision_id.clone(),
            model_id: decision.model_id.clone(),
            intervention_time_ms: request.intervention_time_ms,
            intervention_type: request.intervention_type,
            actor_id: request.actor_id,
            notes: request.notes,
            recorded_at_ms: now_ms(),
        };
        append_json_line(&tenant_paths.interventions_file, &record)?;
        self.append_audit_chain_event(
            &request.tenant_id,
            "intervention_ingested",
            Some(&request.decision_id),
            &json!({
                "model_id": decision.model_id,
                "intervention_time_ms": record.intervention_time_ms,
                "intervention_type": record.intervention_type,
            }),
        )?;

        Ok(InterventionIngestResponse {
            tenant_id: request.tenant_id,
            decision_id: record.decision_id,
            model_id: record.model_id,
            recorded_at_ms: record.recorded_at_ms,
            integrity_status: "recorded".to_string(),
        })
    }

    pub fn compute_metric_snapshot(
        &self,
        request: ComputeMetricSnapshotRequest,
    ) -> Result<ComputeMetricSnapshotResponse, String> {
        let tenant_paths = ensure_tenant_paths(&self.base_dir, &request.tenant_id)?;
        let now = now_ms();
        let window_days = request.window_days.unwrap_or(30).clamp(1, 365);
        let window_ms = u64::from(window_days) * 24 * 60 * 60 * 1000;
        let window_start_ms = now.saturating_sub(window_ms);
        let min_follow_up_ms = request.min_follow_up_ms.unwrap_or(0);

        let decisions = read_json_lines::<DecisionRecord>(&tenant_paths.decisions_file)?
            .into_iter()
            .filter(|d| d.created_at_ms >= window_start_ms && d.created_at_ms <= now)
            .filter(|d| request.model_id.as_ref().map(|mid| &d.model_id == mid).unwrap_or(true))
            .collect::<Vec<_>>();

        let outcomes = read_json_lines::<OutcomeRecord>(&tenant_paths.outcomes_file)?;
        let interventions = read_json_lines::<InterventionRecord>(&tenant_paths.interventions_file)?;

        let outcome_by_decision = outcomes
            .into_iter()
            .map(|o| (o.decision_id.clone(), o))
            .collect::<HashMap<_, _>>();

        let intervention_count = interventions
            .into_iter()
            .filter(|i| request.model_id.as_ref().map(|mid| &i.model_id == mid).unwrap_or(true))
            .filter(|i| i.recorded_at_ms >= window_start_ms && i.recorded_at_ms <= now)
            .count();

        let mut labeled = Vec::<(f64, bool, f64)>::new();
        for decision in &decisions {
            let Some(outcome) = outcome_by_decision.get(&decision.decision_id) else {
                continue;
            };
            let matured = outcome.follow_up_complete
                || now >= decision.arrival_time_ms.saturating_add(min_follow_up_ms);
            if !matured {
                continue;
            }
            labeled.push((
                decision.output_score,
                outcome.outcome_label,
                decision.decision_threshold,
            ));
        }

        let mature_labeled_count = labeled.len();
        let positive_count = labeled.iter().filter(|(_, y, _)| *y).count();
        let auc = compute_auc(&labeled);
        let calibration_ece = compute_ece(&labeled, 10);
        let (sensitivity, specificity) = compute_sensitivity_specificity(&labeled);
        let intervention_rate = if decisions.is_empty() {
            None
        } else {
            Some(intervention_count as f64 / decisions.len() as f64)
        };

        let locked_threshold = labeled
            .first()
            .map(|(_, _, t)| *t)
            .unwrap_or(0.65);
        let model_registered_at_ms = decisions.first().map(|d| d.model_registered_at_ms);

        let snapshot = MetricSnapshotRecord {
            snapshot_id: Uuid::new_v4().to_string(),
            tenant_id: request.tenant_id.clone(),
            model_id: request.model_id.clone(),
            window_start_ms,
            window_end_ms: now,
            min_follow_up_ms,
            total_decisions: decisions.len(),
            mature_labeled_count,
            positive_count,
            intervention_count,
            auc,
            calibration_ece,
            sensitivity,
            specificity,
            intervention_rate,
            locked_threshold,
            model_registered_at_ms,
            computed_at_ms: now,
        };

        append_json_line(&tenant_paths.metric_snapshots_file, &snapshot)?;
        self.append_audit_chain_event(
            &request.tenant_id,
            "metric_snapshot_computed",
            None,
            &json!({
                "snapshot_id": snapshot.snapshot_id,
                "model_id": snapshot.model_id,
                "window_start_ms": snapshot.window_start_ms,
                "window_end_ms": snapshot.window_end_ms,
                "total_decisions": snapshot.total_decisions,
                "mature_labeled_count": snapshot.mature_labeled_count,
            }),
        )?;

        Ok(ComputeMetricSnapshotResponse { snapshot })
    }

    pub fn list_metric_snapshots(
        &self,
        query: &MetricSnapshotsQuery,
    ) -> Result<MetricSnapshotsResponse, String> {
        let tenant_paths = ensure_tenant_paths(&self.base_dir, &query.tenant_id)?;
        let mut items = read_json_lines::<MetricSnapshotRecord>(&tenant_paths.metric_snapshots_file)?
            .into_iter()
            .filter(|s| query.model_id.as_ref().map(|m| s.model_id.as_ref() == Some(m)).unwrap_or(true))
            .collect::<Vec<_>>();
        items.sort_by(|a, b| b.computed_at_ms.cmp(&a.computed_at_ms));
        let total = items.len();
        items.truncate(query.limit.unwrap_or(100).clamp(1, 1000));
        Ok(MetricSnapshotsResponse {
            tenant_id: query.tenant_id.clone(),
            total,
            items,
        })
    }

    pub fn compute_phase3_analytics(
        &self,
        request: ComputePhase3AnalyticsRequest,
    ) -> Result<ComputePhase3AnalyticsResponse, String> {
        let tenant_paths = ensure_tenant_paths(&self.base_dir, &request.tenant_id)?;
        let now = now_ms();
        let analysis_days = request.analysis_window_days.unwrap_or(180).clamp(30, 720);
        let baseline_days = request.baseline_window_days.unwrap_or(90).clamp(30, 720);
        let analysis_start = now.saturating_sub(u64::from(analysis_days) * 24 * 60 * 60 * 1000);
        let baseline_start = analysis_start.saturating_sub(u64::from(baseline_days) * 24 * 60 * 60 * 1000);

        let decisions = read_json_lines::<DecisionRecord>(&tenant_paths.decisions_file)?
            .into_iter()
            .filter(|d| d.created_at_ms >= baseline_start && d.created_at_ms <= now)
            .filter(|d| request.model_id.as_ref().map(|mid| &d.model_id == mid).unwrap_or(true))
            .collect::<Vec<_>>();

        let outcomes = read_json_lines::<OutcomeRecord>(&tenant_paths.outcomes_file)?
            .into_iter()
            .map(|o| (o.decision_id.clone(), o))
            .collect::<HashMap<_, _>>();

        let interventions = read_json_lines::<InterventionRecord>(&tenant_paths.interventions_file)?
            .into_iter()
            .filter(|i| request.model_id.as_ref().map(|mid| &i.model_id == mid).unwrap_or(true))
            .collect::<Vec<_>>();

        let mut months = HashMap::<u64, Vec<(f64, bool, f64)>>::new();
        let mut months_total = HashMap::<u64, usize>::new();
        let mut subgroup_points = HashMap::<(u64, String), Vec<(f64, bool, f64)>>::new();

        for d in &decisions {
            if d.created_at_ms < analysis_start {
                continue;
            }
            let month = month_bucket_start_ms(d.created_at_ms);
            *months_total.entry(month).or_insert(0) += 1;
            if let Some(o) = outcomes.get(&d.decision_id) {
                if !o.follow_up_complete {
                    continue;
                }
                months
                    .entry(month)
                    .or_default()
                    .push((d.output_score, o.outcome_label, d.decision_threshold));

                let subgroup = extract_subgroup_key(&d.input_payload);
                subgroup_points
                    .entry((month, subgroup))
                    .or_default()
                    .push((d.output_score, o.outcome_label, d.decision_threshold));
            }
        }

        let mut monthly_performance = months_total
            .iter()
            .map(|(month, total)| {
                let labeled = months.get(month).cloned().unwrap_or_default();
                let (sensitivity, specificity) = compute_sensitivity_specificity(&labeled);
                MonthlyPerformancePoint {
                    month_start_ms: *month,
                    total_decisions: *total,
                    mature_labeled_count: labeled.len(),
                    auc: compute_auc(&labeled),
                    calibration_ece: compute_ece(&labeled, 10),
                    sensitivity,
                    specificity,
                }
            })
            .collect::<Vec<_>>();
        monthly_performance.sort_by(|a, b| a.month_start_ms.cmp(&b.month_start_ms));

        let global_by_month = monthly_performance
            .iter()
            .map(|m| (m.month_start_ms, m.clone()))
            .collect::<HashMap<_, _>>();

        let mut subgroup_fairness = subgroup_points
            .into_iter()
            .map(|((month, subgroup), labeled)| {
                let auc = compute_auc(&labeled);
                let (sensitivity, specificity) = compute_sensitivity_specificity(&labeled);
                let global = global_by_month.get(&month);
                SubgroupFairnessPoint {
                    month_start_ms: month,
                    subgroup,
                    mature_labeled_count: labeled.len(),
                    auc,
                    sensitivity,
                    specificity,
                    auc_gap_vs_global: auc.and_then(|v| global.and_then(|g| g.auc.map(|gv| (v - gv).abs()))),
                    sensitivity_gap_vs_global: sensitivity
                        .and_then(|v| global.and_then(|g| g.sensitivity.map(|gv| (v - gv).abs()))),
                    specificity_gap_vs_global: specificity
                        .and_then(|v| global.and_then(|g| g.specificity.map(|gv| (v - gv).abs()))),
                }
            })
            .collect::<Vec<_>>();
        subgroup_fairness.sort_by(|a, b| {
            a.month_start_ms
                .cmp(&b.month_start_ms)
                .then_with(|| a.subgroup.cmp(&b.subgroup))
        });

        let data_drift_score = drift_score_data(&decisions, baseline_start, analysis_start, now);
        let concept_drift_score = drift_score_concept(
            &decisions,
            &outcomes,
            baseline_start,
            analysis_start,
            now,
        );
        let policy_drift_score = drift_score_policy(&interventions, baseline_start, analysis_start, now);

        let drift_signals = DriftSignals {
            data_drift_flag: data_drift_score.map(|v| v >= 0.2).unwrap_or(false),
            concept_drift_flag: concept_drift_score.map(|v| v >= 0.15).unwrap_or(false),
            policy_drift_flag: policy_drift_score.map(|v| v >= 0.2).unwrap_or(false),
            data_drift_score,
            concept_drift_score,
            policy_drift_score,
        };

        let snapshot = Phase3AnalyticsSnapshotRecord {
            snapshot_id: Uuid::new_v4().to_string(),
            tenant_id: request.tenant_id.clone(),
            model_id: request.model_id.clone(),
            baseline_window_days: baseline_days,
            analysis_window_days: analysis_days,
            months_covered: monthly_performance.len(),
            monthly_performance,
            subgroup_fairness,
            drift_signals,
            computed_at_ms: now,
        };

        append_json_line(&tenant_paths.phase3_analytics_file, &snapshot)?;
        self.append_audit_chain_event(
            &request.tenant_id,
            "phase3_analytics_computed",
            None,
            &json!({
                "snapshot_id": snapshot.snapshot_id,
                "model_id": snapshot.model_id,
                "months_covered": snapshot.months_covered,
                "data_drift_score": snapshot.drift_signals.data_drift_score,
                "concept_drift_score": snapshot.drift_signals.concept_drift_score,
                "policy_drift_score": snapshot.drift_signals.policy_drift_score,
            }),
        )?;

        Ok(ComputePhase3AnalyticsResponse { snapshot })
    }

    pub fn list_phase3_analytics(
        &self,
        query: &Phase3AnalyticsQuery,
    ) -> Result<Phase3AnalyticsResponse, String> {
        let tenant_paths = ensure_tenant_paths(&self.base_dir, &query.tenant_id)?;
        let mut items = read_json_lines::<Phase3AnalyticsSnapshotRecord>(&tenant_paths.phase3_analytics_file)?
            .into_iter()
            .filter(|s| query.model_id.as_ref().map(|m| s.model_id.as_ref() == Some(m)).unwrap_or(true))
            .collect::<Vec<_>>();
        items.sort_by(|a, b| b.computed_at_ms.cmp(&a.computed_at_ms));
        let total = items.len();
        items.truncate(query.limit.unwrap_or(100).clamp(1, 1000));
        Ok(Phase3AnalyticsResponse {
            tenant_id: query.tenant_id.clone(),
            total,
            items,
        })
    }

    pub fn compute_phase4_operational(
        &self,
        request: ComputePhase4OperationalRequest,
    ) -> Result<ComputePhase4OperationalResponse, String> {
        let tenant_paths = ensure_tenant_paths(&self.base_dir, &request.tenant_id)?;
        let now = now_ms();
        let window_days = request.window_days.unwrap_or(90).clamp(7, 730);
        let horizon_ms = request.horizon_ms.unwrap_or(24 * 60 * 60 * 1000).clamp(60_000, 30 * 24 * 60 * 60 * 1000);
        let window_start_ms = now.saturating_sub(u64::from(window_days) * 24 * 60 * 60 * 1000);

        let decisions = read_json_lines::<DecisionRecord>(&tenant_paths.decisions_file)?
            .into_iter()
            .filter(|d| d.created_at_ms >= window_start_ms && d.created_at_ms <= now)
            .filter(|d| request.model_id.as_ref().map(|m| &d.model_id == m).unwrap_or(true))
            .collect::<Vec<_>>();

        let outcomes = read_json_lines::<OutcomeRecord>(&tenant_paths.outcomes_file)?
            .into_iter()
            .map(|o| (o.decision_id.clone(), o))
            .collect::<HashMap<_, _>>();

        let interventions = read_json_lines::<InterventionRecord>(&tenant_paths.interventions_file)?
            .into_iter()
            .filter(|i| request.model_id.as_ref().map(|m| &i.model_id == m).unwrap_or(true))
            .collect::<Vec<_>>();

        let mut earliest_intervention_by_decision = HashMap::<String, InterventionRecord>::new();
        let mut override_count = 0usize;
        for intervention in interventions {
            if intervention.intervention_type.to_ascii_lowercase().contains("override") {
                override_count = override_count.saturating_add(1);
            }
            match earliest_intervention_by_decision.get(&intervention.decision_id) {
                Some(existing) if existing.intervention_time_ms <= intervention.intervention_time_ms => {}
                _ => {
                    earliest_intervention_by_decision
                        .insert(intervention.decision_id.clone(), intervention);
                }
            }
        }

        let mut alert_count = 0usize;
        let mut response_latencies_ms = Vec::<u64>::new();
        let mut treated_count = 0usize;
        let mut untreated_count = 0usize;

        let mut treated_pos = 0usize;
        let mut untreated_pos = 0usize;
        let mut treated_labeled = 0usize;
        let mut untreated_labeled = 0usize;

        let mut treated_fp = 0usize;
        let mut untreated_fp = 0usize;
        let mut treated_pred_pos = 0usize;
        let mut untreated_pred_pos = 0usize;

        let mut treated_event_horizon = 0usize;
        let mut untreated_event_horizon = 0usize;

        for decision in &decisions {
            let predicted_positive = decision.output_score >= decision.decision_threshold;
            if predicted_positive {
                alert_count = alert_count.saturating_add(1);
            }

            let treated = earliest_intervention_by_decision
                .get(&decision.decision_id)
                .map(|i| i.intervention_time_ms <= decision.arrival_time_ms.saturating_add(horizon_ms))
                .unwrap_or(false);

            if let Some(intervention) = earliest_intervention_by_decision.get(&decision.decision_id) {
                response_latencies_ms.push(
                    intervention
                        .intervention_time_ms
                        .saturating_sub(decision.arrival_time_ms),
                );
            }

            if treated {
                treated_count = treated_count.saturating_add(1);
            } else {
                untreated_count = untreated_count.saturating_add(1);
            }

            let Some(outcome) = outcomes.get(&decision.decision_id) else {
                continue;
            };
            if !outcome.follow_up_complete {
                continue;
            }

            if treated {
                treated_labeled = treated_labeled.saturating_add(1);
                if outcome.outcome_label {
                    treated_pos = treated_pos.saturating_add(1);
                }
                if predicted_positive {
                    treated_pred_pos = treated_pred_pos.saturating_add(1);
                    if !outcome.outcome_label {
                        treated_fp = treated_fp.saturating_add(1);
                    }
                }
                if outcome.outcome_label
                    && outcome.outcome_time_ms <= decision.arrival_time_ms.saturating_add(horizon_ms)
                {
                    treated_event_horizon = treated_event_horizon.saturating_add(1);
                }
            } else {
                untreated_labeled = untreated_labeled.saturating_add(1);
                if outcome.outcome_label {
                    untreated_pos = untreated_pos.saturating_add(1);
                }
                if predicted_positive {
                    untreated_pred_pos = untreated_pred_pos.saturating_add(1);
                    if !outcome.outcome_label {
                        untreated_fp = untreated_fp.saturating_add(1);
                    }
                }
                if outcome.outcome_label
                    && outcome.outcome_time_ms <= decision.arrival_time_ms.saturating_add(horizon_ms)
                {
                    untreated_event_horizon = untreated_event_horizon.saturating_add(1);
                }
            }
        }

        let median_response_latency_ms = median_u64(&mut response_latencies_ms);
        let treated_positive_outcome_rate = ratio(treated_pos, treated_labeled);
        let untreated_positive_outcome_rate = ratio(untreated_pos, untreated_labeled);
        let treated_false_positive_rate = ratio(treated_fp, treated_pred_pos);
        let untreated_false_positive_rate = ratio(untreated_fp, untreated_pred_pos);
        let counterfactual_fp_reduction_estimate = match (untreated_false_positive_rate, treated_false_positive_rate) {
            (Some(u), Some(t)) => Some((u - t).max(-1.0)),
            _ => None,
        };

        let snapshot = Phase4OperationalSnapshotRecord {
            snapshot_id: Uuid::new_v4().to_string(),
            tenant_id: request.tenant_id.clone(),
            model_id: request.model_id.clone(),
            window_start_ms,
            window_end_ms: now,
            horizon_ms,
            total_decisions: decisions.len(),
            alert_count,
            override_count,
            median_response_latency_ms,
            treated_count,
            untreated_count,
            treated_positive_outcome_rate,
            untreated_positive_outcome_rate,
            treated_false_positive_rate,
            untreated_false_positive_rate,
            counterfactual_fp_reduction_estimate,
            treated_event_within_horizon_rate: ratio(treated_event_horizon, treated_labeled),
            untreated_event_within_horizon_rate: ratio(untreated_event_horizon, untreated_labeled),
            computed_at_ms: now,
        };

        append_json_line(&tenant_paths.phase4_operational_file, &snapshot)?;
        self.append_audit_chain_event(
            &request.tenant_id,
            "phase4_operational_computed",
            None,
            &json!({
                "snapshot_id": snapshot.snapshot_id,
                "model_id": snapshot.model_id,
                "total_decisions": snapshot.total_decisions,
                "alert_count": snapshot.alert_count,
                "override_count": snapshot.override_count,
                "counterfactual_fp_reduction_estimate": snapshot.counterfactual_fp_reduction_estimate,
            }),
        )?;

        Ok(ComputePhase4OperationalResponse { snapshot })
    }

    pub fn list_phase4_operational(
        &self,
        query: &Phase4OperationalQuery,
    ) -> Result<Phase4OperationalResponse, String> {
        let tenant_paths = ensure_tenant_paths(&self.base_dir, &query.tenant_id)?;
        let mut items = read_json_lines::<Phase4OperationalSnapshotRecord>(&tenant_paths.phase4_operational_file)?
            .into_iter()
            .filter(|s| query.model_id.as_ref().map(|m| s.model_id.as_ref() == Some(m)).unwrap_or(true))
            .collect::<Vec<_>>();
        items.sort_by(|a, b| b.computed_at_ms.cmp(&a.computed_at_ms));
        let total = items.len();
        items.truncate(query.limit.unwrap_or(100).clamp(1, 1000));
        Ok(Phase4OperationalResponse {
            tenant_id: query.tenant_id.clone(),
            total,
            items,
        })
    }

    pub fn evaluate_access_policy(
        &self,
        request: AccessPolicyEvaluateRequest,
    ) -> Result<AccessPolicyEvaluateResponse, String> {
        let role = request.actor_role.trim().to_ascii_lowercase();
        let endpoint = request.endpoint.trim().to_ascii_lowercase();
        if role.is_empty() {
            return Err("actor_role cannot be empty".to_string());
        }
        if endpoint.is_empty() {
            return Err("endpoint cannot be empty".to_string());
        }

        let includes_artifact_binary = request.includes_artifact_binary.unwrap_or(false)
            || endpoint.contains("/artifacts/");
        let sensitive_endpoint = endpoint.contains("/audit/")
            || endpoint.contains("/decisions/")
            || endpoint.contains("/replay/")
            || endpoint.contains("/artifacts");

        let (allowed, reason) = if includes_artifact_binary {
            let allowed = ["admin", "safety_reviewer", "compliance_officer"].contains(&role.as_str());
            (
                allowed,
                if allowed {
                    "artifact binary access granted".to_string()
                } else {
                    "artifact binary access requires admin|safety_reviewer|compliance_officer".to_string()
                },
            )
        } else if sensitive_endpoint {
            let allowed = ["admin", "clinician", "safety_reviewer", "compliance_officer", "auditor"]
                .contains(&role.as_str());
            (
                allowed,
                if allowed {
                    "sensitive endpoint access granted".to_string()
                } else {
                    "sensitive endpoint requires clinician/auditor safety roles".to_string()
                },
            )
        } else {
            (true, "non-sensitive endpoint access granted".to_string())
        };

        self.append_audit_chain_event(
            &request.tenant_id,
            "phase5_access_policy_evaluated",
            None,
            &json!({
                "actor_role": role,
                "endpoint": endpoint,
                "allowed": allowed,
            }),
        )?;

        Ok(AccessPolicyEvaluateResponse {
            tenant_id: request.tenant_id,
            actor_role: request.actor_role,
            endpoint: request.endpoint,
            allowed,
            reason,
        })
    }

    pub fn compute_governance_retention(
        &self,
        request: ComputeGovernanceRetentionRequest,
    ) -> Result<ComputeGovernanceRetentionResponse, String> {
        let tenant_paths = ensure_tenant_paths(&self.base_dir, &request.tenant_id)?;
        let now = now_ms();
        let retention_days = request.retention_days.unwrap_or(180).clamp(7, 3650);
        let cutoff = now.saturating_sub(u64::from(retention_days) * 24 * 60 * 60 * 1000);

        let decisions = read_json_lines::<DecisionRecord>(&tenant_paths.decisions_file)?;
        let outcomes = read_json_lines::<OutcomeRecord>(&tenant_paths.outcomes_file)?;
        let interventions = read_json_lines::<InterventionRecord>(&tenant_paths.interventions_file)?;

        let decisions_expired = decisions.iter().filter(|d| d.created_at_ms < cutoff).count();
        let outcomes_expired = outcomes.iter().filter(|o| o.recorded_at_ms < cutoff).count();
        let interventions_expired = interventions.iter().filter(|i| i.recorded_at_ms < cutoff).count();

        let mut artifacts_total = 0usize;
        let mut artifacts_expired = 0usize;
        for decision in &decisions {
            let input_artifacts = decision.input_modality.artifact_refs.len();
            let output_artifacts = decision.output_modality.artifact_refs.len();
            let total_for_decision = input_artifacts.saturating_add(output_artifacts);
            artifacts_total = artifacts_total.saturating_add(total_for_decision);
            if decision.created_at_ms < cutoff {
                artifacts_expired = artifacts_expired.saturating_add(total_for_decision);
            }
        }

        let snapshot = GovernanceRetentionSnapshotRecord {
            snapshot_id: Uuid::new_v4().to_string(),
            tenant_id: request.tenant_id.clone(),
            retention_days,
            decisions_total: decisions.len(),
            decisions_expired,
            outcomes_total: outcomes.len(),
            outcomes_expired,
            interventions_total: interventions.len(),
            interventions_expired,
            artifacts_total,
            artifacts_expired,
            computed_at_ms: now,
        };

        append_json_line(&tenant_paths.governance_retention_file, &snapshot)?;
        self.append_audit_chain_event(
            &request.tenant_id,
            "phase5_retention_computed",
            None,
            &json!({
                "snapshot_id": snapshot.snapshot_id,
                "retention_days": snapshot.retention_days,
                "decisions_expired": snapshot.decisions_expired,
                "artifacts_expired": snapshot.artifacts_expired,
            }),
        )?;

        Ok(ComputeGovernanceRetentionResponse { snapshot })
    }

    pub fn list_governance_retention(
        &self,
        query: &GovernanceRetentionQuery,
    ) -> Result<GovernanceRetentionResponse, String> {
        let tenant_paths = ensure_tenant_paths(&self.base_dir, &query.tenant_id)?;
        let mut items =
            read_json_lines::<GovernanceRetentionSnapshotRecord>(&tenant_paths.governance_retention_file)?;
        items.sort_by(|a, b| b.computed_at_ms.cmp(&a.computed_at_ms));
        let total = items.len();
        items.truncate(query.limit.unwrap_or(100).clamp(1, 1000));
        Ok(GovernanceRetentionResponse {
            tenant_id: query.tenant_id.clone(),
            total,
            items,
        })
    }

    pub fn reproducibility_manifest(
        &self,
        query: &ReproducibilityQuery,
    ) -> Result<ReproducibilityResponse, String> {
        let tenant_paths = ensure_tenant_paths(&self.base_dir, &query.tenant_id)?;
        let model = self.load_model_record(&tenant_paths.registry_file, &query.model_id)?;
        let mut decisions = read_json_lines::<DecisionRecord>(&tenant_paths.decisions_file)?
            .into_iter()
            .filter(|d| d.model_id == query.model_id)
            .collect::<Vec<_>>();
        decisions.sort_by(|a, b| b.created_at_ms.cmp(&a.created_at_ms));
        let latest = decisions.first();

        let manifest = ReproducibilityManifest {
            tenant_id: query.tenant_id.clone(),
            model_id: model.model_id.clone(),
            model_hash: model.model_hash.clone(),
            snapshot_path: model.snapshot_path.clone(),
            runtime_target: model.runtime_route.runtime_target.clone(),
            execution_mode: model.runtime_route.execution_mode.clone(),
            adapter_hint: model.runtime_route.adapter_hint.clone(),
            replay_policy: model.runtime_route.replay_policy.clone(),
            external_endpoint: model.runtime_route.external_endpoint.clone(),
            latest_runtime_version: latest
                .and_then(|d| d.runtime_evidence.runtime_version.clone()),
            latest_runtime_image_digest: latest
                .and_then(|d| d.runtime_evidence.runtime_image_digest.clone()),
            scored_decisions: decisions.len(),
            generated_at_ms: now_ms(),
        };

        self.append_audit_chain_event(
            &query.tenant_id,
            "phase5_repro_manifest_generated",
            None,
            &json!({
                "model_id": manifest.model_id,
                "runtime_target": manifest.runtime_target,
                "scored_decisions": manifest.scored_decisions,
            }),
        )?;

        Ok(ReproducibilityResponse { manifest })
    }

    pub fn compute_phase6_stress(
        &self,
        request: ComputePhase6StressRequest,
    ) -> Result<ComputePhase6StressResponse, String> {
        let tenant_paths = ensure_tenant_paths(&self.base_dir, &request.tenant_id)?;
        let now = now_ms();
        let window_days = request.window_days.unwrap_or(120).clamp(14, 730);
        let window_start_ms = now.saturating_sub(u64::from(window_days) * 24 * 60 * 60 * 1000);

        let decisions = read_json_lines::<DecisionRecord>(&tenant_paths.decisions_file)?
            .into_iter()
            .filter(|d| d.created_at_ms >= window_start_ms && d.created_at_ms <= now)
            .filter(|d| request.model_id.as_ref().map(|m| &d.model_id == m).unwrap_or(true))
            .collect::<Vec<_>>();

        let outcomes = read_json_lines::<OutcomeRecord>(&tenant_paths.outcomes_file)?
            .into_iter()
            .map(|o| (o.decision_id.clone(), o))
            .collect::<HashMap<_, _>>();
        let interventions = read_json_lines::<InterventionRecord>(&tenant_paths.interventions_file)?
            .into_iter()
            .filter(|i| request.model_id.as_ref().map(|m| &i.model_id == m).unwrap_or(true))
            .collect::<Vec<_>>();

        let mut labeled = Vec::<(f64, bool, f64)>::new();
        for decision in &decisions {
            let Some(outcome) = outcomes.get(&decision.decision_id) else {
                continue;
            };
            if !outcome.follow_up_complete {
                continue;
            }
            labeled.push((decision.output_score, outcome.outcome_label, decision.decision_threshold));
        }

        let baseline_auc = compute_auc(&labeled);
        let baseline_threshold = labeled.first().map(|(_, _, t)| *t).unwrap_or(0.65);
        let baseline_net_benefit = compute_net_benefit(&labeled, Some(baseline_threshold));
        let baseline_nnt = nnt_from_net_benefit(baseline_net_benefit);

        let missing_burst = simulate_missing_burst(&labeled);
        let missing_burst_auc = compute_auc(&missing_burst);

        let outlier_stressed = simulate_outlier_stress(&labeled);
        let outlier_auc = compute_auc(&outlier_stressed);

        let policy_shift_threshold = (baseline_threshold + 0.1).min(0.95);
        let policy_shift_net_benefit = compute_net_benefit(&labeled, Some(policy_shift_threshold));
        let policy_shift_nnt = nnt_from_net_benefit(policy_shift_net_benefit);

        let treated_decisions = interventions
            .iter()
            .map(|i| (i.decision_id.clone(), true))
            .collect::<HashMap<_, _>>();
        let treated_tte = average_time_to_positive_event_hours(&decisions, &outcomes, &treated_decisions, 7 * 24 * 60 * 60 * 1000);
        let untreated_tte = average_time_to_positive_event_hours(&decisions, &outcomes, &HashMap::new(), 7 * 24 * 60 * 60 * 1000);
        let time_to_event_utility_gain_hours = match (treated_tte, untreated_tte) {
            (Some(t), Some(u)) => Some(u - t),
            _ => None,
        };

        let robustness_score = compute_robustness_score(
            baseline_auc,
            missing_burst_auc,
            outlier_auc,
            baseline_net_benefit,
            policy_shift_net_benefit,
        );
        let release_gate_pass = robustness_score.map(|r| r >= 0.75).unwrap_or(false);

        let snapshot = Phase6StressSnapshotRecord {
            snapshot_id: Uuid::new_v4().to_string(),
            tenant_id: request.tenant_id.clone(),
            model_id: request.model_id.clone(),
            window_start_ms,
            window_end_ms: now,
            baseline_auc,
            baseline_net_benefit,
            baseline_nnt,
            missing_burst_auc,
            outlier_auc,
            policy_shift_net_benefit,
            policy_shift_nnt,
            time_to_event_utility_gain_hours,
            robustness_score,
            release_gate_pass,
            computed_at_ms: now,
        };

        append_json_line(&tenant_paths.phase6_stress_file, &snapshot)?;
        self.append_audit_chain_event(
            &request.tenant_id,
            "phase6_stress_computed",
            None,
            &json!({
                "snapshot_id": snapshot.snapshot_id,
                "model_id": snapshot.model_id,
                "baseline_auc": snapshot.baseline_auc,
                "missing_burst_auc": snapshot.missing_burst_auc,
                "outlier_auc": snapshot.outlier_auc,
                "robustness_score": snapshot.robustness_score,
                "release_gate_pass": snapshot.release_gate_pass,
            }),
        )?;

        Ok(ComputePhase6StressResponse { snapshot })
    }

    pub fn list_phase6_stress(
        &self,
        query: &Phase6StressQuery,
    ) -> Result<Phase6StressResponse, String> {
        let tenant_paths = ensure_tenant_paths(&self.base_dir, &query.tenant_id)?;
        let mut items = read_json_lines::<Phase6StressSnapshotRecord>(&tenant_paths.phase6_stress_file)?
            .into_iter()
            .filter(|s| query.model_id.as_ref().map(|m| s.model_id.as_ref() == Some(m)).unwrap_or(true))
            .collect::<Vec<_>>();
        items.sort_by(|a, b| b.computed_at_ms.cmp(&a.computed_at_ms));
        let total = items.len();
        items.truncate(query.limit.unwrap_or(100).clamp(1, 1000));
        Ok(Phase6StressResponse {
            tenant_id: query.tenant_id.clone(),
            total,
            items,
        })
    }

    fn apply_view_projection(
        &self,
        raw_json: &mut RawJsonPayload,
        technical_metadata: &mut TechnicalMetadata,
    ) -> ProjectionMetadata {
        if self.current_view_mode() == ViewMode::Dev {
            return ProjectionMetadata {
                view_mode: ViewMode::Dev,
                projection_applied: false,
                redacted_fields: Vec::new(),
            };
        }

        let mut redacted_fields = Vec::<String>::new();
        redact_value_by_policy(&mut raw_json.input_payload, "input_payload", &mut redacted_fields);
        redact_value_by_policy(&mut raw_json.output_payload, "output_payload", &mut redacted_fields);
        redact_modality_envelope(
            &mut raw_json.input_modality,
            "input_modality",
            &mut redacted_fields,
        );
        redact_modality_envelope(
            &mut raw_json.output_modality,
            "output_modality",
            &mut redacted_fields,
        );

        let canonical_hash = sha256_hex(raw_json.canonical_inputs.as_bytes());
        raw_json.canonical_inputs = format!("safe_redacted_sha256:{canonical_hash}");
        redacted_fields.push("canonical_inputs".to_string());

        technical_metadata.patient_pseudonym = Some("[redacted]".to_string());
        technical_metadata.encounter_id = Some("[redacted]".to_string());
        technical_metadata.order_id = Some("[redacted]".to_string());
        redacted_fields.push("technical_metadata.patient_pseudonym".to_string());
        redacted_fields.push("technical_metadata.encounter_id".to_string());
        redacted_fields.push("technical_metadata.order_id".to_string());

        ProjectionMetadata {
            view_mode: ViewMode::Safe,
            projection_applied: true,
            redacted_fields,
        }
    }

    fn record_sensitive_access_event(
        &self,
        tenant_id: &str,
        decision_id: &str,
        endpoint: &str,
        projection: &ProjectionMetadata,
    ) -> Result<(), String> {
        let tenant_paths = ensure_tenant_paths(&self.base_dir, tenant_id)?;
        let access_log_file = tenant_paths
            .decisions_file
            .parent()
            .map(|dir| dir.join("access_events.jsonl"))
            .ok_or_else(|| "failed to resolve tenant access log path".to_string())?;

        let event = AccessLogEvent {
            timestamp_ms: now_ms(),
            tenant_id: tenant_id.to_string(),
            decision_id: decision_id.to_string(),
            endpoint: endpoint.to_string(),
            view_mode: projection.view_mode.clone(),
            projection_applied: projection.projection_applied,
            redacted_fields: projection.redacted_fields.clone(),
        };

        append_json_line(&access_log_file, &event)?;
        self.append_audit_chain_event(
            tenant_id,
            "sensitive_access",
            Some(decision_id),
            &json!({
                "endpoint": endpoint,
                "view_mode": projection.view_mode,
                "projection_applied": projection.projection_applied,
                "redacted_fields": projection.redacted_fields,
            }),
        )
    }

    fn record_artifact_access_event(
        &self,
        tenant_id: &str,
        decision_id: &str,
        artifact_id: &str,
        actor: &str,
        reason: &str,
    ) -> Result<(), String> {
        let tenant_paths = ensure_tenant_paths(&self.base_dir, tenant_id)?;
        let access_log_file = tenant_paths
            .decisions_file
            .parent()
            .map(|dir| dir.join("access_events.jsonl"))
            .ok_or_else(|| "failed to resolve tenant access log path".to_string())?;

        let event = ArtifactAccessLogEvent {
            timestamp_ms: now_ms(),
            tenant_id: tenant_id.to_string(),
            decision_id: decision_id.to_string(),
            artifact_id: artifact_id.to_string(),
            actor: actor.to_string(),
            reason: reason.to_string(),
            view_mode: self.current_view_mode(),
        };

        append_json_line(&access_log_file, &event)?;
        self.append_audit_chain_event(
            tenant_id,
            "artifact_access",
            Some(decision_id),
            &json!({
                "artifact_id": artifact_id,
                "actor": actor,
                "reason": reason,
                "view_mode": event.view_mode,
            }),
        )
    }

    fn append_audit_chain_event(
        &self,
        tenant_id: &str,
        event_type: &str,
        decision_id: Option<&str>,
        payload: &Value,
    ) -> Result<(), String> {
        let tenant_paths = ensure_tenant_paths(&self.base_dir, tenant_id)?;
        let existing = read_json_lines::<HashChainedAuditEvent>(&tenant_paths.audit_chain_file)?;
        let (sequence, prev_hash) = if let Some(last) = existing.last() {
            (last.sequence.saturating_add(1), last.event_hash.clone())
        } else {
            (1, "GENESIS".to_string())
        };

        let payload_hash = sha256_hex(canonical_json_string(payload).as_bytes());
        let timestamp_ms = now_ms();
        let canonical_event = canonical_json_string(&json!({
            "sequence": sequence,
            "timestamp_ms": timestamp_ms,
            "tenant_id": tenant_id,
            "event_type": event_type,
            "decision_id": decision_id,
            "payload_hash": payload_hash,
            "prev_hash": prev_hash,
        }));
        let event_hash = sha256_hex(canonical_event.as_bytes());

        let event = HashChainedAuditEvent {
            sequence,
            timestamp_ms,
            tenant_id: tenant_id.to_string(),
            event_type: event_type.to_string(),
            decision_id: decision_id.map(|v| v.to_string()),
            payload_hash,
            prev_hash,
            event_hash,
        };
        append_json_line(&tenant_paths.audit_chain_file, &event)
    }

    pub fn list_audit_chain(
        &self,
        tenant_id: &str,
        limit: Option<usize>,
    ) -> Result<AuditChainResponse, String> {
        let tenant_paths = ensure_tenant_paths(&self.base_dir, tenant_id)?;
        let mut items = read_json_lines::<HashChainedAuditEvent>(&tenant_paths.audit_chain_file)?;
        items.sort_by(|left, right| right.sequence.cmp(&left.sequence));
        let total = items.len();
        items.truncate(limit.unwrap_or(100).clamp(1, 1000));

        Ok(AuditChainResponse {
            tenant_id: tenant_id.to_string(),
            total,
            items: items
                .into_iter()
                .map(|event| AuditChainEventView {
                    sequence: event.sequence,
                    timestamp_ms: event.timestamp_ms,
                    tenant_id: event.tenant_id,
                    event_type: event.event_type,
                    decision_id: event.decision_id,
                    payload_hash: event.payload_hash,
                    prev_hash: event.prev_hash,
                    event_hash: event.event_hash,
                })
                .collect(),
        })
    }

    fn current_view_mode(&self) -> ViewMode {
        self.view_mode.read().clone()
    }

    fn view_mode_events_file(&self) -> PathBuf {
        self.base_dir.join("view_mode_events.jsonl")
    }

    fn load_model_record(&self, registry_file: &Path, model_id: &str) -> Result<ModelRecord, String> {
        let records = read_json_lines::<ModelRecord>(registry_file)?;
        records
            .into_iter()
            .find(|record| record.model_id == model_id)
            .ok_or_else(|| format!("model_id not found: {model_id}"))
    }

    fn load_decision_record(
        &self,
        decisions_file: &Path,
        decision_id: &str,
    ) -> Result<DecisionRecord, String> {
        let records = read_json_lines::<DecisionRecord>(decisions_file)?;
        records
            .into_iter()
            .find(|record| record.decision_id == decision_id)
            .ok_or_else(|| format!("decision_id not found: {decision_id}"))
    }

    fn verify_model_integrity(&self, model: &ModelRecord) -> Result<IntegrityCheck, String> {
        if matches!(model.source, ModelSource::ExternalProxy) {
            return Ok(IntegrityCheck {
                expected_model_hash: model.model_hash.clone(),
                snapshot_hash: model.model_hash.clone(),
                snapshot_ok: true,
                local_source_hash: None,
                local_source_ok: None,
            });
        }

        let snapshot_bytes = fs::read(&model.snapshot_path)
            .map_err(|e| format!("failed to read model snapshot {}: {e}", model.snapshot_path))?;
        let snapshot_hash = sha256_hex(&snapshot_bytes);
        let snapshot_ok = snapshot_hash == model.model_hash;

        let (local_source_hash, local_source_ok) = match &model.source {
            ModelSource::LocalPath { absolute_path } => {
                let bytes = fs::read(absolute_path)
                    .map_err(|e| format!("failed to read local model source {}: {e}", absolute_path))?;
                let hash = sha256_hex(&bytes);
                let ok = hash == model.model_hash;
                (Some(hash), Some(ok))
            }
            ModelSource::UploadedBytes => (None, None),
            ModelSource::ExternalProxy => (None, None),
        };

        Ok(IntegrityCheck {
            expected_model_hash: model.model_hash.clone(),
            snapshot_hash,
            snapshot_ok,
            local_source_hash,
            local_source_ok,
        })
    }

    fn execute_runtime_route(
        &self,
        request: &RuntimeAdapterRequest,
    ) -> Result<RuntimeAdapterOutput, String> {
        let route = request.runtime_route;
        let request_hash = runtime_request_hash(request);

        if route.execution_mode != ExecutionMode::External {
            return Err(
                "internal deterministic runtime has been removed. register/use an external endpoint for scoring."
                    .to_string(),
            );
        }

        // Canary/shadow are telemetry labels only. Real score always comes from external runtime.
        if route.rollout.stage == RolloutStage::Canary {
            let canary = route.rollout.canary_percentage.min(100);
            let bucket = canary_bucket(&request_hash);
            debug_log("runtime", &format!(
                "canary bucket={bucket} percentage={canary} — routing to external model"
            ));
        }

        let breaker_key = runtime_breaker_key(
            request.tenant_id,
            request.model_id,
            route.runtime_target.clone(),
            route.external_endpoint.clone(),
        );

        if self.is_circuit_open(&breaker_key, route.circuit_breaker_cooldown_ms) {
            return Err("external runtime circuit breaker is open; no deterministic fallback is available".to_string());
        }

        let adapter = ExternalHttpRuntimeAdapter;
        match adapter.execute(request) {
            Ok(mut result) => {
                self.record_circuit_success(&breaker_key);
                result.evidence.circuit_state = "closed".to_string();
                result.evidence.request_hash = request_hash;
                result.evidence.replay_policy = route.replay_policy.clone();
                result.evidence.status = match route.rollout.stage {
                    RolloutStage::Canary => "canary_external",
                    RolloutStage::FullCutover => "external_primary",
                    RolloutStage::Shadow => "shadow_external",
                }
                .to_string();
                Ok(result)
            }
            Err(error) => {
                let opened = self.record_circuit_failure(
                    &breaker_key,
                    route.circuit_breaker_fail_threshold,
                    route.circuit_breaker_cooldown_ms,
                );
                let circuit_state = if opened {
                    "opened_after_failure"
                } else {
                    "half_open_failure"
                };
                Err(format!(
                    "external runtime failed ({circuit_state}); no deterministic fallback is available: {error}"
                ))
            }
        }
    }

    fn is_circuit_open(&self, key: &str, cooldown_ms: u64) -> bool {
        if cooldown_ms == 0 {
            return false;
        }
        let now = now_ms();
        let mut map = self.runtime_circuit_breakers.lock();
        let Some(state) = map.get_mut(key) else {
            return false;
        };
        if let Some(open_until) = state.open_until_ms {
            if now < open_until {
                return true;
            }
            state.open_until_ms = None;
            state.consecutive_failures = 0;
        }
        false
    }

    fn record_circuit_success(&self, key: &str) {
        let mut map = self.runtime_circuit_breakers.lock();
        map.insert(
            key.to_string(),
            CircuitBreakerState {
                consecutive_failures: 0,
                open_until_ms: None,
            },
        );
    }

    fn record_circuit_failure(&self, key: &str, threshold: u32, cooldown_ms: u64) -> bool {
        let safe_threshold = threshold.max(1);
        let mut map = self.runtime_circuit_breakers.lock();
        let state = map
            .entry(key.to_string())
            .or_insert(CircuitBreakerState {
                consecutive_failures: 0,
                open_until_ms: None,
            });
        state.consecutive_failures = state.consecutive_failures.saturating_add(1);
        if state.consecutive_failures >= safe_threshold {
            state.open_until_ms = Some(now_ms().saturating_add(cooldown_ms.max(1_000)));
            state.consecutive_failures = 0;
            return true;
        }
        false
    }

    fn model_version_status(&self, tenant_id: &str, model_id: &str) -> Result<String, String> {
        let tenant_paths = ensure_tenant_paths(&self.base_dir, tenant_id)?;
        let model_records = read_json_lines::<ModelRecord>(&tenant_paths.registry_file)?;

        let current = model_records
            .iter()
            .find(|record| record.model_id == model_id)
            .ok_or_else(|| format!("model_id not found: {model_id}"))?;
        let key = model_group_key(current);
        let latest_ts = model_records
            .iter()
            .filter(|record| model_group_key(record) == key)
            .map(|record| record.registered_at_ms)
            .max()
            .unwrap_or(current.registered_at_ms);

        Ok(if current.registered_at_ms >= latest_ts {
            "active_version".to_string()
        } else {
            "superseded_version".to_string()
        })
    }

    fn tenant_kernel(&self, tenant_id: &str) -> Result<Arc<TenantKernel>, String> {
        if let Some(existing) = self.tenant_kernels.read().get(tenant_id) {
            return Ok(existing.clone());
        }

        let tenant_paths = ensure_tenant_paths(&self.base_dir, tenant_id)?;
        let mut config = KernelCoreConfig::for_profile(self.runtime_profile);
        config.runtime_name = format!("ifay-platform-{tenant_id}");
        config.storage_dir = tenant_paths.kernel_storage_dir;
        config.planner_enabled = false;
        config.extended_init_enabled = false;
        config.cayley_enabled = false;

        let kernel = KernelCore::bootstrap(config)
            .map_err(|e| format!("failed to bootstrap tenant kernel for {tenant_id}: {e}"))?;
        kernel.control_plane().reload_policy_defaults();

        let wrapped = Arc::new(TenantKernel {
            kernel: Arc::new(kernel),
            score_lock: Arc::new(Mutex::new(())),
        });

        let mut write = self.tenant_kernels.write();
        let entry = write
            .entry(tenant_id.to_string())
            .or_insert_with(|| wrapped.clone())
            .clone();
        Ok(entry)
    }
}

struct InternalDeterministicAdapter;

impl RuntimeAdapter for InternalDeterministicAdapter {
    fn adapter_name(&self) -> &'static str {
        "internal_deterministic_adapter"
    }

    fn execute(&self, request: &RuntimeAdapterRequest) -> Result<RuntimeAdapterOutput, String> {
        let started = now_ms();
        let request_hash = runtime_request_hash(request);
        let digest = hash_scoring_material(request.model_hash, request.canonical_inputs);
        let score = score_from_digest(&digest);
        let output_fingerprint = digest.iter().map(|b| format!("{:02x}", b)).collect::<String>();
        let evidence = RuntimeEvidence {
            adapter_name: self.adapter_name().to_string(),
            execution_mode: ExecutionMode::Internal,
            runtime_target: RuntimeTarget::InternalIfay,
            request_hash,
            attempts: 1,
            latency_ms: now_ms().saturating_sub(started),
            fallback_applied: false,
            circuit_state: "closed".to_string(),
            status: "internal_primary".to_string(),
            replay_policy: ReplayPolicy::Replayable,
            external_endpoint: None,
            runtime_version: Some(env!("CARGO_PKG_VERSION").to_string()),
            runtime_image_digest: None,
            shadow_score: None,
            shadow_output_fingerprint: None,
            shadow_match: None,
            upstream_model_id: Some(request.model_id.to_string()),
            upstream_status_code: Some(200),
        };

        Ok(RuntimeAdapterOutput {
            score,
            output_fingerprint: output_fingerprint.clone(),
            output_payload: json!({
                "score": score,
                "output_fingerprint": output_fingerprint,
                "runtime_target": "internal_ifay",
            }),
            evidence,
        })
    }
}

struct ExternalHttpRuntimeAdapter;

impl RuntimeAdapter for ExternalHttpRuntimeAdapter {
    fn adapter_name(&self) -> &'static str {
        "external_http_runtime_adapter"
    }

    fn execute(&self, request: &RuntimeAdapterRequest) -> Result<RuntimeAdapterOutput, String> {
        let endpoint = request
            .runtime_route
            .external_endpoint
            .as_ref()
            .ok_or_else(|| "external_endpoint must be set for external execution mode".to_string())?;
        let request_hash = runtime_request_hash(request);
        let timeout_ms = request.runtime_route.timeout_ms.max(500);
        let max_attempts = request.runtime_route.max_retries.saturating_add(1).max(1);
        let timeout = std::time::Duration::from_millis(timeout_ms);
        let agent: ureq::Agent = ureq::AgentBuilder::new()
            .timeout(timeout)
            .build();

        let payload = json!({
            "tenant_id": request.tenant_id,
            "model_id": request.model_id,
            "model_hash": request.model_hash,
            "trace_id": request.trace_id,
            "request_hash": request_hash,
            "runtime_target": request.runtime_route.runtime_target,
            "inputs": request.inputs,
            "canonical_inputs": request.canonical_inputs,
        });

        let started = now_ms();
        let mut last_error = String::new();

        for attempt in 1..=max_attempts {
            let response = agent.post(endpoint).send_json(payload.clone());
            match response {
                Ok(resp) => {
                    let status_code = resp.status();
                    let body = resp
                        .into_string()
                        .map_err(|e| format!("failed to read external runtime response body: {e}"))?;
                    if !(200..300).contains(&status_code) {
                        last_error = format!(
                            "external runtime status {} on attempt {}: {}",
                            status_code, attempt, body
                        );
                        continue;
                    }

                    let parsed: Value = serde_json::from_str(&body)
                        .map_err(|e| format!("invalid external runtime JSON payload: {e}"))?;
                    let normalized_score = extract_external_score(&parsed)
                        .ok_or_else(|| "external runtime response missing numeric score".to_string())?;
                    let output_fingerprint = parsed
                        .get("output_fingerprint")
                        .and_then(Value::as_str)
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| sha256_hex(body.as_bytes()));

                    let evidence = RuntimeEvidence {
                        adapter_name: self.adapter_name().to_string(),
                        execution_mode: ExecutionMode::External,
                        runtime_target: request.runtime_route.runtime_target.clone(),
                        request_hash: request_hash.clone(),
                        attempts: attempt,
                        latency_ms: now_ms().saturating_sub(started),
                        fallback_applied: false,
                        circuit_state: "closed".to_string(),
                        status: "external_primary".to_string(),
                        replay_policy: request.runtime_route.replay_policy.clone(),
                        external_endpoint: Some(endpoint.clone()),
                        runtime_version: parsed
                            .get("runtime_version")
                            .and_then(Value::as_str)
                            .map(|s| s.to_string()),
                        runtime_image_digest: parsed
                            .get("runtime_image_digest")
                            .and_then(Value::as_str)
                            .map(|s| s.to_string()),
                        shadow_score: None,
                        shadow_output_fingerprint: None,
                        shadow_match: None,
                        upstream_model_id: parsed
                            .get("model_id")
                            .and_then(Value::as_str)
                            .map(|s| s.to_string()),
                        upstream_status_code: Some(status_code),
                    };

                    return Ok(RuntimeAdapterOutput {
                        score: normalized_score,
                        output_fingerprint,
                        output_payload: parsed,
                        evidence,
                    });
                }
                Err(ureq::Error::Status(status_code, response)) => {
                    let body = response
                        .into_string()
                        .unwrap_or_else(|_| "<failed to read error body>".to_string());
                    last_error = format!(
                        "external runtime status {} on attempt {}: {}",
                        status_code, attempt, body
                    );
                }
                Err(error) => {
                    last_error = format!(
                        "external runtime network error on attempt {}: {}",
                        attempt, error
                    );
                }
            }
        }

        Err(if last_error.is_empty() {
            "external runtime invocation failed without diagnostic details".to_string()
        } else {
            last_error
        })
    }
}

fn build_single_step_program(
    container_id: u16,
    state: u8,
    op_code: u16,
    param: u8,
    shift_k: u8,
) -> Program {
    Program {
        entry_block: 0,
        blocks: vec![BasicBlock {
            id: 0,
            instructions: vec![
                Instruction::ContainerOp {
                    container_id,
                    state,
                    op_code,
                    param,
                    shift_k,
                },
                Instruction::Return,
            ],
        }],
    }
}

fn derive_container_id(tenant_id: &str, model_id: &str) -> u16 {
    let digest = hash_scoring_material(tenant_id, model_id);
    u16::from_be_bytes([digest[0], digest[1]])
}

fn derive_pid(tenant_id: &str) -> u64 {
    let digest = hash_scoring_material("tenant_pid", tenant_id);
    u64::from_be_bytes([
        digest[0], digest[1], digest[2], digest[3], digest[4], digest[5], digest[6], digest[7],
    ])
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn locate_algebraic_csv(base_dir: &Path) -> PathBuf {
    let candidates = [
        PathBuf::from("outputs/algebraic_laws_matrix.csv"),
        PathBuf::from("../outputs/algebraic_laws_matrix.csv"),
        base_dir.join("../../outputs/algebraic_laws_matrix.csv"),
        base_dir.join("../../../outputs/algebraic_laws_matrix.csv"),
        base_dir.join("../outputs/algebraic_laws_matrix.csv"),
        base_dir.join("outputs/algebraic_laws_matrix.csv"),
    ];

    for candidate in candidates {
        if candidate.exists() {
            return candidate;
        }
    }

    PathBuf::from("outputs/algebraic_laws_matrix.csv")
}

fn normalize_model_ids(values: Vec<String>) -> Vec<String> {
    let mut seen: HashMap<String, ()> = HashMap::new();
    let mut out = Vec::new();
    for value in values {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            continue;
        }
        if seen.contains_key(trimmed) {
            continue;
        }
        seen.insert(trimmed.to_string(), ());
        out.push(trimmed.to_string());
    }
    out
}

fn normalize_event_timezone(raw: Option<&str>) -> Result<(String, i16), String> {
    let text = raw.unwrap_or("UTC").trim();
    if text.eq_ignore_ascii_case("utc") || text == "Z" {
        return Ok(("UTC".to_string(), 0));
    }

    let normalized = if let Some(stripped) = text.strip_prefix("UTC") {
        stripped
    } else {
        text
    };

    if normalized.len() != 6 {
        return Err("event_timezone must be UTC, Z, or offset like +05:30 / -04:00".to_string());
    }

    let sign = normalized
        .chars()
        .next()
        .ok_or_else(|| "event_timezone is invalid".to_string())?;
    if sign != '+' && sign != '-' {
        return Err("event_timezone offset must start with '+' or '-'".to_string());
    }
    if normalized.chars().nth(3) != Some(':') {
        return Err("event_timezone offset must use format ±HH:MM".to_string());
    }

    let hh = normalized[1..3]
        .parse::<i16>()
        .map_err(|_| "event_timezone hour is invalid".to_string())?;
    let mm = normalized[4..6]
        .parse::<i16>()
        .map_err(|_| "event_timezone minute is invalid".to_string())?;
    if hh > 14 || mm > 59 {
        return Err("event_timezone offset out of range".to_string());
    }

    let total = hh.saturating_mul(60).saturating_add(mm);
    let signed = if sign == '-' { -total } else { total };
    Ok((format!("UTC{sign}{:02}:{:02}", hh, mm), signed))
}

fn normalize_event_time_to_utc(source_event_time_ms: u64, timezone_offset_minutes: i16) -> u64 {
    let offset_ms = i64::from(timezone_offset_minutes).saturating_mul(60_000);
    let source = i128::from(source_event_time_ms);
    let utc = source.saturating_sub(i128::from(offset_ms));
    if utc <= 0 {
        0
    } else {
        u64::try_from(utc).unwrap_or(u64::MAX)
    }
}

fn debug_log(stage: &str, message: &str) {
    let enabled = std::env::var("IFAY_PLATFORM_DEBUG")
        .map(|value| {
            let normalized = value.trim().to_ascii_lowercase();
            normalized == "1" || normalized == "true" || normalized == "yes"
        })
        .unwrap_or(false);
    if enabled {
        eprintln!("[ifay_platform::{stage}] {message}");
    }
}

fn write_json_lines<T: serde::Serialize>(path: &Path, records: &[T]) -> Result<(), String> {
    let mut buffer = String::new();
    for record in records {
        let line = serde_json::to_string(record)
            .map_err(|e| format!("failed to serialize JSONL record: {e}"))?;
        buffer.push_str(&line);
        buffer.push('\n');
    }
    fs::write(path, buffer).map_err(|e| format!("failed to write {}: {e}", path.display()))
}

fn model_source_label(source: &ModelSource) -> &'static str {
    match source {
        ModelSource::LocalPath { .. } => "local_path",
        ModelSource::UploadedBytes => "uploaded_bytes",
        ModelSource::ExternalProxy => "external_proxy",
    }
}

fn model_group_key(record: &ModelRecord) -> String {
    record
        .model_name
        .clone()
        .unwrap_or_else(|| record.model_id.clone())
}

struct ReplayOutcome {
    strategy: &'static str,
    replay_status: &'static str,
    alteration_status: &'static str,
    deterministic_match: bool,
    replay_checks_passed: bool,
}

fn replay_outcome(record: &DecisionRecord) -> ReplayOutcome {
    if record.runtime_evidence.execution_mode == ExecutionMode::External
        && record.runtime_evidence.replay_policy == ReplayPolicy::AttestedOnly
    {
        return ReplayOutcome {
            strategy: "attested_external_baseline",
            replay_status: "baseline_reused",
            alteration_status: "not_applicable",
            deterministic_match: false,
            replay_checks_passed: true,
        };
    }

    ReplayOutcome {
        strategy: "legacy_internal_baseline",
        replay_status: "legacy_incompatible",
        alteration_status: "not_applicable",
        deterministic_match: false,
        replay_checks_passed: false,
    }
}

fn canonical_input_summary(canonical_inputs: &str) -> String {
    if let Ok(value) = serde_json::from_str::<Value>(canonical_inputs) {
        if let Some(map) = value.as_object() {
            let mut keys = map.keys().cloned().collect::<Vec<_>>();
            keys.sort();
            let preview = keys.into_iter().take(3).collect::<Vec<_>>().join(", ");
            if preview.is_empty() {
                return format!("{} fields", map.len());
            }
            return format!("{} fields: {}", map.len(), preview);
        }
    }
    let max_len = 96usize;
    if canonical_inputs.len() <= max_len {
        canonical_inputs.to_string()
    } else {
        format!("{}...", &canonical_inputs[..max_len])
    }
}

fn build_runtime_route(request: &RegisterModelRequest) -> Result<RuntimeRoute, String> {
    let execution_mode = request.execution_mode.clone().unwrap_or(ExecutionMode::Internal);
    let runtime_target = request.runtime_target.clone().unwrap_or_else(|| {
        if execution_mode == ExecutionMode::External {
            RuntimeTarget::FastapiTransformers
        } else {
            RuntimeTarget::InternalIfay
        }
    });

    if execution_mode == ExecutionMode::Internal && runtime_target != RuntimeTarget::InternalIfay {
        return Err("internal execution_mode only supports runtime_target=internal_ifay".to_string());
    }

    let external_endpoint = request
        .external_endpoint
        .as_ref()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
    if execution_mode == ExecutionMode::External && external_endpoint.is_none() {
        return Err("external execution_mode requires external_endpoint".to_string());
    }
    if let Some(endpoint) = external_endpoint.as_deref() {
        validate_external_endpoint(endpoint)?;
    }

    let replay_policy = request.replay_policy.clone().unwrap_or_else(|| {
        if execution_mode == ExecutionMode::External {
            ReplayPolicy::AttestedOnly
        } else {
            ReplayPolicy::Replayable
        }
    });

    let rollout_stage = request.rollout_stage.clone().unwrap_or_else(|| {
        if execution_mode == ExecutionMode::External {
            RolloutStage::Canary
        } else {
            RolloutStage::FullCutover
        }
    });

    let canary_percentage = request
        .canary_percentage
        .unwrap_or(if rollout_stage == RolloutStage::Canary { 10 } else { 100 })
        .min(100);
    let rollback_enabled = request.rollback_enabled.unwrap_or(true);

    Ok(RuntimeRoute {
        execution_mode: execution_mode.clone(),
        runtime_target: runtime_target.clone(),
        adapter_hint: runtime_adapter_hint(&execution_mode, &runtime_target),
        external_endpoint,
        replay_policy,
        rollout: RolloutPolicy {
            stage: rollout_stage,
            canary_percentage,
            rollback_enabled,
        },
        timeout_ms: request.timeout_ms.unwrap_or(6_000).clamp(500, 60_000),
        max_retries: request.max_retries.unwrap_or(2).min(5),
        circuit_breaker_fail_threshold: request.circuit_breaker_fail_threshold.unwrap_or(3).clamp(1, 20),
        circuit_breaker_cooldown_ms: request
            .circuit_breaker_cooldown_ms
            .unwrap_or(30_000)
            .clamp(1_000, 300_000),
    })
}

fn validate_external_endpoint(endpoint: &str) -> Result<(), String> {
    let parsed = Url::parse(endpoint)
        .map_err(|error| format!("external_endpoint is not a valid URL: {error}"))?;

    match parsed.scheme() {
        "https" => {}
        "http" => {
            let host = parsed.host_str().unwrap_or("").to_ascii_lowercase();
            if host != "localhost" && host != "127.0.0.1" {
                return Err(
                    "external_endpoint must use https unless host is localhost or 127.0.0.1"
                        .to_string(),
                );
            }
        }
        _ => {
            return Err("external_endpoint scheme must be http or https".to_string());
        }
    }

    Ok(())
}

fn runtime_adapter_hint(execution_mode: &ExecutionMode, runtime_target: &RuntimeTarget) -> String {
    if *execution_mode == ExecutionMode::Internal {
        return "internal_deterministic_runtime".to_string();
    }

    match runtime_target {
        RuntimeTarget::TorchXrayVision => "external_torch_xrayvision_adapter",
        RuntimeTarget::TorchServe => "external_torchserve_adapter",
        RuntimeTarget::FastapiTransformers => "external_fastapi_transformers_adapter",
        RuntimeTarget::OnnxRuntimeServer => "external_onnx_runtime_server_adapter",
        RuntimeTarget::EmbeddedOnnxRuntime => "external_embedded_onnx_runtime_adapter",
        RuntimeTarget::TritonTensorRt => "external_triton_tensorrt_adapter",
        RuntimeTarget::Vllm => "external_vllm_adapter",
        RuntimeTarget::Tgi => "external_tgi_adapter",
        RuntimeTarget::Ollama => "external_ollama_adapter",
        RuntimeTarget::ManagedLlm => "external_managed_llm_adapter",
        RuntimeTarget::MiniMax => "external_minimax_adapter",
        RuntimeTarget::OnnxRuntimeCpu => "external_onnx_runtime_cpu_adapter",
        RuntimeTarget::LocalMicroservice => "external_local_microservice_adapter",
        RuntimeTarget::ClassicalMlService => "external_classical_ml_adapter",
        RuntimeTarget::InternalIfay => "internal_deterministic_runtime",
    }
    .to_string()
}

fn runtime_breaker_key(
    tenant_id: &str,
    model_id: &str,
    runtime_target: RuntimeTarget,
    endpoint: Option<String>,
) -> String {
    format!(
        "{}|{}|{:?}|{}",
        tenant_id,
        model_id,
        runtime_target,
        endpoint.unwrap_or_else(|| "internal".to_string())
    )
}

fn runtime_request_hash(request: &RuntimeAdapterRequest) -> String {
    let canonical = canonical_json_string(&json!({
        "tenant_id": request.tenant_id,
        "model_id": request.model_id,
        "model_hash": request.model_hash,
        "runtime_target": request.runtime_route.runtime_target,
        "execution_mode": request.runtime_route.execution_mode,
        "trace_id": request.trace_id,
        "canonical_inputs": request.canonical_inputs,
    }));
    sha256_hex(canonical.as_bytes())
}

fn canary_bucket(request_hash: &str) -> u8 {
    let Some(prefix) = request_hash.get(0..2) else {
        return 0;
    };
    u8::from_str_radix(prefix, 16).unwrap_or(0) % 100
}

fn compute_auc(labeled: &[(f64, bool, f64)]) -> Option<f64> {
    let mut positives = Vec::<f64>::new();
    let mut negatives = Vec::<f64>::new();
    for (score, label, _) in labeled {
        if *label {
            positives.push(*score);
        } else {
            negatives.push(*score);
        }
    }
    if positives.is_empty() || negatives.is_empty() {
        return None;
    }

    let mut wins = 0f64;
    for p in &positives {
        for n in &negatives {
            if p > n {
                wins += 1.0;
            } else if (*p - *n).abs() < f64::EPSILON {
                wins += 0.5;
            }
        }
    }
    let denom = (positives.len() * negatives.len()) as f64;
    Some(wins / denom)
}

fn compute_ece(labeled: &[(f64, bool, f64)], bins: usize) -> Option<f64> {
    if labeled.is_empty() || bins == 0 {
        return None;
    }
    let mut total = 0f64;
    let mut ece = 0f64;
    for i in 0..bins {
        let low = i as f64 / bins as f64;
        let high = (i + 1) as f64 / bins as f64;
        let in_bin = labeled
            .iter()
            .filter(|(score, _, _)| {
                if i + 1 == bins {
                    *score >= low && *score <= high
                } else {
                    *score >= low && *score < high
                }
            })
            .collect::<Vec<_>>();
        if in_bin.is_empty() {
            continue;
        }
        let count = in_bin.len() as f64;
        let avg_conf = in_bin.iter().map(|(s, _, _)| *s).sum::<f64>() / count;
        let obs = in_bin.iter().map(|(_, y, _)| if *y { 1f64 } else { 0f64 }).sum::<f64>() / count;
        ece += (count / labeled.len() as f64) * (avg_conf - obs).abs();
        total += count;
    }
    if total <= 0.0 {
        None
    } else {
        Some(ece)
    }
}

fn compute_sensitivity_specificity(labeled: &[(f64, bool, f64)]) -> (Option<f64>, Option<f64>) {
    if labeled.is_empty() {
        return (None, None);
    }
    let mut tp = 0f64;
    let mut fp = 0f64;
    let mut tn = 0f64;
    let mut fn_ = 0f64;

    for (score, label, threshold) in labeled {
        let predicted_positive = *score >= *threshold;
        match (predicted_positive, *label) {
            (true, true) => tp += 1.0,
            (true, false) => fp += 1.0,
            (false, false) => tn += 1.0,
            (false, true) => fn_ += 1.0,
        }
    }

    let sensitivity = if (tp + fn_) > 0.0 { Some(tp / (tp + fn_)) } else { None };
    let specificity = if (tn + fp) > 0.0 { Some(tn / (tn + fp)) } else { None };
    (sensitivity, specificity)
}

fn month_bucket_start_ms(timestamp_ms: u64) -> u64 {
    const MONTH_MS: u64 = 30 * 24 * 60 * 60 * 1000;
    (timestamp_ms / MONTH_MS) * MONTH_MS
}

fn extract_subgroup_key(input_payload: &Value) -> String {
    let keys = ["demographic_group", "sex", "race", "age_group"];
    for key in keys {
        if let Some(value) = input_payload.get(key).and_then(Value::as_str) {
            let trimmed = value.trim();
            if !trimmed.is_empty() {
                return format!("{key}:{trimmed}");
            }
        }
    }
    "unknown".to_string()
}

fn avg_score(records: &[&DecisionRecord]) -> Option<f64> {
    if records.is_empty() {
        return None;
    }
    Some(records.iter().map(|d| d.output_score).sum::<f64>() / records.len() as f64)
}

fn drift_score_data(
    decisions: &[DecisionRecord],
    baseline_start: u64,
    analysis_start: u64,
    analysis_end: u64,
) -> Option<f64> {
    let baseline = decisions
        .iter()
        .filter(|d| d.created_at_ms >= baseline_start && d.created_at_ms < analysis_start)
        .collect::<Vec<_>>();
    let analysis = decisions
        .iter()
        .filter(|d| d.created_at_ms >= analysis_start && d.created_at_ms <= analysis_end)
        .collect::<Vec<_>>();
    let b = avg_score(&baseline)?;
    let a = avg_score(&analysis)?;
    Some((a - b).abs())
}

fn drift_score_concept(
    decisions: &[DecisionRecord],
    outcomes: &HashMap<String, OutcomeRecord>,
    baseline_start: u64,
    analysis_start: u64,
    analysis_end: u64,
) -> Option<f64> {
    let baseline = decisions
        .iter()
        .filter(|d| d.created_at_ms >= baseline_start && d.created_at_ms < analysis_start)
        .filter_map(|d| outcomes.get(&d.decision_id).map(|o| (d.output_score, o.outcome_label)))
        .collect::<Vec<_>>();
    let analysis = decisions
        .iter()
        .filter(|d| d.created_at_ms >= analysis_start && d.created_at_ms <= analysis_end)
        .filter_map(|d| outcomes.get(&d.decision_id).map(|o| (d.output_score, o.outcome_label)))
        .collect::<Vec<_>>();

    if baseline.is_empty() || analysis.is_empty() {
        return None;
    }
    let base_error = baseline
        .iter()
        .map(|(s, y)| (s - if *y { 1.0 } else { 0.0 }).abs())
        .sum::<f64>()
        / baseline.len() as f64;
    let analysis_error = analysis
        .iter()
        .map(|(s, y)| (s - if *y { 1.0 } else { 0.0 }).abs())
        .sum::<f64>()
        / analysis.len() as f64;
    Some((analysis_error - base_error).abs())
}

fn drift_score_policy(
    interventions: &[InterventionRecord],
    baseline_start: u64,
    analysis_start: u64,
    analysis_end: u64,
) -> Option<f64> {
    let baseline_count = interventions
        .iter()
        .filter(|i| i.recorded_at_ms >= baseline_start && i.recorded_at_ms < analysis_start)
        .count();
    let analysis_count = interventions
        .iter()
        .filter(|i| i.recorded_at_ms >= analysis_start && i.recorded_at_ms <= analysis_end)
        .count();
    let base_total_days = ((analysis_start.saturating_sub(baseline_start)) / (24 * 60 * 60 * 1000)).max(1);
    let analysis_total_days = ((analysis_end.saturating_sub(analysis_start)) / (24 * 60 * 60 * 1000)).max(1);
    let base_rate = baseline_count as f64 / base_total_days as f64;
    let analysis_rate = analysis_count as f64 / analysis_total_days as f64;
    Some((analysis_rate - base_rate).abs())
}

fn ratio(num: usize, den: usize) -> Option<f64> {
    if den == 0 {
        None
    } else {
        Some(num as f64 / den as f64)
    }
}

fn median_u64(values: &mut [u64]) -> Option<u64> {
    if values.is_empty() {
        return None;
    }
    values.sort_unstable();
    let mid = values.len() / 2;
    if values.len() % 2 == 1 {
        Some(values[mid])
    } else {
        Some((values[mid - 1].saturating_add(values[mid])) / 2)
    }
}

fn compute_net_benefit(labeled: &[(f64, bool, f64)], threshold_override: Option<f64>) -> Option<f64> {
    if labeled.is_empty() {
        return None;
    }
    let threshold = threshold_override.or_else(|| labeled.first().map(|(_, _, t)| *t))?;
    if threshold <= 0.0 || threshold >= 1.0 {
        return None;
    }

    let mut tp = 0f64;
    let mut fp = 0f64;
    for (score, label, _) in labeled {
        if *score >= threshold {
            if *label {
                tp += 1.0;
            } else {
                fp += 1.0;
            }
        }
    }
    let n = labeled.len() as f64;
    Some((tp / n) - (fp / n) * (threshold / (1.0 - threshold)))
}

fn nnt_from_net_benefit(net_benefit: Option<f64>) -> Option<f64> {
    let value = net_benefit?;
    if value <= 0.0 {
        None
    } else {
        Some(1.0 / value)
    }
}

fn simulate_missing_burst(labeled: &[(f64, bool, f64)]) -> Vec<(f64, bool, f64)> {
    labeled
        .iter()
        .enumerate()
        .filter_map(|(index, item)| if (index + 1) % 5 == 0 { None } else { Some(*item) })
        .collect()
}

fn simulate_outlier_stress(labeled: &[(f64, bool, f64)]) -> Vec<(f64, bool, f64)> {
    labeled
        .iter()
        .map(|(score, label, threshold)| {
            let stressed_score = if *score >= 0.9 {
                (1.0 - *score).max(0.0)
            } else if *score <= 0.1 {
                (1.0 - *score).min(1.0)
            } else {
                *score
            };
            (stressed_score, *label, *threshold)
        })
        .collect()
}

fn average_time_to_positive_event_hours(
    decisions: &[DecisionRecord],
    outcomes: &HashMap<String, OutcomeRecord>,
    treated_decisions: &HashMap<String, bool>,
    horizon_ms: u64,
) -> Option<f64> {
    let mut deltas = Vec::<f64>::new();
    for decision in decisions {
        let treated = treated_decisions
            .get(&decision.decision_id)
            .copied()
            .unwrap_or(false);
        if !treated_decisions.is_empty() && !treated {
            continue;
        }
        if treated_decisions.is_empty() && treated {
            continue;
        }
        let Some(outcome) = outcomes.get(&decision.decision_id) else {
            continue;
        };
        if !outcome.follow_up_complete || !outcome.outcome_label {
            continue;
        }
        if outcome.outcome_time_ms > decision.arrival_time_ms.saturating_add(horizon_ms) {
            continue;
        }
        let delta_ms = outcome.outcome_time_ms.saturating_sub(decision.arrival_time_ms);
        deltas.push(delta_ms as f64 / (60.0 * 60.0 * 1000.0));
    }
    if deltas.is_empty() {
        None
    } else {
        Some(deltas.iter().sum::<f64>() / deltas.len() as f64)
    }
}

fn compute_robustness_score(
    baseline_auc: Option<f64>,
    missing_burst_auc: Option<f64>,
    outlier_auc: Option<f64>,
    baseline_net_benefit: Option<f64>,
    policy_shift_net_benefit: Option<f64>,
) -> Option<f64> {
    let base_auc = baseline_auc?;
    let miss_auc = missing_burst_auc.unwrap_or(base_auc);
    let out_auc = outlier_auc.unwrap_or(base_auc);
    let base_nb = baseline_net_benefit.unwrap_or(0.0).max(0.0);
    let shift_nb = policy_shift_net_benefit.unwrap_or(base_nb).max(0.0);

    let auc_drop_missing = if base_auc > 0.0 { (base_auc - miss_auc).max(0.0) / base_auc } else { 0.0 };
    let auc_drop_outlier = if base_auc > 0.0 { (base_auc - out_auc).max(0.0) / base_auc } else { 0.0 };
    let nb_drop = if base_nb > 0.0 { (base_nb - shift_nb).max(0.0) / base_nb } else { 0.0 };

    let average_drop = (auc_drop_missing + auc_drop_outlier + nb_drop) / 3.0;
    Some((1.0 - average_drop).clamp(0.0, 1.0))
}

fn built_in_connector_templates() -> Vec<ConnectorTemplate> {
    vec![
        ConnectorTemplate {
            template_id: "generic_fastapi_http".to_string(),
            display_name: "Generic FastAPI HTTP".to_string(),
            runtime_target: RuntimeTarget::FastapiTransformers,
            execution_mode: ExecutionMode::External,
            required_config_fields: vec!["timeout_ms".to_string()],
            supports_health_check: true,
            supports_infer_test: true,
        },
        ConnectorTemplate {
            template_id: "torchserve_http".to_string(),
            display_name: "TorchServe HTTP".to_string(),
            runtime_target: RuntimeTarget::TorchServe,
            execution_mode: ExecutionMode::External,
            required_config_fields: vec!["model_name".to_string()],
            supports_health_check: true,
            supports_infer_test: true,
        },
        ConnectorTemplate {
            template_id: "triton_http".to_string(),
            display_name: "Triton HTTP".to_string(),
            runtime_target: RuntimeTarget::TritonTensorRt,
            execution_mode: ExecutionMode::External,
            required_config_fields: vec!["model_name".to_string()],
            supports_health_check: true,
            supports_infer_test: true,
        },
        ConnectorTemplate {
            template_id: "vllm_http".to_string(),
            display_name: "vLLM HTTP".to_string(),
            runtime_target: RuntimeTarget::Vllm,
            execution_mode: ExecutionMode::External,
            required_config_fields: vec!["task".to_string()],
            supports_health_check: true,
            supports_infer_test: true,
        },
        ConnectorTemplate {
            template_id: "tgi_http".to_string(),
            display_name: "TGI HTTP".to_string(),
            runtime_target: RuntimeTarget::Tgi,
            execution_mode: ExecutionMode::External,
            required_config_fields: vec!["task".to_string()],
            supports_health_check: true,
            supports_infer_test: true,
        },
        ConnectorTemplate {
            template_id: "local_script_bridge".to_string(),
            display_name: "Local Script Bridge".to_string(),
            runtime_target: RuntimeTarget::LocalMicroservice,
            execution_mode: ExecutionMode::External,
            required_config_fields: vec!["script_path".to_string()],
            supports_health_check: true,
            supports_infer_test: true,
        },
        ConnectorTemplate {
            template_id: "minimax_openai_compat".to_string(),
            display_name: "MiniMax (OpenAI-Compatible API)".to_string(),
            runtime_target: RuntimeTarget::MiniMax,
            execution_mode: ExecutionMode::External,
            required_config_fields: vec!["api_key".to_string()],
            supports_health_check: false,
            supports_infer_test: true,
        },
    ]
}

fn derive_health_endpoint(infer_endpoint: &str) -> String {
    if infer_endpoint.ends_with("/infer") {
        return infer_endpoint.trim_end_matches("/infer").to_string() + "/health";
    }
    if infer_endpoint.ends_with("/health") {
        return infer_endpoint.to_string();
    }
    format!("{}/health", infer_endpoint.trim_end_matches('/'))
}

fn redact_connector_config(value: Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut out = serde_json::Map::new();
            for (key, val) in map {
                let lower = key.to_ascii_lowercase();
                let masked = lower.contains("secret")
                    || lower.contains("token")
                    || lower.contains("password")
                    || lower.contains("api_key")
                    || lower.contains("apikey")
                    || lower.contains("authorization")
                    || lower.contains("auth_header");
                out.insert(
                    key,
                    if masked {
                        Value::String("[redacted]".to_string())
                    } else {
                        redact_connector_config(val)
                    },
                );
            }
            Value::Object(out)
        }
        Value::Array(items) => Value::Array(items.into_iter().map(redact_connector_config).collect()),
        _ => value,
    }
}

fn value_by_path<'a>(root: &'a Value, path: &str) -> Option<&'a Value> {
    let mut current = root;
    for segment in path.split('.') {
        if segment.trim().is_empty() {
            return None;
        }
        current = current.get(segment)?;
    }
    Some(current)
}

fn set_value_by_path(root: &mut Value, path: &str, value: Value) -> Result<(), String> {
    let parts = path
        .split('.')
        .filter(|part| !part.trim().is_empty())
        .collect::<Vec<_>>();
    if parts.is_empty() {
        return Err("target path cannot be empty".to_string());
    }

    let mut current = root;
    for key in &parts[..parts.len() - 1] {
        if !current.is_object() {
            *current = Value::Object(serde_json::Map::new());
        }
        let object = current
            .as_object_mut()
            .ok_or_else(|| "failed to build target mapping object".to_string())?;
        if !object.contains_key(*key) {
            object.insert((*key).to_string(), Value::Object(serde_json::Map::new()));
        }
        current = object
            .get_mut(*key)
            .ok_or_else(|| "failed to traverse target mapping object".to_string())?;
    }

    if !current.is_object() {
        *current = Value::Object(serde_json::Map::new());
    }
    let object = current
        .as_object_mut()
        .ok_or_else(|| "failed to set target mapping value".to_string())?;
    object.insert(parts[parts.len() - 1].to_string(), value);
    Ok(())
}

fn connector_contract_for_runtime(runtime_target: &RuntimeTarget) -> (Vec<String>, Vec<String>) {
    let canonical_optional = vec![
        "text".to_string(),
        "prompt".to_string(),
        "messages".to_string(),
        "features".to_string(),
        "records".to_string(),
        "image_path".to_string(),
        "image_base64".to_string(),
        "document_text".to_string(),
        "document_base64".to_string(),
        "audio_path".to_string(),
        "audio_base64".to_string(),
        "time_series".to_string(),
        "timestamp".to_string(),
    ];

    match runtime_target {
        RuntimeTarget::Vllm | RuntimeTarget::Tgi | RuntimeTarget::Ollama | RuntimeTarget::ManagedLlm | RuntimeTarget::MiniMax => (
            vec!["prompt".to_string()],
            vec![
                "messages".to_string(),
                "system_prompt".to_string(),
                "max_tokens".to_string(),
                "temperature".to_string(),
            ],
        ),
        RuntimeTarget::TorchXrayVision => (
            vec!["image_path_or_base64".to_string()],
            vec!["threshold".to_string()],
        ),
        RuntimeTarget::ClassicalMlService
        | RuntimeTarget::OnnxRuntimeCpu
        | RuntimeTarget::OnnxRuntimeServer
        | RuntimeTarget::EmbeddedOnnxRuntime => (vec!["features_or_records".to_string()], canonical_optional),
        _ => (vec![], canonical_optional),
    }
}

fn detect_input_paths(sample_input: &Value) -> Vec<String> {
    let mut paths = Vec::<String>::new();
    collect_paths(sample_input, "", &mut paths);
    paths.sort();
    paths
}

fn collect_paths(value: &Value, prefix: &str, out: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            for (key, val) in map {
                let next = if prefix.is_empty() {
                    key.to_string()
                } else {
                    format!("{prefix}.{key}")
                };
                out.push(next.clone());
                collect_paths(val, &next, out);
            }
        }
        Value::Array(items) => {
            if let Some(first) = items.first() {
                collect_paths(first, prefix, out);
            }
        }
        _ => {}
    }
}

fn suggest_mapping_profile(sample_input: &Value, runtime_target: &RuntimeTarget) -> MappingProfile {
    let path_list = detect_input_paths(sample_input);
    let mut rules = Vec::<MappingRule>::new();

    let candidates = mapping_target_candidates(runtime_target);
    for (target_path, aliases, required) in candidates {
        let Some(source_path) = find_source_path(&path_list, &aliases) else {
            continue;
        };
        let source_value = value_by_path(sample_input, &source_path);
        rules.push(MappingRule {
            source_path,
            target_path: target_path.to_string(),
            required,
            transform: infer_transform_for_value(source_value, target_path),
            default_value: None,
        });
    }

    MappingProfile {
        strict_mode: false,
        passthrough_unmapped: true,
        rules,
    }
}

fn mapping_target_candidates(runtime_target: &RuntimeTarget) -> Vec<(&'static str, Vec<&'static str>, bool)> {
    match runtime_target {
        RuntimeTarget::Vllm | RuntimeTarget::Tgi | RuntimeTarget::Ollama | RuntimeTarget::ManagedLlm | RuntimeTarget::MiniMax => vec![
            ("prompt", vec!["prompt", "text", "query", "message", "input_text"], true),
            ("messages", vec!["messages", "chat", "conversation", "turns"], false),
            ("system_prompt", vec!["system_prompt", "system", "instruction"], false),
            ("max_tokens", vec!["max_tokens", "max_new_tokens"], false),
            ("temperature", vec!["temperature", "temp"], false),
        ],
        RuntimeTarget::TorchXrayVision => vec![
            ("image_path", vec!["image_path", "path", "filepath", "file_path"], false),
            (
                "image_base64",
                vec!["image_base64", "image_bytes_base64", "base64", "content_base64"],
                false,
            ),
        ],
        _ => vec![
            ("features", vec!["features", "inputs", "attributes", "payload"], false),
            ("records", vec!["records", "rows", "batch", "instances"], false),
            ("text", vec!["text", "prompt", "query", "message", "input_text"], false),
            ("messages", vec!["messages", "chat", "conversation", "turns"], false),
            (
                "image_path",
                vec!["image_path", "path", "filepath", "file_path", "image.file_path"],
                false,
            ),
            (
                "image_base64",
                vec!["image_base64", "image_bytes_base64", "base64", "content_base64"],
                false,
            ),
            (
                "document_text",
                vec!["document_text", "doc_text", "content", "body", "note_text"],
                false,
            ),
            (
                "document_base64",
                vec!["document_base64", "pdf_base64", "doc_base64", "file_base64"],
                false,
            ),
            (
                "audio_path",
                vec!["audio_path", "wav_path", "mp3_path", "sound_path"],
                false,
            ),
            (
                "audio_base64",
                vec!["audio_base64", "wav_base64", "speech_base64", "sound_base64"],
                false,
            ),
            (
                "time_series",
                vec!["time_series", "series", "signal", "sequence", "measurements"],
                false,
            ),
            (
                "timestamp",
                vec!["timestamp", "event_time", "time", "ts"],
                false,
            ),
        ],
    }
}

fn find_source_path(paths: &[String], aliases: &[&str]) -> Option<String> {
    for alias in aliases {
        let normalized_alias = alias.to_ascii_lowercase();
        if let Some(exact) = paths.iter().find(|path| path.eq_ignore_ascii_case(alias)) {
            return Some(exact.clone());
        }
        if let Some(by_leaf) = paths.iter().find(|path| {
            path.split('.')
                .last()
                .map(|leaf| leaf.eq_ignore_ascii_case(&normalized_alias))
                .unwrap_or(false)
        }) {
            return Some(by_leaf.clone());
        }
        if let Some(by_contains) = paths.iter().find(|path| {
            path.to_ascii_lowercase().contains(&normalized_alias)
        }) {
            return Some(by_contains.clone());
        }
    }
    None
}

fn infer_transform_for_value(source_value: Option<&Value>, target_path: &str) -> MappingTransform {
    match (target_path, source_value) {
        ("max_tokens", Some(Value::String(_))) => MappingTransform::ToInteger,
        ("temperature", Some(Value::String(_))) => MappingTransform::ToNumber,
        ("image_base64", Some(Value::String(text))) => {
            if looks_like_base64(text) {
                MappingTransform::None
            } else {
                MappingTransform::Base64Encode
            }
        }
        _ => MappingTransform::None,
    }
}

fn looks_like_base64(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.len() < 16 || trimmed.len() % 4 != 0 {
        return false;
    }
    trimmed
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || ch == '+' || ch == '/' || ch == '=')
}

fn apply_transform(value: &Value, transform: &MappingTransform) -> Result<Value, String> {
    match transform {
        MappingTransform::None => Ok(value.clone()),
        MappingTransform::ToString => Ok(Value::String(match value {
            Value::String(text) => text.clone(),
            _ => canonical_json_string(value),
        })),
        MappingTransform::ToNumber => {
            if let Some(num) = value.as_f64() {
                serde_json::Number::from_f64(num)
                    .map(Value::Number)
                    .ok_or_else(|| "cannot convert value to number".to_string())
            } else if let Some(text) = value.as_str() {
                let parsed = text
                    .trim()
                    .parse::<f64>()
                    .map_err(|_| format!("cannot parse number from '{text}'"))?;
                serde_json::Number::from_f64(parsed)
                    .map(Value::Number)
                    .ok_or_else(|| "cannot convert parsed value to number".to_string())
            } else {
                Err("value is not numeric for ToNumber transform".to_string())
            }
        }
        MappingTransform::ToInteger => {
            if let Some(num) = value.as_i64() {
                Ok(Value::Number(num.into()))
            } else if let Some(text) = value.as_str() {
                let parsed = text
                    .trim()
                    .parse::<i64>()
                    .map_err(|_| format!("cannot parse integer from '{text}'"))?;
                Ok(Value::Number(parsed.into()))
            } else {
                Err("value is not integer for ToInteger transform".to_string())
            }
        }
        MappingTransform::ToBoolean => {
            if let Some(flag) = value.as_bool() {
                Ok(Value::Bool(flag))
            } else if let Some(text) = value.as_str() {
                let normalized = text.trim().to_ascii_lowercase();
                match normalized.as_str() {
                    "true" | "1" | "yes" | "y" => Ok(Value::Bool(true)),
                    "false" | "0" | "no" | "n" => Ok(Value::Bool(false)),
                    _ => Err(format!("cannot parse boolean from '{text}'")),
                }
            } else {
                Err("value is not boolean for ToBoolean transform".to_string())
            }
        }
        MappingTransform::Base64Encode => {
            if let Some(text) = value.as_str() {
                Ok(Value::String(base64::engine::general_purpose::STANDARD.encode(text)))
            } else {
                Err("Base64Encode requires string input".to_string())
            }
        }
    }
}

fn apply_mapping_profile(input: &Value, profile: &MappingProfile) -> Result<Value, String> {
    if profile.rules.is_empty() {
        return Ok(input.clone());
    }

    let mut output = if profile.passthrough_unmapped {
        input.clone()
    } else {
        Value::Object(serde_json::Map::new())
    };

    for MappingRule {
        source_path,
        target_path,
        required,
        transform,
        default_value,
    } in &profile.rules
    {
        let source_value = value_by_path(input, source_path).cloned().or_else(|| default_value.clone());
        let Some(source_value) = source_value else {
            if *required || profile.strict_mode {
                return Err(format!("missing required mapping source_path: {source_path}"));
            }
            continue;
        };

        let transformed = apply_transform(&source_value, transform)?;
        set_value_by_path(&mut output, target_path, transformed)?;
    }

    Ok(output)
}

fn build_modality_envelope(
    payload: &Value,
    decision_artifacts_dir: &Path,
    decision_id: &str,
    side: &str,
) -> Result<ModalityEnvelope, String> {
    let payload_serialized = canonical_json_string(payload);
    let payload_sha256 = sha256_hex(payload_serialized.as_bytes());
    let modality = detect_modality(payload);
    let rows = table_rows(payload);
    let cols = table_cols(payload);
    let shape = image_shape(payload);
    let mime_type = detect_mime_type(payload);
    let artifact_refs = collect_artifacts(payload, decision_artifacts_dir, decision_id, side)?;
    let preview = build_modality_preview(payload, &modality, rows, cols, &artifact_refs);

    Ok(ModalityEnvelope {
        modality,
        payload_sha256,
        mime_type,
        rows,
        cols,
        shape,
        artifact_refs,
        preview,
    })
}

fn normalize_modality_envelope(
    payload: &Value,
    existing: ModalityEnvelope,
    decision_artifacts_dir: &Path,
    decision_id: &str,
    side: &str,
) -> ModalityEnvelope {
    if existing.payload_sha256 != "legacy_unknown" && existing.modality != ModalityKind::Unknown {
        return existing;
    }
    build_modality_envelope(payload, decision_artifacts_dir, decision_id, side).unwrap_or(existing)
}

fn detect_modality(payload: &Value) -> ModalityKind {
    if looks_like_image_payload(payload) {
        return ModalityKind::Image;
    }
    if table_rows(payload).is_some() {
        return ModalityKind::Table;
    }
    if payload.is_string() {
        return ModalityKind::Text;
    }
    if payload.is_object() || payload.is_array() {
        return ModalityKind::Structured;
    }
    ModalityKind::Unknown
}

fn looks_like_image_payload(payload: &Value) -> bool {
    match payload {
        Value::String(text) => text.starts_with("data:image/"),
        Value::Object(map) => {
            map.keys().any(|key| {
                let lower = key.to_ascii_lowercase();
                lower.contains("image") || lower.contains("pixel") || lower.contains("dicom")
            })
        }
        _ => false,
    }
}

fn table_rows(payload: &Value) -> Option<usize> {
    if let Some(rows) = payload.get("rows").and_then(Value::as_array) {
        return Some(rows.len());
    }
    payload.as_array().map(|rows| rows.len())
}

fn table_cols(payload: &Value) -> Option<usize> {
    let rows = payload
        .get("rows")
        .and_then(Value::as_array)
        .or_else(|| payload.as_array())?;
    let first = rows.first()?;
    if let Some(map) = first.as_object() {
        return Some(map.len());
    }
    if let Some(cols) = first.as_array() {
        return Some(cols.len());
    }
    None
}

fn image_shape(payload: &Value) -> Option<Vec<usize>> {
    let Some(map) = payload.as_object() else {
        return None;
    };
    if let Some(shape) = map.get("shape").and_then(Value::as_array) {
        let out = shape
            .iter()
            .filter_map(Value::as_u64)
            .map(|v| v as usize)
            .collect::<Vec<_>>();
        if !out.is_empty() {
            return Some(out);
        }
    }
    let width = map.get("width").and_then(Value::as_u64).map(|v| v as usize);
    let height = map.get("height").and_then(Value::as_u64).map(|v| v as usize);
    match (width, height) {
        (Some(w), Some(h)) => Some(vec![h, w]),
        _ => None,
    }
}

fn detect_mime_type(payload: &Value) -> Option<String> {
    match payload {
        Value::String(text) => parse_data_uri(text).map(|(mime, _)| mime),
        Value::Object(map) => {
            if let Some(mime) = map.get("mime_type").and_then(Value::as_str) {
                return Some(mime.to_string());
            }
            map.values()
                .filter_map(Value::as_str)
                .find_map(|value| parse_data_uri(value).map(|(mime, _)| mime))
        }
        _ => None,
    }
}

fn collect_artifacts(
    payload: &Value,
    decision_artifacts_dir: &Path,
    decision_id: &str,
    side: &str,
) -> Result<Vec<ArtifactReference>, String> {
    let mut refs = Vec::new();
    let mut counter = 0usize;
    collect_artifacts_inner(
        payload,
        decision_artifacts_dir,
        decision_id,
        side,
        "payload",
        &mut counter,
        &mut refs,
    )?;
    Ok(refs)
}

fn collect_artifacts_inner(
    value: &Value,
    decision_artifacts_dir: &Path,
    decision_id: &str,
    side: &str,
    path: &str,
    counter: &mut usize,
    refs: &mut Vec<ArtifactReference>,
) -> Result<(), String> {
    match value {
        Value::Object(map) => {
            for (key, entry) in map {
                collect_artifacts_inner(
                    entry,
                    decision_artifacts_dir,
                    decision_id,
                    side,
                    &format!("{path}.{key}"),
                    counter,
                    refs,
                )?;
            }
        }
        Value::Array(items) => {
            for (index, entry) in items.iter().enumerate() {
                collect_artifacts_inner(
                    entry,
                    decision_artifacts_dir,
                    decision_id,
                    side,
                    &format!("{path}[{index}]"),
                    counter,
                    refs,
                )?;
            }
        }
        Value::String(text) => {
            let lower_path = path.to_ascii_lowercase();
            let should_try = text.starts_with("data:image/")
                || lower_path.contains("image")
                || lower_path.contains("pixel")
                || lower_path.contains("dicom");
            if !should_try {
                return Ok(());
            }

            let Some((mime_type, bytes)) = decode_possible_binary(text) else {
                return Ok(());
            };
            if bytes.is_empty() {
                return Ok(());
            }

            let sha = sha256_hex(&bytes);
            let extension = extension_from_mime(&mime_type);
            let artifact_id = format!("{}_{}_{}", side, &sha[..12], *counter);
            *counter = counter.saturating_add(1);

            let artifact_dir = decision_artifacts_dir.join(decision_id);
            fs::create_dir_all(&artifact_dir)
                .map_err(|e| format!("failed to create artifact dir {}: {e}", artifact_dir.display()))?;
            let file_name = format!("{}.{}", artifact_id, extension);
            let absolute_path = artifact_dir.join(&file_name);
            fs::write(&absolute_path, &bytes)
                .map_err(|e| format!("failed to write artifact {}: {e}", absolute_path.display()))?;

            refs.push(ArtifactReference {
                artifact_id,
                side: side.to_string(),
                field_path: path.to_string(),
                sha256: sha,
                mime_type: Some(mime_type),
                size_bytes: bytes.len(),
                relative_path: format!("decision_artifacts/{decision_id}/{file_name}"),
            });
        }
        _ => {}
    }
    Ok(())
}

fn decode_possible_binary(text: &str) -> Option<(String, Vec<u8>)> {
    if let Some((mime, payload)) = parse_data_uri(text) {
        let bytes = base64::engine::general_purpose::STANDARD.decode(payload).ok()?;
        return Some((mime, bytes));
    }
    if text.len() > 4096 {
        let bytes = base64::engine::general_purpose::STANDARD.decode(text).ok()?;
        if !bytes.is_empty() {
            return Some(("application/octet-stream".to_string(), bytes));
        }
    }
    None
}

fn parse_data_uri(text: &str) -> Option<(String, &str)> {
    if !text.starts_with("data:") {
        return None;
    }
    let comma = text.find(',')?;
    let header = &text[..comma];
    let payload = &text[comma + 1..];
    if !header.ends_with(";base64") {
        return None;
    }
    let mime = header
        .trim_start_matches("data:")
        .trim_end_matches(";base64")
        .to_string();
    Some((mime, payload))
}

fn extension_from_mime(mime: &str) -> &'static str {
    match mime {
        "image/png" => "png",
        "image/jpeg" | "image/jpg" => "jpg",
        "image/webp" => "webp",
        "image/gif" => "gif",
        "image/tiff" => "tiff",
        _ => "bin",
    }
}

fn build_modality_preview(
    payload: &Value,
    modality: &ModalityKind,
    rows: Option<usize>,
    cols: Option<usize>,
    artifact_refs: &[ArtifactReference],
) -> Value {
    match modality {
        ModalityKind::Image => json!({
            "artifact_count": artifact_refs.len(),
            "first_artifact_id": artifact_refs.first().map(|item| item.artifact_id.clone()),
            "mime_type": artifact_refs.first().and_then(|item| item.mime_type.clone()),
            "size_bytes": artifact_refs.first().map(|item| item.size_bytes),
        }),
        ModalityKind::Table => {
            let rows_value = payload
                .get("rows")
                .cloned()
                .or_else(|| payload.as_array().map(|items| Value::Array(items.clone())))
                .unwrap_or(Value::Array(Vec::new()));
            let sampled_rows = rows_value
                .as_array()
                .map(|items| items.iter().take(20).cloned().collect::<Vec<_>>())
                .unwrap_or_default();
            json!({
                "rows": rows,
                "cols": cols,
                "sample": sampled_rows,
            })
        }
        ModalityKind::Text => {
            if let Some(text) = payload.as_str() {
                json!({"text": truncate_text(text, 1024)})
            } else {
                Value::Null
            }
        }
        ModalityKind::Structured => truncate_large_strings(payload.clone(), 1024),
        ModalityKind::Unknown => truncate_large_strings(payload.clone(), 512),
    }
}

fn truncate_large_strings(mut value: Value, max_len: usize) -> Value {
    fn inner(value: &mut Value, max_len: usize) {
        match value {
            Value::Object(map) => {
                for entry in map.values_mut() {
                    inner(entry, max_len);
                }
            }
            Value::Array(items) => {
                for entry in items {
                    inner(entry, max_len);
                }
            }
            Value::String(text) => {
                if text.len() > max_len {
                    *text = format!("{}...", &text[..max_len]);
                }
            }
            _ => {}
        }
    }
    inner(&mut value, max_len);
    value
}

fn truncate_text(text: &str, max_len: usize) -> String {
    if text.len() <= max_len {
        return text.to_string();
    }
    format!("{}...", &text[..max_len])
}

fn redact_modality_envelope(
    envelope: &mut ModalityEnvelope,
    path: &str,
    redacted_fields: &mut Vec<String>,
) {
    match envelope.modality {
        ModalityKind::Image => {
            envelope.preview = json!({
                "redacted": true,
                "payload_sha256": envelope.payload_sha256,
                "mime_type": envelope.mime_type,
                "artifact_count": envelope.artifact_refs.len(),
            });
            redacted_fields.push(format!("{path}.preview"));
            envelope.artifact_refs.clear();
            redacted_fields.push(format!("{path}.artifact_refs"));
        }
        ModalityKind::Table => {
            redact_value_by_policy(&mut envelope.preview, &format!("{path}.preview"), redacted_fields);
        }
        _ => {
            redact_value_by_policy(&mut envelope.preview, &format!("{path}.preview"), redacted_fields);
        }
    }
}

fn extract_external_score(value: &Value) -> Option<f64> {
    if let Some(score) = value.get("score").and_then(Value::as_f64) {
        return Some(score);
    }
    value
        .get("output")
        .and_then(|output| output.get("score"))
        .and_then(Value::as_f64)
}

fn compute_field_drifts(original: &Value, reinference: &Value) -> Vec<ReinferenceFieldDrift> {
    let mut drifts = Vec::new();
    let orig_map = match original.as_object() {
        Some(m) => m,
        None => return drifts,
    };
    let reinfr_map = match reinference.as_object() {
        Some(m) => m,
        None => return drifts,
    };

    for (key, orig_val) in orig_map {
        let reinfr_val = reinfr_map.get(key).unwrap_or(&Value::Null);
        if orig_val != reinfr_val {
            let orig_num = orig_val.as_f64();
            let reinfr_num = reinfr_val.as_f64();
            let (drift_amount, drift_direction) = match (orig_num, reinfr_num) {
                (Some(o), Some(r)) => {
                    let delta = r - o;
                    let direction = if delta.abs() < 1e-12 {
                        "unchanged"
                    } else if delta > 0.0 {
                        "increased"
                    } else {
                        "decreased"
                    };
                    (Some(delta), direction.to_string())
                }
                _ => (None, "changed".to_string()),
            };
            drifts.push(ReinferenceFieldDrift {
                field_name: key.clone(),
                original_value: orig_val.clone(),
                reinference_value: reinfr_val.clone(),
                drift_amount,
                drift_direction,
            });
        }
    }
    // Check keys that exist only in reinference output
    for (key, reinfr_val) in reinfr_map {
        if !orig_map.contains_key(key) {
            drifts.push(ReinferenceFieldDrift {
                field_name: key.clone(),
                original_value: Value::Null,
                reinference_value: reinfr_val.clone(),
                drift_amount: None,
                drift_direction: "added".to_string(),
            });
        }
    }
    drifts
}

fn redact_value_by_policy(value: &mut Value, path: &str, redacted_fields: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            let keys = map.keys().cloned().collect::<Vec<_>>();
            for key in keys {
                if let Some(entry) = map.get_mut(&key) {
                    let key_lower = key.to_ascii_lowercase();
                    let child_path = format!("{path}.{key}");
                    if is_sensitive_key(&key_lower) {
                        *entry = Value::String("[redacted]".to_string());
                        redacted_fields.push(child_path);
                    } else {
                        redact_value_by_policy(entry, &child_path, redacted_fields);
                    }
                }
            }
        }
        Value::Array(items) => {
            for (index, item) in items.iter_mut().enumerate() {
                redact_value_by_policy(item, &format!("{path}[{index}]"), redacted_fields);
            }
        }
        Value::String(text) => {
            if text.len() > 256 {
                *value = Value::String(format!("{}...", &text[..256]));
                redacted_fields.push(path.to_string());
            }
        }
        _ => {}
    }
}

fn is_sensitive_key(key_lower: &str) -> bool {
    [
        "patient",
        "encounter",
        "order",
        "name",
        "email",
        "phone",
        "address",
        "dob",
        "mrn",
        "ssn",
        "note",
        "text",
        "request_id",
    ]
    .iter()
    .any(|needle| key_lower.contains(needle))
}

fn sanitize_text(input: Option<&String>, fallback: &str) -> String {
    let candidate = input
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
        .map(|value| value.to_string());
    candidate.unwrap_or_else(|| fallback.to_string())
}

fn build_provenance_context(request: &ScoreRequest, triggered_at_ms: u64) -> ProvenanceContext {
    ProvenanceContext {
        actor_id: sanitize_text(
            request.actor_id.as_ref(),
            &format!("system:{}", request.tenant_id),
        ),
        actor_role: sanitize_text(request.actor_role.as_ref(), "service"),
        source_system: sanitize_text(request.source_system.as_ref(), "ifay_platform_api"),
        request_id: sanitize_text(
            request.request_id.as_ref(),
            &format!("req-{}", Uuid::new_v4()),
        ),
        purpose_of_use: sanitize_text(
            request.purpose_of_use.as_ref(),
            "clinical_risk_evaluation",
        ),
        triggered_at_ms,
    }
}

fn build_clinical_context(request: &ScoreRequest) -> ClinicalContext {
    ClinicalContext {
        patient_pseudonym: request.patient_pseudonym.clone().filter(|v| !v.trim().is_empty()),
        encounter_id: request.encounter_id.clone().filter(|v| !v.trim().is_empty()),
        order_id: request.order_id.clone().filter(|v| !v.trim().is_empty()),
    }
}

fn infer_consent_status(inputs: &Value) -> String {
    let Some(map) = inputs.as_object() else {
        return "unknown".to_string();
    };

    if let Some(value) = map.get("consent_status").and_then(Value::as_str) {
        let normalized = value.trim().to_ascii_lowercase();
        if !normalized.is_empty() {
            return normalized;
        }
    }

    if let Some(consent) = map.get("consent") {
        if consent.as_bool() == Some(true) {
            return "documented".to_string();
        }
        if consent.as_bool() == Some(false) {
            return "denied".to_string();
        }
    }

    "unknown".to_string()
}

fn evaluate_compliance_context(
    request: &ScoreRequest,
    integrity: &IntegrityCheck,
    inputs: &Value,
    evaluated_at_ms: u64,
) -> ComplianceContext {
    let consent_status = request
        .consent_status
        .as_ref()
        .map(|value| value.trim().to_ascii_lowercase())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| infer_consent_status(inputs));

    let mut failed_rules = Vec::new();
    if inputs.as_object().map_or(true, |map| map.is_empty()) {
        failed_rules.push("input_payload_must_have_named_features".to_string());
    }
    if !integrity.snapshot_ok {
        failed_rules.push("model_snapshot_integrity_failed".to_string());
    }
    if matches!(integrity.local_source_ok, Some(false)) {
        failed_rules.push("model_local_source_drift_detected".to_string());
    }
    if consent_status == "denied" || consent_status == "withdrawn" {
        failed_rules.push("patient_consent_not_valid".to_string());
    }

    ComplianceContext {
        policy_version: sanitize_text(request.policy_version.as_ref(), "ifay_policy_v1"),
        consent_status,
        compliant: failed_rules.is_empty(),
        failed_rules,
        reviewer_id: request.reviewer_id.clone().filter(|v| !v.trim().is_empty()),
        override_reason: request.override_reason.clone().filter(|v| !v.trim().is_empty()),
        evaluated_at_ms,
    }
}
