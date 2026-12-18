// R2: unchanged F1 native topology, serialization and constraint regression tests.
use super::*;
use super::platonic::bounds_of;
fn clean(s:PrimitiveSolid){let m=s.mesh().unwrap();let a=m.audit();assert_eq!((a.invalid_indices,a.degenerate_faces,a.boundary_edges,a.nonmanifold_edges,a.inconsistent_edges),(0,0,0,0,0),"{a:?}");}
    #[test]fn c1_cone_and_frustum_radial_segments_closed(){
        for n in [3,4,32,64,128,256]{
            for t in [0.,5.,10.]{
                let s=PrimitiveSolid::Frustum{base_radius_mm:10.,top_radius_mm:t,height_mm:20.};
                let mesh=s.mesh_with_radial_segments(Some(n)).unwrap();
                assert_eq!(mesh.faces.len(),(if t==0.{2*n}else{4*n}) as usize);
                assert_eq!(mesh.audit(),Default::default());
            }
        }
        let s=PrimitiveSolid::Frustum{base_radius_mm:10.,top_radius_mm:4.,height_mm:20.};
        assert_eq!(s.mesh_with_radial_segments(Some(2)).unwrap_err(),"PRIMITIVE_RADIAL_SEGMENTS_RANGE");
        assert_eq!(s.mesh_with_radial_segments(Some(257)).unwrap_err(),"PRIMITIVE_RADIAL_SEGMENTS_RANGE");
    }
    #[test]fn smooth_closed_solid_primitives(){
        clean(PrimitiveSolid::Sphere{radius_mm:10.});
        clean(PrimitiveSolid::Ellipsoid{radii_mm:[12.,7.,4.]});
        clean(PrimitiveSolid::Frustum{base_radius_mm:12.,top_radius_mm:4.,height_mm:20.});
        clean(PrimitiveSolid::Frustum{base_radius_mm:12.,top_radius_mm:0.,height_mm:20.});
        clean(PrimitiveSolid::Frustum{base_radius_mm:10.,top_radius_mm:10.,height_mm:20.});
        clean(PrimitiveSolid::Torus{major_radius_mm:16.,tube_radius_mm:4.});
        clean(PrimitiveSolid::SphericalCap{radius_mm:12.,height_mm:8.});
        clean(PrimitiveSolid::SphericalCap{radius_mm:12.,height_mm:12.});
        clean(PrimitiveSolid::SphericalCap{radius_mm:12.,height_mm:18.});
        clean(PrimitiveSolid::SphericalCap{radius_mm:12.,height_mm:24.});
        clean(PrimitiveSolid::Capsule{radius_mm:6.,total_length_mm:30.});
        clean(PrimitiveSolid::Capsule{radius_mm:6.,total_length_mm:12.});
    }
    #[test]fn exact_bounds_and_validation(){
        assert_eq!(PrimitiveSolid::Torus{major_radius_mm:16.,tube_radius_mm:4.}.dimensions().unwrap(),[40.,40.,8.]);
        assert_eq!(PrimitiveSolid::Frustum{base_radius_mm:10.,top_radius_mm:0.,height_mm:20.}.dimensions().unwrap(),[20.,20.,20.]);
        assert!(PrimitiveSolid::Torus{major_radius_mm:3.,tube_radius_mm:4.}.mesh().is_err());
        assert!(PrimitiveSolid::Sphere{radius_mm:-1.}.mesh().is_err());
        assert!(PrimitiveSolid::Frustum{base_radius_mm:12.,top_radius_mm:-1.,height_mm:20.}.mesh().is_err());
    }
    #[test]fn f12_dimensions_rejection_and_pole_equivalence(){
        let cap=PrimitiveSolid::SphericalCap{radius_mm:12.,height_mm:8.};
        let d=cap.dimensions().unwrap();
        assert!((d[0]-2.*128_f64.sqrt()).abs()<1e-10);assert_eq!(d[2],8.);
        assert_eq!(PrimitiveSolid::SphericalCap{radius_mm:12.,height_mm:18.}.dimensions().unwrap(),[24.,24.,18.]);
        assert_eq!(PrimitiveSolid::Capsule{radius_mm:6.,total_length_mm:30.}.dimensions().unwrap(),[12.,12.,30.]);
        assert!(PrimitiveSolid::SphericalCap{radius_mm:12.,height_mm:25.}.mesh().is_err());
        assert!(PrimitiveSolid::SphericalCap{radius_mm:12.,height_mm:0.}.mesh().is_err());
        assert!(PrimitiveSolid::Capsule{radius_mm:6.,total_length_mm:11.}.mesh().is_err());
        assert_eq!(PrimitiveSolid::Capsule{radius_mm:6.,total_length_mm:12.}.mesh().unwrap().faces,
          PrimitiveSolid::Sphere{radius_mm:6.}.mesh().unwrap().faces);
    }
    #[test]fn f12_semantic_roundtrip(){
        for solid in [PrimitiveSolid::SphericalCap{radius_mm:15.,height_mm:20.},PrimitiveSolid::Capsule{radius_mm:4.,total_length_mm:20.}]{
            let j=serde_json::to_string(&solid).unwrap();assert_eq!(serde_json::from_str::<PrimitiveSolid>(&j).unwrap(),solid);
        }
    }
    #[test]fn f13_polygonal_topology_and_exact_dimensions(){
        for sides in [3,4,5,6,8,12,64]{
            clean(PrimitiveSolid::PrismN{sides,size_mm:10.,size_mode:PolygonSizeMode::Circumradius,height_mm:20.,rotation_deg:15.});
            clean(PrimitiveSolid::FrustumN{sides,bottom_size_mm:10.,top_size_mm:4.,size_mode:PolygonSizeMode::Inradius,height_mm:20.,rotation_deg:0.});
            clean(PrimitiveSolid::FrustumN{sides,bottom_size_mm:10.,top_size_mm:0.,size_mode:PolygonSizeMode::Edge,height_mm:20.,rotation_deg:0.});
        }
        clean(PrimitiveSolid::Wedge{width_mm:20.,depth_mm:12.,height_mm:10.});
        let hex=PrimitiveSolid::PrismN{sides:6,size_mm:17.,size_mode:PolygonSizeMode::AcrossFlats,height_mm:20.,rotation_deg:0.};
        let d=hex.dimensions().unwrap();
        // Across flats 17 is the exact inradius diameter (Y at rotation 0).
        assert!((d[1]-17.).abs()<1e-10);assert_eq!(d[2],20.);
        clean(hex);
        let w=PrimitiveSolid::Wedge{width_mm:20.,depth_mm:12.,height_mm:10.};
        assert_eq!(w.dimensions().unwrap(),[20.,12.,10.]);
    }
    #[test]fn f13_polygonal_strict_discrete_modes_and_roundtrip(){
        let odd=PrimitiveSolid::PrismN{sides:5,size_mm:17.,size_mode:PolygonSizeMode::AcrossFlats,height_mm:20.,rotation_deg:0.};
        assert_eq!(odd.dimensions().unwrap_err(),"POLYGON_ACROSS_FLATS_REQUIRES_EVEN_N");
        assert!(PrimitiveSolid::PrismN{sides:2,size_mm:10.,size_mode:PolygonSizeMode::Circumradius,height_mm:10.,rotation_deg:0.}.mesh().is_err());
        assert!(PrimitiveSolid::FrustumN{sides:6,bottom_size_mm:10.,top_size_mm:-1.,size_mode:PolygonSizeMode::Circumradius,height_mm:10.,rotation_deg:0.}.mesh().is_err());
        assert!(PrimitiveSolid::Wedge{width_mm:0.,depth_mm:10.,height_mm:10.}.mesh().is_err());
        for source in [PrimitiveSolid::PrismN{sides:6,size_mm:12.,size_mode:PolygonSizeMode::Inradius,height_mm:20.,rotation_deg:15.},
          PrimitiveSolid::FrustumN{sides:8,bottom_size_mm:12.,top_size_mm:0.,size_mode:PolygonSizeMode::Circumradius,height_mm:30.,rotation_deg:0.},
          PrimitiveSolid::Wedge{width_mm:20.,depth_mm:12.,height_mm:10.}]{
          let bytes=serde_json::to_vec(&source).unwrap();
          assert_eq!(serde_json::from_slice::<PrimitiveSolid>(&bytes).unwrap(),source);
        }
    }
    #[test]fn f14_regular_polyhedra_topology_and_roundtrip(){
        for solid in [PrimitiveSolid::Tetrahedron{radius_mm:10.},PrimitiveSolid::Octahedron{radius_mm:10.},PrimitiveSolid::Dodecahedron{radius_mm:10.},PrimitiveSolid::Icosahedron{radius_mm:10.}]{
            clean(solid.clone());assert!(solid.dimensions().unwrap().iter().all(|v|*v>0.));
            let j=serde_json::to_string(&solid).unwrap();assert_eq!(serde_json::from_str::<PrimitiveSolid>(&j).unwrap(),solid);
        }
    }
    #[test]fn f15_icosphere_manifold_radius_counts_and_roundtrip(){
        let radius=12.;
        for level in 0..=ICOSPHERE_MAX_SUBDIVISIONS {
            let solid=PrimitiveSolid::Icosphere{radius_mm:radius,subdivisions:level};
            let mesh=solid.mesh().unwrap();
            let expected_faces=20_usize*4_usize.pow(level);
            let expected_vertices=10_usize*4_usize.pow(level)+2;
            assert_eq!(mesh.faces.len(),expected_faces);
            assert_eq!(mesh.vertices.len(),expected_vertices);
            let audit=mesh.audit();
            assert_eq!((audit.invalid_indices,audit.degenerate_faces,audit.boundary_edges,audit.nonmanifold_edges,audit.inconsistent_edges),(0,0,0,0,0),"level={level}: {audit:?}");
            for p in &mesh.vertices {
                let length=(p.x*p.x+p.y*p.y+p.z*p.z).sqrt();
                assert!((length-radius).abs()<1e-9,"level={level}: radius drift");
            }
            let dims=solid.dimensions().unwrap();
            assert_eq!(dims,bounds_of(&mesh.vertices));
            let serialized=serde_json::to_string(&solid).unwrap();
            assert_eq!(serde_json::from_str::<PrimitiveSolid>(&serialized).unwrap(),solid);
        }
        let base=regular_polyhedron(PlatonicKind::Icosahedron,radius).unwrap();
        assert_eq!(PrimitiveSolid::Icosphere{radius_mm:radius,subdivisions:0}.mesh().unwrap(),base);
    }
    #[test]fn f15_icosphere_invalid_level_rejected(){
        assert_eq!(PrimitiveSolid::Icosphere{radius_mm:10.,subdivisions:6}.dimensions().unwrap_err(),"ICOSPHERE_SUBDIVISIONS_RANGE");
        assert!(PrimitiveSolid::Icosphere{radius_mm:0.,subdivisions:0}.mesh().is_err());
    }
    #[test]fn semantic_roundtrip(){let source=PrimitiveSolid::Torus{major_radius_mm:15.,tube_radius_mm:3.};
        let text=serde_json::to_string(&source).unwrap();
        assert_eq!(serde_json::from_str::<PrimitiveSolid>(&text).unwrap(),source);
    }

