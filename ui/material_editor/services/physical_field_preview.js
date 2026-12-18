/** Read-only CPU physical reference. Native owns semantic/range validation;
 * these descriptors only define the controls and fail-closed display wire. */
export const PHYSICAL_REFERENCE_FIELDS=Object.freeze([
 {id:'specular_weight',label:'Specular Weight',unit:'1',channels:1,positive:false,start:0,end:2},
 {id:'specular_ior',label:'Specular IOR',unit:'1',channels:1,positive:true,start:1,end:2},
 {id:'coat_ior',label:'Coat IOR',unit:'1',channels:1,positive:true,start:1,end:2},
 {id:'emission_luminance',label:'Emission Luminance',unit:'cd/m2',channels:1,positive:false,start:0,end:1500},
 {id:'emission_color',label:'Emission Color',unit:'linear-srgb',channels:3,positive:false,start:0,end:8},
 {id:'thin_film_thickness',label:'Thin Film Thickness',unit:'um',channels:1,positive:false,start:0,end:1},
 {id:'thin_film_ior',label:'Thin Film IOR',unit:'1',channels:1,positive:true,start:1,end:2},
].map(Object.freeze));
const fail=()=>{throw Error('MAT_PHYSICAL_PREVIEW_INVALID');};
const hash=v=>typeof v==='string'&&/^[a-f0-9]{64}$/.test(v);
const near=(a,b)=>Math.abs(a-b)<=1e-10*Math.max(Math.abs(a),Math.abs(b),1e-35);
export function physicalFieldsFor(kind){return PHYSICAL_REFERENCE_FIELDS.filter(f=>kind===(f.channels===3?'V.color3':'V.scalar'));}
export function physicalPreviewRange(kind,request){
 const f=physicalFieldsFor(kind).find(f=>f.id===request?.semantic);
 if(!f||!['fixed','postSample','compare'].includes(request.mode)||!Number.isInteger(request.mip)||request.mip<0||request.mip>31||request.mode==='postSample'&&request.mip!==0)fail();
 const endpoint=v=>{if(!Array.isArray(v)||v.length!==3||v.some((x,i)=>!Number.isFinite(x)||i>=f.channels&&x!==0||i<f.channels&&(x<0||f.positive&&x<=0||!Number.isFinite(Math.fround(x))||x!==0&&Math.fround(x)===0)))fail();return v.map(x=>x===0?0:x);};
 return {semantic:f.id,start:endpoint(request.start),end:endpoint(request.end),mode:request.mode,mip:request.mip};
}
export function validatePhysicalPreview(raw,request){
 const r=request.physicalRange,f=physicalFieldsFor(request.kind).find(f=>f.id===r?.semantic),bytes=raw instanceof ArrayBuffer?new Uint8Array(raw):raw instanceof Uint8Array?raw:null;
 if(!f||!['fixed','postSample'].includes(r.mode)||!bytes||bytes.length<9||bytes.length>4*1024*1024||![82,87,80,49].every((v,i)=>bytes[i]===v))fail();
 const view=new DataView(bytes.buffer,bytes.byteOffset,bytes.byteLength),n=view.getUint32(4,true),base=8+n,count=request.extent**2;
 if(n<2||n>65536||base+count*f.channels*4!==bytes.length)fail();
 let h;try{h=JSON.parse(new TextDecoder('utf-8',{fatal:true}).decode(bytes.subarray(8,base)));}catch{fail();}
 if(h?.schema!=='rw.physicalReference/1'||h.scope!=='CPU_REFERENCE_ONLY'||h.targetAdmission!=='UNQUALIFIED'||h.semantic!==r.semantic||h.unit!==f.unit||h.mode!==r.mode||h.mip!==r.mip||h.width!==request.extent||h.height!==request.extent||h.channels!==f.channels||!Array.isArray(h.planeMm)||h.planeMm.length!==2||h.planeMm.some(v=>v!==request.mm)||!hash(h.source?.rootIdentity)||h.source?.scope!=='SEALED_EXECUTION_CLOSURE')fail();
 for(const k of ['start','end'])if(!Array.isArray(h.range?.[k])||h.range[k].length!==3||h.range[k].some((v,i)=>v!==r[k][i]))fail();
 if(r.mode==='fixed'){const a=h.artifact;if(a?.scope!=='CPU_FIXED_PREPARED'||a.targetAdmission!=='UNQUALIFIED'||a.semantic!==r.semantic||a.unit!==f.unit||a.format!==(f.channels===3?'RGBA32_FLOAT':'R32_FLOAT')||!hash(a.compileKey)||!hash(a.payloadSha256)||!Number.isInteger(a.mipCount)||a.mipCount<=r.mip||a.source?.rootIdentity!==h.source.rootIdentity)fail();for(const k of ['start','end'])if(!Array.isArray(a.range?.[k])||a.range[k].length!==3||a.range[k].some((v,i)=>v!==r[k][i]))fail();}else if(h.artifact!==null)fail();
 const values=new Float32Array(count*f.channels),low=Array(f.channels).fill(Infinity),high=Array(f.channels).fill(-Infinity),sum=Array(f.channels).fill(0);
 for(let i=0;i<values.length;i++){const c=i%f.channels,v=view.getFloat32(base+4*i,true),a=Math.fround(r.start[c]),b=Math.fround(r.end[c]);if(!Number.isFinite(v)||Object.is(v,-0)||v<Math.min(a,b)||v>Math.max(a,b)||f.positive&&v<=0)fail();values[i]=v;low[c]=Math.min(low[c],v);high[c]=Math.max(high[c],v);sum[c]+=v;}
 if(!Array.isArray(h.stats)||h.stats.length!==f.channels||h.stats.some((s,i)=>s?.min!==low[i]||s.max!==high[i]||!Number.isFinite(s.mean)||!near(s.mean,sum[i]/count)))fail();
 return {receipt:h,values};
}
/** Display only: explicit endpoint normalization, never written back or used
 * as a material value. Descending ranges retain their declared direction. */
