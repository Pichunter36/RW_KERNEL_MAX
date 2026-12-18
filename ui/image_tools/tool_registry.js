/** UI metadata only. Typed operations are validated by parameters.js and Rust. */
const definitions=[
 ['crop','Crop','crop',['color','data','normal'],[{key:'x',label:'X · px',min:0,max:'width-1'},{key:'y',label:'Y · px',min:0,max:'height-1'},{key:'width',label:'Width · px',min:1,max:'width'},{key:'height',label:'Height · px',min:1,max:'height'}], 'Drag handles or inside frame · Shift: keep aspect · Alt: symmetric · MMB/Space: pan'],
 ['resize','Resize','resize',['color','data','normal'],[{key:'width',label:'Width · px',min:1,max:4096},{key:'height',label:'Height · px',min:1,max:4096},{key:'method',label:'Sampling',choices:[['filtered','Filtered'],['nearest','Nearest']]}], 'Filtered: area downsample / linear upscale. Nearest: discrete data / masks.'],
 ['rotate','Rotate','rotate',['color','data','normal'],[{key:'degrees',label:'Rotation',choices:[[90,'90° CW'],[-90,'90° CCW'],[180,'180°']]}]],
 ['rotateAngle','Rotate · Free Angle','rotate',['color','data','normal'],[{key:'angle',label:'Angle · °',min:-180,max:180,step:.1,slider:true},{key:'method',label:'Sampling',choices:[['filtered','Filtered'],['nearest','Nearest']]}],'Fixed canvas · center pivot · black/transparent fill, flat normal outside. Drag rotation handle.' ],
 ['curves','Curves','param',['color','data'],Array.from({length:5},(_,i)=>({key:'y'+i,label:'Output @ '+(i*25)+'%',min:0,max:1,step:.01})),'Piecewise linear curve in linear RGB or data space. Drag control points.' ],
 ['exposure','Exposure','param',['color'],[{key:'ev',label:'EV',min:-8,max:8,step:.05,slider:true}]],
 ['saturation','Saturation','param',['color'],[{key:'amount',label:'Amount',min:0,max:2,step:.01,slider:true}]],
 ['morphology','Dilate / Erode','filter',['data'],[{key:'dilate',label:'Operation',choices:[[true,'Dilate'],[false,'Erode']]},{key:'radius',label:'Radius · px',min:1,max:4}]],
 ['canvasSize' ,'Canvas Size','resize',['color','data'],[{key:'width',label:'Width · px',min:1,max:4096},{key:'height',label:'Height · px',min:1,max:4096},{key:'anchor',label:'Anchor',choices:[[0,'↖'],[1,'↑'],[2,'↗'],[3,'←'],[4,'•'],[5,'→'],[6,'↙'],[7,'↓'],[8,'↘']]}],'No resampling · black / transparent fill'],
 ['offset','Offset / Tile','grid',['color','data','normal'],[{key:'x',label:'X · px',min:-4096,max:4096},{key:'y',label:'Y · px',min:-4096,max:4096}],'Wrap source edges'],['flipX','Flip horizontal','flip',['color','data','normal']],['flipY','Flip vertical','flip',['color','data','normal']],
 ['levels','Levels','param',['color','data'],[{key:'black',label:'Black',min:0,max:1,step:.01,slider:true},{key:'white',label:'White',min:0,max:1,step:.01,slider:true}]],
 ['gamma','Gamma','param',['color','data'],[{key:'gamma',label:'Gamma',min:.1,max:10,step:.05,slider:true}]],['invert','Invert','view2d',['color','data']],
 ['brightnessContrast','Brightness / Contrast','param',['color','data'],[{key:'brightness',label:'Brightness',min:-1,max:1,step:.01,slider:true},{key:'contrast',label:'Contrast',min:0,max:4,step:.01,slider:true}]],
 ['threshold','Threshold','param',['data'],[{key:'threshold',label:'Threshold',min:0,max:1,step:.01,slider:true}]],
 ['blur','Gaussian Blur 3×3','filter',['color','data']],['sharpen','Sharpen','filter',['color','data'],[{key:'amount',label:'Amount',min:0,max:2,step:.05,slider:true}]],
 ['seamBlend','Seam Blend','grid',['color','data'],[{key:'radius',label:'Edge band · px',min:1,max:256}], 'Blend opposite edge bands; use Tiled preview to inspect.'],['normalizeNormal','Normalize Normal','param',['normal']],
 ['flipGreen','Flip green (Y)','flip',['normal']],['normalStrength','Normal strength','param',['normal'],[{key:'strength',label:'Strength',min:0,max:4,step:.05,slider:true}]]
];
export const IMAGE_TOOLS=Object.freeze(definitions.map(([id,label,icon,semantics,fields=[],help=''])=>Object.freeze({id,label,icon,semantics,fields,help})));
export const imageTool=id=>IMAGE_TOOLS.find(t=>t.id===id);
export const toolLabel=id=>imageTool(id)?.label??id;
export const toolsFor=semantic=>IMAGE_TOOLS.filter(t=>t.id!=='rotateAngle'&&t.semantics.includes(semantic));
export function toolFields(id,{width,height}){const values={width,height,'width-1':width-1,'height-1':height-1};return (imageTool(id)?.fields??[]).map(f=>({...f,max:typeof f.max==='string'?values[f.max]:f.max,step:f.step??1}));}
