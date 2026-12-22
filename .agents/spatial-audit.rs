//! Ses aygıtı açmadan DSP'nin açık arayüzlerini sınar. Beklenti, hata giderilince testin geçmesidir.
use volume_boss_dsp::binaural_hrir::{HrtfProfile, synthesize_directional_hrir};
use volume_boss_dsp::object_scene::{
    SpatialObjectMetadata, SpatialPosition, render_object_to_bed_7_1_4,
};
use volume_boss_dsp::*;

#[test]
fn itd_time_is_independent_of_rate() {
    let delay_us = |rate| {
        let (_, _, left, right) =
            synthesize_directional_hrir(-90., 0., rate, HrtfProfile::BalancedStudio);
        assert_eq!(left, 0.);
        right * 1_000_000. / rate
    };
    let reference = delay_us(48_000.);
    assert!(reference > 0.);
    let mut worst = 0f32;
    for rate in [44_100., 48_000., 88_200., 96_000., 176_400., 192_000.] {
        let delay = delay_us(rate);
        eprintln!("{rate} Hz -> {delay:.2} µs");
        worst = worst.max((delay - reference).abs());
    }
    assert!(worst < 1., "En büyük fark {worst:.2} µs");
}

#[test]
fn stage_corner_survives_packing() {
    let point = Some((-1., -1.));
    let bands = StageBandCoords {
        bass: point,
        vocal: point,
        inst: point,
        air: point,
    };
    let bits = pack_stage_3d_bands(bands);
    eprintln!("XY = {bits:#010x}");
    assert_eq!(unpack_stage_3d_bands(bits), bands);
}

#[test]
fn downward_point_does_not_silently_disappear() {
    let mut out = [0.; 12];
    let object = SpatialObjectMetadata {
        position: SpatialPosition::new(0., 0., -1.),
        ..Default::default()
    };
    // Desteklenmeyen konum açıkça reddedilebilir. Başarı döndüyse sinyal korunmalı.
    if render_object_to_bed_7_1_4(&[0.5], object, &mut out).is_ok() {
        let energy = out.iter().map(|x| x * x).sum::<f32>();
        eprintln!("Enerji = {energy}");
        assert_eq!(out[3], 0.);
        assert!(energy > 0.);
    }
}

#[test]
fn nonfinite_size_does_not_damage_bed() {
    let mut out = [0.125; 12];
    let object = SpatialObjectMetadata {
        size: f32::NAN,
        ..Default::default()
    };
    let status = render_object_to_bed_7_1_4(&[0.5], object, &mut out);
    let invalid = out.iter().filter(|x| !x.is_finite()).count();
    eprintln!("Sonuç = {status:?}, geçersiz kanal = {invalid}");
    assert!(out.iter().all(|x| x.is_finite()));
    assert_eq!(out[3], 0.125);
    if status.is_err() {
        assert_eq!(out, [0.125; 12]);
    }
}

// Her karşılaştırmada iki yeni motor ve aynı ses kullanılır. Bir seferde tek eksen değişir.
fn stage_render(channels: usize, headphones: bool, center: bool, x: f32, z: f32) -> Vec<f32> {
    const FRAMES: usize = 8192;
    let mut input = vec![0.; channels * FRAMES];
    for (i, frame) in input.chunks_exact_mut(channels).enumerate() {
        let t = std::f32::consts::TAU * i as f32 / 48_000.;
        frame[0] = 0.10 * (730. * t).sin() + 0.06 * (6500. * t).sin();
        frame[1] = 0.08 * (1710. * t).sin();
        if center {
            frame[2] = 0.08 * (830. * t).cos();
        }
    }
    let bands = StageBandCoords {
        vocal: Some((x, 0.)),
        ..Default::default()
    };
    let elevations = StageBandElevs {
        vocal: Some(z),
        global: Some(z),
        ..Default::default()
    };
    let engine = volume_boss_dsp_create();
    assert!(!engine.is_null());
    let mut stereo = vec![0.; 2 * FRAMES];
    // SAFETY: Tek iş parçacığı, yeni motor, ayrı ve tam boyutlu giriş/çıkış tamponları.
    // Her iki yolda da son işlemden sonra motor bir kez bırakılır.
    let report = unsafe {
        volume_boss_dsp_set_sample_rate(engine, 48_000.);
        volume_boss_dsp_set_eq(engine, pack_eq_state_3d(false, true, &[0.; 6]));
        volume_boss_dsp_set_3d_params(engine, pack_sound_3d_params_ex(0, 0, 0, ROOM_OFF));
        volume_boss_dsp_set_stage_params(engine, pack_stage_3d_params(true, x, 0., 1., 1., 1.));
        volume_boss_dsp_set_stage_bands(engine, pack_stage_3d_bands(bands));
        volume_boss_dsp_set_stage_band_elevs(engine, pack_stage_3d_band_elevs(elevations));
        let result = if headphones {
            volume_boss_dsp_process_7_1_to_stereo_f32(
                engine,
                input.as_ptr(),
                input.len(),
                stereo.as_mut_ptr(),
                stereo.len(),
            )
        } else {
            volume_boss_dsp_process_f32(engine, input.as_mut_ptr(), input.len(), channels as u32)
        };
        volume_boss_dsp_destroy(engine);
        result
    };
    assert_eq!(report.status, DSP_STATUS_OK);
    let out = if headphones { stereo } else { input };
    assert!(out.iter().all(|v| v.is_finite()));
    assert!(out.iter().any(|v| v.abs() > 0.01));
    out
}

fn difference(a: &[f32], b: &[f32]) -> f32 {
    assert_eq!(a.len(), b.len());
    a.iter()
        .zip(b)
        .map(|(a, b)| (a - b).abs())
        .fold(0., f32::max)
}

fn z_difference(channels: usize, headphones: bool) -> f32 {
    let low = stage_render(channels, headphones, false, 0., -1.);
    let high = stage_render(channels, headphones, false, 0., 1.);
    let delta = difference(&low, &high);
    eprintln!("Giriş = {channels}, kulaklık = {headphones}, en büyük |Δ| = {delta:.8}");
    delta
}

#[test]
fn headphone_z_control() {
    assert!(z_difference(8, true) > 1e-6);
}

#[test]
fn speaker_z_affects_both_layouts() {
    let five = z_difference(6, false);
    let seven = z_difference(8, false);
    assert!(five > 1e-6 && seven > 1e-6);
}

fn pan_difference(center: bool) -> f32 {
    let left = stage_render(8, true, center, -0.8, 0.);
    let right = stage_render(8, true, center, 0.8, 0.);
    let delta = difference(&left, &right);
    eprintln!("Merkez etkin = {center}, X için en büyük |Δ| = {delta:.8}");
    delta
}

#[test]
fn front_pair_pan_control() {
    assert!(pan_difference(false) > 1e-6);
}

#[test]
fn manual_pan_with_discrete_center() {
    assert!(pan_difference(true) > 1e-6);
}