export function physicalDisplayPixels(frame){
 const {receipt:r,values}=frame,out=new Uint8ClampedArray(r.width*r.height*4);
 const byte=(v,c)=>{const a=r.range.start[c],b=r.range.end[c];return Math.round(255*Math.max(0,Math.min(1,a===b?0.5:(v-a)/(b-a))));};
 for(let i=0;i<r.width*r.height;i++){const k=i*r.channels;if(r.channels===1){const v=byte(values[k],0);out.set([v,v,v,255],i*4);}else out.set([byte(values[k],0),byte(values[k+1],1),byte(values[k+2],2),255],i*4);}
 return out;
}

/** Paired CPU reference from a single authorized snapshot. No numerical
 * equivalence claim: the chosen Fixed mip and PostSample footprint may differ. */
export function validatePhysicalComparison(raw,request){
 const bytes=raw instanceof ArrayBuffer?new Uint8Array(raw):raw instanceof Uint8Array?raw:null;
 if(request.physicalRange?.mode!=='compare'||!bytes||bytes.length<12||bytes.length>8*1024*1024+12||![82,87,80,50].every((v,i)=>bytes[i]===v))fail();
 const v=new DataView(bytes.buffer,bytes.byteOffset,bytes.byteLength),a=v.getUint32(4,true),b=v.getUint32(8,true);
 if(a<9||b<9||a>4*1024*1024||b>4*1024*1024||12+a+b!==bytes.length)fail();
 const fixed=validatePhysicalPreview(bytes.subarray(12,12+a),{...request,physicalRange:{...request.physicalRange,mode:'fixed'}});
 const post=validatePhysicalPreview(bytes.subarray(12+a),{...request,physicalRange:{...request.physicalRange,mode:'postSample',mip:0}});
 if(JSON.stringify(fixed.receipt.source)!==JSON.stringify(post.receipt.source))fail();
 const {channels,width,height}=fixed.receipt,count=width*height;
 const accum=Array.from({length:channels},()=>({sum:0,abs:0,squares:0,maxAbs:0}));
 for(let i=0;i<fixed.values.length;i++){const d=fixed.values[i]-post.values[i],s=accum[i%channels];s.sum+=d;s.abs+=Math.abs(d);s.squares+=d*d;s.maxAbs=Math.max(s.maxAbs,Math.abs(d));}
 const stats=accum.map(s=>({bias:s.sum/count,mae:s.abs/count,rmse:Math.sqrt(s.squares/count),maxAbs:s.maxAbs}));
 return {fixed,post,stats};
}
/** Absolute difference visualization only, max of RGB lanes in physical units.
 * Zero residual is black; full scale is the maximum absolute residual. */
export function physicalDifferencePixels(pair){
 const {width,height,channels}=pair.fixed.receipt,out=new Uint8ClampedArray(width*height*4),scale=Math.max(...pair.stats.map(s=>s.maxAbs));
 for(let i=0;i<width*height;i++){let d=0;for(let c=0;c<channels;c++){const k=i*channels+c;d=Math.max(d,Math.abs(pair.fixed.values[k]-pair.post.values[k]));}const g=scale===0?0:Math.round(255*d/scale);out.set([g,g,g,255],i*4);}
 return out;
}
