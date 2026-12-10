use std::io::Write;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

pub const SAMPLE_RATE: u32 = 44_100;

#[derive(Debug, Clone, Copy)]
pub enum Waveform {
    Sine,
    Square,
    Triangle,
    Sawtooth,
    Noise,
}

#[derive(Debug, Clone)]
pub struct SynthVoice {
    pub freq: f32,
    pub phase: f32,
    pub waveform: Waveform,
    pub volume: f32,
    pub samples_left: usize,
    pub total_samples: usize,
}

#[derive(Debug, Clone)]
pub struct PcmVoice {
    pub samples: Vec<f32>,
    pub pos: usize,
    pub volume: f32,
    pub loops_remaining: i32, // -1 = infinite
}

#[derive(Debug, Clone)]
pub struct MidiEvent {
    pub sample_time: usize,
    pub channel: u8,
    pub note: u8,
    pub velocity: u8,
    pub is_note_on: bool,
    pub program: Option<u8>,
}

#[derive(Debug, Clone)]
pub struct MidiTrackPlayback {
    pub events: Vec<MidiEvent>,
    pub next_idx: usize,
    pub current_sample: usize,
    pub total_samples: usize,
    pub volume: f32,
    pub loops_remaining: i32,
    pub channel_programs: [u8; 16],
    pub active_notes: Vec<(u8, u8, f32, f32, Waveform)>, // (ch, note, phase, vol, wave)
}

#[derive(Default)]
struct MixerState {
    synth_voices: Vec<SynthVoice>,
    pcm_voices: Vec<PcmVoice>,
    midi_tracks: Vec<MidiTrackPlayback>,
}

pub struct AudioEngine {
    mixer: Arc<Mutex<MixerState>>,
    muted: Arc<AtomicBool>,
    master_volume: Arc<AtomicU8>, // 0..=100
    running: Arc<AtomicBool>,
    pub backend_name: String,
    pub tones_played: u64,
}

impl AudioEngine {
    pub fn new(enable_output: bool) -> Self {
        let mixer = Arc::new(Mutex::new(MixerState::default()));
        let muted = Arc::new(AtomicBool::new(!enable_output));
        let master_volume = Arc::new(AtomicU8::new(75));
        let running = Arc::new(AtomicBool::new(enable_output));

        let backend_name = if !enable_output {
            "headless (silent)".to_string()
        } else if let Some((name, child)) = spawn_audio_sink() {
            let m = Arc::clone(&mixer);
            let mu = Arc::clone(&muted);
            let mv = Arc::clone(&master_volume);
            let run = Arc::clone(&running);
            thread::Builder::new()
                .name("j2me-audio".into())
                .spawn(move || audio_thread_loop(child, m, mu, mv, run))
                .ok();
            name
        } else {
            "none (silent)".to_string()
        };

        Self {
            mixer,
            muted,
            master_volume,
            running,
            backend_name,
            tones_played: 0,
        }
    }

    pub fn set_muted(&self, mute: bool) {
        self.muted.store(mute, Ordering::Relaxed);
    }

    pub fn is_muted(&self) -> bool {
        self.muted.load(Ordering::Relaxed)
    }

    pub fn set_master_volume(&self, vol: u8) {
        self.master_volume.store(vol.min(100), Ordering::Relaxed);
    }

    pub fn master_volume(&self) -> u8 {
        self.master_volume.load(Ordering::Relaxed)
    }

    /// Plays a MIDP Manager.playTone(note, duration_ms, volume) note (MIDI note 0..127).
    pub fn play_tone(&mut self, midi_note: i32, duration_ms: i32, volume: i32) {
        let freq = midi_note_to_freq(midi_note.clamp(0, 127) as u8);
        self.play_freq(freq, duration_ms.max(10), volume.clamp(0, 100), Waveform::Square);
    }

    pub fn play_freq(&mut self, freq: f32, duration_ms: i32, volume: i32, waveform: Waveform) {
        self.tones_played += 1;
        let samples = ((SAMPLE_RATE as u64 * duration_ms.max(1) as u64) / 1000) as usize;
        if let Ok(mut st) = self.mixer.lock() {
            if st.synth_voices.len() > 32 {
                st.synth_voices.remove(0);
            }
            st.synth_voices.push(SynthVoice {
                freq: freq.clamp(20.0, 14_000.0),
                phase: 0.0,
                waveform,
                volume: (volume.clamp(0, 100) as f32) / 100.0 * 0.35,
                samples_left: samples,
                total_samples: samples.max(1),
            });
        }
    }

