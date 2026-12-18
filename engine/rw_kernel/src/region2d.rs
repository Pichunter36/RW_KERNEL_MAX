//! SP2D-B3 native planar Region2D: union of ADD polygons minus union of SUBTRACT.
//! Evaluated semantic circles and ellipses arrive as temporary sampled contours.
//! This module owns derived Boolean topology only: authored shape UIDs/AST never change.
//! No triangle-mesh CSG, hidden CAD solver, or persisted intersection vertices.
use std::collections::{BTreeMap,BTreeSet};

pub type Pt = [f64; 2];
#[derive(Clone, Debug, PartialEq)]
pub struct Component {pub operation:String,pub points:Vec<Pt>}
#[derive(Clone, Debug, PartialEq)]
pub struct Region {pub outer:Vec<Pt>,pub holes:Vec<Vec<Pt>>}
fn minus(a:Pt,b:Pt)->Pt {[a[0]-b[0],a[1]-b[1]]}
fn cross(a:Pt,b:Pt)->f64 {a[0]*b[1]-a[1]*b[0]}
fn between(v:f64)->bool {(-1e-9..=1.0+1e-9).contains(&v)}
fn clamp(v:f64)->f64 {v.clamp(0.,1.)}
fn along(a:Pt,b:Pt,t:f64)->Pt {[a[0]+(b[0]-a[0])*t,a[1]+(b[1]-a[1])*t]}
fn area(poly:&[Pt])->f64{poly.iter().enumerate().map(|(i,p)|cross(*p,poly[(i+1)%poly.len()])).sum::<f64>()*0.5}
fn inside(poly:&[Pt],p:Pt)->bool{
 let mut yes=false;for i in 0..poly.len(){let a=poly[i];let b=poly[(i+1)%poly.len()];
  if (a[1]>p[1])!=(b[1]>p[1])&&p[0]<(b[0]-a[0])*(p[1]-a[1])/(b[1]-a[1])+a[0]{yes=!yes;}
 }yes
}
fn splits(a:Pt,b:Pt,c:Pt,d:Pt,tol:f64)->Result<Vec<(Option<f64>,Option<f64>)>,String>{
 let r=minus(b,a);let s=minus(d,c);let ca=minus(c,a);let det=cross(r,s);
 if det.abs()>tol*tol{
  let t=cross(ca,s)/det;let u=cross(ca,r)/det;
  return Ok(if between(t)&&between(u){vec![(Some(clamp(t)),Some(clamp(u)))]}else{vec![]});
 }
 let len=r[0].hypot(r[1]);if cross(ca,r).abs()>tol*len{return Ok(vec![])}
 let rr=r[0]*r[0]+r[1]*r[1];let ss=s[0]*s[0]+s[1]*s[1];
 if rr<tol*tol||ss<tol*tol{return Err("PROFILE2D_BOOLEAN_DEGENERATE_EDGE".into())}
 let mut out=vec![];
 for p in [c,d]{let t=((p[0]-a[0])*r[0]+(p[1]-a[1])*r[1])/rr;
  if between(t){out.push((Some(clamp(t)),None));}}
 for p in [a,b]{let t=((p[0]-c[0])*s[0]+(p[1]-c[1])*s[1])/ss;
  if between(t){out.push((None,Some(clamp(t))));}}
 Ok(out)
}
#[derive(Clone)]struct Edge{a:Pt,b:Pt,ts:Vec<f64>}
#[derive(Clone)]struct Piece{a:Pt,ka:(i64,i64),kb:(i64,i64)}
fn key(p:Pt,tol:f64)->Result<(i64,i64),String>{
 let x=(p[0]/tol).round();let y=(p[1]/tol).round();
 if x.abs()>i64::MAX as f64*0.5||y.abs()>i64::MAX as f64*0.5{return Err("PROFILE2D_BOOLEAN_COORDINATE_LIMIT".into())}
 Ok((x as i64,y as i64))
}
fn canonical_start(poly:&[Pt])->Vec<Pt>{
 let best=(0..poly.len()).min_by(|&i,&j|poly[i][0].total_cmp(&poly[j][0]).then_with(||poly[i][1].total_cmp(&poly[j][1]))).unwrap_or(0);
 poly[best..].iter().chain(poly[..best].iter()).copied().collect()
}
fn remove_collinear(poly:&[Pt],tol:f64)->Vec<Pt>{
 let mut p=poly.to_vec();for _ in 0..2{
  if p.len()<3{break}
  p=p.iter().enumerate().filter_map(|(i,x)|{
   let a=p[(i+p.len()-1)%p.len()];let b=p[(i+1)%p.len()];
   let v=minus(*x,a);let w=minus(b,*x);
   (v[0].hypot(v[1])>tol&&cross(v,w).abs()>tol*tol).then_some(*x)
  }).collect();
 }p
}
/// Compute piecewise-linear Boolean boundaries from already resolved input polygons.
/// Valid authored shapes stay analytical; only these derived contours are sampled.
/// Ambiguous nonmanifold junctions fail closed (never pretend to make a valid mesh).
pub fn clip(elements:&[Component])->Result<Vec<Region>,String>{
 if elements.is_empty()||!elements.iter().any(|e|e.operation=="ADD"){return Err("PROFILE2D_PRIMARY_ADD_REQUIRED".into())}
 let mut extent=1.0_f64;let mut edges=vec![];
 for e in elements{
  if e.operation!="ADD"&&e.operation!="SUBTRACT"{return Err("PROFILE2D_BOOLEAN_ELEMENT".into())}
  if e.points.len()<3{return Err("PROFILE2D_BOOLEAN_ELEMENT".into())}
  for p in &e.points{for v in p{if !v.is_finite()||v.abs()>1e9{return Err("PROFILE2D_NONFINITE".into())}extent=extent.max(v.abs());}}
  for i in 0..e.points.len(){edges.push(Edge{a:e.points[i],b:e.points[(i+1)%e.points.len()],ts:vec![0.,1.]});}
 }
 if edges.len()>8192{return Err("PROFILE2D_BOOLEAN_EDGE_LIMIT".into())}
 let tol=(extent*1e-9).max(1e-8);let eps=(extent*1e-7).max(1e-6);
 for i in 0..edges.len(){for j in i+1..edges.len(){let pairs=splits(edges[i].a,edges[i].b,edges[j].a,edges[j].b,tol)?;
  for (t,u) in pairs {if let Some(v)=t{edges[i].ts.push(v)}if let Some(v)=u{edges[j].ts.push(v)}}
 }}
 let member=|p:Pt|->bool{
  let mut add=false;let mut sub=false;
  for e in elements{if inside(&e.points,p){if e.operation=="ADD"{add=true}else{sub=true}}}
  add&&!sub
 };
 let mut unique:BTreeMap<((i64,i64),(i64,i64)),Piece>=BTreeMap::new();
 for edge in &mut edges{
  edge.ts.sort_by(|a,b|a.total_cmp(b));
  for k in 0..edge.ts.len()-1{
   if edge.ts[k+1]-edge.ts[k]<1e-10{continue}
   let mut a=along(edge.a,edge.b,edge.ts[k]);let mut b=along(edge.a,edge.b,edge.ts[k+1]);
   let diff=minus(b,a);let len=diff[0].hypot(diff[1]);if len<tol{continue}
   let mid=along(a,b,0.5);let normal=[-diff[1]/len,diff[0]/len];let h=eps.min(len*0.15);
   let l=member([mid[0]+normal[0]*h,mid[1]+normal[1]*h]);
   let r=member([mid[0]-normal[0]*h,mid[1]-normal[1]*h]);
   if l==r{continue}
   if !l{std::mem::swap(&mut a,&mut b)}
   let ka=key(a,tol)?;let kb=key(b,tol)?;let directed=(ka,kb);
   if unique.remove(&(kb,ka)).is_none(){unique.entry(directed).or_insert(Piece{a,ka,kb});}
  }
 }
 let parts=unique.into_values().collect::<Vec<_>>();
 if parts.is_empty(){return Ok(vec![])}
 let mut starts:BTreeMap<(i64,i64),Vec<usize>>=BTreeMap::new();
 for (i,p) in parts.iter().enumerate(){starts.entry(p.ka).or_default().push(i);}
 let mut visited=BTreeSet::new();let mut loops=vec![];
 for first in 0..parts.len(){if visited.contains(&first){continue}
  let start=parts[first].ka;let mut at=first;let mut pts=vec![];let mut closed=false;
  for _ in 0..=parts.len(){if !visited.insert(at){return Err("PROFILE2D_BOOLEAN_TOPOLOGY_AMBIGUOUS".into())}
   let piece=&parts[at];pts.push(piece.a);
   if piece.kb==start{closed=true;break}
   let candidates=starts.get(&piece.kb).map(|v|v.iter().filter(|i|!visited.contains(*i)).copied().collect::<Vec<_>>()).unwrap_or_default();
   if candidates.len()!=1{return Err("PROFILE2D_BOOLEAN_TOPOLOGY_AMBIGUOUS".into())}
   at=candidates[0];
  }
  if !closed{return Err("PROFILE2D_BOOLEAN_TOPOLOGY_AMBIGUOUS".into())}
  let clean=remove_collinear(&pts,tol);
  if clean.len()<3||area(&clean).abs()<=tol*tol{return Err("PROFILE2D_BOOLEAN_DEGENERATE_REGION".into())}
  loops.push(canonical_start(&clean));
 }
 let mut regions=loops.iter().filter(|p|area(p)>0.).map(|p|Region{outer:p.clone(),holes:vec![]}).collect::<Vec<_>>();
 for hole in loops.iter().filter(|p|area(p)<0.){
  let witness=hole[0];let host=regions.iter().enumerate().filter(|(_,r)|inside(&r.outer,witness))
   .min_by(|(_,a),(_,b)|area(&a.outer).abs().total_cmp(&area(&b.outer).abs())).map(|(i,_)|i);
  match host{Some(i)=>regions[i].holes.push(hole.clone()),None=>return Err("PROFILE2D_BOOLEAN_HOLE_ORPHAN".into())}
 }
 regions.sort_by(|a,b|{
  let min=|p:&[Pt],axis:usize|p.iter().map(|x|x[axis]).fold(f64::INFINITY,f64::min);
  min(&a.outer,0).total_cmp(&min(&b.outer,0)).then_with(||min(&a.outer,1).total_cmp(&min(&b.outer,1)))
 });
 for r in &mut regions{r.holes.sort_by(|a,b|a[0][0].total_cmp(&b[0][0]).then_with(||a[0][1].total_cmp(&b[0][1])));}
 Ok(regions)
}
#[cfg(test)]mod tests{
 use super::*;
 fn rect(x:f64,y:f64,w:f64,h:f64)->Vec<Pt>{vec![[x,y],[x+w,y],[x+w,y+h],[x,y+h]]}
 fn c(operation:&str,points:Vec<Pt>)->Component{Component{operation:operation.into(),points}}
 #[test]fn wall_boundary_notch(){let r=clip(&[c("ADD",rect(-50.,-30.,100.,60.)),c("SUBTRACT",rect(25.,-10.,40.,20.))]).unwrap();assert_eq!(r.len(),1);assert_eq!(r[0].outer.len(),8);assert!(r[0].holes.is_empty());}
 #[test]fn two_islands_and_union(){let a=c("ADD",rect(0.,0.,10.,10.));let b=c("ADD",rect(20.,0.,10.,10.));assert_eq!(clip(&[a.clone(),b]).unwrap().len(),2);assert_eq!(clip(&[a,c("ADD",rect(5.,0.,10.,10.))]).unwrap()[0].outer.len(),4);}
 #[test]fn contained_hole_and_empty(){let a=c("ADD",rect(0.,0.,10.,10.));let h=c("SUBTRACT",rect(3.,3.,4.,4.));assert_eq!(clip(&[a.clone(),h]).unwrap()[0].holes.len(),1);assert!(clip(&[a.clone(),c("SUBTRACT",rect(0.,0.,10.,10.))]).unwrap().is_empty());}
}
