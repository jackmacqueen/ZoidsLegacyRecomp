//! The GBA's four PSG channels (two square waves, a 4-bit wave table and noise).
//!
//! The sound engine drives them by writing the sound registers (0x04000060..0x040000A0), and
//! `write` follows each of those writes in order. `render` then plays what has been written,
//! one frame at a time, at the rate the PCM mixer uses. Timing follows the hardware's 512 Hz
//! frame sequencer (length 256 Hz, sweep 128 Hz, envelope 64 Hz); everything is rendered
//! oversampled and averaged so the square edges do not alias.

const OVERSAMPLE: u32 = 8;
const SEQUENCER_PERIOD: f64 = 1.0 / 512.0;
/// A full-scale PSG channel next to full-scale PCM (set by ear, as the real mix depends on the
/// output stage).
const LEVEL: f32 = 0.4;

const DUTY: [[u8; 8]; 4] = [
    [0, 0, 0, 0, 0, 0, 0, 1],
    [1, 0, 0, 0, 0, 0, 0, 1],
    [1, 0, 0, 0, 0, 1, 1, 1],
    [0, 1, 1, 1, 1, 1, 1, 0],
];

#[derive(Default, Clone)]
struct Envelope {
    initial: u8,
    increase: bool,
    period: u8,
    volume: u8,
    timer: u8,
}

impl Envelope {
    fn write(&mut self, value: u8) {
        self.initial = value >> 4;
        self.increase = value & 8 != 0;
        self.period = value & 7;
    }

    /// A channel with no envelope volume and no increase has its output switched off.
    fn dac_on(&self) -> bool {
        self.initial != 0 || self.increase
    }

    fn trigger(&mut self) {
        self.volume = self.initial;
        self.timer = if self.period == 0 { 8 } else { self.period };
    }

    fn tick(&mut self) {
        if self.period == 0 {
            return;
        }
        self.timer = self.timer.saturating_sub(1);
        if self.timer == 0 {
            self.timer = self.period;
            if self.increase && self.volume < 15 {
                self.volume += 1;
            } else if !self.increase && self.volume > 0 {
                self.volume -= 1;
            }
        }
    }
}

#[derive(Default, Clone)]
struct Square {
    enabled: bool,
    duty: usize,
    length: u16,
    length_enable: bool,
    frequency: u32,
    envelope: Envelope,
    phase: f64,
    // sweep (the first channel only)
    sweep_period: u8,
    sweep_decrease: bool,
    sweep_shift: u8,
    sweep_timer: u8,
    sweep_enabled: bool,
    shadow: u32,
}

impl Square {
    fn trigger(&mut self) {
        self.enabled = self.envelope.dac_on();
        if self.length == 0 {
            self.length = 64;
        }
        self.envelope.trigger();
        self.shadow = self.frequency;
        self.sweep_timer = if self.sweep_period == 0 { 8 } else { self.sweep_period };
        self.sweep_enabled = self.sweep_period != 0 || self.sweep_shift != 0;
        if self.sweep_shift != 0 && self.sweep_next() > 2047 {
            self.enabled = false;
        }
    }

    fn sweep_next(&self) -> u32 {
        let delta = self.shadow >> self.sweep_shift;
        if self.sweep_decrease { self.shadow.wrapping_sub(delta) } else { self.shadow + delta }
    }

    fn sweep_tick(&mut self) {
        self.sweep_timer = self.sweep_timer.saturating_sub(1);
        if self.sweep_timer != 0 {
            return;
        }
        self.sweep_timer = if self.sweep_period == 0 { 8 } else { self.sweep_period };
        if self.sweep_enabled && self.sweep_period != 0 {
            let next = self.sweep_next();
            if next > 2047 {
                self.enabled = false;
            } else if self.sweep_shift != 0 {
                self.frequency = next;
                self.shadow = next;
                if self.sweep_next() > 2047 {
                    self.enabled = false;
                }
            }
        }
    }

    fn advance(&mut self, dt: f64) {
        let steps_per_second = 131072.0 / (2048 - self.frequency.min(2047)) as f64 * 8.0;
        self.phase = (self.phase + steps_per_second * dt) % 8.0;
    }

