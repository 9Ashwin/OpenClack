//! Procedural 16-bit PCM WAV synthesis, embedded CC0 cat handover audio, and low-latency native audio playback.
use crate::model::{Catalog, VoiceKind};
#[cfg(target_os = "macos")]
use std::path::Path;
use std::{collections::HashMap, f64::consts::PI, fs};

const SAMPLE_RATE: u32 = 44_100;
const CAT_MEOW_WAV: &[u8] = include_bytes!("../assets/cat-meow.wav");

/// Return embedded CC0 cute cat meow resampled to 44.1 kHz mono 16-bit PCM WAV for offline demo mixing.
#[allow(dead_code)]
pub fn cat_meow_wav_44k() -> Vec<u8> {
    if CAT_MEOW_WAV.len() <= 44 {
        return synthesize_handover_wav("soft-chime");
    }
    let src: Vec<f64> = CAT_MEOW_WAV[44..]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&[lo, hi]| i16::from_le_bytes([lo, hi]) as f64 / 32_768.0)
        .collect();
    // Source is 22,050 Hz -> 2x linear interpolation to 44,100 Hz.
    let mut out = Vec::with_capacity(src.len() * 2);
    for i in 0..src.len() {
        let a = src[i];
        let b = if i + 1 < src.len() { src[i + 1] } else { a };
        out.push(a);
        out.push((a + b) * 0.5);
    }
    encode_wav_mono(&out)
}

/// Encode mono f64 samples (-1.0..1.0) into a standard 16-bit PCM WAV buffer.
pub fn encode_wav_mono(samples: &[f64]) -> Vec<u8> {
    let data_bytes = (samples.len() * 2) as u32;
    let riff_size = 36 + data_bytes;
    let mut out = Vec::with_capacity(44 + data_bytes as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_size.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    out.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes()); // byte rate
    out.extend_from_slice(&2u16.to_le_bytes()); // block align
    out.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());
    for &s in samples {
        let clamped = s.clamp(-0.98, 0.98);
        let pcm = (clamped * 32_767.0) as i16;
        out.extend_from_slice(&pcm.to_le_bytes());
    }
    out
}

/// Simple deterministic PRNG for repeatable organic transient noise.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next_f64(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let bits = (self.0 >> 32) as u32;
        (bits as f64 / u32::MAX as f64) * 2.0 - 1.0
    }
}

/// Synthesize mechanical keyboard switch sound by profile id.
pub fn synthesize_keyboard_wav(tone_id: &str, variant: u32) -> Vec<u8> {
    let duration_secs = 0.085;
    let len = (SAMPLE_RATE as f64 * duration_secs) as usize;
    let mut rng = Rng::new(0xA17C_5512_u64.wrapping_add(variant as u64 * 7919));
    let pitch_jitter = 1.0 + ((variant % 5) as f64 - 2.0) * 0.025;
    let mut samples = vec![0.0; len];
    let mut lp = 0.0;

    for (i, slot) in samples.iter_mut().enumerate() {
        let t = i as f64 / SAMPLE_RATE as f64;
        let noise = rng.next_f64();
        lp += (noise - lp) * 0.35;
        let hp = noise - lp;

        let val = match tone_id {
            "linear-red" => {
                let body = (2.0 * PI * 195.0 * pitch_jitter * t).sin() * (-t * 58.0).exp() * 0.65;
                let cavity = (2.0 * PI * 470.0 * pitch_jitter * t).sin() * (-t * 95.0).exp() * 0.30;
                let thud = lp * (-t * 140.0).exp() * 0.55;
                let soft_snap = hp * (-t * 420.0).exp() * 0.16;
                body + cavity + thud + soft_snap
            }
            "clicky-blue" => {
                let click1 =
                    (2.0 * PI * 3200.0 * pitch_jitter * t).sin() * (-t * 520.0).exp() * 0.60;
                let click2 = if t > 0.0045 {
                    let dt = t - 0.0045;
                    (2.0 * PI * 2450.0 * pitch_jitter * dt).sin() * (-dt * 380.0).exp() * 0.45
                } else {
                    0.0
                };
                let bottom = (2.0 * PI * 310.0 * pitch_jitter * t).sin() * (-t * 70.0).exp() * 0.42;
                let burst = hp * (-t * 460.0).exp() * 0.58;
                click1 + click2 + bottom + burst
            }
            "topre-thock" => {
                let dome = (2.0 * PI * 155.0 * pitch_jitter * t).sin() * (-t * 48.0).exp() * 0.78;
                let warm = (2.0 * PI * 340.0 * pitch_jitter * t).sin() * (-t * 82.0).exp() * 0.32;
                let muted = lp * (-t * 115.0).exp() * 0.50;
                dome + warm + muted
            }
            _ => {
                let bump = (2.0 * PI * 1650.0 * pitch_jitter * t).sin() * (-t * 360.0).exp() * 0.44;
                let body = (2.0 * PI * 265.0 * pitch_jitter * t).sin() * (-t * 62.0).exp() * 0.58;
                let pbt = if t > 0.006 {
                    let dt = t - 0.006;
                    (2.0 * PI * 760.0 * pitch_jitter * dt).sin() * (-dt * 145.0).exp() * 0.36
                } else {
                    0.0
                };
                let transient = hp * (-t * 390.0).exp() * 0.40 + lp * (-t * 160.0).exp() * 0.32;
                bump + body + pbt + transient
            }
        };
        let fade_in = (t / 0.0008).min(1.0);
        *slot = (val * fade_in * 0.85).tanh();
    }
    encode_wav_mono(&samples)
}

