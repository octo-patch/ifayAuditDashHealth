# IFAY Developer Platform (on top of Kernel Runtime)

> **Audience:** backend developers who need to understand platform internals — how scoring, audit, and replay work under the hood, and how data flows from API request to tenant-scoped storage.

This platform is a synchronous scoring service built directly on top of `ifay_kernel`.

It provides:
- dual model registration modes:
  - local file path registration with source-integrity verification
  - raw-bytes upload registration with immutable snapshot storage
- deterministic scoring and decision IDs
- replay verification for any decision
- audit export with record and event hashes
- no API keys (auth mode is disabled)
- runtime contract + routing (`execution_mode=internal|external`)
- runtime adapter interface with normalized evidence envelope
- production external HTTP adapter with timeout/retry/circuit-breaker + internal fallback
- dual visibility modes for API/UI payloads:
  - `dev` mode: full forensic payload visibility
  - `safe` mode: server-side redacted payload projection for display/export

## 1) What was implemented

Binary entrypoint:
- `src/bin/ifay_platform/main.rs`

Platform modules:
- `src/bin/ifay_platform/platform_state.rs`
- `src/bin/ifay_platform/models.rs`
- `src/bin/ifay_platform/hashing.rs`
- `src/bin/ifay_platform/storage.rs`

Service routes:
- `GET /health`
- `GET /config/view-mode`
- `PATCH /config/view-mode`
- `GET /config/view-mode/events`
- `POST /models/register`
- `GET /connectors/templates?runtime_target=...&execution_mode=...`
- `POST /connectors/validate`
- `POST /connectors/test`
- `GET /connectors/profiles?tenant_id=...&model_id=...&limit=...`
- `POST /score`
- `POST /outcomes/ingest`
- `POST /interventions/ingest`
- `POST /metrics/snapshots/compute`
- `GET /metrics/snapshots?tenant_id=...&model_id=...&limit=...`
- `POST /analytics/phase3/compute`
- `GET /analytics/phase3?tenant_id=...&model_id=...&limit=...`
- `POST /analytics/phase4/compute`
- `GET /analytics/phase4?tenant_id=...&model_id=...&limit=...`
- `POST /governance/access/evaluate`
- `POST /governance/retention/compute`
- `GET /governance/retention?tenant_id=...&limit=...`
- `GET /governance/reproducibility?tenant_id=...&model_id=...`
- `POST /analytics/phase6/stress/compute`
- `GET /analytics/phase6/stress?tenant_id=...&model_id=...&limit=...`
- `GET /decisions/{decision_id}/artifacts?tenant_id=...`
- `GET /decisions/{decision_id}/artifacts/{artifact_id}?tenant_id=...`
- `GET /replay/{decision_id}?tenant_id=...`
- `GET /audit/{decision_id}?tenant_id=...`
- `GET /audit/chain?tenant_id=...&limit=...`

Visibility mode behavior:
- storage is always full-fidelity (exact canonical inputs + outputs)
- mode only changes response projection and exports

## 1.1) Multi-runtime support (implemented)

Supported `runtime_target` values:

- `internal_ifay`
- `torch_xray_vision`
- `torch_serve`
- `fastapi_transformers`
- `onnx_runtime_server`
- `embedded_onnx_runtime`
- `triton_tensor_rt`
- `vllm`
- `tgi`
- `ollama`
- `managed_llm`
- `onnx_runtime_cpu`
- `local_microservice`
- `classical_ml_service`

These targets cover the major stacks requested:
- PyTorch (ClinicalBERT/BioBERT/PubMedBERT, MONAI pipelines)
- ONNX (portable CPU/GPU, tabular exports)
- TensorRT/Triton (high-throughput GPU)
- LLM serving (vLLM/TGI/Ollama/managed)
- CPU-only edge (quantized ONNX, local microservice)
- Classical ML services (XGBoost/LightGBM/logistic)

## 1.2) Register-model wizard foundations (Phase 0-4 completed)

Implemented contracts (no placeholder fields):

- Connector template catalog (`GET /connectors/templates`)
  - returns strict template metadata:
    - `template_id`
    - `display_name`
    - `runtime_target`
    - `execution_mode`
    - `required_config_fields`
    - `supports_health_check`
    - `supports_infer_test`

- Connector validation (`POST /connectors/validate`)
  - validates template/runtime compatibility
  - validates endpoint format and required connector config keys
  - validates mapping profile rules (duplicate targets, required paths, transforms)
  - returns secret-redacted config preview (`connector_config_redacted`)

- Connector test (`POST /connectors/test`)
  - performs external runtime health check (`/health`)
  - performs infer smoke test using canonical IFAY runtime payload
  - returns health/infer status codes + diagnostics

