use vortex_ir::Colormap;

fn lerp_rgb(a: [f32; 3], b: [f32; 3], t: f32) -> [u8; 4] {
    let t = t.clamp(0.0, 1.0);
    let r = ((a[0] + (b[0] - a[0]) * t) * 255.0).round() as u8;
    let g = ((a[1] + (b[1] - a[1]) * t) * 255.0).round() as u8;
    let bl = ((a[2] + (b[2] - a[2]) * t) * 255.0).round() as u8;
    [r, g, bl, 255]
}

fn sample_stops(stops: &[[f32; 3]], t: f32) -> [u8; 4] {
    let t = t.clamp(0.0, 1.0);
    let scaled = t * ((stops.len() - 1) as f32);
    let idx = (scaled.floor() as usize).min(stops.len() - 2);
    let local_t = scaled - (idx as f32);
    lerp_rgb(stops[idx], stops[idx + 1], local_t)
}

const TURBO_STOPS: &[[f32; 3]] = &[
    [0.18995, 0.07176, 0.23217],
    [0.27628, 0.42118, 0.89123],
    [0.15844, 0.73551, 0.92305],
    [0.19659, 0.94901, 0.59466],
    [0.64362, 0.98999, 0.23356],
    [0.93301, 0.81236, 0.22667],
    [0.98360, 0.49291, 0.12849],
    [0.81608, 0.18462, 0.01809],
    [0.47960, 0.01583, 0.01055],
];

const INFERNO_STOPS: &[[f32; 3]] = &[
    [0.00146, 0.00047, 0.01387],
    [0.13777, 0.06636, 0.31772],
    [0.37124, 0.08843, 0.42560],
    [0.59451, 0.16750, 0.40219],
    [0.80702, 0.26832, 0.28102],
    [0.94401, 0.44800, 0.11284],
    [0.98762, 0.69156, 0.07938],
    [0.98836, 0.99836, 0.64492],
];

const RDBU_STOPS: &[[f32; 3]] = &[
    [0.01961, 0.18824, 0.38039],
    [0.12941, 0.40000, 0.67451],
    [0.57255, 0.77255, 0.87059],
    [0.96863, 0.96863, 0.96863],
    [0.95686, 0.64706, 0.50980],
    [0.69804, 0.09412, 0.16863],
    [0.40392, 0.00000, 0.12157],
];

const JET_STOPS: &[[f32; 3]] = &[
    [0.0, 0.0, 0.5],
    [0.0, 0.0, 1.0],
    [0.0, 0.5, 1.0],
    [0.0, 1.0, 1.0],
    [0.5, 1.0, 0.5],
    [1.0, 1.0, 0.0],
    [1.0, 0.5, 0.0],
    [1.0, 0.0, 0.0],
    [0.5, 0.0, 0.0],
];

pub fn sample_colormap(cmap: Colormap, t: f32) -> [u8; 4] {
    match cmap {
        Colormap::Turbo => sample_stops(TURBO_STOPS, t),
        Colormap::Inferno => sample_stops(INFERNO_STOPS, t),
        Colormap::RdBu => sample_stops(RDBU_STOPS, t),
        Colormap::Jet => sample_stops(JET_STOPS, t),
    }
}

pub fn build_colormap_lut(cmap: Colormap) -> [[u8; 4]; 256] {
    let mut lut = [[0u8; 4]; 256];
    for (i, slot) in lut.iter_mut().enumerate() {
        *slot = sample_colormap(cmap, i as f32 / 255.0);
    }
    lut
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lut_endpoints_have_full_alpha_and_expected_hues() {
        for cmap in [
            Colormap::Turbo,
            Colormap::Inferno,
            Colormap::RdBu,
            Colormap::Jet,
        ] {
            let lut = build_colormap_lut(cmap);
            assert_eq!(lut[0][3], 255);
            assert_eq!(lut[255][3], 255);
        }

        let inferno_high = sample_colormap(Colormap::Inferno, 1.0);
        assert!(inferno_high[0] > 240 && inferno_high[1] > 240);

        let rdbu_mid = sample_colormap(Colormap::RdBu, 0.5);
        assert!(rdbu_mid[0] > 235 && rdbu_mid[1] > 235 && rdbu_mid[2] > 235);
    }
}
