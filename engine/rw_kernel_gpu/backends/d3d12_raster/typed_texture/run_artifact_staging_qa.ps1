$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '../../../../..')).Path
$build = Join-Path $PSScriptRoot 'build'
New-Item -ItemType Directory -Force -Path $build | Out-Null
$dir = Join-Path $build ('artifact-' + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $dir | Out-Null
$previous = $env:RW_TX5A_PROBE_DIR
try {
    $env:RW_TX5A_PROBE_DIR = $dir
    Push-Location $root
    try {
        & cargo test --locked -p rw_kernel_gpu --test compiled_texture_staging
        if ($LASTEXITCODE -ne 0) { throw 'TX.5A Rust artifact staging failed' }
        & cargo test --locked -p rw_texture_compiler --test texture_compiler_service tx5a_service_artifact_handoff
        if ($LASTEXITCODE -ne 0) { throw 'TX.5A compiler CAS handoff failed' }
    } finally { Pop-Location }
    & (Join-Path $PSScriptRoot 'run_typed_texture_probe.bat') --artifact $dir
    if ($LASTEXITCODE -ne 0) { throw 'TX.5A D3D12 artifact staging failed' }
    Write-Host "[PASS] TX.5A artifact staging QA; fixtures: $dir"
} finally { $env:RW_TX5A_PROBE_DIR = $previous }
