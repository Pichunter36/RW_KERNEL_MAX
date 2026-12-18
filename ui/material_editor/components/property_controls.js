import {bindNumericLabelScrub} from '../../scrub_fields.js';
/** Shared compact property/resource controls. */
import {workspaceSourceBlob} from './workspace_source_image.js';
import {rwSegment} from '../../appearance_controls.js';
import {GENERATOR_OPERATOR_GLYPHS} from '../../texture_graph/operator_presentation.js';
import {MATERIAL_NODE_REGISTRY,materialNodeSvg} from '../services/material_node_registry.js';
export const PROPERTY_ICONS={...Object.fromEntries(MATERIAL_NODE_REGISTRY.map(r=>[r.id,materialNodeSvg(r.id).replace(/^<svg[^>]*>/,'').replace(/<\/svg>$/,'')])),...GENERATOR_OPERATOR_GLYPHS,listDetails:'<rect x="3" y="4" width="6" height="6"/><rect x="3" y="14" width="6" height="6"/><path d="M12 5H21M12 9H18M12 15H21M12 19H18"/>',star:'<path d="m12 2 3 6 7 1-5 5 1 7-6-3-6 3 1-7-5-5 7-1z"/>',apply:'<path d="m4 12 5 5L20 6"/>',sortAsc:'<path d="M4 20V4m-3 3 3-3 3 3M10 5h10M10 10h8M10 15h6M10 20h4"/>',sortDesc:'<path d="M4 4v16m-3-3 3 3 3-3M10 5h4M10 10h6M10 15h8M10 20h10"/>',reset:'<path d="M4 12a8 8 0 1 0 2-5M4 4v5h5"/>',eye:'<ellipse cx="12" cy="12" rx="9" ry="6"/><circle cx="12" cy="12" r="2.5"/>',eyeOff:'<ellipse cx="12" cy="12" rx="9" ry="6"/><path d="M3 3l18 18"/>',up:'<path d="m6 15 6-6 6 6"/>',tools:'<path d="M14 6a5 5 0 0 0-6 6L3 17l4 4 5-5a5 5 0 0 0 6-6l-4 4-4-4z"/>',crop:'<path d="M6 3v15h15M3 6h15v15"/>',resize:'<rect x="3" y="3" width="13" height="13"/><path d="M10 10h11v11H10z"/>',rotate:'<path d="M5 10a8 8 0 1 1 7 10M5 4v6h6"/>',flip:'<path d="M11 3v18M3 7l5 5-5 5zM21 7l-5 5 5 5z"/>',navigate:'<path d="M4 3v17l5-5 5 5 3-3-5-5 8-2z"/>',package:'<path d="M3 7l9-4 9 4v13H3zM3 7l9 4 9-4M12 11v9M8 5l9 4"/>',external:'<path d="M13 3h8v8M21 3l-11 11M10 5H3v16h16v-7"/>',pin:'<path d="M8 3h8l-1 7 4 4H5l4-4zM12 14v7"/>',history:'<path d="M3 12a9 9 0 1 1 3 7M3 4v8h8M12 7v5l4 2"/>',folderMove:'<path d="M3 5h7l3 3h8v12H3zM7 14h10m-3-3 3 3-3 3"/>',more:'<circle cx="5" cy="12" r="1"/><circle cx="12" cy="12" r="1"/><circle cx="19" cy="12" r="1"/>',link:'<path d="m10 13 4-4M7 7l-3 3a4 4 0 0 0 6 6l3-3m-2-2 3-3a4 4 0 0 1 6 6l-3 3"/>',copy:'<rect x="8" y="8" width="12" height="12"/><path d="M4 16V4h12"/>',folder:'<path d="M3 5h7l3 3h8v12H3z"/>',folderPlus:'<path d="M3 5h7l3 3h8v12H3zM12 11v6m-3-3h6"/>',library:'<path d="M4 4h3v16H4zM10 4h3v16h-3zM16 5l3-1 4 15-3 1z"/>',procedural:'<path d="M3 16c3 0 3-8 6-8s3 8 6 8 3-8 6-8M3 21h18M3 3h18"/>',addImage:'<rect x="3" y="4" width="14" height="16"/><path d="m4 16 4-4 3 3 3-3M20 3v8m-4-4h8"/>',add:'<path d="M12 5v14M5 12h14"/>',filter:'<path d="M3 5h18l-7 8v6l-4 2v-8z"/>',trash:'<path d="M4 6h16M8 6V4h8v2M7 6l1 14h8l1-14"/>',edit:'<path d="m4 16 11-11 4 4L8 20H4zM13 7l4 4"/>',archive:'<path d="M4 8h16v12H4zM3 4h18v4H3zM9 12h6"/>',save:'<path d="M4 3h13l3 3v15H4zM8 3v6h8V3M8 21v-8h8v8"/>',layers:'<path d="m12 3 10 5-10 5L2 8zM2 12l10 5 10-5M2 16l10 5 10-5"/>',inspect:'<circle cx="10" cy="10" r="6"/><path d="m15 15 6 6M10 7v6M7 10h6"/>',settings:'<circle cx="12" cy="12" r="3"/><path d="m9 3 1 3h4l1-3 3 2-1 3 2 3 3 1-1 4-3-1-3 2v4h-4v-3l-3-2-3 1-2-4 3-1 1-3-2-3z"/>',undo:'<path d="M4 10l5-5M4 10l5 5M4 10h9a6 6 0 0 1 0 12"/>',redo:'<path d="m20 10-5-5m5 5-5 5m5-5h-9a6 6 0 0 0 0 12"/>',view2d:'<rect x="3" y="4" width="18" height="16" rx="1"/><path d="m4 17 5-5 4 4 3-3 4 4M15 8h2"/>',view3d:'<path d="m12 3 9 5v8l-9 5-9-5V8zM3 8l9 5 9-5M12 13v8"/>',replace:'<rect x="3" y="4" width="13" height="12" rx="1"/><path d="m4 13 4-4 3 3 2-2 2 2M17 7h4v4M21 7l-4 4M20 17h-8m3-3-3 3 3 3"/>',close:'<path d="m6 6 12 12M18 6 6 18"/>',left:'<path d="m15 6-6 6 6 6"/>',refresh:'<path d="M20 11a8 8 0 1 0-2 6M20 4v7h-7"/>',live:'<path d="M3 12h4l3-7 4 14 3-7h4"/>',slot:'<rect x="3" y="3" width="18" height="18"/><path d="m4 17 5-5 4 4 3-3 4 4M16 6v6m-3-3h6"/>',chevron:'<path d="m6 9 6 6 6-6"/>',right:'<path d="m9 6 6 6-6 6"/>',unlink:'<path d="m10 13 4-4M3 3l18 18M7 7l-3 3a4 4 0 0 0 6 6l2-2m0-8 2-2a4 4 0 0 1 6 6l-3 3"/>',grid:'<path d="M3 3h7v7H3zM14 3h7v7h-7zM3 14h7v7H3zM14 14h7v7h-7z"/>',list:'<path d="M7 5h14M7 12h14M7 19h14M3 5h1M3 12h1M3 19h1"/>',param:'<path d="M4 6h16M4 12h16M4 18h16M9 3v6m6 0v6m-5 0v6"/>',graph:'<rect x="3" y="3" width="6" height="6"/><rect x="15" y="15" width="6" height="6"/><path d="M9 6h9v9"/>'};
import {el} from '../../graph_ui/dom.js';
import {namePropertyControl} from '../../graph_ui/compact_property.js';
export {el};
export function btn(text,fn,disabled=false,icon=null){const b=el('button','mp-button',icon?'':text);b.type='button';b.disabled=disabled;b.title=text;b.setAttribute('aria-label',text);if(icon)b.innerHTML=`<svg viewBox="0 0 24 24" aria-hidden="true">${PROPERTY_ICONS[icon]}</svg>`;if(fn)b.addEventListener('click',fn);return b;}
/** Labeled action rows retain an SVG but never rely on tooltip to name a menu item. */
export function actionRow(text,fn,disabled=false,icon=null){const b=btn(text,fn,disabled,icon);if(icon)b.append(el('span','',text));b.classList.add('rw-me-action-row');return b;}
/** Two equal scope segments and one fixed-width project-library icon. */
export function resourceScopes(values,value,change,libraryAction=null,libraryActive=false,libraryLabel='Project Library'){
 const row=el('div','rw-resource-scopes');row.setAttribute('role','group');row.setAttribute('aria-label','Resource scope');
 const group=segments(values,libraryActive?null:value,change);row.append(group);
 if(libraryAction){const b=btn(libraryLabel,libraryAction,false,'library');b.classList.add('rw-resource-library-toggle');b.classList.toggle('active',libraryActive);b.setAttribute('aria-pressed',String(libraryActive));row.append(b);}return row;
}
export function note(text){return el('small','mp-note',text);}
/** Persistent feedback, separate from ordinary help copy. */
export function statusNote(text=''){const n=note(text);n.setAttribute('role','status');n.setAttribute('aria-live','polite');n.setAttribute('aria-atomic','true');return n;}
export const textureImageSource=asset=>asset.sourceUrl??(asset.workspaceSource?null:'data:image/png;base64,'+asset.dataBase64);
export function img(asset,invoke){const n=el('img');n.alt='Source texture';n.draggable=false;
 if(!asset.workspaceSource){n.src=textureImageSource(asset);return n;}
 n.alt='Loading source texture…';
 // Cards are built detached and appended synchronously. Start only after mount.
 void Promise.resolve().then(()=>workspaceSourceBlob(asset,invoke,()=>n.isConnected,true)).then(blob=>{if(!n.isConnected)return;const url=URL.createObjectURL(blob);const release=()=>URL.revokeObjectURL(url);n.onload=()=>{release();n.alt='Source texture';};n.onerror=()=>{release();n.alt='Source unavailable';};n.src=url;}).catch(e=>{if(n.isConnected){n.alt='Source unavailable';n.title=String(e);}});
 return n;
}
export function segments(values,value,change,disabled=false){const n=el('div','mp-segments');for(const v of values){const b=rwSegment(v,()=>change(v),v===value);b.disabled=disabled;n.append(b);}return n;}
export function labelled(label,...controls){const n=el('div','mp-detail-row rw-me-labelled'),caption=el('span','',label);caption.title=label;n.append(caption,...controls.map((control,i)=>namePropertyControl(control,controls.length===1?label:control.type==='range'?label+' slider':control.type==='number'&&controls.some(c=>c.type==='range')?label+' value':label+' · '+(i+1))));return n;}

