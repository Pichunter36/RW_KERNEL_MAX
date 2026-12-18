use rw_kernel_gpu::typed_texture::*;
use rw_material_contracts::prepared::{PreparedImage,PreparedMip,TextureInterpretation};
use std::sync::Arc;
fn image(interpretation:TextureInterpretation,p:[f32;4])->PreparedImage {
    PreparedImage{identity:"ab".repeat(32),interpretation,levels:vec![PreparedMip{width:1,height:1,pixels:Arc::new(vec![p])}]}
}
fn encode(src:&PreparedImage,format:TextureFormat,encoding:SampleEncoding,scalar_channel:u8)->TextureResult<TypedImage>{
    compile_typed_image(src,EncodeRequest{format,encoding,scalar_channel},4096,4096)
}
#[test]
fn tx1a_layout_carrier_and_limits(){
    assert_eq!(std::mem::size_of::<TextureHeader>(),72);
    assert_eq!(std::mem::size_of::<MipLayout>(),40);
    assert_eq!(std::mem::offset_of!(TextureHeader,payload_bytes),32);
    assert_eq!(std::mem::offset_of!(TextureHeader,source_identity),40);
    assert_eq!(std::mem::offset_of!(MipLayout,offset),16);
    assert_eq!(std::mem::offset_of!(MipLayout,row_bytes),24);
    assert_eq!(std::mem::offset_of!(MipLayout,byte_count),32);
    let f=TextureFormat::R8Unorm;
    let l=plan_layout(f,7,3,25,1792).unwrap();
    assert_eq!((l.mips.len(),l.tight_bytes,l.copy_bytes),(3,25,1792));
    assert_eq!((l.mips[1].width,l.mips[1].height,l.mips[1].offset),(3,1,21));
    assert_eq!((l.copy[0].row_pitch,l.copy[1].offset,l.copy[2].offset),(256,1024,1536));
    assert!(plan_layout(f,7,3,24,1792).is_err());assert!(plan_layout(f,7,3,25,1791).is_err());
    assert!(plan_layout(f,0,3,u64::MAX,u64::MAX).is_err());assert!(plan_layout(f,16385,3,u64::MAX,u64::MAX).is_err());
    for id in 1..=10 {
        let f=TextureFormat::from_raw(id).unwrap();
        let l=plan_layout(f,4096,4096,u64::MAX,u64::MAX).unwrap();
        assert_eq!(l.tight_bytes,22_369_621*u64::from(f.bytes_per_texel().unwrap()));
        assert_eq!(l.mips.len(),13);
        let l=plan_layout(f,1,16384,u64::MAX,u64::MAX).unwrap();
        assert_eq!(l.mips.len(),15);assert_eq!(l.tight_bytes,32767*u64::from(f.bytes_per_texel().unwrap()));
        for enc in 0..=32 {
            let h=TextureHeader{version:CARRIER_VERSION,struct_size:72,format:id,encoding:enc,width:1,height:16384,mip_count:15,reserved:0,payload_bytes:l.tight_bytes,source_identity:[0;32]};
            let admitted=SampleEncoding::from_raw(enc).map(|e|f.accepts(e)).unwrap_or(false);
            assert_eq!(validate_carrier(&h,&l.mips,l.tight_bytes,u64::MAX,u64::MAX).is_ok(),admitted);
        }
    }
    assert!(plan_layout(TextureFormat::Rgba32Float,16384,16384,u64::MAX,u64::MAX).unwrap().tight_bytes>u32::MAX as u64);
}
#[test]
fn tx1a_typed_encoding_golden(){
    use SampleEncoding::*;use TextureFormat::*;
    let data=image(TextureInterpretation::Data,[0.0,0.5,1.0,0.25]);
    let color=image(TextureInterpretation::LinearColor,[0.0,0.5,1.0,0.25]);
    assert_eq!(encode(&data,R8Unorm,ScalarData,1).unwrap().payload,vec![128]);
    assert_eq!(encode(&data,Rg8Unorm,RgData,0).unwrap().payload,vec![0,128]);
    assert_eq!(encode(&data,Rgba8Unorm,RgbaData,0).unwrap().payload,vec![0,128,255,64]);
    assert_eq!(encode(&color,Rgba8Srgb,SrgbColor,0).unwrap().payload,vec![0,188,255,64]);
    assert_eq!(encode(&data,R16Unorm,ScalarData,1).unwrap().payload,vec![0,128]);
    assert_eq!(encode(&data,Rg16Unorm,RgData,0).unwrap().payload,vec![0,0,0,128]);
    assert_eq!(encode(&data,R16Float,ScalarData,1).unwrap().payload,vec![0,0x38]);
    assert_eq!(encode(&data,R32Float,ScalarData,1).unwrap().payload,0.5f32.to_le_bytes().to_vec());
    assert_eq!(encode(&color,Rgba16Float,LinearColor,0).unwrap().payload,vec![0,0,0,0x38,0,0x3c,0,0x34]);
    assert_eq!(encode(&data,Rgba32Float,RgbaData,0).unwrap().payload,[0f32,0.5,1.0,0.25].iter().flat_map(|v|v.to_le_bytes()).collect::<Vec<_>>());
    assert_eq!(encode(&data,Rgba8Unorm,NormalXyzUnorm,0).unwrap().header.source_identity,[0xab;32]);
    for (value,expected) in [(2f32.powi(-24),1u16),(2f32.powi(-25),0),(3.0*2f32.powi(-25),2),(0.5+2f32.powi(-12),0x3800)] {
        let s=image(TextureInterpretation::Data,[value,0.0,0.0,1.0]);
        assert_eq!(encode(&s,R16Float,ScalarData,0).unwrap().payload,expected.to_le_bytes().to_vec());
    }
}
#[test]
fn tx1a_reject_invalid_inputs_and_layout(){
    use SampleEncoding::*;use TextureFormat::*;
    let mut data=image(TextureInterpretation::Data,[0.0,0.5,1.0,1.0]);
    assert!(encode(&data,Rgba8Srgb,SrgbColor,0).is_err());
    assert!(encode(&data,Rgba8Unorm,ScalarData,0).is_err());
    assert!(encode(&data,R8Unorm,ScalarData,4).is_err());
    assert!(encode(&data,Rg8Unorm,RgData,1).is_err());
    let out=encode(&data,R8Unorm,ScalarData,1).unwrap();
    let mut bad=out.header;bad.reserved=1;
    assert!(validate_carrier(&bad,&out.mips,1,4096,4096).is_err());
    let mut mips=out.mips.clone();mips[0].offset=1;
    assert!(validate_carrier(&out.header,&mips,1,4096,4096).is_err());
    assert!(validate_carrier(&out.header,&out.mips,0,4096,4096).is_err());
    data.identity="invalid".into();assert!(encode(&data,R8Unorm,ScalarData,1).is_err());
    data.identity="ab".repeat(32);data.levels[0].width=2;assert!(encode(&data,R8Unorm,ScalarData,1).is_err());
    data.levels[0].width=1;data.levels[0].pixels=Arc::new(vec![[0.0,f32::NAN,0.0,1.0]]);
    assert!(encode(&data,R8Unorm,ScalarData,1).is_err());
    data.levels[0].pixels=Arc::new(vec![[0.0,1.01,0.0,1.0]]);assert!(encode(&data,R8Unorm,ScalarData,1).is_err());
}

