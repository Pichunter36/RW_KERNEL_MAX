// C1.2: canonical mixed-point Profile2D -> Region2D parity fixtures.
// The JS resolver generates expected derived topology; Rust consumes the exact same
// authored documents and compares every resolved point. Nothing is stored as authoring mesh.
import {readFileSync,writeFileSync} from 'node:fs';
import {fileURLToPath} from 'node:url';
import {dirname,resolve} from 'node:path';
import {profile2D,point,resolveProfile2D} from '../ui/profile2d_model.js';
import {setPointBehavior} from '../ui/profile2d_point_behaviors.js';
const dir=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const output=resolve(dir,'doc/EXAMPLES/RW_CURVE2D_C1_2_PROFILE_REGION_FIXTURES.json');
const polygon=(uid,positions)=>{
 const p=profile2D(positions.map(([u,v],i)=>point(`${uid}_p${i+1}`,u,v)));
 p.profileUid=uid;p.elements[0].loopUid=`${uid}_loop`;
 return p;
};
const circle=(id,x,y,r,operation='SUBTRACT')=>({elementUid:`${id}_element`,operation,loopUid:`${id}_loop`,points:[],shape:{shapeUid:`${id}_shape`,kind:'circle',centerU:x,centerV:y,radius:r}});
const original=polygon('c12_rectangle',[[-60,-35],[60,-35],[60,35],[-60,35]]);
const withHole=structuredClone(original);withHole.profileUid='c12_rectangle_hole';withHole.elements.push(circle('c12_hole',0,0,10));
const smooth=polygon('c12_smooth',[[-60,-30],[60,-30],[60,20],[36,37],[0,23],[-36,37],[-60,20]]);
let smoothSingle=setPointBehavior(smooth,'c12_smooth_p4','smooth');
let mixed=polygon('c12_mixed',[[-55,-30],[55,-30],[55,22],[26,38],[-12,25],[-55,20]]);
mixed=setPointBehavior(mixed,'c12_mixed_p1','fillet',4);
mixed=setPointBehavior(mixed,'c12_mixed_p2','chamfer',3);
mixed=setPointBehavior(mixed,'c12_mixed_p4','smooth');
let uniform=polygon('c12_uniform',[[-45,-26],[45,-26],[45,26],[-45,26]]);
uniform.elements[0].cornerTreatment={kind:'fillet',radiusMm:5};
uniform=setPointBehavior(uniform,'c12_uniform_p2','sharp');
let withMixedHole=structuredClone(mixed);withMixedHole.profileUid='c12_mixed_hole';withMixedHole.elements.push(circle('c12_hole_circle',0,0,7));
let notch=polygon('c12_notch',[[-50,-30],[50,-30],[50,30],[-50,30]]);
notch=setPointBehavior(notch,'c12_notch_p4','smooth');notch.elements.push(circle('c12_notch_cut',51,0,12));
let twoIslands=structuredClone(smoothSingle);twoIslands.profileUid='c12_two_islands';
twoIslands.elements.push({elementUid:'island2_e',operation:'ADD',loopUid:'island2_loop',points:[point('island2_a',100,-12),point('island2_b',135,-12),point('island2_c',135,13),point('island2_d',100,13)]});
let disabled=structuredClone(withMixedHole);disabled.profileUid='c12_disabled_hole';disabled.elements[1].enabled=false;
let badFillet=structuredClone(original);badFillet.profileUid='c12_invalid_fillet';badFillet=setPointBehavior(badFillet,'c12_rectangle_p1','fillet',100);
let badSelf=polygon('c12_invalid_cross',[[0,0],[25,25],[0,25],[25,0]]);
const defs=[
 ['sharp_rectangle',original,8],
 ['rectangle_with_hole',withHole,12],
 ['one_smooth_point',smoothSingle,6],
 ['mixed_local_corners',mixed,9],
 ['uniform_fillet_with_sharp_override',uniform,5],
 ['mixed_curve_with_hole',withMixedHole,14],
 ['smooth_with_boundary_cut',notch,10],
 ['two_islands_smooth_and_sharp',twoIslands,4],
 ['temporarily_disabled_hole',disabled,10],
 ['reject_overlap_setback',badFillet,null],
 ['reject_bow_tie',badSelf,null],
];
const simpleLoop=loop=>({loopUid:loop.loopUid,points:loop.points.map(({pointUid,u,v})=>({pointUid,u,v}))});
const cases=defs.map(([name,authored,depthMm])=>{
 try {
  const resolved=resolveProfile2D(authored);
  return {name,authored,depthMm,expected:{profileUid:resolved.profileUid,regions:resolved.regions.map(r=>({outerLoop:simpleLoop(r.outerLoop),holes:r.holes.map(simpleLoop)}))}};
 }catch(e){
  if(depthMm!==null)throw new Error(`Fixture ${name}: ${e.message}`);
  return {name,authored,expectedError:String(e.message)};
 }
});
const result=JSON.stringify({contract:'RW_CURVE2D_C1_2_PROFILE_REGION_1.0',reference:'ui/profile2d_model.js',coordinateToleranceMm:1e-8,description:'Canonical Profile2D 2.0 authored inputs and full derived JS Region2D points. No Tension. Rust must validate identical topology/UIDs and extrudable results.',cases},null,2)+'\n';
if(process.argv.includes('--check')){
 if(readFileSync(output,'utf8')!==result)throw Error('CURVE2D_C1_2_PROFILE_FIXTURES_STALE');
 console.log(`C1.2 profile fixtures up to date (${cases.length} cases)`);
}else{
 writeFileSync(output,result);console.log(`C1.2 profile fixtures generated (${cases.length} cases) -> ${output}`);
 for(const c of cases)console.log(c.name, c.expectedError||`regions=${c.expected.regions.length}, points=${c.expected.regions.reduce((s,r)=>s+r.outerLoop.points.length+r.holes.reduce((t,h)=>t+h.points.length,0),0)}`);
}
