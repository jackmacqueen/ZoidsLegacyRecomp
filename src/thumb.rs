//! A small Thumb interpreter for tests: it runs the original ROM code against
//! the same mapped GBA memory the ported C uses, so the two can be compared.
//!
//! Loads and stores go straight to the mapped addresses. Functions the host
//! replaces (sound, the OAM builder, the random number generator) are handed to
//! hooks instead of being interpreted.

/// Returning here ends the call.
const RETURN_ADDRESS: u32 = 0xFFFF_FFF0;
/// Scratch stack at the top of IWRAM, above anything the game stores.
pub const STACK_TOP: u32 = 0x0300_7F00;
pub const STACK_BOTTOM: u32 = 0x0300_7000;
/// `bx rN` veneers, four bytes apart for r0 up to r7.
const CALL_VIA_FIRST: u32 = 0x080E_CD5C;
const CALL_VIA_LAST: u32 = CALL_VIA_FIRST + 7 * 4;
/// Game code cannot read the BIOS: such reads (usually through a null pointer)
/// return the last instruction the BIOS fetched, here the one after an interrupt.
const BIOS_END: u32 = 0x4000;
const BIOS_OPEN_BUS: u32 = 0xE55E_C002;

fn open_bus(address: u32, size: u32) -> u32 {
    let value = BIOS_OPEN_BUS >> ((address & 3 & !(size - 1)) * 8);
    if size == 4 { value } else { value & ((1 << (size * 8)) - 1) }
}

/// The ARM routine the game copies into IWRAM and runs there.
const MIXER_COPY: u32 = 0x0300_7758;

const STEP_LIMIT: u32 = 2_000_000_000;

/// What the host provides in place of interpreted code.
pub trait Host {
    /// Handles a call to `address`, returning the new r0, or None to interpret it.
    fn call(&mut self, address: u32, args: [u32; 4]) -> Option<u32>;
    /// `call` for hooks that also take arguments from the stack at `sp`.
    fn call_with_stack(&mut self, address: u32, args: [u32; 4], _sp: u32) -> Option<u32> {
        self.call(address, args)
    }
    /// Calls a function pointer that is not ROM code (the RNG in IWRAM).
    fn call_pointer(&mut self, target: u32, args: [u32; 4]) -> u32;
}

pub struct Cpu {
    /// Thumb or ARM state (the sound mixer switches between them).
    thumb: bool,
    r: [u32; 16],
    n: bool,
    z: bool,
    c: bool,
    v: bool,
}

static LAST_PC: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
pub static PC_RING: [std::sync::atomic::AtomicU32; 64] = [const { std::sync::atomic::AtomicU32::new(0) }; 64];
static RING_AT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// The last instructions run, oldest first (for a report when something goes wrong).
pub fn recent_pcs() -> String {
    let at = RING_AT.load(std::sync::atomic::Ordering::Relaxed) as usize;
    (0..64).map(|i| format!("{:x}", PC_RING[(at + i) % 64].load(std::sync::atomic::Ordering::Relaxed))).collect::<Vec<_>>().join(" ")
}

fn check(address: u32, size: u32) {
    let region = address >> 24;
    assert!(
        !(region == 2 && address & 0x00FF_FFFF >= 0x4_0000)
            && !(region == 3 && address & 0x00FF_FFFF >= 0x8000)
            && !(region == 4 && address & 0x00FF_FFFF >= 0x400),
        "thumb: {size}-byte access beyond the memory at {address:#010x} (pc {:#x}), recent {}",
        LAST_PC.load(std::sync::atomic::Ordering::Relaxed),
        recent_pcs()
    );
    assert!(
        (2..=8).contains(&region) && address % size == 0,
        "thumb: bad {size}-byte access at {address:#010x}"
    );
}

