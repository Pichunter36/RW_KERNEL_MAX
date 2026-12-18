param([string]$HostDll)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '../../../../..')).Path
$raster = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
# Keep the entire build and Cargo test sequence in one x64 developer environment.
if ($env:VSCMD_ARG_TGT_ARCH -and $env:VSCMD_ARG_TGT_ARCH -ne 'x64') { throw 'x64 MSVC required; open ordinary PowerShell or an x64 developer shell' }
if (-not (Get-Command cl.exe -CommandType Application -ErrorAction SilentlyContinue)) {
    $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
    if (-not (Test-Path -LiteralPath $vswhere -PathType Leaf)) { throw 'vswhere.exe not found; install MSVC x64 Build Tools' }
    $vsroots = @(& $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath)
    if ($LASTEXITCODE -ne 0 -or $vsroots.Count -ne 1 -or -not $vsroots[0]) { throw 'MSVC x64 Build Tools not found' }
    $vcvars = Join-Path $vsroots[0] 'VC\Auxiliary\Build\vcvars64.bat'
    if (-not (Test-Path -LiteralPath $vcvars -PathType Leaf)) { throw 'vcvars64.bat not found' }
    $oldVcvars = $env:RW_TX5B2_QA_VCVARS64
    $oldDll = $env:RW_TX5B2_QA_HOST_DLL
    try {
        $env:RW_TX5B2_QA_VCVARS64 = $vcvars
        $env:RW_TX5B2_QA_HOST_DLL = if ($HostDll) { (Resolve-Path -LiteralPath $HostDll).Path } else { $null }
        & (Join-Path $PSScriptRoot 'run_typed_preview_qa_x64.bat')
        if ($LASTEXITCODE -ne 0) { throw "TX.5B.2a x64 bootstrap or QA failed (exit $LASTEXITCODE)" }
        return
    } finally {
        $env:RW_TX5B2_QA_VCVARS64 = $oldVcvars
        $env:RW_TX5B2_QA_HOST_DLL = $oldDll
    }
}
if (-not (Get-Command link.exe -CommandType Application -ErrorAction SilentlyContinue)) { throw 'MSVC link.exe not found' }
$previous = $env:RW_TX5B2_HOST_DLL
$previousSkip = $env:RW_BPO_SKIP_COMMON
try {
    if (-not $HostDll) {
        $hostDir = Join-Path $root 'engine/rw_kernel_gpu/adapters/raster_dcomp'
        $out = Join-Path $hostDir ('build\typed-preview-' + [Guid]::NewGuid().ToString('N'))
        New-Item -ItemType Directory -Force -Path $out | Out-Null
        $env:RW_BPO_SKIP_COMMON = '0'
        & (Join-Path $hostDir 'build_host.bat') $out
        if ($LASTEXITCODE -ne 0) { throw 'Native preview host build failed' }
        $HostDll = Join-Path $out 'rw08_viewport_host.dll'
    }
    $env:RW_TX5B2_HOST_DLL = (Resolve-Path -LiteralPath $HostDll).Path
    $rasterDll = Join-Path (Split-Path -Parent $env:RW_TX5B2_HOST_DLL) 'rw_kernel_gpu_raster.dll'
    & (Join-Path $PSScriptRoot 'run_artifact_ffi_qa.ps1') -RasterDll $rasterDll
    Push-Location $root
    try {
        & cargo test --locked -p rw_texture_compiler --test texture_compiler_service tx5b2_preview_stage_admission
        if ($LASTEXITCODE -ne 0) { throw 'Rust typed preview admission failed' }
        & cargo test --locked -p rw_texture_compiler --test texture_compiler_service tx5b2_actual_typed_preview -- --ignored --nocapture
        if ($LASTEXITCODE -ne 0) { throw 'Actual native typed preview gate failed' }
    } finally { Pop-Location }
    Write-Host '[PASS] TX.5B.2a typed preview QA'
} finally { $env:RW_TX5B2_HOST_DLL = $previous; $env:RW_BPO_SKIP_COMMON = $previousSkip }
