# IFAY — Ifa Algebraic Kernel & Health Temporal Audit System

Every AI decision in a clinical setting needs a tamper-proof record: what model ran, what it scored, whether the result is replayable, and who acted on it. IFAY is the system that creates those records.

> **If you deploy AI in healthcare and need audit-proof, deterministically replayable decision logs — this is the platform that produces them.**

---

## What You Get

| Capability | What it means |
|------------|---------------|
| **Tamper-evident audit chain** | Every decision is SHA-256 hash-chained. Post-hoc modification is detectable. |
| **Deterministic replay** | Re-execute any past decision and verify the output matches exactly. |
| **Model-agnostic scoring** | Register any external model runtime (PyTorch, ONNX, vLLM, TorchServe, etc.) — IFAY wraps it with audit and governance. |
| **Tenant isolation** | Each tenant gets scoped storage, kernel instances, and audit chains. |
| **Desktop audit viewer** | Electron app with built-in dashboard — browse decisions, replay traces, inspect audit chains, view analytics. |

---

## See It Working

### Dashboard

![Dashboard](ifay_platform/Dashboard.png)

### Models Registry

![Models](ifay_platform/models.png)

### Decision Records

![Decisions](ifay_platform/Decision.png)

### Decision Detail (Inputs, Outputs, Integrity)

![Decision Details](ifay_platform/decision-details.png)

### Deterministic Replay

![Replay](ifay_platform/replay.png)

### Hash-Chained Audit Export

![Audit Export](ifay_platform/aduit%20export.png)

### Hidden Control Panel

![Hidden Panel](ifay_platform/hidden-panel.png)

---

## Quick Start (5 Minutes)

### 1) Launch the platform

```bash
git clone https://github.com/fikayoAy/ifayAuditDashHealth
cd ifayAuditDashHealth/kernel_rust
cargo run --release --bin ifay_platform
```

**Requirement:** Rust (stable). No other dependencies needed for the API-only path.

### 2) Verify health

```bash
curl http://127.0.0.1:8090/health
```

Expected response:

```json
{ "status": "ok" }
```

### 3) Register a model runtime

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
        "connector_config": {"timeout_ms": 30000},
        "replay_policy": "replayable",
        "rollout_stage": "full_cutover"
    }'
```

### 4) Score a request

```bash
curl -X POST http://127.0.0.1:8090/score \
    -H "Content-Type: application/json" \
    -d '{
        "tenant_id": "clinic_ai",
        "model_id": "<model_id from step 3>",
        "inputs": {"image_path": "C:/path/to/chest_xray.png"}
    }'
```

### 5) Verify audit + replay

```bash
# List all decisions
curl "http://127.0.0.1:8090/decisions?tenant_id=clinic_ai"

# Audit a specific decision (replace <decision_id>)
curl "http://127.0.0.1:8090/audit/<decision_id>?tenant_id=clinic_ai"

# Replay a decision
curl "http://127.0.0.1:8090/replay/<decision_id>?tenant_id=clinic_ai"