    /// Plays WAV or MIDI bytes cleanly. Returns Ok(true) if parsed and queued.
    pub fn play_encoded(&mut self, data: &[u8], content_type: &str, volume: i32, loop_count: i32) -> bool {
        let vol = (volume.clamp(0, 100) as f32) / 100.0;
        let loops = if loop_count < 0 { -1 } else { loop_count.max(1) };

        if data.starts_with(b"RIFF") || content_type.contains("wav") {
            if let Some(samples) = decode_wav(data) {
                self.tones_played += 1;
                if let Ok(mut st) = self.mixer.lock() {
                    st.pcm_voices.push(PcmVoice {
                        samples,
                        pos: 0,
                        volume: vol,
                        loops_remaining: loops,
                    });
                }
                return true;
            }
        }

        if data.starts_with(b"MThd") || content_type.contains("midi") || content_type.contains("mid") {
            if let Some(track) = parse_midi_smf(data, vol, loops) {
                self.tones_played += 1;
                if let Ok(mut st) = self.mixer.lock() {
                    st.midi_tracks.push(track);
                }
                return true;
            }
        }
        false
    }

    pub fn stop_all(&self) {
        if let Ok(mut st) = self.mixer.lock() {
            st.synth_voices.clear();
            st.pcm_voices.clear();
            st.midi_tracks.clear();
        }
    }

    /// Renders `count` mixed PCM samples (useful for testing without hardware speakers).
    pub fn render_samples(&self, count: usize) -> Vec<i16> {
        let mut out = vec![0i16; count];
        if let Ok(mut st) = self.mixer.lock() {
            mix_into_i16(&mut st, &mut out, 1.0);
        }
        out
    }
}

impl Drop for AudioEngine {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Relaxed);
    }
}

fn spawn_audio_sink() -> Option<(String, Child)> {
    // Prefer PipeWire (pw-play), then PulseAudio (paplay), then ALSA (aplay)
    let candidates: &[(&str, &[&str])] = &[
        (
            "pw-play",
            &[
                "--raw",
                "--format=s16",
                "--rate=44100",
                "--channels=1",
                "--latency=40ms",
                "-",
            ],
        ),
        (
            "paplay",
            &[
                "--raw",
                "--format=s16le",
                "--rate=44100",
                "--channels=1",
                "--latency-msec=40",
            ],
        ),
        (
            "aplay",
            &["-q", "-t", "raw", "-f", "S16_LE", "-r", "44100", "-c", "1"],
        ),
    ];

    for &(prog, args) in candidates {
        if let Ok(child) = Command::new(prog)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            return Some((prog.to_string(), child));
        }
    }
    None
}

fn audio_thread_loop(
    mut child: Child,
    mixer: Arc<Mutex<MixerState>>,
    muted: Arc<AtomicBool>,
    master_vol: Arc<AtomicU8>,
    running: Arc<AtomicBool>,
) {
    let Some(mut stdin) = child.stdin.take() else {
        return;
    };
    const CHUNK: usize = 1024; // ~23ms at 44.1kHz
    let mut i16_buf = vec![0i16; CHUNK];
    let mut byte_buf = vec![0u8; CHUNK * 2];

    while running.load(Ordering::Relaxed) {
        let is_muted = muted.load(Ordering::Relaxed);
        let gain = if is_muted {
            0.0
        } else {
            master_vol.load(Ordering::Relaxed) as f32 / 100.0
        };

        if let Ok(mut st) = mixer.lock() {
            mix_into_i16(&mut st, &mut i16_buf, gain);
        } else {
            i16_buf.fill(0);
        }

        for (i, &s) in i16_buf.iter().enumerate() {
            let b = s.to_le_bytes();
            byte_buf[i * 2] = b[0];
            byte_buf[i * 2 + 1] = b[1];
        }

        if stdin.write_all(&byte_buf).is_err() {
            break;
        }
        thread::sleep(Duration::from_millis(12));
    }

    let _ = child.kill();
    let _ = child.wait();
}

