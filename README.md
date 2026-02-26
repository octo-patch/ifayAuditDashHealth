# IFAY — Ifa Algebraic Kernel & Health Temporal Audit System

<p align="center">
  <strong>A deterministic kernel runtime grounded in the algebraic structure of Ifá divination, applied to auditable AI governance for clinical decision systems.</strong>
</p>

---

## Documentation Index

- [kernel_operations/README.md](kernel_operations/README.md) — Kernel operations model, local/global ops, and audit chain flow
- [scripts/README.md](scripts/README.md) — Runtime service contract, required `/health` + `/infer` endpoints, and integration skeleton
- [api_endpoints/README.md](api_endpoints/README.md) — Full endpoint summary tables by domain
- [api_quickstart/README.md](api_quickstart/README.md) — Step-by-step curl flow for register, score, and audit verification
- [integration_pattern/README.md](integration_pattern/README.md) — End-to-end Python integration example (register, score, audit, replay)
- [desktop/API_REFERENCE.md](desktop/API_REFERENCE.md) — Complete desktop/backend API reference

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

You can read more about The Kernel operations in this documentatio README:

> **See:** [kernel_operations/README.md](kernel_operations/README.md)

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

> **Recommended (prebuilt):** [GitHub Release v1.0.0](https://github.com/fikayoAy/ifayAuditDashHealth/releases/tag/v1.0.0)
>
> **From local source builds:** [`desktop/release/`](desktop/release/) — `Htas Platform Setup 1.0.0.exe`

### After install, do this first

1. Launch the desktop app.
2. Send one API request (for example `POST /models/register`, then `POST /score`).
3. Open **Models** and **Decisions** pages to confirm records appear.
4. If the UI looks stale, force-refresh with `Ctrl + Shift + R`.
5. Continue with replay/audit verification using [api_quickstart/README.md](api_quickstart/README.md).

To learn how to operate the installed desktop (not just build it), see [desktop/README.md](desktop/README.md).

---

## Quick Start (Choose a Path)

Use the path that matches your goal. Most users should start with the sandbox demo.

### Quick Start (Sandbox Demo — Recommended)

This mode runs IFAY in a local sandbox using synthetic inputs. No external runtime service is required.

#### Requirements
- Rust (stable)
- Node.js ≥ 18

#### Run
```bash
git clone https://github.com/fikayoAy/ifayAuditDashHealth
cd ifayAuditDashHealth

cd kernel_rust
cargo run --release --bin ifay_platform
```

Then open `http://127.0.0.1:8090`.

### Standard Build (Platform + Dashboard)

Build the audit backend and the dashboard assets.

#### Requirements
- Rust (stable)
- Node.js ≥ 18

#### Build
```bash
# 1. Build platform
cd kernel_rust
cargo build --release --bin ifay_platform

# 2. Build dashboard
cd src/bin/ifay_platform/free-nextjs-admin-dashboard-main/free-nextjs-admin-dashboard-main
npm install
npx next build
```

### Full Source Build (Advanced / Contributors)

This builds all components, including native C++ kernel integration and desktop packaging.

#### Prerequisites
- **Rust** toolchain (stable)
- **Node.js** ≥ 18
- **CMake** ≥ 3.16
- **Python** ≥ 3.10 (for model runtime services)
- **LibTorch** (C++ PyTorch distribution)

#### Build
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

> ⚠️ **Note:** The C++ kernel and LibTorch components are not required to evaluate the audit, replay, and governance flows. They are primarily for advanced deterministic execution and research workflows.

### What to Try First

- `POST /score` → submit a decision through IFAY orchestration
- `GET /audit/<decision_id>?tenant_id=...` → inspect audit record integrity
- `GET /replay/<decision_id>?tenant_id=...` → verify deterministic replay
- `GET /analytics/summary?tenant_id=...` → inspect aggregate platform metrics

### Related Documentation

- [desktop/API_REFERENCE.md](desktop/API_REFERENCE.md) — complete endpoint reference
- [api_endpoints/README.md](api_endpoints/README.md) — endpoint summary tables
- [scripts/README.md](scripts/README.md) — runtime service contract (`/health`, `/infer`)
- [integration_pattern/README.md](integration_pattern/README.md) — end-to-end Python integration example
- [desktop/README.md](desktop/README.md) — desktop build and packaging notes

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

### API Quick Start

> **See:** [api_quickstart/README.md](api_quickstart/README.md)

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



> **See:** [api_endpoints/README.md](api_endpoints/README.md)

### Integration Pattern

> **See:** [integration_pattern/README.md](integration_pattern/README.md)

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

        subgraph DOCS["Documentation READMEs"]
            DO1["kernel_operations/README.md"]
            DO2["scripts/README.md"]
            DO3["api_endpoints/README.md"]
            DO4["integration_pattern/README.md"]
            DO5["api_quickstart/README.md"]
        end

        TESTS["tests/"]
    end

    CPP -->|"FFI"| RUST
    RUST -->|"runtime"| PLAT
    PLAT -->|"staged into"| DESK
    SCRIPTS -.->|"model runtimes"| PLAT
```




---

## License

This project is licensed under the Apache License 2.0. See [LICENSE](LICENSE) for details.
