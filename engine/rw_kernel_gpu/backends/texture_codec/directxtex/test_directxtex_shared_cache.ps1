# Offline Windows QA. Provide the original main ZIP or exact pinned commit ZIP.
param([Parameter(Mandatory=$true)][string]$SeedArchive)
$ErrorActionPreference='Stop'
$seed=(Resolve-Path -LiteralPath $SeedArchive).Path
. (Join-Path $PSScriptRoot 'resolve_directxtex_source.ps1')
$root=(Resolve-Path (Join-Path $PSScriptRoot '../../../../..')).Path
$tmp=Join-Path ([IO.Path]::GetTempPath()) ('rw-dxt-cache-qa-'+[Guid]::NewGuid().ToString('N'))
$oldRoot=$env:RW_PILOT_PACKAGE_CACHE_ROOT;$oldOffline=$env:RW_PILOT_PACKAGES_OFFLINE
try {
    $env:RW_PILOT_PACKAGE_CACHE_ROOT=$tmp;$env:RW_PILOT_PACKAGES_OFFLINE='1'
    $source=Resolve-RwDirectXTexSource -ProjectRoot $root -SeedArchive $seed -Offline
    $cacheZip=@(Get-ChildItem -LiteralPath (Join-Path $tmp 'DirectXTex') -Filter '*.zip' -File)
    if($cacheZip.Count -ne 1){throw 'Expected one migrated archive'}
    $zipPath=$cacheZip[0].FullName
    Remove-Item -LiteralPath $zipPath -Force
    # No source archive and no network: valid extracted source must be reusable.
    if((Resolve-RwDirectXTexSource -ProjectRoot $root -Offline) -ne $source){throw 'Source folder cache hit failed'}
    Add-Content -LiteralPath (Join-Path $source 'CMakeLists.txt') -Value '# deliberate QA corruption'
    $rejected=$false
    try {Resolve-RwDirectXTexSource -ProjectRoot $root -Offline | Out-Null} catch {
        if($_.Exception.Message -notmatch 'OFFLINE_CACHE_MISS'){throw};$rejected=$true
    }
    if(!$rejected){throw 'Corrupt source accepted offline'}
    if((Resolve-RwDirectXTexSource -ProjectRoot $root -SeedArchive $seed -Offline) -ne $source){throw 'Repair failed'}
    if(!(Test-Path -LiteralPath (Join-Path $source 'LICENSE') -PathType Leaf)){throw 'License missing'}
    Write-Host '[PASS] DirectXTex shared cache seed / folder-only offline hit / corruption rejection / repair'
} finally {
    $env:RW_PILOT_PACKAGE_CACHE_ROOT=$oldRoot;$env:RW_PILOT_PACKAGES_OFFLINE=$oldOffline
    Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue
}
