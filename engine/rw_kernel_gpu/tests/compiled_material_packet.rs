use rw_kernel_gpu::{compiled_material_packet::*,compiled_texture::*,compiled_texture_ffi::NativeStageBudget,typed_texture::*};
use rw_material_contracts::prepared::{PreparedImage,PreparedMip,TextureInterpretation};
use std::sync::Arc;
const B:ArtifactBudget=ArtifactBudget{max_tight:8<<20,max_copy:8<<20};
const P:PacketBudget=PacketBudget{image:NativeStageBudget{carrier:B,max_texture_allocation:8<<20,max_upload_allocation:8<<20},max_total_tight:16<<20,max_total_copy:16<<20};
fn artifact(slot:usize)->CompiledTextureArtifact{artifact_with_id(slot,1)}
fn artifact_with_id(slot:usize,id:u8)->CompiledTextureArtifact{
    let (format,encoding,mip,interpretation,pixel)=match slot{
        0|5=>(TextureFormat::Rgba8Srgb,SampleEncoding::SrgbColor,MipRecipe::LinearColor,TextureInterpretation::LinearColor,[0.25,0.5,0.75,1.0]),
        4=>(TextureFormat::Rgba8Unorm,SampleEncoding::NormalXyzUnorm,MipRecipe::NormalXyz,TextureInterpretation::Data,[0.5,0.5,1.0,1.0]),
        _=>(TextureFormat::R8Unorm,SampleEncoding::ScalarData,MipRecipe::ScalarData,TextureInterpretation::Data,[0.25,0.5,0.75,1.0]),
    };
    let source=PreparedImage{identity:"ab".repeat(32),interpretation,levels:vec![PreparedMip{width:1,height:1,pixels:Arc::new(vec![pixel])}]};
    let scalar_channel=if slot==2{1}else{0};let image=compile_typed_image(&source,EncodeRequest{format,encoding,scalar_channel},B.max_tight,B.max_copy).unwrap();
    let encoder=EncoderIdentity{kind:EncoderKind::Typed,build_sha256:[7;32]};
    let request=CompileRequest{source_content_sha256:[id;32],source_descriptor_sha256:[2;32],prepared_identity:image.header.source_identity,preparation_sha256:[3;32],channel_schema_sha256:[4;32],compiler_build_sha256:[7;32],dependencies:vec![],width:1,height:1,semantic:if slot==6{Semantic::ScalarData}else if slot==7{Semantic::CoatRoughness}else if slot==8{Semantic::AnisotropyStrength}else{SEMANTICS[slot]},alpha:AlphaPolicy::None,mip,profile:QualityProfile::High,format,encoding,scalar_channel,encoder};
    CompiledTextureArtifact::seal(request,image,encoder,B).unwrap()
}
fn record()->MaterialInstance{MaterialInstance{slots:std::array::from_fn(|i|MaterialMap{image_index:i as u32,repeat_mm:100.0,repeat_v_mm:50.0,factor:0.5,..MaterialMap::NONE})}}
#[test]
fn six_slots_and_borrowed_ffi(){
    let images=(0..6).map(artifact).collect::<Vec<_>>();let maps=[record(),record()];
    let packet=TypedMaterialPacket::new(&images,&maps,P).unwrap();
    packet.with_request(|r|{assert_eq!(r.abi,MATERIAL_PACKET_ABI);assert_eq!((r.image_count,r.instance_count),(6,2));assert_eq!(r.maps,maps.as_ptr());let native=unsafe{std::slice::from_raw_parts(r.images,6)};for (i,n) in native.iter().enumerate(){assert_eq!(n.semantic,SEMANTICS[i] as u32);assert_eq!(n.artifact.payload,images[i].payload().as_ptr());assert_eq!(n.artifact.mips,images[i].descriptor().mips.as_ptr());}});
    assert_eq!(images[2].payload(),&[128]);assert_eq!(maps[0].slots[2].channel,0);
}
#[test]
fn wrong_slot_mapping_unused_duplicate_and_aggregate_budget(){
    let mut images=(0..6).map(artifact).collect::<Vec<_>>();let mut m=record();
    for i in 0..6{let saved=m.slots[i];for j in 0..6{if i!=j{m.slots[i].image_index=j as u32;assert!(TypedMaterialPacket::new(&images,&[m],P).is_err());}}m.slots[i]=saved;m.slots[i].channel=1;assert!(TypedMaterialPacket::new(&images,&[m],P).is_err());m.slots[i]=saved;m.slots[i].repeat_v_mm=f32::NAN;assert!(TypedMaterialPacket::new(&images,&[m],P).is_err());m.slots[i]=saved;}
    let total=images.iter().map(|a|a.payload().len() as u64).sum::<u64>();assert!(TypedMaterialPacket::new(&images,&[m],PacketBudget{max_total_tight:total-1,..P}).is_err());
    m.slots[0]=MaterialMap::NONE;assert!(TypedMaterialPacket::new(&images,&[m],P).is_err());m=record();images.push(artifact(0));assert!(TypedMaterialPacket::new(&images,&[m],P).is_err());
}

