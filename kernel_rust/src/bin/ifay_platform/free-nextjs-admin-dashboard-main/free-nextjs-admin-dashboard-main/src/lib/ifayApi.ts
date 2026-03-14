export type DashboardSummaryResponse = {
  tenant_id: string;
  system_status: string;
  deterministic_guarantee: boolean;
  kernel_execution_enabled: boolean;
  view_mode: ViewMode;
  models_registered_total: number;
  active_model_versions: number;
  decisions_today: number;
  decisions_30d: number;
  replay_verification_success_rate_30d: number;
};

export type ViewMode = "dev" | "safe";
export type ModalityKind = "image" | "table" | "text" | "structured" | "unknown";
export type ExecutionMode = "internal" | "external";
export type RuntimeTarget =
  | "internal_ifay"
  | "torch_xray_vision"
  | "torch_serve"
  | "fastapi_transformers"
  | "onnx_runtime_server"
  | "embedded_onnx_runtime"
  | "triton_tensor_rt"
  | "vllm"
  | "tgi"
  | "ollama"
  | "managed_llm"
  | "mini_max"
  | "onnx_runtime_cpu"
  | "local_microservice"
  | "classical_ml_service";
export type ReplayPolicy = "replayable" | "attested_only";
export type RolloutStage = "shadow" | "canary" | "full_cutover";

export type ModelListItem = {
  model_id: string;
  model_name: string | null;
  model_hash: string;
  source: string;
  snapshot_path: string;
  registered_at_ms: number;
  numeric_precision_digits: number;
  status: string;
  execution_count: number;
  last_used_at_ms: number | null;
  execution_mode: ExecutionMode;
  runtime_target: RuntimeTarget;
  replay_policy: ReplayPolicy;
  rollout_stage: RolloutStage;
  canary_percentage: number;
  rollback_enabled: boolean;
  connector_template_id?: string;
};

export type MappingTransform =
  | "none"
  | "to_string"
  | "to_number"
  | "to_integer"
  | "to_boolean"
  | "base64_encode";

export type MappingRule = {
  source_path: string;
  target_path: string;
  required: boolean;
  transform: MappingTransform;
  default_value?: unknown;
};

export type MappingProfile = {
  strict_mode: boolean;
  passthrough_unmapped: boolean;
  rules: MappingRule[];
};

export type ConnectorTemplate = {
  template_id: string;
  display_name: string;
  runtime_target: RuntimeTarget;
  execution_mode: ExecutionMode;
  required_config_fields: string[];
  supports_health_check: boolean;
  supports_infer_test: boolean;
};

export type ConnectorTemplatesResponse = {
  total: number;
  items: ConnectorTemplate[];
};

export type ValidateConnectorRequest = {
  tenant_id: string;
  connector_template_id: string;
  runtime_target: RuntimeTarget;
  execution_mode: ExecutionMode;
  external_endpoint?: string;
  connector_config?: unknown;
  mapping_profile?: MappingProfile;
  sample_input?: unknown;
};

export type ValidateConnectorResponse = {
  valid: boolean;
  errors: string[];
  warnings: string[];
  connector_config_redacted: unknown;
  mapping_rules_count: number;
  contract_required_paths: string[];
  contract_optional_paths: string[];
  detected_input_paths: string[];
  suggested_mapping_profile?: MappingProfile;
};

export type TestConnectorResponse = {
  valid: boolean;
  health_check_ok: boolean;
  infer_test_ok: boolean;
  health_check_status_code?: number;
  infer_status_code?: number;
  diagnostics: string[];
};

export type ConnectorProfileRecord = {
  profile_id: string;
  tenant_id: string;
  model_id: string;
  connector_template_id: string;
  runtime_target: RuntimeTarget;
  execution_mode: ExecutionMode;
  external_endpoint?: string;
  connector_config_redacted: unknown;
  mapping_profile: MappingProfile;
  created_at_ms: number;
};

export type ConnectorProfilesResponse = {
  tenant_id: string;
  total: number;
  items: ConnectorProfileRecord[];
};

