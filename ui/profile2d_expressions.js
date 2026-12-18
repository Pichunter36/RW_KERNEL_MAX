// Profile2D coordinate text adapter: graph ports are semantic AST references.
// Display names are authoring aliases only; no parameter label is persisted in an AST.
import {parseExpressionText,expressionToText} from './expression_text.js';
import {evaluateExpression} from './typed_expression.js';
const validIdentifier=/^[A-Za-z_][A-Za-z_0-9]*$/;
export function profileSymbols(object,node){
 const graph=object?.construction;
 if(!graph||!node)return [];
 const used=new Set(),out=[];
 for(const port of (graph.dynamicPorts||[]).filter(p=>p.nodeId===node.id&&p.groupKey==='values')){
  const wire=graph.connections.find(c=>c.toNode===node.id&&c.toPort===port.portUid);
  const parameter=graph.interfaceParameters?.find(d=>d.uid===graph.nodes.find(n=>n.id===wire?.fromNode)?.parameters?.parameterUid);
  const requested=(parameter?.label||port.label||port.portUid).trim().replace(/[^A-Za-z_0-9]+/g,'_').replace(/^([0-9])/,'_$1');
  let name=validIdentifier.test(requested)?requested:port.portUid;
  if(used.has(name)){name=port.portUid;if(used.has(name))throw Error('PROFILE2D_SYMBOL_DUPLICATE');}
  used.add(name);
  out.push({name,portUid:port.portUid,type:parameter?.valueType||null,value:parameter?(object.graphParameterValues?.[parameter.uid]??parameter.defaultValue):null,connected:!!wire,parameterUid:parameter?.uid||null,editable:parameter?.editable===true,visibility:parameter?.visibility||'internal',min:parameter?.min??null,max:parameter?.max??null});
 }
 return out;
}
export function coordinateToText(coord,symbols=[]){
 if(typeof coord==='number')return Number.isFinite(coord)?String(Number(coord.toFixed(2))):'—';
 const byPort=new Map(symbols.map(s=>[s.portUid,s.name]));
 const toNames=ast=>{if(Array.isArray(ast))return ast.map(toNames);if(!ast||typeof ast!=='object')return ast;
  if(Object.hasOwn(ast,'input'))return {...ast,input:byPort.get(ast.input)||ast.input};
  if(Object.hasOwn(ast,'args'))return {...ast,args:ast.args.map(toNames)};
  return {...ast};};
 return expressionToText(toNames(coord));
}
export function parseCoordinate(text,symbols=[]){
 if(typeof text!=='string'||!text.trim())throw Error('PROFILE2D_EXPRESSION_EMPTY');
 const trimmed=text.trim();
 if(/^[+-]?(?:\d+(?:\.\d*)?|\.\d+)(?:mm)?$/.test(trimmed)){
  const value=Number(trimmed.replace(/mm$/,''));if(!Number.isFinite(value))throw Error('EXPRESSION_NUMBER_INVALID');return value;
 }
 const byName=new Map(symbols.map(s=>[s.name,s.portUid]));
 const ast=parseExpressionText(trimmed,[...byName.keys()]);
 const rewrite=value=>{if(Object.hasOwn(value,'input'))return {input:byName.get(value.input)};
  if(Object.hasOwn(value,'args'))return {...value,args:value.args.map(rewrite)};
  return {...value};};
 const result=rewrite(ast);
 const env=Object.fromEntries(symbols.filter(s=>s.connected&&Number.isFinite(Number(s.value))&&s.type).map(s=>[s.portUid,{type:s.type,value:Number(s.value)}]));
 const evaluated=evaluateExpression(result,env);
 if(evaluated.type!=='length')throw Error('PROFILE2D_COORDINATE_DIMENSION');
 return result;
}
