use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ModalityKind {
    Image,
    Table,
    Text,
    Structured,
    Unknown,
}

impl Default for ModalityKind {
    fn default() -> Self {
        Self::Unknown
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ArtifactReference {
    pub artifact_id: String,
    pub side: String,
    pub field_path: String,
    pub sha256: String,
    pub mime_type: Option<String>,
    pub size_bytes: usize,
    pub relative_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModalityEnvelope {
    #[serde(default)]
    pub modality: ModalityKind,
    pub payload_sha256: String,
    pub mime_type: Option<String>,
    pub rows: Option<usize>,
    pub cols: Option<usize>,
    pub shape: Option<Vec<usize>>,
    #[serde(default)]
    pub artifact_refs: Vec<ArtifactReference>,
    #[serde(default)]
    pub preview: Value,
}

impl Default for ModalityEnvelope {
    fn default() -> Self {
        Self {
            modality: ModalityKind::Unknown,
            payload_sha256: "legacy_unknown".to_string(),
            mime_type: None,
            rows: None,
            cols: None,
            shape: None,
            artifact_refs: Vec::new(),
            preview: Value::Null,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionMode {
    Internal,
    External,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ViewMode {
    Dev,
    Safe,
}

impl Default for ViewMode {
    fn default() -> Self {
        Self::Dev
    }
}

impl Default for ExecutionMode {
    fn default() -> Self {
        Self::Internal
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RuntimeTarget {
    InternalIfay,
    TorchXrayVision,
    TorchServe,
    FastapiTransformers,
    OnnxRuntimeServer,
    EmbeddedOnnxRuntime,
    TritonTensorRt,
    Vllm,
    Tgi,
    Ollama,
    ManagedLlm,
    MiniMax,
    OnnxRuntimeCpu,
    LocalMicroservice,
    ClassicalMlService,
}

impl Default for RuntimeTarget {
    fn default() -> Self {
        Self::InternalIfay
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ReplayPolicy {
    Replayable,
    AttestedOnly,
}

impl Default for ReplayPolicy {
    fn default() -> Self {
        Self::Replayable
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RolloutStage {
    Shadow,
    Canary,
    FullCutover,
}

impl Default for RolloutStage {
    fn default() -> Self {
        Self::FullCutover
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RolloutPolicy {
    #[serde(default)]
    pub stage: RolloutStage,
    #[serde(default = "default_canary_percentage")]
    pub canary_percentage: u8,
    #[serde(default = "default_rollback_enabled")]
    pub rollback_enabled: bool,
}

impl Default for RolloutPolicy {
    fn default() -> Self {
        Self {
            stage: RolloutStage::FullCutover,
            canary_percentage: 100,
            rollback_enabled: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeRoute {
    pub execution_mode: ExecutionMode,
    pub runtime_target: RuntimeTarget,
    pub adapter_hint: String,
    pub external_endpoint: Option<String>,
    #[serde(default)]
    pub replay_policy: ReplayPolicy,
    #[serde(default)]
    pub rollout: RolloutPolicy,
    pub timeout_ms: u64,
    pub max_retries: u8,
    pub circuit_breaker_fail_threshold: u32,
    pub circuit_breaker_cooldown_ms: u64,
}

impl Default for RuntimeRoute {
    fn default() -> Self {
        Self {
            execution_mode: ExecutionMode::Internal,
            runtime_target: RuntimeTarget::InternalIfay,
            adapter_hint: "internal_deterministic_runtime".to_string(),
            external_endpoint: None,
            replay_policy: ReplayPolicy::Replayable,
            rollout: RolloutPolicy::default(),
            timeout_ms: 6_000,
            max_retries: 2,
            circuit_breaker_fail_threshold: 3,
            circuit_breaker_cooldown_ms: 30_000,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeEvidence {
    pub adapter_name: String,
    pub execution_mode: ExecutionMode,
    pub runtime_target: RuntimeTarget,
    pub request_hash: String,
    pub attempts: u8,
    pub latency_ms: u64,
    pub fallback_applied: bool,
    pub circuit_state: String,
    #[serde(default = "default_runtime_status")]
    pub status: String,
    #[serde(default)]
    pub replay_policy: ReplayPolicy,
    pub external_endpoint: Option<String>,
    pub runtime_version: Option<String>,
    pub runtime_image_digest: Option<String>,
    pub shadow_score: Option<f64>,
    pub shadow_output_fingerprint: Option<String>,
    pub shadow_match: Option<bool>,
    pub upstream_model_id: Option<String>,
    pub upstream_status_code: Option<u16>,
}

fn default_runtime_status() -> String {
    "legacy_unknown".to_string()
}

fn default_canary_percentage() -> u8 {
    100
}

fn default_rollback_enabled() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelSource {
    LocalPath { absolute_path: String },
    UploadedBytes,
    ExternalProxy,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelRecord {
    pub tenant_id: String,
    pub model_id: String,
    pub model_name: Option<String>,
    pub model_hash: String,
    pub snapshot_path: String,
    pub source: ModelSource,
    #[serde(default)]
    pub runtime_route: RuntimeRoute,
    #[serde(default)]
    pub connector_template_id: Option<String>,
    #[serde(default)]
    pub connector_config_redacted: Value,
    #[serde(default)]
    pub mapping_profile: MappingProfile,
    pub registered_at_ms: u64,
    pub numeric_precision_digits: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MappingTransform {
    None,
    ToString,
    ToNumber,
    ToInteger,
    ToBoolean,
    Base64Encode,
}

impl Default for MappingTransform {
    fn default() -> Self {
        Self::None
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MappingRule {
    pub source_path: String,
    pub target_path: String,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub transform: MappingTransform,
    #[serde(default)]
    pub default_value: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MappingProfile {
    #[serde(default)]
    pub strict_mode: bool,
    #[serde(default)]
    pub passthrough_unmapped: bool,
    #[serde(default)]
    pub rules: Vec<MappingRule>,
}

impl Default for MappingProfile {
    fn default() -> Self {
        Self {
            strict_mode: false,
            passthrough_unmapped: true,
            rules: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectorTemplate {
    pub template_id: String,
    pub display_name: String,
    pub runtime_target: RuntimeTarget,
    pub execution_mode: ExecutionMode,
    pub required_config_fields: Vec<String>,
    pub supports_health_check: bool,
    pub supports_infer_test: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectorProfileRecord {
    pub profile_id: String,
    pub tenant_id: String,
    pub model_id: String,
    pub connector_template_id: String,
    pub runtime_target: RuntimeTarget,
    pub execution_mode: ExecutionMode,
    pub external_endpoint: Option<String>,
    pub connector_config_redacted: Value,
    pub mapping_profile: MappingProfile,
    pub created_at_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DecisionRecord {
    pub tenant_id: String,
    pub decision_id: String,
    pub model_id: String,
    pub model_hash: String,
    pub trace_id: u64,
    pub timestamp_start: u64,
    pub timestamp_end: u64,
    pub container_id: u16,
    pub op_code: u16,
    pub param: u8,
    pub state: u8,
    pub shift_k: u8,
    pub global_op: u8,
    pub global_param: u8,
    pub canonical_inputs: String,
    #[serde(default)]
    pub event_time_ms: u64,
    #[serde(default)]
    pub arrival_time_ms: u64,
    #[serde(default = "default_event_timezone")]
    pub event_timezone: String,
    #[serde(default)]
    pub event_timezone_offset_minutes: i16,
    #[serde(default)]
    pub event_latency_ms: u64,
    #[serde(default)]
    pub input_payload: Value,
    pub output_score: f64,
    #[serde(default = "default_decision_threshold")]
    pub decision_threshold: f64,
    #[serde(default)]
    pub model_registered_at_ms: u64,
    pub output_fingerprint: String,
    #[serde(default)]
    pub output_payload: Value,
    #[serde(default)]
    pub input_modality: ModalityEnvelope,
    #[serde(default)]
    pub output_modality: ModalityEnvelope,
    pub kernel_event_count: usize,
    #[serde(default)]
    pub runtime_evidence: RuntimeEvidence,
    #[serde(default)]
    pub provenance: ProvenanceContext,
    #[serde(default)]
    pub synthesis_provenance: Option<SynthesisProvenance>,
    #[serde(default)]
    pub clinical_context: ClinicalContext,
    #[serde(default)]
    pub compliance: ComplianceContext,
    pub created_at_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SynthesisProvenance {
    pub model_id: String,
    pub model_version: String,
    pub prompt_template_hash: String,
    #[serde(default)]
    pub grounding_refs: Vec<Value>,
    pub pipeline_stage: String,
    pub container_state_before: u8,
    pub container_state_after: u8,
    pub decision_record_id: String,
    pub model_pick_audit_sequence: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProvenanceContext {
    pub actor_id: String,
    pub actor_role: String,
    pub source_system: String,
    pub request_id: String,
    pub purpose_of_use: String,
    pub triggered_at_ms: u64,
}

impl Default for ProvenanceContext {
    fn default() -> Self {
        Self {
            actor_id: "legacy_untracked".to_string(),
            actor_role: "unknown".to_string(),
            source_system: "legacy_source".to_string(),
            request_id: "legacy_request".to_string(),
            purpose_of_use: "legacy_decision_record".to_string(),
            triggered_at_ms: 0,
        }
    }
}

impl Default for RuntimeEvidence {
    fn default() -> Self {
        Self {
            adapter_name: "legacy_runtime".to_string(),
            execution_mode: ExecutionMode::Internal,
            runtime_target: RuntimeTarget::InternalIfay,
            request_hash: "legacy_request_hash".to_string(),
            attempts: 1,
            latency_ms: 0,
            fallback_applied: false,
            circuit_state: "legacy_unknown".to_string(),
            status: "legacy_unknown".to_string(),
            replay_policy: ReplayPolicy::Replayable,
            external_endpoint: None,
            runtime_version: None,
            runtime_image_digest: None,
            shadow_score: None,
            shadow_output_fingerprint: None,
            shadow_match: None,
            upstream_model_id: None,
            upstream_status_code: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClinicalContext {
    pub patient_pseudonym: Option<String>,
    pub encounter_id: Option<String>,
    pub order_id: Option<String>,
}

impl Default for ClinicalContext {
    fn default() -> Self {
        Self {
            patient_pseudonym: None,
            encounter_id: None,
            order_id: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComplianceContext {
    pub policy_version: String,
    pub consent_status: String,
    pub compliant: bool,
    pub failed_rules: Vec<String>,
    pub reviewer_id: Option<String>,
    pub override_reason: Option<String>,
    pub evaluated_at_ms: u64,
}

impl Default for ComplianceContext {
    fn default() -> Self {
        Self {
            policy_version: "legacy_policy".to_string(),
            consent_status: "unknown".to_string(),
            compliant: false,
            failed_rules: vec!["legacy_record_missing_compliance_context".to_string()],
            reviewer_id: None,
            override_reason: None,
            evaluated_at_ms: 0,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct RegisterModelRequest {
    pub tenant_id: String,
    pub model_name: Option<String>,
    pub numeric_precision_digits: Option<u32>,
    pub execution_mode: Option<ExecutionMode>,
    pub runtime_target: Option<RuntimeTarget>,
    pub external_endpoint: Option<String>,
    pub replay_policy: Option<ReplayPolicy>,
    pub rollout_stage: Option<RolloutStage>,
    pub canary_percentage: Option<u8>,
    pub rollback_enabled: Option<bool>,
    pub timeout_ms: Option<u64>,
    pub max_retries: Option<u8>,
    pub circuit_breaker_fail_threshold: Option<u32>,
    pub circuit_breaker_cooldown_ms: Option<u64>,
    pub local_path: Option<String>,
    pub model_bytes_base64: Option<String>,
    pub connector_template_id: Option<String>,
    pub connector_config: Option<Value>,
    pub mapping_profile: Option<MappingProfile>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RegisterModelResponse {
    pub tenant_id: String,
    pub model_id: String,
    pub model_hash: String,
    pub source: String,
    pub execution_mode: ExecutionMode,
    pub runtime_target: RuntimeTarget,
    pub replay_policy: ReplayPolicy,
    pub rollout_stage: RolloutStage,
    pub canary_percentage: u8,
    pub rollback_enabled: bool,
    pub adapter_hint: String,
    pub external_endpoint: Option<String>,
    pub snapshot_path: String,
    pub numeric_precision_digits: u32,
    pub integrity_status: String,
    pub connector_template_id: Option<String>,
    pub mapping_rules_count: usize,
    pub connector_config_redacted: Value,
}

#[derive(Debug, Clone, Serialize)]
pub struct ConnectorTemplatesResponse {
    pub total: usize,
    pub items: Vec<ConnectorTemplate>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ConnectorTemplatesQuery {
    pub runtime_target: Option<RuntimeTarget>,
    pub execution_mode: Option<ExecutionMode>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ValidateConnectorRequest {
    pub tenant_id: String,
    pub connector_template_id: String,
    pub runtime_target: RuntimeTarget,
    pub execution_mode: ExecutionMode,
    pub external_endpoint: Option<String>,
    pub connector_config: Option<Value>,
    pub mapping_profile: Option<MappingProfile>,
    pub sample_input: Option<Value>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ValidateConnectorResponse {
    pub valid: bool,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    pub connector_config_redacted: Value,
    pub mapping_rules_count: usize,
    pub contract_required_paths: Vec<String>,
    pub contract_optional_paths: Vec<String>,
    pub detected_input_paths: Vec<String>,
    pub suggested_mapping_profile: Option<MappingProfile>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TestConnectorResponse {
    pub valid: bool,
    pub health_check_ok: bool,
    pub infer_test_ok: bool,
    pub health_check_status_code: Option<u16>,
    pub infer_status_code: Option<u16>,
    pub diagnostics: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ConnectorProfilesQuery {
    pub tenant_id: String,
    pub model_id: Option<String>,
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ConnectorProfilesResponse {
    pub tenant_id: String,
    pub total: usize,
    pub items: Vec<ConnectorProfileRecord>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ScoreRequest {
    pub tenant_id: String,
    pub model_id: String,
    pub inputs: Value,
    pub event_time_ms: Option<u64>,
    pub event_timezone: Option<String>,
    pub actor_id: Option<String>,
    pub actor_role: Option<String>,
    pub source_system: Option<String>,
    pub request_id: Option<String>,
    pub purpose_of_use: Option<String>,
    pub patient_pseudonym: Option<String>,
    pub encounter_id: Option<String>,
    pub order_id: Option<String>,
    pub policy_version: Option<String>,
    pub consent_status: Option<String>,
    pub reviewer_id: Option<String>,
    pub override_reason: Option<String>,
    pub trace_id: Option<u64>,
    pub container_id: Option<u16>,
    pub op_code: Option<u16>,
    pub param: Option<u8>,
    pub state: Option<u8>,
    pub shift_k: Option<u8>,
    pub global_op: Option<u8>,
    pub global_param: Option<u8>,
    pub synthesis_model_version: Option<String>,
    pub prompt_template_hash: Option<String>,
    pub grounding_refs: Option<Vec<Value>>,
    pub stage_state_before: Option<u8>,
    pub stage_state_after: Option<u8>,
    pub model_pick_audit_sequence: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ScoreResponse {
    pub tenant_id: String,
    pub decision_id: String,
    pub model_id: String,
    pub trace_id: u64,
    pub score: f64,
    pub output_fingerprint: String,
    pub timestamp_start: u64,
    pub timestamp_end: u64,
    pub event_time_ms: u64,
    pub arrival_time_ms: u64,
    pub event_timezone: String,
    pub event_timezone_offset_minutes: i16,
    pub event_latency_ms: u64,
    pub kernel_event_count: usize,
    pub runtime_evidence: RuntimeEvidence,
    pub triggered_by: String,
    pub request_id: String,
    pub compliance_status: String,
    pub integrity: IntegrityCheck,
}

/// Request from an external model to log a pre-computed decision.  
/// Used in decoupled mode where the model runs outside IFAY and pushes results.
#[derive(Debug, Clone, Deserialize)]
pub struct IngestDecisionRequest {
    pub tenant_id: String,
    pub model_id: String,
    /// The inputs that were fed to the model
    pub inputs: Value,
    /// The model's computed outputs (entire prediction payload)
    pub outputs: Value,
    /// Primary score extracted from outputs (e.g., probability, confidence)
    pub score: f64,
    /// Optional event timestamp (defaults to arrival time)
    pub event_time_ms: Option<u64>,
    /// Timezone of the event
    pub event_timezone: Option<String>,
    /// Who triggered this inference
    pub actor_id: Option<String>,
    pub actor_role: Option<String>,
    pub source_system: Option<String>,
    /// Correlation ID for distributed tracing
    pub request_id: Option<String>,
    /// Model's own trace/request ID for linking
    pub external_trace_id: Option<String>,
    /// Latency observed at model side (ms)
    pub model_latency_ms: Option<u64>,
    /// Runtime that produced this output (e.g., "pytorch", "tensorflow", "onnx")
    pub runtime_name: Option<String>,
    pub runtime_version: Option<String>,
}

/// Response after logging a decision from an external model.
#[derive(Debug, Clone, Serialize)]
pub struct IngestDecisionResponse {
    pub tenant_id: String,
    pub decision_id: String,
    pub model_id: String,
    pub event_time_ms: u64,
    pub arrival_time_ms: u64,
    pub output_fingerprint: String,
    pub integrity: IntegrityCheck,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateRolloutRequest {
    pub tenant_id: String,
    pub rollout_stage: RolloutStage,
    pub canary_percentage: Option<u8>,
    pub rollback_enabled: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
pub struct UpdateRolloutResponse {
    pub tenant_id: String,
    pub model_id: String,
    pub rollout_stage: RolloutStage,
    pub canary_percentage: u8,
    pub rollback_enabled: bool,
    pub execution_mode: ExecutionMode,
    pub runtime_target: RuntimeTarget,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TenantQuery {
    pub tenant_id: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ArtifactQuery {
    pub tenant_id: String,
    pub actor: Option<String>,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DecisionArtifactsResponse {
    pub tenant_id: String,
    pub decision_id: String,
    pub total: usize,
    pub items: Vec<ArtifactReference>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReplayResponse {
    pub tenant_id: String,
    pub decision_id: String,
    pub replay_strategy: String,
    pub replay_status: String,
    pub alteration_status: String,
    pub original_score: f64,
    pub replay_score: f64,
    pub deterministic_match: bool,
    pub original_fingerprint: String,
    pub replay_fingerprint: String,
    pub replay_trace_id: u64,
    pub replay_timestamp_start: u64,
    pub replay_timestamp_end: u64,
    pub replay_kernel_event_count: usize,
    pub integrity: IntegrityCheck,
    pub projection: ProjectionMetadata,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReinferenceFieldDrift {
    pub field_name: String,
    pub original_value: Value,
    pub reinference_value: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drift_amount: Option<f64>,
    pub drift_direction: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReinferenceTimelineStep {
    pub step_number: usize,
    pub stage: String,
    pub status: String,
    pub description: String,
    pub timestamp_ms: u64,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReinferenceDataQualityWarning {
    pub severity: String,
    pub category: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReinferenceConfidenceContext {
    pub score: f64,
    pub threshold: f64,
    pub margin: f64,
    pub above_threshold: bool,
    pub risk_level: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReinferenceReproducibilityEnvelope {
    pub model_version_hash: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model_name: Option<String>,
    pub model_registered_at_ms: u64,
    pub runtime_target: String,
    pub execution_mode: String,
    pub adapter_hint: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub external_endpoint: Option<String>,
    pub timeout_ms: u64,
    pub max_retries: u8,
    pub numeric_precision_digits: u32,
    pub replay_policy: String,
    pub rollout_stage: String,
    pub canary_percentage: u8,
    pub decision_threshold: f64,
    pub platform_version: String,
    pub replay_performed_at_ms: u64,
    pub deterministic_guarantee: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReinferenceReplayResponse {
    pub tenant_id: String,
    pub decision_id: String,
    pub model_id: String,
    pub model_name: Option<String>,
    pub execution_mode: String,
    pub runtime_target: String,
    pub reinference_endpoint_called: String,
    pub reinference_http_status: u16,
    pub reinference_latency_ms: u64,
    pub model_hash_at_decision_time: String,
    pub model_hash: String,
    pub model_hash_match: bool,
    pub original_score: f64,
    pub reinference_score: f64,
    pub score_drift: f64,
    pub drift_status: String,
    pub outputs_match: bool,
    pub original_fingerprint: String,
    pub reinference_fingerprint: String,
    pub original_event_time_ms: u64,
    pub reinference_timestamp_ms: u64,
    pub original_input: Value,
    pub reinference_request_payload: Value,
    pub original_output: Value,
    pub reinference_output: Value,
    pub field_drifts: Vec<ReinferenceFieldDrift>,
    pub explanation: String,
    pub decision_timeline: Vec<ReinferenceTimelineStep>,
    pub data_quality_warnings: Vec<ReinferenceDataQualityWarning>,
    pub confidence_context: ReinferenceConfidenceContext,
    pub reproducibility_envelope: ReinferenceReproducibilityEnvelope,
    pub provenance: ProvenanceContext,
    pub clinical_context: ClinicalContext,
    pub compliance: ComplianceContext,
}

#[derive(Debug, Clone, Serialize)]
pub struct AuditResponse {
    pub tenant_id: String,
    pub decision_id: String,
    pub model_id: String,
    pub model_hash: String,
    pub trace_id: u64,
    pub timestamp_start: u64,
    pub timestamp_end: u64,
    pub event_time_ms: u64,
    pub arrival_time_ms: u64,
    pub event_timezone: String,
    pub event_timezone_offset_minutes: i16,
    pub event_latency_ms: u64,
    pub output_score: f64,
    pub output_fingerprint: String,
    pub decision_record_hash: String,
    pub temporal_event_hash: String,
    pub temporal_event_count: usize,
    pub triggered_by: String,
    pub compliance_status: String,
    pub consent_status: String,
    pub runtime_evidence: RuntimeEvidence,
    pub input_modality: ModalityEnvelope,
    pub output_modality: ModalityEnvelope,
    pub model_version_status: String,
    pub was_altered: bool,
    pub integrity: IntegrityCheck,
    pub projection: ProjectionMetadata,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectionMetadata {
    pub view_mode: ViewMode,
    pub projection_applied: bool,
    pub redacted_fields: Vec<String>,
}

impl Default for ProjectionMetadata {
    fn default() -> Self {
        Self {
            view_mode: ViewMode::Dev,
            projection_applied: false,
            redacted_fields: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct IntegrityCheck {
    pub expected_model_hash: String,
    pub snapshot_hash: String,
    pub snapshot_ok: bool,
    pub local_source_hash: Option<String>,
    pub local_source_ok: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ErrorResponse {
    pub error: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DashboardSummaryQuery {
    pub tenant_id: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct DashboardSummaryResponse {
    pub tenant_id: String,
    pub system_status: String,
    pub deterministic_guarantee: bool,
    pub kernel_execution_enabled: bool,
    pub view_mode: ViewMode,
    pub models_registered_total: usize,
    pub active_model_versions: usize,
    pub decisions_today: usize,
    pub decisions_30d: usize,
    pub replay_verification_success_rate_30d: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ViewModeConfigResponse {
    pub view_mode: ViewMode,
    pub updated_at_ms: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateViewModeRequest {
    pub view_mode: ViewMode,
    pub actor: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ViewModeChangeEvent {
    pub timestamp_ms: u64,
    pub previous_mode: ViewMode,
    pub new_mode: ViewMode,
    pub actor: String,
    pub reason: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ViewModeEventsQuery {
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ViewModeEventsResponse {
    pub view_mode: ViewMode,
    pub total: usize,
    pub items: Vec<ViewModeChangeEvent>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ListModelsQuery {
    pub tenant_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HiddenPanelRecord {
    pub panel_id: String,
    pub tenant_id: String,
    pub name: String,
    pub reason: String,
    pub model_ids: Vec<String>,
    pub created_at_ms: u64,
    pub updated_at_ms: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ListHiddenPanelsQuery {
    pub tenant_id: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ListHiddenPanelsResponse {
    pub tenant_id: String,
    pub total: usize,
    pub items: Vec<HiddenPanelRecord>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreateHiddenPanelRequest {
    pub tenant_id: String,
    pub name: String,
    pub reason: String,
    #[serde(default)]
    pub model_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CreateHiddenPanelResponse {
    pub panel: HiddenPanelRecord,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateHiddenPanelRequest {
    pub tenant_id: String,
    pub name: String,
    pub reason: String,
    #[serde(default)]
    pub model_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct UpdateHiddenPanelResponse {
    pub panel: HiddenPanelRecord,
}

#[derive(Debug, Clone, Serialize)]
pub struct DeleteHiddenPanelResponse {
    pub tenant_id: String,
    pub panel_id: String,
    pub deleted: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ModelListItem {
    pub model_id: String,
    pub model_name: Option<String>,
    pub model_hash: String,
    pub source: String,
    pub execution_mode: ExecutionMode,
    pub runtime_target: RuntimeTarget,
    pub replay_policy: ReplayPolicy,
    pub rollout_stage: RolloutStage,
    pub canary_percentage: u8,
    pub rollback_enabled: bool,
    pub adapter_hint: String,
    pub snapshot_path: String,
    pub registered_at_ms: u64,
    pub numeric_precision_digits: u32,
    pub status: String,
    pub execution_count: usize,
    pub last_used_at_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ListModelsResponse {
    pub tenant_id: String,
    pub total: usize,
    pub items: Vec<ModelListItem>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ModelVersionItem {
    pub model_id: String,
    pub model_hash: String,
    pub source: String,
    pub execution_mode: ExecutionMode,
    pub runtime_target: RuntimeTarget,
    pub replay_policy: ReplayPolicy,
    pub rollout_stage: RolloutStage,
    pub canary_percentage: u8,
    pub rollback_enabled: bool,
    pub adapter_hint: String,
    pub snapshot_path: String,
    pub registered_at_ms: u64,
    pub numeric_precision_digits: u32,
    pub status: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ModelVersionsResponse {
    pub tenant_id: String,
    pub model_id: String,
    pub model_name: Option<String>,
    pub versions: Vec<ModelVersionItem>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ListDecisionsQuery {
    pub tenant_id: String,
    pub model_id: Option<String>,
    #[serde(rename = "from")]
    pub from_ms: Option<u64>,
    #[serde(rename = "to")]
    pub to_ms: Option<u64>,
    pub cursor: Option<u64>,
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DecisionListItem {
    pub decision_id: String,
    pub model_id: String,
    pub timestamp_ms: u64,
    pub input_summary: String,
    pub output_score: f64,
    pub runtime_target: RuntimeTarget,
    pub execution_mode: ExecutionMode,
    pub runtime_status: String,
    pub runtime_latency_ms: u64,
    pub fallback_applied: bool,
    pub replay_policy: ReplayPolicy,
    pub triggered_by: String,
    pub compliance_status: String,
    pub alteration_status: String,
    pub replay_status: String,
    pub precision_level: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct ListDecisionsResponse {
    pub tenant_id: String,
    pub next_cursor: Option<u64>,
    pub items: Vec<DecisionListItem>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DecisionDetailSummary {
    pub tenant_id: String,
    pub decision_id: String,
    pub model_id: String,
    pub model_name: Option<String>,
    pub model_hash: String,
    pub timestamp_start: u64,
    pub timestamp_end: u64,
    pub triggered_by: String,
    pub actor_role: String,
    pub source_system: String,
    pub request_id: String,
    pub purpose_of_use: String,
    pub runtime_target: RuntimeTarget,
    pub execution_mode: ExecutionMode,
    pub model_version_status: String,
    pub compliance_status: String,
    pub consent_status: String,
    pub was_altered: bool,
    pub replay_status: String,
    pub precision_level: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct RenderedOutputMetrics {
    pub risk_score: f64,
    pub threshold: f64,
    pub classification: String,
    pub confidence_margin: f64,
    pub execution_time_ms: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct TechnicalMetadata {
    pub model_sha256_hash: String,
    pub output_fingerprint: String,
    pub trace_id: u64,
    pub event_time_ms: u64,
    pub arrival_time_ms: u64,
    pub event_timezone: String,
    pub event_timezone_offset_minutes: i16,
    pub event_latency_ms: u64,
    pub container_id: u16,
    pub op_code: u16,
    pub param: u8,
    pub state: u8,
    pub shift_k: u8,
    pub global_op: u8,
    pub global_param: u8,
    pub kernel_event_count: usize,
    pub decision_record_hash: String,
    pub temporal_event_hash: String,
    pub temporal_event_count: usize,
    pub snapshot_ok: bool,
    pub local_source_ok: Option<bool>,
    pub local_source_drift_detected: bool,
    pub policy_version: String,
    pub compliance_failed_rules: Vec<String>,
    pub reviewer_id: Option<String>,
    pub override_reason: Option<String>,
    pub patient_pseudonym: Option<String>,
    pub encounter_id: Option<String>,
    pub order_id: Option<String>,
    pub runtime_evidence: RuntimeEvidence,
}

#[derive(Debug, Clone, Serialize)]
pub struct RawJsonPayload {
    pub input_payload: Value,
    pub canonical_inputs: String,
    pub output_payload: Value,
    pub input_modality: ModalityEnvelope,
    pub output_modality: ModalityEnvelope,
    pub runtime_evidence: RuntimeEvidence,
    pub provenance: ProvenanceContext,
    #[serde(default)]
    pub synthesis_provenance: Option<SynthesisProvenance>,
    pub clinical_context: ClinicalContext,
    pub compliance: ComplianceContext,
    pub replay_payload: ReplayResponse,
    pub audit_payload: AuditResponse,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RunReasoningPipelineRequest {
    pub tenant_id: String,
    pub decision_id: String,
    pub prompt: String,
    #[serde(default)]
    pub spec_refs: Vec<String>,
    pub language: Option<String>,
    pub model_id: Option<String>,
    pub model_version: Option<String>,
    pub prompt_template: Option<String>,
    pub model_pick_audit_sequence: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReasoningPipelineRunResponse {
    pub tenant_id: String,
    pub decision_id: String,
    pub transition_count: usize,
    pub initial_state: u8,
    pub final_state: u8,
    pub has_synthesis_artifact: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct AlgebraicLawResponse {
    pub opcode: u16,
    pub closure: Option<bool>,
    pub commutative: Option<bool>,
    pub associative: Option<bool>,
    pub identity: Option<bool>,
    pub invertible: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DecisionDetailResponse {
    pub summary: DecisionDetailSummary,
    pub rendered_metrics: RenderedOutputMetrics,
    pub technical_metadata: TechnicalMetadata,
    pub raw_json: RawJsonPayload,
    pub projection: ProjectionMetadata,
}

fn default_event_timezone() -> String {
    "UTC".to_string()
}

fn default_decision_threshold() -> f64 {
    0.65
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutcomeRecord {
    pub tenant_id: String,
    pub decision_id: String,
    pub model_id: String,
    pub outcome_label: bool,
    pub outcome_time_ms: u64,
    pub outcome_type: Option<String>,
    #[serde(default)]
    pub follow_up_complete: bool,
    pub recorded_at_ms: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct OutcomeIngestRequest {
    pub tenant_id: String,
    pub decision_id: String,
    pub outcome_label: bool,
    pub outcome_time_ms: u64,
    pub outcome_type: Option<String>,
    pub follow_up_complete: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
pub struct OutcomeIngestResponse {
    pub tenant_id: String,
    pub decision_id: String,
    pub model_id: String,
    pub recorded_at_ms: u64,
    pub integrity_status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InterventionRecord {
    pub tenant_id: String,
    pub decision_id: String,
    pub model_id: String,
    pub intervention_time_ms: u64,
    pub intervention_type: String,
    pub actor_id: Option<String>,
    pub notes: Option<String>,
    pub recorded_at_ms: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct InterventionIngestRequest {
    pub tenant_id: String,
    pub decision_id: String,
    pub intervention_time_ms: u64,
    pub intervention_type: String,
    pub actor_id: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct InterventionIngestResponse {
    pub tenant_id: String,
    pub decision_id: String,
    pub model_id: String,
    pub recorded_at_ms: u64,
    pub integrity_status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetricSnapshotRecord {
    pub snapshot_id: String,
    pub tenant_id: String,
    pub model_id: Option<String>,
    pub window_start_ms: u64,
    pub window_end_ms: u64,
    pub min_follow_up_ms: u64,
    pub total_decisions: usize,
    pub mature_labeled_count: usize,
    pub positive_count: usize,
    pub intervention_count: usize,
    pub auc: Option<f64>,
    pub calibration_ece: Option<f64>,
    pub sensitivity: Option<f64>,
    pub specificity: Option<f64>,
    pub intervention_rate: Option<f64>,
    pub locked_threshold: f64,
    pub model_registered_at_ms: Option<u64>,
    pub computed_at_ms: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ComputeMetricSnapshotRequest {
    pub tenant_id: String,
    pub model_id: Option<String>,
    pub window_days: Option<u32>,
    pub min_follow_up_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ComputeMetricSnapshotResponse {
    pub snapshot: MetricSnapshotRecord,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MetricSnapshotsQuery {
    pub tenant_id: String,
    pub model_id: Option<String>,
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MetricSnapshotsResponse {
    pub tenant_id: String,
    pub total: usize,
    pub items: Vec<MetricSnapshotRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonthlyPerformancePoint {
    pub month_start_ms: u64,
    pub total_decisions: usize,
    pub mature_labeled_count: usize,
    pub auc: Option<f64>,
    pub calibration_ece: Option<f64>,
    pub sensitivity: Option<f64>,
    pub specificity: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubgroupFairnessPoint {
    pub month_start_ms: u64,
    pub subgroup: String,
    pub mature_labeled_count: usize,
    pub auc: Option<f64>,
    pub sensitivity: Option<f64>,
    pub specificity: Option<f64>,
    pub auc_gap_vs_global: Option<f64>,
    pub sensitivity_gap_vs_global: Option<f64>,
    pub specificity_gap_vs_global: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DriftSignals {
    pub data_drift_score: Option<f64>,
    pub concept_drift_score: Option<f64>,
    pub policy_drift_score: Option<f64>,
    pub data_drift_flag: bool,
    pub concept_drift_flag: bool,
    pub policy_drift_flag: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Phase3AnalyticsSnapshotRecord {
    pub snapshot_id: String,
    pub tenant_id: String,
    pub model_id: Option<String>,
    pub baseline_window_days: u32,
    pub analysis_window_days: u32,
    pub months_covered: usize,
    pub monthly_performance: Vec<MonthlyPerformancePoint>,
    pub subgroup_fairness: Vec<SubgroupFairnessPoint>,
    pub drift_signals: DriftSignals,
    pub computed_at_ms: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ComputePhase3AnalyticsRequest {
    pub tenant_id: String,
    pub model_id: Option<String>,
    pub analysis_window_days: Option<u32>,
    pub baseline_window_days: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ComputePhase3AnalyticsResponse {
    pub snapshot: Phase3AnalyticsSnapshotRecord,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Phase3AnalyticsQuery {
    pub tenant_id: String,
    pub model_id: Option<String>,
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Phase3AnalyticsResponse {
    pub tenant_id: String,
    pub total: usize,
    pub items: Vec<Phase3AnalyticsSnapshotRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Phase4OperationalSnapshotRecord {
    pub snapshot_id: String,
    pub tenant_id: String,
    pub model_id: Option<String>,
    pub window_start_ms: u64,
    pub window_end_ms: u64,
    pub horizon_ms: u64,
    pub total_decisions: usize,
    pub alert_count: usize,
    pub override_count: usize,
    pub median_response_latency_ms: Option<u64>,
    pub treated_count: usize,
    pub untreated_count: usize,
    pub treated_positive_outcome_rate: Option<f64>,
    pub untreated_positive_outcome_rate: Option<f64>,
    pub treated_false_positive_rate: Option<f64>,
    pub untreated_false_positive_rate: Option<f64>,
    pub counterfactual_fp_reduction_estimate: Option<f64>,
    pub treated_event_within_horizon_rate: Option<f64>,
    pub untreated_event_within_horizon_rate: Option<f64>,
    pub computed_at_ms: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ComputePhase4OperationalRequest {
    pub tenant_id: String,
    pub model_id: Option<String>,
    pub window_days: Option<u32>,
    pub horizon_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ComputePhase4OperationalResponse {
    pub snapshot: Phase4OperationalSnapshotRecord,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Phase4OperationalQuery {
    pub tenant_id: String,
    pub model_id: Option<String>,
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Phase4OperationalResponse {
    pub tenant_id: String,
    pub total: usize,
    pub items: Vec<Phase4OperationalSnapshotRecord>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AccessPolicyEvaluateRequest {
    pub tenant_id: String,
    pub actor_role: String,
    pub endpoint: String,
    pub includes_artifact_binary: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AccessPolicyEvaluateResponse {
    pub tenant_id: String,
    pub actor_role: String,
    pub endpoint: String,
    pub allowed: bool,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GovernanceRetentionSnapshotRecord {
    pub snapshot_id: String,
    pub tenant_id: String,
    pub retention_days: u32,
    pub decisions_total: usize,
    pub decisions_expired: usize,
    pub outcomes_total: usize,
    pub outcomes_expired: usize,
    pub interventions_total: usize,
    pub interventions_expired: usize,
    pub artifacts_total: usize,
    pub artifacts_expired: usize,
    pub computed_at_ms: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ComputeGovernanceRetentionRequest {
    pub tenant_id: String,
    pub retention_days: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ComputeGovernanceRetentionResponse {
    pub snapshot: GovernanceRetentionSnapshotRecord,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GovernanceRetentionQuery {
    pub tenant_id: String,
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, Serialize)]
pub struct GovernanceRetentionResponse {
    pub tenant_id: String,
    pub total: usize,
    pub items: Vec<GovernanceRetentionSnapshotRecord>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReproducibilityManifest {
    pub tenant_id: String,
    pub model_id: String,
    pub model_hash: String,
    pub snapshot_path: String,
    pub runtime_target: RuntimeTarget,
    pub execution_mode: ExecutionMode,
    pub adapter_hint: String,
    pub replay_policy: ReplayPolicy,
    pub external_endpoint: Option<String>,
    pub latest_runtime_version: Option<String>,
    pub latest_runtime_image_digest: Option<String>,
    pub scored_decisions: usize,
    pub generated_at_ms: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ReproducibilityQuery {
    pub tenant_id: String,
    pub model_id: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReproducibilityResponse {
    pub manifest: ReproducibilityManifest,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Phase6StressSnapshotRecord {
    pub snapshot_id: String,
    pub tenant_id: String,
    pub model_id: Option<String>,
    pub window_start_ms: u64,
    pub window_end_ms: u64,
    pub baseline_auc: Option<f64>,
    pub baseline_net_benefit: Option<f64>,
    pub baseline_nnt: Option<f64>,
    pub missing_burst_auc: Option<f64>,
    pub outlier_auc: Option<f64>,
    pub policy_shift_net_benefit: Option<f64>,
    pub policy_shift_nnt: Option<f64>,
    pub time_to_event_utility_gain_hours: Option<f64>,
    pub robustness_score: Option<f64>,
    pub release_gate_pass: bool,
    pub computed_at_ms: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ComputePhase6StressRequest {
    pub tenant_id: String,
    pub model_id: Option<String>,
    pub window_days: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ComputePhase6StressResponse {
    pub snapshot: Phase6StressSnapshotRecord,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Phase6StressQuery {
    pub tenant_id: String,
    pub model_id: Option<String>,
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Phase6StressResponse {
    pub tenant_id: String,
    pub total: usize,
    pub items: Vec<Phase6StressSnapshotRecord>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AuditChainQuery {
    pub tenant_id: String,
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AuditChainEventView {
    pub sequence: u64,
    pub timestamp_ms: u64,
    pub tenant_id: String,
    pub event_type: String,
    pub decision_id: Option<String>,
    pub payload_hash: String,
    pub prev_hash: String,
    pub event_hash: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct AuditChainResponse {
    pub tenant_id: String,
    pub total: usize,
    pub items: Vec<AuditChainEventView>,
}
