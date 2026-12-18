# R8-RC70-HF2 / AA2-S0: acquire from the shared RW_PILOT vendor archive cache.
# Since Streamline 2.7.32 binary artifacts are NOT in the git source checkout.
# Windows PowerShell 5.1 compatible; no elevation, no Git or Git LFS required.
param(
  [Parameter(Mandatory=$true)][string]$SdkRoot,
  [string]$ArchivePath = '',
  [string]$ProjectRoot = '',
  [switch]$CheckOnly
)
$ErrorActionPreference = 'Stop'
$version = '2.14.16'
$asset = 'streamline-sdk-v2.14.16.zip'
$uri = 'https://github.com/NVIDIA-RTX/Streamline/releases/download/v2.14.16/streamline-sdk-v2.14.16.zip'
# Published GitHub release asset SHA-256 (NOT a hash of the source-code ZIP).
$sha256 = '32041e51db0cab709a271b72a352281b690c2abbd669a827809401a5dd23956b'
$requiredHeaders = @('sl.h','sl_dlss.h','sl_dlss_d.h','sl_consts.h')
$requiredDlls = @('sl.interposer.dll','sl.common.dll','sl.dlss.dll','nvngx_dlss.dll','sl.dlss_d.dll','nvngx_dlssd.dll')
$sdk = [System.IO.Path]::GetFullPath($SdkRoot)
if ([string]::IsNullOrWhiteSpace($ProjectRoot)) {
  $ProjectRoot = (Split-Path -Parent $PSScriptRoot)
}
# Generic cache resolver is shared with future vendor SDK installers.
. (Join-Path $PSScriptRoot 'rw_pilot_vendor_cache.ps1')
$cache = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'RW_KERNEL_MAX\sdk_cache\streamline_2.14.16'
if ([string]::IsNullOrWhiteSpace($cache)) { throw 'RW_NV_LOCALAPPDATA_UNAVAILABLE' }

function Test-OfficialSdk([string]$candidate, [bool]$verifySignatures) {
  foreach ($name in $requiredHeaders) {
    if (-not (Test-Path -LiteralPath (Join-Path $candidate "include\$name") -PathType Leaf)) { return $false }
  }
  $bin = Join-Path $candidate 'bin\x64'
  foreach ($name in $requiredDlls) {
    $dll = Join-Path $bin $name
    if (-not (Test-Path -LiteralPath $dll -PathType Leaf)) { return $false }
    if ($verifySignatures) {
      $bytes = [System.IO.File]::ReadAllBytes($dll)
      if ($bytes.Length -lt 2 -or $bytes[0] -ne 77 -or $bytes[1] -ne 90) {
        throw "RW_NV_RELEASE_NOT_A_PE_BINARY: $name"
      }
      $signature = Get-AuthenticodeSignature -LiteralPath $dll
      if ($signature.Status -ne 'Valid' -or [string]$signature.SignerCertificate.Subject -notmatch 'NVIDIA') {
        throw "RW_NV_RELEASE_SIGNATURE_INVALID: $name ($($signature.Status))"
      }
    }
  }
  return $true
}

