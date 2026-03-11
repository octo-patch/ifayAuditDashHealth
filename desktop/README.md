# Htas Platform — Desktop Application

> **You need this if:** you want to visually inspect every AI decision, replay exactly how it was computed, and verify the audit chain — without writing code or parsing log files.

Packaged desktop application for the Htas Clinical AI Governance & Replay Platform.

This guide covers both:
- how to operate the installed desktop app, and
- how to build it from source.

## Download (Prebuilt Installer)

For most users, install the desktop from the official GitHub release:

- [v1.0.0 Desktop Release](https://github.com/fikayoAy/ifayAuditDashHealth/releases/tag/v1.0.0)

On the release page:
1. Open **Assets**.
2. Download the Windows installer (`Htas Platform Setup 1.0.0.exe`).
3. Run the installer, launch the app, then use API calls to populate desktop records.

## OS Support

| OS | Support | Distribution |
|----|---------|--------------|
| **Windows** | Supported | Prebuilt installer available in release assets (`.exe`) |
| **macOS** | Supported (build from source) | `npm run dist:mac` (`.dmg`) |
| **Linux** | Supported (build from source) | `npm run dist:linux` (`.AppImage`) |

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

## What the Desktop Is (and Is Not)

The desktop is a **read-only audit and replay interface** over the IFAY backend datastore.

- It **does show** models, decisions, replay traces, audit chain records, and analytics views.
- It **does not submit inference directly** to model runtimes.
- API traffic to the backend is what creates records the desktop displays.

## How the Desktop Gets Triggered

After install and launch, the backend starts with the app. Any valid request to backend endpoints such as:

- `POST /models/register`
- `POST /score`
- `POST /decisions/ingest`

writes records to storage. Those records then appear in the desktop UI immediately or after a quick refresh cycle.

## Operator Flow (Step-by-Step)

1. Launch the desktop app (backend starts with it).
2. Start runtime service(s) if you are using external inference.
3. Send API requests (`/models/register`, `/score`, or `/decisions/ingest`).
4. Observe desktop pages update in sequence: **Models → Decisions → Replay → Audit**.

## Dashboard Pages

| Page | URL Route | What You See | Actions | Backend Endpoint |
|------|-----------|--------------|---------|------------------|
| **Dashboard** | `/` | Summary cards: total models, decisions, pending reviews | — | `GET /health`, `GET /decisions` |
| **Models** | `/models` | Registered models, versions, connector health | Register, rollout, version history | `GET /models`, `POST /models/register` |
| **Decisions** | `/decisions` | Decision list with scores, timestamps, model IDs | Click to expand details → artifacts, inputs, outputs | `GET /decisions`, `GET /decisions/{id}` |
| **Decision Details** | `/decisions/{id}` | Full decision payload: inputs, outputs, kernel ops, global op | Download artifacts | `GET /decisions/{id}/artifacts` |
| **Replay** | `/replay/{id}` | Deterministic replay trace: container states, temporal events | Re-inference, reasoning walkthrough | `GET /replay/{id}`, `POST /replay/{id}/reinference` |
| **Audit Export** | `/audit` | Hash-chained audit log with integrity verification | Export chain, verify hashes | `GET /audit/chain`, `GET /audit/{id}` |
| **Analytics** | `/analytics` | Drift metrics, rolling accuracy, stress indicators | Phase 3/4/6 views | `GET /analytics/phase3`, `GET /analytics/phase4` |
| **Integrations** | `/integrations` | Connector profiles, runtime templates, test results | Validate and test connectors | `GET /connectors/profiles`, `POST /connectors/test` |
| **Hidden Panels** | `/hidden-panels` | Dev/internal views toggled by view mode | Toggle view mode (dev ↔ safe) | `GET /config/view-mode` |

### Navigation Flow

```
Launch Desktop
  └── Dashboard (summary overview)
        ├── Models → register model → score → ...
        ├── Decisions → click row → Decision Details → Replay
        ├── Audit Export → verify chain integrity
        ├── Analytics → view drift / stress
        └── Hidden Panels (dev mode only)
```

## UI Screenshots

### Dashboard

![Dashboard](../ifay_platform/Dashboard.png)

### Models

![Models](../ifay_platform/models.png)

### Decisions

![Decisions](../ifay_platform/Decision.png)

### Decision Details

![Decision Details](../ifay_platform/decision-details.png)

### Replay

![Replay](../ifay_platform/replay.png)

### Audit Export

![Audit Export](../ifay_platform/aduit%20export.png)

### Hidden Panel

![Hidden Panel](../ifay_platform/hidden-panel.png)

## First 5 Minutes Verification

Use this short validation loop after launching the desktop:

1. Register one model with `POST /models/register`.
2. Submit one request with `POST /score`.
3. Open **Decisions** and confirm a new row appears.
4. Open **Replay** for that `decision_id` and confirm deterministic replay data is present.
5. Open **Audit Export / Chain** and confirm integrity/hash chain data is present.

See:
- [../api_quickstart/README.md](../api_quickstart/README.md)
- [../integration_pattern/README.md](../integration_pattern/README.md)
- [./API_REFERENCE.md](./API_REFERENCE.md)

## Prerequisites

- **Node.js** ≥ 18
- **Rust** toolchain (for building the backend)
- **npm** or **yarn**

## Build from Source (Development)

Use this section if you are developing or rebuilding the desktop binaries. If you only need to operate the installed app, use the workflow above.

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

## Troubleshooting (Desktop Not Updating)

- **App open but no new records:** verify `tenant_id` in your API calls matches what you are viewing in list/query endpoints.
- **Wrong endpoint target:** ensure calls are sent to `http://127.0.0.1:8090`.
- **Runtime offline:** verify your external runtime is reachable and that `external_endpoint` points to `/infer`.
- **Wrong `model_id`:** use the exact `model_id` returned by `/models/register`.
- **Stale UI state:** force-refresh the desktop dashboard with `Ctrl + Shift + R`.

Important: desktop updates are driven by backend API writes; no API traffic means no new rows to display.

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

## Integrity vs Confidentiality

Integrity checks and confidentiality controls are different in this platform:

- **Integrity (tamper evidence):**
  - SHA-256 is used to verify staged desktop artifacts against `integrity-manifest.json` at startup.
  - Audit events are hash-chained (`payload_hash`, `prev_hash`, `event_hash`) so post-hoc tampering is detectable.

- **Confidentiality (data secrecy):**
  - Hashing alone does **not** hide logs or payloads.
  - Core decision/audit records are persisted as JSONL for replay/audit workflows.
  - Desktop secrets in `secure_store.v1.json` use OS-backed encryption (`safeStorage`).

If you need stronger privacy in production, combine Safe view redaction, strict access controls, encrypted storage, and TLS in transit.

## Sandbox vs Production

Current examples in this repository primarily target local sandbox usage (`127.0.0.1:8090`).
For internet-facing or multi-tenant deployments, use the following production baseline.

| Area | Sandbox / Local Dev | Production Expectation |
|------|----------------------|------------------------|
| **API access control** | Open/local calls for developer speed | Enforce authentication and authorization for every sensitive endpoint (`/score`, `/models/register`, `/decisions/ingest`, audit/replay exports) |
| **Token enforcement** | Optional in local workflows | Require signed tokens (for example JWT/OAuth2) with tenant-scoped claims and expiry |
| **Rate limiting** | Typically disabled | Enable per-tenant and per-IP rate limits, burst controls, and abuse throttling |
| **Transport security** | `http://127.0.0.1` accepted locally | HTTPS-only at ingress, valid certificates, HSTS, and strict TLS policy |
| **Runtime endpoint policy** | Local HTTP to `localhost`/`127.0.0.1` allowed | External runtime calls over HTTPS, allowlisted domains, timeout/retry/circuit-breaker policy |
| **Audit durability** | File-backed local persistence | Durable, access-controlled storage with backup/retention policy and tamper-evident controls |
| **Audit hardening** | Hash chain present by default | Add immutable/WORM retention strategy, signed export artifacts, and restricted audit export permissions |
| **Observability** | Basic logs for debugging | Centralized structured logs, security monitoring, alerting, and incident response runbook |

### Production Readiness Checklist

- Put API behind an authenticated gateway or enforce auth in-platform.
- Enable per-tenant rate limiting and request quotas.
- Terminate TLS with trusted certificates and disable plaintext ingress.
- Restrict CORS/origin policy to approved desktop/web origins.
- Enforce strict tenant isolation in request validation and data queries.
- Protect audit exports with role-based access and signed provenance metadata.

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
