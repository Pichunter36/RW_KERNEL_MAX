//! MAT-1B: one modeless Material Editor, created on the UI thread at setup.
//! Main retains project/selection authority; preview is the existing bounded service.
//! Commands and lifecycle are confined to this module.
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tauri::{Manager, Emitter, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindowBuilder};

pub const MATERIAL_LABEL: &str = "material-editor";
const GEOMETRY_FILE: &str = "material-editor-window-0.1.json";

#[derive(Clone, Copy, Deserialize, Serialize)]
struct Geometry { x:i32, y:i32, width:u32, height:u32 }
impl Geometry {
 fn valid(self)->bool { (720..=8192).contains(&self.width) && (420..=8192).contains(&self.height)
  && (-200_000..=200_000).contains(&self.x) && (-200_000..=200_000).contains(&self.y) }
 fn visible_on(self, monitors:&[tauri::Monitor])->bool {
  monitors.iter().any(|m|{
   let p=m.position();let s=m.size();
   let left=i64::from(self.x).max(i64::from(p.x));
   let right=(i64::from(self.x)+i64::from(self.width)).min(i64::from(p.x)+i64::from(s.width));
   let top=i64::from(self.y).max(i64::from(p.y));
   let bottom=(i64::from(self.y)+i64::from(self.height)).min(i64::from(p.y)+i64::from(s.height));
   right-left>=80 && bottom-top>=80
  })
 }
}
fn path(app:&tauri::AppHandle)->Option<PathBuf>{app.path().app_config_dir().ok().map(|p|p.join(GEOMETRY_FILE))}
fn save(window:&tauri::WebviewWindow){
 let (Ok(p),Ok(s))=(window.outer_position(),window.outer_size()) else {return};
 let g=Geometry{x:p.x,y:p.y,width:s.width,height:s.height};if !g.valid(){return}
 let Some(file)=path(window.app_handle()) else {return};
 if let Some(dir)=file.parent(){if std::fs::create_dir_all(dir).is_err(){return}}
 if let Ok(bytes)=serde_json::to_vec(&g){let _=std::fs::write(file,bytes);}
}
pub fn setup(app:&mut tauri::App)->tauri::Result<()> {
 let window=WebviewWindowBuilder::new(app,MATERIAL_LABEL,WebviewUrl::App("material-editor.html".into()))
  .title("RW_KERNEL_MAX · Material Editor")
  .inner_size(1120.0,660.0).min_inner_size(760.0,460.0)
  .resizable(true).visible(false).build()?;
 if let Some(g)=path(app.handle()).and_then(|p|std::fs::read(p).ok())
  .and_then(|bytes|serde_json::from_slice::<Geometry>(&bytes).ok()).filter(|g|g.valid()) {
  if let Ok(monitors)=window.available_monitors(){if g.visible_on(&monitors){
   let _=window.set_size(PhysicalSize::new(g.width,g.height));
   let _=window.set_position(PhysicalPosition::new(g.x,g.y));
  }}
 }
 Ok(())
}
#[tauri::command]
pub fn rw_material_editor_open(caller:tauri::WebviewWindow)->Result<(),String>{
 if caller.label()!="main" {return Err("MAT1B_MAIN_WINDOW_REQUIRED".into())}
 let window=caller.app_handle().get_webview_window(MATERIAL_LABEL)
  .ok_or_else(||"MAT1B_NOT_INITIALIZED".to_string())?;
 window.show().map_err(|e|format!("MAT1B_SHOW:{e}"))?;
 window.set_focus().map_err(|e|format!("MAT1B_FOCUS:{e}"))
}
#[tauri::command]
pub fn rw_material_editor_hide(caller:tauri::WebviewWindow)->Result<(),String>{
 if !matches!(caller.label(),"main"|MATERIAL_LABEL) {return Err("MAT1B_CALLER_REQUIRED".into())}
 let window=caller.app_handle().get_webview_window(MATERIAL_LABEL)
  .ok_or_else(||"MAT1B_NOT_INITIALIZED".to_string())?;
 save(&window);
 window.hide().map_err(|e|format!("MAT1B_HIDE:{e}"))?;
 notify_hidden(caller.app_handle()); Ok(())
}
fn notify_hidden(app:&tauri::AppHandle){
 let _=app.emit_to("main","rw-material-editor-hidden",true);
 let _=app.emit_to(MATERIAL_LABEL,"rw-material-editor-hidden",true);
}
pub fn handle_event(window:&tauri::Window,event:&tauri::WindowEvent){
 if window.label()!=MATERIAL_LABEL{return}
 if let tauri::WindowEvent::CloseRequested{api,..}=event {
  if let Some(settings)=window.app_handle().get_webview_window(MATERIAL_LABEL){save(&settings);}
  api.prevent_close();
  let _=window.hide();
  notify_hidden(window.app_handle());
 }
}
pub fn close_with_main(app:&tauri::AppHandle){
 if let Some(window)=app.get_webview_window(MATERIAL_LABEL){save(&window);let _=window.destroy();}
}
