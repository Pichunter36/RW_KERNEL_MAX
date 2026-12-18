// Match rw_rt_regional_surfaces.h. t1 geometry headers stay indexed by InstanceID.
// One BLAS geometry per source mesh, original triangle order, no fake instances.
bool rwRtResolveRegional(inout RWBeautySurface surface,uint geometry,uint primitive,inout uint owner){
    if(surface.roughCoat.w!=-1.0f)return true;
    // Root SRV has no descriptor length; use the validated bounded header.
    uint count=(uint)surface.baseMetallic.x, ownerCount=(uint)surface.baseMetallic.y;
    uint lo=surface.padding.x,n=surface.padding.y;
    if(ownerCount==0u||ownerCount>count||geometry!=0u||primitive>=surface.padding.z||n==0u||lo>=count-ownerCount||n>count-ownerCount-lo)return false;
    uint first=lo,hi=lo+n;
    while(lo<hi){uint mid=lo+(hi-lo)/2u;if(BeautySurfaces[mid].padding.x<=primitive)lo=mid+1u;else hi=mid;}
    if(lo==first)return false;
    RWBeautySurface span=BeautySurfaces[lo-1u];
    if(primitive-span.padding.x>=span.padding.y||span.padding.z>=ownerCount||span.normalStart!=count-ownerCount+span.padding.z)return false;
    owner=span.padding.z;surface=BeautySurfaces[span.normalStart];return true;
}
