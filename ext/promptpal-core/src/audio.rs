//! What the microphone heard, made ready for the speech model.

use std::f64::consts::PI;

use crate::wav;

/// The rate speech models work at.
pub const SPEECH_RATE: u32 = 16_000;

/// Shorter recordings are slips of the finger.
const MIN_SECONDS: f64 = 0.2;

/// One channel of sound, at the microphone's own rate.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Recording {
    pub samples: Vec<f32>,
    pub sample_rate: u32,
}

/// A 16 kHz WAV file of `parts`, one after the other: a microphone that
/// changes its rate starts a new part. `None` when it is all too short to
/// hold speech.
pub fn speech_wav(parts: &[Recording]) -> Option<Vec<u8>> {
    let samples: Vec<i16> = parts
        .iter()
        .filter(|part| part.sample_rate > 0)
        .flat_map(|part| resample(&part.samples, part.sample_rate, SPEECH_RATE))
        .map(|sample| (sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)).round() as i16)
        .collect();
    let long_enough = samples.len() as f64 >= f64::from(SPEECH_RATE) * MIN_SECONDS;
    long_enough.then(|| wav::encode(&samples, SPEECH_RATE, 1))
}

/// How loud `samples` are, from 0 to 1 over the range of speech.
pub fn level(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let power = samples.iter().map(|sample| sample * sample).sum::<f32>() / samples.len() as f32;
    (power.sqrt() * 6.0).clamp(0.0, 1.0)
}

/// Changes the sample rate with a windowed sinc filter, which also removes
/// what the new rate cannot hold.
fn resample(samples: &[f32], from: u32, to: u32) -> Vec<f32> {
    /// Zero crossings of the sinc on each side.
    const CROSSINGS: f64 = 16.0;

    if from == to {
        return samples.to_vec();
    }
    let divisor = gcd(from, to);
    let (step, phases) = (u64::from(from / divisor), u64::from(to / divisor));
    let cutoff = (f64::from(to) / f64::from(from)).min(1.0);
    let reach = CROSSINGS / cutoff;
    let side = reach.ceil() as i64;

    // An output sample falls between two input samples in one of `phases`
    // ways; each has its own weights.
    let filters: Vec<Vec<f32>> = (0..phases)
        .map(|phase| {
            let offset = phase as f64 / phases as f64;
            (-side..=side)
                .map(|tap| {
                    let distance = tap as f64 - offset;
                    let window = (PI * (distance / reach).clamp(-1.0, 1.0)).cos() * 0.5 + 0.5;
                    (cutoff * sinc(cutoff * distance) * window) as f32
                })
                .collect()
        })
        .collect();

    let count = samples.len() as u64 * phases / step;
    (0..count)
        .map(|index| {
            let position = index * step;
            let first = (position / phases) as i64 - side;
            let filter = &filters[(position % phases) as usize];
            let skipped = first.min(0).unsigned_abs() as usize;
            filter[skipped..]
                .iter()
                .zip(&samples[first.max(0) as usize..])
                .map(|(weight, sample)| weight * sample)
                .sum()
        })
        .collect()
}

fn sinc(x: f64) -> f64 {
    if x == 0.0 {
        1.0
    } else {
        (PI * x).sin() / (PI * x)
    }
}

fn gcd(a: u32, b: u32) -> u32 {
    if b == 0 { a } else { gcd(b, a % b) }
}
