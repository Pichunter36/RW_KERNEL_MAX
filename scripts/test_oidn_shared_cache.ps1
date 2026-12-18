# Offline-only fixture; no vendor binaries or network required. Run with Windows PowerShell 5.1+.
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot 'rw_pilot_vendor_cache.ps1')
$root=Join-Path ([IO.Path]::GetTempPath()) ('rw-oidn-cache-qa-'+[Guid]::NewGuid().ToString('N'))
$oldRoot=$env:RW_PILOT_PACKAGE_CACHE_ROOT
$oldOffline=$env:RW_PILOT_PACKAGES_OFFLINE
try {
  $env:RW_PILOT_PACKAGE_CACHE_ROOT=Join-Path $root 'shared'
  $env:RW_PILOT_PACKAGES_OFFLINE='1'
  $a=Join-Path $root 'rc-a';$b=Join-Path $root 'rc-b'
  New-Item -ItemType Directory -Force $a,$b | Out-Null
  $seed=Join-Path $a 'legacy.zip';[IO.File]::WriteAllBytes($seed,[byte[]](1,2,3,4,5))
  $pin=(Get-FileHash -LiteralPath $seed -Algorithm SHA256).Hash.ToLowerInvariant()
  $argsCommon=@{Vendor='OIDN';AssetName='oidn-fixture.zip';ExpectedSha256=$pin;DownloadUri='https://example.invalid/never-download';Offline=$true}
  $shared=Resolve-RwPilotVendorPackage @argsCommon -ProjectRoot $a -SeedArchive $seed
  $expected=Join-Path $env:RW_PILOT_PACKAGE_CACHE_ROOT 'OIDN\oidn-fixture.zip'
  if($shared -ne $expected -or !(Test-Path -LiteralPath $seed)){throw 'migration failed'}
  Remove-Item -LiteralPath $a -Recurse -Force
  if((Resolve-RwPilotVendorPackage @argsCommon -ProjectRoot $b) -ne $expected){throw 'clean unpack cache hit failed'}
  [IO.File]::WriteAllBytes($shared,[byte[]](9,9,9))
  $bad=Join-Path $b 'bad.zip';[IO.File]::WriteAllBytes($bad,[byte[]](8,8))
  $rejected=$false
  try { Resolve-RwPilotVendorPackage @argsCommon -ProjectRoot $b -SeedArchive $bad | Out-Null }
  catch {if($_.Exception.Message -notmatch 'OFFLINE_CACHE_MISS'){throw};$rejected=$true}
  if(!$rejected){throw 'corrupt cache accepted'}
  [IO.File]::WriteAllBytes($bad,[byte[]](1,2,3,4,5))
  if((Resolve-RwPilotVendorPackage @argsCommon -ProjectRoot $b -SeedArchive $bad) -ne $expected){throw 'offline repair failed'}
  if((Get-FileHash -LiteralPath $expected -Algorithm SHA256).Hash.ToLowerInvariant() -ne $pin){throw 'repair digest mismatch'}
  Write-Host '[PASS] OIDN shared cache migration / clean unpack / offline reject / offline repair'
} finally {
  $env:RW_PILOT_PACKAGE_CACHE_ROOT=$oldRoot;$env:RW_PILOT_PACKAGES_OFFLINE=$oldOffline
  Remove-Item -LiteralPath $root -Recurse -Force -ErrorAction SilentlyContinue
}
