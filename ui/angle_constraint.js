// Shared CAD-like drawing constraint: Ctrl locks each NEW segment to 0/45/90/...°.
// Anchored at the last authored vertex; no mutation of existing vertices or AST.
export function constrainOctilinear(anchor,position,ctrl=false){
 if(!ctrl||!Array.isArray(anchor)||!Array.isArray(position))return position;
 const du=position[0]-anchor[0],dv=position[1]-anchor[1];
 if(!Number.isFinite(du)||!Number.isFinite(dv))throw Error('DRAW_DIRECTION_INVALID');
 const distance=Math.hypot(du,dv);if(distance<1e-9)return [...anchor];
 const angle=Math.round(Math.atan2(dv,du)/(Math.PI/4))*(Math.PI/4);
 const u=Math.cos(angle),v=Math.sin(angle);
 // Snap the endpoint to the nearest point on the chosen infinite 45° ray.
 const projected=Math.max(0,du*u+dv*v);
 const x=anchor[0]+projected*u,y=anchor[1]+projected*v;
 return [Math.abs(x)<1e-10?0:x,Math.abs(y)<1e-10?0:y];
}
