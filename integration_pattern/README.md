# Integration Pattern

Use this pattern when integrating an external runtime with IFAY.

> **See also:** [desktop/API_REFERENCE.md](../desktop/API_REFERENCE.md)

```python
import requests

# 1) Register model once
registration = requests.post("http://127.0.0.1:8090/models/register", json={
    "tenant_id": "clinic_ai",
    "model_name": "arbitrary_model_runtime",
    "execution_mode": "external",
    "runtime_target": "fastapi_transformers",
    "external_endpoint": "http://127.0.0.1:9001/infer",
    "connector_template_id": "generic_fastapi_http",
    "connector_config": {"timeout_ms": 30000},
    "replay_policy": "replayable",
    "rollout_stage": "full_cutover",
}).json()

model_id = registration["model_id"]

# 2) Score through IFAY
decision = requests.post("http://127.0.0.1:8090/score", json={
    "tenant_id": "clinic_ai",
    "model_id": model_id,
    "inputs": {
        "image_path": "C:/path/to/chest_xray.png"
    }
}).json()

decision_id = decision["decision_id"]

# 3) Audit + replay lookups (desktop reads these same records)
audit = requests.get(f"http://127.0.0.1:8090/audit/{decision_id}", params={"tenant_id": "clinic_ai"}).json()
replay = requests.get(f"http://127.0.0.1:8090/replay/{decision_id}", params={"tenant_id": "clinic_ai"}).json()

print(decision_id, audit["integrity"]["snapshot_ok"], replay["deterministic_match"])
```
