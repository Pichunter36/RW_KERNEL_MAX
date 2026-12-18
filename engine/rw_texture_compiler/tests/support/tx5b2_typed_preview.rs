//! Explicit Windows QA, actual existing preview DLL, no editor or second renderer.
use super::*;
use rw_kernel_gpu::{compiled_material_packet::*,compiled_texture_ffi::NativeStageBudget};
use std::{ffi::c_void,os::windows::ffi::OsStrExt};
#[link(name="kernel32")]
extern "system"{fn LoadLibraryExW(name:*const u16,file:*mut c_void,flags:u32)->*mut c_void;fn GetProcAddress(module:*mut c_void,name:*const u8)->*mut c_void;fn FreeLibrary(module:*mut c_void)->i32;}
#[repr(C)]
struct Request{size:u32,abi:u32,shape:u32,width:u32,height:u32,lighting_mode:u32,angle:f32,pitch:f32,zoom:f32,base_color_linear:[f32;3],metallic:f32,roughness:f32,clearcoat:f32,exposure:f32,ambient:f32,environment:f32,key:f32,fill:f32,rim:f32,emission_strength:f32,emission_rgb:[f32;3],emission_enabled:u32}
#[repr(C)]struct ResultInfo{size:u32,abi:u32,status:i32,width:u32,height:u32,byte_count:u32,diagnostic:[u8;128]}
const _:()={assert!(std::mem::size_of::<Request>()==104);assert!(std::mem::size_of::<ResultInfo>()==152);};
type Render=unsafe extern "C" fn(*const u16,*const Request,f32,*mut u8,u64,*mut ResultInfo,*const MaterialPacketRequest)->i32;
type Close=unsafe extern "C" fn()->i32;
struct Host{handle:*mut c_void,render:Render,close:Close,dir:Vec<u16>}
impl Drop for Host{fn drop(&mut self){unsafe{if (self.close)()==0{FreeLibrary(self.handle);}}}}
impl Host{
    fn open()->Self{
        let p=PathBuf::from(std::env::var_os("RW_TX5B2_HOST_DLL").expect("explicit RW_TX5B2_HOST_DLL required"));assert!(p.is_absolute());
        let wide:Vec<u16>=p.as_os_str().encode_wide().chain(Some(0)).collect();
        let handle=unsafe{LoadLibraryExW(wide.as_ptr(),std::ptr::null_mut(),0x00000100|0x00001000)};assert!(!handle.is_null(),"{}",std::io::Error::last_os_error());
        let sym=|n:&[u8]|{let ptr=unsafe{GetProcAddress(handle,n.as_ptr())};assert!(!ptr.is_null(),"missing {:?}",n);ptr};
        let render:Render=unsafe{std::mem::transmute(sym(b"rw08_host_material_preview_compiled_v1\0"))};
        let close:Close=unsafe{std::mem::transmute(sym(b"rw08_host_material_preview_close_v1\0"))};
        Self{handle,render,close,dir:p.parent().unwrap().as_os_str().encode_wide().chain(Some(0)).collect()}
    }
    fn frame(&self,typed:Option<&MaterialPacketRequest>)->(i32,ResultInfo,Vec<u8>){
        let r=Request{size:104,abi:0x00080511,shape:1,width:128,height:128,lighting_mode:1,angle:0.3,pitch:0.2,zoom:1.,base_color_linear:[1.;3],metallic:0.,roughness:0.7,clearcoat:0.,exposure:1.,ambient:0.4,environment:0.,key:2.,fill:0.5,rim:0.5,emission_strength:0.,emission_rgb:[0.;3],emission_enabled:0};
        let mut info=ResultInfo{size:152,abi:0,status:0,width:0,height:0,byte_count:0,diagnostic:[0;128]};let mut bytes=vec![0u8;128*128*4];
        let code=unsafe{match typed{Some(t)=>(self.render)(self.dir.as_ptr(),&r,0.,bytes.as_mut_ptr(),bytes.len() as u64,&mut info,t),None=>(self.render)(self.dir.as_ptr(),&r,0.,bytes.as_mut_ptr(),bytes.len() as u64,&mut info,std::ptr::null())}};
        (code,info,bytes)
    }
    fn rgb(&self,typed:Option<&MaterialPacketRequest>)->[f64;3]{
        let (rc,i,b)=self.frame(typed);assert_eq!(rc,0,"{}",String::from_utf8_lossy(&i.diagnostic));assert_eq!((i.abi,i.status,i.width,i.height,i.byte_count),(0x00080510,0,128,128,65536));
        if typed.is_some(){assert!(String::from_utf8_lossy(&i.diagnostic).starts_with("RW08_MP_COMPILED_MATERIAL_RGBA8"));}
        let mut rgb=[0.;3];for y in 56..72{for x in 56..72{let o=(y*128+x)*4;for k in 0..3{rgb[k]+=f64::from(b[o+k])/256.;}}}rgb
    }
}
fn color(c:[u8;4])->Provider{let mut p=Provider::new("srgb",11);let mut b=Vec::new();{let mut e=png::Encoder::new(&mut b,8,4);e.set_color(png::ColorType::Rgba);e.set_depth(png::BitDepth::Eight);let mut w=e.write_header().unwrap();w.write_image_data(&c.repeat(32)).unwrap();}p.bytes=b.into();p}
#[test]
#[ignore="requires explicitly built matching preview host/raster DLLs and hardware D3D12"]
fn tx5b2_actual_typed_preview(){
    let t=Temp::new();let c=service(&t,limits());let r=reference();let red=color([255,0,0,255]);let green=color([0,255,0,255]);let s=settings();
    let raw=CompileSettings{encoder:EncoderIdentity{kind:EncoderKind::Typed,build_sha256:BUILD},format:TextureFormat::Rgba8Srgb,profile:QualityProfile::High,..s};
    for (p,s) in [(&red,s),(&green,s),(&red,raw)]{assert_eq!(c.compile(p,&r,s,None,||false).unwrap().status,CacheStatus::CompiledPublished);}drop(c);
    let c=service(&t,CompilerLimits{max_decode_bytes:0,..limits()});let a=c.compile(&red,&r,s,None,||false).unwrap();let g=c.compile(&green,&r,s,None,||false).unwrap();let u=c.compile(&red,&r,raw,None,||false).unwrap();assert!([&a,&g,&u].iter().all(|x|x.status==CacheStatus::Hit));assert_eq!(c.stats().attempts,0);
    let b=NativeStageBudget{carrier:limits().artifact,max_texture_allocation:8<<20,max_upload_allocation:8<<20};
    let mut slots=[MaterialMap::NONE;6];slots[0]=MaterialMap{image_index:0,repeat_mm:100.,repeat_v_mm:50.,..MaterialMap::NONE};let maps=[MaterialInstance{slots}];let budget=PacketBudget{image:b,max_total_tight:8<<20,max_total_copy:8<<20};
    // Exercise the actual Raster/preview consumer of the production packet.
    // A sampled red leaf blended to a green endpoint
    // must use the program, not the red texture or unbound white fallback.
    use rw_kernel_gpu::material_execution::{Execution,Instruction,Span,Slots,NONE};
    let op=|meta,bits:[f32;8]|Instruction{meta,bits:bits.map(f32::to_bits)};
    let execution=Execution::new(vec![
        op([1,3,NONE,NONE,NONE,0,0,0],[100.,50.,1.,0.,0.,0.,0.,0.]),
        op([0,3,NONE,NONE,NONE,NONE,0,0],[0.,1.,0.,0.,0.,0.,0.,0.]),
        op([0,2,NONE,NONE,NONE,NONE,0,0],[1.,0.,0.,0.,0.,0.,0.,0.]),
        op([9,3,0,1,2,NONE,0,0],[0.;8])],vec![Span{first:0,count:4}],vec![Slots{programs:[0,NONE,NONE,NONE,NONE,NONE]}],vec![0]).unwrap();
    let dynamic_maps=[MaterialInstance{slots:[MaterialMap::NONE;6]}];
    let d=TypedMaterialPacket::new_with_execution(std::slice::from_ref(&a.artifact),&dynamic_maps,budget,&execution).unwrap();
    let a=TypedMaterialPacket::new(std::slice::from_ref(&a.artifact),&maps,budget).unwrap();let g=TypedMaterialPacket::new(std::slice::from_ref(&g.artifact),&maps,budget).unwrap();let u=TypedMaterialPacket::new(std::slice::from_ref(&u.artifact),&maps,budget).unwrap();
    let h=Host::open();let white=h.rgb(None);let rr=a.with_request(|r|h.rgb(Some(r)));let gg=g.with_request(|r|h.rgb(Some(r)));let raw=u.with_request(|r|h.rgb(Some(r)));
    println!("[INFO] preview center RGB baseline={white:?} BC7 red={rr:?} green={gg:?} RGBA8 red={raw:?}");
    assert!(rr[0]>rr[1]+10.&&rr[0]>rr[2]+10.);assert!(gg[1]>gg[0]+10.&&gg[1]>gg[2]+10.);
    for k in 0..3{assert!((rr[k]-raw[k]).abs()<=3.0,"BC7/RGBA8 preview parity");}
    let dynamic=d.with_request(|r|h.rgb(Some(r)));for k in 0..3{assert!((dynamic[k]-gg[k]).abs()<=3.,"dynamic endpoint parity: {dynamic:?} vs {gg:?}");}
    let restored=h.rgb(None);for k in 0..3{assert!((white[k]-restored[k]).abs()<=3.,"untextured route must not retain typed map");}
    a.with_request(|r|{let mut bad_maps=maps;bad_maps[0].slots[0].repeat_mm=0.;let invalid=MaterialPacketRequest{maps:bad_maps.as_ptr(),..unsafe{std::ptr::read(r)}};assert_ne!(h.frame(Some(&invalid)).0,0);let wrong=[0xABu8;32];let mut bad=unsafe{std::ptr::read(r.images)};bad.artifact.payload_sha256=wrong.as_ptr();let invalid=MaterialPacketRequest{images:&bad,..unsafe{std::ptr::read(r)}};assert_ne!(h.frame(Some(&invalid)).0,0);});
    let recovery=a.with_request(|r|h.rgb(Some(r)));for k in 0..3{assert!((recovery[k]-rr[k]).abs()<=3.);}
    // Actual canonical-only Host request versus the identical canonical table
    // carried through the old explicit compatibility arrays. Compare pixels.
    use rw_kernel_gpu::property_index_table::{self as ix,Binding,Source,IndexedPropertyTable};
    let row=|source|ix::KINDS.iter().enumerate().map(|(id,&kind)|Binding{kind,source:match id{
        1=>source,37|39=>Source::Context(0),38|40=>Source::Context(1),
        0|8|15|25|34|35=>Source::Uniform([1.,0.,0.,0.]),6=>Source::Uniform([0.7,0.,0.,0.]),
        ix::NORMAL_TS=>Source::Uniform([0.,0.,1.,0.]),_=>Source::Uniform([0.;4])}}).collect::<Vec<_>>();
    let fixed_table=IndexedPropertyTable::new(&[Some(row(Source::Fixed(maps[0].slots[0])))],1,0).unwrap();
    let dynamic_table=IndexedPropertyTable::new(&[Some(row(Source::Dynamic(0)))],1,1).unwrap();
    let fixed_packet=a.with_indexed(Some(&fixed_table)).unwrap();let dynamic_packet=d.with_indexed(Some(&dynamic_table)).unwrap();
    for packet in [&fixed_packet,&dynamic_packet]{
        let old=packet.with_request(|r|h.frame(Some(r)));assert_eq!(old.0,0);
        let canonical=packet.with_host_request(|r|{assert!(r.maps.is_null());h.frame(Some(r))});assert_eq!(canonical.0,0);
        assert!(old.2.iter().zip(&canonical.2).all(|(&x,&y)|x.abs_diff(y)<=1));
        packet.with_host_request(|r|{let invalid=MaterialPacketRequest{indexed_size:r.indexed_size-1,..unsafe{std::ptr::read(r)}};assert_ne!(h.frame(Some(&invalid)).0,0);});
        let again=packet.with_host_request(|r|h.frame(Some(r)));assert_eq!(again.0,0);assert!(old.2.iter().zip(&again.2).all(|(&x,&y)|x.abs_diff(y)<=1));
    }
    println!("[PASS] TX.5B.2a actual Material Preview: compiler CAS HIT, BC7/RGBA8 red parity, green replacement, untextured isolation, rejects and recovery");
}
