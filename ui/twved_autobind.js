// RW_TW-VED TW0 — pure candidate generation, not a solver or automatic write.
// One measured coordinate cannot reveal intent. Return explicit, deterministic
// proposals for review; future Quick Bind may present them to the user.
import {buildQuickBindAst} from './profile_binding_model.js';
import {evaluateExpression} from './typed_expression.js';

export const TWVED_FAMILIAR_MULTIPLIERS=Object.freeze([1,0.5,-0.5,-1,2,-2,0.25,-0.25,3,-3,4,-4]);
const complexity=new Map([[1,0],[-1,.03],[.5,.07],[-.5,.1],[2,.13],[-2,.16],[.25,.19],[-.25,.22],[3,.26],[-3,.29],[4,.36],[-4,.39]]);
export function suggestAutoBindings(coordinateMM,symbol,{limit=4}={}){
 if(typeof coordinateMM!=='number'||!Number.isFinite(coordinateMM)||Math.abs(coordinateMM)>1e10)throw Error('TWVED_COORDINATE_INVALID');
 if(!symbol?.connected||symbol.type!=='length'||!symbol.portUid)throw Error('TWVED_SOURCE_LENGTH_REQUIRED');
 const source=Number(symbol.value);
 if(!Number.isFinite(source)||Math.abs(source)>1e10)throw Error('TWVED_SOURCE_NUMBER_INVALID');
 if(Math.abs(source)<1e-10)throw Error('TWVED_ZERO_SOURCE_AMBIGUOUS');
 if(!Number.isInteger(limit)||limit<1||limit>TWVED_FAMILIAR_MULTIPLIERS.length)throw Error('TWVED_LIMIT_INVALID');
 const proposals=TWVED_FAMILIAR_MULTIPLIERS.map((multiplier,index)=>{
  const offsetMM=coordinateMM-multiplier*source;
  const ast=buildQuickBindAst({portUid:symbol.portUid,multiplier,offsetMM});
  const computed=evaluateExpression(ast,{[symbol.portUid]:{type:'length',value:source}});
  if(computed.type!=='length'||Math.abs(computed.value-coordinateMM)>Math.max(1e-8,Math.abs(coordinateMM)*1e-12))throw Error('TWVED_PREVIEW_MISMATCH');
  const normalizedOffset=Math.abs(offsetMM)/Math.max(1,Math.abs(source));
  const score=normalizedOffset+complexity.get(multiplier);
  return {portUid:symbol.portUid,parameterUid:symbol.parameterUid||null,multiplier,offsetMM,ast,score,index,valueMM:computed.value};
 });
 proposals.sort((a,b)=>a.score-b.score||a.index-b.index);
 return proposals.slice(0,limit).map(({index,...candidate})=>candidate);
}

// TW2: pure atomic authoring proposal. Each selected coordinate gets its own
// offset; typed AST and portUid are the only serialized dependency identity.
// Neither a picker nor a gesture is allowed to mutate the source document.
export function planAutoBind(profile,targets,symbol,inputs={}){
 if(!Array.isArray(targets)||!targets.length)throw Error('TWVED_TARGETS_REQUIRED');
 const next=structuredClone(profile),loops=next.elements,seen=new Set(),entries=[];
 if(!symbol?.connected||symbol.type!=='length'||!symbol.portUid)throw Error('TWVED_SOURCE_LENGTH_REQUIRED');
 const liveSource=inputs[symbol.portUid];
 if(liveSource?.type!=='length'||!Number.isFinite(liveSource.value)||Math.abs(liveSource.value-Number(symbol.value))>1e-10)throw Error('TWVED_SOURCE_SNAPSHOT_MISMATCH');
 for(const target of targets){
  const {loopUid,pointUid,axis}=target||{};
  if(!['u','v'].includes(axis))throw Error('TWVED_AXIS_INVALID');
  const identity=`${loopUid}:${pointUid}:${axis}`;
  if(seen.has(identity))throw Error('TWVED_TARGET_DUPLICATE');seen.add(identity);
  const point=loops.find(l=>l.loopUid===loopUid)?.points.find(p=>p.pointUid===pointUid);
  if(!point)throw Error('TWVED_TARGET_MISSING');
  const before=typeof point[axis]==='number'?{type:'length',value:point[axis]}:evaluateExpression(point[axis],inputs);
  if(before.type!=='length'||!Number.isFinite(before.value))throw Error('TWVED_TARGET_LENGTH_REQUIRED');
  const candidate=suggestAutoBindings(before.value,symbol,{limit:1})[0];
  const confirmed=evaluateExpression(candidate.ast,inputs);
  if(confirmed.type!=='length'||Math.abs(confirmed.value-before.value)>Math.max(1e-8,Math.abs(before.value)*1e-12))throw Error('TWVED_POSITION_MISMATCH');
  entries.push({loopUid,pointUid,axis,beforeMM:before.value,replacing:typeof point[axis]!=='number',
   multiplier:candidate.multiplier,offsetMM:candidate.offsetMM,ast:structuredClone(candidate.ast)});
  point[axis]=structuredClone(candidate.ast);
 }
 return {profile:next,entries,replacing:entries.filter(e=>e.replacing).length,portUid:symbol.portUid,
  parameterUid:symbol.parameterUid||null};
}
