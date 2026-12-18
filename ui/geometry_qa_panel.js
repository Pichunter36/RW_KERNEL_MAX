// S189A: experimental geometry/texture controls belong only to DIAGNOSTIC.
// Native commands remain the sole authoring authority. No new persisted QA state.
import {makeFrameQaSource} from './authored_uv_source.js';

export function createGeometryQaPanel({document,object,getScene,isVisible,dispatch,confirm,message}){
 const panel=document.createElement('section');panel.dataset.geometryQa='';
 const text=(tag,value,cls)=>{const node=document.createElement(tag);node.textContent=value;if(cls)node.className=cls;return node;};
 panel.append(text('h3','GEOMETRY / MATERIAL QA'));
 panel.append(text('p','Diagnostic only · commands modify the selected object and can be undone.','placeholder'));
 if(!object){panel.append(text('p','Select a mesh object.','placeholder'));return panel;}
 const target=object.id;
 const revision=getScene().revision;
 const hasSource=Object.hasOwn(object,'rwAuthoredUvSource');
 const hasUvQa=Object.hasOwn(object,'rwUvQaFixture');
 panel.append(text('p',`Target: ${object.name||target}`,'placeholder'));
 const current=()=>isVisible()&&getScene().revision===revision&&getScene().selected===target;
 let busy=false;
 const buttons=[];
 function button(label,action){
  const el=text('button',label,'inspector-action');el.type='button';buttons.push(el);
  el.addEventListener('click',async()=>{
   if(busy)return;
   if(!current()){message('RW_QA189_STALE_SELECTION_OR_REVISION',true);return;}
   busy=true;for(const b of buttons)b.disabled=true;
   try{await action();}catch(error){message(String(error),true);}
   finally{busy=false;for(const b of buttons)b.disabled=false;}
  });return el;
 }
 const row=()=>{const el=document.createElement('div');el.className='kv';return el;};
 if((object.typeId==='rw.geometry.box'&&!hasSource)||hasUvQa){
  const uv=row();uv.append(text('span',hasUvQa?`UV QA · ${object.rwUvQaFixture}`:'UV QA'));
  if(object.typeId==='rw.geometry.box'&&!hasSource){
   uv.append(button('UV QA · Chart A',()=>dispatch('object.uv_qa_a',target)),button('UV QA · Chart B',()=>dispatch('object.uv_qa_b',target)));
  }
  if(hasUvQa)uv.append(button('CLEAR',()=>dispatch('object.uv_qa_clear',target)));
  panel.append(uv);
 }
 if((object.capabilities||[]).includes('geometry.mesh')||hasSource){
  const frames=row();const label=text('span','FRAME QA');label.title='A baseline; B changes tangent only; N changes normal only. Fixed 500 mm test chart.';frames.append(label);
  for(const variant of ['A','B','N'])frames.append(button(variant,async()=>{
   if(!confirm(`Replace the current UV / N/T source with diagnostic Frame QA ${variant}?`))return;
   if(!current())throw Error('RW_FRAME188_STALE_SELECTION_OR_REVISION');
   const template=await dispatch('object.uv_authored_template',target);
   if(!current())throw Error('RW_FRAME188_STALE_SELECTION_OR_REVISION');
   if(!template)return;
   const source=makeFrameQaSource(template,variant);
   const result=await dispatch('object.uv_authored_set',target,{source,expectedRevision:revision});
   if(result?.objects)message('FRAME QA · '+variant);
  }));
  panel.append(frames);
  panel.append(text('p','A / B / N: same test UV, fixed 500 mm reference. Normal Map detail depends on object size and Repeat.','placeholder'));
  if(hasSource){
   const mikk=row();mikk.append(text('span','MikkTSpace'),button('GENERATE TANGENTS',async()=>{
    const prompt=object.rwAuthoredUvSource?.frames?'Regenerate tangents using original MikkTSpace? Existing UV and normals will be preserved.':'Generate MikkTSpace tangents and flat geometric normals for the attached UV?';
    if(!confirm(prompt))return;
    if(!current())throw Error('RW_MIKK190_STALE_SELECTION_OR_REVISION');
    const result=await dispatch('object.uv_mikk_generate',target,{expectedRevision:revision});
    if(result?.objects)message('MikkTSpace · tangents generated');
   }));panel.append(mikk);
   const clear=row();clear.append(text('span','Attached UV / N/T'),button('CLEAR',async()=>{
    if(!confirm('Remove the entire attached UV / N/T source?'))return;
    if(!current())throw Error('RW_QA189_STALE_SELECTION_OR_REVISION');
    await dispatch('object.uv_authored_clear',target);
   }));panel.append(clear);
  }
 }
 return panel;
}