fn read8(a: u32) -> u32 {
    if a < BIOS_END {
        return open_bus(a, 1);
    }
    check(a, 1);
    unsafe { std::ptr::read_volatile(a as usize as *const u8) as u32 }
}
fn read16(a: u32) -> u32 {
    if a < BIOS_END {
        return open_bus(a, 2);
    }
    check(a, 2);
    unsafe { std::ptr::read_volatile(a as usize as *const u16) as u32 }
}
fn read32(a: u32) -> u32 {
    if a < BIOS_END {
        return open_bus(a, 4);
    }
    check(a, 4);
    unsafe { std::ptr::read_volatile(a as usize as *const u32) }
}
fn write8(a: u32, v: u32) {
    if a < BIOS_END {
        return; // the BIOS ignores writes
    }
    check(a, 1);
    assert!(a >> 24 != 8, "thumb: write to ROM {a:#010x}");
    unsafe { std::ptr::write_volatile(a as usize as *mut u8, v as u8) }
}
fn write16(a: u32, v: u32) {
    if a < BIOS_END {
        return; // the BIOS ignores writes
    }
    check(a, 2);
    assert!(a >> 24 != 8, "thumb: write to ROM {a:#010x}");
    unsafe { std::ptr::write_volatile(a as usize as *mut u16, v as u16) }
}
fn write32(a: u32, v: u32) {
    if a < BIOS_END {
        return; // the BIOS ignores writes
    }
    check(a, 4);
    assert!(a >> 24 != 8, "thumb: write to ROM {a:#010x}");
    unsafe { std::ptr::write_volatile(a as usize as *mut u32, v) }
}

fn sign_extend(value: u32, bits: u32) -> u32 {
    (((value << (32 - bits)) as i32) >> (32 - bits)) as u32
}

impl Cpu {
    fn nz(&mut self, result: u32) -> u32 {
        self.n = result >> 31 != 0;
        self.z = result == 0;
        result
    }

    fn add_with_carry(&mut self, a: u32, b: u32, carry: bool) -> u32 {
        let wide = a as u64 + b as u64 + carry as u64;
        let result = wide as u32;
        self.c = wide >> 32 != 0;
        self.v = (!(a ^ b) & (a ^ result)) >> 31 != 0;
        self.nz(result)
    }
    fn add(&mut self, a: u32, b: u32) -> u32 {
        self.add_with_carry(a, b, false)
    }
    fn sub(&mut self, a: u32, b: u32) -> u32 {
        self.add_with_carry(a, !b, true)
    }

    fn lsl(&mut self, value: u32, amount: u32) -> u32 {
        let result = match amount {
            0 => value,
            1..=31 => {
                self.c = (value >> (32 - amount)) & 1 != 0;
                value << amount
            }
            _ => {
                self.c = amount == 32 && value & 1 != 0;
                0
            }
        };
        self.nz(result)
    }
    fn lsr(&mut self, value: u32, amount: u32) -> u32 {
        let result = match amount {
            0 => value,
            1..=31 => {
                self.c = (value >> (amount - 1)) & 1 != 0;
                value >> amount
            }
            _ => {
                self.c = amount == 32 && value >> 31 != 0;
                0
            }
        };
        self.nz(result)
    }
    fn asr(&mut self, value: u32, amount: u32) -> u32 {
        let result = match amount {
            0 => value,
            1..=31 => {
                self.c = (value >> (amount - 1)) & 1 != 0;
                ((value as i32) >> amount) as u32
            }
            _ => {
                self.c = value >> 31 != 0;
                ((value as i32) >> 31) as u32
            }
        };
        self.nz(result)
    }

    fn condition(&self, code: u32) -> bool {
        match code {
            0 => self.z,
            1 => !self.z,
            2 => self.c,
            3 => !self.c,
            4 => self.n,
            5 => !self.n,
            6 => self.v,
            7 => !self.v,
            8 => self.c && !self.z,
            9 => !self.c || self.z,
            10 => self.n == self.v,
            11 => self.n != self.v,
            12 => !self.z && self.n == self.v,
            13 => self.z || self.n != self.v,
            _ => panic!("thumb: condition {code}"),
        }
    }

