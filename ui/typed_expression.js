// Pure preview parity for RW_KERNEL::expression. Never evaluate user text as JS.
const checked=(value,type)=>{if(!Number.isFinite(value)||Math.abs(value)>1e10)throw Error('EXPR_VALUE_NONFINITE_OR_OVERFLOW');return {value,type};};
export function evaluateExpression(expr,inputs={},depth=0,budget={left:256}){
 if(depth>32)throw Error('EXPR_DEPTH_LIMIT');if(--budget.left<0)throw Error('EXPR_COMPLEXITY_LIMIT');
 if(!expr||typeof expr!=='object'||Array.isArray(expr))throw Error('EXPR_AST_OBJECT_REQUIRED');
 if(Object.hasOwn(expr,'const'))return checked(expr.const,expr.type||'scalar');
 if(Object.hasOwn(expr,'input')){if(!Object.hasOwn(inputs,expr.input))throw Error('EXPR_INPUT_MISSING');return inputs[expr.input]}
 const args=expr.args;if(!Array.isArray(args)||args.length!==(expr.op==='neg'?1:2))throw Error('EXPR_ARITY_INVALID');
 const a=evaluateExpression(args[0],inputs,depth+1,budget);if(expr.op==='neg')return checked(-a.value,a.type);
 const b=evaluateExpression(args[1],inputs,depth+1,budget);
 if(expr.op==='add'||expr.op==='sub'){if(a.type!==b.type)throw Error('EXPR_DIMENSION_MISMATCH');return checked(expr.op==='add'?a.value+b.value:a.value-b.value,a.type)}
 if(expr.op==='mul'){if(a.type!=='scalar'&&b.type!=='scalar')throw Error('EXPR_MULTIPLICATION_DIMENSION');return checked(a.value*b.value,a.type==='scalar'?b.type:a.type)}
 if(expr.op==='div'){if(Math.abs(b.value)<1e-12)throw Error('EXPR_DIVISION_BY_ZERO');if(b.type!=='scalar'&&a.type!==b.type)throw Error('EXPR_DIVISION_DIMENSION');return checked(a.value/b.value,b.type==='scalar'?a.type:'scalar')}
 throw Error('EXPR_UNKNOWN_OPERATION');
}

// Definition validation runs before a value is available; reject malformed AST at save time.
export function validateExpressionAst(ast){
 let budget=256;
 const visit=(v,depth)=>{
  if(depth>32)throw Error('EXPR_DEPTH_LIMIT');if(--budget<0)throw Error('EXPR_COMPLEXITY_LIMIT');
  if(!v||typeof v!=='object'||Array.isArray(v))throw Error('EXPR_AST_OBJECT_REQUIRED');
  const keys=Object.keys(v);
  if(Object.hasOwn(v,'const')){
   if(keys.some(k=>k!=='const'&&k!=='type')||!Number.isFinite(v.const)||Math.abs(v.const)>1e10||!['scalar','length','angle'].includes(v.type||'scalar'))throw Error('EXPR_AST_CONSTANT_INVALID');
   return;
  }
  if(Object.hasOwn(v,'input')){if(keys.length!==1||typeof v.input!=='string'||!v.input.trim())throw Error('EXPR_INPUT_NAME_INVALID');return;}
  if(keys.length!==2||!Object.hasOwn(v,'op')||!Object.hasOwn(v,'args')||!['add','sub','mul','div','neg'].includes(v.op))throw Error('EXPR_AST_FIELDS_INVALID');
  if(!Array.isArray(v.args)||v.args.length!==(v.op==='neg'?1:2))throw Error('EXPR_ARITY_INVALID');
  v.args.forEach(a=>visit(a,depth+1));
 };visit(ast,0);return ast;
}
