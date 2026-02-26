# IFAY — Ifa Algebraic Kernel & Health Temporal Audit System

<p align="center">
  <strong>A deterministic kernel runtime grounded in the algebraic structure of Ifá divination, applied to auditable AI governance for clinical decision systems.</strong>
</p>

---

## Origins: The Ifá Divination System

The Ifá divination system has been practised across West Africa for centuries and carried to the Americas and the Caribbean through the African diaspora, where it continues as a living tradition in cultures such as Lukumí (Cuba), Candomblé (Brazil), and Trinidad Orisha. At its core, Ifá encodes knowledge through a complex set of binary codes known as **Odù Ifá**.

The 16 principal Odù can each be represented as **4 × 2 binary matrices**. When these matrices are subjected to **addition modulo 2** (element-wise XOR), they satisfy the mathematical axioms of a **group**:

| Property | Description |
|----------|-------------|
| **Closure** | The XOR of any two Odù produces another valid Odù in the set |
| **Associativity** | $(A \oplus B) \oplus C = A \oplus (B \oplus C)$ for all Odù |
| **Identity element** | The Odù **Èjì Ogbè** (all-ones matrix) serves as the identity: $A \oplus E = A$ |
| **Self-inverse** | Every Odù is its own inverse: $A \oplus A = E$ |
| **Commutativity** | $A \oplus B = B \oplus A$ — the group is **abelian** |

Because the group is abelian, its **center** encompasses the entire group, and its Cayley table is symmetric along the diagonal. The authors coined the term **"self-inversed group"** for this structure, since every element acts as its own inverse.

