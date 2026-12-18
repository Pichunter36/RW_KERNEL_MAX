// Deterministic JS reference fixtures for C1.1 native parity.
// Regenerate after intentional changes to ui/curve2d.js: `node scripts/generate_curve2d_c1_1_fixtures.mjs`.
// CI: `node scripts/generate_curve2d_c1_1_fixtures.mjs --check`.
import {writeFileSync,readFileSync} from 'node:fs';
import {fileURLToPath} from 'node:url';
import {resolve,dirname} from 'node:path';
import {buildCurve2D,sampleCurve2D} from '../ui/curve2d.js';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const output=resolve(root,'doc/EXAMPLES/RW_CURVE2D_C1_1_PARITY_FIXTURES.json');
const p=(pointUid,u,v,behavior='sharp')=>({pointUid,u,v,behavior});
const sourceCases=[
 {name:'open_two_sharp',closed:false,authored:[p('a',0,0),p('b',10,0)]},
 {name:'open_two_smooth_endpoints',closed:false,authored:[p('start',-10,3,'smooth'),p('end',18,15,'smooth')]},
 {name:'open_three_mixed',closed:false,authored:[p('p0',0,0),p('p1',10,18,'smooth'),p('p2',27,-6)]},
 {name:'open_four_mixed',closed:false,authored:[p('a',0,0),p('b',9,21,'smooth'),p('c',23,-4,'smooth'),p('d',34,12)]},
 {name:'open_four_all_smooth',closed:false,authored:[p('a',-8,0,'smooth'),p('b',10,17,'smooth'),p('c',26,-9,'smooth'),p('d',40,5,'smooth')]},
 {name:'closed_four_sharp',closed:true,authored:[p('a',0,0),p('b',20,0),p('c',20,20),p('d',0,20)]},
 {name:'closed_five_mixed',closed:true,authored:[p('p1',0,0),p('p2',20,20,'smooth'),p('p3',40,0,'smooth'),p('p4',60,20),p('p5',0,-14)]},
 {name:'closed_six_smooth',closed:true,authored:[p('a',0,0,'smooth'),p('b',10,14,'smooth'),p('c',28,22,'smooth'),p('d',39,2,'smooth'),p('e',23,-12,'smooth'),p('f',6,-10,'smooth')]},
 {name:'closed_nonuniform',closed:true,chordErrorMm:0.01,authored:[p('a',0,0),p('b',0.001,0.5,'smooth'),p('c',2,30,'smooth'),p('d',80,45),p('e',200,3,'smooth'),p('f',30,-8)]},
 {name:'open_short_edge',closed:false,chordErrorMm:0.001,authored:[p('a',0,0),p('b',0.000002,0.000003,'smooth'),p('c',12,18,'smooth'),p('d',25,1)]},
 {name:'closed_large_coordinates',closed:true,chordErrorMm:0.25,authored:[p('a',100000,250000),p('b',101000,250010,'smooth'),p('c',101200,250400,'smooth'),p('d',100500,250850),p('e',99800,250310)]},
];
const cases=sourceCases.map(({name,closed,authored,chordErrorMm=0.05,maxPoints=8192})=>{
 const built=buildCurve2D(authored,{closed});
 return {name,closed,chordErrorMm,maxPoints,authored,expected:{segments:built.segments,samples:sampleCurve2D(built,{chordErrorMm,maxPoints})}};
});
const value=JSON.stringify({contract:'RW_CURVE2D_C1_1_PARITY_1.0',description:'JS baseline for Rust Curve2D C1.1: fixed centripetal interpolation and deterministic sampling, no tension.',cases},null,2)+'\n';
if(process.argv.includes('--check')) {
 if(readFileSync(output,'utf8')!==value){throw Error('CURVE2D_PARITY_FIXTURE_STALE');}
 console.log(`C1.1 fixture up to date (${cases.length} cases)`);
} else {
 writeFileSync(output,value);
 console.log(`Written ${output} (${cases.length} cases)`);
}