export type RegisterModelRequest = {
  tenant_id: string;
  model_name?: string;
  numeric_precision_digits?: number;
  execution_mode?: ExecutionMode;
  runtime_target?: RuntimeTarget;
  external_endpoint?: string;
  replay_policy?: ReplayPolicy;
  rollout_stage?: RolloutStage;
  canary_percentage?: number;
  rollback_enabled?: boolean;
  timeout_ms?: number;
  max_retries?: number;
  circuit_breaker_fail_threshold?: number;
  circuit_breaker_cooldown_ms?: number;
  local_path?: string;
  model_bytes_base64?: string;
  connector_template_id?: string;
  connector_config?: unknown;
  mapping_profile?: MappingProfile;
};

export type RegisterModelResponse = {
  tenant_id: string;
  model_id: string;
  model_hash: string;
  source: string;
  execution_mode: ExecutionMode;
  runtime_target: RuntimeTarget;
  replay_policy: ReplayPolicy;
  rollout_stage: RolloutStage;
  canary_percentage: number;
  rollback_enabled: boolean;
  adapter_hint: string;
  external_endpoint?: string;
  snapshot_path: string;
  numeric_precision_digits: number;
  integrity_status: string;
  connector_template_id?: string;
  mapping_rules_count: number;
  connector_config_redacted: unknown;
};

export type ListModelsResponse = {
  tenant_id: string;
  total: number;
  items: ModelListItem[];
};

export type HiddenPanelRecord = {
  panel_id: string;
  tenant_id: string;
  name: string;
  reason: string;
  model_ids: string[];
  created_at_ms: number;
  updated_at_ms: number;
};

export type ListHiddenPanelsResponse = {
  tenant_id: string;
  total: number;
  items: HiddenPanelRecord[];
};

export type CreateHiddenPanelRequest = {
  tenant_id: string;
  name: string;
  reason: string;
  model_ids: string[];
};

export type CreateHiddenPanelResponse = {
  panel: HiddenPanelRecord;
};

export type UpdateHiddenPanelRequest = {
  tenant_id: string;
  name: string;
  reason: string;
  model_ids: string[];
};

export type UpdateHiddenPanelResponse = {
  panel: HiddenPanelRecord;
};

export type DeleteHiddenPanelResponse = {
  tenant_id: string;
  panel_id: string;
  deleted: boolean;
};

export type ModelVersionItem = {
  model_id: string;
  model_hash: string;
  source: string;
  snapshot_path: string;
  registered_at_ms: number;
  numeric_precision_digits: number;
  status: string;
  execution_mode: ExecutionMode;
  runtime_target: RuntimeTarget;
  replay_policy: ReplayPolicy;
  rollout_stage: RolloutStage;
  canary_percentage: number;
  rollback_enabled: boolean;
};

export type ModelVersionsResponse = {
  tenant_id: string;
  model_id: string;
  model_name: string | null;
  versions: ModelVersionItem[];
};

export type DecisionListItem = {
  decision_id: string;
  model_id: string;
  timestamp_ms: number;
  input_summary: string;
  output_score: number;
  runtime_target: RuntimeTarget;
  execution_mode: ExecutionMode;
  runtime_status: string;
  runtime_latency_ms: number;
  fallback_applied: boolean;
  replay_policy: ReplayPolicy;
  triggered_by: string;
  compliance_status: string;
  alteration_status: string;
  replay_status: string;
  precision_level: number;
};

export type ListDecisionsResponse = {
  tenant_id: string;
  next_cursor: number | null;
  items: DecisionListItem[];
};

export type ReplayResponse = {
  tenant_id: string;
  decision_id: string;
  replay_strategy: string;
  replay_status: string;
  alteration_status: string;
  original_score: number;
  replay_score: number;
  deterministic_match: boolean;
  original_fingerprint: string;
  replay_fingerprint: string;
  replay_trace_id: number;
  replay_timestamp_start: number;
  replay_timestamp_end: number;
  replay_kernel_event_count: number;
  projection: ProjectionMetadata;
  integrity: {
    expected_model_hash: string;
    snapshot_hash: string;
    snapshot_ok: boolean;
    local_source_hash?: string;
    local_source_ok?: boolean;
  };
};