/// Synthesize mouse microswitch click sound by profile id.
pub fn synthesize_mouse_wav(tone_id: &str) -> Vec<u8> {
    let duration_secs = 0.050;
    let len = (SAMPLE_RATE as f64 * duration_secs) as usize;
    let mut rng = Rng::new(0x51A0_229B);
    let mut samples = vec![0.0; len];
    let mut lp = 0.0;

    for (i, slot) in samples.iter_mut().enumerate() {
        let t = i as f64 / SAMPLE_RATE as f64;
        let noise = rng.next_f64();
        lp += (noise - lp) * 0.30;
        let hp = noise - lp;

        let val = match tone_id {
            "silent" => {
                let tap = (2.0 * PI * 320.0 * t).sin() * (-t * 170.0).exp() * 0.42;
                let cushion = lp * (-t * 240.0).exp() * 0.35;
                tap + cushion
            }
            "mechanical" => {
                let snap = (2.0 * PI * 2900.0 * t).sin() * (-t * 580.0).exp() * 0.62;
                let housing = (2.0 * PI * 680.0 * t).sin() * (-t * 150.0).exp() * 0.40;
                let rebound = if t > 0.009 {
                    let dt = t - 0.009;
                    (2.0 * PI * 2100.0 * dt).sin() * (-dt * 420.0).exp() * 0.25
                } else {
                    0.0
                };
                snap + housing + rebound + hp * (-t * 500.0).exp() * 0.48
            }
            _ => {
                let snap = (2.0 * PI * 2400.0 * t).sin() * (-t * 520.0).exp() * 0.52;
                let body = (2.0 * PI * 520.0 * t).sin() * (-t * 165.0).exp() * 0.36;
                snap + body + hp * (-t * 520.0).exp() * 0.44
            }
        };
        let fade_in = (t / 0.0005).min(1.0);
        *slot = (val * fade_in * 0.85).tanh();
    }
    encode_wav_mono(&samples)
}

