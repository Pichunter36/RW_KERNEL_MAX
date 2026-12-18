# Managed developer tool only. Never copy DLLs into Windows SDK or application runtime.
param([Parameter(Mandatory=$true)][string]$Store,[Parameter(Mandatory=$true)][string]$Version,[Parameter(Mandatory=$true)][string]$ArchiveName,[Parameter(Mandatory=$true)][string]$ExpectedSha,[Parameter(Mandatory=$true)][string]$Url)
$ErrorActionPreference='Stop'
$ProgressPreference='SilentlyContinue'
Add-Type -AssemblyName System.IO.Compression.FileSystem
$base=Join-Path $Store 'toolchains\dxc'
$target=Join-Path $base $Version
$archive=Join-Path $base $ArchiveName
[void][IO.Directory]::CreateDirectory($base)
$lock=$null; $zip=$null; $download=$null; $stage=$null
function HashFile([string]$p){(Get-FileHash -LiteralPath $p -Algorithm SHA256).Hash.ToLowerInvariant()}
function HashEntry($entry){$stream=$entry.Open();$sha=[Security.Cryptography.SHA256]::Create();try{([BitConverter]::ToString($sha.ComputeHash($stream))).Replace('-','').ToLowerInvariant()}finally{$stream.Dispose();$sha.Dispose()}}
try {
 # Exclusive installer lock; do not mutate a published toolchain. A competing installer fails safely.
 $lock=[IO.File]::Open((Join-Path $base 'install.lock'),[IO.FileMode]::OpenOrCreate,[IO.FileAccess]::ReadWrite,[IO.FileShare]::None)
 if(!(Test-Path -LiteralPath $archive -PathType Leaf)){
  if($env:RW_PILOT_PACKAGES_OFFLINE -eq '1' -and !$env:RW_BUILD_DXC_ARCHIVE){throw 'RW_BUILD_DXC_OFFLINE_ARCHIVE_MISSING'}
  $download=$archive+'.'+[Guid]::NewGuid().ToString('N')+'.tmp'
  if($env:RW_BUILD_DXC_ARCHIVE){Copy-Item -LiteralPath $env:RW_BUILD_DXC_ARCHIVE -Destination $download}
  else {[Net.ServicePointManager]::SecurityProtocol=[Net.SecurityProtocolType]::Tls12; Invoke-WebRequest -UseBasicParsing -Uri $Url -OutFile $download}
  if((HashFile $download) -ne $ExpectedSha){throw 'RW_BUILD_DXC_ARCHIVE_HASH_MISMATCH'}
  [IO.File]::Move($download,$archive);$download=$null
 }
 if((HashFile $archive) -ne $ExpectedSha){throw 'RW_BUILD_DXC_ARCHIVE_HASH_MISMATCH: remove only the invalid archive after all builds stop'}
 $zip=[IO.Compression.ZipFile]::OpenRead($archive)
 $files=[ordered]@{}
 foreach($name in @('dxc.exe','dxcompiler.dll','dxil.dll')){
  $path='bin/x64/'+$name
  $matches=@($zip.Entries | Where-Object {$_.FullName.Replace('\','/') -ceq $path})
  if($matches.Count -ne 1 -or $matches[0].Length -le 0 -or $matches[0].Length -gt 100MB){throw ('RW_BUILD_DXC_ARCHIVE_ENTRY_INVALID '+$path)}
  $files[$path]=HashEntry $matches[0]
 }
 if(Test-Path -LiteralPath $target){
  foreach($path in $files.Keys){$p=Join-Path $target $path;if(!(Test-Path -LiteralPath $p -PathType Leaf) -or (HashFile $p) -ne $files[$path]){throw ('RW_BUILD_DXC_INSTALLED_HASH_MISMATCH '+$p)}}
 }else{
  $stage=$target+'.'+[Guid]::NewGuid().ToString('N')+'.tmp';[void][IO.Directory]::CreateDirectory((Join-Path $stage 'bin\x64'))
  foreach($path in $files.Keys){$entry=@($zip.Entries | Where-Object {$_.FullName.Replace('\','/') -ceq $path})[0];$p=Join-Path $stage $path;[IO.Compression.ZipFileExtensions]::ExtractToFile($entry,$p,$false);if((HashFile $p) -ne $files[$path]){throw 'RW_BUILD_DXC_EXTRACT_HASH_MISMATCH'}}
  # The original verified ZIP is retained with upstream license texts.
  @{contract='rw.build.dxc/1';version=$Version;archive=$ArchiveName;archiveSha256=$ExpectedSha;files=$files;url=$Url} | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath (Join-Path $stage 'manifest.json') -Encoding UTF8
  [IO.Directory]::Move($stage,$target);$stage=$null
 }
}finally{
 if($zip){$zip.Dispose()};if($download -and (Test-Path -LiteralPath $download)){Remove-Item -LiteralPath $download -Force};if($stage -and (Test-Path -LiteralPath $stage)){Remove-Item -LiteralPath $stage -Recurse -Force};if($lock){$lock.Dispose()}
}
