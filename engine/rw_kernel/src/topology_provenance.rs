//! II3-B2B3-A: ACK-based, renderer-neutral CAD topology publication lineage.
//!
//! This is a history of *published* authored features, not a claim that CSG,
//! Extrude or Sweep preserve an edge. Unknown construction stays unresolved.
//! The accepted baseline must come from GeometryEvaluator::acknowledge, never
//! from a speculative or rejected evaluation, native read or transient preview.
use std::collections::{BTreeMap,BTreeSet};
use crate::semantic_topology::{EvaluatedFeature,EvaluatedTopology};

pub const LINEAGE_SCHEMA:&str="rw.kernel.topology.lineage/1";

#[derive(Clone,Debug,PartialEq,Eq,serde::Serialize)]
#[serde(rename_all="camelCase")]
pub struct TopologyLineage {
    pub schema:&'static str,
    /// INITIAL / TRACKED / REPLACED_SOURCE / UNRESOLVED_LINEAGE.
    pub status:&'static str,
    pub reason:Option<&'static str>,
    pub previous_body_uid:Option<String>,
    pub previous_construction_uid:Option<String>,
    pub previous_instance_uid:Option<String>,
    /// Feature UIDs in both acknowledged and current canonical publications.
    pub retained:Vec<String>,
    /// Published now but absent from the last ACK; not necessarily newly authored.
    pub newly_published:Vec<String>,
    /// Previously published but absent now; not a document-level deletion claim.
    pub no_longer_published:Vec<String>,
    /// Last ACK was resolved, but the current operation cannot prove a rebind.
    pub unresolved_previous:Vec<String>,
}

fn features_by_uid(snapshot:&EvaluatedTopology)->Result<BTreeMap<&str,(&str,&str)>,String>{
    if snapshot.features.len()>256{return Err("RW_KERNEL_LINEAGE_FEATURE_BUDGET".into())}
    let mut map=BTreeMap::new();
    for feature in &snapshot.features {
        if feature.uid.is_empty() || map.insert(feature.uid.as_str(),(feature.kind,feature.role)).is_some(){
            return Err("RW_KERNEL_LINEAGE_DUPLICATE_OR_EMPTY_UID".into())
        }
    }
    Ok(map)
}

fn known(snapshot:&EvaluatedTopology)->bool {
    snapshot.status=="RESOLVED" && snapshot.body_uid.is_some() && snapshot.construction_uid.is_some()
}

/// Feature comparison is keyed ONLY by authored UIDs. Triangle numbers,
/// geometry positions and mesh cache hashes must never participate.
/// When lineage cannot be proven, do not issue a false old->new mapping.
/// Unknown previous features are marked unresolved, not retired.
pub fn classify_publication_lineage(
    previous:Option<&EvaluatedTopology>,current:&EvaluatedTopology
)->Result<TopologyLineage,String>{
    let previous_map=previous.map(features_by_uid).transpose()?;
    let current_map=features_by_uid(current)?;
    let mut result=TopologyLineage{
        schema:LINEAGE_SCHEMA,status:"UNRESOLVED_LINEAGE",reason:None,
        previous_body_uid:previous.and_then(|p|p.body_uid.clone()),
        previous_construction_uid:previous.and_then(|p|p.construction_uid.clone()),
        previous_instance_uid:previous.and_then(|p|p.instance_uid.clone()),
        retained:Vec::new(),newly_published:Vec::new(),no_longer_published:Vec::new(),unresolved_previous:Vec::new(),
    };
    if !known(current) {
        result.reason=Some("CURRENT_TOPOLOGY_UNRESOLVED");
        if let (Some(old),Some(known_old))=(previous,previous_map.as_ref()) {
            if known(old){result.unresolved_previous=known_old.keys().map(|s|(*s).to_owned()).collect();}
        }
        return Ok(result);
    }
    let Some(old)=previous else {
        result.status="INITIAL";
        result.newly_published=current_map.keys().map(|s|(*s).to_owned()).collect();
        return Ok(result);
    };
    if !known(old) {
        result.reason=Some("PREVIOUS_TOPOLOGY_UNRESOLVED");
        result.newly_published=current_map.keys().map(|s|(*s).to_owned()).collect();
        return Ok(result);
    }
    let old_map=previous_map.as_ref().ok_or("RW_KERNEL_LINEAGE_BASE_MISSING")?;
    let same_owner=old.body_uid==current.body_uid && old.construction_uid==current.construction_uid
        && old.instance_uid==current.instance_uid;
    result.status=if same_owner{"TRACKED"}else{"REPLACED_SOURCE"};
    if !same_owner {result.reason=Some("AUTHORING_SCOPE_REPLACED");}
    for (uid,descriptor) in &current_map {
        if same_owner && old_map.get(uid)==Some(descriptor){result.retained.push((*uid).to_owned());}
        else{result.newly_published.push((*uid).to_owned());}
    }
    let retained:BTreeSet<&str>=result.retained.iter().map(String::as_str).collect();
    for uid in old_map.keys() {
        if !retained.contains(uid){result.no_longer_published.push((*uid).to_owned());}
    }
    Ok(result)
}

