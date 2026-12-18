import {el,btn,statusNote} from './property_controls.js';
import {compactProperty} from '../../graph_ui/compact_property.js';
import {createGeneratorFieldPreviewLoader,createMaterialFieldPreviewLoader} from '../services/generator_field_preview.js';
import {physicalFieldsFor,physicalDisplayPixels,physicalDifferencePixels} from '../services/physical_field_preview.js';
/** The selected raw Generator tile, before material UV mapping or PBR shading. */
export function mountGeneratorFieldPreview(host,{invoke,instance,project,outputs,selected,isCurrent,onSelect}){
 const panel=el('div','rw-mg-field-preview'),select=el('select','rw-tg-text'),image=el('img'),status=statusNote('');
 select.setAttribute('aria-label','Generator output');image.alt='Generator output';image.draggable=false;
 for(const o of outputs){const option=el('option','',o.id+' · '+o.semantic);option.value=o.id;select.append(option);}
 select.value=outputs.some(o=>o.id===selected)?selected:outputs[0]?.id??'';
 let url=null,disposed=false;
 const clear=()=>{image.onload=image.onerror=null;image.removeAttribute('src');if(url){URL.revokeObjectURL(url);url=null;}};
 const loader=createGeneratorFieldPreviewLoader({invoke,isCurrent:()=>!disposed&&panel.isConnected&&isCurrent(),onLoading(){clear();status.textContent='Generating native output…';},onFrame(bytes,r){url=URL.createObjectURL(new Blob([bytes],{type:'image/png'}));image.onload=()=>{if(!disposed&&isCurrent())status.textContent=`Raw tile · ${r.output.semantic} · ${r.output.encoding} · ${r.width} × ${r.height}`;};image.onerror=()=>{if(!disposed&&isCurrent()){clear();status.textContent='Preview unavailable · image decode failed';}};image.src=url;},onError(e){status.textContent='Preview unavailable · '+String(e);}});
 const load=()=>{if(select.value)void loader.load(instance,project,select.value);};
 const refresh=btn('Refresh output preview',load,false,'refresh');
 const row=el('div','rw-mg-toolbar');row.append(compactProperty({label:'Output',value:select}),refresh);
 const frame=el('div','rw-mg-field-image');frame.append(image);panel.append(row,frame,status);host.append(panel);
 select.addEventListener('change',()=>{onSelect(select.value);load();});
 load();return ()=>{disposed=true;loader.dispose();clear();panel.remove();};
}