# View the full hash-chained audit stream
curl "http://127.0.0.1:8090/audit/chain?tenant_id=clinic_ai"
```

For the complete curl sequence with all endpoint options, see [api_quickstart/README.md](api_quickstart/README.md).

### 6) Desktop app (optional visual audit viewer)

> **Download:** [GitHub Release v1.0.0](https://github.com/fikayoAy/ifayAuditDashHealth/releases/tag/v1.0.0) — Windows installer (`.exe`), or build from source for macOS/Linux.

After install:
1. Launch the app (backend starts automatically).
2. Send API requests as above.
3. Open **Models → Decisions → Replay → Audit** pages to see records.
4. Force-refresh with `Ctrl + Shift + R` if the UI looks stale.

See [desktop/README.md](desktop/README.md) for full desktop usage, screenshots, and troubleshooting.

---

## Documentation Map

| Document | Audience | What it covers |
|----------|----------|---------------|
| **This README** | Everyone | What IFAY is, quick start, architecture overview, theory |
| [desktop/README.md](desktop/README.md) | App users, desktop developers | Desktop install, UI page guide, build from source, security |
| [desktop/API_REFERENCE.md](desktop/API_REFERENCE.md) | API integrators | Complete REST endpoint reference (51 routes) |
| [api_quickstart/README.md](api_quickstart/README.md) | New users | Step-by-step curl flow for first integration |
| [api_endpoints/README.md](api_endpoints/README.md) | Quick reference | Endpoint summary tables by domain |
| [integration_pattern/README.md](integration_pattern/README.md) | Python developers | End-to-end Python integration example |
| [scripts/README.md](scripts/README.md) | Runtime authors | How to write a model runtime service for IFAY |
| [kernel_operations/README.md](kernel_operations/README.md) | Kernel developers | Local/global operations model and audit chain flow |
| [kernel_rust/README.md](kernel_rust/README.md) | Kernel contributors | Rust kernel runtime system design (13 subsystems) |
| [kernel_rust/src/bin/ifay_platform/README.md](kernel_rust/src/bin/ifay_platform/README.md) | Platform developers | Platform internals, all routes, storage layout, scoring flow |
| [kernel_rust/docs/DEPLOYMENT_PLAYBOOK.md](kernel_rust/docs/DEPLOYMENT_PLAYBOOK.md) | DevOps | Deployment procedure and profile-based config |
| [kernel_rust/docs/ROLLBACK_RUNBOOK.md](kernel_rust/docs/ROLLBACK_RUNBOOK.md) | Incident response | Rollback procedures and forensic capture |
| [ARCHITECTURE.md](ARCHITECTURE.md) | Technical reviewers | Full system architecture, data flow, storage model, security |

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

### How the Pieces Fit Together

```mermaid
flowchart LR
    EXT["External Model Runtime"] --> SCORE["POST /score"]
    SCORE --> STORE["Audit Store"]
    STORE --> REPLAY["Replay / verify"]
    REPLAY --> UI["Desktop UI"]
```

---

## Kernel Operations

You can read more about kernel operations in this documentation README:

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
| **Integrations** | Model runtime connector management |
| **Hidden Panels** | Internal control plane for debugging and advanced ops |

### Download

> **Recommended (prebuilt):** [GitHub Release v1.0.0](https://github.com/fikayoAy/ifayAuditDashHealth/releases/tag/v1.0.0)
>
> **From local source builds:** [`desktop/release/`](desktop/release/) — `Htas Platform Setup 1.0.0.exe`

For desktop usage guidance (UI navigation, troubleshooting, security baseline), see [desktop/README.md](desktop/README.md).

---

## Build Tiers

Pick the tier that matches your use case:

### Tier 1: API Only (5 minutes)

```bash
cd kernel_rust
cargo run --release --bin ifay_platform
```

Requirement: Rust (stable). Gives you all 51 REST endpoints on port 8090.

### Tier 2: Backend Binary

```bash
cd kernel_rust
cargo build --release --bin ifay_platform
```

Produces a standalone binary for deployment without building the desktop.

### Tier 3: Full Desktop Client

Build backend + dashboard + desktop installer:

```bash
cd kernel_rust
cargo build --release --bin ifay_platform

cd src/bin/ifay_platform/free-nextjs-admin-dashboard-main/free-nextjs-admin-dashboard-main
npm install
npx next build

