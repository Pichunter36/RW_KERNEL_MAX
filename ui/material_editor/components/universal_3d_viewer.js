/** Shared interactive 3D viewport. Source adapters only supply native inputs;
 * this component owns the canvas, geometry selector, orbit/zoom and visibility.
 * One foreground workspace runs at a time; each mount retains its camera.
 */
import {createMaterialPreviewRenderer} from '../../material_preview_renderer.js';
import {materialIconButton} from './material_editor_controls.js';
import {el} from './property_controls.js';
export const UNIVERSAL_PREVIEW_SHAPES=Object.freeze([['plane','plane'],['slab','slab'],['box','cube'],['cylinder','cylinder'],['sphere','sphere'],['relay','relay']].map(Object.freeze));
export function createUniversal3DViewer({initialShape='sphere',onShapeChange=()=>{},...options}={}){
 const surface=el('div','rw-material-preview-canvas'),canvas=el('canvas'),shapes=el('div','rw-material-preview-shapes');
 const hint=el('p','','Drag to rotate · wheel to zoom · double-click to reset');
 const extent=el('div','rw-universal-preview-extent'),label=el('span','','Size · mm'),size=el('input');size.type='number';size.min='1';size.max='10000';size.step='any';size.placeholder='Auto';size.setAttribute('aria-label','Preview sample maximum physical dimension in millimetres. Empty uses original sample size.');size.title='Physical sample size, not tile size or camera zoom';extent.append(label,size);
 canvas.setAttribute('aria-label','Interactive 3D preview. Drag to rotate; wheel to zoom; double-click to reset.');
 shapes.setAttribute('role','group');shapes.setAttribute('aria-label','Preview geometry');surface.append(canvas,extent,hint);
 let shape=initialShape;const renderer=createMaterialPreviewRenderer(canvas,options);renderer.setVisible(false);renderer.setShape(shape);
 size.addEventListener('change',()=>{const v=size.value.trim()===''?null:Number(size.value);if(v!==null&&(!Number.isFinite(v)||v<1||v>10000)){size.value=sampleSize===null?'':String(sampleSize);return;}sampleSize=v;renderer.setSampleSizeMm(v);});let sampleSize=null;
 function select(next){if(!UNIVERSAL_PREVIEW_SHAPES.some(([name])=>name===next))throw Error('MATERIAL_PREVIEW_SHAPE_UNKNOWN');if(shape===next)return;shape=next;sync();renderer.setShape(shape);onShapeChange(shape);}
 function sync(){for(const item of shapes.children){const selected=item.dataset.previewShape===shape;item.classList.toggle('active',selected);item.setAttribute('aria-pressed',String(selected));}}
 for(const [name,icon] of UNIVERSAL_PREVIEW_SHAPES){const b=materialIconButton(name==='relay'?'Preview RW RELAY':'Preview '+name,icon,()=>select(name));b.dataset.previewShape=name;shapes.append(b);}sync();
 return {surface,canvas,shapes,renderer,getShape:()=>shape,getSampleSize:()=>sampleSize,select,dispose(){renderer.dispose();surface.remove();shapes.remove();}};
}
