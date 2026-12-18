param(
    [string]$Generator = 'Visual Studio 17 2022',
    [string]$SeedArchive = '',
    [switch]$Offline,
    [switch]$Qualification
)
$ErrorActionPreference = 'Stop'
$build = Join-Path $PSScriptRoot 'build/a8e5dbf-hf2'
$root = (Resolve-Path (Join-Path $PSScriptRoot '../../../../..')).Path
. (Join-Path $PSScriptRoot 'resolve_directxtex_source.ps1')
$source=Resolve-RwDirectXTexSource -ProjectRoot $root -SeedArchive $SeedArchive -Offline:$Offline
& cmake -S $PSScriptRoot -B $build -G $Generator -A x64 "-DRW_DIRECTXTEX_SOURCE=$source"
if ($LASTEXITCODE -ne 0) { throw 'DirectXTex configure failed' }
& cmake --build $build --config Release --target rw_bc7_directxtex
if ($LASTEXITCODE -ne 0) { throw 'DirectXTex build failed' }
$dll = (Resolve-Path -LiteralPath (Join-Path $build 'Release/rw_bc7_directxtex.dll')).Path
$cargoOffline=@()
if($Offline -or $env:RW_PILOT_PACKAGES_OFFLINE -eq '1'){$cargoOffline=@('--offline')}
$old = $env:RW_BC7_TEST_DLL
$oldCorpus = $env:RW_BC7_CORPUS_DIR
try {
    $env:RW_BC7_TEST_DLL = $dll
    Push-Location $root
    try {
        & cargo test --locked @cargoOffline -p rw_kernel_gpu --test bc7_external_codec --release -- --nocapture
        if ($LASTEXITCODE -ne 0) { throw 'Rust external ABI smoke failed' }
        & cargo test --locked @cargoOffline -p rw_kernel_gpu --test bc7_external_codec --release tx3b2_directxtex_benchmark -- --ignored --nocapture
        if ($LASTEXITCODE -ne 0) { throw 'DirectXTex benchmark failed' }
        if ($Qualification) {
            $runDir=Join-Path $build ('qualification/'+[Guid]::NewGuid().ToString('N'))
            $null=New-Item -ItemType Directory -Path $runDir -Force
            $env:RW_BC7_CORPUS_DIR=(Resolve-Path -LiteralPath $runDir).Path
            & cargo test --locked @cargoOffline -p rw_kernel_gpu --test bc7_external_codec --release tx3b2b_directxtex_recipe_corpus -- --ignored --nocapture
            if ($LASTEXITCODE -ne 0) { throw 'DirectXTex recipe corpus failed' }
            $reportPath=Join-Path $env:RW_BC7_CORPUS_DIR 'corpus_report.json'
            $wirePath=Join-Path $env:RW_BC7_CORPUS_DIR 'bc7_corpus.bin'
            $report=Get-Content -LiteralPath $reportPath -Raw | ConvertFrom-Json
            if ($report.bc7Cases -ne 24 -or $report.bc4Controls -ne 2 -or $report.wireSha256 -ne (Get-FileHash -LiteralPath $wirePath -Algorithm SHA256).Hash.ToLowerInvariant() -or $report.encoderBuildSha256 -ne (Get-FileHash -LiteralPath $dll -Algorithm SHA256).Hash.ToLowerInvariant()) { throw 'Corpus receipt mismatch' }
            $probe=Join-Path $root 'engine/rw_kernel_gpu/backends/d3d12_raster/typed_texture/run_typed_texture_probe.bat'
            & $probe '--corpus' $wirePath 2>&1 | Tee-Object -FilePath (Join-Path $env:RW_BC7_CORPUS_DIR 'gpu_probe.log')
            if ($LASTEXITCODE -ne 0) { throw 'D3D12 external BC7 parity failed' }
            $log=Join-Path $env:RW_BC7_CORPUS_DIR 'gpu_probe.log'
            if (-not (Select-String -LiteralPath $log -SimpleMatch '[PASS] TX.3B.2b D3D12 external BC7 parity: 24 payloads, 48 cases, all mips point/linear' -Quiet)) { throw 'GPU probe receipt missing' }
            [ordered]@{contract='rw.texture.codecQualificationReceipt/0.1';cpuReportSha256=(Get-FileHash -LiteralPath $reportPath -Algorithm SHA256).Hash.ToLowerInvariant();wireSha256=$report.wireSha256;gpuLogSha256=(Get-FileHash -LiteralPath $log -Algorithm SHA256).Hash.ToLowerInvariant();status='GPU_PARITY_PASS_QUALITY_REVIEW_PENDING'} | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $env:RW_BC7_CORPUS_DIR 'receipt.json') -Encoding UTF8
            Write-Host "[PASS] TX.3B.2b corpus measurement and D3D12 parity; quality review pending. Report: $env:RW_BC7_CORPUS_DIR"
        }
    } finally { Pop-Location }
} finally { $env:RW_BC7_TEST_DLL = $old; $env:RW_BC7_CORPUS_DIR = $oldCorpus }
