# ifay Platform — Developer API Reference

The ifay desktop application exposes a full REST API on `http://127.0.0.1:8090` that developers and external systems (EHR, PACS, custom pipelines) can integrate against.

> **Important:** The desktop app does NOT bundle model runtimes. You connect your own
> inference services (e.g. ClinicalBERT, TorchXrayVision) and register them through
> the model registry API. The platform handles scoring, replay, audit, and governance.

---

## Quick Start

```bash
# Health check
curl http://127.0.0.1:8090/health

# Score a clinical note (after registering a model + runtime)
curl -X POST http://127.0.0.1:8090/score \
  -H "Content-Type: application/json" \
  -d '{
    "tenant": "clinic_ai",
    "model_name": "my_model",
    "model_version": "v1",
    "input_type": "text",
    "input_payload": "Patient presents with persistent cough and fever"
  }'
```

---

## Core Endpoints

### Health & Configuration

| Method | Path | Description |
|--------|------|-------------|
| GET | `/health` | Service health + current view mode |
| GET | `/config/view-mode` | Current view mode configuration |
| PATCH | `/config/view-mode` | Update view mode (dev/safe) |
| GET | `/config/view-mode/events` | View mode change history |

### Scoring & Inference

| Method | Path | Description |
|--------|------|-------------|
| POST | `/score` | Submit input for model inference. Returns decision ID, score, latency, attestation hash |

**POST /score** — Request body:
```json
{
  "tenant": "clinic_ai",
  "model_name": "my_model",
  "model_version": "v1",
  "input_type": "text",
  "input_payload": "Patient note or base64-encoded image",
  "runtime_endpoint": "http://localhost:9002/infer"
}
```

**Response:**
```json
{
  "decision_id": "uuid",
  "model_name": "my_model",
  "model_version": "v1",
  "score": 0.73,
  "label": "positive",
  "latency_ms": 450,
  "attestation_hash": "sha256:...",
  "timestamp_ms": 1740500000000
}
```

### Decisions

| Method | Path | Description |
|--------|------|-------------|
| GET | `/decisions?tenant=clinic_ai` | List all scored decisions |
| GET | `/decisions/{id}?tenant=clinic_ai` | Full decision detail |
| GET | `/decisions/{id}/artifacts?tenant=clinic_ai` | Decision artifacts |
| GET | `/decisions/{id}/artifacts/{artifact_id}` | Specific artifact |
| POST | `/decisions/ingest` | Manually ingest a decision record |

### Replay & Verification

| Method | Path | Description |
|--------|------|-------------|
| GET | `/replay/{id}?tenant=clinic_ai` | Replay a decision — re-execute and compare |
| GET | `/replay/{id}/reasoning?tenant=clinic_ai` | Reasoning trace for a replayed decision |
| POST | `/replay/{id}/reinference` | Re-run inference for an existing decision |
| GET | `/audit/{id}?tenant=clinic_ai` | Audit a decision — hash verification, tamper check |
| GET | `/audit/chain?tenant=clinic_ai` | Full audit chain integrity check |

### Reasoning Pipelines

| Method | Path | Description |
|--------|------|-------------|
| POST | `/reasoning/pipelines/run` | Execute a reasoning pipeline |

### Model Management

| Method | Path | Description |
|--------|------|-------------|
| POST | `/models/register` | Register a new model |
| GET | `/models?tenant=clinic_ai` | List all registered models |
| GET | `/models/{id}/versions` | List model versions |
| PATCH | `/models/{id}/rollout` | Update rollout status (canary → full_cutover) |

**POST /models/register** — Request body:
```json
{
  "tenant": "clinic_ai",
  "name": "clinical_bert",
  "version": "v2",
  "model_type": "text_classifier",
  "runtime_endpoint": "http://localhost:9002/infer",
  "description": "ClinicalBERT for ICD-10 coding",
  "tags": ["nlp", "clinical"]
}
```

### Connectors

| Method | Path | Description |
|--------|------|-------------|
| GET | `/connectors/templates` | Available connector templates |
| POST | `/connectors/validate` | Validate a connector configuration |
| POST | `/connectors/test` | Test a connector connection |
| GET | `/connectors/profiles?tenant=clinic_ai` | Registered connector profiles |

### Analytics & Metrics

| Method | Path | Description |
|--------|------|-------------|
| POST | `/metrics/snapshots/compute` | Compute metric snapshot |
| GET | `/metrics/snapshots?tenant=clinic_ai` | List metric snapshots |
| POST | `/analytics/phase3/compute` | Compute Phase 3 analytics |
| GET | `/analytics/phase3?tenant=clinic_ai` | List Phase 3 analytics |
| POST | `/analytics/phase4/compute` | Compute Phase 4 operational analytics |
| GET | `/analytics/phase4?tenant=clinic_ai` | List Phase 4 operational analytics |
| POST | `/analytics/phase6/stress/compute` | Compute Phase 6 stress test |
| GET | `/analytics/phase6/stress?tenant=clinic_ai` | List Phase 6 stress results |

