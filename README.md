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

```
                          ┌─────────────────────────────────────┐
                          │          IFAY Kernel Core           │
                          │                                     │
  Odù Algebraic Group     │   Compiler → Plans → ABI → States  │
  (F₂⁸, ⊕, Sₖ)     ───► │   Temporal Memory → Views → Audit   │
  Self-inversed, Abelian   │   Control Plane → Replay Window    │
                          │                                     │
                          └──────────────┬──────────────────────┘
                                         │
                          ┌──────────────▼──────────────────────┐
                          │     IFAY Developer Platform          │
                          │     (Rust/Axum — port 8090)          │
                          │                                     │
                          │  POST /score ──► DecisionRecord     │
                          │  GET  /replay ──► Deterministic     │
                          │  GET  /audit  ──► Hash-Chained      │
                          │  POST /models/register ──► Registry │
                          │                                     │
                          └──────────────┬──────────────────────┘
                                         │
              ┌──────────────────────────┼──────────────────────────┐
              │                          │                          │
    ┌─────────▼──────────┐   ┌───────────▼──────────┐   ┌──────────▼─────────┐
    │   HTAS Desktop     │   │  External Systems    │   │  Model Runtimes    │
    │   (Electron)       │   │  (EHR, PACS, CI/CD)  │   │  (Your Servers)    │
    │   Audit Dashboard  │   │  REST API Clients    │   │  FastAPI, ONNX,    │
    │   Read-Only Views  │   │  POST /score         │   │  TorchServe, etc.  │
    └────────────────────┘   └──────────────────────┘   └────────────────────┘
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

```
Score Request
  │
  ├── Global Op resolved + ABI contract check
  ├── Local Ops compiled → per-container plans
  │     ├── ABI contract check per operation
  │     ├── Container timestep execution → new states
  │     └── TemporalEvent recorded in temporal memory
  │
  ├── DecisionRecord persisted (local + global metadata)
  └── Hash-chained audit event: SHA-256(seq + prev_hash + payload_hash)
        └── GENESIS → hash₁ → hash₂ → hash₃ → ...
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

### Quick Start

```bash
# 1. Health check
curl http://127.0.0.1:8090/health

# 2. Register your model runtime
curl -X POST http://127.0.0.1:8090/models/register \
  -H "Content-Type: application/json" \
  -d '{
    "tenant": "clinic_ai",
    "name": "chest_xray_classifier",
    "version": "v1",
    "model_type": "image_classifier",
    "runtime_endpoint": "http://localhost:9001/infer",
    "description": "TorchXrayVision chest X-ray model"
  }'

# 3. Score an inference request
curl -X POST http://127.0.0.1:8090/score \
  -H "Content-Type: application/json" \
  -d '{
    "tenant": "clinic_ai",
    "model_name": "chest_xray_classifier",
    "model_version": "v1",
    "input_type": "image",
    "input_payload": "<base64-encoded-image>"
  }'

# 4. Verify the audit trail
curl http://127.0.0.1:8090/audit/chain?tenant=clinic_ai

# 5. Replay a decision for drift detection
curl http://127.0.0.1:8090/replay/DECISION_ID?tenant=clinic_ai
```

### Endpoint Summary

#### Core

| Method | Path | Description |
|--------|------|-------------|
| GET | `/health` | Service health and current view mode |
| POST | `/score` | Submit input for model inference |
| GET | `/decisions?tenant=ID` | List scored decisions |
| GET | `/replay/{id}?tenant=ID` | Replay a decision deterministically |
| GET | `/audit/{id}?tenant=ID` | Verify a single decision's integrity |
| GET | `/audit/chain?tenant=ID` | Full hash-chained audit log |

#### Model Management

| Method | Path | Description |
|--------|------|-------------|
| POST | `/models/register` | Register a model + runtime endpoint |
| GET | `/models?tenant=ID` | List registered models |
| GET | `/models/{id}/versions` | Model version history |
| PATCH | `/models/{id}/rollout` | Update rollout stage (shadow → canary → full) |

