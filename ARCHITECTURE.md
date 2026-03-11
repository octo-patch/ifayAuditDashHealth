# IFAY Architecture

This document describes the system architecture for technical reviewers and contributors. It covers how the major components connect, how data flows through the system, and where trust boundaries exist.

---

## System Context

```
┌─────────────────────────────────────────────────────────────────────┐
│                        Deployment Host (Windows)                     │
│                                                                      │
│  ┌──────────────────────────────────────────────────────────────┐    │
│  │                    Electron Desktop Shell                     │    │
│  │                                                               │    │
│  │  ┌─────────────────────┐    ┌────────────────────────────┐   │    │
│  │  │  Next.js Dashboard  │    │  Rust Backend               │   │    │
│  │  │  (port 3000)        │───►│  ifay_platform (port 8090)  │   │    │
│  │  │  SSR + React UI     │    │  Axum HTTP server            │   │    │
│  │  └─────────────────────┘    └──────────┬─────────────────┘   │    │
│  └──────────────────────────────────────────┼───────────────────┘    │
│                                              │                        │
│  ┌───────────────────────────────────────────┼───────────────────┐   │
│  │  ifay_kernel (Rust crate, linked)         │                    │   │
│  │  ┌──────────┐  ┌──────────┐  ┌──────────┐│                    │   │
│  │  │ compiler │  │  memory  │  │  views   ││                    │   │
│  │  │          │  │ (tiered) │  │(temporal,││                    │   │
│  │  │ Program  │  │ hot/warm │  │ causal,  ││                    │   │
│  │  │    →     │  │ /cold    │  │relational││                    │   │
│  │  │ Compiled │  └──────────┘  └──────────┘│                    │   │
│  │  │  Trace   │                             │                    │   │
│  │  └────┬─────┘                             │                    │   │
│  │       │                                   │                    │   │
│  │  ┌────▼─────────────────────────────┐     │                    │   │
│  │  │  ABI bridge (ifay_ffi)           │     │                    │   │
│  │  │  → C++ ifay.cpp native           │     │                    │   │
│  │  │    container state transitions   │     │                    │   │
│  │  └──────────────────────────────────┘     │                    │   │
│  └───────────────────────────────────────────┘                    │   │
└───────────────────────────────────────────────────────────────────────┘
         │                            │
         │ REST API (port 8090)       │ HTTP POST to external_endpoint
         ▼                            ▼
┌──────────────┐              ┌──────────────────┐
│  EHR / PACS  │              │  Model Runtimes  │
│  (external)  │              │  (your servers)  │
│              │              │  port 9001/9002   │
└──────────────┘              └──────────────────┘
```

---

## Component Diagram

| Component | Language | Role | Key files |
|-----------|----------|------|-----------|
| **Electron Shell** | JS | Spawns backend + dashboard, manages lifecycle, secure IPC | `desktop/main.js`, `desktop/preload.js` |
| **Next.js Dashboard** | TypeScript/React | Read-only UI for decisions, replay, audit, analytics | `kernel_rust/src/bin/ifay_platform/free-nextjs-admin-dashboard-main/` |
| **ifay_platform** | Rust | HTTP server, model registry, scoring orchestration, audit chain | `kernel_rust/src/bin/ifay_platform/main.rs`, `platform_state.rs`, `storage.rs`, `hashing.rs` |
| **ifay_kernel** | Rust | Deterministic runtime: compiler, memory tiers, views, scheduler, security | `kernel_rust/src/kernel/` (14 subsystems) |
| **ifay_ffi** | C++ | Native ABI for container state transitions | `ifay.cpp`, `local_operations.hpp` |
| **Runtime Services** | Python (reference) | External model inference (user-provided) | `scripts/torchxrayvision_runtime_service.py`, `scripts/clinicalbert_runtime_service.py` |

---

## Request Lifecycle

### Scoring Flow (POST /score)

```
1. Client sends POST /score { tenant_id, model_id, inputs }
   │
2. PlatformState validates tenant_id and looks up model record
   │  ├── Verify model exists in registry
   │  └── Verify model integrity (re-hash snapshot if internal)
   │
3. Canonicalize inputs → compute request_hash = SHA-256(tenant + model + inputs + trace)
   │
4. Route by execution_mode:
   │  ├── external → ExternalHttpRuntimeAdapter POST to external_endpoint
   │  │              (timeout/retry/circuit-breaker)
   │  └── internal → run through ifay_kernel directly
   │
5. KernelCore::run_program(trace_id, program, dynamic_ctx)
   │  ├── compiler.lower() → CompiledTrace (per-container plans)
   │  ├── ABI contract check per operation
   │  ├── ABI execution → container state transitions (C++ FFI)
   │  ├── TemporalEvent emission → memory tiers (hot → warm → cold)
   │  └── ViewEngine::apply_events (incremental)
   │
6. Write DecisionRecord to tenants/<tenant_id>/decisions.jsonl
   │
7. Append audit event to audit_chain.jsonl
   │  ├── payload_hash = SHA-256(canonical decision JSON)
   │  ├── prev_hash = last chain entry (or GENESIS)
   │  └── event_hash = SHA-256(sequence || prev_hash || payload_hash)
   │
8. Return { decision_id, score, trace_id, integrity }
```