// CPU reference of selected Material result, not a Generator tile or GPU readback.
// A single foreground job, cooperative cancel and stale-result fencing.
export function mountMaterialFieldPreview(host,{invoke,projection,isCurrent}){
 const panel=el('div','rw-mg-field-preview'),image=el('img'),status=statusNote(''),size=el('select','rw-tg-text'),plane=el('select','rw-tg-text'),readback=el('div','mp-note'),probe=el('div','mp-note'),compareDisplay=el('select','rw-tg-text'),compareRow=el('div','rw-mg-field-preview');
 image.alt='Material output · CPU reference';image.draggable=false;
 for(const n of [64,128,256,512]){const o=el('option','',n+' × '+n);o.value=String(n);size.append(o);}size.value='256';size.setAttribute('aria-label','Preview resolution');
 for(const n of [10,100,500,1000]){const o=el('option','',n+' × '+n+' mm');o.value=String(n);plane.append(o);}plane.value='100';plane.setAttribute('aria-label','Metric plane');
 const fields=physicalFieldsFor(projection.kind),enabled=el('input'),controls=el('div','rw-mg-field-preview'),semantic=el('select','rw-tg-text'),mode=el('select','rw-tg-text'),mip=el('input','rw-tg-text'),ranges=el('div','rw-mg-field-preview');
 enabled.type='checkbox';enabled.setAttribute('aria-label','Physical CPU reference');controls.hidden=true;
 for(const f of fields){const o=el('option','',`${f.label} · ${f.unit}`);o.value=f.id;semantic.append(o);}
 for(const [v,label] of [['postSample','Post-sample · CPU'],['fixed','Fixed artifact · mip'],['compare','Compare Fixed / Post-sample']]){const o=el('option','',label);o.value=v;mode.append(o);}
 for(const [v,label] of [['fixed','Fixed'],['post','Post-sample'],['difference','Absolute difference']]){const o=el('option','',label);o.value=v;compareDisplay.append(o);}compareDisplay.value='difference';compareDisplay.setAttribute('aria-label','Comparison display');compareRow.append(compactProperty({label:'Comparison display',value:compareDisplay}));compareRow.hidden=true;
 mip.type='number';mip.min='0';mip.max='31';mip.step='1';mip.value='0';mip.disabled=true;
 const authored=projection.authoredPhysicalRange??null;if(authored){enabled.checked=true;enabled.disabled=true;controls.hidden=false;semantic.value=authored.semantic;semantic.disabled=true;}
 let start=[],end=[];function resetRange(){const f=fields.find(f=>f.id===semantic.value);ranges.replaceChildren();start=[];end=[];if(!f)return;
  for(const [label,target,initial] of [['Start',start,f.start],['End',end,f.end]])for(let c=0;c<f.channels;c++){const input=el('input','rw-tg-text');input.type='number';input.step='any';input.value=String(authored?(label==='Start'?authored.start[c]:authored.end[c]):initial);input.disabled=!!authored;target.push(input);ranges.append(compactProperty({label:label+(f.channels===3?' '+['R','G','B'][c]:'')+' · '+f.unit,value:input}));input.addEventListener('change',()=>load());}}
 function request(){if(!enabled.checked)return null;const read=inputs=>Array.from({length:3},(_,i)=>i<inputs.length?inputs[i].valueAsNumber:0);return {...(authored??{semantic:semantic.value,start:read(start),end:read(end)}),mode:mode.value,mip:mip.disabled?0:mip.valueAsNumber};}
 let disposed=false,url=null,physicalFrame=null,comparison=null;const current=()=>!disposed&&panel.isConnected&&isCurrent();
 function clear(){physicalFrame=null;comparison=null;compareRow.hidden=true;probe.textContent='';readback.textContent='';readback.removeAttribute('title');image.alt='Material output · CPU reference';image.onload=image.onerror=null;image.removeAttribute('src');if(url){URL.revokeObjectURL(url);url=null;}}
 const num=v=>Number(v).toPrecision(7);
 function drawPixels(pixels,h){const canvas=document.createElement('canvas');canvas.width=h.width;canvas.height=h.height;const ctx=canvas.getContext('2d');if(!ctx)throw Error('Physical display unavailable');ctx.putImageData(new ImageData(pixels,h.width,h.height),0,0);image.src=canvas.toDataURL('image/png');}
 function renderComparison(){if(!comparison)return;const {fixed,post,stats}=comparison,h=fixed.receipt,selection=compareDisplay.value;
  drawPixels(selection==='difference'?physicalDifferencePixels(comparison):physicalDisplayPixels(selection==='fixed'?fixed:post),h);
  image.alt=selection==='difference'?'Absolute physical reference difference':'Physical CPU reference '+selection;
  readback.textContent=stats.map((s,i)=>`${h.channels===3?['R','G','B'][i]+' · ':''}bias ${num(s.bias)} / MAE ${num(s.mae)} / RMSE ${num(s.rmse)} / max |Δ| ${num(s.maxAbs)} ${h.unit}`).join(' | ');
  readback.title=`Fixed compile ${h.artifact.compileKey} · payload ${h.artifact.payloadSha256}`;
  probe.textContent=selection==='difference'?`Difference display: black = 0, white = ${num(Math.max(...stats.map(s=>s.maxAbs)))} ${h.unit}. Select a pixel for both values.`:'Select a pixel for both values and signed difference.';
 }
 compareDisplay.addEventListener('change',renderComparison);
 const loader=createMaterialFieldPreviewLoader({invoke,isCurrent:current,onLoading(){clear();status.textContent='Preparing native metric preview…';},onFrame(bytes,r){clear();url=URL.createObjectURL(new Blob([bytes],{type:'image/png'}));image.onload=()=>{if(current())status.textContent=`CPU reference · ${r.mm} mm · ${r.extent} × ${r.extent} · ${r.kind==='V.color3'?'sRGB display':r.kind==='V.normalTS'?'Signed normal display':'Linear data'}`;};image.onerror=()=>{if(current()){clear();status.textContent='Preview unavailable · image decode failed';}};image.src=url;},onPhysicalFrame(result,r){
  clear();const h=result.receipt,canvas=document.createElement('canvas');canvas.width=h.width;canvas.height=h.height;const ctx=canvas.getContext('2d');if(!ctx)throw Error('Physical display unavailable');ctx.putImageData(new ImageData(physicalDisplayPixels(result),h.width,h.height),0,0);
  physicalFrame=result;image.src=canvas.toDataURL('image/png');image.alt='Endpoint-normalized physical CPU reference';status.textContent=`CPU only · ${h.mode==='fixed'?'FP32 artifact mip '+h.mip:'Post-sample reference'} · ${r.mm} mm · ${h.width} × ${h.height} · not assigned`;
  readback.textContent=h.stats.map((s,i)=>`${h.channels===3?['R','G','B'][i]+' · ':''}min ${num(s.min)} / mean ${num(s.mean)} / max ${num(s.max)} ${h.unit}`).join(' | ');if(h.artifact)readback.title=`Compile ${h.artifact.compileKey} · payload ${h.artifact.payloadSha256}`;else readback.removeAttribute('title');probe.textContent='Select a pixel to inspect physical values · display normalized to entered endpoints.';
 },onPhysicalComparison(result,r){clear();comparison=result;compareRow.hidden=false;compareDisplay.value='difference';renderComparison();status.textContent=`CPU comparison · Fixed mip ${result.fixed.receipt.mip} vs Post-sample footprint · ${r.mm} mm · ${r.extent} × ${r.extent} · not assigned`;},onError(e){clear();status.textContent='Preview unavailable · '+String(e);}});
 const load=()=>void loader.load(projection,Number(size.value),Number(plane.value),request());
 image.addEventListener('click',e=>{if(!physicalFrame&&!comparison)return;const r=(physicalFrame??comparison.fixed).receipt,b=image.getBoundingClientRect();if(!b.width||!b.height)return;const x=Math.min(r.width-1,Math.max(0,Math.floor((e.clientX-b.left)/b.width*r.width))),y=Math.min(r.height-1,Math.max(0,Math.floor((e.clientY-b.top)/b.height*r.height))),i=(y*r.width+x)*r.channels;if(comparison){const a=comparison.fixed.values.subarray(i,i+r.channels),b=comparison.post.values.subarray(i,i+r.channels);probe.textContent=`Pixel ${x}, ${y} · Fixed ${Array.from(a,num).join(' / ')} · Post ${Array.from(b,num).join(' / ')} · Δ ${Array.from(a,(v,c)=>num(v-b[c])).join(' / ')} ${r.unit}`;}else probe.textContent=`Pixel ${x}, ${y} · ${Array.from(physicalFrame.values.subarray(i,i+r.channels),num).join(' / ')} ${r.unit}`;});
 const refresh=btn('Refresh output preview',load,false,'refresh'),row=el('div','rw-mg-toolbar'),frame=el('div','rw-mg-field-image');row.append(compactProperty({label:'Plane',value:plane}),compactProperty({label:'Resolution',value:size}),refresh);frame.append(image);panel.append(row);
 if(fields.length){panel.append(compactProperty({label:'Physical CPU reference',value:enabled}),controls);controls.append(compactProperty({label:'Physical semantic',value:semantic}),compactProperty({label:'Reference route',value:mode}),compactProperty({label:'Explicit mip',value:mip}),ranges);resetRange();enabled.addEventListener('change',()=>{controls.hidden=!enabled.checked;load();});semantic.addEventListener('change',()=>{resetRange();load();});mode.addEventListener('change',()=>{mip.disabled=mode.value==='postSample';if(mip.disabled)mip.value='0';load();});mip.addEventListener('change',load);}
 panel.append(compareRow,frame,status,readback,probe);host.append(panel);size.addEventListener('change',load);plane.addEventListener('change',load);load();
 return ()=>{disposed=true;loader.dispose();clear();panel.remove();};
}
