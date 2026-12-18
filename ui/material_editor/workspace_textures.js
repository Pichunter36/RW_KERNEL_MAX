/** Local workspace catalog only. No Pilot Resource descriptors or publication. */
export const keyValid=v=>typeof v==='string'&&/^[0-9a-f]{64}$/.test(v);
export function validHeightRange(entry){if(!Object.hasOwn(entry??{},'heightRange'))return true;const r=entry.heightRange;return entry.semantic==='height'&&['data8.r','data16.r'].includes(entry.encoding)&&!!r&&typeof r==='object'&&Object.keys(r).length===2&&[r.minMm,r.maxMm].every(v=>Number.isFinite(v)&&Math.abs(v)<=100000)&&Math.fround(Math.fround(r.maxMm)-Math.fround(r.minMm))>=Math.fround(.001);}
export function parseWorkspaceCatalog(v,offset){
 if(!v||v.offset!==offset||!Number.isSafeInteger(v.total)||v.total<offset||!Array.isArray(v.rows)||!Array.isArray(v.errors)||v.rows.length+v.errors.length!==Math.min(12,v.total-offset)||v.next!==(offset+12<v.total?offset+12:null))throw Error('PT_WORKSPACE_CATALOG_INVALID');
 if(v.catalog!==undefined){const c=v.catalog;if(!c||c.schema!=='rw.kernel.textureLibrary/1'||!c.folders||!c.entries||Array.isArray(c.folders)||Array.isArray(c.entries)||!(v.catalogHash===null||/^sha256:[a-f0-9]{64}$/.test(v.catalogHash)))throw Error('RW_TX_LIBRARY_RECEIPT_INVALID');const heads=new Map(),revisions=new Set();for(const [key,e] of Object.entries(c.entries)){if(!keyValid(key)||!e||typeof e.published!=='boolean'||(e.libraryId!==null&&e.libraryId!==undefined&&!/^library_[0-9a-f]{64}$/.test(e.libraryId))||e.published&&!e.libraryId)throw Error('RW_TX_LIBRARY_RECEIPT_INVALID');if(e.libraryId){const rev=e.revision??1,k=e.libraryId+':'+rev;if(!Number.isInteger(rev)||rev<1||rev>0xffffffff||revisions.has(k)||e.published&&heads.has(e.libraryId))throw Error('RW_TX_LIBRARY_RECEIPT_INVALID');revisions.add(k);if(e.published)heads.set(e.libraryId,key);}}for(const r of v.rows){const e=c.entries[r.key];if((r.libraryRevision!==undefined&&r.libraryRevision!==(e?.libraryId?(e.revision??1):null))||(r.libraryActiveKey!==undefined&&r.libraryActiveKey!==(heads.get(e?.libraryId)??null)))throw Error('RW_TX_LIBRARY_RECEIPT_INVALID');if(r.libraryPublished!==(e?.published??false)||r.libraryId!==(e?.libraryId??null)||r.folderId!==(e?.folder??null))throw Error('RW_TX_LIBRARY_RECEIPT_INVALID');}}
 const seen=new Set();for(const r of v.rows){if(!keyValid(r?.key)||seen.has(r.key)||typeof r.name!=='string'||!r.name.trim()||typeof r.recipeId!=='string'||![r.width,r.height].every(x=>Number.isInteger(x)&&x>=1&&x<=4096)||!Array.isArray(r.tileSizeMm)||r.tileSizeMm.length!==2||!r.tileSizeMm.every(x=>Number.isFinite(x)&&x>=.1&&x<=100000)||!Array.isArray(r.outputs)||!r.outputs.length||r.outputs.length>16||new Set(r.outputs.map(o=>o.id)).size!==r.outputs.length||r.outputs.some(o=>typeof o.id!=='string'||!keyValid(o.sha256)||typeof o.semantic!=='string'||typeof o.encoding!=='string'||!validHeightRange(o)))throw Error('PT_WORKSPACE_CATALOG_INVALID');if((r.archived!==undefined&&typeof r.archived!=='boolean')||(r.presentationHash!==undefined&&r.presentationHash!==null&&!/^sha256:[a-f0-9]{64}$/.test(r.presentationHash)))throw Error('PT_WORKSPACE_CATALOG_INVALID');seen.add(r.key);}
 for(const e of v.errors){if(!keyValid(e?.key)||seen.has(e.key)||typeof e.error!=='string')throw Error('PT_WORKSPACE_CATALOG_INVALID');seen.add(e.key);}
 return v;
}
const semantic={base_color:['baseColor','color','colorAlpha','importColor'],emission_color:['emissionColor','color','colorAlpha','importColor'],base_metalness:['metalness','data','packedData','importData'],specular_roughness:['roughness','data','packedData','importData'],coat_weight:['coat','data','packedData','importData'],geometry_normal:['normalTS','importData']};
export function importedFormat(o){const m=/^png(8|16)\.c([1-4])$/.exec(o?.encoding??'');return m&&['importColor','importData'].includes(o.semantic)?[o.semantic==='importColor'?'srgb':'data',Number(m[2]),Number(m[1])]:null;}
export const matchesInput=(o,input)=>(semantic[input]??[]).includes(o.semantic);
export function canPreview(row,o){return workspaceSceneChannels(o,'base_color').includes('rgb')&&[row.width,row.height].every(v=>v>=1&&v<=4096)&&row.tileSizeMm.every(v=>v>=1&&v<=10000);}
export function workspaceReference(row,o){if(!keyValid(row.key)||!row.outputs.some(e=>e.id===o.id))throw Error('PT_WORKSPACE_REFERENCE_INVALID');return {bundleKey:row.key,output:o.id};}
export function validWorkspaceReference(r){return !!r&&Object.keys(r).length===2&&keyValid(r.bundleKey)&&typeof r.output==='string'&&r.output.length>0&&r.output.length<=128;}

