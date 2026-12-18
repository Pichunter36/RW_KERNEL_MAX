/** Authoring projection of the native Texture2D OutputSpec contract. No implicit field conversion. */
export const outputDefinitions=Object.freeze([
 ['baseColor','Base Color','F.color3','srgb8.rgb','base_color'],
 ['normalTS','Normal (Tangent Space)','F.normalTS','normal8.rgb','geometry_normal'],
 ['roughness','Roughness','F.float','data8.r','specular_roughness'],
 ['metalness','Metalness','F.float','data8.r','base_metalness'],
 ['coat','Coat Weight','F.float','data8.r','coat_weight'],
 ['emissionColor','Emission Color','F.color3','srgb8.rgb','emission_color'],
 ['height','Height','F.float','data16.r',null],
 ['ao','Ambient Occlusion (AO)','F.float','data8.r',null],
 ['mask','Mask','F.mask','data8.r',null],
 ['data','Scalar Data','F.float','data8.r',null],
 ['color','Color (RGB)','F.color3','srgb8.rgb',null],
 ['colorAlpha','Color + Alpha (RGBA)','F.color4','srgb8.rgba',null],
 ['packedData','Packed Data (RGB)','F.vec3','data8.rgb',null],
].map(([semantic,label,type,encoding,materialSlot])=>Object.freeze({semantic,label,type,encoding,materialSlot})));
export const outputDefinition=semantic=>outputDefinitions.find(o=>o.semantic===semantic);
export const outputLabel=semantic=>outputDefinition(semantic)?.label??semantic;
export const semanticOptions=Object.freeze(Object.fromEntries([...new Set(outputDefinitions.map(o=>o.type))].map(type=>[type,Object.freeze(outputDefinitions.filter(o=>o.type===type).map(o=>o.semantic))])));
export const outputEncoding=(type,semantic)=>{const d=outputDefinition(semantic);return d?.type===type?d.encoding:undefined;};
// Auto output is an authoring convenience, never a native semantic. Prefer generic data/color.
export const defaultSemantic=type=>({'F.float':'data','F.mask':'mask','F.color3':'color','F.color4':'colorAlpha','F.vec3':'packedData','F.normalTS':'normalTS'})[type];
export const outputChoices=type=>outputDefinitions.filter(o=>!type||o.type===type);

/** Complete-set automatic assignment/preview uses declared PBR semantics only. */
export function canApplyPbrOutputs(outputs){const slots=outputs.filter(o=>outputDefinition(o.semantic)?.materialSlot);return slots.length>0&&new Set(slots.map(o=>outputDefinition(o.semantic).materialSlot)).size===slots.length&&slots.every(o=>o.encoding===outputDefinition(o.semantic).encoding);}

/** Source-only scalar outputs may use either existing native PNG depth. PBR scalar slots remain 8-bit. */
export const outputEncodingChoices=semantic=>{const d=outputDefinition(semantic);return !d?[]:['F.float','F.mask'].includes(d.type)&&!d.materialSlot?['data8.r','data16.r']:[d.encoding];};
