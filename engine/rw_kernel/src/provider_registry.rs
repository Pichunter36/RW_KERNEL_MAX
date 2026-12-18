//! Runtime provider and capability dispatch. RW_KERNEL document and scheduler do not know object types.
//! Providers are Rust trait implementations registered at application startup; dynamic libraries
//! and sandboxed third-party modules are NOT supported in S3.2.
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use crate::universal_object::ObjectRecord;
use crate::operation_graph::OperationGraph;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all="camelCase")]
pub struct TypeDescriptor {
    pub type_id: String,
    pub provider_id: String,
    pub label: String,
    pub capabilities: Vec<String>,
    pub available: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all="camelCase")]
pub struct ProviderDescriptor {
    pub provider_id: String,
    pub label: String,
    pub version: String,
    pub types: Vec<TypeDescriptor>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all="camelCase")]
pub struct ProviderStatus {
    pub provider_id: String,
    pub label: String,
    pub version: String,
    pub enabled: bool,
    pub type_count: usize,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all="camelCase")]
pub struct RegistrySnapshot {
    pub revision: u64,
    pub providers: Vec<ProviderStatus>,
    pub types: Vec<TypeDescriptor>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all="camelCase")]
pub struct GeometrySource {
    pub kind: String,
    #[serde(default,skip_serializing_if="Option::is_none")] pub primitive: Option<crate::primitive_solids::PrimitiveSolid>,
    pub dimensions: [f64;3],
    pub asset_id: Option<String>,
    #[serde(default)] pub profile: Option<Vec<[f64;2]>>,
    #[serde(default)] pub segments: Option<u32>,
    #[serde(default, skip_serializing_if="Option::is_none")] pub regions: Option<Vec<crate::profile2d::ResolvedRegion2D>>,
    #[serde(default, skip_serializing_if="Option::is_none")] pub bodies: Option<crate::body_set::BodySet>,
    #[serde(default, skip_serializing_if="Option::is_none")] pub sweep: Option<crate::sweep2d::Sweep2DGeometry>,
}

