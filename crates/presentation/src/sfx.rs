//! Procedural 100% offline 16-bit PCM WAV sound effects for EYDORA v0.3.
//! Zero external audio assets, zero licensing risk, tiny RAM footprint (< 1 MB total).

use bevy::{
    audio::{AudioPlayer, AudioSource, PlaybackSettings, Volume},
    prelude::*,
};

const SAMPLE_RATE: u32 = 22_050;

#[derive(Resource)]
pub struct SfxAssets {
    pub sword_swing: Handle<AudioSource>,
    pub sword_hit: Handle<AudioSource>,
    pub shield_block: Handle<AudioSource>,
    pub parry_ring: Handle<AudioSource>,
    pub shard_pulse: Handle<AudioSource>,
    pub war_cry: Handle<AudioSource>,
    pub storm_dash: Handle<AudioSource>,
    pub victory_fanfare: Handle<AudioSource>,
    pub coin_trade: Handle<AudioSource>,
    pub muted: bool,
}

impl SfxAssets {
    pub fn build(audio_assets: &mut Assets<AudioSource>) -> Self {
        Self {
            sword_swing: audio_assets.add(make_wav_source(gen_sword_swing())),
            sword_hit: audio_assets.add(make_wav_source(gen_sword_hit())),
            shield_block: audio_assets.add(make_wav_source(gen_shield_block())),
            parry_ring: audio_assets.add(make_wav_source(gen_parry_ring())),
            shard_pulse: audio_assets.add(make_wav_source(gen_shard_pulse())),
            war_cry: audio_assets.add(make_wav_source(gen_war_cry())),
            storm_dash: audio_assets.add(make_wav_source(gen_storm_dash())),
            victory_fanfare: audio_assets.add(make_wav_source(gen_victory_fanfare())),
            coin_trade: audio_assets.add(make_wav_source(gen_coin_trade())),
            muted: false,
        }
    }

    pub fn play(&self, commands: &mut Commands, handle: &Handle<AudioSource>, volume: f32) {
        if self.muted {
            return;
        }
        commands.spawn((
            AudioPlayer::new(handle.clone()),
            PlaybackSettings::DESPAWN.with_volume(Volume::new(volume.clamp(0.0, 1.0))),
        ));
    }
}

fn make_wav_source(samples: Vec<i16>) -> AudioSource {
    let data_bytes = (samples.len() * 2) as u32;
    let file_size = 36 + data_bytes;
    let mut wav = Vec::with_capacity(44 + data_bytes as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&file_size.to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes()); // PCM chunk size
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM format
    wav.extend_from_slice(&1u16.to_le_bytes()); // Mono
    wav.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    wav.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes()); // Byte rate
    wav.extend_from_slice(&2u16.to_le_bytes()); // Block align
    wav.extend_from_slice(&16u16.to_le_bytes()); // Bits per sample
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_bytes.to_le_bytes());
    for s in samples {
        wav.extend_from_slice(&s.to_le_bytes());
    }
    AudioSource { bytes: wav.into() }
}

/// Deterministic fast noise in [-1.0, 1.0].
fn noise(seed: &mut u32) -> f32 {
    *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    ((*seed >> 8) as f32 / 8_388_608.0) - 1.0
}

fn to_i16(v: f32) -> i16 {
    (v.clamp(-1.0, 1.0) * 28_000.0) as i16
}

/// Crisp air whoosh for sword swing.
fn gen_sword_swing() -> Vec<i16> {
    let len = (SAMPLE_RATE as f32 * 0.16) as usize;
    let mut out = Vec::with_capacity(len);
    let mut seed = 101u32;
    let mut lp = 0.0f32;
    for i in 0..len {
        let t = i as f32 / len as f32;
        let env = (t * std::f32::consts::PI).sin().powf(1.4);
        let n = noise(&mut seed);
        let alpha = 0.08 + 0.22 * (1.0 - t);
        lp += alpha * (n - lp);
        let tone = (2.0 * std::f32::consts::PI * (420.0 - 240.0 * t) * (i as f32 / SAMPLE_RATE as f32)).sin() * 0.18;
        out.push(to_i16((lp * 1.6 + tone) * env * 0.75));
    }
    out
}

/// Punchy metallic impact + crunch for sword hit.
fn gen_sword_hit() -> Vec<i16> {
    let len = (SAMPLE_RATE as f32 * 0.18) as usize;
    let mut out = Vec::with_capacity(len);
    let mut seed = 202u32;
    for i in 0..len {
        let t = i as f32 / SAMPLE_RATE as f32;
        let env = (-t * 22.0).exp();
        let thud = (2.0 * std::f32::consts::PI * (140.0 - 70.0 * t) * t).sin() * 0.65;
        let clang = (2.0 * std::f32::consts::PI * 920.0 * t).sin() * 0.25
            + (2.0 * std::f32::consts::PI * 1410.0 * t).sin() * 0.15;
        let crunch = noise(&mut seed) * 0.55 * (-t * 36.0).exp();
        out.push(to_i16((thud + clang + crunch) * env));
    }
    out
}

