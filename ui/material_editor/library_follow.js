import {sameTextureAsset,texturePresentation} from '../material_texture_drafts.js';
import {validWorkspaceSource,workspaceSourceMatchesDescriptor} from './workspace_textures.js';
const fail=()=>{throw Error('RW_TX_LIBRARY_FOLLOW_RECEIPT_INVALID')};
export const hasLibraryFollowers=d=>d.assets.some(a=>a.libraryFollow);
export function libraryPolicyDraft(d,assetId,libraryId){
 if(!d.assets.some(a=>a.id===assetId&&a.workspaceSource)||libraryId!==null&&(typeof libraryId!=='string'||!/^library_[0-9a-f]{64}$/.test(libraryId)))fail();
 return {...d,assets:d.assets.map(a=>{if(a.id!==assetId)return a;const {libraryFollow,...exact}=a;return libraryId?{...exact,libraryFollow:libraryId}:exact;})};
}
export async function stageLibraryFollowers(invoke,d){
 if(!hasLibraryFollowers(d))return d;
 const result=await invoke('rw_material_texture_sync_library',{drafts:d});
 if(!result||!Array.isArray(result.assets)||result.assets.length!==d.assets.length||!Array.isArray(result.bindings)||result.bindings.length!==d.bindings.length||!result.bindings.every((b,i)=>sameTextureAsset(b,d.bindings[i])))fail();
 const assets=d.assets.map((old,i)=>{const a=result.assets[i];if(!a||a.id!==old.id||a.libraryFollow!==old.libraryFollow)fail();if(!old.libraryFollow){if(!sameTextureAsset(old,a))fail();return old;}
  const s=a.workspaceSource,o=old.workspaceSource;if(!validWorkspaceSource(s)||!workspaceSourceMatchesDescriptor(s,a.descriptor)||s.output!==o.output||s.semantic!==o.semantic||s.encoding!==o.encoding||a.descriptor.colorEncoding!==old.descriptor.colorEncoding||Object.hasOwn(a,'dataBase64'))fail();return {...a,...texturePresentation(old)};});
 return {...d,assets,bindings:d.bindings};
}
