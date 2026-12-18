//! RW_2D_PRECONSTRUCTION / C1.1.
//! Native parity implementation of ui/curve2d.js. This is a **derived** curve
//! evaluator, not a second authored document, Profile2D resolver or mesh path.
//! Artist-controlled tension and authored Bezier handles are forbidden.
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

const COORDINATE_LIMIT: f64 = 1.0e9;
const DEGENERATE_EDGE_MM: f64 = 1.0e-6;
const MAX_AUTHORED_POINTS: usize = 256;
const MAX_SUBDIVISION_DEPTH: u32 = 12;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PointBehavior { Sharp, Smooth }

/// One authored point. Controls/tension are intentionally NOT fields here.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CurvePoint2D {
    pub point_uid: String,
    pub u: f64,
    pub v: f64,
    pub behavior: PointBehavior,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CurveSegment2D {
    pub kind: String,
    pub segment_uid: String,
    pub start_uid: String,
    pub end_uid: String,
    pub p0: [f64; 2],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub c1: Option<[f64; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub c2: Option<[f64; 2]>,
    pub p3: [f64; 2],
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Curve2D {
    pub kind: String,
    pub closed: bool,
    pub segments: Vec<CurveSegment2D>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CurveSample2D {
    pub point_uid: String,
    pub u: f64,
    pub v: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct SampleOptions {
    /// Derived geometric quality setting, not an authored smoothing parameter.
    pub chord_error_mm: f64,
    pub max_points: usize,
}
impl Default for SampleOptions {
    fn default() -> Self { Self { chord_error_mm: 0.05, max_points: 8192 } }
}

fn valid_coordinate(value: f64) -> bool {
    value.is_finite() && value.abs() <= COORDINATE_LIMIT
}
fn coord(p: &CurvePoint2D) -> [f64; 2] { [p.u, p.v] }
fn add(a: [f64; 2], b: [f64; 2]) -> [f64; 2] { [a[0] + b[0], a[1] + b[1]] }
fn sub(a: [f64; 2], b: [f64; 2]) -> [f64; 2] { [a[0] - b[0], a[1] - b[1]] }
fn mul(a: [f64; 2], s: f64) -> [f64; 2] { [a[0] * s, a[1] * s] }
fn distance(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

fn validate_curve_points_limit(points: &[CurvePoint2D], closed: bool, limit: usize) -> Result<(), String> {
    let minimum = if closed { 3 } else { 2 };
    if points.len() < minimum || points.len() > limit {
        return Err("CURVE2D_POINT_COUNT".into());
    }
    let mut uids = BTreeSet::new();
    for (index, p) in points.iter().enumerate() {
        if p.point_uid.is_empty() || !uids.insert(p.point_uid.as_str()) {
            return Err("CURVE2D_POINT_UID".into());
        }
        if !valid_coordinate(p.u) || !valid_coordinate(p.v) {
            return Err("CURVE2D_POINT_COORDINATE".into());
        }
        if index > 0 && distance(coord(&points[index - 1]), coord(p)) < DEGENERATE_EDGE_MM {
            return Err("CURVE2D_DEGENERATE_SEGMENT".into());
        }
    }
    if closed && distance(coord(&points[0]), coord(&points[points.len() - 1])) < DEGENERATE_EDGE_MM {
        return Err("CURVE2D_DEGENERATE_SEGMENT".into());
    }
    Ok(())
}

/// Non-uniform centripetal Catmull–Rom derivative, alpha = 0.5 FIXED.
/// Mathematically identical to ui/curve2d.js::derivative; no tension setting.
fn derivative(points: &[CurvePoint2D], index: usize, closed: bool) -> [f64; 2] {
    let n = points.len();
    let p = coord(&points[index]);
    if !closed && (index == 0 || index == n - 1) {
        let other = coord(&points[if index == 0 { 1 } else { n - 2 }]);
        let delta = if index == 0 { sub(other, p) } else { sub(p, other) };
        return mul(delta, 1.0 / distance(other, p).sqrt());
    }
    let previous = coord(&points[(index + n - 1) % n]);
    let next = coord(&points[(index + 1) % n]);
    let dt0 = distance(previous, p).sqrt();
    let dt1 = distance(p, next).sqrt();
    let term0 = mul(sub(p, previous), 1.0 / dt0);
    let term1 = mul(sub(next, previous), 1.0 / (dt0 + dt1));
    let term2 = mul(sub(next, p), 1.0 / dt1);
    add(sub(term0, term1), term2)
}

pub fn validate_curve_points(points: &[CurvePoint2D], closed: bool) -> Result<(), String> {
    validate_curve_points_limit(points, closed, MAX_AUTHORED_POINTS)
}

pub fn build_curve2d(points: &[CurvePoint2D], closed: bool) -> Result<Curve2D, String> {
    build_curve2d_limit(points, closed, MAX_AUTHORED_POINTS)
}

/// Internal derived boundary: expands per-corner arcs without changing authored point limits.
pub(crate) fn build_derived_curve2d(points: &[CurvePoint2D], closed: bool) -> Result<Curve2D, String> {
    build_curve2d_limit(points, closed, 8192)
}
fn build_curve2d_limit(points: &[CurvePoint2D], closed: bool, limit: usize) -> Result<Curve2D, String> {
    validate_curve_points_limit(points, closed, limit)?;
    let segment_count = if closed { points.len() } else { points.len() - 1 };
    let mut segments = Vec::with_capacity(segment_count);
    for i in 0..segment_count {
        let j = (i + 1) % points.len();
        let a = &points[i];
        let b = &points[j];
        let p0 = coord(a);
        let p3 = coord(b);
        let segment_uid = format!("{}__{}", a.point_uid, b.point_uid);
        if a.behavior == PointBehavior::Sharp && b.behavior == PointBehavior::Sharp {
            segments.push(CurveSegment2D {
                kind: "line".into(), segment_uid, start_uid: a.point_uid.clone(),
                end_uid: b.point_uid.clone(), p0, c1: None, c2: None, p3,
            });
            continue;
        }
        let dt = distance(p0, p3).sqrt();
        let d0 = if a.behavior == PointBehavior::Smooth { derivative(points, i, closed) }
            else { mul(sub(p3, p0), 1.0 / dt) };
        let d1 = if b.behavior == PointBehavior::Smooth { derivative(points, j, closed) }
            else { mul(sub(p3, p0), 1.0 / dt) };
        let c1 = add(p0, mul(d0, dt / 3.0));
        let c2 = sub(p3, mul(d1, dt / 3.0));
        segments.push(CurveSegment2D {
            kind: "cubic".into(), segment_uid, start_uid: a.point_uid.clone(),
            end_uid: b.point_uid.clone(), p0, c1: Some(c1), c2: Some(c2), p3,
        });
    }
    Ok(Curve2D { kind: "Curve2D".into(), closed, segments })
}

fn midpoint(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]
}
fn point_line_distance(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let d = sub(b, a);
    let len = d[0].hypot(d[1]);
    if len < 1.0e-12 { return distance(p, a); }
    (d[0] * (a[1] - p[1]) - d[1] * (a[0] - p[0])).abs() / len
}
fn subdivide(
    p0: [f64; 2], c1: [f64; 2], c2: [f64; 2], p3: [f64; 2],
    threshold: f64, depth: u32, out: &mut Vec<[f64; 2]>, limit: usize,
) -> Result<(), String> {
    if depth >= MAX_SUBDIVISION_DEPTH ||
        point_line_distance(c1, p0, p3).max(point_line_distance(c2, p0, p3)) <= threshold {
        out.push(p3);
        // Check *during* adaptive subdivision to avoid large allocations.
        if out.len() > limit { return Err("CURVE2D_POINT_LIMIT".into()); }
        return Ok(());
    }
    let a = midpoint(p0, c1);
    let b = midpoint(c1, c2);
    let c = midpoint(c2, p3);
    let d = midpoint(a, b);
    let e = midpoint(b, c);
    let mid = midpoint(d, e);
    subdivide(p0, a, d, mid, threshold, depth + 1, out, limit)?;
    subdivide(mid, e, c, p3, threshold, depth + 1, out, limit)
}

pub fn sample_curve2d(curve: &Curve2D, options: SampleOptions) -> Result<Vec<CurveSample2D>, String> {
    if curve.kind != "Curve2D" || curve.segments.is_empty() {
        return Err("CURVE2D_INVALID_CURVE".into());
    }
    if !valid_coordinate(options.chord_error_mm) || options.chord_error_mm <= 0.0 ||
        options.chord_error_mm > 100.0 || options.max_points < 2 {
        return Err("CURVE2D_QUALITY_INVALID".into());
    }
    let first = &curve.segments[0];
    let mut result = vec![CurveSample2D {
        point_uid: first.start_uid.clone(), u: first.p0[0], v: first.p0[1],
    }];
    for (segment_index, segment) in curve.segments.iter().enumerate() {
        let mut sampled = Vec::new();
        match segment.kind.as_str() {
            "line" => sampled.push(segment.p3),
            "cubic" => {
                let c1 = segment.c1.ok_or("CURVE2D_INVALID_CURVE")?;
                let c2 = segment.c2.ok_or("CURVE2D_INVALID_CURVE")?;
                // Independent of UID generation; any point budget excess is an error.
                subdivide(segment.p0, c1, c2, segment.p3,
                    options.chord_error_mm, 0, &mut sampled, options.max_points)?;
            },
            _ => return Err("CURVE2D_SEGMENT_KIND".into()),
        }
        for (sample_index, &p) in sampled.iter().enumerate() {
            let is_segment_end = sample_index + 1 == sampled.len();
            if curve.closed && segment_index + 1 == curve.segments.len() && is_segment_end {
                continue; // last end = first point, do not duplicate its authored UID
            }
            let uid = if is_segment_end { segment.end_uid.clone() }
                else { format!("{}__sample_{}", segment.segment_uid, sample_index) };
            result.push(CurveSample2D { point_uid: uid, u: p[0], v: p[1] });
            if result.len() > options.max_points { return Err("CURVE2D_POINT_LIMIT".into()); }
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    fn point(uid: &str, u: f64, v: f64, behavior: PointBehavior) -> CurvePoint2D {
        CurvePoint2D { point_uid: uid.into(), u, v, behavior }
    }
    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() <= 5.0e-10 + 1.0e-12 * a.abs().max(b.abs())
    }
    fn coordinate_equal(actual: &Value, expected: &Value) {
        let a = actual.as_f64().expect("numeric coordinate");
        let b = expected.as_f64().expect("numeric fixture");
        assert!(near(a, b), "Curve2D parity: Rust={a:?}, JS={b:?}");
    }
    fn compare_coords(actual: &[f64; 2], expected: &Value) {
        let coordinates = expected.as_array().expect("pair");
        assert_eq!(coordinates.len(), 2);
        coordinate_equal(&json!(actual[0]), &coordinates[0]);
        coordinate_equal(&json!(actual[1]), &coordinates[1]);
    }
    #[test]
    fn js_rust_parity_from_shared_fixtures() {
        let document: Value = serde_json::from_str(include_str!(
            "../../../doc/EXAMPLES/RW_CURVE2D_C1_1_PARITY_FIXTURES.json"
        )).expect("valid shared JS fixture");
        assert_eq!(document["contract"].as_str().unwrap(), "RW_CURVE2D_C1_1_PARITY_1.0");
        let cases = document["cases"].as_array().unwrap();
        assert!(cases.len() >= 8);
        for case in cases {
            let label = case["name"].as_str().unwrap();
            let authored: Vec<CurvePoint2D> = serde_json::from_value(case["authored"].clone()).unwrap();
            let closed = case["closed"].as_bool().unwrap();
            let curve = build_curve2d(&authored, closed).unwrap_or_else(|e| panic!("{label}: {e}"));
            let expected_segments = case["expected"]["segments"].as_array().unwrap();
            assert_eq!(curve.segments.len(), expected_segments.len(), "{label} segment count");
            for (segment, expected) in curve.segments.iter().zip(expected_segments) {
                assert_eq!(segment.kind.as_str(), expected["kind"].as_str().unwrap(), "{label} segment kind");
                assert_eq!(segment.segment_uid.as_str(), expected["segmentUid"].as_str().unwrap(), "{label} segment UID");
                assert_eq!(segment.start_uid.as_str(), expected["startUid"].as_str().unwrap(), "{label} start UID");
                assert_eq!(segment.end_uid.as_str(), expected["endUid"].as_str().unwrap(), "{label} end UID");
                compare_coords(&segment.p0, &expected["p0"]);
                compare_coords(&segment.p3, &expected["p3"]);
                if let Some(c) = segment.c1 { compare_coords(&c, &expected["c1"]); }
                else { assert!(expected.get("c1").is_none()); }
                if let Some(c) = segment.c2 { compare_coords(&c, &expected["c2"]); }
                else { assert!(expected.get("c2").is_none()); }
            }
            let samples = sample_curve2d(&curve, SampleOptions {
                chord_error_mm: case["chordErrorMm"].as_f64().unwrap(),
                max_points: case["maxPoints"].as_u64().unwrap() as usize,
            }).unwrap_or_else(|e| panic!("{label}: {e}"));
            let expected_samples = case["expected"]["samples"].as_array().unwrap();
            assert_eq!(samples.len(), expected_samples.len(), "{label} sample count");
            for (sample, expected) in samples.iter().zip(expected_samples) {
                assert_eq!(sample.point_uid, expected["pointUid"], "{label} sample UID");
                coordinate_equal(&json!(sample.u), &expected["u"]);
                coordinate_equal(&json!(sample.v), &expected["v"]);
            }
            for authored_point in &authored {
                let matched: Vec<_> = samples.iter().filter(|p| p.point_uid == authored_point.point_uid).collect();
                assert_eq!(matched.len(), 1, "{label} pointUid {} preserved once", authored_point.point_uid);
                assert!(near(matched[0].u, authored_point.u) && near(matched[0].v, authored_point.v));
            }
        }
    }
    #[test]
    fn rejects_tension_user_handles_and_unknown_authoring_fields() {
        for key in ["tension", "handleIn", "handleOut", "controlPoints"] {
            let mut bad = json!({"pointUid":"p","u":0.0,"v":1.0,"behavior":"smooth"});
            bad[key] = json!(0.5);
            assert!(serde_json::from_value::<CurvePoint2D>(bad).is_err(), "{key}");
        }
        assert!(serde_json::from_value::<CurvePoint2D>(
            json!({"pointUid":"a","u":0,"v":0,"behavior":"fillet"})
        ).is_err());
    }
    #[test]
    fn authored_validation_and_sampling_budget() {
        let a = point("a",0.0,0.0,PointBehavior::Sharp);
        let b = point("b",10.0,15.0,PointBehavior::Smooth);
        let c = point("c",20.0,0.0,PointBehavior::Sharp);
        assert_eq!(validate_curve_points(&[a.clone(), a.clone()], false).unwrap_err(), "CURVE2D_POINT_UID");
        let mut bad_b = b.clone(); bad_b.u = a.u; bad_b.v = a.v;
        assert_eq!(validate_curve_points(&[a.clone(), bad_b], false).unwrap_err(), "CURVE2D_DEGENERATE_SEGMENT");
        assert_eq!(validate_curve_points(&[a.clone(), b.clone()], true).unwrap_err(), "CURVE2D_POINT_COUNT");
        let mut infinite = b.clone(); infinite.u = f64::INFINITY;
        assert_eq!(validate_curve_points(&[a.clone(), infinite], false).unwrap_err(), "CURVE2D_POINT_COORDINATE");
        let curve = build_curve2d(&[a, b, c], false).unwrap();
        assert_eq!(sample_curve2d(&curve, SampleOptions {max_points:2,..Default::default()}).unwrap_err(),"CURVE2D_POINT_LIMIT");
        assert_eq!(sample_curve2d(&curve, SampleOptions {chord_error_mm:0.0,..Default::default()}).unwrap_err(),"CURVE2D_QUALITY_INVALID");
    }
    #[test]
    fn smooth_tangents_share_one_derivative_across_segments() {
        let points = vec![
            point("a",0.0,0.0,PointBehavior::Sharp),
            point("b",12.0,20.0,PointBehavior::Smooth),
            point("c",28.0,-5.0,PointBehavior::Smooth),
            point("d",43.0,7.0,PointBehavior::Sharp),
        ];
        let curve = build_curve2d(&points, false).unwrap();
        let left = &curve.segments[0];
        let right = &curve.segments[1];
        let left_dt = distance(left.p0, left.p3).sqrt();
        let right_dt = distance(right.p0, right.p3).sqrt();
        let tangent_left = mul(sub(left.p3,left.c2.unwrap()), 3.0 / left_dt);
        let tangent_right = mul(sub(right.c1.unwrap(),right.p0), 3.0 / right_dt);
        assert!(near(tangent_left[0],tangent_right[0]));
        assert!(near(tangent_left[1],tangent_right[1]));
    }
}
