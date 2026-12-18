/** Independent catalog workspace. No Texture Browser task or authoring authority. */
import {createProceduralPreview} from './components/procedural_preview.js';
import {createTextureViewer} from './components/texture_viewer.js';
import {createTexturePbrPreview} from './components/texture_pbr_preview.js';
import {closeEditorDialog} from './components/editor_dialog.js';
import {note} from './components/property_controls.js';
import {openGeneratorProjectLibrary,closeProjectLibrary,projectLibraryOpen} from './components/project_library_panel.js';
export function createGeneratorLibraryWorkspace(root,{thumbnailCoordinator,current,sourceDrafts,remote,invoke,commands,report,getLighting,openRecipe,authoring,outputSession,onPropagate,onAdd,onCancelAdd,onLibraryAdded=()=>{}}){
 const library=root.querySelector('[data-pane=library]'),center=root.querySelector('[data-pane=center]'),inspector=root.querySelector('[data-pane=properties]');
 root.classList.add('rw-generator-library-workspace');library.classList.add('rw-me-fixed-browser');
 const viewer=createTextureViewer(center,invoke),pbr=remote&&typeof invoke==='function'?createTexturePbrPreview(viewer,invoke,getLighting):null;
 let running=false,mode3d=false,pickMode=false;
 const guard=()=>{const capture=commands.guard();return ()=>running&&capture();};
 const catalog=pbr?createProceduralPreview({thumbnailCoordinator,authoring,outputSession,onPropagate,sceneSnapshot:sourceDrafts,invoke,viewer,guard,isEditorBusy:()=>commands.busy,report,redraw:draw,pbr,applyTarget:current,onOpenRecipe:openRecipe,onUse:instance=>commands.performRemote('assignGeneratorBundle',{instance}),onAdd,onCancelAdd,onProjectLibrary:()=>showProjectLibrary(),onPbrVisibility:value=>{mode3d=value;}}):null;
 function draw(){if(!running)return;root.inert=commands.busy;viewer.setBusy(commands.busy);if(projectLibraryOpen(root))return;library.replaceChildren();inspector.replaceChildren();if(catalog)catalog.render(library,inspector);else library.append(note('Generator workspace requires the managed native editor.'));}
 function showProjectLibrary(source=null,onAdded=onLibraryAdded,startSave=false){
  if(projectLibraryOpen(root)){closeProjectLibrary(root);return;}if(!running||commands.busy||!catalog)return;
  catalog.requestLeave(()=>{closeEditorDialog(root);const remembered=mode3d;catalog.deactivate();mode3d=remembered;viewer.suspend();openGeneratorProjectLibrary(root,{invoke,commands,report,source,getLighting,startSave,onAdded,onScope:v=>catalog.setScope(v),onClose:()=>{if(running){viewer.resume();catalog.activate(mode3d);catalog.setGraphPick(pickMode);draw();}}});});
 }
 viewer.setPreviewControl(pbr?{available:true,change:value=>catalog.setPreviewMode(value)}:null);
 return {showProjectLibrary,resume(){running=true;viewer.resume();catalog?.activate(mode3d);draw();},suspend(){running=false;pickMode=false;closeProjectLibrary(root);closeEditorDialog(root);const remembered=mode3d;catalog?.deactivate();mode3d=remembered;viewer.suspend();commands.suspend();},refresh:draw,pickForGraph(){pickMode=true;catalog?.setGraphPick(true);draw();},setBusy(value){root.inert=value;viewer.setBusy(value);},lightingChanged(){if(running)pbr?.lightingChanged();},requestLeave(next,options){return catalog?catalog.requestLeave(next,options):(next(),true);},showSavedGenerator(id){catalog?.showSaved(id);},showSystemGenerator(id){catalog?.showSystem(id);},dispose(){running=false;closeProjectLibrary(root);catalog?.dispose();pbr?.dispose();viewer.dispose();}};
}
