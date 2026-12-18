# RC83-RT3C2B-HF6. Deploy pinned NRI v191's already-cached Agility runtime.
# No SDK sources are modified; no new D3D12 device, system install or downloads.
# Main EXE must export D3D12SDKVersion and D3D12SDKPath (per Microsoft).
[CmdletBinding()]
param(
    [Parameter(Mandatory=$true)][string]$CacheRoot,
    [Parameter(Mandatory=$true)][string]$OutputDir
)
Set-StrictMode -Version 2.0
$ErrorActionPreference = 'Stop'
try {
    $CacheRoot = [System.IO.Path]::GetFullPath($CacheRoot)
    $OutputDir = [System.IO.Path]::GetFullPath($OutputDir)
    $cache = Join-Path $CacheRoot 'cmake-build\CMakeCache.txt'
    $receipt = Join-Path $CacheRoot 'bin\rc83_rt3c1_vendor_build.json'
    if (-not (Test-Path -LiteralPath $cache)) { throw 'RC83_RT3C2B_AGILITY_CMAKE_CACHE_MISSING' }
    if (-not (Test-Path -LiteralPath $receipt)) { throw 'RC83_RT3C2B_AGILITY_VENDOR_RECEIPT_MISSING' }
    $cacheText = [System.IO.File]::ReadAllText($cache)
    if ($cacheText -notmatch '(?m)^NRI_ENABLE_AGILITY_SDK_SUPPORT:BOOL=ON\s*$') { throw 'RC83_RT3C2B_NRI_AGILITY_BUILD_MISMATCH' }
    $r = Get-Content -LiteralPath $receipt -Raw | ConvertFrom-Json
    if ($r.agilityMode -ne 'DEFAULT' -or $r.versionNri -ne '191' -or $r.versionNrd -ne '4.18.0' -or $r.build -ne 'Release') {
        throw 'RC83_RT3C2B_AGILITY_RECEIPT_INVALID'
    }
    $majorMatch = [regex]::Match($cacheText, '(?m)^NRI_AGILITY_SDK_VERSION_MAJOR:(?:STRING|UNINITIALIZED)=([0-9]+)\s*$')
    if (-not $majorMatch.Success) { throw 'RC83_RT3C2B_AGILITY_MAJOR_VERSION_MISSING' }
    $version = [int]$majorMatch.Groups[1].Value
    if ($version -lt 600 -or $version -gt 1000) { throw 'RC83_RT3C2B_AGILITY_VERSION_UNEXPECTED' }
    $vendorSources = Join-Path $CacheRoot 'fetchcontent-cache\agilitysdk-src'
    if (-not (Test-Path -LiteralPath $vendorSources)) {
        # S19D has a private binary cache but may reuse the pinned RC83 source cache.
        $legacyCache = Join-Path $env:LOCALAPPDATA 'RW_KERNEL_GPU\RC83_RT3C1_NRDNRI\fetchcontent-cache\agilitysdk-src'
        if (Test-Path -LiteralPath $legacyCache) { $vendorSources = $legacyCache }
    }
    if (-not (Test-Path -LiteralPath $vendorSources)) { throw "RC83_RT3C2B_AGILITY_SOURCE_CACHE_MISSING: $vendorSources" }
    $cores = @(Get-ChildItem -LiteralPath $vendorSources -Recurse -File -Filter 'D3D12Core.dll' -ErrorAction Stop |
        Where-Object { $_.FullName -match '[\\/]x64[\\/]' -and $_.Length -gt 1024 } |
        Sort-Object FullName)
    if ($cores.Count -ne 1) { throw "RC83_RT3C2B_AGILITY_X64_DLL_COUNT: $($cores.Count)" }
    $core = $cores[0].FullName
    $layers = Join-Path (Split-Path -Parent $core) 'd3d12SDKLayers.dll'
    if (-not (Test-Path -LiteralPath $layers)) {
        # Debug layer is optional, but never use a mismatched SDKLayers DLL.
        Write-Host '[INFO] RC83_RT3C2B_AGILITY_SDKLAYERS_ABSENT; no mixed debug layer copied'
    }
    $runtimeDir = Join-Path $OutputDir 'D3D12'
    [System.IO.Directory]::CreateDirectory($runtimeDir) | Out-Null
    $targetCore = Join-Path $runtimeDir 'D3D12Core.dll'
    [System.IO.File]::Copy($core, $targetCore, $true)
    if (Test-Path -LiteralPath $layers) {
        [System.IO.File]::Copy($layers, (Join-Path $runtimeDir 'd3d12SDKLayers.dll'), $true)
    } else {
        $oldLayers = Join-Path $runtimeDir 'd3d12SDKLayers.dll'
        if (Test-Path -LiteralPath $oldLayers) { Remove-Item -LiteralPath $oldLayers -Force }
    }
    if ((Get-FileHash -LiteralPath $core -Algorithm SHA256).Hash -ne
        (Get-FileHash -LiteralPath $targetCore -Algorithm SHA256).Hash) { throw 'RC83_RT3C2B_AGILITY_CORE_COPY_HASH_MISMATCH' }
    # All generated products live in ignored build/rt3c2b, never in source or vendor SDK.
    $headerPath = Join-Path $OutputDir 'rt3c2b_agility_version.h'
    [System.IO.File]::WriteAllText($headerPath, "#pragma once`r`n#define RW_RT3C2B_AGILITY_VERSION $($version)u`r`n", [System.Text.Encoding]::ASCII)
    Write-Host "[PASS] RC83_RT3C2B_AGILITY_RUNTIME_PREPARED sdkVersion=$version x64=1 localPath=D3D12"
    Write-Host "[INFO] RC83_RT3C2B_AGILITY_RUNTIME_SOURCE=$core"
    Write-Host "[INFO] RC83_RT3C2B_AGILITY_RUNTIME_DEST=$runtimeDir"
    exit 0
} catch {
    Write-Host "[ERROR] RC83_RT3C2B_AGILITY_RUNTIME_PREPARE_FAILED: $($_.Exception.Message)"
    exit 1
}
