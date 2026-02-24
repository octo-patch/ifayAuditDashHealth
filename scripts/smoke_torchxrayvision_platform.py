import base64
import json
import os
from pathlib import Path
from typing import Any

import requests


PLATFORM_URL = os.getenv("IFAY_PLATFORM_URL", "http://127.0.0.1:8090")
RUNTIME_URL = os.getenv("IFAY_XRV_RUNTIME_URL", "http://127.0.0.1:9001")
TENANT_ID = os.getenv("IFAY_TENANT_ID", "clinic_ai")


def _pick_sample_image(dataset_root: Path) -> Path:
    matches = list(dataset_root.rglob("*.png")) + list(dataset_root.rglob("*.jpg"))
    if not matches:
        raise RuntimeError(f"No image files found under {dataset_root}")
    return matches[0]


def _register_model() -> str:
    payload = {
        "tenant_id": TENANT_ID,
        "model_name": "torchxrayvision_densenet121_res224",
        "execution_mode": "external",
        "runtime_target": "torch_xray_vision",
        "external_endpoint": f"{RUNTIME_URL}/infer",
        "timeout_ms": 60000,
        "max_retries": 1,
        "model_bytes_base64": base64.b64encode(b"torchxrayvision-runtime-proxy").decode("utf-8"),
    }
    response = requests.post(f"{PLATFORM_URL}/models/register", json=payload, timeout=30)
    response.raise_for_status()
    body = response.json()
    print("Registered model:", json.dumps(body, indent=2))
    return body["model_id"]


def _score(model_id: str, image_path: Path) -> dict[str, Any]:
    payload = {
        "tenant_id": TENANT_ID,
        "model_id": model_id,
        "inputs": {
            "image_path": str(image_path),
            "source": "kagglehub_covid19_radiography_database",
        },
        "actor_id": "local_smoke_test",
        "actor_role": "developer",
        "source_system": "smoke_script",
        "request_id": "smoke-torchxrayvision-001",
        "purpose_of_use": "runtime_validation",
    }
    response = requests.post(f"{PLATFORM_URL}/score", json=payload, timeout=90)
    response.raise_for_status()
    body = response.json()
    print("Score response:", json.dumps(body, indent=2))
    return body


def main() -> None:
    dataset_download = requests.post(f"{RUNTIME_URL}/dataset/download", timeout=120)
    dataset_download.raise_for_status()
    dataset_path = Path(dataset_download.json()["path"])
    print(f"Dataset path: {dataset_path}")

    sample_image = _pick_sample_image(dataset_path)
    print(f"Sample image: {sample_image}")

    model_id = _register_model()
    score = _score(model_id, sample_image)

    decision_id = score["decision_id"]
    detail = requests.get(
        f"{PLATFORM_URL}/decisions/{decision_id}",
        params={"tenant_id": TENANT_ID},
        timeout=60,
    )
    detail.raise_for_status()
    print("Decision detail summary:", json.dumps(detail.json().get("summary", {}), indent=2))


if __name__ == "__main__":
    main()