- Connector profile persistence (`GET /connectors/profiles`)
  - tenant-scoped profile records are persisted in:
    - `tenants/<tenant_id>/connector_profiles.jsonl`
  - secret-like connector config keys are redacted before persistence

- Extended model registration (`POST /models/register`)
  - accepts:
    - `connector_template_id`
    - `connector_config`
    - `mapping_profile`
  - stores mapping profile on the model record
  - validates connector contract before registration
  - includes redacted connector metadata in response

Mapping profile schema (implemented):

- `strict_mode: bool`
- `passthrough_unmapped: bool`
- `rules: MappingRule[]`
  - `source_path`
  - `target_path`
  - `required`
  - `transform` (`none`, `to_string`, `to_number`, `to_integer`, `to_boolean`, `base64_encode`)
  - `default_value`

Runtime behavior (implemented):

- On scoring, IFAY applies the registered model's mapping profile to incoming `inputs`
- Canonical hashing and runtime payload forwarding use the mapped payload
- Raw incoming payload remains preserved in the decision record for audit visibility

No-code onboarding enhancements (Phase 3 + Phase 4 implemented):

- `POST /connectors/validate` now returns runtime input contract hints:
  - `contract_required_paths`
  - `contract_optional_paths`
- `POST /connectors/validate` now returns sample-input analysis:
  - `detected_input_paths`
  - `suggested_mapping_profile`
- Mapping suggestions are auto-derived from sample payload shape and runtime target aliases
- Wizard supports one-click mapping suggestion generation and one-click apply, so users can register arbitrary models/inputs without writing custom mapping logic first
- Contract and suggestion coverage includes image, text/chat, tabular (`features`/`records`), document (`document_text`/`document_base64`), audio (`audio_path`/`audio_base64`), and time-series (`time_series`/`timestamp`) payload patterns

Decoupled proxy registration behavior:

- Connector-based external registrations can be created without uploading model artifact bytes
- In this mode, model source is stored as `external_proxy` and IFAY acts as an observability/control plane over external inference endpoints
- Desktop/web wizard focuses on endpoint + mapping + validation, not model hosting
- Server-side registration validation rejects `local_path` and `model_bytes_base64` when `connector_template_id` is provided

## 2) Architecture and subsystem wiring

```mermaid
graph TD
    A[Client / SDK] --> B[IFAY Platform API Axum]

    subgraph PlatformRuntime[Platform Runtime]
        B --> C[PlatformState]
        C --> D[Model Registry JSONL]
        C --> E[Decision Store JSONL]
        C --> F[Model Snapshots]
        C --> G[Tenant Kernel Manager]
    end

    subgraph TenantKernel[Per-Tenant KernelCore]
        G --> H[KernelCore bootstrap]
        H --> I[run_program]
        H --> J[control_plane replay_window]
        H --> K[event sourced cold log]
    end

    I --> K
    J --> B
    D --> B
    E --> B
    F --> B
```

### Internal Component Interaction

```
PlatformState (in-memory)
  ├── Model Registry  ←→  storage::registry_file  (JSONL)
  ├── Decision Store   ←→  storage::decisions_file (JSONL)
  ├── Audit Chain      ←→  storage::audit_chain_file (JSONL)
  ├── Hashing module   ←  SHA-256 for model_id + audit hashes
  └── Tenant Kernel Manager
        └── per-tenant KernelCore instance
              ├── run_program()     → container timestep execution
              └── control_plane()   → replay_window() for event retrieval
```

### Audit Chain Construction

Every scoring or ingest operation appends an audit event to the tenant's `audit_chain.jsonl`:

1. Compute `payload_hash = SHA-256(canonical JSON of the decision record)`.
2. Read `prev_hash` from the last entry in the chain (or `GENESIS` for the first).
3. Compute `event_hash = SHA-256(sequence_number || prev_hash || payload_hash)`.
4. Append `{ sequence, event_hash, prev_hash, payload_hash, timestamp }` to the chain file.

This produces a hash-linked append-only log. Any insertion, deletion, or modification of earlier entries invalidates all subsequent hashes — detectable by `GET /audit/chain`.

### Storage Layout (TenantPaths)

All tenant data lives under `runtime_data/platform/tenants/<tenant_id>/`:

| Path | Format | Content |
|------|--------|---------|
| `model_registry.jsonl` | JSONL | Registered models, connector config, mapping profiles |
| `decisions.jsonl` | JSONL | Every decision record (inputs, outputs, kernel ops, scores) |
| `audit_chain.jsonl` | JSONL | Hash-chained audit events |
| `outcomes.jsonl` | JSONL | Ingested clinical outcomes |
| `interventions.jsonl` | JSONL | Ingested interventions |
| `metric_snapshots.jsonl` | JSONL | Computed metric snapshots |
| `phase3_analytics.jsonl` | JSONL | Phase 3 rolling analytics |
| `phase4_operational.jsonl` | JSONL | Phase 4 operational analytics |
| `governance_retention.jsonl` | JSONL | Retention policy computations |
| `phase6_stress.jsonl` | JSONL | Phase 6 stress test results |
| `connector_profiles.jsonl` | JSONL | Connector validation/test results |
| `reasoning_pipelines.jsonl` | JSONL | Reasoning pipeline definitions |
| `models/` | Binary | Immutable model snapshots (`<model_hash>.bin`) |
| `decision_artifacts/` | Mixed | Per-decision artifact files |
| `kernel_runtime/` | Internal | Per-tenant KernelCore storage (temporal events, cold log) |

## 3) Data and integrity model

### 3.1 Tenant-scoped storage

Base directory (default):
- `kernel_rust/runtime_data/platform`

Per tenant:
- `tenants/<tenant_id>/model_registry.jsonl`
- `tenants/<tenant_id>/decisions.jsonl`
- `tenants/<tenant_id>/models/<model_hash>.bin`
- `tenants/<tenant_id>/kernel_runtime/` (KernelCore storage_dir)

### 3.2 Model identity and immutability

`model_id` is always SHA-256 of model bytes.

This guarantees:
- re-registering identical bytes returns the same identity
- uploaded models are immutable by construction (`model_id == hash`)
- scoring verifies snapshot hash before execution

### 3.3 Local-path mode integrity (Option A)

For local-path registration:
1. Service reads bytes from `local_path`.
2. Computes SHA-256 (`model_id`).
3. Stores immutable snapshot under tenant models dir.
4. On every score/replay/audit call, re-hashes current local file and compares to original hash.

If the local file changed, request fails with integrity error.

### 3.4 Raw-bytes mode integrity (Option B)

For uploaded bytes:
1. Service decodes base64 payload.
2. Computes SHA-256 (`model_id`).
3. Stores immutable snapshot as `<model_id>.bin`.
4. On every score/replay/audit call, re-hashes snapshot and verifies exact match.

## 4) Synchronous scoring flow

Scoring is intentionally synchronous in this implementation.

```mermaid
sequenceDiagram
    participant C as Client
    participant P as Platform API
    participant R as Model Registry
    participant K as KernelCore
    participant D as Decision Store

    C->>P: POST /score {tenant_id, model_id, inputs}
    P->>R: Load model record + verify integrity
    P->>P: Canonicalize inputs + compute deterministic digest
    P->>K: run_program(trace_id, Program, dynamic_ctx)
    K-->>P: execution complete
    P->>K: replay_window(timestamp_start, timestamp_end)
    P->>D: append DecisionRecord JSONL
    P-->>C: score + decision_id + trace_id + integrity
```

Synchronous scoring means the response returns only after kernel execution and decision persistence complete.

## 5) How kernel and platform plug together

Platform-to-kernel integration points:
- deterministic execution: `KernelCore::run_program`
- event retrieval: `control_plane().replay_window(...)`
- tenant isolation: one `KernelCore` instance per tenant with tenant-specific `storage_dir`

Program shape used by scoring:
- single deterministic container operation + return
- operation parameters derived from `SHA-256(model_hash | canonical_inputs)`

This gives stable, replayable decisions for identical inputs and model bytes.

## 6) API contract

### 6.1 Register model

`POST /models/register`

Supports exactly one source:
- `local_path`
- `model_bytes_base64`

Example (local path):

```json
{
  "tenant_id": "clinic_ai",
  "model_name": "triage_v1",
  "numeric_precision_digits": 192,
  "local_path": "C:/models/triage_v1.onnx"
}
```

Example (raw bytes):

```json
{
  "tenant_id": "clinic_ai",
  "model_name": "triage_v1_upload",
  "model_bytes_base64": "AAECAwQFBgc..."
}
```

Response includes:
- `model_id`
- `model_hash`
- `source`
- `execution_mode`
- `runtime_target`
- `adapter_hint`
- `external_endpoint` (when external)
- `snapshot_path`
- `integrity_status`

External runtime registration example:

```json
{
  "tenant_id": "clinic_ai",
  "model_name": "clinicalbert_external",
  "execution_mode": "external",
  "runtime_target": "fastapi_transformers",
  "external_endpoint": "http://127.0.0.1:9000/infer",
  "timeout_ms": 8000,
  "max_retries": 2,
  "circuit_breaker_fail_threshold": 3,
  "circuit_breaker_cooldown_ms": 30000,
  "model_bytes_base64": "AAECAwQFBgc..."
}
```

### 6.2 Score (sync)

`POST /score`

```json
{
  "tenant_id": "clinic_ai",
  "model_id": "<sha256>",
  "event_time_ms": 1733104800000,
  "event_timezone": "UTC+01:00",
  "inputs": {
    "age": 59,
    "heart_rate": 121,
    "spo2": 91
  }
}
```

