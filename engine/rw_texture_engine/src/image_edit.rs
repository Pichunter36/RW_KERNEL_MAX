//! T4 image operations on canonical PNG samples. No filesystem, UI or renderer.
//! Exact geometry operations preserve channels and 8/16 bit samples. Tonal
//! operations use linear sRGB for color and numeric sample space for data.
use serde::{Deserialize, Serialize};
use std::io::Cursor;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(tag="kind", rename_all="camelCase", deny_unknown_fields)]
pub enum ImageOperation {
    Crop { x:u32, y:u32, width:u32, height:u32 },
    Resize { width:u32, height:u32, #[serde(default)] method: ResampleMethod },
    // Rotate90 is accepted only as the RC265 recipe spelling; shares the exact kernel.
    Rotate90,
    Rotate { degrees:i32 },
    RotateAngle { angle:f64, #[serde(default)] method:ResampleMethod },
    Curves { y0:f64,y1:f64,y2:f64,y3:f64,y4:f64 },
    Exposure { ev:f64 },
    Saturation { amount:f64 },
    Morphology { radius:u32, dilate:bool },
    CanvasSize { width:u32, height:u32, anchor:u8 },
    Offset { x:i32, y:i32 },
    BrightnessContrast { brightness:f64, contrast:f64 },
    Threshold { threshold:f64 },
    Blur,
    Sharpen { amount:f64 },
    FlipX,
    FlipY,
    Levels { black:f64, white:f64 },
    Gamma { gamma:f64 },
    Invert,
    FlipGreen,
    NormalStrength { strength:f64 },
    NormalizeNormal,
    SeamBlend { radius:u32 },
}
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all="camelCase")]
pub enum ResampleMethod { #[default] Nearest, Filtered }
const MAX_EXTENT:u32=4096;
const MAX_BYTES:usize=80*1024*1024;
fn extent(w:u32,h:u32)->Result<(),String>{if w==0||h==0||w>MAX_EXTENT||h>MAX_EXTENT{Err("RW_TX_EDIT_EXTENT".into())}else{Ok(())}}
fn linear(x:f64)->f64{if x<=0.04045{x/12.92}else{((x+0.055)/1.055).powf(2.4)}}
pub(crate) fn tone_curve(x:f64,ys:[f64;5])->f64{let t=x.clamp(0.0,1.0)*4.0;let i=(t.floor() as usize).min(3);ys[i]+(ys[i+1]-ys[i])*(t-i as f64)}
fn srgb(x:f64)->f64{if x<=0.0031308{x*12.92}else{1.055*x.powf(1.0/2.4)-0.055}}
fn get(p:&[u8],c:usize,step:usize)->f64{if step==1{p[c] as f64/255.0}else{u16::from_be_bytes([p[c*2],p[c*2+1]]) as f64/65535.0}}
fn put(p:&mut [u8],c:usize,step:usize,v:f64){let v=v.clamp(0.0,1.0);if step==1{p[c]=(v*255.0).round() as u8;}else{p[c*2..c*2+2].copy_from_slice(&((v*65535.0).round() as u16).to_be_bytes());}}
/// Exact geometry, semantic resampling and adjustment operations use the same
/// sample pipeline. Normal maps reject transforms without vector semantics.
pub fn edit_png(bytes:&[u8],op:&ImageOperation,color:bool,normal:bool,cancelled:impl FnMut()->bool)->Result<Vec<u8>,String>{
    edit_png_stack(bytes,std::slice::from_ref(op),color,normal,cancelled)
}
pub const MAX_IMAGE_OPERATIONS:usize=32;
pub(crate) struct Samples{pub(crate) raw:Vec<u8>,pub(crate) width:u32,pub(crate) height:u32,ct:png::ColorType,bd:png::BitDepth,pub(crate) channels:usize,pub(crate) step:usize}
pub(crate) fn process_png(bytes:&[u8],operations:&[ImageOperation],color:bool,normal:bool,mut cancelled:impl FnMut()->bool)->Result<Samples,String>{
    if operations.len()>MAX_IMAGE_OPERATIONS{return Err("RW_TX_EDIT_STACK_LIMIT".into());}
    if cancelled(){return Err("PT_CANCELLED".into());}
    if bytes.len()>MAX_BYTES||bytes.len()<33||color&&normal{return Err("RW_TX_EDIT_SOURCE_INVALID".into());}
    let mut dec=png::Decoder::new_with_limits(Cursor::new(bytes),png::Limits{bytes:64*1024*1024});
    dec.set_transformations(png::Transformations::IDENTITY);dec.set_ignore_text_chunk(true);
    let mut reader=dec.read_info().map_err(|e|e.to_string())?;
    let i=reader.info();let (w,h,ct,bd)=(i.width,i.height,i.color_type,i.bit_depth);extent(w,h)?;
    if i.animation_control.is_some()||i.trns.is_some()||i.icc_profile.is_some(){return Err("RW_TX_EDIT_PNG_FEATURE_UNSUPPORTED".into());}
    let channels=match ct{png::ColorType::Grayscale=>1,png::ColorType::GrayscaleAlpha=>2,png::ColorType::Rgb=>3,png::ColorType::Rgba=>4,_=>return Err("RW_TX_EDIT_PNG_COLOR_TYPE".into())};
    let step=match bd{png::BitDepth::Eight=>1,png::BitDepth::Sixteen=>2,_=>return Err("RW_TX_EDIT_PNG_DEPTH".into())};let stride=channels*step;
    let size=w as usize*h as usize*stride;if reader.output_buffer_size()!=Some(size){return Err("RW_TX_EDIT_PNG_LAYOUT".into());}
    let mut raw=Vec::new();raw.try_reserve_exact(size).map_err(|_|"RW_TX_EDIT_MEMORY")?;raw.resize(size,0);
    let frame=reader.next_frame(&mut raw).map_err(|e|e.to_string())?;
    if frame.width!=w||frame.height!=h||frame.buffer_size()!=size{return Err("RW_TX_EDIT_PNG_LAYOUT".into());}reader.finish().map_err(|e|e.to_string())?;drop(reader);
    let (mut width,mut height)=(w,h);
    for op in operations{
        let (next,ow,oh)=apply_samples(&raw,width,height,channels,step,op,color,normal,&mut cancelled)?;
        raw=next;width=ow;height=oh;
    }
    if cancelled(){return Err("PT_CANCELLED".into());}
    Ok(Samples{raw,width,height,ct,bd,channels,step})
}
pub fn edit_png_stack(bytes:&[u8],operations:&[ImageOperation],color:bool,normal:bool,mut cancelled:impl FnMut()->bool)->Result<Vec<u8>,String>{
    if operations.is_empty(){return Err("RW_TX_EDIT_STACK_LIMIT".into());}
    let samples=process_png(bytes,operations,color,normal,&mut cancelled)?;
    encode_samples(samples,color,cancelled)
}
/// Evaluate exact operations, then bound output only for transient display.
/// Pixel-space operations are never silently scaled or rewritten.
pub fn preview_png_stack(bytes:&[u8],operations:&[ImageOperation],color:bool,normal:bool,max_side:u32,mut cancelled:impl FnMut()->bool)->Result<Vec<u8>,String>{
    if !(1..=1024).contains(&max_side){return Err("RW_TX_EDIT_PREVIEW_EXTENT".into());}
    let mut s=process_png(bytes,operations,color,normal,&mut cancelled)?;
    let longest=s.width.max(s.height);
    if longest>max_side{
        let width=(s.width*max_side/longest).max(1);let height=(s.height*max_side/longest).max(1);
        let op=ImageOperation::Resize{width,height,method:ResampleMethod::Filtered};
        let (raw,w,h)=apply_samples(&s.raw,s.width,s.height,s.channels,s.step,&op,color,normal,&mut cancelled)?;
        s.raw=raw;s.width=w;s.height=h;
    }
    encode_samples(s,color,cancelled)
}
fn encode_samples(samples:Samples,color:bool,mut cancelled:impl FnMut()->bool)->Result<Vec<u8>,String>{
    let Samples{raw:out,width:ow,height:oh,ct,bd,..}=samples;

    let mut result=Vec::new();{let mut enc=png::Encoder::new(&mut result,ow,oh);enc.set_color(ct);enc.set_depth(bd);if color{enc.set_source_srgb(png::SrgbRenderingIntent::Perceptual);}let mut writer=enc.write_header().map_err(|e|e.to_string())?;writer.write_image_data(&out).map_err(|e|e.to_string())?;writer.finish().map_err(|e|e.to_string())?;}
    if result.len()>MAX_BYTES{return Err("RW_TX_EDIT_ENCODE_BUDGET".into());}if cancelled(){return Err("PT_CANCELLED".into());}Ok(result)
}
/// Histogram of actual 8/16-bit working samples, not browser RGBA8. Color is
/// measured in linear space, alpha excluded; DATA includes all stored lanes.
pub fn histogram_png_stack(bytes:&[u8],operations:&[ImageOperation],color:bool,normal:bool,mut cancelled:impl FnMut()->bool)->Result<Vec<u32>,String>{
    let Samples{raw,width,height,channels,step,..}=process_png(bytes,operations,color,normal,&mut cancelled)?;
    let count=alpha_index(color,channels).unwrap_or(channels);let stride=channels*step;let mut bins=vec![0u32;256];
    for y in 0..height as usize{if cancelled(){return Err("PT_CANCELLED".into());}let row=&raw[y*width as usize*stride..(y+1)*width as usize*stride];for p in row.chunks_exact(stride){for c in 0..count{let v=get(p,c,step);let v=if color{linear(v)}else{v};bins[((v*256.0) as usize).min(255)]+=1;}}}
    Ok(bins)
}

// A separable footprint: area integration when shrinking, linear interpolation
// when enlarging. Axis taps are prepared once, not allocated per pixel.
fn axis_taps(source:u32,dest:u32)->Vec<Vec<(u32,f64)>>{
    (0..dest).map(|p|{
        let scale=source as f64/dest as f64;
        if source>dest{
            let lo=p as f64*scale;let hi=(p+1) as f64*scale;
            (lo.floor() as u32..(hi.ceil() as u32).min(source)).map(|i|(i,((hi.min((i+1) as f64)-lo.max(i as f64))/scale).max(0.0))).collect()
        }else{
            let q=((p as f64+0.5)*scale-0.5).clamp(0.0,(source-1) as f64);
            let lo=q.floor() as u32;let t=q-lo as f64;
            vec![(lo,1.0-t),((lo+1).min(source-1),t)]
        }
    }).collect()
}
fn alpha_index(color:bool,channels:usize)->Option<usize>{if color&&(channels==2||channels==4){Some(channels-1)}else{None}}
fn accumulate(sum:&mut [f64;4],p:&[u8],weight:f64,channels:usize,step:usize,color:bool){
    let alpha=alpha_index(color,channels);let a=alpha.map_or(1.0,|c|get(p,c,step));
    for c in 0..channels{let v=get(p,c,step);sum[c]+=weight*if color&&Some(c)!=alpha{linear(v)*a}else{v};}
}
fn normalize_vector(v:&mut [f64;4]){
    let mut xyz=[2.0*v[0]-1.0,2.0*v[1]-1.0,2.0*v[2]-1.0];let len=xyz[0].hypot(xyz[1]).hypot(xyz[2]);
    if len>1.0e-12{for q in &mut xyz{*q/=len;}}else{xyz=[0.0,0.0,1.0];}
    for c in 0..3{v[c]=(xyz[c]+1.0)*0.5;}
}
fn filtered_values(mut sum:[f64;4],channels:usize,color:bool,normal:bool)->[f64;4]{
    if normal{normalize_vector(&mut sum);}
    if color{let alpha=alpha_index(color,channels);let a=alpha.map_or(1.0,|c|sum[c]);for c in 0..channels{if Some(c)!=alpha{sum[c]=if a>1.0e-12{(sum[c]/a).clamp(0.0,1.0)}else{0.0};}}}
    sum
}
fn write_values(p:&mut [u8],v:[f64;4],channels:usize,step:usize,color:bool){let alpha=alpha_index(color,channels);for c in 0..channels{put(p,c,step,if color&&Some(c)!=alpha{srgb(v[c].clamp(0.0,1.0))}else{v[c]});}}
fn morphology_pass(raw:&[u8],out:&mut [u8],w:u32,h:u32,channels:usize,step:usize,radius:u32,dilate:bool,vertical:bool,cancelled:&mut impl FnMut()->bool)->Result<(),String>{
    let (lines,count)=if vertical{(w,h)}else{(h,w)};let stride=channels*step;
    for line in 0..lines{if cancelled(){return Err("PT_CANCELLED".into());}for c in 0..channels{
        let at=|i:u32|{let (x,y)=if vertical{(line,i)}else{(i,line)};(y as usize*w as usize+x as usize)*stride};
        let mut q=std::collections::VecDeque::<(u32,f64)>::with_capacity((radius*2+1) as usize);let mut next=0u32;
        for i in 0..count{let lo=i.saturating_sub(radius);let hi=(i+radius).min(count-1);
            while q.front().is_some_and(|&(j,_)|j<lo){q.pop_front();}
            while next<=hi{let p=at(next);let v=get(&raw[p..p+stride],c,step);while q.back().is_some_and(|&(_,a)|if dilate{a<=v}else{a>=v}){q.pop_back();}q.push_back((next,v));next+=1;}
            let p=at(i);let &(_,value)=q.front().ok_or("RW_TX_EDIT_MORPHOLOGY_RANGE")?;put(&mut out[p..p+stride],c,step,value);
        }
    }}Ok(())
}
fn apply_samples(raw:&[u8],w:u32,h:u32,channels:usize,step:usize,op:&ImageOperation,color:bool,normal:bool,cancelled:&mut impl FnMut()->bool)->Result<(Vec<u8>,u32,u32),String>{
    let stride=channels*step;
    if normal&&!matches!(op,ImageOperation::Crop{..}|ImageOperation::Resize{..}|ImageOperation::Offset{..}|ImageOperation::FlipGreen|ImageOperation::NormalStrength{..}|ImageOperation::NormalizeNormal|ImageOperation::Rotate{..}|ImageOperation::RotateAngle{..}|ImageOperation::Rotate90|ImageOperation::FlipX|ImageOperation::FlipY){return Err("RW_TX_EDIT_NORMAL_OPERATION_UNSUPPORTED".into());}
    if (normal||matches!(op,ImageOperation::FlipGreen|ImageOperation::NormalStrength{..}|ImageOperation::NormalizeNormal))&&(!normal||channels<3){return Err("RW_TX_EDIT_NORMAL_REQUIRED".into());}
    let (ow,oh)=match *op{
        ImageOperation::Crop{x,y,width,height}=>{if x.checked_add(width).is_none_or(|v|v>w)||y.checked_add(height).is_none_or(|v|v>h){return Err("RW_TX_EDIT_CROP_BOUNDS".into());}(width,height)},
        ImageOperation::Resize{width,height,..}=>(width,height),
        ImageOperation::CanvasSize{width,height,anchor}=>{if anchor>8{return Err("RW_TX_EDIT_ANCHOR".into());}(width,height)},
        ImageOperation::Rotate90|ImageOperation::Rotate{degrees:90|-90}=>(h,w),ImageOperation::Rotate{degrees:180}=>(w,h),ImageOperation::Rotate{..}=>return Err("RW_TX_EDIT_ROTATE_ANGLE".into()),
        ImageOperation::RotateAngle{angle,..}=>{if !(-180.0..=180.0).contains(&angle){return Err("RW_TX_EDIT_ROTATE_ANGLE".into());}(w,h)},
        ImageOperation::Curves{y0,y1,y2,y3,y4}=>{if ![y0,y1,y2,y3,y4].iter().all(|v|(0.0..=1.0).contains(v)){return Err("RW_TX_EDIT_CURVE_RANGE".into());}(w,h)},
        ImageOperation::Exposure{ev}=>{if !color||!(-8.0..=8.0).contains(&ev){return Err("RW_TX_EDIT_EXPOSURE_RANGE".into());}(w,h)},
        ImageOperation::Saturation{amount}=>{if !color||channels<3||!(0.0..=2.0).contains(&amount){return Err("RW_TX_EDIT_SATURATION_RANGE".into());}(w,h)},
        ImageOperation::Morphology{radius,..}=>{if color||radius==0||radius>4{return Err("RW_TX_EDIT_MORPHOLOGY_RANGE".into());}(w,h)},
        ImageOperation::Offset{x,y}=>{if !(-4096..=4096).contains(&x)||!(-4096..=4096).contains(&y){return Err("RW_TX_EDIT_OFFSET_RANGE".into());}(w,h)},
        ImageOperation::Levels{black,white}=>{if !black.is_finite()||!white.is_finite()||black<0.0||white>1.0||white<=black{return Err("RW_TX_EDIT_LEVELS_RANGE".into());}(w,h)},
        ImageOperation::Gamma{gamma}=>{if !gamma.is_finite()||!(0.1..=10.0).contains(&gamma){return Err("RW_TX_EDIT_GAMMA_RANGE".into());}(w,h)},
        ImageOperation::BrightnessContrast{brightness,contrast}=>{if !(-1.0..=1.0).contains(&brightness)||!(0.0..=4.0).contains(&contrast){return Err("RW_TX_EDIT_ADJUST_RANGE".into());}(w,h)},
        ImageOperation::Threshold{threshold}=>{if color||!(0.0..=1.0).contains(&threshold){return Err("RW_TX_EDIT_THRESHOLD_DATA_REQUIRED".into());}(w,h)},
        ImageOperation::SeamBlend{radius}=>{if radius==0||radius>256||radius>w.min(h)/2{return Err("RW_TX_EDIT_SEAM_RADIUS".into());}(w,h)},
        ImageOperation::Sharpen{amount}=>{if !(0.0..=2.0).contains(&amount){return Err("RW_TX_EDIT_SHARPEN_RANGE".into());}(w,h)},
        ImageOperation::NormalStrength{strength}=>{if !strength.is_finite()||!(0.0..=4.0).contains(&strength){return Err("RW_TX_EDIT_NORMAL_RANGE".into());}(w,h)},_ =>(w,h)};
    extent(ow,oh)?;if matches!(op,ImageOperation::Resize{..})&&ow==w&&oh==h{return Ok((raw.to_vec(),w,h));}let n=ow as usize*oh as usize*stride;
    let mut out=Vec::new();out.try_reserve_exact(n).map_err(|_|"RW_TX_EDIT_MEMORY")?;out.resize(n,0);
    if let ImageOperation::Morphology{radius,dilate}=*op{let mut tmp=Vec::new();tmp.try_reserve_exact(n).map_err(|_|"RW_TX_EDIT_MEMORY")?;tmp.resize(n,0);morphology_pass(raw,&mut tmp,w,h,channels,step,radius,dilate,false,cancelled)?;morphology_pass(&tmp,&mut out,w,h,channels,step,radius,dilate,true,cancelled)?;return Ok((out,w,h));}
    let tonal_channels=alpha_index(color,channels).unwrap_or(channels);
    let taps=if matches!(op,ImageOperation::Resize{method:ResampleMethod::Filtered,..}){Some((axis_taps(w,ow),axis_taps(h,oh)))}else{None};
    let rotation=if let ImageOperation::RotateAngle{angle,method}=*op{if angle==0.0{return Ok((raw.to_vec(),w,h));}let (sin,cos)=angle.to_radians().sin_cos();Some((sin,cos,method))}else{None};
    let pixel=|x:u32,y:u32|{let at=(y as usize*w as usize+x as usize)*stride;&raw[at..at+stride]};
    for y in 0..oh{if cancelled(){return Err("PT_CANCELLED".into());}for x in 0..ow{
        let to=(y as usize*ow as usize+x as usize)*stride;let p=&mut out[to..to+stride];
        if let Some((xs,ys))=&taps{let mut sum=[0.0;4];for &(sy,wy) in &ys[y as usize]{for &(sx,wx) in &xs[x as usize]{accumulate(&mut sum,pixel(sx,sy),wx*wy,channels,step,color);}}write_values(p,filtered_values(sum,channels,color,normal),channels,step,color);continue;}
        if let Some((sin,cos,method))=rotation{
            let cx=(w as f64-1.0)*0.5;let cy=(h as f64-1.0)*0.5;
            let dx=x as f64-cx;let dy=y as f64-cy;
            let sx=cx+cos*dx+sin*dy;let sy=cy-sin*dx+cos*dy;
            let mut sum=[0.0;4];
            let mut tap=|ix:i32,iy:i32,weight:f64|{if ix>=0&&iy>=0&&ix<w as i32&&iy<h as i32{accumulate(&mut sum,pixel(ix as u32,iy as u32),weight,channels,step,color);}else if normal{sum[0]+=0.5*weight;sum[1]+=0.5*weight;sum[2]+=weight;}};
            if method==ResampleMethod::Nearest{tap(sx.round() as i32,sy.round() as i32,1.0);}else{let ix=sx.floor() as i32;let iy=sy.floor() as i32;let fx=sx-ix as f64;let fy=sy-iy as f64;for (a,wx) in [(ix,1.0-fx),(ix+1,fx)]{for (b,wy) in [(iy,1.0-fy),(iy+1,fy)]{tap(a,b,wx*wy);}}}
            let mut v=filtered_values(sum,channels,color,normal);if normal{let nx=2.0*v[0]-1.0;let ny=2.0*v[1]-1.0;v[0]=0.5+0.5*(cos*nx-sin*ny);v[1]=0.5+0.5*(sin*nx+cos*ny);}
            write_values(p,v,channels,step,color);continue;
        }
        let (sx,sy)=match *op{
            ImageOperation::Crop{x:cx,y:cy,..}=>(cx+x,cy+y),
            ImageOperation::Resize{..}=>(((2*x+1) as u64*w as u64/(2*ow) as u64) as u32,((2*y+1) as u64*h as u64/(2*oh) as u64) as u32),
            ImageOperation::Rotate90|ImageOperation::Rotate{degrees:90}=>(y,h-1-x),ImageOperation::Rotate{degrees:-90}=>(w-1-y,x),ImageOperation::Rotate{degrees:180}=>(w-1-x,h-1-y),
            ImageOperation::CanvasSize{anchor,..}=>{let dx=((ow as i32-w as i32)*(anchor%3) as i32).div_euclid(2);let dy=((oh as i32-h as i32)*(anchor/3) as i32).div_euclid(2);let sx=x as i32-dx;let sy=y as i32-dy;if sx<0||sy<0||sx>=w as i32||sy>=h as i32{continue;}(sx as u32,sy as u32)},
            ImageOperation::Offset{x:dx,y:dy}=>((x as i32-dx).rem_euclid(w as i32) as u32,(y as i32-dy).rem_euclid(h as i32) as u32),
            ImageOperation::FlipX=>(w-1-x,y),ImageOperation::FlipY=>(x,h-1-y),_=>(x,y)};
        p.copy_from_slice(pixel(sx,sy));
        // Image coordinates are U right / V down; canonical tangent normal follows
        // that basis, matching normal.fromHeight@1. No RGB-only normal rotation.
        if normal {let a=get(p,0,step);let b=get(p,1,step);let xy=match *op{
            ImageOperation::Rotate90|ImageOperation::Rotate{degrees:90}=>Some((1.0-b,a)),
            ImageOperation::Rotate{degrees:-90}=>Some((b,1.0-a)),ImageOperation::Rotate{degrees:180}=>Some((1.0-a,1.0-b)),
            ImageOperation::FlipX=>Some((1.0-a,b)),ImageOperation::FlipY=>Some((a,1.0-b)),_=>None};if let Some((a,b))=xy{put(p,0,step,a);put(p,1,step,b);}}
        match *op{
            ImageOperation::NormalizeNormal=>{let mut v=[get(p,0,step),get(p,1,step),get(p,2,step),1.0];normalize_vector(&mut v);for c in 0..3{put(p,c,step,v[c]);}},
            ImageOperation::SeamBlend{radius}=>{let ax=(1.0-x.min(w-1-x) as f64/radius as f64).max(0.0)*0.5;let ay=(1.0-y.min(h-1-y) as f64/radius as f64).max(0.0)*0.5;let mut sum=[0.0;4];for (sx,wx) in [(x,1.0-ax),(w-1-x,ax)]{for (sy,wy) in [(y,1.0-ay),(h-1-y,ay)]{accumulate(&mut sum,pixel(sx,sy),wx*wy,channels,step,color);}}write_values(p,filtered_values(sum,channels,color,false),channels,step,color);},
            ImageOperation::Curves{..}|ImageOperation::Exposure{..}|ImageOperation::Levels{..}|ImageOperation::Gamma{..}|ImageOperation::Invert|ImageOperation::BrightnessContrast{..}|ImageOperation::Threshold{..}=>for c in 0..tonal_channels{let v=get(p,c,step);let v=if color{linear(v)}else{v};let v=match *op{ImageOperation::Levels{black,white}=>((v-black)/(white-black)).clamp(0.0,1.0),ImageOperation::Gamma{gamma}=>v.powf(1.0/gamma),ImageOperation::Exposure{ev}=>(v*2.0f64.powf(ev)).clamp(0.0,1.0),ImageOperation::Curves{y0,y1,y2,y3,y4}=>tone_curve(v,[y0,y1,y2,y3,y4]),ImageOperation::BrightnessContrast{brightness,contrast}=>((v-0.5)*contrast+0.5+brightness).clamp(0.0,1.0),ImageOperation::Threshold{threshold}=>if v>=threshold{1.0}else{0.0},_=>1.0-v};put(p,c,step,if color{srgb(v)}else{v});},
            ImageOperation::Saturation{amount}=>{let rgb=[linear(get(p,0,step)),linear(get(p,1,step)),linear(get(p,2,step))];let l=0.2126*rgb[0]+0.7152*rgb[1]+0.0722*rgb[2];for c in 0..3{put(p,c,step,srgb((l+(rgb[c]-l)*amount).clamp(0.0,1.0)));}},
            ImageOperation::Blur|ImageOperation::Sharpen{..}=>{let mut sum=[0.0;4];for dy in -1i32..=1{for dx in -1i32..=1{let sx=(x as i32+dx).clamp(0,w as i32-1) as u32;let sy=(y as i32+dy).clamp(0,h as i32-1) as u32;let weight=(if dx==0{2.0}else{1.0})*(if dy==0{2.0}else{1.0})/16.0;accumulate(&mut sum,pixel(sx,sy),weight,channels,step,color);}}let mut v=filtered_values(sum,channels,color,false);if let ImageOperation::Sharpen{amount}=*op{for c in 0..channels{let src=get(p,c,step);if Some(c)==alpha_index(color,channels){v[c]=src;}else{let src=if color{linear(src)}else{src};v[c]=(src+amount*(src-v[c])).clamp(0.0,1.0);}}}write_values(p,v,channels,step,color);},
            ImageOperation::FlipGreen=>{let v=1.0-get(p,1,step);put(p,1,step,v);},
            ImageOperation::NormalStrength{strength}=>{let mut v=[(2.0*get(p,0,step)-1.0)*strength,(2.0*get(p,1,step)-1.0)*strength,2.0*get(p,2,step)-1.0];let len=v[0].hypot(v[1]).hypot(v[2]);if len>1.0e-12{for q in &mut v{*q/=len;}}else{v=[0.0,0.0,1.0];}for c in 0..3{put(p,c,step,(v[c]+1.0)*0.5);}},_=>{}
        }
    }}
    Ok((out,ow,oh))
}

#[cfg(test)]
mod tests{
    use super::*;
    fn png(w:u32,h:u32,ct:png::ColorType,bd:png::BitDepth,raw:&[u8])->Vec<u8>{let mut b=Vec::new();{let mut e=png::Encoder::new(&mut b,w,h);e.set_color(ct);e.set_depth(bd);let mut writer=e.write_header().unwrap();writer.write_image_data(raw).unwrap();writer.finish().unwrap();}b}
    fn raw(b:&[u8])->(u32,u32,Vec<u8>){let mut r=png::Decoder::new(Cursor::new(b)).read_info().unwrap();let mut b=vec![0;r.output_buffer_size().unwrap()];let f=r.next_frame(&mut b).unwrap();(f.width,f.height,b)}
    #[test]fn advanced_authoring_samples(){let src=png(3,1,png::ColorType::Grayscale,png::BitDepth::Sixteen,&[0,0,128,0,255,255]);let id=ImageOperation::Curves{y0:0.0,y1:0.25,y2:0.5,y3:0.75,y4:1.0};assert_eq!(raw(&edit_png(&src,&id,false,false,||false).unwrap()),raw(&src));let d=ImageOperation::Morphology{radius:1,dilate:true};assert_eq!(raw(&edit_png(&src,&d,false,false,||false).unwrap()).2,vec![128,0,255,255,255,255]);let a=ImageOperation::RotateAngle{angle:0.0,method:ResampleMethod::Filtered};assert_eq!(raw(&edit_png(&src,&a,false,false,||false).unwrap()),raw(&src));assert!(edit_png(&src,&ImageOperation::Exposure{ev:1.0},false,false,||false).is_err());}
    #[test]fn image_stack_matches_sequential_geometry_and_rejects_bad_crop(){let p=png(2,2,png::ColorType::Grayscale,png::BitDepth::Sixteen,&[0x01,0x02,0x03,0x04,0x05,0x06,0x07,0x08]);let ops=[ImageOperation::Rotate90,ImageOperation::Crop{x:1,y:0,width:1,height:2}];let r=edit_png_stack(&p,&ops,false,false,||false).unwrap();assert_eq!(raw(&r),(1,2,vec![0x01,0x02,0x03,0x04]));assert!(edit_png_stack(&p,&[],false,false,||false).is_err());assert!(edit_png_stack(&p,&[ImageOperation::Resize{width:1,height:1,method:ResampleMethod::Nearest},ImageOperation::Crop{x:1,y:0,width:1,height:1}],false,false,||false).is_err());}
    #[test]fn edit_preserves_16bit_samples_and_geometry(){let p=png(2,2,png::ColorType::Grayscale,png::BitDepth::Sixteen,&[0x01,0x02,0x03,0x04,0x05,0x06,0x07,0x08]);let r=edit_png(&p,&ImageOperation::Rotate90,false,false,||false).unwrap();assert_eq!(raw(&r),(2,2,vec![0x05,0x06,0x01,0x02,0x07,0x08,0x03,0x04]));let r=edit_png(&p,&ImageOperation::Crop{x:1,y:0,width:1,height:2},false,false,||false).unwrap();assert_eq!(raw(&r),(1,2,vec![0x03,0x04,0x07,0x08]));assert!(edit_png(&p,&ImageOperation::Crop{x:1,y:1,width:2,height:2},false,false,||false).is_err());}
    #[test]fn rotate_and_filter_exact_semantics(){let p=png(3,2,png::ColorType::Grayscale,png::BitDepth::Eight,&[1,2,3,4,5,6]);for (degrees,expected) in [(90,(2,3,vec![4,1,5,2,6,3])),(-90,(2,3,vec![3,6,2,5,1,4])),(180,(3,2,vec![6,5,4,3,2,1]))]{assert_eq!(raw(&edit_png(&p,&ImageOperation::Rotate{degrees},false,false,||false).unwrap()),expected);}let p=png(2,1,png::ColorType::Rgb,png::BitDepth::Eight,&[0,0,0,255,255,255]);let op=ImageOperation::Resize{width:1,height:1,method:ResampleMethod::Filtered};assert_eq!(raw(&edit_png(&p,&op,true,false,||false).unwrap()).2,vec![188,188,188]);assert_eq!(raw(&edit_png(&p,&op,false,false,||false).unwrap()).2,vec![128,128,128]);}
    #[test]fn image_edit_color_alpha_and_normal_policy(){let p=png(1,1,png::ColorType::Rgba,png::BitDepth::Eight,&[0,255,0,42]);let r=edit_png(&p,&ImageOperation::Invert,true,false,||false).unwrap();assert_eq!(raw(&r).2,vec![255,0,255,42]);assert_eq!(raw(&edit_png(&p,&ImageOperation::Rotate90,false,true,||false).unwrap()).2,vec![0,0,0,42]);let r=edit_png(&p,&ImageOperation::FlipGreen,false,true,||false).unwrap();assert_eq!(raw(&r).2,vec![0,0,0,42]);assert!(edit_png(&p,&ImageOperation::Gamma{gamma:0.0},false,false,||false).is_err());}
}

/// Technical operations produce new images; never replace the semantic of the source.
#[derive(Debug,Clone,Copy,Serialize,Deserialize)]
#[serde(tag="kind",rename_all="camelCase",deny_unknown_fields)]
pub enum DerivedImageOperation { CombineNormals, Extract, Pack { #[serde(default)] alpha:bool }, HeightNormal { strength:f64, wrap:bool, #[serde(rename="flipY")] flip_y:bool } }
/// Input channel refers to stored samples, not browser RGBA or implicit luminance.
pub struct DerivedLane<'a>{pub png:Option<&'a [u8]>,pub channel:u8,pub constant:f64}
pub fn derive_image_png(width:u32,height:u32,op:DerivedImageOperation,lanes:&[DerivedLane<'_>],mut cancelled:impl FnMut()->bool)->Result<Vec<u8>,String>{
    extent(width,height)?;let count=match op{DerivedImageOperation::Pack{alpha}=>if alpha{4}else{3}, DerivedImageOperation::CombineNormals=>2, _=>1};
    if lanes.len()!=count{return Err("RW_TX_DERIVE_LANES".into());}
    let mut decoded=Vec::new();let mut step=1usize;let mut total=0usize;
    for lane in lanes{if let Some(bytes)=lane.png{let s=process_png(bytes,&[],false,false,&mut cancelled)?;if s.width!=width||s.height!=height{return Err("RW_TX_DERIVE_EXTENT_MISMATCH".into());}
        let c=lane.channel as usize;if matches!(op,DerivedImageOperation::CombineNormals)&&(c!=0||s.channels<3){return Err("RW_TX_DERIVE_NORMAL_RGB_REQUIRED".into());}if c>=s.channels {return Err("RW_TX_DERIVE_CHANNEL".into());}
        step=step.max(s.step);total=total.checked_add(s.raw.len()).ok_or("RW_TX_EDIT_MEMORY")?;if total>384*1024*1024{return Err("RW_TX_EDIT_MEMORY".into());}decoded.push(Some(s));
    }else{if !lane.constant.is_finite()||!(0.0..=1.0).contains(&lane.constant){return Err("RW_TX_DERIVE_CONSTANT".into());}decoded.push(None);}}
    if !matches!(op,DerivedImageOperation::Pack{..})&&decoded.iter().any(|s|s.is_none()){return Err("RW_TX_DERIVE_SOURCE_REQUIRED".into());}
    if let DerivedImageOperation::HeightNormal{strength,..}=op{if !strength.is_finite()||!(0.0..=64.0).contains(&strength){return Err("RW_TX_DERIVE_STRENGTH".into());}}
    let out_channels=match op{DerivedImageOperation::Extract=>1,DerivedImageOperation::Pack{alpha:true}=>4,_=>3};let stride=out_channels*step;
    let mut raw=Vec::new();let len=width as usize*height as usize*stride;raw.try_reserve_exact(len).map_err(|_|"RW_TX_EDIT_MEMORY")?;raw.resize(len,0);
    let sample=|i:usize,x:u32,y:u32|{if let Some(s)=&decoded[i]{let at=(y as usize*width as usize+x as usize)*s.channels*s.step;get(&s.raw[at..at+s.channels*s.step],lanes[i].channel as usize,s.step)}else{lanes[i].constant}};
    for y in 0..height{if cancelled(){return Err("PT_CANCELLED".into());}for x in 0..width{let at=(y as usize*width as usize+x as usize)*stride;let p=&mut raw[at..at+stride];match op{
        DerivedImageOperation::CombineNormals=>{let mut n=[[0.0;3];2];for i in 0..2{let s=decoded[i].as_ref().ok_or("RW_TX_DERIVE_SOURCE_REQUIRED")?;let at=(y as usize*width as usize+x as usize)*s.channels*s.step;let p=&s.raw[at..at+s.channels*s.step];let mut v=[get(p,0,s.step),get(p,1,s.step),get(p,2,s.step),1.0];normalize_vector(&mut v);for c in 0..3{n[i][c]=2.0*v[c]-1.0;}}
            let mut v=[0.5+0.5*(n[0][0]+n[1][0]),0.5+0.5*(n[0][1]+n[1][1]),0.5+0.5*n[0][2]*n[1][2],1.0];normalize_vector(&mut v);for c in 0..3{put(p,c,step,v[c]);}},
        DerivedImageOperation::HeightNormal{strength,wrap,flip_y}=>{let boundary=|v:i32,n:u32|if wrap{v.rem_euclid(n as i32) as u32}else{v.clamp(0,n as i32-1) as u32};let dx=(sample(0,boundary(x as i32+1,width),y)-sample(0,boundary(x as i32-1,width),y))*strength*0.5;let dy=(sample(0,x,boundary(y as i32+1,height))-sample(0,x,boundary(y as i32-1,height)))*strength*0.5;let n=dx.hypot(dy).hypot(1.0);put(p,0,step,0.5-0.5*dx/n);put(p,1,step,0.5+if flip_y{0.5*dy/n}else{-0.5*dy/n});put(p,2,step,0.5+0.5/n);},
        _=>for i in 0..out_channels{put(p,i,step,sample(i,x,y));}
    }}}
    if cancelled(){return Err("PT_CANCELLED".into());}crate::encode_import_samples(width,height,out_channels as u32,(step*8) as u32,&raw)
}
#[cfg(test)]mod technical_tests{use super::*;
#[test]fn derived_and_normal_geometry(){let src=crate::encode_import_samples(2,1,1,16,&[0,0,255,255]).unwrap();let lanes=[DerivedLane{png:Some(&src),channel:0,constant:0.0}];let out=derive_image_png(2,1,DerivedImageOperation::HeightNormal{strength:2.0,wrap:false,flip_y:false},&lanes,||false).unwrap();let s=process_png(&out,&[],false,true,||false).unwrap();assert_eq!(s.channels,3);assert_eq!(s.step,2);assert!(get(&s.raw,0,2)<0.5);let packed=derive_image_png(2,1,DerivedImageOperation::Pack{alpha:false},&[DerivedLane{png:None,channel:0,constant:1.0},DerivedLane{png:Some(&src),channel:0,constant:0.0},DerivedLane{png:None,channel:0,constant:0.0}],||false).unwrap();let s=process_png(&packed,&[],false,false,||false).unwrap();assert_eq!(s.raw,vec![255,255,0,0,0,0,255,255,255,255,0,0]);}
#[test]fn combine_normals_uses_two_rgb_sources(){let a=crate::encode_import_samples(1,1,3,16,&[128,0,128,0,255,255]).unwrap();let b=crate::encode_import_samples(1,1,3,16,&[192,0,128,0,238,216]).unwrap();let lanes=[DerivedLane{png:Some(&a),channel:0,constant:0.0},DerivedLane{png:Some(&b),channel:0,constant:0.0}];let out=derive_image_png(1,1,DerivedImageOperation::CombineNormals,&lanes,||false).unwrap();let s=process_png(&out,&[],false,true,||false).unwrap();assert_eq!((s.channels,s.step),(3,2));assert!((get(&s.raw,0,2)-get(&[192,0],0,2)).abs()<0.001);assert!(derive_image_png(1,1,DerivedImageOperation::CombineNormals,&lanes[..1],||false).is_err());}
#[test]fn seam_edges_match(){let src=crate::encode_import_samples(4,4,1,8,&[0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15]).unwrap();let png=edit_png(&src,&ImageOperation::SeamBlend{radius:2},false,false,||false).unwrap();let s=process_png(&png,&[],false,false,||false).unwrap();for i in 0..4{assert_eq!(s.raw[i*4],s.raw[i*4+3]);assert_eq!(s.raw[i],s.raw[12+i]);}}
}

/// Compare canonical stored source samples with decoded committed mip0.
/// Scalar uses selected channel; RGB compares sRGB code values; normals compare
/// normalized source vectors in encoded XYZ. Alpha excluded for RGB/normal.
pub fn image_mip0_difference(source:&[u8],compiled:&[u8],lane:&str,normal:bool,mut cancelled:impl FnMut()->bool)->Result<Vec<u8>,String>{
    let a=process_png(source,&[],false,false,&mut cancelled)?;let b=process_png(compiled,&[],false,false,&mut cancelled)?;
    if a.width!=b.width||a.height!=b.height||b.step!=1{return Err("RW_TX_DIFF_LAYOUT".into());}
    let rgb=lane=="rgb";let c=if rgb{3}else{1};if b.channels<c||normal&&(!rgb||a.channels<3){return Err("RW_TX_DIFF_CHANNELS".into());}
    let selected=match lane{"r"=>0,"g" if a.channels>=3=>1,"b" if a.channels>=3=>2,"a" if a.channels==2||a.channels==4=>a.channels-1,"rgb"=>0,_=>return Err("RW_TX_DIFF_CHANNELS".into())};
    let mut out=vec![0u8;a.width as usize*a.height as usize*c];let astride=a.channels*a.step;let bstride=b.channels*b.step;
    for (i,p) in out.chunks_exact_mut(c).enumerate(){if i%a.width as usize==0&&cancelled(){return Err("PT_CANCELLED".into());}let ap=&a.raw[i*astride..(i+1)*astride];let bp=&b.raw[i*bstride..(i+1)*bstride];let mut av=[0.0;4];
        if rgb{for j in 0..3{av[j]=get(ap,if a.channels<3{0}else{j},a.step);}if normal{normalize_vector(&mut av);}}else{av[0]=get(ap,selected,a.step);}
        for j in 0..c{put(p,j,1,((av[j]-get(bp,j,b.step)).abs()*8.0).min(1.0));}}
    crate::encode_import_samples(a.width,a.height,c as u32,8,&out)
}
#[cfg(test)]
#[test]
fn bounded_preview_keeps_exact_pixel_coordinates(){let source=crate::encode_import_samples(4,2,1,8,&[0,0,255,255,0,0,255,255]).unwrap();let ops=[ImageOperation::Crop{x:2,y:0,width:2,height:2}];let p=preview_png_stack(&source,&ops,false,false,1,||false).unwrap();let s=process_png(&p,&[],false,false,||false).unwrap();assert_eq!((s.width,s.height,s.raw),(1,1,vec![255]));assert!(preview_png_stack(&source,&ops,false,false,0,||false).is_err());}
