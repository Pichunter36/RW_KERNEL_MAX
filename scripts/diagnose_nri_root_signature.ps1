# RC83 RT3C2B HF4: OFFLINE forensic extraction from the pinned, local NRI v191 source.
# No patch, installation, SDK rebuild, downloads or system modification.
[CmdletBinding()]
param(
  [Parameter(Mandatory=$true)][string]$NvidiaDir,
  [Parameter(Mandatory=$true)][string]$OutputFile
)
$ErrorActionPreference='Stop'
Set-StrictMode -Version 2.0
try {
  $nri = Join-Path $NvidiaDir 'SDK\NRI-v191'
  $header = Join-Path $nri 'Include\NRI.h'
  if (-not (Test-Path -LiteralPath $header)) { throw 'RC83_RT3C2B_NRI_V191_HEADER_MISSING' }
  $versionText = [System.IO.File]::ReadAllText($header)
  if ($versionText -notmatch '(?m)^#\s*define\s+NRI_VERSION\s+191(?:\s|$)') {
    throw 'RC83_RT3C2B_NRI_VERSION_NOT_191'
  }
  $source = Join-Path $nri 'Source\D3D12\PipelineLayoutD3D12.hpp'
  if (-not (Test-Path -LiteralPath $source)) { throw 'RC83_RT3C2B_NRI_PIPELINE_SOURCE_MISSING' }
  $lines = [System.IO.File]::ReadAllLines($source)
  # Important: `$Matches` is an AUTOMATIC PowerShell hashtable, populated by -match.
  # A previous `$matches = @()` collided with it (case-insensitive variable names)
  # and failed with: "A hash table can only be added to another hash table".
  # Avoid the automatic variable entirely and use a typed list + IsMatch().
  $hitLineIndices = New-Object 'System.Collections.Generic.List[int]'
  for($i=0;$i -lt $lines.Length;$i++) {
    if ([regex]::IsMatch($lines[$i], 'SerializeVersionedRootSignature|D3D12SerializeRootSignature')) {
      $hitLineIndices.Add($i)
    }
  }
  if($hitLineIndices.Count -eq 0){ throw 'RC83_RT3C2B_NRI_SERIALIZER_CALL_NOT_FOUND' }
  $result = New-Object System.Collections.Generic.List[string]
  $result.Add('RC83_RT3C2B_HF4_PINNED_NRI_V191_SERIALIZATION_CONTEXT')
  $result.Add('Source: SDK/NRI-v191/Source/D3D12/PipelineLayoutD3D12.hpp')
  $result.Add('Purpose: reveal exact NRI call site; does NOT prove the cause of E_INVALIDARG')
  $result.Add('Do not edit the vendor source. This is a read-only extraction.')
  foreach($hitIndex in $hitLineIndices){
    $first=[Math]::Max(0,$hitIndex-45)
    $last=[Math]::Min($lines.Length-1,$hitIndex+40)
    $result.Add("--- MATCH at source line $($hitIndex+1); context $($first+1)-$($last+1) ---")
    for($i=$first;$i -le $last;$i++){
      $result.Add(('{0,5}: {1}' -f ($i+1),$lines[$i]))
    }
  }
  $folder=[System.IO.Path]::GetDirectoryName([System.IO.Path]::GetFullPath($OutputFile))
  [System.IO.Directory]::CreateDirectory($folder) | Out-Null
  $fullOutput = [System.IO.Path]::GetFullPath($OutputFile)
  [System.IO.File]::WriteAllLines($fullOutput, $result.ToArray(),
    [System.Text.UTF8Encoding]::new($false))
  $written = Get-Item -LiteralPath $fullOutput -ErrorAction Stop
  if ($written.Length -lt 256) { throw 'RC83_RT3C2B_NRI_CONTEXT_FILE_TOO_SMALL' }
  Write-Host "[PASS] RC83_RT3C2B_NRI_V191_SERIALIZER_SOURCE_CAPTURED matches=$($hitLineIndices.Count) bytes=$($written.Length)"
  Write-Host "[INFO] Source context: $OutputFile"
  exit 0
}catch{
  Write-Host "[WARN] RC83_RT3C2B_NRI_SOURCE_CONTEXT_UNAVAILABLE: $($_.Exception.Message)"
  exit 2
}
