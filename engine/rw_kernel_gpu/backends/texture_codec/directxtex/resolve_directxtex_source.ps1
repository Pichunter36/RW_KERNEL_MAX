# Shared RW_PILOT cache; no dependency bytes inside FULL SOURCE.
# Windows PowerShell 5.1+, called from run_bc7_external_qa.ps1.
function Resolve-RwDirectXTexSource {
    param([Parameter(Mandatory=$true)][string]$ProjectRoot,[string]$SeedArchive='',[switch]$Offline)
    $codecRoot=$PSScriptRoot
    $commit='a8e5dbf42909aeeb9fcf9c2ae399ae3c06737379'
    $asset="DirectXTex-$commit.zip"
    $suppliedZipSha='d2058780b3df18991bd17cfcee56f2d19afbe2b8940a6062e1d2eaaa3554b37a'
    $cacheRoot=[IO.Path]::GetFullPath((Join-Path $ProjectRoot '..'))
    if($env:RW_PILOT_PACKAGE_CACHE_ROOT){$cacheRoot=[IO.Path]::GetFullPath($env:RW_PILOT_PACKAGE_CACHE_ROOT)}
    $vendor=Join-Path $cacheRoot 'DirectXTex'
    $source=Join-Path $vendor "source-$commit"
    . (Join-Path $ProjectRoot 'scripts/rw_pilot_vendor_cache.ps1')
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $manifest=[Collections.Generic.Dictionary[string,string]]::new([StringComparer]::Ordinal)
    foreach($line in Get-Content -LiteralPath (Join-Path $codecRoot 'directxtex_source.sha256')) {
        if($line -cnotmatch '^([0-9a-f]{64})  ([A-Za-z0-9_./+-]+)$'){throw 'Invalid DirectXTex source manifest'}
        $hash=$Matches[1];$relative=$Matches[2]
        if($relative.StartsWith('/') -or $relative -match '(^|/)\.\.?(/|$)'){throw 'Invalid DirectXTex source path'}
        $manifest.Add($relative,$hash)
    }
    if($manifest.Count -ne 217){throw 'Invalid DirectXTex source manifest count'}
    function Read-PinnedZip([string]$Archive,[string]$Destination='') {
        # A commit ZIP and main ZIP may differ in wrapper/metadata, not file content.
        # Only known manifest paths are ever written; no blind Expand-Archive.
        $zip=[IO.Compression.ZipFile]::OpenRead($Archive)
        try {
            $seen=[Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
            $prefix='';$total=[long]0
            foreach($entry in $zip.Entries) {
                $name=$entry.FullName
                if($name -cnotmatch '^([A-Za-z0-9_.+-]+)/(.*)$'){throw 'Invalid DirectXTex ZIP path'}
                $wrapper=$Matches[1];$relative=$Matches[2]
                if($wrapper -eq '.' -or $wrapper -eq '..'){throw 'Invalid DirectXTex ZIP wrapper'}
                if(!$prefix){$prefix=$wrapper}
                if($prefix -cne $wrapper -or $relative -match '(^|/)\.\.?(/|$)' -or $relative -match '[\\:]' -or $relative.StartsWith('/')){throw 'Invalid DirectXTex ZIP tree'}
                if(!$entry.Name){continue}
                if(!$manifest.ContainsKey($relative) -or !$seen.Add($relative)){throw "Unexpected/duplicate DirectXTex ZIP entry: $relative"}
                $total+=$entry.Length
                if($entry.Length -gt 64MB -or $total -gt 128MB){throw 'DirectXTex ZIP size limit'}
                $stream=$entry.Open()
                try {$actual=(Get-FileHash -InputStream $stream -Algorithm SHA256).Hash.ToLowerInvariant()} finally {$stream.Dispose()}
                if($actual -cne $manifest[$relative]){throw "DirectXTex ZIP hash mismatch: $relative"}
                if($Destination){
                    $out=Join-Path $Destination $relative
                    New-Item -ItemType Directory -Force -Path (Split-Path -Parent $out) | Out-Null
                    $stream=$entry.Open()
                    try {
                        $writer=[IO.File]::Open($out,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write,[IO.FileShare]::None)
                        try {$stream.CopyTo($writer)} finally {$writer.Dispose()}
                    } finally {$stream.Dispose()}
                }
            }
            if($seen.Count -ne $manifest.Count){throw 'DirectXTex ZIP incomplete'}
        } finally {$zip.Dispose()}
    }
    function Test-PinnedSource([string]$Path) {
        if(!(Test-Path -LiteralPath $Path -PathType Container)){return $false}
        try {
            # Reject reparse points; never traverse a substituted tree.
            if((Get-Item -LiteralPath $Path -Force).Attributes -band [IO.FileAttributes]::ReparsePoint){return $false}
            $queue=[Collections.Generic.Queue[string]]::new();$queue.Enqueue($Path)
            $count=0
            while($queue.Count){
                foreach($item in Get-ChildItem -LiteralPath ($queue.Dequeue()) -Force){
                    if($item.Attributes -band [IO.FileAttributes]::ReparsePoint){return $false}
                    if($item.PSIsContainer){$queue.Enqueue($item.FullName);continue}
                    $relative=$item.FullName.Substring($Path.Length+1).Replace('\','/')
                    if(!$manifest.ContainsKey($relative) -or (Get-FileHash -LiteralPath $item.FullName -Algorithm SHA256).Hash.ToLowerInvariant() -cne $manifest[$relative]){return $false}
                    $count++
                }
            }
            return ($count -eq $manifest.Count)
        } catch {return $false}
    }
    New-Item -ItemType Directory -Force -Path $vendor | Out-Null
    $lock=$null;$stage=''
    try {
        for($attempt=0;$attempt -lt 1200;$attempt++){
            try {$lock=[IO.File]::Open((Join-Path $vendor "source-$commit.lock"),[IO.FileMode]::OpenOrCreate,[IO.FileAccess]::ReadWrite,[IO.FileShare]::None);break}
            catch [IO.IOException] {if($attempt -eq 1199){throw};Start-Sleep -Milliseconds 250}
        }
        if(Test-PinnedSource $source){Write-Host "[PASS] RW_DIRECTXTEX_SOURCE_CACHE_HIT; source=$source";return $source}
        if(!$SeedArchive){$SeedArchive=Join-Path $vendor 'DirectXTex-main.zip'}
        if(!(Test-Path -LiteralPath $SeedArchive -PathType Leaf)){
            $legacy=Join-Path $codecRoot 'dependency/DirectXTex-main.zip'
            if(Test-Path -LiteralPath $legacy -PathType Leaf){$SeedArchive=$legacy}
        }
        $archive=Resolve-RwPilotVendorPackage -ProjectRoot $ProjectRoot -Vendor 'DirectXTex' -AssetName $asset `
            -ExpectedSha256 $suppliedZipSha -DownloadUri "https://codeload.github.com/microsoft/DirectXTex/zip/$commit" `
            -SeedArchive $SeedArchive -Offline:$Offline -ArchiveContentVerifier {
                param($candidate)
                try {Read-PinnedZip $candidate;return $true} catch {Write-Host "[WARN] DirectXTex content verification: $_";return $false}
            }
        $stage=Join-Path $vendor ('.source-'+[Guid]::NewGuid().ToString('N'))
        New-Item -ItemType Directory -Path $stage | Out-Null
        Read-PinnedZip $archive $stage
        if(!(Test-PinnedSource $stage)){throw 'DirectXTex staged source mismatch'}
        if(Test-Path -LiteralPath $source){
            # Quarantine invalid directory rather than deleting user data or following links.
            $bad=Join-Path $vendor ("source-$commit.invalid-"+[Guid]::NewGuid().ToString('N'))
            [IO.Directory]::Move($source,$bad)
            Write-Host "[WARN] Invalid DirectXTex source quarantined: $bad"
        }
        [IO.Directory]::Move($stage,$source);$stage=''
        Write-Host "[PASS] RW_DIRECTXTEX_SOURCE_CACHE_FILLED; source=$source"
        return $source
    } finally {
        if($stage -and (Test-Path -LiteralPath $stage)){Remove-Item -LiteralPath $stage -Recurse -Force}
        if($lock){$lock.Dispose()}
    }
}
