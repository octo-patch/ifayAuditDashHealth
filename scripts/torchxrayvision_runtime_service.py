import argparse
import base64
import hashlib
import io
import json
import os
from pathlib import Path
from typing import Any, Dict, Optional

import kagglehub
import numpy as np
import torch
import torchxrayvision as xrv
import uvicorn
from fastapi import FastAPI, HTTPException
from pydantic import BaseModel
from PIL import Image


class RuntimeInferRequest(BaseModel):
    tenant_id: str
    model_id: str
    model_hash: str
    trace_id: int
    request_hash: str
    runtime_target: str
    inputs: Dict[str, Any]
    canonical_inputs: str


MODEL_WEIGHTS = os.getenv("XRV_WEIGHTS", "densenet121-res224-all")
DEFAULT_DATASET = "tawsifurrahman/covid19-radiography-database"

app = FastAPI(title="IFAY TorchXrayVision Runtime", version="1.0.0")

_model: Optional[torch.nn.Module] = None
_pathologies: Optional[list[str]] = None
_cached_dataset_path: Optional[str] = None


def _load_model() -> tuple[torch.nn.Module, list[str]]:
    global _model, _pathologies
    if _model is None:
        weights = MODEL_WEIGHTS
        if weights == "densenet121-res224":
            weights = "densenet121-res224-all"
        _model = xrv.models.DenseNet(weights=weights)
        _model.eval()
        _pathologies = list(xrv.datasets.default_pathologies)
    return _model, _pathologies or []


def _download_dataset(dataset_ref: str = DEFAULT_DATASET) -> str:
    global _cached_dataset_path
    if _cached_dataset_path:
        return _cached_dataset_path
    path = kagglehub.dataset_download(dataset_ref)
    _cached_dataset_path = str(path)
    return _cached_dataset_path


def _image_from_inputs(inputs: Dict[str, Any]) -> Image.Image:
    image_path = inputs.get("image_path")
    image_base64 = inputs.get("image_base64")

    if image_path:
        file_path = Path(str(image_path)).expanduser()
        if not file_path.exists():
            raise HTTPException(status_code=400, detail=f"image_path not found: {file_path}")
        return Image.open(file_path).convert("L")

    if image_base64:
        raw = str(image_base64)
        if "," in raw and raw.split(",", 1)[0].startswith("data:"):
            raw = raw.split(",", 1)[1]
        try:
            decoded = base64.b64decode(raw)
        except Exception as error:
            raise HTTPException(status_code=400, detail=f"invalid image_base64: {error}")
        return Image.open(io.BytesIO(decoded)).convert("L")

    raise HTTPException(
        status_code=400,
        detail="inputs must include image_path or image_base64",
    )


def _tensor_from_image(image: Image.Image) -> torch.Tensor:
    image_arr = np.array(image).astype(np.float32)
    image_arr = xrv.datasets.normalize(image_arr, 255)
    if image_arr.ndim == 2:
        image_arr = image_arr[None, :, :]
    return torch.from_numpy(image_arr).unsqueeze(0)


@app.get("/health")
def health() -> Dict[str, Any]:
    return {
        "status": "ok",
        "service": "torchxrayvision-runtime",
        "weights": MODEL_WEIGHTS,
    }


@app.post("/dataset/download")
def dataset_download(dataset_ref: str = DEFAULT_DATASET) -> Dict[str, Any]:
    path = _download_dataset(dataset_ref)
    return {"dataset_ref": dataset_ref, "path": path}


@app.post("/infer")
def infer(payload: RuntimeInferRequest) -> Dict[str, Any]:
    model, pathologies = _load_model()
    image = _image_from_inputs(payload.inputs)
    tensor = _tensor_from_image(image)

    with torch.no_grad():
        logits = model(tensor)
        probs = torch.sigmoid(logits).squeeze(0).detach().cpu().numpy()

    labels = pathologies[: len(probs)]
    predictions = {label: float(prob) for label, prob in zip(labels, probs.tolist())}
    top_label = max(predictions, key=predictions.get)
    score = float(predictions[top_label])

    canonical_pred = json.dumps(predictions, sort_keys=True)
    output_fingerprint = hashlib.sha256(canonical_pred.encode("utf-8")).hexdigest()

    return {
        "score": score,
        "output_fingerprint": output_fingerprint,
        "top_label": top_label,
        "predictions": predictions,
        "runtime_target": "torch_xray_vision",
        "runtime_version": torch.__version__,
        "runtime_image_digest": None,
        "model_id": payload.model_id,
        "request_hash": payload.request_hash,
    }


def main() -> None:
    parser = argparse.ArgumentParser(description="TorchXrayVision inference runtime for IFAY platform")
    parser.add_argument("--host", default="127.0.0.1")
    parser.add_argument("--port", type=int, default=9001)
    parser.add_argument("--download-dataset", action="store_true")
    parser.add_argument("--dataset-ref", default=DEFAULT_DATASET)
    args = parser.parse_args()

    _load_model()
    if args.download_dataset:
        dataset_path = _download_dataset(args.dataset_ref)
        print(f"Dataset downloaded to: {dataset_path}")

    uvicorn.run(app, host=args.host, port=args.port)


if __name__ == "__main__":
    main()