/// Synthesize a clean, pleasant universal handover sound (fits ALL companions: cats, knights, anime, custom).
pub fn synthesize_handover_wav(tone_id: &str) -> Vec<u8> {
    let duration_secs = 1.35;
    let len = (SAMPLE_RATE as f64 * duration_secs) as usize;
    let mut samples = vec![0.0; len];

    match tone_id {
        "arcade-duel" => {
            // Playful warm marimba call-and-response: incoming enters (C5-E5-G5) -> rival answers (F5-A5) -> resolve (C6)
            let notes: [(f64, f64, f64, f64); 6] = [
                (0.04, 523.25, 0.24, 0.52),  // C5
                (0.16, 659.25, 0.24, 0.54),  // E5
                (0.28, 783.99, 0.28, 0.58),  // G5
                (0.54, 698.46, 0.22, 0.46),  // F5
                (0.68, 880.00, 0.26, 0.52),  // A5
                (0.88, 1046.50, 0.44, 0.64), // C6 victory chime
            ];
            for (start, freq, dur, gain) in notes {
                add_acoustic_pluck(&mut samples, start, freq, dur, gain, 0.18);
            }
        }
        _ => {
            // "soft-chime" (default): warm Apple/Nintendo-style kalimba & celesta handover chord (zero harshness!)
            let notes: [(f64, f64, f64, f64); 5] = [
                (0.03, 523.25, 0.42, 0.42),  // C5
                (0.15, 659.25, 0.42, 0.46),  // E5
                (0.28, 783.99, 0.48, 0.50),  // G5
                (0.44, 987.77, 0.50, 0.42),  // B5
                (0.60, 1046.50, 0.72, 0.54), // C6 warm bell tail
            ];
            for (start, freq, dur, gain) in notes {
                add_acoustic_pluck(&mut samples, start, freq, dur, gain, 0.12);
            }
        }
    }

    for s in &mut samples {
        *s = (*s * 0.80).tanh();
    }
    encode_wav_mono(&samples)
}

/// Pure warm acoustic kalimba/celesta pluck with soft 4.5ms attack and natural exponential harmonic decay.
fn add_acoustic_pluck(
    out: &mut [f64],
    start_sec: f64,
    freq: f64,
    dur_sec: f64,
    gain: f64,
    overtone: f64,
) {
    let start_i = (start_sec * SAMPLE_RATE as f64) as usize;
    let count = (dur_sec * SAMPLE_RATE as f64) as usize;
    for k in 0..count {
        let idx = start_i + k;
        if idx >= out.len() {
            break;
        }
        let t = k as f64 / SAMPLE_RATE as f64;
        let attack = (t / 0.0045).min(1.0);
        let decay = (-t * (4.6 / dur_sec.max(0.15))).exp();
        let over_decay = (-t * (14.0 / dur_sec.max(0.15))).exp();
        let w = 2.0 * PI * freq * t;
        let body = w.sin() * 0.78
            + (w * 2.0).sin() * overtone * over_decay
            + (w * 3.0).sin() * 0.05 * over_decay;
        out[idx] += body * attack * decay * gain;
    }
}

#[cfg(target_os = "macos")]
mod mac_player {
    use super::*;
    use objc2::{rc::Retained, AllocAnyThread};
    use objc2_app_kit::NSSound;
    use objc2_foundation::{NSData, NSString};

    struct SoundPool {
        voices: Vec<Retained<NSSound>>,
        cursor: usize,
    }

    impl SoundPool {
        fn from_wav_variants(variants: &[Vec<u8>]) -> Option<Self> {
            let mut voices = Vec::new();
            for wav in variants {
                let data = NSData::with_bytes(wav);
                if let Some(sound) = NSSound::initWithData(NSSound::alloc(), &data) {
                    voices.push(sound);
                }
            }
            if voices.is_empty() {
                None
            } else {
                Some(Self { voices, cursor: 0 })
            }
        }

        fn from_system_sound(name: &str) -> Option<Self> {
            let s = NSSound::soundNamed(&NSString::from_str(name))?;
            Some(Self {
                voices: vec![s],
                cursor: 0,
            })
        }

        fn play(&mut self, volume: f32) {
            if self.voices.is_empty() || volume <= 0.001 {
                return;
            }
            let sound = &self.voices[self.cursor % self.voices.len()];
            self.cursor = self.cursor.wrapping_add(1);
            sound.stop();
            sound.setCurrentTime(0.0);
            sound.setVolume(volume.clamp(0.0, 1.0));
            sound.play();
        }
    }