    fn output(&self) -> u8 {
        if self.enabled { DUTY[self.duty][self.phase as usize] * self.envelope.volume } else { 0 }
    }
}

#[derive(Clone)]
struct Wave {
    enabled: bool,
    dac: bool,
    two_banks: bool,
    play_bank: usize,
    length: u16,
    length_enable: bool,
    volume_code: u8,
    force_three_quarters: bool,
    frequency: u32,
    phase: f64,
    ram: [[u8; 16]; 2],
}

impl Wave {
    fn trigger(&mut self) {
        self.enabled = self.dac;
        if self.length == 0 {
            self.length = 256;
        }
        self.phase = 0.0;
    }

    fn advance(&mut self, dt: f64) {
        let samples_per_second = 2097152.0 / (2048 - self.frequency.min(2047)) as f64;
        let size = if self.two_banks { 64.0 } else { 32.0 };
        self.phase = (self.phase + samples_per_second * dt) % size;
    }

    fn output(&self) -> u8 {
        if !self.enabled {
            return 0;
        }
        let index = self.phase as usize;
        let (bank, index) = if self.two_banks { (index / 32, index % 32) } else { (self.play_bank, index) };
        let byte = self.ram[bank][index / 2];
        let sample = if index % 2 == 0 { byte >> 4 } else { byte & 15 };
        if self.force_three_quarters {
            return sample * 3 / 4;
        }
        match self.volume_code {
            0 => 0,
            1 => sample,
            2 => sample >> 1,
            _ => sample >> 2,
        }
    }
}

#[derive(Clone)]
struct Noise {
    enabled: bool,
    length: u16,
    length_enable: bool,
    envelope: Envelope,
    divisor: u8,
    seven_bit: bool,
    shift: u8,
    lfsr: u16,
    clocks: f64,
}

impl Noise {
    fn trigger(&mut self) {
        self.enabled = self.envelope.dac_on();
        if self.length == 0 {
            self.length = 64;
        }
        self.envelope.trigger();
        self.lfsr = 0x7FFF;
    }

    fn clock(&mut self) {
        let bit = (self.lfsr ^ (self.lfsr >> 1)) & 1;
        self.lfsr = (self.lfsr >> 1) | (bit << 14);
        if self.seven_bit {
            self.lfsr = (self.lfsr & !0x40) | (bit << 6);
        }
    }

    fn advance(&mut self, dt: f64) {
        let divisor = if self.divisor == 0 { 0.5 } else { self.divisor as f64 };
        let hertz = 524288.0 / divisor / (1u32 << (self.shift + 1).min(31)) as f64;
        self.clocks += hertz * dt;
        while self.clocks >= 1.0 {
            self.clocks -= 1.0;
            self.clock();
        }
    }

    fn output(&self) -> u8 {
        if self.enabled && self.lfsr & 1 == 0 { self.envelope.volume } else { 0 }
    }
}

pub struct Apu {
    squares: [Square; 2],
    wave: Wave,
    noise: Noise,
    master_on: bool,
    left_volume: u8,
    right_volume: u8,
    enable_right: u8,
    enable_left: u8,
    ratio: u8,
    sequencer: f64,
    step: u8,
    /// A slow high-pass: the channels output 0..15, which should not leave a constant offset.
    previous_in: f32,
    previous_out: f32,
}

impl Apu {
    pub fn new() -> Self {
        Apu {
            squares: [Square::default(), Square::default()],
            wave: Wave {
                enabled: false,
                dac: false,
                two_banks: false,
                play_bank: 0,
                length: 0,
                length_enable: false,
                volume_code: 0,
                force_three_quarters: false,
                frequency: 0,
                phase: 0.0,
                ram: [[0; 16]; 2],
            },
            noise: Noise {
                enabled: false,
                length: 0,
                length_enable: false,
                envelope: Envelope::default(),
                divisor: 0,
                seven_bit: false,
                shift: 0,
                lfsr: 0x7FFF,
                clocks: 0.0,
            },
            master_on: false,
            left_volume: 0,
            right_volume: 0,
            enable_right: 0,
            enable_left: 0,
            ratio: 2,
            sequencer: 0.0,
            step: 0,
            previous_in: 0.0,
            previous_out: 0.0,
        }
    }