/// Explicit publication exit used for hidden and removed objects alike.
/// The evaluator does not know which one occurred; it must not claim an
/// authored feature was permanently deleted.
#[derive(Clone,Debug,PartialEq,Eq,serde::Serialize)]
#[serde(rename_all="camelCase")]
pub struct TopologyPublicationExit {
    pub object_id:String,
    pub status:&'static str,
    pub previous_feature_uids:Vec<String>,
}
pub fn publication_exit(object_id:&str,previous:&EvaluatedTopology)->TopologyPublicationExit {
    TopologyPublicationExit{object_id:object_id.to_owned(),status:"NO_LONGER_PUBLISHED",
      previous_feature_uids:if known(previous){previous.features.iter().map(|f:&EvaluatedFeature|f.uid.clone()).collect()}else{Vec::new()}}
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::semantic_topology::{evaluated_primitive_topology,OwnedTopologyScope};
    fn owner(node:&str)->OwnedTopologyScope{OwnedTopologyScope{body_uid:"body".into(),construction_uid:node.into(),instance_uid:Some("instance".into())}}
    fn box_view(node:&str,dimension:f64)->EvaluatedTopology{
        evaluated_primitive_topology(Some(&owner(node)),"box",[dimension,10.,10.]).unwrap()
    }
    #[test] fn initial_and_resize_retain_18_authored_features(){
        let first=box_view("primitive",20.);
        let initial=classify_publication_lineage(None,&first).unwrap();
        assert_eq!(initial.status,"INITIAL");assert_eq!(initial.newly_published.len(),18);
        let resize=classify_publication_lineage(Some(&first),&box_view("primitive",40.)).unwrap();
        assert_eq!(resize.status,"TRACKED");assert_eq!(resize.retained.len(),18);
        assert!(resize.newly_published.is_empty());assert!(resize.no_longer_published.is_empty());
    }
    #[test] fn replacing_construction_node_never_rebinds_similar_faces(){
        let replaced=classify_publication_lineage(Some(&box_view("primitive",10.)),&box_view("replacement",10.)).unwrap();
        assert_eq!(replaced.status,"REPLACED_SOURCE");assert!(replaced.retained.is_empty());
        assert_eq!(replaced.newly_published.len(),18);assert_eq!(replaced.no_longer_published.len(),18);
    }
    #[test] fn changing_instance_qualification_never_reuses_selected_edge_identity(){
        let old=box_view("primitive",10.);
        let mut moved=old.clone();moved.instance_uid=Some("other-instance".into());
        let lineage=classify_publication_lineage(Some(&old),&moved).unwrap();
        assert_eq!(lineage.status,"REPLACED_SOURCE");assert!(lineage.retained.is_empty());
        assert_eq!(lineage.previous_instance_uid.as_deref(),Some("instance"));
    }
    #[test] fn csg_unknown_does_not_claim_primitive_retired(){
        let old=box_view("primitive",10.);
        let current=evaluated_primitive_topology(Some(&owner("csg")),"csg",[20.,20.,20.]).unwrap();
        let lineage=classify_publication_lineage(Some(&old),&current).unwrap();
        assert_eq!(lineage.status,"UNRESOLVED_LINEAGE");assert_eq!(lineage.unresolved_previous.len(),18);
        assert!(lineage.no_longer_published.is_empty());assert!(lineage.retained.is_empty());
    }
    #[test] fn unknown_previous_is_not_proof_of_identity(){
        let old=evaluated_primitive_topology(None,"sweep",[1.;3]).unwrap();
        let lineage=classify_publication_lineage(Some(&old),&box_view("primitive",10.)).unwrap();
        assert_eq!(lineage.status,"UNRESOLVED_LINEAGE");assert!(lineage.retained.is_empty());
    }
    #[test] fn publication_exit_is_not_permanent_deletion(){
        let e=publication_exit("obj",&box_view("primitive",10.));
        assert_eq!(e.status,"NO_LONGER_PUBLISHED");assert_eq!(e.previous_feature_uids.len(),18);
    }
}
