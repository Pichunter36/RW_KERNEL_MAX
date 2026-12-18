// Pure pointer-delta -> proposed parameter value. Document commit only on release.
// Shift: fine; Alt: coarse. Clamped values never bypass native validation.
export function scrubParameterValue(symbol,start,deltaX,{fine=false,coarse=false}={}){
 if(!symbol||!Number.isFinite(start)||!Number.isFinite(deltaX)||symbol.editable!==true)throw Error('SCRUB_INVALID_PARAMETER');
 const step=({length:0.1,angle:0.25,scalar:0.01,integer:0.125})[symbol.type];
 if(step==null)throw Error('SCRUB_UNSUPPORTED_TYPE');
 const unit=step*(fine?.1:coarse?10:1);
 let next=start+deltaX*unit;
 if(symbol.type==='integer')next=Math.round(next);
 if(symbol.min!=null)next=Math.max(Number(symbol.min),next);
 if(symbol.max!=null)next=Math.min(Number(symbol.max),next);
 return Number(next.toFixed(9));
}
