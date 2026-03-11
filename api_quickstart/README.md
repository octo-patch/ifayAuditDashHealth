# API Quick Start

Use this flow to validate an end-to-end IFAY API integration. All examples assume the backend is running on `http://127.0.0.1:8090`.

## 1) Health check

```bash
curl http://127.0.0.1:8090/health
```

**Expected response (200 OK):**
```json
{
  "status": "ok"
}
```

## 2) Discover connector templates (external runtimes)

```bash
curl "http://127.0.0.1:8090/connectors/templates"
```

**Expected response (200 OK):**
```json
[
  {
    "template_id": "generic_fastapi_http",
    "display_name": "Generic FastAPI HTTP",
    "runtime_target": "fastapi_transformers",
    "execution_mode": "external",
    "required_config_fields": ["timeout_ms"],
    "supports_health_check": true,
    "supports_infer_test": true
  }
]
```
(Returns one entry per supported runtime target.)

## 3) Register your model runtime

```bash
curl -X POST http://127.0.0.1:8090/models/register \
  -H "Content-Type: application/json" \
  -d '{
        "tenant_id": "clinic_ai",
        "model_name": "TorchXrayVision Real Runtime",
        "execution_mode": "external",
        "runtime_target": "fastapi_transformers",
        "external_endpoint": "http://127.0.0.1:9001/infer",
        "connector_template_id": "generic_fastapi_http",
        "connector_config": {
            "timeout_ms": 30000
        },
        "replay_policy": "replayable",
        "rollout_stage": "full_cutover",
        "canary_percentage": 0,
        "rollback_enabled": true
  }'
```

**Expected response (200 OK):**
```json
{
  "model_id": "sha256-...",
  "model_name": "TorchXrayVision Real Runtime",
  "tenant_id": "clinic_ai",
  "execution_mode": "external",
  "runtime_target": "fastapi_transformers",
  "external_endpoint": "http://127.0.0.1:9001/infer",
  "version": 1,
  "status": "registered"
}
```

> Save the `model_id` value — you need it for the next step.

## 4) Score an inference request

```bash
curl -X POST http://127.0.0.1:8090/score \
  -H "Content-Type: application/json" \
  -d '{
        "tenant_id": "clinic_ai",
        "model_id": "<model_id returned by /models/register>",
        "inputs": {
            "image_path": "C:/path/to/chest_xray.png"
        }
  }'
```

**Expected response (200 OK):**
```json
{
  "decision_id": "dec-...",
  "trace_id": "tr-...",
  "score": 0.91,
  "outputs": { "top_label": "COVID-19", "predictions": { "COVID-19": 0.91 } },
  "kernel_event_count": 1,
  "integrity": { "payload_hash": "sha256-...", "audit_sequence": 1 }
}
```

> Save the `decision_id` for audit/replay verification.

## 5) Verify audit records (desktop reads from the same store)

```bash
curl "http://127.0.0.1:8090/decisions?tenant_id=clinic_ai"
```

**Expected:** JSON array of all decisions for this tenant.

```bash
curl "http://127.0.0.1:8090/audit/chain?tenant_id=clinic_ai"
```

**Expected:** JSON array of hash-chained audit entries with `sequence`, `event_hash`, `prev_hash`, `payload_hash`.

```bash
curl "http://127.0.0.1:8090/audit/<decision_id>?tenant_id=clinic_ai"
```

**Expected:** Single audit event for this decision, including integrity hashes.

```bash
curl "http://127.0.0.1:8090/replay/<decision_id>?tenant_id=clinic_ai"
```

**Expected:** Replay trace with container states, temporal events, and kernel operations — identical to original execution.

## Verification Checklist

After running steps 1–5, confirm:

- [ ] `/health` returns `{"status": "ok"}`
- [ ] `/models/register` returns a `model_id` (SHA-256 hash)
- [ ] `/score` returns a `decision_id` and `score`
- [ ] `/decisions` lists the new decision
- [ ] `/audit/chain` shows at least one entry with valid hashes
- [ ] `/replay/{decision_id}` returns the same outputs as the original `/score` call
- [ ] Desktop Dashboard, Decisions, Replay, and Audit pages all show the new records

## Related

- [api_endpoints/README.md](../api_endpoints/README.md) — endpoint summary tables
- [integration_pattern/README.md](../integration_pattern/README.md) — Python requests integration pattern
- [scripts/README.md](../scripts/README.md) — runtime service contract
- [desktop/API_REFERENCE.md](../desktop/API_REFERENCE.md) — full API reference
