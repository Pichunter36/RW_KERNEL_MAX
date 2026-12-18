// Simulate a caller that included Windows headers without NOMINMAX.
#include <cmath>
#include <cstddef>
#include <algorithm>
#include <limits>
#include <cstdio>
#ifdef min
#undef min
#endif
#ifdef max
#undef max
#endif
#define min(a,b) RW_S186_UNEXPECTED_MIN_MACRO(a,b)
#define max(a,b) RW_S186_UNEXPECTED_MAX_MACRO(a,b)
#include "../rw_raster_matrix.h"
#undef min
#undef max
int main(){
 float m[16]{},inv[16]{};for(int i=0;i<4;++i)m[i*5]=1.0f;
 m[0]=2.0f;m[12]=4.0f;
 if(!rw_raster_math::inverse_column(m,inv)||inv[0]!=0.5f||inv[12]!=-2.0f)return 1;
 m[0]=0.0f;if(rw_raster_math::inverse_column(m,inv))return 2;
 std::puts("[PASS] S186 matrix inverse under hostile Win32 min/max macros");return 0;
}