#[test]
fn tx2a_semantic_mips_to_typed_payload(){
    use rw_material_system::semantic_mips::{compile_semantic_mips,MipPolicy,MipBudget};
    use SampleEncoding::*;use TextureFormat::*;
    let src=PreparedImage{identity:"ab".repeat(32),interpretation:TextureInterpretation::LinearColor,levels:vec![PreparedMip{width:2,height:1,pixels:Arc::new(vec![[0.0,0.0,0.0,1.0],[1.0,1.0,1.0,1.0]])}]};
    let budget=MipBudget{max_pixel_bytes:4096,max_sample_visits:100};
    let chain=compile_semantic_mips(&src,MipPolicy::LinearColor,budget,||false).unwrap();
    let encoded=encode(&chain.image,Rgba8Srgb,SrgbColor,0).unwrap();
    assert_eq!(encoded.payload,vec![0,0,0,255,255,255,255,255,188,188,188,255]);
    let normal=PreparedImage{identity:"ab".repeat(32),interpretation:TextureInterpretation::Data,levels:vec![PreparedMip{width:2,height:1,pixels:Arc::new(vec![[1.0,0.5,0.5,1.0],[0.0,0.5,0.5,1.0]])}]};
    let chain=compile_semantic_mips(&normal,MipPolicy::NormalXyz,budget,||false).unwrap();
    let encoded=encode(&chain.image,Rgba8Unorm,NormalXyzUnorm,0).unwrap();
    assert_eq!(&encoded.payload[8..],&[128,128,255,255]);
}

