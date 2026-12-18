// P4 — deterministic derived repetition for semantic Profile2D elements.
// Authoring stores exactly one source element. No hidden mesh, graph or persisted copies.
import {evaluateExpression,validateExpressionAst} from './typed_expression.js';
import {mirrorResolvedElement} from './profile2d_mirror.js';
import {parseExpressionText,expressionToText} from './expression_text.js';
export const REPEAT_KINDS=Object.freeze(['linear','radial']);
export const MAX_REPEAT_COUNT=64,MAX_RESOLVED_ELEMENTS=256,MAX_RESOLVED_POINTS=8192;
const isValue=v=>typeof v==='number'?Number.isFinite(v):v&&typeof v==='object'&&!Array.isArray(v)?(validateExpressionAst(v),true):false;
export function validateRepeatRule(rule,seen=null){
 if(!rule||typeof rule!=='object'||Array.isArray(rule)||!REPEAT_KINDS.includes(rule.kind))throw Error('PROFILE2D_REPEAT_RULE_INVALID');
 const common=['ruleUid','kind','enabled','count'];
 const fields=rule.kind==='linear'?['axis','spacing']:['stepAngle','centerU','centerV'];
 if(Object.keys(rule).some(k=>![...common,...fields].includes(k))||typeof rule.ruleUid!=='string'||!rule.ruleUid.trim()||typeof rule.enabled!=='boolean')throw Error('PROFILE2D_REPEAT_RULE_INVALID');
 if(rule.kind==='linear'&&!['U','V'].includes(rule.axis))throw Error('PROFILE2D_REPEAT_AXIS_INVALID');
 for(const field of ['count',...(rule.kind==='linear'?['spacing']:['stepAngle','centerU','centerV'])])if(!isValue(rule[field]))throw Error('PROFILE2D_REPEAT_FIELD_INVALID');
 if(seen){if(seen.has(rule.ruleUid))throw Error('PROFILE2D_DUPLICATE_UID');seen.add(rule.ruleUid)}
 return rule;
}
function quantity(value,inputs,type){
 const q=typeof value==='number'?{type,value}:evaluateExpression(value,inputs);
 const dimension=q.type==='integer'?'scalar':q.type;
 if(dimension!==type||!Number.isFinite(q.value)||Math.abs(q.value)>1e9)throw Error('PROFILE2D_REPEAT_DIMENSION');
 return q.value;
}
// Count is a discrete output. Literal authoring requires an integer; a typed
// expression keeps its original AST and rounds half-up only at evaluation.
export function resolveRepeatCount(value,inputs={}){
 const evaluated=quantity(value,inputs,'scalar');
 const count=typeof value==='number'?evaluated:Math.floor(evaluated+0.5);
 if(!Number.isInteger(count)||count<1||count>MAX_REPEAT_COUNT)throw Error('PROFILE2D_REPEAT_COUNT_RANGE');
 return count;
}
export function resolveRepeatRule(rule,inputs={}){
 validateRepeatRule(rule);
 const count=resolveRepeatCount(rule.count,inputs);
 if(rule.kind==='linear'){
  const spacing=quantity(rule.spacing,inputs,'length');
  if(count>1&&Math.abs(spacing)<1e-8)throw Error('PROFILE2D_REPEAT_ZERO_STEP');
  return {kind:'linear',count,axis:rule.axis,spacing};
 }
 const stepAngle=quantity(rule.stepAngle,inputs,'angle');
 const centerU=quantity(rule.centerU,inputs,'length'),centerV=quantity(rule.centerV,inputs,'length');
 if(count>1&&Math.abs(stepAngle)<1e-8)throw Error('PROFILE2D_REPEAT_ZERO_STEP');
 if(count>1&&Math.abs(stepAngle)*count>360+1e-8)throw Error('PROFILE2D_REPEAT_ANGLE_SPAN');
 return {kind:'radial',count,stepAngle,centerU,centerV};
}
export function repeatResolvedElement(element,rule,inputs={},index){
 const resolved=resolveRepeatRule(rule,inputs);
 if(!Number.isInteger(index)||index<1||index>=resolved.count)throw Error('PROFILE2D_REPEAT_INDEX_INVALID');
 const suffix='__repeat__'+rule.ruleUid+'_'+index;
 const angle=resolved.kind==='radial'?index*resolved.stepAngle*Math.PI/180:0;
 const cosine=Math.cos(angle),sine=Math.sin(angle);
 const points=element.points.map(p=>{
  let u=p.u,v=p.v;
  if(resolved.kind==='linear'){if(resolved.axis==='U')u+=index*resolved.spacing;else v+=index*resolved.spacing;}
  else{const du=u-resolved.centerU,dv=v-resolved.centerV;
   u=resolved.centerU+cosine*du-sine*dv;v=resolved.centerV+sine*du+cosine*dv;}
  if(!Number.isFinite(u)||!Number.isFinite(v)||Math.abs(u)>1e9||Math.abs(v)>1e9)throw Error('PROFILE2D_REPEAT_COORDINATE_LIMIT');
  return {...p,pointUid:p.pointUid+suffix,u,v};
 });
 return {...element,loopUid:element.loopUid+suffix,elementUid:element.elementUid+suffix,points};
}
// Fixed non-graph evaluation order: local Mirror -> local Repeat -> global Mirror -> Boolean.
// For a mirrored source, repeat both branches as a coherent pair.
export function expandPreconstructionElements(elements,profileMirror,inputs={}){
 const expanded=[];let derivedPoints=0;
 for(const element of elements){
  const seeds=[element];
  if(element.mirror?.enabled)seeds.push(mirrorResolvedElement(element,element.mirror,inputs));
  const repeat=element.repeat?.enabled?resolveRepeatRule(element.repeat,inputs):null;
  if(expanded.length+seeds.length*(repeat?.count||1)>MAX_RESOLVED_ELEMENTS)throw Error('PROFILE2D_DERIVED_ELEMENT_LIMIT');
  derivedPoints+=seeds.reduce((sum,item)=>sum+item.points.length,0)*(repeat?.count||1);
  if(derivedPoints>MAX_RESOLVED_POINTS)throw Error('PROFILE2D_DERIVED_POINT_LIMIT');
  for(const seed of seeds){expanded.push(seed);
   if(repeat)for(let i=1;i<repeat.count;i++)expanded.push(repeatResolvedElement(seed,element.repeat,inputs,i));}
 }
 if(profileMirror?.enabled){
  if(expanded.length*2>MAX_RESOLVED_ELEMENTS)throw Error('PROFILE2D_DERIVED_ELEMENT_LIMIT');
  if(derivedPoints*2>MAX_RESOLVED_POINTS)throw Error('PROFILE2D_DERIVED_POINT_LIMIT');
  for(const element of [...expanded])expanded.push(mirrorResolvedElement(element,profileMirror,inputs));
 }
 return expanded;
}
const clone=v=>structuredClone(v);
export function setElementRepeat(profile,elementUid,kind){
 if(!REPEAT_KINDS.includes(kind))throw Error('PROFILE2D_REPEAT_KIND');
 const next=clone(profile),item=next.elements.find(e=>e.elementUid===elementUid);
 if(!item)throw Error('PROFILE2D_ELEMENT_NOT_FOUND');
 if(item.repeat?.kind===kind){item.repeat.enabled=!item.repeat.enabled;return next}
 const uid='repeat_'+elementUid;
 item.repeat=kind==='linear'?{ruleUid:uid,kind,enabled:true,count:4,axis:'U',spacing:30}
  :{ruleUid:uid,kind,enabled:true,count:4,stepAngle:90,centerU:0,centerV:0};
 return next;
}
export function setRepeatField(profile,elementUid,field,value){
 const next=clone(profile),item=next.elements.find(e=>e.elementUid===elementUid);
 if(!item?.repeat)throw Error('PROFILE2D_REPEAT_RULE_MISSING');
 if(!['axis','count','spacing','stepAngle','centerU','centerV'].includes(field)||!(field in item.repeat))throw Error('PROFILE2D_REPEAT_FIELD_INVALID');
 item.repeat[field]=value;validateRepeatRule(item.repeat);return next;
}

