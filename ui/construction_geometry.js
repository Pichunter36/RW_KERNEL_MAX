// Pure graph geometry math; coordinates are unscaled graph-local CSS pixels.
export const clamp=(v,lo,hi)=>Math.max(lo,Math.min(hi,v));
export function bezierForPorts(a,b){
 const dx=Math.max(32,Math.abs(b.x-a.x)*0.42);
 return `M ${a.x.toFixed(2)} ${a.y.toFixed(2)} C ${(a.x+dx).toFixed(2)} ${a.y.toFixed(2)} ${(b.x-dx).toFixed(2)} ${b.y.toFixed(2)} ${b.x.toFixed(2)} ${b.y.toFixed(2)}`;
}
export function graphToClientDelta(dx,dy,zoom){return [dx/zoom,dy/zoom]}
export function zoomAtPoint(oldZoom,newZoom,mouseX,mouseY,scrollLeft,scrollTop){
 const worldX=(scrollLeft+mouseX)/oldZoom,worldY=(scrollTop+mouseY)/oldZoom;
 return [worldX*newZoom-mouseX,worldY*newZoom-mouseY];
}