#[test]
fn rc318_shared_and_independent_image_boundaries(){
    let slots=[0usize,1,2,4];let images=(0..112).map(|i|artifact_with_id(slots[i%4],(i+1) as u8)).collect::<Vec<_>>();
    for (owners,sets) in [(10,1),(50,1),(100,1),(28,28),(100,28)]{
        let maps=(0..owners).map(|i|{let mut r=MaterialInstance{slots:[MaterialMap::NONE;6]};for (j,slot) in slots.iter().enumerate(){r.slots[*slot]=MaterialMap{image_index:((i%sets)*4+j) as u32,repeat_mm:100.0,repeat_v_mm:60.0,..MaterialMap::NONE};}r}).collect::<Vec<_>>();
        let packet=TypedMaterialPacket::new(&images[..sets*4],&maps,P).unwrap();packet.with_request(|r|assert_eq!(r.image_count, (sets*4) as u32));
    }
}

#[test]
fn canonical_host_ingress_omits_only_complete_owner_arrays(){
    use rw_kernel_gpu::property_index_table::{self as ix,Binding,Source,IndexedPropertyTable};
    let mut row:Vec<_>=ix::KINDS.iter().enumerate().map(|(id,&kind)|Binding{kind,source:match id{
        37|39=>Source::Context(0),38|40=>Source::Context(1),
        8|15|25|34=>Source::Uniform([1.,0.,0.,0.]),ix::NORMAL_TS=>Source::Uniform([0.,0.,1.,0.]),_=>Source::Uniform([0.;4])}}).collect();
    let images=[artifact(0)];let map=MaterialMap{image_index:0,repeat_mm:100.,repeat_v_mm:50.,..MaterialMap::NONE};
    row[1].source=Source::Fixed(map);let mut owner=MaterialInstance{slots:[MaterialMap::NONE;6]};owner.slots[0]=map;let maps=[owner,owner];
    for complete in [true,false]{
        let table=IndexedPropertyTable::new(&[Some(row.clone()),complete.then(||row.clone())],1,0).unwrap();
        let packet=TypedMaterialPacket::new(&images,&maps,P).unwrap().with_indexed(Some(&table)).unwrap();
        packet.with_request(|r|assert_eq!(r.maps,maps.as_ptr()));
        packet.with_host_request(|r|{assert_eq!(r.maps.is_null(),complete);assert_eq!(r.image_count,1);assert_eq!(r.instance_count,2);assert!(r.indexed_size>0);assert!(r.execution.is_null());});
    }
    let packet=TypedMaterialPacket::new(&images,&maps,P).unwrap();packet.with_host_request(|r|assert_eq!(r.maps,maps.as_ptr()));
}

