//! VIEW-0B1 — *visible* SDR viewport screenshot. No claims about render-only HDR.
//! Single source owner (main RW08 window), no secondary renderer or scene mutation.
use serde::{Deserialize,Serialize};
use std::sync::Mutex;
use tauri::{Manager,State,WebviewWindow};

#[derive(Clone,Copy,Debug,Deserialize)]
#[serde(rename_all="camelCase")]
pub struct ViewportRect { x:f64,y:f64,width:f64,height:f64 }
impl ViewportRect {
 fn valid(self)->bool {
  [self.x,self.y,self.width,self.height].iter().all(|n|n.is_finite())&&
   self.x>=0.0&&self.y>=0.0&&self.width>0.05&&self.height>0.05&&
   self.x+self.width<=1.0001&&self.y+self.height<=1.0001
 }
}
#[derive(Default)]
pub struct ViewerCaptureState { viewport:Mutex<Option<ViewportRect>> }
#[derive(Serialize)]
#[serde(rename_all="camelCase")]
pub struct VisibleCapture {contract:&'static str,width:u32,height:u32,rgba_base64:String,
 source:&'static str}
#[tauri::command]
pub fn rw_render_viewer_set_viewport_rect(caller:WebviewWindow,state:State<'_,ViewerCaptureState>,rect:ViewportRect)->Result<(),String>{
 if caller.label()!="main"{return Err("VIEW0B_ONLY_MAIN_REPORTS_VIEWPORT".into())}
 if !rect.valid(){return Err("VIEW0B_VIEWPORT_RECT_INVALID".into())}
 *state.viewport.lock().map_err(|_|"VIEW0B_VIEWPORT_LOCK")?=Some(rect);
 Ok(())
}
#[tauri::command]
pub async fn rw_render_viewer_capture_visible_viewport(caller:WebviewWindow)->Result<VisibleCapture,String>{
 if caller.label()!="render-viewer"{return Err("VIEW0B_VIEWER_WINDOW_REQUIRED".into());}
 #[cfg(not(windows))]{let _=caller;Err("VIEW0B_WINDOWS_SCREENSHOT_ONLY".into())}
 #[cfg(windows)]{
  let app=caller.app_handle();
  let main=app.get_webview_window("main").ok_or("VIEW0B_MAIN_WINDOW_MISSING")?;
  let rect={let state=app.state::<ViewerCaptureState>();
   let guard=state.viewport.lock().map_err(|_|"VIEW0B_VIEWPORT_LOCK")?;
   guard.as_ref().copied().ok_or("VIEW0B_VIEWPORT_NOT_REGISTERED")?};
  let native_handle=main.hwnd().map_err(|e|format!("VIEW0B_MAIN_HWND:{e}"))?;
  // A raw HWND is !Send. Transfer only its pointer-sized integer value
  // to the worker; reconstruct the Windows handle inside platform::capture.
  let hwnd=native_handle.0 as usize;
  // Hiding the Viewer avoids accidentally capturing itself when it overlaps RW08.
  // Screen-based captures require the main window to be visible, not occluded.
  caller.hide().map_err(|e|format!("VIEW0B_HIDE_VIEWER:{e}"))?;
  let result=async {
   main.set_focus().map_err(|e|format!("VIEW0B_FOCUS_MAIN:{e}"))?;
   tauri::async_runtime::spawn_blocking(move||{
    std::thread::sleep(std::time::Duration::from_millis(160));
    platform::capture(hwnd,rect)
   }).await.map_err(|e|format!("VIEW0B_READBACK_JOIN:{e}"))?
  }.await;
  let _=caller.show();let _=caller.set_focus();
  result.map(|(width,height,pixels)|VisibleCapture{contract:"RW_VIEWER_VISIBLE_SDR_0.1",width,height,
   rgba_base64:encode_base64(&pixels),source:"VISIBLE_VIEWPORT_SDR_NOT_GPU_HDR"})
 }
}
// VIEW-0B2: GPU-sourced SDR. Unlike GDI it works even when other windows
// cover the viewport and does NOT hide this Render Viewer window.
#[tauri::command]
pub async fn rw_render_viewer_capture_gpu_viewport(caller:WebviewWindow)->Result<VisibleCapture,String>{
 if caller.label()!="render-viewer"{return Err("VIEW0B2_VIEWER_WINDOW_REQUIRED".into());}
 let (width,height,pixels)=crate::rw_gpu_editor_adapter::managed::capture_viewer_gpu_sdr(caller.app_handle().clone()).await?;
 Ok(VisibleCapture{contract:"RW_VIEWER_GPU_SDR_0.1",width,height,
    rgba_base64:encode_base64(&pixels),source:"GPU_VIEWPORT_SDR"})
}
// Portable base64 codec: screenshots are bounded, conversion runs only on user click.
pub(super) fn encode_base64(bytes:&[u8])->String{
 const ABC:&[u8;64]=b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
 let mut s=String::with_capacity(bytes.len().div_ceil(3)*4);
 for block in bytes.chunks(3){
  let n=((block[0] as u32)<<16)|((block.get(1).copied().unwrap_or(0) as u32)<<8)|
    (block.get(2).copied().unwrap_or(0) as u32);
  s.push(ABC[((n>>18)&63) as usize] as char);s.push(ABC[((n>>12)&63) as usize] as char);
  s.push(if block.len()>1{ABC[((n>>6)&63) as usize] as char}else{'='});
  s.push(if block.len()>2{ABC[(n&63) as usize] as char}else{'='});
 }
 s
}
pub(super) fn decode_base64(s:&str,max_bytes:usize)->Result<Vec<u8>,String>{
 if s.len()>max_bytes.saturating_add(2).div_ceil(3)*4||s.len()%4!=0{return Err("VIEW0B_BASE64_LENGTH".into())}
 let mut out=Vec::with_capacity((s.len()/4)*3);
 for (i,chunk) in s.as_bytes().chunks_exact(4).enumerate(){
  let mut v=[0u8;4];let mut pad=0;
  for j in 0..4{
   v[j]=match chunk[j]{b'A'..=b'Z'=>chunk[j]-b'A',b'a'..=b'z'=>chunk[j]-b'a'+26,
    b'0'..=b'9'=>chunk[j]-b'0'+52,b'+'=>62,b'/'=>63,
    b'=' if j>=2 && i+1==s.len()/4=>{pad+=1;0},_=>return Err("VIEW0B_BASE64_CHARACTER".into())};
  }
  if pad>2||(pad==1&&chunk[3]!=b'=')||(pad==2&&(chunk[2]!=b'='||chunk[3]!=b'=')){
   return Err("VIEW0B_BASE64_PADDING".into())
  }
  if pad==1&&v[2]&3!=0 || pad==2&&v[1]&15!=0{return Err("VIEW0B_BASE64_NONCANONICAL".into())}
  out.push((v[0]<<2)|(v[1]>>4));
  if pad<2{out.push((v[1]<<4)|(v[2]>>2))}
  if pad==0{out.push((v[2]<<6)|v[3])}
 }
 if out.len()>max_bytes{return Err("VIEW0B_IMAGE_TOO_LARGE".into())}Ok(out)
}
#[cfg(windows)]
mod platform{
 use super::ViewportRect;
 use std::ffi::c_void;
 type H=*mut c_void;
 #[repr(C)]#[derive(Default)]struct Rect{left:i32,top:i32,right:i32,bottom:i32}
 #[repr(C)]#[derive(Default)]struct Point{x:i32,y:i32}
 #[repr(C)]struct BitmapHeader{size:u32,width:i32,height:i32,planes:u16,bitcount:u16,
  compression:u32,size_image:u32,xppm:i32,yppm:i32,clr_used:u32,clr_important:u32}
 #[repr(C)]struct BitmapInfo{header:BitmapHeader,colors:[u32;1]}
 #[link(name="user32")]
 extern "system"{
  fn GetClientRect(hwnd:H,rect:*mut Rect)->i32;
  fn ClientToScreen(hwnd:H,point:*mut Point)->i32;
  fn GetDC(hwnd:H)->H;fn ReleaseDC(hwnd:H,dc:H)->i32;
 }
 #[link(name="gdi32")]
 extern "system"{
  fn CreateCompatibleDC(dc:H)->H;fn DeleteDC(dc:H)->i32;
  fn CreateDIBSection(dc:H,info:*const BitmapInfo,usage:u32,bits:*mut *mut c_void,section:H,offset:u32)->H;
  fn SelectObject(dc:H,obj:H)->H;fn DeleteObject(obj:H)->i32;
  fn BitBlt(dst:H,x:i32,y:i32,w:i32,h:i32,src:H,sx:i32,sy:i32,rop:u32)->i32;
 }
 pub fn capture(hwnd_usize:usize,rect:ViewportRect)->Result<(u32,u32,Vec<u8>),String>{
  let hwnd=hwnd_usize as H;
  unsafe{
   let mut client=Rect::default();let mut origin=Point::default();
   if GetClientRect(hwnd,&mut client)==0||ClientToScreen(hwnd,&mut origin)==0{
    return Err("VIEW0B_WINDOW_GEOMETRY_UNAVAILABLE".into())
   }
   let cw=client.right-client.left;let ch=client.bottom-client.top;
   if cw<200||ch<200{return Err("VIEW0B_WINDOW_TOO_SMALL".into())}
   let x=(rect.x*cw as f64).round() as i32;
   let y=(rect.y*ch as f64).round() as i32;
   let w=((rect.width*cw as f64).round() as i32).min(cw-x);
   let h=((rect.height*ch as f64).round() as i32).min(ch-y);
   if !(64..=4096).contains(&w)||!(64..=4096).contains(&h)||
      w as u64*h as u64>8_400_000{return Err("VIEW0B_CAPTURE_EXTENT_UNSUPPORTED".into())}
   let screen=GetDC(std::ptr::null_mut());
   if screen.is_null(){return Err("VIEW0B_SCREEN_DC_FAILED".into())}
   let memory=CreateCompatibleDC(screen);
   if memory.is_null(){ReleaseDC(std::ptr::null_mut(),screen);return Err("VIEW0B_MEMORY_DC_FAILED".into())}
   let info=BitmapInfo{header:BitmapHeader{size:40,width:w,height:-h,planes:1,bitcount:32,
    compression:0,size_image:0,xppm:0,yppm:0,clr_used:0,clr_important:0},colors:[0]};
   let mut pointer:*mut c_void=std::ptr::null_mut();
   let bitmap=CreateDIBSection(screen,&info,0,&mut pointer,std::ptr::null_mut(),0);
   if bitmap.is_null()||pointer.is_null(){
    DeleteDC(memory);ReleaseDC(std::ptr::null_mut(),screen);
    return Err("VIEW0B_DIB_ALLOCATION_FAILED".into())
   }
   let old=SelectObject(memory,bitmap);
   let success=BitBlt(memory,0,0,w,h,screen,origin.x+x,origin.y+y,0x00CC0020|0x40000000);
   let pixels=if success!=0{
    let bgra=std::slice::from_raw_parts(pointer as *const u8,(w as usize)*(h as usize)*4);
    let mut rgba=Vec::with_capacity(bgra.len());
    for px in bgra.chunks_exact(4){rgba.extend_from_slice(&[px[2],px[1],px[0],255]);}
    Some(rgba)
   }else{None};
   SelectObject(memory,old);DeleteObject(bitmap);DeleteDC(memory);ReleaseDC(std::ptr::null_mut(),screen);
   pixels.map(|p|(w as u32,h as u32,p)).ok_or_else(||"VIEW0B_SCREEN_COPY_FAILED".into())
  }
 }
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn codec_roundtrip_and_padding(){
  for bytes in [b"".as_slice(),b"a",b"ab",b"abc",b"hello world"]{
   assert_eq!(decode_base64(&encode_base64(bytes),100).unwrap(),bytes);
  }
  for invalid in ["abcd=","ab=c","ab==","!!==","a==a"]{
   assert!(decode_base64(invalid,100).is_err(),"{invalid}");
  }
 }
}
