/** Memory-bounded Radiance 2K–16K -> RWIB conversion runs ONLY in Worker. */
import {bakeArtistHDRIFile,validateRWIB} from './artist_hdri_baker.js';
if(typeof self!=='undefined')self.onmessage=async event=>{
 try{
  const {file,format}=event.data;
  const asset=format==='rwib'
   ?validateRWIB(await file.arrayBuffer())
   :await bakeArtistHDRIFile(file);
  self.postMessage({ok:true,bytes:asset.buffer},[asset.buffer]);
 }catch(error){
  const detail=String(error?.message||error);
  const code=/out of memory|allocation failed|array buffer allocation failed|invalid array buffer length/i.test(detail)
    ?'RW_HDRI_MEMORY_LIMIT':detail;
  self.postMessage({ok:false,error:code});
 }
};