#[test]
fn tx2b_typed_xy_and_conservative_bounds(){
    use rw_material_system::semantic_mips::{compile_semantic_mips,MipPolicy,MipBudget};
    use SampleEncoding::*;use TextureFormat::*;
    let budget=MipBudget{max_pixel_bytes:4096,max_sample_visits:100};
    let src=image(TextureInterpretation::Data,[0.5,0.5,1.0,1.0]);
    let c=compile_semantic_mips(&src,MipPolicy::NormalXyPositiveZ,budget,||false).unwrap();
    assert_eq!(encode(&c.image,Rg8Unorm,NormalXyUnorm,0).unwrap().payload,vec![128,128]);
    assert_eq!(encode(&c.image,Rg16Unorm,NormalXyUnorm,0).unwrap().payload,vec![0,128,0,128]);
    let neg=image(TextureInterpretation::Data,[0.5,0.5,0.0,1.0]);
    assert!(encode(&neg,Rg8Unorm,NormalXyUnorm,0).is_err());
    assert!(encode(&image(TextureInterpretation::Data,[0.5;4]),Rg8Unorm,NormalXyUnorm,0).is_err());
    let height=image(TextureInterpretation::Data,[0.5,0.1,0.7,0.3]);
    let bounds=compile_semantic_mips(&height,MipPolicy::HeightBounds{min_mm:-1.0,max_mm:1.0},budget,||false).unwrap();
    assert_eq!(encode(&bounds.image,Rg16Unorm,HeightBoundsRgUnorm,0).unwrap().payload,vec![255,127,0,128]);
    assert!(encode(&bounds.image,Rg8Unorm,HeightBoundsRgUnorm,0).is_err());
    assert!(encode(&image(TextureInterpretation::Data,[0.8,0.2,0.0,1.0]),Rg16Unorm,HeightBoundsRgUnorm,0).is_err());
}

#[test]
fn tx3a_bc_golden_and_quality() {
    use TextureFormat::*;
    use SampleEncoding::*;
    assert_eq!(encode_bc4_block(&[137;16]),[137,137,0,0,0,0,0,0]);
    // Independent wire fixture: consecutive 3-bit indices 0..7 repeated.
    let wire=[210,0,0x88,0xc6,0xfa,0x88,0xc6,0xfa];
    let decoded=decode_bc4_block(&wire);
    let expected=[210.0,0.0,180.0,150.0,120.0,90.0,60.0,30.0];
    for i in 0..16 { assert!((decoded[i]-expected[i%8]/255.0).abs()<1e-6); }
    let wire=[0,200,0x88,0xc6,0xfa,0x88,0xc6,0xfa];
    let expected=[0.0,200.0,40.0,80.0,120.0,160.0,0.0,255.0];
    for (i,v) in decode_bc4_block(&wire).iter().enumerate(){assert!((*v-expected[i%8]/255.0).abs()<1e-6);}
    let v=std::array::from_fn(|i|(i*17) as u8);
    let b=encode_bc4_block(&v);
    assert_eq!(b,encode_bc4_block(&v));
    for (i,x) in decode_bc4_block(&b).iter().enumerate(){assert!((*x-f32::from(v[i])/255.0).abs()<=0.08);}
    let both=encode_bc5_block(&v,&[51;16]);
    assert_eq!(&both[..8],&b);
    assert_eq!(&both[8..],&[51,51,0,0,0,0,0,0]);
    for xy in decode_bc5_block(&both){assert!((xy[1]-0.2).abs()<1e-6);}
    assert!(Bc4Unorm.accepts(ScalarData));assert!(Bc5Unorm.accepts(NormalXyUnorm));
    assert!(!Bc5Unorm.accepts(HeightBoundsRgUnorm));assert!(Bc4Unorm.bytes_per_texel().is_none());
    assert!(plan_layout(Bc4Unorm,7,4,u64::MAX,u64::MAX).is_err());
    let l=plan_layout(Bc5Unorm,12,8,u64::MAX,u64::MAX).unwrap();
    assert_eq!(l.mips.iter().map(|m|(m.width,m.height,m.row_count,m.row_bytes,m.offset)).collect::<Vec<_>>(),vec![(12,8,2,48,0),(6,4,1,32,96),(3,2,1,16,128),(1,1,1,16,144)]);
    assert_eq!(l.tight_bytes,160);
    assert_eq!(plan_layout(Bc4Unorm,4096,4096,u64::MAX,u64::MAX).unwrap().tight_bytes,11_184_824);
}