#### Connectors

| Method | Path | Description |
|--------|------|-------------|
| GET | `/connectors/templates` | Available connector templates |
| POST | `/connectors/validate` | Validate connector configuration |
| POST | `/connectors/test` | Live health + inference test |
| GET | `/connectors/profiles?tenant=ID` | Registered connector profiles |

#### Clinical Outcomes & Governance

| Method | Path | Description |
|--------|------|-------------|
| POST | `/outcomes/ingest` | Ingest clinical outcome for a decision |
| POST | `/interventions/ingest` | Record clinician intervention |
| POST | `/governance/access/evaluate` | Evaluate access policy |
| GET | `/governance/reproducibility?tenant=ID` | Reproducibility manifest |

#### Analytics

| Method | Path | Description |
|--------|------|-------------|
| POST | `/metrics/snapshots/compute` | Compute metric snapshot |
| POST | `/analytics/phase3/compute` | Compute performance and fairness trend snapshot |
| POST | `/analytics/phase4/compute` | Compute operational impact and intervention snapshot |
| POST | `/analytics/phase6/stress/compute` | Compute robustness and stress simulation snapshot |
| GET | `/dashboard/summary?tenant=ID` | Dashboard summary statistics |

> Note: endpoint path names retain `phase3`, `phase4`, and `phase6/stress` for backward compatibility, but they map to analytics domains (trend, operational impact, and stress robustness). Their results are surfaced in the desktop **Analytics** page.

### Integration Pattern

```python
import requests

# External EHR/PACS system scores a clinical image
response = requests.post("http://127.0.0.1:8090/score", json={
    "tenant": "clinic_ai",
    "model_name": "chest_xray_classifier",
    "model_version": "v1",
    "input_type": "image",
    "input_payload": "<base64-encoded-chest-xray>"
})

decision = response.json()
print(f"Decision {decision['decision_id']}: score={decision['score']}")

# The HTAS desktop audit dashboard now shows this decision
# with full kernel operation metadata, replay capability,
# and hash-chained audit trail verification.
```

---

## Project Structure

```
ifay/
├── ifay.cpp                    # Core C++ kernel: state transitions, FFI bridge
├── local_operations.hpp        # 160+ local operation type definitions
├── local_operations.cpp        # Local operation implementations
├── attention_algebra.py        # Algebraic attention mechanism (Odù group modulation)
├── CMakeLists.txt              # C++ build configuration
│
├── kernel_rust/                # Rust kernel runtime
│   └── src/
│       └── kernel/
│           ├── core.rs         # KernelCore: compiler, ABI, execution loop
│           ├── abi.rs          # C ABI bridge to ifay_ffi native symbols
│           ├── compiler.rs     # Program → CompiledTrace lowering
│           ├── memory.rs       # Virtual memory model + temporal tiers
│           ├── views.rs        # Temporal / causal / relational materialized views
│           ├── numeric.rs      # Arbitrary-precision numeric engine
│           ├── control_plane.rs# Status panels, replay window, checkpoints
│           └── ...
│
├── kernel_rust/src/bin/ifay_platform/
│   ├── main.rs                 # Axum HTTP server, all route definitions
│   ├── platform_state.rs       # Scoring, audit chain, decision persistence
│   └── free-nextjs-admin-dashboard-main/
│       └── src/                # Next.js audit dashboard (read-only)
│
├── desktop/                    # Electron desktop application
│   ├── main.js                 # Electron main process
│   ├── preload.js              # Secure context bridge
│   ├── scripts/stage.js        # Build staging + integrity manifest
│   ├── API_REFERENCE.md        # Full REST API documentation
│   └── README.md               # Desktop-specific documentation
│
├── scripts/                    # Model runtime services
│   ├── torchxrayvision_runtime_service.py
│   └── clinicalbert_runtime_service.py
│
└── tests/                      # Test suites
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
