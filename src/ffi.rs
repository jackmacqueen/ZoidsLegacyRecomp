use std::ffi::{c_char, c_int, CString};
use std::path::Path;
use std::ptr;
use std::slice;

#[allow(dead_code)]
pub const GBA_VRAM_LEN: usize = 0x18000;
pub const GBA_PALETTE_LEN: usize = 0x200; // 512 u16 BGR555 colors
#[allow(dead_code)]
pub const GBA_OAM_LEN: usize = 0x400;
pub const GBA_IO_LEN: usize = 0x400;

extern "C" {
    fn game_init(rom_path: *const c_char) -> c_int;
    fn game_tick();
    fn native_set_keyinput(keyinput: u16);
    #[allow(dead_code)]
    fn native_get_vram() -> *const u8;
    fn native_get_palette() -> *const u16;
    #[allow(dead_code)]
    fn native_get_oam() -> *const u8;
    fn native_get_io() -> *const u8;
    fn native_get_frame_count() -> u64;
    fn native_is_rom_loaded() -> c_int;
}

/// Initialize the GBA hardware memory map, ROM image, and C game fiber.
pub fn init(rom_path: Option<&Path>) -> Result<(), i32> {
    let c_path = rom_path
        .and_then(|p| p.to_str())
        .map(|s| CString::new(s).expect("ROM path contains NUL byte"));
    let ptr = c_path.as_ref().map_or(ptr::null(), |s| s.as_ptr());
    let rc = unsafe { game_init(ptr) };
    if rc == 0 {
        Ok(())
    } else {
        Err(rc)
    }
}

/// Advance the headless C game engine by one GBA frame (59.7275 Hz).
pub fn tick() {
    unsafe { game_tick() };
}

/// Push the active-low 10-bit GBA KEYINPUT bitmask (`0x03FF` = idle).
pub fn set_keyinput(keyinput: u16) {
    unsafe { native_set_keyinput(keyinput) };
}

pub fn frame_count() -> u64 {
    unsafe { native_get_frame_count() }
}

pub fn is_rom_loaded() -> bool {
    unsafe { native_is_rom_loaded() != 0 }
}

/// Read-only view of 96 KB GBA VRAM (`0x06000000`).
#[allow(dead_code)]
pub fn vram() -> &'static [u8] {
    unsafe {
        let p = native_get_vram();
        assert!(!p.is_null(), "game_init() must be called before vram()");
        slice::from_raw_parts(p, GBA_VRAM_LEN)
    }
}

/// Read-only view of 512-entry BGR555 GBA Palette RAM (`0x05000000`).
pub fn palette() -> &'static [u16] {
    unsafe {
        let p = native_get_palette();
        assert!(!p.is_null(), "game_init() must be called before palette()");
        slice::from_raw_parts(p, GBA_PALETTE_LEN)
    }
}

/// Read-only view of 1 KB GBA OAM (`0x07000000`).
#[allow(dead_code)]
pub fn oam() -> &'static [u8] {
    unsafe {
        let p = native_get_oam();
        assert!(!p.is_null(), "game_init() must be called before oam()");
        slice::from_raw_parts(p, GBA_OAM_LEN)
    }
}

/// Read-only view of GBA I/O registers (`0x04000000..0x04000400`).
pub fn io() -> &'static [u8] {
    unsafe {
        let p = native_get_io();
        assert!(!p.is_null(), "game_init() must be called before io()");
        slice::from_raw_parts(p, GBA_IO_LEN)
    }
}

pub fn dispcnt() -> u16 {
    let regs = io();
    u16::from_le_bytes([regs[0], regs[1]])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headless_boot_and_tick_120_frames() {
        init(None).expect("game_init() failed");
        for frame in 0..120u16 {
            // Leave KEYINPUT idle for 60 frames, then briefly press Start (bit 3 low)
            let keyinput = if frame == 90 { 0x03FFu16 & !(1 << 3) } else { 0x03FFu16 };
            set_keyinput(keyinput);
            tick();
        }
        assert_eq!(frame_count(), 120);
        // Verify DISPCNT / OAM / Palette buffers are readable without fault
        let _ = dispcnt();
        assert_eq!(vram().len(), GBA_VRAM_LEN);
        assert_eq!(palette().len(), GBA_PALETTE_LEN);
        assert_eq!(oam().len(), GBA_OAM_LEN);
    }
}
