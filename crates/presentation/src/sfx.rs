//! Layered 100% offline procedural 16-bit PCM WAV SFX + Looping World/Battle Ambience.
//! Inspired by Mount & Blade: Warband and Titan Quest: metallic steel clangs, leather/parchment
//! UI clicks, armor equip clinks, war drums in battle, and warm pastoral wind/harp on the map.

use bevy::{
    audio::{AudioPlayer, AudioSource, PlaybackSettings, Volume},
    prelude::*,
};

const SAMPLE_RATE: u32 = 22_050;

#[derive(Component)]
pub struct AmbienceAudio;

#[derive(Resource)]
pub struct SfxAssets {
    pub sword_swing: Handle<AudioSource>,
    pub sword_hit: Handle<AudioSource>,
    pub shield_block: Handle<AudioSource>,
    pub parry_ring: Handle<AudioSource>,
    pub dodge_whoosh: Handle<AudioSource>,
    pub shard_pulse: Handle<AudioSource>,
    pub war_cry: Handle<AudioSource>,
    pub storm_dash: Handle<AudioSource>,
    pub victory_fanfare: Handle<AudioSource>,
    pub level_up: Handle<AudioSource>,
    pub coin_trade: Handle<AudioSource>,
    pub ui_click: Handle<AudioSource>,
    pub ui_equip: Handle<AudioSource>,
    pub potion_drink: Handle<AudioSource>,
    pub loot_take: Handle<AudioSource>,
    pub world_ambience: Handle<AudioSource>,
    pub battle_ambience: Handle<AudioSource>,
    pub muted: bool,
}

