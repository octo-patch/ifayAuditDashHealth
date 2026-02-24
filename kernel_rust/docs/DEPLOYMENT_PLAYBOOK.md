# Kernel Runtime Deployment Playbook

## Goal
Run a repeatable deployment with profile-based defaults and a built-in smoke gate.

## Preconditions
- Windows host with CMake + Rust toolchain.
- Native ABI build dependencies installed.
- `ifay_ffi` build target available from workspace root CMake project.

## One-command setup
From `kernel_rust` directory:

```powershell
./scripts/one_command_setup.ps1 -Profile prod
```

Supported profiles:
- `dev`
- `analysis`
- `backtest`
- `prod`

Profiles configure runtime defaults (trace cache, compaction windows, runbook thresholds, precision baseline).

## Runtime startup

```powershell
cargo run -- --profile prod ops aggregate
```

## Mandatory post-deploy checks
1. `cargo run -- --profile prod ops diag`
2. `cargo run -- --profile prod ops recovery`
3. `cargo run -- --profile prod ops numeric panel`
4. Confirm `host backend probe` diagnostic status is expected.

## SLO and tuning loop
- Track:
  - `syscalls.backend_error`
  - `syscalls.denied`
  - `numeric.matmul` latency
- If latency breaches repeatedly:
  - increase compaction window (`compact-v2` policy)
  - tune precision per trace/op before raising global limits
- If denied spikes:
  - review policy profiles and allowlists, do not bypass controls blindly.

## CI gate expectations
- `cargo check`
- full `cargo test --lib`
- smoke `smoke_boot_run_checkpoint_restart_replay_verify`

Deployment is accepted only when all gates pass.
