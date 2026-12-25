use bevy::prelude::*;
use std::f32::consts::TAU;

#[cfg(not(target_arch = "wasm32"))]
pub type SoundHandle = Handle<AudioSource>;

#[cfg(target_arch = "wasm32")]
pub type SoundHandle = usize;

#[derive(Resource)]
pub struct AudioBank {
    pub footstep: SoundHandle,
    pub book_pull: SoundHandle,
    pub page_turn: SoundHandle,
    pub reject: SoundHandle,
    pub impact: SoundHandle,
    pub ascension: SoundHandle,
    pub volume: f32,
    pub muted: bool,
}

#[cfg(not(target_arch = "wasm32"))]
impl AudioBank {
    pub fn play(&self, commands: &mut Commands, sound: &SoundHandle) {
        if self.muted || self.volume <= 0.001 {
            return;
        }
        commands.spawn((
            AudioPlayer::new(sound.clone()),
            PlaybackSettings::DESPAWN
                .with_volume(bevy::audio::Volume::new(self.volume)),
        ));
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn setup_audio_bank(mut commands: Commands, mut audio_assets: ResMut<Assets<AudioSource>>) {
    let make = |assets: &mut Assets<AudioSource>, samples: &[f32]| -> Handle<AudioSource> {
        let bytes = encode_pcm16_wav(samples, 22050);
        assets.add(AudioSource {
            bytes: bytes.into(),
        })
    };

    let footstep = make(&mut audio_assets, &synth_footstep(22050));
    let book_pull = make(&mut audio_assets, &synth_book_pull(22050));
    let page_turn = make(&mut audio_assets, &synth_page_turn(22050));
    let reject = make(&mut audio_assets, &synth_reject(22050));
    let impact = make(&mut audio_assets, &synth_impact(22050));
    let ascension = make(&mut audio_assets, &synth_ascension(22050));

    commands.insert_resource(AudioBank {
        footstep,
        book_pull,
        page_turn,
        reject,
        impact,
        ascension,
        volume: 0.55,
        muted: false,
    });
}

#[cfg(target_arch = "wasm32")]
mod web_audio {
    use std::cell::RefCell;
    use wasm_bindgen::closure::Closure;
    use wasm_bindgen::JsCast;
    use web_sys::{AudioBuffer, AudioContext, AudioContextState};

    const SAMPLE_RATE: f32 = 22050.0;

    struct WebAudioState {
        samples: Vec<Vec<f32>>,
        ctx: Option<AudioContext>,
        buffers: Vec<AudioBuffer>,
        listeners_attached: bool,
    }

    thread_local! {
        static STATE: RefCell<WebAudioState> = const {
            RefCell::new(WebAudioState {
                samples: Vec::new(),
                ctx: None,
                buffers: Vec::new(),
                listeners_attached: false,
            })
        };
    }

    pub fn init_samples(samples: Vec<Vec<f32>>) {
        let should_attach = STATE.with(|s| {
            let mut st = s.borrow_mut();
            st.samples = samples;
            st.buffers.clear();
            if !st.listeners_attached {
                st.listeners_attached = true;
                true
            } else {
                false
            }
        });

        if should_attach {
            if let Some(window) = web_sys::window() {
                let cb = Closure::<dyn FnMut()>::new(|| {
                    ensure_unlocked();
                });
                let _ = window
                    .add_event_listener_with_callback("pointerdown", cb.as_ref().unchecked_ref());
                let _ = window
                    .add_event_listener_with_callback("keydown", cb.as_ref().unchecked_ref());
                cb.forget();
            }
        }
    }

    pub fn ensure_unlocked() {
        STATE.with(|s| {
            let mut st = s.borrow_mut();
            if st.ctx.is_none() {
                if let Ok(ctx) = AudioContext::new() {
                    st.ctx = Some(ctx);
                }
            }
            if let Some(ref ctx) = st.ctx {
                if ctx.state() != AudioContextState::Running {
                    let _ = ctx.resume();
                }
                if st.buffers.is_empty() && !st.samples.is_empty() {
                    let mut built = Vec::with_capacity(st.samples.len());
                    for pcm in &st.samples {
                        if let Ok(buf) = ctx.create_buffer(1, pcm.len() as u32, SAMPLE_RATE) {
                            let _ = buf.copy_to_channel(pcm, 0);
                            built.push(buf);
                        }
                    }
                    if built.len() == st.samples.len() {
                        st.buffers = built;
                    }
                }
            }
        });
    }

    pub fn play_sound(idx: usize, volume: f32) {
        ensure_unlocked();
        STATE.with(|s| {
            let st = s.borrow();
            let Some(ref ctx) = st.ctx else {
                return;
            };
            let Some(buf) = st.buffers.get(idx) else {
                return;
            };
            if ctx.state() != AudioContextState::Running {
                let _ = ctx.resume();
            }
            let Ok(source) = ctx.create_buffer_source() else {
                return;
            };
            source.set_buffer(Some(buf));
            let Ok(gain) = ctx.create_gain() else {
                return;
            };
            gain.gain().set_value(volume);
            if source.connect_with_audio_node(&gain).is_ok()
                && gain.connect_with_audio_node(&ctx.destination()).is_ok()
            {
                let _ = source.start();
            }
        });
    }
}

#[cfg(target_arch = "wasm32")]
impl AudioBank {
    pub fn play(&self, _commands: &mut Commands, sound: &SoundHandle) {
        if self.muted || self.volume <= 0.001 {
            return;
        }
        web_audio::play_sound(*sound, self.volume);
    }
}

#[cfg(target_arch = "wasm32")]
pub fn setup_audio_bank(mut commands: Commands) {
    web_audio::init_samples(vec![
        synth_footstep(22050),
        synth_book_pull(22050),
        synth_page_turn(22050),
        synth_reject(22050),
        synth_impact(22050),
        synth_ascension(22050),
    ]);

    commands.insert_resource(AudioBank {
        footstep: 0,
        book_pull: 1,
        page_turn: 2,
        reject: 3,
        impact: 4,
        ascension: 5,
        volume: 0.55,
        muted: false,
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn encode_pcm16_wav(samples: &[f32], sample_rate: u32) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let file_len = 36 + data_len;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&file_len.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes()); // PCM chunk size
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM format
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes()); // block align
    out.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for &s in samples {
        let clamped = (s.clamp(-1.0, 1.0) * 32767.0) as i16;
        out.extend_from_slice(&clamped.to_le_bytes());
    }
    out
}

fn lcg_noise(state: &mut u32) -> f32 {
    *state = state.wrapping_mul(1664525).wrapping_add(1013904223);
    ((*state >> 8) as f32 / 8388608.0) - 1.0
}

fn synth_footstep(sr: usize) -> Vec<f32> {
    let n = (sr as f32 * 0.085) as usize;
    let mut s = Vec::with_capacity(n);
    let mut rng = 0x12345u32;
    for i in 0..n {
        let t = i as f32 / sr as f32;
        let env = (-t * 48.0).exp();
        let freq = 88.0 * (-t * 14.0).exp() + 30.0;
        let tone = (TAU * freq * t).sin() * 0.35 + lcg_noise(&mut rng) * 0.06;
        s.push(tone * env * 0.45);
    }
    s
}

fn synth_book_pull(sr: usize) -> Vec<f32> {
    let n = (sr as f32 * 0.16) as usize;
    let mut s = Vec::with_capacity(n);
    let mut rng = 0x99321u32;
    let mut lp = 0.0f32;
    for i in 0..n {
        let t = i as f32 / sr as f32;
        let env = (t / 0.025).min(1.0) * (-(t - 0.025).max(0.0) * 22.0).exp();
        let raw = lcg_noise(&mut rng);
        lp += (raw - lp) * 0.22;
        let thud = (TAU * 110.0 * t).sin() * (-t * 26.0).exp() * 0.2;
        s.push((lp * 0.45 + thud) * env);
    }
    s
}

fn synth_page_turn(sr: usize) -> Vec<f32> {
    let n = (sr as f32 * 0.11) as usize;
    let mut s = Vec::with_capacity(n);
    let mut rng = 0x77abcu32;
    let mut prev = 0.0f32;
    for i in 0..n {
        let t = i as f32 / sr as f32;
        let env = (t / 0.02).min(1.0) * (-(t - 0.02).max(0.0) * 32.0).exp();
        let raw = lcg_noise(&mut rng);
        let hp = raw - prev;
        prev = raw;
        s.push(hp * env * 0.16);
    }
    s
}

fn synth_reject(sr: usize) -> Vec<f32> {
    let n = (sr as f32 * 0.55) as usize;
    let mut s = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / sr as f32;
        let v1 = (TAU * 138.59 * t).sin() * (-t * 9.0).exp() * 0.28;
        let v2 = if t > 0.17 {
            let t2 = t - 0.17;
            (TAU * 130.81 * t2).sin() * (-t2 * 8.0).exp() * 0.28
        } else {
            0.0
        };
        s.push(v1 + v2);
    }
    s
}

fn synth_impact(sr: usize) -> Vec<f32> {
    let n = (sr as f32 * 0.42) as usize;
    let mut s = Vec::with_capacity(n);
    let mut rng = 0x44f12u32;
    let mut lp = 0.0f32;
    for i in 0..n {
        let t = i as f32 / sr as f32;
        let env = (-t * 10.0).exp();
        let freq = 95.0 * (-t * 8.0).exp() + 24.0;
        let raw = lcg_noise(&mut rng);
        lp += (raw - lp) * 0.12;
        s.push(((TAU * freq * t).sin() * 0.65 + lp * 0.35) * env * 0.7);
    }
    s
}

fn synth_ascension(sr: usize) -> Vec<f32> {
    let n = (sr as f32 * 3.4) as usize;
    let freqs = [220.0, 277.18, 329.63, 440.0, 554.37, 659.25];
    let mut s = vec![0.0f32; n];
    for (idx, &f) in freqs.iter().enumerate() {
        let start = (idx as f32 * 0.14 * sr as f32) as usize;
        for i in start..n {
            let t = (i - start) as f32 / sr as f32;
            let env = (t / 0.28).min(1.0) * (-t * 0.95).exp();
            s[i] += (TAU * f * t).sin() * env * 0.12;
        }
    }
    s
}
