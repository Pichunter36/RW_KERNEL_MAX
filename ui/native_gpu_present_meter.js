/** Measured presentation rate, not requestAnimationFrame/UI frequency and not ray throughput.
 * Only actually painted DXR frames count. Idle after progressive convergence is not 0 FPS.
 */
export function createNativePresentMeter({windowMs=1200,idleMs=750}={}){
 if(!Number.isFinite(windowMs)||windowMs<=0||!Number.isFinite(idleMs)||idleMs<=0)
  throw Error('NATIVE_PRESENT_METER_WINDOW_INVALID');
 const timestamps=[];
 let latest=null;
 const trim=now=>{while(timestamps.length&&timestamps[0]<now-windowMs)timestamps.shift();};
 return {
  record(now,{renderWidth,renderHeight,viewportWidth,viewportHeight,dpr=1}={}){
   if(!Number.isFinite(now)||now<0||timestamps.length&&now<=timestamps.at(-1)||
      ![renderWidth,renderHeight,viewportWidth,viewportHeight,dpr].every(v=>Number.isFinite(v)&&v>0))
    throw Error('NATIVE_PRESENT_METER_INPUT_INVALID');
   // A new burst after inactivity must not average the long idle gap into FPS.
   if(latest&&now-latest.lastPresentAt>idleMs)timestamps.length=0;
   timestamps.push(now);trim(now);
   latest={renderWidth,renderHeight,viewportWidth,viewportHeight,dpr,lastPresentAt:now};
  },
  snapshot(now){
   if(!Number.isFinite(now)||now<0)throw Error('NATIVE_PRESENT_METER_TIME_INVALID');
   trim(now);
   const idle=!latest||now-latest.lastPresentAt>idleMs;
   const span=timestamps.length>=2?timestamps.at(-1)-timestamps[0]:0;
   const fps=!idle&&span>0?(timestamps.length-1)*1000/span:null;
   return {fps, idle, presentedInWindow:timestamps.length, ...(latest||{})};
  },
  reset(){timestamps.length=0;latest=null;}
 };
}
