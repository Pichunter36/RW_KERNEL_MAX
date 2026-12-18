import {SEMANTIC_RULES} from "./artist_semantic_rules.generated.js";
/** Read-only UI projection of the native semantic policy. Never a second evaluator. */
export const AUTHORING_SCHEMA='rw.texture.recipe/0.3';
export const smartRecipe=d=>d?.recipe?.schema===AUTHORING_SCHEMA;
export const localUniform=type=>({'F.float':'U.float','F.mask':'U.float','F.color3':'U.color3'})[type];
export const conversionFor=(policy,from,to)=>{
 if(from===to)return null;
 const rule=policy?.rules?.find(r=>r.from===from&&r.to===to);
 return rule?{policy:rule.policy,...(rule.channels?.length?{channel:rule.channels[0]}:{})}:undefined;
};
export function validConversion(policy,from,to,c){if(from===to)return c===undefined;if(!c)return false;const rule=policy?.rules?.find(r=>r.from===from&&r.to===to&&r.policy===c.policy);return !!rule&&(rule.channels.length?rule.channels.includes(c.channel):c.channel===undefined);}
export const compatibleTypes=(policy,from,to)=>from===to||!!conversionFor(policy,from,to);
export const isField=ty=>typeof ty==='string'&&(ty.startsWith('F.')||['S.shape2','S.instances2'].includes(ty));
export const localExpr=e=>e?.node?e.local:e;
export const effectiveLocal=(op,port)=>op?.smartInputs?.defaults?.[port];
export const implicitUV=(op,port)=>port==='uv'&&op?.smartInputs?.uv===true;
const colors={Color:'#91AF83',Value:'#B8A17D',Mask:'#A9B4B1',Coordinates:'#809EB4',Shape:'#B39ABB',Height:'#C18E76',Normal:'#8C9AC8',Data:'#83ADA5',Bundle:'#D0BB8E',Resource:'#92999E'};
export function semanticColor(t){const key=({'F.color3':'Color','F.color4':'Color','V.color3':'Color','U.color3':'Color','U.color4':'Color','F.float':'Value','V.scalar':'Value','U.float':'Value','F.mask':'Mask','V.mask':'Mask','F.vec2':'Coordinates','C.mapping':'Coordinates','S.shape2':'Shape','S.instances2':'Shape','F.sdf2':'Shape','F.height':'Height','F.normalTS':'Normal','V.normalTS':'Normal','F.vec3':'Data','F.id':'Data','B.material':'Bundle','U.imageRef':'Resource','U.recipeRef':'Resource'})[t];return colors[key]??colors.Resource;}

// A cross-kind V.* edge is a uniform candidate, not a promise of a sampled
// runtime operation. Native IR rejects a nonconstant source on assigned roots.
const materialKind=t=>({'V.scalar':'F.float','V.color3':'F.color3','V.mask':'F.mask'})[t];
const materialPolicy={rules:SEMANTIC_RULES};
export function materialConnection(from,to,source){
 if(typeof from!=='string'||typeof to!=='string')return undefined;
 if(from===to)return null;
 if(source==='generator'&&({'F.float':'V.scalar','F.color3':'V.color3','F.mask':'V.mask','F.normalTS':'V.normalTS'})[from]===to)return {policy:'fieldSample@1'};
 const a=materialKind(from),b=materialKind(to);return a&&b?conversionFor(materialPolicy,a,b):undefined;
}
export function validMaterialConnection(from,to,source,c){
 const rule=materialConnection(from,to,source);if(rule===null)return c===undefined;if(!rule||!c||typeof c!=='object'||Array.isArray(c))return false;
 if(rule.policy==='fieldSample@1')return c.policy===rule.policy&&Object.keys(c).length===1;
 return Object.keys(c).length===(rule.channel?2:1)&&validConversion(materialPolicy,materialKind(from),materialKind(to),c);
}
export function materialConversionChannels(c){return SEMANTIC_RULES.find(r=>r.policy===c?.policy)?.channels??[];}

// Display conversion is not a semantic cast. Canonical values stay untouched.
export function scalarDisplay(p){const unit=p.unit??(p.id==='rotationRad'?'rad':null),scale=unit==='rad'?180/Math.PI:unit==='ratio'?100:1;const displayUnit=unit==='rad'||unit==='deg'?'°':unit==='ratio'?'%':unit;return {scale,unit:displayUnit,label:(p.label??p.id)+(displayUnit?' · '+displayUnit:''),toDisplay:v=>v*scale,fromDisplay:v=>v/scale,min:Number.isFinite(p.min)?p.min*scale:undefined,max:Number.isFinite(p.max)?p.max*scale:undefined,step:Number.isFinite(p.step)?p.step*scale:undefined};}

// Exposed parameters use the existing min/max fields. A vector bound is an
// array with null for an unbounded component; RGB is not clamped to sRGB gamut.
const componentNames=p=>['U.color3','U.color4'].includes(p.type)?['R','G','B','Alpha']:/^knot[0-4]$/.test(p.id??'')?['Distance','Height']:['X','Y','Z'];
export function componentBounds(p,i){
 const finite=v=>Number.isFinite(v)?v:undefined;
 const alpha=p.type==='U.color4'&&i===3;
 return {min:finite(p.componentBounds?.[i]?.min??(Array.isArray(p.min)?p.min[i]:undefined)??p.componentMin??(alpha?0:undefined)),max:finite(p.componentBounds?.[i]?.max??(Array.isArray(p.max)?p.max[i]:undefined)??p.componentMax??(alpha?1:undefined))};
}
export function componentDisplay(p,i){
 const name=componentNames(p)[i]??String(i),unit=p.type==='U.color4'&&i===3?'ratio':p.unit;
 return scalarDisplay({...p,...componentBounds(p,i),unit,label:(p.label??p.id??'Value')+' '+name});
}
export function parameterBounds(p,type,value){
 if(Array.isArray(value)&&['U.vec2','U.vec3','U.ivec2','U.color3','U.color4'].includes(type)){
  const descriptor={...p,type},bounds={};
  for(const k of ['min','max']){const values=value.map((_,i)=>componentBounds(descriptor,i)[k]??null);if(values.some(v=>v!==null))bounds[k]=values;}
  return bounds;
 }
 if(type==='U.float'||type==='U.int')return {...(Number.isFinite(p.min)?{min:p.min}:{}),...(Number.isFinite(p.max)?{max:p.max}:{})};
 return {};
}