    pub struct AudioEngine {
        keyboard: HashMap<String, SoundPool>,
        mouse: HashMap<String, SoundPool>,
        duel_tones: HashMap<String, SoundPool>,
        global_duel: Option<SoundPool>,
        custom_voices: HashMap<String, SoundPool>,
    }

    impl AudioEngine {
        pub fn new(catalog: &Catalog) -> Self {
            let mut engine = Self {
                keyboard: HashMap::new(),
                mouse: HashMap::new(),
                duel_tones: HashMap::new(),
                global_duel: None,
                custom_voices: HashMap::new(),
            };
            engine.reload(catalog);
            engine
        }

        pub fn reload(&mut self, catalog: &Catalog) {
            self.keyboard.clear();
            self.mouse.clear();
            self.duel_tones.clear();
            self.custom_voices.clear();

            for opt in &catalog.keyboard_tones {
                let variants = if let Some(path) = &opt.custom_path {
                    load_wav_pool(path, 6)
                } else {
                    (0..6)
                        .map(|v| synthesize_keyboard_wav(&opt.id, v))
                        .collect()
                };
                if let Some(pool) = SoundPool::from_wav_variants(&variants) {
                    self.keyboard.insert(opt.id.clone(), pool);
                }
            }

            for opt in &catalog.mouse_tones {
                let variants = if let Some(path) = &opt.custom_path {
                    load_wav_pool(path, 4)
                } else {
                    let wav = synthesize_mouse_wav(&opt.id);
                    vec![wav.clone(), wav.clone(), wav.clone(), wav]
                };
                if let Some(pool) = SoundPool::from_wav_variants(&variants) {
                    self.mouse.insert(opt.id.clone(), pool);
                }
            }

            for opt in &catalog.duel_tones {
                let pool = if let Some(path) = &opt.custom_path {
                    SoundPool::from_wav_variants(&load_wav_pool(path, 1))
                } else {
                    match opt.id.as_str() {
                        "cat-meow" => SoundPool::from_wav_variants(&[CAT_MEOW_WAV.to_vec()]),
                        "macos-glass" => SoundPool::from_system_sound("Glass").or_else(|| {
                            SoundPool::from_wav_variants(&[synthesize_handover_wav("soft-chime")])
                        }),
                        "macos-hero" => SoundPool::from_system_sound("Hero").or_else(|| {
                            SoundPool::from_wav_variants(&[synthesize_handover_wav("soft-chime")])
                        }),
                        other => SoundPool::from_wav_variants(&[synthesize_handover_wav(other)]),
                    }
                };
                if let Some(p) = pool {
                    self.duel_tones.insert(opt.id.clone(), p);
                }
            }

            self.global_duel = catalog
                .custom_duel_wav
                .as_deref()
                .and_then(|p| fs::read(p).ok())
                .and_then(|bytes| SoundPool::from_wav_variants(&[bytes]));

            for (pet_id, path) in &catalog.custom_voices {
                if let Ok(bytes) = fs::read(path) {
                    if let Some(pool) = SoundPool::from_wav_variants(&[bytes]) {
                        self.custom_voices.insert(pet_id.clone(), pool);
                    }
                }
            }
        }

        pub fn play_keyboard(&mut self, tone_id: &str, volume_pct: u8) {
            let vol = volume_pct as f32 / 100.0;
            let key = if self.keyboard.contains_key(tone_id) {
                tone_id
            } else {
                "mx-clear"
            };
            if let Some(pool) = self.keyboard.get_mut(key) {
                pool.play(vol);
            }
        }

        pub fn play_mouse(&mut self, tone_id: &str, volume_pct: u8) {
            let vol = volume_pct as f32 / 100.0;
            let key = if self.mouse.contains_key(tone_id) {
                tone_id
            } else {
                "crisp"
            };
            if let Some(pool) = self.mouse.get_mut(key) {
                pool.play(vol);
            }
        }

