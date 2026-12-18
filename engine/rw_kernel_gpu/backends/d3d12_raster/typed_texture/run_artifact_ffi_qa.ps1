param([string]$RasterDll)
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
    $oldVcvars = $env:RW_TX5B_QA_VCVARS64
    $oldDll = $env:RW_TX5B_QA_RASTER_DLL
    try {
        $env:RW_TX5B_QA_VCVARS64 = $vcvars
        $env:RW_TX5B_QA_RASTER_DLL = if ($RasterDll) { (Resolve-Path -LiteralPath $RasterDll).Path } else { $null }
        & (Join-Path $PSScriptRoot 'run_artifact_ffi_qa_x64.bat')
        if ($LASTEXITCODE -ne 0) { throw "TX.5B.1 x64 bootstrap or QA failed (exit $LASTEXITCODE)" }
        return
    } finally {
        $env:RW_TX5B_QA_VCVARS64 = $oldVcvars
        $env:RW_TX5B_QA_RASTER_DLL = $oldDll
    }
}
if (-not (Get-Command link.exe -CommandType Application -ErrorAction SilentlyContinue)) { throw 'MSVC link.exe not found' }
$previous = $env:RW_TX5B_RASTER_DLL
$previousSkip = $env:RW_BPO_SKIP_COMMON
try {
    if (-not $RasterDll) {
        $out = Join-Path $raster ('build\artifact-ffi-' + [Guid]::NewGuid().ToString('N'))
        New-Item -ItemType Directory -Force -Path $out | Out-Null
        $env:RW_BPO_SKIP_COMMON = '0'
        & (Join-Path $raster 'build_raster.bat') $out
        if ($LASTEXITCODE -ne 0) { throw 'Native raster build failed' }
        $RasterDll = Join-Path $out 'rw_kernel_gpu_raster.dll'
    }
    $env:RW_TX5B_RASTER_DLL = (Resolve-Path -LiteralPath $RasterDll).Path
    Push-Location $root
    try {
        & cargo test --locked -p rw_kernel_gpu --test compiled_texture_staging tx5b_ffi_wrapper
        if ($LASTEXITCODE -ne 0) { throw 'Rust FFI wrapper tests failed' }
        & cargo test --locked -p rw_kernel_gpu --test compiled_texture_staging tx5b_raster_dll_fenced_upload -- --ignored --nocapture
        if ($LASTEXITCODE -ne 0) { throw 'Actual raster DLL FFI gate failed' }
        & cargo test --locked -p rw_texture_compiler --test texture_compiler_service tx5b_compiler_cas_hit_native_ffi -- --ignored --nocapture
        if ($LASTEXITCODE -ne 0) { throw 'Compiler CAS HIT actual DLL gate failed' }
    } finally { Pop-Location }
    Write-Host '[PASS] TX.5B.1 raster artifact FFI QA'
} finally { $env:RW_TX5B_RASTER_DLL = $previous; $env:RW_BPO_SKIP_COMMON = $previousSkip }
