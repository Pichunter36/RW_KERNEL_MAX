// Shared text-to-PCS intent. Native Resolver owns dimensions and evaluation.
import {parseExpressionText,expressionToText} from '../expression_text.js';
export function pcsExpression(text,parameters){
 const ids=parameters.map(p=>p.id).filter(id=>/^[A-Za-z_]\w*$/.test(id));
 const ast=parseExpressionText(text.trim().replace(/^=\s*/,''),ids),refs=Object.create(null);
 function visit(n){if(n.input)refs[n.input]={kind:'param',paramId:n.input};for(const a of n.args??[])visit(a);}visit(ast);
 return {kind:'expr',language:'rw.quantity.ast/1',ast,refs};
}

// Editable projection only for expressions that the simple text grammar can
// represent without changing the exact reference meaning. AST aliases in the
// saved source are untouched; callers may explicitly replace the expression.
export function pcsExpressionEditText(source,parameters){
 if(source?.kind!=='expr')return undefined;
 const ids=new Set(parameters.map(p=>p.id).filter(id=>/^[A-Za-z_]\w*$/.test(id)));
 const refs=source.refs??{};
 if(Object.values(refs).some(r=>r.kind!=='param'||r.component||!ids.has(r.paramId)))return undefined;
 const project=n=>{if(n&&Object.hasOwn(n,'input')){if(!Object.hasOwn(refs,n.input))throw Error('Missing expression alias');return {...n,input:refs[n.input].paramId};}return n?.args?{...n,args:n.args.map(project)}:n;};
 const canonical=v=>JSON.stringify(v,(_,x)=>x&&typeof x==='object'&&!Array.isArray(x)?Object.fromEntries(Object.keys(x).sort().map(k=>[k,x[k]])):x);
 try{const ast=project(source.ast),text=expressionToText(ast);return canonical(pcsExpression(text,parameters).ast)===canonical(ast)?text:undefined;}catch{return undefined;}
}
