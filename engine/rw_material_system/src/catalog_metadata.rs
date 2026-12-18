//! Host-independent scene catalog admission. Not an execution or storage authority.
/// Scene material catalog is presentation-only; no paths or renderer bindings.
pub fn validate_material_catalog(value:&serde_json::Value,users:&std::collections::HashSet<&str>)->Result<(),String>{
    use std::collections::{HashMap,HashSet};
    use serde_json::Value;
    fn valid_text(v:&Value,max:usize,empty:bool)->bool{v.as_str().is_some_and(|s|s.chars().count()<=max&&(empty||!s.is_empty())&&s==s.trim_matches(|c:char|matches!(c,'\u{0009}'..='\u{000D}'|'\u{0020}'|'\u{00A0}'|'\u{1680}'|'\u{2000}'..='\u{200A}'|'\u{2028}'|'\u{2029}'|'\u{202F}'|'\u{205F}'|'\u{3000}'|'\u{FEFF}'))&&!s.chars().any(|c|c as u32<=31||c=='\u{7f}'))}
    fn folder_id(s:&str)->bool{s.len()==35&&s.starts_with("mf_")&&s.as_bytes()[3..].iter().all(|b|b.is_ascii_digit()||matches!(*b,b'a'..=b'f'))}
    let bad=||"MATERIAL_CATALOG_INVALID".to_owned();
    let obj=value.as_object().ok_or_else(bad)?;
    let folders=value["folders"].as_array().ok_or_else(bad)?;
    let entries=value["entries"].as_array().ok_or_else(bad)?;
    if obj.len()!=3||value["schema"]!="rw.scene.materialCatalog/1"||folders.len()>128||entries.len()>128||folders.is_empty()&&entries.is_empty(){return Err(bad());}
    let mut ids=HashMap::new();let mut siblings=HashSet::new();
    for f in folders{
        let id=f["id"].as_str().ok_or_else(bad)?;
        let parent=if f.get("parentId").is_some_and(Value::is_null){None}else{Some(f["parentId"].as_str().filter(|s|folder_id(s)).ok_or_else(bad)?)};
        let name=f["name"].as_str().ok_or_else(bad)?;
        if f.as_object().map(|o|o.len())!=Some(3)||!folder_id(id)||!valid_text(&f["name"],64,false)||name.contains('/')||name.contains('\\')||name=="."||name==".."||ids.insert(id,parent).is_some()||!siblings.insert((parent,name)){return Err(bad());}
    }
    for &id in ids.keys(){let mut next=Some(id);let mut seen=HashSet::new();while let Some(k)=next{if seen.len()>=8||!seen.insert(k){return Err(bad());}next=*ids.get(k).ok_or_else(bad)?;}}
    let mut seen=HashSet::new();
    for e in entries{
        let id=e["materialId"].as_str().ok_or_else(bad)?;
        let folder=if e.get("folderId").is_some_and(Value::is_null){None}else{Some(e["folderId"].as_str().filter(|s|ids.contains_key(s)).ok_or_else(bad)?)};
        let tags=e["tags"].as_array().ok_or_else(bad)?;
        if e.as_object().map(|o|o.len())!=Some(4)||!users.contains(id)||!seen.insert(id)||tags.len()>12||!tags.iter().all(|t|valid_text(t,32,false))||tags.iter().filter_map(Value::as_str).collect::<HashSet<_>>().len()!=tags.len()||!valid_text(&e["description"],256,true)||folder.is_none()&&tags.is_empty()&&e["description"]==""{return Err(bad());}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn folders_reject_cycles_duplicates_and_missing_members() {
        let a=format!("mf_{}","a".repeat(32));let b=format!("mf_{}","b".repeat(32));
        let users=std::collections::HashSet::from(["user:steel"]);
        let valid=json!({"schema":"rw.scene.materialCatalog/1","folders":[{"id":a,"parentId":null,"name":"Metals"},{"id":b,"parentId":a,"name":"Steel"}],"entries":[{"materialId":"user:steel","folderId":b,"tags":["marine"],"description":""}]});
        assert!(validate_material_catalog(&valid,&users).is_ok());
        let mut bad=valid.clone();bad["folders"][0]["parentId"]=json!(b);assert!(validate_material_catalog(&bad,&users).is_err());
        let mut bad=valid.clone();bad["entries"][0]["materialId"]=json!("user:missing");assert!(validate_material_catalog(&bad,&users).is_err());
        let mut bad=valid.clone();bad["folders"][1]["parentId"]=serde_json::Value::Null;bad["folders"][1]["name"]=json!("Metals");assert!(validate_material_catalog(&bad,&users).is_err());
        let mut bad=valid.clone();bad["entries"][0]["tags"]=json!(["marine","marine"]);assert!(validate_material_catalog(&bad,&users).is_err());
    }
}
