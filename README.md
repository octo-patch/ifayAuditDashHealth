# IFAY — Know exactly what your AI decided, why, and prove it later.

**An open-source audit platform for AI in healthcare.**  
Wrap any ML model with tamper-proof decision logs, one-click replay, and a visual dashboard — so you can answer regulators, clinicians, and patients with evidence, not guesswork.

[![Live Dashboard](https://img.shields.io/badge/Live%20Dashboard-htas.runable.site-0ea5e9?style=for-the-badge)](https://htas.runable.site/)  [![GitHub Release](https://img.shields.io/github/v/release/fikayoAy/ifayAuditDashHealth?style=for-the-badge)](https://github.com/fikayoAy/ifayAuditDashHealth/releases/tag/v1.0.0)

[![HTAS Dashboard Preview](ifay_platform/Dashboard.png)](https://htas.runable.site/)

---

## Real-World Use Cases

### A hospital deploys a chest X-ray AI
A radiologist flags a suspicious result from six months ago. With IFAY, the compliance team pulls the exact decision record — the model version, the input image hash, the confidence score — and replays the inference to confirm the output matches. No ambiguity, no "we think this is what happened."

![Chest X-ray decision detail — input image alongside model predictions for 18 pathologies](x-ray-decisions.png)

### A compliance officer prepares for a regulatory audit
The officer needs to prove that no AI output was altered after the fact. IFAY's hash-chained audit trail lets them export a cryptographically verifiable log: if a single record was tampered with, the chain breaks and the system flags it automatically.

### An ML team rolls out a new model version
Before switching to v2, the team replays 500 historical cases through the new model and compares results side-by-side with v1. Every replay is logged, so the decision to upgrade is itself auditable.

### A multi-site health network needs separation
Each clinic's AI decisions must stay isolated — different models, different audit trails, different access controls. IFAY's tenant system keeps everything scoped by default: Clinic A never sees Clinic B's records.

---

## What You Get

| Capability | In plain terms |
|------------|---------------|
| **Tamper-proof audit trail** | If anyone changes a past record, the system detects it automatically. |
| **One-click replay** | Re-run any past AI decision and verify the result matches exactly. |
| **Works with any model** | PyTorch, ONNX, TorchServe, vLLM, MiniMax — IFAY wraps your existing model, no rewrite needed. |
| **Built-in tenant isolation** | Each organization or clinic gets its own walled-off space. |
| **Visual dashboard** | Browse decisions, replay traces, and export audit logs from a desktop app. |

---

## See It Working

Browse the dashboard, or [try the live version](https://htas.runable.site/).

| | |
|---|---|
| ![Dashboard overview](ifay_platform/Dashboard.png) **Dashboard** — see all activity at a glance | ![Models registry](ifay_platform/models.png) **Models** — registered models, versions, and health |
| ![Decision records](ifay_platform/Decision.png) **Decisions** — every AI call with full metadata | ![Decision detail](ifay_platform/decision-details.png) **Decision Detail** — inputs, outputs, and integrity proof |
| ![Replay view](ifay_platform/replay.png) **Replay** — re-execute and compare past decisions | ![Audit export](ifay_platform/aduit%20export.png) **Audit Export** — hash-chained, verifiable logs |

---

## Quick Start

**You need:** [Rust](https://rustup.rs/) (stable). That's it.

```bash
git clone https://github.com/fikayoAy/ifayAuditDashHealth
cd ifayAuditDashHealth/kernel_rust
cargo run --release --bin ifay_platform
```

Open **http://127.0.0.1:8090/health** in your browser — you should see `{"status":"ok"}`.

From here you can register a model, score a request, and replay a decision. The full walkthrough with curl commands is in [api_quickstart/README.md](api_quickstart/README.md).

**Want the desktop app instead?** Download the [Windows installer (v1.0.0)](https://github.com/fikayoAy/ifayAuditDashHealth/releases/tag/v1.0.0) — launch it and everything starts automatically.

---

## Documentation

| Document | What it covers |
|----------|---------------|
| [api_quickstart/](api_quickstart/README.md) | Step-by-step first integration (curl walkthrough) |
| [desktop/](desktop/README.md) | Desktop app install, UI guide, troubleshooting |
| [desktop/API_REFERENCE.md](desktop/API_REFERENCE.md) | Complete REST API reference (51 endpoints) |
| [scripts/](scripts/README.md) | How to write a model runtime service |
| [integration_pattern/](integration_pattern/README.md) | End-to-end Python integration example |
| [ARCHITECTURE.md](ARCHITECTURE.md) | Full system architecture, data flow, security model |
| [kernel_rust/](kernel_rust/README.md) | Rust kernel internals (13 subsystems) |
| [kernel_operations/](kernel_operations/README.md) | Kernel operations model and audit chain |

---

<details>
<summary><strong>Origins: The Ifá Divination System</strong></summary>

The Ifá divination system has been practised across West Africa for centuries and carried to the Americas and the Caribbean through the African diaspora, where it continues as a living tradition in cultures such as Lukumí (Cuba), Candomblé (Brazil), and Trinidad Orisha. At its core, Ifá encodes knowledge through a complex set of binary codes known as **Odù Ifá**.

The 16 principal Odù can each be represented as **4 × 2 binary matrices**. When these matrices are subjected to **addition modulo 2** (element-wise XOR), they satisfy the mathematical axioms of a **group**:

| Property | Description |
|----------|-------------|
| **Closure** | The XOR of any two Odù produces another valid Odù in the set |
| **Associativity** | $(A \oplus B) \oplus C = A \oplus (B \oplus C)$ for all Odù |
| **Identity element** | The Odù **Èjì Ogbè** (all-ones matrix) serves as the identity: $A \oplus E = A$ |
| **Self-inverse** | Every Odù is its own inverse: $A \oplus A = E$ |
| **Commutativity** | $A \oplus B = B \oplus A$ — the group is **abelian** |

IFAY extends this algebraic foundation into a deterministic kernel runtime that governs state transitions, providing the mathematical guarantees needed for auditable AI decision systems. If every operation is algebraically well-defined (closure, associativity, invertibility), then every state transition is **deterministically replayable** — which is exactly what a clinical audit system needs.

> **Reference:** Olagunju, A. S., James, A. A., Adeyefa, E. O., & Joseph, F. L. (2023). Algebraic characterization of Ifa main divination codes. *Scientific African*, 20, e01729. [https://doi.org/10.1016/j.sciaf.2023.e01729](https://doi.org/10.1016/j.sciaf.2023.e01729)

</details>

<details>
<summary><strong>Architecture</strong></summary>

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

```mermaid
flowchart LR
    EXT["External Model Runtime"] --> SCORE["POST /score"]
    SCORE --> STORE["Audit Store"]
    STORE --> REPLAY["Replay / verify"]
    REPLAY --> UI["Desktop UI"]
```

For the full architecture breakdown, see [ARCHITECTURE.md](ARCHITECTURE.md).

</details>

<details>
<summary><strong>Build Tiers</strong></summary>

| Tier | What you get | Command |
|------|-------------|---------|
| **1 — API only** (5 min) | 51 REST endpoints on port 8090 | `cd kernel_rust && cargo run --release --bin ifay_platform` |
| **2 — Backend binary** | Standalone deployable binary | `cd kernel_rust && cargo build --release --bin ifay_platform` |
| **3 — Full desktop** | Backend + Next.js dashboard + Electron installer | See [desktop/README.md](desktop/README.md) |
| **4 — Developer build** | Adds C++ kernel FFI (requires CMake, LibTorch) | See [ARCHITECTURE.md](ARCHITECTURE.md) |

</details>

<details>
<summary><strong>Key Endpoint Groups</strong></summary>

| Group | Endpoints | Purpose |
|-------|-----------|---------|
| Health & Config | `/health`, `/config/view-mode` | Liveness, view mode toggle |
| Scoring | `/score`, `/decisions/ingest` | Run inference or ingest external results |
| Decisions | `/decisions`, `/decisions/{id}` | Browse and inspect decision records |
| Replay | `/replay/{id}`, `/replay/{id}/reasoning` | Re-execute past decisions |
| Model Management | `/models/register`, `/models`, `/models/{id}/versions` | Model registry and lifecycle |
| Audit | `/audit/{id}`, `/audit/chain` | Per-decision and hash-chained audit logs |
| Governance | `/governance/access/evaluate`, `/governance/retention` | Access policy and retention controls |
| Analytics | `/analytics/phase3`, `/analytics/phase4` | Metrics, drift detection, stress tests |

Full reference: [desktop/API_REFERENCE.md](desktop/API_REFERENCE.md) · Curl walkthrough: [api_quickstart/README.md](api_quickstart/README.md)

</details>

<details>
<summary><strong>Security</strong></summary>

Repository examples use `localhost` for sandbox simplicity. For production deployments, enforce token-based auth (JWT/OAuth2), HTTPS/TLS, per-tenant rate limiting, and CORS restrictions.

This repo includes automated security workflows:
- **Dependency review** — blocks PRs with high-severity vulnerabilities
- **CodeQL** — static analysis for Python and JS/TS
- **Trivy** — filesystem vulnerability scanning
- **Cargo audit** — Rust dependency audit against RustSec
- **Dependabot** — weekly update PRs for Cargo, npm, and GitHub Actions

See [desktop/README.md](desktop/README.md) for the full local vs. production security breakdown.

</details>

<details>
<summary><strong>Project Structure</strong></summary>

```mermaid
flowchart LR
    subgraph ROOT["ifay/"]
        direction TB

        subgraph CPP["C++ Kernel"]
            CPP1["ifay.cpp — Core state transitions & FFI"]
            CPP2["local_operations.hpp — 160+ operation types"]
        end

        subgraph RUST["kernel_rust/src/kernel/"]
            RS1["core.rs — Compiler, ABI, execution loop"]
            RS2["memory.rs — Virtual memory & temporal tiers"]
            RS3["control_plane.rs — Replay window & checkpoints"]
        end

        subgraph PLAT["kernel_rust/src/bin/ifay_platform/"]
            PL1["main.rs — Axum HTTP server & routes"]
            PL2["platform_state.rs — Scoring & audit chain"]
            DASH["Next.js Dashboard"]
        end

        subgraph DESK["desktop/"]
            DE1["main.js — Electron main process"]
            DE2["API_REFERENCE.md"]
        end

        SCRIPTS["scripts/ — Model runtime services"]
    end

    CPP -->|"FFI"| RUST
    RUST -->|"runtime"| PLAT
    PLAT -->|"staged into"| DESK
    SCRIPTS -.->|"model runtimes"| PLAT
```

</details>

---

## License

This project is licensed under the Apache License 2.0. See [LICENSE](LICENSE) for details.
