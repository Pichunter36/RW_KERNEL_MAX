/** Human-readable projection only. Never evaluates a PCS expression. */
import {expressionToText} from '../expression_text.js';
import {pcsExpressionEditText} from '../graph_ui/pcs_expression.js';
import {labelOf} from './model.js';
export function displayValue(value){if(Array.isArray(value))return value.map(displayValue).join(' / ');if(value===true)return 'On';if(value===false)return 'Off';return value==null?'—':String(value);}
export function quantityUnit(quantity){return ({length:'mm',angle:'°',pixel:'px',cycles:'cycles',luminance:'cd/m²',filmthickness:'µm'})[String(quantity).toLowerCase()]??'';}
export function sourcePresentation(source,recipe){
 if(!source)return {text:'Local',detail:'Local'};
 const ref=r=>{const node=recipe.nodes.find(n=>n.id===r.nodeId);const name=recipe.presentation?.nodeLabels?.[r.nodeId]??(node?.op?labelOf(node.op):r.nodeId);return r.kind==='param'?((recipe.parameters.find(p=>p.id===r.paramId)?.label??r.paramId)+(r.component?'.'+r.component:'')):`${name} · ${r.portId}${r.component?'.'+r.component:''}`;};
 if(source.kind==='param')return {text:ref(source),detail:'Parameter · '+ref(source)};
 if(source.kind==='edge'||source.kind==='input')return {text:ref(source),detail:(source.kind==='edge'?'Connected · ':'Input · ')+ref(source)};
 if(source.kind==='components')return {text:'Component controls',detail:Object.entries(source.items).map(([k,v])=>`${k}: ${sourcePresentation(v,recipe).detail}`).join(' · ')};
 if(source.kind==='expr'){
  let formula;try{formula=expressionToText(source.ast);}catch{return {text:'Expression',detail:'Expression · text projection unavailable'};}
  const refs=Object.entries(source.refs??{}),editableText=pcsExpressionEditText(source,recipe.parameters);
  return {text:'= '+formula,detail:refs.length?'Expression · '+refs.map(([k,v])=>`${k} = ${ref(v)}`).join(' · '):'Expression',editableText};
 }
 return {text:'Controlled',detail:'Controlled source'};
}