    /// A byte written to the sound register at `address` (0x04000060..0x040000A0).
    pub fn write(&mut self, address: u32, value: u8) {
        let v = value;
        match address {
            0x0400_0060 => {
                let sq = &mut self.squares[0];
                sq.sweep_period = (v >> 4) & 7;
                sq.sweep_decrease = v & 8 != 0;
                sq.sweep_shift = v & 7;
            }
            0x0400_0062 | 0x0400_0068 => {
                let sq = &mut self.squares[(address == 0x0400_0068) as usize];
                sq.duty = (v >> 6) as usize;
                sq.length = 64 - (v & 0x3F) as u16;
            }
            0x0400_0063 | 0x0400_0069 => {
                let sq = &mut self.squares[(address == 0x0400_0069) as usize];
                sq.envelope.write(v);
                if !sq.envelope.dac_on() {
                    sq.enabled = false;
                }
            }
            0x0400_0064 | 0x0400_006C => {
                let sq = &mut self.squares[(address == 0x0400_006C) as usize];
                sq.frequency = (sq.frequency & 0x700) | v as u32;
            }
            0x0400_0065 | 0x0400_006D => {
                let sq = &mut self.squares[(address == 0x0400_006D) as usize];
                sq.frequency = (sq.frequency & 0xFF) | ((v as u32 & 7) << 8);
                sq.length_enable = v & 0x40 != 0;
                if v & 0x80 != 0 {
                    sq.trigger();
                }
            }
            0x0400_0070 => {
                self.wave.two_banks = v & 0x20 != 0;
                self.wave.play_bank = (v >> 6) as usize & 1;
                self.wave.dac = v & 0x80 != 0;
                if !self.wave.dac {
                    self.wave.enabled = false;
                }
            }
            0x0400_0072 => self.wave.length = 256 - v as u16,
            0x0400_0073 => {
                self.wave.volume_code = (v >> 5) & 3;
                self.wave.force_three_quarters = v & 0x80 != 0;
            }
            0x0400_0074 => self.wave.frequency = (self.wave.frequency & 0x700) | v as u32,
            0x0400_0075 => {
                self.wave.frequency = (self.wave.frequency & 0xFF) | ((v as u32 & 7) << 8);
                self.wave.length_enable = v & 0x40 != 0;
                if v & 0x80 != 0 {
                    self.wave.trigger();
                }
            }
            0x0400_0078 => self.noise.length = 64 - (v & 0x3F) as u16,
            0x0400_0079 => {
                self.noise.envelope.write(v);
                if !self.noise.envelope.dac_on() {
                    self.noise.enabled = false;
                }
            }
            0x0400_007C => {
                self.noise.divisor = v & 7;
                self.noise.seven_bit = v & 8 != 0;
                self.noise.shift = v >> 4;
            }
            0x0400_007D => {
                self.noise.length_enable = v & 0x40 != 0;
                if v & 0x80 != 0 {
                    self.noise.trigger();
                }
            }
            0x0400_0080 => {
                self.right_volume = v & 7;
                self.left_volume = (v >> 4) & 7;
            }
            0x0400_0081 => {
                self.enable_right = v & 15;
                self.enable_left = v >> 4;
            }
            0x0400_0082 => self.ratio = v & 3,
            0x0400_0084 => {
                self.master_on = v & 0x80 != 0;
                if !self.master_on {
                    self.squares.iter_mut().for_each(|s| s.enabled = false);
                    self.wave.enabled = false;
                    self.noise.enabled = false;
                }
            }
            // the processor reaches the bank that is not being played
            0x0400_0090..=0x0400_009F => self.wave.ram[1 - self.wave.play_bank][(address - 0x0400_0090) as usize] = v,
            _ => {}
        }
    }

