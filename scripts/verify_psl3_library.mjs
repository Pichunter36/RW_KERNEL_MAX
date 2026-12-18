// Source-only independent budget estimate for the PSL-3 declarations. Native Planner is authoritative.
import fs from 'node:fs';import path from 'node:path';import assert from 'node:assert/strict';
const base=path.resolve('engine/rw_texture_engine/resources/system_library');const load=p=>JSON.parse(fs.readFileSync(p,'utf8'));const catalog=load(path.join(base,'catalog.json'));const modules=new Map(catalog.modules.map(x=>[x.revisionSha256,load(path.join(base,'modules',x.moduleId+'.json')).recipe]));const registry=new Map(load(path.join(base,'../RW_PROCEDURAL_TEXTURE_NODE_REGISTRY_0_2.json')).operators.map(o=>[o.id,o]));
function estimate(p){
 const family=load(path.join(base,'families',p.familyRef.familyId+'.json')).recipe,nodes=new Map();
 function expand(recipe,overrides,namespace){
  const values={...Object.fromEntries(recipe.parameters.map(q=>[q.id,q.default])),...overrides},calls=new Map();
  const arg=a=>a.param?{value:values[a.param]}:a.node?(calls.has(a.node)?calls.get(a.node)[a.port]:{node:namespace+a.node,port:a.port}):a;
  for(const n of recipe.nodes.filter(n=>n.op==='recipe.call@1')){const key=recipe.dependencies[n.inputs.recipe.dependency].ref.resourceUid.slice('system_recipe_revision_'.length),child=modules.get(key);assert.ok(child);const ov=Object.fromEntries(Object.entries(n.inputs).filter(([k])=>k.startsWith('p.')).map(([k,v])=>[k.slice(2),arg(v).value]));calls.set(n.id,expand(child,ov,namespace+n.id+'/'));}
  for(const n of recipe.nodes.filter(n=>n.op!=='recipe.call@1'))nodes.set(namespace+n.id,{op:n.op,inputs:Object.fromEntries(Object.entries(n.inputs).map(([k,v])=>[k,arg(v)]))});
  return Object.fromEntries([...recipe.outputs,...(recipe.compositeExports??[])].map(o=>[o.id,arg(o.source)]));
 }
 const outputs=Object.values(expand(family,p.defaults,'')),needed=new Set(),seen=new Set(),schedule=[];
 const parents=id=>registry.get(nodes.get(id).op).inputs.map(q=>nodes.get(id).inputs[q.id]).filter(a=>a.node).map(a=>a.node);
 function visit(id,set,order){if(set.has(id))return;assert.ok(nodes.has(id));set.add(id);for(const k of parents(id))visit(k,set,order);order.push(id);}
 for(const o of outputs)visit(o.node,needed,[]);for(const id of nodes.keys())visit(id,seen,schedule);
 const shapes=new Map(),exec=[],uses=new Map();let workPerPixel=0,fields=0,peak=0,shapeCost=0,live=0;
 const key=a=>a.node+':'+a.port,inc=a=>uses.set(key(a),(uses.get(key(a))??0)+1),fieldArgs=(n,sig)=>sig.inputs.filter(q=>q.type.startsWith('F.')&&n.inputs[q.id].node).map(q=>n.inputs[q.id]);for(const o of outputs)inc(o);
 for(const id of schedule){const n=nodes.get(id),op=n.op,ins=n.inputs,sig=registry.get(op);assert.ok(sig);
  if(sig.outputs[0].type.startsWith('S.')){const primitive={'shape2.circle@1':1,'shape2.rectangle@1':1,'shape2.roundedRect@1':1,'shape2.ring@1':1,'shape2.polygon@1':8,'shape2.slot@1':2,'shape2.ellipse@1':3};let cost=primitive[op];if(op==='array.linear@1')cost=ins.arrayCount.value*(shapes.get(ins.shape.node)+3)+1;else if(['shape2.translate@1','shape2.rotate@1','shape2.scale@1'].includes(op))cost=shapes.get(ins.shape.node)+(op==='shape2.translate@1'?2:4);else if(['shape2.union@1','shape2.intersection@1','shape2.difference@1'].includes(op))cost=1+shapes.get(ins.a.node)+shapes.get(ins.b.node);assert.ok(Number.isFinite(cost)&&cost<=1024,op);shapes.set(id,cost);shapeCost=Math.max(shapeCost,cost);continue;}
  if(!needed.has(id))continue;let cost=16;if(op==='shape2.distance@1')cost=16*shapes.get(ins.shape.node);else if(op.startsWith('profile.'))cost=128;else if(op==='height.normal@1')cost=32;else assert.ok(['sdf.mask@1','mask.union@1','height.add@1','height.max@1','mask.colorize@1','mask.toScalar@1','field.constant.float@1','math.mix@1','height.encode@1'].includes(op),op);assert.ok(Number.isFinite(cost));workPerPixel+=cost;fields+=sig.outputs.length;exec.push(id);for(const a of fieldArgs(n,sig))inc(a);
 }
 for(const id of exec){const n=nodes.get(id),sig=registry.get(n.op);peak=Math.max(peak,live+sig.outputs.length);for(const o of sig.outputs)if((uses.get(id+':'+o.id)??0)>0)live++;for(const a of fieldArgs(n,sig)){const k=key(a),remaining=uses.get(k)-1;uses.set(k,remaining);if(remaining===0)live--;}}
 return {id:p.presetId,nodes:nodes.size,exec:exec.length,workPerPixel,fields,peak,shapeCost};
}
const presets=catalog.presets.filter(x=>/^[kj]\d\d_/.test(x.presetId)).map(pin=>estimate(load(path.join(base,'presets',pin.presetId+'.json'))));assert.equal(presets.length,26);for(const p of presets){assert.ok(p.nodes<=256&&p.shapeCost<=1024&&p.workPerPixel*1024**2<=8e9&&p.workPerPixel*4096**2<=128e9&&p.fields*16+16<=512&&p.peak*256+16<=4096,p.id+' budget');}const max=Object.fromEntries(['nodes','exec','workPerPixel','fields','peak','shapeCost'].map(k=>[k,Math.max(...presets.map(p=>p[k]))]));console.log(JSON.stringify({presets,max}));