#[test]
fn tx3a_bc_full_chain_and_cancellation() {
    use TextureFormat::*;use SampleEncoding::*;
    let p=[0.5,0.5,1.0,1.0];
    let levels=[(12,8),(6,4),(3,2),(1,1)].iter().map(|&(width,height)|PreparedMip{width,height,pixels:Arc::new(vec![p;(width*height) as usize])}).collect();
    let src=PreparedImage{identity:"ac".repeat(32),interpretation:TextureInterpretation::Data,levels};
    let raw=encode(&src,Rg8Unorm,NormalXyUnorm,0).unwrap();
    let budget=BlockBudget{max_tight:160,max_copy:4096,max_channel_blocks:20};
    let result=compile_bc45(&raw,Bc5Unorm,budget,||false).unwrap();
    assert_eq!(result.image.payload.len(),160);assert_eq!(result.channel_blocks,20);
    assert_eq!(result.image.header.source_identity,raw.header.source_identity);
    assert_eq!(result.quality.len(),4);assert_eq!(result.quality[2].texels,6);
    for q in &result.quality {assert!(q.max_abs[0]<1e-6);assert!(q.normal_max_degrees.unwrap()<1e-4);}
    for b in result.image.payload.chunks_exact(16){assert_eq!(b,&[128,128,0,0,0,0,0,0,128,128,0,0,0,0,0,0]);}
    assert_eq!(compile_bc45(&raw,Bc5Unorm,BlockBudget{max_channel_blocks:19,..budget},||false).unwrap_err(),"RW_TX_BC_WORK_BUDGET_EXCEEDED");
    assert!(compile_bc45(&raw,Bc5Unorm,BlockBudget{max_tight:159,..budget},||false).is_err());
    let mut calls=0;
    assert_eq!(compile_bc45(&raw,Bc5Unorm,budget,||{calls+=1;calls==3}).unwrap_err(),"RW_TX_CANCELLED");
    let mut corrupt=raw.clone();corrupt.payload.pop();assert!(compile_bc45(&corrupt,Bc5Unorm,budget,||false).is_err());
    assert!(compile_bc45(&raw,Bc4Unorm,budget,||false).is_err());
    assert!(encode(&src,Bc5Unorm,NormalXyUnorm,0).is_err());
    let raw=encode(&src,R8Unorm,ScalarData,0).unwrap();
    let bc=compile_bc45(&raw,Bc4Unorm,budget,||false).unwrap();
    assert_eq!(bc.image.payload.len(),80);assert!(bc.quality.iter().all(|q|q.normal_mean_degrees.is_none()));
}