    /// Runs the ROM function at `address` with `args` (the fifth onwards go on
    /// the stack) and returns r0.
    pub fn call(address: u32, args: &[u32], host: &mut dyn Host) -> u32 {
        Self::call_on_stack(STACK_TOP, address, args, host)
    }

    /// `call` with its own stack, for running ROM code from inside a host hook.
    pub fn call_on_stack(stack_top: u32, address: u32, args: &[u32], host: &mut dyn Host) -> u32 {
        let mut cpu = Cpu { thumb: true, r: [0; 16], n: false, z: false, c: false, v: false };
        let stacked = args.len().saturating_sub(4) as u32;
        let sp = (stack_top - stacked * 4) & !7;
        for (i, &a) in args.iter().enumerate() {
            if i < 4 {
                cpu.r[i] = a;
            } else {
                write32(sp + (i as u32 - 4) * 4, a);
            }
        }
        cpu.r[13] = sp;
        cpu.r[14] = RETURN_ADDRESS | 1;
        cpu.r[15] = address & !1;
        for _ in 0..STEP_LIMIT {
            if cpu.r[15] == RETURN_ADDRESS {
                return cpu.r[0];
            }
            cpu.step(host);
        }
        panic!("thumb: {address:#010x} did not return");
    }

    /// Branches to `target` for a call or jump, letting the host take it over.
    fn enter(&mut self, mut target: u32, host: &mut dyn Host) {
        target &= !1;
        if (CALL_VIA_FIRST..=CALL_VIA_LAST).contains(&target) {
            let pointer = self.r[((target - CALL_VIA_FIRST) / 4) as usize];
            if pointer >> 24 != 8 {
                self.r[0] = host.call_pointer(pointer, [self.r[0], self.r[1], self.r[2], self.r[3]]);
                self.r[15] = self.r[14] & !1;
                return;
            }
            target = pointer & !1;
        }
        if let Some(result) = host.call_with_stack(target, [self.r[0], self.r[1], self.r[2], self.r[3]], self.r[13]) {
            self.r[0] = result;
            self.r[15] = self.r[14] & !1;
            return;
        }
        self.r[15] = target;
    }


    /// The value of a register as an ARM instruction reads it (r15 is the address plus eight).
    fn arm_reg(&self, n: u32, pc: u32) -> u32 {
        if n == 15 { pc + 8 } else { self.r[n as usize] }
    }

    /// The shifter: `value` shifted by `kind` (0 lsl, 1 lsr, 2 asr, 3 ror), with the carry out.
    fn arm_shift(&self, kind: u32, value: u32, amount: u32, immediate: bool) -> (u32, bool) {
        let mut amount = amount;
        if immediate && amount == 0 {
            match kind {
                0 => return (value, self.c),
                1 | 2 => amount = 32,
                _ => return ((value >> 1) | ((self.c as u32) << 31), value & 1 != 0),
            }
        }
        if !immediate && amount == 0 {
            return (value, self.c);
        }
        match kind {
            0 => match amount {
                1..=31 => (value << amount, (value >> (32 - amount)) & 1 != 0),
                32 => (0, value & 1 != 0),
                _ => (0, false),
            },
            1 => match amount {
                1..=31 => (value >> amount, (value >> (amount - 1)) & 1 != 0),
                32 => (0, value >> 31 != 0),
                _ => (0, false),
            },
            2 => match amount {
                1..=31 => (((value as i32) >> amount) as u32, (value >> (amount - 1)) & 1 != 0),
                _ => (((value as i32) >> 31) as u32, value >> 31 != 0),
            },
            _ => {
                let r = amount & 31;
                if r == 0 { (value, value >> 31 != 0) } else { (value.rotate_right(r), (value >> (r - 1)) & 1 != 0) }
            }
        }
    }