    fn sequencer_step(&mut self) {
        let step = self.step;
        if step % 2 == 0 {
            for square in &mut self.squares {
                if square.length_enable && square.length > 0 {
                    square.length -= 1;
                    if square.length == 0 {
                        square.enabled = false;
                    }
                }
            }
            if self.wave.length_enable && self.wave.length > 0 {
                self.wave.length -= 1;
                if self.wave.length == 0 {
                    self.wave.enabled = false;
                }
            }
            if self.noise.length_enable && self.noise.length > 0 {
                self.noise.length -= 1;
                if self.noise.length == 0 {
                    self.noise.enabled = false;
                }
            }
        }
        if step == 2 || step == 6 {
            self.squares[0].sweep_tick();
        }
        if step == 7 {
            self.squares[0].envelope.tick();
            self.squares[1].envelope.tick();
            self.noise.envelope.tick();
        }
        self.step = (step + 1) & 7;
    }

    /// One output sample at the current moment: the enabled channels, panned and scaled,
    /// as a mono mix in 0..~4.
    fn mix(&self) -> f32 {
        if !self.master_on {
            return 0.0;
        }
        let outputs = [self.squares[0].output(), self.squares[1].output(), self.wave.output(), self.noise.output()];
        let (mut left, mut right) = (0.0f32, 0.0f32);
        for (channel, &value) in outputs.iter().enumerate() {
            if self.enable_left & (1 << channel) != 0 {
                left += value as f32;
            }
            if self.enable_right & (1 << channel) != 0 {
                right += value as f32;
            }
        }
        let left = left * (self.left_volume as f32 + 1.0) / 8.0;
        let right = right * (self.right_volume as f32 + 1.0) / 8.0;
        let ratio = match self.ratio {
            0 => 0.25,
            1 => 0.5,
            _ => 1.0,
        };
        (left + right) / 2.0 / 15.0 * ratio
    }

