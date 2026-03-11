# IFAY Kernel Runtime (Rust) — System Design and Subsystem Architecture

This document describes the **current kernel runtime design**, how subsystems connect, and what to implement next.

---

## 1) Purpose and Scope

The Rust crate `ifay_kernel` is an application-level kernel runtime that:

- Compiles high-level programs into container operation plans.
- Executes transition plans through native IFAY C++ FFI.
- Manages temporal state/history and materialized views.
- Mediates capability-gated syscalls (including Windows host interactions).
- Exposes control-plane snapshots/panels and CLI ops commands.

It is **not** a hardware/OS kernel. It is a deterministic orchestration runtime with kernel-like abstractions.

---

## 2) Top-Level Module Map

`src/kernel/mod.rs` exports these subsystems:

- `core` — runtime orchestration and execution loop.
- `compiler` — lowers `Program` to `CompiledTrace` with cached plans.
- `abi` — C ABI bridge into `ifay_ffi` native symbols.
- `memory` — virtual memory model + object model + temporal memory tiers.
- `storage` — append-only event log, checkpoints, replay/compaction.
- `views` — temporal/causal/relational materialized views.
- `numeric` — arbitrary-precision numeric engine (rational/decimal backends).
- `process` — virtual process and thread lifecycle.
- `scheduler` — priority/round-robin dispatch queue.
- `security` — capability model and syscall policy enforcement.
- `syscalls` — mediation layer and backend dispatch.
- `host` — Windows host process list/inspect/spawn/terminate with allowlists.
- `observability` — counters, events, timings.
- `control_plane` — status + panel APIs + aggregate snapshot.

### Subsystem Quick Reference

| Subsystem | One-liner | Key types |
|-----------|-----------|-----------|
| **core** | Boots kernel, runs programs, checkpoints/restarts | `KernelCore`, `KernelCoreConfig` |
| **compiler** | Converts `Program` → per-container `CompiledTrace` plans | `CompiledTrace`, `PlanOperation` |
| **abi** | FFI bridge to C++ `ifay.cpp` for container transitions | `TransitionApi`, `operation_contract_ok` |
| **memory** | Hot/warm/cold tiered event storage + virtual address space | `TemporalMemorySpace`, `VirtualMemoryManager` |
| **storage** | Append-only cold log, compaction, cursor checkpoints | `StorageEngine`, checkpoint/compaction APIs |
| **views** | Materialized projections (temporal, causal, relational) rebuilt incrementally | `ViewEngine`, `apply_event(s)` |
| **numeric** | Arbitrary-precision rational/decimal math, matrix ops | `NumericEngine`, `ExactRational`, `Decimal` |
| **process** | Virtual PID lifecycle: Ready → Running → Blocked → Exited | `ProcessManager` |
| **scheduler** | Priority + round-robin dispatch for virtual processes | `Scheduler` |
| **security** | Capability-gated policy; deny-by-default for host ops | `SecurityManager` |
| **syscalls** | Policy check → dispatch → audit; error taxonomy | `SyscallMediator` |
| **host** | Windows process interaction with allowlists and audit | `HostBackend`, policy profiles |
| **observability** | Runtime counters, timing histograms, event emission | `ObservabilityEngine` |
| **control_plane** | Aggregate status panels, diff snapshots, runbook thresholds | `ControlPlane`, panel APIs |

### Execution Flow Diagram

```
Client Request (POST /score)
  │
  ▼
PlatformState (ifay_platform)
  │  tenant isolation, model lookup, input canonicalization
  ▼
KernelCore::run_program(trace_id, program, dynamic_ctx)
  │
  ├── compiler.lower() → CompiledTrace (per-container plans)
  │     └── PlanOperation { op_code, param, container_id }
  │
  ├── ABI contract check (operation_contract_ok per op)
  │
  ├── ABI execution (ifay_ffi C++ bridge)
  │     └── container_timestep → new container states
  │
  ├── TemporalEvent emission → memory tiers (hot → warm → cold)
  │
  ├── ViewEngine::apply_events (incremental, not full rebuild)
  │
  └── Observability counters updated
  │
  ▼
PlatformState
  │  write DecisionRecord + audit chain hash
  ▼
Response { decision_id, score, trace_id, integrity }
```

> For kernel operations and audit system internals, see [kernel_operations/README.md](src/bin/ifay_platform/../../../kernel_operations/README.md) if available, or the desktop documentation at [desktop/README.md](../../desktop/README.md).

