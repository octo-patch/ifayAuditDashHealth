# Rollback Runbook

## Trigger conditions
- CI smoke gate failure after merge.
- Production diagnostics indicate degraded startup or replay mismatch.
- SLO breach sustained beyond tolerated interval.

## Rollback objectives
1. Restore last known-good binary/runtime behavior.
2. Preserve event log and checkpoints for forensics.
3. Re-validate core safety and replay consistency.

## Procedure
1. Stop active kernel process.
2. Revert to previous release artifact and profile settings.
3. Keep `runtime_data` intact (do not delete event log/checkpoints unless corruption is confirmed).
4. Run diagnostics:

```powershell
cargo run -- --profile prod ops diag
cargo run -- --profile prod ops recovery
```

5. Run smoke verification:

```powershell
cargo test --lib kernel::core::tests::smoke_boot_run_checkpoint_restart_replay_verify -- --exact --test-threads=1
```

6. Resume service only after smoke + diagnostics pass.

## Forensic capture checklist
- Last aggregate and diff snapshots.
- Recent observability events.
- Host action records.
- Replay/recovery panel output.

## Common rollback classes
- ABI/runtime mismatch: rebuild `ifay_ffi`, ensure PATH resolves expected DLL.
- Policy regression: re-apply previous profile and allowlist baselines.
- Precision policy regression: lower hard limits or remove trace overrides causing overload.

## Exit criteria
- Recovery/state consistency restored.
- Alert counters stabilized under threshold.
- Incident documented with root-cause and preventive patch plan.