    /// One ARM instruction: the data processing, multiply, load, store, block transfer and
    /// branch forms the sound mixer uses.
    fn arm_step(&mut self, pc: u32) {
        let op = read32(pc);
        self.r[15] = pc + 4;
        let cond = op >> 28;
        let pass = match cond {
            14 => true,
            15 => panic!("thumb: ARM condition 15 at {pc:#x}"),
            c => self.condition(c),
        };
        if !pass {
            return;
        }
        let rn = (op >> 16) & 15;
        let rd = (op >> 12) & 15;
        match (op >> 25) & 7 {
            0b000 | 0b001 => {
                if op & 0x0FFF_FFF0 == 0x012F_FF10 {
                    // bx
                    let target = self.arm_reg(op & 15, pc);
                    if target & !1 == RETURN_ADDRESS {
                        self.r[15] = RETURN_ADDRESS;
                    } else {
                        self.thumb = target & 1 != 0;
                        self.r[15] = target & !1;
                    }
                } else if (op >> 25) & 7 == 0 && op & 0x0FC0_00F0 == 0x0000_0090 {
                    // mul, mla (the destination is in bits 16..19)
                    let rm = self.arm_reg(op & 15, pc);
                    let rs = self.arm_reg((op >> 8) & 15, pc);
                    let mut result = rm.wrapping_mul(rs);
                    if op & (1 << 21) != 0 {
                        result = result.wrapping_add(self.arm_reg(rd, pc));
                    }
                    self.r[rn as usize] = result;
                    if op & (1 << 20) != 0 {
                        self.nz(result);
                    }
                } else if (op >> 25) & 7 == 0 && op & 0x90 == 0x90 {
                    // halfword and signed transfers
                    let load = op & (1 << 20) != 0;
                    let offset = if op & (1 << 22) != 0 { ((op >> 4) & 0xF0) | (op & 0xF) } else { self.arm_reg(op & 15, pc) };
                    let base = self.arm_reg(rn, pc);
                    let moved = if op & (1 << 23) != 0 { base.wrapping_add(offset) } else { base.wrapping_sub(offset) };
                    let address = if op & (1 << 24) != 0 { moved } else { base };
                    if op & (1 << 24) == 0 || op & (1 << 21) != 0 {
                        self.r[rn as usize] = moved;
                    }
                    match ((op >> 5) & 3, load) {
                        (1, true) => self.r[rd as usize] = read16(address),
                        (1, false) => write16(address, self.r[rd as usize]),
                        (2, true) => self.r[rd as usize] = sign_extend(read8(address), 8),
                        (3, true) => self.r[rd as usize] = sign_extend(read16(address), 16),
                        _ => panic!("thumb: ARM transfer {op:#010x} at {pc:#x}"),
                    }
                } else {
                    self.arm_data_processing(op, pc);
                }
            }
            0b010 | 0b011 => {
                assert!(op & (1 << 25) == 0, "thumb: ARM register-offset transfer {op:#010x} at {pc:#x}");
                let load = op & (1 << 20) != 0;
                let byte = op & (1 << 22) != 0;
                let offset = op & 0xFFF;
                let base = self.arm_reg(rn, pc);
                let moved = if op & (1 << 23) != 0 { base.wrapping_add(offset) } else { base.wrapping_sub(offset) };
                let address = if op & (1 << 24) != 0 { moved } else { base };
                if op & (1 << 24) == 0 || op & (1 << 21) != 0 {
                    self.r[rn as usize] = moved;
                }
                if load {
                    self.r[rd as usize] = if byte { read8(address) } else { read32(address & !3).rotate_right((address & 3) * 8) };
                } else if byte {
                    write8(address, self.r[rd as usize]);
                } else {
                    write32(address & !3, self.r[rd as usize]);
                }
            }
            0b100 => {
                let list = op & 0xFFFF;
                let count = list.count_ones();
                let base = self.r[rn as usize];
                let up = op & (1 << 23) != 0;
                let before = op & (1 << 24) != 0;
                let mut address = if up { base + if before { 4 } else { 0 } } else { base - count * 4 + if before { 0 } else { 4 } };
                for register in 0..16 {
                    if list & (1 << register) != 0 {
                        if op & (1 << 20) != 0 {
                            self.r[register] = read32(address);
                        } else {
                            write32(address, self.r[register]);
                        }
                        address += 4;
                    }
                }
                if op & (1 << 21) != 0 {
                    self.r[rn as usize] = if up { base + count * 4 } else { base - count * 4 };
                }
            }
            0b101 => {
                let offset = ((((op & 0x00FF_FFFF) << 8) as i32) >> 6) as u32;
                if op & (1 << 24) != 0 {
                    self.r[14] = pc + 4;
                }
                self.r[15] = (pc + 8).wrapping_add(offset);
            }
            _ => panic!("thumb: ARM instruction {op:#010x} at {pc:#x}"),
        }
    }

