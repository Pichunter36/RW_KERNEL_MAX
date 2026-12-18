import {INT0_QA} from './interactive_int0.js';
export {INT0_QA,INT0_CONTRACT,INT0_DEFAULT,interactiveInt0Intent,interactiveInt0SwitchLane,interactiveInt0CaptureContext} from './interactive_int0.js';
/** RT6-2A render-session presets. This is NOT an authored Lighting Document. */
export const RT_QUALITY_PRESETS=Object.freeze({
 FAST:16,PREVIEW:32,BALANCED:128,HIGH:512,ULTRA:2048
});
export const RT_QUALITY_PRESET_NAMES=Object.freeze(Object.keys(RT_QUALITY_PRESETS));
export const RT_QUALITY_DEFAULT='BALANCED';
// RT_UI_2: without proven DLSS SR/RR upscale there is NO useful subnative
// Interactive preset. All variants trace native pixels; budget is indirect depth.
// The RT6 SPP value is validation metadata, never an Interactive accumulation cap.
export const RT_INTERACTIVE_PRESETS=Object.freeze({
 PERFORMANCE:Object.freeze({gpuPreset:'BALANCED',scale:100,depth:2}),
 BALANCED:Object.freeze({gpuPreset:'HIGH',scale:100,depth:3}),
 QUALITY:Object.freeze({gpuPreset:'ULTRA',scale:100,depth:4}),
});
export const RT_INTERACTIVE_PRESET_KEY='rw.kernel.max.rt.interactive.preset.v1';
export const RT_QUALITY_UI_KEY='rw.kernel.max.rt.quality.preset.v1';
export const RT_QUALITY_CUSTOM_SPP_KEY='rw.kernel.max.rt.quality.custom-spp.v1';
export const RT_QUALITY_CUSTOM_SPP_ENABLED_KEY='rw.kernel.max.rt.quality.custom-enabled.v1';
export function validCustomSpp(n){return Number.isInteger(n)&&n>=16&&n<=2048&&n%16===0;}
export const RT_QUALITY_DEPTH_KEY='rw.kernel.max.rt.quality.depth.v1';
export const RT_QUALITY_SCALE_KEY='rw.kernel.max.rt.quality.scale.v1';
export const RT_QUALITY_SCALE_VALUES=Object.freeze([50,75,100]);
export const RT_QUALITY_SCALES=Object.freeze({FAST:50,PREVIEW:75,BALANCED:100,HIGH:100,ULTRA:100});
export function resolveScale(name,override){return RT_QUALITY_SCALE_VALUES.includes(override)?override:RT_QUALITY_SCALES[normalizeQuality(name)];}
export const RT_QUALITY_DEPTHS=Object.freeze({FAST:1,PREVIEW:1,BALANCED:2,HIGH:3,ULTRA:3});
export function defaultDepth(name){return RT_QUALITY_DEPTHS[normalizeQuality(name)];}
export function resolveDepth(name,override){return Number.isInteger(override)&&override>=1&&override<=5?override:defaultDepth(name);}
export function targetSpp(name){
 if(!Object.hasOwn(RT_QUALITY_PRESETS,name))throw Error('RW_RT6_QUALITY_PRESET_INVALID');
 return RT_QUALITY_PRESETS[name];
}
export function normalizeQuality(name){return Object.hasOwn(RT_QUALITY_PRESETS,name)?name:RT_QUALITY_DEFAULT;}