---

## 3) Runtime Dataflow (Execution Path)

### 3.1 Program Execution (`KernelCore::run_program`)

1. `compiler.lower(trace_id, program, dynamic_ctx)` produces `CompiledTrace` plans.
2. Plans are grouped by `container_id` into `ContainerPlanRequest` batches.
3. Each op contract is validated using ABI `operation_contract_ok`.
4. ABI execution path is selected via context flags:
   - normal plan execution,
   - kernel-shift execution,
   - shared-buffer plan execution.
5. Results are mapped back to plans and emitted as `TemporalEvent`s.
6. Events are recorded into temporal memory tiers + append-only cold storage.
7. **Incremental view maintenance** applies only newly produced events (no full cold replay per run).
8. Observability counters/timings are updated.

### 3.2 ABI Execution Modes

Implemented through `TransitionApi` (`abi/mod.rs`):

- Single/batch transition APIs.
- Container timestep APIs.
- Multi-op plan timestep APIs.
- Shared-buffer plan timestep API.
- Persistent native session APIs (`create/step/snapshot/destroy`).

All of these call native C exports in `ifay_ffi` (`ifay.cpp`).

---

## 4) State, History, and Views

### 4.1 Canonical State Source

The canonical runtime truth is the **event stream** (`TemporalEvent`), stored append-only in cold log.

### 4.2 Memory Tiers

`TemporalMemorySpace` (`memory.rs`) uses:

- **Hot**: bounded in-memory deque (recent events).
- **Warm**: memory-mapped binary ring-like recent store.
- **Cold**: append-only JSONL-style persistent log + checkpoints.

### 4.2.1 Virtual Address Space Backing

`VirtualMemoryManager` now uses **OS-backed anonymous memory mapping** (`memmap2::MmapMut`) as the primary backing for virtual pages, with heap fallback only if mapping fails.

- Virtual pages are still tracked by synthetic base addresses.
- Backing storage is demand-paged by the OS VM subsystem when mmap succeeds.
- Container-aware APIs map `container_id -> base_address` so container lifecycles can own virtual regions.
- Read/write methods enforce page bounds and access policy, and mmap-backed writes flush to backing map state.

### 4.3 Materialized Views

`ViewEngine` (`views.rs`) maintains:

- **Temporal view**: `BTreeMap<timestamp, events>`.
- **Causal view**: edges linking previous->current event per `(pid, container)`.
- **Relational view**: per-`view_id` map of `container -> state`.

Incremental APIs:

- `apply_event`
- `apply_events`

Full rebuild is still available for bootstrap/recovery.

---

## 5) Process/Scheduler/Security/Syscalls

### 5.1 Virtual Process Model

`ProcessManager` (`process.rs`) tracks virtual processes/threads and state transitions:

- `Ready`, `Running`, `Blocked`, `Exited`.
- Security context registration/removal on spawn/terminate.

### 5.2 Scheduler

`Scheduler` (`scheduler.rs`) supports:

- Priority dispatch.
- Round-robin requeueing.

### 5.3 Security

`SecurityManager` (`security.rs`):

- Capability-gated syscall policies.
- Deny-by-default host syscall defaults.
- Runtime toggles:
  - host readonly enable/disable,
  - host control enable/disable.

### 5.4 Syscall Mediation

`SyscallMediator` (`syscalls.rs`):

- Performs policy check first.
- Dispatches handlers/backend.
- Emits observability events.
- Error taxonomy:
  - `PermissionDenied`: blocked by policy/capability.
  - `Backend`: backend known but execution failed.
  - `Unhandled`: no handler/backend route exists.

---

## 6) Windows Host Interaction Subsystem

`host.rs` implements host interaction with guardrails:

- `host.proc.list` (readonly)
- `host.proc.inspect` (readonly)
- `host.proc.spawn` (control)
- `host.proc.terminate` (control)

Policy controls include:

- feature toggles (`enable_readonly`, `enable_control`),
- executable allowlist / prefix allowlist,
- working directory prefix allowlist,
- environment-key allowlist,
- argument and env bounds.

All actions are audit-recorded with actor, target, decision, reason, and timestamp.

---

## 7) Numeric Subsystem (Arbitrary Precision Only)

`numeric.rs` now provides AP math with two modes:

- `ExactRational` (`BigRational`) — exact algebraic arithmetic.
- `Decimal` (`BigDecimal`) — high precision decimal arithmetic.

The engine supports:

- AP matrix multiply (`matmul_high_precision`),
- AP vector dot (`vector_dot_high_precision`),
- state lift/project operations.

`KernelCoreConfig` now includes:

- `numeric_mode` (string parsed into enum),
- `numeric_precision_digits`.

Control-plane numeric panel exposes mode + precision.

---

## 8) Control Plane and CLI

### 8.1 Control Plane Panels

`control_plane.rs` provides:

- runtime health
- scheduler
- security/syscalls
- ABI execution
- compiler cache stats
- numeric panel
- recovery panel
- audit panel
- memory tiers
- virtual memory panel (mapped regions/bytes, unowned bytes, per-container mapped bytes)
- host interaction panel
- aggregate snapshot containing all panels

### 8.2 CLI (`src/main.rs`)

Commands:

- `ifay_kernel --profile <dev|analysis|backtest|prod> ops aggregate|runtime|scheduler|security|abi|compiler|numeric|recovery|audit|diff|diag`
- `ifay_kernel ops numeric panel`
- `ifay_kernel ops numeric set-trace-precision <trace_id> <precision_digits>`
- `ifay_kernel ops numeric set-op-floor <op_code> <precision_digits>`
- `ifay_kernel ops numeric set-hard-limit <hard_op_limit>`
- `ifay_kernel ops host panel`
- `ifay_kernel ops host policy readonly on|off`
- `ifay_kernel ops host policy control on|off`
- `ifay_kernel ops host allow-bin <path>`
- `ifay_kernel ops host allow-prefix <path_prefix>`
- `ifay_kernel ops host allow-workdir-prefix <path_prefix>`
- `ifay_kernel ops host allow-env-key <ENV_KEY>`
- `ifay_kernel ops host list [limit]`
- `ifay_kernel ops host inspect <pid>`
- `ifay_kernel ops host spawn <executable> [args...]`
- `ifay_kernel ops host spawn-async <executable> [args...]`
- `ifay_kernel ops host terminate <pid>`
- `ifay_kernel ops planner-panel`
- `ifay_kernel ops temporal-panel`
- `ifay_kernel ops cayley-panel`
- `ifay_kernel ops planner plan <profile_code:0..4> [base_param]`
- `ifay_kernel ops planner init-extended <profile_code> <shift_k> <depth> [base_param] [timestamp] [count] [op_stride]`
- `ifay_kernel ops temporal query <session_handle> <timestamp>`
- `ifay_kernel ops cayley generate <mode:0|1> <depth> <shift_k> [max_cells]`
- `ifay_kernel ops tensor pack <b0> <b1> <b2> <b3> <b4> <b5> <b6> <b7>`
- `ifay_kernel ops tensor unpack <packed_u8>`

### 8.3 New Syscall Contracts (Implemented)

The following kernel syscall routes are now implemented end-to-end:

- `kernel.profile.plan`
   - args: `[profile_code:u8, base_param:u8?]`
   - returns: `Vec<ProfilePlanEntry { op_code, op_param, op_active }>`
- `kernel.container.init_extended`
   - args: `[profile_code:u8, shift_k:u8?, depth:i32?, base_param:u8?, timestamp:u64?, count:usize?, op_stride:usize?]`
   - returns: `Vec<ContainerPlanRequest>` (states + prebuilt operations)
- `kernel.temporal.query`
   - args: `[session_handle:u64, query_t:u64]`
   - returns: `Vec<SessionTemporalState { state, shift_k }>`
- `kernel.cayley.generate`
   - args: `[mode:u8(0|1), depth:i32?, shift_k:u8?, max_cells:usize?]`
   - returns: `CayleyTableBuffer { rows, cols, values }`
- `kernel.tensor.pack_unpack`
   - args (pack): `["pack", [8 bits]]`
   - args (unpack): `["unpack", packed_u8]`
   - returns: `{ packed }` or `{ bits }`

Security policy defaults for these routes:

- Admin-only: `kernel.profile.plan`, `kernel.container.init_extended`, `kernel.cayley.generate`
- Process capability: `kernel.temporal.query`, `kernel.tensor.pack_unpack`

### 8.4 Feature Flags and Runtime Guardrails

`KernelCoreConfig` now includes integration flags and hard limits:

- `planner_enabled`
- `extended_init_enabled`
- `temporal_query_enabled`
- `cayley_enabled`
- `torch_odu_enabled`
- `cayley_max_cells`
- `cayley_timeout_ms`
- `workload_max_inflight`

Runtime behavior tied to these controls:

- Profile planner pre-pass can augment container operation plans before ABI execution.
- Extended initializer can bootstrap containers by `(profile, depth, shift_k, timestamp)`.
- Temporal query paths read session state at-or-before `t` without replaying full event history.
- Cayley generation is bounded by max cells and timeout, with explicit failure on over-budget runs.
- Planner execution applies profile workloads in parallel lanes with per-profile inflight budgeting.

---

## 9) Complexity Model (Current)

Let:

- `C` = number of containers,
- `L` = ops per container plan,
- `ΔE` = newly emitted events this run,
- `E` = total historical events,
- `r,k,c` = matrix multiply dimensions,
- `M(p)` = AP multiplication complexity at precision size `p`.

Current runtime behavior:

- Container execution (native): roughly `O(C * L)`.
- Session step: similar `O(C * L)`.
- View maintenance after incremental update: `O(ΔE)` per run.
- Bootstrap/recovery full rebuild: `O(E)`.
- AP numeric path: approximately `O(r * k * c * M(p))`.

---

## 10) What Changed Recently

- Added host interaction subsystem with deny-by-default policy.
- Added full host syscall mediation tests (enabled/disabled policy states).
- Standardized syscall error taxonomy (`Backend` vs `Unhandled`).
- Migrated kernel numeric implementation to arbitrary precision only.
- Switched view updates from full rebuild-per-run to incremental apply-per-run.
- Added persistent view cursor checkpoints and cursor-based startup recovery path.
- Added compaction strategy v2 (windowed + view-aware metadata) with persisted compaction metadata.
- Added AP precision policy engine with per-op/per-trace overrides and hard op limits.
- Added optimized batch incremental apply path (single-lock grouped apply).
- Added host async spawn mode with tracked lifecycle state.
- Added control-plane diff snapshots for delta export.
- Added host policy profiles (`dev`, `ci`, `prod`).
- Added runbook threshold panel for backend errors, denied syscalls, and execution latency.
- Added expanded synthetic large-stream tests for recovery and incremental view consistency.

---

## 11) Implemented Priorities (Latest)

### Priority A — correctness + scale

1. **Incremental recovery cursoring**
   - View cursor checkpoint persisted and restored at bootstrap; only tail events are replayed when cursor is available.

2. **Event compaction strategy v2**
   - Compaction windows + view-aware keys + pinned event passthrough implemented; metadata persisted in `compaction_meta.json`.

3. **AP precision policy engine**
   - Per-op floors, per-trace overrides, auto escalation, and hard op-limit guardrails implemented.

### Priority B — performance

4. **Batch incremental apply path**
   - `apply_events` now sorts/groups and applies under single lock write cycle for views and causal predecessor map.

5. **Host backend execution mode split**
   - Added async detached spawn mode plus tracked host process lifecycle and terminate hooks.

6. **Control-plane diff snapshots**
   - Added diff snapshot API with changed panel set and counter deltas from previous aggregate.

### Priority C — operability

7. **Policy profiles**
   - Added named `dev`/`ci`/`prod` host policy profiles and CLI command to apply them.

8. **Runbooks + alert thresholds**
   - Added runbook threshold control-plane panel and documented baseline thresholds.

9. **Expanded integration suites**
   - Added large synthetic stream tests for batch apply parity and cursor restore consistency.

---

## 12) Testing Status

Current verified suites include:

- Host syscall integration tests (`kernel::syscalls::tests`) for policy-gated list/inspect/spawn/terminate.
- Host policy tests (`kernel::host::tests`) for allowlist and control/readonly behavior.
- Numeric AP tests (`kernel::numeric::tests`) for exact rational and decimal modes.
- Storage v2 tests (`kernel::storage::tests`) for compaction metadata and view cursor checkpoint persistence.
- View engine scale tests (`kernel::views::tests`) for large-stream incremental/rebuild parity and cursor restore parity.
- Core recovery scale test (`kernel::core::tests`) for bootstrap consistency with persisted view cursor checkpoint.
- End-to-end smoke test (`kernel::core::tests::smoke_boot_run_checkpoint_restart_replay_verify`) covering boot -> run trace -> checkpoint -> restart -> replay/state+view verification.