/** Exact workspace source admission for the common typed renderer. */
export function workspaceSceneChannels(o,input){
 if(!matchesInput(o,input))return [];
 const fmt=importedFormat(o);if(fmt){const [color,c]=fmt;if(input==='base_color'||input==='emission_color')return color==='srgb'?['rgb']:[];if(input==='geometry_normal')return color==='data'&&c>=3?['rgb']:[];return color==='data'?['r',...(c>=3?['g','b']:[]),...([2,4].includes(c)?['a']:[])]:[];}
 if(input==='base_color'||input==='emission_color')return (o.semantic==='colorAlpha'?o.encoding==='srgb8.rgba':o.encoding==='srgb8.rgb')?['rgb']:[];
 if(input==='geometry_normal')return o.encoding==='normal8.rgb'?['rgb']:[];
 if(o.semantic!=='packedData'&&o.encoding==='data8.r')return ['r'];
 if(o.semantic==='packedData'&&o.encoding==='data8.rgb')return ['r','g','b'];
 return [];
}
/** Live FP32 Generator field admission, separate from persisted PNG policy. */
export function generatorSceneChannels(o,input){
 if(o.encoding==='data16.r')return ['specular_roughness','base_metalness','coat_weight'].includes(input)?workspaceSceneChannels({...o,encoding:'data8.r'},input):[];
 return workspaceSceneChannels(o,input).filter(c=>c!=='a');
}
export function sceneAssignmentIssue(row,o,input,replacing=false){
 if(!workspaceSceneChannels(o,input).length)return 'This output encoding is not supported by the current scene slot.';
 if(![row.width,row.height].every(v=>Number.isInteger(v)&&v>=1&&v<=4096))return 'Workspace texture must be 1–4096 px per side.';
 if(!Number.isSafeInteger(o.length)||o.length<33||o.length>80*1024*1024)return 'Workspace PNG exceeds the 80 MiB source budget.';
 if(!replacing&&!row.tileSizeMm.every(v=>v>=1&&v<=10000))return 'Tile size must be 1–10000 mm for a new scene mapping.';
 return '';
}

// Runtime source receipt: no arbitrary path, resource UID or latest pointer.
export function validWorkspaceSource(s){
 return !!s&&typeof s==='object'&&!Array.isArray(s)&&Object.keys(s).length===4&&keyValid(s.bundleKey)&&typeof s.output==='string'&&/^[A-Za-z][A-Za-z0-9_.-]{0,63}$/.test(s.output)&&typeof s.semantic==='string'&&typeof s.encoding==='string'&&Object.keys(semantic).some(input=>workspaceSceneChannels(s,input).length>0);
}
export function workspaceSourceMatchesDescriptor(s,t){
 if(!validWorkspaceSource(s))return false;
 const fmt=importedFormat(s);if(fmt)return t?.colorEncoding===fmt[0]&&t.channels===fmt[1]&&t.bitDepth===fmt[2];
 if(t?.bitDepth!==8)return false;
 const encoding={ 'srgb8.rgb':['srgb',3],'srgb8.rgba':['srgb',4],'normal8.rgb':['data',3],'data8.rgb':['data',3],'data8.r':['data',1]}[s.encoding];
 return !!encoding&&t.colorEncoding===encoding[0]&&t.channels===encoding[1];
}

/** Actual committed variant metadata. Missing sidecar never means compressed. */
export function compiledLabel(info,output=null,input=null,channels=null){
 const rows=(info?.compiled??[]).filter(r=>(output===null||r.output===output)&&(!input||r.input===input)&&(!channels||r.channels===channels));
 if(!rows.length)return output===null?'SOURCE ONLY':'NOT COMPILED FOR SLOT';
 return [...new Set(rows.map(r=>r.status==='COMPILED'?r.format:r.status))].join(' / ');
}
export function sourceOwnership(info){return info?.storage==='LINKED'?'LINKED':info?.storage==='EMBEDDED'?'EMBEDDED':'SOURCE UNKNOWN';}