pub trait ObjectProvider: Send + Sync {
    fn descriptor(&self) -> ProviderDescriptor;
    fn default_payload(&self, type_id: &str) -> Result<Value, String>;
    fn default_construction(&self, _type_id:&str, _payload:&Value)->Option<OperationGraph>{None}
    fn geometry(&self, _type_id: &str, _payload: &Value) -> Result<Option<GeometrySource>, String> {Ok(None)}
    fn direct_set(&self, _type_id: &str, _payload: &mut Value, _dimensions: [f64;3]) -> Result<(), String> {
        Err("CAPABILITY_NOT_AVAILABLE:geometry.direct".into())
    }
}
struct ProviderSlot { runtime: Arc<dyn ObjectProvider>, descriptor: ProviderDescriptor, enabled: bool }
#[derive(Default)]
pub struct ProviderRegistry {
    providers: BTreeMap<String, ProviderSlot>,
    ownership: BTreeMap<String, String>,
    revision: u64,
}
impl ProviderRegistry {
    pub fn new() -> Self {Self::default()}
    pub fn with_builtins() -> Self {
        let mut registry=Self::new();
        registry.register(Arc::new(crate::providers::primitives::PrimitiveProvider)).expect("primitives manifest");
        registry.register(Arc::new(crate::providers::scene::SceneProvider)).expect("scene manifest");
        registry.register(Arc::new(crate::providers::profiles::ProfileObjectProvider)).expect("profile manifest");
        registry
    }
    pub fn register(&mut self, runtime:Arc<dyn ObjectProvider>) -> Result<(),String> {
        let descriptor=runtime.descriptor();
        let id=&descriptor.provider_id;
        if id.trim().is_empty()||self.providers.contains_key(id) {return Err("DUPLICATE_OR_EMPTY_PROVIDER_ID".into())}
        if descriptor.types.is_empty(){return Err("EMPTY_PROVIDER_MANIFEST".into())}
        let mut own=BTreeSet::new();
        for ty in &descriptor.types {
            if ty.type_id.trim().is_empty()||ty.provider_id!=*id||!own.insert(ty.type_id.clone())||self.ownership.contains_key(&ty.type_id) {
                return Err("INVALID_OR_CONFLICTING_TYPE_ID".into());
            }
            if ty.capabilities.is_empty() {return Err("EMPTY_TYPE_CAPABILITIES".into())}
        }
        for ty in &descriptor.types {self.ownership.insert(ty.type_id.clone(),id.clone());}
        self.providers.insert(id.clone(),ProviderSlot{runtime,descriptor,enabled:true});
        self.revision+=1;
        Ok(())
    }
    pub fn unregister(&mut self, id:&str) -> Result<(),String> {
        let slot=self.providers.remove(id).ok_or("PROVIDER_NOT_REGISTERED")?;
        for ty in slot.descriptor.types{self.ownership.remove(&ty.type_id);}
        self.revision+=1;Ok(())
    }
    pub fn set_enabled(&mut self,id:&str,enabled:bool)->Result<(),String>{
        let slot=self.providers.get_mut(id).ok_or("PROVIDER_NOT_REGISTERED")?;
        if slot.enabled!=enabled {slot.enabled=enabled;self.revision+=1;}
        Ok(())
    }
    pub fn revision(&self)->u64{self.revision}
    pub fn snapshot(&self)->RegistrySnapshot{
        let mut providers=Vec::new();let mut types=Vec::new();
        for (id,slot) in &self.providers{
            providers.push(ProviderStatus{provider_id:id.clone(),label:slot.descriptor.label.clone(),version:slot.descriptor.version.clone(),enabled:slot.enabled,type_count:slot.descriptor.types.len()});
            for ty in &slot.descriptor.types{let mut ty=ty.clone();ty.available=slot.enabled;types.push(ty);}
        }
        RegistrySnapshot{revision:self.revision,providers,types}
    }
    pub fn resolve(&self,type_id:&str,provider_id:&str)->Result<&dyn ObjectProvider,String>{
        let slot=self.providers.get(provider_id).ok_or("PROVIDER_MISSING")?;
        if !slot.descriptor.types.iter().any(|t|t.type_id==type_id){return Err("PROVIDER_TYPE_UNSUPPORTED".into())}
        if !slot.enabled {return Err("PROVIDER_DISABLED".into())}
        Ok(slot.runtime.as_ref())
    }
    pub fn status(&self,object:&ObjectRecord)->&'static str{
        match self.resolve(&object.type_id,&object.provider_id){Ok(_)=>"available",Err(ref err) if err.as_str()=="PROVIDER_DISABLED"=>"disabled",Err(ref err) if err.as_str()=="PROVIDER_MISSING"=>"missing",_=>"unsupported"}
    }
    pub fn capabilities(&self,object:&ObjectRecord)->Vec<String>{
        if self.resolve(&object.type_id,&object.provider_id).is_err(){return vec![]}
        self.providers.get(&object.provider_id).and_then(|slot|slot.descriptor.types.iter().find(|ty|ty.type_id==object.type_id))
            .map(|ty|ty.capabilities.clone()).unwrap_or_default()
    }
    pub fn create(&self,type_id:&str)->Result<(String,Value,String),String>{
        let id=self.ownership.get(type_id).ok_or("TYPE_NOT_REGISTERED")?;
        let provider=self.resolve(type_id,id)?;
        let label=self.providers.get(id).and_then(|slot|slot.descriptor.types.iter().find(|t|t.type_id==type_id)).ok_or("TYPE_NOT_REGISTERED")?.label.clone();
        Ok((id.clone(),provider.default_payload(type_id)?,label))
    }
    pub fn default_construction(&self,object:&ObjectRecord)->Result<Option<OperationGraph>,String>{
        Ok(self.resolve(&object.type_id,&object.provider_id)?.default_construction(&object.type_id,&object.payload))
    }
    pub fn geometry(&self,object:&ObjectRecord)->Result<Option<GeometrySource>,String>{
        self.resolve(&object.type_id,&object.provider_id)?.geometry(&object.type_id,&object.payload)
    }
    pub fn direct_set(&self,object:&mut ObjectRecord,dimensions:[f64;3])->Result<(),String>{
        self.resolve(&object.type_id,&object.provider_id)?.direct_set(&object.type_id,&mut object.payload,dimensions)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::primitives::{BOX,PrimitiveProvider};
    #[test] fn builtins_registered_and_unique(){
        let registry=ProviderRegistry::with_builtins();
        let snapshot=registry.snapshot();
        assert_eq!(snapshot.providers.len(),3,"builtin provider roster changed");

        // R1 owns the primitive object roster. Never freeze a pre-F1 list of
        // Box/Cylinder here: the registry must expand without changing this test.
        let mut expected=crate::primitive_definition_registry::definitions().iter()
            .flat_map(|definition|definition.object_types.iter().map(|object|object.type_id.clone()))
            .collect::<BTreeSet<_>>();
        for type_id in [
            crate::providers::scene::GROUP,
            crate::providers::profiles::TYPE_ID,
            crate::providers::profiles::PANEL_TYPE_ID,
            crate::providers::profiles::HANDLE_TYPE_ID,
        ] {
            assert!(expected.insert(type_id.into()),"non-primitive builtin collides: {type_id}");
        }

        let actual=snapshot.types.iter().map(|ty|ty.type_id.clone()).collect::<BTreeSet<_>>();
        assert_eq!(actual.len(),snapshot.types.len(),"built-in type IDs must be unique");
        assert_eq!(actual,expected,"builtin provider types must match the canonical primitive and non-primitive manifests");
        assert_eq!(snapshot.types.len(),snapshot.providers.iter().map(|p|p.type_count).sum::<usize>(),"provider type counts must match snapshot");
        for descriptor in &snapshot.types {
            assert!(descriptor.available,"built-in type disabled: {}",descriptor.type_id);
            let (provider_id,payload,label)=registry.create(&descriptor.type_id)
                .unwrap_or_else(|err|panic!("built-in unavailable: {}: {err}",descriptor.type_id));
            assert_eq!(provider_id,descriptor.provider_id);
            assert_eq!(label,descriptor.label);
            assert!(!payload.is_null(),"built-in default payload missing: {}",descriptor.type_id);
        }
    }
    #[test] fn disabled_provider_preserves_opaque_object_and_recovers(){
        let mut r=ProviderRegistry::with_builtins();let (id,payload,_)=r.create(BOX).unwrap();
        let object=ObjectRecord::create("a".into(),"Box".into(),BOX.into(),id,payload);
        assert!(r.geometry(&object).unwrap().is_some());r.set_enabled(&object.provider_id,false).unwrap();
        assert_eq!(r.status(&object),"disabled");assert!(r.geometry(&object).is_err());
        let bytes=serde_json::to_vec(&object).unwrap();
        r.set_enabled(&object.provider_id,true).unwrap();
        assert_eq!(r.status(&object),"available");assert_eq!(serde_json::to_vec(&object).unwrap(),bytes);
    }
    #[test] fn registry_rejects_type_conflict_transactionally(){
        let mut r=ProviderRegistry::with_builtins();let before=r.snapshot();
        assert!(r.register(Arc::new(PrimitiveProvider)).is_err());assert_eq!(r.snapshot().revision,before.revision);
    }
    #[test] fn unregister_keeps_document_data(){let mut r=ProviderRegistry::with_builtins();let (id,payload,_)=r.create(BOX).unwrap();let obj=ObjectRecord::create("a".into(),"one".into(),BOX.into(),id.clone(),payload);r.unregister(&id).unwrap();assert_eq!(r.status(&obj),"missing");assert!(!obj.payload.is_null());}
    struct ExternalFixture;
    impl ObjectProvider for ExternalFixture {
        fn descriptor(&self)->ProviderDescriptor {ProviderDescriptor{
            provider_id:"test.fixture".into(),label:"Fixture".into(),version:"1".into(),types:vec![
                TypeDescriptor{type_id:"test.fixture.rig".into(),provider_id:"test.fixture".into(),label:"Rig".into(),capabilities:vec!["data.opaque".into()],available:true}
            ]
        }}
        fn default_payload(&self,type_id:&str)->Result<Value,String>{
            if type_id=="test.fixture.rig"{Ok(serde_json::json!({"joints":3}))}else{Err("PROVIDER_TYPE_UNSUPPORTED".into())}
        }
    }
    #[test] fn third_party_rust_provider_registers_without_scene_core_change(){
        let mut r=ProviderRegistry::with_builtins();r.register(Arc::new(ExternalFixture)).unwrap();
        let (id,payload,_)=r.create("test.fixture.rig").unwrap();
        let obj=ObjectRecord::create("fixture".into(),"Rig".into(),"test.fixture.rig".into(),id,payload);
        assert_eq!(r.status(&obj),"available");assert!(r.geometry(&obj).unwrap().is_none());
        assert_eq!(r.capabilities(&obj),vec!["data.opaque".to_string()]);
        r.unregister("test.fixture").unwrap();
        assert_eq!(r.status(&obj),"missing");assert_eq!(obj.payload["joints"],3);
    }

}
