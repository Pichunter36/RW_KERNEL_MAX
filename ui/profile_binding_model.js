// VISUAL CONSTRUCT VC1/VC2 — pure, typed authoring adapter.
// Graph ports remain identity; preview, UI and display names never own the expression.
import {evaluateExpression,validateExpressionAst} from './typed_expression.js';

export const QUICK_BIND_PRESETS=Object.freeze([1,0.5,-0.5,-1]);
const finite=(n,label)=>{if(typeof n!=='number'||!Number.isFinite(n)||Math.abs(n)>1e10)throw Error('VISUAL_BIND_'+label+'_INVALID');return n};
const c=(n,type)=>({const:n,type});
export function buildQuickBindAst({portUid,multiplier=1,offsetMM=0}){
 if(typeof portUid!=='string'||!portUid.trim())throw Error('VISUAL_BIND_PORT_REQUIRED');
 finite(multiplier,'MULTIPLIER');finite(offsetMM,'OFFSET');
 let expr={input:portUid};
 if(multiplier!==1)expr={op:'mul',args:[expr,c(multiplier,'scalar')]};
 if(offsetMM!==0)expr={op:'add',args:[expr,c(offsetMM,'length')]};
 return validateExpressionAst(expr);
}
// Collapse only a provably single-source affine Length expression for human-readable UI.
// This is display classification, not an inverse solver or a stored rewrite.
function simpleAffine(ast){
 if(ast?.input)return {portUid:ast.input,a:1,b:0};
 if(!ast||typeof ast!=='object'||!Array.isArray(ast.args))return null;
 if(ast.op==='neg'){const x=simpleAffine(ast.args[0]);return x&&{...x,a:-x.a,b:-x.b}}
 if(ast.op==='mul'){
  const [x,y]=ast.args;
  const scalar=x?.type==='scalar'&&Object.hasOwn(x,'const')?x.const:y?.type==='scalar'&&Object.hasOwn(y,'const')?y.const:null;
  const other=x?.type==='scalar'&&Object.hasOwn(x,'const')?y:x;
  const part=simpleAffine(other);
  return typeof scalar==='number'&&part?{...part,a:part.a*scalar,b:part.b*scalar}:null;
 }
 if(ast.op==='div'&&ast.args[1]?.type!=='length'&&Object.hasOwn(ast.args[1]||{},'const')){
  const scalar=ast.args[1].const,part=simpleAffine(ast.args[0]);return typeof scalar==='number'&&Math.abs(scalar)>=1e-12&&part?{...part,a:part.a/scalar,b:part.b/scalar}:null;
 }
 if(ast.op==='add'||ast.op==='sub'){
  const [x,y]=ast.args;const sign=ast.op==='add'?1:-1;
  if(y?.type==='length'&&Object.hasOwn(y,'const')){const part=simpleAffine(x);return part&&{...part,b:part.b+sign*y.const}}
  if(ast.op==='add'&&x?.type==='length'&&Object.hasOwn(x,'const')){const part=simpleAffine(y);return part&&{...part,b:part.b+x.const}}
 }
 return null;
}
export function classifyCoordinateBinding(coord,symbols=[]){
 if(typeof coord==='number')return {kind:'FREE',valueMM:coord};
 const affine=simpleAffine(coord);
 if(!affine||!Number.isFinite(affine.a)||!Number.isFinite(affine.b))return {kind:'COMPLEX',expression:coord};
 const symbol=symbols.find(s=>s.portUid===affine.portUid);
 return {kind:'SIMPLE',portUid:affine.portUid,name:symbol?.name||affine.portUid,multiplier:affine.a,offsetMM:affine.b};
}
export const formatReadout=n=>Number.isFinite(n)?Number(n.toFixed(2)).toString():'—';
export function coordinateReadout(coord,symbols=[]){
 const kind=classifyCoordinateBinding(coord,symbols);
 let value=null;
 try{
  const env=Object.fromEntries(symbols.filter(s=>s.connected&&s.type&&Number.isFinite(Number(s.value))).map(s=>[s.portUid,{type:s.type,value:Number(s.value)}]));
  value=typeof coord==='number'?coord:evaluateExpression(coord,env).value;
 }catch{}
 if(kind.kind==='FREE')return {kind:'FREE',label:formatReadout(kind.valueMM)+' mm',value};
 if(kind.kind==='COMPLEX')return {kind:'COMPLEX',label:'ƒ Expression',value};
 const prefix=kind.multiplier===1?'':kind.multiplier===.5?'½ ':kind.multiplier===-.5?'−½ ':kind.multiplier===-1?'− ':'×'+formatReadout(kind.multiplier)+' ';
 const suffix=kind.offsetMM?` ${kind.offsetMM>0?'+':'−'} ${formatReadout(Math.abs(kind.offsetMM))} mm`:'';
 return {kind:'SIMPLE',label:prefix+kind.name+suffix,value,portUid:kind.portUid};
}
export function buildBatchBindingCandidate(profile,targets,ast){
 validateExpressionAst(ast);
 if(!Array.isArray(targets)||!targets.length)throw Error('VISUAL_BIND_TARGETS_REQUIRED');
 const next=structuredClone(profile),seen=new Set();
 const loops=next.elements;
 for(const {loopUid,pointUid,axis} of targets){
  if(!['u','v'].includes(axis))throw Error('VISUAL_BIND_AXIS_INVALID');
  const unique=`${loopUid}:${pointUid}:${axis}`;
  if(seen.has(unique))throw Error('VISUAL_BIND_TARGET_DUPLICATE');seen.add(unique);
  const pt=loops.find(l=>l.loopUid===loopUid)?.points.find(p=>p.pointUid===pointUid);
  if(!pt)throw Error('VISUAL_BIND_TARGET_MISSING');
  pt[axis]=structuredClone(ast);
 }
 return next;
}
export function selectedBindingTargets(profile,selection,axis){
 if(!['u','v'].includes(axis))throw Error('VISUAL_BIND_AXIS_INVALID');
 const loops=profile.elements;
 const keys=new Set(selection);
 return loops.flatMap(l=>l.points.filter(p=>keys.has(`${l.loopUid}:${p.pointUid}`)).map(p=>({loopUid:l.loopUid,pointUid:p.pointUid,axis})));
}

// UNBIND freezes each driven U/V at its current evaluated Length in mm.
// No node/parameter/port is deleted; this remains one canonical Profile2D transaction.
export function buildBatchUnbindCandidate(profile,targets,inputs){
 if(!Array.isArray(targets)||!targets.length)throw Error('VISUAL_UNBIND_TARGETS_REQUIRED');
 const next=structuredClone(profile),seen=new Set(),loops=next.elements;
 for(const {loopUid,pointUid,axis} of targets){
  if(axis!=='u'&&axis!=='v')throw Error('VISUAL_UNBIND_AXIS_INVALID');
  const k=`${loopUid}:${pointUid}:${axis}`;if(seen.has(k))throw Error('VISUAL_UNBIND_TARGET_DUPLICATE');seen.add(k);
  const p=loops.find(l=>l.loopUid===loopUid)?.points.find(pt=>pt.pointUid===pointUid);
  if(!p)throw Error('VISUAL_UNBIND_TARGET_MISSING');
  if(typeof p[axis]==='number')continue;
  const result=evaluateExpression(p[axis],inputs);
  if(result.type!=='length'||!Number.isFinite(result.value))throw Error('VISUAL_UNBIND_LENGTH_REQUIRED');
  p[axis]=result.value;
 }
 return next;
}