// RT6-2C2A: viewport-only AOV selector; no authored lighting/material changes.
// RT6-2C2C: spatial RELAX isolation. Diagnostics are viewport-only and never saved.
export const RT_DENOISE_VIEWS=Object.freeze([
 [0,'NVIDIA RELAX'],[1,'RAW'],[2,'RAW SPEC'],[3,'NRD SPEC'],[4,'NORMAL'],[5,'HIT DIST'],
 [6,'SPEC NO HIT T'],[7,'SPEC NO HISTORY'],[8,'SPEC NO PREPASS'],[9,'SPEC TIGHT'],
 [10,'NRD NORMAL'],[11,'NORMAL ERROR'],[12,'NRD ROUGH'],[13,'VIEW Z'],
 [14,'MOTION'],[15,'SPEC HIT IN'],[16,'SPEC HIT OUT'],[17,'SPEC FACTOR'],
 [18,'SPEC INPUT'],[19,'SPEC OUTPUT'],[20,'SPEC DELTA'],[21,'NORMAL REF'],
 [22,'SPEC NO MV'],[23,'SPEC FIXED ROUGH'],[24,'SPEC NO DEMOD'],
 [25,'MEAN SPEC INPUT'],[26,'MEAN NRD SPEC'],[27,'MEAN FINAL'],
 // RT6-S14 isolated 2x2 physical-scale / sampling A/B. Never persisted.
 [28,'SCALE LEGACY / SEED LEGACY'],[29,'SCALE-AWARE / SEED LEGACY'],
 [30,'SCALE LEGACY / PIXEL SEED'],[31,'SCALE-AWARE / PIXEL SEED'],
 [32,'ACCUM SPEC / NO NRD'],[33,'ACCUM SPEC / NRD'],
 [34,'ENV ONLY / ACCUM SPEC'],[35,'STUDIO ONLY / ACCUM SPEC'],
 [36,'FP16 SPEC / NO NRD'],[37,'NRD / HIT DIST ZERO'],
 [38,'NRD / STABLE HIT DIST'],[39,'NRD / SPEC ONLY INPUT'],
 [40,'NRD / CONSTANT SPEC'],
 [41,'SYNTH GRADIENT'],[42,'SYNTH REFLECTION LOBE'],
 [43,'RELAX TEMPORAL RESET'],[44,'RELAX SPATIAL MIN'],
 [45,'RELAX RAW/OUTPUT DIFFERENCE'],
 [46,'SINGLE SAMPLE / NRD HISTORY'],
 [47,'PROGRESSIVE MEAN / RESET'],
 [48,'FROZEN 128 MEAN / NRD HISTORY'],
 [49,'PROGRESSIVE MEAN / LIMITED HISTORY'],
 [50,'PROGRESSIVE MEAN / PERIODIC RESET'],
 [51,'HYBRID FINAL / S19'],
 [52,'C0 / RAY PIXEL ERROR'],[53,'C0 / MV MAGNITUDE'],
 [54,'C1 / NORMAL DERIV ERROR'],[55,'C1 / NORMAL + DEPTH GRAD'],
 [56,'C1 / NRD SPEC SHADING'],[57,'C1 / NRD SPEC FACE'],
 [58,'C1 / SHADING vs FACE ANGLE'],
 [59,'C1 / FP32 DERIV'],[60,'C1 / NRD GUIDE DERIV'],
 [61,'C1 / DERIV DELTA x256'],
 [62,'S19D RGBA32F / SPEC (legacy 62)'],
 [63,'S19D RGBA32F / SPEC (legacy 63)'],
 [64,'S19D RGBA32F / SPEC (legacy 64)'],
 [65,'S19D ENCODING 4 / RGBA32F SPEC'],
 [66,'S19D RGBA32F / DELTA (legacy 66)'],
 [67,'S19D RGBA32F / DELTA (legacy 67)'],
 [68,'S19D ENCODING 4 / FP32 DELTA'],
 [69,'S19E NRD SPEC / ANALYTIC CYLINDER'],
 [70,'S19E SHADING–ANALYTIC ANGLE'],
 [71,'S19E CYLINDER ELIGIBILITY MASK'],
 [72,'S19F NRD SPEC / ANALYTIC ViewZ'],
 [73,'S19F POLYGON vs ANALYTIC ViewZ DELTA'],
 [74,'S19F ANALYTIC ViewZ VALIDITY MASK'],
 [75,'S19G RAW HIT ViewZ / FP32'],
 [76,'S19G NRD INPUT ViewZ / R32'],
 [77,'S19G VIEWZ GRAD + CURVATURE'],
 [78,'S19G DEPTH / MV REPROJECTION'],
 [79,'S19G RAW vs NRD ViewZ EXACT'],
 [80,'NRD NATIVE VALIDATION 4x4'],[81,'NRD DIFF HISTORY / CROP A-B'],
 [82,'NRD SPEC HISTORY / CROP A-B'],[83,'ATROUS PLANE GATE (REFERENCE)'],
 [84,'NVIDIA A-TROUS REAL WEIGHTS / 2 ITER'],
 [85,'NVIDIA A-TROUS REAL WEIGHTS / 3 ITER'],
 [86,'NVIDIA A-TROUS REAL WEIGHTS / 4 ITER'],
 [87,'NVIDIA A-TROUS REAL WEIGHTS / 5 ITER'],
 [88,'NVIDIA A-TROUS REAL WEIGHTS / 6 ITER'],
 [89,'S19J NRD SPEC / ORIGINAL GATE'],
 [90,'S19J NRD SPEC / PLANE GATE OFF'],
 [91,'S19J PLANE BYPASS EXECUTED CHECK'],
 [92,'S19K ORIGINAL / 5 ITER'],
 [93,'S19K GATE OFF / 5 ITER'],
 [94,'S19K CURVATURE ADAPTIVE / 5 ITER'],
 [95,'S19K ADAPTIVE + EDGE GUARD / 5 ITER'],
 [96,'S19K ADAPTIVE EDGE EXECUTION PROOF'],
 [97,'S19L ORIGINAL / FACE PAYLOAD'],
 [98,'S19L GATE OFF / FACE PAYLOAD'],
 [99,'S19L DUAL NORMAL / FACE PLANE'],
 [100,'S19L DUAL NORMAL + EDGE GUARD'],
 [101,'S19L FACE GATE EXECUTION PROOF'],
 [102,'S19M BRIDGED FACE PLANE'],
 [103,'S19M BRIDGE + EDGE GUARD'],
 [104,'S19M BRIDGE EXECUTION PROOF'],[105,'S20A REBLUR FINAL'],[106,'S20B RW SPATIAL EDGE SAFE'],[107,'S20B RAW FP32 FINAL'],
 [108,'S20E REBLUR PROGRESSIVE MEAN INPUT'],[109,'S20E REBLUR INPUT OUTPUT LINEAR DELTA'],
 [110,'S20E CONTACT DIRECT ONLY'],[111,'S20E CONTACT INDIRECT ONLY'],
 [112,'S20E CONTACT NO SHADOW NEE'],[113,'S20E CONTACT GEOMETRIC BIAS'],
 [114,'S20E SECONDARY NEE NO SHADOW'],[115,'S20E GEOMETRIC BIAS ALL DEPTH'],
 [116,'S20E2B TERMINAL NEE ENABLED'],[117,'S20E2B TERMINAL NEE ISOLATED'],
 [118,'S20E2B SECONDARY SHADOW BLOCKER CLASS'],
 [119,'S20E2C MATCHED STUDIO NEE BLOCKER'],
 [120,'S20E2C MATCHED HDRI NEE BLOCKER'],
 [121,'S20E2E BSDF GEOMETRIC HEMISPHERE GATE'],
 [122,'S20E2E NEE GEOMETRIC HEMISPHERE GATE'],
 [123,'S20E2E COMBINED HEMISPHERE GATES'],
 [124,'S20E2E FIRST SECONDARY MISMATCH FREQUENCY'],
 [125,'S20E-LINEAR PHYSICAL FP32 MEAN / NO REMOD'],
 [126,'S20E-PATH CORRECTED TERMINAL NEE / PHYSICAL MEAN'],
 [127,'S20E-PATH FRONT / BACK HIT FREQUENCY'],
 [128,'S20E-PATH STUDIO / HDRI NEE VISIBILITY COUNTS'],
 [129,'S20E-PATH RADIANCE DEPTH 0'],
 [130,'S20E-PATH RADIANCE DEPTH 1'],
 [131,'S20E-PATH RADIANCE DEPTH 2+'],
 [132,'S20E-PATH SCALE-AWARE RAY OFFSET / CORRECTED NEE'],
 [133,'S20E9 REBLUR ORIGINAL SINGLE SAMPLE REFERENCE'],
 [134,'S20E10 RELAX PROGRESSIVE / ORIGINAL PLANE GATE'],
 [135,'S20E10 RELAX PROGRESSIVE / PLANE GATE OFF REFERENCE'],
 [136,'S20E10 RELAX PROGRESSIVE / CANONICAL EDGE GUARD'],
 [137,'S20E11 RELAX MEAN / SPECULAR PREPASS OFF'],
 [138,'S20E11 RELAX MEAN / PER-DISPATCH HISTORY RESET'],
 [139,'S20E11 RELAX MEAN / PROGRESSIVE HIT DISTANCE'],
 [140,'S20E12 RELAX MEAN / HISTORY CAP 4'],
 [141,'S20E12 RELAX MEAN / HISTORY CAP 8'],
 [142,'S20E12 RELAX MEAN / HISTORY CAP 16'],
 [143,'S20E12 RELAX MEAN / SPEC HISTORY CAP 4'],
 [144,'S20E12 RELAX MEAN / LOBE GUIDE HIT DISTANCE'],
 [145,'S20E12 RELAX / NRD VALIDATION'],
 [146,'S20E12 RELAX SINGLE SAMPLE / NRD HISTORY CAP 8'],
 [147,'S20E13 RELAX MEAN / CAMERA ONLY WORLD MOTION'],
 [148,'S20E17 RELAX FORENSIC / COHERENT METRES'],
 [149,'S20E17 RELAX FORENSIC / ALL MILLIMETRES CONTROL'],
 [150,'S20E17 RELAX FORENSIC / METRIC MATRICES ONLY'],
 [151,'S20E17 RELAX FORENSIC / METRIC VIEWZ AND RANGE ONLY'],
 [152,'S20E18 RELAX METRIC / FULL-SCREEN PRODUCTION CANDIDATE'],
 [153,'INTERACTIVE MAIN / ACCEPTED HDR TEMPORAL AA'],[154,'INTERACTIVE MAIN / AA OFF'],
 [155,'INTERACTIVE TEST / AA OFF'],
 [156,'INTERACTIVE TEST / ACCEPTED HDR TEMPORAL AA'],
 [157,'PROGRESSIVE QUALITY 0P2 / VNDF + STUDIO TEST'],
 [158,'PROGRESSIVE QUALITY 0P3 / CURRENT SAMPLE + PAIRED HIT DISTANCE'],
 [159,'PROGRESSIVE QUALITY 0P3-2 / VNDF + STUDIO + SAMPLE HYBRID'],
 [160,'PROGRESSIVE QA160 / STUDIO FIREFLY FORENSIC ATLAS'],
 [161,'PROGRESSIVE QA161 / STUDIO SIGNAL SEPARATION AOV'],
 [162,'PFC-2 / NRD INPUT COHERENCE ATLAS'],
 [163,'PFC-3 / STUDIO DIRECT RECONSTRUCTION']]);
