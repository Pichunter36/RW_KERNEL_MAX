/** Exact shader cache input/command identity shared by Raster and RT. */
import {readFileSync,readdirSync,existsSync,statSync} from 'node:fs';
import {join,resolve,basename} from 'node:path';
import {createHash} from 'node:crypto';
import {artifactSha as sha} from './bpo_verified_artifacts.mjs';
export function inputDigest({roots,compilerFiles,onDisabled=()=>{},toolContext=null,domain='rt'}){
 const h=createHash('sha256');h.update('RW_DXC_CACHE_V3\0');h.update(JSON.stringify([domain,toolContext]));
 function add(p,label){const bytes=readFileSync(p);h.update(JSON.stringify([label,bytes.length,sha(bytes)]));}
 for(const p of compilerFiles){if(!existsSync(p)){onDisabled('COMPILER_INPUT_MISSING '+p);return null;}add(p,resolve(p));}
 for(const root of roots){if(!existsSync(root)||!statSync(root).isDirectory()){onDisabled('INCLUDE_ROOT_MISSING '+root);return null;}
  h.update(JSON.stringify(['root',resolve(root)]));
  function walk(dir){for(const entry of readdirSync(dir,{withFileTypes:true}).sort((a,b)=>a.name.localeCompare(b.name,'en'))){
   const p=join(dir,entry.name);
   if(['build','logs','bin','tests','.git'].includes(entry.name)&&entry.isDirectory())continue;
   if(entry.isSymbolicLink())throw Error('RT_DXC_SYMLINK_INPUT '+p);
   if(entry.isDirectory())walk(p);
   else if(entry.isFile()&&/\.(?:hlsl|hlsli|h|inc|inl|hpp|fx|fxh)$/i.test(entry.name))add(p,resolve(p));
  }}walk(root);
 }
 return h.digest('hex');
}
export function jobKey(digest,parsed,output){
 const args=[...parsed.args],i=args.indexOf('-Fo');
 if(i<0||i+1>=args.length||args.lastIndexOf('-Fo')!==i||basename(args[i+1].replaceAll('\\','/')).toLowerCase()!==output.toLowerCase())throw Error('RT_DXC_OUTPUT_ARGUMENT');
 // The authoritative 11 commands have no debug output or PDB path switches.
 // Do not normalize source or include paths, which can affect preprocessor output.
 if(args.some(a=>/^(?:-Zi|-Fd|-Qembed_debug|-Fre|-Fc|-Fh)$/i.test(a)))throw Error('RT_DXC_UNSUPPORTED_CACHE_FLAGS');
 args[i+1]=output;return sha(JSON.stringify(['RW_DXC_JOB_V3',digest,parsed.exe,args]));
}
