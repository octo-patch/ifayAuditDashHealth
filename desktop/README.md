# Htas Platform — Desktop Application

Packaged desktop application for the Htas Clinical AI Governance & Replay Platform.

## Architecture

```
┌──────────────────────────────────────────────┐
│               Electron Shell                  │
│  ┌─────────────────────────────────────────┐  │
│  │        Next.js Dashboard (3000)         │  │
│  │   Browser Window → localhost:3000       │  │
│  └──────────────┬──────────────────────────┘  │
│                 │ SSR fetch                    │
│  ┌──────────────▼──────────────────────────┐  │
│  │     Rust Backend — ifay_platform (8090) │  │
│  │   Scoring, Replay, Audit, Governance    │  │
│  └─────────────────────────────────────────┘  │
└──────────────────────────────────────────────┘
         │
         │  Developer REST API (port 8090)
         ▼
  ┌──────────────┐    ┌──────────────────┐
  │  EHR / PACS  │    │  Model Runtimes  │
  │  (external)  │    │  (your servers)  │
  └──────────────┘    └──────────────────┘
```

**No model runtimes are bundled.** Developers register their own inference endpoints via the Model Registry API.

## Prerequisites

- **Node.js** ≥ 18
- **Rust** toolchain (for building the backend)
- **npm** or **yarn**

## Quick Start (Development)

```bash
cd desktop

# Install Electron + dependencies
npm install

# Build the Rust backend (release)
npm run build:rust

# Build the Next.js dashboard (standalone)
npm run build:dashboard

# Stage both into desktop/staged/
npm run stage

# Launch in dev mode
npm run dev
```

## Build Distributable

```bash
# Full pipeline: build Rust + Next.js + stage + package
npm run dist

# Platform-specific:
npm run dist:win      # Windows (.exe installer)
npm run dist:mac      # macOS (.dmg)
npm run dist:linux    # Linux (.AppImage)
```

Output goes to `desktop/release/`.

## Project Structure

```
desktop/
  main.js             # Electron main process — spawns backend + dashboard
  preload.js          # Secure context bridge
  splash.html         # Startup splash screen
  package.json        # Electron + electron-builder config
  API_REFERENCE.md    # Full REST API documentation
  assets/             # App icons (ico/icns/png)
  scripts/
    stage.js          # Copies build artifacts into staged/ + writes integrity manifest
  staged/             # (generated) Backend binary + dashboard standalone
    backend/
      ifay_platform.exe
    dashboard/
      server.js
      .next/
      public/
  release/            # (generated) Distributable installers
```

## Developer API

The Rust backend exposes a full REST API on **port 8090** (configurable).

Key endpoints:
- `GET /health` — Health check
- `POST /score` — Submit inference request
- `GET /decisions?tenant_id=clinic_ai` — List decisions
- `GET /replay/{id}?tenant_id=clinic_ai` — Replay a decision
- `GET /audit/{id}?tenant_id=clinic_ai` — Audit verification
- `POST /models/register` — Register a model runtime

Example external runtime registration (arbitrary models):

```bash
curl -X POST http://127.0.0.1:8090/models/register \
  -H "Content-Type: application/json" \
  -d '{
    "tenant_id": "clinic_ai",
    "model_name": "arbitrary_model_runtime",
    "execution_mode": "external",
    "runtime_target": "fastapi_transformers",
    "external_endpoint": "http://127.0.0.1:9001/infer",
    "connector_template_id": "generic_fastapi_http",
    "connector_config": {"timeout_ms": 30000},
    "replay_policy": "replayable",
    "rollout_stage": "full_cutover"
  }'
```

Example score request (desktop reads the resulting decision/audit/replay records):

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

Alternative for externally computed outputs:

```bash
curl -X POST http://127.0.0.1:8090/decisions/ingest \
  -H "Content-Type: application/json" \
  -d '{
    "tenant_id": "clinic_ai",
    "model_id": "<model_id>",
    "inputs": {"image_path": "C:/path/to/image.png"},
    "outputs": {"top_label": "COVID-19", "predictions": {"COVID-19": 0.91}},
    "score": 0.91,
    "source_system": "external_runtime_service",
    "request_id": "req-12345"
  }'
```

See [API_REFERENCE.md](./API_REFERENCE.md) for the complete endpoint listing.

## Environment Variables

| Variable | Default | Description |
|----------|---------|-------------|
| `IFAY_PLATFORM_PORT` | `8090` | Backend API port |
| `IFAY_DASHBOARD_PORT` | `3000` | Dashboard port |
| `IFAY_PLATFORM_DATA_DIR` | `<userData>/platform_data` | Where data is stored |
| `IFAY_PLATFORM_PROFILE` | `dev` | Runtime profile |
| `IFAY_TLS_PINNED_CERT_SHA256` | unset | Comma-separated SHA-256 certificate fingerprints for strict TLS pinning in desktop runtime |

## Security Baseline (Implemented)

The desktop build now enforces concrete security controls:

1. **Runtime hardening (Electron)**
  - `nodeIntegration` is disabled.
  - `contextIsolation` and renderer `sandbox` are enabled.
  - External window creation is blocked (`setWindowOpenHandler` deny).
  - Navigation is constrained to local dashboard origin; non-local URLs open in external browser.
  - Permission prompts are denied by default via `session.defaultSession.setPermissionRequestHandler`.

