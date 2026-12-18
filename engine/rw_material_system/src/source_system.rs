//! Source-independent admission of typed output data into the existing physical material slots.
//! Exact asset/source ownership and payload verification remain in the native resolver.
//! No fake workspace texture ID is required for a future evaluated Surface output.
use crate::project_textures::{imported_png_format,imported_png_allows};
pub fn supports_material_input(semantic:&str,encoding:&str,input:&str,channels:&str)->bool {
        if imported_png_format(semantic,encoding).is_some(){return imported_png_allows(semantic,encoding,input,channels);}
        match input {
            "base_color"=>channels=="rgb"&&matches!((semantic,encoding),("baseColor"|"color","srgb8.rgb")|("colorAlpha","srgb8.rgba")),
            "emission_color"=>channels=="rgb"&&matches!((semantic,encoding),("emissionColor"|"color","srgb8.rgb")|("colorAlpha","srgb8.rgba")),
            "geometry_normal"=>channels=="rgb"&&semantic=="normalTS"&&encoding=="normal8.rgb",
            "specular_roughness"|"base_metalness"|"coat_weight"=>{
                let expected=match input{"specular_roughness"=>"roughness","base_metalness"=>"metalness",_=>"coat"};
                ((semantic==expected||semantic=="data")&&encoding=="data8.r"&&channels=="r")||(semantic=="packedData"&&encoding=="data8.rgb"&&matches!(channels,"r"|"g"|"b"))
            },_=>false
        }
}

/// Live Generator fields carry admitted FP32 samples, not persisted PNG bytes.
/// A scalar data16.r declaration changes export encoding, not the field type.
pub fn supports_material_input_for_field(semantic:&str,encoding:&str,input:&str,channels:&str)->bool {
    if encoding=="data16.r" {
        matches!(input,"specular_roughness"|"base_metalness"|"coat_weight")
            && supports_material_input(semantic,"data8.r",input,channels)
    } else { supports_material_input(semantic,encoding,input,channels) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]fn live_scalar_encoding_does_not_expand_static_png_admission(){
        for (semantic,input) in [("roughness","specular_roughness"),("metalness","base_metalness"),("coat","coat_weight")] {
            assert!(supports_material_input_for_field(semantic,"data16.r",input,"r"));
            assert!(supports_material_input_for_field("data","data16.r",input,"r"));
            assert!(!supports_material_input(semantic,"data16.r",input,"r"));
            for invalid in ["height","mask","packedData","importData"] {assert!(!supports_material_input_for_field(invalid,"data16.r",input,"r"));}
            assert!(!supports_material_input_for_field(semantic,"data16.r",input,"g"));
        }
        assert!(!supports_material_input_for_field("roughness","data16.r","base_metalness","r"));
        assert!(!supports_material_input_for_field("data","data16.r","geometry_normal","rgb"));
    }
    #[test]fn surface_outputs_and_static_maps_share_slot_admission(){
        assert!(supports_material_input("baseColor","srgb8.rgb","base_color","rgb"));
        assert!(supports_material_input("importColor","png8.c3","base_color","rgb"));
        assert!(supports_material_input("roughness","data8.r","specular_roughness","r"));
        assert!(supports_material_input("normalTS","normal8.rgb","geometry_normal","rgb"));
        assert!(!supports_material_input("height","data16.r","geometry_normal","rgb"));
        assert!(!supports_material_input("roughness","data8.r","base_metalness","r"));
        assert!(!supports_material_input("mask","data8.r","specular_roughness","r"));
        assert!(!supports_material_input("roughness","data16.r","specular_roughness","r"));
        assert!(!supports_material_input("importColor","png8.c3","geometry_normal","rgb"));
        assert!(!supports_material_input("baseColor","srgb8.rgb","displacement","rgb"));
    }
}