#[test]
fn indexed_base_weight_owns_independent_fixed_and_dynamic_resources(){
    use rw_kernel_gpu::property_index_table::{self as ix,Binding,Source,IndexedPropertyTable};
    use rw_kernel_gpu::material_execution::{Execution,Instruction,Span,Slots,NONE};
    let mut row:Vec<_>=ix::KINDS.iter().enumerate().map(|(id,&kind)|Binding{kind,source:match id{
        37|39=>Source::Context(0),38|40=>Source::Context(1),
        0|8|15|25|34=>Source::Uniform([1.,0.,0.,0.]),ix::NORMAL_TS=>Source::Uniform([0.,0.,1.,0.]),_=>Source::Uniform([0.;4])}}).collect();
    let maps=[MaterialInstance{slots:[MaterialMap::NONE;6]};2];
    let map=MaterialMap{image_index:0,repeat_mm:100.,repeat_v_mm:50.,..MaterialMap::NONE};
    for semantic in [0usize,3,7,23,24,26]{for dynamic in [false,true]{for complete in [false,true]{
        let images=[artifact(if !dynamic&&matches!(semantic,7|24){8}else if semantic==23&&!dynamic{7}else{6})];
        row[0].source=Source::Uniform([1.,0.,0.,0.]);row[3].source=Source::Uniform([0.;4]);row[23].source=Source::Uniform([0.;4]);row[7].source=Source::Uniform([0.;4]);row[24].source=Source::Uniform([0.;4]);row[26].source=Source::Uniform([0.;4]);row[38].source=Source::Uniform([1.,0.,0.,0.]);row[40].source=Source::Uniform([0.,1.,0.,0.]);row[21].source=Source::Uniform([0.5,0.,0.,0.]);
        row[semantic].source=if dynamic{Source::Dynamic(0)}else{Source::Fixed(map)};
        let table=IndexedPropertyTable::new(&[Some(row.clone()),complete.then(||row.clone())],1,dynamic as usize).unwrap();
        let execution=if dynamic{Some(Execution::new_indexed(vec![Instruction{meta:[1,1,NONE,NONE,NONE,0,0,0],bits:[100.0f32.to_bits(),50.0f32.to_bits(),1.0f32.to_bits(),0,0,0,0,0]}],vec![Span{first:0,count:1}],vec![Slots::NONE;2],vec![0],&table).unwrap())}else{None};
        assert!(TypedMaterialPacket::new(&images,&maps,P).is_err());
        let packet=TypedMaterialPacket::new_indexed_scene(&images,&maps,P,false,execution.as_ref(),Some(&table)).unwrap();
        packet.with_host_request(|r|{assert_eq!(r.maps.is_null(),complete);assert_eq!(r.execution.is_null(),!dynamic);});
        assert!(packet.with_indexed(None).is_err());
        if !dynamic{assert!(TypedMaterialPacket::new_indexed_scene(&[artifact(2)],&maps,P,false,None,Some(&table)).is_err());}
    }}}
}

#[test]
fn canonical_packet_resource_authority(){
    use rw_kernel_gpu::property_index_table::{self as ix,Binding,Source,IndexedPropertyTable};
    let mut row:Vec<_>=ix::KINDS.iter().enumerate().map(|(id,&kind)|Binding{kind,source:match id{
        37|39=>Source::Context(0),38|40=>Source::Context(1),
        0|8|15|25|34=>Source::Uniform([1.,0.,0.,0.]),ix::NORMAL_TS=>Source::Uniform([0.,0.,1.,0.]),_=>Source::Uniform([0.;4])}}).collect();
    let mapping=|image_index|MaterialMap{image_index,repeat_mm:100.,repeat_v_mm:50.,..MaterialMap::NONE};
    row[1].source=Source::Fixed(mapping(0));row[0].source=Source::Fixed(mapping(1));
    let mut bound=MaterialInstance{slots:[MaterialMap::NONE;6]};bound.slots[0]=mapping(0);
    let mut legacy=MaterialInstance{slots:[MaterialMap::NONE;6]};legacy.slots[2]=mapping(2);
    let images=[artifact(0),artifact(6),artifact(2)];let maps=[bound,legacy];
    let table=IndexedPropertyTable::new(&[Some(row.clone()),None],3,0).unwrap();
    assert!(TypedMaterialPacket::new_indexed_scene(&images,&maps,P,false,None,Some(&table)).is_ok());
    let mut stale=maps;stale[0].slots[0]=MaterialMap::NONE;
    assert!(TypedMaterialPacket::new_indexed_scene(&images,&stale,P,false,None,Some(&table)).is_err());
    stale=maps;stale[1].slots[2]=mapping(1);
    assert!(TypedMaterialPacket::new_indexed_scene(&images,&stale,P,false,None,Some(&table)).is_err());
    let unused=[artifact(0),artifact(6),artifact(2),artifact(1)];
    let unused_table=IndexedPropertyTable::new(&[Some(row.clone()),None],4,0).unwrap();
    assert!(TypedMaterialPacket::new_indexed_scene(&unused,&maps,P,false,None,Some(&unused_table)).is_err());
    row[0].source=Source::Uniform([1.,0.,0.,0.]);
    let images=[artifact(0),artifact(2)];legacy.slots[2]=mapping(1);let maps=[bound,legacy];
    let table=IndexedPropertyTable::new(&[Some(row),None],2,0).unwrap();
    let packet=TypedMaterialPacket::new(&images,&maps,P).unwrap().with_indexed(Some(&table)).unwrap();
    assert!(packet.with_indexed(None).is_ok());
}
