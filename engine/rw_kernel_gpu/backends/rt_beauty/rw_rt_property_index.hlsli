// The shared descriptor reader is included before the RT footprint helper.
bool rwRtIndexedEvaluate(uint owner,uint semantic,RW_RT_MaterialFootprint f,out float4 value){
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
    RW_INDEX_EVALUATE(owner,semantic,rwRtMaterialSample(m,f),rwDynamicEvaluateGasProgram(source.index,source.programCount,rwDynamicExpectedKind(semantic,source.kind),f.uvMetric,f.dx,f.dy,f.coarse,f.secondary,RW_RT_Gas,f.gasHit,evaluated))
#else
    RW_INDEX_EVALUATE(owner,semantic,rwRtMaterialSample(m,f),rwDynamicEvaluateProgram(source.index,source.programCount,rwDynamicExpectedKind(semantic,source.kind),f.uvMetric,f.dx,f.dy,f.coarse,f.secondary,evaluated))
#endif
}
// Indexed TS normal has only a neutral Uniform or an admitted Fixed map.
// Do not route encoded normal through scalar/color factor+bias sampling.
bool rwRtIndexedNormalMap(uint owner,out RW_MaterialMapV8 map){
    return rwIndexedNormalMap(owner,map);
}