Response includes:
- `decision_id`
- `score`
- `output_fingerprint`
- `trace_id`
- phase-1 temporal fields:
  - `event_time_ms` (normalized UTC event time)
  - `arrival_time_ms` (server receipt time)
  - `event_timezone` and `event_timezone_offset_minutes`
  - `event_latency_ms` (`arrival_time_ms - event_time_ms`)
- `runtime_evidence` (adapter name, mode/target, request hash, attempts, latency, fallback, circuit state)
- `input_modality` and `output_modality` envelopes (modality, hashes, preview, artifact refs)
- `projection` metadata (`view_mode`, projection applied, redacted field paths)
- kernel timestamp range and event count
- integrity verification results

Modality envelope fields:
- `modality` (`image|table|text|structured|unknown`)
- `payload_sha256`
- `mime_type`, `rows`, `cols`, `shape`
- `artifact_refs` (`artifact_id`, `sha256`, `mime_type`, `size_bytes`, `relative_path`)
- `preview` renderer payload for UI panels

### 6.3 Replay

`GET /replay/{decision_id}?tenant_id=clinic_ai`

Response includes:
- original and replay score/fingerprint
- deterministic match boolean
- replay trace metadata
- integrity verification
- `projection` metadata

### 6.4 Audit

`GET /audit/{decision_id}?tenant_id=clinic_ai`

Response includes:
- model fingerprint
- decision record hash
- temporal event hash
- temporal event count
- integrity verification
- `projection` metadata

### 6.5 Hash-chained audit stream (Phase 1)

`GET /audit/chain?tenant_id=clinic_ai&limit=100`

Response includes per-event chain integrity fields:
- `sequence`
- `payload_hash`
- `prev_hash`
- `event_hash`

This provides tenant-scoped cryptographic linkage for audit stream traversal.

### 6.6 Outcome ingestion (Phase 2)

`POST /outcomes/ingest`

Example:

```json
{
  "tenant_id": "clinic_ai",
  "decision_id": "<decision_uuid>",
  "outcome_label": true,
  "outcome_time_ms": 1733204800000,
  "outcome_type": "30d_readmission",
  "follow_up_complete": true
}
```

Rules:
- decision must exist for tenant
- `outcome_time_ms` cannot be earlier than decision `arrival_time_ms`

### 6.7 Intervention ingestion (Phase 2)

`POST /interventions/ingest`

Example:

```json
{
  "tenant_id": "clinic_ai",
  "decision_id": "<decision_uuid>",
  "intervention_time_ms": 1733204900000,
  "intervention_type": "triage_escalation",
  "actor_id": "clinician_42",
  "notes": "Escalated due to high risk"
}
```

Rules:
- decision must exist for tenant
- `intervention_time_ms` cannot be earlier than decision `arrival_time_ms`

### 6.8 Metric snapshot computation/listing (Phase 2)

Compute:
- `POST /metrics/snapshots/compute`

Request:

```json
{
  "tenant_id": "clinic_ai",
  "model_id": "<optional_model_id>",
  "window_days": 30,
  "min_follow_up_ms": 0
}
```

Computed snapshot fields:
- `total_decisions`
- `mature_labeled_count`
- `positive_count`
- `intervention_count`
- `auc`
- `calibration_ece`
- `sensitivity`
- `specificity`
- `intervention_rate`
- locked metadata: `locked_threshold`, `model_registered_at_ms`

List:
- `GET /metrics/snapshots?tenant_id=...&model_id=...&limit=...`

### 6.9 Phase 3 analytics and drift (implemented)

Compute:
- `POST /analytics/phase3/compute`

Request:

```json
{
  "tenant_id": "clinic_ai",
  "model_id": "<optional_model_id>",
  "analysis_window_days": 180,
  "baseline_window_days": 90
}
```

Computed snapshot includes:
- monthly rolling performance points:
  - `auc`, `calibration_ece`, `sensitivity`, `specificity`
  - `total_decisions`, `mature_labeled_count`
- subgroup longitudinal fairness points:
  - subgroup monthly `auc/sensitivity/specificity`
  - parity gaps vs monthly global values
- drift signals:
  - `data_drift_score`, `concept_drift_score`, `policy_drift_score`
  - boolean drift flags per signal

List snapshots:
- `GET /analytics/phase3?tenant_id=...&model_id=...&limit=...`

## 7) Run instructions (Windows)

From `kernel_rust`:

1. Build native IFAY bridge as usual from workspace root:
   - `cmake --build build --config Release`

2. Start platform server:
   - `cargo run --bin ifay_platform`

