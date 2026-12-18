# RC83-RT3A HF2: vendor source bootstrap. Windows PowerShell 5.1+, no admin privileges.
# Reuse valid expanded SDKs or local archives; download pinned upstream archives only if absent.
# Writes to RW_NVIDIA_DIR (or RW_PILOT/NVIDIA), never to renderer source or Windows SDK.
[CmdletBinding()]
param(
    [string]$NvidiaDir = $env:RW_NVIDIA_DIR,
    [switch]$Offline
)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
Set-StrictMode -Version 2.0
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem

$projectRoot = Split-Path -Parent $PSScriptRoot
$offlineRequested = $Offline -or $env:RW_PILOT_PACKAGES_OFFLINE -eq '1' -or $env:RW_NRD_OFFLINE -eq '1'

function Resolve-VendorDirectory {
    param([string]$Requested)
    if ($Requested) { return [System.IO.Path]::GetFullPath($Requested) }
    $parent = Split-Path -Parent $projectRoot
    $walk = $parent
    for ($level = 0; $level -le 3; $level++) {
        foreach ($name in @('NVIDIA', 'nvidia')) {
            $candidate = Join-Path $walk $name
            if (Test-Path -LiteralPath $candidate -PathType Container) {
                return [System.IO.Path]::GetFullPath($candidate)
            }
        }
        $next = Split-Path -Parent $walk
        if (-not $next -or $next -eq $walk) { break }
        $walk = $next
    }
    return (Join-Path $parent 'NVIDIA')
}

function Get-HeaderVersion {
    param([string]$Component, [string]$Contents)
    if ($Component -eq 'NRD') {
        $major = [regex]::Match($Contents, '(?m)^\s*#define\s+NRD_VERSION_MAJOR\s+(\d+)').Groups[1].Value
        $minor = [regex]::Match($Contents, '(?m)^\s*#define\s+NRD_VERSION_MINOR\s+(\d+)').Groups[1].Value
        $build = [regex]::Match($Contents, '(?m)^\s*#define\s+NRD_VERSION_BUILD\s+(\d+)').Groups[1].Value
        if ($major -and $minor -and $build) { return "$major.$minor.$build" }
    } else {
        $number = [regex]::Match($Contents, '(?m)^\s*#define\s+NRI_VERSION\s+(\d+)').Groups[1].Value
        if ($number) { return $number }
    }
    return ''
}

function Test-VendorVersion {
    param([string]$Component, [string]$Version)
    if ($Component -eq 'NRD') { return $Version -eq '4.18.0' }
    return $Version -eq '191'
}

function Get-ExpandedVersion {
    param([string]$Directory, [string]$Component)
    $header = Join-Path (Join-Path $Directory 'Include') ($Component + '.h')
    if (-not (Test-Path -LiteralPath $header -PathType Leaf)) { return '' }
    return (Get-HeaderVersion $Component ([System.IO.File]::ReadAllText($header)))
}

