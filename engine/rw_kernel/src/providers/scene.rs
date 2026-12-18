use serde_json::{Value,json};
use crate::provider_registry::{ObjectProvider,ProviderDescriptor,TypeDescriptor};
pub const GROUP:&str="rw.scene.group";
pub const ID:&str="rw.provider.scene";
pub struct SceneProvider;
impl ObjectProvider for SceneProvider {
    fn descriptor(&self)->ProviderDescriptor{ProviderDescriptor{provider_id:ID.into(),label:"Scene Structure".into(),version:"0.3.1".into(),types:vec![
        TypeDescriptor{type_id:GROUP.into(),provider_id:ID.into(),label:"Group".into(),capabilities:vec!["hierarchy".into()],available:true}
    ]}}
    fn default_payload(&self,type_id:&str)->Result<Value,String>{if type_id==GROUP{Ok(json!({}))}else{Err("PROVIDER_TYPE_UNSUPPORTED".into())}}
}
