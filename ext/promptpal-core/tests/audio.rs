//! The conversion of recordings for the speech model.

use std::f64::consts::TAU;

use promptpal_core::audio::{Recording, level, speech_wav};

/// A second of a tone at half volume.
fn tone(hertz: f64, sample_rate: u32) -> Recording {
    let samples = (0..sample_rate)
        .map(|index| (0.5 * (TAU * hertz * f64::from(index) / f64::from(sample_rate)).sin()) as f32)
        .collect();
    Recording {
        samples,
        sample_rate,
    }
}

fn speech_samples(recording: &Recording) -> Vec<f64> {
    speech_wav(std::slice::from_ref(recording)).unwrap()[44..]
        .as_chunks()
        .0
        .iter()
        .map(|bytes| f64::from(i16::from_le_bytes(*bytes)) / 32767.0)
        .collect()
}

#[test]
fn speech_survives_resampling() {
    for sample_rate in [8_000, 16_000, 24_000, 44_100, 48_000, 96_000] {
        let samples = speech_samples(&tone(1000.0, sample_rate));
        assert_eq!(samples.len(), 16_000, "{sample_rate}");
        // Away from the ends, where the filter has nothing to read.
        for (index, sample) in samples.iter().enumerate().skip(500).take(15_000) {
            let expected = 0.5 * (TAU * 1000.0 * index as f64 / 16_000.0).sin();
            assert!(
                (sample - expected).abs() < 0.005,
                "{sample_rate} Hz at {index}: {sample} {expected}"
            );
        }
    }
}

/// Without a filter, 11 kHz would come back as a 5 kHz whistle.
#[test]
fn sounds_too_high_for_the_new_rate_are_removed() {
    for sample_rate in [44_100, 48_000] {
        let samples = speech_samples(&tone(11_000.0, sample_rate));
        let loudest = samples[500..15_500]
            .iter()
            .fold(0.0, |loudest: f64, sample| loudest.max(sample.abs()));
        assert!(loudest < 0.005, "{sample_rate}: {loudest}");
    }
}

fn silence(samples: usize, sample_rate: u32) -> Recording {
    Recording {
        samples: vec![0.0; samples],
        sample_rate,
    }
}

#[test]
fn slips_of_the_finger_are_no_recording() {
    assert_eq!(speech_wav(&[silence(9_597, 48_000)]), None);
    assert!(speech_wav(&[silence(9_600, 48_000)]).is_some());
    assert_eq!(speech_wav(&[Recording::default()]), None);
    assert_eq!(speech_wav(&[]), None);
}

/// Bluetooth headsets change their rate when their microphone starts.
#[test]
fn parts_at_different_rates_follow_each_other() {
    let wav = speech_wav(&[
        silence(4_800, 48_000),
        Recording::default(),
        silence(2_400, 24_000),
    ]);
    assert_eq!(wav.unwrap().len(), 44 + 2 * 3_200);
}

#[test]
fn too_loud_samples_are_cut_off() {
    let recording = Recording {
        samples: vec![-3.0; 16_000],
        sample_rate: 16_000,
    };
    assert!(
        speech_samples(&recording)
            .iter()
            .all(|sample| *sample == -1.0)
    );
}

#[test]
fn level_spans_speech() {
    assert_eq!(level(&[]), 0.0);
    assert_eq!(level(&[0.0; 8]), 0.0);
    assert!((level(&[0.05, -0.05]) - 0.3).abs() < 1e-6);
    assert_eq!(level(&[1.0; 8]), 1.0);
}
