//! C1.2 native acceptance fixtures for the *complete* authored Profile2D pipeline.
//! JS generates golden contours; Rust must resolve equivalent topology, preserve
//! source identity, and create watertight Extrude meshes from every valid region.
//! No special geometry code here: this exercises the production resolver/mesher.
use crate::profile2d::{self, Profile2D, ResolvedLoop};
use crate::{extrude2d, Mesh, Vec3};
use serde_json::Value;
use std::collections::BTreeMap;

fn close(a: f64, b: f64) -> bool {
    (a-b).abs() <= 1.0e-8 + 1.0e-12*a.abs().max(b.abs())
}
fn vertex_matches(loop_data: &ResolvedLoop, expected: &Value, offset: usize, reversed: bool) -> bool {
    let p = expected.as_array().expect("fixture loop points");
    if loop_data.points.len() != p.len() { return false }
    for j in 0..p.len() {
        let index = if reversed {(offset+p.len()-j)%p.len()}else{(offset+j)%p.len()};
        let found = &loop_data.points[index];
        let want = &p[j];
        if !close(found.u, want["u"].as_f64().expect("u")) ||
           !close(found.v, want["v"].as_f64().expect("v")) { return false }
        // Authored and derived source UIDs are preserved when the geometry has
        // not been recomposed by Boolean clipping. Reordered rings retain geometry,
        // but generated region_N point suffixes may depend on canonical start.
        if !found.point_uid.starts_with("region_") && found.point_uid != want["pointUid"].as_str().unwrap() {
            return false;
        }
    }
    true
}
fn equivalent_loop(actual: &ResolvedLoop, expected: &Value) -> bool {
    let want = &expected["points"];
    let len = actual.points.len();
    len == want.as_array().expect("fixture points").len() &&
       (0..len).any(|offset| vertex_matches(actual,want,offset,false) || vertex_matches(actual,want,offset,true))
}
fn ring_area(points: &Value) -> f64 {
    let p = points.as_array().expect("loop points array");
    p.iter().enumerate().map(|(i,point)| {
        let q=&p[(i+1)%p.len()];
        point["u"].as_f64().unwrap()*q["v"].as_f64().unwrap() -
        q["u"].as_f64().unwrap()*point["v"].as_f64().unwrap()
    }).sum::<f64>().abs()*0.5
}
fn expected_area(regions: &[Value]) -> f64 {
    regions.iter().map(|r| {
        ring_area(&r["outerLoop"]["points"]) -
        r["holes"].as_array().unwrap().iter().map(|h|ring_area(&h["points"])).sum::<f64>()
    }).sum()
}
fn signed_mesh_volume(mesh: &Mesh) -> f64 {
    fn triple(p:Vec3,q:Vec3,r:Vec3)->f64 {
        p.x*(q.y*r.z-q.z*r.y) + p.y*(q.z*r.x-q.x*r.z) + p.z*(q.x*r.y-q.y*r.x)
    }
    mesh.faces.iter().map(|face| {
        let a=mesh.vertices[face[0] as usize];
        let b=mesh.vertices[face[1] as usize];
        let c=mesh.vertices[face[2] as usize];
        triple(a,b,c)/6.0
    }).sum()
}

#[test]
fn js_rust_profile_curve_boolean_extrude_parity() {
    let data: Value = serde_json::from_str(include_str!(
        "../../../doc/EXAMPLES/RW_CURVE2D_C1_2_PROFILE_REGION_FIXTURES.json"
    )).expect("C1.2 JS reference fixtures parse");
    assert_eq!(data["contract"].as_str().unwrap(),"RW_CURVE2D_C1_2_PROFILE_REGION_1.0");
    let cases=data["cases"].as_array().expect("C1.2 fixture cases");
    assert!(cases.len()>=10,"must cover mixed behavior, hole, islands and errors");
    for case in cases {
        let name=case["name"].as_str().expect("fixture name");
        let source: Profile2D=serde_json::from_value(case["authored"].clone())
            .unwrap_or_else(|e|panic!("{name}: deserialization: {e}"));
        let snapshot=source.clone();
        let computed=profile2d::resolve(&source,&BTreeMap::new());
        assert_eq!(source,snapshot,"{name}: evaluation must not mutate authoring");
        if let Some(expected_error)=case["expectedError"].as_str(){
            assert_eq!(computed.unwrap_err(),expected_error,"{name}: expected diagnostic");
            continue;
        }
        let result=computed.unwrap_or_else(|e|panic!("{name}: native Profile2D: {e}"));
        let expected=case["expected"]["regions"].as_array().expect("regions");
        assert_eq!(result.regions.len(),expected.len(),"{name}: region count");
        for reference in expected {
            let matched=result.regions.iter().find(|actual|{
                equivalent_loop(&actual.outer_loop,&reference["outerLoop"]) &&
                actual.holes.len()==reference["holes"].as_array().unwrap().len() &&
                reference["holes"].as_array().unwrap().iter().all(|hole|actual.holes.iter().any(|h|equivalent_loop(h,hole)))
            });
            assert!(matched.is_some(),"{name}: contour/UID/holes mismatch against JS reference");
        }
        let depth=case["depthMm"].as_f64().expect("extrusion depth");
        let mesh=extrude2d::extrude_regions(&result.regions,depth)
            .unwrap_or_else(|e|panic!("{name}: Extrude: {e}"));
        let audit=mesh.audit();
        assert_eq!(audit.boundary_edges,0,"{name}: open boundary: {audit:?}");
        assert_eq!(audit.nonmanifold_edges,0,"{name}: nonmanifold: {audit:?}");
        assert_eq!(audit.inconsistent_edges,0,"{name}: incorrect winding: {audit:?}");
        assert_eq!(audit.degenerate_faces,0,"{name}: degenerate faces: {audit:?}");
        assert_eq!(audit.invalid_indices,0,"{name}: invalid mesh indices: {audit:?}");
        let want=expected_area(expected)*depth;
        let got=signed_mesh_volume(&mesh).abs();
        assert!((got-want).abs() <= want*1.0e-5+1.0e-5,
            "{name}: volume conservation failed: mesh={got}, contour*depth={want}");
    }
}
