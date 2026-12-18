/** VS2-L2B2: viewer-only user HDRI library; no RW_KERNEL document mutation.
 * .hdr preprocessing is off-main-thread. Rust owns and validates persistent RWIB.
 */
import {validateRWIB,RWIB_BYTES,HDRI_SOURCE_LIMITS} from './artist_hdri_baker.js';
export function assertHDRICatalog(data){
 if(!data||!Array.isArray(data.items)||data.items.length>16||
    typeof data.active!=='string'||
    data.items.some(x=>!/^rwib_[a-f0-9]{16}$/.test(x?.id)||typeof x.name!=='string'||!x.name.length)||
    (data.active&&!data.items.some(x=>x.id===data.active)))throw Error('RW_HDRI_CATALOG_INVALID');
 return data;
}
function encodeBase64(bytes){
 let str='';for(let k=0;k<bytes.length;k+=8192)str+=String.fromCharCode(...bytes.subarray(k,k+8192));
 return btoa(str);
}
/** Readable diagnostics, never expose internal codes as the only UI message. */
const ERROR_DESCRIPTIONS=Object.freeze({
 RW_HDRI_INPUT_SIZE_INVALID:'Файл пустой или не является допустимой HDRI-картой.',
 RW_HDRI_SOURCE_BUDGET_EXCEEDED:'Исходный HDRI превышает допустимый бюджет кодированных данных для разрешения изображения.',
 RW_HDRI_DIMENSIONS_INVALID:'Неподдерживаемые размеры HDRI: максимум 16384 × 8192 пикселей (16K, 134 млн пикселей).',
 RW_HDRI_HEADER_UNSUPPORTED:'Файл не является Radiance RGBE HDRI (.hdr).',
 RW_HDRI_HEADER_INVALID:'Повреждён заголовок Radiance HDRI.',
 RW_HDRI_FORMAT_UNSUPPORTED:'Нужен Radiance .hdr с FORMAT=32-bit_rle_rgbe.',
 RW_HDRI_ORIENTATION_UNSUPPORTED:'Ориентация пикселей HDRI не поддерживается.',
 RW_HDRI_RLE_TRUNCATED:'HDRI повреждена: данные RLE обрываются раньше ожидаемого.',
 RW_HDRI_RGBE_TRUNCATED:'HDRI повреждена: не хватает данных пикселей.',
 RW_HDRI_RLE_INVALID:'HDRI повреждена: некорректная последовательность RLE.',
 RW_HDRI_RLE_WIDTH_MISMATCH:'HDRI повреждена: ширина строки не соответствует заголовку.',
 RW_HDRI_LEGACY_RUN_UNSUPPORTED:'Устаревшее кодирование RGBE с повторами пикселей не поддерживается.',
 RW_HDRI_IMPORT_FORMAT_UNSUPPORTED:'Поддерживается только Radiance .hdr или подготовленный .rwib.',
 RW_HDRI_RWIB_INVALID:'Неверный или повреждённый формат подготовленного RWIB.',
 RW_HDRI_WORKER_UNAVAILABLE:'Web Worker недоступен: подготовка HDRI не запущена.',
 RW_HDRI_WORKER_FAILED:'Подготовка HDRI завершилась ошибкой Worker; возможно, недостаточно оперативной памяти.',
 RW_HDRI_MEMORY_LIMIT:'Подготовка HDRI невозможна: не хватает оперативной памяти.',
 RW_HDRI_FILE_READ_FAILED:'Не удалось прочитать исходный HDRI-файл. Проверьте доступ к файлу.',
 RW_HDRI_BAKE_FAILED:'Не удалось подготовить HDRI для GPU.',
 RW_HDRI_DOWNSAMPLE_INVALID:'Ошибка уменьшения HDRI до рабочего разрешения.',
});
export function describeHDRIError(error,{name=''}={}){
 const raw=String(error?.message??error);
 const code=raw.match(/RW_HDRI_[A-Z0-9_]+/)?.[0];
 const detail=ERROR_DESCRIPTIONS[code]|| (code?'Ошибка импорта HDRI.':'Не удалось импортировать HDRI.');
 // Preserve precise diagnostics in the console, with a human-readable message
 // and code for support rather than leaking a raw enum to the artist.
 const prefix=name?`«${String(name).slice(0,80)}»: `:'';
 return `${prefix}${detail}${code?` (${code})`:''}`;
}
export function prepareArtistHDRI(file,{WorkerClass=globalThis.Worker}={}){
 if(!file||typeof file.slice!=='function'||!Number.isSafeInteger(file.size)||file.size<32)
  throw Error('RW_HDRI_INPUT_SIZE_INVALID');
 const name=String(file.name||'');const suffix=name.split('.').at(-1)?.toLowerCase();
 if(!['hdr','rwib'].includes(suffix))throw Error('RW_HDRI_IMPORT_FORMAT_UNSUPPORTED');
 if(suffix==='rwib'&&file.size!==RWIB_BYTES)throw Error('RW_HDRI_RWIB_INVALID');
 if(suffix==='hdr'&&file.size>HDRI_SOURCE_LIMITS.maxEncodedBytes)
  throw Error('RW_HDRI_SOURCE_BUDGET_EXCEEDED');
 if(typeof WorkerClass!=='function')throw Error('RW_HDRI_WORKER_UNAVAILABLE');
 return new Promise((resolve,reject)=>{
  let worker;
  try{worker=new WorkerClass(new URL('./artist_hdri_baker_worker.js',import.meta.url),{type:'module'});}
  catch(e){reject(Error('RW_HDRI_WORKER_UNAVAILABLE',{cause:e}));return;}
  const stop=()=>{worker.terminate();worker.onmessage=null;worker.onerror=null;worker.onmessageerror=null;};
  worker.onmessage=({data})=>{
   stop();
   if(!data?.ok){reject(Error(data?.error||'RW_HDRI_BAKE_FAILED'));return;}
   try{resolve(validateRWIB(data.bytes));}catch(e){reject(e);}
  };
  worker.onerror=()=>{stop();reject(Error('RW_HDRI_WORKER_FAILED'));};
  worker.onmessageerror=()=>{stop();reject(Error('RW_HDRI_WORKER_FAILED'));};
  // Transfer File metadata/handle to worker; never read the whole source on the UI
  // thread. Worker uses 1 MiB File.slice() windows for Radiance scanlines.
  try{worker.postMessage({file,format:suffix});}
  catch(e){stop();reject(Error('RW_HDRI_WORKER_FAILED',{cause:e}));}
 });
}
export function createArtistHDRILibrary({invoke,lightingStore,onChange=()=>{}}={}){
 if(typeof invoke!=='function'||!lightingStore?.getLighting||!lightingStore?.setLighting)
  throw Error('RW_HDRI_LIBRARY_ARGS_INVALID');
 let catalog={items:[],active:''};
 const apply=data=>{
  catalog=assertHDRICatalog(data);
  if(lightingStore.getLighting().environmentAssetId!==catalog.active){
   lightingStore.setLighting({environmentAssetId:catalog.active});onChange();
  }
  return catalog;
 };
 return Object.freeze({
  current:()=>catalog,
  async refresh(){return apply(await invoke('rw08_hdri_library_list'));},
  async activate(id){return apply(await invoke('rw08_hdri_library_activate',{id}));},
  async remove(id){return apply(await invoke('rw08_hdri_library_remove',{id}));},
  async importFile(file){const bytes=await prepareArtistHDRI(file);
   const name=file.name.replace(/\.(hdr|rwib)$/i,'').trim().slice(0,64)||'Environment';
   return apply(await invoke('rw08_hdri_library_import',{name,rwibBase64:encodeBase64(bytes)}));
  },
 });
}
