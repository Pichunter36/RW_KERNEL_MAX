//! Shared explicit physical-field carrier contract. The numeric ordinals match
//! the pinned canonical Surface registry, not graph socket order. This does
//! not admit a renderer, new authored socket, or spatial medium property.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum PhysicalField {
    SpecularWeight = 4,
    SpecularIor = 8,
    CoatIor = 25,
    EmissionLuminance = 30,
    EmissionColor = 31,
    ThinFilmThickness = 33,
    ThinFilmIor = 34,
}
impl PhysicalField {
    pub const ALL: [Self; 7] = [Self::SpecularWeight, Self::SpecularIor, Self::CoatIor, Self::EmissionLuminance, Self::EmissionColor, Self::ThinFilmThickness, Self::ThinFilmIor];
    pub fn semantic(self) -> &'static str { match self {
        Self::SpecularWeight => "specular_weight", Self::SpecularIor => "specular_ior", Self::CoatIor => "coat_ior",
        Self::EmissionLuminance => "emission_luminance", Self::EmissionColor => "emission_color",
        Self::ThinFilmThickness => "thin_film_thickness", Self::ThinFilmIor => "thin_film_ior",
    }}
    pub fn from_semantic(key: &str) -> Option<Self> { Self::ALL.into_iter().find(|p| p.semantic() == key) }
    pub fn unit(self) -> &'static str { match self { Self::EmissionLuminance=>"cd/m2", Self::EmissionColor=>"linear-srgb", Self::ThinFilmThickness=>"um", _=>"1" } }
    pub fn is_rgb(self) -> bool { self == Self::EmissionColor }
    pub fn valid_number(self, v: f64) -> bool { v.is_finite() && if matches!(self, Self::SpecularIor | Self::CoatIor | Self::ThinFilmIor) {v > 0.0} else {v >= 0.0} }
    /// Reject overflow and nonzero-to-zero FP32 narrowing; preserve actual
    /// physical magnitude, including >1. Canonicalize signed zero.
    pub fn narrow(self, v: f64) -> Option<f32> {
        let n = v as f32;
        (self.valid_number(v) && self.valid_number(f64::from(n)) && (v == 0.0 || n != 0.0)).then_some(if n == 0.0 {0.0} else {n})
    }
    /// Scalar uses R only; the remaining lanes are canonical padding. RGB
    /// uses three physical lanes; alpha is 1, never a coverage field.
    pub fn valid_pixel(self, p: [f32;4]) -> bool {
        let n=if self.is_rgb(){3}else{1};
        p[..n].iter().all(|v| self.valid_number(f64::from(*v)) && v.to_bits()!=0x80000000)
        && p[n..3].iter().all(|v| v.to_bits()==0) && p[3]==1.0
    }
}
/// Explicit per-component endpoint mapping of an already admitted normalized
/// field. It is not inferred from the source range or destination property.
/// Endpoints may be reversed. They are physical values in the declared unit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PhysicalRange { field: PhysicalField, start: [f64;3], end: [f64;3] }
impl PhysicalRange {
    pub fn new(field: PhysicalField, mut start: [f64;3], mut end: [f64;3]) -> Option<Self> {
        let n=if field.is_rgb(){3}else{1};
        for i in 0..3 {
            if i<n {field.narrow(start[i])?;field.narrow(end[i])?;}
            else if start[i]!=0.0 || end[i]!=0.0 {return None;}
            if start[i]==0.0 {start[i]=0.0;} if end[i]==0.0 {end[i]=0.0;}
        }
        Some(Self{field,start,end})
    }
    /// Common authoring/preparation policy of the current ordinary coat target.
    /// This is eligibility, never a shader or resource admission receipt.
    pub fn ordinary_coat_ior(self)->bool {
        self.field==PhysicalField::CoatIor && (1.0..=3.0).contains(&self.start[0]) && (1.0..=3.0).contains(&self.end[0])
    }
    /// Bounded ordinary opaque BRDF domain, not the full authored physical domain.
    pub fn ordinary_specular(self)->bool {
        let bounds=match self.field {PhysicalField::SpecularIor|PhysicalField::CoatIor=>1.0..=3.0,PhysicalField::SpecularWeight=>0.0..=1.0,_=>return false};
        bounds.contains(&self.start[0])&&bounds.contains(&self.end[0])
    }
    pub fn field(self)->PhysicalField {self.field}
    pub fn endpoints(self)->([f64;3],[f64;3]) {(self.start,self.end)}
    pub fn map_pixel(self, normalized:[f32;4])->Option<[f32;4]> {
        let n=if self.field.is_rgb(){3}else{1};let mut out=[0.0,0.0,0.0,1.0];
        for i in 0..n {
            let t=f64::from(normalized[i]);if !(0.0..=1.0).contains(&t){return None;}
            let v=if t==0.0{self.start[i]}else if t==1.0{self.end[i]}else{(1.0-t)*self.start[i]+t*self.end[i]};
            out[i]=self.field.narrow(v)?;
        }
        self.field.valid_pixel(out).then_some(out)
    }
}
/// OpenPBR EDF before coat/fuzz: luminance of white times a linear RGB multiplier.
/// RGB components are luminance-equivalent intensities, not normalized reflectance.
/// No implicit renderer radiance scale, color normalization or exposure.
pub fn emission_edf(luminance: f64, color: [f64;3]) -> Option<[f64;3]> {
    if !PhysicalField::EmissionLuminance.valid_number(luminance) ||
       !color.iter().all(|&v| PhysicalField::EmissionColor.valid_number(v)) { return None; }
    let mut out=[0.0;3];
    for i in 0..3 {
        let v=luminance*color[i];
        if !v.is_finite() || (luminance>0.0 && color[i]>0.0 && v==0.0) {return None;}
        out[i]=if v==0.0 {0.0}else{v};
    }
    Some(out)
}
/// Photopic Y of linear-sRGB EDF; the input luminance is NOT Y unless color has Y=1.
pub fn emission_y(edf: [f64;3]) -> Option<f64> {
    if !edf.iter().all(|v|v.is_finite()&&*v>=0.0){return None;}
    let y=edf[0]*0.2126+edf[1]*0.7152+edf[2]*0.0722;
    y.is_finite().then_some(y)
}
#[cfg(test)]
mod tests {
 use super::*;
 #[test] fn s173_emission_edf_is_not_reflectance_or_legacy_strength(){
  assert_eq!(emission_edf(500.0,[4.0,2.0,0.0]),Some([2000.0,1000.0,0.0]));
  assert_eq!(emission_edf(0.0,[4.0,2.0,1.0]),Some([0.0;3]));
  assert_eq!(emission_edf(1000.0,[0.0;3]),Some([0.0;3]));
  assert!((emission_y([1000.0;3]).unwrap()-1000.0).abs()<1e-10);
  assert!((emission_y([1000.0,0.0,0.0]).unwrap()-212.6).abs()<1e-10);
  for (l,c) in [(f64::NAN,[1.0;3]),(-1.0,[1.0;3]),(0.0,[f64::INFINITY,0.0,0.0]),(f64::MAX,[2.0;3]),(f64::MIN_POSITIVE,[f64::MIN_POSITIVE;3])]{assert!(emission_edf(l,c).is_none());}
 }
 #[test] fn exact_semantic_and_ranges(){
  for field in PhysicalField::ALL {assert_eq!(PhysicalField::from_semantic(field.semantic()),Some(field));}
  for key in ["transmission_depth","transmission_scatter_anisotropy","geometry_normal","geometry_thin_walled"] {assert_eq!(PhysicalField::from_semantic(key),None);}
  let r=PhysicalRange::new(PhysicalField::EmissionLuminance,[500.0,0.0,0.0],[1500.0,0.0,0.0]).unwrap();
  assert_eq!(r.map_pixel([0.25,0.0,0.0,1.0]),Some([750.0,0.0,0.0,1.0]));
  assert!(r.map_pixel([f32::NAN,0.0,0.0,1.0]).is_none());
  assert!(PhysicalRange::new(PhysicalField::CoatIor,[0.0;3],[2.0,0.0,0.0]).is_none());
  assert!(PhysicalRange::new(PhysicalField::EmissionLuminance,[1e-100,0.0,0.0],[1.0,0.0,0.0]).is_none());
  assert!(PhysicalRange::new(PhysicalField::ThinFilmThickness,[0.0,1.0,0.0],[1.0,0.0,0.0]).is_none());
 }
}

