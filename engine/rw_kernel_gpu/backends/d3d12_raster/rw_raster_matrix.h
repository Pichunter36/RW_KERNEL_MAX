#pragma once
// Boundary: public wire matrices are column-major, RH, Z-up, millimetres.
// DXR/raster HLSL accepts a row_major matrix, so transpose on upload.
// The math here is portable and is also tested on Linux using C++17.
#include <cmath>
#include <cstddef>
#include <algorithm>
#include <limits>
namespace rw_raster_math {
inline void column_to_row(const float col[16],float row[16]) noexcept {
    for (int r=0;r<4;++r)for(int c=0;c<4;++c)row[r*4+c]=col[c*4+r];
}
inline void mul_column(const float a[16],const float b[16],float out[16]) noexcept {
    for (int c=0;c<4;++c)for(int r=0;r<4;++r){
        float sum=0.0f;
        for(int k=0;k<4;++k)sum+=a[k*4+r]*b[c*4+k];
        out[c*4+r]=sum;
    }
}
// Portable partial-pivot Gauss-Jordan inverse; input/output column-major.
inline bool inverse_column(const float in[16],float out[16]) noexcept {
    double aug[4][8]{};
    for(int row=0;row<4;++row){
        for(int col=0;col<4;++col) aug[row][col]=in[col*4+row];
        aug[row][4+row]=1.0;
    }
    for(int col=0;col<4;++col){
        int pivot=col;
        for(int row=col+1;row<4;++row)
            if(std::abs(aug[row][col])>std::abs(aug[pivot][col]))pivot=row;
        if(!std::isfinite(aug[pivot][col])||std::abs(aug[pivot][col])<1e-12)return false;
        for(int j=0;j<8;++j)std::swap(aug[pivot][j],aug[col][j]);
        double v=aug[col][col];for(int j=0;j<8;++j)aug[col][j]/=v;
        for(int row=0;row<4;++row)if(row!=col){
            v=aug[row][col];for(int j=0;j<8;++j)aug[row][j]-=v*aug[col][j];
        }
    }
    for(int col=0;col<4;++col)for(int row=0;row<4;++row){
        const double v=aug[row][4+col];
        if(!std::isfinite(v)||std::abs(v)>(std::numeric_limits<float>::max)())return false;
        out[col*4+row]=static_cast<float>(v);
    }
    return true;
}
inline bool finite(const float* a,size_t n) noexcept {
    for(size_t i=0;i<n;++i)if(!std::isfinite(a[i]))return false;
    return true;
}
inline void clip(const float m[16],const float xyz[3],float result[4]) noexcept {
    for(int r=0;r<4;++r)
        result[r]=m[r]*xyz[0]+m[4+r]*xyz[1]+m[8+r]*xyz[2]+m[12+r];
}
}
