/**
 * Solid+Bound occlusion fence. The beauty/quality/WebGPU compositor may leave
 * the WebGL depth buffer empty or stale even when its color image is correct.
 * Reconstruct depth from the CURRENT evaluated triangles before drawing any
 * feature/crease edges. This is a temporary legacy-viewport compatibility
 * service, NOT a second native/D3D12 depth pipeline.
 */
export function drawDepthTestedFeatureBounds(gl,{meshes,isVisible,modelFor,drawTriangles,drawEdges}){
 if(!gl||!Array.isArray(meshes)||typeof isVisible!=='function'||
   typeof modelFor!=='function'||typeof drawTriangles!=='function'||typeof drawEdges!=='function')
  throw Error('SOLID_BOUND_DEPTH_INPUT_INVALID');
 // Render to the *default* WebGL framebuffer where the line overlay lives.
 gl.bindFramebuffer(gl.FRAMEBUFFER,null);
 gl.enable(gl.DEPTH_TEST);
 gl.depthMask(true);
 gl.depthFunc(gl.LESS);
 gl.clearDepth(1);
 gl.clear(gl.DEPTH_BUFFER_BIT);
 gl.colorMask(false,false,false,false);
 gl.enable(gl.POLYGON_OFFSET_FILL);
 gl.polygonOffset(1,1);
 try{
  for(const mesh of meshes)if(isVisible(mesh))drawTriangles(mesh,modelFor(mesh));
 }finally{
  gl.disable(gl.POLYGON_OFFSET_FILL);
  gl.colorMask(true,true,true,true);
 }
 gl.depthFunc(gl.LEQUAL);
 gl.depthMask(false);
 try{
  for(const mesh of meshes)if(isVisible(mesh))drawEdges(mesh,modelFor(mesh));
 }finally{
  gl.depthMask(true);
  gl.depthFunc(gl.LEQUAL);
  gl.enable(gl.DEPTH_TEST);
 }
}
