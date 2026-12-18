#pragma once
// II.2/II.4 shared integer addressing, including isolated opaque raster QA.
#include <cstddef>
#include <cstdint>
#include <stdexcept>
namespace rw_regional_material_plan {
struct InstanceRow { uint32_t mesh_index,primitive_count,first_span,span_count,first_attribute,attribute_count; };
struct Span { uint32_t first_triangle,triangle_count,owner_index; };
static_assert(sizeof(InstanceRow)==24 && sizeof(Span)==12);
inline void validate(const InstanceRow* rows,size_t row_count,const Span* spans,size_t span_count,
                     const uint32_t* mesh_triangles,size_t mesh_count,size_t owner_count,size_t attribute_count) {
 if(row_count>20000||span_count>65536||owner_count>20000||attribute_count>2048||
    (row_count&&!rows)||(span_count&&!spans)||(mesh_count&&!mesh_triangles)) throw std::runtime_error("MG_REGIONAL_TABLE_BUDGET");
 size_t next_span=0,next_attribute=0;
 for(size_t i=0;i<row_count;++i){
  const auto& r=rows[i];
  if(r.mesh_index>=mesh_count||r.primitive_count==0||r.primitive_count!=mesh_triangles[r.mesh_index]||r.first_span!=next_span||r.span_count==0||r.span_count>span_count-next_span||r.first_attribute!=next_attribute||r.attribute_count>attribute_count-next_attribute)throw std::runtime_error("MG_REGIONAL_INSTANCE_IDENTITY");
  uint32_t next=0;
  for(size_t j=0;j<r.span_count;++j){const auto& s=spans[next_span+j];if(s.first_triangle!=next||s.triangle_count==0||s.triangle_count>r.primitive_count-next||s.owner_index>=owner_count)throw std::runtime_error("MG_REGIONAL_SPAN_INVALID");next+=s.triangle_count;}
  if(next!=r.primitive_count)throw std::runtime_error("MG_REGIONAL_SPAN_COVERAGE");
  next_span+=r.span_count;next_attribute+=r.attribute_count;
 }
 if(next_span!=span_count||next_attribute!=attribute_count)throw std::runtime_error("MG_REGIONAL_TABLE_COVERAGE");
}
// Exact index-buffer slice used by the real raster draw loop. The original
// triangle order is retained by the existing autosmooth corner expansion.
struct IndexedDraw { uint32_t first_index,index_count,owner_index; };
inline IndexedDraw indexed_draw(const InstanceRow& row,const Span* spans,size_t count,uint32_t local_span){
 if(!spans||local_span>=row.span_count||row.first_span>count||row.span_count>count-row.first_span)throw std::runtime_error("MG_REGIONAL_DRAW_BOUNDS");
 const auto& s=spans[row.first_span+local_span];
 if(s.triangle_count==0||s.first_triangle>row.primitive_count||s.triangle_count>row.primitive_count-s.first_triangle||s.first_triangle>UINT32_MAX/3u||s.triangle_count>UINT32_MAX/3u||row.primitive_count>UINT32_MAX/3u)throw std::runtime_error("MG_REGIONAL_DRAW_BOUNDS");
 return {s.first_triangle*3u,s.triangle_count*3u,s.owner_index};
}
// Caller validates table once. The sub-geometry's offset is explicit, never
// a guessed multiplier of GeometryIndex. Primitive order must be preserved.
inline uint32_t resolve(const InstanceRow& r,const Span* spans,size_t span_count,uint32_t mesh_index,
                        uint32_t geometry_first,uint32_t geometry_count,uint32_t primitive){
 if(!spans||mesh_index!=r.mesh_index||primitive>=geometry_count||geometry_first>r.primitive_count||geometry_count>r.primitive_count-geometry_first||r.first_span>span_count||r.span_count>span_count-r.first_span)throw std::runtime_error("MG_REGIONAL_PRIMITIVE_BOUNDS");
 const uint32_t triangle=geometry_first+primitive;
 size_t lo=r.first_span,hi=lo+r.span_count;
 while(lo<hi){const size_t mid=lo+(hi-lo)/2;if(spans[mid].first_triangle<=triangle)lo=mid+1;else hi=mid;}
 if(lo==r.first_span)throw std::runtime_error("MG_REGIONAL_SPAN_COVERAGE");
 const auto& s=spans[lo-1];if(triangle-s.first_triangle>=s.triangle_count)throw std::runtime_error("MG_REGIONAL_SPAN_COVERAGE");return s.owner_index;
}
}