        /// Play handover sound: per-character `sounds/voices/<incoming_id>.wav`, global `sounds/duel.wav`,
        /// or the selected handover sound (`cat-banter`, `cat-meow`, `soft-chime`, `macos-glass`, etc.).
        /// Non-cat companions automatically fall back to `soft-chime` when a cat-meow profile is selected.
        pub fn play_duel(&mut self, tone_id: &str, incoming_id: &str, incoming_voice: VoiceKind) {
            if let Some(pool) = self.custom_voices.get_mut(incoming_id) {
                pool.play(0.85);
                return;
            }
            if let Some(pool) = self.global_duel.as_mut() {
                pool.play(0.85);
                return;
            }
            let effective_tone = if incoming_voice != VoiceKind::Cat && tone_id == "cat-meow" {
                "soft-chime"
            } else {
                tone_id
            };
            self.preview_duel(effective_tone);
        }

        pub fn preview_duel(&mut self, tone_id: &str) {
            let key = if self.duel_tones.contains_key(tone_id) {
                tone_id
            } else {
                "cat-meow"
            };
            if let Some(pool) = self.duel_tones.get_mut(key) {
                pool.play(0.82);
            }
        }
    }

    fn load_wav_pool(path: &Path, count: usize) -> Vec<Vec<u8>> {
        match fs::read(path) {
            Ok(bytes) if bytes.len() > 44 => vec![bytes; count],
            _ => Vec::new(),
        }
    }
}

#[cfg(target_os = "macos")]
pub use mac_player::AudioEngine;

#[cfg(target_os = "windows")]
mod win_player {
    use super::*;
    use std::{
        sync::{
            mpsc::{self, Receiver, Sender},
            Arc,
        },
        thread,
        time::Duration,
    };
    use windows::Win32::Media::Audio::{
        waveOutClose, waveOutOpen, waveOutPrepareHeader, waveOutReset, waveOutUnprepareHeader,
        waveOutWrite, HWAVEOUT, WAVEFORMATEX, WAVEHDR, WAVE_FORMAT_PCM, WAVE_MAPPER, WHDR_DONE,
    };

    struct PlayCmd {
        samples: Arc<Vec<f32>>,
        volume: f32,
    }

    /// Decode a 16-bit PCM WAV (mono or stereo, any sample rate) into 44.1 kHz mono f32 samples.
    fn decode_wav_44k(bytes: &[u8]) -> Option<Vec<f32>> {
        if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
            return None;
        }
        let mut channels = 1u16;
        let mut src_rate = SAMPLE_RATE;
        let mut bits = 16u16;
        let mut pos = 12usize;
        let mut data_slice: Option<&[u8]> = None;