### Replay Flow (GET /replay/{id})

```
1. Load DecisionRecord from decisions.jsonl
2. KernelCore::control_plane().replay_window(from_ts, to_ts)
3. Return temporal events, container states, kernel operations
   └── Deterministic: same inputs → same outputs (verifiable)
```

---

## Storage Model

All data is tenant-scoped under `runtime_data/platform/tenants/<tenant_id>/`:

```
tenants/
  clinic_ai/
    model_registry.jsonl       ← registered models + connector config
    decisions.jsonl             ← every decision record
    audit_chain.jsonl           ← hash-linked audit events
    outcomes.jsonl              ← clinical outcomes
    interventions.jsonl         ← clinician interventions
    metric_snapshots.jsonl      ← computed metrics
    phase3_analytics.jsonl      ← rolling analytics
    phase4_operational.jsonl    ← operational analytics
    governance_retention.jsonl  ← retention policies
    phase6_stress.jsonl         ← stress test results
    connector_profiles.jsonl    ← connector validation/test results
    reasoning_pipelines.jsonl   ← reasoning pipeline definitions
    models/                     ← immutable model snapshots (<hash>.bin)
    decision_artifacts/         ← per-decision artifact files
    kernel_runtime/             ← KernelCore temporal events, cold log
```

**Storage properties:**
- Append-only JSONL (no in-place updates)
- SHA-256 integrity hashes on every record
- Hash-chained audit log (tamper-evident)
- Tenant isolation enforced: `sanitize_tenant_id` rejects invalid characters, paths are constructed from validated IDs only

---

## Security Model

### Trust Boundaries

```
┌─ Trust boundary 1: Electron shell ─────────────────────────┐
│  nodeIntegration=off, contextIsolation=on, sandbox=on       │
│  Navigation locked to localhost origins                      │
│  Permission prompts denied by default                        │
│                                                              │
│  ┌─ Trust boundary 2: Rust backend ──────────────────────┐  │
│  │  All writes go through PlatformState                   │  │
│  │  Tenant isolation on every request                     │  │
│  │  Audit chain integrity verified on reads               │  │
│  │                                                        │  │
│  │  ┌─ Trust boundary 3: Kernel ABI ─────────────────┐   │  │
│  │  │  Operation contract checks before execution     │   │  │
│  │  │  Capability-gated syscalls (deny-by-default)    │   │  │
│  │  │  Host interaction allowlists                    │   │  │
│  │  └────────────────────────────────────────────────┘   │  │
│  └───────────────────────────────────────────────────────┘  │
└─────────────────────────────────────────────────────────────┘
        │
        │ External endpoints: HTTPS required for non-localhost
        ▼
  Model Runtimes (untrusted, user-provided)
```

### Key Controls

| Area | Control |
|------|---------|
| Electron | Context isolation, no third-party navigation, permission deny |
| API | Tenant ID validation, scoped queries, rate limiting (production) |
| Storage | Append-only, SHA-256 integrity, hash-chained audit |
| Kernel | Operation contract checks, capability-gated syscalls, deny-by-default host policy |
| Transport | HTTPS required for non-local external endpoints |
| Desktop secrets | OS `safeStorage` encryption (`secure_store.v1.json`) |
| Startup | Integrity manifest hash verification before launch |

---

## Deployment Topology

### Local / Sandbox (Default)

```
Single machine:
  Electron → spawns Rust backend (8090) + Next.js (3000)
  Model runtimes on localhost (9001, 9002, ...)
  All traffic over http://127.0.0.1
```

### Production (Target)

```
                    ┌── Auth Gateway (JWT/OAuth2) ──┐
                    │                                │
  EHR / PACS ──────┤                                ├──► Rust Backend (TLS)
                    │   Rate limiting, CORS          │        │
  Dashboards ──────┤   Tenant validation             │        ├── Storage (durable, access-controlled)
                    └────────────────────────────────┘        ├── Audit (WORM retention)
                                                               └── Model Runtimes (HTTPS, allowlisted)
```

Production requirements are documented in [desktop/README.md](desktop/README.md#sandbox-vs-production).

---

## Related Documentation

| Document | Scope |
|----------|-------|
| [README.md](README.md) | Project overview, quick start, build tiers |
| [desktop/README.md](desktop/README.md) | Desktop app operation + build + security baseline |
| [desktop/API_REFERENCE.md](desktop/API_REFERENCE.md) | Complete REST API endpoint reference |
| [kernel_rust/README.md](kernel_rust/README.md) | Kernel runtime subsystem architecture |
| [kernel_rust/src/bin/ifay_platform/README.md](kernel_rust/src/bin/ifay_platform/README.md) | Platform internals, data model, scoring flow |
| [api_quickstart/README.md](api_quickstart/README.md) | Step-by-step curl validation flow |
| [scripts/README.md](scripts/README.md) | Runtime service contract + reference implementations |
| [integration_pattern/README.md](integration_pattern/README.md) | Python integration example |