2. **OS-backed secure credential storage**
  - Secrets are stored encrypted with Electron `safeStorage` under app data (`secure_store.v1.json`).
  - Preload bridge exposes:
    - `window.htas.platform.secureStore.set(key, value)`
    - `window.htas.platform.secureStore.get(key)`
    - `window.htas.platform.secureStore.delete(key)`
  - Legacy bridge alias `window.ifay` remains for compatibility.

3. **Tamper-evident startup integrity verification**
  - Staging now generates `staged/integrity-manifest.json` with SHA-256 hashes for critical backend and dashboard artifacts.
  - On boot, desktop verifies hashes before launching backend/dashboard.
  - Startup aborts if any file is missing or hash-mismatched.

4. **External endpoint transport policy (backend)**
  - External model endpoints must be valid URLs.
  - `https://` is required for non-local hosts.
  - `http://` is allowed only for `localhost` and `127.0.0.1` (local runtime testing).

## Security Notes

- Desktop is a trusted client shell, not the final trust boundary.
- Governance/compliance enforcement remains server-side in the Rust platform.
- Use signed installers for production rollout to avoid SmartScreen distrust and tamper risk.

## How It Works

1. **App launches** → Electron shows splash screen
2. **Rust backend starts** → `ifay_platform.exe` binds to port 8090
3. **Health check passes** → Backend is ready
4. **Next.js dashboard starts** → Standalone server binds to port 3000, SSR-fetches from backend
5. **Main window opens** → Points to `http://127.0.0.1:3000`
6. **Developer API available** → External tools can call port 8090 directly
7. **App closes** → Both child processes are terminated cleanly

## Kernel Operations & Audit System

The IFAY kernel uses two layers of operations that together produce a fully auditable, deterministically replayable decision record.

### Local Operations (per-container, per-step)

Local operations are fine-grained state transitions executed inside individual IFA containers during `run_program`.

| Field | Role |
|-------|------|
| `op_code` | Local operation type (transition identifier) |
| `param` | Operation parameter derived from the input digest |
| `state` / `new_state` | Container state before and after the transition |
| `shift_k` | Bit-shift factor applied during the step |
| `container_id` | Logical container being transitioned |

**Execution flow:**

1. The compiler lowers a `Program` into per-container `PlanOperation` entries.
2. Each operation passes an **ABI contract check** (`operation_contract_ok`). If any local op violates the contract, the entire program is rejected.
3. The ABI executes each container's operations via `container_timestep` (or batched variants), producing a new state.
4. Each transition is recorded as a `TemporalEvent` in the kernel's internal time-ordered temporal memory store.

### Global Operations (program-wide)

Global operations act across all containers in a single program execution, setting system-wide behavior for the entire timestep.

| Variant | Code | Purpose |
|---------|------|---------|
| `Derivative` | 0 | Differentiation / change-tracking mode |
| `Integration` | 1 | Accumulation / aggregation mode |
| `Persistence` | 2 | Durable state writes (**default**) |
| `RelationalMap` | 3 | Cross-container relational view updates |

**Execution flow:**

1. Resolved from the score request or defaults to `Persistence`.
2. Validated through the ABI's `global_operation_contract_ok`. Rejected if the op + param combination is invalid.
3. Passed as parameters to every container timestep call — the global op modulates how all local transitions behave.
4. Recorded as a `GlobalOperationInvocation` in the kernel's internal log.

### How Both Layers Feed the Audit Chain

```
Score Request
  │
  ├── Global Op resolved (e.g. Persistence = 2)
  │     └── ABI global contract check
  │
  ├── Local Ops compiled (per-container plan)
  │     ├── ABI local contract check per op
  │     ├── Container timestep execution → new states
  │     └── TemporalEvent recorded per transition
  │
  ├── DecisionRecord written to disk
  │     ├── op_code, param, state, shift_k       (local)
  │     ├── global_op, global_param               (global)
  │     └── kernel_event_count                    (total local transitions)
  │
  └── Hash-chained audit event appended
        └── SHA-256(sequence + prev_hash + payload_hash)
```

Every `DecisionRecord` captures both layers. The control plane's `replay_window(from_ts, to_ts)` can replay exactly which container transitions occurred in a given time range — this is what the `/replay/{decisionId}` endpoint exposes in the dashboard.

**Deterministic replay guarantee:** Replaying the same program with the same global op on the same container states produces the same result. The audit chain's hash linking (`GENESIS → hash_1 → hash_2 → ...`) makes any post-hoc tampering detectable.

### What the Desktop Audit Dashboard Shows

The desktop is a **read-only audit surface**. It does not perform inference or model registration — those are handled by external systems calling the kernel API directly.

| Dashboard Page | Data Source | Scope |
|----------------|-------------|-------|
| **Models** | `GET /models` | Registered models, versions, connector profiles |
| **Decisions** | `GET /decisions` | Decision records with local + global op metadata |
| **Replay** | `GET /replay/{id}` | Full temporal replay of kernel events for a decision |
| **Audit Export** | `GET /audit/chain` | Hash-chained audit log with integrity verification |
| **Analytics** | `GET /analytics/blueprint` | Aggregated operational metrics and views |
