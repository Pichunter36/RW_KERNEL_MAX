#ifndef RW_MATERIAL_EXECUTION_IDS_H
#define RW_MATERIAL_EXECUTION_IDS_H
// Private numeric vocabulary, shared verbatim by C++ and HLSL. Rust parity
// is checked by material_execution_poc_qa.mjs. Not a public wire ABI.
#define RW_A15_OP_LITERAL 0u
#define RW_A15_OP_SAMPLE 1u
#define RW_A15_OP_INTERSECTION 2u
#define RW_A15_OP_PRODUCT 3u
#define RW_A15_OP_UNION 4u
#define RW_A15_OP_DIFFERENCE 5u
#define RW_A15_OP_INVERT 6u
#define RW_A15_OP_XOR 7u
#define RW_A15_OP_ADD 8u
#define RW_A15_OP_BLEND 9u
#define RW_A15_OP_MULTIPLY 10u
#define RW_A15_OP_AFFINE 11u
#define RW_A15_OP_PHYSICAL_IOR 12u
#define RW_A15_KIND_SCALAR 1u
#define RW_A15_KIND_MASK 2u
#define RW_A15_KIND_COLOR 3u
#define RW_A15_KIND_COAT_IOR 4u
#define RW_A15_KIND_SPECULAR_IOR 5u
#define RW_A15_MAX_RECORDS 32u
#define RW_A15_MAX_PROGRAMS 64u
#define RW_A15_MAX_IMAGES 8u
#define RW_A15_MAX_OWNERS 20000u
#endif
