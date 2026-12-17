use risen_formats::{
    bounds::collider::adaptation::{self, OwnerBounds, Parameters, preview_owner_box},
    lrent::{EMPTY_BOX, IDENTITY},
};

#[test]
fn live_adaptation_scales_after_world_to_local_conversion() {
    let local = [-0., -2., -3., 4., 6., 8.];
    let tree = [10., 20., 30., 40., 60., 80.];
    let mut inverse = IDENTITY;
    inverse[12..15].copy_from_slice(&[-25., -40., -55.]);
    assert_eq!(
        preview_owner_box(OwnerBounds::LocalNode(local), 1.5)
            .unwrap()
            .map(f32::to_bits),
        [-0.0_f32, -3., -4.5, 6., 9., 12.].map(f32::to_bits)
    );
    assert_eq!(
        preview_owner_box(OwnerBounds::WorldTree { bounds: tree, inverse_world: &inverse }, 0.5)
            .unwrap(),
        [-7.5, -10., -12.5, 7.5, 10., 12.5]
    );
    assert!(preview_owner_box(OwnerBounds::LocalNode(EMPTY_BOX), 1.0).is_err());
    assert!(preview_owner_box(OwnerBounds::LocalNode(local), f32::NAN).is_err());
    assert!(preview_owner_box(OwnerBounds::LocalNode(local), f32::MAX).is_err());
}

#[test]
fn live_aabb_preview_matches_native_quarter_extent_and_sphere_half_extent_order() {
    let b = [10., 20., 30., 110., 420., 230.];
    let box_result = adaptation::preview(b, 3, None).unwrap();
    assert_eq!(box_result.center_metres.map(f32::to_bits), [0x3f199999, 0x400ccccd, 0x3fa66666]);
    assert_eq!(box_result.parameters, Parameters::Box { dimensions_metres: [0.25, 1., 0.5] });
    assert_eq!(adaptation::preview(b, 5, None).unwrap().parameters, Parameters::Sphere { radius_metres: 0.5 });
    assert_eq!(b, [10., 20., 30., 110., 420., 230.]);
}

#[test]
fn capsule_height_requires_explicit_live_readback_and_preserves_native_clamp() {
    let b = [10., 20., 30., 110., 420., 230.];
    let partial = adaptation::preview(b, 4, None).unwrap();
    assert_eq!(partial.parameters, Parameters::Capsule { radius_metres: 0.5, height_metres: None });
    // A successful setter's assumed readback and a retained old radius yield different heights.
    assert_eq!(adaptation::preview(b, 4, Some(0.5)).unwrap().parameters,
        Parameters::Capsule { radius_metres: 0.5, height_metres: Some(0.001) });
    assert_eq!(adaptation::preview(b, 4, Some(0.1)).unwrap().parameters,
        Parameters::Capsule { radius_metres: 0.5, height_metres: Some(0.8) });
    assert_eq!(adaptation::preview([0.; 6], 4, Some(0.)).unwrap().parameters,
        Parameters::Capsule { radius_metres: 0., height_metres: Some(0.001) });
}

#[test]
fn live_aabb_preview_refuses_unproven_kinds_nonfinite_readback_and_native_overflow() {
    let valid = [-1., -2., -3., 4., 5., 6.];
    for kind in [0, 2, 7, u32::MAX] { assert!(adaptation::preview(valid, kind, None).is_err()); }
    for radius in [f32::NAN, f32::INFINITY, -1., f32::MAX] {
        assert!(adaptation::preview(valid, 4, Some(radius)).is_err());
    }
    assert!(adaptation::preview(valid, 3, Some(0.)).is_err());
    for b in [[2., 0., 0., 1., 1., 1.], [f32::NAN; 6], [f32::INFINITY; 6],
        [f32::MAX; 6], [-f32::MAX, 0., 0., f32::MAX, 1., 1.]] {
        assert!(adaptation::preview(b, 3, None).is_err());
    }
    let zero = adaptation::preview([-0.; 6], 3, None).unwrap();
    assert_eq!(zero.center_metres.map(f32::to_bits), [0x80000000; 3]);
}

#[test]
fn mesh_adaptation_previews_only_the_local_position() {
    for kind in [1, 6] {
        let bounds = [10., 20., 30., 110., 420., 230.];
        let result = adaptation::preview(bounds, kind, None).unwrap();
        assert_eq!(result.center_metres.map(f32::to_bits), [0x3f199999, 0x400ccccd, 0x3fa66666]);
        assert_eq!(result.parameters, Parameters::PositionOnly);
        assert!(adaptation::preview(bounds, kind, Some(0.)).is_err());
        assert!(adaptation::preview([f32::MAX; 6], kind, None).is_err());
        let wide = [-f32::MAX, -0., 0., f32::MAX, -0., 0.];
        let result = adaptation::preview(wide, kind, None).unwrap();
        assert_eq!(result.center_metres.map(f32::to_bits), [0, 0x80000000, 0]);
        assert_eq!(result.parameters, Parameters::PositionOnly);
    }
}
