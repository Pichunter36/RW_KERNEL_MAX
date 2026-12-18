"""Local developer oracle, using clang++ vector extensions. No Windows requirement."""
from pathlib import Path
import subprocess,tempfile,shutil
q=Path(__file__).resolve().parent
h=(q.parents[2]/'engine/rw_kernel_gpu/backends/d3d12_raster/rw_material_normal_frame.hlsli').read_text()
# Extract the exact production vector helpers; only two syntax changes for C++.
a=h[h.index('bool rwHitDirectionValid(float3'):h.index('// Exact existing 76-byte descriptor layout')]
b=h[h.index('// S151: shared normal-map frame'):h.index('// A finite degenerate frame')]
assert b.count('out RW_MaterialContextFrame frame')==1 and b.count('frame=(RW_MaterialContextFrame)0;')==1
b=b.replace('out RW_MaterialContextFrame frame','RW_MaterialContextFrame& frame').replace('frame=(RW_MaterialContextFrame)0;','frame={};')
# C++ include resolves relative candidate tree; temporary working folder avoids mutating package.
with tempfile.TemporaryDirectory() as work:
    w=Path(work);(w/'qa').mkdir();shutil.copy2(q/'normal_frame_vector_oracle.cpp',w/'qa');shutil.copy2(q.parents[2]/'engine/rw_kernel_gpu/backends/d3d12_raster/rw_material_normal_frame.hlsli',w/'qa')
    (w/'qa/normal_frame_vector_excerpt.inc').write_text(a+b)
    exe=w/'oracle'
    subprocess.run(['clang++','-std=c++17','-O2','-Wall','-Wextra','-Werror',str(w/'qa/normal_frame_vector_oracle.cpp'),'-o',str(exe)],check=True)
    subprocess.run([str(exe)],check=True)
