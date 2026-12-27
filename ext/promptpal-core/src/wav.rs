//! WAV files of 16-bit PCM.

/// `samples` with a WAV header.
pub fn encode(samples: &[i16], sample_rate: u32, channels: u16) -> Vec<u8> {
    const HEADER: usize = 44;
    const BYTES_PER_SAMPLE: u16 = 2;
    let data_size = (samples.len() * usize::from(BYTES_PER_SAMPLE)) as u32;
    let block_align = channels * BYTES_PER_SAMPLE;

    let mut wav = Vec::with_capacity(HEADER + data_size as usize);
    wav.extend(b"RIFF");
    wav.extend((36 + data_size).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    wav.extend(1u16.to_le_bytes()); // PCM
    wav.extend(channels.to_le_bytes());
    wav.extend(sample_rate.to_le_bytes());
    wav.extend((sample_rate * u32::from(block_align)).to_le_bytes());
    wav.extend(block_align.to_le_bytes());
    wav.extend((BYTES_PER_SAMPLE * 8).to_le_bytes());
    wav.extend(b"data");
    wav.extend(data_size.to_le_bytes());
    wav.extend(samples.iter().flat_map(|sample| sample.to_le_bytes()));
    wav
}
