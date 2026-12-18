# RW_TEXTURE_PERSISTENT_CAS_CANDIDATE_0_1

RC238 / S20F235 · TX.4C · SOURCE CANDIDATE · 2026-11-29

## 1. Scope

`rw_kernel_gpu::compiled_texture_cas` stores validated TX.4A artifacts as the canonical TX.4B DDS/JSON pair. RC237 user acceptance: 5 passed, 0 failed (0.02 s). No format, compiler, DDS wire, material authority, renderer, GPU ABI or vendor-cache change. No new dependencies. A cache entry is a disposable derivative; never an authoritative source or an authorization credential. Host supplies a trusted local versioned cache root and an independently derived `CompileRequest`. Suggested root for future host integration: `%LOCALAPPDATA%/RW_KERNEL_MAX/compiled_texture_cas/v1`; not automatically selected or created by runtime in RC238.

## 2. Layout and publication

```
<root>/<first two lowercase key hex digits>/
  <64-hex-key>.commit
  <key>-<pid:8hex>-<time-ns:32hex>-<counter:16hex>.data/
      texture.dds
      texture.json
      publish
  <key>-<...>.quarantine/
      commit
```

A `.commit` is a hard link to its generation's `publish` file, containing exactly the 128 ASCII bytes of the generation basename. No absolute path, separator, arbitrary filename or foreign key accepted. Unique generation created exclusively with `create_dir`; each file `create_new`, write all, `sync_all`, close. Read back actual DDS/JSON via TX.4B, check same payload hash. Write and sync `publish`; flush directory metadata on Unix before linking. `fs::hard_link(publish, <key>.commit)` is the sole visibility/linearization point: an existing marker cannot be replaced. No overwriting rename, lock stealing or fallback when hard links unsupported. After success sync shard on Unix; if this fails return `PublishedButSyncFailed` (the entry may already be visible; lookup before retry). The committed generation is never modified/deleted by this API. Losers remove only their own uncommitted generation (best effort). A process crash before publication can leave orphan directories; they remain invisible. The hard link source remains in the generation.

**Platform assumption:** local trusted filesystem with hard links and coherent atomic link creation, e.g. NTFS. Not FAT/exFAT or network/cloud-synchronized cache roots. No hostile concurrent modification, ACL security boundary, cross-user sharing or authentication. Symlinks and Windows reparse points at managed final components rejected; ancestors/permissions trusted. This is not a defense against path-replacement TOCTOU by another privileged process. Windows file `sync_all` used, no portable directory flush; process-crash visibility protocol is not an unconditional power-loss durability guarantee. Unix directory flush covers root/shard/generation, not every ancestor of a newly created root. Power-loss/Windows multiprocess fault injection remains open. Use short local paths; long-path Windows policy may affect deployment.

## 3. API and states

- `TextureCas::open(root)` creates/canonicalizes trusted root. No global mutable registry; multiple handles may address same root.
- `lookup(request,budget)` returns `Ok(None)` ONLY if shard/marker absent; otherwise strict verification or error. Bound marker 128 bytes, sidecar 32 KiB, DDS exact planned length + 148 before allocation/read; TX.4B checks key, layout, hashes, canonical request and TX.4A semantic validity. Reader gets owned artifact. No compiler invocation.
- `publish(artifact,budget)` validates TX.4A, checks existing entry, writes isolated generation and readback, then attempts atomic link. `Published` for winner, `Reused` for same key and payload hash, `Conflict{existing,candidate}` for different payload hash. Existing committed corruption is not a miss and must not be overwritten. Candidate/source hashes are integrity, not authenticity.
- `CasError::Invalid` (request/budget/validation/allocation), `Corrupt` (committed structure/format/integrity), `Io` (operation + OS error), `Conflict`, `PublishedButSyncFailed`. Permission and I/O errors are not cache misses. No implicit profile/encoder substitution.
- `quarantine_offline(request)` is an explicit maintenance operation **only while all readers and writers across all processes are stopped**. Moves regular marker into unique quarantine directory, preserves original generation and bytes; returns path. Does not verify that the entry is corrupt; operator decides. A malformed regular marker can be quarantined, directory/reparse marker requires manual offline intervention. Subsequent lookup misses and explicit new publish permitted. If sync fails after rename, inspect state before retry. No automatic cleanup or repair, no deleting possibly in-flight data. Quarantined/orphan bytes remain until separately designed offline GC.

## 4. Budgets / concurrency

Existing ArtifactBudget constrains one DDS payload and predicted copy bytes, not global process memory, cache disk quota or simultaneous jobs. Readback temporarily holds an additional payload-sized allocation plus small metadata, so peak publish memory includes caller artifact + verification buffer. Concurrent independent writers may duplicate compression and temporary disk usage; single-flight and total memory/disk limits/eviction belong to TX.4D/6. Published entry storage is indexed by compile key (not a separate cross-key payload dedup table). No file index/database. Normal readers need no lock. A lookup concurrent with publication can return a miss before the linearization point. No concurrent quarantine permitted. DirectXTex quality/alpha/HDR gates remain independent.

## 5. Acceptance

`cargo test --locked -p rw_kernel_gpu --test compiled_texture_cas` (8 test groups: reopen/reuse, conflict, concurrent equal writers, concurrent unequal writers, orphan, corruption/quarantine, marker/size/missing validation, budgets/key isolation). Windows strict release includes test. `node scripts/tx4c_cas_qa.mjs` independent 16-process hard-link protocol test (not Rust); exactly one winner, 15 rejected links, coherent pair, orphan invisible, quarantine preserves bytes. DEV-FAST/FULL includes it. Actual Rust tests and Windows filesystem behavior must be accepted before runtime integration. No DirectXTex/GPU build required. TX.4D next: trusted source-derived request, HIT/MISS/single-flight/telemetry and cache root lifecycle; TX.5/6 common staging/residency. PT.3C.3/.4 unchanged.
