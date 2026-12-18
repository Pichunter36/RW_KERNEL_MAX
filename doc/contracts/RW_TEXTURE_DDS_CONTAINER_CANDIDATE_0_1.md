# RW Texture DDS Container Candidate 0.1 — TX.4B / RC237

Status: SOURCE CANDIDATE. Base RC236 accepted by user: `8 passed; 0 failed`. RC235-HF1 GPU parity and measured quality review remain recorded; production codec qualification remains OPEN.

## Scope

`rw_kernel_gpu::compiled_texture_dds` serializes an already sealed TX.4A artifact into a conventional DDS DX10 file and a separate JSON sidecar. No filesystem, cache publication, arbitrary DDS import, new compression, renderer or GPU ABI. All 14 current formats; normalized source only, one 2D image, one array element, complete canonical mip-chain, no cube/volume/typeless, no implicit padding/resizing. Base BC extents must satisfy existing TX.1 alignment. DDS body contains tight rows/blocks in mip order, not D3D12 aligned copy footprints.

## Wire contract

DDS magic + 124-byte DDS_HEADER + 20-byte DDS_HEADER_DXT10 = 148 bytes. Explicit little-endian writes, never struct casts. DXGI enum values (not RW IDs): 61,49,28,29,56,35,54,41,10,2,80,83,98,99 in existing registry order. PITCH is top row bytes for uncompressed; LINEARSIZE is top mip bytes for BC. Mipmap flags/caps only for >1 level; count always written. Resource dimension TEXTURE2D=3, arraySize=1, miscFlag=0, depth/reserved=0. AlphaPolicy None maps to UNKNOWN (0), not OPAQUE: RC235 showed alpha 254 in external opaque maps. Straight/Cutout maps to STRAIGHT (1), Data to CUSTOM (4). RW semantics remain authoritative; DDS alpha is not material alpha mode. No source pixels modified.

References: Microsoft [DDS programming guide](https://learn.microsoft.com/en-us/windows/win32/direct3ddds/dx-graphics-dds-pguide), [DX10 header](https://learn.microsoft.com/en-us/windows/win32/direct3ddds/dds-header-dxt10), [DXGI enum](https://learn.microsoft.com/en-us/windows/win32/api/dxgiformat/ne-dxgiformat-dxgi_format).

## Sidecar `rw.texture.ddsArtifact/1`

Separate JSON object, strict required fields; unknown/duplicate fields rejected by typed serde decoder (including mip objects); bounded to 32 KiB. Fields: contract, descriptorVersion, carrierVersion, compileKey, canonicalRequestHex, payloadSha256, ddsSha256, preparedIdentity, width, height, format, dxgiFormat, encoding, semantic, alphaPolicy, profile, encoderId, encoderBuildSha256, payloadBytes, mips (level, width, height, rowCount, offset, rowBytes, byteCount). Hashes and canonical request bytes lowercase hex. Full TX.4A canonical request preimage retains upstream hashes, dependency roles, physical mip parameters, channels and algorithm identifiers; it is compared byte-for-byte, not decoded as an independent request. Caller must reconstruct expected CompileRequest from trusted resource/preparation boundary. JSON formatting/order not part of identity. DDS hash covers header + payload; payload hash covers tight bytes only. Integrity, not authenticity or permission. An attacker who rewrites both payload and hashes is not defeated by hashes alone; CAS conflict and trusted source admission are separate gates.

## API

`encode_dds(&CompiledTextureArtifact) -> TextureResult<DdsArtifactView<'_>>`: 148-byte header, small owned JSON, borrowed payload; no full payload copy. `decode_dds(expected: CompileRequest, dds: Vec<u8>, metadata: &[u8], budget: ArtifactBudget) -> TextureResult<CompiledTextureArtifact>`: validate request, metadata cap, layout and budgets, exact file length, exact canonical header, typed JSON, all fields against expected request and actual hashes. Reconstruct descriptor and strip prefix using in-place copy_within/truncate, then invoke TX.4A `from_verified_parts` for semantic/payload validation. No second full payload allocation. Incoming file Vec is allocated by caller; future CAS must preflight file size before reading; budgets cover tight and predicted copy bytes, not total process RSS. Strict canonical subset intentionally rejects otherwise valid external DDS variants; general import/interop is separate. No filesystem side effects, no fallback on failure.

## Acceptance

`cargo test --locked -p rw_kernel_gpu --test compiled_texture_dds` (5 tests). 38 format/extent goldens, exact round-trip, owned pointer reuse, every header byte mutation, bad/trailing/truncated DDS, altered/missing/duplicate/unknown metadata, payload mutation, budgets, alpha modes, height range and rehashed invalid BC7. Node independent audit of 38 fixtures and numeric mapping, not actual Rust execution. Strict Windows release includes test. No DirectXTex rebuild/GPU required. Pillow independently opened and decoded the top mip of 14 golden fixture files (RGBA8 UNORM/SRGB and BC4/5/7); these are independently generated fixtures, not Rust encoder output. Full all-mip external DDS reader compatibility and actual Rust test execution remain open. No new dependencies.

Next TX.4C persistent CAS: atomic publication of pair, concurrent writers, corruption/conflict, bounded file IO, crash recovery. TX.4D source-authorized pre-decode key derivation and compiler integration. No production renderer change before TX.5/6.