cd ../../../../../../desktop
npm install
node scripts/stage.js
npm run dist:win
```

### Tier 4: Developer Source Build (C++ Kernel + FFI)

Includes native C++ kernel integration for advanced deterministic execution:

**Prerequisites:** Rust (stable), Node.js ≥ 18, CMake ≥ 3.16, Python ≥ 3.10, LibTorch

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

> The C++ kernel and LibTorch components are not required to evaluate audit, replay, and governance flows.

## Security & Credentials (Sandbox vs Production)

Repository examples use localhost (`127.0.0.1`) for sandbox simplicity. For any public or multi-tenant deployment:

- Enforce authentication and authorization for sensitive endpoints.
- Require token-based access (for example JWT/OAuth2) with tenant-scoped claims.
- Enable per-tenant and per-IP rate limiting.
- Use HTTPS/TLS for all non-local traffic.
- Restrict CORS/origins and validate tenant isolation on every request.
- Protect audit export operations with stricter role checks and retention controls.

### Automated Vulnerability Checks (GitHub)

This repository now includes automated security workflows:

- `.github/workflows/security-dependency-review.yml` — blocks PRs introducing high-severity vulnerable dependencies.
- `.github/workflows/security-codeql.yml` — static analysis for Python and JavaScript/TypeScript code.
- `.github/workflows/security-trivy.yml` — dependency and filesystem vulnerability scan with SARIF upload to the Security tab.
- `.github/workflows/security-cargo-audit.yml` — Rust dependency audit against the RustSec advisory database.
- `.github/dependabot.yml` — weekly dependency update PRs for Cargo, npm, and GitHub Actions.

> Important: no scanner can guarantee a repository is permanently “virus free.” These controls significantly reduce risk and provide continuous visibility, but secure operation still requires code review, signed releases, and production hardening.

For a deeper operational split between local and production controls, see [desktop/README.md](desktop/README.md).

---

## Developer API

The Rust backend exposes a full REST API on **`http://127.0.0.1:8090`**. External systems (EHR, PACS, CI/CD pipelines, custom tools) integrate directly against these endpoints.

> Complete reference: [desktop/API_REFERENCE.md](desktop/API_REFERENCE.md)

### How Inference Works

The desktop does not expose a separate `/predict` endpoint. Use one of these patterns:

1. **IFAY-orchestrated inference (recommended):** call `POST /score`.
     - IFAY reads your registered model's `external_endpoint`.
     - IFAY calls that runtime endpoint (for example, `http://127.0.0.1:9001/infer`).
     - IFAY stores decision, audit, and replay records that appear in desktop pages.

2. **Externally computed inference:** call `POST /decisions/ingest`.
     - Your own service performs prediction.
     - You push `outputs` and `score` to IFAY for audit indexing.

### Key Endpoint Groups

| Group | Endpoints | Purpose |
|-------|-----------|---------|
| Health & Config | `/health`, `/config/view-mode` | Liveness, view mode toggle (dev/safe) |
| Scoring | `/score`, `/decisions/ingest` | Inference orchestration and external decision ingest |
| Decisions | `/decisions`, `/decisions/{id}`, `/decisions/{id}/artifacts` | Browse and inspect decisions |
| Replay | `/replay/{id}`, `/replay/{id}/reasoning`, `/replay/{id}/reinference` | Deterministic replay and re-inference |
| Model Management | `/models/register`, `/models`, `/models/{id}/versions`, `/models/{id}/rollout` | Model registry and lifecycle |
| Connectors | `/connectors/templates`, `/connectors/validate`, `/connectors/test`, `/connectors/profiles` | Runtime connector management |
| Analytics | `/analytics/phase3`, `/analytics/phase4`, `/analytics/phase6/stress`, `/metrics/snapshots` | Rolling metrics, drift, stress tests |
| Audit | `/audit/{id}`, `/audit/chain` | Per-decision audit and hash-chained stream |
| Governance | `/governance/access/evaluate`, `/governance/retention`, `/governance/reproducibility` | Access policy, retention, reproducibility |
| Outcomes & Interventions | `/outcomes/ingest`, `/interventions/ingest` | Clinical outcome and intervention logging |

For runnable curl examples, see [api_quickstart/README.md](api_quickstart/README.md).
For a Python integration flow, see [integration_pattern/README.md](integration_pattern/README.md).
For complete request/response schemas, see [desktop/API_REFERENCE.md](desktop/API_REFERENCE.md).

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