fn mix_into_i16(st: &mut MixerState, out: &mut [i16], gain: f32) {
    let sr = SAMPLE_RATE as f32;
    for sample_out in out.iter_mut() {
        let mut acc: f32 = 0.0;

        // 1. Synth tone voices
        st.synth_voices.retain_mut(|v| {
            if v.samples_left == 0 {
                return false;
            }
            let env = if v.samples_left < 220 {
                v.samples_left as f32 / 220.0
            } else {
                let elapsed = v.total_samples - v.samples_left;
                if elapsed < 120 {
                    elapsed as f32 / 120.0
                } else {
                    1.0
                }
            };
            acc += osc_sample(v.waveform, v.phase) * v.volume * env;
            v.phase = (v.phase + v.freq / sr) % 1.0;
            v.samples_left -= 1;
            v.samples_left > 0
        });

        // 2. Decoded PCM / WAV voices
        st.pcm_voices.retain_mut(|p| {
            if p.samples.is_empty() {
                return false;
            }
            if p.pos < p.samples.len() {
                acc += p.samples[p.pos] * p.volume;
                p.pos += 1;
            }
            if p.pos >= p.samples.len() {
                if p.loops_remaining < 0 {
                    p.pos = 0;
                    true
                } else if p.loops_remaining > 1 {
                    p.loops_remaining -= 1;
                    p.pos = 0;
                    true
                } else {
                    false
                }
            } else {
                true
            }
        });

        // 3. MIDI tracks
        st.midi_tracks.retain_mut(|m| {
            while m.next_idx < m.events.len()
                && m.events[m.next_idx].sample_time <= m.current_sample
            {
                let ev = m.events[m.next_idx].clone();
                m.next_idx += 1;
                if let Some(prog) = ev.program {
                    m.channel_programs[(ev.channel & 0x0F) as usize] = prog;
                } else if ev.is_note_on && ev.velocity > 0 {
                    let wave = if ev.channel == 9 {
                        Waveform::Noise
                    } else {
                        program_to_waveform(m.channel_programs[(ev.channel & 0x0F) as usize])
                    };
                    let vol = (ev.velocity as f32 / 127.0) * 0.20 * m.volume;
                    m.active_notes
                        .retain(|(c, n, _, _, _)| !(*c == ev.channel && *n == ev.note));
                    if m.active_notes.len() < 24 {
                        m.active_notes.push((ev.channel, ev.note, 0.0, vol, wave));
                    }
                } else {
                    m.active_notes
                        .retain(|(c, n, _, _, _)| !(*c == ev.channel && *n == ev.note));
                }
            }

            for (ch, note, phase, vol, wave) in &mut m.active_notes {
                let freq = midi_note_to_freq(*note);
                acc += osc_sample(*wave, *phase) * *vol;
                *phase = (*phase + freq / sr) % 1.0;
                if *ch == 9 {
                    *vol *= 0.9992; // fast percussion decay
                }
            }
            m.active_notes.retain(|(_, _, _, vol, _)| *vol > 0.002);

            m.current_sample += 1;
            if m.current_sample >= m.total_samples && m.next_idx >= m.events.len() {
                if m.loops_remaining < 0 {
                    m.current_sample = 0;
                    m.next_idx = 0;
                    m.active_notes.clear();
                    true
                } else if m.loops_remaining > 1 {
                    m.loops_remaining -= 1;
                    m.current_sample = 0;
                    m.next_idx = 0;
                    m.active_notes.clear();
                    true
                } else {
                    false
                }
            } else {
                true
            }
        });

        let scaled = (acc * gain).clamp(-1.0, 1.0);
        *sample_out = (scaled * 32767.0) as i16;
    }
}

fn osc_sample(wave: Waveform, phase: f32) -> f32 {
    match wave {
        Waveform::Sine => (phase * std::f32::consts::TAU).sin(),
        Waveform::Square => if phase < 0.5 { 0.8 } else { -0.8 },
        Waveform::Triangle => 1.0 - 4.0 * (phase - 0.5).abs(),
        Waveform::Sawtooth => 2.0 * phase - 1.0,
        Waveform::Noise => {
            // Deterministic pseudo-random noise from phase bits
            let h = (phase.to_bits().wrapping_mul(1664525).wrapping_add(1013904223)) >> 16;
            ((h & 0xFFFF) as f32 / 32768.0) - 1.0
        }
    }
}