#[test]
fn tx3b1_bc7_independent_wire_and_encoder(){
    assert_eq!(decode_bc7_mode6(&[0x40,0x05,0x9e,0x42,0xd6,0x7a,0x00,0x7f,0x11,0x32,0x54,0x76,0x98,0xba,0xdc,0xfe]).unwrap(),[[20,40,180,0],[34,50,173,16],[51,63,163,36],[65,73,156,52],[79,83,148,68],[93,93,141,84],[110,105,132,104],[124,115,124,120],[137,126,117,135],[151,136,109,151],[168,148,100,171],[182,158,93,187],[196,168,85,203],[210,178,78,219],[227,191,68,239],[241,201,61,255]]);
    assert_eq!(decode_bc7_mode6(&[0xc0,0x3f,0xe0,0xf7,0x00,0xf8,0xff,0xff,0xff,0xe0,0xd1,0xc2,0xb3,0xa4,0x95,0x86]).unwrap(),[[136,82,119,255],[1,31,253,255],[255,127,1,255],[17,37,237,255],[239,121,17,255],[37,45,218,255],[219,114,36,255],[53,51,202,255],[203,108,52,255],[68,57,186,255],[188,102,68,255],[84,63,170,255],[172,96,84,255],[104,70,151,255],[152,88,103,255],[120,76,135,255]]);
    assert!(decode_bc7_mode6(&[0;16]).is_err());
    assert!(decode_bc7_mode6(&[1;16]).is_err());
    for alpha in [0,255] {
        for v in 0..=255u8 {
            let input=[[v,255-v,v/2,alpha];16];
            let wire=encode_bc7_mode6(&input);
            assert_eq!(wire[0]&127,64);
            assert_eq!(wire,encode_bc7_mode6(&input));
            for p in decode_bc7_mode6(&wire).unwrap(){assert_eq!(p[3],alpha);for c in 0..3 {assert!(p[c].abs_diff(input[0][c])<=1);}}
        }
    }
    // Independent mode-6 wire golden for descending exact opaque palette.
    // The first endpoint candidate requires anchor inversion (index 15 -> 0).
    let ramp=[255,239,219,203,188,172,152,136,120,104,84,68,53,37,17,1];
    let descending:[[u8;4];16]=std::array::from_fn(|i|[ramp[i],ramp[i],ramp[i],255]);
    assert_eq!(encode_bc7_mode6(&descending),[0xc0,0x3f,0xe0,0x0f,0xf8,0x03,0xfe,0xff,0x11,0x32,0x54,0x76,0x98,0xba,0xdc,0xfe]);
    let gradient:[[u8;4];16]=std::array::from_fn(|i|{let v=(255-i*17) as u8;[v,v,v,255]});
    let wire=encode_bc7_mode6(&gradient);
    let decoded=decode_bc7_mode6(&wire).unwrap();
    for i in 0..16 {assert_eq!(decoded[i][3],255);assert!(decoded[i][0].abs_diff(gradient[i][0])<=10);}
    assert!(decoded[0][0]>decoded[15][0]);
}
#[test]
fn tx3b1_bc7_full_chain_and_fail_closed(){
    use TextureFormat::*;use SampleEncoding::*;
    let levels=[(12,8),(6,4),(3,2),(1,1)].iter().map(|&(width,height)|PreparedMip{width,height,pixels:Arc::new(vec![[0.5,0.25,0.75,1.0];(width*height) as usize])}).collect();
    let src=PreparedImage{identity:"ad".repeat(32),interpretation:TextureInterpretation::LinearColor,levels};
    for (format,target,encoding) in [(Rgba8Srgb,Bc7Srgb,SrgbColor),(Rgba8Unorm,Bc7Unorm,LinearColor)]{
        let raw=encode(&src,format,encoding,0).unwrap();
        let budget=Bc7Budget{max_tight:160,max_copy:4096,max_blocks:10};
        let out=compile_bc7_reference(&raw,target,budget,||false).unwrap();
        assert_eq!(out.blocks,10);assert_eq!(out.image.payload.len(),160);assert_eq!(out.quality.len(),4);
        assert_eq!(out.image.header.source_identity,raw.header.source_identity);
        assert_eq!(out.image.header.encoding,raw.header.encoding);
        assert_eq!(out.quality[2].texels,6);
        for q in &out.quality{assert_eq!(q.max_abs[3],0.0);assert!(q.max_abs.iter().all(|x|*x<=1.0/255.0));}
        assert_eq!(compile_bc7_reference(&raw,target,Bc7Budget{max_blocks:9,..budget},||false).unwrap_err(),"RW_TX_BC7_WORK_BUDGET_EXCEEDED");
        assert!(compile_bc7_reference(&raw,target,Bc7Budget{max_tight:159,..budget},||false).is_err());
        let mut calls=0;assert_eq!(compile_bc7_reference(&raw,target,budget,||{calls+=1;calls==3}).unwrap_err(),"RW_TX_CANCELLED");
        let mut bad=raw.clone();bad.payload.pop();assert!(compile_bc7_reference(&bad,target,budget,||false).is_err());
        assert!(compile_bc7_reference(&raw,if target==Bc7Srgb{Bc7Unorm}else{Bc7Srgb},budget,||false).is_err());
    }
    assert!(plan_layout(Bc7Srgb,7,4,u64::MAX,u64::MAX).is_err());
    assert_eq!(plan_layout(Bc7Srgb,4096,4096,u64::MAX,u64::MAX).unwrap().tight_bytes,22_369_648);
    assert!(!Bc7Unorm.accepts(NormalXyUnorm));assert!(!Bc7Unorm.accepts(NormalXyzUnorm));
}
