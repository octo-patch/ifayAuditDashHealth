# Writing a Runtime Service for IFAY

IFAY does not run models internally — it delegates inference to **external runtime services** over HTTP. Two reference implementations live in this directory:

| Script | Model domain | Default port | Input type |
|--------|-------------|-------------|------------|
| [torchxrayvision_runtime_service.py](torchxrayvision_runtime_service.py) | Chest X-ray pathology detection (DenseNet121) | 9001 | `image_path` or `image_base64` |
| [clinicalbert_runtime_service.py](clinicalbert_runtime_service.py) | Clinical NLP / ICD-10 coding (DistilBERT) | 9002 | `note_text` (string) |

---

## How IFAY calls your service

When a client calls `POST /score`, IFAY looks up the registered model's `external_endpoint` and POSTs to it. The full flow:

```
Client                       IFAY backend                   Your runtime service
  │                              │                                │
  ├─ POST /score ───────────────►│                                │
  │  { tenant_id, model_id,     │                                │
  │    inputs: {...} }           │                                │
  │                              ├─ POST <external_endpoint> ────►│
  │                              │  (RuntimeInferRequest JSON)    │
  │                              │                                │
  │                              │◄── { score, output_fingerprint,│
  │                              │      predictions, ... } ───────┤
  │                              │                                │
  │◄── DecisionRecord ──────────┤  (audit + replay stored)       │
```

---

## Required endpoints

Your FastAPI (or any HTTP) service must expose:

### `GET /health`

IFAY's connector test (`POST /connectors/test`) calls this to verify your service is alive.

```json
// Response
{
    "status": "ok",
    "service": "my-runtime-name"
}
```

### `POST /infer`

This is the endpoint IFAY's `ExternalHttpRuntimeAdapter` calls. The URL you register as `external_endpoint` **must include the path** — e.g. `http://127.0.0.1:9001/infer`.

---

## Request body (what IFAY sends)

IFAY constructs this JSON automatically from the `/score` request + registered model metadata:

```json
{
    "tenant_id": "clinic_ai",
    "model_id": "mod_abc123",
    "model_hash": "sha256 of the model record",
    "trace_id": 17,
    "request_hash": "sha256 of canonical request",
    "runtime_target": "fastapi_transformers",
    "inputs": {
        "image_path": "C:/path/to/image.png"
    },
    "canonical_inputs": "{\"image_path\":\"C:/path/to/image.png\"}"
}
```

| Field | Source | Purpose |
|-------|--------|---------|
| `tenant_id` | from `/score` request | Tenant isolation |
| `model_id` | from `/score` request | Which model is being scored |
| `model_hash` | computed by IFAY | Integrity — ties output to exact model version |
| `trace_id` | auto-incremented by IFAY | Sequence number for audit chain ordering |
| `request_hash` | computed by IFAY | Deterministic hash of `(tenant, model, inputs, trace)` for replay |
| `runtime_target` | from model registration | Your declared runtime name |
| `inputs` | from `/score` request | **Your domain-specific payload** — whatever your model needs |
| `canonical_inputs` | computed by IFAY | JSON-canonical form of `inputs`, used for deduplication |

---

## Response body (what IFAY expects back)

IFAY requires **one** field and uses several optional ones for audit enrichment:

```json
{
    "score": 0.91,
    "output_fingerprint": "sha256 of the output payload",
    "predictions": { "COVID-19": 0.91, "Normal": 0.05 },
    "top_label": "COVID-19",
    "runtime_target": "torch_xray_vision",
    "runtime_version": "2.1.0",
    "runtime_image_digest": null,
    "model_id": "mod_abc123",
    "request_hash": "echo back the request_hash"
}
```

| Field | Required | Used by IFAY for |
|-------|----------|-----------------|
| `score` | **yes** | The primary numeric output (0–1). IFAY reads `$.score` or `$.output.score`. |
| `output_fingerprint` | recommended | Deterministic hash of outputs. If absent, IFAY hashes the raw response body. |
| `runtime_version` | optional | Stored in `RuntimeEvidence` for reproducibility audits. |
| `runtime_image_digest` | optional | Container image digest, if running in Docker. |
| `model_id` | optional | Echoed back for cross-check; stored as `upstream_model_id`. |
| `request_hash` | optional | Echoed back for replay correlation. |
| *(everything else)* | optional | Stored verbatim as `output_payload` in the decision record. |

---

## Pydantic model for requests (copy into your service)

Both reference scripts use this exact schema:

```python
from pydantic import BaseModel
from typing import Any, Dict

class RuntimeInferRequest(BaseModel):
    tenant_id: str
    model_id: str
    model_hash: str
    trace_id: int
    request_hash: str
    runtime_target: str
    inputs: Dict[str, Any]
    canonical_inputs: str
```

---

## Minimal skeleton

A complete runtime service in ~30 lines:

```python
import hashlib, json, uvicorn
from fastapi import FastAPI
from pydantic import BaseModel
from typing import Any, Dict

class RuntimeInferRequest(BaseModel):
    tenant_id: str
    model_id: str
    model_hash: str
    trace_id: int
    request_hash: str
    runtime_target: str
    inputs: Dict[str, Any]
    canonical_inputs: str

app = FastAPI(title="My IFAY Runtime")

@app.get("/health")
def health():
    return {"status": "ok", "service": "my-runtime"}

@app.post("/infer")
def infer(req: RuntimeInferRequest):
    # --- your model logic here ---
    score = 0.85
    predictions = {"positive": 0.85, "negative": 0.15}
    # --- end model logic ---

    payload = {"score": score, "predictions": predictions,
               "model_id": req.model_id, "request_hash": req.request_hash}
    payload["output_fingerprint"] = hashlib.sha256(
        json.dumps(payload, sort_keys=True).encode()).hexdigest()
    return payload

if __name__ == "__main__":
    uvicorn.run(app, host="127.0.0.1", port=9003)
```

Then register it:

```bash
curl -X POST http://127.0.0.1:8090/models/register \
  -H "Content-Type: application/json" \
  -d '{
        "tenant_id": "clinic_ai",
        "model_name": "My Custom Model",
        "execution_mode": "external",
        "runtime_target": "my_runtime",
        "external_endpoint": "http://127.0.0.1:9003/infer",
        "connector_template_id": "generic_fastapi_http",
        "connector_config": { "timeout_ms": 30000 },
        "replay_policy": "replayable",
        "rollout_stage": "full_cutover"
  }'
```

---

## Reference: how the two bundled scripts handle `inputs`

**TorchXrayVision** ([torchxrayvision_runtime_service.py](torchxrayvision_runtime_service.py)) — image-based:

```python
# Accepts inputs.image_path (file path) or inputs.image_base64 (base64 string)
image_path = inputs.get("image_path")     # → PIL.Image.open(path).convert("L")
image_base64 = inputs.get("image_base64") # → base64.b64decode → PIL.Image.open

# Returns 18 pathology probabilities via DenseNet121
# score = max probability across all pathologies
```

**ClinicalBERT** ([clinicalbert_runtime_service.py](clinicalbert_runtime_service.py)) — text-based:

```python
# Accepts inputs.note_text (clinical note string)
note_text = inputs.get("note_text")  # → tokenize → masked LM forward pass

# Returns ICD-10 prediction scores + tokenization trace
# score = top ICD-10 code probability
```

Both scripts also expose `GET /health` for connector validation. TorchXrayVision additionally exposes `POST /dataset/download` to fetch the Kaggle COVID-19 Radiography Dataset for testing.

---

## Testing Your Runtime Locally

Before registering with IFAY, validate your service independently:

```bash
# 1. Start your runtime
python my_runtime_service.py

# 2. Health check
curl http://127.0.0.1:9003/health
# → {"status": "ok", "service": "my-runtime"}

# 3. Send a test inference (mimics what IFAY will send)
curl -X POST http://127.0.0.1:9003/infer \
  -H "Content-Type: application/json" \
  -d '{
    "tenant_id": "test",
    "model_id": "test-model",
    "model_hash": "abc123",
    "trace_id": 1,
    "request_hash": "def456",
    "runtime_target": "my_runtime",
    "inputs": {"image_path": "C:/path/to/test.png"},
    "canonical_inputs": "{\"image_path\":\"C:/path/to/test.png\"}"
  }'
# → should return JSON with at least a "score" field

# 4. Use IFAY connector test to validate end-to-end
curl -X POST http://127.0.0.1:8090/connectors/test \
  -H "Content-Type: application/json" \
  -d '{
    "tenant_id": "test",
    "external_endpoint": "http://127.0.0.1:9003/infer",
    "runtime_target": "my_runtime",
    "connector_template_id": "generic_fastapi_http",
    "connector_config": {"timeout_ms": 30000}
  }'
```

---

## Common Issues

| Symptom | Cause | Fix |
|---------|-------|-----|
| IFAY returns `connection refused` on `/score` | Runtime service not running or wrong port | Start your service and verify `curl http://127.0.0.1:<port>/health` |
| IFAY returns `timeout` on `/score` | Inference takes longer than `timeout_ms` | Increase `timeout_ms` in `connector_config` during `/models/register` |
| Missing `score` field in response | Runtime returns JSON without a `score` key | Ensure your `/infer` response includes `"score": <float>` at the top level |
| `422 Unprocessable Entity` from runtime | Request body doesn't match Pydantic model | Use the `RuntimeInferRequest` schema exactly; check for missing required fields |
| `output_fingerprint` is `null` in audit | Runtime doesn't compute fingerprint | Add `hashlib.sha256(json.dumps(payload, sort_keys=True).encode()).hexdigest()` |
| Desktop shows decision but no outputs | Runtime returned `score` but no `predictions` | Add `predictions` dict to response; not required by IFAY but needed for rich display |
| `/connectors/test` health check fails | `/health` endpoint missing or returns non-200 | Add `GET /health` returning `{"status": "ok"}` |
