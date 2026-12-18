/* RC83-RT4A-HF3: EXE-owned DirectX Agility SDK 620 exports.
 * This C object is linked ONLY if RW_KERNEL_MAX::main calls the anchor.
 * Microsoft loader reads these exact DATA symbols from the PE export table.
 * Keep in sync with scripts/stage_rt4_native_viewport.mjs.
 */
#if !defined(_WIN32)
#error "Agility exports are Windows-only"
#endif

__declspec(dllexport) const unsigned int D3D12SDKVersion = 620u;
__declspec(dllexport) const char *D3D12SDKPath = ".\\D3D12\\";

/* The Rust EXE calls this function so the static COFF object is retained.
 * A mere object in an archive can otherwise be removed during linking. */
unsigned int rw_rt4_agility_exports_anchor(void) {
    return D3D12SDKPath && D3D12SDKPath[0] == '.' ? D3D12SDKVersion : 0u;
}