    /// `count` samples at `rate` Hz of what has been written so far.
    pub fn render(&mut self, count: usize, rate: f32) -> Vec<f32> {
        let dt = 1.0 / (rate as f64 * OVERSAMPLE as f64);
        let mut out = Vec::with_capacity(count);
        for _ in 0..count {
            let mut sum = 0.0;
            for _ in 0..OVERSAMPLE {
                self.sequencer += dt;
                while self.sequencer >= SEQUENCER_PERIOD {
                    self.sequencer -= SEQUENCER_PERIOD;
                    self.sequencer_step();
                }
                self.squares.iter_mut().for_each(|s| s.advance(dt));
                self.wave.advance(dt);
                self.noise.advance(dt);
                sum += self.mix();
            }
            let input = sum / OVERSAMPLE as f32;
            let filtered = input - self.previous_in + 0.995 * self.previous_out;
            self.previous_in = input;
            self.previous_out = filtered;
            out.push(filtered * LEVEL);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on() -> Apu {
        let mut apu = Apu::new();
        apu.write(0x0400_0084, 0x8F);
        apu.write(0x0400_0080, 0x77);
        apu.write(0x0400_0081, 0xFF);
        apu.write(0x0400_0082, 2);
        apu
    }

    fn crossings(samples: &[f32]) -> usize {
        samples.windows(2).filter(|w| (w[0] < 0.0) != (w[1] < 0.0)).count()
    }

    #[test]
    fn a_square_plays_at_its_frequency() {
        let mut apu = on();
        // 131072 / (2048 - 1750) is about 440 Hz
        apu.write(0x0400_0062, 0x80); // 50% duty
        apu.write(0x0400_0063, 0xF0);
        apu.write(0x0400_0064, (1750 & 0xFF) as u8);
        apu.write(0x0400_0065, 0x80 | (1750 >> 8) as u8);
        let samples = apu.render(44100, 44100.0);
        let cycles = crossings(&samples) / 2;
        assert!((438..=442).contains(&cycles), "{cycles} cycles");
        assert!(samples.iter().any(|&s| s.abs() > 0.1));
    }

    #[test]
    fn the_envelope_fades_a_note() {
        let mut apu = on();
        apu.write(0x0400_0062, 0x80);
        apu.write(0x0400_0063, 0xF1); // from 15, one step every 1/64 s
        apu.write(0x0400_0064, 0x00);
        apu.write(0x0400_0065, 0x84);
        let loud = apu.render(1000, 44100.0).iter().fold(0.0f32, |m, s| m.max(s.abs()));
        apu.render(44100, 44100.0); // far longer than 15 steps
        let quiet = apu.render(1000, 44100.0).iter().fold(0.0f32, |m, s| m.max(s.abs()));
        assert!(loud > 0.1 && quiet < 0.01, "{loud} then {quiet}");
    }

    #[test]
    fn the_length_counter_ends_a_note() {
        let mut apu = on();
        apu.write(0x0400_0062, 0x80 | 48); // 16 ticks of 1/256 s
        apu.write(0x0400_0063, 0xF0);
        apu.write(0x0400_0064, 0x00);
        apu.write(0x0400_0065, 0xC4);
        let start = apu.render(2000, 44100.0).iter().fold(0.0f32, |m, s| m.max(s.abs()));
        apu.render(6000, 44100.0); // past 16/256 s = 2756 samples
        let end = apu.render(1000, 44100.0).iter().fold(0.0f32, |m, s| m.max(s.abs()));
        assert!(start > 0.1 && end < 0.01, "{start} then {end}");
    }

    #[test]
    fn the_wave_channel_plays_its_table() {
        let mut apu = on();
        apu.write(0x0400_0070, 0x40); // play bank 1, so the processor writes bank 0
        for i in 0..16 {
            // a ramp up then down: 4-bit samples, two to a byte
            apu.write(0x0400_0090 + i, (((i * 2) % 16) as u8) << 4 | (((i * 2 + 1) % 16) as u8));
        }
        apu.write(0x0400_0070, 0x80); // play bank 0, on
        apu.write(0x0400_0073, 0x20); // 100%
        apu.write(0x0400_0074, 0x00);
        apu.write(0x0400_0075, 0x87);
        let samples = apu.render(4000, 44100.0);
        assert!(samples.iter().any(|&s| s.abs() > 0.05));
        // a silent volume code mutes it
        apu.write(0x0400_0073, 0x00);
        let quiet = apu.render(4000, 44100.0).iter().skip(2000).fold(0.0f32, |m, s| m.max(s.abs()));
        assert!(quiet < 0.01, "{quiet}");
    }

    #[test]
    fn noise_has_a_short_and_a_long_sequence() {
        let sequence = |seven_bit: bool| {
            let mut noise = Noise {
                enabled: true,
                length: 0,
                length_enable: false,
                envelope: Envelope::default(),
                divisor: 0,
                seven_bit,
                shift: 0,
                lfsr: 0x7FFF,
                clocks: 0.0,
            };
            // the first clocks only settle the register into its cycle
            for _ in 0..30 {
                noise.clock();
            }
            let start = noise.lfsr;
            let mut length = 0;
            loop {
                noise.clock();
                length += 1;
                if noise.lfsr == start || length > 40000 {
                    return length;
                }
            }
        };
        assert_eq!(sequence(true), 127);
        assert_eq!(sequence(false), 32767);
    }

    #[test]
    fn nothing_plays_with_the_master_switch_off() {
        let mut apu = on();
        apu.write(0x0400_0062, 0x80);
        apu.write(0x0400_0063, 0xF0);
        apu.write(0x0400_0064, 0x00);
        apu.write(0x0400_0065, 0x87);
        apu.write(0x0400_0084, 0x00);
        let samples = apu.render(2000, 44100.0);
        assert!(samples.iter().all(|&s| s.abs() < 0.01));
    }

    #[test]
    fn a_channel_panned_nowhere_is_silent() {
        let mut apu = on();
        apu.write(0x0400_0081, 0x00);
        apu.write(0x0400_0062, 0x80);
        apu.write(0x0400_0063, 0xF0);
        apu.write(0x0400_0064, 0x00);
        apu.write(0x0400_0065, 0x87);
        assert!(apu.render(2000, 44100.0).iter().all(|&s| s.abs() < 0.01));
    }
}
