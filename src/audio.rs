//! Plays the sound the game's mixer produces.
//!
//! The ported sound engine mixes one frame at a time into a mono, signed 8-bit buffer (what the
//! GBA's DMA would stream to the speaker at the mixing rate), and writes the sound registers that
//! drive the PSG channels. `register_sink` follows those writes in `Apu`; each frame's samples are
//! handed to `sink`, which adds what the PSG channels played in that time. The audio device's
//! callback resamples the result to its own rate and plays it. The device is optional: without
//! one the engine still runs and the game's timing is unchanged.

use crate::apu::Apu;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Device, Error, FromSample, OutputCallbackInfo, SampleFormat, SizedSample, StreamConfig, I24};
use std::collections::VecDeque;
use std::sync::{LazyLock, Mutex};

/// The game's volume: the GBA outputs the mix at about half of full scale.
const GAIN: f32 = 0.5;
/// What may wait to be played, in seconds: more is dropped, so a slow host never lags behind.
const MAX_LATENCY: f32 = 0.2;
/// What is kept queued as a cushion against late frames, in seconds. Playback starts once this
/// much has arrived, and runs a little fast or slow (at most 1%) to hold the queue near it.
const TARGET_LATENCY: f32 = 0.05;

/// Samples waiting to be played, and the position being played at the mixing rate.
pub struct Playback {
    queue: VecDeque<f32>,
    rate: f32,
    /// Fraction of the way from the front sample to the next.
    phase: f32,
    last: f32,
    /// Seconds of cushion to keep (0 plays whatever arrives, as it arrives).
    target: f32,
    /// Whether the cushion has been built since the queue last ran dry.
    primed: bool,
}

impl Playback {
    pub const fn new() -> Self {
        Playback { queue: VecDeque::new(), rate: 13379.0, phase: 0.0, last: 0.0, target: TARGET_LATENCY, primed: false }
    }

    /// For tests: no cushion, no rate adjustment.
    #[cfg(test)]
    pub fn unbuffered() -> Self {
        Playback { target: 0.0, primed: true, ..Playback::new() }
    }

    /// A frame of signed 8-bit samples mixed at `rate` Hz.
    #[cfg(test)]
    pub fn push(&mut self, samples: &[i8], rate: u32) {
        let samples: Vec<f32> = samples.iter().map(|&s| s as f32 / 128.0).collect();
        self.push_samples(&samples, rate);
    }

    /// A frame of samples (-1..1) mixed at `rate` Hz.
    pub fn push_samples(&mut self, samples: &[f32], rate: u32) {
        if rate != 0 {
            self.rate = rate as f32;
        }
        self.queue.extend(samples.iter().copied());
        let most = (self.rate * MAX_LATENCY) as usize;
        if self.queue.len() > most {
            let excess = self.queue.len() - most;
            self.queue.drain(..excess);
        }
    }

    /// The next output sample for a device running at `device_rate`: linear interpolation
    /// between the mixed samples. Silence until the cushion is built; when the samples run out
    /// the last one fades away, and the cushion is built again.
    pub fn next(&mut self, device_rate: f32) -> f32 {
        let cushion = self.rate * self.target;
        if !self.primed {
            if (self.queue.len() as f32) < cushion {
                return 0.0;
            }
            self.primed = true;
        }
        let value = match (self.queue.front(), self.queue.get(1)) {
            (Some(&a), Some(&b)) => a + (b - a) * self.phase,
            (Some(&a), None) => a,
            _ => self.last * 0.995,
        };
        self.last = value;
        // a fuller queue plays a little faster, an emptier one a little slower
        let fill = if cushion > 0.0 { (self.queue.len() as f32 / cushion - 1.0).clamp(-1.0, 1.0) } else { 0.0 };
        self.phase += self.rate / device_rate * (1.0 + 0.01 * fill);
        while self.phase >= 1.0 {
            self.phase -= 1.0;
            if self.queue.len() > 1 {
                self.queue.pop_front();
            } else {
                // out of samples: wait for more
                self.phase = 0.0;
                self.primed = self.target == 0.0;
                break;
            }
        }
        value * GAIN
    }
}

static PLAYBACK: Mutex<Playback> = Mutex::new(Playback::new());

static APU: LazyLock<Mutex<Apu>> = LazyLock::new(|| Mutex::new(Apu::new()));

/// Called by the sound engine for every sound register it writes.
extern "C" fn register_sink(address: u32, value: u32) {
    if let Ok(mut apu) = APU.lock() {
        apu.write(address, value as u8);
    }
}

/// Called by the sound engine after each frame's mix (see `native_set_audio_sink`).
extern "C" fn sink(samples: *const i8, count: u32, rate: u32) {
    let samples = unsafe { std::slice::from_raw_parts(samples, count as usize) };
    let mut mixed: Vec<f32> = samples.iter().map(|&s| s as f32 / 128.0).collect();
    if let Ok(mut apu) = APU.lock() {
        for (sample, psg) in mixed.iter_mut().zip(apu.render(count as usize, rate as f32)) {
            *sample += psg;
        }
    }
    if let Ok(mut playback) = PLAYBACK.lock() {
        playback.push_samples(&mixed, rate);
    }
}