impl SfxAssets {
    pub fn build(audio_assets: &mut Assets<AudioSource>) -> Self {
        Self {
            sword_swing: audio_assets.add(make_wav_source(gen_sword_swing())),
            sword_hit: audio_assets.add(make_wav_source(gen_sword_hit())),
            shield_block: audio_assets.add(make_wav_source(gen_shield_block())),
            parry_ring: audio_assets.add(make_wav_source(gen_parry_ring())),
            dodge_whoosh: audio_assets.add(make_wav_source(gen_dodge_whoosh())),
            shard_pulse: audio_assets.add(make_wav_source(gen_shard_pulse())),
            war_cry: audio_assets.add(make_wav_source(gen_war_cry())),
            storm_dash: audio_assets.add(make_wav_source(gen_storm_dash())),
            victory_fanfare: audio_assets.add(make_wav_source(gen_victory_fanfare())),
            level_up: audio_assets.add(make_wav_source(gen_level_up())),
            coin_trade: audio_assets.add(make_wav_source(gen_coin_trade())),
            ui_click: audio_assets.add(make_wav_source(gen_ui_click())),
            ui_equip: audio_assets.add(make_wav_source(gen_ui_equip())),
            potion_drink: audio_assets.add(make_wav_source(gen_potion_drink())),
            loot_take: audio_assets.add(make_wav_source(gen_loot_take())),
            world_ambience: audio_assets.add(make_wav_source(gen_world_ambience())),
            battle_ambience: audio_assets.add(make_wav_source(gen_battle_ambience())),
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

    pub fn spawn_loop<M: Component>(
        &self,
        commands: &mut Commands,
        handle: &Handle<AudioSource>,
        volume: f32,
        scene_marker: M,
    ) {
        if self.muted {
            return;
        }
        commands.spawn((
            AudioPlayer::new(handle.clone()),
            PlaybackSettings::LOOP.with_volume(Volume::new(volume.clamp(0.0, 1.0))),
            AmbienceAudio,
            scene_marker,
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
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    wav.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_bytes.to_le_bytes());
    for s in samples {
        wav.extend_from_slice(&s.to_le_bytes());
    }
    AudioSource { bytes: wav.into() }
}

fn noise(seed: &mut u32) -> f32 {
    *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    ((*seed >> 8) as f32 / 8_388_608.0) - 1.0
}

fn to_i16(v: f32) -> i16 {
    (v.clamp(-1.0, 1.0) * 29_000.0) as i16
}

/// Layered steel blade air-whoosh + subtle metallic whistle.
fn gen_sword_swing() -> Vec<i16> {
    let len = (SAMPLE_RATE as f32 * 0.19) as usize;
    let mut out = Vec::with_capacity(len);
    let mut seed = 101u32;
    let mut lp = 0.0f32;
    let mut hp_prev = 0.0f32;
    for i in 0..len {
        let frac = i as f32 / len as f32;
        let t = i as f32 / SAMPLE_RATE as f32;
        let env = (frac * std::f32::consts::PI).sin().powf(1.3);
        let n = noise(&mut seed);
        let alpha = 0.06 + 0.28 * (1.0 - frac);
        lp += alpha * (n - lp);
        let bp = lp - hp_prev * 0.45;
        hp_prev = lp;
        let shimmer = (std::f32::consts::TAU * (620.0 - 340.0 * frac) * t).sin() * 0.14;
        out.push(to_i16((bp * 1.9 + shimmer) * env * 0.80));
    }
    out
}

/// Heavy Warband-style steel clash + body thump + armor crunch.
fn gen_sword_hit() -> Vec<i16> {
    let len = (SAMPLE_RATE as f32 * 0.24) as usize;
    let mut out = Vec::with_capacity(len);
    let mut seed = 202u32;
    for i in 0..len {
        let t = i as f32 / SAMPLE_RATE as f32;
        let body = (std::f32::consts::TAU * (125.0 - 65.0 * t) * t).sin() * 0.65 * (-t * 20.0).exp();
        let steel = ((std::f32::consts::TAU * 860.0 * t).sin() * 0.28
            + (std::f32::consts::TAU * 1345.0 * t).sin() * 0.22
            + (std::f32::consts::TAU * 2190.0 * t).sin() * 0.14)
            * (-t * 15.0).exp();
        let crunch = noise(&mut seed) * 0.60 * (-t * 32.0).exp();
        out.push(to_i16((body + steel + crunch) * 0.92));
    }
    out
}

/// Deep oak-and-iron shield block impact.
fn gen_shield_block() -> Vec<i16> {
    let len = (SAMPLE_RATE as f32 * 0.18) as usize;
    let mut out = Vec::with_capacity(len);
    let mut seed = 303u32;
    for i in 0..len {
        let t = i as f32 / SAMPLE_RATE as f32;
        let wood = (std::f32::consts::TAU * (115.0 - 35.0 * t) * t).sin() * 0.72 * (-t * 22.0).exp();
        let boss = (std::f32::consts::TAU * 485.0 * t).sin() * 0.24 * (-t * 28.0).exp();
        let thud = noise(&mut seed) * 0.42 * (-t * 42.0).exp();
        out.push(to_i16(wood + boss + thud));
    }
    out
}

/// Shimmering resonant forged-steel ring for Perfect Parry!
fn gen_parry_ring() -> Vec<i16> {
    let len = (SAMPLE_RATE as f32 * 0.48) as usize;
    let mut out = Vec::with_capacity(len);
    let mut seed = 313u32;
    for i in 0..len {
        let t = i as f32 / SAMPLE_RATE as f32;
        let env = (-t * 7.2).exp();
        let ring = (std::f32::consts::TAU * 1140.0 * t).sin() * 0.40
            + (std::f32::consts::TAU * 1715.0 * t).sin() * 0.34
            + (std::f32::consts::TAU * 2580.0 * t).sin() * 0.22
            + (std::f32::consts::TAU * 3420.0 * t).sin() * 0.10;
        let spark = noise(&mut seed) * 0.35 * (-t * 48.0).exp();
        out.push(to_i16((ring * env + spark) * 0.90));
    }
    out
}

/// Quick leather/boot dodge roll whoosh.
fn gen_dodge_whoosh() -> Vec<i16> {
    let len = (SAMPLE_RATE as f32 * 0.16) as usize;
    let mut out = Vec::with_capacity(len);
    let mut seed = 333u32;
    let mut lp = 0.0f32;
    for i in 0..len {
        let frac = i as f32 / len as f32;
        let env = (frac * std::f32::consts::PI).sin();
        let n = noise(&mut seed);
        lp += 0.14 * (n - lp);
        out.push(to_i16(lp * env * 1.45));
    }
    out
}

/// Crackling divine thunderclap for Storm Shard Pulse [Q].
fn gen_shard_pulse() -> Vec<i16> {
    let len = (SAMPLE_RATE as f32 * 0.54) as usize;
    let mut out = Vec::with_capacity(len);
    let mut seed = 404u32;
    for i in 0..len {
        let t = i as f32 / SAMPLE_RATE as f32;
        let boom = (std::f32::consts::TAU * (90.0 - 40.0 * t) * t).sin() * 0.65 * (-t * 5.2).exp();
        let zap = (std::f32::consts::TAU * (620.0 + 440.0 * (t * 48.0).sin()) * t).sin()
            * 0.28
            * (-t * 7.5).exp();
        let crackle = noise(&mut seed) * 0.55 * (-t * 10.0).exp();
        out.push(to_i16((boom + zap + crackle) * 0.90));
    }
    out
}

/// Resonant medieval war horn for War Cry [E] & Siege Assault.
fn gen_war_cry() -> Vec<i16> {
    let len = (SAMPLE_RATE as f32 * 0.68) as usize;
    let mut out = Vec::with_capacity(len);
    for i in 0..len {
        let t = i as f32 / SAMPLE_RATE as f32;
        let attack = (t / 0.07).min(1.0);
        let release = ((0.68 - t) / 0.20).clamp(0.0, 1.0);
        let env = attack * release;
        let f = 196.0 + 22.0 * (t * 5.5).min(1.0);
        let vibrato = 1.0 + 0.008 * (t * 28.0).sin();
        let s = (std::f32::consts::TAU * f * vibrato * t).sin() * 0.45
            + (std::f32::consts::TAU * f * 2.0 * vibrato * t).sin() * 0.30
            + (std::f32::consts::TAU * f * 3.0 * vibrato * t).sin() * 0.18
            + (std::f32::consts::TAU * f * 4.0 * vibrato * t).sin() * 0.08;
        out.push(to_i16(s * env * 0.88));
    }
    out
}

/// High-speed electric dash slash for Storm Dash [C].
fn gen_storm_dash() -> Vec<i16> {
    let len = (SAMPLE_RATE as f32 * 0.26) as usize;
    let mut out = Vec::with_capacity(len);
    let mut seed = 505u32;
    for i in 0..len {
        let t = i as f32 / SAMPLE_RATE as f32;
        let env = (-t * 10.0).exp();
        let sweep = (std::f32::consts::TAU * (940.0 - 560.0 * t) * t).sin() * 0.45;
        let n = noise(&mut seed) * 0.48;
        out.push(to_i16((sweep + n) * env * 0.85));
    }
    out
}

/// Medieval 4-note brass/harp triumph chord for Victory & Fortress Capture.
fn gen_victory_fanfare() -> Vec<i16> {
    let len = (SAMPLE_RATE as f32 * 0.95) as usize;
    let mut out = Vec::with_capacity(len);
    let notes = [(0.0, 293.66), (0.14, 369.99), (0.28, 440.0), (0.44, 587.33)];
    for i in 0..len {
        let t = i as f32 / SAMPLE_RATE as f32;
        let mut s = 0.0;
        for &(start, freq) in &notes {
            if t >= start {
                let lt = t - start;
                let env = (-lt * 4.2).exp() * (lt / 0.025).min(1.0);
                s += ((std::f32::consts::TAU * freq * lt).sin() * 0.34
                    + (std::f32::consts::TAU * freq * 2.0 * lt).sin() * 0.15
                    + (std::f32::consts::TAU * freq * 3.0 * lt).sin() * 0.06)
                    * env;
            }
        }
        out.push(to_i16(s));
    }
    out
}

/// Titan Quest-style shimmering golden harp arpeggio for Level Up!
fn gen_level_up() -> Vec<i16> {
    let len = (SAMPLE_RATE as f32 * 0.90) as usize;
    let mut out = Vec::with_capacity(len);
    let notes = [
        (0.00, 440.0),
        (0.09, 554.37),
        (0.18, 659.25),
        (0.27, 880.0),
        (0.38, 1108.73),
    ];
    for i in 0..len {
        let t = i as f32 / SAMPLE_RATE as f32;
        let mut s = 0.0;
        for &(start, freq) in &notes {
            if t >= start {
                let lt = t - start;
                let env = (-lt * 5.0).exp() * (lt / 0.015).min(1.0);
                s += ((std::f32::consts::TAU * freq * lt).sin() * 0.30
                    + (std::f32::consts::TAU * freq * 2.0 * lt).sin() * 0.12)
                    * env;
            }
        }
        out.push(to_i16(s));
    }
    out
}

/// Crisp gold coin clink for trading & tribute.
fn gen_coin_trade() -> Vec<i16> {
    let len = (SAMPLE_RATE as f32 * 0.24) as usize;
    let mut out = Vec::with_capacity(len);
    for i in 0..len {
        let t = i as f32 / SAMPLE_RATE as f32;
        let c1 = (std::f32::consts::TAU * 1568.0 * t).sin() * 0.42 * (-t * 16.0).exp();
        let c2 = if t > 0.065 {
            let lt = t - 0.065;
            (std::f32::consts::TAU * 2093.0 * lt).sin() * 0.46 * (-lt * 14.0).exp()
        } else {
            0.0
        };
        out.push(to_i16(c1 + c2));
    }
    out
}

/// Tactile medieval wood/parchment click for UI menus & buttons.
fn gen_ui_click() -> Vec<i16> {
    let len = (SAMPLE_RATE as f32 * 0.06) as usize;
    let mut out = Vec::with_capacity(len);
    let mut seed = 606u32;
    for i in 0..len {
        let t = i as f32 / SAMPLE_RATE as f32;
        let env = (-t * 65.0).exp();
        let tap = (std::f32::consts::TAU * 420.0 * t).sin() * 0.50;
        let rustle = noise(&mut seed) * 0.35;
        out.push(to_i16((tap + rustle) * env * 0.75));
    }
    out
}

/// Metallic armor/sword buckle clink when equipping gear in Inventory!
fn gen_ui_equip() -> Vec<i16> {
    let len = (SAMPLE_RATE as f32 * 0.18) as usize;
    let mut out = Vec::with_capacity(len);
    let mut seed = 707u32;
    for i in 0..len {
        let t = i as f32 / SAMPLE_RATE as f32;
        let clink = ((std::f32::consts::TAU * 980.0 * t).sin() * 0.38
            + (std::f32::consts::TAU * 1640.0 * t).sin() * 0.26)
            * (-t * 22.0).exp();
        let leather = noise(&mut seed) * 0.30 * (-t * 38.0).exp();
        out.push(to_i16((clink + leather) * 0.85));
    }
    out
}

/// Bubbling potion drink sound!
fn gen_potion_drink() -> Vec<i16> {
    let len = (SAMPLE_RATE as f32 * 0.28) as usize;
    let mut out = Vec::with_capacity(len);
    for i in 0..len {
        let t = i as f32 / SAMPLE_RATE as f32;
        let f = 260.0 + 380.0 * ((t * 14.0).sin().abs());
        let env = (t / 0.03).min(1.0) * ((0.28 - t) / 0.08).clamp(0.0, 1.0);
        let s = (std::f32::consts::TAU * f * t).sin() * 0.50;
        out.push(to_i16(s * env * 0.80));
    }
    out
}

/// Satisfying loot pouch pickup chime.
fn gen_loot_take() -> Vec<i16> {
    let len = (SAMPLE_RATE as f32 * 0.16) as usize;
    let mut out = Vec::with_capacity(len);
    for i in 0..len {
        let t = i as f32 / SAMPLE_RATE as f32;
        let f = if t < 0.055 { 880.0 } else { 1174.66 };
        let env = (-t * 18.0).exp();
        out.push(to_i16((std::f32::consts::TAU * f * t).sin() * env * 0.55));
    }
    out
}

/// Seamless 4.0s World Map ambience: gentle Mediterranean breeze + warm distant D-minor drone.
fn gen_world_ambience() -> Vec<i16> {
    let dur = 4.0_f32;
    let len = (SAMPLE_RATE as f32 * dur) as usize;
    let mut out = Vec::with_capacity(len);
    let mut seed = 808u32;
    let mut wind = 0.0f32;
    for i in 0..len {
        let t = i as f32 / SAMPLE_RATE as f32;
        let loop_phase = (t / dur) * std::f32::consts::TAU;
        // Seamless gentle wind swell
        let swell = 0.55 + 0.45 * loop_phase.sin();
        let n = noise(&mut seed);
        wind += 0.025 * (n - wind);
        // Warm medieval D2 + A2 harmonic pad (exact integer cycles over 4.0s for seamless loop!)
        let d2 = (std::f32::consts::TAU * 73.5 * t).sin() * 0.16;
        let a2 = (std::f32::consts::TAU * 110.0 * t).sin() * 0.12;
        let d3 = (std::f32::consts::TAU * 147.0 * t).sin() * 0.06 * (0.6 + 0.4 * (loop_phase * 2.0).cos());
        out.push(to_i16((wind * 1.15 * swell + d2 + a2 + d3) * 0.72));
    }
    out
}

/// Seamless 4.0s Battle ambience: rhythmic Warband war-drums + tense low bronze drone.
fn gen_battle_ambience() -> Vec<i16> {
    let dur = 4.0_f32;
    let len = (SAMPLE_RATE as f32 * dur) as usize;
    let mut out = Vec::with_capacity(len);
    let mut seed = 909u32;
    let mut rumble = 0.0f32;
    for i in 0..len {
        let t = i as f32 / SAMPLE_RATE as f32;
        // 8 beats over 4 seconds (120 BPM war drum)
        let beat_t = t % 0.5;
        let accent = if (t % 1.0) < 0.5 { 1.0 } else { 0.62 };
        let drum = (std::f32::consts::TAU * (68.0 - 24.0 * beat_t) * beat_t).sin()
            * (-beat_t * 11.0).exp()
            * 0.52
            * accent;
        let n = noise(&mut seed);
        rumble += 0.04 * (n - rumble);
        let drone = (std::f32::consts::TAU * 55.0 * t).sin() * 0.18
            + (std::f32::consts::TAU * 82.5 * t).sin() * 0.10;
        out.push(to_i16((drum + rumble * 0.65 + drone) * 0.80));
    }
    out
}
