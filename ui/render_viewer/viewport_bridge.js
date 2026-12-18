/** VIEW-0B1: the *only* main-editor attachment; normalized viewport rectangle.
 * No scene, GPU or layout ownership leaks into the Render Viewer. */
export function attachRenderViewerViewportBridge(invoke,viewport,{windowRef=window}={}){
 if(typeof invoke!=='function'||!viewport)return ()=>{};
 let disposed=false,queued=false;
 async function report(){
  queued=false;if(disposed)return;
  const rect=viewport.getBoundingClientRect();
  const width=windowRef.innerWidth,height=windowRef.innerHeight;
  if(width<=0||height<=0||rect.width<=0||rect.height<=0)return;
  const x=Math.max(0,rect.left/width),y=Math.max(0,rect.top/height);
  const w=Math.min(rect.width/width,1-x),h=Math.min(rect.height/height,1-y);
  try{await invoke('rw_render_viewer_set_viewport_rect',{rect:{x,y,width:w,height:h}})}catch{
   // VIEW-0A may run on browser preview; fail closed on capture rather than disrupt editor.
  }
 }
 const schedule=()=>{if(!queued){queued=true;queueMicrotask(report)}};
 const observer=typeof ResizeObserver==='function'?new ResizeObserver(schedule):null;
 observer?.observe(viewport);windowRef.addEventListener('resize',schedule);
 schedule();
 return ()=>{disposed=true;observer?.disconnect();windowRef.removeEventListener('resize',schedule)};
}