Optional env vars:
- `IFAY_PLATFORM_HOST` (default `127.0.0.1`)
- `IFAY_PLATFORM_PORT` (default `8090`)
- `IFAY_PLATFORM_PROFILE` (`dev|analysis|backtest|prod`, default `dev`)
- `IFAY_PLATFORM_DATA_DIR` (default `runtime_data/platform`)
- `IFAY_PLATFORM_EXECUTE_KERNEL` (`true|false`, default `true`)
  - `true`: score/replay execute kernel runtime and produce temporal events
  - `false`: deterministic digest-only mode (no kernel event emission)
- `IFAY_VIEW_MODE` (`dev|safe`, default `dev`)
  - `dev`: full payload visibility in response
  - `safe`: redacted payload projection for detail/export responses
  - can also be updated at runtime via `PATCH /config/view-mode`
- `IFAY_PLATFORM_DEBUG` (`true|false`, default `false`) enables platform stage logs
- `IFAY_KERNEL_DEBUG` (`true|false`, default `false`) enables kernel `run_program` stage logs
- `IFAY_PLATFORM_EXECUTE_KERNEL` (`true|false`, default `true`)

Frontend mode badge:
- mode is read directly from `GET /config/view-mode` and updated via `PATCH /config/view-mode`.

Runtime mode APIs:
- `GET /config/view-mode`
  - returns `{ view_mode, updated_at_ms }`.
- `PATCH /config/view-mode`
  - body: `{ "view_mode": "dev|safe", "actor": "ui_operator", "reason": "..." }`
  - updates mode immediately without restart.
- `GET /config/view-mode/events?limit=20`
  - returns mode change audit trail (`previous_mode`, `new_mode`, `actor`, `reason`, `timestamp_ms`).

TorchXrayVision runtime (real chest X-ray model):
- runtime target: `torch_xray_vision`
- adapter hint: `external_torch_xrayvision_adapter`
- service script: `scripts/torchxrayvision_runtime_service.py`
- smoke script: `scripts/smoke_torchxrayvision_platform.py`
- expected score input payload fields:
  - `inputs.image_path` (absolute path) OR `inputs.image_base64`
  - optional metadata fields remain pass-through

End-to-end smoke commands (PowerShell, from workspace root):
- `& .venv314/Scripts/Activate.ps1`
- `pip install torch torchvision torchxrayvision fastapi uvicorn kagglehub pillow numpy requests`
- `python scripts/torchxrayvision_runtime_service.py --download-dataset`
- in another terminal: `Set-Location kernel_rust; cargo run --bin ifay_platform`
- in another terminal: `python scripts/smoke_torchxrayvision_platform.py`

Artifact APIs:
- `GET /decisions/{decision_id}/artifacts?tenant_id=...`
  - lists exact persisted artifact references for input/output modalities.
- `GET /decisions/{decision_id}/artifacts/{artifact_id}?tenant_id=...&actor=...&reason=...`
  - returns artifact bytes and integrity `ETag` hash in `dev` mode.
  - denied in `safe` mode.

If you need deterministic API flow without kernel execution (for constrained environments), set:

- `$env:IFAY_PLATFORM_EXECUTE_KERNEL = "false"`

In this mode scoring/replay/audit still run end-to-end and persist records, while kernel event counts are `0`.

Health check:
- `GET http://127.0.0.1:8090/health`

## 8) Design choices in this implementation

- API keys removed: no auth layer is applied in request handling.
- Sync scoring retained as requested.
- Both model registration modes are implemented.
- Option A integrity includes re-hashing source file on execution paths.
- Option B integrity uses immutable snapshot hashing.
- Tenant isolation is done by per-tenant kernel runtime instances and per-tenant storage roots.
- External runtime failures do not break availability: platform applies internal deterministic fallback when configured.
- Circuit breaker protects external runtime targets from repeated failure loops.
- Sensitive decision access is logged per tenant in `tenants/<tenant_id>/access_events.jsonl`.
- In `safe` mode, decision detail payloads are projected/redacted server-side before API response serialization.
- Runtime view-mode changes are logged in `runtime_data/platform/view_mode_events.jsonl`.
- Artifact retrieval access events are appended to `tenants/<tenant_id>/access_events.jsonl` with actor/reason/mode.

## 10) Phase 1-3 status

Implemented:

- Phase 1 (Contract + Routing)
  - `execution_mode` and `runtime_target` persisted per model version.
  - Internal mode remains default.
- Phase 2 (Runtime Adapter Interface)
  - Unified adapter contract normalizes score/output and emits runtime evidence.
- Phase 3 (First External Adapter)
  - External HTTP adapter with timeout/retry/circuit-breaker.
  - Deterministic request hashing + runtime evidence persisted per decision.
  - Automatic fallback to internal deterministic adapter when external runtime fails.

## 9) Operational notes