    fn arm_data_processing(&mut self, op: u32, pc: u32) {
        let opcode = (op >> 21) & 15;
        let set = op & (1 << 20) != 0;
        let rn = (op >> 16) & 15;
        let rd = ((op >> 12) & 15) as usize;
        let (operand, shifter_carry) = if op & (1 << 25) != 0 {
            let rotate = ((op >> 8) & 15) * 2;
            let value = (op & 0xFF).rotate_right(rotate);
            (value, if rotate == 0 { self.c } else { value >> 31 != 0 })
        } else {
            let value = self.arm_reg(op & 15, pc);
            let register_shift = op & 0x10 != 0;
            let amount = if register_shift { self.r[((op >> 8) & 15) as usize] & 0xFF } else { (op >> 7) & 31 };
            self.arm_shift((op >> 5) & 3, value, amount, !register_shift)
        };
        let a = self.arm_reg(rn, pc);
        let logical = matches!(opcode, 0 | 1 | 8 | 9 | 12 | 13 | 14 | 15);
        let saved = (self.n, self.z, self.c, self.v);
        let result = match opcode {
            0 | 8 => a & operand,
            1 | 9 => a ^ operand,
            2 | 10 => self.sub(a, operand),
            3 => self.sub(operand, a),
            4 | 11 => self.add(a, operand),
            5 => self.add_with_carry(a, operand, saved.2),
            6 => self.add_with_carry(a, !operand, saved.2),
            7 => self.add_with_carry(operand, !a, saved.2),
            12 => a | operand,
            13 => operand,
            14 => a & !operand,
            _ => !operand,
        };
        if logical {
            if set {
                self.nz(result);
                self.c = shifter_carry;
            }
        } else if !set && !(8..=11).contains(&opcode) {
            // the arithmetic helpers set flags: put them back
            (self.n, self.z, self.c, self.v) = saved;
        }
        if (8..=11).contains(&opcode) {
            return; // the test instructions only set flags
        }
        if rd == 15 {
            self.r[15] = result & !1;
        } else {
            self.r[rd] = result;
        }
    }