export type AuditResponse = {
  tenant_id: string;
  decision_id: string;
  model_id: string;
  model_hash: string;
  trace_id: number;
  timestamp_start: number;
  timestamp_end: number;
  output_score: number;
  output_fingerprint: string;
  decision_record_hash: string;
  temporal_event_hash: string;
  temporal_event_count: number;
  triggered_by: string;
  compliance_status: string;
  consent_status: string;
  runtime_evidence: RuntimeEvidence;
  input_modality: ModalityEnvelope;
  output_modality: ModalityEnvelope;
  model_version_status: string;
  was_altered: boolean;
  projection: ProjectionMetadata;
  integrity: {
    expected_model_hash: string;
    snapshot_hash: string;
    snapshot_ok: boolean;
    local_source_hash?: string;
    local_source_ok?: boolean;
  };
};

export type ProjectionMetadata = {
  view_mode: ViewMode;
  projection_applied: boolean;
  redacted_fields: string[];
};

export type RuntimeEvidence = {
  adapter_name: string;
  execution_mode: ExecutionMode;
  runtime_target: RuntimeTarget;
  request_hash: string;
  attempts: number;
  latency_ms: number;
  fallback_applied: boolean;
  circuit_state: string;
  status: string;
  replay_policy: ReplayPolicy;
  external_endpoint?: string;
  runtime_version?: string;
  runtime_image_digest?: string;
  shadow_score?: number;
  shadow_output_fingerprint?: string;
  shadow_match?: boolean;
  upstream_model_id?: string;
  upstream_status_code?: number;
};

export type ArtifactReference = {
  artifact_id: string;
  side: string;
  field_path: string;
  sha256: string;
  mime_type?: string;
  size_bytes: number;
  relative_path: string;
};

export type ModalityEnvelope = {
  modality: ModalityKind;
  payload_sha256: string;
  mime_type?: string;
  rows?: number;
  cols?: number;
  shape?: number[];
  artifact_refs: ArtifactReference[];
  preview: unknown;
};

export type DecisionDetailResponse = {
  summary: {
    tenant_id: string;
    decision_id: string;
    model_id: string;
    model_name: string | null;
    model_hash: string;
    timestamp_start: number;
    timestamp_end: number;
    triggered_by: string;
    actor_role: string;
    source_system: string;
    request_id: string;
    purpose_of_use: string;
    model_version_status: string;
    compliance_status: string;
    consent_status: string;
    was_altered: boolean;
    replay_status: string;
    precision_level: number;
  };
  rendered_metrics: {
    risk_score: number;
    threshold: number;
    classification: string;
    confidence_margin: number;
    execution_time_ms: number;
  };
  technical_metadata: {
    model_sha256_hash: string;
    output_fingerprint: string;
    trace_id: number;
    container_id: number;
    op_code: number;
    param: number;
    state: number;
    shift_k: number;
    global_op: number;
    global_param: number;
    kernel_event_count: number;
    decision_record_hash: string;
    temporal_event_hash: string;
    temporal_event_count: number;
    snapshot_ok: boolean;
    local_source_ok?: boolean;
    local_source_drift_detected: boolean;
    policy_version: string;
    compliance_failed_rules: string[];
    reviewer_id?: string;
    override_reason?: string;
    patient_pseudonym?: string;
    encounter_id?: string;
    order_id?: string;
    runtime_evidence: RuntimeEvidence;
  };
  raw_json: {
    input_payload: unknown;
    canonical_inputs: string;
    output_payload: unknown;
    input_modality: ModalityEnvelope;
    output_modality: ModalityEnvelope;
    runtime_evidence: RuntimeEvidence;
    provenance: {
      actor_id: string;
      actor_role: string;
      source_system: string;
      request_id: string;
      purpose_of_use: string;
      triggered_at_ms: number;
    };
    clinical_context: {
      patient_pseudonym?: string;
      encounter_id?: string;
      order_id?: string;
    };
    compliance: {
      policy_version: string;
      consent_status: string;
      compliant: boolean;
      failed_rules: string[];
      reviewer_id?: string;
      override_reason?: string;
      evaluated_at_ms: number;
    };
    replay_payload: ReplayResponse;
    audit_payload: AuditResponse;
  };
  projection: ProjectionMetadata;
};

export type UpdateRolloutRequest = {
  tenant_id: string;
  rollout_stage: RolloutStage;
  canary_percentage?: number;
  rollback_enabled?: boolean;
};

