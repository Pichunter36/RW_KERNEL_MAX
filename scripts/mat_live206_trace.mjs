/** Offline MAT-LIVE evidence reader. No GPU control, no claim of acceptance. */
import {readFileSync,statSync} from 'node:fs';
import {resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
const kinds={RW_MAT196_PAYLOAD_STAGED:'staged',RW_MAT194_TEXTURE_UPLOAD:'upload',RW_MAT194_TEXTURE_REUSE:'reuse',RW_MAT196_RTAS_FENCED:'rtas',RW_MAT158_MATERIAL_RECORD_FENCED:'record',RW_MAT206_PREPARED:'prepared',RW_MAT206_SESSION:'session'};
const schemas={staged:['host','scene','meshCopied','meshReused','imageCopied','imageReused','batch'],upload:['rasterSession','scene','images','final','fence'],reuse:['rasterSession','scene','images','final'],rtas:['rasterSession','scene','rtEpoch','blasBuilt','blasReused','tlasAction','final','fence'],record:['rasterSession','scene','instances','stride','mapHit','reflection','final','fence'],prepared:['host','rasterSession','scene','fence','mode','prepareMs','gpuMs'],session:['host','rasterSession']};
const uint=s=>/^\d+$/.test(s??'')&&Number.isSafeInteger(Number(s));
const iso=s=>/^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(?:\.\d{1,3})?Z$/.test(s??'')&&Number.isFinite(Date.parse(s));
function parseFields(body,kind){
 const fields={};for(const token of body.trim().split(/\s+/)){const match=/^(\w+)=(-?\d+(?:\.\d+)?)$/.exec(token);if(!match||Object.hasOwn(fields,match[1]))return null;fields[match[1]]=match[2];}
 if(Object.keys(fields).length!==schemas[kind].length||schemas[kind].some(k=>!(k==='prepareMs'||k==='gpuMs'? /^-?\d+(?:\.\d+)?$/.test(fields[k]??'')&&Number.isFinite(Number(fields[k])):uint(fields[k]))))return null;
 const n=Object.fromEntries(Object.entries(fields).map(([k,v])=>[k,Number(v)]));
 if(('host'in n&&n.host===0)||('rasterSession'in n&&n.rasterSession===0)||('fence'in n&&n.fence===0)||('final'in n&&n.final>1)||('batch'in n&&n.batch>1)||('tlasAction'in n&&n.tlasAction>2)||('prepareMs'in n&&n.prepareMs<0)||('gpuMs'in n&&n.gpuMs<0&&n.gpuMs!==-1))return null;
 return n;
}
function stats(values){if(!values.length)return null;const s=[...values].sort((a,b)=>a-b);const q=p=>s[Math.ceil(s.length*p)-1];return {samples:s.length,p50:q(.5),p95:q(.95),max:s.at(-1)};}
export function analyzeMaterialTrace(text,{pid,from,to,rt=false}={}){
 if(!Number.isSafeInteger(pid)||pid<=0||!iso(from)||!iso(to)||Date.parse(from)>=Date.parse(to))throw Error('Specify positive pid and ordered UTC ISO from/to');
 const start=Date.parse(from),end=Date.parse(to),events=[],errors=[];let malformed=0,ignored=0;
 for(const line of text.split(/\r?\n/)){
  const m=/^(\S+) pid=(\d+) source=(\S+) \[(\w+)\] (\S+?)(?:;\s*(.*)|\s.*)?\s*$/.exec(line);
  if(!m||!iso(m[1])||Number(m[2])!==pid)continue;
  const at=Date.parse(m[1]);if(at<start||at>end)continue;
  if(m[4]==='ERROR'){errors.push({at:m[1],source:m[3],event:m[5]});continue;}
  const kind=kinds[m[5]];if(!kind)continue;
  const source=kind==='staged'?'dcomp':kind==='prepared'||kind==='session'?'viewport':'raster';
  const fields=m[3]===source&&m[4]==='INFO'?parseFields(m[6]??'',kind):null;
  if(!fields){malformed++;continue;}events.push({kind,at,...fields});
 }
 const pairs=new Map();for(const e of events)if(e.kind==='session'||e.kind==='prepared')pairs.set(`${e.host}:${e.rasterSession}`,{host:e.host,rasterSession:e.rasterSession});
 const pair=pairs.size===1?[...pairs.values()][0]:null;
 const result={contract:'RW_MAT_LIVE_TRACE_0.1',scope:{pid,from,to,rt},session:pair,malformed,errors,ignoredOtherSessions:0,finalEvents:0,unmatchedWork:0,scenes:[],timing:{prepareMs:null,gpuMs:null},status:'INSUFFICIENT_EVIDENCE',limitations:['Bounded best-effort logs; absence of events is not proof.','Prepared timing is CPU prepare and GPU timestamp, not gesture-to-present latency.','Use a warmed unchanged scene, parameter-only edits, no FINAL or mode/scene changes in the capture.','Requires human visual acceptance and separate positive-control capture.']};
 if(!pair){result.reason=pairs.size?'MULTIPLE_VIEWPORT_SESSIONS':'NO_VIEWPORT_SESSION';return result;}
 const relevant=events.filter(e=>{
  const belongs=e.kind==='staged'?e.host===pair.host:e.rasterSession===pair.rasterSession&&(!('host'in e)||e.host===pair.host);
  if(!belongs)ignored++;return belongs;
 });result.ignoredOtherSessions=ignored;
 result.finalEvents=relevant.filter(e=>e.final===1).length;
 const grouped=new Map();for(const e of relevant){if(e.final===1||!('scene'in e))continue;if(!grouped.has(e.scene))grouped.set(e.scene,[]);grouped.get(e.scene).push(e);}
 const prep=[],gpu=[];
 for(const [scene,rows] of grouped){const staged=rows.filter(e=>e.kind==='staged');if(!staged.length){result.unmatchedWork+=rows.filter(e=>e.kind==='upload'||(e.kind==='rtas'&&(e.blasBuilt||e.tlasAction))).length;continue;}
  const prepared=rows.filter(e=>e.kind==='prepared');const record=rows.filter(e=>e.kind==='record');const reuse=rows.filter(e=>e.kind==='reuse');const upload=rows.filter(e=>e.kind==='upload');const rtas=rows.filter(e=>e.kind==='rtas');
  const violations=[];if(staged.some(e=>e.meshCopied||e.imageCopied))violations.push('CPU_PAYLOAD_COPIED');if(upload.length)violations.push('TEXTURE_UPLOAD');if(rtas.some(e=>e.blasBuilt||e.tlasAction))violations.push('RTAS_WORK');
  const missing=[];if(staged.length!==1)missing.push('AMBIGUOUS_STAGE');if(!staged.some(e=>e.meshReused>0&&e.imageReused>0))missing.push('NO_PAYLOAD_REUSE');if(prepared.length!==1)missing.push('NO_UNIQUE_PREPARE');if(!record.some(e=>e.stride===264&&e.instances>0&&prepared.some(p=>p.fence>=e.fence)))missing.push('NO_V8_FENCE');if(!reuse.some(e=>e.images>0))missing.push('NO_TEXTURE_REUSE');if(rt&&!rtas.some(e=>e.rtEpoch===scene&&e.blasReused>0&&e.blasBuilt===0&&e.tlasAction===0&&prepared.some(p=>p.fence>=e.fence)))missing.push('NO_RTAS_REUSE_RECEIPT');
  for(const p of prepared){prep.push(p.prepareMs);if(p.gpuMs>=0)gpu.push(p.gpuMs);}
  result.scenes.push({scene,status:violations.length?'OBSERVED_WORK':missing.length?'INCOMPLETE':'OBSERVED_REUSE',violations,missing,receipts:{staged,prepared,record,reuse,upload,rtas}});
 }
 result.scenes.sort((a,b)=>a.scene-b.scene);result.timing={prepareMs:stats(prep),gpuMs:stats(gpu)};
 if(result.scenes.some(s=>s.violations.length))result.status='OBSERVED_WORK';
 else if(result.scenes.length&&result.scenes.every(s=>s.status==='OBSERVED_REUSE')&&!malformed&&!errors.length&&!result.finalEvents&&!result.unmatchedWork)result.status='OBSERVED_REUSE_NOT_ACCEPTANCE';
 return result;
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 try{const args=process.argv.slice(2);const option=k=>args.find(a=>a.startsWith(`--${k}=`))?.slice(k.length+3);const paths=args.filter(a=>!a.startsWith('--'));if(!paths.length||paths.length>2)throw Error('Usage: node scripts/mat_live206_trace.mjs --pid=123 --from=UTC --to=UTC [--rt] runtime.previous.log runtime.log');
 const files=paths.map(p=>{if(statSync(p).size>4*1024*1024)throw Error('Log exceeds 4 MiB: '+p);const t=readFileSync(p,'utf8');return t.endsWith('\n')?t:t.slice(0,t.lastIndexOf('\n')+1);});console.log(JSON.stringify(analyzeMaterialTrace(files.join('\n'),{pid:Number(option('pid')),from:option('from'),to:option('to'),rt:args.includes('--rt')}),null,2));}
 catch(e){console.error(e.message);process.exitCode=1;}
}
