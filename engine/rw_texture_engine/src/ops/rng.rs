use super::{Pixel,lattice,frac,mix};
use crate::contract::Result;
use sha2::{Sha256,Digest};

// Exact reference RNG wire specified in contract §10.3 (one root node ID, no composites).
pub(super) fn cell_hash(id:&str,seed:u32,offset:i32,octave:u32,x:i32,y:i32,lane:u32)->f32{
    let mut h=Sha256::new();h.update(b"rw.pt.rng/1");h.update(1u32.to_le_bytes());h.update((id.len() as u32).to_le_bytes());h.update(id.as_bytes());h.update(seed.to_le_bytes());h.update(offset.to_le_bytes());h.update(octave.to_le_bytes());h.update(x.to_le_bytes());h.update(y.to_le_bytes());h.update(lane.to_le_bytes());let d=h.finalize();let n=u32::from_le_bytes([d[0],d[1],d[2],0]);n as f32*(1.0/16_777_216.0)
}
pub(super) fn indices(x:i32,y:i32,c:[i32;2],wrap:bool)->[i32;2]{if wrap{[x.rem_euclid(c[0]),y.rem_euclid(c[1])]}else{[x,y]}}
fn fade(t:f32)->f32{t*t*t*(t*(t*6.-15.)+10.)}
pub(super) fn noise(id:&str,seed:u32,offset:i32,octave:u32,uv:Pixel,c:[i32;2],wrap:bool)->Result<f32>{let q=[uv[0]*c[0] as f32,uv[1]*c[1] as f32];let x=lattice(q[0])?;let y=lattice(q[1])?;let hash=|x,y|{let [a,b]=indices(x,y,c,wrap);cell_hash(id,seed,offset,octave,a,b,0)};let t=[fade(frac(q[0])),fade(frac(q[1]))];Ok(mix(mix(hash(x,y),hash(x+1,y),t[0]),mix(hash(x,y+1),hash(x+1,y+1),t[0]),t[1]))}
