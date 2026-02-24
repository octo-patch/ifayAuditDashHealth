[CmdletBinding(PositionalBinding = $false)]
param(
    [ValidateSet('dev', 'analysis', 'backtest', 'prod')]
    [string]$Profile = 'dev',

    [ValidateSet('Debug', 'Release')]
    [string]$NativeConfig = 'Release',

    [switch]$SkipNativeBuild,

    [Parameter(ValueFromRemainingArguments = $true)]
    [string[]]$KernelArgs
)

$ErrorActionPreference = 'Stop'

$scriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$kernelDir = Resolve-Path (Join-Path $scriptDir '..')
$repoRoot = Resolve-Path (Join-Path $kernelDir '..')
$cmakeBuildDir = Join-Path $repoRoot 'build'

if (-not (Test-Path $cmakeBuildDir)) {
    throw "CMake build directory not found: $cmakeBuildDir"
}

Push-Location $repoRoot
try {
    if (-not $SkipNativeBuild) {
        Write-Host "Building native IFAY library ($NativeConfig)..."
        cmake --build $cmakeBuildDir --config $NativeConfig
        if ($LASTEXITCODE -ne 0) {
            throw "Native build failed with exit code $LASTEXITCODE"
        }
    }

    Push-Location $kernelDir
    try {
        $args = @('run', '--', '--profile', $Profile)
        if ($KernelArgs -and $KernelArgs.Count -gt 0) {
            $args += $KernelArgs
        }

        Write-Host "Starting kernel: cargo $($args -join ' ')"
        cargo @args
        if ($LASTEXITCODE -ne 0) {
            throw "Kernel launch failed with exit code $LASTEXITCODE"
        }
    }
    finally {
        Pop-Location
    }
}
finally {
    Pop-Location
}
