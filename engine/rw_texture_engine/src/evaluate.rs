use crate::{contract::{error,Result},plan::{Arg,Plan},ops::{self,Fields}};
use std::{sync::Arc,collections::VecDeque};
/// Bounded, process-local preview field cache; never a publication receipt.
pub struct FieldCache { entries:VecDeque<(String,Vec<Arc<Vec<[f32;4]>>>,u64)>, bytes:u64, limit:u64, pub hits:u64, pub misses:u64 }
impl FieldCache {
 pub fn new(limit:u64)->Self{Self{entries:VecDeque::new(),bytes:0,limit:limit.min(64*1024*1024),hits:0,misses:0}}
 pub fn limit(&self)->u64{self.limit}
 pub fn bytes(&self)->u64{self.bytes}
 pub fn clear(&mut self){self.entries.clear();self.bytes=0;}
 fn get(&mut self,key:&str)->Option<Vec<Arc<Vec<[f32;4]>>>>{if let Some(i)=self.entries.iter().position(|(k,_,_)|k==key){let entry=self.entries.remove(i).unwrap();let value=entry.1.clone();self.entries.push_back(entry);self.hits+=1;Some(value)}else{self.misses+=1;None}}
 fn put(&mut self,key:String,fields:Vec<Arc<Vec<[f32;4]>>>){let size=fields.iter().map(|v|v.capacity() as u64*16).sum::<u64>();if size>self.limit{return;}while self.bytes+size>self.limit||self.entries.len()>=2048{if let Some((_,_,n))=self.entries.pop_front(){self.bytes-=n;}else{return;}}self.bytes+=size;self.entries.push_back((key,fields,size));}
}

#[derive(Debug)]
pub struct Output {pub id:String,pub semantic:String,pub encoding:String,pub field_type:String,pub pixels:Arc<Vec<[f32;4]>>}
/// Unencoded CPU draft, not an accepted Generated Set or renderer texture.
#[derive(Debug)]
pub struct Draft {pub width:usize,pub height:usize,pub profile:String,pub outputs:Vec<Output>}
/// Synchronous pure evaluator; caller supplies worker/cancellation policy. No partial return.
pub fn generate(plan:&Plan,cancelled:impl FnMut()->bool)->Result<Draft>{generate_inner(plan,None,cancelled)}
pub fn generate_cached(plan:&Plan,cache:&mut FieldCache,cancelled:impl FnMut()->bool)->Result<Draft>{
 if plan.profile!="rw.pt.cpu.preview/1"||plan.bytes+cache.limit()>crate::plan::memory_limit(&plan.profile){return Err(error("PT_BUDGET","/bake","preview cache admission exceeded"));}
 generate_inner(plan,Some(cache),cancelled)
}
pub(crate) fn generate_inner(plan:&Plan,mut cache:Option<&mut FieldCache>,mut cancelled:impl FnMut()->bool)->Result<Draft>{
    let mut fields:Fields=(0..plan.uses.len()).map(|_|None).collect();let mut uses=plan.uses.clone();let len=plan.width*plan.height;
    for step in &plan.steps {
        if cancelled(){return Err(error("PT_CANCELLED","/bake","generation cancelled"));}
        let cached=cache.as_deref_mut().and_then(|c|c.get(&step.cache_key));
        let result=if let Some(v)=cached {v} else {
        let raw=if ops::whole_field(step.op) {
            vec![ops::filter_field(step,plan,&fields,&mut cancelled).map_err(|mut e|{if e.code!="PT_CANCELLED"{e.path=format!("/nodes/{}",step.id);}e})?]
        }else{
        let mut result=Vec::new();for _ in &step.slots {let mut v=Vec::new();v.try_reserve_exact(len).map_err(|_|error("PT_BUDGET","/bake","field allocation failed"))?;result.push(v);}
        for y in 0..plan.height {if cancelled(){return Err(error("PT_CANCELLED","/bake","generation cancelled"));}for x in 0..plan.width {let (p,q,r)=ops::pixel(step,plan,&fields,x,y).map_err(|mut e|{e.path=format!("/nodes/{}",step.id);e})?;result[0].push(p);if let Some(q)=q{result[1].push(q);}if let Some(r)=r{result[2].push(r);}}}
        result};
        let result:Vec<_>=raw.into_iter().map(Arc::new).collect();
        if result.len()!=step.slots.len()||result.iter().any(|v|v.len()!=len){return Err(error("PT_SCHEMA","/nodes","kernel output arity mismatch"));}
        if let Some(c)=cache.as_deref_mut(){c.put(step.cache_key.clone(),result.clone());}result};
        if result.len()!=step.slots.len()||result.iter().any(|v|v.len()!=len){return Err(error("PT_SCHEMA","/nodes","kernel output arity mismatch"));}
        for (&slot,v) in step.slots.iter().zip(result){if uses[slot]>0{fields[slot]=Some(v);}}
        for arg in step.args.values(){if let Arg::Field(slot)=arg{uses[*slot]-=1;if uses[*slot]==0{fields[*slot]=None;}}}
    }
    if cancelled(){return Err(error("PT_CANCELLED","/bake","generation cancelled"));}
    // Multiple semantic outputs can point to the same field: share the allocation.
    let mut shared=std::collections::BTreeMap::new();let mut outputs=Vec::new();
    for s in &plan.outputs{let pixels=shared.entry(s.field).or_insert_with(||fields[s.field].take().unwrap()).clone();outputs.push(Output{id:s.id.clone(),semantic:s.semantic.clone(),encoding:s.encoding.clone(),field_type:s.ty.clone(),pixels});}
    Ok(Draft{width:plan.width,height:plan.height,profile:plan.profile.clone(),outputs})
}
