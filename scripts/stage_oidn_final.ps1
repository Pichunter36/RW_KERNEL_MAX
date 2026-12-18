param([Parameter(Mandatory=$true)][string]$ProjectRoot,[switch]$Offline)
$ErrorActionPreference='Stop'
$version='2.4.1'
$sha='682d94ba57525ed177d73412e0ed903f576867bd048f830a5c6f63c56b25e8b8'
$asset="oidn-$version.x64.windows.zip"
$legacyZip=Join-Path $ProjectRoot "third_party\oidn-final\$asset"
$dest=Join-Path $ProjectRoot "bin\oidn-$version"
. (Join-Path $PSScriptRoot 'rw_pilot_vendor_cache.ps1')
try {
  # A cached stage is valid only if its manifest and all staged files match.
  $stageValid=$false
  $stamp=Join-Path $dest 'rw-oidn-stage.json'
  if(Test-Path $stamp){
    try {$record=Get-Content -Raw $stamp | ConvertFrom-Json} catch {$record=$null}
    if($record.archiveSha256 -eq $sha -and $record.files.Count -gt 0 -and (Test-Path (Join-Path $dest 'OpenImageDenoise.dll'))){
      $valid=$true
      foreach($f in $record.files){if([IO.Path]::GetFileName($f.name) -ne $f.name -or $f.name -eq 'rw-oidn-stage.json'){$valid=$false;break};$p=Join-Path $dest $f.name;if(!(Test-Path $p) -or (Get-FileHash -Algorithm SHA256 $p).Hash.ToLowerInvariant() -ne $f.sha256){$valid=$false;break}}
      if(@(Get-ChildItem $dest -File | Where-Object {$_.Name -ne 'rw-oidn-stage.json'}).Count -ne $record.files.Count){$valid=$false}
      if($valid){$stageValid=$true}
    }
  }
  # Do not allow a failed refresh to leave an invalid runtime eligible for loading.
  if(!$stageValid -and (Test-Path $dest)){Remove-Item $dest -Recurse -Force}
  $zip=Resolve-RwPilotVendorPackage -ProjectRoot $ProjectRoot -Vendor 'OIDN' -AssetName $asset `
    -ExpectedSha256 $sha -DownloadUri "https://github.com/RenderKit/oidn/releases/download/v$version/$asset" `
    -SeedArchive $legacyZip -Offline:$Offline
  if($stageValid){Write-Host "[PASS] FINAL OIDN $version staged";exit 0}
  $tmp=Join-Path ([IO.Path]::GetTempPath()) ('rw-oidn-extract-'+[Guid]::NewGuid().ToString('N'))
  try {
    Expand-Archive -LiteralPath $zip -DestinationPath $tmp
    $dll=@(Get-ChildItem -Path $tmp -Recurse -File -Filter 'OpenImageDenoise.dll')
    if($dll.Count -ne 1){throw 'OIDN archive DLL layout invalid'}
    $stage="$dest.part";Remove-Item $stage -Recurse -Force -ErrorAction SilentlyContinue
    New-Item -ItemType Directory -Force $stage | Out-Null
    Get-ChildItem $dll[0].DirectoryName -File -Filter '*.dll' | Copy-Item -Destination $stage
    # Preserve notices from official SDK distribution (names may vary).
    Get-ChildItem $tmp -Recurse -File | Where-Object {$_.Name -match '^(LICENSE|NOTICE|THIRD.PARTY|COPYING)'} | ForEach-Object {Copy-Item $_.FullName -Destination $stage -Force}
    $files=@(Get-ChildItem $stage -File | ForEach-Object { @{name=$_.Name;sha256=(Get-FileHash -Algorithm SHA256 $_.FullName).Hash.ToLowerInvariant()} })
    @{archiveSha256=$sha;files=$files} | ConvertTo-Json -Depth 4 | Set-Content -Encoding UTF8 (Join-Path $stage 'rw-oidn-stage.json')
    Remove-Item $dest -Recurse -Force -ErrorAction SilentlyContinue
    Move-Item $stage $dest
  } finally {Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue}
  Write-Host "[PASS] FINAL OIDN $version staged"
} catch {Write-Warning "FINAL OIDN unavailable: $_ (RAW remains usable)";exit 1}