        while pos + 8 <= bytes.len() {
            let id = &bytes[pos..pos + 4];
            let sz = u32::from_le_bytes([
                bytes[pos + 4],
                bytes[pos + 5],
                bytes[pos + 6],
                bytes[pos + 7],
            ]) as usize;
            let body_start = pos + 8;
            let body_end = (body_start + sz).min(bytes.len());
            if id == b"fmt " && body_end - body_start >= 16 {
                channels =
                    u16::from_le_bytes([bytes[body_start + 2], bytes[body_start + 3]]).max(1);
                src_rate = u32::from_le_bytes([
                    bytes[body_start + 4],
                    bytes[body_start + 5],
                    bytes[body_start + 6],
                    bytes[body_start + 7],
                ])
                .max(8000);
                bits = u16::from_le_bytes([bytes[body_start + 14], bytes[body_start + 15]]);
            } else if id == b"data" {
                data_slice = Some(&bytes[body_start..body_end]);
                break;
            }
            pos = body_end + (sz & 1);
        }
        let data = data_slice?;
        if bits != 16 {
            return None;
        }
        let ch = channels as usize;
        let frame_bytes = ch * 2;
        let frames = data.len() / frame_bytes;
        if frames == 0 {
            return None;
        }
        let mut mono = Vec::with_capacity(frames);
        for f in 0..frames {
            let mut sum = 0.0f32;
            for c in 0..ch {
                let off = f * frame_bytes + c * 2;
                let s = i16::from_le_bytes([data[off], data[off + 1]]) as f32 / 32_768.0;
                sum += s;
            }
            mono.push(sum / ch as f32);
        }
        if src_rate == SAMPLE_RATE {
            return Some(mono);
        }
        let ratio = src_rate as f64 / SAMPLE_RATE as f64;
        let out_len = ((mono.len() as f64) / ratio).round() as usize;
        let mut resampled = Vec::with_capacity(out_len);
        for i in 0..out_len {
            let src_pos = i as f64 * ratio;
            let idx = (src_pos as usize).min(mono.len() - 1);
            let next = (idx + 1).min(mono.len() - 1);
            let frac = (src_pos - idx as f64) as f32;
            resampled.push(mono[idx] * (1.0 - frac) + mono[next] * frac);
        }
        Some(resampled)
    }

    /// Background polyphonic WinMM waveOut mixer (unlimited rapid typing + smooth cat audio).
    fn run_mixer_thread(rx: Receiver<PlayCmd>) {
        const CHUNK_SAMPLES: usize = 512; // ~11.6ms low latency
        const NUM_BUFS: usize = 4;

        let fmt = WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_PCM as u16,
            nChannels: 1,
            nSamplesPerSec: SAMPLE_RATE,
            nAvgBytesPerSec: SAMPLE_RATE * 2,
            nBlockAlign: 2,
            wBitsPerSample: 16,
            cbSize: 0,
        };

        let mut hwo = HWAVEOUT::default();
        let open_res = unsafe {
            waveOutOpen(
                Some(&mut hwo),
                WAVE_MAPPER,
                &fmt,
                0,
                0,
                windows::Win32::Media::Audio::CALLBACK_NULL,
            )
        };
        if open_res != 0 {
            return;
        }

        let mut buffers: Vec<Box<[i16; CHUNK_SAMPLES]>> = (0..NUM_BUFS)
            .map(|_| Box::new([0i16; CHUNK_SAMPLES]))
            .collect();
        let mut headers: Vec<Box<WAVEHDR>> = buffers
            .iter_mut()
            .map(|b| {
                Box::new(WAVEHDR {
                    lpData: windows::core::PSTR(b.as_mut_ptr() as *mut u8),
                    dwBufferLength: (CHUNK_SAMPLES * 2) as u32,
                    dwFlags: WHDR_DONE,
                    ..Default::default()
                })
            })
            .collect();

        for hdr in &mut headers {
            unsafe {
                let _ =
                    waveOutPrepareHeader(hwo, hdr.as_mut(), std::mem::size_of::<WAVEHDR>() as u32);
                hdr.dwFlags |= WHDR_DONE;
            }
        }

        struct ActiveVoice {
            samples: Arc<Vec<f32>>,
            pos: usize,
            vol: f32,
        }
        let mut voices: Vec<ActiveVoice> = Vec::new();
        let mut cursor = 0usize;

        loop {
            // Sleep quietly with 0% CPU when no voices are playing!
            if voices.is_empty() {
                match rx.recv() {
                    Ok(cmd) => voices.push(ActiveVoice {
                        samples: cmd.samples,
                        pos: 0,
                        vol: cmd.volume,
                    }),
                    Err(_) => break,
                }
            }

            while let Ok(cmd) = rx.try_recv() {
                if voices.len() < 16 {
                    voices.push(ActiveVoice {
                        samples: cmd.samples,
                        pos: 0,
                        vol: cmd.volume,
                    });
                }
            }

            // Wait for next buffer slot to finish playing
            let hdr = &mut headers[cursor];
            if (hdr.dwFlags & WHDR_DONE) == 0 {
                thread::sleep(Duration::from_millis(4));
                continue;
            }

            let buf = &mut buffers[cursor];
            for sample_slot in buf.iter_mut() {
                let mut acc = 0.0f32;
                for v in &mut voices {
                    if v.pos < v.samples.len() {
                        acc += v.samples[v.pos] * v.vol;
                        v.pos += 1;
                    }
                }
                let soft = acc.tanh().clamp(-0.98, 0.98);
                *sample_slot = (soft * 32_767.0) as i16;
            }
            voices.retain(|v| v.pos < v.samples.len());

            hdr.dwFlags &= !WHDR_DONE;
            unsafe {
                let _ = waveOutWrite(hwo, hdr.as_mut(), std::mem::size_of::<WAVEHDR>() as u32);
            }
            cursor = (cursor + 1) % NUM_BUFS;
        }

        unsafe {
            let _ = waveOutReset(hwo);
            for hdr in &mut headers {
                let _ = waveOutUnprepareHeader(
                    hwo,
                    hdr.as_mut(),
                    std::mem::size_of::<WAVEHDR>() as u32,
                );
            }
            let _ = waveOutClose(hwo);
        }
    }

    pub struct AudioEngine {
        tx: Sender<PlayCmd>,
        keyboard: HashMap<String, Vec<Arc<Vec<f32>>>>,
        kb_cursor: usize,
        mouse: HashMap<String, Arc<Vec<f32>>>,
        duel_tones: HashMap<String, Arc<Vec<f32>>>,
        global_duel: Option<Arc<Vec<f32>>>,
        custom_voices: HashMap<String, Arc<Vec<f32>>>,
    }

    impl AudioEngine {
        pub fn new(catalog: &Catalog) -> Self {
            let (tx, rx) = mpsc::channel();
            let _ = thread::Builder::new()
                .name("openclack-audio".into())
                .spawn(move || run_mixer_thread(rx));
            let mut engine = Self {
                tx,
                keyboard: HashMap::new(),
                kb_cursor: 0,
                mouse: HashMap::new(),
                duel_tones: HashMap::new(),
                global_duel: None,
                custom_voices: HashMap::new(),
            };
            engine.reload(catalog);
            engine
        }

        pub fn reload(&mut self, catalog: &Catalog) {
            self.keyboard.clear();
            self.mouse.clear();
            self.duel_tones.clear();
            self.custom_voices.clear();

            for opt in &catalog.keyboard_tones {
                let variants: Vec<Arc<Vec<f32>>> = if let Some(path) = &opt.custom_path {
                    fs::read(path)
                        .ok()
                        .and_then(|b| decode_wav_44k(&b))
                        .map(|s| vec![Arc::new(s)])
                        .unwrap_or_default()
                } else {
                    (0..6)
                        .filter_map(|v| decode_wav_44k(&synthesize_keyboard_wav(&opt.id, v)))
                        .map(Arc::new)
                        .collect()
                };
                if !variants.is_empty() {
                    self.keyboard.insert(opt.id.clone(), variants);
                }
            }

            for opt in &catalog.mouse_tones {
                let pcm = if let Some(path) = &opt.custom_path {
                    fs::read(path).ok().and_then(|b| decode_wav_44k(&b))
                } else {
                    decode_wav_44k(&synthesize_mouse_wav(&opt.id))
                };
                if let Some(s) = pcm {
                    self.mouse.insert(opt.id.clone(), Arc::new(s));
                }
            }

            for opt in &catalog.duel_tones {
                let pcm = if let Some(path) = &opt.custom_path {
                    fs::read(path).ok().and_then(|b| decode_wav_44k(&b))
                } else {
                    match opt.id.as_str() {
                        "cat-meow" => decode_wav_44k(CAT_MEOW_WAV),
                        "macos-glass" => decode_wav_44k(&synthesize_handover_wav("soft-chime")),
                        "macos-hero" => decode_wav_44k(&synthesize_handover_wav("arcade-duel")),
                        other => decode_wav_44k(&synthesize_handover_wav(other)),
                    }
                };
                if let Some(s) = pcm {
                    self.duel_tones.insert(opt.id.clone(), Arc::new(s));
                }
            }

            self.global_duel = catalog
                .custom_duel_wav
                .as_deref()
                .and_then(|p| fs::read(p).ok())
                .and_then(|b| decode_wav_44k(&b))
                .map(Arc::new);

            for (pet_id, path) in &catalog.custom_voices {
                if let Some(s) = fs::read(path).ok().and_then(|b| decode_wav_44k(&b)) {
                    self.custom_voices.insert(pet_id.clone(), Arc::new(s));
                }
            }
        }

        fn emit(&self, samples: &Arc<Vec<f32>>, volume: f32) {
            if volume <= 0.001 {
                return;
            }
            let _ = self.tx.send(PlayCmd {
                samples: Arc::clone(samples),
                volume: volume.clamp(0.0, 1.0),
            });
        }

        pub fn play_keyboard(&mut self, tone_id: &str, volume_pct: u8) {
            let vol = volume_pct as f32 / 100.0;
            let key = if self.keyboard.contains_key(tone_id) {
                tone_id
            } else {
                "mx-clear"
            };
            if let Some(variants) = self.keyboard.get(key) {
                let s = &variants[self.kb_cursor % variants.len()];
                self.kb_cursor = self.kb_cursor.wrapping_add(1);
                self.emit(s, vol);
            }
        }

        pub fn play_mouse(&mut self, tone_id: &str, volume_pct: u8) {
            let vol = volume_pct as f32 / 100.0;
            let key = if self.mouse.contains_key(tone_id) {
                tone_id
            } else {
                "crisp"
            };
            if let Some(s) = self.mouse.get(key) {
                self.emit(s, vol);
            }
        }

        pub fn play_duel(&mut self, tone_id: &str, incoming_id: &str, incoming_voice: VoiceKind) {
            if let Some(s) = self.custom_voices.get(incoming_id) {
                self.emit(s, 0.85);
                return;
            }
            if let Some(s) = self.global_duel.as_ref() {
                self.emit(s, 0.85);
                return;
            }
            let effective_tone = if incoming_voice != VoiceKind::Cat && tone_id == "cat-meow" {
                "soft-chime"
            } else {
                tone_id
            };
            self.preview_duel(effective_tone);
        }

        pub fn preview_duel(&mut self, tone_id: &str) {
            let key = if self.duel_tones.contains_key(tone_id) {
                tone_id
            } else {
                "cat-meow"
            };
            if let Some(s) = self.duel_tones.get(key) {
                self.emit(s, 0.82);
            }
        }
    }
}