unsafe extern "C" {
    fn native_set_audio_sink(sink: extern "C" fn(*const i8, u32, u32));
    fn native_set_register_sink(sink: extern "C" fn(u32, u32));
}

/// Keeps the output stream alive.
pub struct Output {
    _stream: cpal::Stream,
}

/// Opens the default output device and starts handing it the game's sound. None without a device.
pub fn start() -> Option<Output> {
    let device = cpal::default_host().default_output_device()?;
    let config = device.default_output_config().ok()?;
    let stream = match config.sample_format() {
        SampleFormat::I8 => play::<i8>(&device, config.into()),
        SampleFormat::I16 => play::<i16>(&device, config.into()),
        SampleFormat::I24 => play::<I24>(&device, config.into()),
        SampleFormat::I32 => play::<i32>(&device, config.into()),
        SampleFormat::U8 => play::<u8>(&device, config.into()),
        SampleFormat::U16 => play::<u16>(&device, config.into()),
        SampleFormat::U32 => play::<u32>(&device, config.into()),
        SampleFormat::F32 => play::<f32>(&device, config.into()),
        SampleFormat::F64 => play::<f64>(&device, config.into()),
        other => {
            eprintln!("[audio] unsupported sample format {other}");
            return None;
        }
    }
    .map_err(|e| eprintln!("[audio] cannot play: {e}"))
    .ok()?;
    // the engine may have set the master switches before this ran: catch up
    let io = crate::ffi::io();
    if let Ok(mut apu) = APU.lock() {
        for register in [0x80usize, 0x81, 0x82, 0x84] {
            if let Some(&value) = io.get(register) {
                apu.write(0x0400_0000 + register as u32, value);
            }
        }
    }
    unsafe {
        native_set_register_sink(register_sink);
        native_set_audio_sink(sink);
    }
    Some(Output { _stream: stream })
}

fn play<T>(device: &Device, config: StreamConfig) -> Result<cpal::Stream, Error>
where
    T: SizedSample + FromSample<f32>,
{
    let device_rate = config.sample_rate as f32;
    let channels = config.channels as usize;
    let stream = device.build_output_stream(
        config,
        move |data: &mut [T], _: &OutputCallbackInfo| {
            // a busy engine never blocks the device: it gets silence for that buffer
            let Ok(mut playback) = PLAYBACK.try_lock() else {
                data.fill(T::from_sample(0.0));
                return;
            };
            for frame in data.chunks_mut(channels) {
                let value = T::from_sample(playback.next(device_rate));
                frame.fill(value);
            }
        },
        |e| eprintln!("[audio] stream error: {e}"),
        None,
    )?;
    stream.play()?;
    Ok(stream)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn samples_play_at_the_mixing_rate() {
        let mut playback = Playback::unbuffered();
        playback.push(&[0, 64, 0, -64], 1000);
        // a device at the same rate hears them as they are (halved by the gain)
        let heard: Vec<f32> = (0..4).map(|_| playback.next(1000.0)).collect();
        assert_eq!(heard, vec![0.0, 0.25, 0.0, -0.25]);
    }

    #[test]
    fn a_faster_device_interpolates() {
        let mut playback = Playback::unbuffered();
        playback.push(&[0, 127, 127], 1000);
        let heard: Vec<f32> = (0..2).map(|_| playback.next(2000.0)).collect();
        assert_eq!(heard[0], 0.0);
        assert!((heard[1] - 127.0 / 128.0 * 0.25).abs() < 1e-6);
    }

    #[test]
    fn running_out_holds_the_last_sample_and_resumes() {
        let mut playback = Playback::unbuffered();
        playback.push(&[100], 1000);
        for _ in 0..3 {
            assert_eq!(playback.next(1000.0), 100.0 / 128.0 * 0.5);
        }
        playback.push(&[0], 1000);
        assert!(playback.next(1000.0) > 0.0);
    }

    #[test]
    fn playback_waits_for_a_cushion() {
        let mut playback = Playback::new();
        // 1000 Hz and 50 ms: 50 samples before anything plays
        playback.push(&[100; 49], 1000);
        assert_eq!(playback.next(1000.0), 0.0);
        playback.push(&[100; 10], 1000);
        assert!(playback.next(1000.0) > 0.0);
    }

    #[test]
    fn a_full_queue_plays_a_little_faster() {
        let mut playback = Playback::new();
        playback.push(&vec![1; 200], 1000);
        for _ in 0..120 {
            playback.next(1000.0);
        }
        // 120 device samples at the same rate would use 120: the full queue got through more
        assert!(playback.queue.len() < 200 - 120, "{} left", playback.queue.len());
    }

    #[test]
    fn a_long_backlog_is_dropped() {
        let mut playback = Playback::unbuffered();
        playback.push(&vec![1; 5000], 1000);
        assert_eq!(playback.queue.len(), 200);
    }
}
