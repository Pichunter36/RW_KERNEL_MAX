/** RW Orientation Navigator 1.2: pure, renderer-independent Z-up view layout.
 * Snapshots remain stationary while shown. Standard views preserve exact axis rows.
 */
export const STANDARD_CAMERA_POSES=Object.freeze({
 front:[0,0],back:[Math.PI,0],left:[Math.PI/2,0],right:[-Math.PI/2,0],
 top:[0,Math.PI/2],bottom:[0,-Math.PI/2],
});
// View names describe the side from which the camera observes the scene.
// FRONT preset looks along +Y from -Y; BACK looks along -Y from +Y.
// Consequently the positive world-Y axis is the BACK direction, not FRONT.
export const NAV_DIRECTIONS=Object.freeze({
 right:[1,0,0],left:[-1,0,0],front:[0,-1,0],back:[0,1,0],
 top:[0,0,1],bottom:[0,0,-1],
});
const ORDER=['top','right','bottom','left','front','back'];
export const NAV_LABEL_WIDTH=Object.freeze({top:34,right:39,bottom:46,left:36,front:42,back:40});
export const NAV_LABEL_HEIGHT=23;
const MARGIN=4,BOUND=67;
const opposite={front:'back',back:'front',left:'right',right:'left',top:'bottom',bottom:'top'};
const wrap=a=>Math.atan2(Math.sin(a),Math.cos(a));
const finite=(x,name)=>{if(!Number.isFinite(x))throw Error('RW_ORIENTATION_'+name+'_INVALID');return x;};
export function standardCameraView({yaw,pitch}={}){
 finite(yaw,'YAW');finite(pitch,'PITCH');
 for(const [name,[y,p]] of Object.entries(STANDARD_CAMERA_POSES))
  if(Math.abs(wrap(yaw-y))<1e-5&&Math.abs(pitch-p)<1e-5)return name;
 return null;
}
export function projectNavigationAxes({yaw,pitch}){
 finite(yaw,'YAW');finite(pitch,'PITCH');
 const right=[Math.cos(yaw),-Math.sin(yaw),0];
 const up=[Math.sin(yaw)*Math.sin(pitch),Math.cos(yaw)*Math.sin(pitch),Math.cos(pitch)];
 const result={};for(const [name,axis] of Object.entries(NAV_DIRECTIONS)){
  result[name]=Object.freeze({x:axis.reduce((s,a,i)=>s+a*right[i],0),
   y:-axis.reduce((s,a,i)=>s+a*up[i],0)});
 }return Object.freeze(result);
}
export function navigationLabelOverlap(a,b,gap=0){
 return Math.abs(a.x-b.x)<(NAV_LABEL_WIDTH[a.name]+NAV_LABEL_WIDTH[b.name])/2+gap &&
  Math.abs(a.y-b.y)<NAV_LABEL_HEIGHT+gap;
}
const clamp=v=>Math.max(-BOUND,Math.min(BOUND,v));
/** Move only on the axis which clears overlap with least deformation.
 * Crucially never repel exact standard-view compass labels: their positions
 * are already separated and must not acquire an unwanted vertical drift.
 */
function separateOrbitLabels(entries){
 for(let iteration=0;iteration<100;iteration++){
  let moved=false;
  for(let i=0;i<entries.length;i++)for(let j=i+1;j<entries.length;j++){
   const a=entries[i],b=entries[j],dx=b.x-a.x,dy=b.y-a.y;
   const overlapX=(NAV_LABEL_WIDTH[a.name]+NAV_LABEL_WIDTH[b.name])/2+MARGIN-Math.abs(dx);
   const overlapY=NAV_LABEL_HEIGHT+MARGIN-Math.abs(dy);
   if(overlapX<=0||overlapY<=0)continue;
   // Preserve the dominant projected orientation if possible. A predominantly
   // horizontal pair separates horizontally, never by pushing LEFT/RIGHT down.
   const horizontal=Math.abs(dx)>=Math.abs(dy)*1.25;
   const vertical=Math.abs(dy)>=Math.abs(dx)*1.25;
   const useX=horizontal || (!vertical && overlapX<=overlapY);
   const direction=(useX ? dx : dy)>=0?1:-1;
   const delta=(useX?overlapX:overlapY)/2+.08;
   if(useX){a.x=clamp(a.x-direction*delta);b.x=clamp(b.x+direction*delta);}
   else{a.y=clamp(a.y-direction*delta);b.y=clamp(b.y+direction*delta);}
   moved=true;
  }
  if(!moved)break;
 }
}
// Screen-space labels preserve projected compass directions. Exact standard
// views are locked to their axis lines; free orbit uses bounded separation.
export function orientationNavigatorLayout(view){
 const projected=projectNavigationAxes(view),current=standardCameraView(view);
 const entries=ORDER.filter(name=>name!==current).map((name,i)=>{
  const v=projected[name],norm=Math.hypot(v.x,v.y),center=Boolean(current&&name===opposite[current]);
  let x,y;
  if(center){x=0;y=0;}
  else if(norm<.12){const fallback=[[-1,-1],[1,-1],[1,1],[-1,1],[0,-1],[0,1]][i];
   const n=Math.hypot(...fallback);x=fallback[0]/n*44;y=fallback[1]/n*44;}
  else{x=v.x/norm*44;y=v.y/norm*44;}
  // Exact standard views must remain on their horizontal/vertical axes.
  // Avoid both floating point sine residuals and the old diagonal repulsion.
  if(current){if(Math.abs(v.x)<1e-8)x=0;if(Math.abs(v.y)<1e-8)y=0;}
  return {name,x,y,center,projected:{...v}};
 });
 if(!current)separateOrbitLabels(entries);
 for(const item of entries){item.x=Math.round(clamp(item.x));item.y=Math.round(clamp(item.y));
  Object.freeze(item.projected);Object.freeze(item);}
 return Object.freeze({current,entries:Object.freeze(entries)});
}