/// Heavy wooden/iron shield block thud.
fn gen_shield_block() -> Vec<i16> {
    let len = (SAMPLE_RATE as f32 * 0.14) as usize;
    let mut out = Vec::with_capacity(len);
    let mut seed = 303u32;
    for i in 0..len {
        let t = i as f32 / SAMPLE_RATE as f32;
        let env = (-t * 26.0).exp();
        let low = (2.0 * std::f32::consts::PI * 110.0 * t).sin() * 0.75;
        let rim = (2.0 * std::f32::consts::PI * 520.0 * t).sin() * 0.25;
        let n = noise(&mut seed) * 0.35 * (-t * 45.0).exp();
        out.push(to_i16((low + rim + n) * env));
    }
    out
}

/// Bright resonant steel ring for Perfect Parry!
fn gen_parry_ring() -> Vec<i16> {
    let len = (SAMPLE_RATE as f32 * 0.38) as usize;
    let mut out = Vec::with_capacity(len);
    for i in 0..len {
        let t = i as f32 / SAMPLE_RATE as f32;
        let env = (-t * 8.5).exp();
        let s = (2.0 * std::f32::consts::PI * 1180.0 * t).sin() * 0.45
            + (2.0 * std::f32::consts::PI * 1790.0 * t).sin() * 0.35
            + (2.0 * std::f32::consts::PI * 2640.0 * t).sin() * 0.22;
        out.push(to_i16(s * env));
    }
    out
}

/// Crackling divine thunderclap for Storm Shard Pulse [Q].
fn gen_shard_pulse() -> Vec<i16> {
    let len = (SAMPLE_RATE as f32 * 0.45) as usize;
    let mut out = Vec::with_capacity(len);
    let mut seed = 404u32;
    for i in 0..len {
        let t = i as f32 / SAMPLE_RATE as f32;
        let env = (-t * 6.5).exp();
        let boom = (2.0 * std::f32::consts::PI * (95.0 - 45.0 * t) * t).sin() * 0.65;
        let zap = (2.0 * std::f32::consts::PI * (640.0 + 420.0 * (t * 40.0).sin()) * t).sin() * 0.28;
        let crackle = noise(&mut seed) * 0.50 * (-t * 12.0).exp();
        out.push(to_i16((boom + zap + crackle) * env));
    }
    out
}

/// Heroic brass war horn for War Cry [E].
fn gen_war_cry() -> Vec<i16> {
    let len = (SAMPLE_RATE as f32 * 0.55) as usize;
    let mut out = Vec::with_capacity(len);
    for i in 0..len {
        let t = i as f32 / SAMPLE_RATE as f32;
        let attack = (t / 0.06).min(1.0);
        let release = ((0.55 - t) / 0.18).clamp(0.0, 1.0);
        let env = attack * release;
        let f = 220.0 + 18.0 * (t * 6.0).min(1.0);
        // Brass-like harmonics
        let s = (2.0 * std::f32::consts::PI * f * t).sin() * 0.50
            + (2.0 * std::f32::consts::PI * f * 2.0 * t).sin() * 0.30
            + (2.0 * std::f32::consts::PI * f * 3.0 * t).sin() * 0.18;
        out.push(to_i16(s * env * 0.85));
    }
    out
}

/// High-speed electric dash slash for Storm Dash [C].
fn gen_storm_dash() -> Vec<i16> {
    let len = (SAMPLE_RATE as f32 * 0.24) as usize;
    let mut out = Vec::with_capacity(len);
    let mut seed = 505u32;
    for i in 0..len {
        let t = i as f32 / SAMPLE_RATE as f32;
        let env = (-t * 11.0).exp();
        let sweep = (2.0 * std::f32::consts::PI * (880.0 - 520.0 * t) * t).sin() * 0.45;
        let n = noise(&mut seed) * 0.45;
        out.push(to_i16((sweep + n) * env * 0.85));
    }
    out
}

/// Short 3-note triumph chord for Victory / Settlement Capture.
fn gen_victory_fanfare() -> Vec<i16> {
    let len = (SAMPLE_RATE as f32 * 0.72) as usize;
    let mut out = Vec::with_capacity(len);
    let notes = [(0.0, 440.0), (0.16, 554.37), (0.32, 659.25)];
    for i in 0..len {
        let t = i as f32 / SAMPLE_RATE as f32;
        let mut s = 0.0;
        for &(start, freq) in &notes {
            if t >= start {
                let lt = t - start;
                let env = (-lt * 5.0).exp() * (lt / 0.02).min(1.0);
                s += (2.0 * std::f32::consts::PI * freq * lt).sin() * 0.35 * env
                    + (2.0 * std::f32::consts::PI * freq * 2.0 * lt).sin() * 0.12 * env;
            }
        }
        out.push(to_i16(s));
    }
    out
}

/// Crisp coin chime for trading / diplomacy / quest completion.
fn gen_coin_trade() -> Vec<i16> {
    let len = (SAMPLE_RATE as f32 * 0.22) as usize;
    let mut out = Vec::with_capacity(len);
    for i in 0..len {
        let t = i as f32 / SAMPLE_RATE as f32;
        let f = if t < 0.08 { 1318.5 } else { 1760.0 };
        let env = (-t * 14.0).exp();
        let s = (2.0 * std::f32::consts::PI * f * t).sin() * 0.55;
        out.push(to_i16(s * env));
    }
    out
}
