use rodio::buffer::SamplesBuffer;
use rodio::{OutputStream, Sink};
use std::f32::consts::TAU;
use std::sync::mpsc::{self, Sender};
use std::thread;

const SAMPLE_RATE: u32 = 44_100;

/// Synthesized zero-asset sound effects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundKind {
    Move,
    Capture,
    Explosion,
    Check,
    CardPick,
    Victory,
    Defeat,
    Duck,
}

/// Non-blocking procedural audio player that silently degrades over SSH or headless hosts.
pub struct AudioEngine {
    tx: Option<Sender<SoundKind>>,
    pub muted: bool,
}

impl Default for AudioEngine {
    fn default() -> Self {
        Self::new(false)
    }
}

impl AudioEngine {
    pub fn new(initially_muted: bool) -> Self {
        let is_ssh = std::env::var_os("SSH_CONNECTION").is_some()
            || std::env::var_os("SSH_TTY").is_some();
        if is_ssh {
            return Self {
                tx: None,
                muted: initially_muted,
            };
        }

        let (tx, rx) = mpsc::channel::<SoundKind>();
        thread::spawn(move || {
            let Ok((_stream, handle)) = OutputStream::try_default() else {
                return;
            };
            while let Ok(kind) = rx.recv() {
                if let Ok(sink) = Sink::try_new(&handle) {
                    let samples = generate_samples(kind);
                    sink.append(SamplesBuffer::new(1, SAMPLE_RATE, samples));
                    sink.detach();
                }
            }
        });

        Self {
            tx: Some(tx),
            muted: initially_muted,
        }
    }

    pub fn play(&self, kind: SoundKind) {
        if self.muted {
            return;
        }
        if let Some(tx) = &self.tx {
            let _ = tx.send(kind);
        }
    }

    pub fn toggle_mute(&mut self) -> bool {
        self.muted = !self.muted;
        self.muted
    }
}

/// Pure mathematical waveform synthesis (ADSR-enveloped) for every `SoundKind`.
pub fn generate_samples(kind: SoundKind) -> Vec<f32> {
    match kind {
        SoundKind::Move => synth_thock(210.0, 95.0, 0.075, 0.25),
        SoundKind::Capture => synth_thock(310.0, 110.0, 0.11, 0.35),
        SoundKind::Explosion => synth_noise_boom(0.32, 0.42),
        SoundKind::Check => synth_notes(&[(660.0, 0.08), (880.0, 0.12)], 0.26),
        SoundKind::CardPick => synth_notes(&[(523.25, 0.07), (783.99, 0.11)], 0.24),
        SoundKind::Victory => {
            synth_notes(&[(523.25, 0.09), (659.25, 0.09), (783.99, 0.09), (1046.5, 0.22)], 0.26)
        }
        SoundKind::Defeat => synth_notes(&[(392.0, 0.12), (329.6, 0.12), (246.9, 0.25)], 0.24),
        SoundKind::Duck => synth_thock(440.0, 290.0, 0.12, 0.24),
    }
}

fn synth_thock(f_start: f32, f_end: f32, dur_s: f32, amp: f32) -> Vec<f32> {
    let n = (SAMPLE_RATE as f32 * dur_s) as usize;
    let mut out = Vec::with_capacity(n);
    let mut phase = 0.0f32;
    for i in 0..n {
        let t = i as f32 / n.max(1) as f32;
        let freq = f_start + (f_end - f_start) * t;
        phase += TAU * freq / SAMPLE_RATE as f32;
        let env = (1.0 - t).powf(2.2);
        out.push(phase.sin() * env * amp);
    }
    out
}

fn synth_notes(notes: &[(f32, f32)], amp: f32) -> Vec<f32> {
    let mut out = Vec::new();
    for &(freq, dur_s) in notes {
        let n = (SAMPLE_RATE as f32 * dur_s) as usize;
        for i in 0..n {
            let t = i as f32 / n.max(1) as f32;
            let env = (t * 14.0).min(1.0) * (1.0 - t).powf(1.5);
            let sample = (TAU * freq * (i as f32 / SAMPLE_RATE as f32)).sin() * env * amp;
            out.push(sample);
        }
    }
    out
}

fn synth_noise_boom(dur_s: f32, amp: f32) -> Vec<f32> {
    let n = (SAMPLE_RATE as f32 * dur_s) as usize;
    let mut out = Vec::with_capacity(n);
    let mut seed = 0x1234_5678u32;
    let mut low = 0.0f32;
    for i in 0..n {
        let t = i as f32 / n.max(1) as f32;
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let noise = ((seed >> 16) as f32 / 32768.0) - 1.0;
        let sub = (TAU * (95.0 * (1.0 - t * 0.6)) * (i as f32 / SAMPLE_RATE as f32)).sin();
        low = low * 0.85 + noise * 0.15;
        let env = (1.0 - t).powf(1.8);
        out.push(((low * 0.65 + sub * 0.5) * env * amp).clamp(-0.95, 0.95));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_finite_samples_for_all_sound_kinds() {
        let kinds = [
            SoundKind::Move,
            SoundKind::Capture,
            SoundKind::Explosion,
            SoundKind::Check,
            SoundKind::CardPick,
            SoundKind::Victory,
            SoundKind::Defeat,
            SoundKind::Duck,
        ];
        for k in kinds {
            let samples = generate_samples(k);
            assert!(!samples.is_empty());
            assert!(samples.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
        }
    }
}
