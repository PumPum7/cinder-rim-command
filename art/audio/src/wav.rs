//! 16-bit PCM WAV files.
use std::fs;
use std::io;
use std::path::Path;

pub struct Wav {
    pub rate: u32,
    /// One vector per channel, as stored (-32768 to 32767).
    pub channels: Vec<Vec<i16>>,
}

pub fn quantise(x: f32) -> i16 {
    (x * 32767.0).round().clamp(-32768.0, 32767.0) as i16
}

pub fn write(path: &Path, rate: u32, channels: &[&[f32]]) -> io::Result<()> {
    let frames = channels[0].len();
    let ch = channels.len();
    let data_len = (frames * ch * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&(ch as u16).to_le_bytes());
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * ch as u32 * 2).to_le_bytes());
    out.extend_from_slice(&((ch * 2) as u16).to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for i in 0..frames {
        for c in channels {
            out.extend_from_slice(&quantise(c[i]).to_le_bytes());
        }
    }
    fs::write(path, out)
}

pub fn read(path: &Path) -> io::Result<Wav> {
    let bad = |m: &str| io::Error::new(io::ErrorKind::InvalidData, format!("{}: {m}", path.display()));
    let bytes = fs::read(path)?;
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err(bad("not a WAV file"));
    }
    let u16_at = |i: usize| u16::from_le_bytes([bytes[i], bytes[i + 1]]);
    let u32_at = |i: usize| u32::from_le_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]);
    let (mut rate, mut ch, mut pos) = (0u32, 0usize, 12usize);
    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let len = u32_at(pos + 4) as usize;
        let body = pos + 8;
        if id == b"fmt " {
            let format = u16_at(body);
            let bits = u16_at(body + 14);
            if !(format == 1 || format == 0xFFFE) || bits != 16 {
                return Err(bad("only 16-bit PCM is supported"));
            }
            ch = u16_at(body + 2) as usize;
            rate = u32_at(body + 4);
        } else if id == b"data" {
            if ch == 0 {
                return Err(bad("data before fmt"));
            }
            let end = (body + len).min(bytes.len());
            let mut channels = vec![Vec::new(); ch];
            for (i, pair) in bytes[body..end].chunks_exact(2).enumerate() {
                channels[i % ch].push(i16::from_le_bytes([pair[0], pair[1]]));
            }
            return Ok(Wav { rate, channels });
        }
        pos = body + len + (len & 1);
    }
    Err(bad("no data chunk"))
}