#[test]fn plane_uv_grid_is_open_planar_oriented_and_serializable(){
    let solid=PrimitiveSolid::Plane{size_u_mm:20.,size_v_mm:12.,segments_u:2,segments_v:3};
    assert_eq!(solid.dimensions().unwrap(),[20.,12.,0.001]);
    assert!(solid.matches_kind("plane"));
    let mesh=solid.mesh().unwrap();
    assert_eq!(mesh.vertices.len(),(2+1)*(3+1));
    assert_eq!(mesh.faces.len(),2*2*3);
    assert_eq!(mesh.vertices[0],crate::Vec3::new(-10.,-6.,0.));
    assert_eq!(*mesh.vertices.last().unwrap(),crate::Vec3::new(10.,6.,0.));
    assert!(mesh.vertices.iter().all(|v|v.z==0.));
    let first=mesh.faces[0];
    let a=mesh.vertices[first[0] as usize];let b=mesh.vertices[first[1] as usize];let c=mesh.vertices[first[2] as usize];
    assert!((b.x-a.x)*(c.y-a.y)-(b.y-a.y)*(c.x-a.x)>0.,"+Z winding");
    let audit=mesh.audit();
    assert_eq!((audit.invalid_indices,audit.degenerate_faces,audit.nonmanifold_edges,audit.inconsistent_edges),(0,0,0,0));
    assert_eq!(audit.boundary_edges,2*(2+3),"open boundary is intentional");
    let wire=serde_json::to_vec(&solid).unwrap();
    assert_eq!(serde_json::from_slice::<PrimitiveSolid>(&wire).unwrap(),solid);
    for bad in [0,257]{
        assert!(PrimitiveSolid::Plane{size_u_mm:20.,size_v_mm:12.,segments_u:bad,segments_v:2}.mesh().is_err());
        assert!(PrimitiveSolid::Plane{size_u_mm:20.,size_v_mm:12.,segments_u:2,segments_v:bad}.mesh().is_err());
    }
}