> **Reference:** Olagunju, A. S., James, A. A., Adeyefa, E. O., & Joseph, F. L. (2023). Algebraic characterization of Ifa main divination codes. *Scientific African*, 20, e01729. [https://doi.org/10.1016/j.sciaf.2023.e01729](https://doi.org/10.1016/j.sciaf.2023.e01729)

---

## From Algebraic Structure to Kernel Runtime

IFAY extends this algebraic foundation into a deterministic **kernel runtime** that governs state transitions within containers, providing the mathematical guarantees needed for auditable AI decision systems.

The core insight: if every operation is algebraically well-defined (closure, associativity, invertibility), then every state transition is **deterministically replayable** — which is exactly what a clinical audit system needs.

### Architecture

```mermaid
flowchart TB
    subgraph ALG["Odù Algebraic Group"]
        direction LR
        A1["F₂⁸, ⊕, Sₖ"]
        A2["Self-inversed\nAbelian"]
    end

    subgraph KERNEL["IFAY Kernel Core"]
        K1["Compiler → Plans → ABI → States"]
        K2["Temporal Memory → Views → Audit"]
        K3["Control Plane → Replay Window"]
    end

    subgraph PLATFORM["IFAY Developer Platform — Rust/Axum :8090"]
        P1["POST /score → DecisionRecord"]
        P2["GET /replay → Deterministic"]
        P3["GET /audit → Hash-Chained"]
        P4["POST /models/register → Registry"]
    end

    subgraph CONSUMERS[" "]
        direction LR
        subgraph DESKTOP["HTAS Desktop — Electron"]
            D1["Audit Dashboard"]
            D2["Read-Only Views"]
        end
        subgraph EXTERNAL["External Systems"]
            E1["EHR · PACS · CI/CD"]
            E2["REST API Clients"]
        end
        subgraph RUNTIMES["Model Runtimes — Your Servers"]
            R1["FastAPI · ONNX"]
            R2["TorchServe · vLLM"]
        end
    end

    ALG -->|"algebraic guarantees"| KERNEL
    KERNEL -->|"deterministic execution"| PLATFORM
    PLATFORM --> DESKTOP
    PLATFORM --> EXTERNAL
    PLATFORM --> RUNTIMES
```

---

## Kernel Operations

The kernel uses two layers of algebraically governed operations that together produce auditable, deterministically replayable decision records.

### Local Operations (per-container)

Local operations are fine-grained state transitions executed inside individual IFA containers. The native C++ layer implements **160+ operation types** organized into families:

| Family | Op Codes | Examples |
|--------|----------|---------|
| Bitwise | 0–15 | XOR, rotate, Gray encode/decode, bit-reverse |
| Arithmetic | 16–31 | Add, sub, mul, saturating arithmetic, LERP |
| Trigonometric | 32–47 | Sin, cos, tanh, phase shift, angle wrap |
| Exponential | 48–63 | Exp, log, sqrt, sigmoid, logistic growth |
| Linear Algebra | 64–79 | Matrix proxy ops, dot product, SVD step |
| Graph | 80–95 | Message passing, attention weight, Laplacian |
| Statistical | 96+ | CDF, quantile, entropy, KL divergence |

Every local operation passes an **ABI contract check** verifying closure, determinism, and bounded state before execution.

### Global Operations (program-wide)

Global operations modulate how all local transitions behave across the entire timestep:

| Operator | Code | Purpose |
|----------|------|---------|
| Derivative | 0 | Change-tracking / differentiation mode |
| Integration | 1 | Accumulation / aggregation mode |
| **Persistence** | **2** | **Durable state writes (default)** |
| RelationalMap | 3 | Cross-container relational view updates |

### Audit Chain

Every scored decision produces:

```mermaid
flowchart TD
    REQ["Score Request"] --> GOV["Global Op resolved\n+ ABI contract check"]
    REQ --> COMPILE["Local Ops compiled\n→ per-container plans"]
    COMPILE --> ABI["ABI contract check\nper operation"]
    ABI --> EXEC["Container timestep\nexecution → new states"]
    EXEC --> TEMPORAL["TemporalEvent recorded\nin temporal memory"]
    REQ --> DECISION["DecisionRecord persisted\n(local + global metadata)"]
    REQ --> HASH["Hash-chained audit event\nSHA-256(seq + prev_hash + payload_hash)"]
    HASH --> CHAIN["GENESIS → hash₁ → hash₂ → hash₃ → …"]

    style REQ fill:#4f46e5,color:#fff
    style CHAIN fill:#059669,color:#fff
```

The control plane's `replay_window(from_ts, to_ts)` replays the exact container transitions, enabling **deterministic verification** of any past decision.

---

## HTAS Platform (Health Temporal Audit System)

The **HTAS Platform** is the user-facing audit and governance layer built on top of the IFAY kernel. It is packaged as a desktop application (Electron) with an embedded Rust backend and Next.js dashboard.

**The desktop is a read-only audit surface.** It does not perform inference or model registration — those are handled by external systems calling the kernel API directly.

| Dashboard Page | What It Shows |
|----------------|---------------|
| **Models** | Registered models, versions, connector profiles, runtime health |
| **Decisions** | Decision records with local + global operation metadata |
| **Replay** | Full temporal replay of kernel events for any decision |
| **Audit Export** | Hash-chained audit log with integrity verification |
| **Analytics** | Aggregated operational metrics, drift detection, stress tests |

### Download

> **Windows Installer:** [`desktop/release/`](desktop/release/) — `Htas Platform Setup 1.0.0.exe`

To build from source, see [Desktop README](desktop/README.md).

---

## Developer API

The Rust backend exposes a full REST API on **`http://127.0.0.1:8090`**. External systems (EHR, PACS, CI/CD pipelines, custom tools) integrate directly against these endpoints.

> Complete reference: [desktop/API_REFERENCE.md](desktop/API_REFERENCE.md)

### Call Predict (How inference is triggered)

The desktop does not expose a separate `/predict` endpoint. Use one of these API patterns:

1. **IFAY-orchestrated inference (recommended):** call `POST /score`.
     - IFAY reads your registered model's `external_endpoint`.
     - IFAY calls that runtime endpoint (for example, `http://127.0.0.1:9001/infer`).
     - IFAY stores decision, audit, and replay records that appear in desktop pages.

2. **Externally computed inference:** call `POST /decisions/ingest`.
     - Your own service performs prediction.
     - You push `outputs` and `score` to IFAY for audit indexing.

Minimal `POST /score` example:

```bash
curl -X POST http://127.0.0.1:8090/score \
    -H "Content-Type: application/json" \
    -d '{
        "tenant_id": "clinic_ai",
        "model_id": "<model_id>",
        "inputs": {
            "image_path": "C:/path/to/image.png"
        }
    }'
```

Typical response fields:

```json
{
    "tenant_id": "clinic_ai",
    "decision_id": "<generated_id>",
    "model_id": "<model_id>",
    "score": 0.91,
    "output_fingerprint": "<sha256>",
    "runtime_evidence": {
        "execution_mode": "external",
        "runtime_target": "fastapi_transformers",
        "status": "external_primary"
    },
    "integrity": {
        "snapshot_ok": true
    }
}
```

### Quick Start

```bash
# 1. Health check
curl http://127.0.0.1:8090/health

# 2. Discover connector templates (external runtimes)
curl "http://127.0.0.1:8090/connectors/templates"

# 3. Register your model runtime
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

# 4. Score an inference request
curl -X POST http://127.0.0.1:8090/score \
  -H "Content-Type: application/json" \
  -d '{
        "tenant_id": "clinic_ai",
        "model_id": "<model_id returned by /models/register>",
        "inputs": {
            "image_path": "C:/path/to/chest_xray.png"
        }
  }'

# 5. Verify audit records (desktop reads from the same store)
curl "http://127.0.0.1:8090/decisions?tenant_id=clinic_ai"
curl "http://127.0.0.1:8090/audit/chain?tenant_id=clinic_ai"
curl "http://127.0.0.1:8090/audit/<decision_id>?tenant_id=clinic_ai"
curl "http://127.0.0.1:8090/replay/<decision_id>?tenant_id=clinic_ai"
```

### Alternative: Ingest pre-computed decisions from arbitrary model stacks

If your service performs inference outside IFAY, push outputs + score directly for audit indexing:

```bash
curl -X POST http://127.0.0.1:8090/decisions/ingest \
    -H "Content-Type: application/json" \
    -d '{
        "tenant_id": "clinic_ai",
        "model_id": "<registered_model_id>",
        "inputs": {
            "image_path": "C:/path/to/chest_xray.png"
        },
        "outputs": {
            "top_label": "COVID-19",
            "predictions": {
                "COVID-19": 0.91,
                "Normal": 0.05,
                "Lung Opacity": 0.03,
                "Viral Pneumonia": 0.01
            }
        },
        "score": 0.91,
        "source_system": "external_runtime_service",
        "request_id": "req-12345"
    }'
```

### Endpoint Summary

#### Core

| Method | Path | Description |
|--------|------|-------------|
| GET | `/health` | Service health and current view mode |
| POST | `/score` | Submit input for model inference |
| GET | `/decisions?tenant_id=ID` | List scored decisions |
| GET | `/replay/{id}?tenant_id=ID` | Replay a decision deterministically |
| GET | `/audit/{id}?tenant_id=ID` | Verify a single decision's integrity |
| GET | `/audit/chain?tenant_id=ID` | Full hash-chained audit log |

#### Model Management

| Method | Path | Description |
|--------|------|-------------|
| POST | `/models/register` | Register a model + runtime endpoint |
| GET | `/models?tenant_id=ID` | List registered models |
| GET | `/models/{id}/versions?tenant_id=ID` | Model version history |
| PATCH | `/models/{id}/rollout` | Update rollout stage (shadow → canary → full) |

#### Connectors

| Method | Path | Description |
|--------|------|-------------|
| GET | `/connectors/templates` | Available connector templates |
| POST | `/connectors/validate` | Validate connector configuration |
| POST | `/connectors/test` | Live health + inference test |
| GET | `/connectors/profiles?tenant_id=ID` | Registered connector profiles |

#### Clinical Outcomes & Governance

| Method | Path | Description |
|--------|------|-------------|
| POST | `/outcomes/ingest` | Ingest clinical outcome for a decision |
| POST | `/interventions/ingest` | Record clinician intervention |
| POST | `/governance/access/evaluate` | Evaluate access policy |
| GET | `/governance/reproducibility?tenant_id=ID` | Reproducibility manifest |

#### Analytics

| Method | Path | Description |
|--------|------|-------------|
| POST | `/metrics/snapshots/compute` | Compute metric snapshot |
| POST | `/analytics/phase3/compute` | Compute performance and fairness trend snapshot |
| POST | `/analytics/phase4/compute` | Compute operational impact and intervention snapshot |
| POST | `/analytics/phase6/stress/compute` | Compute robustness and stress simulation snapshot |
| GET | `/dashboard/summary?tenant_id=ID` | Dashboard summary statistics |

> Note: endpoint path names retain `phase3`, `phase4`, and `phase6/stress` for backward compatibility, but they map to analytics domains (trend, operational impact, and stress robustness). Their results are surfaced in the desktop **Analytics** page.

### Integration Pattern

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

---

## Writing a Runtime Service

IFAY delegates inference to external HTTP services. The [`scripts/`](scripts/) directory contains two reference runtime implementations and full documentation on the request/response contract:

> **Full guide:** [scripts/README.md](scripts/README.md) — request/response schema, required endpoints, Pydantic model, minimal skeleton, and how the bundled scripts handle inputs.

| Script | Model domain | Default port |
|--------|-------------|-------------|
| [torchxrayvision_runtime_service.py](scripts/torchxrayvision_runtime_service.py) | Chest X-ray pathology (DenseNet121) | 9001 |
| [clinicalbert_runtime_service.py](scripts/clinicalbert_runtime_service.py) | Clinical NLP / ICD-10 (DistilBERT) | 9002 |

---

## Project Structure

```mermaid
flowchart LR
    subgraph ROOT["ifay/"]
        direction TB

        subgraph CPP["C++ Kernel"]
            CPP1["ifay.cpp\nCore state transitions & FFI bridge"]
            CPP2["local_operations.hpp / .cpp\n160+ operation types"]
            CPP3["attention_algebra.py\nOdù group modulation"]
            CPP4["CMakeLists.txt"]
        end

        subgraph RUST["kernel_rust/src/kernel/"]
            RS1["core.rs — Compiler, ABI, execution loop"]
            RS2["abi.rs — C ABI bridge to ifay_ffi"]
            RS3["compiler.rs — Program → CompiledTrace"]
            RS4["memory.rs — Virtual memory & temporal tiers"]
            RS5["views.rs — Materialized views"]
            RS6["numeric.rs — Arbitrary-precision engine"]
            RS7["control_plane.rs — Replay window & checkpoints"]
        end

        subgraph PLAT["kernel_rust/src/bin/ifay_platform/"]
            PL1["main.rs — Axum HTTP server & routes"]
            PL2["platform_state.rs — Scoring & audit chain"]
            subgraph DASH["Next.js Dashboard"]
                DA1["src/ — Read-only audit UI"]
            end
        end

        subgraph DESK["desktop/"]
            DE1["main.js — Electron main process"]
            DE2["preload.js — Secure context bridge"]
            DE3["scripts/stage.js — Build staging & integrity"]
            DE4["API_REFERENCE.md"]
        end

        subgraph SCRIPTS["scripts/"]
            SC1["torchxrayvision_runtime_service.py"]
            SC2["clinicalbert_runtime_service.py"]
        end

        TESTS["tests/"]
    end

    CPP -->|"FFI"| RUST
    RUST -->|"runtime"| PLAT
    PLAT -->|"staged into"| DESK
    SCRIPTS -.->|"model runtimes"| PLAT
```

---

## Building from Source

### Prerequisites

- **Rust** toolchain (stable)
- **Node.js** ≥ 18
- **CMake** ≥ 3.16
- **Python** ≥ 3.10 (for model runtime services)
- **LibTorch** (C++ PyTorch distribution)

### Build

```bash
# 1. Build the C++ kernel FFI library
cmake -B build -DCMAKE_BUILD_TYPE=Release
cmake --build build --config Release

# 2. Build the Rust platform binary
cd kernel_rust
cargo build --release --bin ifay_platform

# 3. Build the Next.js dashboard
cd kernel_rust/src/bin/ifay_platform/free-nextjs-admin-dashboard-main/free-nextjs-admin-dashboard-main
npm install && npx next build

# 4. Build the desktop installer
cd desktop
npm install
node scripts/stage.js
npm run dist:win
```

---

## License

This project is licensed under the Apache License 2.0. See [LICENSE](LICENSE) for details.