pub fn midi_note_to_freq(note: u8) -> f32 {
    440.0 * 2.0f32.powf((note as f32 - 69.0) / 12.0)
}

fn program_to_waveform(prog: u8) -> Waveform {
    match prog {
        0..=15 => Waveform::Triangle,  // Pianos / Chromatic
        16..=31 => Waveform::Square,   // Organs / Guitars
        32..=39 => Waveform::Triangle, // Bass
        40..=79 => Waveform::Sawtooth, // Strings / Brass / Reeds
        80..=95 => Waveform::Square,   // Synth Lead / Pad
        _ => Waveform::Sine,
    }
}

/// Decodes PCM RIFF WAVE (8-bit unsigned or 16-bit signed, mono or stereo) and resamples to SAMPLE_RATE.
pub fn decode_wav(data: &[u8]) -> Option<Vec<f32>> {
    if data.len() < 44 || &data[0..4] != b"RIFF" || &data[8..12] != b"WAVE" {
        return None;
    }
    let mut pos = 12;
    let mut channels = 1u16;
    let mut src_rate = SAMPLE_RATE;
    let mut bits_per_sample = 16u16;
    let mut pcm_bytes: Option<&[u8]> = None;

    while pos + 8 <= data.len() {
        let id = &data[pos..pos + 4];
        let size = u32::from_le_bytes(data[pos + 4..pos + 8].try_into().ok()?) as usize;
        pos += 8;
        if pos + size > data.len() {
            break;
        }
        if id == b"fmt " && size >= 16 {
            let fmt_tag = u16::from_le_bytes([data[pos], data[pos + 1]]);
            if fmt_tag != 1 {
                return None; // PCM only
            }
            channels = u16::from_le_bytes([data[pos + 2], data[pos + 3]]).max(1);
            src_rate = u32::from_le_bytes(data[pos + 4..pos + 8].try_into().ok()?).max(1000);
            bits_per_sample = u16::from_le_bytes([data[pos + 14], data[pos + 15]]);
        } else if id == b"data" {
            pcm_bytes = Some(&data[pos..pos + size]);
        }
        pos += size + (size & 1);
    }

    let raw = pcm_bytes?;
    let mut mono = Vec::new();
    match bits_per_sample {
        8 => {
            let step = channels as usize;
            for frame in raw.chunks_exact(step) {
                let mut sum = 0.0f32;
                for &b in frame {
                    sum += (b as f32 - 128.0) / 128.0;
                }
                mono.push(sum / step as f32);
            }
        }
        16 => {
            let step = channels as usize * 2;
            for frame in raw.chunks_exact(step) {
                let mut sum = 0.0f32;
                for c in 0..channels as usize {
                    let s = i16::from_le_bytes([frame[c * 2], frame[c * 2 + 1]]);
                    sum += s as f32 / 32768.0;
                }
                mono.push(sum / channels as f32);
            }
        }
        _ => return None,
    }

    if src_rate == SAMPLE_RATE || mono.is_empty() {
        return Some(mono);
    }
    // Linear resample to SAMPLE_RATE
    let out_len = ((mono.len() as u64 * SAMPLE_RATE as u64) / src_rate as u64) as usize;
    let mut resampled = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let src_f = i as f64 * (src_rate as f64 / SAMPLE_RATE as f64);
        let idx = (src_f as usize).min(mono.len() - 1);
        resampled.push(mono[idx]);
    }
    Some(resampled)
}

