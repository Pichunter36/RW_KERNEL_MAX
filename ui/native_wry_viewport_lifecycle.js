/** RC18-P15: the native DXR output is valid only for a visible, nonzero CSS viewport.
 * A hidden/minimized WebView must not be replaced by a spurious 1x1 DXGI output.
 */
export function isWryViewportPresentable(host,doc=globalThis.document){
 if(doc?.hidden===true || host?.isConnected===false)return false;
 const rect=host?.getBoundingClientRect?.();
 return Number.isFinite(host?.clientWidth)&&host.clientWidth>0&&
  Number.isFinite(host?.clientHeight)&&host.clientHeight>0&&
  Number.isFinite(rect?.width)&&rect.width>0&&
  Number.isFinite(rect?.height)&&rect.height>0&&
  Number.isFinite(rect?.left)&&Number.isFinite(rect?.top);
}

/** Chromium can change devicePixelRatio on monitor transfer without changing
 * the viewport's CSS dimensions. Follow the current-resolution media query,
 * rearming it on every DPI change; unregister everything at WebView teardown.
 * No polling or additional WebView/controller is created.
 */
export function watchWryDeviceScale(win,onChange){
 let closed=false,media=null,lastScale=Number(win?.devicePixelRatio)||1;
 const change=()=>{
  if(closed)return;
  const next=Number(win?.devicePixelRatio)||1;
  if(next!==lastScale){lastScale=next;onChange(next);arm();}
 };
 function detach(){
  if(!media)return;
  if(typeof media.removeEventListener==='function')media.removeEventListener('change',change);
  else media.removeListener?.(change);
  media=null;
 }
 function arm(){
  detach();
  if(closed||typeof win?.matchMedia!=='function')return;
  media=win.matchMedia(`(resolution: ${lastScale}dppx)`);
  if(typeof media?.addEventListener==='function')media.addEventListener('change',change);
  else media?.addListener?.(change);
 }
 arm();
 // Focus/resize are a fallback when WebView2 does not emit a media-query event.
 win?.addEventListener?.('focus',change);
 win?.addEventListener?.('resize',change);
 return {check:change,dispose(){
  if(closed)return;
  closed=true;detach();
  win?.removeEventListener?.('focus',change);
  win?.removeEventListener?.('resize',change);
 }};
}