export type UpdateRolloutResponse = {
  tenant_id: string;
  model_id: string;
  rollout_stage: RolloutStage;
  canary_percentage: number;
  rollback_enabled: boolean;
  execution_mode: ExecutionMode;
  runtime_target: RuntimeTarget;
};

export type ViewModeConfigResponse = {
  view_mode: ViewMode;
  updated_at_ms: number;
};

export type UpdateViewModeRequest = {
  view_mode: ViewMode;
  actor: string;
  reason: string;
};

export type ViewModeChangeEvent = {
  timestamp_ms: number;
  previous_mode: ViewMode;
  new_mode: ViewMode;
  actor: string;
  reason: string;
};

export type ViewModeEventsResponse = {
  view_mode: ViewMode;
  total: number;
  items: ViewModeChangeEvent[];
};

export type DecisionArtifactsResponse = {
  tenant_id: string;
  decision_id: string;
  total: number;
  items: ArtifactReference[];
};

export type MonthlyPerformancePoint = {
  month_start_ms: number;
  total_decisions: number;
  mature_labeled_count: number;
  auc: number | null;
  calibration_ece: number | null;
  sensitivity: number | null;
  specificity: number | null;
};

export type SubgroupFairnessPoint = {
  month_start_ms: number;
  subgroup: string;
  mature_labeled_count: number;
  auc: number | null;
  sensitivity: number | null;
  specificity: number | null;
  auc_gap_vs_global: number | null;
  sensitivity_gap_vs_global: number | null;
  specificity_gap_vs_global: number | null;
};

export type DriftSignals = {
  data_drift_score: number | null;
  concept_drift_score: number | null;
  policy_drift_score: number | null;
  data_drift_flag: boolean;
  concept_drift_flag: boolean;
  policy_drift_flag: boolean;
};

export type Phase3AnalyticsSnapshotRecord = {
  snapshot_id: string;
  tenant_id: string;
  model_id: string | null;
  baseline_window_days: number;
  analysis_window_days: number;
  months_covered: number;
  monthly_performance: MonthlyPerformancePoint[];
  subgroup_fairness: SubgroupFairnessPoint[];
  drift_signals: DriftSignals;
  computed_at_ms: number;
};

export type Phase3AnalyticsResponse = {
  tenant_id: string;
  total: number;
  items: Phase3AnalyticsSnapshotRecord[];
};

export type Phase4OperationalSnapshotRecord = {
  snapshot_id: string;
  tenant_id: string;
  model_id: string | null;
  window_start_ms: number;
  window_end_ms: number;
  horizon_ms: number;
  total_decisions: number;
  alert_count: number;
  override_count: number;
  median_response_latency_ms: number | null;
  treated_count: number;
  untreated_count: number;
  treated_positive_outcome_rate: number | null;
  untreated_positive_outcome_rate: number | null;
  treated_false_positive_rate: number | null;
  untreated_false_positive_rate: number | null;
  counterfactual_fp_reduction_estimate: number | null;
  treated_event_within_horizon_rate: number | null;
  untreated_event_within_horizon_rate: number | null;
  computed_at_ms: number;
};

export type Phase4OperationalResponse = {
  tenant_id: string;
  total: number;
  items: Phase4OperationalSnapshotRecord[];
};

export type GovernanceRetentionSnapshotRecord = {
  snapshot_id: string;
  tenant_id: string;
  retention_days: number;
  decisions_total: number;
  decisions_expired: number;
  outcomes_total: number;
  outcomes_expired: number;
  interventions_total: number;
  interventions_expired: number;
  artifacts_total: number;
  artifacts_expired: number;
  computed_at_ms: number;
};

export type GovernanceRetentionResponse = {
  tenant_id: string;
  total: number;
  items: GovernanceRetentionSnapshotRecord[];
};

export type ReproducibilityManifest = {
  tenant_id: string;
  model_id: string;
  model_hash: string;
  snapshot_path: string;
  runtime_target: RuntimeTarget;
  execution_mode: ExecutionMode;
  adapter_hint: string;
  replay_policy: ReplayPolicy;
  external_endpoint?: string;
  latest_runtime_version?: string;
  latest_runtime_image_digest?: string;
  scored_decisions: number;
  generated_at_ms: number;
};