/// Parses Standard MIDI File (SMF Format 0 & 1) into sample-timed events.
pub fn parse_midi_smf(data: &[u8], volume: f32, loops_remaining: i32) -> Option<MidiTrackPlayback> {
    if data.len() < 14 || &data[0..4] != b"MThd" {
        return None;
    }
    let hdr_len = u32::from_be_bytes(data[4..8].try_into().ok()?) as usize;
    let division = u16::from_be_bytes([data[12], data[13]]);
    if (division & 0x8000) != 0 || division == 0 {
        return None;
    }
    let tpqn = division as f64;

    let mut pos = 8 + hdr_len;
    let mut raw_events: Vec<(u64, u8, u8, u8, bool, Option<u8>)> = Vec::new();
    let mut tempo_events: Vec<(u64, u32)> = vec![(0, 500_000)]; // default 120 BPM

    while pos + 8 <= data.len() {
        let tag = &data[pos..pos + 4];
        let len = u32::from_be_bytes(data[pos + 4..pos + 8].try_into().ok()?) as usize;
        pos += 8;
        let end = (pos + len).min(data.len());
        if tag == b"MTrk" {
            let mut p = pos;
            let mut tick: u64 = 0;
            let mut running_status: u8 = 0;
            while p < end {
                let (delta, next_p) = read_vlq(data, p, end)?;
                tick += delta as u64;
                p = next_p;
                if p >= end {
                    break;
                }
                let mut status = data[p];
                if status & 0x80 != 0 {
                    p += 1;
                    if status < 0xF0 {
                        running_status = status;
                    }
                } else {
                    status = running_status;
                }
                match status {
                    0xFF => {
                        if p >= end {
                            break;
                        }
                        let meta_type = data[p];
                        p += 1;
                        let (mlen, np) = read_vlq(data, p, end)?;
                        p = np;
                        if meta_type == 0x51 && mlen == 3 && p + 3 <= end {
                            let us = ((data[p] as u32) << 16)
                                | ((data[p + 1] as u32) << 8)
                                | (data[p + 2] as u32);
                            tempo_events.push((tick, us.max(10_000)));
                        }
                        p = (p + mlen as usize).min(end);
                    }
                    0xF0 | 0xF7 => {
                        let (slen, np) = read_vlq(data, p, end)?;
                        p = (np + slen as usize).min(end);
                    }
                    0x80..=0x8F if p + 2 <= end => {
                        raw_events.push((tick, status & 0x0F, data[p], data[p + 1], false, None));
                        p += 2;
                    }
                    0x90..=0x9F if p + 2 <= end => {
                        let vel = data[p + 1];
                        raw_events.push((tick, status & 0x0F, data[p], vel, vel > 0, None));
                        p += 2;
                    }
                    0xA0..=0xBF | 0xE0..=0xEF => {
                        p = (p + 2).min(end);
                    }
                    0xC0..=0xCF if p + 1 <= end => {
                        raw_events.push((tick, status & 0x0F, 0, 0, false, Some(data[p])));
                        p += 1;
                    }
                    0xD0..=0xDF => {
                        p = (p + 1).min(end);
                    }
                    _ => break,
                }
            }
        }
        pos = end;
    }

    if raw_events.is_empty() {
        return None;
    }
    raw_events.sort_by_key(|e| e.0);
    tempo_events.sort_by_key(|t| t.0);

    // Convert ticks to sample offsets respecting tempo map
    let mut events = Vec::with_capacity(raw_events.len());
    let mut max_sample = 0usize;
    for (tick, ch, note, vel, is_on, prog) in raw_events {
        let mut secs = 0.0f64;
        let mut prev_t = 0u64;
        let mut cur_tempo = 500_000u32;
        for &(tt, us) in &tempo_events {
            if tt >= tick {
                break;
            }
            secs += ((tt - prev_t) as f64 / tpqn) * (cur_tempo as f64 / 1_000_000.0);
            prev_t = tt;
            cur_tempo = us;
        }
        secs += ((tick - prev_t) as f64 / tpqn) * (cur_tempo as f64 / 1_000_000.0);
        let sample_time = (secs * SAMPLE_RATE as f64) as usize;
        max_sample = max_sample.max(sample_time);
        events.push(MidiEvent {
            sample_time,
            channel: ch,
            note,
            velocity: vel,
            is_note_on: is_on,
            program: prog,
        });
    }

    Some(MidiTrackPlayback {
        events,
        next_idx: 0,
        current_sample: 0,
        total_samples: max_sample + SAMPLE_RATE as usize / 4,
        volume,
        loops_remaining,
        channel_programs: [0; 16],
        active_notes: Vec::new(),
    })
}

fn read_vlq(data: &[u8], mut p: usize, end: usize) -> Option<(u32, usize)> {
    let mut val = 0u32;
    for _ in 0..4 {
        if p >= end {
            return None;
        }
        let b = data[p];
        p += 1;
        val = (val << 7) | ((b & 0x7F) as u32);
        if b & 0x80 == 0 {
            return Some((val, p));
        }
    }
    Some((val, p))
}
