//! Offline only. No playback, network or changes to Windows audio settings.
use rodio::{Decoder, Source, source::UniformSourceIterator};
use std::{fs::File, io::BufReader, time::Instant};
use volume_tools_router::{RouterDsp, measure_peak};

fn main() {
    let path = std::env::args_os().nth(1).expect("pass a local MP3 path");
    let file = File::open(path).unwrap();
    let size = file.metadata().unwrap().len();
    let audio = Decoder::new(BufReader::new(file)).unwrap();
    println!(
        "source rate={} channels={}",
        audio.sample_rate(),
        audio.channels()
    );
    let mut normalized = UniformSourceIterator::<_, f32>::new(audio, 2, 48000);
    // rodio 0.20 can underflow size_hint halfway through a stereo frame.
    // Avoid Vec::collect querying that hint on a streaming decoder.
    let mut input = Vec::with_capacity(48000 * 2 * 12);
    for sample in normalized.by_ref().skip(48000 * 2 * 12).take(48000 * 2 * 12) {
        input.push(sample);
    }
    let frames = normalized.count() / 2 + input.len() / 2 + 48000 * 12;
    println!(
        "estimated bitrate {:.1} kbps",
        size as f64 * 8. * 48. / frames as f64
    );
    assert_eq!(input.len(), 48000 * 2 * 12);
    for (gain, extended) in [(100, false), (681, false), (3162, false), (31623, false), (31623, true)] {
        let mut dsp = RouterDsp::new(48000., gain, false);
        dsp.start_studio();
        dsp.set_live_route_mode(true);
        dsp.set_extended_boost(extended);
        dsp.set_audiophile_params((1 << 30) | 1 | 16 | 32 | (28 << 9) | (22 << 16) | (20 << 23));
        let mut pcm = input.clone();
        let mut timings = Vec::with_capacity(1200);
        let mut reduction = 0f32;
        for chunk in pcm.chunks_exact_mut(960) {
            let start = Instant::now();
            let r = dsp.process_interleaved(chunk, 2);
            timings.push(start.elapsed().as_secs_f64() * 1000.);
            reduction = reduction.max(dsp.reduction_db());
            assert_eq!((r.status, r.clipped_samples), (0, 0));
        }
        timings.sort_by(f64::total_cmp);
        let r = measure_peak(&pcm, 2);
        assert!(pcm.iter().all(|x| x.is_finite()));
        assert!(
            r.output > 0.05 && r.over == 0 && r.true_peak <= 1.0,
            "{r:?}"
        );
        println!(
            "gain={:+.1} dB, RMS={:+.2} dBFS, true peak={:+.3} dBTP, over={}, peak reduction={:.1} dB, median={:.3} ms, p95={:.3} ms, max={:.3} ms",
            20. * volume_tools_router::requested_gain(gain as u16, extended).log10(),
            10. * (r.energy / r.samples as f64).log10(),
            20. * r.true_peak.log10(),
            r.over,
            reduction,
            timings[600],
            timings[1140],
            timings[1199]
        );
    }
}
