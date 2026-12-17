use std::collections::BTreeMap;

use risen_formats::{
    bounds::hierarchy::preview_world_node_update,
    lrent::{DynamicEntity, EMPTY_BOX, IDENTITY},
};
use serde::Serialize;

#[derive(Serialize)]
pub(super) struct Report {
    cases: usize,
    missing_flag: usize,
    matrix_kind: BTreeMap<&'static str, usize>,
    previous_box: BTreeMap<&'static str, usize>,
    sphere_update: BTreeMap<&'static str, usize>,
    examples: BTreeMap<String, Case>,
    samples: Vec<Case>,
    fixtures: Vec<Case>,
}

#[derive(Clone, Serialize)]
struct Case {
    location: String,
    local_box: [u32; 6],
    matrix: [u32; 16],
    previous_box: [u32; 6],
    tree_valid: bool,
    world_box: Option<[u32; 6]>,
    replacement_sphere: Option<[u32; 4]>,
    error: Option<&'static str>,
}

impl Report {
    pub(super) fn new() -> Self {
        Self {
            cases: 0,
            missing_flag: 0,
            matrix_kind: BTreeMap::new(),
            previous_box: BTreeMap::new(),
            sphere_update: BTreeMap::new(),
            examples: BTreeMap::new(),
            samples: Vec::new(),
            fixtures: fixtures(),
        }
    }

    pub(super) fn observe(&mut self, path: &str, index: usize, entity: &DynamicEntity) {
        self.cases += 1;
        let Some([_, _, flag @ 0..=1]) = entity.flags_4000_8000_10000 else {
            self.missing_flag += 1;
            return;
        };
        let matrix = &entity.world_matrix;
        let matrix_kind = if [matrix[3], matrix[7], matrix[11], matrix[15]] == [0., 0., 0., 1.] {
            "affine"
        } else {
            "projective"
        };
        *self.matrix_kind.entry(matrix_kind).or_default() += 1;
        let case = inspect(
            format!("{path}#{index}"),
            entity.local_box,
            matrix,
            entity.world_box,
            flag == 1,
        );
        let box_comparison = match case.world_box {
            None => "refused",
            Some(bounds) if bounds == case.previous_box => "exact",
            Some(bounds) if bounds.map(f32::from_bits) == entity.world_box => {
                "signed_zero_difference"
            }
            Some(_) => "different",
        };
        let sphere_update = match case.replacement_sphere {
            None if case.error.is_some() => "refused",
            None => "retained",
            Some(sphere) if sphere == entity.world_sphere.map(f32::to_bits) => "rewrite_exact",
            Some(_) => "rewrite_different",
        };
        *self.previous_box.entry(box_comparison).or_default() += 1;
        *self.sphere_update.entry(sphere_update).or_default() += 1;
        self.examples
            .entry(format!("{box_comparison}/{sphere_update}"))
            .or_insert_with(|| case.clone());
        if self.cases.is_multiple_of(97) {
            self.samples.push(case);
        }
    }
}

fn inspect(
    location: String,
    local_box: [f32; 6],
    matrix: &[f32; 16],
    previous_box: [f32; 6],
    tree_valid: bool,
) -> Case {
    let result = preview_world_node_update(local_box, matrix, previous_box, tree_valid);
    let (world_box, replacement_sphere, error) = match result {
        Ok(preview) => (
            Some(preview.world_box.map(f32::to_bits)),
            preview
                .replacement_sphere
                .map(|sphere| sphere.map(f32::to_bits)),
            None,
        ),
        Err(error) => (None, None, Some(error)),
    };
    Case {
        location,
        local_box: local_box.map(f32::to_bits),
        matrix: matrix.map(f32::to_bits),
        previous_box: previous_box.map(f32::to_bits),
        tree_valid,
        world_box,
        replacement_sphere,
        error,
    }
}

fn fixtures() -> Vec<Case> {
    let symmetric = [-1., -1., -1., 1., 1., 1.];
    let asymmetric = [-3.1, -2.9, -1.7, 4.5, 7.3, 9.2];
    let shear = [
        -1.7, 0.02, 0.75, -0., 0., 0.5, 0.1, 0., 0.3, 0.14, 0.83, 0., -104.3, 16.7, 0., 1.,
    ];
    let mut projective = shear;
    projective[3] = 0.03125;
    projective[11] = 0.015625;
    let mut negative_zero = [-0.; 16];
    negative_zero[15] = 2.;
    let mut threshold = IDENTITY;
    threshold[15] = f32::from_bits(0x3727c5ac);
    let mut below_threshold = threshold;
    below_threshold[15] = f32::from_bits(0x3727c5ab);
    let mut invalid = IDENTITY;
    invalid[15] = f32::NAN;
    [
        inspect("same_box".into(), symmetric, &IDENTITY, symmetric, true),
        inspect(
            "changed_validity".into(),
            symmetric,
            &IDENTITY,
            symmetric,
            false,
        ),
        inspect("empty_update".into(), EMPTY_BOX, &IDENTITY, symmetric, true),
        inspect(
            "empty_retain".into(),
            EMPTY_BOX,
            &IDENTITY,
            EMPTY_BOX,
            false,
        ),
        inspect("affine_shear".into(), asymmetric, &shear, symmetric, true),
        inspect(
            "projective".into(),
            asymmetric,
            &projective,
            symmetric,
            true,
        ),
        inspect(
            "corner_signed_zero".into(),
            symmetric,
            &negative_zero,
            [0.; 6],
            true,
        ),
        inspect(
            "divisor_threshold".into(),
            symmetric,
            &threshold,
            symmetric,
            true,
        ),
        inspect(
            "below_divisor_threshold".into(),
            symmetric,
            &below_threshold,
            symmetric,
            true,
        ),
        inspect(
            "invalid_matrix".into(),
            symmetric,
            &invalid,
            symmetric,
            true,
        ),
        inspect(
            "sphere_overflow".into(),
            [-1.0e20, 0., 0., 1.0e20, 0., 0.],
            &IDENTITY,
            symmetric,
            true,
        ),
    ]
    .into()
}