export type ReproducibilityResponse = {
  manifest: ReproducibilityManifest;
};

export type Phase6StressSnapshotRecord = {
  snapshot_id: string;
  tenant_id: string;
  model_id: string | null;
  window_start_ms: number;
  window_end_ms: number;
  baseline_auc: number | null;
  baseline_net_benefit: number | null;
  baseline_nnt: number | null;
  missing_burst_auc: number | null;
  outlier_auc: number | null;
  policy_shift_net_benefit: number | null;
  policy_shift_nnt: number | null;
  time_to_event_utility_gain_hours: number | null;
  robustness_score: number | null;
  release_gate_pass: boolean;
  computed_at_ms: number;
};

export type Phase6StressResponse = {
  tenant_id: string;
  total: number;
  items: Phase6StressSnapshotRecord[];
};

const apiBase =
  process.env.IFAY_API_BASE_URL ||
  process.env.NEXT_PUBLIC_IFAY_API_BASE_URL ||
  "http://127.0.0.1:8090";

export const defaultTenantId =
  process.env.IFAY_DEFAULT_TENANT_ID ||
  process.env.NEXT_PUBLIC_IFAY_DEFAULT_TENANT_ID ||
  "clinic_ai";

async function request<T>(path: string, init?: RequestInit): Promise<T> {
  const response = await fetch(`${apiBase}${path}`, {
    cache: "no-store",
    ...init,
    headers: {
      "Content-Type": "application/json",
      ...(init?.headers || {}),
    },
  });

  const data = await response.json().catch(() => null);
  if (!response.ok) {
    const message =
      typeof data === "object" && data && "error" in data
        ? String((data as { error: string }).error)
        : `Request failed: ${response.status}`;
    throw new Error(message);
  }

  return data as T;
}

export function getDashboardSummary(tenantId: string) {
  return request<DashboardSummaryResponse>(
    `/dashboard/summary?tenant_id=${encodeURIComponent(tenantId)}`,
  );
}

export function getModels(tenantId: string) {
  return request<ListModelsResponse>(
    `/models?tenant_id=${encodeURIComponent(tenantId)}`,
  );
}

export function getModelVersions(tenantId: string, modelId: string) {
  return request<ModelVersionsResponse>(
    `/models/${encodeURIComponent(modelId)}/versions?tenant_id=${encodeURIComponent(tenantId)}`,
  );
}

export function registerModel(payload: RegisterModelRequest) {
  return request<RegisterModelResponse>("/models/register", {
    method: "POST",
    body: JSON.stringify(payload),
  });
}

export function getConnectorTemplates(params?: {
  runtimeTarget?: RuntimeTarget;
  executionMode?: ExecutionMode;
}) {
  const query = new URLSearchParams();
  if (params?.runtimeTarget) query.set("runtime_target", params.runtimeTarget);
  if (params?.executionMode) query.set("execution_mode", params.executionMode);
  const suffix = query.toString();
  return request<ConnectorTemplatesResponse>(`/connectors/templates${suffix ? `?${suffix}` : ""}`);
}

export function validateConnector(payload: ValidateConnectorRequest) {
  return request<ValidateConnectorResponse>("/connectors/validate", {
    method: "POST",
    body: JSON.stringify(payload),
  });
}

export function testConnector(payload: ValidateConnectorRequest) {
  return request<TestConnectorResponse>("/connectors/test", {
    method: "POST",
    body: JSON.stringify(payload),
  });
}

export function getConnectorProfiles(tenantId: string, modelId?: string, limit = 20) {
  const query = new URLSearchParams({ tenant_id: tenantId, limit: String(limit) });
  if (modelId) query.set("model_id", modelId);
  return request<ConnectorProfilesResponse>(`/connectors/profiles?${query.toString()}`);
}

export function updateModelRollout(
  modelId: string,
  payload: UpdateRolloutRequest,
) {
  return request<UpdateRolloutResponse>(
    `/models/${encodeURIComponent(modelId)}/rollout`,
    {
      method: "PATCH",
      body: JSON.stringify(payload),
    },
  );
}

export function getHiddenPanels(tenantId: string) {
  return request<ListHiddenPanelsResponse>(
    `/hidden-panels?tenant_id=${encodeURIComponent(tenantId)}`,
  );
}

