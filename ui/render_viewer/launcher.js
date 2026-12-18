/** VIEW-0A: invoke native window host; never create a second GPU session. */
export async function openRenderViewer(invoke){
 if(typeof invoke!=='function')throw Error('VIEW0A_NATIVE_HOST_REQUIRED');
 return invoke('rw_render_viewer_open');
}
export function bindRenderViewerLauncher(button,invoke,{onError=()=>{}}={}){
 if(!button)throw Error('VIEW0A_LAUNCH_BUTTON_MISSING');
 if(typeof invoke!=='function'){
  button.disabled=true;
  button.title='Render Viewer requires RW_KERNEL_MAX native application';
  return ()=>{};
 }
 let pending=false;
 const launch=async()=>{
  if(pending)return;
  pending=true;
  try{await openRenderViewer(invoke)}catch(error){onError('RENDER VIEWER · '+String(error))}
  finally{pending=false}
 };
 button.addEventListener('click',launch);
 return ()=>button.removeEventListener('click',launch);
}
