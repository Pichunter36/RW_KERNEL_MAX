#include "../rw_raster_temporal_reconstruction.h"
#include <cassert>
#include <cmath>
#include <limits>
using namespace rw_raster_temporal_reconstruction;
int main(){
  assert(history_weight(0,0.5f,0.5f)>0.81f);
  assert(history_weight(10,0.5f,0.5f)<0.25f);
  assert(history_weight(0,0.5f,0.9f)==0.f);
  assert(history_weight(-1,0.5f,0.5f)==0.f);
  assert(history_weight(0,std::numeric_limits<float>::quiet_NaN(),1.f)==0.f);
  assert(!finite(Rgb{-1,1,1}));
  const Rgb cur{0.5f,0.5f,0.5f},old{0.52f,0.52f,0.52f};
  auto color=reconstruct(cur,old,Rgb{0.4f,0.4f,0.4f},Rgb{0.6f,0.6f,0.6f},0.f);
  assert(color.r>cur.r&&color.r<old.r);
  const BilinearSample good[4]={{0.25f,true},{0.25f,true},{0.25f,true},{0.25f,true}};
  const BilinearSample cut[4]={{0.25f,true},{0.25f,false},{0.25f,false},{0.25f,false}};
  assert(reliable_support(good));assert(!reliable_support(cut));
  return 0;
}
