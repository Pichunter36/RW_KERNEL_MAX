// Pure read-only presentation. Native monotonic job time is not inferred from EXR timestamps.
import {isFinalHdrReceipt} from './codec.js';
export function formatElapsed(ms){
 if(!Number.isFinite(ms)||ms<0)return '—';
 const seconds=Math.floor(ms/1000),h=Math.floor(seconds/3600),m=Math.floor(seconds/60)%60,s=seconds%60;
 return `${String(h).padStart(2,'0')}:${String(m).padStart(2,'0')}:${String(s).padStart(2,'0')}`;
}
export function formatDenoiseElapsed(ms){
 if(!Number.isFinite(ms)||ms<0)return '—';
 return ms<1000?`${ms} ms`:`${(ms/1000).toFixed(3)} s`;
}
const metrics=[
 ['Image',r=>r.id],['Result',r=>r.finalDenoise?`OIDN HIGH · ${r.finalDenoise.device}`:'RAW'],['Resolution',r=>`${r.width} × ${r.height}`],
 ['Depth',r=>String(r.finalDepth)],['Sampling',r=>r.finalSampling?(r.finalSampling.adaptive?'ADAPTIVE':'UNIFORM'):'—'],
 ['Max SPP',r=>String(r.spp)],['Avg SPP',r=>r.finalSampling?(r.finalSampling.sampleTotal/(r.width*r.height)).toFixed(1):'—'],
 ['SPP min/max',r=>r.finalSampling?`${r.finalSampling.sampleMin} / ${r.finalSampling.sampleMax}`:'—'],
 ['Converged',r=>r.finalSampling?`${(100*r.finalSampling.convergedPixels/(r.width*r.height)).toFixed(1)}%`:'—'],
 ['Render time',r=>formatElapsed(r.finalTiming?.renderElapsedMs)],['Denoise time',r=>formatDenoiseElapsed(r.finalDenoise?.elapsedMs)],
 ['Requested',r=>r.finalTiming?(r.finalTiming.denoiseRequested?`OIDN HIGH · ${r.finalTiming.denoiseDevice??'CPU'}`:'RAW'):'—'],
 ['Backend',r=>r.finalDenoise?.backend??'—'],['Source build',r=>r.finalTiming?.sourceBuild??'—'],
 ['RAW pair',r=>r.finalDenoise?.rawId??'—'],['Warning',r=>r.finalDenoiseError??'—']
];
export function finalMetadataRows(a,b=null,compare=false){
 const val=(r,f)=>isFinalHdrReceipt(r)?String(f(r)):'—';
 return [...(compare?[['Image','A','B']]:[]),...metrics.filter(([label])=>(label!=='Warning'||a?.finalDenoiseError||b?.finalDenoiseError)&&(label!=='RAW pair'||a?.finalDenoise?.rawId||b?.finalDenoise?.rawId)).map(([name,f])=>[name,val(a,f),val(b,f)])];
}