export function createHiddenPanel(payload: CreateHiddenPanelRequest) {
  return request<CreateHiddenPanelResponse>("/hidden-panels", {
    method: "POST",
    body: JSON.stringify(payload),
  });
}

export function updateHiddenPanel(panelId: string, payload: UpdateHiddenPanelRequest) {
  return request<UpdateHiddenPanelResponse>(`/hidden-panels/${encodeURIComponent(panelId)}`, {
    method: "PATCH",
    body: JSON.stringify(payload),
  });
}

export function deleteHiddenPanel(panelId: string, tenantId: string) {
  return request<DeleteHiddenPanelResponse>(
    `/hidden-panels/${encodeURIComponent(panelId)}?tenant_id=${encodeURIComponent(tenantId)}`,
    {
      method: "DELETE",
    },
  );
}

export function getViewModeConfig() {
  return request<ViewModeConfigResponse>("/config/view-mode");
}

export function updateViewMode(payload: UpdateViewModeRequest) {
  return request<ViewModeConfigResponse>("/config/view-mode", {
    method: "PATCH",
    body: JSON.stringify(payload),
  });
}

export function getViewModeEvents(limit = 20) {
  return request<ViewModeEventsResponse>(
    `/config/view-mode/events?limit=${encodeURIComponent(String(limit))}`,
  );
}

export function getDecisions(
  tenantId: string,
  params?: {
    modelId?: string;
    from?: number;
    to?: number;
    cursor?: number;
    limit?: number;
  },
) {
  const query = new URLSearchParams({ tenant_id: tenantId });
  if (params?.modelId) query.set("model_id", params.modelId);
  if (params?.from) query.set("from", String(params.from));
  if (params?.to) query.set("to", String(params.to));
  if (params?.cursor) query.set("cursor", String(params.cursor));
  if (params?.limit) query.set("limit", String(params.limit));
  return request<ListDecisionsResponse>(`/decisions?${query.toString()}`);
}

export function getDecisionDetail(tenantId: string, decisionId: string) {
  return request<DecisionDetailResponse>(
    `/decisions/${encodeURIComponent(decisionId)}?tenant_id=${encodeURIComponent(tenantId)}`,
  );
}

export function getDecisionArtifacts(tenantId: string, decisionId: string) {
  return request<DecisionArtifactsResponse>(
    `/decisions/${encodeURIComponent(decisionId)}/artifacts?tenant_id=${encodeURIComponent(tenantId)}`,
  );
}

export function getDecisionArtifactUrl(
  tenantId: string,
  decisionId: string,
  artifactId: string,
  actor = "ui_operator",
  reason = "modality_render",
) {
  const query = new URLSearchParams({
    tenant_id: tenantId,
    actor,
    reason,
  });
  return `${apiBase}/decisions/${encodeURIComponent(decisionId)}/artifacts/${encodeURIComponent(artifactId)}?${query.toString()}`;
}

export function getReplay(tenantId: string, decisionId: string) {
  return request<ReplayResponse>(
    `/replay/${encodeURIComponent(decisionId)}?tenant_id=${encodeURIComponent(tenantId)}`,
  );
}

export function getAudit(tenantId: string, decisionId: string) {
  return request<AuditResponse>(
    `/audit/${encodeURIComponent(decisionId)}?tenant_id=${encodeURIComponent(tenantId)}`,
  );
}

export function getPhase3Analytics(tenantId: string, modelId?: string, limit = 12) {
  const query = new URLSearchParams({
    tenant_id: tenantId,
    limit: String(limit),
  });
  if (modelId) query.set("model_id", modelId);
  return request<Phase3AnalyticsResponse>(`/analytics/phase3?${query.toString()}`);
}

export function getPhase4Operational(tenantId: string, modelId?: string, limit = 12) {
  const query = new URLSearchParams({
    tenant_id: tenantId,
    limit: String(limit),
  });
  if (modelId) query.set("model_id", modelId);
  return request<Phase4OperationalResponse>(`/analytics/phase4?${query.toString()}`);
}

