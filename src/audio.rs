use macroquad::audio::{load_sound_from_bytes, play_sound, PlaySoundParams, Sound};
use rule_breaker::entities::EventSfx;
use std::f32::consts::TAU;

pub struct SoundBank {
    move_sfx: Option<Sound>,
    laser_sfx: Option<Sound>,
    hack_sfx: Option<Sound>,
    explosion_sfx: Option<Sound>,
    heal_sfx: Option<Sound>,
    damage_sfx: Option<Sound>,
    pickup_sfx: Option<Sound>,
    victory_sfx: Option<Sound>,
    defeat_sfx: Option<Sound>,
}

impl SoundBank {
    pub async fn init() -> Self {
        Self {
            move_sfx: load_wav(synth_tone(210.0, 290.0, 0.055, WaveShape::Triangle, 0.28)).await,
            laser_sfx: load_wav(synth_tone(920.0, 180.0, 0.14, WaveShape::Square, 0.35)).await,
            hack_sfx: load_wav(synth_arp(&[440.0, 660.0, 880.0, 1174.0], 0.045, 0.36)).await,
            explosion_sfx: load_wav(synth_noise_burst(0.26, 0.45)).await,
            heal_sfx: load_wav(synth_arp(&[523.25, 659.25, 783.99], 0.065, 0.34)).await,
            damage_sfx: load_wav(synth_tone(190.0, 75.0, 0.16, WaveShape::Saw, 0.42)).await,
            pickup_sfx: load_wav(synth_arp(&[587.33, 880.0], 0.05, 0.32)).await,
            victory_sfx: load_wav(synth_arp(&[523.25, 659.25, 783.99, 1046.5], 0.09, 0.38)).await,
            defeat_sfx: load_wav(synth_arp(&[349.23, 311.13, 261.63, 196.0], 0.11, 0.38)).await,
        }
    }

    pub fn play(&self, sfx: EventSfx, muted: bool) {
        if muted {
            return;
        }
        let snd = match sfx {
            EventSfx::Move => &self.move_sfx,
            EventSfx::LaserShot => &self.laser_sfx,
            EventSfx::HackRule => &self.hack_sfx,
            EventSfx::Explosion => &self.explosion_sfx,
            EventSfx::Heal => &self.heal_sfx,
            EventSfx::Damage => &self.damage_sfx,
            EventSfx::Pickup => &self.pickup_sfx,
            EventSfx::Victory => &self.victory_sfx,
            EventSfx::Defeat => &self.defeat_sfx,
        };
        if let Some(ref sound) = snd {
            play_sound(
                sound,
                PlaySoundParams {
                    looped: false,
                    volume: 0.45,
                },
            );
        }
    }
}

async fn load_wav(bytes: Vec<u8>) -> Option<Sound> {
    load_sound_from_bytes(&bytes).await.ok()
}

#[derive(Clone, Copy)]
enum WaveShape {
    Square,
    Saw,
    Triangle,
}

const SAMPLE_RATE: u32 = 22_050;

fn osc(phase: f32, shape: WaveShape) -> f32 {
    let p = phase.rem_euclid(1.0);
    match shape {
        WaveShape::Square => {
            if p < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
        WaveShape::Saw => 2.0 * p - 1.0,
        WaveShape::Triangle => 1.0 - 4.0 * (p - 0.5).abs(),
    }
}

fn synth_tone(freq_start: f32, freq_end: f32, duration: f32, shape: WaveShape, amp: f32) -> Vec<u8> {
    let total = (SAMPLE_RATE as f32 * duration) as usize;
    let mut samples = Vec::with_capacity(total);
    let mut phase = 0.0f32;
    for i in 0..total {
        let t = i as f32 / total.max(1) as f32;
        let freq = freq_start + (freq_end - freq_start) * t;
        phase += freq / SAMPLE_RATE as f32;
        let env = (1.0 - t).powf(1.3);
        let val = osc(phase, shape) * env * amp;
        samples.push((val.clamp(-1.0, 1.0) * 32_000.0) as i16);
    }
    encode_pcm16_wav(&samples)
}

fn synth_arp(notes: &[f32], note_dur: f32, amp: f32) -> Vec<u8> {
    let per_note = (SAMPLE_RATE as f32 * note_dur) as usize;
    let mut samples = Vec::with_capacity(per_note * notes.len());
    let mut phase = 0.0f32;
    for &freq in notes {
        for i in 0..per_note {
            let t = i as f32 / per_note.max(1) as f32;
            phase += freq / SAMPLE_RATE as f32;
            let env = (1.0 - t * 0.75) * (1.0 - (t - 0.9).max(0.0) * 10.0).max(0.0);
            let val = ((TAU * phase).sin() * 0.6 + osc(phase, WaveShape::Square) * 0.4) * env * amp;
            samples.push((val.clamp(-1.0, 1.0) * 32_000.0) as i16);
        }
    }
    encode_pcm16_wav(&samples)
}

fn synth_noise_burst(duration: f32, amp: f32) -> Vec<u8> {
    let total = (SAMPLE_RATE as f32 * duration) as usize;
    let mut samples = Vec::with_capacity(total);
    let mut lfsr: u32 = 0xACE1_u32;
    let mut held = 0.0f32;
    for i in 0..total {
        let t = i as f32 / total.max(1) as f32;
        if i % 4 == 0 {
            let bit = (lfsr ^ (lfsr >> 2) ^ (lfsr >> 3) ^ (lfsr >> 5)) & 1;
            lfsr = (lfsr >> 1) | (bit << 15);
            held = (lfsr as f32 / 32768.0) - 1.0;
        }
        let env = (1.0 - t).powf(1.8);
        let val = held * env * amp;
        samples.push((val.clamp(-1.0, 1.0) * 32_000.0) as i16);
    }
    encode_pcm16_wav(&samples)
}

fn encode_pcm16_wav(samples: &[i16]) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // Mono
    out.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    out.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for &s in samples {
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}
