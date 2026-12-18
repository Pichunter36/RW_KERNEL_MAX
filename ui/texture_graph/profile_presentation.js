/** Semantic cross-section diagram. Numeric authoring remains in the existing Inspector. */
export function profileDiagram(points,mode){
 if(!Array.isArray(points)||points.length!==5||!points.every(p=>Array.isArray(p)&&p.length===2&&p.every(v=>Number.isFinite(v)&&Math.abs(v)<=100000))||points.some((p,i)=>i>0&&Math.fround(Math.fround(p[0])-Math.fround(points[i-1][0]))<Math.fround(0.001))||points[4][1]!==0||!['linear','smooth'].includes(mode))return null;
 const lo=Math.min(0,...points.map(p=>p[1])),hi=Math.max(0,...points.map(p=>p[1])),span=Math.max(hi-lo,0.001),x=d=>12+216*(d-points[0][0])/(points[4][0]-points[0][0]),y=h=>12+76*(hi-h)/span;
 const xy=points.map(([d,h])=>[x(d),y(h)]),fmt=v=>Number(v.toFixed(3));let path=`M${fmt(xy[0][0])} ${fmt(xy[0][1])}`;
 for(let i=1;i<xy.length;i++){const [a,b]=xy[i-1],[c,d]=xy[i];path+=mode==='linear'?`L${fmt(c)} ${fmt(d)}`:`C${fmt(a+(c-a)/3)} ${fmt(b)} ${fmt(a+2*(c-a)/3)} ${fmt(d)} ${fmt(c)} ${fmt(d)}`;}
 return {path,knots:xy.map(p=>p.map(fmt)),zeroY:fmt(y(0)),lo,hi};
}
export function customProfileDiagram(recipe,node){
 const resolve=k=>{const v=node.inputs[k];return v?.param?recipe.parameters.find(p=>p.id===v.param)?.default:v?.value;};
 const points=Array.from({length:5},(_,i)=>resolve('knot'+i)),diagram=profileDiagram(points,resolve('customInterpolation'));
 const host=document.createElement('div');host.className='rw-sc-profile-diagram';
 if(!diagram){host.textContent='Invalid cross-section: distances must ascend; last height must be zero.';return host;}
 const {path,knots,zeroY,lo,hi}=diagram;
 // Only finite numeric geometry generated above is interpolated into the SVG.
 host.innerHTML=`<svg viewBox="0 0 240 110" role="img" aria-label="Custom physical cross-section"><path class="rw-sc-profile-axis" d="M12 ${zeroY}H228"/><path class="rw-sc-profile-line" d="${path}"/>${knots.map(([x,y])=>`<circle class="rw-sc-profile-knot" cx="${x}" cy="${y}" r="2.5"/>`).join('')}<text x="12" y="104">${points[0][0]} mm</text><text x="228" y="104" text-anchor="end">${points[4][0]} mm</text></svg><span>HEIGHT: ${lo} … ${hi} mm</span>`;return host;
}
