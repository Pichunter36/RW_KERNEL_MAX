// VC4: viewport-scaled screen-space SVG dimension overlay with fixed hit targets.
// Geometry in mm comes only from profile_dimension_model; all colors from RW tokens.
import {profileToScreen} from './profile_camera.js';
import {describeDimensionIntent} from './twved_intent.js';
const NS='http://www.w3.org/2000/svg';
const element=(tag,attrs={})=>{const el=document.createElementNS(NS,tag);for(const [k,v] of Object.entries(attrs))el.setAttribute(k,String(v));return el};
const path=(d,className)=>element('path',{d,class:className,fill:'none','pointer-events':'none'});
const clamp=(v,a,b)=>Math.min(b,Math.max(a,v));
export function renderDimensionOverlay({annotations,cam,width,height,selectedId=null,onSelect=()=>{}}){
 const overlay=element('g',{class:'rw-dimension-layer','aria-label':'Visual dimensions'});
 const occupied=[];
 for(const [index,annotation] of annotations.entries()){
  if(index>=40)break;
  const a=profileToScreen(annotation.a,cam,width,height),b=profileToScreen(annotation.b,cam,width,height);
  if(!a.every(Number.isFinite)||!b.every(Number.isFinite))continue;
  const cx=(a[0]+b[0])/2,cy=(a[1]+b[1])/2;
  // Offset label from model geometry; keep labels on-screen and suppress collisions.
  const isV=annotation.kind==='coordinate'&&annotation.axis==='v'||annotation.kind==='delta-v';
  const isDistance=annotation.kind==='length';
  let x=clamp(cx+(isDistance?0:isV?38:0),42,width-42);
  let y=clamp(cy+(isDistance?-26:isV?0:-24),17,height-17);
  for(let attempt=0;attempt<8&&occupied.some(p=>Math.abs(p[0]-x)<94&&Math.abs(p[1]-y)<19);attempt++){
   y=clamp(y+(attempt%2===0?1:-1)*(attempt+1)*13,17,height-17);
   x=clamp(x+(attempt%2===0?5:-5),42,width-42);
  }
  if(occupied.some(p=>Math.abs(p[0]-x)<78&&Math.abs(p[1]-y)<17))continue;
  occupied.push([x,y]);
  const intent=describeDimensionIntent(annotation);
  const group=element('g',{class:'rw-dimension'+(annotation.id===selectedId?' is-selected':'')+(annotation.readonly?' is-readonly':' is-editable'),
   'data-dimension-id':annotation.id,'data-edit-intent':intent.operation,role:'button',tabindex:0,
   'aria-label':annotation.label+' · '+intent.operation+' · '+intent.explanation});
  const tip=element('title');tip.textContent=intent.operation+' · '+intent.explanation;group.append(tip);
  group.append(path(`M${a[0]} ${a[1]} L${b[0]} ${b[1]}`,'rw-dimension-line'));
  const mark=(point)=>{
   group.append(path(`M${point[0]-4} ${point[1]-4} l8 8 M${point[0]-4} ${point[1]+4} l8 -8`,'rw-dimension-tick'));
  };
  mark(a);mark(b);
  group.append(path(`M${cx} ${cy} L${x} ${y}`,'rw-dimension-leader'));
  // Text background width is an estimate to keep the UI deterministic and cheap.
  const labelWidth=Math.min(210,Math.max(60,annotation.label.length*5.7+16));
  group.append(element('rect',{x:x-labelWidth/2,y:y-11,width:labelWidth,height:22,class:'rw-dimension-label-bg'}));
  const text=element('text',{x,y:y+3.5,class:'rw-dimension-label','text-anchor':'middle'});text.textContent=annotation.label;group.append(text);
  const select=e=>{e.preventDefault();e.stopPropagation();onSelect(annotation,{x,y})};
  group.addEventListener('pointerdown',select);
  group.addEventListener('keydown',e=>{if(e.key==='Enter'||e.key===' '){select(e)}});
  overlay.append(group);
 }
 return overlay;
}