# Even an already-installed signed SDK must match the exact pinned archive.
# A CheckOnly path must never download or change the local installation.
$archive = Resolve-RwPilotVendorPackage -ProjectRoot $ProjectRoot -Vendor 'NVIDIA' -AssetName $asset `
  -ExpectedSha256 $sha256 -DownloadUri $uri -ArchiveOverride $ArchivePath -Offline:$CheckOnly
Add-Type -AssemblyName System.IO.Compression.FileSystem
function Test-PinnedSdk([string]$candidate) {
  if (-not (Test-OfficialSdk $candidate $true)) { return $false }
  $zip = [System.IO.Compression.ZipFile]::OpenRead($archive)
  try {
    $anchors = @($zip.Entries | Where-Object { $_.FullName -match '(^|/)bin/x64/sl\.interposer\.dll$' })
    if ($anchors.Count -ne 1) { throw 'RW_NV_PINNED_ARCHIVE_LAYOUT_INVALID' }
    $prefix = $anchors[0].FullName.Substring(0,$anchors[0].FullName.Length-'bin/x64/sl.interposer.dll'.Length)
    $files = @($zip.Entries | Where-Object {
      $_.FullName.StartsWith($prefix+'include/',[StringComparison]::Ordinal) -and $_.Name
    })
    foreach ($name in $requiredDlls) {
      $entry = $zip.GetEntry($prefix+'bin/x64/'+$name)
      if ($null -eq $entry) { throw "RW_NV_PINNED_ARCHIVE_ENTRY_MISSING: $name" }
      $files += $entry
    }
    foreach ($entry in $files) {
      $relative = $entry.FullName.Substring($prefix.Length)
      $local = Join-Path $candidate $relative
      if (-not (Test-Path -LiteralPath $local -PathType Leaf)) { return $false }
      $stream = $entry.Open()
      try { $expected = (Get-FileHash -InputStream $stream -Algorithm SHA256).Hash }
      finally { $stream.Dispose() }
      if ((Get-FileHash -LiteralPath $local -Algorithm SHA256).Hash -ne $expected) { return $false }
    }
    # Reject injected headers that could shadow official includes at compile time.
    $expectedHeaders = @($files | Where-Object { $_.FullName.StartsWith($prefix+'include/',[StringComparison]::Ordinal) })
    if (@(Get-ChildItem -LiteralPath (Join-Path $candidate 'include') -File -Recurse).Count -ne $expectedHeaders.Count) { return $false }
    return $true
  } finally { $zip.Dispose() }
}
if (Test-PinnedSdk $sdk) {
  Write-Output "[PASS] RW_NV_PINNED_RELEASE_READY; sdk=$sdk; signedDLLs=6; sha256=$sha256"
  exit 0
}
if ($CheckOnly) { throw "RW_NV_PINNED_RELEASE_MISMATCH: $sdk" }

New-Item -ItemType Directory -Force -Path $cache | Out-Null
$extract = Join-Path $cache ("extract_" + [Guid]::NewGuid().ToString('N'))
$stage = $sdk + '.stage_' + [Guid]::NewGuid().ToString('N')
$backup = ''
try {
  New-Item -ItemType Directory -Force -Path $extract | Out-Null
  Expand-Archive -LiteralPath $archive -DestinationPath $extract -Force
  # Release archive may have a single wrapper directory; locate exact bin/x64
  # and infer the SDK root rather than assuming a ZIP top-level directory.
  $matches = @(Get-ChildItem -LiteralPath $extract -Filter 'sl.interposer.dll' -Recurse -File |
    Where-Object { $_.Directory.Name -eq 'x64' -and $_.Directory.Parent.Name -eq 'bin' })
  $candidates = @()
  foreach ($match in $matches) {
    $candidate = $match.Directory.Parent.Parent.FullName
    if (Test-OfficialSdk $candidate $true) { $candidates += $candidate }
  }
  $candidates = @($candidates | Select-Object -Unique)
  if ($candidates.Count -ne 1) { throw "RW_NV_RELEASE_LAYOUT_AMBIGUOUS_OR_INCOMPLETE: candidates=$($candidates.Count)" }
  $release = $candidates[0]
  New-Item -ItemType Directory -Force -Path (Join-Path $stage 'bin\x64') | Out-Null
  Copy-Item -LiteralPath (Join-Path $release 'include') -Destination (Join-Path $stage 'include') -Recurse
  foreach ($name in $requiredDlls) {
    Copy-Item -LiteralPath (Join-Path $release "bin\x64\$name") -Destination (Join-Path $stage "bin\x64\$name")
  }
  # Keep license notices with the vendor binaries when provided by NVIDIA.
  Get-ChildItem -LiteralPath (Join-Path $release 'bin\x64') -File -Filter '*.license.txt' -ErrorAction SilentlyContinue |
    ForEach-Object { Copy-Item -LiteralPath $_.FullName -Destination (Join-Path $stage 'bin\x64') }
  if (-not (Test-PinnedSdk $stage)) { throw 'RW_NV_STAGED_RELEASE_INCOMPLETE' }
  $parent = Split-Path -Parent $sdk
  New-Item -ItemType Directory -Force -Path $parent | Out-Null
  if (Test-Path -LiteralPath $sdk) {
    # Do not silently destroy a developer's previous partial SDK checkout.
    $backup = Join-Path $cache ('previous_sdk_' + [Guid]::NewGuid().ToString('N'))
    Move-Item -LiteralPath $sdk -Destination $backup
  }
  try {
    Move-Item -LiteralPath $stage -Destination $sdk
  } catch {
    if ($backup -and -not (Test-Path -LiteralPath $sdk)) {
      Move-Item -LiteralPath $backup -Destination $sdk
    }
    throw
  }
  Write-Output "[PASS] RW08_RC70_HF1_OFFICIAL_RELEASE_INSTALLED; sdk=$sdk; signedDLLs=6; sha256=$sha256"
  if ($backup) { Write-Output "[INFO] RW_NV_PREVIOUS_SDK_BACKUP=$backup" }
} finally {
  if (Test-Path -LiteralPath $extract) { Remove-Item -LiteralPath $extract -Force -Recurse }
  if (Test-Path -LiteralPath $stage) { Remove-Item -LiteralPath $stage -Force -Recurse }
}