- If local-path model content changes after registration, score/replay/audit fail integrity checks.
- Large base64 payloads are accepted by route parser limits and available memory.
- Decision persistence is append-only JSONL; records survive process restart.
- Kernel event logs and platform decision logs are both retained per tenant.

## 11) Clinical audit metrics: how they are determined

Use a strict time-indexed evaluation pipeline:
- every metric is computed only on records with mature labels
- records are grouped by event month
- records are tagged by model/runtime/version

Core determination rules:

1. Rolling AUC
- Window: configurable (default 30 days).
- Inputs: `y_true` and predicted score from decisions with mature outcomes.
- Output: monthly/rolling ROC-AUC with confidence interval.

2. Rolling calibration error
- Bin predictions (default deciles).
- Compare bin mean predicted risk vs observed event rate.
- Report ECE and Brier score over rolling window.

3. Sensitivity/specificity per month
- Use locked decision threshold active during that month.
- Compute TP/FP/TN/FN, then sensitivity/specificity/PPV/NPV.

4. Subgroup performance over time
- Repeat AUC/calibration/sensitivity/specificity per subgroup monthly.
- Report parity gaps against reference subgroup.

5. Prediction lead-time distribution
- For positive outcomes, compute `outcome_time - prediction_time`.
- Report p50/p90 and monthly histogram.

6. Alert burden and operational impact
- Alert frequency per hour/day.
- Alert clustering by inter-alert gap threshold.
- Response latency: alert creation to first clinician action.
- Override rate: overrides / alerts.
- Escalation path counts by chain depth.

7. Drift detection stack
- Data drift: PSI/KS/KL on feature distributions vs baseline.
- Concept drift: residual/performance drift at stable input strata.
- Policy drift: intervention rate/override behavior/threshold shift over time.

8. Replayability and governance metrics
- Replay success rate: exact/attested replay successes over attempts.
- Mismatch breakdown by cause (hash mismatch, source drift, unavailable runtime, policy mismatch).

9. Clinical utility metrics
- Net benefit (decision curve analysis).
- Number needed to treat (NNT) where treatment effect estimate exists.
- Time-to-event improvement and outcome impact deltas (mortality/readmission/cost).

## 12) Critical implementation rules (must hold)

- Dual timestamps: store both `event_time` and `arrival_time`.
- Time-zone normalization: persist UTC + source timezone metadata.
- Label maturity gate: exclude immature outcomes from metric windows.
- Frozen thresholds/cohorts: no retrospective threshold retuning.
- Intervention-aware labeling: separate treated vs untreated trajectories.
- Version pinning: model hash + runtime version/image digest + dependency set.
- Confidence intervals: bootstrap CIs for key rates and AUC/calibration.
- De-identification boundaries: PHI stripped in metric exports and chart aggregates.

## 13) Current coverage vs remaining gaps

Current coverage (implemented):
- partial temporal traceability (decision timestamps, runtime latency, model hash/version)
- replay endpoint and audit hashes
- access events and modality artifact lineage
- rollout controls, circuit breaker fallback, dev/safe projection
- model snapshot integrity checks

Remaining gaps (not fully implemented yet):
- strict causal ordering guarantees and future-leakage protections
- event-time vs arrival-time lineage and timezone policy enforcement
- versioned data snapshots and reproducible temporal train/val/test splits
- rolling clinical performance + subgroup fairness over time
- intervention-aware causal evaluation and survival metrics
- alert burden analytics and escalation chain telemetry
- full drift framework (data + concept + policy)
- tamper-evident immutable audit log chain + stronger governance controls (RBAC, retention, compliance workflows)

## 14) Critical cautions and edge cases to tighten

- External runtime replay paradox:
  deterministic replay logic can mark valid external predictions as mismatch unless replay policy is strategy-aware.
- Clock/ordering edge cases:
  clock skew, same-millisecond collisions, late-arriving data, and backfills can break audit causality claims.
- Audit defensibility:
  append-only JSONL alone is not sufficient for legal-grade non-repudiation without hash chaining/signatures/WORM controls.
- Privacy exposure risk:
  raw payload and artifact endpoints must enforce retention, access controls, and de-identification policy boundaries.
- Reproducibility gaps:
  external dependencies, seeds, and runtime environment digests must be persisted for exact replay claims.
- Operational blind spots:
  no alert-fatigue metrics means safety/usability degradation may go undetected.

## 15) Implementation plan for full platform hardening

Phase 1 (immediate hardening): ✅ COMPLETED
- replay-strategy-aware statuses (`deterministic_verified`, `attested_only`, `not_applicable`, `mismatch`)
- dual timestamps (`event_time_ms`, `arrival_time_ms`) and timezone normalization metadata
- future leakage guard (`event_time_ms` cannot be ahead of `arrival_time_ms`)
- cryptographic hash-chained audit events (`prev_hash`, `event_hash`) per tenant stream
- audit chain retrieval endpoint (`GET /audit/chain`)

