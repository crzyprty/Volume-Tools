use volume_tools_router::RouterDsp;
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub struct Options {
    pub params: u32,
    pub ext: u32,
    pub profile: u32,
    pub custom: (u32, u32),
    pub stage: [u32; 3],
    pub bypass: bool,
}
impl Options {
    fn apply(self, dsp: &mut RouterDsp) {
        dsp.update(
            100,
            volume_boss_dsp::pack_eq_state_3d(false, !self.bypass, &[0.; 6]),
        );
        dsp.set_3d_params(self.params);
        dsp.set_3d_ext(self.ext);
        dsp.set_hrtf_profile(self.profile);
        dsp.set_custom_3d_profile(self.custom.0, self.custom.1);
        dsp.set_stage_params(self.stage[0]);
        dsp.set_stage_bands(self.stage[1]);
        dsp.set_stage_band_elevs(self.stage[2]);
    }
}
fn renderer() -> RouterDsp {
    let mut dsp = RouterDsp::new(48000., 100, false);
    dsp.set_live_route_mode(true);
    dsp.set_boost_output_mode(volume_boss_dsp::BOOST_OUTPUT_MODE_CLEAN_LIMITER);
    dsp
}

#[test]
fn all_off_still_spatializes_without_a_volume_only_change() {
    for stereo in [false, true] {
        let mut dsp = renderer();
        let opts = Options {
            params: volume_boss_dsp::pack_sound_3d_params_ex(0, 0, 0, volume_boss_dsp::ROOM_OFF),
            profile: super::BASE_3D_PROFILE as u32,
            ..Default::default()
        };
        let mut levels = Vec::new();
        for bypass in [true, false, true] {
            Options { bypass, ..opts }.apply(&mut dsp);
            let mut mid = 0.;
            let mut side = 0.;
            let mut peak = 0f32;
            let mut out = vec![];
            for b in 0..50 {
                let mut input = [0f32; 256 * 8];
                for (i, f) in input.chunks_exact_mut(8).enumerate() {
                    let t = std::f32::consts::TAU * (256 * b + i) as f32 / 48000.;
                    let m = 0.1 * (750. * t).sin() + 0.06 * (2110. * t).sin();
                    let s = if stereo { 0.04 * (1700. * t).sin() } else { 0. };
                    f[0] = m + s;
                    f[1] = m - s;
                }
                let report = dsp.process_7_1_to_stereo(&mut input, &mut out);
                assert_eq!(report.status, 0);
                if b >= 15 {
                    for f in out.chunks_exact(2) {
                        mid += (f[0] + f[1]).powi(2);
                        side += (f[0] - f[1]).powi(2);
                        peak = peak.max(f[0].abs()).max(f[1].abs());
                    }
                }
            }
            assert!(peak < 0.85 && mid > 0.);
            levels.push((side / mid).sqrt());
        }
        eprintln!("stereo={stereo} side/mid RMS {levels:?}");
        assert!(levels[1] > levels[0] + 0.05);
        assert!((levels[2] - levels[0]).abs() < 0.005);
    }
}

#[test]
fn all_three_menus_change_the_rendered_signal() {
    use volume_boss_dsp::{MOTION_MENU, PROFILE_MENU, ROOM_MENU};
    for (kind, menu) in [PROFILE_MENU, ROOM_MENU, MOTION_MENU]
        .into_iter()
        .enumerate()
    {
        let mut signals: Vec<Vec<f32>> = vec![];
        let mut min_delta = f32::MAX;
        for id in menu {
            let mut dsp = renderer();
            Options {
                params: super::spatial_controls(
                    kind == 1,
                    if kind == 1 { id } else { 0 },
                    0,
                    0,
                    if kind == 2 { id } else { 0 },
                ),
                profile: if kind == 0 {
                    id as u32
                } else {
                    super::BASE_3D_PROFILE as u32
                },
                ..Default::default()
            }
            .apply(&mut dsp);
            let mut pcm = vec![];
            let mut signal = vec![];
            for b in 0..110 {
                let mut block = [0.; 2048];
                for (i, f) in block.chunks_exact_mut(8).enumerate() {
                    let t = std::f32::consts::TAU * (b * 256 + i) as f32 / 48000.;
                    let mid = 0.1 * (79. * t).sin() + 0.12 * (710. * t).sin();
                    let side = 0.07 * (3112. * t).sin();
                    f[0] = mid + side;
                    f[1] = mid - side;
                }
                assert_eq!(dsp.process_7_1_to_stereo(&mut block, &mut pcm).status, 0);
                if b > 50 {
                    signal.extend_from_slice(&pcm);
                }
            }
            let norm = signal.iter().map(|x| x * x).sum::<f32>().sqrt();
            assert!(norm > 0. && norm.is_finite());
            for x in &mut signal {
                *x /= norm;
            }
            for (idx, other) in signals.iter().enumerate() {
                let delta = signal
                    .iter()
                    .zip(other)
                    .map(|(a, b)| (a - b).powi(2))
                    .sum::<f32>()
                    .sqrt();
                assert!(
                    delta > 0.0001,
                    "menu {kind} ids {id} and {} identical",
                    menu[idx]
                );
                min_delta = min_delta.min(delta);
            }
            signals.push(signal);
        }
        eprintln!("menu {kind}: 10 distinct renders, minimum normalized difference {min_delta}");
    }
}
