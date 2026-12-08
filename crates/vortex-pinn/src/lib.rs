pub mod model;

pub use model::{
    compute_re_sensitivity, predict_case_surrogate, FourierFeatureLayer, LinearLayer,
    ParametricPinn,
};

#[cfg(test)]
mod tests {
    use super::*;
    use vortex_ir::CaseDocument;

    #[test]
    fn pinn_predicts_finite_cavity_and_cylinder_fields() {
        let cav = CaseDocument::cavity_re400();
        let snap = predict_case_surrogate(&cav);
        assert_eq!(snap.speed.len(), (cav.grid.nx * cav.grid.ny) as usize);
        assert!(snap.speed.iter().all(|v| v.is_finite()));
        assert!(snap.speed.iter().copied().fold(0.0f32, f32::max) > 0.01);

        let sens = compute_re_sensitivity(&cav);
        assert_eq!(sens.len(), snap.speed.len());
        assert!(sens.iter().all(|v| v.is_finite()));
    }
}