function Get-ArchiveVersion {
    param([string]$ArchivePath, [string]$Component)
    $archive = [System.IO.Compression.ZipFile]::OpenRead($ArchivePath)
    try {
        foreach ($entry in $archive.Entries) {
            $name = $entry.FullName.Replace('\', '/')
            if ($name -notmatch ('(?i)(^|/)Include/' + $Component + '\.h$')) { continue }
            if ($entry.Length -gt 1048576) { return '' }
            $reader = New-Object System.IO.StreamReader($entry.Open())
            try { return (Get-HeaderVersion $Component $reader.ReadToEnd()) }
            finally { $reader.Dispose() }
        }
    } finally { $archive.Dispose() }
    return ''
}

function Find-ExistingSdk {
    param([string]$VendorRoot, [string]$Component)
    # An already expanded *matching pinned version* is sufficient: no download and no extraction.
    $headers = @(Get-ChildItem -LiteralPath $VendorRoot -Filter ($Component + '.h') -File -Recurse -ErrorAction SilentlyContinue |
        Where-Object { $_.Directory.Name -ieq 'Include' -and $_.FullName -notmatch '(?i)\.staging-' } |
        Sort-Object FullName)
    foreach ($header in $headers) {
        $base = Split-Path -Parent $header.Directory.FullName
        $version = Get-ExpandedVersion $base $Component
        if (Test-VendorVersion $Component $version) { return $base }
    }
    return ''
}

function Find-ExistingArchive {
    param([string]$VendorRoot, [string]$Component)
    $files = @(Get-ChildItem -LiteralPath $VendorRoot -Filter '*.zip' -File -Recurse -ErrorAction SilentlyContinue |
        Where-Object { $_.Name -match ('(?i)^' + $Component + '[-_.]') } | Sort-Object FullName)
    foreach ($file in $files) {
        try { $version = Get-ArchiveVersion $file.FullName $Component }
        catch {
            Write-Host "[WARN] RC83_RT3A_INVALID_LOCAL_ARCHIVE $($file.FullName): $($_.Exception.Message)"
            continue
        }
        if (Test-VendorVersion $Component $version) { return $file.FullName }
        Write-Host "[WARN] RC83_RT3A_SKIPPING_OTHER_VERSION component=$Component version=$version archive=$($file.FullName)"
    }
    return ''
}

function Save-PinnedArchive {
    param([string]$VendorRoot, [string]$Component, [string]$FileName, [string[]]$Sources)
    $finalPath = Join-Path $VendorRoot $FileName
    if (Test-Path -LiteralPath $finalPath) {
        $oldVersion = ''
        try { $oldVersion = Get-ArchiveVersion $finalPath $Component } catch {}
        if (Test-VendorVersion $Component $oldVersion) { return $finalPath }
        throw "RC83_RT3A_CACHE_COLLISION: $finalPath exists but is not a valid pinned $Component archive; resolve manually."
    }
    if ($offlineRequested) {
        throw "RC83_RT3A_OFFLINE_DEPENDENCY_MISSING: $Component. Place a valid ZIP in $VendorRoot or unset RW_NRD_OFFLINE/RW_PILOT_PACKAGES_OFFLINE."
    }
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
    foreach ($url in $Sources) {
        $temporary = Join-Path $VendorRoot ('.' + $FileName + '.' + [guid]::NewGuid().ToString('N') + '.part')
        try {
            Write-Host "[INFO] DOWNLOAD_REQUIRED component=$Component url=$url"
            Invoke-WebRequest -Uri $url -UseBasicParsing -OutFile $temporary -TimeoutSec 180
            if ((Get-Item -LiteralPath $temporary).Length -gt 524288000) {
                throw 'Downloaded archive exceeds 500 MiB limit'
            }
            $version = Get-ArchiveVersion $temporary $Component
            if (-not (Test-VendorVersion $Component $version)) {
                throw "Downloaded ZIP has unexpected $Component header version '$version'"
            }
            Move-Item -LiteralPath $temporary -Destination $finalPath -ErrorAction Stop
            Write-Host "[PASS] RC83_RT3A_DOWNLOADED component=$Component version=$version archive=$finalPath"
            return $finalPath
        } catch {
            Write-Host "[WARN] RC83_RT3A_DOWNLOAD_ATTEMPT_FAILED component=$Component reason=$($_.Exception.Message)"
        } finally {
            if (Test-Path -LiteralPath $temporary) { Remove-Item -LiteralPath $temporary -Force }
        }
    }
    throw "RC83_RT3A_DOWNLOAD_FAILED: $Component. Pinned GitHub sources unavailable; no partially downloaded ZIP was installed."
}

# Extract in a writable user TEMP directory, not under a sync-managed NVIDIA/SDK folder.
# Avoid dot-prefixed folder names and retry alternative temp roots on Access Denied.
function New-VendorStagingDirectory {
    param([string]$Component, [string]$SdkRoot)
    $roots = @()
    if ($env:TEMP) { $roots += $env:TEMP }
    $roots += [System.IO.Path]::GetTempPath()
    if ($env:LOCALAPPDATA) { $roots += (Join-Path $env:LOCALAPPDATA 'Temp') }
    $roots += $SdkRoot
    foreach ($root in @($roots | Select-Object -Unique)) {
        $stage = ''
        try {
            $stageRoot = Join-Path $root 'RW_KERNEL_GPU_VENDOR_STAGE'
            [System.IO.Directory]::CreateDirectory($stageRoot) | Out-Null
            $stage = Join-Path $stageRoot ('RW_' + $Component + '_' + [guid]::NewGuid().ToString('N'))
            [System.IO.Directory]::CreateDirectory($stage) | Out-Null
            $probe = Join-Path $stage 'rw_write_probe.tmp'
            [System.IO.File]::WriteAllText($probe, 'ok')
            [System.IO.File]::Delete($probe)
            Write-Host "[INFO] RC83_RT3A_STAGING_READY component=$Component path=$stage"
            return $stage
        } catch {
            Write-Host "[WARN] RC83_RT3A_STAGING_DENIED component=$Component root=$root reason=$($_.Exception.Message)"
            if ($stage -and (Test-Path -LiteralPath $stage)) {
                try { Remove-Item -LiteralPath $stage -Force -Recurse -ErrorAction Stop } catch {}
            }
        }
    }
    throw "RC83_RT3A_NO_WRITABLE_STAGING: $Component; verify TEMP and NVIDIA/SDK folder permissions"
}

# User TEMP and project SDK may be on different volumes. A raw directory rename is
# therefore unsafe; perform checked copy and roll back only the new destination.
function Publish-ValidatedVendorSdk {
    param([string]$Staging, [string]$Component, [string]$Destination)
    if (Test-Path -LiteralPath $Destination) {
        throw "RC83_RT3A_SDK_DIRECTORY_CONFLICT: $Destination already exists."
    }
    $created = $false
    try {
        [System.IO.Directory]::CreateDirectory($Destination) | Out-Null
        $created = $true
        $prefix = [System.IO.Path]::GetFullPath($Staging).TrimEnd('\', '/') + [System.IO.Path]::DirectorySeparatorChar
        foreach ($directory in @(Get-ChildItem -LiteralPath $Staging -Directory -Recurse -Force -ErrorAction Stop)) {
            $relative = $directory.FullName.Substring($prefix.Length)
            [System.IO.Directory]::CreateDirectory((Join-Path $Destination $relative)) | Out-Null
        }
        foreach ($file in @(Get-ChildItem -LiteralPath $Staging -File -Recurse -Force -ErrorAction Stop)) {
            $relative = $file.FullName.Substring($prefix.Length)
            $target = Join-Path $Destination $relative
            [System.IO.Directory]::CreateDirectory((Split-Path -Parent $target)) | Out-Null
            [System.IO.File]::Copy($file.FullName, $target, $false)
        }
        $version = Get-ExpandedVersion $Destination $Component
        if (-not (Test-VendorVersion $Component $version)) {
            throw "Installed $Component header version '$version' does not match pinned SDK"
        }
        Write-Host "[PASS] RC83_RT3A_EXTRACTED component=$Component version=$version path=$Destination"
    } catch {
        $detail = $_.Exception.Message
        if ($created) {
            try { Remove-Item -LiteralPath $Destination -Recurse -Force -ErrorAction Stop }
            catch { Write-Host "[WARN] RC83_RT3A_PARTIAL_INSTALL_CLEANUP_FAILED path=$Destination reason=$($_.Exception.Message)" }
        }
        throw "RC83_RT3A_SDK_PUBLISH_FAILED: $Component destination=$Destination reason=$detail (local ZIP retained; check synced-folder permissions)"
    }
}

function Expand-PinnedArchive {
    param([string]$ArchivePath, [string]$Component, [string]$Destination)
    $parent = Split-Path -Parent $Destination
    if (-not (Test-Path -LiteralPath $parent)) { New-Item -Path $parent -ItemType Directory -Force | Out-Null }
    if (Test-Path -LiteralPath $Destination) {
        $oldVersion = Get-ExpandedVersion $Destination $Component
        if (Test-VendorVersion $Component $oldVersion) { return }
        throw "RC83_RT3A_SDK_DIRECTORY_CONFLICT: $Destination already exists but has no matching $Component header."
    }
    $staging = New-VendorStagingDirectory $Component $parent
    $prefix = [System.IO.Path]::GetFullPath($staging).TrimEnd('\', '/') + [System.IO.Path]::DirectorySeparatorChar
    $archive = $null
    try {
        $archive = [System.IO.Compression.ZipFile]::OpenRead($ArchivePath)
        if ($archive.Entries.Count -gt 30000) { throw 'ZIP entry count exceeds limit' }
        [long]$totalUnpacked = 0
        foreach ($entry in $archive.Entries) {
            $totalUnpacked += $entry.Length
            if ($totalUnpacked -gt 1073741824) { throw 'ZIP uncompressed size exceeds 1 GiB limit' }
            $raw = $entry.FullName.Replace('\', '/')
            if ($raw.StartsWith('/') -or $raw -match '(^|/)\.\.(/|$)' -or $raw -match '(^|/)\.(/|$)' -or $raw -match ':') {
                throw "Invalid ZIP path: $raw"
            }
            $parts = @($raw.Split('/'))
            if ($parts.Count -lt 2) { throw "Expected GitHub archive root folder: $raw" }
            $rest = ($parts | Select-Object -Skip 1) -join '/'
            if (-not $rest) { continue }
            $unixKind = ($entry.ExternalAttributes -shr 16) -band 0xF000
            if ($unixKind -eq 0xA000) { throw "ZIP symlink entries are forbidden: $raw" }
            $filePath = [System.IO.Path]::GetFullPath((Join-Path $staging ($rest.Replace('/', [System.IO.Path]::DirectorySeparatorChar))))
            if (-not $filePath.StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase)) {
                throw "ZIP path escapes SDK staging directory: $raw"
            }
            if ($raw.EndsWith('/')) {
                [System.IO.Directory]::CreateDirectory($filePath) | Out-Null
                continue
            }
            [System.IO.Directory]::CreateDirectory((Split-Path -Parent $filePath)) | Out-Null
            $inputStream = $entry.Open()
            try {
                $outputStream = [System.IO.File]::Create($filePath)
                try { $inputStream.CopyTo($outputStream) }
                finally { $outputStream.Dispose() }
            } finally { $inputStream.Dispose() }
        }
        $archive.Dispose()
        $archive = $null
        $version = Get-ExpandedVersion $staging $Component
        if (-not (Test-VendorVersion $Component $version)) {
            throw "Extracted $Component SDK version '$version' does not match pinned version"
        }
        Publish-ValidatedVendorSdk $staging $Component $Destination
    } finally {
        if ($null -ne $archive) { $archive.Dispose() }
        if (Test-Path -LiteralPath $staging) {
            try { Remove-Item -LiteralPath $staging -Recurse -Force -ErrorAction Stop }
            catch { Write-Host "[WARN] RC83_RT3A_STAGING_CLEANUP_FAILED path=$staging reason=$($_.Exception.Message)" }
        }
    }
}

try {
    $NvidiaDir = Resolve-VendorDirectory $NvidiaDir
    if (-not (Test-Path -LiteralPath $NvidiaDir)) {
        New-Item -Path $NvidiaDir -ItemType Directory -Force | Out-Null
    }
    $sdkRoot = Join-Path $NvidiaDir 'SDK'
    Write-Host '[INFO] RC83_RT3A_VENDOR_BOOTSTRAP; source=GitHub_NVIDIA-RTX; onlyMissing=1; noSystemInstall=1'
    Write-Host "[INFO] NVIDIA_DIR: $NvidiaDir"
    Write-Host "[INFO] NETWORK: $(if ($offlineRequested) { 'OFF' } else { 'ON_IF_NEEDED' })"
    # The NRD 4.18.0 CMakeLists.txt pins NRI v191. Use that exact version, not the moving latest release.
    $specs = @(
        @{ Component='NRD'; Folder='NRD-v4.18.0'; Archive='NRD-v4.18.0.zip'; Sources=@('https://github.com/NVIDIA-RTX/NRD/archive/refs/tags/v4.18.0.zip','https://codeload.github.com/NVIDIA-RTX/NRD/zip/refs/tags/v4.18.0') },
        @{ Component='NRI'; Folder='NRI-v191'; Archive='NRI-v191.zip'; Sources=@('https://github.com/NVIDIA-RTX/NRI/archive/refs/tags/v191.zip','https://codeload.github.com/NVIDIA-RTX/NRI/zip/refs/tags/v191') }
    )
    foreach ($spec in $specs) {
        $component = [string]$spec.Component
        # Normal cache layout: validate the exact canonical version before recursive scan.
        $canonical = Join-Path $sdkRoot $spec.Folder
        $already = ''
        if (Test-VendorVersion $component (Get-ExpandedVersion $canonical $component)) { $already = $canonical }
        else { $already = Find-ExistingSdk $NvidiaDir $component }
        if ($already) {
            Write-Host "[PASS] RC83_RT3A_ALREADY_INSTALLED component=$component version=$(Get-ExpandedVersion $already $component) path=$already"
            continue
        }
        $archive = Find-ExistingArchive $NvidiaDir $component
        if ($archive) {
            Write-Host "[PASS] RC83_RT3A_LOCAL_ARCHIVE_REUSED component=$component archive=$archive"
        } else {
            $archive = Save-PinnedArchive $NvidiaDir $component $spec.Archive $spec.Sources
        }
        Expand-PinnedArchive $archive $component (Join-Path $sdkRoot $spec.Folder)
    }
    Write-Host '[PASS] RC83_RT3A_VENDOR_SOURCES_READY; NRD=4.18.0; NRI=191; downloadOnlyWhenMissing=1'
    Write-Host '[INFO] RC83_RT3A_SOURCE_SDK_ONLY; vendor .lib/.dll may require later explicit CMake build; NRD denoising not executed'
    exit 0
} catch {
    Write-Host "[ERROR] RC83_RT3A_VENDOR_PREPARE_FAILED: $($_.Exception.Message)"
    exit 1
}
