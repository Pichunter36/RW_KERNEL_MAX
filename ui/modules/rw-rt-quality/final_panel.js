// FINAL job settings belong to the main settings panel, never to the image viewer.
import {isValidHdrFullReceipt,isFinalHdrReceipt} from '../../render_viewer/codec.js';
export const FINAL_SETTINGS_KEY='rw.kernel.max.final.settings.v1';
export const FINAL_PRESETS=Object.freeze({DRAFT:Object.freeze({spp:128,depth:3,adaptive:false}),PRODUCTION:Object.freeze({spp:2048,depth:8,adaptive:true}),REFERENCE:Object.freeze({spp:16384,depth:12,adaptive:false})});
export const FINAL_DEFAULT=Object.freeze({width:1920,height:1080,spp:512,depth:5,adaptive:false});
export function validFinalSettings(s){return !!s&&typeof s.adaptive==='boolean'&&[s.width,s.height,s.spp,s.depth].every(Number.isInteger)&&s.width>=16&&s.height>=16&&s.width<=4096&&s.height<=4096&&s.width*s.height<=8400000&&s.spp>=16&&s.spp<=16384&&s.spp%16===0&&s.depth>=1&&s.depth<=12;}
export function finalPreset(s){return Object.keys(FINAL_PRESETS).find(k=>s.spp===FINAL_PRESETS[k].spp&&s.depth===FINAL_PRESETS[k].depth&&s.adaptive===FINAL_PRESETS[k].adaptive)||'CUSTOM';}
export function createFinalPanel({host,invoke,storage,onChange=()=>{},onProgress=()=>{}}){
 let saved=FINAL_DEFAULT;try{const prior=JSON.parse(storage?.getItem(FINAL_SETTINGS_KEY)||'null');if(prior){const s={adaptive:false,...prior};if(validFinalSettings(s))saved=s;}}catch{}
 let denoiseMode='RAW';try{if(storage?.getItem(FINAL_SETTINGS_KEY+'.denoise')==='true')denoiseMode=storage?.getItem(FINAL_SETTINGS_KEY+'.denoiseDevice')==='CUDA'?'CUDA':'OIDN';}catch{}
 let adaptive=saved.adaptive,running=false,ready=false,jobId=0,baseline=0,cancelRequested=false,polling=false,epoch=0;
 const el=(tag,text='')=>{const n=document.createElement(tag);n.textContent=text;return n;};
 const field=(label,control)=>{const n=el('label');n.className='rw-final-field';n.append(el('span',label),control);return n;};
 const pair=(...items)=>{const n=el('div');n.className='rw-final-pair';n.append(...items);return n;};
 const buttonGroup=(label,items,kind)=>{const n=el('div');n.className=`rw-final-options rw-final-${kind}`;n.setAttribute('role','group');n.setAttribute('aria-label',label);const buttons={};for(const [value,text] of items){const b=el('button',text);b.type='button';b.title=value==='CUSTOM'?'Manual numeric settings':value;b.setAttribute('aria-pressed','false');buttons[value]=b;n.append(b);}return {node:n,buttons};};
 const profile=buttonGroup('Quality profile',Object.keys(FINAL_PRESETS).concat('CUSTOM').map(k=>[k,k]),'profiles');
 const format=buttonGroup('Output format',[['640x360','360p'],['1920x1080','FHD'],['2560x1440','QHD'],['3840x2160','UHD'],['2160x3840','VERT'],['CUSTOM','CUSTOM']],'formats');
 const sampling=buttonGroup('Sampling policy',[['UNIFORM','UNIFORM'],['ADAPTIVE','ADAPTIVE']],'sampling');
 const denoising=buttonGroup('Final image processing',[['RAW','RAW'],['OIDN','OIDN CPU'],['CUDA','OIDN GPU']],'denoising');
 const fields={};for(const [k,min,max,step] of [['width',16,4096,1],['height',16,4096,1],['spp',16,16384,16],['depth',1,12,1]]){const n=el('input');n.type='number';n.min=min;n.max=max;n.step=step;n.value=saved[k];fields[k]=n;}
 const start=el('button','RENDER'),cancel=el('button','CANCEL'),viewer=el('button','OPEN VIEWER');for(const b of [start,cancel,viewer])b.type='button';
 const actions=el('div');actions.className='rw-final-actions';actions.append(start,cancel,viewer);
 const progress=el('progress');progress.max=1;progress.value=0;progress.setAttribute('aria-label','Final render progress');
 const status=el('div','IDLE · FP32 RAW');status.className='rw-final-status';status.setAttribute('role','status');
 const budget=el('div');budget.className='rw-final-note';
 const heading=text=>{const n=el('div',text);n.className='rw-final-section-title';return n;};
 host.append(heading('QUALITY PROFILE'),profile.node,heading('OUTPUT SIZE'),format.node,pair(field('W · px',fields.width),field('H · px',fields.height)),heading('SAMPLING / LIGHT PATH'),pair(field('SPP',fields.spp),field('Depth',fields.depth)),sampling.node,budget,heading('FINAL DENOISING · HIGH'),denoising.node,heading('RENDER JOB'),actions,progress,status);
 denoising.buttons.OIDN.title='OIDN HIGH · CPU';denoising.buttons.CUDA.title='OIDN HIGH · NVIDIA CUDA (requires supported GPU)';
 const read=()=>({...Object.fromEntries(Object.entries(fields).map(([k,n])=>[k,Number(n.value)])),adaptive});
 function sync(){const s=read(),valid=validFinalSettings(s);const preset=finalPreset(s),f=`${s.width}x${s.height}`,fmt=Object.hasOwn(format.buttons,f)?f:'CUSTOM';
  for(const [group,value] of [[profile,preset],[format,fmt],[sampling,adaptive?'ADAPTIVE':'UNIFORM'],[denoising,denoiseMode]])for(const [k,b] of Object.entries(group.buttons)){b.setAttribute('aria-pressed',String(k===value));b.disabled=running||k==='CUSTOM';}
  budget.textContent=valid?`${(s.width*s.height/1e6).toFixed(2)} MP · Native HDR · ${adaptive?'Adaptive · min 224':'Uniform'}${s.depth>5?' · Roulette':''}`:'INVALID · ≤8.4 MP / SPP ×16 / depth 1–12';
  for(const n of Object.values(fields))n.disabled=running;
  start.disabled=running||!ready||!valid||typeof invoke!=='function';cancel.disabled=!running||!jobId||cancelRequested;viewer.disabled=typeof invoke!=='function';
  if(valid)try{storage?.setItem(FINAL_SETTINGS_KEY,JSON.stringify(s));storage?.setItem(FINAL_SETTINGS_KEY+'.denoise',String(denoiseMode!=='RAW'));storage?.setItem(FINAL_SETTINGS_KEY+'.denoiseDevice',denoiseMode==='CUDA'?'CUDA':'CPU');}catch{}
 }
 for(const [k,b] of Object.entries(profile.buttons))if(k!=='CUSTOM')b.addEventListener('click',()=>{if(running)return;const s=FINAL_PRESETS[k];fields.spp.value=s.spp;fields.depth.value=s.depth;adaptive=s.adaptive;if(k==='REFERENCE')denoiseMode='RAW';sync();onChange();});
 for(const [k,b] of Object.entries(format.buttons))if(k!=='CUSTOM')b.addEventListener('click',()=>{if(running)return;const [w,h]=k.split('x');fields.width.value=w;fields.height.value=h;sync();onChange();});
 for(const [k,b] of Object.entries(sampling.buttons))b.addEventListener('click',()=>{if(running)return;adaptive=k==='ADAPTIVE';sync();onChange();});
 for(const [k,b] of Object.entries(denoising.buttons))b.addEventListener('click',()=>{if(running)return;denoiseMode=k;sync();onChange();});
 for(const n of Object.values(fields)){n.addEventListener('input',sync);n.addEventListener('change',()=>{sync();onChange();});}
 const showViewer=()=>invoke('rw_render_viewer_open');
 viewer.addEventListener('click',()=>{void showViewer().catch(e=>{status.textContent=String(e);onChange();});});
 async function poll(){if(!running||polling)return;polling=true;const current=epoch;try{const s=await invoke('rw_render_viewer_final_status');if(!running||current!==epoch||s.jobId<=baseline)return;
  if(s.state===1||s.state===2){const first=jobId===0;jobId=s.jobId;progress.max=s.targetSpp;progress.value=s.samples;status.textContent=`${cancelRequested?'CANCELLING':s.state===1?'QUEUED':'RENDERING'} · ${s.samples}/${s.targetSpp} ${adaptive?'PASSES':'SPP'}`;sync();if(first)onChange();else onProgress();}
  else if(s.state===3&&s.jobId===jobId){progress.value=progress.max;status.textContent='SAVING EXR…';cancelRequested=true;sync();onProgress();}
 }catch{}finally{polling=false;}}
 cancel.addEventListener('click',()=>{if(!running||!jobId||cancelRequested)return;const current=epoch;cancelRequested=true;sync();status.textContent='CANCELLING…';onChange();void invoke('rw_render_viewer_final_cancel',{jobId}).catch(e=>{if(current===epoch&&running){cancelRequested=false;sync();status.textContent=String(e);onChange();}});});
 start.addEventListener('click',async()=>{const settings=read();if(running||!ready||!validFinalSettings(settings))return;running=true;jobId=0;cancelRequested=false;baseline=0;++epoch;progress.max=settings.spp;progress.value=0;status.textContent='QUEUED';sync();onChange();let timer;
  try{const before=await invoke('rw_render_viewer_final_status');baseline=before.jobId||0;if(before.state===1||before.state===2)throw Error('FINAL_JOB_ALREADY_ACTIVE');
   await showViewer(); // Open before submitting the immutable Final Job.
   const pending=invoke('rw_render_viewer_final_render',{settings,denoise:denoiseMode!=='RAW',denoiseDevice:denoiseMode==='CUDA'?'CUDA':'CPU'});timer=setInterval(()=>{void poll()},250);
   const r=await pending;if(!isValidHdrFullReceipt(r)||!isFinalHdrReceipt(r)||r.spp!==settings.spp||r.width!==settings.width||r.height!==settings.height||r.finalDepth!==settings.depth)throw Error('FINAL_RECEIPT_INVALID');
   progress.value=settings.spp;status.textContent=r.finalDenoiseError?'RAW COMPLETE · '+r.finalDenoiseError:r.finalDenoise?`COMPLETE · OIDN ${r.finalDenoise.device} · FP32 EXR`:r.finalSampling?`COMPLETE · ${ (r.finalSampling.sampleTotal/(settings.width*settings.height)).toFixed(1)} SPP avg · FP32 EXR`:'COMPLETE · FP32 EXR';
  }catch(e){status.textContent=String(e).includes('CANCELLED')?'CANCELLED':'FAILED · '+String(e);}
  finally{clearInterval(timer);++epoch;running=false;jobId=0;cancelRequested=false;sync();onChange();}
 });
 sync();return {setReady(v){if(ready!==v){ready=v;sync();}},isRunning:()=>running};
}
