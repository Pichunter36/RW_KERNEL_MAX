/**
 * RC18-P12: depth-only WebGL2 companion for the Wry/DXR visual.
 *
 * DirectComposition owns the opaque beauty pixels; it does not share its D3D12
 * depth buffer with WebGL. To occlude selection edges without a GPU->CPU copy,
 * rasterize the same authoritative preview triangles into *only* WebGL depth.
 * No color pixel is written by the prepass. Gizmos remain an intentional X-ray
 * interaction layer, while selected/hovered edges obey occlusion.
 */
export function drawDepthOccludedSelection(gl,{
  meshes,isVisible,modelFor,isSelected,hoverObject,
  drawTriangles,drawEdges,drawGizmo,
}) {
  gl.enable(gl.DEPTH_TEST);
  gl.depthFunc(gl.LESS);
  gl.depthMask(true);
  gl.colorMask(false,false,false,false);
  // Bias the filled surface away from the camera so its own visible edge
  // fragments survive LEQUAL despite differing line/triangle rasterization.
  gl.enable(gl.POLYGON_OFFSET_FILL);
  gl.polygonOffset(1,1);
  try {
    for(const mesh of meshes)if(isVisible(mesh)){
      drawTriangles(mesh,modelFor(mesh));
    }
  }finally{
    gl.disable(gl.POLYGON_OFFSET_FILL);
    gl.colorMask(true,true,true,true);
  }
  gl.depthMask(false);
  gl.depthFunc(gl.LEQUAL);
  try{
    for(const mesh of meshes)if(isVisible(mesh)&& (isSelected(mesh.id)||hoverObject===mesh.id)){
      drawEdges(mesh,modelFor(mesh),isSelected(mesh.id));
    }
    // Manipulators must be available even when located behind the selected
    // object. They are an explicit interaction overlay, unlike object edges.
    gl.disable(gl.DEPTH_TEST);
    drawGizmo();
  }finally{
    gl.depthMask(true);
    gl.depthFunc(gl.LEQUAL);
    gl.enable(gl.DEPTH_TEST);
  }
}
