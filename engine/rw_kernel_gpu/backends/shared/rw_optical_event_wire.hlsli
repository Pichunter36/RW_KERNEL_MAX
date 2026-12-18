#ifndef RW_OPTICAL_EVENT_WIRE_INCLUDED
#define RW_OPTICAL_EVENT_WIRE_INCLUDED
// WB46: private existing 16-byte HitPayload. Regional max 20000 instances,
// 65536 spans, 20000 optical owners => optical row < 2^18. Instance < 2^16.
// color.y keeps geometric oct12. color.z is exact numeric integer: row18 + shade6.
// depth: instance16, shade7, marker, event, shade7. No bitcast NaN float lanes.
#ifdef __cplusplus
#include <cstdint>
#define RW_OEW_UINT std::uint32_t
#define RW_OEW_INLINE inline constexpr
#else
#define RW_OEW_UINT uint
#define RW_OEW_INLINE
#endif
RW_OEW_INLINE RW_OEW_UINT rwOptEventRow(RW_OEW_UINT meta){return meta&0x3ffffu;}
RW_OEW_INLINE RW_OEW_UINT rwOptEventMeta(RW_OEW_UINT row,RW_OEW_UINT shade){return row|((shade&63u)<<18u);}
RW_OEW_INLINE RW_OEW_UINT rwOptEventDepth(RW_OEW_UINT instance,RW_OEW_UINT shade){return 0x01800000u|instance|(((shade>>6u)&127u)<<16u)|((shade>>13u)<<25u);}
RW_OEW_INLINE RW_OEW_UINT rwOptEventShade(RW_OEW_UINT meta,RW_OEW_UINT depth){return (meta>>18u)|(((depth>>16u)&127u)<<6u)|((depth>>25u)<<13u);}
RW_OEW_INLINE bool rwOptEventHasShade(RW_OEW_UINT depth){return (depth&0x00800000u)!=0u;}
#undef RW_OEW_UINT
#undef RW_OEW_INLINE
#endif