export function getGovernanceRetention(tenantId: string, limit = 12) {
  return request<GovernanceRetentionResponse>(
    `/governance/retention?tenant_id=${encodeURIComponent(tenantId)}&limit=${encodeURIComponent(String(limit))}`,
  );
}

export function getReproducibilityManifest(tenantId: string, modelId: string) {
  return request<ReproducibilityResponse>(
    `/governance/reproducibility?tenant_id=${encodeURIComponent(tenantId)}&model_id=${encodeURIComponent(modelId)}`,
  );
}

export function getPhase6Stress(tenantId: string, modelId?: string, limit = 12) {
  const query = new URLSearchParams({
    tenant_id: tenantId,
    limit: String(limit),
  });
  if (modelId) query.set("model_id", modelId);
  return request<Phase6StressResponse>(`/analytics/phase6/stress?${query.toString()}`);
}

export function toJsonDownload(name: string, payload: unknown): string {
  const dataUri = `data:application/json;charset=utf-8,${encodeURIComponent(
    JSON.stringify(payload, null, 2),
  )}`;
  return `${dataUri}#${encodeURIComponent(name)}`;
}

export type DataQualityWarning = {
  severity: string;
  category: string;
  message: string;
  field?: string;
};

export type ConfidenceContext = {
  score: number;
  threshold: number;
  margin: number;
  above_threshold: boolean;
  risk_level: string;
};

export type DecisionTimelineStep = {
  step_number: number;
  stage: string;
  status: string;
  description: string;
  timestamp_ms: number;
  duration_ms: number;
};

export type ReproducibilityEnvelope = {
  model_version_hash: string;
  model_name: string | null;
  model_registered_at_ms: number;
  runtime_target: string;
  execution_mode: string;
  adapter_hint: string;
  external_endpoint?: string;
  timeout_ms: number;
  max_retries: number;
  numeric_precision_digits: number;
  replay_policy: string;
  rollout_stage: string;
  canary_percentage: number;
  decision_threshold: number;
  platform_version: string;
  replay_performed_at_ms: number;
  deterministic_guarantee: boolean;
};

export type ReinferenceReplayResponse = {
  tenant_id: string;
  decision_id: string;
  model_id: string;
  model_name: string | null;
  execution_mode: ExecutionMode;
  runtime_target: RuntimeTarget;
  reinference_endpoint_called: string;
  reinference_http_status: number;
  reinference_latency_ms: number;
  model_hash_at_decision_time: string;
  model_hash: string;
  model_hash_match: boolean;
  original_score: number;
  reinference_score: number;
  score_drift: number;
  drift_status: string;
  outputs_match: boolean;
  original_fingerprint: string;
  reinference_fingerprint: string;
  original_event_time_ms: number;
  reinference_timestamp_ms: number;
  original_input: unknown;
  reinference_request_payload: unknown;
  original_output: unknown;
  reinference_output: unknown;
  field_drifts: Array<{
    field_name: string;
    original_value: unknown;
    reinference_value: unknown;
    drift_amount?: number;
    drift_direction: string;
  }>;
  explanation: string;
  decision_timeline: DecisionTimelineStep[];
  data_quality_warnings: DataQualityWarning[];
  confidence_context: ConfidenceContext;
  reproducibility_envelope: ReproducibilityEnvelope;
  provenance: {
    actor_id: string;
    actor_role: string;
    source_system: string;
    request_id: string;
    purpose_of_use: string;
    triggered_at_ms: number;
  };
  clinical_context: {
    patient_pseudonym?: string;
    encounter_id?: string;
    order_id?: string;
  };
  compliance: {
    policy_version: string;
    consent_status: string;
    compliant: boolean;
    failed_rules: string[];
    reviewer_id?: string;
    override_reason?: string;
    evaluated_at_ms: number;
  };
};

export type AuditExportReport = {
  tenant_id: string;
  decision_id: string;
  model_id: string;
  audit: AuditResponse;
  reinference?: ReinferenceReplayResponse;
  exported_at_ms: number;
};

export function formatDateTime(ms: number | null | undefined): string {
  if (!ms) return "—";
  return new Date(ms).toLocaleString();
}

export function shortHash(value: string, size = 10): string {
  if (value.length <= size * 2) return value;
  return `${value.slice(0, size)}...${value.slice(-size)}`;
}
