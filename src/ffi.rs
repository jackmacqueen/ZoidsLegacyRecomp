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

#[repr(C)]
#[derive(Copy, Clone)]
pub struct ScanlineState {
    pub io: [u8; 0x60],
    pub backdrop: u16,
    pub pad: u16,
}

extern "C" {
    fn native_set_sram_path(sram_path: *const c_char);
    fn game_init(rom_path: *const c_char) -> c_int;
    #[cfg(test)]
    fn game_init_at_mode(rom_path: *const c_char, initial_mode: u32) -> c_int;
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
    fn native_get_scanline_states() -> *const ScanlineState;
    fn native_has_scanline_states() -> c_int;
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

pub fn scanline_states() -> Option<&'static [ScanlineState]> {
    unsafe {
        if native_has_scanline_states() == 0 {
            return None;
        }
        let p = native_get_scanline_states();
        if p.is_null() {
            return None;
        }
        Some(slice::from_raw_parts(p, 160))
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
    use std::sync::Mutex;

    static ENGINE_LOCK: Mutex<()> = Mutex::new(());

    const KEY_A: u16 = 1 << 0;
    const KEY_B: u16 = 1 << 1;
    const KEY_START: u16 = 1 << 3;
    const KEY_UP: u16 = 1 << 6;
    const KEY_DOWN: u16 = 1 << 7;

    unsafe extern "C" {
        #[link_name = "func_0809A00C"]
        fn initialize_new_game_player_state();
        #[link_name = "func_080E5C8C"]
        fn add_player_zoid_with_pilot(model_id: u8, pal_var: u8, pilot_id: u8) -> i32;
        #[link_name = "func_080E5FA8"]
        fn assign_zoid_to_player_team(team_slot: i32, zoid_slot: i32) -> i32;
        #[link_name = "func_080E5D6C"]
        fn add_recovery_items_to_inventory(item_id: u8, qty: u8) -> i32;
        #[link_name = "func_080E5E64"]
        fn add_player_money(amount: i32) -> i32;
        #[link_name = "func_080E9128"]
        fn initialize_player_battle_units();
        #[link_name = "func_080E94A0"]
        fn initialize_enemy_battle_units(group: u8, formation: u8);
        #[link_name = "func_080E9D88"]
        fn is_battle_unit_active(side: u32, slot: u32) -> i32;
        #[link_name = "func_080BB940"]
        fn initialize_battle_field_display();
        #[link_name = "func_08098BB4"]
        fn run_menu_script(addr: usize);
    }

    fn ewram_off(addr: u32) -> usize {
        assert!((0x0200_0000..0x0204_0000).contains(&addr));
        (addr - 0x0200_0000) as usize
    }

    fn ewram_u8(addr: u32) -> u8 {
        ewram()[ewram_off(addr)]
    }

    fn ewram_u16(addr: u32) -> u16 {
        let o = ewram_off(addr);
        let mem = ewram();
        u16::from_le_bytes([mem[o], mem[o + 1]])
    }

    fn ewram_u32(addr: u32) -> u32 {
        let o = ewram_off(addr);
        let mem = ewram();
        u32::from_le_bytes([mem[o], mem[o + 1], mem[o + 2], mem[o + 3]])
    }

    unsafe fn set_ewram_u8(addr: u32, val: u8) {
        let p = native_get_ewram() as *mut u8;
        *p.add(ewram_off(addr)) = val;
    }

    unsafe fn set_ewram_u32(addr: u32, val: u32) {
        let p = native_get_ewram() as *mut u8;
        let bytes = val.to_le_bytes();
        for (i, &b) in bytes.iter().enumerate() {
            *p.add(ewram_off(addr) + i) = b;
        }
    }

    fn tick_idle(frames: u32) {
        set_keyinput(0x03FF);
        for _ in 0..frames {
            tick();
        }
    }

    fn pulse_key(key_mask: u16, hold_frames: u32, release_frames: u32) {
        set_keyinput(0x03FFu16 & !key_mask);
        for _ in 0..hold_frames {
            tick();
        }
        set_keyinput(0x03FF);
        for _ in 0..release_frames {
            tick();
        }
    }

    fn init_at_idle() {
        let rc = unsafe { game_init_at_mode(ptr::null(), 0xFFFF_FFFF) };
        assert_eq!(rc, 0, "game_init_at_mode() failed");
        // Advance past InitializeGame()'s initial yields so RunGameStateMachine() is active at mode 0xFFFFFFFF
        tick_idle(30);
    }

    fn io_u16(offset: usize) -> u16 {
        let regs = io();
        u16::from_le_bytes([regs[offset], regs[offset + 1]])
    }

    fn has_non_uniform_pixels(rgba: &[u8]) -> bool {
        let first = &rgba[0..4];
        rgba.chunks_exact(4).any(|px| px != first)
    }

    #[test]
    fn headless_boot_intro_load_game_and_title_menu() {
        let _guard = ENGINE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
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
        pulse_key(KEY_START, 3, 42);
        render_frame_with_ram(io(), palette(), vram(), oam(), ewram(), iwram(), &mut rgba);
        if is_rom_loaded() {
            assert!(has_non_uniform_pixels(&rgba), "expected visible pixels in Title Menu");
            unsafe {
                initialize_new_game_player_state();
                let z_slot = add_player_zoid_with_pilot(1, 0, 1);
                assign_zoid_to_player_team(0, z_slot);
                initialize_player_battle_units();
                initialize_enemy_battle_units(1, 0);
                let p0 = is_battle_unit_active(0, 0);
                let e1 = is_battle_unit_active(1, 1);
                assert_eq!(p0, 1, "expected player unit 0 active after init (z_slot={z_slot})");
                assert_eq!(e1, 1, "expected enemy unit 1 active after init");

                initialize_battle_field_display();
                run_menu_script(0x080177ED);
                let dispcnt = io_u16(0x00);
                let bg1cnt = io_u16(0x0A);
                let winin = io_u16(0x48);
                let winout = io_u16(0x4A);
                eprintln!("[BattleTest] DISPCNT=0x{dispcnt:04X} BG1CNT=0x{bg1cnt:04X} WININ=0x{winin:04X} WINOUT=0x{winout:04X}");
                assert_ne!(bg1cnt, 0, "expected BG1CNT configured");
            }
        }
    }

    #[test]
    fn headless_shops_enter_and_exit_modes_5_6_7() {
        let _guard = ENGINE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        init_at_idle();
        if !is_rom_loaded() {
            return;
        }
        unsafe {
            initialize_new_game_player_state();
            add_player_money(10_000);
        }

        for mode in [5u32, 6u32, 7u32] {
            unsafe {
                set_ewram_u8(0x0203_2B98, 0); // shop_id = 0
                set_ewram_u8(0x0203_0664, 2); // simulate event lock active
                set_ewram_u32(0x0202_1690, mode);
            }
            tick_idle(25);
            assert_eq!(game_mode(), mode, "expected to remain in shop mode {mode}");
            let dc = dispcnt();
            let winin = io_u16(0x48);
            let winout = io_u16(0x4A);
            assert_ne!(dc, 0, "expected non-zero DISPCNT in shop mode {mode}");
            // Verify window/BG layers are sane (at least one BG enabled)
            assert_ne!(dc & 0x0F00, 0, "expected BG layer enabled in shop mode {mode} (DISPCNT=0x{dc:04X})");
            let _ = (winin, winout);

            // Exit shop via B button
            for _ in 0..4 {
                if game_mode() != mode {
                    break;
                }
                pulse_key(KEY_B, 2, 10);
            }
            for _ in 0..40 {
                if game_mode() == 3 && ewram_u8(0x0203_0664) == 1 {
                    break;
                }
                tick_idle(1);
            }
            assert_eq!(game_mode(), 3, "expected shop mode {mode} to exit to field mode 3");
            assert_eq!(
                ewram_u8(0x0203_0664),
                1,
                "expected 0x02030664 unlocked to 1 on exiting shop mode {mode}"
            );
        }
    }

    #[test]
    fn headless_battle_enter_start_step_and_exit() {
        let _guard = ENGINE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        init_at_idle();
        if !is_rom_loaded() {
            return;
        }
        unsafe {
            initialize_new_game_player_state();
            let z_slot = add_player_zoid_with_pilot(1, 0, 1);
            assign_zoid_to_player_team(0, z_slot);
        }

        // Step 1: Enter battle cutscene preview (EventEnterBattle -> phase 0xFF00 -> 0xFF20)
        unsafe {
            set_ewram_u8(0x0203_0664, 1);
            // gBattleSetup at D_02032E5C? Use gBattleSetup symbol via EWRAM or setup directly:
            // Set battle_phase = 0xFF00 and game_mode = 9
            set_ewram_u32(0x0203_0558, 0xFF00);
            set_ewram_u32(0x0202_1690, 9);
        }
        tick_idle(5);
        assert_eq!(game_mode(), 9, "expected game_mode == 9 in battle");
        assert_eq!(ewram_u32(0x0203_0558), 0xFF20, "expected RunBattle 0xFF00 -> 0xFF20");
        assert_ne!(dispcnt(), 0, "expected non-zero DISPCNT in battle 0xFF20");

        // Step 2: Start battle (EventStartBattle -> 0x02030664 = 2, phase = 0x0000 -> 0x2010)
        unsafe {
            set_ewram_u8(0x0203_0664, 2);
            set_ewram_u32(0x0203_0558, 0x0000);
        }
        for _ in 0..90 {
            if ewram_u32(0x0203_0558) == 0x2010 {
                break;
            }
            tick_idle(1);
        }
        assert_eq!(
            ewram_u32(0x0203_0558),
            0x2010,
            "expected RunBattle to reach player turn 0x2010"
        );

        let dc = dispcnt();
        let bg1cnt = io_u16(0x0A);
        assert_ne!(dc & 0x0200, 0, "expected BG1 enabled in DISPCNT (0x{dc:04X})");
        assert_ne!(bg1cnt, 0, "expected BG1CNT configured for battle text box");

        // Verify non-zero unit HP for at least one player unit and enemy unit
        let player_max_hp = (0..6u32)
            .map(|s| ewram_u16(0x0203_4B4C + s * 0x270 + 6))
            .max()
            .unwrap_or(0);
        let enemy_max_hp = (0..6u32)
            .map(|s| ewram_u16(0x0203_4B4C + 0x1380 + s * 0x270 + 6))
            .max()
            .unwrap_or(0);
        assert!(player_max_hp > 0, "expected at least one player unit HP > 0 (got {player_max_hp})");
        assert!(enemy_max_hp > 0, "expected at least one enemy unit HP > 0 (got {enemy_max_hp})");

        // Step 2b: Exercise interactive battle menu navigation (Down -> Up)
        pulse_key(KEY_DOWN, 2, 4);
        pulse_key(KEY_UP, 2, 4);

        // Step 3: Clean exit via B escape
        for _ in 0..5 {
            if game_mode() != 9 {
                break;
            }
            pulse_key(KEY_B, 2, 10);
        }
        for _ in 0..40 {
            if game_mode() == 3 && ewram_u8(0x0203_0664) == 1 {
                break;
            }
            tick_idle(1);
        }
        assert_eq!(game_mode(), 3, "expected RunBattle to exit cleanly to field mode 3");
        assert_eq!(
            ewram_u8(0x0203_0664),
            1,
            "expected 0x02030664 unlocked to 1 on battle exit"
        );
        assert_eq!(
            ewram_u32(0x0203_2E90),
            0,
            "expected battle sprite slot 1 (0x02032E90 / FIELD_METATILE_TILES_RAM) cleared on battle exit"
        );

        // Step 4: Post-battle RunField round-trip (must not crash on stale field metatile pointers)
        tick_idle(30);
        assert_eq!(game_mode(), 3, "expected RunField to remain stable for 30 frames after battle");
        let field_dc = dispcnt();
        assert_eq!(
            field_dc & 0x6000,
            0,
            "expected WIN0|WIN1 disabled on field so BG3 text boxes are visible (DISPCNT=0x{field_dc:04X})"
        );
    }

    #[test]
    fn headless_pause_menu_submenus_and_chest_opcode_0x70() {
        let _guard = ENGINE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        init_at_idle();
        if !is_rom_loaded() {
            return;
        }
        unsafe {
            initialize_new_game_player_state();
            let z_slot = add_player_zoid_with_pilot(1, 0, 1);
            assign_zoid_to_player_team(0, z_slot);
            add_recovery_items_to_inventory(1, 2);
            set_ewram_u32(0x0202_1690, 4); // GAME_MODE_PAUSE_MENU
        }
        tick_idle(25);
        assert_eq!(game_mode(), 4, "expected Pause Menu mode 4");
        assert_ne!(dispcnt(), 0, "expected non-zero DISPCNT in Pause Menu");

        // Enter Status submenu (index 0) with A, then back out with B
        pulse_key(KEY_A, 2, 15);
        pulse_key(KEY_B, 2, 15);
        assert_eq!(game_mode(), 4, "expected still in Pause Menu after Status submenu");

        // Move down to Items submenu (index 1), enter with A, then back out with B
        pulse_key(KEY_DOWN, 2, 8);
        pulse_key(KEY_A, 2, 15);
        pulse_key(KEY_B, 2, 15);
        assert_eq!(game_mode(), 4, "expected still in Pause Menu after Items submenu");

        // Exit Pause Menu with B -> field mode 3
        for _ in 0..4 {
            if game_mode() == 3 {
                break;
            }
            pulse_key(KEY_B, 2, 15);
        }
        assert_eq!(game_mode(), 3, "expected Pause Menu to exit to field mode 3");

        // Exercise Chest opcode 0x70 (EVENT_ADD_PLAYER_EQUIPMENT) via RunEventScripts in field mode 3
        let eq1_addr = 0x0202_8218 + 1; // gPlayerStateBytes (0x020218E4) + 0x6934 + eq_id(1)
        let before_qty = ewram_u8(eq1_addr);
        unsafe {
            // Place [0x70, 0x01, 0x00, 0x00] at unused EWRAM 0x0203F000 and point script slot 0 to it
            set_ewram_u32(0x0203_F000, 0x0000_0170);
            set_ewram_u32(0x0203_14C4, 0x0203_F000);
        }
        tick_idle(5);
        // Dismiss chest text prompt with A
        for _ in 0..5 {
            if ewram_u8(eq1_addr) > before_qty && ewram_u32(0x0203_14C4) == 0 {
                break;
            }
            pulse_key(KEY_A, 2, 10);
        }
        assert_eq!(
            ewram_u8(eq1_addr),
            before_qty + 1,
            "expected Chest opcode 0x70 to add 1x equipment ID 1"
        );
    }

    #[test]
    fn dma_channels_immediate_hblank_and_reload() {
        let _guard = ENGINE_LOCK.lock().unwrap();
        unsafe {
            extern "C" {
                fn native_dma_exec_ptr(reg_base: usize);
                fn native_dma_on_hblank();
                fn native_dma_on_vblank();
            }

            assert_eq!(game_init_at_mode(ptr::null(), 0), 0);

            // 1. Immediate 32-bit transfer on DMA1 (0x040000BC)
            let src = 0x0203_E000u32;
            let dst = 0x0203_E100u32;
            for i in 0..4u32 {
                set_ewram_u32(src + i * 4, 0x1122_3300 + i);
                set_ewram_u32(dst + i * 4, 0);
            }
            let dma1 = 0x0400_00BCusize as *mut u32;
            dma1.write_volatile(src);
            dma1.add(1).write_volatile(dst);
            dma1.add(2).write_volatile(0x8400_0004); // Enable | 32-bit | immediate | 4 words
            native_dma_exec_ptr(0x0400_00BC);
            assert_eq!(dma1.add(2).read_volatile() & 0x8000_0000, 0);
            for i in 0..4u32 {
                assert_eq!(ewram_u32(dst + i * 4), 0x1122_3300 + i);
            }

            // 2. HBlank repeat + inc/reload (dst_ctrl=3) on DMA0 (0x040000B0)
            let h_src = 0x0203_E200u32;
            let h_dst = 0x0203_E300u32;
            set_ewram_u32(h_src, 0xAAAA_0001);
            set_ewram_u32(h_src + 4, 0xAAAA_0002);
            set_ewram_u32(h_src + 8, 0xBBBB_0001);
            set_ewram_u32(h_src + 12, 0xBBBB_0002);
            set_ewram_u32(h_dst, 0);
            set_ewram_u32(h_dst + 4, 0);

            let dma0 = 0x0400_00B0usize as *mut u32;
            dma0.write_volatile(h_src);
            dma0.add(1).write_volatile(h_dst);
            dma0.add(2).write_volatile(0xA660_0002); // Enable | HBlank | 32-bit | Repeat | Dst=IncReload | 2 words
            native_dma_exec_ptr(0x0400_00B0);
            // Armed, not yet transferred
            assert_eq!(ewram_u32(h_dst), 0);
            assert_ne!(dma0.add(2).read_volatile() & 0x8000_0000, 0);

            native_dma_on_hblank();
            assert_eq!(ewram_u32(h_dst), 0xAAAA_0001);
            assert_eq!(ewram_u32(h_dst + 4), 0xAAAA_0002);

            // Second HBlank: SAD advances, DAD reloads to h_dst
            native_dma_on_hblank();
            assert_eq!(ewram_u32(h_dst), 0xBBBB_0001);
            assert_eq!(ewram_u32(h_dst + 4), 0xBBBB_0002);

            // Disarm DMA0
            dma0.add(2).write_volatile(0);
            native_dma_exec_ptr(0x0400_00B0);

            // 3. VBlank one-shot on DMA2 (0x040000C8)
            let v_src = 0x0203_E400u32;
            let v_dst = 0x0203_E500u32;
            set_ewram_u32(v_src, 0xDEAD_BEEF);
            set_ewram_u32(v_dst, 0);
            let dma2 = 0x0400_00C8usize as *mut u32;
            dma2.write_volatile(v_src);
            dma2.add(1).write_volatile(v_dst);
            dma2.add(2).write_volatile(0x9400_0001); // Enable | VBlank | 32-bit | 1 word
            native_dma_exec_ptr(0x0400_00C8);
            assert_eq!(ewram_u32(v_dst), 0);
            native_dma_on_vblank();
            assert_eq!(ewram_u32(v_dst), 0xDEAD_BEEF);
            assert_eq!(dma2.add(2).read_volatile() & 0x8000_0000, 0);
        }
    }

    #[test]
    fn unresolved_callback_is_reported() {
        let _guard = ENGINE_LOCK.lock().unwrap();
        unsafe {
            extern "C" {
                #[link_name = "func_080ECD5C"]
                fn call_function_r0(fn_addr: usize) -> i32;
                fn native_get_unresolved_callback_count() -> u32;
                fn native_reset_unresolved_callback_count();
                fn native_set_strict_callbacks(enabled: c_int);
                fn native_is_strict_callbacks() -> c_int;
                #[link_name = "func_0809256C"]
                fn init_scanline_events();
                #[link_name = "func_080925A4"]
                fn insert_scanline_event(event_addr: usize);
                #[link_name = "func_08092D8C"]
                fn start_task(slot: u8, function: usize);
                #[link_name = "func_080928CC"]
                fn queue_deferred_callback(callback: i32, argument: i32) -> usize;
            }

            assert_eq!(game_init_at_mode(ptr::null(), 0), 0);
            assert_eq!(
                native_is_strict_callbacks(),
                1,
                "expected ZOIDS_STRICT_CALLBACKS=1 by default in tests"
            );
            native_reset_unresolved_callback_count();

            // Sentinel 0 and known IWRAM RNG 0x03000931 must succeed even in strict mode.
            assert_eq!(call_function_r0(0), 0);
            let _ = call_function_r0(0x0300_0931);
            assert_eq!(native_get_unresolved_callback_count(), 0);

            // Disable abort temporarily to verify counting on unresolved & out-of-range args.
            native_set_strict_callbacks(0);
            assert_eq!(call_function_r0(0x08DE_AD01), 0);
            assert_eq!(call_function_r0(0x0300_7771), 0);
            assert_eq!(native_get_unresolved_callback_count(), 2);

            // Insertion-time validation in InsertScanlineEvent, StartTask, and QueueDeferredCallback
            init_scanline_events();
            insert_scanline_event(0x0000_1234); // out of GBA range
            start_task(1, 0x2800_0000); // out of GBA range
            assert_eq!(queue_deferred_callback(0x0000_5678u32 as i32, 0), usize::MAX);
            assert_eq!(native_get_unresolved_callback_count(), 5);

            native_set_strict_callbacks(-1);
            native_reset_unresolved_callback_count();
        }
    }

    #[test]
    fn scanline_events_and_hblank_callbacks_dispatch() {
        let _guard = ENGINE_LOCK.lock().unwrap();
        unsafe {
            extern "C" {
                fn native_run_frame_scanlines();
                fn native_get_unresolved_callback_count() -> u32;
                fn native_reset_unresolved_callback_count();
                #[link_name = "func_08094290"]
                fn set_hblank_callback(index: u8, callback: i32);
                #[link_name = "func_080942E0"]
                fn clear_hblank_callback(index: i32);
                #[link_name = "func_0809256C"]
                fn init_scanline_events();
                #[link_name = "func_080925A4"]
                fn insert_scanline_event(event_addr: usize);
                #[link_name = "func_08092348"]
                fn arm_scanline_events();
            }

            assert_eq!(game_init_at_mode(ptr::null(), 0), 0);
            native_reset_unresolved_callback_count();

            // Enable IME
            (0x0400_0208usize as *mut u16).write_volatile(1);

            // Set up EWRAM scanline window table (page 0) for IWRAM HBlank callback 0x03005F14
            (0x0300_5F12usize as *mut u8).write_volatile(0);
            for line in 0..160u32 {
                let win0h = if line < 80 { 0x0078u16 } else { 0x78F0u16 };
                set_ewram_u32(0x0200_0000 + line * 8, (win0h as u32) | (0x0000u32 << 16));
                set_ewram_u32(0x0200_0000 + line * 8 + 4, 0x00A0);
            }
            (0x0400_0040usize as *mut u16).write_volatile(0x0078);
            set_hblank_callback(0, 0x0300_5F14u32 as i32);

            // Register real ROM scanline event HideFieldBg3AtHBlank (0x0809EA8D) at scanline 80
            set_ewram_u8(0x0203_24B9, 1); // gFieldBg3ScanlineHideRequested = 1
            (0x0400_000Eusize as *mut u16).write_volatile(0x1234); // BG3CNT before line 80
            init_scanline_events();
            set_ewram_u32(0x0203_F100, 80); // scanline = 80
            set_ewram_u32(0x0203_F104, 0x0809_EA8Du32);
            set_ewram_u32(0x0203_F108, 0xFFFF_FFFF);
            set_ewram_u32(0x0203_F10C, 0xFFFF_FFFF);
            insert_scanline_event(0x0203_F100);
            arm_scanline_events();

            native_run_frame_scanlines();

            assert_eq!(native_get_unresolved_callback_count(), 0);
            let sl = scanline_states().expect("expected scanline states to be populated");
            // Line 10 has WIN0H = 0x0078; line 90 has WIN0H = 0x78F0 (written by 0x03005F14 at HBlank)
            assert_eq!(u16::from_le_bytes([sl[10].io[0x40], sl[10].io[0x41]]), 0x0078);
            assert_eq!(u16::from_le_bytes([sl[90].io[0x40], sl[90].io[0x41]]), 0x78F0);
            // Line 80 still has BG3CNT = 0x1234; line 81 has BG3CNT = 0x0300 (written by HideFieldBg3AtHBlank at line 80 HBlank)
            assert_eq!(u16::from_le_bytes([sl[80].io[0x0E], sl[80].io[0x0F]]), 0x1234);
            assert_eq!(u16::from_le_bytes([sl[81].io[0x0E], sl[81].io[0x0F]]), 0x0300);

            clear_hblank_callback(0);
        }
    }

    #[test]
    fn headless_field_change_map_to_overworld() {
        let _guard = ENGINE_LOCK.lock().unwrap();
        unsafe {
            extern "C" {
                #[link_name = "func_0809E204"]
                fn request_field_map_change(map_id: i16, x: i32, y: i32, kind: u8);
            }

            assert_eq!(game_init_at_mode(ptr::null(), 3), 0);
            initialize_new_game_player_state();
            let z_slot = add_player_zoid_with_pilot(1, 0, 1);
            assign_zoid_to_player_team(0, z_slot);

            // First load town (map_id = 1), then leave town to overworld (map_id = 0) via EVENT_CHANGE_MAP (0x42)
            request_field_map_change(1, 0x10 << 11, 0x10 << 11, 0);
            tick_idle(30);
            assert_eq!(ewram_u16(0x0202_ECF4), 1, "expected map_id == 1 (town)");

            // Transition to overworld (map_id = 0) via EVENT_CHANGE_MAP (0x42)
            set_ewram_u32(0x0203_F200, 0x2020_0042);
            set_ewram_u32(0x0203_14C4, 0x0203_F200);
            tick_idle(60);
            assert_eq!(game_mode(), 3, "expected to remain in field mode 3 on overworld");
            assert_eq!(ewram_u16(0x0202_ECF4), 0, "expected map_id == 0 (overworld)");

            // Also verify InitializeFieldBg3ScanlineEvent (0x0809EAE0) inserts 0x020314A4 cleanly
            extern "C" {
                #[link_name = "func_0809EAE0"]
                fn initialize_field_bg3_scanline_event();
                fn native_get_unresolved_callback_count() -> u32;
                fn native_reset_unresolved_callback_count();
            }
            native_reset_unresolved_callback_count();
            initialize_field_bg3_scanline_event();
            set_ewram_u8(0x0203_24B9, 1); // gFieldBg3ScanlineHideRequested = 1
            (0x0400_0208usize as *mut u16).write_volatile(1); // IME = 1
            tick_idle(2);
            assert_eq!(
                native_get_unresolved_callback_count(),
                0,
                "expected InitializeFieldBg3ScanlineEvent to dispatch HideFieldBg3AtHBlank cleanly"
            );
        }
    }
}
