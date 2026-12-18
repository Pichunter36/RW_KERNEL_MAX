# RW_PILOT SHARED_VENDOR_PACKAGE_CACHE_0.1 — reusable by sibling applications.
# Dot-source from package-specific installers. Requires Windows PowerShell 5.1+.
# Only verified archives are returned. No extraction or unsigned runtime staging here.
function Resolve-RwPilotVendorPackage {
  [CmdletBinding()]
  param(
    [Parameter(Mandatory=$true)][string]$ProjectRoot,
    [Parameter(Mandatory=$true)][string]$Vendor,
    [Parameter(Mandatory=$true)][string]$AssetName,
    [Parameter(Mandatory=$true)][string]$ExpectedSha256,
    [Parameter(Mandatory=$true)][string]$DownloadUri,
    [string]$ArchiveOverride = '',
    [string]$SeedArchive = '', # optional verified migration into shared cache
    [switch]$Offline,
    [scriptblock]$ArchiveContentVerifier # optional strict content pin for generated source ZIPs
  )
  if ($Vendor -notmatch '^[A-Za-z0-9][A-Za-z0-9_-]{0,63}$') { throw 'RW_PILOT_VENDOR_NAME_INVALID' }
  if ($AssetName -notmatch '^[A-Za-z0-9][A-Za-z0-9._-]+\.zip$' -or $AssetName.Contains('..')) { throw 'RW_PILOT_PACKAGE_NAME_INVALID' }
  $pin = $ExpectedSha256.ToLowerInvariant()
  if ($pin -notmatch '^[0-9a-f]{64}$') { throw 'RW_PILOT_PACKAGE_SHA256_PIN_INVALID' }
  if (-not $DownloadUri.StartsWith('https://',[StringComparison]::OrdinalIgnoreCase)) { throw 'RW_PILOT_PACKAGE_HTTPS_REQUIRED' }

  # A source archive may have different ZIP metadata/root names for the same pinned tree.
  # The supplied verifier must validate the entire tree; never bypass it on an exact ZIP hash.
  function Test-ArchivePin([string]$Path,[string]$ActualHash) {
    if ($null -ne $ArchiveContentVerifier) {
      $verdict = @(& $ArchiveContentVerifier $Path)
      return ($verdict.Count -eq 1 -and $verdict[0] -is [bool] -and $verdict[0])
    }
    return ($ActualHash -eq $pin)
  }

  # Resolve from the caller's project root, NOT %CD% and NOT a hardcoded drive.
  # RW_PILOT/RW_KERNEL_MAX -> RW_PILOT/NVIDIA by default.
  $project = [System.IO.Path]::GetFullPath($ProjectRoot)
  $pilotRoot = [System.IO.Path]::GetFullPath((Join-Path $project '..'))
  if (-not [string]::IsNullOrWhiteSpace($env:RW_PILOT_PACKAGE_CACHE_ROOT)) {
    $pilotRoot = [System.IO.Path]::GetFullPath($env:RW_PILOT_PACKAGE_CACHE_ROOT)
  }
  $vendorDir = Join-Path $pilotRoot $Vendor
  $sharedArchive = Join-Path $vendorDir $AssetName

  # An explicit override is intentional: if invalid, fail rather than silently
  # switching to a different artifact or overwriting user-provided files.
  if (-not [string]::IsNullOrWhiteSpace($ArchiveOverride)) {
    $archive = [System.IO.Path]::GetFullPath($ArchiveOverride)
    if (-not (Test-Path -LiteralPath $archive -PathType Leaf)) { throw "RW_PILOT_PACKAGE_OVERRIDE_NOT_FOUND: $archive" }
    $actualHash = (Get-FileHash -Algorithm SHA256 -LiteralPath $archive).Hash.ToLowerInvariant()
    if (!(Test-ArchivePin $archive $actualHash)) { throw "RW_PILOT_PACKAGE_OVERRIDE_SHA256_MISMATCH: expected=$pin; actual=$actualHash" }
    Write-Host "[PASS] RW_PILOT_VENDOR_ARCHIVE_OVERRIDE_SHA256; vendor=$Vendor; archive=$archive"
    return $archive
  }

  New-Item -ItemType Directory -Force -Path $vendorDir | Out-Null
  # One shared lock per asset across all RW_PILOT applications. Recheck after
  # acquiring: another process may have downloaded the correct release already.
  $lockPath = Join-Path $vendorDir ($AssetName + '.lock')
  $lockStream = $null
  for ($attempt=0; $attempt -lt 1200; $attempt++) {
    try {
      $lockStream = [System.IO.File]::Open($lockPath,
        [System.IO.FileMode]::OpenOrCreate,
        [System.IO.FileAccess]::ReadWrite,
        [System.IO.FileShare]::None)
      break
    } catch [System.IO.IOException] {
      if ($attempt -eq 1199) { throw "RW_PILOT_PACKAGE_LOCK_TIMEOUT: $lockPath" }
      Start-Sleep -Milliseconds 250
    }
  }
  $partial = ''
  try {
    if (Test-Path -LiteralPath $sharedArchive -PathType Leaf) {
      $actualHash = (Get-FileHash -Algorithm SHA256 -LiteralPath $sharedArchive).Hash.ToLowerInvariant()
      if (Test-ArchivePin $sharedArchive $actualHash) {
        Write-Host "[PASS] RW_PILOT_VENDOR_SHARED_CACHE_HIT; vendor=$Vendor; sha256=$actualHash; archive=$sharedArchive"
        return $sharedArchive
      }
      Write-Host "[WARN] RW_PILOT_VENDOR_SHARED_CACHE_HASH_MISMATCH; vendor=$Vendor; expected=$pin; actual=$actualHash"
    }
    # Legacy local archive migration is allowed offline; use the same lock and
    # atomic publication as a download. Never alter the seed itself.
    if (-not [string]::IsNullOrWhiteSpace($SeedArchive) -and
        (Test-Path -LiteralPath $SeedArchive -PathType Leaf)) {
      $seedHash = (Get-FileHash -Algorithm SHA256 -LiteralPath $SeedArchive).Hash.ToLowerInvariant()
      if (Test-ArchivePin $SeedArchive $seedHash) {
        $partial = Join-Path $vendorDir ('.' + $AssetName + '.' + [Guid]::NewGuid().ToString('N') + '.seed')
        Copy-Item -LiteralPath $SeedArchive -Destination $partial
        $copiedHash = (Get-FileHash -Algorithm SHA256 -LiteralPath $partial).Hash.ToLowerInvariant()
        if (!(Test-ArchivePin $partial $copiedHash)) {
          throw 'RW_PILOT_PACKAGE_SEED_CHANGED_DURING_COPY'
        }
        if (Test-Path -LiteralPath $sharedArchive -PathType Leaf) {
          [System.IO.File]::Replace($partial,$sharedArchive,$null)
        } else { [System.IO.File]::Move($partial,$sharedArchive) }
        $partial = ''
        Write-Host "[PASS] RW_PILOT_VENDOR_SHARED_CACHE_MIGRATED; vendor=$Vendor; sha256=$copiedHash; archive=$sharedArchive"
        return $sharedArchive
      }
      Write-Host "[WARN] RW_PILOT_PACKAGE_SEED_SHA256_MISMATCH; vendor=$Vendor; archive=$SeedArchive"
    }
    if ($Offline -or $env:RW_PILOT_PACKAGES_OFFLINE -eq '1') {
      throw "RW_PILOT_PACKAGE_OFFLINE_CACHE_MISS: $sharedArchive (expected SHA-256 $pin)"
    }
    $partial = Join-Path $vendorDir ('.' + $AssetName + '.' + [Guid]::NewGuid().ToString('N') + '.download')
    Write-Host "[INFO] RW_PILOT_VENDOR_DOWNLOAD; vendor=$Vendor; archive=$sharedArchive"
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
    $savedProgress = $ProgressPreference
    try {
      $ProgressPreference = 'SilentlyContinue'
      Invoke-WebRequest -Uri $DownloadUri -OutFile $partial -UseBasicParsing -MaximumRedirection 8
    } finally { $ProgressPreference = $savedProgress }
    if (-not (Test-Path -LiteralPath $partial -PathType Leaf)) { throw 'RW_PILOT_PACKAGE_DOWNLOAD_EMPTY' }
    $downloadHash = (Get-FileHash -Algorithm SHA256 -LiteralPath $partial).Hash.ToLowerInvariant()
    if (!(Test-ArchivePin $partial $downloadHash)) { throw "RW_PILOT_PACKAGE_DOWNLOAD_SHA256_MISMATCH: expected=$pin; actual=$downloadHash" }
    # Replace only after the *new* file is fully downloaded and verified.
    if (Test-Path -LiteralPath $sharedArchive -PathType Leaf) {
      [System.IO.File]::Replace($partial,$sharedArchive,$null)
    } else {
      [System.IO.File]::Move($partial,$sharedArchive)
    }
    $partial = ''
    Write-Host "[PASS] RW_PILOT_VENDOR_SHARED_CACHE_FILLED; vendor=$Vendor; sha256=$downloadHash; archive=$sharedArchive"
    return $sharedArchive
  } finally {
    if ($partial -and (Test-Path -LiteralPath $partial -PathType Leaf)) {
      Remove-Item -LiteralPath $partial -Force
    }
    if ($null -ne $lockStream) { $lockStream.Dispose() }
  }
}