---

## 17) CI and Deployment Gates

- CI workflow: `.github/workflows/kernel-rust-ci.yml`
- CI gates:
   - `cargo check`
   - `cargo test --lib -- --test-threads=1`
   - smoke test: `smoke_boot_run_checkpoint_restart_replay_verify`

One-command environment setup and validation:

- `kernel_rust/scripts/one_command_setup.ps1 -Profile <dev|analysis|backtest|prod>`

Operational docs:

- Deployment playbook: `kernel_rust/docs/DEPLOYMENT_PLAYBOOK.md`
- Rollback runbook: `kernel_rust/docs/ROLLBACK_RUNBOOK.md`

---

## 15) Runbook Threshold Baselines

- `syscalls.backend_error` alert threshold: `>= 10`
- `syscalls.denied` alert threshold: `>= 25`
- `numeric.matmul` latency alert threshold: `>= 150_000_000 ns` (150ms)

These are surfaced in the control-plane `runbook_thresholds` panel and in aggregate snapshots.

---

## 16) Capabilities, Guarantees, and Current Limits

### Capabilities

- Deterministic container-plan execution through native IFAY ABI.
- Event-sourced runtime with checkpointing, replay windows, compaction, and cursor-assisted recovery.
- Multi-perspective materialized views (temporal, causal, relational) with incremental update paths.
- Arbitrary-precision numeric execution modes (exact rational and decimal) with runtime precision policy controls.
- Policy-gated host operations on Windows with auditable action records and profile-based controls.
- Operational control-plane surfaces for aggregate state, diffs, memory metrics, and runbook thresholds.

### Guarantees

- Canonical state is the append-only event stream; views are derived and rebuildable.
- Host operations are deny-by-default and capability-enforced unless explicitly enabled by policy/profile.
- Recovery is deterministic from checkpoint + event replay inputs under consistent binaries/config.
- Numeric precision policy is bounded and enforceable (per-trace, per-op floor, hard op limit).
- Runtime observability captures counters/timings/events needed for audit and operational debugging.

### Current Limits

- Arbitrary precision is bounded by policy and implementation limits; this is not unbounded infinite precision.
- Numeric kernel currently guarantees exact/high-precision behavior for implemented rational/decimal paths; generic transcendental exactness is not a blanket claim.
- Host backend implementation is currently Windows-focused for process list/inspect/spawn/terminate flows.
- Some core parity test paths still need stabilization before treating all suites as release-gating in CI.
- The system is a kernel-runtime/orchestration substrate, not a full end-user application platform by itself.

---

## 13) Design Constraints and Guarantees

- Transition execution authority lives in native IFAY C++ via ABI bridge.
- Rust runtime enforces policy, orchestration, history, and views.
- Host operations are capability-gated and deny-by-default.
- Canonical state remains event-sourced; views are derived projections.
- Numeric computation is arbitrary-precision only in kernel numeric paths.
- Virtual memory pages are VM-backed by default (mmap), reducing heap pressure for large regions.

---

## 14) Quick Start Checklist for New Work

1. Confirm target area (`core`, `views`, `host`, `numeric`, etc.).
2. Add/extend panel visibility in control-plane for new behavior.
3. Add policy gates for any new syscall/host capability.
4. Add integration tests first for mediation/policy behavior.
5. Validate with:
   - `cargo check`
   - targeted test modules (`kernel::syscalls::tests`, `kernel::host::tests`, `kernel::numeric::tests`).

---

## 18) Start the Kernel (Windows)

Use this sequence from the workspace root (`c:\Users\ayode\ifay`) to ensure the native ABI is fresh before launching the Rust runtime.

1. Build native IFAY DLL:
   - `cmake --build build --config Release`
2. Launch kernel CLI:
   - `cd kernel_rust`
   - `cargo run -- --profile dev`

The process starts `KernelCore::bootstrap`, loads policy/profile defaults, and prints CLI usage when no `ops` subcommand is passed.

Common startup diagnostics:

- `cargo run -- --profile dev ops aggregate`
- `cargo run -- --profile dev ops planner-panel`
- `cargo run -- --profile dev ops temporal-panel`
- `cargo run -- --profile dev ops cayley-panel`

If you prefer one command, use:

- `kernel_rust/scripts/start_kernel.ps1 -Profile dev`

---

This README is intended to be the architectural source-of-truth for the Rust kernel runtime moving forward.