    fn step(&mut self, host: &mut dyn Host) {
        let pc = self.r[15];
        LAST_PC.store(pc, std::sync::atomic::Ordering::Relaxed);
        let at = RING_AT.fetch_add(1, std::sync::atomic::Ordering::Relaxed) as usize;
        PC_RING[at % 64].store(pc, std::sync::atomic::Ordering::Relaxed);
        // the sound mixer runs from its copy in IWRAM
        assert!(pc >> 24 == 8 || (MIXER_COPY..MIXER_COPY + 0x380).contains(&pc), "thumb: running outside ROM at {pc:#010x}");
        if !self.thumb {
            return self.arm_step(pc);
        }
        let op = read16(pc);
        self.r[15] = pc + 2;
        // Reading r15 as an operand gives the instruction's address plus four.
        let visible_pc = pc + 4;
        let rd = (op & 7) as usize;
        let rs = ((op >> 3) & 7) as usize;
        let rn = ((op >> 6) & 7) as usize;
        let top = ((op >> 8) & 7) as usize;
        let imm5 = (op >> 6) & 31;
        let imm8 = op & 0xFF;

        match op >> 11 {
            0b00000 => self.r[rd] = self.lsl(self.r[rs], imm5),
            0b00001 => self.r[rd] = self.lsr(self.r[rs], if imm5 == 0 { 32 } else { imm5 }),
            0b00010 => self.r[rd] = self.asr(self.r[rs], if imm5 == 0 { 32 } else { imm5 }),
            0b00011 => {
                let operand = if op & 0x400 != 0 { rn as u32 } else { self.r[rn] };
                self.r[rd] = if op & 0x200 != 0 {
                    self.sub(self.r[rs], operand)
                } else {
                    self.add(self.r[rs], operand)
                };
            }
            0b00100 => self.r[top] = self.nz(imm8),
            0b00101 => {
                self.sub(self.r[top], imm8);
            }
            0b00110 => self.r[top] = self.add(self.r[top], imm8),
            0b00111 => self.r[top] = self.sub(self.r[top], imm8),
            0b01000 if op & 0x400 == 0 => self.alu((op >> 6) & 15, rd, rs),
            0b01000 => {
                let d = rd | ((op >> 4) & 8) as usize;
                let m = ((op >> 3) & 15) as usize;
                let source = if m == 15 { visible_pc } else { self.r[m] };
                let dest = if d == 15 { visible_pc } else { self.r[d] };
                match (op >> 8) & 3 {
                    0 if d == 15 => self.r[15] = dest.wrapping_add(source) & !1,
                    0 => self.r[d] = dest.wrapping_add(source),
                    1 => {
                        self.sub(dest, source);
                    }
                    2 if d == 15 => self.r[15] = source & !1,
                    2 => self.r[d] = source,
                    _ => {
                        // bx lr returns; bx to anything else may enter the host
                        if m == 14 || m == 15 {
                            self.r[15] = source & !1;
                        } else if source & !1 == RETURN_ADDRESS {
                            self.r[15] = RETURN_ADDRESS;
                        } else {
                            // an even address switches to ARM state
                            self.thumb = source & 1 != 0;
                            self.enter(source, host);
                        }
                    }
                }
            }
            0b01001 => self.r[top] = read32((visible_pc & !3) + imm8 * 4),
            0b01010 | 0b01011 => {
                let address = self.r[rs].wrapping_add(self.r[rn]);
                match (op >> 9) & 7 {
                    0 => write32(address, self.r[rd]),
                    1 => write16(address, self.r[rd]),
                    2 => write8(address, self.r[rd]),
                    3 => self.r[rd] = sign_extend(read8(address), 8),
                    4 => self.r[rd] = read32(address),
                    5 => self.r[rd] = read16(address),
                    6 => self.r[rd] = read8(address),
                    _ => self.r[rd] = sign_extend(read16(address), 16),
                }
            }
            0b01100 => write32(self.r[rs].wrapping_add(imm5 * 4), self.r[rd]),
            0b01101 => self.r[rd] = read32(self.r[rs].wrapping_add(imm5 * 4)),
            0b01110 => write8(self.r[rs].wrapping_add(imm5), self.r[rd]),
            0b01111 => self.r[rd] = read8(self.r[rs].wrapping_add(imm5)),
            0b10000 => write16(self.r[rs].wrapping_add(imm5 * 2), self.r[rd]),
            0b10001 => self.r[rd] = read16(self.r[rs].wrapping_add(imm5 * 2)),
            0b10010 => write32(self.r[13] + imm8 * 4, self.r[top]),
            0b10011 => self.r[top] = read32(self.r[13] + imm8 * 4),
            0b10100 => self.r[top] = (visible_pc & !3) + imm8 * 4,
            0b10101 => self.r[top] = self.r[13] + imm8 * 4,
            0b10110 | 0b10111 => self.miscellaneous(op),
            0b11000 => {
                let mut address = self.r[top];
                for i in 0..8 {
                    if op & (1 << i) != 0 {
                        write32(address, self.r[i]);
                        address += 4;
                    }
                }
                self.r[top] = address;
            }
            0b11001 => {
                let mut address = self.r[top];
                for i in 0..8 {
                    if op & (1 << i) != 0 {
                        self.r[i] = read32(address);
                        address += 4;
                    }
                }
                if op & (1 << top) == 0 {
                    self.r[top] = address;
                }
            }
            0b11010 | 0b11011 => {
                let code = (op >> 8) & 15;
                if code == 15 {
                    self.software_interrupt(imm8);
                } else if self.condition(code) {
                    self.r[15] = visible_pc.wrapping_add(sign_extend(imm8, 8) << 1);
                }
            }
            0b11100 => self.r[15] = visible_pc.wrapping_add(sign_extend(op & 0x7FF, 11) << 1),
            0b11110 => self.r[14] = visible_pc.wrapping_add(sign_extend(op & 0x7FF, 11) << 12),
            0b11111 => {
                let target = self.r[14].wrapping_add((op & 0x7FF) << 1);
                self.r[14] = (pc + 2) | 1;
                self.enter(target, host);
            }
            _ => panic!("thumb: instruction {op:#06x} at {pc:#010x}"),
        }
    }

