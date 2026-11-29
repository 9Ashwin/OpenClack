//! Procedural 16-bit PCM WAV synthesis, embedded CC0 cat handover audio, macOS native chimes, and low-latency NSSound playback.
use crate::model::{Catalog, VoiceKind};
use std::{collections::HashMap, f64::consts::PI, fs, path::Path};

const SAMPLE_RATE: u32 = 44_100;
const CAT_BANTER_WAV: &[u8] = include_bytes!("../assets/cat-banter.wav");
const CAT_MEOW_WAV: &[u8] = include_bytes!("../assets/cat-meow.wav");

/// Return embedded CC0 cat banter resampled to 44.1 kHz mono 16-bit PCM WAV for offline demo mixing.
pub fn cat_banter_wav_44k() -> Vec<u8> {
    if CAT_BANTER_WAV.len() <= 44 {
        return synthesize_handover_wav("soft-chime");
    }
    let src: Vec<f64> = CAT_BANTER_WAV[44..]
        .chunks_exact(2)
        .map(|c| i16::from_le_bytes([c[0], c[1]]) as f64 / 32_768.0)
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
                        "cat-banter" => SoundPool::from_wav_variants(&[CAT_BANTER_WAV.to_vec()]),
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
            let effective_tone = if incoming_voice != VoiceKind::Cat
                && matches!(tone_id, "cat-banter" | "cat-meow")
            {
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
                "cat-banter"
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
        for duel in [CAT_BANTER_WAV, CAT_MEOW_WAV] {
            assert_eq!(&duel[0..4], b"RIFF");
            assert_eq!(&duel[8..12], b"WAVE");
            assert!(duel.len() > 20_000, "embedded cat wav too short");
        }
        for tone in ["soft-chime", "arcade-duel"] {
            let duel = synthesize_handover_wav(tone);
            assert_eq!(&duel[0..4], b"RIFF");
            assert_eq!(&duel[8..12], b"WAVE");
            assert!(duel.len() > 60_000, "handover wav too short for {tone}");
        }
    }
}
