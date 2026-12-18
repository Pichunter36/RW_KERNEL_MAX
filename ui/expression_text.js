// Generic typed text-to-AST grammar. S3.9C.4: text expressions are parsed to a bounded, typed AST. No eval or Function.
// Editor owns only an ephemeral draft. The Document owns committed expressions and Undo.
const tokens=text=>{
 const out=[],re=/\s*([A-Za-z_][\w]*|(?:\d+(?:\.\d*)?|\.\d+)(?:mm|deg)?|[()+*/-])\s*/gy;
 let i=0;while(i<text.length){re.lastIndex=i;const m=re.exec(text);if(!m||m.index!==i)throw Error('EXPRESSION_TOKEN_INVALID at '+i);out.push(m[1]);i=re.lastIndex;if(out.length>128)throw Error('EXPRESSION_TOKEN_LIMIT');}
 return out;
};
export function parseExpressionText(text,allowed=['outerDiameter','innerDiameter','length']){
 if(typeof text!=='string'||text.length>256)throw Error('EXPRESSION_TEXT_LIMIT');
 const ts=tokens(text.trim()),names=new Set(allowed);let i=0,depth=0;
 const peek=()=>ts[i],take=()=>ts[i++];
 const primary=()=>{if(++depth>32)throw Error('EXPRESSION_DEPTH_LIMIT');try{
  if(peek()==='-'){take();return {op:'neg',args:[primary()]}}
  if(peek()==='+'){take();return primary()}
  if(peek()==='('){take();const e=add();if(take()!==')')throw Error('EXPRESSION_PAREN_MISSING');return e}
  const t=take();if(!t)throw Error('EXPRESSION_VALUE_MISSING');
  const n=/^((?:\d+(?:\.\d*)?|\.\d+))(mm|deg)?$/.exec(t);
  if(n){const v=Number(n[1]);if(!Number.isFinite(v))throw Error('EXPRESSION_NUMBER_INVALID');return {const:v,...(n[2]?{type:n[2]==='mm'?'length':'angle'}:{})}}
  if(!/^[A-Za-z_]\w*$/.test(t)||!names.has(t))throw Error('EXPRESSION_UNKNOWN_IDENTIFIER:'+t);
  return {input:t};
 }finally{depth--}};
 const mul=()=>{let a=primary();while(peek()==='*'||peek()==='/'){const op=take()==='*'?'mul':'div';a={op,args:[a,primary()]}}return a};
 const add=()=>{let a=mul();while(peek()==='+'||peek()==='-'){const op=take()==='+'?'add':'sub';a={op,args:[a,mul()]}}return a};
 const result=add();if(i!==ts.length)throw Error('EXPRESSION_TRAILING_TOKENS');return result;
}
export function expressionToText(ast){
 if(typeof ast==='number')return String(ast);
 if(ast&&Object.hasOwn(ast,'const'))return String(ast.const)+(ast.type==='length'?'mm':ast.type==='angle'?'deg':'');
 if(ast&&Object.hasOwn(ast,'input'))return ast.input;
 if(ast?.op==='neg')return '-('+expressionToText(ast.args[0])+')';
 const symbols={add:'+',sub:'-',mul:'*',div:'/'};if(!symbols[ast?.op])throw Error('EXPRESSION_AST_UNSUPPORTED');
 return '('+expressionToText(ast.args[0])+' '+symbols[ast.op]+' '+expressionToText(ast.args[1])+')';
}
