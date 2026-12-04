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
pub const GBA_EWRAM_LEN: usize = 0x40000;
pub const GBA_IWRAM_LEN: usize = 0x8000;

extern "C" {
    fn native_set_sram_path(sram_path: *const c_char);
    fn game_init(rom_path: *const c_char) -> c_int;
    fn game_tick();
    fn native_set_keyinput(keyinput: u16);
    #[allow(dead_code)]
    fn native_get_vram() -> *const u8;
    fn native_get_palette() -> *const u16;
    #[allow(dead_code)]
    fn native_get_oam() -> *const u8;
    fn native_get_io() -> *const u8;
    fn native_get_ewram() -> *const u8;
    fn native_get_iwram() -> *const u8;
    fn native_get_frame_count() -> u64;
    fn native_is_rom_loaded() -> c_int;
    fn native_get_game_mode() -> u32;
}

/// Configure the host `.sav` file path used to persist 64 KB GBA SRAM (`0x0E000000`).
pub fn set_sram_path(sram_path: Option<&Path>) {
    let c_path = sram_path
        .and_then(|p| p.to_str())
        .map(|s| CString::new(s).expect("SRAM path contains NUL byte"));
    let ptr = c_path.as_ref().map_or(ptr::null(), |s| s.as_ptr());
    unsafe { native_set_sram_path(ptr) };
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

/// Read-only view of 256 KB GBA EWRAM (`0x02000000..0x02040000`).
pub fn ewram() -> &'static [u8] {
    unsafe {
        let p = native_get_ewram();
        assert!(!p.is_null(), "game_init() must be called before ewram()");
        slice::from_raw_parts(p, GBA_EWRAM_LEN)
    }
}

/// Read-only view of 32 KB GBA IWRAM (`0x03000000..0x03008000`).
pub fn iwram() -> &'static [u8] {
    unsafe {
        let p = native_get_iwram();
        assert!(!p.is_null(), "game_init() must be called before iwram()");
        slice::from_raw_parts(p, GBA_IWRAM_LEN)
    }
}

pub fn dispcnt() -> u16 {
    let regs = io();
    u16::from_le_bytes([regs[0], regs[1]])
}

#[allow(dead_code)]
pub fn game_mode() -> u32 {
    unsafe { native_get_game_mode() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ppu::{render_frame_with_ram, SCREEN_HEIGHT, SCREEN_WIDTH};

    fn has_non_uniform_pixels(rgba: &[u8]) -> bool {
        let first = &rgba[0..4];
        rgba.chunks_exact(4).any(|px| px != first)
    }

    #[test]
    fn headless_boot_intro_load_game_and_title_menu() {
        init(None).expect("game_init() failed");
        assert_eq!(vram().len(), GBA_VRAM_LEN);
        assert_eq!(palette().len(), GBA_PALETTE_LEN);
        assert_eq!(oam().len(), GBA_OAM_LEN);

        let mut rgba = vec![0u8; SCREEN_WIDTH * SCREEN_HEIGHT * 4];
        let mut saw_intro_pixels = false;
        let mut saw_title_pixels = false;

        // Tick 1200 frames through RunIntro -> RunLoadGame -> RunTitleMenu
        for frame in 0..1200u32 {
            set_keyinput(0x03FF);
            tick();

            if frame == 180 || frame == 300 || frame == 450 {
                render_frame_with_ram(io(), palette(), vram(), oam(), ewram(), iwram(), &mut rgba);
                if has_non_uniform_pixels(&rgba) {
                    saw_intro_pixels = true;
                }
            }
            if frame == 1199 {
                render_frame_with_ram(io(), palette(), vram(), oam(), ewram(), iwram(), &mut rgba);
                saw_title_pixels = has_non_uniform_pixels(&rgba);
            }
        }

        assert_eq!(frame_count(), 1200);
        assert!(dispcnt() != 0, "expected non-zero DISPCNT by frame 1200");
        if is_rom_loaded() {
            assert!(saw_intro_pixels, "expected non-uniform PPU output during intro");
            assert!(saw_title_pixels, "expected non-uniform PPU output on title screen");
        }

        // Open Title Menu (Start)
        for f in 0..45u32 {
            let key = if f < 3 {
                0x03FFu16 & !(1 << 3) // START
            } else {
                0x03FFu16
            };
            set_keyinput(key);
            tick();
        }
        render_frame_with_ram(io(), palette(), vram(), oam(), ewram(), iwram(), &mut rgba);
        if is_rom_loaded() {
            assert!(has_non_uniform_pixels(&rgba), "expected visible pixels in Title Menu");
        }
    }
}