Phase 2 (metric substrate + data contracts): ✅ COMPLETED
- outcome ingestion contract + persistent storage (`outcomes.jsonl`)
- intervention ingestion contract + persistent storage (`interventions.jsonl`)
- metric snapshot computation + persistent storage (`metric_snapshots.jsonl`)
- locked threshold/version metadata persisted per decision (`decision_threshold`, `model_registered_at_ms`)
- metric snapshot listing API for dashboard/analytics consumers

Phase 3 (analytics and drift services): ✅ COMPLETED
- rolling monthly analytics snapshot computation API
- subgroup longitudinal fairness trend computation + parity gaps
- data/concept/policy drift signal computation + flags
- persisted phase3 analytics snapshots (`phase3_analytics_snapshots.jsonl`)

Phase 4 (operational + causal evaluation): ✅ COMPLETED
- operational snapshot compute/list APIs (`/analytics/phase4/compute`, `/analytics/phase4`)
- alert burden metrics (alert count, override count, median response latency)
- intervention-aware treated/untreated trajectories and horizon event rates
- counterfactual false-positive reduction estimate persisted for trend analysis

Phase 5 (governance + compliance controls): ✅ COMPLETED
- role-based policy evaluation API (`/governance/access/evaluate`) for sensitive/artifact endpoints
- retention governance snapshot compute/list APIs (`/governance/retention/compute`, `/governance/retention`)
- reproducibility manifest API (`/governance/reproducibility`) including model/runtime provenance

Phase 6 (clinical utility and stress testing): ✅ COMPLETED
- stress snapshot compute/list APIs (`/analytics/phase6/stress/compute`, `/analytics/phase6/stress`)
- decision-curve utility outputs (net benefit, NNT proxy) and policy-shift impact
- scenario simulations for missing-burst and outlier stressors
- robustness score and release-gate flag for deployment readiness

Recommended delivery order:
1. Phase 1
2. Phase 2
3. Phase 3
4. Phase 4
5. Phase 5
6. Phase 6

This order prioritizes audit correctness and legal defensibility before expanding analytics depth.

## 16) Connecting External Models (Decoupled Integration)

In decoupled mode, IFAY acts as an **observability and control plane**. Your model runs externally (in your own infrastructure), and you push decision events to IFAY for logging, auditing, and analytics.

### 16.1 Architecture Overview

```
┌─────────────────────────────────────────────────────────────┐
│  IFAY Desktop App (packaged)                                │
│  ┌───────────────────────┐    ┌───────────────────────────┐ │
│  │  Rust Backend         │◄───│  Next.js UI               │ │
│  │  (localhost:8090)     │    │  (localhost:3000)         │ │
│  └───────────┬───────────┘    └───────────────────────────┘ │
│              │ REST APIs exposed on localhost               │
└──────────────┼──────────────────────────────────────────────┘
               │
               ▼
     HTTP calls from your model/service
```

When you run the packaged app, it starts a local HTTP server (default `http://127.0.0.1:8090`). Your external models communicate with it via standard HTTP REST calls.

### 16.2 Integration Flow

**Step 1: Launch IFAY Platform**

The app starts the backend server. All APIs are available on localhost.

**Step 2: Register Model via UI**

Using the wizard:
1. Select a connector template (e.g., `fastapi_transformers_http`, `torchserve_http`)
2. Configure endpoint URL (where your model runs)
3. Define input mapping if needed
4. Submit registration

The model is registered with `external_proxy` source - no artifact upload required.

**Step 3: Push Decisions from Your Model**

After your model runs inference, POST results to IFAY:

```python
import requests

# After your model computed a prediction
response = requests.post("http://127.0.0.1:8090/decisions/ingest", json={
    "tenant_id": "clinic_ai",
    "model_id": "<registered_model_id>",
    "inputs": {
        "patient_age": 65,
        "heart_rate": 120,
        "spo2": 92
    },
    "outputs": {
        "risk_score": 0.78,
        "risk_class": "high",
        "confidence": 0.92
    },
    "score": 0.78,
    "event_time_ms": 1733104800000,  # optional, defaults to now
    "actor_id": "inference_service",
    "model_latency_ms": 45
})

result = response.json()
print(f"Decision logged: {result['decision_id']}")
```

**Step 4: Log Outcomes Later**

When ground truth becomes available:

```python
requests.post("http://127.0.0.1:8090/outcomes/ingest", json={
    "tenant_id": "clinic_ai",
    "decision_id": result['decision_id'],
    "outcome_label": True,
    "outcome_time_ms": 1733204800000
})
```

**Step 5: Log Interventions**

When clinicians override or escalate:

```python
requests.post("http://127.0.0.1:8090/interventions/ingest", json={
    "tenant_id": "clinic_ai",
    "decision_id": result['decision_id'],
    "intervention_time_ms": 1733105000000,
    "intervention_type": "triage_escalation",
    "actor_id": "dr_smith"
})
```

### 16.3 Decision Ingest Endpoint

**`POST /decisions/ingest`**

Request body:

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `tenant_id` | string | yes | Tenant namespace |
| `model_id` | string | yes | Registered model ID (must be `external_proxy` source) |
| `inputs` | object | yes | The inputs fed to your model |
| `outputs` | object | yes | Full prediction payload from your model |
| `score` | number | yes | Primary score/probability value |
| `event_time_ms` | number | no | When the event occurred (defaults to arrival time) |
| `event_timezone` | string | no | Timezone of event (e.g., `UTC`, `UTC+05:30`) |
| `actor_id` | string | no | Who triggered inference |
| `actor_role` | string | no | Role of actor |
| `source_system` | string | no | Origin system identifier |
| `request_id` | string | no | Correlation ID for tracing |
| `external_trace_id` | string | no | Your model's own trace ID |
| `model_latency_ms` | number | no | Inference latency observed at model |
| `runtime_name` | string | no | Runtime framework (e.g., `pytorch`, `onnx`) |
| `runtime_version` | string | no | Version of runtime |

Response:

```json
{
    "tenant_id": "clinic_ai",
    "decision_id": "550e8400-e29b-41d4-a716-446655440000",
    "model_id": "abc123...",
    "event_time_ms": 1733104800000,
    "arrival_time_ms": 1733104801234,
    "output_fingerprint": "sha256:...",
    "integrity": {
        "snapshot_ok": true,
        "local_source_ok": null
    }
}
```

### 16.4 No SDK Required

The platform exposes plain HTTP REST APIs. You can integrate from:

- **Python**: `requests`, `httpx`, `aiohttp`
- **JavaScript/Node**: `fetch`, `axios`
- **Go**: `net/http`
- **Any HTTP client**

The only requirement is network access to `localhost:8090` (or configured host:port).

### 16.5 Complete API Surface for External Integration

| Endpoint | Method | Purpose |
|----------|--------|---------|
| `/health` | GET | Check platform status |
| `/models/register` | POST | Register model (via UI or API) |
| `/decisions/ingest` | POST | Push pre-computed model decisions |
| `/outcomes/ingest` | POST | Log ground truth labels |
| `/interventions/ingest` | POST | Log human overrides/escalations |
| `/decisions` | GET | List logged decisions |
| `/decisions/{decision_id}` | GET | Decision detail |
| `/metrics/snapshots/compute` | POST | Trigger metric computation |
| `/metrics/snapshots` | GET | List computed metrics |
| `/analytics/phase3` | GET | Performance/drift analytics |
| `/replay/{decision_id}` | GET | Verify decision integrity |
| `/audit/{decision_id}` | GET | Audit trail for decision |
| `/audit/chain` | GET | Hash-chained audit stream |

### 16.6 Recommended Integration Pattern

```python
class IFAYClient:
    """Minimal client for pushing model decisions to IFAY platform."""
    
    def __init__(self, base_url="http://127.0.0.1:8090", tenant_id="default"):
        self.base_url = base_url
        self.tenant_id = tenant_id
    
    def log_decision(self, model_id, inputs, outputs, score, **kwargs):
        """Log a model decision after inference."""
        payload = {
            "tenant_id": self.tenant_id,
            "model_id": model_id,
            "inputs": inputs,
            "outputs": outputs,
            "score": score,
            **kwargs
        }
        resp = requests.post(f"{self.base_url}/decisions/ingest", json=payload)
        resp.raise_for_status()
        return resp.json()
    
    def log_outcome(self, decision_id, outcome_label, outcome_time_ms=None):
        """Log ground truth outcome for a decision."""
        payload = {
            "tenant_id": self.tenant_id,
            "decision_id": decision_id,
            "outcome_label": outcome_label,
            "outcome_time_ms": outcome_time_ms or int(time.time() * 1000)
        }
        resp = requests.post(f"{self.base_url}/outcomes/ingest", json=payload)
        resp.raise_for_status()
        return resp.json()

# Usage
ifay = IFAYClient(tenant_id="clinic_ai")
model_id = "abc123..."  # from registration

# Wrap your inference
inputs = {"age": 65, "heart_rate": 120}
outputs = my_model.predict(inputs)
score = outputs["risk_score"]

# Log to IFAY
decision = ifay.log_decision(model_id, inputs, outputs, score)
print(f"Logged decision: {decision['decision_id']}")
```

This pattern keeps your model code independent while sending observability data to IFAY for monitoring, auditing, and analytics.