### Clinical Outcomes & Interventions

| Method | Path | Description |
|--------|------|-------------|
| POST | `/outcomes/ingest` | Ingest clinical outcome for a decision |
| POST | `/interventions/ingest` | Ingest clinician intervention record |

### Governance

| Method | Path | Description |
|--------|------|-------------|
| POST | `/governance/access/evaluate` | Evaluate access policy |
| POST | `/governance/retention/compute` | Compute data retention policy |
| GET | `/governance/retention?tenant=clinic_ai` | List retention records |
| GET | `/governance/reproducibility?tenant=clinic_ai` | Reproducibility manifest |

### Hidden Panels

| Method | Path | Description |
|--------|------|-------------|
| GET | `/hidden-panels?tenant=clinic_ai` | List hidden panels (dev mode) |
| POST | `/hidden-panels` | Create a hidden panel |
| PATCH | `/hidden-panels/{panel_id}` | Update a hidden panel |
| DELETE | `/hidden-panels/{panel_id}` | Delete a hidden panel |

### Algebraic & Diagnostics

| Method | Path | Description |
|--------|------|-------------|
| GET | `/health/algebraic` | Algebraic kernel health check |
| GET | `/algebraic-laws/{opcode}` | Retrieve algebraic law for a given opcode |
| GET | `/files/serve?path=...` | Serve a local file by path (image/artifact serving) |

### Dashboard

| Method | Path | Description |
|--------|------|-------------|
| GET | `/dashboard/summary?tenant=clinic_ai` | Dashboard summary statistics |

---

## Integration Patterns

### 1. External System → Score Endpoint

EHR/PACS systems submit inference requests directly to `POST /score`:

```python
import requests

response = requests.post("http://127.0.0.1:8090/score", json={
    "tenant": "clinic_ai",
    "model_name": "xray_classifier",
    "model_version": "v1",
    "input_type": "image",
    "input_payload": "<base64-encoded-image>",
    "runtime_endpoint": "http://my-gpu-server:9001/infer"
})

decision = response.json()
print(f"Decision {decision['decision_id']}: score={decision['score']}")
```

### 2. Register Your Own Model Runtime

The platform is runtime-agnostic. Register any HTTP endpoint that accepts inference requests:

```bash
curl -X POST http://127.0.0.1:8090/models/register \
  -H "Content-Type: application/json" \
  -d '{
    "tenant": "clinic_ai",
    "name": "my_custom_model",
    "version": "v1",
    "model_type": "image_classifier",
    "runtime_endpoint": "http://my-server:5000/predict",
    "description": "Custom PyTorch model for chest X-ray classification"
  }'
```

### 3. Audit Trail Verification

Every scored decision gets a cryptographic attestation hash. Verify integrity:

```bash
# Get the audit record
curl http://127.0.0.1:8090/audit/DECISION_ID?tenant=clinic_ai

# Check the full chain
curl http://127.0.0.1:8090/audit/chain?tenant=clinic_ai
```

### 4. Replay for Drift Detection

Replay a decision against the current model version to detect drift:

```bash
curl http://127.0.0.1:8090/replay/DECISION_ID?tenant=clinic_ai
```

---

## Environment Variables

| Variable | Default | Description |
|----------|---------|-------------|
| `IFAY_PLATFORM_HOST` | `127.0.0.1` | Backend bind address |
| `IFAY_PLATFORM_PORT` | `8090` | Backend port |
| `IFAY_DASHBOARD_PORT` | `3000` | Dashboard port |
| `IFAY_PLATFORM_DATA_DIR` | `<app-data>/platform_data` | Data storage directory |
| `IFAY_PLATFORM_PROFILE` | `dev` | Runtime profile (dev/analysis/backtest/prod) |
| `IFAY_PLATFORM_EXECUTE_KERNEL` | `true` | Enable kernel execution engine |
| `IFAY_VIEW_MODE` | `dev` | Default view mode (dev/safe) |

---

## Data Storage

When running as a desktop application, all platform data is stored in:

- **Windows:** `%APPDATA%/ifay-platform/platform_data/`
- **macOS:** `~/Library/Application Support/ifay-platform/platform_data/`
- **Linux:** `~/.config/ifay-platform/platform_data/`

Decision records, audit trails, and model registrations are persisted as append-only JSONL files with SHA-256 integrity hashes.