    fn alu(&mut self, kind: u32, rd: usize, rs: usize) {
        let a = self.r[rd];
        let b = self.r[rs];
        match kind {
            0 => self.r[rd] = self.nz(a & b),
            1 => self.r[rd] = self.nz(a ^ b),
            2 => self.r[rd] = self.lsl(a, b & 0xFF),
            3 => self.r[rd] = self.lsr(a, b & 0xFF),
            4 => self.r[rd] = self.asr(a, b & 0xFF),
            5 => self.r[rd] = self.add_with_carry(a, b, self.c),
            6 => self.r[rd] = self.add_with_carry(a, !b, self.c),
            7 => {
                let result = a.rotate_right(b & 31);
                if b & 0xFF != 0 {
                    self.c = result >> 31 != 0;
                }
                self.r[rd] = self.nz(result);
            }
            8 => {
                self.nz(a & b);
            }
            9 => self.r[rd] = self.sub(0, b),
            10 => {
                self.sub(a, b);
            }
            11 => {
                self.add(a, b);
            }
            12 => self.r[rd] = self.nz(a | b),
            13 => self.r[rd] = self.nz(a.wrapping_mul(b)),
            14 => self.r[rd] = self.nz(a & !b),
            _ => self.r[rd] = self.nz(!b),
        }
    }

    fn miscellaneous(&mut self, op: u32) {
        let list = op & 0xFF;
        let extra = op & 0x100 != 0;
        match (op >> 8) & 0xF {
            0 => {
                let offset = (op & 0x7F) * 4;
                self.r[13] = if op & 0x80 != 0 { self.r[13] - offset } else { self.r[13] + offset };
            }
            4 | 5 => {
                let count = list.count_ones() + extra as u32;
                let mut address = self.r[13] - count * 4;
                self.r[13] = address;
                assert!(address >= STACK_BOTTOM, "thumb: stack overflow");
                for i in 0..8 {
                    if list & (1 << i) != 0 {
                        write32(address, self.r[i]);
                        address += 4;
                    }
                }
                if extra {
                    write32(address, self.r[14]);
                }
            }
            12 | 13 => {
                let mut address = self.r[13];
                for i in 0..8 {
                    if list & (1 << i) != 0 {
                        self.r[i] = read32(address);
                        address += 4;
                    }
                }
                if extra {
                    self.r[15] = read32(address) & !1;
                    address += 4;
                }
                self.r[13] = address;
            }
            _ => panic!("thumb: instruction {op:#06x}"),
        }
    }

    /// The BIOS copy and fill calls.
    fn software_interrupt(&mut self, number: u32) {
        let (source, destination, control) = (self.r[0], self.r[1], self.r[2]);
        let count = control & 0x001F_FFFF;
        let fill = control & (1 << 24) != 0;
        let words = match number {
            0x0B => control & (1 << 26) != 0,
            0x0C => true,
            _ => panic!("thumb: swi {number:#x}"),
        };
        let count = if number == 0x0C { (count + 7) & !7 } else { count };
        let size = if words { 4 } else { 2 };
        for i in 0..count {
            let from = source + if fill { 0 } else { i * size };
            if words {
                write32(destination + i * size, read32(from));
            } else {
                write16(destination + i * size, read16(from));
            }
        }
    }
}