#[cfg(target_os = "windows")]
pub use win_player::AudioEngine;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn procedural_wavs_have_valid_riff_headers_and_signal() {
        for tone in ["mx-clear", "linear-red", "clicky-blue", "topre-thock"] {
            let wav = synthesize_keyboard_wav(tone, 0);
            assert_eq!(&wav[0..4], b"RIFF");
            assert_eq!(&wav[8..12], b"WAVE");
            assert!(wav.len() > 4000, "keyboard wav too short for {tone}");
        }
        for tone in ["crisp", "silent", "mechanical"] {
            let wav = synthesize_mouse_wav(tone);
            assert_eq!(&wav[0..4], b"RIFF");
            assert_eq!(&wav[8..12], b"WAVE");
            assert!(wav.len() > 2000, "mouse wav too short for {tone}");
        }
        assert_eq!(&CAT_MEOW_WAV[0..4], b"RIFF");
        assert_eq!(&CAT_MEOW_WAV[8..12], b"WAVE");
        assert!(CAT_MEOW_WAV.len() > 20_000, "embedded cat wav too short");
        for tone in ["soft-chime", "arcade-duel"] {
            let duel = synthesize_handover_wav(tone);
            assert_eq!(&duel[0..4], b"RIFF");
            assert_eq!(&duel[8..12], b"WAVE");
            assert!(duel.len() > 60_000, "handover wav too short for {tone}");
        }
    }
}
