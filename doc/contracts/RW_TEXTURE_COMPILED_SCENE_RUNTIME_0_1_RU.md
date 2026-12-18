# RW_TEXTURE_COMPILED_SCENE_RUNTIME 0.1 — current private runtime

- All active scene and preview material ingress uses the shared compiled packet ABI `0x00030003` (including dynamic composition extension). No V8 retry or alternate artist graph.
- Rust host resolves authenticated exact source closure, validates descriptor/slot/semantic/lane, compiles through existing compiler/CAS, deduplicates artifact identity, checks aggregate limits and scene revision before commit. See `src-tauri/src/material_workspace_compiled.rs`.
- FFI pointers are synchronous only. Native owned scene snapshot carries image bytes, mips, hashes, instance records and admitted composition programs. Identical immutable artifacts may be shared; FINAL pins its complete snapshot, not the mutable live view.
- Raster/RT/FINAL use existing renderer, device, authored frame/UV and temporal policies. `RW_TX_MATERIAL_SCENE_FENCED` is completion trace, not hardware acceptance.
- The current graph schemas and runtime capacities are implementation baseline, not the Artist Graph 5.0 target. Capacity/ABI redesign and >8-source acceptance belong to Block II; see [06](artist_graph/06_EXISTING_RUNTIME_AND_GPU_CAPACITY_CONTRACT_RU.md). Current verification: [QUALIFICATION](../current/QUALIFICATION.md).
