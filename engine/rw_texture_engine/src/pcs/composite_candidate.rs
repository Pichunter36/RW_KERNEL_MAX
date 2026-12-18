//! Candidate-only exact project closure. PCS resolves controls once per call;
//! the existing composite engine owns field substitution, topology and namespace.
//! Transient revision envelopes are in-memory transport, never saved or registered.
use super::*;
use crate::{ResourceRef, composite::{CompositeInterface,ResolvedRecipeRevision}};
use serde_json::json;

pub(super) struct Session<'a> {
    records:BTreeMap<String,&'a ResolvedPcsRecipeRevision>,
    active:BTreeSet<String>,
    transient:BTreeMap<String,ResolvedRecipeRevision>,
    calls:usize,nodes:usize,edges:usize,parameters:usize,bytes:usize,
}
impl<'a> Session<'a> {
    pub(super) fn new(revisions:&'a [ResolvedPcsRecipeRevision])->Result<Self>{
        if revisions.len()>96||revisions.iter().map(|r|r.byte_len()).sum::<usize>()>4*1024*1024{return Err(error("PCS_BUDGET","/dependencies","exact revision catalog budget"));}
        let mut records=BTreeMap::new();
        for r in revisions{if records.insert(r.key().to_owned(),r).is_some(){return Err(error("PCS_REVISION","/dependencies","duplicate exact revision"));}}
        Ok(Self{records,active:BTreeSet::new(),transient:BTreeMap::new(),calls:0,nodes:0,edges:0,parameters:0,bytes:0})
    }
    pub(super) fn resolve(&self,r:&ResourceRef,path:&str)->Result<ResolvedPcsRecipeRevision>{
        r.validate(path)?;
        if r.scope!="SELF"||r.accepted_revision!=1{return Err(error("PCS_REVISION",path,"only exact internal SELF revision"));}
        let key=r.resource_uid.strip_prefix("workspace_recipe_revision_").ok_or_else(||error("PCS_REVISION",path,"not a project revision pin"))?;
        self.records.get(key).map(|v|(**v).clone()).ok_or_else(||error("PCS_REVISION",path,"unresolved authorized exact revision"))
    }
    pub(super) fn reserve_scope(&mut self,nodes:usize,parameters:usize)->Result<()>{
        self.parameters+=parameters;
        if self.parameters>128{return Err(error("PCS_BUDGET","/parameters","aggregate nested parameter limit"));}
        self.charge(nodes,0)
    }
    pub(super) fn remaining_edges(&self)->usize{1024-self.edges}
    pub(super) fn charge(&mut self,nodes:usize,edges:usize)->Result<()>{
        self.nodes+=nodes;self.edges+=edges;
        if self.nodes>256||self.edges>1024{return Err(error("PCS_BUDGET","/nodes","aggregate nested control and spatial budget"));}Ok(())
    }
    pub(super) fn project_call(&mut self,child:&ResolvedPcsRecipeRevision,values:&BTreeMap<String,Value>,depth:usize)->Result<(Value,CompositeInterface,BTreeMap<String,Value>)>{
        self.calls+=1;
        if depth>8||self.calls>64{return Err(error("PCS_BUDGET","/composite","nesting or call limit"));}
        if !self.active.insert(child.key().to_owned()){return Err(error("PCS_CYCLE","/composite","recursive exact revision"));}
        let projected=super::recipe_candidate::project_scope(child.recipe_json(),values,self,depth);
        self.active.remove(child.key());
        let (dto,_,_,_,_,exports)=projected?;
        // Per-instance PCS results are already literal. Preserve original graph ID,
        // tile, output and field interfaces; only the private transient pin changes.
        let record=json!({"schema":"rw.texture.recipeRevision/1","name":"PCS transient evaluation","recipe":dto});
        let canonical=serde_json::to_vec(&record).map_err(|e|error("PCS_REVISION","/composite",e.to_string()))?;
        let key=crate::identity::sha256(&canonical);
        if !self.transient.contains_key(&key){
            self.bytes+=canonical.len();
            if self.transient.len()>=96||self.bytes>4*1024*1024{return Err(error("PCS_BUDGET","/composite","transient revision budget"));}
            let text=String::from_utf8(canonical).map_err(|e|error("PCS_REVISION","/composite",e.to_string()))?;
            self.transient.insert(key.clone(),ResolvedRecipeRevision::from_record(&key,&text)?);
        }
        let interface=self.transient[&key].interface()?;
        Ok((json!({"scope":"SELF","resourceUid":format!("workspace_recipe_revision_{key}"),"acceptedRevision":1}),interface,exports))
    }
    pub(super) fn into_transient(self)->Vec<ResolvedRecipeRevision>{self.transient.into_values().collect()}
}
