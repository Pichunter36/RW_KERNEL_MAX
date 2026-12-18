import {compactProperty,compactHelp} from '../../graph_ui/compact_property.js';
import {scalarDisplay,componentDisplay} from '../../artist_semantics.js';
/** USS instance controls. Disposable preview during gestures; native candidate
 * admission remains the only execution authority. Reusable by Material Graph. */
import {el,btn,note,statusNote,scrubLabelled as labelled,segments,linearRGBHex,hexLinearRGB,parameterStep} from './property_controls.js';
import {mountPcsField} from './composition_inspector.js';
import {emptyComposition,materialPcsSlot,generatorControlSlots,generatorControlPort} from '../../material_composition.js';
import {configureGeneratorInstance,setGeneratorMapping,generatorMapping} from '../../scene_generator_sources.js';
const copy=v=>structuredClone(v);
const sameDefinition=(a,b)=>a?.kind===b.kind&&a?.id===b.id&&a?.revision===b.revision;
export function mountGeneratorInstanceEditor(body,{invoke,instance,sources,isCurrent,commit,preview=()=>{},cancelPreview=()=>{},onReady=()=>{},artist=false,report,pcsDocument=null,pcsProject=null,commitPcs=null}){
 body.classList.add('rw-uss-instance-editor');
 const status=statusNote('Reading accepted source interface…');body.append(status);
 let busy=false,disposed=false,timer=null;
 const alive=()=>!disposed&&body.isConnected&&isCurrent();
 const stop=()=>{if(timer!==null)clearTimeout(timer);timer=null;};
 const dispose=()=>{disposed=true;stop();cancelPreview();};
  void (async()=>{
   try{
    const receipt=await invoke('rw_uss_instance_interface',{instance,...(pcsProject?{project:pcsProject}:{})});
    if(!alive())return;
    if(receipt?.schema!=='rw.uss.interface/1'||!sameDefinition(receipt.definition,instance.definition)||receipt.interface?.recipeId!==instance.definition.id||!Array.isArray(receipt.interface.parameters))throw Error('USS_INTERFACE_RECEIPT');
    const params=receipt.interface.parameters;
    const pcsParams=new Map((receipt.pcsParameters??[]).map(p=>[p.id,p]));const doc=pcsDocument??emptyComposition();
    const controlled=generatorControlSlots(doc,instance.id).length>0;
    const overrides=copy(instance.overrides);let seed=instance.seed,tile=instance.tileSizeMm.slice(),resolution=Math.max(instance.width,instance.height);
    const checks=new Set();let {transform,address}=generatorMapping(instance);transform={...transform};
    const valid=()=>![...checks].some(n=>n.isConnected&&(!n.checkValidity()||!Number.isFinite(n.valueAsNumber)));
    function candidate(){let next=configureGeneratorInstance(sources,instance.id,{overrides,seed,tileSizeMm:tile,resolution});return setGeneratorMapping(next,instance.id,transform,address);}
    // Coalesce input at frame cadence, not after 250 ms of inactivity. The
    // native preview renderer retains only one in-flight job and latest pending state.
    function queue(){if(controlled||timer!==null||!alive()||busy||!valid())return;timer=setTimeout(()=>{timer=null;if(alive()&&valid()&&!busy){try{preview(candidate());}catch(e){report(String(e),true);}}},16);}
    async function accept(){stop();if(busy||!alive())return;if(!valid()){cancelPreview();report('GENERATOR · invalid parameter value.',true);return;}
     let next;try{next=candidate();}catch(e){cancelPreview();report(String(e),true);return;}
     if(JSON.stringify(next)===JSON.stringify(sources)){cancelPreview();return;}
     busy=true;status.textContent='Updating connected materials…';try{await commit(next);}finally{busy=false;if(!disposed)cancelPreview();}
    }
    function numeric(value,change,{min,max,integer=false,label}={}){
     const n=el('input','rw-tg-number');n.type='number';n.required=true;n.dataset.scrubInteger=String(integer);n.step=integer?'1':'any';n.value=String(value);if(Number.isFinite(min))n.min=String(min);if(Number.isFinite(max))n.max=String(max);n.setAttribute('aria-label',label??'Value');
     n.addEventListener('input',()=>{if(n.checkValidity()&&Number.isFinite(n.valueAsNumber)){change(n.valueAsNumber);queue();}});n.addEventListener('change',()=>void accept());n.addEventListener('keydown',e=>{if(e.key==='Escape'){e.preventDefault();e.stopPropagation();n.value=String(value);change(value);stop();cancelPreview();}});checks.add(n);return n;
    }
    function color(value,change,label){const n=el('input');n.type='color';n.value=linearRGBHex(value);n.setAttribute('aria-label',label);n.addEventListener('input',()=>{change(hexLinearRGB(n.value));queue();});n.addEventListener('change',()=>void accept());return n;}
    function parameter(p){
     const panel=el('div','rw-me-form-field'),label=scalarDisplay(p).label,tools=el('div','mp-detail-row'),control=el('div','rw-pt-vector');
     const inherited=note(''),reset=btn('Reset',()=>{delete overrides[p.id];draw();void accept();});reset.title='Use source default';
     const current=()=>Object.hasOwn(overrides,p.id)?overrides[p.id]:p.default;
     const mark=()=>{inherited.textContent=Object.hasOwn(overrides,p.id)?'Override':'Source default';reset.disabled=!Object.hasOwn(overrides,p.id);};
     const put=v=>{if(!Object.hasOwn(instance.overrides,p.id)&&JSON.stringify(v)===JSON.stringify(p.default))delete overrides[p.id];else overrides[p.id]=copy(v);mark();};
     const component=(i,v)=>{const a=copy(current());a[i]=v;put(a);};
     function draw(){for(const n of control.querySelectorAll('input'))checks.delete(n);control.replaceChildren();const v=current();mark();
      if(p.type==='U.bool')control.append(segments(['OFF','ON'],v?'ON':'OFF',x=>{put(x==='ON');draw();void accept();}));
      else if(p.type==='U.enum')control.append(segments(p.values??[],v,x=>{put(x);draw();void accept();}));
      else if(['U.int','U.float'].includes(p.type)){
       const d=scalarDisplay(p),display=d.toDisplay(v);const n=numeric(display,x=>put(d.fromDisplay(x)),{min:d.min,max:d.max,integer:p.type==='U.int',label});
       if(Number.isFinite(p.min)&&Number.isFinite(p.max)&&p.max>p.min){const range=el('input','mp-texture-range');range.type='range';range.min=String(d.min);range.max=String(d.max);range.step=String(parameterStep({min:d.min,max:d.max,step:d.step,integer:p.type==='U.int'}));range.value=String(display);range.setAttribute('aria-label',label+' slider');range.addEventListener('input',()=>{n.value=range.value;n.dispatchEvent(new Event('input',{bubbles:true}));});range.addEventListener('change',()=>void accept());const cancelRange=()=>{range.value=String(display);n.value=String(display);put(v);stop();cancelPreview();};range.addEventListener('pointercancel',cancelRange);range.addEventListener('keydown',e=>{if(e.key==='Escape'){e.preventDefault();e.stopPropagation();cancelRange();}});n.addEventListener('input',()=>{if(n.checkValidity())range.value=n.value;});control.append(labelled(label,range,n));}
       else control.append(labelled(label,n));
      }
      else if(['U.color3','U.color4','U.vec2','U.vec3','U.ivec2'].includes(p.type)){
       const isColor=['U.color3','U.color4'].includes(p.type),fields=[];let picker;
       const sync=()=>{if(picker)picker.value=linearRGBHex(current());};
       if(isColor){picker=color(v,c=>{put(p.type==='U.color4'?[...c,current()[3]]:c);fields.forEach(({n,d},i)=>{if(i<3)n.value=String(d.toDisplay(current()[i]));});},label);control.append(labelled(label,picker));}
       v.forEach((x,i)=>{const d=componentDisplay(p,i),n=numeric(d.toDisplay(x),y=>{component(i,d.fromDisplay(y));sync();},{integer:p.type==='U.ivec2',min:d.min,max:d.max,label:d.label});fields.push({n,d});control.append(labelled(d.label,n));});
      }
      else if(p.type==='U.ramp')v.forEach((stop,i)=>{const update=(key,x)=>{const next=copy(current());next[i][key]=x;put(next);};control.append(labelled('Stop '+(i+1),numeric(stop.position,x=>update('position',x),{min:0,max:1,label:label+' stop '+i}),color(stop.color,x=>update('color',x),label+' stop '+i)));});
      else control.append(note('Unsupported parameter: '+p.type));
     }
     tools.classList.add('rw-uss-inheritance');if(!['U.int','U.float'].includes(p.type))tools.append(el('span','',label));tools.append(inherited,reset);panel.append(tools,control);panel.title=p.tooltip??label;draw();return panel;
    }
    body.replaceChildren(status,compactHelp('Source details',instance.name+' · '+instance.definition.revision+' · Changes update connected materials. Reset restores source defaults.'));status.textContent=artist?'Ready':'Ready · Live preview';
    if(receipt.headRevision&&receipt.headRevision!==instance.definition.revision)body.append(note('A newer local source revision is available. Use Update Source when ready.'));
    const pair=(label,unit,values)=>{const box=el('div','rw-tg-vector');for(const [axis,value] of values){const part=el('label','rw-compact-component');part.append(el('span','',axis),value);box.append(part);}return compactProperty({label,unit,value:box});};
    body.append(pair('Tile','mm',[['U',numeric(tile[0],x=>tile[0]=x,{min:1,max:10000,label:'Tile U'})],['V',numeric(tile[1],x=>tile[1]=x,{min:1,max:10000,label:'Tile V'})]]),compactProperty({label:'Seed',value:numeric(seed,x=>seed=x,{min:0,max:4294967295,integer:true,label:'Seed'})}),compactProperty({label:'Max extent',unit:'px',value:numeric(resolution,x=>resolution=x,{min:1,max:1024,integer:true,label:'Resolution'})}));
    const mappingPanel=el('div','rw-me-form-field');mappingPanel.append(note('MAPPING · shared by all outputs and consumers'));
    mappingPanel.append(compactProperty({label:'Rotation',unit:'°',value:numeric(transform.rotationDeg,x=>transform.rotationDeg=x,{min:-180,max:180,label:'Rotation'})}),pair('Offset','cycles',[['U',numeric(transform.offsetU,x=>transform.offsetU=x,{min:-1,max:1,label:'Offset U'})],['V',numeric(transform.offsetV,x=>transform.offsetV=x,{min:-1,max:1,label:'Offset V'})]]));
    const addressRow=el('div');function drawAddress(){addressRow.replaceChildren(segments(['Source','Wrap','Clamp','Mirror'],address[0].toUpperCase()+address.slice(1),v=>{address=v.toLowerCase();drawAddress();void accept();}));}drawAddress();mappingPanel.append(labelled('Address',addressRow));body.append(mappingPanel);
    for(const p of params){
     const descriptor=pcsParams.get(p.id),port=generatorControlPort(p.id),slot=materialPcsSlot(doc,instance.id,port);
     if(descriptor&&commitPcs){
      const meta={...p,...descriptor,label:p.label??p.id},control=slot?.control??{local:Object.hasOwn(instance.overrides,p.id)?{kind:'literal',value:copy(instance.overrides[p.id])}:{kind:'default'}};
      mountPcsField(body,{nodeId:instance.id,port,meta,control,parameters:doc.controls.parameters,pcsDocument:doc,effective:receipt.effectiveOverrides?.[p.id]??descriptor.default,disabled:false,commitPcs:async command=>{if(!alive()||busy)return;busy=true;try{await commitPcs(command);}finally{busy=false;}}});
     }else if(slot){body.append(note((p.label??p.id)+' · controlled parameter unavailable'));}
     else body.append(parameter(p));
    }onReady();
   }catch(e){if(alive()){status.textContent=artist?'Source unavailable':String(e);status.title=String(e);report('GENERATOR · '+String(e),true);}}
  })();
 return dispose;
}
