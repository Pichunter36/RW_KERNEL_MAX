// WB31: FINAL path sample identity, independent of FP32 intersection rounding.
// Called only by private ordinary FINAL variants, after probe early returns.
// One continuation per pixel/sample/depth; existing per-event salts remain authoritative.
uint rwFinalPathSeed(uint x,uint y,uint sample,uint depth){
    return rwHash(rwHash(x^0x9e3779b9u)^rwHash(y^0x85ebca6bu)^
        rwHash(sample^0xc2b2ae35u)^rwHash(depth^0x27d4eb2fu));
}