const fieldDimension=field=>field==='count'?'scalar':field==='stepAngle'?'angle':'length';
export function repeatFieldToText(value,field,symbols=[]){
 if(typeof value==='number')return field==='count'?String(value):String(Number(value.toFixed(2)));
 const names=new Map(symbols.map(s=>[s.portUid,s.name]));
 const rewrite=ast=>Object.hasOwn(ast,'input')?{input:names.get(ast.input)||ast.input}:
  Object.hasOwn(ast,'args')?{...ast,args:ast.args.map(rewrite)}:{...ast};
 return expressionToText(rewrite(value));
}
export function parseRepeatField(text,field,symbols=[],inputs={}){
 const type=fieldDimension(field);
 if(typeof text!=='string'||!text.trim())throw Error('PROFILE2D_REPEAT_EXPRESSION_EMPTY');
 const content=text.trim();
 const numeric=/^[+-]?(?:\d+(?:\.\d*)?|\.\d+)(?:mm|deg)?$/.exec(content);
 let value;
 if(numeric){
  const suffix=content.endsWith('mm')?'mm':content.endsWith('deg')?'deg':null;
  if(suffix&&suffix!==(type==='length'?'mm':type==='angle'?'deg':null))throw Error('PROFILE2D_REPEAT_DIMENSION');
  value=Number(content.replace(/(?:mm|deg)$/,''));
 }
 else{
  const byName=new Map(symbols.map(s=>[s.name,s.portUid]));
  const ast=parseExpressionText(content,[...byName.keys()]);
  const rewrite=a=>Object.hasOwn(a,'input')?{input:byName.get(a.input)}:Object.hasOwn(a,'args')?{...a,args:a.args.map(rewrite)}:a;
  value=rewrite(ast);validateExpressionAst(value);
 }
 const originalInputs=Object.fromEntries(Object.entries(inputs).map(([id,q])=>[id,{...q,type:q.type==='integer'?'scalar':q.type}]));
 const result=typeof value==='number'?{value,type}:evaluateExpression(value,originalInputs);
 const actual=result.type==='integer'?'scalar':result.type;
 if(actual!==type||!Number.isFinite(result.value))throw Error('PROFILE2D_REPEAT_DIMENSION');
 if(field==='count')resolveRepeatCount(value,originalInputs);
 return value;
}
