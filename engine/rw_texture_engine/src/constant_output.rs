//! Exact, conservative constant-field proof on an already admitted Plan.
//! No pixel evaluation, raster allocation, or inspection of sampled values.
use crate::{Plan,plan::Arg,contract::Uniform,registry::Op};

#[derive(Debug,Clone,Copy,PartialEq)]
pub enum ConstantOutput { Float(f32), Color3([f32;3]), Color4([f32;4]), Vec3([f32;3]), Mask(f32), FlatNormal }

impl Plan {
    /// A direct native constant producer is sufficient evidence. Unknown or
    /// spatial operators are NOT folded (even if their sampled result is flat).
    pub fn constant_output(&self,id:&str)->Option<ConstantOutput>{
        let output=self.outputs.iter().find(|o|o.id==id)?;
        let step=self.steps.iter().find(|s|s.slots.contains(&output.field))?;
        if step.slots.len()!=1{return None;}
        if step.op==Op::NormalFlat && output.ty=="F.normalTS" {return Some(ConstantOutput::FlatNormal);}
        match (step.op,output.ty.as_str(),step.args.get("value")?) {
            (Op::FieldConstantFloat,"F.float",Arg::Uniform(Uniform::Float(v))) if v.is_finite()=>Some(ConstantOutput::Float(*v)),
            (Op::MaskConstant,"F.mask",Arg::Uniform(Uniform::Float(v))) if v.is_finite()=>Some(ConstantOutput::Mask(*v)),
            (Op::FieldConstantColor3,"F.color3",Arg::Uniform(Uniform::Vector(v))) if v[..3].iter().all(|x|x.is_finite())=>Some(ConstantOutput::Color3([v[0],v[1],v[2]])),
            (Op::FieldConstantColor4,"F.color4",Arg::Uniform(Uniform::Vector(v))) if v.iter().all(|x|x.is_finite())=>Some(ConstantOutput::Color4(*v)),
            (Op::FieldConstantVec3,"F.vec3",Arg::Uniform(Uniform::Vector(v))) if v[..3].iter().all(|x|x.is_finite())=>Some(ConstantOutput::Vec3([v[0],v[1],v[2]])),
            _=>None,
        }
    }
}
