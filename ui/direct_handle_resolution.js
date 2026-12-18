// F0.1: DIRECT handles address document Graph Parameters, never mesh dimensions.
// Owned parameters remain editable literals; external wires override evaluation.
import {isParameterDriven} from './owned_parameter.js';
export function directHandleParameters(object){
 const graph=object?.construction;if(!graph)return [];
 return (graph.interfaceParameters||[]).filter(p=>p.directHandle&&p.editable!==false&&
  ['public','advanced'].includes(p.visibility||'public')&&p.valueType==='length'&&
  !isParameterDriven(graph,p));
}
