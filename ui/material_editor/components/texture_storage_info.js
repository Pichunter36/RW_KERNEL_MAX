import {el,note,labelled} from './property_controls.js';
import {compiledLabel,sourceOwnership} from '../workspace_textures.js';
export function textureDisplayLine(info,output=null){const o=info?.outputs?.find(x=>x.id===output);return o?o.semantic+' · '+o.encoding:info?.recipeId==='imported'?'Image':info?.outputs?.length>1?'Texture Set':'Texture';}
export function storageLine(info,output=null,input=null,channels=null){return `${info?.libraryPublished?'LIB · ':info?.libraryId?'LIB RETAINED · ':''}${sourceOwnership(info)} · ${compiledLabel(info,output,input,channels)}`;}
export function storageProperties(panel,info,output=null,{maintenance=true}={}){
 if(!maintenance){panel.append(labelled('Source format',note(info.sourceFormat??'PNG')));const o=info.outputs?.find(x=>x.id===output);if(o)panel.append(labelled('Map',note(o.semantic+' · '+o.encoding)));return;}
 if(info.libraryId)panel.append(labelled('Library',note(info.libraryPublished?'Active revision '+(info.libraryRevision??1):'Retained revision '+(info.libraryRevision??1))),...(info.libraryActiveKey&&!info.libraryPublished?[note('Different Library head available · current exact receipt retained')]:[]));
 panel.append(labelled('Storage',note(sourceOwnership(info))),labelled('GPU profile',note(info.profile??'UNKNOWN')),labelled('Original',note(info.storage==='LINKED'?'External · read only':'Owned by project')),labelled('Source format',note(info.sourceFormat??'PNG')));
 if(info.editRecipe?.schema==='rw.texture.imageEdit/1')panel.append(labelled('Image edit',note(info.editRecipe.operation?.kind??'Edited')),labelled('Parent revision',note(info.editRecipe.parentKey.slice(0,12))));
 if(info.externalPath){const path=note(info.externalPath);path.title=info.externalPath;panel.append(labelled('External path',path));}
 panel.append(labelled('Source size',note(`${(Number(info.sourceBytes??0)/1048576).toFixed(2)} MiB · ${info.storage==='LINKED'?'external':'project'}`)));
 const maps=(info.compiled??[]).filter(x=>output===null||x.output===output);
 if(!maps.length)panel.append(note('SOURCE ONLY · no supported GPU slot'));
 for(const c of maps){const line=c.status==='COMPILED'?`${c.format} · ${c.compressed?'COMPRESSED':'UNCOMPRESSED'} · ${c.mipCount} mips · ${(Number(c.payloadBytes)/1048576).toFixed(2)} MiB`:c.status;panel.append(labelled(c.input+' / '+String(c.channels).toUpperCase(),note(line)));}
}
