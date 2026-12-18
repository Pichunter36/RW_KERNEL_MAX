# R8-RC70 / AA2-S0: stage only NVIDIA-signed official release DLLs.
# Assumes SDK v2.14.16 has already been acquired separately.
param(
  [Parameter(Mandatory=$true)][string]$SdkRoot,
  [Parameter(Mandatory=$true)][string]$ExeDir,
  [switch]$CheckOnly
)
$ErrorActionPreference = 'Stop'
$SdkRoot = (Resolve-Path -LiteralPath $SdkRoot).Path
$bin = Join-Path $SdkRoot 'bin\x64'
$names = @('sl.interposer.dll','sl.common.dll','sl.dlss.dll','nvngx_dlss.dll','sl.dlss_d.dll','nvngx_dlssd.dll')
if (-not (Test-Path -LiteralPath $bin -PathType Container)) { throw "RW_NV_SDK_X64_BIN_MISSING: $bin" }
$sourceFiles = @()
foreach ($name in $names) {
  $path = Join-Path $bin $name
  if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { throw "RW_NV_OFFICIAL_DLL_MISSING: $name" }
  $bytes = [System.IO.File]::ReadAllBytes($path)
  if ($bytes.Length -lt 2 -or $bytes[0] -ne 77 -or $bytes[1] -ne 90) {
    throw "RW_NV_DLL_NOT_A_PE_BINARY_OR_LFS_POINTER: $name"
  }
  $signature = Get-AuthenticodeSignature -LiteralPath $path
  if ($signature.Status -ne 'Valid' -or [string]$signature.SignerCertificate.Subject -notmatch 'NVIDIA') {
    throw "RW_NV_DLL_SIGNATURE_INVALID: $name ($($signature.Status))"
  }
  $sourceFiles += @{ Source=$path; Name=$name; Digest=(Get-FileHash -Algorithm SHA256 -LiteralPath $path).Hash }
}
$target = Join-Path $ExeDir 'streamline'
if (-not $CheckOnly) { New-Item -ItemType Directory -Force -Path $target | Out-Null }
foreach ($entry in $sourceFiles) {
  $dest = Join-Path $target $entry.Name
  if (-not $CheckOnly) { Copy-Item -LiteralPath $entry.Source -Destination $dest -Force }
  if (-not (Test-Path -LiteralPath $dest -PathType Leaf)) { throw "RW_NV_STAGE_DLL_MISSING: $($entry.Name)" }
  if ((Get-FileHash -Algorithm SHA256 -LiteralPath $dest).Hash -ne $entry.Digest) {
    throw "RW_NV_STAGE_SHA256_MISMATCH: $($entry.Name)"
  }
}
Write-Output '[PASS] RW08_RC70_NVIDIA_OFFICIAL_SIGNED_RUNTIME_STAGED; DLLs=6; SDK=2.14.16'