/// Direct outgoing EDF through a bounded, smooth dielectric coat. This is a
/// single-pass coverage approximation, not the integrated rough-coat BSDF.
/// Color is the existing squared normal-incidence transmittance convention.
/// No incident leg, reflected internal bounces, darkening or fuzz model.
pub fn emission_coat_exit(edf:[f64;3], weight:f64, ior:f64, color:[f64;3], mu:f64)->Option<[f64;3]>{
    if !(0.0..=1.0).contains(&weight)||!(0.0..=1.0).contains(&mu)||
       !edf.iter().all(|v|v.is_finite()&&*v>=0.0){return None;}
    if weight==0.0{return Some(edf);}
    if !(1.0..=3.0).contains(&ior)||!color.iter().all(|v|(0.0..=1.0).contains(v)){return None;}
    let f0=((ior-1.0)/(ior+1.0)).powi(2);
    // Match the existing coat Schlick convention at IOR=1.
    let fresnel=if ior==1.0{0.0}else{f0+(1.0-f0)*(1.0-mu).powi(5)};
    let cos_t=(1.0-(1.0-mu*mu)/(ior*ior)).max(1.0e-8).sqrt();
    let mut out=[0.0;3];
    for i in 0..3{let t=color[i].powf(0.5/cos_t);let v=edf[i]*((1.0-weight)+weight*(1.0-fresnel)*t);
        if !v.is_finite(){return None;}out[i]=v;}
    Some(out)
}
/// Hemispherical photometric exitance of the same single-pass model.
/// Fixed midpoint quadrature in mu (32 samples): 2*pi integral L(mu)*mu dmu.
/// For an uncoated Lambertian EDF this is exactly pi times its intensity,
/// modulo FP64 rounding. Not a sampled light, mesh area or radiosity result.
pub fn emission_coat_exitance(edf:[f64;3],weight:f64,ior:f64,color:[f64;3])->Option<[f64;3]>{
    const N:usize=32;
    if weight==0.0{let a=emission_coat_exit(edf,weight,ior,color,1.0)?;let v=a.map(|x|x*std::f64::consts::PI);return v.iter().all(|x|x.is_finite()).then_some(v);}
    let mut out=[0.0;3];
    for i in 0..N{let mu=(i as f64+0.5)/N as f64;let a=emission_coat_exit(edf,weight,ior,color,mu)?;let w=2.0*std::f64::consts::PI*mu/N as f64;for j in 0..3{out[j]+=a[j]*w;if !out[j].is_finite(){return None;}}}
    Some(out)
}
/// Relative reference units, explicitly chosen by the caller. This does NOT
/// calibrate studio lights, exposure, HDRI, radiometric RGB or a render scene.
pub fn emission_reference_white(edf:[f64;3],white_cd_m2:f64)->Option<[f64;3]>{
    if !white_cd_m2.is_finite()||white_cd_m2<=0.0{return None;}
    let mut out=[0.0;3];for i in 0..3{let v=edf[i]/white_cd_m2;if !edf[i].is_finite()||edf[i]<0.0||!v.is_finite()||(edf[i]>0.0&&v==0.0){return None;}out[i]=v;}Some(out)
}
#[cfg(test)]
mod emission_layer_tests{
 use super::*;
 #[test]fn s174_single_outgoing_leg_and_reference_white(){
  let e=[1000.0;3];assert_eq!(emission_coat_exit(e,0.0,1.5,[0.25;3],1.0),Some(e));
  assert_eq!(emission_coat_exit(e,1.0,1.0,[1.0;3],0.0),Some(e));
  let a=emission_coat_exit(e,1.0,1.5,[0.25;3],1.0).unwrap();assert!((a[0]-480.0).abs()<1e-10);
  let b=emission_coat_exit(e,0.5,1.5,[0.25;3],1.0).unwrap();assert!((b[0]-740.0).abs()<1e-10);
  assert_eq!(emission_coat_exit(e,1.0,1.5,[1.0;3],0.0),Some([0.0;3]));
  assert!(emission_coat_exit(e,1.0,0.5,[1.0;3],1.0).is_none());assert!(emission_coat_exit(e,1.0,1.5,[1.0;3],f64::NAN).is_none());
  let m=emission_coat_exitance(e,0.0,1.5,[1.0;3]).unwrap();assert!((m[0]-1000.0*std::f64::consts::PI).abs()<1e-10);let a=emission_coat_exitance(e,1.0,1.5,[0.25;3]).unwrap();assert!(a[0]>0.0&&a[0]<m[0]);
  assert_eq!(emission_reference_white(e,500.0),Some([2.0;3]));assert!(emission_reference_white(e,0.0).is_none());assert!(emission_reference_white([f64::MAX;3],0.01).is_none());
 }
}