// Display-space palette conversion; canonical procedural values remain linear RGB.
export function linearRGBHex(rgb){return '#'+rgb.slice(0,3).map(v=>{const x=Math.min(1,Math.max(0,v));return Math.round(255*(x<=.0031308?12.92*x:1.055*x**(1/2.4)-.055)).toString(16).padStart(2,'0');}).join('');}
export function hexLinearRGB(hex){if(!/^#[0-9a-f]{6}$/i.test(hex))throw Error('INVALID_COLOR');return [1,3,5].map(i=>{const x=parseInt(hex.slice(i,i+2),16)/255;return x<=.04045?x/12.92:((x+.055)/1.055)**2.4;});}
// UI step only if recipe does not declare a step. Never infer new semantic limits.
export function parameterStep({min,max,step,integer=false}){if(Number(step)>0)return Number(step);if(integer)return 1;if(!Number.isFinite(min)||!Number.isFinite(max)||max-min>1000)return .1;return Math.max(.001,10**Math.floor(Math.log10((max-min)/100||.001)));}

/** Numeric row label can scrub a single editable scalar. Vector components
 * retain individual labels/fields; never guess which component to change. */
export function scrubLabelled(label,...controls){
 const row=labelled(label,...controls),numbers=row.querySelectorAll('input[type="number"]');
 if(numbers.length===1){const n=numbers[0],range=row.querySelector('input[type="range"]');
  const sync=v=>{if(range)range.value=String(v);n.dispatchEvent(new Event('input',{bubbles:true}));};
  bindNumericLabelScrub(row.firstElementChild,n,{step:range?Number(range.step):Number(n.step)||.1,integer:n.dataset.scrubInteger==='true',onPreview:sync,onCancel:sync});}
 return row;
}
