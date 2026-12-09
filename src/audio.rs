//! Plays the sound the game's mixer produces.
//!
//! The ported sound engine mixes one frame at a time into a mono, signed 8-bit buffer (what the
//! GBA's DMA would stream to the speaker at the mixing rate). Each frame's samples are handed to
//! `sink`; the audio device's callback resamples them to its own rate and plays them. The device
//! is optional: without one the engine still runs and the game's timing is unchanged.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Device, Error, FromSample, OutputCallbackInfo, SampleFormat, SizedSample, StreamConfig, I24};
use std::collections::VecDeque;
use std::sync::Mutex;

/// The game's volume: the GBA outputs the mix at about half of full scale.
const GAIN: f32 = 0.5;
/// What may wait to be played, in seconds: more is dropped, so a slow host never lags behind.
const MAX_LATENCY: f32 = 0.2;

/// Samples waiting to be played, and the position being played at the mixing rate.
pub struct Playback {
    queue: VecDeque<f32>,
    rate: f32,
    /// Fraction of the way from the front sample to the next.
    phase: f32,
    last: f32,
}

impl Playback {
    pub const fn new() -> Self {
        Playback { queue: VecDeque::new(), rate: 13379.0, phase: 0.0, last: 0.0 }
    }

    /// A frame of signed 8-bit samples mixed at `rate` Hz.
    pub fn push(&mut self, samples: &[i8], rate: u32) {
        if rate != 0 {
            self.rate = rate as f32;
        }
        self.queue.extend(samples.iter().map(|&s| s as f32 / 128.0));
        let most = (self.rate * MAX_LATENCY) as usize;
        if self.queue.len() > most {
            let excess = self.queue.len() - most;
            self.queue.drain(..excess);
        }
    }

    /// The next output sample for a device running at `device_rate`: linear interpolation
    /// between the mixed samples, and the last value held when they run out.
    pub fn next(&mut self, device_rate: f32) -> f32 {
        let value = match (self.queue.front(), self.queue.get(1)) {
            (Some(&a), Some(&b)) => a + (b - a) * self.phase,
            (Some(&a), None) => a,
            _ => self.last,
        };
        self.last = value;
        self.phase += self.rate / device_rate;
        while self.phase >= 1.0 {
            self.phase -= 1.0;
            if self.queue.len() > 1 {
                self.queue.pop_front();
            } else {
                // out of samples: wait for more at the last one
                self.phase = 0.0;
                break;
            }
        }
        value * GAIN
    }
}

static PLAYBACK: Mutex<Playback> = Mutex::new(Playback::new());

/// Called by the sound engine after each frame's mix (see `native_set_audio_sink`).
extern "C" fn sink(samples: *const i8, count: u32, rate: u32) {
    let samples = unsafe { std::slice::from_raw_parts(samples, count as usize) };
    if let Ok(mut playback) = PLAYBACK.lock() {
        playback.push(samples, rate);
    }
}

unsafe extern "C" {
    fn native_set_audio_sink(sink: extern "C" fn(*const i8, u32, u32));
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
    unsafe { native_set_audio_sink(sink) };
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
        let mut playback = Playback::new();
        playback.push(&[0, 64, 0, -64], 1000);
        // a device at the same rate hears them as they are (halved by the gain)
        let heard: Vec<f32> = (0..4).map(|_| playback.next(1000.0)).collect();
        assert_eq!(heard, vec![0.0, 0.25, 0.0, -0.25]);
    }

    #[test]
    fn a_faster_device_interpolates() {
        let mut playback = Playback::new();
        playback.push(&[0, 127, 127], 1000);
        let heard: Vec<f32> = (0..2).map(|_| playback.next(2000.0)).collect();
        assert_eq!(heard[0], 0.0);
        assert!((heard[1] - 127.0 / 128.0 * 0.25).abs() < 1e-6);
    }

    #[test]
    fn running_out_holds_the_last_sample_and_resumes() {
        let mut playback = Playback::new();
        playback.push(&[100], 1000);
        for _ in 0..3 {
            assert_eq!(playback.next(1000.0), 100.0 / 128.0 * 0.5);
        }
        playback.push(&[0], 1000);
        assert!(playback.next(1000.0) > 0.0);
    }

    #[test]
    fn a_long_backlog_is_dropped() {
        let mut playback = Playback::new();
        playback.push(&vec![1; 5000], 1000);
        assert_eq!(playback.queue.len(), 200);
    }
}
