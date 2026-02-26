# API Quick Start

Use this flow to validate an end-to-end IFAY API integration.

## 1) Health check

```bash
curl http://127.0.0.1:8090/health
```

## 2) Discover connector templates (external runtimes)

```bash
curl "http://127.0.0.1:8090/connectors/templates"
```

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

## 5) Verify audit records (desktop reads from the same store)

```bash
curl "http://127.0.0.1:8090/decisions?tenant_id=clinic_ai"
curl "http://127.0.0.1:8090/audit/chain?tenant_id=clinic_ai"
curl "http://127.0.0.1:8090/audit/<decision_id>?tenant_id=clinic_ai"
curl "http://127.0.0.1:8090/replay/<decision_id>?tenant_id=clinic_ai"
```

## Related

- [api_endpoints/README.md](../api_endpoints/README.md) — endpoint summary tables
- [integration_pattern/README.md](../integration_pattern/README.md) — Python requests integration pattern
- [scripts/README.md](../scripts/README.md) — runtime service contract
- [desktop/API_REFERENCE.md](../desktop/API_REFERENCE.md) — full API reference
