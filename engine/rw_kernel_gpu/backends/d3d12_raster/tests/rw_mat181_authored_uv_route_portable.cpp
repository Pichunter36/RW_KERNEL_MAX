#include "../rw_authored_uv_route.h"
#include <cassert>
#include <iostream>
int main(){
 using rw_authored_uv_route::admits;
 for(uint32_t mode=RW_RASTER_MODE_SOLID;mode<=RW_RASTER_MODE_CLAY;++mode){
  assert(admits(mode,false,false,false));
  const bool working=mode==1u||mode==4u||mode==5u;
  assert(admits(mode,true,false,false)==working);
  assert(!admits(mode,false,true,false));assert(!admits(mode,true,true,false));
  assert(!admits(mode,true,false,true));assert(!admits(mode,false,false,true));
 }
 assert(!admits(0,false,false,false));assert(!admits(11,true,true,false));
 assert(!admits(RW_RASTER_MODE_BEAUTY,false,false,false));
 assert(admits(RW_RASTER_MODE_BEAUTY,true,true,true));
 assert(admits(RW_RASTER_MODE_BEAUTY,true,false,false));
 std::cout<<"[PASS] S181 authored UV draw route policy / technical and FINAL isolation\n";
}