// Private QA164 is intentionally not in the public/historical diagnostic registry.
export const validDenoiseView=n=>Number.isInteger(n)&&n>=0&&n<=163;
// Private Interactive-only diagnostic lane; no persistence, no public ABI extension.
// Historical export remains, but the INT-0 map is the ONLY numeric authority.
export const RT_INTERACTIVE_LANES=INT0_QA;


// S20E_19C: the artist sees only production backend choices (0/105/106/107).
// Every historical QA ID 0..152 stays in RT_DENOISE_VIEWS for V11/rollback.
// RC88-S19N: curated user-facing QA list. Historical IDs 0..104 remain valid for
// reproducible archived experiments, but are not mounted as 100+ UI controls.
// Every displayed button has an immutable numeric ID; order is intentional.
// S20E_9: short UI with current REBLUR progressive + one same-build A/B. Historical diagnostic IDs remain
// addressable internally for rollback/reproduction but are no longer mounted.
// S20F71: Production Progressive exposes only supported user-facing backends.
// Deprecated QA identifiers stay in the private numeric registry for archived
// captures; no experimental RELAX variant is mounted in the public UI.
export const RT_DENOISE_ACTIVE_GROUPS=Object.freeze([
 Object.freeze({title:'Reconstruction',views:Object.freeze([
  Object.freeze({id:158,label:'NVIDIA RELAX'}),
  Object.freeze({id:105,label:'NVIDIA REBLUR'}),
  Object.freeze({id:106,label:'RW Spatial'}),
  Object.freeze({id:107,label:'RAW FP32'}),
 ])}),
]);
