param(
    [ValidateSet('dev','analysis','backtest','prod')]
    [string]$Profile = 'dev'
)

$ErrorActionPreference = 'Stop'

Write-Host "[1/5] Configure and build native ABI (ifay_ffi)" -ForegroundColor Cyan
Push-Location ..
cmake -S . -B build -DCMAKE_BUILD_TYPE=Release
cmake --build build --config Release --target ifay_ffi
Pop-Location

Write-Host "[2/5] Rust compile check" -ForegroundColor Cyan
cargo check

Write-Host "[3/5] Rust tests" -ForegroundColor Cyan
$env:PATH = "C:\libtorch\libtorch\lib;$(Resolve-Path ..\build\Release);" + $env:PATH
cargo test --lib -- --test-threads=1

Write-Host "[4/5] Kernel startup diagnostics" -ForegroundColor Cyan
cargo run -- --profile $Profile ops diag

Write-Host "[5/5] End-to-end smoke test" -ForegroundColor Cyan
cargo test --lib kernel::core::tests::smoke_boot_run_checkpoint_restart_replay_verify -- --exact --test-threads=1

Write-Host "Kernel setup and validation complete for profile '$Profile'." -ForegroundColor Green
