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

        // Step 2: Start battle (EventStartBattle -> link state 2, phase 0). The real RunBattle announces
        // the enemy troop (needs A presses) and then shows the real main menu at phase 0x50.
        unsafe {
            set_ewram_u8(0x0203_0664, 2);
            set_ewram_u32(0x0203_0558, 0x0000);
        }
        for _ in 0..120 {
            if ewram_u32(0x0203_0558) == 0x50 {
                break;
            }
            pulse_key(KEY_A, 2, 6);
        }
        assert_eq!(
            ewram_u32(0x0203_0558),
            0x50,
            "expected RunBattle to reach the main battle menu (phase 0x50)"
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

        // Step 3: Clean exit. RunBattle sits inside the main menu; switching the game mode to the
        // field and dismissing the menu makes it leave the loop and run its exit cleanup.
        unsafe {
            set_ewram_u32(0x0202_1690, 3);
        }
        for _ in 0..5 {
            pulse_key(KEY_A, 2, 10);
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
    fn headless_battle_attacks_play_in_the_battle_scene() {
        let _guard = ENGINE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        init_at_idle();
        if !is_rom_loaded() {
            return;
        }
        unsafe {
            initialize_new_game_player_state();
            let z_slot = add_player_zoid_with_pilot(1, 0, 1);
            assign_zoid_to_player_team(0, z_slot);
            set_ewram_u8(0x0203_0664, 1);
            set_ewram_u32(0x0203_0558, 0xFF00);
            set_ewram_u32(0x0202_1690, 9);
        }
        tick_idle(5);
        unsafe {
            set_ewram_u8(0x0203_0664, 2);
            set_ewram_u32(0x0203_0558, 0);
        }
        // total HP of one side's six units; side records are eight units apart
        let side_hp = |first: u32| (first..first + 6).map(|s| u32::from(ewram_u16(0x0203_4B4C + s * 0x270 + 6))).sum::<u32>();

        // Pressing A starts the battle, picks the first weapon and target, and lets the enemy act.
        let mut start = None;
        let (mut scenes, mut returns, mut was_in_scene) = (0, 0, false);
        let mut done = false;
        for _ in 0..600 {
            pulse_key(KEY_A, 2, 14);
            let in_scene = game_mode() == 10;
            scenes += u32::from(in_scene && !was_in_scene);
            returns += u32::from(!in_scene && was_in_scene && game_mode() == 9);
            was_in_scene = in_scene;
            let now = (side_hp(0), side_hp(8));
            if now.0 != 0 && now.1 != 0 {
                let before = *start.get_or_insert(now);
                done = now.0 < before.0 && now.1 < before.1 && returns >= 2;
            }
            if done {
                break;
            }
        }
        assert!(done, "expected attacks both ways: {scenes} scenes, {returns} returns, started at {start:?}, now {:?}",
                (side_hp(0), side_hp(8)));
    }

    /// Starts a battle and presses A until the battle is left, with the six units from
    /// `first_unit` kept at no more than `hp` once the first attack is under way.
    /// Returns the phases passed through and the final game mode.
    fn play_battle_until_it_ends(first_unit: u32, hp: u16) -> (Vec<u32>, u32) {
        unsafe {
            initialize_new_game_player_state();
            let z_slot = add_player_zoid_with_pilot(1, 0, 1);
            assign_zoid_to_player_team(0, z_slot);
            set_ewram_u8(0x0203_0664, 1);
            set_ewram_u32(0x0203_0558, 0xFF00);
            set_ewram_u32(0x0202_1690, 9);
        }
        tick_idle(5);
        unsafe {
            set_ewram_u8(0x0203_0664, 2);
            set_ewram_u32(0x0203_0558, 0);
        }
        let mut phases = Vec::new();
        let mut attacked = false;
        for _ in 0..1500 {
            pulse_key(KEY_A, 2, 14);
            attacked |= game_mode() == 10;
            for unit in (first_unit..first_unit + 6).filter(|_| attacked) {
                let address = 0x0203_4B4C + unit * 0x270 + 6;
                if ewram_u16(address) > hp {
                    unsafe { set_ewram_u8(address, hp as u8); set_ewram_u8(address + 1, 0) };
                }
            }
            let phase = ewram_u32(0x0203_0558);
            if phases.last() != Some(&phase) {
                phases.push(phase);
            }
            if game_mode() != 9 && game_mode() != 10 {
                break;
            }
        }
        (phases, game_mode())
    }

    #[test]
    fn headless_battle_ends_in_victory_when_the_enemy_is_destroyed() {
        let _guard = ENGINE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        init_at_idle();
        if !is_rom_loaded() {
            return;
        }
        let (phases, mode) = play_battle_until_it_ends(8, 0);
        assert!(phases.contains(&0x7000) && mode != 9 && mode != 10, "mode {mode}, phases {phases:x?}");
    }

    #[test]
    fn headless_battle_ends_in_defeat_when_the_team_is_destroyed() {
        let _guard = ENGINE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        init_at_idle();
        if !is_rom_loaded() {
            return;
        }
        let (phases, mode) = play_battle_until_it_ends(0, 1);
        assert!(phases.contains(&0x6000) && mode != 9 && mode != 10, "mode {mode}, phases {phases:x?}");
    }

    /// Starts a battle, picks `command` from the deck command list through the game's
    /// own menus and plays on until the units start taking turns. Three units fight,
    /// in battle slots 0, 1 and 3; `models` turns some of them into other Zoids
    /// first. Returns the phases passed through.
    fn play_deck_command(command: u8, models: &[(u32, u8)]) -> Vec<u32> {
        init_at_idle();
        unsafe {
            initialize_new_game_player_state();
            let stored = add_player_zoid_with_pilot(1, 0, 1);
            for slot in [0, 1, 3] {
                assign_zoid_to_player_team(slot, stored);
            }
            set_ewram_u8(0x0203_0664, 1);
            set_ewram_u32(0x0203_0558, 0xFF00);
            set_ewram_u32(0x0202_1690, 9);
        }
        tick_idle(5);
        unsafe {
            set_ewram_u8(0x0203_0664, 2);
            set_ewram_u32(0x0203_0558, 0);
        }
        let mut phases = Vec::new();
        let mut chosen = false;
        for _ in 0..900 {
            let phase = ewram_u32(0x0203_0558);
            if phases.last() != Some(&phase) {
                phases.push(phase);
            }
            if chosen && phase >= 0x2000 && game_mode() == 9 {
                break;
            }
            if !chosen && phase == 0x1030 {
                unsafe {
                    for i in 0..10 {
                        set_ewram_u8(0x0203_4B4C + 0x27B4 + i, if i == 0 { command } else { 0 });
                    }
                    // the first pilot knows every strategy
                    for (i, ability) in [17u8, 18, 19].into_iter().enumerate() {
                        set_ewram_u8(0x0203_4B4C + 120 + i as u32, ability);
                    }
                }
                unsafe {
                    for &(slot, model) in models {
                        set_ewram_u8(0x0203_4B4C + slot * 0x270, model);
                    }
                }
                tick_idle(20);
                pulse_key(KEY_DOWN, 2, 14);
                chosen = true;
            }
            pulse_key(KEY_A, 2, 14);
        }
        phases
    }

    #[test]
    fn headless_deck_commands_play_through_the_battle() {
        let _guard = ENGINE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        init_at_idle();
        if !is_rom_loaded() {
            return;
        }
        // (command, changed models, the phase that follows it)
        let cases: [(u8, &[(u32, u8)], u32); 4] = [
            (1, &[], 0x13F0),                            // an instant effect
            (24, &[], 0x1310),                           // Covering Fire attacks
            (38, &[], 0x1330),                           // Juno's Prayer plays a scene
            (45, &[(0, 70), (3, 83)], 0x1350),           // Killer Dome combines
        ];
        for (command, models, follows) in cases {
            let phases = play_deck_command(command, models);
            eprintln!("command {command}: {phases:x?} mode {}", game_mode());
            assert!(phases.contains(&0x1100) && phases.iter().any(|&p| p == follows || follows == 0x13F0 && p >= 0x1400)
                        && phases.last().is_some_and(|&p| p >= 0x2000),
                    "command {command}: phases {phases:x?}, mode {}", game_mode());
        }
    }

    /// The host runs the screens that used to be missing, and each one hands on
    /// to the next mode by itself.
    #[test]
    fn headless_form_change_and_ending_screens_run_to_the_next_mode() {
        let _guard = ENGINE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        init_at_idle();
        if !is_rom_loaded() {
            return;
        }
        // waits for the mode to change from `mode`, pressing `key` meanwhile
        let leaves = |mode: u32, key: u16| {
            for frame in 0..20_000 {
                if game_mode() != mode {
                    return Some(frame);
                }
                if key != 0 {
                    pulse_key(key, 2, 14);
                } else {
                    tick_idle(1);
                }
            }
            None
        };

        // a battle at its main menu, then a form change for its first unit
        unsafe {
            initialize_new_game_player_state();
            let stored = add_player_zoid_with_pilot(1, 0, 1);
            assign_zoid_to_player_team(0, stored);
            set_ewram_u8(0x0203_0664, 1);
            set_ewram_u32(0x0203_0558, 0xFF00);
            set_ewram_u32(0x0202_1690, 9);
        }
        tick_idle(5);
        unsafe {
            set_ewram_u8(0x0203_0664, 2);
            set_ewram_u32(0x0203_0558, 0);
        }
        for _ in 0..120 {
            if ewram_u32(0x0203_0558) == 0x50 {
                break;
            }
            pulse_key(KEY_A, 2, 6);
        }
        unsafe {
            set_ewram_u8(0x0203_4B4C + 0x27A4, 0);
            set_ewram_u8(0x0203_4B4C + 0x27A5, 0);
            set_ewram_u8(0x0203_4B4C + 0x270E, 27);
            set_ewram_u32(0x0202_1690, 11);
        }
        // the menu notices the change once it is closed
        pulse_key(KEY_A, 2, 30);
        assert_eq!(game_mode(), 11);
        let frames = leaves(11, 0);
        assert_eq!(game_mode(), 9, "the form change should return to the battle by itself ({frames:?})");
        // no button was pressed to skip, so the background task only ends the scene
        // after the closing flash, which follows the whole animation
        assert_eq!(ewram_u8(0x0203_3FCC), 1, "after {frames:?} frames");
        eprintln!("form change: {frames:?} frames");

        // each ending screen leaves a mark: the credits seen, the clear data saved
        for (mode, next, key, mark) in [(19u32, 0u32, 0u16, 0x0202_1694u32), (18, 0xFFFF_FFFF, KEY_A, 0x0202_1699)] {
            init_at_idle();
            unsafe {
                initialize_new_game_player_state();
                set_ewram_u8(mark, 0);
                set_ewram_u32(0x0202_1690, mode);
            }
            for _ in 0..200 {
                if game_mode() == mode {
                    break;
                }
                pulse_key(KEY_B, 2, 10);
            }
            let frames = leaves(mode, key);
            assert_eq!(game_mode(), next, "mode {mode} after {frames:?} frames");
            assert_eq!(ewram_u8(mark), 1, "mode {mode} after {frames:?} frames");
            eprintln!("mode {mode}: {frames:?} frames");
        }
    }

    /// Left alone, the title screen plays a battle demo and comes back, and START
    /// cuts the demo short.
    #[test]
    fn headless_title_screen_plays_its_demo() {
        let _guard = ENGINE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        init(None).expect("game_init() failed");
        if !is_rom_loaded() {
            return;
        }
        // waits for `done`, and says whether a unit's camouflage was drawn on the way
        let run_until = |what: &str, done: &dyn Fn() -> bool| {
            let mut camouflaged = false;
            for _ in 0..20_000 {
                if done() {
                    return camouflaged;
                }
                tick_idle(1);
                // the effect is on and its VBlank code has started the window
                camouflaged |= iwram()[0x74] & 4 != 0 && ewram_u8(0x0203_4862) == 0;
            }
            panic!("never {what}: mode {}", game_mode());
        };
        run_until("reached the title", &|| game_mode() == 1);
        run_until("started the demo", &|| game_mode() == 10);
        let camouflaged = run_until("finished the demo", &|| game_mode() == 1);
        assert!(camouflaged, "the demo's camouflaged Zoid was never drawn as one");

        run_until("started a second demo", &|| game_mode() == 10);
        tick_idle(600);
        assert_eq!(game_mode(), 10);
        pulse_key(KEY_START, 3, 90); // the screen fades before the title returns
        assert_eq!(game_mode(), 1, "START should return to the title");
        assert_eq!(ewram_u8(0x0203_0664), 0, "the demo's script should have stopped");
        // and the title works afterwards: its menu opens
        tick_idle(700);
        pulse_key(KEY_START, 3, 60);
        pulse_key(KEY_START, 3, 60);
        assert_eq!(game_mode(), 1);
        assert_ne!(ewram_u32(0x0202_16A4), 0, "no menu");
    }

    #[test]
    fn headless_battle_shows_unit_status_on_l_and_r() {
        let _guard = ENGINE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        init_at_idle();
        if !is_rom_loaded() {
            return;
        }
        unsafe {
            initialize_new_game_player_state();
            let z_slot = add_player_zoid_with_pilot(1, 0, 1);
            assign_zoid_to_player_team(0, z_slot);
            set_ewram_u8(0x0203_0664, 1);
            set_ewram_u32(0x0203_0558, 0xFF00);
            set_ewram_u32(0x0202_1690, 9);
        }
        tick_idle(5);
        unsafe {
            set_ewram_u8(0x0203_0664, 2);
            set_ewram_u32(0x0203_0558, 0);
        }
        for _ in 0..200 {
            if ewram_u32(0x0203_0558) == 0x1030 {
                break;
            }
            pulse_key(KEY_A, 2, 6);
        }
        assert_eq!(ewram_u32(0x0203_0558), 0x1030, "expected the round command menu");
        tick_idle(30);
        // the status screen moves the camera's centre, and puts it back on closing
        let center_x = || unsafe { std::ptr::read_volatile(0x0300_33D8 as *const u32) };
        for (key, name) in [(1u16 << 8, "R"), (1 << 9, "L")] {
            pulse_key(key, 3, 40);
            assert_eq!(center_x(), 180, "{name} opens the status screen");
            pulse_key(KEY_B, 3, 60);
            assert_eq!(center_x(), 120, "B closes it after {name}");
            assert_eq!(ewram_u32(0x0203_0558), 0x1030, "back at the round menu after {name}");
        }
    }

    #[test]
    fn headless_battle_command_list_loads_its_button_hints() {
        let _guard = ENGINE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        init_at_idle();
        if !is_rom_loaded() {
            return;
        }
        unsafe {
            initialize_new_game_player_state();
            let z_slot = add_player_zoid_with_pilot(1, 0, 1);
            assign_zoid_to_player_team(0, z_slot);
            set_ewram_u8(0x0203_0664, 1);
            set_ewram_u32(0x0203_0558, 0xFF00);
            set_ewram_u32(0x0202_1690, 9);
        }
        tick_idle(5);
        unsafe {
            set_ewram_u8(0x0203_0664, 2);
            set_ewram_u32(0x0203_0558, 0);
        }
        // through the opening menus to the round's "Start a Combat / Commands" choice
        for _ in 0..200 {
            if ewram_u32(0x0203_0558) == 0x1030 {
                break;
            }
            pulse_key(KEY_A, 2, 6);
        }
        assert_eq!(ewram_u32(0x0203_0558), 0x1030, "expected the round command menu");
        tick_idle(30);

        // The two button hint sprites at the bottom right use these tiles. Leave junk there,
        // as a pilot portrait would, and check the command list replaces it.
        let rom = unsafe { std::slice::from_raw_parts(0x0810_6F60 as *const u8, 0x1000) };
        let hints = lz77_decompress(rom);
        let tiles = 0x0601_7B20 as *mut u8;
        unsafe { std::ptr::write_bytes(tiles, 0xA5, hints.len()) };
        pulse_key(KEY_DOWN, 2, 10);
        pulse_key(KEY_A, 2, 30);
        assert_eq!(ewram_u32(0x0203_0558), 0x1100, "expected the command list");
        assert_eq!(unsafe { std::slice::from_raw_parts(tiles, hints.len()) }, &hints[..]);
    }

    /// The GBA BIOS LZ77 format: a size header, then groups of eight literals or back references.
    fn lz77_decompress(data: &[u8]) -> Vec<u8> {
        let size = u32::from_le_bytes([data[1], data[2], data[3], 0]) as usize;
        let mut out = Vec::with_capacity(size);
        let mut at = 4;
        while out.len() < size {
            let flags = data[at];
            at += 1;
            for bit in 0..8 {
                if out.len() >= size {
                    break;
                }
                if flags & (0x80 >> bit) == 0 {
                    out.push(data[at]);
                    at += 1;
                } else {
                    let length = usize::from(data[at] >> 4) + 3;
                    let back = (usize::from(data[at] & 0xF) << 8 | usize::from(data[at + 1])) + 1;
                    at += 2;
                    for _ in 0..length {
                        out.push(out[out.len() - back]);
                    }
                }
            }
        }
        out.truncate(size);
        out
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
    fn headless_pause_menu_lists_stay_open_when_the_cursor_moves() {
        let _guard = ENGINE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        // (pause menu entry, windows of the lists reached by choosing the second row);
        // the team screen's list does not come to the front, so it is not here
        let paths: [(u32, &[u8]); 3] = [(1, &[3, 6]), (3, &[3, 8, 0]), (4, &[3, 6])];
        for (entry, lists) in paths {
            init_at_idle();
            if !is_rom_loaded() {
                return;
            }
            unsafe {
                initialize_new_game_player_state();
                for model in [1u8, 5, 11] {
                    let slot = add_player_zoid_with_pilot(model, 0, 1);
                    if model == 1 {
                        assign_zoid_to_player_team(0, slot);
                    }
                }
                add_recovery_items_to_inventory(1, 2);
                add_recovery_items_to_inventory(2, 2);
                for equipment in 1..40 {
                    set_ewram_u8(0x0202_8218 + equipment, 1); // spare equipment
                }
                set_ewram_u32(0x0202_1690, 4);
            }
            tick_idle(60);
            for _ in 0..entry {
                pulse_key(KEY_DOWN, 2, 8);
            }
            pulse_key(KEY_A, 2, 60);
            // the window in front and where its cursor is
            let front = || (ewram_u8(0x0200_A8A0 + 0x13), ewram_u8(0x0200_A8A0 + 0x16));
            for &window in lists {
                assert_eq!(front(), (window, 0), "entry {entry}");
                pulse_key(KEY_DOWN, 2, 30);
                assert_eq!(front(), (window, 1), "entry {entry}: the list stays after a move");
                pulse_key(KEY_UP, 2, 30);
                pulse_key(KEY_A, 2, 60);
                if (entry, window) == (4, 3) {
                    pulse_key(KEY_A, 2, 60); // agree to replace the pilot it has
                }
            }
        }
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

            // Insertion-time validation in StartTask (the ROM's own scanline event and deferred
            // callback routines check nothing, and the ports follow them)
            init_scanline_events();
            start_task(1, 0x2800_0000); // out of GBA range
            assert_eq!(native_get_unresolved_callback_count(), 3);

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

    /// Direct FFI tests for battle logic that is compiled from the decomp C (no shim).
    /// They poke GBA memory (fixed-address mmaps) and call the real functions by ROM alias.
    mod battle_c {
        use super::*;

        const BATTLE_STATE: u32 = 0x0203_4B4C;
        const SIDE_STRIDE: u32 = 0x1380;
        const UNIT_STRIDE: u32 = 0x270;
        const EFFECTS_OFFSET: u32 = 0xE4;
        const EFFECT_STRIDE: u32 = 12;
        const CURSOR_OFFSET: u32 = 0x266;
        const SLOT_MASK_TABLE: u32 = BATTLE_STATE + 0xA1DC;
        const STATUS_STATE_BYTE: u32 = 0x0203_055C + 2;
        const TURN_ORDER_ENTRIES: u32 = 0x0203_725F;
        const CAMERA_MODE: u32 = 0x0203_2EF9;
        const CAMERA_TARGET: u32 = 0x0203_2EFC;
        const CAMERA_SIDE: u32 = 0x0203_2F60;
        const CAMERA_UNIT: u32 = 0x0203_2F61;
        const CAMERA_DONE: u32 = 0x0203_2F62;
        const PERSPECTIVE_CAMERA: u32 = 0x0300_33C4;
        const UNIT_SPRITES: u32 = 0x0203_2E8C;
        const GAUGE_SPRITES: u32 = 0x0203_2EBC;
        const MOTION_STATES: u32 = 0x0203_2EEC;
        const WORLD_POSITIONS_ROM: u32 = 0x087A_2790;
        const AUX_PILOT_DEFAULTS_ROM: u32 = 0x087B_77BC;

        // Effect kinds (battle.h BattleEffectKind).
        const HP_RECOVERY: u16 = 1;
        const MAX_HP: u16 = 2;
        const EP_RECOVERY: u16 = 4;
        const MAX_EP: u16 = 5;
        const SPEED: u16 = 7;
        const MOBILITY: u16 = 8;
        const DEFENSE: u16 = 9;
        const ARMOR_RATE: u16 = 10;
        const HIT_RATE: u16 = 16;
        const SENSOR_OVERRIDE: u16 = 0x14;
        const ANTI_AIR: u16 = 22;
        const PILOT_INACTIVE: u16 = 24;
        const FREEZE: u16 = 25;
        const CONFUSION: u16 = 27;

        #[repr(C)]
        #[derive(Clone, Copy)]
        struct EquipmentEffectCommand {
            pad00: [u8; 2],
            flags: u16,
            attributes: u32,
            pad08: [u8; 2],
            value: i16,
            secondary_value: i16,
            duration: i16,
            ep_cost: i16,
        }

        unsafe extern "C" {
            #[link_name = "func_080BE65C"]
            fn add_battle_effect(
                side: i32, slot: i32, equipment: i32, flags: i32, condition: i32,
                source: i32, kind: i32, value: i32, duration: i32, ep_cost: i32,
            ) -> i32;
            #[link_name = "func_080BEE04"]
            fn apply_battle_equipment_effects(
                command: *const EquipmentEffectCommand, side: i32, slot: i32, equipment: i32, passive: i32,
            );
            #[link_name = "func_080C02B4"]
            fn remove_battle_unit_from_turn_order(side: u8, slot: u8);
            #[link_name = "func_080BB224"]
            fn start_battle_camera_transition(mode: u8, side: u8, unit: u8, immediate: u8);
            #[link_name = "func_080BAC54"]
            fn create_battle_unit_sprites();
            #[link_name = "func_080BAF2C"]
            fn configure_battle_unit_sprites(
                zoid: u8, palette: u8, size_class: u8, side: u8, unit: u8, x_offset: i32, z_offset: i32,
            );
            #[link_name = "func_080BB0B0"]
            fn update_battle_unit_sprite_motion();
            #[link_name = "func_08094330"]
            fn clear_sprite_pools();
        }

        // ---- raw GBA memory access (all regions are mapped at their real addresses) ----
        fn rd8(a: u32) -> u8 { unsafe { (a as usize as *const u8).read_volatile() } }
        fn rd16(a: u32) -> u16 { unsafe { (a as usize as *const u16).read_unaligned() } }
        fn rd32(a: u32) -> u32 { unsafe { (a as usize as *const u32).read_unaligned() } }
        fn rds32(a: u32) -> i32 { rd32(a) as i32 }
        fn wr8(a: u32, v: u8) { unsafe { (a as usize as *mut u8).write_volatile(v) } }
        fn wr16(a: u32, v: u16) { unsafe { (a as usize as *mut u16).write_unaligned(v) } }
        fn wr32(a: u32, v: u32) { unsafe { (a as usize as *mut u32).write_unaligned(v) } }

        fn setup() -> Option<std::sync::MutexGuard<'static, ()>> {
            let guard = ENGINE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            init_at_idle();
            if !is_rom_loaded() {
                return None;
            }
            // sound is off unless a test asks for it (songs end at once, as the old stubs did)
            unsafe extern "C" {
                fn native_test_set_silent_audio(silent: i32);
            }
            unsafe { native_test_set_silent_audio(1) };
            Some(guard)
        }

        // ---- battle unit / effect helpers ----
        fn unit_addr(side: u32, slot: u32) -> u32 { BATTLE_STATE + side * SIDE_STRIDE + slot * UNIT_STRIDE }
        fn effect_addr(side: u32, slot: u32, i: u32) -> u32 {
            unit_addr(side, slot) + EFFECTS_OFFSET + i * EFFECT_STRIDE
        }
        fn kind_flags(side: u32, slot: u32, i: u32) -> u16 { rd16(effect_addr(side, slot, i) + 4) }
        fn effect_value(side: u32, slot: u32, i: u32) -> i16 { rd16(effect_addr(side, slot, i) + 6) as i16 }
        fn effect_lifetime(side: u32, slot: u32, i: u32) -> u16 { rd16(effect_addr(side, slot, i) + 8) }
        fn effect_condition(side: u32, slot: u32, i: u32) -> u32 { rd32(effect_addr(side, slot, i)) }
        fn cursor(side: u32, slot: u32) -> u16 { rd16(unit_addr(side, slot) + CURSOR_OFFSET) }
        fn slot_mask_addr(side: u32, slot: u32) -> u32 { SLOT_MASK_TABLE + side * 0x18 + slot * 4 }

        fn reset_unit(side: u32, slot: u32) {
            for off in 0..UNIT_STRIDE {
                wr8(unit_addr(side, slot) + off, 0);
            }
            wr32(slot_mask_addr(side, slot), 0);
            wr8(STATUS_STATE_BYTE, 0);
        }

        /// Non-empty effect slots as (index, kind_flags).
        fn active_effects(side: u32, slot: u32) -> Vec<(u32, u16)> {
            (0..32)
                .map(|i| (i, kind_flags(side, slot, i)))
                .filter(|&(_, k)| k != 0)
                .collect()
        }

        #[allow(clippy::too_many_arguments)]
        fn add(
            side: i32, slot: i32, equip: i32, flags: i32, cond: i32,
            source: i32, kind: i32, value: i32, dur: i32, cost: i32,
        ) -> i32 {
            unsafe { add_battle_effect(side, slot, equip, flags, cond, source, kind, value, dur, cost) }
        }

        /// Simple add on side 0 / slot 0 with no equipment slot, flags 0.
        fn add_basic(kind: u16, value: i32) -> i32 {
            add(0, 0, -1, 0, 0, 0, kind as i32, value, 0, 0)
        }

        // =============================== AddBattleEffect ===============================

        #[test]
        fn add_battle_effect_records_all_fields() {
            let Some(_guard) = setup() else { return };
            reset_unit(0, 0);
            assert_eq!(add(0, 0, -1, 0, 0, 0, SPEED as i32, 5, 3, 0), 1);
            // Equipment slot -1 contributes 0xF00; duration is stored as the lifetime value.
            assert_eq!(kind_flags(0, 0, 0), 0x0F00 | SPEED);
            assert_eq!(effect_value(0, 0, 0), 5);
            assert_eq!(effect_lifetime(0, 0, 0), 3);
            assert_eq!(effect_condition(0, 0, 0), 0);
            assert_eq!(cursor(0, 0), 1, "allocation cursor advances once per added effect");
            assert_eq!(active_effects(0, 0).len(), 1);
        }

        #[test]
        fn add_battle_effect_equipment_slot_and_source_bits() {
            let Some(_guard) = setup() else { return };
            reset_unit(1, 3);
            assert_eq!(add(1, 3, 2, 0, 0, 1, SPEED as i32, 1, 0, 0), 1);
            assert_eq!(kind_flags(1, 3, 0), 0x0200 | 0x0080 | SPEED);
            // Another unit must be untouched.
            assert!(active_effects(0, 0).is_empty());
        }

        #[test]
        fn add_battle_effect_lifetime_classes() {
            let Some(_guard) = setup() else { return };
            // (effect_flags, kind bits added, expected lifetime value) with duration 11, ep cost 4.
            let cases: [(i32, u16, u16); 7] = [
                (0x00, 0x0000, 11),
                (0x02, 0x0000, 0),
                (0x08, 0x2000, 11),
                (0x10, 0x4000, 4),
                (0x18, 0x6000, 0),
                (0x20, 0x8000, 0),
                (0x28, 0xA000, (-4i16) as u16),
            ];
            for (flags, bits, lifetime) in cases {
                reset_unit(0, 0);
                assert_eq!(add(0, 0, 0, flags, 0, 0, SPEED as i32, 7, 11, 4), 1, "flags {flags:#x}");
                assert_eq!(kind_flags(0, 0, 0), bits | SPEED, "kind bits for flags {flags:#x}");
                assert_eq!(effect_value(0, 0, 0), 7, "value for flags {flags:#x}");
                assert_eq!(effect_lifetime(0, 0, 0), lifetime, "lifetime for flags {flags:#x}");
            }
        }

        #[test]
        fn add_battle_effect_blocked_by_slot_mask_for_class_0x18() {
            let Some(_guard) = setup() else { return };
            reset_unit(0, 0);
            wr32(slot_mask_addr(0, 0), 1 << 0); // allocation slot 0 already holds a class-0x18 effect
            assert_eq!(add(0, 0, 0, 0x18, 0, 0, SPEED as i32, 7, 0, 0), 0);
            assert!(active_effects(0, 0).is_empty());
            assert_eq!(cursor(0, 0), 0, "a rejected add must not advance the cursor");
        }

        #[test]
        fn add_battle_effect_condition_flags_only_kept_when_flag_bit0_set() {
            let Some(_guard) = setup() else { return };
            reset_unit(0, 0);
            assert_eq!(add(0, 0, 0, 0, 0x1234, 0, SPEED as i32, 1, 0, 0), 1);
            assert_eq!(effect_condition(0, 0, 0), 0);
            reset_unit(0, 0);
            assert_eq!(add(0, 0, 0, 1, 0x1234, 0, SPEED as i32, 1, 0, 0), 1);
            assert_eq!(effect_condition(0, 0, 0), 0x1234);
        }

        #[test]
        fn add_battle_effect_unique_kinds_cannot_stack() {
            let Some(_guard) = setup() else { return };
            // 0x15..=0x1C and 0x23 are unique; 0x1D and 0x14 are not in the unique set.
            for kind in [0x15u16, 0x1A, 0x1C, 0x23] {
                reset_unit(0, 0);
                assert_eq!(add_basic(kind, 1), 1, "first {kind:#x}");
                assert_eq!(add_basic(kind, 1), 0, "second {kind:#x} must be rejected");
                assert_eq!(active_effects(0, 0).len(), 1, "kind {kind:#x}");
            }
            reset_unit(0, 0);
            assert_eq!(add_basic(0x1D, 1), 1);
            assert_eq!(add_basic(0x1D, 1), 1);
            assert_eq!(active_effects(0, 0).len(), 2);
        }

        #[test]
        fn add_battle_effect_sensor_override_replaces_only_weaker() {
            let Some(_guard) = setup() else { return };
            reset_unit(0, 0);
            assert_eq!(add_basic(SENSOR_OVERRIDE, 10), 1);
            assert_eq!(add_basic(SENSOR_OVERRIDE, 5), 0, "weaker override rejected");
            assert_eq!(add_basic(SENSOR_OVERRIDE, 10), 0, "equal override rejected");
            assert_eq!(active_effects(0, 0), vec![(0, 0x0F00 | SENSOR_OVERRIDE)]);
            assert_eq!(add_basic(SENSOR_OVERRIDE, 20), 1, "stronger override replaces the old one");
            assert_eq!(kind_flags(0, 0, 0), 0, "old override slot is cleared");
            assert_eq!(active_effects(0, 0), vec![(1, 0x0F00 | SENSOR_OVERRIDE)]);
            assert_eq!(effect_value(0, 0, 1), 20);
        }

        #[test]
        fn add_battle_effect_sensor_override_doubles_in_state_0xb() {
            let Some(_guard) = setup() else { return };
            reset_unit(0, 0);
            assert_eq!(add(0, 0, -1, 1, 0x800, 0, SENSOR_OVERRIDE as i32, 10, 0, 0), 1);
            assert_eq!(effect_value(0, 0, 0), 10, "no doubling outside status state 0xB");
            reset_unit(0, 0);
            wr8(STATUS_STATE_BYTE, 0xB);
            assert_eq!(add(0, 0, -1, 1, 0x800, 0, SENSOR_OVERRIDE as i32, 10, 0, 0), 1);
            assert_eq!(effect_value(0, 0, 0), 20);
            reset_unit(0, 0);
            wr8(STATUS_STATE_BYTE, 0xB);
            assert_eq!(add(0, 0, -1, 1, 0, 0, SENSOR_OVERRIDE as i32, 10, 0, 0), 1);
            assert_eq!(effect_value(0, 0, 0), 10, "needs condition bit 0x800 as well");
            wr8(STATUS_STATE_BYTE, 0);
        }

        #[test]
        fn add_battle_effect_allocates_first_free_slot_from_cursor() {
            let Some(_guard) = setup() else { return };
            reset_unit(0, 0);
            wr16(effect_addr(0, 0, 0) + 4, 0x0F07);
            wr16(effect_addr(0, 0, 1) + 4, 0x0F08);
            assert_eq!(add_basic(DEFENSE, 3), 1);
            assert_eq!(kind_flags(0, 0, 2), 0x0F00 | DEFENSE, "skips the two occupied slots");
            assert_eq!(kind_flags(0, 0, 0), 0x0F07, "existing effects are untouched");
            assert_eq!(kind_flags(0, 0, 1), 0x0F08);
        }

        // ========================== ApplyBattleEquipmentEffects ==========================

        fn command(attributes: u32, flags: u16, value: i16, secondary: i16, duration: i16, cost: i16) -> EquipmentEffectCommand {
            EquipmentEffectCommand {
                pad00: [0; 2], flags, attributes, pad08: [0; 2],
                value, secondary_value: secondary, duration, ep_cost: cost,
            }
        }

        fn apply(cmd: &EquipmentEffectCommand, side: i32, slot: i32, equip: i32, passive: i32) {
            unsafe { apply_battle_equipment_effects(cmd, side, slot, equip, passive) }
        }

        #[test]
        fn equipment_effect_single_stat_effects_map_ids_to_kinds() {
            let Some(_guard) = setup() else { return };
            // (equipment effect id, resulting battle effect kind)
            let cases: [(u32, u16); 9] = [
                (1, DEFENSE), (3, SPEED), (4, MOBILITY), (6, 11), (7, HIT_RATE),
                (10, 6), (11, 14), (12, 17), (13, MAX_HP),
            ];
            for (id, kind) in cases {
                reset_unit(0, 0);
                apply(&command(id, 1, 9, 0, 5, 0), 0, 0, 2, 0);
                assert_eq!(
                    active_effects(0, 0),
                    vec![(0, 0x0200 | kind)],
                    "effect id {id}"
                );
                assert_eq!(effect_value(0, 0, 0), 9, "effect id {id}");
                assert_eq!(effect_lifetime(0, 0, 0), 5, "effect id {id}");
                assert_eq!(effect_condition(0, 0, 0), id, "condition flags carry the command attributes");
            }
        }

        #[test]
        fn equipment_effect_passive_flag_sets_bit_0x1000() {
            let Some(_guard) = setup() else { return };
            reset_unit(0, 0);
            apply(&command(3, 1, 4, 0, 0, 0), 0, 0, 2, 1);
            assert_eq!(active_effects(0, 0), vec![(0, 0x1000 | 0x0200 | SPEED)]);
        }

        #[test]
        fn equipment_effect_pair_ids_add_both_effects() {
            let Some(_guard) = setup() else { return };
            let cases: [(u32, u16, u16); 4] = [
                (2, DEFENSE, ARMOR_RATE),
                (5, SPEED, MOBILITY),
                (8, 11, HIT_RATE),
                (15, MAX_HP, MAX_EP),
            ];
            for (id, first, second) in cases {
                reset_unit(0, 0);
                apply(&command(id, 1, 7, -3, 2, 0), 0, 0, 1, 0);
                assert_eq!(
                    active_effects(0, 0),
                    vec![(0, 0x0100 | first), (1, 0x0100 | second)],
                    "effect id {id}"
                );
                assert_eq!(effect_value(0, 0, 0), 7, "primary value, id {id}");
                assert_eq!(effect_value(0, 0, 1), -3, "secondary value, id {id}");
            }
        }

        #[test]
        fn equipment_effect_hit_rate_penalty_negates_value() {
            let Some(_guard) = setup() else { return };
            reset_unit(0, 0);
            apply(&command(9, 1, 12, 0, 0, 0), 0, 0, 0, 0);
            assert_eq!(active_effects(0, 0), vec![(0, HIT_RATE)]);
            assert_eq!(effect_value(0, 0, 0), -12);
        }

        #[test]
        fn equipment_effect_fixed_kind_ids_ignore_passive_bit() {
            let Some(_guard) = setup() else { return };
            // (effect id, kind): sensor override, energy shield, id 21 -> extra turns.
            for (id, kind) in [(19u32, 0x14u16), (20, 0x15), (21, 0x1C)] {
                reset_unit(0, 0);
                apply(&command(id, 1, 1, 0, 0, 0), 0, 0, 2, 1);
                assert_eq!(active_effects(0, 0), vec![(0, 0x0200 | kind)], "effect id {id}");
            }
        }

        #[test]
        fn equipment_effect_unknown_id_adds_nothing() {
            let Some(_guard) = setup() else { return };
            reset_unit(0, 0);
            apply(&command(99, 1, 1, 0, 0, 0), 0, 0, 0, 0);
            apply(&command(0, 1, 1, 0, 0, 0), 0, 0, 0, 0);
            assert!(active_effects(0, 0).is_empty());
        }

        #[test]
        fn equipment_effect_anti_air_flag_adds_extra_effect() {
            let Some(_guard) = setup() else { return };
            reset_unit(0, 0);
            apply(&command(0x1000 | 3, 1, 6, 0, 0, 0), 0, 0, 0, 0);
            assert_eq!(active_effects(0, 0), vec![(0, SPEED), (1, ANTI_AIR)]);
            assert_eq!(effect_value(0, 0, 1), 6);
        }

        #[test]
        fn equipment_effect_hp_recovery_heals_and_clamps() {
            let Some(_guard) = setup() else { return };
            let unit = unit_addr(0, 0);
            reset_unit(0, 0);
            wr16(unit + 6, 10); // hp
            wr16(unit + 0x3A, 50); // max_hp
            apply(&command(16, 1, 15, 0, 0, 0), 0, 0, 0, 0);
            assert_eq!(rd16(unit + 6), 25);
            apply(&command(16, 1, 100, 0, 0, 0), 0, 0, 0, 0);
            assert_eq!(rd16(unit + 6), 50, "clamped to max_hp");
            assert!(active_effects(0, 0).is_empty(), "instant heal adds no persistent effect");
            // Flag bit 1 turns the heal into a (regen-style) persistent effect instead.
            wr16(unit + 6, 10);
            apply(&command(16, 3, 15, 0, 0, 0), 0, 0, 0, 0);
            assert_eq!(rd16(unit + 6), 10);
            assert_eq!(active_effects(0, 0).len(), 1);
            assert_eq!(kind_flags(0, 0, 0) & 0x7F, HP_RECOVERY);
        }

        #[test]
        fn equipment_effect_ep_recovery_restores_and_clamps() {
            let Some(_guard) = setup() else { return };
            let unit = unit_addr(0, 0);
            reset_unit(0, 0);
            wr16(unit + 8, 5); // ep
            wr16(unit + 0x3E, 20); // max_ep
            apply(&command(17, 1, 9, 0, 0, 0), 0, 0, 0, 0);
            assert_eq!(rd16(unit + 8), 14);
            apply(&command(17, 1, 50, 0, 0, 0), 0, 0, 0, 0);
            assert_eq!(rd16(unit + 8), 20);
            assert!(active_effects(0, 0).is_empty());
            wr16(unit + 8, 5);
            apply(&command(17, 3, 9, 0, 0, 0), 0, 0, 0, 0);
            assert_eq!(rd16(unit + 8), 5);
            assert_eq!(kind_flags(0, 0, 0) & 0x7F, EP_RECOVERY);
        }

        #[test]
        fn equipment_effect_hp_and_ep_recovery() {
            let Some(_guard) = setup() else { return };
            let unit = unit_addr(0, 0);
            reset_unit(0, 0);
            wr16(unit + 6, 10);
            wr16(unit + 0x3A, 30);
            wr16(unit + 8, 4);
            wr16(unit + 0x3E, 8);
            apply(&command(18, 1, 5, 100, 0, 0), 0, 0, 0, 0);
            assert_eq!(rd16(unit + 6), 15);
            assert_eq!(rd16(unit + 8), 8, "ep clamped to max_ep");
            assert!(active_effects(0, 0).is_empty());
            apply(&command(18, 3, 5, 6, 0, 0), 0, 0, 0, 0);
            assert_eq!(
                active_effects(0, 0).iter().map(|&(_, k)| k & 0x7F).collect::<Vec<_>>(),
                vec![HP_RECOVERY, EP_RECOVERY]
            );
            assert_eq!(effect_value(0, 0, 1), 6);
        }

        #[test]
        fn equipment_effect_attack_side_effects() {
            let Some(_guard) = setup() else { return };
            // flags bit 0 clear selects attack-side effects (no equipment slot: -1 -> 0xF00,
            // lifetime class 0x18 -> 0x6000 for the status effects).
            reset_unit(0, 0);
            apply(&command(0x800, 0, 0, 0, 0, 0), 0, 0, 0, 0);
            assert_eq!(active_effects(0, 0), vec![(0, 0x6F00 | PILOT_INACTIVE)]);

            reset_unit(0, 0);
            apply(&command(0x2000, 0, 0, 0, 0, 0), 0, 0, 0, 0);
            assert_eq!(active_effects(0, 0), vec![(0, 0x6F00 | CONFUSION)]);

            reset_unit(0, 0);
            apply(&command(0x400, 0, 100, 0, 0, 0), 0, 0, 0, 0);
            assert_eq!(active_effects(0, 0), vec![(0, 0x0F00 | DEFENSE)]);
            assert_eq!(effect_value(0, 0, 0), -10, "defense damage is value / 10, negated");
        }

        #[test]
        fn equipment_effect_freeze_applies_and_removes_unit_from_turn_order() {
            let Some(_guard) = setup() else { return };
            for i in 0..72 {
                wr8(TURN_ORDER_ENTRIES + i, 0xFF);
            }
            wr8(TURN_ORDER_ENTRIES, 1);
            wr8(TURN_ORDER_ENTRIES + 1, 2);
            wr8(TURN_ORDER_ENTRIES + 2, 0);
            wr8(TURN_ORDER_ENTRIES + 3, 4);
            reset_unit(1, 2);
            apply(&command(0x1000, 0, 0, 0, 0, 0), 1, 2, 0, 0);
            assert_eq!(active_effects(1, 2), vec![(0, 0x6F00 | FREEZE)]);
            assert_eq!((rd8(TURN_ORDER_ENTRIES), rd8(TURN_ORDER_ENTRIES + 1)), (0xFF, 0xFF));
            assert_eq!((rd8(TURN_ORDER_ENTRIES + 2), rd8(TURN_ORDER_ENTRIES + 3)), (0, 4), "other units stay");
        }

        #[test]
        fn equipment_effect_special_freeze_respects_unit_flag_0x40() {
            let Some(_guard) = setup() else { return };
            reset_unit(0, 0);
            apply(&command(0x4000, 0, 0, 0, 0, 0), 0, 0, 0, 0);
            assert_eq!(active_effects(0, 0), vec![(0, 0x6F00 | FREEZE)]);
            reset_unit(0, 0);
            wr16(unit_addr(0, 0) + 4, 0x40);
            apply(&command(0x4000, 0, 0, 0, 0, 0), 0, 0, 0, 0);
            assert!(active_effects(0, 0).is_empty(), "units with flag 0x40 resist");
        }

        #[test]
        fn equipment_effect_auxiliary_pilot_is_loaded_once() {
            let Some(_guard) = setup() else { return };
            let unit = unit_addr(0, 0);
            reset_unit(0, 0);
            apply(&command(22, 1, 0, 0, 0, 0), 0, 0, 0, 0);
            assert_eq!(rd8(unit + 0xA1), 6);
            assert_eq!(rd8(unit + 0xB0), 6);
            assert_eq!(rd8(unit + 0xD8), rd8(AUX_PILOT_DEFAULTS_ROM));
            assert_eq!(rd16(unit + 0xDA), rd16(AUX_PILOT_DEFAULTS_ROM + 2));
            assert_eq!(rd16(unit + 0xE2), rd16(AUX_PILOT_DEFAULTS_ROM + 10));
            // A second application must not reload (id already set).
            wr8(unit + 0xD8, 0x55);
            apply(&command(22, 1, 0, 0, 0, 0), 0, 0, 0, 0);
            assert_eq!(rd8(unit + 0xD8), 0x55);
        }

        // ======================== RemoveBattleUnitFromTurnOrder ========================

        #[test]
        fn remove_battle_unit_from_turn_order_clears_matching_entries_only() {
            let Some(_guard) = setup() else { return };
            for i in 0..72 {
                wr8(TURN_ORDER_ENTRIES + i, 0xFF);
            }
            let entries: [(u8, u8); 4] = [(0, 1), (1, 2), (0, 1), (1, 1)];
            for (i, (side, slot)) in entries.iter().enumerate() {
                wr8(TURN_ORDER_ENTRIES + i as u32 * 2, *side);
                wr8(TURN_ORDER_ENTRIES + i as u32 * 2 + 1, *slot);
            }
            // Last of the 36 entries is also checked (loop bound).
            wr8(TURN_ORDER_ENTRIES + 70, 0);
            wr8(TURN_ORDER_ENTRIES + 71, 1);
            unsafe { remove_battle_unit_from_turn_order(0, 1) };
            let read = |i: u32| (rd8(TURN_ORDER_ENTRIES + i * 2), rd8(TURN_ORDER_ENTRIES + i * 2 + 1));
            assert_eq!(read(0), (0xFF, 0xFF));
            assert_eq!(read(1), (1, 2));
            assert_eq!(read(2), (0xFF, 0xFF));
            assert_eq!(read(3), (1, 1));
            assert_eq!(read(35), (0xFF, 0xFF));
        }

        // ========================== StartBattleCameraTransition ==========================

        fn camera_target() -> (i32, i32, i32, u16, u16, u16) {
            (
                rds32(CAMERA_TARGET), rds32(CAMERA_TARGET + 4), rds32(CAMERA_TARGET + 8),
                rd16(CAMERA_TARGET + 12), rd16(CAMERA_TARGET + 14), rd16(CAMERA_TARGET + 16),
            )
        }

        fn rom_position(index: u32) -> [i32; 3] {
            let a = WORLD_POSITIONS_ROM + index * 12;
            [rds32(a), rds32(a + 4), rds32(a + 8)]
        }

        fn start_camera(mode: u8, side: u8, unit: u8, immediate: u8) {
            unsafe { start_battle_camera_transition(mode, side, unit, immediate) }
        }

        #[test]
        fn battle_camera_fixed_modes() {
            let Some(_guard) = setup() else { return };
            // (mode, side, expected world_x, world_z, depth, pitch)
            let cases: [(u8, u8, i32, i32, i32, u16); 12] = [
                (1, 0, -0xD000, 0x20000, 0x8000, 4),
                (8, 0, 0, 0x20000, 0x8000, 4),
                (2, 0, 0xD000, 0, 0x8000, 0x20),
                (2, 1, -0xD000, 0, 0x8000, 0x20),
                (3, 0, 0xB000, 0, 0x8000, 0x20),
                (3, 1, -0xF000, 0, 0x8000, 0x20),
                (4, 0, 0xC000, 0, 0x8000, 0x20),
                (4, 1, -0x10000, 0, 0x8000, 0x20),
                (0, 0, 0, 0, 0x8000, 0x20),
                (6, 0, 0, 0, 0x8000, 0x20),
                (0, 1, 0, 0, 0x8000, 0x20),
                (6, 1, 0, 0, 0x8000, 0x20),
            ];
            for (mode, side, x, z, depth, pitch) in cases {
                // Pre-dirty the target so every field must be written.
                for off in 0..20 {
                    wr8(CAMERA_TARGET + off, 0xAB);
                }
                wr8(CAMERA_DONE, 1);
                start_camera(mode, side, 3, 0);
                assert_eq!(camera_target(), (x, z, depth, pitch, 0, 0), "mode {mode} side {side}");
                assert_eq!(rd8(CAMERA_MODE), mode);
                assert_eq!(rd8(CAMERA_SIDE), side);
                assert_eq!(rd8(CAMERA_UNIT), 3);
                assert_eq!(rd8(CAMERA_DONE), 0, "transition-complete flag is cleared");
            }
        }

        #[test]
        fn battle_camera_focus_unit_modes_use_world_position_table() {
            let Some(_guard) = setup() else { return };
            for (side, unit) in [(0u8, 0u8), (0, 4), (1, 2), (1, 5)] {
                let pos = rom_position(side as u32 * 6 + unit as u32);
                start_camera(5, side, unit, 0);
                assert_eq!(camera_target(), (pos[0], pos[2], 0x8000, 0x20, 0, 0), "focus {side}/{unit}");
                start_camera(9, side, unit, 0);
                assert_eq!(camera_target(), (pos[0], pos[2], 0x4000, 0x20, 0, 0), "close {side}/{unit}");
            }
        }

        #[test]
        fn battle_camera_keep_target_leaves_target_alone() {
            let Some(_guard) = setup() else { return };
            wr32(CAMERA_TARGET, 0x1234);
            wr32(CAMERA_TARGET + 4, 0x5678);
            start_camera(7, 0, 0, 0);
            assert_eq!(rds32(CAMERA_TARGET), 0x1234);
            assert_eq!(rds32(CAMERA_TARGET + 4), 0x5678);
            assert_eq!(rd8(CAMERA_MODE), 7);
        }

        #[test]
        fn battle_camera_immediate_copies_target_to_perspective_camera() {
            let Some(_guard) = setup() else { return };
            for off in 0..20 {
                wr8(PERSPECTIVE_CAMERA + off, 0xCD);
            }
            start_camera(2, 0, 0, 0);
            assert_eq!(rd8(PERSPECTIVE_CAMERA), 0xCD, "not copied unless immediate == 1");
            start_camera(2, 0, 0, 1);
            for off in 0..20 {
                assert_eq!(rd8(PERSPECTIVE_CAMERA + off), rd8(CAMERA_TARGET + off), "byte {off}");
            }
        }

        // ======================== battle unit sprites and motion ========================

        fn create_sprites() {
            unsafe {
                clear_sprite_pools();
                for i in 0..12 {
                    wr8(MOTION_STATES + i, 0xFF);
                }
                create_battle_unit_sprites();
            }
        }

        fn unit_sprite(side: u32, unit: u32) -> u32 { rd32(UNIT_SPRITES + (side * 6 + unit) * 4) }
        fn gauge_sprite(side: u32, unit: u32) -> u32 { rd32(GAUGE_SPRITES + (side * 6 + unit) * 4) }
        fn motion_state(side: u32, unit: u32) -> u8 { rd8(MOTION_STATES + side * 6 + unit) }

        #[test]
        fn create_battle_unit_sprites_fills_tables() {
            let Some(_guard) = setup() else { return };
            create_sprites();
            let mut seen = std::collections::BTreeSet::new();
            for side in 0..2 {
                for unit in 0..6 {
                    let (u, g) = (unit_sprite(side, unit), gauge_sprite(side, unit));
                    assert_ne!(u, 0, "unit sprite {side}/{unit}");
                    assert_ne!(g, 0, "gauge sprite {side}/{unit}");
                    assert!(seen.insert(u) && seen.insert(g), "sprite addresses must be unique");
                    assert_eq!(rd32(g + 40), u, "gauge {side}/{unit} links to its unit sprite");
                    assert_eq!(motion_state(side, unit), 0, "motion state {side}/{unit} reset");
                }
            }
        }

        #[test]
        fn configure_battle_unit_sprites_sets_callbacks_flags_and_position() {
            let Some(_guard) = setup() else { return };
            create_sprites();
            for (side, unit, size_class) in [(0u32, 0u32, 0u8), (1, 2, 0), (0, 5, 4)] {
                let (u, g) = (unit_sprite(side, unit), gauge_sprite(side, unit));
                wr32(u, rd32(u) | 0x20000 | 0x80000);
                wr32(g, rd32(g) | 0x20000);
                wr8(MOTION_STATES + side * 6 + unit, 2);
                unsafe { configure_battle_unit_sprites(1, 0, size_class, side as u8, unit as u8, 0x100, -0x200) };
                let pos = rom_position(side * 6 + unit);
                if size_class == 4 {
                    assert_eq!(rd32(u + 36), 0x080B_AE19, "double icon callback");
                    assert_ne!(rd32(u) & 0x80000, 0, "double icon flag set");
                } else {
                    assert_eq!(rd32(u + 36), 0x080B_ADD5, "single icon callback");
                    assert_eq!(rd32(u) & 0x80000, 0, "double icon flag cleared");
                }
                assert_eq!(rd32(u) & 0x20000, 0, "unit sprite unhidden");
                assert_eq!(rd32(g) & 0x20000, 0, "gauge sprite unhidden");
                assert_eq!(rd32(g + 36), if side == 0 { 0x080B_AEED } else { 0x080B_AEAD });
                assert_eq!(rds32(g + 44), 0x20000);
                assert_eq!(rds32(u + 40), pos[0] + 0x100);
                assert_eq!(rds32(u + 44), pos[1]);
                assert_eq!(rds32(u + 48), pos[2] - 0x200);
                assert_eq!(motion_state(side, unit), 0, "configure resets motion state");
            }
        }

        #[test]
        fn sprite_motion_return_to_formation_steps_then_stops() {
            let Some(_guard) = setup() else { return };
            create_sprites();
            for i in 0..12 {
                wr8(MOTION_STATES + i, 0);
            }
            let (side, unit) = (1u32, 1u32);
            let u = unit_sprite(side, unit);
            let pos = rom_position(side * 6 + unit);
            wr32(u + 40, (pos[0] + 0x3000) as u32); // right of target: moves left by 0x1000
            wr32(u + 48, (pos[2] - 0x1400) as u32); // behind target: moves up by 0xA00
            wr8(MOTION_STATES + side * 6 + unit, 1);
            unsafe { update_battle_unit_sprite_motion() };
            assert_eq!((rds32(u + 40), rds32(u + 48)), (pos[0] + 0x2000, pos[2] - 0xA00));
            unsafe { update_battle_unit_sprite_motion() };
            assert_eq!((rds32(u + 40), rds32(u + 48)), (pos[0] + 0x1000, pos[2]));
            assert_eq!(motion_state(side, unit), 1, "still moving in x");
            unsafe { update_battle_unit_sprite_motion() };
            assert_eq!((rds32(u + 40), rds32(u + 48)), (pos[0], pos[2]));
            assert_eq!(motion_state(side, unit), 0, "arrived");
            unsafe { update_battle_unit_sprite_motion() };
            assert_eq!(rds32(u + 40), pos[0], "idle sprites do not move");
        }

        #[test]
        fn sprite_motion_move_outward_runs_until_offset_reached() {
            let Some(_guard) = setup() else { return };
            create_sprites();
            for i in 0..12 {
                wr8(MOTION_STATES + i, 0);
            }
            for (side, unit, dir) in [(0u32, 0u32, 1i32), (1, 3, -1)] {
                let u = unit_sprite(side, unit);
                let pos = rom_position(side * 6 + unit);
                wr32(u + 40, pos[0] as u32);
                wr8(MOTION_STATES + side * 6 + unit, 2);
                for step in 1..16 {
                    unsafe { update_battle_unit_sprite_motion() };
                    assert_eq!(rds32(u + 40), pos[0] + dir * 0x1000 * step, "side {side} step {step}");
                    assert_eq!(motion_state(side, unit), 2, "side {side} still moving at step {step}");
                }
                unsafe { update_battle_unit_sprite_motion() };
                assert_eq!(rds32(u + 40), pos[0] + dir * 0x10000, "side {side} final x");
                assert_eq!(motion_state(side, unit), 0, "side {side} stops at +-0x10000");
            }
        }

        // ========================== InitializePlayerBattleUnits ==========================

        const PLAYER_STATE: u32 = 0x0202_18E4;
        const PLAYER_TEAM_SLOTS: u32 = PLAYER_STATE + 0x690C;
        const PLAYER_PILOTS: u32 = PLAYER_STATE + 0x5A94;
        const PLAYER_AUX_PILOTS: u32 = PLAYER_STATE + 0x67D4;
        const PLAYER_NAME_RAM: u32 = 0x0202_1774;
        const PLAYER_QUOTE_RAM: u32 = 0x0202_1786;
        const BATTLE_RULE_WORD: u32 = 0x0202_F090;
        const BATTLE_RULE_FLAGS_BYTE: u32 = 0x0203_055C;
        const FIELD_TRANSPORT_MODEL: u32 = 0x0202_ECF4 + 2;
        const PLAYER_UNIT_INDEX_TABLE: u32 = BATTLE_STATE + 0x2700;
        const ORIGINAL_PARTY_SLOTS: u32 = BATTLE_STATE + 0xA31C;
        const PARTY_NAMES: u32 = BATTLE_STATE + 0xA29C;
        const PARTY_QUOTES: u32 = BATTLE_STATE + 0xA2C0;
        const COMBINATION_OWNERS: u32 = 0x0203_7252;
        const ZOID_BASE_TABLE: u32 = 0x087A_FCC4;
        const PILOT_BASE_RECORDS: u32 = 0x087B_70E4;

        const GUSTAV: u8 = 147;
        const HOVER_CARGO: u8 = 148;
        const WHALE_KING: u8 = 149;
        const DRAGOON_NEST: u8 = 150;
        const PASSIVE_ITEM: u16 = 101;
        const PLAIN_ITEM: u16 = 1;

        fn player_zoid(z_slot: u32) -> u32 { PLAYER_STATE + 4 + z_slot * 0x70 }

        /// New game with the given `(model, palette, pilot, team_slot)` zoids; returns their stored slots.
        /// A new game starts with one stored zoid on team slot 1, so the team is cleared first.
        /// `add_player_zoid_with_pilot` returns 1 on success (not the slot); a new zoid is stored at
        /// slot `stored_zoid_count` (1-based; the count lives at +1 of the player state).
        fn setup_party(party: &[(u8, u8, u8, i32)]) -> Vec<u32> {
            let mut slots = Vec::new();
            unsafe { initialize_new_game_player_state() };
            for i in 0..6 {
                wr8(PLAYER_TEAM_SLOTS + i, 0);
            }
            for &(model, palette, pilot, team_slot) in party {
                assert_eq!(unsafe { add_player_zoid_with_pilot(model, palette, pilot) }, 1, "adding zoid {model}");
                let z_slot = rd8(PLAYER_STATE + 1) as u32; // slots are 1-based
                assert_eq!(rd8(player_zoid(z_slot)), model, "zoid {model} stored in slot {z_slot}");
                assert_ne!(unsafe { assign_zoid_to_player_team(team_slot, z_slot as i32) }, 0, "team slot {team_slot}");
                slots.push(z_slot);
            }
            slots
        }

        fn dirty_battle_units() {
            for off in 0..(8 * UNIT_STRIDE) {
                wr8(BATTLE_STATE + off, 0xAA);
            }
        }

        fn run_initialize_player_battle_units() {
            unsafe { initialize_player_battle_units() }
        }

        fn unit_bytes(side: u32, slot: u32, from: u32, to: u32) -> Vec<u8> {
            (from..to).map(|o| rd8(unit_addr(side, slot) + o)).collect()
        }

        fn s16_at(a: u32) -> i32 { rd16(a) as i16 as i32 }

        #[test]
        fn initialize_player_battle_units_copies_team_records() {
            let Some(_guard) = setup() else { return };
            let z = setup_party(&[(1, 0, 1, 0), (2, 1, 2, 2)]);
            dirty_battle_units();
            run_initialize_player_battle_units();

            for (team_slot, &z_slot) in [0u32, 2].iter().zip(z.iter()) {
                let record = player_zoid(z_slot);
                let unit = unit_addr(0, *team_slot);
                // Model, palette, pilot slot and form flags come straight from the stored record.
                assert_eq!(unit_bytes(0, *team_slot, 0, 4), (0..4).map(|o| rd8(record + o)).collect::<Vec<_>>());
                let pilot_slot = rd8(record + 2) as u32;
                let pilot = PLAYER_PILOTS + pilot_slot * 0x40;
                assert_eq!(
                    unit_bytes(0, *team_slot, 0x70, 0xB0),
                    (0..0x40).map(|o| rd8(pilot + o)).collect::<Vec<_>>(),
                    "pilot record copy for team slot {team_slot}"
                );
                let aux_id = rd8(pilot + 0x31) as u32;
                let expected_aux: Vec<u8> = if aux_id != 0 {
                    (0..0x34).map(|o| rd8(PLAYER_AUX_PILOTS + aux_id * 0x34 + o)).collect()
                } else {
                    vec![0; 0x34]
                };
                assert_eq!(unit_bytes(0, *team_slot, 0xB0, 0xE4), expected_aux, "aux pilot for team slot {team_slot}");
                // Starting EP is half of the recalculated maximum, rounded toward zero.
                assert_eq!(s16_at(unit + 8), s16_at(unit + 0x3E) / 2, "ep for team slot {team_slot}");
            }
            assert_eq!(rd8(unit_addr(0, 0)), 1);
            assert_eq!(rd8(unit_addr(0, 2)), 2);
            assert_eq!(rd8(unit_addr(0, 2) + 1), 1, "palette variant");
        }

        #[test]
        fn initialize_player_battle_units_clears_empty_team_slots() {
            let Some(_guard) = setup() else { return };
            setup_party(&[(1, 0, 1, 0)]);
            dirty_battle_units();
            run_initialize_player_battle_units();
            for slot in 1..6 {
                assert_eq!(rd8(unit_addr(0, slot)), 0, "empty slot {slot} has no model");
                assert!(
                    unit_bytes(0, slot, 0x70, 0xE4).iter().all(|&b| b == 0),
                    "empty slot {slot} pilot and auxiliary pilot records are zeroed"
                );
            }
        }

        #[test]
        fn initialize_player_battle_units_updates_bookkeeping_tables() {
            let Some(_guard) = setup() else { return };
            setup_party(&[(1, 0, 1, 0), (2, 0, 2, 3)]);
            dirty_battle_units();
            run_initialize_player_battle_units();
            for i in 0..6u32 {
                assert_eq!(rd8(PLAYER_UNIT_INDEX_TABLE + i), i as u8, "unit index table {i}");
                assert_eq!(rd8(ORIGINAL_PARTY_SLOTS + i), rd8(PLAYER_TEAM_SLOTS + i), "original party slot {i}");
                assert_eq!(rd8(COMBINATION_OWNERS + i), 0xFF, "combination owner {i}");
            }
            assert_ne!(rd8(ORIGINAL_PARTY_SLOTS), 0);
            assert_eq!(rd8(ORIGINAL_PARTY_SLOTS + 1), 0, "empty team slot is remembered as empty");
        }

        #[test]
        fn initialize_player_battle_units_resets_rewards_for_every_unit() {
            let Some(_guard) = setup() else { return };
            setup_party(&[(1, 0, 1, 0)]);
            dirty_battle_units();
            run_initialize_player_battle_units();
            for slot in 0..8 {
                let unit = unit_addr(0, slot);
                assert_eq!(rd16(unit + 0x264), 0, "slot {slot} data264");
                assert_eq!(rd32(unit + 0x268), 0, "slot {slot} experience reward");
                assert_eq!(rd32(unit + 0x26C), 0, "slot {slot} money reward");
                assert_eq!(rd16(unit + CURSOR_OFFSET), 0xAAAA, "slot {slot} effect cursor is left alone");
            }
        }

        #[test]
        fn initialize_player_battle_units_starts_at_full_hp_only_with_rule_flag() {
            let Some(_guard) = setup() else { return };
            let z = setup_party(&[(1, 0, 1, 0)]);
            wr16(player_zoid(z[0]) + 6, 1); // current_hp
            wr8(BATTLE_RULE_FLAGS_BYTE, 0);
            run_initialize_player_battle_units();
            assert_eq!(rd16(unit_addr(0, 0) + 6), 1, "keeps the stored HP normally");
            wr8(BATTLE_RULE_FLAGS_BYTE, 1);
            run_initialize_player_battle_units();
            let unit = unit_addr(0, 0);
            assert_eq!(rd16(unit + 6), rd16(unit + 0x3A), "HP starts at max_hp when the flag byte is 1");
            assert!(rd16(unit + 0x3A) > 1);
            wr8(BATTLE_RULE_FLAGS_BYTE, 0);
        }

        #[test]
        fn initialize_player_battle_units_copies_party_name_and_quote() {
            let Some(_guard) = setup() else { return };
            setup_party(&[(1, 0, 1, 0)]);
            for i in 0..9u32 {
                wr16(PLAYER_NAME_RAM + i * 2, 0x1100 + i as u16);
            }
            for i in 0..23u32 {
                wr16(PLAYER_QUOTE_RAM + i * 2, 0x2200 + i as u16);
            }
            for off in 0..0x80 {
                wr8(PARTY_NAMES + off, 0xEE);
            }
            run_initialize_player_battle_units();
            for i in 0..9u32 {
                assert_eq!(rd16(PARTY_NAMES + i * 2), 0x1100 + i as u16, "name char {i}");
            }
            for i in 0..23u32 {
                assert_eq!(rd16(PARTY_QUOTES + i * 2), 0x2200 + i as u16, "quote char {i}");
            }
        }

        #[test]
        fn initialize_player_battle_units_strips_passive_front_equipment_under_rule() {
            let Some(_guard) = setup() else { return };
            let z = setup_party(&[(1, 0, 1, 0)]);
            let equipment_item = |i: u32| player_zoid(z[0]) + 0x50 + i * 4 + 2;
            let rule_bit = 1u32 << 17; // BATTLE_RULE_EQUIPMENT_SLOTS_4_TO_7_ONLY
            for (slot, item) in [(0u32, PASSIVE_ITEM), (1, PASSIVE_ITEM), (2, PLAIN_ITEM), (3, PASSIVE_ITEM)] {
                wr16(equipment_item(slot), item);
            }
            wr32(BATTLE_RULE_WORD, 0);
            run_initialize_player_battle_units();
            let item_after = |i: u32| rd16(unit_addr(0, 0) + 0x50 + i * 4 + 2);
            for slot in [0, 1, 3] {
                assert_eq!(item_after(slot), PASSIVE_ITEM, "no rule: nothing stripped from slot {slot}");
            }
            let back_slots_before: Vec<u16> = (4..8).map(item_after).collect();
            wr32(BATTLE_RULE_WORD, rule_bit);
            run_initialize_player_battle_units();
            for slot in [0, 1, 3] {
                assert_eq!(item_after(slot), 0, "passive item in front slot {slot} is removed");
            }
            assert_eq!(item_after(2), PLAIN_ITEM, "non-passive item stays");
            assert_eq!(
                (4..8).map(item_after).collect::<Vec<u16>>(),
                back_slots_before,
                "slots 4-7 are not affected by the rule"
            );
            wr32(BATTLE_RULE_WORD, 0);
        }

        #[test]
        fn initialize_player_battle_units_builds_whale_king_transport() {
            let Some(_guard) = setup() else { return };
            let z = setup_party(&[(1, 0, 1, 0), (2, 0, 2, 2)]);
            dirty_battle_units();
            run_initialize_player_battle_units();
            let unit = unit_addr(0, 7);
            assert_eq!(rd8(unit), WHALE_KING);
            assert_eq!(rd8(unit + 1), 0, "palette variant");
            assert_eq!(rd8(unit + 2), 7, "definition id is the unit index");
            assert_eq!(rd8(unit + 3), 0, "form flags");
            // Equipment comes from the zoid base record: 8 words at record + 0x18.
            let base = ZOID_BASE_TABLE + WHALE_KING as u32 * 0x38 + 0x18;
            assert_eq!(unit_bytes(0, 7, 0x50, 0x70), (0..32).map(|o| rd8(base + o)).collect::<Vec<_>>());
            // Pilot comes from the pilot base record table.
            let def = PILOT_BASE_RECORDS + 7 * 16;
            assert_eq!(rd8(unit + 0x70), 0x64, "active pilot id");
            assert_eq!(rd8(unit + 0xA0), rd8(def), "pilot level");
            assert_eq!(rd8(unit + 0xA1), 0, "no auxiliary pilot");
            for (i, off) in (4..14).step_by(2).enumerate() {
                assert_eq!(rd16(unit + 0xA4 + i as u32 * 2), rd16(def + off), "pilot bonus {i}");
            }
            assert!(unit_bytes(0, 7, 0xB0, 0xE4).iter().all(|&b| b == 0), "auxiliary pilot cleared");
            // HP and EP reuse the last stored team zoid (team slot 2): hp = max_hp, ep = max_ep / 2.
            let last = player_zoid(z[1]);
            assert_eq!(rd16(unit + 6), rd16(last + 0x3A));
            assert_eq!(s16_at(unit + 8), s16_at(last + 0x3E) / 2);
        }

        #[test]
        fn initialize_player_battle_units_picks_field_transport_model() {
            let Some(_guard) = setup() else { return };
            setup_party(&[(1, 0, 1, 0)]);
            // Field actor model -> battle transport model; unknown models fall back to Gustav.
            let cases: [(u8, u8); 5] = [(0x69, GUSTAV), (0x6A, HOVER_CARGO), (0x6B, DRAGOON_NEST), (0x6C, DRAGOON_NEST), (0x00, GUSTAV)];
            for (actor_model, expected) in cases {
                wr8(FIELD_TRANSPORT_MODEL, actor_model);
                run_initialize_player_battle_units();
                let unit = unit_addr(0, 6);
                assert_eq!(rd8(unit), expected, "actor model {actor_model:#x}");
                assert_eq!(rd8(unit + 2), 6, "definition id for actor model {actor_model:#x}");
                assert_eq!(rd8(unit + 0x70), 0x64);
                assert_eq!(rd8(unit + 0xA0), rd8(PILOT_BASE_RECORDS + 6 * 16), "pilot level uses definition 6");
            }
        }

        #[test]
        fn initialize_player_battle_units_empty_party_gives_transports_no_hp() {
            let Some(_guard) = setup() else { return };
            setup_party(&[]);
            dirty_battle_units();
            run_initialize_player_battle_units();
            for slot in 0..6 {
                assert_eq!(rd8(unit_addr(0, slot)), 0, "slot {slot}");
            }
            for slot in [6, 7] {
                assert_eq!(rd16(unit_addr(0, slot) + 6), 0, "transport {slot} hp");
                assert_eq!(rd16(unit_addr(0, slot) + 8), 0, "transport {slot} ep");
            }
        }

        // ============================ BuildBattleEquipmentStats ============================

        const EQUIPMENT_CATALOG: u32 = 0x087B_2524;
        const EQUIPMENT_RECORD_SIZE: u32 = 0x18;
        const STAT_BUFFER: u32 = 0x0203_0400; // an EWRAM address: the weight-penalty call takes 32-bit pointers
        const SIDE_COMMANDS: u32 = BATTLE_STATE + 0x27BE;
        const KIND_ATTACK_POWER: u16 = 15;
        const KIND_DOUBLE_ATTACK_POWER: u16 = 18;
        const KIND_DOUBLE_MELEE_POWER: u16 = 29;
        const KIND_IGNORE_MELEE_DEFENSE: u16 = 32;
        const KIND_MELEE_SPECIAL_FLAG: u16 = 33;
        const KIND_MELEE_POWER: u16 = 34;
        const WEAPON_MELEE: u32 = 0x10;

        unsafe extern "C" {
            #[link_name = "func_080E8C90"]
            fn build_battle_equipment_stats(side: i32, slot: i32, equipment: i32, action: i32, out: usize) -> u16;
            #[link_name = "func_080E8C48"]
            fn is_battle_combined_attack_leader(side: u8, unit: u8) -> i32;
        }

        fn catalog_attributes(item: u32) -> u32 { rd32(EQUIPMENT_CATALOG + item * EQUIPMENT_RECORD_SIZE + 4) }
        fn catalog_flags(item: u32) -> u16 { rd16(EQUIPMENT_CATALOG + item * EQUIPMENT_RECORD_SIZE + 2) }
        fn catalog_power(item: u32) -> i16 { rd16(EQUIPMENT_CATALOG + item * EQUIPMENT_RECORD_SIZE + 0xA) as i16 }

        /// First ordinary weapon (not a command/unusable record) with positive power, melee or ranged.
        fn find_weapon(melee: bool) -> u32 {
            (1..600u32)
                .find(|&i| {
                    catalog_flags(i) & 1 == 0
                        && catalog_power(i) > 0
                        && catalog_power(i) < 3000
                        && ((catalog_attributes(i) & WEAPON_MELEE) != 0) == melee
                })
                .expect("weapon in catalog")
        }

        fn set_equipment(side: u32, slot: u32, eq_slot: u32, item: u32) {
            wr16(unit_addr(side, slot) + 0x52 + eq_slot * 4, item as u16);
        }
        fn set_effect(side: u32, slot: u32, index: u32, kind: u16, value: i16) {
            wr16(effect_addr(side, slot, index) + 4, kind);
            wr16(effect_addr(side, slot, index) + 6, value as u16);
        }

        /// Fresh side-0 unit 0 holding `item` in equipment slot 0, no effects, no combined command.
        fn weapon_unit(item: u32) {
            for slot in 0..6 {
                reset_unit(0, slot);
            }
            for side in 0..2 {
                wr8(SIDE_COMMANDS + side, 0);
            }
            set_equipment(0, 0, 0, item);
        }

        struct Built { id: u16, power: i16, accuracy: i16, attributes: u32, ep_cost: u16 }

        fn build(side: i32, slot: i32, eq_slot: i32, action: i32) -> Built {
            for off in 0..0x18 {
                wr8(STAT_BUFFER + off, 0);
            }
            let id = unsafe { build_battle_equipment_stats(side, slot, eq_slot, action, STAT_BUFFER as usize) };
            Built {
                id,
                power: rd16(STAT_BUFFER + 0xA) as i16,
                accuracy: rd16(STAT_BUFFER + 0xC) as i16,
                attributes: rd32(STAT_BUFFER + 4),
                ep_cost: rd16(STAT_BUFFER + 0x10),
            }
        }

        #[test]
        fn equipment_stats_empty_slot_returns_zero_and_writes_nothing() {
            let Some(_guard) = setup() else { return };
            weapon_unit(find_weapon(false));
            let b = build(0, 0, 1, 0);
            assert_eq!((b.id, b.power, b.attributes), (0, 0, 0));
        }

        #[test]
        fn equipment_stats_returns_item_id_and_catalog_attributes() {
            let Some(_guard) = setup() else { return };
            for melee in [false, true] {
                let item = find_weapon(melee);
                weapon_unit(item);
                let b = build(0, 0, 0, 0);
                assert_eq!(b.id as u32, item);
                assert_eq!(b.attributes, catalog_attributes(item));
                assert!(b.power > 0);
            }
        }

        #[test]
        fn equipment_stats_attack_power_and_hit_rate_effects_add_values() {
            let Some(_guard) = setup() else { return };
            weapon_unit(find_weapon(false));
            let base = build(0, 0, 0, 0);
            set_effect(0, 0, 0, KIND_ATTACK_POWER, 7);
            set_effect(0, 0, 1, KIND_ATTACK_POWER, 5);
            set_effect(0, 0, 2, 16, 3);
            let b = build(0, 0, 0, 0);
            assert_eq!(b.power, base.power + 12);
            assert_eq!(b.accuracy, base.accuracy + 3);
            // an effect in the last of the 32 slots is still honoured
            set_effect(0, 0, 0, 0, 0);
            set_effect(0, 0, 1, 0, 0);
            set_effect(0, 0, 31, KIND_ATTACK_POWER, 9);
            assert_eq!(build(0, 0, 0, 0).power, base.power + 9);
        }

        #[test]
        fn equipment_stats_effects_are_read_from_the_attackers_own_unit_and_side() {
            let Some(_guard) = setup() else { return };
            weapon_unit(find_weapon(false));
            let base = build(0, 0, 0, 0);
            set_effect(0, 1, 0, KIND_ATTACK_POWER, 50);
            set_effect(1, 0, 0, KIND_ATTACK_POWER, 50);
            assert_eq!(build(0, 0, 0, 0).power, base.power);
            // and the same weapon on side 1 reads side 1's effects
            reset_unit(1, 0);
            set_equipment(1, 0, 0, find_weapon(false));
            set_effect(1, 0, 0, KIND_ATTACK_POWER, 50);
            assert_eq!(build(1, 0, 0, 0).power, base.power + 50);
        }

        #[test]
        fn equipment_stats_melee_flag_effects_apply_only_to_melee_on_action_zero() {
            let Some(_guard) = setup() else { return };
            for (kind, bit) in [(KIND_IGNORE_MELEE_DEFENSE, 0x200u32), (KIND_MELEE_SPECIAL_FLAG, 0x4000)] {
                weapon_unit(find_weapon(true));
                let base = build(0, 0, 0, 0);
                assert_eq!(base.attributes & bit, catalog_attributes(base.id as u32) & bit);
                set_effect(0, 0, 0, kind, 1);
                assert_ne!(build(0, 0, 0, 0).attributes & bit, 0, "kind {kind} on melee action 0");
                assert_eq!(build(0, 0, 0, 0).attributes, base.attributes | bit);
                assert_eq!(build(0, 0, 0, 1).attributes & bit, base.attributes & bit, "kind {kind}, action 1");
                weapon_unit(find_weapon(false));
                set_effect(0, 0, 0, kind, 1);
                assert_eq!(build(0, 0, 0, 0).attributes & bit, 0, "kind {kind} must not touch ranged weapons");
            }
        }

        #[test]
        fn equipment_stats_melee_power_effect_applies_only_to_melee_on_action_zero() {
            let Some(_guard) = setup() else { return };
            weapon_unit(find_weapon(true));
            let base = build(0, 0, 0, 0);
            set_effect(0, 0, 0, KIND_MELEE_POWER, 11);
            assert_eq!(build(0, 0, 0, 0).power, base.power + 11);
            assert_eq!(build(0, 0, 0, 1).power, base.power);
            weapon_unit(find_weapon(false));
            let ranged = build(0, 0, 0, 0);
            set_effect(0, 0, 0, KIND_MELEE_POWER, 11);
            assert_eq!(build(0, 0, 0, 0).power, ranged.power);
        }

        #[test]
        fn equipment_stats_doubling_effects_apply_after_additions() {
            let Some(_guard) = setup() else { return };
            weapon_unit(find_weapon(true));
            let base = build(0, 0, 0, 0);
            set_effect(0, 0, 0, KIND_ATTACK_POWER, 7);
            set_effect(0, 0, 1, KIND_DOUBLE_ATTACK_POWER, 0);
            assert_eq!(build(0, 0, 0, 0).power, (base.power + 7) * 2, "(power + bonus) * 2");
            set_effect(0, 0, 1, 0, 0);
            set_effect(0, 0, 2, KIND_DOUBLE_MELEE_POWER, 0);
            assert_eq!(build(0, 0, 0, 0).power, (base.power + 7) * 2, "melee doubling on a melee weapon");
            set_effect(0, 0, 1, KIND_DOUBLE_ATTACK_POWER, 0);
            assert_eq!(build(0, 0, 0, 0).power, (base.power + 7) * 4, "both doublings stack");

            weapon_unit(find_weapon(false));
            let ranged = build(0, 0, 0, 0);
            set_effect(0, 0, 0, KIND_DOUBLE_MELEE_POWER, 0);
            assert_eq!(build(0, 0, 0, 0).power, ranged.power, "melee doubling ignores ranged weapons");
            set_effect(0, 0, 1, KIND_DOUBLE_ATTACK_POWER, 0);
            assert_eq!(build(0, 0, 0, 0).power, ranged.power * 2);
        }

        #[test]
        fn equipment_stats_leader_check_matches_command_and_unit() {
            let Some(_guard) = setup() else { return };
            weapon_unit(find_weapon(false));
            let leader = |side: u8, unit: u8| unsafe { is_battle_combined_attack_leader(side, unit) };
            assert_eq!(leader(0, 4), 0);
            wr8(SIDE_COMMANDS, 47);
            assert_eq!((leader(0, 4), leader(0, 1), leader(1, 4)), (1, 0, 0));
            for command in [46, 48] {
                wr8(SIDE_COMMANDS, command);
                assert_eq!((leader(0, 1), leader(0, 4)), (1, 0), "command {command}");
            }
        }

        #[test]
        fn equipment_stats_front_row_combined_attack_sums_teammates_ranged_power() {
            let Some(_guard) = setup() else { return };
            let item = find_weapon(false);
            weapon_unit(item);
            for slot in 0..6 {
                set_equipment(0, slot, 0, item);
            }
            wr16(unit_addr(0, 4) + 8, 321);
            let single = build(0, 4, 0, 0);
            wr8(SIDE_COMMANDS, 47);
            let combined = build(0, 4, 0, 0);
            assert_eq!(combined.power, single.power * 3, "leader + units 0 and 2");
            assert_eq!(combined.id, 0x321);
            assert_eq!(combined.ep_cost, 321, "leader spends all of its EP");
            assert_eq!(build(0, 4, 0, 1).power, single.power, "action 1 is not a combined attack");
            assert_eq!(build(0, 0, 0, 0).power, single.power, "non-leaders are unaffected");
            assert_eq!(build(0, 0, 0, 0).id as u32, item);
            // a melee weapon on the leader gets nothing from the ranged combination
            let melee = find_weapon(true);
            set_equipment(0, 4, 0, melee);
            wr8(SIDE_COMMANDS, 0);
            let melee_single = build(0, 4, 0, 0);
            wr8(SIDE_COMMANDS, 47);
            let melee_combined = build(0, 4, 0, 0);
            assert_eq!((melee_combined.power, melee_combined.id as u32), (melee_single.power, melee));
        }

        #[test]
        fn equipment_stats_front_row_combined_attack_uses_strongest_teammate_weapon() {
            let Some(_guard) = setup() else { return };
            let weak = find_weapon(false);
            let strong = (1..600u32)
                .filter(|&i| catalog_flags(i) & 1 == 0 && catalog_attributes(i) & WEAPON_MELEE == 0)
                .filter(|&i| catalog_power(i) < 3000)
                .max_by_key(|&i| catalog_power(i))
                .unwrap();
            assert!(catalog_power(strong) > catalog_power(weak));
            weapon_unit(weak);
            set_equipment(0, 4, 0, weak);
            set_equipment(0, 0, 0, weak);
            set_equipment(0, 0, 5, strong); // unit 0's best weapon is in a later slot
            set_equipment(0, 2, 0, weak);
            let unit0_best = build(0, 0, 5, 0).power;
            let weak_power = build(0, 4, 0, 0).power;
            wr8(SIDE_COMMANDS, 47);
            assert_eq!(build(0, 4, 0, 0).power, weak_power + unit0_best + weak_power);
        }

        #[test]
        fn equipment_stats_rear_row_combined_attack_sums_melee_from_units_3_and_5() {
            let Some(_guard) = setup() else { return };
            let item = find_weapon(true);
            weapon_unit(item);
            for slot in 0..6 {
                set_equipment(0, slot, 0, item);
            }
            wr16(unit_addr(0, 1) + 8, 77);
            let single = build(0, 1, 0, 0);
            for command in [46u8] {
                wr8(SIDE_COMMANDS, command);
                let combined = build(0, 1, 0, 0);
                assert_eq!(combined.power, single.power * 3, "leader + units 3 and 5");
                assert_eq!(combined.id, 0x320);
                assert_eq!(combined.ep_cost, 77);
            }
            // units outside 3 and 5 contribute nothing
            for slot in [0, 2, 4] {
                reset_unit(0, slot);
            }
            assert_eq!(build(0, 1, 0, 0).power, single.power * 3);
            reset_unit(0, 3);
            assert_eq!(build(0, 1, 0, 0).power, single.power * 2);
        }

        #[test]
        fn equipment_stats_single_unit_combined_attack_needs_the_special_item() {
            let Some(_guard) = setup() else { return };
            let melee = find_weapon(true);
            weapon_unit(melee);
            set_equipment(0, 4, 0, melee);
            set_equipment(0, 1, 0, melee);
            let teammate = build(0, 4, 0, 0).power;
            wr8(SIDE_COMMANDS, 48);
            // an ordinary item on the leader is untouched
            let plain = build(0, 1, 0, 0);
            assert_eq!(plain.id as u32, melee);
            set_equipment(0, 1, 1, 0x56);
            let special_alone = {
                wr8(SIDE_COMMANDS, 0);
                build(0, 1, 1, 0)
            };
            wr8(SIDE_COMMANDS, 48);
            let special = build(0, 1, 1, 0);
            assert_eq!(special.id, 0x322);
            assert_eq!(special.power, special_alone.power + teammate);
        }

        #[test]
        fn equipment_stats_pilot_level_scales_accuracy_unless_pilot_is_inactive() {
            let Some(_guard) = setup() else { return };
            let item = (1..600u32)
                .find(|&i| catalog_flags(i) & 1 == 0 && catalog_power(i) > 0 && rd16(EQUIPMENT_CATALOG + i * 0x18 + 0xC) >= 50)
                .expect("weapon with accuracy");
            weapon_unit(item);
            let unit = unit_addr(0, 0);
            wr8(unit + 0x39, 20); // level the unit's weapons want
            wr8(unit + 0x70 + 0x30, 5); // pilot level
            let weak = build(0, 0, 0, 0).accuracy;
            wr8(unit + 0x70 + 0x30, 20);
            let strong = build(0, 0, 0, 0).accuracy;
            assert!(weak < strong, "a low-level pilot loses accuracy ({weak} vs {strong})");
            // an inactive pilot is ignored entirely: no penalty even at level 5
            wr8(unit + 0x70 + 0x30, 5);
            set_effect(0, 0, 0, 24, 0);
            assert_eq!(build(0, 0, 0, 0).accuracy, strong);
        }

        #[test]
        fn equipment_stats_auxiliary_pilot_adds_level_only_when_assigned_and_active() {
            let Some(_guard) = setup() else { return };
            let item = (1..600u32)
                .find(|&i| catalog_flags(i) & 1 == 0 && catalog_power(i) > 0 && rd16(EQUIPMENT_CATALOG + i * 0x18 + 0xC) >= 50)
                .expect("weapon with accuracy");
            weapon_unit(item);
            let unit = unit_addr(0, 0);
            wr8(unit + 0x39, 20);
            wr8(unit + 0x70 + 0x30, 5);
            wr8(unit + 0xB0 + 0x28, 15); // auxiliary pilot level bonus: 5 + 15 reaches the required 20
            let without = build(0, 0, 0, 0).accuracy;
            wr8(unit + 0x70 + 0x31, 1); // auxiliary pilot assigned but its effect is not active
            assert_eq!(build(0, 0, 0, 0).accuracy, without);
            set_effect(0, 0, 0, 23, 0); // active, but nobody is assigned
            wr8(unit + 0x70 + 0x31, 0);
            assert_eq!(build(0, 0, 0, 0).accuracy, without);
            wr8(unit + 0x70 + 0x31, 1);
            assert!(build(0, 0, 0, 0).accuracy > without, "assigned and active auxiliary pilot raises the level");
            // an inactive main pilot silences the auxiliary pilot too: no accuracy penalty at all
            let penalty_free = {
                wr8(unit + 0x70 + 0x30, 99);
                let a = build(0, 0, 0, 0).accuracy;
                wr8(unit + 0x70 + 0x30, 5);
                a
            };
            set_effect(0, 0, 1, 24, 0);
            assert_eq!(build(0, 0, 0, 0).accuracy, penalty_free);
        }

        // ============================ BuildBattleActionChoices ============================

        const CHOICES: u32 = 0x0203_7314; // equipment slot stride 0xA8C, action stride 0x384
        const CHOICES_SIZE: u32 = 8 * 0xA8C;

        unsafe extern "C" {
            #[link_name = "func_080E8554"]
            fn build_battle_action_choices(side: i32, slot: i32);
        }

        fn action_addr(eq_slot: u32, action: u32) -> u32 { CHOICES + eq_slot * 0xA8C + action * 0x384 }
        fn choice_addr(eq_slot: u32, action: u32, choice: u32) -> u32 { action_addr(eq_slot, action) + 0xC + choice * 0x94 }
        fn target_flags(eq_slot: u32, action: u32, choice: u32, side: u32, unit: u32) -> u16 {
            rd16(choice_addr(eq_slot, action, choice) + 4 + side * 0x48 + unit * 0xC)
        }
        fn dirty_choices() {
            for off in 0..CHOICES_SIZE {
                wr8(CHOICES + off, 0xFF);
            }
        }
        fn catalog_range(item: u32) -> u8 { rd8(EQUIPMENT_CATALOG + item * EQUIPMENT_RECORD_SIZE + 8) }
        fn catalog_area(item: u32) -> u8 { rd8(EQUIPMENT_CATALOG + item * EQUIPMENT_RECORD_SIZE + 9) }

        /// Six active units on each side; side 1 units 1 and 4 are knocked out.
        fn arena() {
            for side in 0..2 {
                for slot in 0..6 {
                    reset_unit(side, slot);
                    wr8(unit_addr(side, slot), 1);
                    wr16(unit_addr(side, slot) + 6, 100);
                }
            }
            for slot in [1, 4] {
                wr16(unit_addr(1, slot) + 4, 8); // flag 8 = knocked out
            }
            for side in 0..2 {
                wr8(SIDE_COMMANDS + side, 0);
            }
        }

        /// Independent model of the row-distance and range rules.
        fn model_in_range(range: u8, attacker_slot: u32, same_side: bool, target: u32) -> bool {
            let distance = if attacker_slot > 5 {
                1
            } else if same_side {
                match (attacker_slot <= 2, target > 2) {
                    (true, false) => 0,
                    (true, true) => 1,
                    (false, true) => 0,
                    (false, false) => 1,
                }
            } else {
                1 + (target > 2) as u32 + (attacker_slot > 2) as u32
            };
            match range {
                0 => distance <= 1,
                1 => distance <= 2,
                2 => distance <= 3,
                3 => distance == 2,
                4 => (2..=3).contains(&distance),
                5 => distance == 3,
                _ => false,
            }
        }

        /// Units the area covers for one target choice (before the active check).
        fn model_covered(area: u8, range: u8, attacker_slot: u32, same_side: bool, tc: u32) -> Vec<u32> {
            let ok = model_in_range(range, attacker_slot, same_side, tc);
            match area {
                0 if ok => vec![tc],
                1 if tc <= 2 && ok => vec![tc, tc + 3],
                2 if tc != 2 && tc != 5 && ok => vec![tc, tc + 1],
                3 if (tc == 0 || tc == 3) && ok => vec![tc, tc + 1, tc + 2],
                4 if tc <= 1 && ok => vec![tc, tc + 1, tc + 3, tc + 4],
                5 if tc == 0 && ok => (0..6).collect(),
                7 if tc == 0 => (0..6).collect(),
                6 if same_side && tc == attacker_slot => vec![tc],
                _ => vec![],
            }
        }

        fn active(side: u32, slot: u32) -> bool { unsafe { is_battle_unit_active(side, slot) != 0 } }

        /// One representative non-passive item for every (area, range, attack/command flags) combination.
        fn representative_items() -> Vec<u32> {
            let mut seen = std::collections::HashSet::new();
            (1..600u32)
                .filter(|&i| {
                    let area = catalog_area(i);
                    catalog_flags(i) & 2 == 0 && area <= 7 && seen.insert((area, catalog_range(i), catalog_flags(i) & 5))
                })
                .collect()
        }

        #[test]
        fn action_choices_match_area_and_range_model_for_every_weapon_shape() {
            let Some(_guard) = setup() else { return };
            let items = representative_items();
            assert!(items.len() >= 10, "catalog should cover many weapon shapes, got {}", items.len());
            let mut areas = std::collections::HashSet::new();
            for (item, a_slot) in items.iter().flat_map(|&i| [0u32, 2, 3, 5].map(|slot| (i, slot))) {
                arena();
                assert!(active(0, a_slot) && !active(1, 1) && active(1, 0), "arena premise");
                set_equipment(0, a_slot, 3, item);
                dirty_choices();
                unsafe { build_battle_action_choices(0, a_slot as i32) };
                let (area, range, flags) = (catalog_area(item), catalog_range(item), catalog_flags(item));
                areas.insert(area);
                let attack = flags & 4 != 0;
                for action in 0..3 {
                    let ctx = format!("slot {a_slot} item {item} area {area} range {range} flags {flags:#x} action {action}");
                    let mut expected_choices = 0u8;
                    for choice in 0..6u32 {
                        let mut expected_count = 0u8;
                        let sides: &[u32] = if area == 7 { &[0, 1] } else if attack { &[1] } else { &[0] };
                        for &side in sides {
                            let covered = model_covered(area, range, a_slot, side == 0, choice);
                            for unit in 0..6u32 {
                                let should = covered.contains(&unit) && active(side, unit);
                                let got = target_flags(3, action, choice, side, unit) != 0;
                                assert_eq!(got, should, "{ctx}: choice {choice} side {side} unit {unit}");
                                expected_count += should as u8;
                            }
                        }
                        for &side in &[0u32, 1] {
                            if !sides.contains(&side) {
                                for unit in 0..6u32 {
                                    assert_eq!(target_flags(3, action, choice, side, unit), 0, "{ctx}: untouched side {side}");
                                }
                            }
                        }
                        assert_eq!(rd8(choice_addr(3, action, choice)), expected_count, "{ctx}: choice {choice} target count");
                        expected_choices += (expected_count != 0) as u8;
                    }
                    assert_eq!(rd8(action_addr(3, action) + 0xA), expected_choices, "{ctx}: choice count");
                }
            }
            assert!(areas.len() >= 6, "areas exercised: {areas:?}");
        }

        #[test]
        fn action_choices_record_stats_and_clear_everything_else() {
            let Some(_guard) = setup() else { return };
            arena();
            let weapon = find_weapon(false);
            let passive = (1..600u32).find(|&i| catalog_flags(i) & 2 != 0).expect("passive item");
            set_equipment(0, 0, 1, weapon);
            set_equipment(0, 0, 2, passive);
            dirty_choices();
            unsafe { build_battle_action_choices(0, 0) };
            for action in 0..3 {
                let stats = build(0, 0, 1, action);
                let a = action_addr(1, action as u32);
                assert_eq!(rd16(a), rd16(STAT_BUFFER + 2), "flags");
                assert_eq!(rd32(a + 4), stats.attributes, "attributes");
                assert_eq!(rd16(a + 8), stats.ep_cost, "ep cost");
                assert!(rd8(a + 0xA) > 0, "a ranged weapon has targets");
            }
            // passive items are skipped: the row is cleared but never filled in
            for action in 0..3 {
                assert_eq!(rd8(action_addr(2, action) + 0xA), 0);
                assert_eq!(rd16(action_addr(2, action)), 0xFFFF, "passive action not recorded");
            }
            // empty slots have no choices and no targets
            for slot in [0u32, 3, 4, 5, 6, 7] {
                for action in 0..3 {
                    assert_eq!(rd8(action_addr(slot, action) + 0xA), 0, "slot {slot}");
                    for choice in 0..6 {
                        assert_eq!(rd8(choice_addr(slot, action, choice)), 0);
                        for side in 0..2 {
                            for unit in 0..6 {
                                assert_eq!(target_flags(slot, action, choice, side, unit), 0);
                            }
                        }
                    }
                }
            }
        }

        #[test]
        fn action_choices_build_for_the_attackers_own_unit_and_slots_four_to_seven() {
            let Some(_guard) = setup() else { return };
            arena();
            let weapon = find_weapon(false);
            set_equipment(0, 2, 7, weapon);
            set_equipment(0, 0, 0, weapon); // a different unit's weapon is ignored
            dirty_choices();
            unsafe { build_battle_action_choices(0, 2) };
            assert!(rd8(action_addr(7, 0) + 0xA) > 0);
            assert_eq!(rd8(action_addr(0, 0) + 0xA), 0);
        }

        /// Restores a patched catalog record on drop, even if an assertion fails.
        struct CatalogPatch { item: u32, saved: [u8; 24] }
        impl CatalogPatch {
            fn new(item: u32, range: u8, area: u8, flags: u16) -> Self {
                let mut saved = [0u8; 24];
                for (i, b) in saved.iter_mut().enumerate() {
                    *b = rd8(EQUIPMENT_CATALOG + item * EQUIPMENT_RECORD_SIZE + i as u32);
                }
                wr8(EQUIPMENT_CATALOG + item * EQUIPMENT_RECORD_SIZE + 8, range);
                wr8(EQUIPMENT_CATALOG + item * EQUIPMENT_RECORD_SIZE + 9, area);
                wr16(EQUIPMENT_CATALOG + item * EQUIPMENT_RECORD_SIZE + 2, flags);
                CatalogPatch { item, saved }
            }
            fn attributes(&self, value: u32) {
                wr32(EQUIPMENT_CATALOG + self.item * EQUIPMENT_RECORD_SIZE + 4, value);
            }
        }
        impl Drop for CatalogPatch {
            fn drop(&mut self) {
                for (i, b) in self.saved.iter().enumerate() {
                    wr8(EQUIPMENT_CATALOG + self.item * EQUIPMENT_RECORD_SIZE + i as u32, *b);
                }
            }
        }

        #[test]
        fn action_choices_match_model_for_shapes_missing_from_the_real_catalog() {
            let Some(_guard) = setup() else { return };
            let item = find_weapon(false);
            // every range kind (including the unused exactly-3) with the unused both-sides area, plus the
            // other areas against exactly-3, from a front and a back attacker
            let shapes: Vec<(u8, u8)> = (0..=5u8).map(|r| (7, r)).chain((0..=6u8).map(|a| (a, 5))).collect();
            for (area, range) in shapes {
                for flags in [0x0004u16, 0x0000] {
                    let _patch = CatalogPatch::new(item, range, area, flags);
                    for a_slot in [0u32, 1, 3, 5] {
                        arena();
                        set_equipment(0, a_slot, 3, item);
                        dirty_choices();
                        unsafe { build_battle_action_choices(0, a_slot as i32) };
                        let attack = flags & 4 != 0;
                        let sides: &[u32] = if area == 7 { &[0, 1] } else if attack { &[1] } else { &[0] };
                        for choice in 0..6u32 {
                            for &side in sides {
                                let covered = model_covered(area, range, a_slot, side == 0, choice);
                                for unit in 0..6u32 {
                                    let should = covered.contains(&unit) && active(side, unit);
                                    assert_eq!(
                                        target_flags(3, 0, choice, side, unit) != 0,
                                        should,
                                        "area {area} range {range} flags {flags:#x} slot {a_slot} choice {choice} side {side} unit {unit}"
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }

        // ================== CalculateBattleHitRate / CalculateBattleDamage ==================

        const ENVIRONMENT_BYTE: u32 = 0x0203_055D; // gBattleSetup[1]; 11 = underwater
        const UNDERWATER: u8 = 11;
        const GUARD_COMMAND: u8 = 49;
        const GUARD_BONUS_TABLE: u32 = BATTLE_STATE + 0xA084; // u16 per side, 148-byte records
        const FLYING: u8 = 0x40;
        const KIND_DEFENSE: u16 = 9;
        const KIND_ARMOR_RATE: u16 = 10;
        const KIND_EVASION_SCORE: u16 = 14;
        const KIND_EVASION_RATE: u16 = 17;
        const KIND_HALF_EVASION_RATE: u16 = 19;
        const KIND_ANTI_AIR: u16 = 22;
        const KIND_MELEE_ANTI_AIR_BONUS: u16 = 30;
        const COND_RADAR: u32 = 0x200;
        const COND_AGAINST_RADAR: u32 = 0x10000;
        const COND_AGAINST_HOMING: u32 = 0x20000;
        const COND_OTHER_EVASION_BIT: u32 = 0x40000;
        const ATTR_WATER: u32 = 0x40;
        const ATTR_ANTI_AIR: u32 = 0x20;
        const ATTR_HOMING: u32 = 0x80;
        const ATTR_IGNORE_DEFENSE: u32 = 0x200;

        unsafe extern "C" {
            #[link_name = "func_080E7C18"]
            fn calculate_battle_hit_rate(a_side: u32, a_slot: u32, eq: u32, action: u32, t_side: u32, t_slot: u32, direct: u32) -> i16;
            #[link_name = "func_080E813C"]
            fn calculate_battle_damage(a_side: u32, a_slot: u32, eq: u32, action: u32, t_side: u32, t_slot: u32, direct: u32) -> i16;
        }

        fn hit(a: (u32, u32), t: (u32, u32), direct: u32) -> i16 {
            unsafe { calculate_battle_hit_rate(a.0, a.1, 0, 0, t.0, t.1, direct) }
        }
        fn damage(a: (u32, u32), t: (u32, u32), direct: u32) -> i16 {
            unsafe { calculate_battle_damage(a.0, a.1, 0, 0, t.0, t.1, direct) }
        }

        /// First ordinary attack weapon whose attributes satisfy `pred`, with moderate accuracy and power.
        fn find_attack(pred: impl Fn(u32) -> bool) -> u32 {
            (1..600u32)
                .find(|&i| {
                    catalog_flags(i) & 7 == 4
                        && catalog_power(i) > 0
                        && catalog_power(i) < 3000
                        && (60..300).contains(&(rd16(EQUIPMENT_CATALOG + i * EQUIPMENT_RECORD_SIZE + 0xC) as i16))
                        && pred(catalog_attributes(i))
                })
                .expect("attack weapon")
        }
        fn plain_attack() -> u32 {
            find_attack(|a| a & (ATTR_WATER | ATTR_ANTI_AIR | ATTR_HOMING | ATTR_IGNORE_DEFENSE | WEAPON_MELEE) == 0)
        }

        /// Six active units a side, the weapon in slot 0 of every unit (so any attacker slot works), side 0 attacking.
        fn duel(item: u32) {
            arena();
            for side in 0..2 {
                for slot in 0..6 {
                    set_equipment(side, slot, 0, item);
                    unit_u8(side, slot, 0x38, 1); // size class 1 has no accuracy modifier
                }
            }
            wr8(ENVIRONMENT_BYTE, 0);
        }
        fn unit_u8(side: u32, slot: u32, off: u32, v: u8) { wr8(unit_addr(side, slot) + off, v) }
        fn unit_u16(side: u32, slot: u32, off: u32, v: u16) { wr16(unit_addr(side, slot) + off, v) }
        fn base_accuracy(item: u32) -> i16 { build(0, 0, 0, 0).accuracy.min(999).max(0) + 0 * item as i16 }

        const A: (u32, u32) = (0, 0);
        const T: (u32, u32) = (1, 0);

        #[test]
        fn hit_rate_baseline_is_the_weapon_accuracy() {
            let Some(_guard) = setup() else { return };
            let item = plain_attack();
            duel(item);
            let accuracy = base_accuracy(item);
            assert!(accuracy >= 60);
            assert_eq!(hit(A, T, 0), accuracy);
            assert_eq!(hit((1, 0), (0, 0), 0), accuracy, "side 1 attackers work too (no stats-address argument)");
        }

        #[test]
        fn hit_rate_target_size_class_adjusts_accuracy() {
            let Some(_guard) = setup() else { return };
            let item = plain_attack();
            duel(item);
            let base = hit(A, T, 0);
            for (size, delta) in [(0u8, -20i16), (1, 0), (2, 10), (3, 25), (4, 30), (5, 0)] {
                unit_u8(1, 0, 0x38, size);
                assert_eq!(hit(A, T, 0), base + delta, "size class {size}");
            }
        }

        #[test]
        fn hit_rate_range_lowers_accuracy_by_row_distance() {
            let Some(_guard) = setup() else { return };
            let item = plain_attack();
            duel(item);
            let base = hit(A, T, 0);
            assert_eq!(hit((0, 0), (1, 3), 0), base - 10, "front attacker, back target: distance 2");
            assert_eq!(hit((0, 3), (1, 0), 0), base - 10, "back attacker, front target: distance 2");
            assert_eq!(hit((0, 3), (1, 3), 0), base - 30, "back vs back: distance 3");
            assert_eq!(hit((0, 0), (0, 1), 0), base, "own side front: distance 0");
        }

        #[test]
        fn hit_rate_evasion_score_gap_and_sensor_softening() {
            let Some(_guard) = setup() else { return };
            let item = plain_attack();
            duel(item);
            let base = hit(A, T, 0);
            unit_u16(0, 0, 0xC, 100);
            assert_eq!(hit(A, T, 0), base + 10, "attacker evasion 100 vs 0: +10");
            unit_u16(0, 0, 0xC, 0);
            unit_u16(1, 0, 0xC, 100);
            assert_eq!(hit(A, T, 0), base - 10, "target evasion 100: -10");
            unit_u16(0, 0, 0x4A, 4);
            assert_eq!(hit(A, T, 0), base - 6, "sensor accuracy softens a deficit");
            unit_u16(0, 0, 0x4A, 25);
            assert_eq!(hit(A, T, 0), base, "but never turns it into a bonus");
            // the sensor only helps when the adjustment is negative
            unit_u16(1, 0, 0xC, 0);
            unit_u16(0, 0, 0xC, 100);
            assert_eq!(hit(A, T, 0), base + 10);
        }

        #[test]
        fn hit_rate_target_evasion_rate_effects() {
            let Some(_guard) = setup() else { return };
            let item = plain_attack();
            duel(item);
            let base = hit(A, T, 0);
            set_effect(1, 0, 0, KIND_EVASION_RATE, 15);
            wr32(effect_addr(1, 0, 0), 0);
            assert_eq!(hit(A, T, 0), base - 15, "unconditional evasion rate");
            set_effect(1, 0, 1, KIND_EVASION_RATE, 4);
            wr32(effect_addr(1, 0, 1), 0);
            assert_eq!(hit(A, T, 0), base - 19, "effects stack");
            // an effect that names some other evasion condition does not apply by default
            wr32(effect_addr(1, 0, 1), COND_OTHER_EVASION_BIT);
            assert_eq!(hit(A, T, 0), base - 15);
            // against-radar effects need an attacker with a radar effect
            wr32(effect_addr(1, 0, 1), COND_AGAINST_RADAR);
            assert_eq!(hit(A, T, 0), base - 15, "no radar on the attacker");
            set_effect(0, 0, 0, 1, 0);
            wr32(effect_addr(0, 0, 0), COND_RADAR);
            assert_eq!(hit(A, T, 0), base - 19, "attacker radar enables it");
            // a radar flag on an empty effect slot does not count
            set_effect(0, 0, 0, 0, 0);
            assert_eq!(hit(A, T, 0), base - 15);
            // effects on other units are ignored
            set_effect(1, 1, 0, KIND_EVASION_RATE, 50);
            wr32(effect_addr(1, 1, 0), 0);
            set_effect(0, 0, 5, KIND_EVASION_RATE, 50);
            assert_eq!(hit(A, T, 0), base - 15);
        }

        #[test]
        fn hit_rate_homing_and_radar_evasion_score_effects() {
            let Some(_guard) = setup() else { return };
            let item = plain_attack();
            duel(item);
            let patch = CatalogPatch::new(item, catalog_range(item), catalog_area(item), catalog_flags(item));
            let base = hit(A, T, 0);
            set_effect(1, 0, 0, KIND_EVASION_SCORE, 50);
            wr32(effect_addr(1, 0, 0), COND_AGAINST_HOMING);
            assert_eq!(hit(A, T, 0), base, "homing-only effect vs non-homing weapon");
            patch.attributes(catalog_attributes(item) | ATTR_HOMING);
            let homing_base = build(0, 0, 0, 0).accuracy;
            assert_eq!(hit(A, T, 0), homing_base - 5, "score +50 is a tenth: -5");
            wr32(effect_addr(1, 0, 0), COND_AGAINST_RADAR);
            assert_eq!(hit(A, T, 0), homing_base, "radar-only effect without attacker radar");
            set_effect(0, 0, 0, 1, 0);
            wr32(effect_addr(0, 0, 0), COND_RADAR);
            assert_eq!(hit(A, T, 0), homing_base - 5);
        }

        #[test]
        fn hit_rate_flying_modifiers() {
            let Some(_guard) = setup() else { return };
            let item = plain_attack();
            duel(item);
            let patch = CatalogPatch::new(item, catalog_range(item), catalog_area(item), catalog_flags(item));
            let base = hit(A, T, 0);
            unit_u8(0, 0, 0x36, FLYING);
            assert_eq!(hit(A, T, 0), base + 20, "a flying attacker against a grounded target");
            unit_u8(1, 0, 0x36, FLYING);
            assert_eq!(hit(A, T, 0), base - 20, "both flying: no bonus, but no anti-air penalty applies");
            unit_u8(0, 0, 0x36, 0);
            assert_eq!(hit(A, T, 0), base - 20, "ground attacker, flying target, no anti-air");
            set_effect(0, 0, 0, KIND_ANTI_AIR, 0);
            assert_eq!(hit(A, T, 0), base, "an anti-air effect removes the penalty");
            set_effect(0, 0, 0, 0, 0);
            patch.attributes(catalog_attributes(item) | ATTR_ANTI_AIR);
            assert_eq!(hit(A, T, 0), base + 0 * 1, "an anti-air weapon removes it too");
        }

        #[test]
        fn hit_rate_melee_anti_air_bonus_and_environment() {
            let Some(_guard) = setup() else { return };
            let item = plain_attack();
            duel(item);
            let patch = CatalogPatch::new(item, catalog_range(item), catalog_area(item), catalog_flags(item));
            let base = hit(A, T, 0);
            // underwater penalises weapons that are not water compatible
            wr8(ENVIRONMENT_BYTE, UNDERWATER);
            assert_eq!(hit(A, T, 0), base - 20);
            wr8(ENVIRONMENT_BYTE, 3);
            assert_eq!(hit(A, T, 0), base);
            // water weapons suffer everywhere but underwater
            patch.attributes(catalog_attributes(item) | ATTR_WATER);
            let water = build(0, 0, 0, 0).accuracy;
            assert_eq!(hit(A, T, 0), water - 20);
            wr8(ENVIRONMENT_BYTE, UNDERWATER);
            assert_eq!(hit(A, T, 0), water);
            wr8(ENVIRONMENT_BYTE, 0);
            // the melee anti-air bonus needs a melee weapon, the effect and a flying target
            patch.attributes(catalog_attributes(item) | WEAPON_MELEE | ATTR_ANTI_AIR | ATTR_WATER);
            let melee = hit(A, T, 0);
            set_effect(0, 0, 0, KIND_MELEE_ANTI_AIR_BONUS, 0);
            assert_eq!(hit(A, T, 0), melee, "target is grounded");
            unit_u8(1, 0, 0x36, FLYING);
            assert_eq!(hit(A, T, 0), melee + 20);
            patch.attributes(catalog_attributes(item) & !WEAPON_MELEE);
            let ranged = hit(A, T, 0);
            set_effect(0, 0, 0, 0, 0);
            assert_eq!(hit(A, T, 0), ranged, "the bonus needs a melee weapon");
            patch.attributes(catalog_attributes(item) | WEAPON_MELEE);
            assert_eq!(hit(A, T, 0), melee);
        }

        #[test]
        fn hit_rate_half_evasion_moves_toward_one_hundred() {
            let Some(_guard) = setup() else { return };
            let item = plain_attack();
            duel(item);
            let base = hit(A, T, 0);
            assert_ne!(base, 100);
            set_effect(1, 0, 0, KIND_HALF_EVASION_RATE, 0);
            let v = base as i32;
            let t = 100 - v;
            assert_eq!(hit(A, T, 0) as i32, v + ((t + (t >> 31)) >> 1));
            set_effect(1, 0, 1, KIND_HALF_EVASION_RATE, 0);
            let v2 = v + ((t + (t >> 31)) >> 1);
            let t2 = 100 - v2;
            assert_eq!(hit(A, T, 0) as i32, v2 + ((t2 + (t2 >> 31)) >> 1), "each effect applies in turn");
            // negative odd gaps round away from zero, exactly as the original's shift does
            unit_u16(1, 0, 0xC, 0);
            set_effect(1, 0, 0, 0, 0);
            set_effect(1, 0, 1, 0, 0);
            set_effect(1, 0, 2, KIND_EVASION_RATE, 0);
            wr32(effect_addr(1, 0, 2), 0);
            set_effect(1, 0, 3, KIND_HALF_EVASION_RATE, 0);
            for drop in [0i16, 1, 2, 3] {
                set_effect(1, 0, 2, KIND_EVASION_RATE, -drop - (base - 150));
                let v = hit(A, T, 0) as i32;
                if v < 100 {
                    continue;
                }
                let plain = {
                    set_effect(1, 0, 3, 0, 0);
                    let p = hit(A, T, 0) as i32;
                    set_effect(1, 0, 3, KIND_HALF_EVASION_RATE, 0);
                    p
                };
                let t = 100 - plain;
                assert_eq!(v, plain + ((t + (t >> 31)) >> 1), "accuracy {plain}");
            }
        }

        #[test]
        fn hit_rate_pilot_evasion_abilities_subtract() {
            let Some(_guard) = setup() else { return };
            let item = plain_attack();
            duel(item);
            let base = hit(A, T, 0);
            let pilot = unit_addr(1, 0) + 0x70;
            for kind in [31u8, 32] {
                wr8(pilot + 8, kind);
                wr16(pilot + 0x12, 7);
                let got = hit(A, T, 0);
                assert!(got == base - 7 || got == base, "kind {kind}: {got} vs {base}");
            }
            wr8(pilot + 8, 31);
            let melee_mod = base - hit(A, T, 0);
            wr8(pilot + 8, 32);
            let ranged_mod = base - hit(A, T, 0);
            assert!(melee_mod + ranged_mod > 0, "at least one of the evasion bonus kinds is read (melee {melee_mod}, ranged {ranged_mod})");
        }

        #[test]
        fn hit_rate_direct_hit_deducts_armor_and_halves() {
            let Some(_guard) = setup() else { return };
            let item = plain_attack();
            duel(item);
            let base = hit(A, T, 0) as i32;
            let direct = |armor: i32| {
                let d = base - armor;
                (((d + (d >> 31)) >> 1).clamp(0, 999)) as i16
            };
            assert_eq!(hit(A, T, 1), direct(0));
            unit_u16(1, 0, 0x48, 11);
            assert_eq!(hit(A, T, 1), direct(11));
            assert_eq!(hit(A, T, 0) as i32, base, "armor does not touch a normal attack");
            unit_u16(1, 0, 0x48, 500);
            assert_eq!(hit(A, T, 1), direct(99), "armor is capped at 99");
            unit_u16(1, 0, 0x48, 0xFFF0);
            assert_eq!(hit(A, T, 1), direct(0), "negative armor is floored at 0");
            // armor-rate effects add when they cover the weapon's type bits
            unit_u16(1, 0, 0x48, 5);
            let types = catalog_attributes(item) & 0x1F;
            set_effect(1, 0, 0, KIND_ARMOR_RATE, 6);
            wr32(effect_addr(1, 0, 0), types << 24);
            assert_eq!(hit(A, T, 1), direct(11));
            wr32(effect_addr(1, 0, 0), (types ^ 0x1F) << 24);
            assert_eq!(hit(A, T, 1), if types == 0 { direct(11) } else { direct(5) }, "a different weapon type");
        }

        #[test]
        fn hit_rate_is_clamped_between_zero_and_999() {
            let Some(_guard) = setup() else { return };
            let item = plain_attack();
            duel(item);
            unit_u16(1, 0, 0xC, 0);
            unit_u16(0, 0, 0xC, 20000);
            assert_eq!(hit(A, T, 0), 999);
            unit_u16(0, 0, 0xC, 0);
            set_effect(1, 0, 0, KIND_EVASION_RATE, 20000);
            wr32(effect_addr(1, 0, 0), 0);
            assert_eq!(hit(A, T, 0), 0);
        }

        #[test]
        fn damage_baseline_and_defense() {
            let Some(_guard) = setup() else { return };
            let item = plain_attack();
            duel(item);
            let power = build(0, 0, 0, 0).power as i32;
            assert!(power > 0);
            assert_eq!(damage(A, T, 0) as i32, power, "no defense");
            unit_u16(1, 0, 0x46, 7);
            assert_eq!(damage(A, T, 0) as i32, power - 7);
            assert_eq!(damage(A, T, 1) as i32, power, "a direct hit ignores defense");
            unit_u16(1, 0, 0x46, power as u16);
            assert_eq!(damage(A, T, 0), 1, "damage is at least 1");
            unit_u16(1, 0, 0x46, power as u16 + 500);
            assert_eq!(damage(A, T, 0), 1);
            assert_eq!(damage((1, 0), (0, 0), 0) as i32, power, "side 1 attackers work too");
        }

        #[test]
        fn damage_is_clamped_and_defense_is_capped() {
            let Some(_guard) = setup() else { return };
            let item = plain_attack();
            duel(item);
            let power = build(0, 0, 0, 0).power as i32;
            unit_u16(1, 0, 0x46, 0xFFFF);
            assert_eq!(damage(A, T, 0) as i32, power, "negative defense is floored at 0");
            unit_u16(1, 0, 0x46, 30000);
            assert_eq!(damage(A, T, 0), 1, "defense is capped at 9999");
            unit_u16(1, 0, 0x46, 0);
            set_effect(0, 0, 0, 15, 20000); // attack power effect
            assert_eq!(build(0, 0, 0, 0).power, 9999, "weapon power is capped at 9999 before damage is computed");
            assert_eq!(damage(A, T, 0), 9999);
            set_effect(0, 0, 0, 15, 9990 - power as i16);
            assert_eq!(damage(A, T, 0), 9990);
        }

        #[test]
        fn damage_defense_effects_need_matching_weapon_types() {
            let Some(_guard) = setup() else { return };
            let item = find_attack(|a| a & 0x0F != 0 && a & (ATTR_WATER | ATTR_IGNORE_DEFENSE) == 0);
            duel(item);
            let power = build(0, 0, 0, 0).power as i32;
            let types = catalog_attributes(item) & 0x1F;
            unit_u16(1, 0, 0x46, 5);
            set_effect(1, 0, 0, KIND_DEFENSE, 20);
            wr32(effect_addr(1, 0, 0), 0);
            assert_eq!(damage(A, T, 0) as i32, power - 5, "an effect naming no weapon type does not cover this weapon");
            wr32(effect_addr(1, 0, 0), types << 24);
            assert_eq!(damage(A, T, 0) as i32, power - 25);
            wr32(effect_addr(1, 0, 0), 0x1F << 24);
            assert_eq!(damage(A, T, 0) as i32, power - 25, "a superset of types covers it");
            set_effect(1, 0, 1, KIND_DEFENSE, 3);
            wr32(effect_addr(1, 0, 1), 0x1F << 24);
            assert_eq!(damage(A, T, 0) as i32, power - 28, "effects stack");
            assert_eq!(damage(A, T, 1) as i32, power, "direct hits skip defense effects");
            // a different kind of effect is not a defense effect
            set_effect(1, 0, 1, KIND_ARMOR_RATE, 3);
            assert_eq!(damage(A, T, 0) as i32, power - 25);
        }

        #[test]
        fn damage_guard_command_adds_defense_even_for_direct_hits() {
            let Some(_guard) = setup() else { return };
            let item = plain_attack();
            duel(item);
            let power = build(0, 0, 0, 0).power as i32;
            wr16(GUARD_BONUS_TABLE, 40);
            wr16(GUARD_BONUS_TABLE + 148, 3);
            assert_eq!(damage(A, T, 0) as i32, power, "side 1 is not guarding");
            wr8(SIDE_COMMANDS + 1, GUARD_COMMAND);
            assert_eq!(damage(A, T, 0) as i32, power - 3, "side 1's record is used for side 1 targets");
            assert_eq!(damage(A, T, 1) as i32, power - 3, "guard applies to direct hits too");
            wr8(SIDE_COMMANDS + 1, 48);
            assert_eq!(damage(A, T, 0) as i32, power, "only command 49 guards");
            wr8(SIDE_COMMANDS, GUARD_COMMAND);
            assert_eq!(damage((1, 0), (0, 0), 0) as i32, (power - 40).max(1), "side 0's record is used for side 0 targets");
        }

        #[test]
        fn damage_ignore_defense_weapons_skip_defense_but_not_guard() {
            let Some(_guard) = setup() else { return };
            let item = plain_attack();
            duel(item);
            let patch = CatalogPatch::new(item, catalog_range(item), catalog_area(item), catalog_flags(item));
            patch.attributes(catalog_attributes(item) | ATTR_IGNORE_DEFENSE);
            let power = build(0, 0, 0, 0).power as i32;
            unit_u16(1, 0, 0x46, 7);
            assert_eq!(damage(A, T, 0) as i32, power);
            wr16(GUARD_BONUS_TABLE + 148, 11);
            wr8(SIDE_COMMANDS + 1, GUARD_COMMAND);
            assert_eq!(damage(A, T, 0) as i32, power - 11);
        }

        #[test]
        fn damage_underwater_halves_power_of_non_water_weapons() {
            let Some(_guard) = setup() else { return };
            let item = plain_attack();
            duel(item);
            let patch = CatalogPatch::new(item, catalog_range(item), catalog_area(item), catalog_flags(item));
            let power = build(0, 0, 0, 0).power as i32;
            wr8(ENVIRONMENT_BYTE, UNDERWATER);
            assert_eq!(damage(A, T, 0) as i32, (power / 2).max(1));
            unit_u16(1, 0, 0x46, 3);
            assert_eq!(damage(A, T, 0) as i32, (power / 2 - 3).max(1), "defense comes off the halved power");
            // an odd power rounds toward zero
            set_effect(0, 0, 0, 15, if power % 2 == 0 { 1 } else { 0 });
            let odd = build(0, 0, 0, 0).power as i32;
            assert_eq!(odd % 2, 1);
            assert_eq!(damage(A, T, 0) as i32, (odd / 2 - 3).max(1));
            // water-compatible weapons keep their power
            patch.attributes(catalog_attributes(item) | ATTR_WATER);
            let water = build(0, 0, 0, 0).power as i32;
            assert_eq!(damage(A, T, 0) as i32, water - 3);
            wr8(ENVIRONMENT_BYTE, 0);
            patch.attributes(catalog_attributes(item) & !ATTR_WATER);
            assert_eq!(damage(A, T, 0) as i32, odd - 3);
        }

        #[test]
        fn damage_melee_anti_air_bonus_adds_power_against_flyers() {
            let Some(_guard) = setup() else { return };
            let item = plain_attack();
            duel(item);
            let patch = CatalogPatch::new(item, catalog_range(item), catalog_area(item), catalog_flags(item));
            patch.attributes(catalog_attributes(item) | WEAPON_MELEE);
            let power = build(0, 0, 0, 0).power as i32;
            set_effect(0, 0, 0, KIND_MELEE_ANTI_AIR_BONUS, 0);
            assert_eq!(damage(A, T, 0) as i32, power, "grounded target");
            unit_u8(1, 0, 0x36, FLYING);
            assert_eq!(damage(A, T, 0) as i32, power + 20);
            set_effect(0, 0, 0, 0, 0);
            assert_eq!(damage(A, T, 0) as i32, power, "needs the effect");
            set_effect(0, 0, 0, KIND_MELEE_ANTI_AIR_BONUS, 0);
            patch.attributes(catalog_attributes(item) & !WEAPON_MELEE);
            assert_eq!(damage(A, T, 0) as i32, build(0, 0, 0, 0).power as i32, "needs a melee weapon");
        }

        #[test]
        fn action_choice_previews_use_real_hit_rate_and_damage_for_both_sides() {
            let Some(_guard) = setup() else { return };
            let item = (1..600u32)
                .find(|&i| {
                    catalog_flags(i) & 7 == 4
                        && catalog_area(i) == 0
                        && catalog_range(i) == 2
                        && catalog_power(i) > 0
                        && catalog_power(i) < 3000
                        && catalog_attributes(i) & ATTR_WATER == 0
                })
                .expect("long-range single-target attack weapon");
            for attacker_side in [0u32, 1] {
                let target_side = attacker_side ^ 1;
                duel(item);
                unit_u16(target_side, 2, 0x46, 6);
                unit_u16(target_side, 2, 0xC, 60);
                unit_u16(attacker_side, 0, 0xC, 130);
                unit_u8(target_side, 2, 0x38, 3);
                dirty_choices();
                unsafe { build_battle_action_choices(attacker_side as i32, 0) };
                let mut checked = 0;
                for choice in 0..6u32 {
                    if catalog_area(item) != 0 || target_flags(0, 0, choice, target_side, choice) == 0 {
                        continue;
                    }
                    let p = choice_addr(0, 0, choice) + 4 + target_side * 0x48 + choice * 0xC;
                    let a = (attacker_side, 0);
                    let t = (target_side, choice);
                    assert_eq!(rd16(p + 2) as i16, hit(a, t, 0), "side {attacker_side} choice {choice}: hit rate");
                    assert_eq!(rd16(p + 4) as i16, damage(a, t, 0), "damage");
                    assert_eq!(rd16(p + 6) as i16, hit(a, t, 1), "direct hit rate");
                    assert_eq!(rd16(p + 8) as i16, damage(a, t, 1), "direct hit damage");
                    checked += 1;
                }
                assert!(checked >= 2, "side {attacker_side}: single-target weapon should preview several units, got {checked}");
            }
        }

        #[test]
        fn hit_rate_evasion_rate_homing_condition_needs_a_homing_weapon() {
            let Some(_guard) = setup() else { return };
            let item = plain_attack();
            duel(item);
            let patch = CatalogPatch::new(item, catalog_range(item), catalog_area(item), catalog_flags(item));
            let base = hit(A, T, 0);
            set_effect(1, 0, 0, KIND_EVASION_RATE, 8);
            wr32(effect_addr(1, 0, 0), COND_AGAINST_HOMING);
            assert_eq!(hit(A, T, 0), base, "non-homing weapon");
            patch.attributes(catalog_attributes(item) | ATTR_HOMING);
            assert_eq!(hit(A, T, 0), build(0, 0, 0, 0).accuracy - 8, "homing weapon");
        }

        #[test]
        fn hit_rate_half_evasion_and_direct_hit_arithmetic_for_high_accuracy() {
            let Some(_guard) = setup() else { return };
            let item = plain_attack();
            duel(item);
            let mut seen = [false; 2];
            for evasion in (500..1000u16).step_by(10) {
                unit_u16(0, 0, 0xC, evasion);
                set_effect(1, 0, 0, 0, 0);
                let plain = hit(A, T, 0) as i32;
                if plain <= 100 || plain >= 999 {
                    continue;
                }
                seen[((plain - 100) & 1) as usize] = true;
                // half evasion: an odd gap below zero rounds away from zero (arithmetic shift)
                set_effect(1, 0, 0, KIND_HALF_EVASION_RATE, 0);
                let t = 100 - plain;
                assert_eq!(hit(A, T, 0) as i32, (plain + ((t + (t >> 31)) >> 1)).clamp(0, 999), "half evasion at {plain}");
                set_effect(1, 0, 0, 0, 0);
                // direct hit: capped armor, then the same halving
                for armor in [0i32, 11, 99, 500] {
                    unit_u16(1, 0, 0x48, armor as u16);
                    let d = plain - armor.min(99);
                    assert_eq!(hit(A, T, 1) as i32, ((d + (d >> 31)) >> 1).clamp(0, 999), "direct hit at {plain}, armor {armor}");
                }
                unit_u16(1, 0, 0x48, 0);
            }
            assert!(seen[0] && seen[1], "both gap parities should have been exercised: {seen:?}");
        }

        // ======================= IsBattleCombinationFormationValid =======================

        const FORMATION_TABLE: u32 = 0x087A_2854; // 8 rules of 7 bytes: mode, then six model ids
        const KNOCKED_OUT: u16 = 8;

        unsafe extern "C" {
            #[link_name = "func_080C0C54"]
            fn is_battle_combination_formation_valid(recipe: i32, side: i32, first_slot: i32) -> i32;
        }

        fn rule_mode(recipe: u32) -> u8 { rd8(FORMATION_TABLE + recipe * 7) }
        fn rule_models(recipe: u32) -> [u8; 6] {
            let mut models = [0u8; 6];
            for (i, m) in models.iter_mut().enumerate() {
                *m = rd8(FORMATION_TABLE + recipe * 7 + 1 + i as u32);
            }
            models
        }
        fn formation(recipe: u32, side: u32, first: u32) -> i32 {
            unsafe { is_battle_combination_formation_valid(recipe as i32, side as i32, first as i32) }
        }
        fn clear_units() {
            for side in 0..2 {
                for slot in 0..6 {
                    reset_unit(side, slot);
                }
            }
        }
        fn place(side: u32, slot: u32, model: u8) {
            wr8(unit_addr(side, slot), model);
            wr16(unit_addr(side, slot) + 4, 0);
        }
        fn knock_out(side: u32, slot: u32) { wr16(unit_addr(side, slot) + 4, KNOCKED_OUT) }

        /// A valid layout for the recipe starting at `first`: (slot, model, required) triples.
        fn valid_layout(recipe: u32, first: u32) -> Vec<(u32, u8, bool)> {
            let m = rule_models(recipe);
            match rule_mode(recipe) {
                0 => (0..3).filter(|&i| m[i] != 0).map(|i| (first + i as u32, m[i], true)).collect(),
                1 => vec![(first, m[0], true), (first + 3, m[1], true)],
                2 => vec![(first, m[0], true), (first + 1, m[1], true), (first + 3, m[2], true), (first + 4, m[3], true)],
                3 => vec![(1, m[0], true), (first, m[1], true), (first - 1, m[2], false)],
                4 => (0..6).map(|i| (first + i as u32, m[i], true)).collect(),
                other => panic!("unexpected mode {other}"),
            }
        }
        fn start_slots(recipe: u32) -> Vec<u32> {
            match rule_mode(recipe) {
                0 => (0..=3).collect(),
                1 => (0..=2).collect(),
                2 => (0..=1).collect(),
                3 => vec![4, 5],
                _ => vec![0],
            }
        }

        #[test]
        fn formation_table_has_the_modes_the_tests_cover() {
            let Some(_guard) = setup() else { return };
            let modes: std::collections::BTreeSet<u8> = (0..8).map(rule_mode).collect();
            assert_eq!(modes.into_iter().collect::<Vec<_>>(), vec![0, 1, 2, 3, 4], "every formation mode appears in the ROM table");
        }

        #[test]
        fn formation_accepts_the_recipes_own_units_from_every_start_slot() {
            let Some(_guard) = setup() else { return };
            for recipe in 0..8u32 {
                for first in start_slots(recipe) {
                    for side in [0u32, 1] {
                        clear_units();
                        for (slot, model, _) in valid_layout(recipe, first) {
                            place(side, slot, model);
                        }
                        assert_eq!(formation(recipe, side, first), 1, "recipe {recipe} from slot {first} on side {side}");
                        assert_eq!(formation(recipe, side ^ 1, first), 0, "recipe {recipe}: the other side has no units");
                    }
                }
            }
        }

        #[test]
        fn formation_rejects_missing_wrong_or_knocked_out_units() {
            let Some(_guard) = setup() else { return };
            for recipe in 0..8u32 {
                for first in start_slots(recipe) {
                    let layout = valid_layout(recipe, first);
                    for &(target_slot, _, required) in &layout {
                        if !required {
                            continue;
                        }
                        let build = || {
                            clear_units();
                            for &(slot, model, _) in &layout {
                                place(0, slot, model);
                            }
                        };
                        build();
                        knock_out(0, target_slot);
                        assert_eq!(formation(recipe, 0, first), 0, "recipe {recipe} first {first}: slot {target_slot} knocked out");
                        build();
                        reset_unit(0, target_slot);
                        assert_eq!(formation(recipe, 0, first), 0, "recipe {recipe} first {first}: slot {target_slot} empty");
                        build();
                        wr8(unit_addr(0, target_slot), 250);
                        assert_eq!(formation(recipe, 0, first), 0, "recipe {recipe} first {first}: slot {target_slot} wrong model");
                    }
                }
            }
        }

        #[test]
        fn formation_accepts_any_arrangement_of_a_claim_recipes_models_but_not_repeats() {
            let Some(_guard) = setup() else { return };
            for recipe in 0..8u32 {
                let mode = rule_mode(recipe);
                if ![0u8, 2, 4].contains(&mode) {
                    continue;
                }
                let first = start_slots(recipe)[0];
                let layout = valid_layout(recipe, first);
                let slots: Vec<u32> = layout.iter().map(|l| l.0).collect();
                let mut models: Vec<u8> = layout.iter().map(|l| l.1).collect();
                // reversed order: the units are interchangeable among the recipe's models
                models.reverse();
                clear_units();
                for (&slot, &model) in slots.iter().zip(&models) {
                    place(0, slot, model);
                }
                assert_eq!(formation(recipe, 0, first), 1, "recipe {recipe}: models in reverse order");
                // using one model twice (so another is missing) is rejected
                clear_units();
                for (&slot, &model) in slots.iter().zip(&models) {
                    place(0, slot, model);
                }
                wr8(unit_addr(0, slots[1]), models[0]);
                assert_eq!(formation(recipe, 0, first), 0, "recipe {recipe}: a repeated model");
            }
        }

        #[test]
        fn formation_pair_mode_needs_each_model_in_its_own_row() {
            let Some(_guard) = setup() else { return };
            let recipe = (0..8).find(|&r| rule_mode(r) == 1).unwrap();
            let m = rule_models(recipe);
            clear_units();
            place(0, 0, m[1]);
            place(0, 3, m[0]);
            assert_eq!(formation(recipe, 0, 0), 0, "front and rear models are not interchangeable");
        }

        #[test]
        fn formation_consecutive_mode_ignores_slots_past_the_recipe_and_extra_units() {
            let Some(_guard) = setup() else { return };
            let recipe = (0..8).find(|&r| rule_mode(r) == 0).unwrap();
            let layout = valid_layout(recipe, 0);
            clear_units();
            for &(slot, model, _) in &layout {
                place(0, slot, model);
            }
            for slot in layout.len() as u32..6 {
                place(0, slot, 250);
            }
            assert_eq!(formation(recipe, 0, 0), 1, "units beyond the recipe's size are ignored");
        }

        #[test]
        fn formation_host_mode_rear_rules() {
            let Some(_guard) = setup() else { return };
            let recipe = (0..8).find(|&r| rule_mode(r) == 3).unwrap();
            let m = rule_models(recipe);
            let host = |first_model: u8, second: Option<(u32, u8)>, first_slot: u32| {
                clear_units();
                place(0, 1, m[0]);
                place(0, first_slot, first_model);
                if let Some((slot, model)) = second {
                    place(0, slot, model);
                }
                formation(recipe, 0, first_slot)
            };
            assert_eq!(host(m[1], Some((4, m[2])), 5), 1, "models 1 and 2 together");
            assert_eq!(host(m[1], None, 5), 0, "model 1 alone is not enough");
            assert_eq!(host(m[2], None, 5), 0, "model 2 alone is not enough");
            assert_eq!(host(m[3], None, 5), 1, "model 3 alone is enough");
            assert_eq!(host(m[4], None, 5), 1, "model 4 alone is enough");
            assert_eq!(host(m[3], Some((4, 250)), 5), 1, "an unrelated middle unit is ignored");
            assert_eq!(host(250, Some((4, m[3])), 5), 0, "the start slot's own unit must belong to the recipe");
            assert_eq!(host(m[3], Some((4, m[1])), 5), 1);
            // knocked-out middle unit is skipped; a knocked-out start slot is not
            clear_units();
            place(0, 1, m[0]);
            place(0, 5, m[3]);
            place(0, 4, 250);
            knock_out(0, 4);
            assert_eq!(formation(recipe, 0, 5), 1);
            knock_out(0, 5);
            assert_eq!(formation(recipe, 0, 5), 0);
            // the start slot must be in the rear row, and the host must be unit 1
            clear_units();
            place(0, 1, m[0]);
            place(0, 2, m[3]);
            assert_eq!(formation(recipe, 0, 2), 0, "slot 2 is in the front row");
            clear_units();
            place(0, 1, 250);
            place(0, 5, m[3]);
            assert_eq!(formation(recipe, 0, 5), 0, "wrong host model");
            clear_units();
            place(0, 5, m[3]);
            assert_eq!(formation(recipe, 0, 5), 0, "no host");
            // a start slot of 3 only looks at slot 3 itself
            assert_eq!(host(m[3], None, 3), 1);
            assert_eq!(host(m[1], Some((3, m[2])), 4), 1, "slots from the start slot down to 3 are all considered");
            assert_eq!(host(m[1], Some((5, m[2])), 4), 0, "a unit past the start slot is not considered");
        }

        #[test]
        fn formation_unknown_mode_returns_the_recipe_id() {
            let Some(_guard) = setup() else { return };
            let recipe = 3u32;
            let saved = rd8(FORMATION_TABLE + recipe * 7);
            wr8(FORMATION_TABLE + recipe * 7, 9);
            clear_units();
            let got = formation(recipe, 0, 0);
            wr8(FORMATION_TABLE + recipe * 7, saved);
            assert_eq!(got, recipe as i32);
        }

        /// Overwrites one formation rule for a test and restores it on drop.
        struct RuleGuard { recipe: u32, saved: [u8; 7] }
        impl RuleGuard {
            fn patch(recipe: u32, mode: u8, models: [u8; 6]) -> Self {
                let mut saved = [0u8; 7];
                for (i, b) in saved.iter_mut().enumerate() {
                    *b = rd8(FORMATION_TABLE + recipe * 7 + i as u32);
                }
                wr8(FORMATION_TABLE + recipe * 7, mode);
                for (i, m) in models.iter().enumerate() {
                    wr8(FORMATION_TABLE + recipe * 7 + 1 + i as u32, *m);
                }
                RuleGuard { recipe, saved }
            }
        }
        impl Drop for RuleGuard {
            fn drop(&mut self) {
                for (i, b) in self.saved.iter().enumerate() {
                    wr8(FORMATION_TABLE + self.recipe * 7 + i as u32, *b);
                }
            }
        }

        #[test]
        fn formation_consecutive_mode_checks_up_to_three_units_and_stops_at_an_empty_model() {
            let Some(_guard) = setup() else { return };
            let _rule = RuleGuard::patch(0, 0, [10, 11, 12, 0, 0, 0]);
            clear_units();
            place(0, 0, 10);
            place(0, 1, 11);
            assert_eq!(formation(0, 0, 0), 0, "a three-model recipe needs its third unit");
            place(0, 2, 12);
            assert_eq!(formation(0, 0, 0), 1);
            // an empty entry ends the model scan: a unit whose model sits behind it is not recognised
            let _gap = RuleGuard::patch(0, 0, [10, 11, 12, 0, 13, 0]);
            clear_units();
            place(0, 0, 10);
            place(0, 1, 11);
            place(0, 2, 13);
            assert_eq!(formation(0, 0, 0), 0, "model 13 sits behind an empty entry");
        }

        #[test]
        fn formation_host_mode_needs_an_active_start_slot_unit_even_if_others_qualify() {
            let Some(_guard) = setup() else { return };
            let recipe = (0..8).find(|&r| rule_mode(r) == 3).unwrap();
            let m = rule_models(recipe);
            clear_units();
            place(0, 1, m[0]);
            place(0, 4, m[3]);
            assert_eq!(formation(recipe, 0, 5), 0, "slot 5 is empty even though slot 4 qualifies");
            assert_eq!(formation(recipe, 0, 4), 1, "but starting at slot 4 it works");
        }

        // ================== Deck command requirements (SelectPlayerBattleDeckCommand) ==================

        const FAIL_NONE: u32 = 0;
        const FAIL_PROTAGONIST: u32 = 1;
        const FAIL_DESTROYED_UNIT: u32 = 2;
        const FAIL_REAR_UNIT: u32 = 3;
        const FAIL_STRATEGY_1_PERIOD: u32 = 4;
        const FAIL_STRATEGY_1: u32 = 5;
        const FAIL_STRATEGY_2: u32 = 6;
        const FAIL_STRATEGY_3: u32 = 7;
        const FAIL_ARENA: u32 = 8;
        const FAIL_VAN: u32 = 9;
        const FAIL_FIONA: u32 = 10;
        const FAIL_JUNO: u32 = 11;
        const FAIL_RULE: u32 = 12;
        const FAIL_FORMATION: u32 = 13;
        const FAIL_FORMATION_PERIOD: u32 = 14;
        const FAIL_RANGED: u32 = 15;
        const FAIL_GRAVITY_GUN: u32 = 16;
        const FAIL_WHALE_KING: u32 = 17;
        const BATTLE_SETUP: u32 = 0x0203_055C;
        const WHALE_KING_LOCK: u32 = 0x0203_0664;
        const GRAVITY_GUN_ITEM: u16 = 86;
        const NO_ORGANOID_RULE_BIT: u32 = 1 << 22;

        unsafe extern "C" {
            #[link_name = "GetDeckCommandRequirementFailure"]
            fn deck_command_requirement_failure(command: u8, stats: usize) -> u32;
        }

        fn failure(command: u8) -> u32 { unsafe { deck_command_requirement_failure(command, STAT_BUFFER as usize) } }

        /// Six active player units (zoid id 1, no pilot), a calm environment and no special rules.
        fn deck_arena() {
            arena();
            for slot in 0..6 {
                unit_u8(0, slot, 0x70, 0);
            }
            wr32(BATTLE_RULE_WORD, 0);
            for i in 0..8 {
                wr8(BATTLE_SETUP + 1 + i, 0);
            }
            wr8(WHALE_KING_LOCK, 0);
        }
        fn set_pilot(side: u32, slot: u32, pilot_id: u8) { unit_u8(side, slot, 0x70, pilot_id) }
        fn give_ability(side: u32, slot: u32, kind: u8) {
            wr8(unit_addr(side, slot) + 0x70 + 8, kind);
            wr16(unit_addr(side, slot) + 0x70 + 0x12, 1);
        }

        #[test]
        fn deck_commands_without_requirements_are_always_usable() {
            let Some(_guard) = setup() else { return };
            deck_arena();
            clear_units();
            for command in [1u8, 2, 3, 6, 7, 9, 13, 20, 32, 35, 36, 49, 52, 200] {
                assert_eq!(failure(command), FAIL_NONE, "command {command}");
            }
        }

        #[test]
        fn deck_commands_needing_the_protagonist() {
            let Some(_guard) = setup() else { return };
            for command in [4u8, 33] {
                deck_arena();
                assert_eq!(failure(command), FAIL_PROTAGONIST, "command {command}: nobody has the protagonist's pilot id");
                set_pilot(0, 2, 1);
                assert_eq!(failure(command), FAIL_NONE);
                knock_out(0, 2);
                assert_eq!(failure(command), FAIL_PROTAGONIST, "a knocked-out protagonist does not count");
                knock_out_clear(0, 2);
                set_pilot(0, 2, 0);
                set_pilot(1, 2, 1);
                assert_eq!(failure(command), FAIL_PROTAGONIST, "the opponent's pilot does not count");
                set_pilot(0, 5, 1);
                assert_eq!(failure(command), FAIL_NONE, "any slot works");
            }
        }
        fn knock_out_clear(side: u32, slot: u32) { wr16(unit_addr(side, slot) + 4, 0) }

        #[test]
        fn deck_command_the_brave_needs_the_protagonist_and_a_destroyed_unit() {
            let Some(_guard) = setup() else { return };
            deck_arena();
            assert_eq!(failure(5), FAIL_PROTAGONIST);
            set_pilot(0, 0, 1);
            assert_eq!(failure(5), FAIL_DESTROYED_UNIT);
            // an unoccupied slot is not a destroyed unit; a knocked-out one is
            reset_unit(0, 4);
            wr16(unit_addr(0, 4) + 4, 8);
            assert_eq!(failure(5), FAIL_DESTROYED_UNIT, "empty slot with the flag set");
            wr8(unit_addr(0, 4), 1);
            assert_eq!(failure(5), FAIL_NONE, "a destroyed unit can be revived");
            // the protagonist must still be active
            knock_out(0, 0);
            assert_eq!(failure(5), FAIL_PROTAGONIST);
        }

        #[test]
        fn deck_command_logistics_support_needs_a_rear_unit() {
            let Some(_guard) = setup() else { return };
            deck_arena();
            assert_eq!(failure(8), FAIL_NONE);
            for slot in 3..6 {
                knock_out(0, slot);
            }
            assert_eq!(failure(8), FAIL_REAR_UNIT, "front row alone is not enough");
            knock_out_clear(0, 5);
            assert_eq!(failure(8), FAIL_NONE, "any single rear unit will do");
        }

        #[test]
        fn deck_strategy_commands_need_a_pilot_with_the_matching_ability() {
            let Some(_guard) = setup() else { return };
            // (commands, ability kind, failure code)
            let groups: [(&[u8], u8, u32); 3] = [
                (&[24, 25, 26], 17, FAIL_STRATEGY_1_PERIOD),
                (&[29, 30, 31], 18, FAIL_STRATEGY_2),
                (&[27, 28], 19, FAIL_STRATEGY_3),
            ];
            for (commands, ability, fail) in groups {
                for &command in commands {
                    deck_arena();
                    assert_eq!(failure(command), fail, "command {command}: no strategist");
                    give_ability(0, 3, ability);
                    assert_eq!(failure(command), FAIL_NONE, "command {command}");
                    knock_out(0, 3);
                    assert_eq!(failure(command), fail, "a knocked-out strategist does not count");
                    knock_out_clear(0, 3);
                    // other strategy kinds and the opponent's strategist do not help
                    wr8(unit_addr(0, 3) + 0x70 + 8, ability ^ 1);
                    assert_eq!(failure(command), fail, "command {command}: wrong strategy kind");
                    wr8(unit_addr(0, 3) + 0x70 + 8, 0);
                    give_ability(1, 3, ability);
                    assert_eq!(failure(command), fail, "the opponent's strategist does not count");
                }
            }
        }

        #[test]
        fn deck_strategy_one_commands_are_refused_during_arena_fights() {
            let Some(_guard) = setup() else { return };
            deck_arena();
            give_ability(0, 0, 17);
            for command in [24u8, 25, 26] {
                for kind in 0..=12u8 {
                    wr8(BATTLE_SETUP + 5, kind);
                    let expected = if (7..=9).contains(&kind) { FAIL_ARENA } else { FAIL_NONE };
                    assert_eq!(failure(command), expected, "command {command}, arena kind {kind}");
                }
            }
            // the other strategy tiers do not care about arenas
            deck_arena();
            give_ability(0, 0, 18);
            give_ability(0, 1, 19);
            wr8(BATTLE_SETUP + 5, 8);
            for command in [27u8, 28, 29, 30, 31] {
                assert_eq!(failure(command), FAIL_NONE, "command {command}");
            }
        }

        #[test]
        fn deck_command_airraid_needs_a_strategist_and_a_reachable_whale_king() {
            let Some(_guard) = setup() else { return };
            deck_arena();
            assert_eq!(failure(44), FAIL_STRATEGY_1);
            give_ability(0, 1, 17);
            assert_eq!(failure(44), FAIL_NONE);
            wr8(BATTLE_SETUP + 5, 7);
            assert_eq!(failure(44), FAIL_ARENA);
            wr8(BATTLE_SETUP + 5, 0);
            wr8(BATTLE_SETUP + 1, 13);
            assert_eq!(failure(44), FAIL_NONE, "environments up to 13 are fine");
            wr8(BATTLE_SETUP + 1, 14);
            assert_eq!(failure(44), FAIL_WHALE_KING);
            wr8(BATTLE_SETUP + 1, 0);
            wr8(WHALE_KING_LOCK, 1);
            assert_eq!(failure(44), FAIL_WHALE_KING, "the Whale King is busy");
        }

        #[test]
        fn deck_command_fionas_prayer() {
            let Some(_guard) = setup() else { return };
            deck_arena();
            assert_eq!(failure(37), FAIL_VAN);
            for van in [14u8, 22] {
                deck_arena();
                set_pilot(0, 2, van);
                assert_eq!(failure(37), FAIL_NONE, "van pilot {van}");
                knock_out(0, 2);
                assert_eq!(failure(37), FAIL_VAN, "a knocked-out Van does not count");
            }
            deck_arena();
            set_pilot(0, 2, 14);
            for fiona in [15u8, 23] {
                set_pilot(0, 4, fiona);
                assert_eq!(failure(37), FAIL_FIONA, "Fiona pilot {fiona} already present");
            }
            knock_out(0, 4);
            assert_eq!(failure(37), FAIL_NONE, "a knocked-out Fiona does not block it");
            set_pilot(0, 4, 0);
            knock_out_clear(0, 4);
            wr32(BATTLE_RULE_WORD, NO_ORGANOID_RULE_BIT);
            assert_eq!(failure(37), FAIL_RULE);
            wr32(BATTLE_RULE_WORD, 0);
            assert_eq!(failure(37), FAIL_NONE);
        }

        #[test]
        fn deck_command_junos_prayer() {
            let Some(_guard) = setup() else { return };
            deck_arena();
            assert_eq!(failure(38), FAIL_PROTAGONIST);
            set_pilot(0, 0, 1);
            assert_eq!(failure(38), FAIL_NONE);
            for juno in [2u8, 96, 97] {
                set_pilot(0, 3, juno);
                assert_eq!(failure(38), FAIL_JUNO, "Juno pilot {juno} already present");
            }
            knock_out(0, 3);
            assert_eq!(failure(38), FAIL_NONE);
            set_pilot(0, 3, 0);
            knock_out_clear(0, 3);
            wr32(BATTLE_RULE_WORD, NO_ORGANOID_RULE_BIT);
            assert_eq!(failure(38), FAIL_RULE);
        }

        /// (command, recipe, start slots the command accepts)
        const GATTAI_COMMANDS: [(u8, u32, &[u32]); 8] = [
            (39, 0, &[0, 1, 3, 4]),
            (40, 1, &[0, 1]),
            (41, 2, &[0, 1]),
            (42, 3, &[0]),
            (43, 6, &[3, 4, 5]),
            (45, 4, &[0, 1, 2]),
            (50, 5, &[0, 1, 2]),
            (51, 7, &[0, 1, 3, 4]),
        ];

        #[test]
        fn deck_gattai_commands_accept_exactly_their_listed_start_slots() {
            let Some(_guard) = setup() else { return };
            for (command, recipe, accepted) in GATTAI_COMMANDS {
                deck_arena();
                clear_units();
                assert_eq!(failure(command), FAIL_FORMATION, "command {command}: no units at all");
                for first in 0..6u32 {
                    let layout = match rule_mode(recipe) {
                        0 if first <= 4 => valid_layout(recipe, first),
                        1 if first <= 2 => valid_layout(recipe, first),
                        2 if first <= 1 => valid_layout(recipe, first),
                        3 if first >= 3 => {
                            // host mode also works from slot 3 with a single qualifying rear unit
                            let m = rule_models(recipe);
                            vec![(1, m[0], true), (first, m[3], true)]
                        }
                        4 if first == 0 => valid_layout(recipe, first),
                        _ => continue,
                    };
                    clear_units();
                    for (slot, model, _) in layout {
                        place(0, slot, model);
                    }
                    let expected = if accepted.contains(&first) { FAIL_NONE } else { FAIL_FORMATION };
                    assert_eq!(failure(command), expected, "command {command} (recipe {recipe}), formation starting at slot {first}");
                }
            }
        }

        #[test]
        fn deck_gattai_commands_check_the_players_side_only() {
            let Some(_guard) = setup() else { return };
            deck_arena();
            clear_units();
            for (slot, model, _) in valid_layout(7, 0) {
                place(1, slot, model);
            }
            assert_eq!(failure(51), FAIL_FORMATION, "an opponent's formation does not count");
        }

        #[test]
        fn deck_arrow_phalanx_needs_units_in_slots_one_three_and_five() {
            let Some(_guard) = setup() else { return };
            deck_arena();
            assert_eq!(failure(46), FAIL_NONE);
            for slot in [1u32, 3, 5] {
                knock_out(0, slot);
                assert_eq!(failure(46), FAIL_FORMATION_PERIOD, "slot {slot} knocked out");
                knock_out_clear(0, slot);
            }
            for slot in [0u32, 2, 4] {
                knock_out(0, slot);
                assert_eq!(failure(46), FAIL_NONE, "slot {slot} is not part of the line");
                knock_out_clear(0, slot);
            }
        }

        #[test]
        fn deck_th_phalanx_needs_a_ranged_weapon_on_units_zero_two_and_four() {
            let Some(_guard) = setup() else { return };
            let ranged = find_weapon(false);
            let melee = find_weapon(true);
            let command_item = (1..600u32).find(|&i| catalog_flags(i) & 2 == 0 && catalog_flags(i) & 1 != 0).expect("command item");
            let equip = |slot: u32, eq: u32, item: u32| set_equipment(0, slot, eq, item);
            let fresh = || {
                deck_arena();
                for slot in 0..6 {
                    for eq in 0..8 {
                        equip(slot, eq, 0);
                    }
                }
                for slot in [0u32, 2, 4] {
                    equip(slot, 5, ranged);
                }
            };
            fresh();
            assert_eq!(failure(47), FAIL_NONE, "a ranged weapon in any slot, on each line unit");
            for slot in [0u32, 2, 4] {
                fresh();
                equip(slot, 5, melee);
                assert_eq!(failure(47), FAIL_RANGED, "unit {slot} has only a melee weapon");
                equip(slot, 5, command_item);
                assert_eq!(failure(47), FAIL_RANGED, "unit {slot} has only a command item");
                equip(slot, 5, 0);
                assert_eq!(failure(47), FAIL_RANGED, "unit {slot} has nothing");
                equip(slot, 7, ranged);
                assert_eq!(failure(47), FAIL_NONE, "unit {slot}: the last equipment slot counts");
                fresh();
                equip(slot, 0, melee);
                assert_eq!(failure(47), FAIL_NONE, "unit {slot}: a melee weapon next to a ranged one is fine");
                fresh();
                knock_out(0, slot);
                assert_eq!(failure(47), FAIL_FORMATION, "unit {slot} knocked out");
            }
            fresh();
            for slot in [1u32, 3, 5] {
                knock_out(0, slot);
            }
            assert_eq!(failure(47), FAIL_NONE, "units 1, 3 and 5 are not part of the line");
        }

        #[test]
        fn deck_cannon_phalanx_needs_the_cannon_zoid_a_small_unit_and_a_gravity_gun() {
            let Some(_guard) = setup() else { return };
            let fresh = || {
                deck_arena();
                wr8(unit_addr(0, 1), 48);
                unit_u8(0, 4, 0x38, 2);
                for eq in 0..8 {
                    set_equipment(0, 1, eq, 0);
                }
                set_equipment(0, 1, 2, GRAVITY_GUN_ITEM as u32);
            };
            fresh();
            assert_eq!(failure(48), FAIL_NONE);
            wr8(unit_addr(0, 1), 140);
            assert_eq!(failure(48), FAIL_NONE, "the other cannon model");
            wr8(unit_addr(0, 1), 49);
            assert_eq!(failure(48), FAIL_FORMATION, "wrong zoid");
            fresh();
            knock_out(0, 1);
            assert_eq!(failure(48), FAIL_FORMATION, "cannon unit knocked out");
            fresh();
            knock_out(0, 4);
            assert_eq!(failure(48), FAIL_FORMATION, "unit 4 knocked out");
            fresh();
            unit_u8(0, 4, 0x38, 3);
            assert_eq!(failure(48), FAIL_FORMATION, "unit 4 too large");
            unit_u8(0, 4, 0x38, 0);
            assert_eq!(failure(48), FAIL_NONE);
            for eq in 0..3 {
                fresh();
                set_equipment(0, 1, 2, 0);
                set_equipment(0, 1, eq, GRAVITY_GUN_ITEM as u32);
                assert_eq!(failure(48), FAIL_NONE, "gravity gun in equipment slot {eq}");
            }
            fresh();
            set_equipment(0, 1, 2, 0);
            set_equipment(0, 1, 3, GRAVITY_GUN_ITEM as u32);
            assert_eq!(failure(48), FAIL_GRAVITY_GUN, "only the first three slots are checked");
            set_equipment(0, 1, 3, 0);
            assert_eq!(failure(48), FAIL_GRAVITY_GUN);
            // a gravity gun on another unit does not help
            set_equipment(0, 4, 0, GRAVITY_GUN_ITEM as u32);
            assert_eq!(failure(48), FAIL_GRAVITY_GUN);
        }

        // ======================= RollBattleActionOutcomes =======================

        const SELECTION: u32 = BATTLE_STATE + 0xA1AF;
        const CHOICE_OFFSET: u32 = 0xC;
        const CHOICE_STRIDE: u32 = 0x94;
        const GUARD_TABLE: u32 = BATTLE_STATE + 0xA084;
        const ACTIVE_SIDE: u32 = BATTLE_STATE + 0x27A4;
        const ACTIVE_PILOT: u32 = BATTLE_STATE + 0x27AC;

        unsafe extern "C" {
            #[link_name = "func_080E9998"]
            fn roll_battle_action_outcomes();
            #[link_name = "func_080E7AE0"]
            fn find_active_auxiliary_effect_value(side: i32, slot: i32, kind: i32) -> i32;
            fn native_test_set_rng_script(values: *const i32, count: u32);
            fn native_test_rng_script_remaining() -> u32;
        }

        /// Random() value whose `(r * 200) >> 16` equals `roll` (0..=99).
        fn r_roll(roll: i32) -> i32 { roll * 328 }
        const R_VARIANT_0: i32 = 0;
        const R_VARIANT_2: i32 = 21846;
        /// Status-resistance roll that is not resisted when the target's DCP equals the damage.
        const R_NO_RESIST: i32 = 16384;

        fn script(values: &[i32]) { unsafe { native_test_set_rng_script(values.as_ptr(), values.len() as u32) } }
        fn unconsumed() -> u32 { unsafe { native_test_rng_script_remaining() } }

        fn preview_addr(slot: u32, index: u32, choice: u32, side: u32, unit: u32) -> u32 {
            action_addr(slot, index) + CHOICE_OFFSET + choice * CHOICE_STRIDE + 4 + side * 72 + unit * 12
        }
        fn outcome(index: u32, side: u32, unit: u32) -> u8 { rd8(SELECTION + 7 + index * 12 + side * 6 + unit) }

        /// One selected action (equipment slot 0, target choice 0) hitting only player unit 0:
        /// hit rate `hit`, direct-hit rate `direct`, a valid target, nothing else active.
        fn roll_arena(hit: u16, direct: u16) {
            arena();
            for off in 0..0x2000 { wr8(CHOICES + off, 0); }
            for off in 0..0x80 { wr8(SELECTION + off, 0); }
            for side in 0..2 { for slot in 0..6 { reset_unit(side, slot); } }
            for i in 0..2 { wr8(SIDE_COMMANDS + i, 0); }
            wr8(GUARD_TABLE, 0xFF);
            wr8(GUARD_TABLE + 0x94, 0xFF);
            wr32(ACTIVE_PILOT, unit_addr(1, 0) + 0x70);
            wr16(unit_addr(0, 0) + 0x3C, 10); // dcp equals the damage below, so freeze is only resisted on a low roll
            wr8(SELECTION, 1);                         // one action
            wr8(action_addr(0, 0) + 0xA, 1);           // one target choice
            wr8(action_addr(0, 0) + CHOICE_OFFSET, 1); // choice has targets
            wr16(preview_addr(0, 0, 0, 0, 0), 1);      // target valid
            wr16(preview_addr(0, 0, 0, 0, 0) + 2, hit);
            wr16(preview_addr(0, 0, 0, 0, 0) + 6, direct);
            wr16(preview_addr(0, 0, 0, 0, 0) + 4, 10);
            wr16(preview_addr(0, 0, 0, 0, 0) + 8, 10);
            wr8(ACTIVE_SIDE, 1);
            wr8(ACTIVE_SIDE + 1, 0);
        }
        fn roll_and_read() -> u8 { unsafe { roll_battle_action_outcomes() }; outcome(0, 0, 0) }

        #[test]
        fn outcomes_skip_invalid_targets_and_empty_choices() {
            let Some(_guard) = setup() else { return };
            roll_arena(90, 20);
            wr16(preview_addr(0, 0, 0, 0, 0), 0);
            wr8(outcome_addr(), 0xEE);
            script(&[r_roll(50), 0]);
            assert_eq!(roll_and_read(), 0, "invalid target");
            assert_eq!(unconsumed(), 2, "no random numbers are spent on invalid targets");
            roll_arena(90, 20);
            wr8(action_addr(0, 0) + 0xA, 0);
            wr8(outcome_addr(), 0xEE);
            assert_eq!(roll_and_read(), 0, "action without target choices");
            roll_arena(90, 20);
            wr8(action_addr(0, 0) + CHOICE_OFFSET, 0);
            wr8(outcome_addr(), 0xEE);
            assert_eq!(roll_and_read(), 0, "choice without targets");
            roll_arena(90, 20);
            wr8(SELECTION, 0);
            wr8(outcome_addr(), 0xEE);
            assert_eq!(roll_and_read(), 0xEE, "no selected actions leaves outcomes alone");
        }
        fn outcome_addr() -> u32 { SELECTION + 7 }

        #[test]
        fn outcome_is_a_miss_when_the_roll_is_zero_or_above_the_hit_rate() {
            let Some(_guard) = setup() else { return };
            roll_arena(90, 20);
            script(&[r_roll(0), R_VARIANT_0]);
            assert_eq!(roll_and_read(), 1, "roll 0");
            roll_arena(90, 20);
            script(&[r_roll(91), R_VARIANT_0]);
            assert_eq!(roll_and_read(), 1, "roll above hit rate");
            roll_arena(90, 20);
            script(&[r_roll(90), R_NO_RESIST, R_VARIANT_0]);
            assert_eq!(roll_and_read(), 3, "roll equal to hit rate hits");
            assert_eq!(unconsumed(), 0);
        }

        #[test]
        fn outcome_is_a_hit_or_a_direct_hit_by_the_direct_hit_rate() {
            let Some(_guard) = setup() else { return };
            roll_arena(90, 20);
            script(&[r_roll(50), R_NO_RESIST, R_VARIANT_0]);
            assert_eq!(roll_and_read(), 3, "roll*2 above the direct-hit rate is a plain hit");
            roll_arena(90, 20);
            script(&[r_roll(10), R_NO_RESIST, R_VARIANT_0]);
            assert_eq!(roll_and_read(), 4, "roll*2 equal to the direct-hit rate is still a direct hit");
            roll_arena(90, 20);
            script(&[r_roll(11), R_NO_RESIST, R_VARIANT_0]);
            assert_eq!(roll_and_read(), 3, "roll*2 just above the direct-hit rate is a plain hit");
            roll_arena(90, 20);
            script(&[r_roll(9), R_NO_RESIST, R_VARIANT_0]);
            assert_eq!(roll_and_read(), 4, "roll*2 below the direct-hit rate is a direct hit");
        }

        #[test]
        fn outcome_gets_a_random_variant_in_bits_three_and_four() {
            let Some(_guard) = setup() else { return };
            roll_arena(90, 20);
            script(&[r_roll(50), R_NO_RESIST, R_VARIANT_2]);
            assert_eq!(roll_and_read(), 3 | 16);
            roll_arena(90, 20);
            script(&[r_roll(0), R_VARIANT_2]);
            assert_eq!(roll_and_read(), 1 | 16, "misses get a variant too");
        }

        #[test]
        fn command_actions_always_hit_without_rolling_for_accuracy() {
            let Some(_guard) = setup() else { return };
            roll_arena(0, 0);
            wr16(action_addr(0, 0), 1);
            script(&[R_NO_RESIST, R_VARIANT_2, 12345]);
            assert_eq!(roll_and_read(), 3 | 16);
            assert_eq!(unconsumed(), 1, "only the variant roll is spent");
        }

        #[test]
        fn only_the_protagonist_can_be_hit_while_command_0x21_is_active() {
            let Some(_guard) = setup() else { return };
            roll_arena(90, 20);
            wr8(SIDE_COMMANDS, 0x21);
            wr8(unit_addr(0, 0) + 0x70, 2);
            script(&[R_VARIANT_0]);
            assert_eq!(roll_and_read(), 1, "another pilot is missed without an accuracy roll");
            assert_eq!(unconsumed(), 0);
            roll_arena(90, 20);
            wr8(SIDE_COMMANDS, 0x21);
            wr8(unit_addr(0, 0) + 0x70, 1);
            script(&[r_roll(50), R_NO_RESIST, R_VARIANT_0]);
            assert_eq!(roll_and_read(), 3, "the protagonist can be hit");
            roll_arena(90, 20);
            wr8(SIDE_COMMANDS + 1, 0x21);
            wr8(unit_addr(0, 0) + 0x70, 2);
            script(&[r_roll(50), R_NO_RESIST, R_VARIANT_0]);
            assert_eq!(roll_and_read(), 3, "the command only affects its own side");
        }

        #[test]
        fn guard_command_0x20_blocks_one_hit_on_the_guarded_unit_and_clears_itself() {
            let Some(_guard) = setup() else { return };
            roll_arena(90, 20);
            wr8(SIDE_COMMANDS, 0x20);
            wr8(GUARD_TABLE, 0);
            script(&[r_roll(50), R_VARIANT_0]);
            assert_eq!(roll_and_read(), 5);
            assert_eq!(rd8(SIDE_COMMANDS), 0, "the command is consumed");
            roll_arena(90, 20);
            wr8(SIDE_COMMANDS, 0x20);
            wr8(GUARD_TABLE, 1);
            script(&[r_roll(50), R_NO_RESIST, R_VARIANT_0]);
            assert_eq!(roll_and_read(), 3, "a different unit is guarded");
            assert_eq!(rd8(SIDE_COMMANDS), 0x20, "the command stays");
            roll_arena(90, 20);
            wr8(SIDE_COMMANDS, 0x20);
            wr8(GUARD_TABLE, 0);
            script(&[r_roll(91), R_VARIANT_0]);
            assert_eq!(roll_and_read(), 1, "a miss does not use up the guard");
            assert_eq!(rd8(SIDE_COMMANDS), 0x20);
        }

        #[test]
        fn auxiliary_shield_effect_can_block_a_hit_when_the_target_has_ep() {
            let Some(_guard) = setup() else { return };
            let setup_shield = || {
                roll_arena(90, 20);
                give_aux_effect(0, 0, 0x15, 1);
                wr16(unit_addr(0, 0) + 8, 2);
            };
            setup_shield();
            script(&[r_roll(50), 0, R_VARIANT_0]);
            assert_eq!(roll_and_read(), 2, "shield roll 0 blocks");
            setup_shield();
            script(&[r_roll(50), 0x3FFF, R_VARIANT_0]);
            assert_eq!(roll_and_read(), 2, "the shield blocks for any shield roll below 0x4000");
            setup_shield();
            script(&[r_roll(50), 0x4000, R_NO_RESIST, R_VARIANT_0]);
            assert_eq!(roll_and_read(), 3, "shield roll 1+ does not block");
            setup_shield();
            wr16(unit_addr(0, 0) + 8, 1);
            script(&[r_roll(50), R_NO_RESIST, R_VARIANT_0]);
            assert_eq!(roll_and_read(), 3, "with 1 EP the shield cannot trigger");
            assert_eq!(unconsumed(), 0, "no shield roll is spent");
        }

        #[test]
        fn pilot_ability_and_effect_bonuses_add_flags_to_hits() {
            let Some(_guard) = setup() else { return };
            // Attacker pilot ability 0x14 only applies to melee weapons (attribute bit 0x10) and
            // gives a 3-in-10 chance of +0x80.
            let weapon = 0x10u32;
            roll_arena(90, 20);
            give_ability(1, 0, 0x14);
            wr32(action_addr(0, 0) + 4, weapon);
            script(&[r_roll(50), R_NO_RESIST, 9830, R_VARIANT_0]); // 9830*10>>15 = 2
            assert_eq!(roll_and_read(), 3 | 0x80);
            roll_arena(90, 20);
            give_ability(1, 0, 0x14);
            wr32(action_addr(0, 0) + 4, weapon);
            script(&[r_roll(50), R_NO_RESIST, 9831, R_VARIANT_0]); // 9831*10>>15 = 3
            assert_eq!(roll_and_read(), 3);
            roll_arena(90, 20);
            give_ability(1, 0, 0x14);
            wr32(action_addr(0, 0) + 4, 0x04);
            script(&[r_roll(50), R_NO_RESIST, R_VARIANT_0]);
            assert_eq!(roll_and_read(), 3, "a different weapon does not get the bonus roll");
            assert_eq!(unconsumed(), 0);
            // effect 31 on the active unit plus the 0x10 weapon attribute gives +0x20 on a 2-in-4 roll
            roll_arena(90, 20);
            add(1, 0, -1, 0, 0, 0, 31, 1, 0, 0);
            wr32(action_addr(0, 0) + 4, 0x10);
            script(&[r_roll(50), R_NO_RESIST, 0x4000, R_VARIANT_0]);
            assert_eq!(roll_and_read(), 3 | 0x20);
            roll_arena(90, 20);
            add(1, 0, -1, 0, 0, 0, 31, 1, 0, 0);
            wr32(action_addr(0, 0) + 4, 0x10);
            script(&[r_roll(50), R_NO_RESIST, 0x3FFF, R_VARIANT_0]);
            assert_eq!(roll_and_read(), 3);
            roll_arena(90, 20);
            add(1, 0, -1, 0, 0, 0, 31, 1, 0, 0);
            wr32(action_addr(0, 0) + 4, 0);
            script(&[r_roll(50), R_NO_RESIST, R_VARIANT_0]);
            assert_eq!(roll_and_read(), 3, "the weapon attribute is required");
            assert_eq!(unconsumed(), 0);
        }

        #[test]
        fn hits_can_be_flagged_as_freeze_resisted_by_the_status_resistance_roll() {
            let Some(_guard) = setup() else { return };
            roll_arena(90, 20);
            script(&[r_roll(50), 0, R_VARIANT_0]);
            assert_eq!(roll_and_read(), 3 | 0x40, "a low resistance roll resists");
            roll_arena(90, 20);
            script(&[r_roll(9), 0, R_VARIANT_0]);
            assert_eq!(roll_and_read(), 4 | 0x40, "direct hits can be resisted too");
            roll_arena(90, 20);
            wr16(unit_addr(0, 0) + 0x3C, 200); // much more DCP than damage
            script(&[r_roll(50), 32767, R_VARIANT_0]);
            assert_eq!(roll_and_read(), 3 | 0x40, "the chance is capped at 99, so even the top roll resists");
            roll_arena(90, 20);
            wr16(preview_addr(0, 0, 0, 0, 0) + 4, 30); // hit damage above the DCP: chance rolls under
            script(&[r_roll(50), 32767, R_VARIANT_0]);
            assert_eq!(roll_and_read(), 3 | 0x40, "negative dcp-damage wraps to a huge 16-bit chance, capped at 99");
        }

        #[test]
        fn resistance_uses_the_damage_of_the_kind_of_hit_that_landed() {
            let Some(_guard) = setup() else { return };
            // hit damage 10 (equals DCP: chance 0), direct-hit damage 30 (above DCP: chance wraps and caps)
            roll_arena(90, 20);
            wr16(preview_addr(0, 0, 0, 0, 0) + 8, 30);
            script(&[r_roll(50), R_NO_RESIST, R_VARIANT_0]);
            assert_eq!(roll_and_read(), 3, "plain hit uses the hit damage");
            roll_arena(90, 20);
            wr16(preview_addr(0, 0, 0, 0, 0) + 8, 30);
            script(&[r_roll(9), R_NO_RESIST, R_VARIANT_0]);
            assert_eq!(roll_and_read(), 4 | 0x40, "direct hit uses the direct-hit damage");
            roll_arena(90, 20);
            wr16(unit_addr(0, 0) + 0x3C, 0);
            script(&[r_roll(50), R_NO_RESIST, R_VARIANT_0]);
            assert_eq!(roll_and_read(), 3 | 0x40, "the target's DCP is what is compared");
        }

        #[test]
        fn command_actions_can_be_resisted_but_always_take_effect() {
            let Some(_guard) = setup() else { return };
            roll_arena(0, 0);
            wr16(action_addr(0, 0), 1);
            script(&[0, R_VARIANT_0]);
            assert_eq!(roll_and_read(), 3 | 0x40);
        }

        #[test]
        fn every_action_and_target_gets_its_own_outcome() {
            let Some(_guard) = setup() else { return };
            roll_arena(90, 20);
            // second action: equipment slot 1, choice 2, hitting enemy unit 3
            wr8(SELECTION, 2);
            wr8(SELECTION + 1, 0);
            wr8(SELECTION + 2, 1);
            wr8(SELECTION + 4, 0);
            wr8(SELECTION + 5, 2);
            wr8(action_addr(1, 1) + 0xA, 3);
            wr8(action_addr(1, 1) + CHOICE_OFFSET + 2 * CHOICE_STRIDE, 1);
            wr16(preview_addr(1, 1, 2, 1, 3), 1);
            wr16(preview_addr(1, 1, 2, 1, 3) + 2, 90);
            wr16(preview_addr(1, 1, 2, 1, 3) + 6, 20);
            script(&[r_roll(50), R_NO_RESIST, R_VARIANT_0, r_roll(95), R_VARIANT_0]);
            unsafe { roll_battle_action_outcomes() };
            assert_eq!(outcome(0, 0, 0), 3);
            assert_eq!(outcome(1, 1, 3), 1);
            assert_eq!(outcome(0, 1, 3), 0);
            assert_eq!(outcome(1, 0, 0), 0);
            assert_eq!(unconsumed(), 0);
        }

        // ================== FindActiveBattleAuxiliaryPilotEffectValue ==================

        /// Gives a unit an active auxiliary pilot effect (effect 23) and one effect kind/value pair.
        fn give_aux_effect(side: u32, slot: u32, kind: u8, value: i16) {
            add(side as i32, slot as i32, -1, 0, 0, 0, 23, 1, 0, 0);
            wr8(unit_addr(side, slot) + 0xBA, kind);
            wr16(unit_addr(side, slot) + 0xC4, value as u16);
        }

        #[test]
        fn auxiliary_effect_values_need_an_active_auxiliary_pilot() {
            let Some(_guard) = setup() else { return };
            reset_unit(0, 0);
            wr8(unit_addr(0, 0) + 0xBA, 7);
            wr16(unit_addr(0, 0) + 0xC4, 30);
            assert_eq!(unsafe { find_active_auxiliary_effect_value(0, 0, 7) }, 0, "no auxiliary pilot effect");
            add(0, 0, -1, 0, 0, 0, 23, 1, 0, 0);
            assert_eq!(unsafe { find_active_auxiliary_effect_value(0, 0, 7) }, 30);
            assert_eq!(unsafe { find_active_auxiliary_effect_value(0, 0, 8) }, 0, "unknown kind");
        }

        #[test]
        fn auxiliary_effect_values_search_all_ten_slots_and_report_zero_as_one() {
            let Some(_guard) = setup() else { return };
            reset_unit(1, 2);
            add(1, 2, -1, 0, 0, 0, 23, 1, 0, 0);
            for i in 0..10u32 {
                wr8(unit_addr(1, 2) + 0xBA + i, 100 + i as u8);
                wr16(unit_addr(1, 2) + 0xC4 + i * 2, (i as u16 + 1) * 10);
            }
            for i in 0..10 {
                assert_eq!(unsafe { find_active_auxiliary_effect_value(1, 2, 100 + i) }, (i + 1) * 10, "slot {i}");
            }
            assert_eq!(unsafe { find_active_auxiliary_effect_value(1, 2, 110) }, 0);
            wr16(unit_addr(1, 2) + 0xC4 + 4, 0);
            assert_eq!(unsafe { find_active_auxiliary_effect_value(1, 2, 102) }, 1, "a stored zero reports 1");
            wr16(unit_addr(1, 2) + 0xC4 + 6, (-5i16) as u16);
            assert_eq!(unsafe { find_active_auxiliary_effect_value(1, 2, 103) }, -5, "negative values are kept");
            wr8(unit_addr(1, 2) + 0xBA, 0);
            wr8(unit_addr(1, 2) + 0xBB, 0);
            assert_eq!(unsafe { find_active_auxiliary_effect_value(1, 2, 0) }, 10, "kind 0 matches the first slot, whose value is 10");
        }

        // ============================ UpdatePilotAbilities ============================

        const ABILITY_SCHEDULE: u32 = 0x087B_79B0;
        const ABILITY_ROW_SIZE: u32 = 60;
        const ABILITY_RESULTS: u32 = 0x0203_2E20;
        const TEST_PILOT_ID: u32 = 60;

        unsafe extern "C" {
            #[link_name = "func_080E705C"]
            fn update_pilot_abilities(pilot: usize, rebuild_all: u8) -> i32;
        }

        /// Replaces one pilot's schedule row in the ROM table with (level, kind, value) entries and restores it on drop.
        struct ScheduleGuard { id: u32, saved: [u8; 60] }
        impl ScheduleGuard {
            fn patch(id: u32, entries: &[(i16, u16, u16)]) -> Self {
                let mut saved = [0u8; 60];
                for (i, b) in saved.iter_mut().enumerate() {
                    *b = rd8(ABILITY_SCHEDULE + id * ABILITY_ROW_SIZE + i as u32);
                    wr8(ABILITY_SCHEDULE + id * ABILITY_ROW_SIZE + i as u32, 0);
                }
                for (i, &(level, kind, value)) in entries.iter().enumerate() {
                    let a = ABILITY_SCHEDULE + id * ABILITY_ROW_SIZE + i as u32 * 6;
                    wr16(a, level as u16);
                    wr16(a + 2, kind);
                    wr16(a + 4, value);
                }
                ScheduleGuard { id, saved }
            }
        }
        impl Drop for ScheduleGuard {
            fn drop(&mut self) {
                for (i, b) in self.saved.iter().enumerate() {
                    wr8(ABILITY_SCHEDULE + self.id * ABILITY_ROW_SIZE + i as u32, *b);
                }
            }
        }

        fn ability_pilot() -> u32 { unit_addr(1, 5) + 0x70 }
        /// A blank pilot record with the test pilot id and the given level.
        fn fresh_pilot(level: u8) -> u32 {
            let p = ability_pilot();
            for off in 0..0x40 { wr8(p + off, 0); }
            wr8(p, TEST_PILOT_ID as u8);
            wr8(p + 0x30, level);
            for off in 0..21 { wr8(ABILITY_RESULTS + off, 0xEE); }
            p
        }
        fn kinds(p: u32) -> Vec<u8> { (0..10).map(|i| rd8(p + 8 + i)).collect() }
        fn ability_values(p: u32) -> Vec<i16> { (0..10).map(|i| rd16(p + 0x12 + i * 2) as i16).collect() }
        fn set_kinds(p: u32, k: &[u8]) { for (i, &v) in k.iter().enumerate() { wr8(p + 8 + i as u32, v); } }
        fn learned() -> (u8, Vec<u8>, Vec<u8>) {
            let n = rd8(ABILITY_RESULTS);
            ((n), (0..n as u32).map(|i| rd8(ABILITY_RESULTS + 1 + i)).collect(), (0..n as u32).map(|i| rd8(ABILITY_RESULTS + 11 + i)).collect())
        }
        fn run_abilities(p: u32, rebuild: bool) -> i32 { unsafe { update_pilot_abilities(p as usize, rebuild as u8) } }

        #[test]
        fn leveling_up_learns_only_entries_for_exactly_the_new_level() {
            let Some(_guard) = setup() else { return };
            let _s = ScheduleGuard::patch(TEST_PILOT_ID, &[(5, 20, 7), (6, 17, 3), (5, 18, 9)]);
            let p = fresh_pilot(5);
            assert_eq!(run_abilities(p, false), 1);
            assert_eq!(kinds(p)[..3], [20, 18, 0]);
            assert_eq!(ability_values(p)[..2], [7, 9]);
            assert_eq!(learned(), (2, vec![20, 18], vec![7, 9]));
            let p = fresh_pilot(4);
            assert_eq!(run_abilities(p, false), 0, "nothing at level 4");
            assert_eq!(learned().0, 0);
            assert_eq!(kinds(p), vec![0; 10]);
            let p = fresh_pilot(7);
            assert_eq!(run_abilities(p, false), 0, "entries for lower levels are not re-learned");
        }

        #[test]
        fn rebuilding_forgets_everything_then_learns_all_entries_up_to_the_level() {
            let Some(_guard) = setup() else { return };
            let _s = ScheduleGuard::patch(TEST_PILOT_ID, &[(1, 20, 7), (5, 17, 3), (6, 18, 9)]);
            let p = fresh_pilot(5);
            set_kinds(p, &[50, 51, 52]);
            assert_eq!(run_abilities(p, true), 1);
            assert_eq!(kinds(p)[..4], [20, 17, 0, 0], "old abilities are cleared, entries above the level are not learned");
            assert_eq!(learned(), (2, vec![20, 17], vec![7, 3]));
            let p = fresh_pilot(1);
            set_kinds(p, &[50]);
            assert_eq!(run_abilities(p, true), 1);
            assert_eq!(kinds(p)[..2], [20, 0], "a level equal to the entry's counts");
            let p = fresh_pilot(0);
            assert_eq!(run_abilities(p, true), 0);
        }

        #[test]
        fn empty_level_empty_kind_and_unlearnable_kinds_are_skipped() {
            let Some(_guard) = setup() else { return };
            let _s = ScheduleGuard::patch(TEST_PILOT_ID, &[
                (0, 20, 1), (1, 0, 1), (1, 25, 1), (1, 26, 1), (1, 34, 1), (1, 35, 1), (1, 24, 1), (1, 36, 1),
            ]);
            let p = fresh_pilot(1);
            assert_eq!(run_abilities(p, false), 1);
            assert_eq!(kinds(p)[..3], [24, 36, 0]);
            assert_eq!(learned(), (2, vec![24, 36], vec![1, 1]));
        }

        #[test]
        fn a_stored_value_is_cut_to_eight_bits() {
            let Some(_guard) = setup() else { return };
            let _s = ScheduleGuard::patch(TEST_PILOT_ID, &[(1, 20, 0x1234)]);
            let p = fresh_pilot(1);
            run_abilities(p, false);
            assert_eq!(ability_values(p)[0], 0x34);
            assert_eq!(learned(), (1, vec![20], vec![0x34]));
        }

        #[test]
        fn tiered_abilities_replace_the_tier_they_upgrade() {
            let Some(_guard) = setup() else { return };
            // (lowest kind, highest kind) of each group that replaces within itself
            for (first, last) in [(1u16, 2u16), (6, 8), (9, 11), (12, 14), (15, 16), (21, 22)] {
                for old in first..=last {
                    for new in first..=last {
                        let _s = ScheduleGuard::patch(TEST_PILOT_ID, &[(1, old, 1), (2, new, 2)]);
                        let p = fresh_pilot(2);
                        run_abilities(p, true);
                        assert_eq!(kinds(p)[..2], [new as u8, 0], "{old} then {new} leaves only {new}");
                        assert_eq!(ability_values(p)[0], 2);
                    }
                }
            }
            // neighbouring groups do not clear each other
            for (a, b) in [(2u16, 6u16), (8, 9), (11, 12), (14, 15), (16, 21), (22, 24), (5, 6), (14, 16), (13, 15)] {
                let _s = ScheduleGuard::patch(TEST_PILOT_ID, &[(1, a, 1), (2, b, 2)]);
                let p = fresh_pilot(2);
                run_abilities(p, true);
                assert_eq!(kinds(p)[..2], [a as u8, b as u8], "{a} and {b} are in different groups");
            }
        }

        #[test]
        fn replacement_groups_leave_the_kinds_just_outside_them_alone() {
            let Some(_guard) = setup() else { return };
            for (first, last) in [(1u16, 2u16), (3, 5), (6, 8), (9, 11), (12, 14), (15, 16), (21, 22)] {
                for new in first..=last {
                    let _s = ScheduleGuard::patch(TEST_PILOT_ID, &[(3, new, 5)]);
                    let p = fresh_pilot(3);
                    let mut slot = 0;
                    for neighbour in [first.wrapping_sub(1), last + 1] {
                        if neighbour != 0 {
                            wr8(p + 8 + slot, neighbour as u8);
                            wr16(p + 0x12 + slot as u32 * 2, 5); // same value, in case proficiencies compare it
                            slot += 1;
                        }
                    }
                    run_abilities(p, false);
                    let k = kinds(p);
                    let mut expected = vec![0u8; 10];
                    let mut i = 0;
                    for neighbour in [first.wrapping_sub(1), last + 1] {
                        if neighbour != 0 { expected[i] = neighbour as u8; i += 1; }
                    }
                    expected[i] = new as u8;
                    assert_eq!(k, expected, "learning {new} must keep the neighbouring kinds");
                }
            }
        }

        #[test]
        fn entries_with_level_zero_are_never_learned_even_when_rebuilding() {
            let Some(_guard) = setup() else { return };
            let _s = ScheduleGuard::patch(TEST_PILOT_ID, &[(0, 20, 1), (1, 17, 2)]);
            let p = fresh_pilot(5);
            assert_eq!(run_abilities(p, true), 1);
            assert_eq!(kinds(p)[..2], [17, 0]);
            let p = fresh_pilot(0);
            assert_eq!(run_abilities(p, false), 0, "level 0 pilot with a level 0 entry");
            assert_eq!(kinds(p), vec![0; 10]);
        }

        #[test]
        fn accuracy_bonus_and_penalty_pairs_replace_each_other() {
            let Some(_guard) = setup() else { return };
            for (penalty, bonus) in [(24u16, 33u16), (27, 36), (28, 37), (29, 38), (30, 39)] {
                for (old, new) in [(penalty, bonus), (bonus, penalty), (penalty, penalty), (bonus, bonus)] {
                    let _s = ScheduleGuard::patch(TEST_PILOT_ID, &[(1, old, 1), (2, new, 2)]);
                    let p = fresh_pilot(2);
                    run_abilities(p, true);
                    assert_eq!(kinds(p)[..2], [new as u8, 0], "{old} then {new}");
                }
            }
            // different weapon types are independent
            let _s = ScheduleGuard::patch(TEST_PILOT_ID, &[(1, 27, 1), (2, 28, 2), (2, 29, 3), (2, 30, 4)]);
            let p = fresh_pilot(2);
            run_abilities(p, true);
            assert_eq!(kinds(p)[..4], [27, 28, 29, 30]);
        }

        #[test]
        fn zoid_proficiencies_replace_only_the_same_zoid_type() {
            let Some(_guard) = setup() else { return };
            let _s = ScheduleGuard::patch(TEST_PILOT_ID, &[(1, 3, 10), (1, 4, 20), (2, 5, 10)]);
            let p = fresh_pilot(2);
            run_abilities(p, true);
            assert_eq!(kinds(p)[..3], [5, 4, 0], "the value-10 proficiency was replaced in slot 0, value 20 stays");
            assert_eq!(ability_values(p)[..2], [10, 20]);
            let _s2 = ScheduleGuard::patch(TEST_PILOT_ID, &[(1, 3, 10), (2, 4, 11)]);
            let p = fresh_pilot(2);
            run_abilities(p, true);
            assert_eq!(kinds(p)[..2], [3, 4], "different zoid types are independent");
            let _s3 = ScheduleGuard::patch(TEST_PILOT_ID, &[(1, 6, 10), (2, 3, 10)]);
            let p = fresh_pilot(2);
            run_abilities(p, true);
            assert_eq!(kinds(p)[..2], [6, 3], "only kinds 3-5 count as proficiencies");
        }

        #[test]
        fn other_kinds_only_replace_a_copy_of_themselves() {
            let Some(_guard) = setup() else { return };
            for kind in [17u16, 18, 19, 20, 23, 31, 32, 40, 200] {
                let _s = ScheduleGuard::patch(TEST_PILOT_ID, &[(1, kind, 1), (2, kind, 2)]);
                let p = fresh_pilot(2);
                run_abilities(p, true);
                assert_eq!(kinds(p)[..2], [kind as u8, 0], "kind {kind} appears once");
                assert_eq!(ability_values(p)[0], 2, "kind {kind} keeps the newest value");
            }
            let _s = ScheduleGuard::patch(TEST_PILOT_ID, &[(1, 17, 1), (2, 18, 2), (2, 19, 3)]);
            let p = fresh_pilot(2);
            run_abilities(p, true);
            assert_eq!(kinds(p)[..3], [17, 18, 19], "the strategy commands do not replace each other");
        }

        #[test]
        fn a_new_ability_takes_the_first_free_slot_and_is_dropped_when_full() {
            let Some(_guard) = setup() else { return };
            let _s = ScheduleGuard::patch(TEST_PILOT_ID, &[(3, 20, 5)]);
            let p = fresh_pilot(3);
            set_kinds(p, &[50, 0, 51]);
            assert_eq!(run_abilities(p, false), 1);
            assert_eq!(kinds(p)[..4], [50, 20, 51, 0], "fills the hole in slot 1");
            let p = fresh_pilot(3);
            set_kinds(p, &[50, 51, 52, 53, 54, 55, 56, 57, 58, 0]);
            assert_eq!(run_abilities(p, false), 1);
            assert_eq!(kinds(p)[9], 20, "the last slot can be used");
            let p = fresh_pilot(3);
            set_kinds(p, &[50, 51, 52, 53, 54, 55, 56, 57, 58, 59]);
            assert_eq!(run_abilities(p, false), 0, "no room: nothing learned");
            assert_eq!(kinds(p), vec![50, 51, 52, 53, 54, 55, 56, 57, 58, 59]);
            assert_eq!(learned().0, 0);
        }

        #[test]
        fn replacing_an_ability_frees_a_slot_for_the_new_one_even_when_full() {
            let Some(_guard) = setup() else { return };
            let _s = ScheduleGuard::patch(TEST_PILOT_ID, &[(3, 7, 5)]);
            let p = fresh_pilot(3);
            set_kinds(p, &[50, 51, 52, 53, 54, 6, 56, 57, 58, 59]);
            assert_eq!(run_abilities(p, false), 1);
            assert_eq!(kinds(p), vec![50, 51, 52, 53, 54, 7, 56, 57, 58, 59]);
        }

        // ============================ battle animations ============================

        const ANIM_STATE: u32 = 0x0203_3FD0;
        const ANIM_HEADERS: u32 = 0x087D_2338;
        const ANIM_GRAPHICS_TABLE: u32 = 0x087A_C9F8;
        const ANIM_TILE_CURSOR: u32 = 0x0203_486C;
        const ANIM_PALETTE_CURSOR: u32 = 0x0203_4870;
        const ANIM_RESOURCE_IDS: u32 = 0x0203_4874;
        const ANIM_TILE_OFFSETS: u32 = 0x0203_4894;
        const ANIM_PALETTE_BANKS: u32 = 0x0203_48B4;
        const ANIM_SOUND_SLOTS: u32 = 0x0203_48D4;
        const ANIM_SCRATCH: u32 = 0x0203_0800;

        unsafe extern "C" {
            #[link_name = "func_080D0B60"]
            fn start_battle_animation(entry: u32, side: i32, zoid: i32, item: u16, slot: i32, variant: i32);
            #[link_name = "func_080D2340"]
            fn load_battle_animation_resources(header: i32);
            #[link_name = "func_080D1E58"]
            fn update_scanline_window();
            #[link_name = "func_080D1CD4"]
            fn start_scanline_window();
            #[link_name = "func_080D1D44"]
            fn start_scanline_window_closing();
            #[link_name = "func_080D1D5C"]
            fn stop_scanline_window();
            #[link_name = "func_080D1C38"]
            fn reset_scanline_window();
            #[link_name = "func_080D1E38"]
            fn scanline_window_phase() -> i32;
            #[link_name = "func_080D04A0"]
            fn start_zoid_equipment_animation(zoid: u8, slot: u8);
            #[link_name = "func_080D0480"]
            fn reset_zoid_equipment_animation();
        }

        fn anim_header(id: u32) -> u32 { ANIM_HEADERS + id * 28 }
        fn anim_resources(id: u32) -> Vec<i16> {
            (0..8).map(|i| rd16(anim_header(id) + 2 + i * 2) as i16).take_while(|&r| r != -1).collect()
        }
        fn anim_sounds(id: u32) -> Vec<u16> {
            (0..8).map(|i| rd16(anim_header(id) + 0x12 + i * 2) as i16).take_while(|&r| r != -1).map(|r| r as u16).collect()
        }
        /// First animation header whose resource list has `n` or more entries.
        fn header_with_resources(n: usize) -> u32 {
            (0..150).find(|&h| anim_resources(h).len() >= n).expect("a header with enough resources")
        }

        #[test]
        fn loading_animation_resources_records_where_each_graphic_landed() {
            let Some(_guard) = setup() else { return };
            let h = header_with_resources(2);
            let ids = anim_resources(h);
            for i in 0..8 {
                wr32(ANIM_RESOURCE_IDS + i * 4, 0x7777);
                wr32(ANIM_TILE_OFFSETS + i * 4, 0x7777);
                wr32(ANIM_PALETTE_BANKS + i * 4, 0x7777);
                wr16(ANIM_SOUND_SLOTS + i * 2, 0x7777);
            }
            wr32(ANIM_TILE_CURSOR, 0x100);
            wr32(ANIM_PALETTE_CURSOR, 3);
            unsafe { load_battle_animation_resources(h as i32) };
            let mut tile = 0x100u32;
            let mut palette = 3u32;
            for (i, &id) in ids.iter().enumerate() {
                let i = i as u32;
                assert_eq!(rd32(ANIM_RESOURCE_IDS + i * 4), id as u32, "resource id {i}");
                assert_eq!(rd32(ANIM_TILE_OFFSETS + i * 4), tile, "tile offset {i}");
                assert_eq!(rd32(ANIM_PALETTE_BANKS + i * 4), palette, "palette bank {i}");
                let data = rd32(ANIM_GRAPHICS_TABLE + id as u32 * 8);
                let size = rd8(data + 1) as u32 | (rd8(data + 2) as u32) << 8 | (rd8(data + 3) as u32) << 16;
                tile += size >> 5;
                palette += 1;
            }
            assert_eq!(rd32(ANIM_TILE_CURSOR), tile, "tile cursor advances by the compressed size / 32");
            assert_eq!(rd32(ANIM_PALETTE_CURSOR), palette);
            let n = ids.len() as u32;
            assert_eq!(rd32(ANIM_RESOURCE_IDS + n * 4), 0x7777, "nothing past the list end is written");
            assert_eq!(rd32(ANIM_TILE_OFFSETS + n * 4), 0x7777);
            let sounds = anim_sounds(h);
            for (i, &s) in sounds.iter().enumerate() {
                assert_eq!(rd16(ANIM_SOUND_SLOTS + i as u32 * 2), s, "sound {i}");
            }
            assert_eq!(rd16(ANIM_SOUND_SLOTS + sounds.len() as u32 * 2), 0x7777);
        }

        #[test]
        fn headers_without_resources_load_nothing() {
            let Some(_guard) = setup() else { return };
            let Some(h) = (0..150).find(|&h| anim_resources(h).is_empty()) else { return };
            wr32(ANIM_TILE_CURSOR, 0x100);
            wr32(ANIM_PALETTE_CURSOR, 3);
            wr32(ANIM_RESOURCE_IDS, 0x7777);
            unsafe { load_battle_animation_resources(h as i32) };
            assert_eq!(rd32(ANIM_TILE_CURSOR), 0x100);
            assert_eq!(rd32(ANIM_PALETTE_CURSOR), 3);
            assert_eq!(rd32(ANIM_RESOURCE_IDS), 0x7777);
        }

        /// A synthetic animation table entry whose script is a single word (the resource header id).
        fn write_anim_entry(header_word: i16, control: u8, x: i16, y: u16) -> u32 {
            let entry = ANIM_SCRATCH;
            let script = ANIM_SCRATCH + 0x40;
            wr32(entry, script);
            wr8(entry + 4, control);
            wr16(entry + 6, x as u16);
            wr16(entry + 8, y);
            wr16(script, header_word as u16);
            wr16(script + 2, 0x1234);
            entry
        }
        fn dirty_anim_state() {
            for i in 0..0x60 { wr8(ANIM_STATE + i, 0xEE); }
            wr32(0x0203_4050, 0xEEEE);
        }

        #[test]
        fn starting_an_animation_fills_in_its_state_from_the_table_entry() {
            let Some(_guard) = setup() else { return };
            let h = (0..150).find(|&h| !anim_resources(h).is_empty()
                && rd16(anim_header(h + 1)) != rd16(anim_header(h)) && rd16(anim_header(h + 1)) != 0).expect("header pair");
            let entry = write_anim_entry(h as i16, 0x2D, 40, 0x55);
            dirty_anim_state();
            unsafe { start_battle_animation(entry, 1, 0x22, 5, 0, 0) };
            assert_eq!(rd8(ANIM_STATE), 1, "status");
            assert_eq!(rd8(ANIM_STATE + 1), 1, "side");
            assert_eq!(rd8(ANIM_STATE + 2), 0x22, "zoid");
            assert_eq!(rd8(ANIM_STATE + 3), 0, "equipment slot");
            assert_eq!(rd8(ANIM_STATE + 4), 1, "variant = argument 0 + control&3");
            assert_eq!(rd8(ANIM_STATE + 5), 0x2C, "anchor = control & 0x3C");
            assert_eq!(rd16(ANIM_STATE + 6) as i16, 40, "x offset");
            assert_eq!(rd16(ANIM_STATE + 8), 0x55, "y offset");
            assert_eq!(rd8(ANIM_STATE + 0xE), 0, "spawn count");
            assert_eq!(rd16(ANIM_STATE + 0x1A), 0, "loop count");
            assert_eq!(rd16(ANIM_STATE + 0x1C), 0, "delay");
            assert_eq!(rd32(0x0203_4050), 0);
            assert_eq!(rd32(ANIM_STATE + 0x10), ANIM_SCRATCH + 0x40 + 2, "cursor skips the header word");
            assert_eq!(rd32(ANIM_STATE + 0x14), ANIM_SCRATCH + 0x40 + 2, "loop start");
            assert_eq!(rd16(ANIM_STATE + 0x18), rd16(anim_header(h + 1)), "callback kind of header + variant");
            for g in 0..16 { assert_eq!(rd32(ANIM_STATE + 0x20 + g * 4), 0, "group {g}"); }
            assert_eq!(rd16(0x0300_004E), 0x740);
            assert_eq!(rd16(0x0300_0050), 0x810);
        }

        #[test]
        fn the_animation_variant_is_clamped_to_two() {
            let Some(_guard) = setup() else { return };
            let h = header_with_resources(1);
            for (arg, control, expected) in [(0, 0, 0), (1, 0, 1), (2, 0, 2), (0, 3, 2), (2, 3, 2), (1, 1, 2), (1, 2, 2), (255, 0, 2), (253, 3, 0)] {
                let entry = write_anim_entry(h as i16, control, 0, 0);
                dirty_anim_state();
                unsafe { start_battle_animation(entry, 0, 0, 0, 0, arg) };
                assert_eq!(rd8(ANIM_STATE + 4), expected, "argument {arg} with control {control}");
            }
        }

        #[test]
        fn equipment_slot_two_shifts_the_x_offset_by_the_items_adjustment() {
            let Some(_guard) = setup() else { return };
            let h = header_with_resources(1);
            let adjust = |item: u32| rd16(0x087A_C90C + item * 2) as i16;
            for item in [0u16, 7, 100] {
                let entry = write_anim_entry(h as i16, 0, 50, 0);
                dirty_anim_state();
                unsafe { start_battle_animation(entry, 0, 0, item, 2, 0) };
                assert_eq!(rd16(ANIM_STATE + 6) as i16, 50 - adjust(item as u32), "item {item}");
            }
            let entry = write_anim_entry(h as i16, 0, 50, 0);
            dirty_anim_state();
            unsafe { start_battle_animation(entry, 0, 0, 101, 2, 0) };
            assert_eq!(rd16(ANIM_STATE + 6) as i16, 50, "items above 100 are not adjusted");
            for slot in [0, 1, 3] {
                dirty_anim_state();
                unsafe { start_battle_animation(entry, 0, 0, 7, slot, 0) };
                assert_eq!(rd16(ANIM_STATE + 6) as i16, 50, "equipment slot {slot} is not adjusted");
            }
            let entry = write_anim_entry(h as i16, 0, -30, 0);
            dirty_anim_state();
            unsafe { start_battle_animation(entry, 0, 0, 100, 2, 0) };
            assert_eq!(rd16(ANIM_STATE + 6) as i16, -30 - adjust(100), "negative offsets are signed");
        }

        #[test]
        fn headers_of_kind_0x59_remember_a_resource_on_the_active_unit() {
            let Some(_guard) = setup() else { return };
            let h = header_with_resources(1);
            let kind_addr = anim_header(h);
            let saved = rd16(kind_addr);
            wr16(kind_addr, 0x59);
            wr8(BATTLE_STATE + 0x27A4, 1);
            wr8(BATTLE_STATE + 0x27A5, 3);
            wr16(unit_addr(1, 3) + 0x264, 0xBEEF);
            wr16(unit_addr(3, 1) + 0x264, 0xBEEF);
            wr16(unit_addr(0, 0) + 0x264, 0xBEEF);
            let entry = write_anim_entry(h as i16, 0, 0, 0);
            dirty_anim_state();
            unsafe { start_battle_animation(entry, 0, 0, 0, 0, 0) };
            let first = anim_resources(h)[0];
            wr16(kind_addr, saved);
            assert_eq!(rd16(unit_addr(1, 3) + 0x264), (first + 1) as u16);
            assert_eq!(rd16(unit_addr(0, 0) + 0x264), 0xBEEF, "only the active unit is changed");
            // an ordinary header leaves it alone
            assert_ne!(saved, 0x59);
            wr16(unit_addr(1, 3) + 0x264, 0xBEEF);
            unsafe { start_battle_animation(entry, 0, 0, 0, 0, 0) };
            assert_eq!(rd16(unit_addr(1, 3) + 0x264), 0xBEEF);
        }

        // ---- scanline window ----
        const WINDOW_REQUEST: u32 = 0x0203_4862;
        const WINDOW_MODE: u32 = 0x0203_4863;
        const WINDOW_BAND: u32 = 0x0203_4864;
        const WINDOW_LINE: u32 = 0x0203_4866;
        const WINDOW_BUFFER: u32 = 0x0203_4868;
        const WINDOW_MASKS: u32 = 0x0203_EE70;
        const CAMERA_SCROLL: u32 = 0x0300_0054;

        fn window_setup(mode: u8, band: i16, line: i16, buffer: u8) {
            wr8(WINDOW_MODE, mode);
            wr16(WINDOW_BAND, band as u16);
            wr16(WINDOW_LINE, line as u16);
            wr8(WINDOW_BUFFER, buffer);
            wr8(WINDOW_REQUEST, 0);
            for i in 0..256 { wr8(WINDOW_MASKS + i, 0xEE); }
            wr32(CAMERA_SCROLL + 16, 0x4000);
            wr32(CAMERA_SCROLL + 8, 0x1111);
        }
        fn window_masks(buffer: u32) -> Vec<u8> { (0..128).map(|i| rd8(WINDOW_MASKS + buffer * 128 + i)).collect() }
        fn band() -> i16 { rd16(WINDOW_BAND) as i16 }

        #[test]
        fn the_opening_window_closes_in_from_both_sides_on_alternate_lines() {
            let Some(_guard) = setup() else { return };
            window_setup(1, 10, 0, 0);
            unsafe { update_scanline_window() };
            assert_eq!(band(), 11);
            let m = window_masks(1);
            for y in 0..128i32 {
                let expected = if y % 2 == 0 { y > 22 } else { y < 127 - 22 };
                assert_eq!(m[y as usize], expected as u8, "line {y}");
            }
            assert_eq!(window_masks(0), vec![0xEE; 128], "the displayed buffer is untouched");
            window_setup(1, 10, 0, 1);
            unsafe { update_scanline_window() };
            assert_eq!(window_masks(1), vec![0xEE; 128], "the other buffer is used when the index is 1");
            assert_eq!(window_masks(0)[100], 1);
            window_setup(1, 63, 0, 0);
            unsafe { update_scanline_window() };
            assert_eq!(band(), 64, "phase 63 is still drawn");
            assert_ne!(window_masks(1)[0], 0xEE);
            assert_eq!(rd8(WINDOW_MODE), 1);
        }

        #[test]
        fn a_fully_open_window_switches_to_the_active_state_without_drawing() {
            let Some(_guard) = setup() else { return };
            window_setup(1, 64, 77, 0);
            unsafe { update_scanline_window() };
            assert_eq!(rd8(WINDOW_MODE), 2);
            assert_eq!(band(), -16);
            assert_eq!(rd16(WINDOW_LINE), 0);
            assert_eq!(window_masks(1), vec![0xEE; 128]);
        }

        #[test]
        fn the_active_window_shows_a_moving_band_and_a_line() {
            let Some(_guard) = setup() else { return };
            window_setup(2, 5, 7, 0);
            unsafe { update_scanline_window() };
            assert_eq!((band(), rd16(WINDOW_LINE)), (6, 8));
            let m = window_masks(1);
            for y in 0..128 { assert_eq!(m[y], (y == 4) as u8, "buffer 0 only shows the line: {y}"); }
            window_setup(2, 5, 7, 1);
            unsafe { update_scanline_window() };
            let m = window_masks(0);
            for y in 0..128i32 {
                let expected = (6..=22).contains(&y) || y == 4;
                assert_eq!(m[y as usize], expected as u8, "buffer 1 also shows the band: {y}");
            }
            window_setup(2, 127, 255, 1);
            unsafe { update_scanline_window() };
            assert_eq!((band(), rd16(WINDOW_LINE)), (-16, 0), "both phases wrap");
            window_setup(2, -3, 0, 1);
            unsafe { update_scanline_window() };
            assert_eq!(band(), -2);
            window_setup(2, 126, 254, 1);
            unsafe { update_scanline_window() };
            assert_eq!((band(), rd16(WINDOW_LINE)), (127, 255), "no wrap yet");
        }

        #[test]
        fn the_closing_window_mirrors_the_opening_one_and_then_requests_a_stop() {
            let Some(_guard) = setup() else { return };
            window_setup(3, 10, 0, 0);
            unsafe { update_scanline_window() };
            assert_eq!(band(), 9);
            let m = window_masks(1);
            for y in 0..128i32 {
                let expected = if y % 2 == 1 { y > 18 } else { y < 127 - 18 };
                assert_eq!(m[y as usize], expected as u8, "line {y}");
            }
            window_setup(3, 1, 0, 0);
            unsafe { update_scanline_window() };
            assert_eq!(band(), 0);
            assert_eq!(rd8(WINDOW_REQUEST), 0);
            unsafe { update_scanline_window() };
            assert_eq!(rd8(WINDOW_REQUEST), 2, "once the band is gone the display is asked to stop");
            assert_eq!(rd8(WINDOW_MODE), 3);
            window_setup(3, -1, 0, 0);
            unsafe { update_scanline_window() };
            assert_eq!(rd8(WINDOW_REQUEST), 2);
            assert_eq!(band(), -1);
        }

        #[test]
        fn a_running_window_follows_the_cameras_scroll_and_a_stopped_one_does_not() {
            let Some(_guard) = setup() else { return };
            for mode in [1u8, 2, 3] {
                window_setup(mode, 5, 0, 0);
                unsafe { update_scanline_window() };
                assert_eq!(rd32(CAMERA_SCROLL + 8), 0x5000, "mode {mode}");
            }
            window_setup(0, 5, 0, 0);
            unsafe { update_scanline_window() };
            assert_eq!(rd32(CAMERA_SCROLL + 8), 0x1111);
            assert_eq!(window_masks(1), vec![0xEE; 128]);
            window_setup(9, 5, 0, 0);
            unsafe { update_scanline_window() };
            assert_eq!(window_masks(1), vec![0xEE; 128], "unknown modes draw nothing");
            assert_eq!(rd32(CAMERA_SCROLL + 8), 0x5000, "but any non-zero mode still follows the camera");
        }

        #[test]
        fn starting_the_window_sets_up_the_display_and_draws_the_first_frame() {
            let Some(_guard) = setup() else { return };
            window_setup(0, 99, 99, 0);
            wr8(0x0300_0074, 0x01);
            wr16(0x0300_004C, 0x0001);
            wr32(CAMERA_SCROLL + 12, 0x7777);
            unsafe { start_scanline_window() };
            assert_eq!(rd8(WINDOW_MODE), 2);
            assert_eq!((band(), rd16(WINDOW_LINE)), (-15, 1), "starts at -16 / 0 and draws one frame");
            assert_eq!(rd8(WINDOW_REQUEST), 1);
            assert_eq!(rd8(0x0300_0074), 0x05);
            assert_eq!(rd16(0x0300_004C), 0x0201);
            assert_eq!(rd32(CAMERA_SCROLL + 12), 0);
            assert_eq!(rd32(CAMERA_SCROLL + 8), 0x5000);
            assert_eq!(&window_masks(1)[..3], &[1, 0, 0], "the first frame was drawn: only the line at L/2 = 0");
        }

        #[test]
        fn closing_the_window_starts_at_phase_sixty_four() {
            let Some(_guard) = setup() else { return };
            window_setup(2, 5, 0, 0);
            unsafe { start_scanline_window_closing() };
            assert_eq!((rd8(WINDOW_MODE), band()), (3, 64));
        }

        #[test]
        fn the_window_phase_is_off_steady_or_changing() {
            let Some(_guard) = setup() else { return };
            for (mode, phase) in [(0u8, 2), (1, 0), (2, 1), (3, 0)] {
                wr8(WINDOW_MODE, mode);
                assert_eq!(unsafe { scanline_window_phase() }, phase, "mode {mode}");
            }
        }

        #[test]
        fn resetting_the_window_turns_it_off() {
            let Some(_guard) = setup() else { return };
            window_setup(2, 5, 0, 1);
            wr8(WINDOW_REQUEST, 1);
            unsafe { reset_scanline_window() };
            assert_eq!((rd8(WINDOW_MODE), rd8(WINDOW_REQUEST), rd8(WINDOW_BUFFER)), (0, 0, 0));
        }

        #[test]
        fn stopping_the_window_clears_its_effect_flags_on_the_sprites_it_touched() {
            let Some(_guard) = setup() else { return };
            window_setup(2, 5, 0, 0);
            wr8(0x0300_0074, 0xFF);
            wr16(0x0300_004C, 0xFFFF);
            let objects = ANIM_SCRATCH + 0x100;
            let group = ANIM_SCRATCH + 0x200;
            for i in 0..3 {
                wr32(objects + i * 4, ANIM_SCRATCH + 0x300 + i * 0x10);
                wr32(ANIM_SCRATCH + 0x300 + i * 0x10, 0xFFFF_FFFF);
            }
            wr32(0x0203_3F40, ANIM_SCRATCH + 0x300);
            wr32(0x0203_3F44, 0);
            wr32(0x0203_3F48, ANIM_SCRATCH + 0x320);
            wr32(ANIM_SCRATCH + 0x300, 0xFFFF_FFFF);
            wr32(ANIM_SCRATCH + 0x320, 0xFFFF_FFFF);
            wr32(0x0203_3F3C, group);
            for i in 0..16 {
                let child = ANIM_SCRATCH + 0x400 + i * 0x10;
                wr32(group + 12 + i * 4, if i == 5 { 0 } else { child });
                wr32(child, 0xFFFF_FFFF);
            }
            unsafe { stop_scanline_window() };
            assert_eq!(rd8(WINDOW_MODE), 0);
            assert_eq!(rd32(ANIM_SCRATCH + 0x300), 0xFFEF_FBFF);
            assert_eq!(rd32(ANIM_SCRATCH + 0x320), 0xFFEF_FBFF);
            for i in 0..16 {
                let expected = if i == 5 { 0xFFFF_FFFF } else { 0xFFEF_FBFF };
                assert_eq!(rd32(ANIM_SCRATCH + 0x400 + i * 0x10), expected, "child {i}");
            }
            assert_eq!(rd8(0x0300_0074), 0xFB, "the scanline-window status bit is cleared");
            assert_eq!(rd16(0x0300_004C), (0xFFFF & 0x7DFF) | 0x400);
            wr32(0x0203_3F3C, 0);
            wr8(WINDOW_MODE, 2);
            unsafe { stop_scanline_window() };
            assert_eq!(rd8(WINDOW_MODE), 0, "no body group is fine");
        }

        // ---- zoid equipment animation ----
        const EQUIP_ZOID: u32 = 0x0203_4055;
        const EQUIP_SLOT: u32 = 0x0203_4056;
        const EQUIP_STATE: u32 = 0x0203_4057;
        const EQUIP_READY: u32 = 0x0203_4058;
        const EQUIP_COMMAND: u32 = 0x0203_405A;
        const EQUIP_ELAPSED: u32 = 0x0203_405C;
        const EQUIP_BUFFER: u32 = 0x0203_4060;
        const EQUIP_SCRIPTS: u32 = 0x087A_773C;
        const BODY_GROUP_POINTER: u32 = 0x0203_3F3C;
        const MOUNT_OBJECTS: u32 = 0x0203_3F40;

        fn equip_state() -> (u8, u8) { (rd8(EQUIP_STATE), rd8(EQUIP_READY)) }
        fn script_entry(zoid: u32, slot: u32) -> u32 { EQUIP_SCRIPTS + zoid * 40 + slot * 4 }
        /// Replaces one script table entry and restores it on drop.
        struct ScriptGuard { addr: u32, saved: u32 }
        impl ScriptGuard {
            fn patch(zoid: u32, slot: u32, value: u32) -> Self {
                let addr = script_entry(zoid, slot);
                let saved = rd32(addr);
                wr32(addr, value);
                ScriptGuard { addr, saved }
            }
        }
        impl Drop for ScriptGuard { fn drop(&mut self) { wr32(self.addr, self.saved); } }
        /// Any real compressed script in the table.
        fn real_script() -> u32 {
            (0..0x80u32).flat_map(|z| (0..10u32).map(move |s| (z, s)))
                .map(|(z, s)| rd32(script_entry(z, s)))
                .find(|&v| (0x0800_0000..0x0A00_0000).contains(&v)).expect("a script")
        }
        fn body_group() -> u32 {
            let group = ANIM_SCRATCH + 0x600;
            for off in 0..0xC0 { wr8(group + off, 0xEE); }
            wr32(BODY_GROUP_POINTER, group);
            group
        }

        #[test]
        fn equipment_slots_zero_to_two_unpause_the_mount_animation() {
            let Some(_guard) = setup() else { return };
            for slot in 0..3u32 {
                let object = ANIM_SCRATCH + 0x700;
                wr32(object, 0xFFFF_FFFF);
                for i in 0..3 { wr32(MOUNT_OBJECTS + i * 4, 0); }
                wr32(MOUNT_OBJECTS + slot * 4, object);
                wr8(EQUIP_READY, 9);
                unsafe { start_zoid_equipment_animation(7, slot as u8) };
                assert_eq!((rd8(EQUIP_ZOID), rd8(EQUIP_SLOT)), (7, slot as u8));
                assert_eq!(rd32(object), 0xFFFF_FFF7, "only the paused bit is cleared (slot {slot})");
                assert_eq!(equip_state(), (2, 0));
            }
            for i in 0..3 { wr32(MOUNT_OBJECTS + i * 4, 0); }
            unsafe { start_zoid_equipment_animation(7, 1) };
            assert_eq!(equip_state(), (0, 1), "no mount object means idle");
            wr32(MOUNT_OBJECTS + 12, ANIM_SCRATCH + 0x700);
            wr32(ANIM_SCRATCH + 0x700, 0xFFFF_FFFF);
            unsafe { start_zoid_equipment_animation(7, 3) };
            assert_eq!(equip_state(), (0, 1), "slot 3 is always idle");
            assert_eq!(rd32(ANIM_SCRATCH + 0x700), 0xFFFF_FFFF);
        }

        #[test]
        fn a_scripted_slot_decompresses_the_script_and_starts_it() {
            let Some(_guard) = setup() else { return };
            let script = real_script();
            let _g = ScriptGuard::patch(10, 2, script);
            for i in 0..16 { wr8(EQUIP_BUFFER + i, 0xEE); }
            wr16(EQUIP_COMMAND, 9);
            wr16(EQUIP_ELAPSED, 9);
            unsafe { start_zoid_equipment_animation(10, 6) };
            assert_eq!(equip_state(), (1, 0));
            assert_eq!((rd16(EQUIP_COMMAND), rd16(EQUIP_ELAPSED)), (0, 0));
            assert_ne!(rd8(EQUIP_BUFFER), 0xEE, "the script was decompressed into the buffer");
            assert_eq!((rd8(EQUIP_ZOID), rd8(EQUIP_SLOT)), (10, 6));
        }

        #[test]
        fn zoids_without_a_script_or_special_case_stay_idle() {
            let Some(_guard) = setup() else { return };
            let _g = ScriptGuard::patch(10, 2, 0);
            let _g2 = ScriptGuard::patch(0x40, 3, 0);
            let _g3 = ScriptGuard::patch(0x41, 1, 0);
            let _g4 = ScriptGuard::patch(0x1A, 0, 0);
            for (zoid, slot) in [(10u8, 6u8), (0x40, 7), (0x41, 5), (0x1A, 4)] {
                wr8(EQUIP_STATE, 9);
                unsafe { start_zoid_equipment_animation(zoid, slot) };
                assert_eq!(equip_state(), (0, 1), "zoid {zoid} slot {slot}");
            }
        }

        #[test]
        fn a_few_zoids_start_their_body_animation_directly_when_they_have_no_script() {
            let Some(_guard) = setup() else { return };
            let phase = |g: u32| rd32(g + 0x8C);
            let selector = |g: u32| rd32(g + 0x90);
            // Zero Schneider, second slot
            let _a = ScriptGuard::patch(0x1A, 1, 0);
            let g = body_group();
            unsafe { start_zoid_equipment_animation(0x1A, 5) };
            assert_eq!((phase(g), equip_state()), (1, (2, 0)));
            // Berserk Fury slots 0, 2
            let _b = ScriptGuard::patch(0x40, 0, 0);
            let _c = ScriptGuard::patch(0x40, 2, 0);
            let g = body_group();
            unsafe { start_zoid_equipment_animation(0x40, 4) };
            assert_eq!((phase(g), selector(g), equip_state()), (1, 2, (2, 0)));
            let g = body_group();
            unsafe { start_zoid_equipment_animation(0x40, 6) };
            assert_eq!((phase(g), selector(g), equip_state()), (1, 1, (2, 0)));
            // Strum Fury slot 0
            let _d = ScriptGuard::patch(0x41, 0, 0);
            let g = body_group();
            unsafe { start_zoid_equipment_animation(0x41, 4) };
            assert_eq!((phase(g), equip_state()), (1, (2, 0)));
            assert_eq!(selector(g), 0xEEEE_EEEE, "Strum Fury leaves the selector alone");
        }

        #[test]
        fn a_few_zoids_adjust_their_body_animation_when_a_script_starts() {
            let Some(_guard) = setup() else { return };
            let script = real_script();
            let _a = ScriptGuard::patch(0x40, 1, script);
            let g = body_group();
            unsafe { start_zoid_equipment_animation(0x40, 5) };
            assert_eq!((rd32(g + 0x8C), rd32(g + 0x90), equip_state()), (1, 0, (1, 0)));
            let _b = ScriptGuard::patch(0x74, 2, script);
            let g = body_group();
            unsafe { start_zoid_equipment_animation(0x74, 6) };
            assert_eq!((rd32(g + 0x8C), rd32(g + 0x90), equip_state()), (1, 1, (1, 0)));
            // other slots of those zoids leave the body group alone
            let _c = ScriptGuard::patch(0x40, 3, script);
            let g = body_group();
            unsafe { start_zoid_equipment_animation(0x40, 7) };
            assert_eq!((rd32(g + 0x8C), rd32(g + 0x90), equip_state()), (0xEEEE_EEEE, 0xEEEE_EEEE, (1, 0)));
        }

        #[test]
        fn resetting_the_equipment_animation_marks_it_ready() {
            let Some(_guard) = setup() else { return };
            wr8(EQUIP_STATE, 2);
            wr8(EQUIP_READY, 0);
            unsafe { reset_zoid_equipment_animation() };
            assert_eq!((rd8(EQUIP_SLOT), equip_state()), (0xFF, (0, 1)));
        }

        // ---- animation script / per-frame update / backgrounds / groups ----
        unsafe extern "C" {
            #[link_name = "func_080D1090"]
            fn update_animation_script();
            #[link_name = "func_080D1B78"]
            fn update_animation();
            #[link_name = "func_080D18F0"]
            fn update_speed_line_background();
            #[link_name = "func_080D1A24"]
            fn speed_line_ready() -> i32;
            #[link_name = "func_080D1A44"]
            fn update_background_slide();
            #[link_name = "func_080D1B58"]
            fn background_slide_finished() -> i32;
            #[link_name = "func_080E083C"]
            fn create_animation_group(zoid: u32, kind: u32, x: u32, y: u32, flags: i32) -> u32;
        }
        const SPEED_LINE_FRAME: u32 = 0x0203_4860;
        const SLIDE_FRAME: u32 = 0x0203_4861;
        const SCENE_SIDE: u32 = 0x0203_3F36;
        const FINISH_DELAY: u32 = 0x0203_4050;
        const HELD_BUTTONS: u32 = 0x0300_000C;
        const FIELD_EVENT_ACTIVE: u32 = 0x0203_0664;
        const BLEND_CONTROL: u32 = 0x0300_004E;
        const BLEND_LEVEL: u32 = 0x0300_0050;
        const DISPLAY_CONTROL: u32 = 0x0300_004C;

        /// Writes a script of (delay, x, y, priority) commands at ANIM_SCRATCH + 0x800 and points the state at it.
        fn load_script(cmds: &[(i16, u16, u16, u16)]) -> u32 {
            let base = ANIM_SCRATCH + 0x800;
            for (i, c) in cmds.iter().enumerate() {
                let a = base + i as u32 * 8;
                wr16(a, c.0 as u16); wr16(a + 2, c.1); wr16(a + 4, c.2); wr16(a + 6, c.3);
            }
            wr32(ANIM_STATE + 0x10, base);
            wr32(ANIM_STATE + 0x14, base);
            base
        }
        fn clear_anim_state() {
            unsafe { clear_sprite_pools() };
            for i in 0..0x60 { wr8(ANIM_STATE + i, 0); }
            wr8(ANIM_STATE, 1);
        }

        #[test]
        fn a_finished_script_with_no_groups_left_marks_the_animation_finished() {
            let Some(_guard) = setup() else { return };
            clear_anim_state();
            load_script(&[(-1, 0, 0, 0)]);
            unsafe { update_animation_script() };
            assert_eq!(rd8(ANIM_STATE), 2);
            clear_anim_state();
            load_script(&[(-1, 0, 0, 0)]);
            wr32(ANIM_STATE + 0x20 + 15 * 4, ANIM_SCRATCH + 0x900);
            wr32(ANIM_SCRATCH + 0x900, 1);
            unsafe { update_animation_script() };
            assert_eq!(rd8(ANIM_STATE), 1, "a live group in the last slot keeps it running");
            assert_eq!(rd32(ANIM_STATE + 0x20 + 15 * 4), ANIM_SCRATCH + 0x900);
            wr32(ANIM_SCRATCH + 0x900, 0xFFFF_FFFE);
            unsafe { update_animation_script() };
            assert_eq!(rd32(ANIM_STATE + 0x20 + 15 * 4), 0, "a group whose active bit is clear is forgotten");
            assert_eq!(rd8(ANIM_STATE), 2, "and then the animation finishes");
        }

        #[test]
        fn the_script_delay_counts_down_before_the_next_command_runs() {
            let Some(_guard) = setup() else { return };
            clear_anim_state();
            let base = load_script(&[(0, 0, 0, 0), (-1, 0, 0, 0)]);
            wr16(ANIM_STATE + 0x1C, 3);
            wr8(ANIM_STATE + 0xE, 7);
            unsafe { update_animation_script() };
            assert_eq!(rd16(ANIM_STATE + 0x1C), 2);
            assert_eq!(rd32(ANIM_STATE + 0x10), base, "the cursor has not moved");
            assert_eq!(rd8(ANIM_STATE + 0xE), 7);
            assert_eq!(rd8(ANIM_STATE), 1);
        }

        #[test]
        fn a_script_command_spawns_a_group_and_sets_the_delay() {
            let Some(_guard) = setup() else { return };
            clear_anim_state();
            let base = load_script(&[(5, 10, 20, 1), (-1, 0, 0, 0)]);
            wr16(ANIM_STATE + 6, 100);
            wr16(ANIM_STATE + 8, 200);
            wr16(ANIM_STATE + 0xA, 0x40);
            wr8(ANIM_STATE + 5, 0);
            unsafe { update_animation_script() };
            let group = rd32(ANIM_STATE + 0x20);
            assert_ne!(group, 0, "the first free slot receives the group");
            assert_eq!(rd32(ANIM_STATE + 0x24), 0);
            assert_eq!((rd32(group + 4) as i32, rd32(group + 8) as i32), (110, 220), "screen anchor: command + offset");
            assert_eq!(rd16(ANIM_STATE + 0x1C), 5, "the delay is not counted down on the frame the script ends");
            assert_eq!(rd32(ANIM_STATE + 0x10), base + 8);
            assert_eq!(rd8(ANIM_STATE + 0xE), 1);
            assert_eq!(rd32(group + 0xA8), (1 << 6) + 0x40, "sprite flags are (priority << 6) + the state's flags");
        }

        #[test]
        fn a_second_command_goes_in_the_next_free_slot() {
            let Some(_guard) = setup() else { return };
            clear_anim_state();
            load_script(&[(0, 1, 1, 0), (0, 2, 2, 0), (9, 3, 3, 0), (-1, 0, 0, 0)]);
            unsafe { update_animation_script() };
            let slots: Vec<u32> = (0..4).map(|i| rd32(ANIM_STATE + 0x20 + i * 4)).collect();
            assert!(slots[0] != 0 && slots[1] != 0 && slots[2] != 0 && slots[3] == 0, "{slots:?}");
            assert_eq!(rd8(ANIM_STATE + 0xE), 3, "commands with no delay run in the same frame");
            assert_eq!(rd16(ANIM_STATE + 0x1C), 9, "the last command is followed by END, so no countdown");
        }

        #[test]
        fn a_loop_command_repeats_until_its_count_then_falls_through() {
            let Some(_guard) = setup() else { return };
            clear_anim_state();
            // command 0 spawns (delay 1), command 1 loops back twice
            let base = load_script(&[(1, 0, 0, 0)]);
            // a loop command is only 4 bytes: (-2, count), followed here by END
            wr16(base + 8, 0xFFFE); wr16(base + 10, 2); wr16(base + 12, 0xFFFF);
            unsafe { update_animation_script() }; // spawn, delay 1 -> 0 after countdown
            assert_eq!((rd16(ANIM_STATE + 0x1C), rd32(ANIM_STATE + 0x10)), (0, base + 8));
            unsafe { update_animation_script() }; // loop #1 jumps back, respawns
            assert_eq!(rd16(ANIM_STATE + 0x1A), 1);
            assert_eq!(rd8(ANIM_STATE + 0xE), 2);
            assert_eq!(rd32(ANIM_STATE + 0x10), base + 8);
            unsafe { update_animation_script() }; // loop #2 == count: falls through to END
            assert_eq!(rd16(ANIM_STATE + 0x1A), 2);
            assert_eq!(rd32(ANIM_STATE + 0x10), base + 12, "the loop command is 4 bytes, so it lands on the END command");
            assert_eq!(rd8(ANIM_STATE + 0xE), 2);
        }

        #[test]
        fn the_flash_projectile_callback_alternates_by_spawn_count() {
            let Some(_guard) = setup() else { return };
            for (spawns, expected) in [(0u8, 1u32), (1, 2), (2, 1), (5, 2)] {
                clear_anim_state();
                load_script(&[(0, 0, 0, 0), (-1, 0, 0, 0)]);
                wr16(ANIM_STATE + 0x18, 1);
                wr8(ANIM_STATE + 0xE, spawns);
                unsafe { update_animation_script() };
                let group = rd32(ANIM_STATE + 0x20);
                let table = 0x087A_2D1Cu32 + expected * 8;
                assert_eq!(rd32(group + 0xB0), rd32(table + 4), "init callback for kind {expected} (spawn {spawns})");
            }
        }

        #[test]
        fn the_tripled_callback_swaps_in_scene_specific_kinds_two_out_of_three_spawns() {
            let Some(_guard) = setup() else { return };
            for (scene, spawns, expected) in [(0u8, 0u8, 0x5Fu32), (0, 1, 0x61), (0xD, 1, 0x60), (0xD, 3, 0x5F), (0xD, 2, 0x60), (0, 4, 0x61)] {
                clear_anim_state();
                load_script(&[(0, 0, 0, 0), (-1, 0, 0, 0)]);
                wr16(ANIM_STATE + 0x18, 0x5F);
                wr8(ANIM_STATE + 0xE, spawns);
                wr8(BATTLE_SETUP + 2, scene);
                unsafe { update_animation_script() };
                let group = rd32(ANIM_STATE + 0x20);
                assert_eq!(rd32(group + 0xAC), rd32(0x087A_2D1C + expected * 8), "scene {scene} spawn {spawns}");
            }
        }

        // ---- per-frame update ----
        #[test]
        fn skipping_an_animation_needs_the_b_button_and_no_field_event() {
            let Some(_guard) = setup() else { return };
            for (event, held, expected) in [(0u8, 2u16, 3u8), (0, 1, 1), (1, 2, 1), (2, 2, 3), (0, 3, 3)] {
                clear_anim_state();
                load_script(&[(-1, 0, 0, 0)]);
                wr8(SPEED_LINE_FRAME, 5); // keeps the animation from running its script
                wr8(FIELD_EVENT_ACTIVE, event);
                wr16(HELD_BUTTONS, held);
                unsafe { update_animation() };
                assert_eq!(rd8(ANIM_STATE), expected, "event {event} held {held:#x}");
            }
            wr8(SPEED_LINE_FRAME, 0);
            wr16(HELD_BUTTONS, 0);
            wr8(FIELD_EVENT_ACTIVE, 0);
        }

        #[test]
        fn an_idle_animation_is_never_skipped() {
            let Some(_guard) = setup() else { return };
            clear_anim_state();
            wr8(ANIM_STATE, 0);
            wr8(FIELD_EVENT_ACTIVE, 0);
            wr16(HELD_BUTTONS, 2);
            unsafe { update_animation() };
            assert_eq!(rd8(ANIM_STATE), 0);
            wr16(HELD_BUTTONS, 0);
        }

        #[test]
        fn a_finished_animation_goes_idle_after_thirty_ready_frames() {
            let Some(_guard) = setup() else { return };
            wr8(FIELD_EVENT_ACTIVE, 0);
            wr16(HELD_BUTTONS, 0);
            wr8(SPEED_LINE_FRAME, 0);
            wr8(SLIDE_FRAME, 0);
            unsafe { reset_zoid_equipment_animation() };
            clear_anim_state();
            wr8(ANIM_STATE, 2);
            load_script(&[(-1, 0, 0, 0)]);
            wr32(FINISH_DELAY, 0);
            for frame in 1..30 {
                unsafe { update_animation() };
                assert_eq!(rd32(FINISH_DELAY), frame);
                assert_eq!(rd8(ANIM_STATE), 2, "frame {frame}");
            }
            unsafe { update_animation() };
            assert_eq!(rd8(ANIM_STATE), 0, "the thirtieth frame ends it");
        }

        // ---- speed line and slide backgrounds ----
        #[test]
        fn the_speed_line_background_is_ready_only_outside_its_fade_in() {
            let Some(_guard) = setup() else { return };
            for (frame, ready) in [(0u8, 1), (1, 0), (0x10, 0), (0x20, 0), (0x21, 1), (0xFF, 1)] {
                wr8(SPEED_LINE_FRAME, frame);
                assert_eq!(unsafe { speed_line_ready() }, ready, "frame {frame:#x}");
            }
            wr8(SPEED_LINE_FRAME, 0);
        }

        #[test]
        fn the_background_slide_is_finished_only_after_its_fade() {
            let Some(_guard) = setup() else { return };
            for (frame, done) in [(0u8, 1), (1, 0), (0x20, 0), (0x40, 0), (0x41, 1), (0xFF, 1)] {
                wr8(SLIDE_FRAME, frame);
                assert_eq!(unsafe { background_slide_finished() }, done, "frame {frame:#x}");
            }
            wr8(SLIDE_FRAME, 0);
        }

        #[test]
        fn the_speed_line_background_fades_in_and_scrolls() {
            let Some(_guard) = setup() else { return };
            wr8(SCENE_SIDE, 0);
            wr32(CAMERA_SCROLL + 8, 0);
            wr8(SPEED_LINE_FRAME, 0);
            unsafe { update_speed_line_background() };
            assert_eq!(rd8(SPEED_LINE_FRAME), 0, "off stays off");
            assert_eq!(rd32(CAMERA_SCROLL + 8), 0);
            wr8(SPEED_LINE_FRAME, 1);
            wr16(DISPLAY_CONTROL, 0);
            unsafe { update_speed_line_background() };
            assert_eq!(rd8(SPEED_LINE_FRAME), 2);
            assert_eq!(rd16(DISPLAY_CONTROL), 0x200);
            assert_eq!((rd16(BLEND_CONTROL), rd16(BLEND_LEVEL)), (0x442, 0x1000));
            assert_eq!(rd16(0x0400_000A), 0x170B);
            assert_eq!(rd32(CAMERA_SCROLL + 8), 0, "frame 1 returns before scrolling");
            wr8(SPEED_LINE_FRAME, 6);
            unsafe { update_speed_line_background() };
            assert_eq!(rd16(BLEND_LEVEL), ((0x20 - 6) / 2) << 8 | 3);
            assert_eq!(rd8(SPEED_LINE_FRAME), 7);
            assert_eq!(rd32(CAMERA_SCROLL + 8) as i32, -0x1000, "left-facing side scrolls left");
            wr8(SCENE_SIDE, 1);
            wr8(SPEED_LINE_FRAME, 7);
            unsafe { update_speed_line_background() };
            assert_eq!(rd32(CAMERA_SCROLL + 8) as i32, 0, "right-facing side scrolls right");
            wr16(DISPLAY_CONTROL, 0xFFFF);
            wr8(SPEED_LINE_FRAME, 0x20);
            unsafe { update_speed_line_background() };
            assert_eq!((rd16(BLEND_CONTROL), rd16(BLEND_LEVEL)), (0x740, 0x810));
            assert_eq!(rd16(DISPLAY_CONTROL), 0xFBFF);
            assert_eq!(rd8(SPEED_LINE_FRAME), 0x21);
            wr8(SPEED_LINE_FRAME, 0x21);
            wr16(BLEND_LEVEL, 0x1234);
            unsafe { update_speed_line_background() };
            assert_eq!(rd8(SPEED_LINE_FRAME), 0x21, "after the fade the counter holds");
            assert_eq!(rd16(BLEND_LEVEL), 0x1234);
            wr8(SPEED_LINE_FRAME, 0);
        }

        #[test]
        fn the_background_slide_fades_in_then_out_while_drifting() {
            let Some(_guard) = setup() else { return };
            wr8(SCENE_SIDE, 0);
            wr8(SLIDE_FRAME, 0);
            wr32(CAMERA_SCROLL + 8, 0x77);
            unsafe { update_background_slide() };
            assert_eq!(rd32(CAMERA_SCROLL + 8), 0x77);
            wr32(CAMERA_SCROLL, 0x1234);
            wr32(CAMERA_SCROLL + 4, 0x5678);
            wr16(DISPLAY_CONTROL, 0);
            wr8(SLIDE_FRAME, 1);
            unsafe { update_background_slide() };
            assert_eq!((rd32(CAMERA_SCROLL + 8), rd32(CAMERA_SCROLL + 12)), (0x1234, 0x5678));
            assert_eq!(rd16(BLEND_CONTROL), 0x641);
            assert_eq!(rd16(DISPLAY_CONTROL), 0x200);
            assert_eq!(rd16(BLEND_LEVEL), 0x10, "frame 1: 1/2 = 0");
            assert_eq!(rd8(SLIDE_FRAME), 2);
            wr8(SLIDE_FRAME, 0x10);
            unsafe { update_background_slide() };
            assert_eq!(rd16(BLEND_LEVEL), 0x810 & 0 | (8 << 8) | 0x10);
            assert_eq!(rd32(CAMERA_SCROLL + 8), 0x1234, "no drift during the fade in");
            wr8(SLIDE_FRAME, 0x20);
            unsafe { update_background_slide() };
            assert_eq!(rd8(SLIDE_FRAME), 0x21, "frame 0x20 only advances");
            wr8(SLIDE_FRAME, 0x30);
            unsafe { update_background_slide() };
            assert_eq!(rd16(BLEND_LEVEL), (8 << 8) | 0x10);
            assert_eq!(rd32(CAMERA_SCROLL + 8) as i32, 0x1234 - 0x800, "left side drifts left");
            wr8(SCENE_SIDE, 1);
            wr8(SLIDE_FRAME, 0x30);
            unsafe { update_background_slide() };
            assert_eq!(rd32(CAMERA_SCROLL + 8) as i32, 0x1234, "right side drifts right");
            wr32(CAMERA_SCROLL + 8, 0xFFFF);
            wr8(SLIDE_FRAME, 0x30);
            unsafe { update_background_slide() };
            assert_eq!(rd32(CAMERA_SCROLL + 8), 0x1_07FF, "right drift continues up to 0xFFFF");
            wr32(CAMERA_SCROLL + 8, 0x1_0000);
            wr8(SLIDE_FRAME, 0x30);
            unsafe { update_background_slide() };
            assert_eq!(rd32(CAMERA_SCROLL + 8), 0x1_0000, "and stops past it");
            wr8(SCENE_SIDE, 0);
            wr32(CAMERA_SCROLL + 8, (-0xFFFFi32) as u32);
            wr8(SLIDE_FRAME, 0x30);
            unsafe { update_background_slide() };
            assert_eq!(rd32(CAMERA_SCROLL + 8) as i32, -0xFFFF - 0x800);
            wr32(CAMERA_SCROLL + 8, (-0x10000i32) as u32);
            wr8(SLIDE_FRAME, 0x30);
            unsafe { update_background_slide() };
            assert_eq!(rd32(CAMERA_SCROLL + 8) as i32, -0x10000, "left drift stops at -0x10000");
            wr16(DISPLAY_CONTROL, 0xFFFF);
            wr8(SLIDE_FRAME, 0x40);
            unsafe { update_background_slide() };
            assert_eq!((rd16(BLEND_CONTROL), rd16(BLEND_LEVEL)), (0x740, 0x810));
            assert_eq!(rd16(DISPLAY_CONTROL), 0xFDFF);
            assert_eq!(rd8(SLIDE_FRAME), 0x41);
            unsafe { update_background_slide() };
            assert_eq!(rd8(SLIDE_FRAME), 0x41, "finished");
            wr8(SLIDE_FRAME, 0);
        }

        // ---- group anchors ----
        const ZOID_SCROLL_X: u32 = 0x0203_4034;
        fn anchor_group(anchor: u8, zoid: u32, slot: u8, x: i16, y: i16) -> (i32, i32) {
            wr8(ANIM_STATE + 5, anchor);
            wr8(ANIM_STATE + 2, zoid as u8);
            wr8(ANIM_STATE + 3, slot);
            let g = unsafe { create_animation_group(zoid, 0, x as u16 as u32, y as u16 as u32, 0) };
            (rd32(g + 4) as i32, rd32(g + 8) as i32)
        }

        #[test]
        fn animation_groups_are_positioned_relative_to_their_anchor() {
            let Some(_guard) = setup() else { return };
            clear_anim_state();
            wr32(ZOID_SCROLL_X, 0x2_5000);          // /0x100 = 0x250
            wr32(CAMERA_SCROLL + 4, 0x1_8000);      // /0x100 = 0x180
            assert_eq!(anchor_group(0, 3, 1, 10, -20), (10, -20));
            assert_eq!(anchor_group(4, 3, 1, 1000, 500), (1000 - 0x250, 500 - 0x180));
            let eq = |z: u32, s: u32, k: u32| rd16(0x087E_C38C + (z * 16 + s * 2 + k) * 2) as i16 as i32;
            assert_eq!(anchor_group(8, 3, 2, 10, 20), (10 + eq(3, 2, 0) - 0x250, 20 + eq(3, 2, 1) - 0x180));
            for p in 0..6u32 {
                let tbl = |z: u32, k: u32| rd16(0x087E_B08C + (z * 16 + p * 2 + k) * 2) as i16 as i32;
                assert_eq!(anchor_group(12 + 4 * p as u8, 5, 0, 7, -9), (7 + tbl(5, 0) - 0x250, -9 + tbl(5, 1) - 0x180), "point {p}");
            }
            wr32(ZOID_SCROLL_X, (-0x2_5000i32) as u32);
            assert_eq!(anchor_group(4, 3, 1, 0, 0).0, 0x250, "scroll is divided toward zero and subtracted");
        }

        #[test]
        fn animation_groups_store_their_sprite_flags_and_pick_callbacks_by_kind() {
            let Some(_guard) = setup() else { return };
            clear_anim_state();
            wr8(ANIM_STATE + 5, 0);
            let g = unsafe { create_animation_group(0, 9, 0, 0, 0x1C0) };
            assert_eq!(rd32(g + 0xAC), rd32(0x087A_2D1C + 9 * 8));
            assert_eq!(rd32(g + 0xB0), rd32(0x087A_2D1C + 9 * 8 + 4));
            assert_eq!(rd32(g + 0xA8), 0x1C0, "sprite flags");
            wr8(ANIM_STATE + 1, 0);
            let a = unsafe { create_animation_group(0, 0, 0, 0, 0) };
            wr8(ANIM_STATE + 1, 1);
            let b = unsafe { create_animation_group(0, 0, 0, 0, 0) };
            assert_eq!(rd32(a) & 2, 0, "side 0 is not reversed");
            assert_eq!(rd32(b) & 2, 2, "any other side is");
        }

        #[test]
        fn all_sixteen_group_slots_can_be_used_and_extra_groups_are_dropped() {
            let Some(_guard) = setup() else { return };
            clear_anim_state();
            let cmds: Vec<(i16, u16, u16, u16)> = (0..17).map(|i| (0, i, 0, 0)).chain([(-1, 0, 0, 0)]).collect();
            load_script(&cmds);
            unsafe { clear_sprite_pools() };
            unsafe { update_animation_script() };
            // 16 sprite groups exist at most, so the 17th creation fails; only check the state slots
            let used = (0..16).filter(|&i| rd32(ANIM_STATE + 0x20 + i * 4) != 0).count();
            assert_eq!(used, 16);
        }

        #[test]
        fn mirrored_tilemaps_reverse_each_row_and_flip_every_tile() {
            let Some(_guard) = setup() else { return };
            unsafe extern "C" {
                #[link_name = "func_0809AC30"]
                fn load_mirrored_bg_tilemap(map: i32, block: u8, mirrored: i32, work: i32);
            }
            let (plain, mirrored) = (0x0600_0000u32 + 0x17 * 0x800, 0x0600_0000u32 + 0x18 * 0x800);
            for i in 0..0x400 { wr16(plain + i * 2, 0); wr16(mirrored + i * 2, 0); }
            unsafe {
                load_mirrored_bg_tilemap(0x0810_8DD0, 0x17, 0, 0x0203_0000);
                load_mirrored_bg_tilemap(0x0810_8DD0, 0x18, 1, 0x0203_0000);
            }
            assert!((0..0x400).any(|i| rd16(plain + i * 2) != 0), "the plain map has content");
            for row in 0..32u32 {
                for col in 0..32u32 {
                    assert_eq!(rd16(mirrored + (row * 32 + col) * 2), rd16(plain + (row * 32 + 31 - col) * 2) ^ 0x400, "row {row} col {col}");
                }
            }
        }

        // ---- selection helpers and background shake ----
        unsafe extern "C" {
            #[link_name = "func_080CBE08"]
            fn is_selected_target_choice_valid(side: i32, choice: i32) -> i32;
            #[link_name = "func_080BFAD0"]
            fn remove_battle_action_effects(side: u8, unit: u8, bank: u8);
            #[link_name = "func_080CD5CC"]
            fn build_selected_target_list();
            #[link_name = "func_080D2244"]
            fn update_background_shake();
            #[link_name = "func_080D218C"]
            fn start_background_shake();
            #[link_name = "func_080D2200"]
            fn request_background_shake_stop();
        }
        const SHAKE_STATE: u32 = 0x0203_4869;
        const SHAKE_FRAME: u32 = 0x0203_486A;

        #[test]
        fn a_target_choice_is_valid_when_any_unit_on_that_side_can_be_hit() {
            let Some(_guard) = setup() else { return };
            for off in 0..CHOICES_SIZE { wr8(CHOICES + off, 0); }
            // the action being picked is the one after those already chosen
            wr8(SELECTION, 2);
            wr8(SELECTION + 1 + 2, 4); // equipment slots[2] = 4
            let flags_addr = |choice: u32, side: u32, unit: u32| choice_addr(4, 2, choice) + 4 + side * 0x48 + unit * 0xC;
            assert_eq!(unsafe { is_selected_target_choice_valid(1, 3) }, 0);
            for unit in 0..6 {
                for (side, choice) in [(0u32, 3u32), (1, 2), (1, 4)] {
                    wr16(flags_addr(choice, side, unit), 0x02);
                }
            }
            assert_eq!(unsafe { is_selected_target_choice_valid(1, 3) }, 0, "other bits do not count");
            wr16(flags_addr(3, 0, 5), 1);
            assert_eq!(unsafe { is_selected_target_choice_valid(1, 3) }, 0, "valid unit is on the other side");
            assert_eq!(unsafe { is_selected_target_choice_valid(0, 3) }, 1, "the last unit slot counts");
            wr16(flags_addr(3, 0, 5), 0);
            wr16(flags_addr(3, 1, 0), 0x03);
            assert_eq!(unsafe { is_selected_target_choice_valid(1, 3) }, 1, "the first unit slot counts");
            assert_eq!(unsafe { is_selected_target_choice_valid(1, 2) }, 0, "other choices are independent");
            assert_eq!(unsafe { is_selected_target_choice_valid(1, 4) }, 0);
            // a different action index reads a different action
            wr8(SELECTION, 1);
            assert_eq!(unsafe { is_selected_target_choice_valid(1, 3) }, 0);
        }

        const REMOVAL_MASKS: u32 = 0x0203_ED28;
        #[test]
        fn action_effects_flagged_in_a_removal_mask_are_removed() {
            let Some(_guard) = setup() else { return };
            reset_unit(0, 1);
            arena();
            let set = |i: u32, flags: u16| { wr16(effect_addr(0, 1, i) + 4, flags); wr16(effect_addr(0, 1, i) + 6, 5); };
            // removing an effect shifts the later ones down, so only one flagged effect is used here
            set(0, 0x2000 | 0x0002); // action lifetime, not flagged
            set(1, 0x2000 | 0x0001); // action lifetime, flagged
            set(2, 0x4000 | 0x0001); // other lifetime, flagged
            set(3, 0x0001);          // no lifetime, flagged
            let mask_addr = |bank: u32, side: u32, unit: u32| REMOVAL_MASKS + (bank + 1) * 48 + side * 24 + unit * 4;
            for bank in 0..3 { for side in 0..2 { for unit in 0..6 { wr32(mask_addr(bank, side, unit), 0); } } }
            wr32(mask_addr(1, 0, 1), (1 << 1) | (1 << 2) | (1 << 3));
            wr32(mask_addr(0, 0, 1), 0xFFFF_FFFF); // a different bank must not be used
            unsafe { remove_battle_action_effects(0, 1, 1) };
            let after: Vec<u16> = (0..4).map(|i| kind_flags(0, 1, i)).collect();
            assert_eq!(after, vec![0x2002, 0, 0x4001, 0x0001], "only the flagged action effect is removed (leaving a gap)");
            // the last slot is checked as well
            for i in 0..4 { wr16(effect_addr(0, 1, i) + 4, 0); }
            set(31, 0x2000 | 0x0001);
            wr32(mask_addr(1, 0, 1), 1 << 31);
            unsafe { remove_battle_action_effects(0, 1, 1) };
            assert_eq!(kind_flags(0, 1, 31), 0);
            // a bank that does not flag it leaves it alone
            set(5, 0x2000 | 0x0001);
            unsafe { remove_battle_action_effects(0, 1, 2) };
            assert_eq!(kind_flags(0, 1, 5), 0x2001);
            unsafe { remove_battle_action_effects(0, 1, 0) };
            assert_eq!(kind_flags(0, 1, 5), 0, "bank 0 flags everything");
        }

        #[test]
        fn inactive_units_keep_their_action_effects() {
            let Some(_guard) = setup() else { return };
            arena();
            reset_unit(1, 1);
            wr16(effect_addr(1, 1, 0) + 4, 0x2001);
            for bank in 0..3 { for side in 0..2 { for unit in 0..6 { wr32(REMOVAL_MASKS + (bank + 1) * 48 + side * 24 + unit * 4, 0xFFFF_FFFF); } } }
            assert_eq!(unsafe { is_battle_unit_active(1, 1) }, 0, "side 1 unit 1 is knocked out");
            unsafe { remove_battle_action_effects(1, 1, 0) };
            assert_eq!(kind_flags(1, 1, 0), 0x2001);
        }

        const TARGET_LIST: u32 = BATTLE_STATE + 0xA058;
        const TARGET_OUTCOMES: u32 = 0x0203_ED02;
        #[test]
        fn the_selected_target_list_collects_each_affected_unit_once() {
            let Some(_guard) = setup() else { return };
            for i in 0..12 { wr8(TARGET_LIST + i * 2, 0x12); wr8(TARGET_LIST + i * 2 + 1, 0x34); }
            for i in 0..36 { wr8(TARGET_OUTCOMES + i, 0); }
            wr8(SELECTION, 3);
            let outcome = |action: u32, side: u32, unit: u32, v: u8| wr8(TARGET_OUTCOMES + action * 12 + side * 6 + unit, v);
            outcome(0, 1, 2, 5);
            outcome(0, 0, 4, 1);
            outcome(1, 1, 2, 7); // same unit again: listed once
            outcome(1, 0, 4, 1); // the list's first entry again: listed once
            outcome(2, 0, 0, 2);
            outcome(3, 1, 1, 9); // a fourth action is not selected
            unsafe { build_selected_target_list() };
            let entries: Vec<(u8, u8)> = (0..12).map(|i| (rd8(TARGET_LIST + i * 2), rd8(TARGET_LIST + i * 2 + 1))).collect();
            assert_eq!(&entries[..3], &[(0, 4), (1, 2), (0, 0)], "scan order is by action, then side, then unit: {entries:?}");
            assert!(entries[3..].iter().all(|e| e.0 == 0xFF), "{entries:?}");
        }

        #[test]
        fn the_selected_target_list_holds_twelve_entries() {
            let Some(_guard) = setup() else { return };
            for i in 0..36 { wr8(TARGET_OUTCOMES + i, 1); }
            wr8(SELECTION, 3);
            for i in 0..40 { wr8(TARGET_LIST + 24 + i, 0x77); }
            unsafe { build_selected_target_list() };
            let entries: Vec<(u8, u8)> = (0..12).map(|i| (rd8(TARGET_LIST + i * 2), rd8(TARGET_LIST + i * 2 + 1))).collect();
            let expected: Vec<(u8, u8)> = (0..2).flat_map(|s| (0..6).map(move |u| (s, u))).collect();
            assert_eq!(entries, expected);
            assert_eq!(rd8(TARGET_LIST + 24), 0x77, "nothing is written past the list");
        }

        #[test]
        fn the_background_shake_swings_around_the_camera_scroll() {
            let Some(_guard) = setup() else { return };
            wr32(CAMERA_SCROLL, 1000);
            wr16(DISPLAY_CONTROL, 0);
            unsafe { start_background_shake() };
            assert_eq!((rd8(SHAKE_STATE), rd8(SHAKE_FRAME)), (1, 0));
            assert_eq!(rd16(DISPLAY_CONTROL), 0x200);
            assert_eq!((rd16(BLEND_CONTROL), rd16(BLEND_LEVEL)), (0x442, 0x1010));
            let sin = |f: i32| -> i32 {
                // Sin256: one full wave per 256 steps, amplitude 0x100
                (((f as f64) * std::f64::consts::TAU / 256.0).sin() * 256.0).round() as i32
            };
            for frame in 0..40u8 {
                unsafe { update_background_shake() };
                let s = rd32(CAMERA_SCROLL + 8) as i32 - 1000;
                let expected = sin(frame as i32 * 2) * 8;
                let expected = if frame & 1 == 1 { -expected } else { expected };
                assert!((s - expected).abs() <= 16, "frame {frame}: {s} vs {expected}");
                assert_eq!(rd8(SHAKE_FRAME), frame + 1);
            }
            wr8(SHAKE_STATE, 0);
            wr32(CAMERA_SCROLL + 8, 77);
            unsafe { update_background_shake() };
            assert_eq!(rd32(CAMERA_SCROLL + 8), 77, "an idle shake does nothing");
        }

        #[test]
        fn a_stopping_shake_ends_at_the_next_zero_crossing() {
            let Some(_guard) = setup() else { return };
            wr16(DISPLAY_CONTROL, 0xFFFF);
            for (frame, ends) in [(1u8, false), (0x3F, false), (0x40, true), (0x41, false), (0x7F, false), (0x80, true), (0xC0, true), (0xC1, false)] {
                wr8(SHAKE_STATE, 1);
                wr8(SHAKE_FRAME, frame);
                unsafe { request_background_shake_stop() };
                assert_eq!(rd8(SHAKE_STATE), 2);
                unsafe { update_background_shake() };
                if ends {
                    assert_eq!(rd8(SHAKE_STATE), 0, "frame {frame:#x}");
                    assert_eq!(rd8(SHAKE_FRAME), frame, "the frame does not advance on the stopping frame");
                    assert_eq!(rd16(DISPLAY_CONTROL) & 0x200, 0);
                    wr16(DISPLAY_CONTROL, 0xFFFF);
                } else {
                    assert_eq!(rd8(SHAKE_STATE), 2, "frame {frame:#x}");
                    assert_eq!(rd8(SHAKE_FRAME), frame + 1);
                }
            }
        }

        // ---- selection cursors ----
        unsafe extern "C" {
            #[link_name = "func_080CC1E8"]
            fn create_cursor_sprites();
            #[link_name = "func_080CC2E4"]
            fn set_cursor_mode(mode: u8);
            #[link_name = "func_080CC8B0"]
            fn update_cursor_sprites();
            #[link_name = "func_080CC9F0"]
            fn destroy_cursor_sprites();
            #[link_name = "func_080CCA14"]
            fn show_cursor_sprites();
            #[link_name = "func_080CCA40"]
            fn hide_cursor_sprites();
            #[link_name = "func_080CC400"]
            fn move_cursor_to(slot: u8, x: i16, y: i16);
            #[link_name = "func_080CC44C"]
            fn position_equipment_cursor();
        }
        const CURSOR_SPRITES: u32 = 0x0203_3F58;
        const CURSOR_START: u32 = 0x0203_3F74;
        const CURSOR_TARGET: u32 = 0x0203_3F90;
        const CURSOR_PROGRESS: u32 = 0x0203_3FAC;
        const CURSOR_MODE: u32 = 0x0203_3FB3;
        const SELECTED_UNIT_POINTER: u32 = 0x0203_3F38;
        const FAKE_SPRITES: u32 = 0x0203_0C00; // seven 0x40-byte stand-in sprites

        fn fake_sprite(i: u32) -> u32 { FAKE_SPRITES + i * 0x40 }
        fn setup_fake_cursors() {
            for i in 0..7 {
                wr32(CURSOR_SPRITES + i * 4, fake_sprite(i));
                wr32(fake_sprite(i), 0);
                wr16(fake_sprite(i) + 4, 0);
                wr16(fake_sprite(i) + 6, 0);
                wr16(CURSOR_START + i * 4, 0); wr16(CURSOR_START + i * 4 + 2, 0);
                wr16(CURSOR_TARGET + i * 4, 0); wr16(CURSOR_TARGET + i * 4 + 2, 0);
                wr8(CURSOR_PROGRESS + i, 0);
            }
            wr8(CURSOR_MODE, 0);
        }
        fn sprite_xy(i: u32) -> (i16, i16) { (rd16(fake_sprite(i) + 4) as i16, rd16(fake_sprite(i) + 6) as i16) }

        #[test]
        fn the_lead_cursor_glides_to_its_target_in_eight_steps() {
            let Some(_guard) = setup() else { return };
            setup_fake_cursors();
            wr16(CURSOR_START, 10); wr16(CURSOR_START + 2, 100);
            wr16(CURSOR_TARGET, 50); wr16(CURSOR_TARGET + 2, 20);
            for step in 1..=8i32 {
                unsafe { update_cursor_sprites() };
                assert_eq!(rd8(CURSOR_PROGRESS), step as u8);
                assert_eq!(sprite_xy(0), ((10 + 40 * step / 8) as i16, (100 - 80 * step / 8) as i16), "step {step}");
            }
            unsafe { update_cursor_sprites() };
            assert_eq!(rd8(CURSOR_PROGRESS), 8, "progress stops at 8");
            assert_eq!(sprite_xy(0), (50, 20));
        }

        #[test]
        fn cursor_gliding_rounds_toward_zero_for_negative_deltas() {
            let Some(_guard) = setup() else { return };
            setup_fake_cursors();
            wr16(CURSOR_START, 0); wr16(CURSOR_START + 2, 0);
            wr16(CURSOR_TARGET, (-9i16) as u16); wr16(CURSOR_TARGET + 2, (-3i16) as u16);
            wr8(CURSOR_PROGRESS, 0);
            unsafe { update_cursor_sprites() };
            assert_eq!(sprite_xy(0), (-1, 0), "-9/8 = -1, -3/8 = 0");
            wr8(CURSOR_PROGRESS, 3);
            unsafe { update_cursor_sprites() };
            assert_eq!(sprite_xy(0), ((-9 * 4 / 8) as i16, (-3 * 4 / 8) as i16));
        }

        #[test]
        fn trailing_cursors_copy_the_one_before_them() {
            let Some(_guard) = setup() else { return };
            setup_fake_cursors();
            for i in 1..7 { wr16(fake_sprite(i) + 4, 100 + i as u16); wr16(fake_sprite(i) + 6, 200 + i as u16); }
            wr16(CURSOR_TARGET, 8); wr16(CURSOR_TARGET + 2, 16);
            wr8(CURSOR_PROGRESS, 7);
            unsafe { update_cursor_sprites() };
            assert_eq!(sprite_xy(0), (8, 16));
            assert_eq!(sprite_xy(1), (8, 16), "the first trailer takes the lead's new position");
            for i in 2..7 { assert_eq!(sprite_xy(i), (100 + i as i16 - 1, 200 + i as i16 - 1), "cursor {i} takes its predecessor's old position"); }
        }

        #[test]
        fn target_area_cursors_glide_independently() {
            let Some(_guard) = setup() else { return };
            setup_fake_cursors();
            wr8(CURSOR_MODE, 1);
            for i in 1..7u32 {
                wr16(CURSOR_START + i * 4, 0); wr16(CURSOR_START + i * 4 + 2, 10 * i as u16);
                wr16(CURSOR_TARGET + i * 4, 8 * i as u16); wr16(CURSOR_TARGET + i * 4 + 2, 0);
                wr8(CURSOR_PROGRESS + i, (i - 1) as u8);
            }
            wr8(CURSOR_PROGRESS, 8);
            unsafe { update_cursor_sprites() };
            for i in 1..7i32 {
                let p = i;
                assert_eq!(rd8(CURSOR_PROGRESS + i as u32), p as u8, "cursor {i} progress");
                assert_eq!(sprite_xy(i as u32), ((8 * i * p / 8) as i16, (10 * i - 10 * i * p / 8) as i16), "cursor {i}");
            }
            wr8(CURSOR_PROGRESS + 3, 8);
            unsafe { update_cursor_sprites() };
            assert_eq!(rd8(CURSOR_PROGRESS + 3), 8, "capped at 8");
        }

        #[test]
        fn switching_to_the_target_area_pins_cursors_to_the_background() {
            let Some(_guard) = setup() else { return };
            setup_fake_cursors();
            wr32(CAMERA_SCROLL, 0x500);        // 5 px
            wr32(CAMERA_SCROLL + 4, (-0x300i32) as u32); // -3 px
            for i in 0..7 { wr32(fake_sprite(i), 0x1000 | 0x20000); wr16(fake_sprite(i) + 4, 100); wr16(fake_sprite(i) + 6, 50); wr8(CURSOR_PROGRESS + i, 3); }
            unsafe { set_cursor_mode(0) };
            assert_eq!(rd8(CURSOR_MODE), 0, "requesting the current mode changes nothing");
            unsafe { set_cursor_mode(1) };
            assert_eq!(rd8(CURSOR_MODE), 1);
            assert_eq!(rd32(fake_sprite(0)), 0x1000 | 0x20000, "the lead cursor is untouched");
            assert_eq!(sprite_xy(0), (100, 50));
            assert_eq!(rd8(CURSOR_PROGRESS), 3);
            for i in 1..7 {
                assert_eq!(rd32(fake_sprite(i)), 0x20000, "background-relative flag cleared only");
                assert_eq!(sprite_xy(i), (95, 53), "scroll subtracted");
                assert_eq!(rd8(CURSOR_PROGRESS + i), 8);
            }
            unsafe { set_cursor_mode(1) };
            assert_eq!(sprite_xy(1), (95, 53), "no change when already in that mode");
        }

        #[test]
        fn switching_back_to_the_trail_gathers_cursors_at_the_lead() {
            let Some(_guard) = setup() else { return };
            setup_fake_cursors();
            wr8(CURSOR_MODE, 1);
            wr16(fake_sprite(0) + 4, 77); wr16(fake_sprite(0) + 6, 66);
            for i in 1..7 { wr32(fake_sprite(i), 0); wr16(fake_sprite(i) + 4, 1); wr8(CURSOR_PROGRESS + i, 0); }
            unsafe { set_cursor_mode(0) };
            assert_eq!(rd8(CURSOR_MODE), 0);
            for i in 1..7u32 {
                assert_eq!(rd32(fake_sprite(i)), 0x1000);
                assert_eq!(sprite_xy(i), (77, 66));
                assert_eq!((rd16(CURSOR_START + i * 4), rd16(CURSOR_START + i * 4 + 2)), (77, 66));
                assert_eq!((rd16(CURSOR_TARGET + i * 4), rd16(CURSOR_TARGET + i * 4 + 2)), (77, 66));
                assert_eq!(rd8(CURSOR_PROGRESS + i), 8);
            }
            assert_eq!((rd16(CURSOR_START), rd16(CURSOR_TARGET)), (0, 0), "the lead cursor's own positions are not touched");
        }

        #[test]
        fn cursors_are_shown_hidden_and_moved() {
            let Some(_guard) = setup() else { return };
            setup_fake_cursors();
            for i in 0..7 { wr32(fake_sprite(i), 0x1234); }
            unsafe { hide_cursor_sprites() };
            for i in 0..7 { assert_eq!(rd32(fake_sprite(i)), 0x1234 | 0x20000, "cursor {i}"); }
            unsafe { show_cursor_sprites() };
            for i in 0..7 { assert_eq!(rd32(fake_sprite(i)), 0x1234); }
            wr16(fake_sprite(4) + 4, 33); wr16(fake_sprite(4) + 6, 44);
            wr8(CURSOR_PROGRESS + 4, 8);
            unsafe { move_cursor_to(4, -5, 9) };
            assert_eq!((rd16(CURSOR_TARGET + 16), rd16(CURSOR_TARGET + 18)), ((-5i16) as u16, 9));
            assert_eq!((rd16(CURSOR_START + 16), rd16(CURSOR_START + 18)), (33, 44));
            assert_eq!(rd8(CURSOR_PROGRESS + 4), 0);
            assert_eq!(rd8(CURSOR_PROGRESS + 3), 0, "other cursors untouched");
        }

        #[test]
        fn the_equipment_cursor_moves_to_the_selected_slot_of_the_zoid() {
            let Some(_guard) = setup() else { return };
            setup_fake_cursors();
            wr8(SELECTION, 1);
            wr8(SELECTION + 1 + 1, 5); // equipment slots[1] = 5
            wr8(ANIM_SCRATCH + 0x1000, 3);
            wr32(SELECTED_UNIT_POINTER, ANIM_SCRATCH + 0x1000);
            wr16(fake_sprite(0) + 4, 12); wr16(fake_sprite(0) + 6, 13);
            unsafe { position_equipment_cursor() };
            let off = 5 * 4 + (3 << 5);
            assert_eq!(rd16(CURSOR_TARGET), rd16(0x087E_C38C + off));
            assert_eq!(rd16(CURSOR_TARGET + 2), rd16(0x087E_C38E + off));
            assert_eq!((rd16(CURSOR_START), rd16(CURSOR_START + 2)), (12, 13));
            assert_eq!(rd8(CURSOR_PROGRESS), 0);
        }

        #[test]
        fn creating_the_cursors_makes_seven_sprites_at_the_equipment_slot() {
            let Some(_guard) = setup() else { return };
            unsafe { clear_sprite_pools() };
            wr8(SELECTION, 0);
            wr8(SELECTION + 1, 2);
            wr8(ANIM_SCRATCH + 0x1000, 4);
            wr32(SELECTED_UNIT_POINTER, ANIM_SCRATCH + 0x1000);
            for i in 0..7 { wr32(CURSOR_SPRITES + i * 4, 0); wr8(CURSOR_PROGRESS + i, 0); }
            wr8(CURSOR_MODE, 9);
            unsafe { create_cursor_sprites() };
            assert_eq!(rd8(CURSOR_MODE), 0, "starts in trail mode");
            let off = 2 * 4 + (4 << 5);
            let (x, y) = (rd16(0x087E_C38C + off), rd16(0x087E_C38E + off));
            let mut seen = std::collections::HashSet::new();
            for i in 0..7u32 {
                let s = rd32(CURSOR_SPRITES + i * 4);
                assert_ne!(s, 0, "sprite {i}");
                assert!(seen.insert(s), "sprites are distinct");
                assert_eq!((rd16(s + 4), rd16(s + 6)), (x, y), "sprite {i} starts on the slot");
                assert_eq!((rd16(CURSOR_START + i * 4), rd16(CURSOR_START + i * 4 + 2)), (x, y));
                assert_eq!((rd16(CURSOR_TARGET + i * 4), rd16(CURSOR_TARGET + i * 4 + 2)), (x, y));
                assert_eq!(rd8(CURSOR_PROGRESS + i), 8);
            }
            unsafe { destroy_cursor_sprites() };
        }

        // ---- animation camera ----
        unsafe extern "C" {
            #[link_name = "func_080D12DC"]
            fn update_animation_camera();
            #[link_name = "func_080D12A0"]
            fn set_animation_camera_mode(mode: u8, parameter: i32);
            #[link_name = "func_080D0AE4"]
            fn equipment_animation_ready() -> i32;
            #[link_name = "func_08092A90"]
            fn sin256(angle: i32) -> i32;
            #[link_name = "func_08092ADC"]
            fn cos256(angle: i32) -> i32;
        }
        const CAM_MODE: u32 = 0x0203_4030;
        const CAM_ZSCROLL: u32 = 0x0203_4034;
        const CAM_TSCROLL: u32 = 0x0203_4038;
        const CAM_STEP: u32 = 0x0203_403C;
        const CAM_BGSTEP: u32 = 0x0203_4040;
        const CAM_SHAKE_X: u32 = 0x0203_4044;
        const CAM_SHAKE_Y: u32 = 0x0203_4048;
        const CAM_PARAM: u32 = 0x0203_404C;
        const CAM_FRAME: u32 = 0x0203_4054;
        const SHAKE_TABLE: u32 = 0x087A_2A24;

        fn s(a: u32) -> i32 { rd32(a) as i32 }
        fn cam_start(mode: u8, kind: u8, side: u8) {
            wr8(BATTLE_SETUP + 2, kind);
            wr8(SCENE_SIDE, side);
            wr8(CAM_MODE, mode);
            wr8(CAM_FRAME, 0);
            for a in [CAM_ZSCROLL, CAM_TSCROLL, CAM_STEP, CAM_BGSTEP, CAM_SHAKE_X, CAM_SHAKE_Y, CAM_PARAM] { wr32(a, 0); }
        }
        fn cam_step() { unsafe { update_animation_camera() } }
        fn scroll0() -> i32 { s(CAMERA_SCROLL) }
        fn scroll4() -> i32 { s(CAMERA_SCROLL + 16) }

        #[test]
        fn an_idle_or_unknown_camera_mode_only_rebuilds_the_scroll_registers() {
            let Some(_guard) = setup() else { return };
            for mode in [0u8, 17, 200] {
                cam_start(mode, 0, 0);
                wr32(CAM_ZSCROLL, 1000); wr32(CAM_TSCROLL, 2000); wr32(CAM_STEP, 30); wr32(CAM_BGSTEP, -7i32 as u32);
                wr32(CAM_SHAKE_X, 5); wr32(CAM_SHAKE_Y, 9);
                cam_step();
                assert_eq!(s(CAM_ZSCROLL), 1000 + 30 - 7, "mode {mode}");
                assert_eq!(s(CAM_TSCROLL), 2000 - 7);
                assert_eq!((scroll0(), scroll4()), (1023 + 5, 1993 + 9));
            }
            cam_start(0, 0, 1);
            wr32(CAM_ZSCROLL, 1000); wr32(CAM_TSCROLL, 2000); wr32(CAM_STEP, 30); wr32(CAM_BGSTEP, -7i32 as u32);
            wr32(CAM_SHAKE_X, 5); wr32(CAM_SHAKE_Y, 9);
            cam_step();
            assert_eq!((scroll0(), scroll4()), (0x1000 - 5 - 1023, 0x1000 - 9 - 1993), "the other side mirrors the scroll");
        }

        #[test]
        fn the_default_camera_modes_set_the_scroll_speed_from_the_scene() {
            let Some(_guard) = setup() else { return };
            for (mode, kind, step) in [(1u8, 0u8, 0x80), (1, 0xD, 0x200), (15, 0, 0x280), (15, 0xD, 0x400)] {
                cam_start(mode, kind, 0);
                cam_step();
                assert_eq!((s(CAM_STEP), s(CAM_BGSTEP)), (step, -step), "mode {mode} kind {kind:#x}");
                assert_eq!(s(CAM_ZSCROLL), 0, "step + background step cancel");
            }
        }

        #[test]
        fn snapping_back_slides_in_halves_then_settles_and_returns_to_a_default_mode() {
            let Some(_guard) = setup() else { return };
            cam_start(2, 0, 0);
            wr32(CAM_ZSCROLL, -0x2000i32 as u32);
            cam_step();
            assert_eq!(s(CAM_ZSCROLL), -0x2000 + 0x800, "far away: a fixed 0x800 step");
            assert_eq!(s(CAM_TSCROLL), 0x800 - 0x80, "the terrain also gets the background step");
            cam_start(2, 0, 0);
            wr32(CAM_ZSCROLL, -0x1000i32 as u32);
            cam_step();
            assert_eq!(s(CAM_ZSCROLL), -0x1000 + 0x2000 / 4, "-0x1000 is not far: quarter of the distance");
            assert_eq!(s(CAM_TSCROLL), 0x800 - 0x80);
            cam_start(2, 0, 0);
            wr32(CAM_ZSCROLL, 0x1000 - 0x100);
            cam_step();
            assert_eq!(s(CAM_ZSCROLL), 0x1000 - 0xC0, "quarter of 0x100 is 0x40");
            assert_eq!(rd8(CAM_MODE), 2, "not settled yet");
            cam_start(2, 0, 0);
            wr32(CAM_ZSCROLL, 0x1000 - 0x80);
            cam_step();
            assert_eq!(rd8(CAM_MODE), 1, "within 0x80 of the centre it finishes into the default mode");
            assert_eq!(s(CAM_ZSCROLL), 0x1000, "snaps to the centre");
            cam_start(16, 0, 0);
            wr32(CAM_ZSCROLL, 0x1000 - 0x40);
            cam_step();
            assert_eq!(rd8(CAM_MODE), 15, "the fast version returns to the fast default");
            assert_eq!(s(CAM_STEP), 0x80 + 0x200, "step set from the fast base");
        }

        #[test]
        fn the_camera_can_jump_straight_to_the_centre() {
            let Some(_guard) = setup() else { return };
            cam_start(3, 0, 0);
            wr32(CAM_ZSCROLL, 0x300); wr32(CAM_TSCROLL, 0x500);
            cam_step();
            assert_eq!(s(CAM_ZSCROLL), 0x1000);
            assert_eq!(s(CAM_TSCROLL), 0x500 + 0xD00);
            assert_eq!(rd8(CAM_MODE), 1);
        }

        #[test]
        fn easing_to_a_parameter_centre_stops_within_half_a_step_of_it() {
            let Some(_guard) = setup() else { return };
            for (param, target) in [(0i32, 0x1000 - (0x90 << 8)), (0x7F, 0x1000 - (0x11 << 8)), (0x80, 0x1000), (500, 0x1000)] {
                cam_start(4, 0, 0);
                wr32(CAM_PARAM, param as u32);
                wr32(CAM_ZSCROLL, (target - 0x4000) as u32);
                cam_step();
                assert_eq!(s(CAM_ZSCROLL), target - 0x4000 + 0x4000 / 8, "param {param}: an eighth of the distance");
                assert_eq!(s(CAM_TSCROLL), 0x4000 / 8);
                assert_eq!(rd8(CAM_MODE), 4);
            }
            for (offset, settles) in [(-145i32, true), (-146, false), (145, true), (146, false), (0, true)] {
                cam_start(4, 0, 0);
                wr32(CAM_PARAM, 0x80);
                wr32(CAM_ZSCROLL, (0x1000 + offset) as u32);
                cam_step();
                let moved = (-offset) / 8;
                let after = 0x1000 + offset + moved;
                if settles {
                    assert_eq!((rd8(CAM_MODE), s(CAM_ZSCROLL)), (1, 0x1000), "offset {offset}");
                } else {
                    assert_eq!((rd8(CAM_MODE), s(CAM_ZSCROLL)), (4, after), "offset {offset}");
                }
            }
        }

        const MOUNT_OBJECTS_ADDR: u32 = 0x0203_3F40;
        #[test]
        fn a_unit_recoil_nudges_the_mount_and_dips_the_scroll_for_six_frames() {
            let Some(_guard) = setup() else { return };
            for side in [0u8, 1] {
                cam_start(5, 0, 0);
                let object = ANIM_SCRATCH + 0x1100;
                wr16(object + 4, 100);
                wr32(MOUNT_OBJECTS_ADDR + 4, object);
                clear_anim_state();
                wr8(ANIM_STATE + 1, side);
                wr8(ANIM_STATE + 3, 1);
                let sign = if side == 0 { 1 } else { -1 };
                let mut x = 100i32;
                for frame in 0..6u8 {
                    let delta = match frame { 0 => 4, 1 => 2, 2 | 3 => 0, 4 => -4, _ => -2 } * sign;
                    cam_step();
                    x += delta;
                    assert_eq!(rd16(object + 4) as i32, x, "side {side} frame {frame}");
                    let base = if frame <= 1 { 0x80 } else { (frame as i32 - 6) * 0x200 + 0x80 };
                    assert_eq!(s(CAM_STEP), base, "side {side} frame {frame} step");
                    assert_eq!(rd8(CAM_FRAME), if frame == 5 { 0 } else { frame + 1 }, "the frame counter restarts when the mode changes");
                }
                assert_eq!(rd8(CAM_MODE), 1);
            }
            // slots above 2 have no mount to move
            cam_start(5, 0, 0);
            clear_anim_state();
            wr8(ANIM_STATE + 3, 3);
            wr16(ANIM_SCRATCH + 0x1100 + 4, 100);
            wr32(MOUNT_OBJECTS_ADDR + 12, ANIM_SCRATCH + 0x1100);
            cam_step();
            assert_eq!(rd16(ANIM_SCRATCH + 0x1100 + 4), 100);
            assert_eq!(s(CAM_STEP), 0x80);
        }

        #[test]
        fn shaking_modes_play_the_shake_table_and_then_end() {
            let Some(_guard) = setup() else { return };
            cam_start(6, 0, 0);
            for frame in 0..17u32 {
                cam_step();
                assert_eq!(s(CAM_SHAKE_X), s(SHAKE_TABLE + (frame >> 1) * 4), "frame {frame}");
                assert_eq!(rd8(CAM_MODE), 6);
            }
            cam_step();
            assert_eq!(rd8(CAM_MODE), 1, "after frame 16 the effect finishes");
            // the object shake writes a 1/256 scaled value into the object
            cam_start(9, 0, 0);
            let object = ANIM_SCRATCH + 0x1200;
            wr32(0x0203_3F4C, object);
            for frame in 0..17u32 {
                cam_step();
                assert_eq!(rd16(object + 8) as i16 as i32, s(SHAKE_TABLE + (frame >> 1) * 4) / 256, "frame {frame}");
            }
            cam_step();
            assert_eq!(rd8(CAM_MODE), 1);
            // mode setter turns 6/8 into 9 for shield impacts
            clear_anim_state();
            wr8(ANIM_STATE + 0xD, 3);
            for (mode, expected) in [(6u8, 6u8), (8, 8), (5, 5)] {
                unsafe { set_animation_camera_mode(mode, 33) };
                assert_eq!((rd8(CAM_MODE), s(CAM_PARAM), rd8(CAM_FRAME)), (expected, 33, 0), "no shield impact: mode {mode}");
            }
        }

        #[test]
        fn the_shield_impact_replaces_the_shake_modes_with_the_object_shake() {
            let Some(_guard) = setup() else { return };
            clear_anim_state();
            wr8(ANIM_STATE + 0xD, 4);
            for (mode, expected) in [(6u8, 9u8), (8, 9), (7, 7), (5, 5), (9, 9), (0, 0)] {
                unsafe { set_animation_camera_mode(mode, -4) };
                assert_eq!((rd8(CAM_MODE), s(CAM_PARAM)), (expected, -4), "mode {mode}");
            }
        }

        #[test]
        fn the_shake_and_recoil_mode_shakes_then_ramps_the_scroll_back() {
            let Some(_guard) = setup() else { return };
            cam_start(8, 0, 0);
            for frame in 0..17u32 {
                cam_step();
                assert_eq!(s(CAM_SHAKE_X), s(SHAKE_TABLE + (frame >> 1) * 4));
                assert_eq!(rd8(CAM_FRAME), frame as u8 + 1);
            }
            cam_step();
            assert_eq!(s(CAM_STEP), 0x80 - 0x800, "frame 17 dips below the base speed");
            let mut steps = 0;
            while rd8(CAM_MODE) == 8 && steps < 100 { cam_step(); steps += 1; }
            assert_eq!(rd8(CAM_MODE), 1, "it ramps back up by 0x80 a frame and finishes at the base speed");
            assert_eq!(steps, 0x800 / 0x80, "steps to ramp");
        }

        #[test]
        fn accelerating_waits_for_the_equipment_animation_and_stops_out_of_range() {
            let Some(_guard) = setup() else { return };
            unsafe { reset_zoid_equipment_animation() }; // ready
            wr8(0x0203_4057, 2); wr8(0x0203_4058, 0); // not ready (body animation running)
            assert_eq!(unsafe { equipment_animation_ready() } & 0xFF, 0);
            cam_start(7, 0, 0);
            wr32(CAM_STEP, 0x100); wr32(CAM_BGSTEP, 0);
            wr32(CAMERA_SCROLL, 0);
            cam_step();
            assert_eq!((s(CAM_STEP), s(CAM_BGSTEP)), (0x100, 0), "waits while not ready");
            unsafe { reset_zoid_equipment_animation() };
            cam_start(7, 0, 0);
            wr32(CAM_STEP, 0xFF0); wr32(CAM_BGSTEP, 0);
            wr32(CAMERA_SCROLL, 0);
            cam_step();
            assert_eq!(s(CAM_STEP), 0xFF0 + 0x20 - 0 , "below 0x1000 the step grows by 0x20");
            assert_eq!(s(CAM_BGSTEP), -0x40);
            wr32(CAM_STEP, 0x1000);
            wr32(CAMERA_SCROLL, 0);
            let before = s(CAM_STEP);
            cam_step();
            assert_eq!(s(CAM_STEP), before, "a step of 0x1000 or more stops growing");
            // out of range: side 0 beyond +0x10000, side 1 beyond -0x10000
            for (side, scroll, out) in [(0u8, 0x10000i32, false), (0, 0x10001, true), (1, -0x10000, false), (1, -0x10001, true)] {
                cam_start(7, 0, side);
                wr32(CAM_STEP, 0x100);
                wr32(CAMERA_SCROLL, scroll as u32);
                cam_step();
                assert_eq!(rd8(CAM_MODE), if out { 0 } else { 7 }, "side {side} scroll {scroll}");
                if out { assert_eq!(s(CAM_STEP), 0x800); }
            }
        }

        #[test]
        fn the_sweep_modes_follow_their_scripts() {
            let Some(_guard) = setup() else { return };
            // extended sweep: ramp up for 60 frames, sine for 64, then reset
            cam_start(10, 0, 0);
            cam_step();
            assert_eq!((s(CAM_STEP), s(CAM_BGSTEP)), (0x80, -0x20), "first frame: step grows by 0x80 from zero, background by 0x20");
            for _ in 1..60 { cam_step(); }
            assert_eq!(s(CAM_STEP), 0x80 + 0x400, "ramps to base + 0x400 and holds");
            assert_eq!(s(CAM_BGSTEP), -0x80 - 0x400, "background ramps down to -(base + 0x400)");
            for f in 0..64i32 {
                cam_step();
                let v = unsafe { sin256(f * 2) } as i32;
                assert_eq!(s(CAM_STEP), 0x80 - (v * 75 / 64 - 0x400), "sine frame {f}");
            }
            cam_step();
            assert_eq!(rd8(CAM_MODE), 0);
            assert_eq!(s(CAM_STEP), 0x80 + 0x400);
            // quick surge
            cam_start(11, 0, 0);
            cam_step();
            assert_eq!((s(CAM_STEP), rd8(CAM_FRAME)), (0x800, 1));
            for _ in 0..7 { cam_step(); }
            assert_eq!((s(CAM_STEP), rd8(CAM_MODE)), (0x800 - 7 * 0x100, 11));
            cam_step();
            assert_eq!((s(CAM_STEP), rd8(CAM_MODE)), (0x80 * 0 + 0 + 0x800 - 8 * 0x100, 11), "not at base yet");
            // backward nudge
            cam_start(12, 0, 0);
            cam_step();
            assert_eq!((s(CAM_STEP), rd8(CAM_FRAME)), (-0x200, 1));
            let mut n = 0;
            while rd8(CAM_MODE) == 12 && n < 100 { cam_step(); n += 1; }
            assert_eq!(rd8(CAM_MODE), 1);
            assert_eq!(n, (0x80 + 0x200) / 0x10);
        }

        #[test]
        fn the_wave_and_background_stop_modes() {
            let Some(_guard) = setup() else { return };
            cam_start(13, 0, 0);
            for f in 0..37i32 {
                cam_step();
                assert_eq!(s(CAM_STEP), 0x80 - unsafe { cos256(f * 6) } as i16 as i32, "frame {f}");
            }
            cam_step();
            assert_eq!(rd8(CAM_MODE), 1);
            cam_start(14, 0, 0);
            wr32(CAM_STEP, 77); wr32(CAM_ZSCROLL, 0xFFF);
            cam_step();
            assert_eq!((s(CAM_STEP), s(CAM_BGSTEP), rd8(CAM_MODE)), (0, 0x800, 14));
            cam_start(14, 0, 0);
            wr32(CAM_STEP, 77); wr32(CAM_ZSCROLL, 0x1000); wr32(CAM_BGSTEP, 55);
            cam_step();
            assert_eq!((s(CAM_STEP), s(CAM_BGSTEP), rd8(CAM_MODE)), (0, 0, 0));
        }

        // ---- diagonal clouds and zoid equipment animation updates ----
        unsafe extern "C" {
            #[link_name = "func_080CD258"]
            fn update_diagonal_cloud(sprite: u32);
            #[link_name = "func_080D0644"]
            fn update_zoid_equipment_animation();
        }

        #[test]
        fn clouds_drift_up_and_sideways_at_a_speed_set_by_their_layer() {
            let Some(_guard) = setup() else { return };
            let sprite = fake_sprite(0);
            for (flags, dx, dy) in [(0xC0u32, 0x10i32, 8i32), (0x80, 0x18, 12), (0x40, 0x18, 12), (0, 0x18, 12),
                                    (0x80C0, -0x10, 8), (0x8000, -0x18, 12)] {
                wr32(sprite, flags | 1);
                wr16(sprite + 4, 100);
                wr16(sprite + 6, 100);
                unsafe { update_diagonal_cloud(sprite) };
                assert_eq!((rd16(sprite + 4) as i16 as i32, rd16(sprite + 6) as i16 as i32), (100 + dx, 100 - dy), "flags {flags:#x}");
                assert_eq!(rd32(sprite) & 1, 1, "still on screen");
            }
        }

        #[test]
        fn clouds_are_destroyed_once_they_leave_the_screen() {
            let Some(_guard) = setup() else { return };
            let sprite = fake_sprite(1);
            // (flags, x, y, destroyed after the move)
            for (flags, x, y, gone) in [
                (0xC0u32, 0x130 - 0x10, 100i16, false), // lands exactly on the edge
                (0xC0, 0x130 - 0x10 + 1, 100, true),
                (0x80C0, -0x40 + 0x10, 100, false),
                (0x80C0, -0x40 + 0x10 - 1, 100, true),
                (0xC0, 100, -0x40 + 8, false),
                (0xC0, 100, -0x40 + 8 - 1, true),
                (0x80C0, 0x200, 100, false), // flipped clouds are only tested against the left edge
                (0xC0, -0x200, 100, false), // unflipped only against the right edge
            ] {
                wr32(sprite, flags | 1);
                wr16(sprite + 4, x as u16);
                wr16(sprite + 6, y as u16);
                unsafe { update_diagonal_cloud(sprite) };
                assert_eq!(rd32(sprite) & 1 == 0, gone, "flags {flags:#x} x {x} y {y}");
            }
        }

        const EQ_ZOID: u32 = 0x0203_4055;
        const EQ_SLOT: u32 = 0x0203_4056;
        const EQ_STATE: u32 = 0x0203_4057;
        const EQ_READY: u32 = 0x0203_4058;
        const EQ_INDEX: u32 = 0x0203_405A;
        const EQ_ELAPSED: u32 = 0x0203_405C;
        const EQ_SCRIPT: u32 = 0x0203_4060;
        const MOUNTS: u32 = 0x0203_3F40;
        const BODY_GROUP: u32 = 0x0203_3F3C;
        const SELECTED_UNIT: u32 = 0x0203_3F38;
        const TRANSFER_QUEUE: u32 = 0x0300_5DE8;
        const MIRROR_BUFFER: u32 = 0x0200_2D20;

        fn eq_start(zoid: u8, slot: u8, state: u8) {
            wr8(EQ_ZOID, zoid);
            wr8(EQ_SLOT, slot);
            wr8(EQ_STATE, state);
            wr8(EQ_READY, 0);
            wr16(EQ_INDEX, 0);
            wr16(EQ_ELAPSED, 0);
            wr8(SCENE_SIDE, 0);
            for i in 0..3 { wr32(MOUNTS + i * 4, 0); }
            wr32(BODY_GROUP, 0);
            for i in 0..16 { wr32(TRANSFER_QUEUE + i * 16, 0); }
        }
        fn eq_command(i: u32, first: i32, second: i32) {
            wr32(EQ_SCRIPT + i * 8, first as u32);
            wr32(EQ_SCRIPT + i * 8 + 4, second as u32);
        }
        /// Writes a frame (x, y, width, height, tiles...) at `offset` into the script buffer.
        fn eq_frame(offset: u32, x: u16, y: u16, w: u16, h: u16, tiles: &[u16]) {
            wr16(EQ_SCRIPT + offset, x);
            wr16(EQ_SCRIPT + offset + 2, y);
            wr16(EQ_SCRIPT + offset + 4, w);
            wr16(EQ_SCRIPT + offset + 6, h);
            for (i, tile) in tiles.iter().enumerate() { wr16(EQ_SCRIPT + offset + 8 + i as u32 * 2, *tile); }
        }
        fn eq_step() { unsafe { update_zoid_equipment_animation() } }
        fn queued() -> Vec<(u32, u32, u32, u16, u16)> {
            (0..16).map(|i| TRANSFER_QUEUE + i * 16).filter(|&e| rd32(e) & 1 != 0)
                .map(|e| (rd32(e), rd32(e + 4), rd32(e + 8), rd16(e + 12), rd16(e + 14))).collect()
        }

        #[test]
        fn an_idle_equipment_animation_does_nothing() {
            let Some(_guard) = setup() else { return };
            eq_start(0x40, 5, 0);
            eq_step();
            assert_eq!((rd8(EQ_STATE), rd8(EQ_READY), rd16(EQ_ELAPSED)), (0, 0, 0));
            assert!(queued().is_empty());
        }

        #[test]
        fn mount_animations_finish_when_their_object_is_done() {
            let Some(_guard) = setup() else { return };
            for slot in 0..3u32 {
                eq_start(0x40, slot as u8, 1);
                eq_step();
                assert_eq!((rd8(EQ_STATE), rd8(EQ_READY)), (1, 0), "slot {slot}: no object yet");
                wr32(MOUNTS + slot * 4, fake_sprite(slot));
                wr32(fake_sprite(slot), 0xFB);
                eq_step();
                assert_eq!((rd8(EQ_STATE), rd8(EQ_READY)), (1, 0), "slot {slot}: finished bit (4) clear");
                wr32(fake_sprite(slot), 0x04);
                eq_step();
                assert_eq!((rd8(EQ_STATE), rd8(EQ_READY)), (0, 1), "slot {slot}: done");
            }
            // slot 3 is neither a mount nor a script animation: it never finishes by itself
            eq_start(0x40, 3, 1);
            eq_step();
            assert_eq!((rd8(EQ_STATE), rd8(EQ_READY)), (1, 0));
        }

        #[test]
        fn body_animations_finish_when_the_body_sprites_are_done_or_gone() {
            let Some(_guard) = setup() else { return };
            let body = ANIM_SCRATCH + 0x1400;
            // phase is the word after flags (4) + data (8) + 32 sprite pointers
            let phase = body + 12 + 32 * 4;
            eq_start(0x40, 4, 2);
            wr32(BODY_GROUP, body);
            for (value, done) in [(0u32, false), (7, false), (0xFE, false), (0xFF, true)] {
                eq_start(0x40, 4, 2);
                wr32(BODY_GROUP, body);
                wr32(phase, value);
                eq_step();
                assert_eq!((rd8(EQ_STATE), rd8(EQ_READY)), if done { (0, 1) } else { (2, 0) }, "phase {value:#x}");
            }
            eq_start(0x40, 4, 2);
            eq_step();
            assert_eq!((rd8(EQ_STATE), rd8(EQ_READY)), (0, 1), "no body group: nothing to wait for");
        }

        #[test]
        fn a_scripted_animation_shows_each_frame_for_its_duration_then_ends() {
            let Some(_guard) = setup() else { return };
            eq_start(0x40, 5, 1);
            eq_command(0, 0, 0);
            eq_command(1, 0x80, 3);
            eq_command(2, 0xA0, 2);
            eq_command(3, -1, 0);
            eq_frame(0x80, 2, 3, 2, 2, &[1, 2, 3, 4]);
            eq_frame(0xA0, 5, 6, 1, 1, &[9]);
            eq_step();
            assert_eq!(queued(), vec![(3, EQ_SCRIPT + 0x88, 0x0600_0000 + (3 * 32 + 2) * 2, 2, 2)], "first frame is queued on the first update");
            assert_eq!((rd16(EQ_INDEX), rd16(EQ_ELAPSED)), (1, 1));
            for _ in 0..2 { eq_step(); }
            assert_eq!((rd16(EQ_INDEX), rd16(EQ_ELAPSED)), (1, 3), "held for three updates in total");
            assert_eq!(queued().len(), 1);
            eq_step();
            assert_eq!((rd16(EQ_INDEX), rd16(EQ_ELAPSED)), (2, 1), "then the next frame");
            assert_eq!(queued()[1], (3, EQ_SCRIPT + 0xA8, 0x0600_0000 + (6 * 32 + 5) * 2, 1, 1));
            assert_eq!(rd8(EQ_STATE), 1);
            eq_step();
            assert_eq!(rd8(EQ_STATE), 1, "the last frame is still showing");
            eq_step();
            assert_eq!((rd8(EQ_STATE), rd8(EQ_READY)), (0, 1), "script end finishes the animation");
            assert_eq!(queued().len(), 2, "nothing more drawn");
        }

        #[test]
        fn zero_length_frames_are_skipped_and_the_loop_marker_signals_readiness() {
            let Some(_guard) = setup() else { return };
            eq_start(0x40, 5, 1);
            eq_command(0, 0, 0);
            eq_command(1, 0x80, 0);
            eq_command(2, 0xA0, 4);
            eq_command(3, -2, 0);
            eq_command(4, -1, 0);
            eq_frame(0x80, 0, 0, 1, 1, &[1]);
            eq_frame(0xA0, 7, 1, 1, 1, &[2]);
            eq_step();
            let q = queued();
            assert_eq!(q.len(), 1, "the zero-length frame is never drawn");
            assert_eq!(q[0].1, EQ_SCRIPT + 0xA8);
            assert_eq!(rd8(EQ_READY), 1, "the frame before the marker is the last of the loop");
            assert_eq!(rd16(EQ_INDEX), 0, "and the script restarts from its first command");
            assert_eq!(rd8(EQ_STATE), 1);
        }

        #[test]
        fn frames_are_mirrored_when_the_player_is_on_the_other_side() {
            let Some(_guard) = setup() else { return };
            eq_start(0x40, 5, 1);
            wr8(SCENE_SIDE, 1);
            eq_command(0, 0, 0);
            eq_command(1, 0x80, 3);
            eq_command(2, -1, 0);
            eq_frame(0x80, 4, 2, 3, 2, &[0x11, 0x12, 0x13, 0x21, 0x22, 0x23]);
            eq_step();
            assert_eq!(queued(), vec![(3, MIRROR_BUFFER, 0x0600_0000 + ((32 - 4 - 3) + 2 * 32) * 2, 3, 2)]);
            let got: Vec<u16> = (0..6).map(|i| rd16(MIRROR_BUFFER + i * 2)).collect();
            assert_eq!(got, vec![0x13 ^ 0x400, 0x12 ^ 0x400, 0x11 ^ 0x400, 0x23 ^ 0x400, 0x22 ^ 0x400, 0x21 ^ 0x400]);
        }

        #[test]
        fn double_mounted_weapons_are_repositioned_at_their_stopping_frames() {
            let Some(_guard) = setup() else { return };
            let unit = ANIM_SCRATCH + 0x1300;
            // (zoid, slot, command index of the stopping frame, mirror axis)
            for (zoid, slot, stop, axis) in [
                (0x4Bu32, 6u8, 2u16, 0xC0i32), (0x4E, 6, 2, 0xC0), (0x6D, 5, 2, 0xB0), (0x6E, 5, 2, 0xB0), (0x6F, 5, 2, 0xB0),
                (0x78, 6, 2, 0xA8), (0x4B, 0xB, 4, 0xC0), (0x4E, 0xB, 4, 0xC0), (0x6D, 0xA, 4, 0xB0), (0x6F, 0xA, 4, 0xB0), (0x78, 0xB, 4, 0xA8),
            ] {
                for side in [0u8, 1] {
                    eq_start(zoid as u8, slot, 1);
                    wr8(SCENE_SIDE, side);
                    wr8(unit, 5);
                    for m in 0..3u32 {
                        wr16(unit + 0x52 + m * 4, m as u16 + 1);
                        wr32(MOUNTS + m * 4, fake_sprite(m));
                        wr32(fake_sprite(m), 0x00C0 | 0x1);
                        wr16(fake_sprite(m) + 4, 0xAAAA);
                    }
                    wr32(SELECTED_UNIT, unit);
                    eq_command(0, 0, 0);
                    for c in 1..7u32 { eq_command(c, 0x80 + c as i32 * 0x10, 1); eq_frame(0x80 + c * 0x10, 0, 0, 1, 1, &[1]); }
                    eq_command(7, -1, 0);
                    while rd16(EQ_INDEX) < stop {
                        for m in 0..3u32 {
                            assert_eq!(rd16(fake_sprite(m) + 4), 0xAAAA, "zoid {zoid:#x} slot {slot}: nothing moves before frame {stop}");
                        }
                        eq_step();
                    }
                    assert_eq!(rd16(EQ_INDEX), stop);
                    for m in 0..3u32 {
                        let flipped = slot <= 8;
                        let side_slot = if flipped && m != 0 { m ^ 3 } else { m };
                        let mut x = rd16(0x087E_C38C + side_slot * 4 + (zoid << 5)) as i16 as i32;
                        if side_slot == 2 {
                            x = (x - rd16(0x087A_C90C + (rd16(unit + 0x52 + m * 4) as u32) * 2) as i16 as i32) & 0xFFFF;
                        }
                        if flipped {
                            x = ((x as i16 as i32) + 2 * (axis - (x as i16 as i32))) & 0xFFFF;
                        }
                        let expected_x = if side == 0 { x } else { (0x100 - (x as i16 as i32)) & 0xFFFF };
                        assert_eq!(rd16(fake_sprite(m) + 4) as i32, expected_x, "zoid {zoid:#x} slot {slot} side {side} mount {m} x");
                        let priority = rd8(0x087E_D68C + 5 * 3 + side_slot) as u32;
                        assert_eq!(rd32(fake_sprite(m)), (((0x00C0 | 0x1) ^ 0x8000) & !0xC0) | (priority << 6), "zoid {zoid:#x} slot {slot} side {side} mount {m} flags");
                    }
                }
            }
        }

        #[test]
        fn mounts_are_left_alone_at_other_frames_and_for_other_zoids() {
            let Some(_guard) = setup() else { return };
            let unit = ANIM_SCRATCH + 0x1300;
            for (zoid, slot, steps) in [(0x4Bu8, 6u8, 4), (0x4B, 7, 3), (0x40, 6, 3), (0x6D, 6, 3), (0x6D, 5, 3)] {
                eq_start(zoid, slot, 1);
                wr32(SELECTED_UNIT, unit);
                wr32(MOUNTS, fake_sprite(0));
                wr16(fake_sprite(0) + 4, 0xAAAA);
                eq_command(0, 0, 0);
                eq_command(1, 0x80, 1);
                eq_command(2, 0xA0, 1);
                eq_command(3, 0xC0, 1);
                eq_command(4, 0xE0, 1);
                eq_command(5, -1, 0);
                for off in [0x80, 0xA0, 0xC0, 0xE0] { eq_frame(off, 0, 0, 1, 1, &[1]); }
                let mut moved_at = vec![];
                for n in 0..steps * 2 {
                    eq_step();
                    if rd16(fake_sprite(0) + 4) != 0xAAAA && moved_at.is_empty() { moved_at.push((n, rd16(EQ_INDEX))); }
                }
                let expected: Vec<(i32, u16)> = match (zoid, slot) {
                    (0x4B, 6) => vec![(1, 2)],
                    (0x6D, 5) => vec![(1, 2)],
                    _ => vec![],
                };
                assert_eq!(moved_at.iter().map(|&(n, i)| (n as i32, i)).collect::<Vec<_>>(), expected, "zoid {zoid:#x} slot {slot}");
            }
        }

        // ---- streak particles ----
        unsafe extern "C" {
            #[link_name = "func_080CCF60"]
            fn emit_streaks_around_group(group: u32);
            #[link_name = "func_080CD05C"]
            fn emit_phalanx_streaks(group: u32);
            #[link_name = "func_080CCEF0"]
            fn update_horizontal_streak(sprite: u32);
            #[link_name = "func_080CCF3C"]
            fn load_streak_graphics(group: u32);
        }
        const STREAK_GROUP: u32 = ANIM_SCRATCH + 0x1500;

        fn streak_group(side: u8, x: i32, y: i32) {
            clear_anim_state();
            wr8(SCENE_SIDE, side);
            wr32(STREAK_GROUP, 1);
            wr32(STREAK_GROUP + 4, x as u32);
            wr32(STREAK_GROUP + 8, y as u32);
            for i in 0..32 { wr32(STREAK_GROUP + 12 + i * 4, 0); }
        }
        fn streak_slot(i: u32) -> u32 { rd32(STREAK_GROUP + 12 + i * 4) }

        #[test]
        fn streaks_around_a_group_start_near_it_with_a_random_speed() {
            let Some(_guard) = setup() else { return };
            let (r_anim, r_y, r_x, r_speed) = (0x9000i32, 0x7FFFi32, 0x7FFFi32, 0x7FFFi32);
            for side in [0u8, 1] {
                streak_group(side, 120, 80);
                script(&[r_anim, r_y, r_x, r_speed]);
                unsafe { emit_streaks_around_group(STREAK_GROUP) };
                assert_eq!(unconsumed(), 0, "four random numbers per particle");
                let sprite = streak_slot(0);
                assert_ne!(sprite, 0);
                assert!((1..32).all(|i| streak_slot(i) == 0));
                assert_eq!(rd16(sprite + 6) as i16 as i32, 80 + (r_y * 0x41 >> 15) - 0x20, "side {side} y");
                let x = if side == 0 { 120 + (r_x * 0x41 >> 15) - 0x20 } else { (r_x * 0x41 >> 15) - 120 + 0xD0 };
                assert_eq!(rd32(sprite + 0x28), (x << 8) as u32, "side {side} start x");
                assert_eq!(rd32(sprite + 0x2C), ((r_speed * 0x101) >> 15) as u32 + 0x200, "side {side} speed");
                assert_eq!(rd32(sprite + 0x24), 0x080C_CEF1, "moved by the streak updater");
                assert_eq!(rd32(sprite) & 0x8000 != 0, side != 0, "mirrored on the other side");
                assert_eq!(rd16(sprite + 0x12), ((r_anim as u32 * 4) >> 16) as u16, "animation picked by the first number");
            }
        }

        #[test]
        fn streaks_go_in_the_first_free_slot_and_stop_when_full() {
            let Some(_guard) = setup() else { return };
            streak_group(0, 100, 100);
            wr32(STREAK_GROUP + 12, 0x1111);
            wr32(STREAK_GROUP + 16, 0x2222);
            script(&[1, 2, 3, 4]);
            unsafe { emit_streaks_around_group(STREAK_GROUP) };
            assert_eq!((streak_slot(0), streak_slot(1)), (0x1111, 0x2222));
            assert_ne!(streak_slot(2), 0);
            assert_eq!(streak_slot(3), 0);
            // the last slot can be used, and with every slot taken nothing happens
            streak_group(0, 100, 100);
            for i in 0..31 { wr32(STREAK_GROUP + 12 + i * 4, 0x3333); }
            script(&[1, 2, 3, 4]);
            unsafe { emit_streaks_around_group(STREAK_GROUP) };
            assert_ne!(streak_slot(31), 0x3333);
            assert_ne!(streak_slot(31), 0);
            wr32(STREAK_GROUP + 12 + 31 * 4, 0x4444);
            script(&[1, 2, 3, 4]);
            unsafe { emit_streaks_around_group(STREAK_GROUP) };
            assert_eq!(unconsumed(), 4, "a full group spends no random numbers");
            assert_eq!(streak_slot(31), 0x4444);
        }

        #[test]
        fn phalanx_streaks_start_at_the_volley_edge_and_faster_ones_have_higher_numbers() {
            let Some(_guard) = setup() else { return };
            for side in [0u8, 1] {
                for (r_anim, r_y) in [(0x0000i32, 0x0000i32), (0x7FFF, 0x7FFF), (0x3000, 0x5555)] {
                    streak_group(side, 0, 0);
                    script(&[r_anim, r_y]);
                    unsafe { emit_phalanx_streaks(STREAK_GROUP) };
                    assert_eq!(unconsumed(), 0);
                    let sprite = streak_slot(0);
                    let anim = (r_anim * 5) >> 15;
                    assert_eq!(rd16(sprite + 0x12) as i32, anim);
                    assert_eq!(rd16(sprite + 6) as i16 as i32, (r_y * 0x102) >> 16, "side {side}");
                    assert_eq!(rd32(sprite + 0x28), if side != 0 { 0xF000 } else { 0 });
                    assert_eq!(rd32(sprite + 0x2C), (anim as u32 + 1) << 10);
                    assert_eq!(rd32(sprite) & 0x8000 != 0, side != 0);
                    assert!(((1..32).all(|i| streak_slot(i) == 0)));
                }
            }
            streak_group(0, 0, 0);
            wr32(STREAK_GROUP + 12, 0x99);
            script(&[0x100, 0x100]);
            unsafe { emit_phalanx_streaks(STREAK_GROUP) };
            assert_eq!((streak_slot(0), unconsumed() == 2), (0x99, false));
            assert_ne!(streak_slot(1), 0, "used the next free slot");
            streak_group(0, 0, 0);
            for i in 0..31 { wr32(STREAK_GROUP + 12 + i * 4, 0x3333); }
            script(&[0x100, 0x100]);
            unsafe { emit_phalanx_streaks(STREAK_GROUP) };
            assert!(streak_slot(31) != 0 && streak_slot(31) != 0x3333, "the last slot can be used");
        }

        #[test]
        fn streaks_move_sideways_and_vanish_at_the_screen_edge() {
            let Some(_guard) = setup() else { return };
            let sprite = fake_sprite(2);
            // (flags, x_fixed8, speed_fixed8, expected x, destroyed)
            for (flags, fixed, speed, x, gone) in [
                (0u32, 0x1000u32, 0x300u32, 0x13i16, false),
                (0, 0x11000, 0xFF, 0x110, false),
                (0, 0x11000, 0x100, 0x111, true),
                (0x8000, 0x5000, 0x300, 0x4D, false),
                (0x8000, 0x100, 0x100, 0, false),
                (0x8000, 0x100, 0x101, -1, true),
            ] {
                wr32(sprite, flags | 1);
                wr32(sprite + 0x28, fixed);
                wr32(sprite + 0x2C, speed);
                wr16(sprite + 4, 0x7777);
                unsafe { update_horizontal_streak(sprite) };
                let moved = if flags == 0 { fixed.wrapping_add(speed) } else { fixed.wrapping_sub(speed) };
                assert_eq!(rd32(sprite + 0x28), moved, "flags {flags:#x} fixed {fixed:#x}");
                assert_eq!(rd16(sprite + 4) as i16, x, "flags {flags:#x} fixed {fixed:#x}");
                assert_eq!(rd32(sprite) & 1 == 0, gone, "flags {flags:#x} fixed {fixed:#x}");
            }
        }

        #[test]
        fn streak_graphics_are_loaded_for_the_groups_palette_variant() {
            let Some(_guard) = setup() else { return };
            let palette = |n: u32| (0..16).map(|i| rd16(0x0500_0200 + n * 32 + i * 2)).collect::<Vec<_>>();
            let tiles = || (0..64).map(|i| rd16(0x0601_0000 + 0x35C * 32 + i * 2)).collect::<Vec<_>>();
            let mut seen = vec![];
            for variant in 0..3u32 {
                for i in 0..16 { wr16(0x0500_0200 + 10 * 32 + i * 2, 0xAAAA); }
                for i in 0..64 { wr16(0x0601_0000 + 0x35C * 32 + i * 2, 0xAAAA); }
                streak_group(0, 0, 0);
                wr32(STREAK_GROUP + 0x8C, variant);
                unsafe { load_streak_graphics(STREAK_GROUP) };
                assert!(palette(10).iter().any(|&c| c != 0xAAAA), "variant {variant}: object palette bank 10 is loaded");
                assert!(tiles().iter().any(|&c| c != 0xAAAA), "variant {variant}: tiles go to tile 0x35C");
                seen.push((palette(10), tiles()));
            }
            assert!(seen[0] != seen[1] || seen[1] != seen[2], "the variant chooses which resource is loaded");
        }

        // ---- target preview numbers ----
        unsafe extern "C" {
            #[link_name = "func_080CD410"]
            fn update_preview_numbers(group: u32);
        }
        const PREVIEW_GROUP: u32 = ANIM_SCRATCH + 0x1700;
        const PREVIEW_TEXT: u32 = 0x0203_0564;
        fn preview_group(current: [i32; 2], target: [i32; 2], x: i32, y: i32) {
            clear_anim_state();
            wr32(PREVIEW_GROUP, 1);
            wr32(PREVIEW_GROUP + 4, x as u32);
            wr32(PREVIEW_GROUP + 8, y as u32);
            for i in 0..32 { wr32(PREVIEW_GROUP + 12 + i * 4, 0); }
            for i in 0..2 {
                wr32(PREVIEW_GROUP + 0x8C + i * 4, current[i as usize] as u32);
                wr32(PREVIEW_GROUP + 0x94 + i * 4, target[i as usize] as u32);
            }
        }
        fn preview_current(row: u32) -> i32 { s(PREVIEW_GROUP + 0x8C + row * 4) }
        fn preview_slot(i: u32) -> u32 { rd32(PREVIEW_GROUP + 12 + i * 4) }
        fn preview_glyph_for(c: u8) -> Option<u16> {
            match c {
                b'0'..=b'9' => Some(c.wrapping_add(0xF0) as u16),
                b'A'..=b'Z' => Some((c - b'A') as u16),
                b'+' => Some(0x1A), b'-' => Some(0x1B), b'/' => Some(0x1C), b'<' => Some(0x1D), b'>' => Some(0x1E),
                0xA0 => Some(0x1F), b'%' => Some(0x2A), b'?' => Some(0x2B),
                _ => None,
            }
        }

        #[test]
        fn preview_numbers_count_toward_their_targets_in_distance_dependent_steps() {
            let Some(_guard) = setup() else { return };
            // (current, target, expected current after one update)
            for (current, target, next) in [
                (0, 5000, 1000), (0, 0x7D0, 1000), (0, 0x7CF, 100), (0, 200, 100), (0, 199, 10), (0, 20, 10), (0, 19, 1),
                (0, 1, 1), (7, 7, 7), (3000, 3001, 3001), (50, 5000, 1050),
            ] {
                preview_group([current, 0], [target, 0], 10, 20);
                wr32(PREVIEW_GROUP + 0x94 + 4, -1i32 as u32);
                unsafe { update_preview_numbers(PREVIEW_GROUP) };
                assert_eq!(preview_current(0), next, "{current} -> {target}");
            }
            preview_group([0, 5], [10, 90], 10, 20);
            unsafe { update_preview_numbers(PREVIEW_GROUP) };
            assert_eq!((preview_current(0), preview_current(1)), (1, 15), "each row steps on its own");
        }

        #[test]
        fn preview_numbers_draw_each_character_as_a_glyph_sprite() {
            let Some(_guard) = setup() else { return };
            preview_group([1234, 100], [1234, 100], 30, 40);
            unsafe { update_preview_numbers(PREVIEW_GROUP) };
            // after the second row the buffer holds the percentage text; the first row's text is gone,
            // so check each sprite against the characters the number would format to
            let row1: Vec<u8> = (0..8).map(|i| rd8(PREVIEW_TEXT + i)).take_while(|&c| c != 0).collect();
            assert_eq!(row1, b"100%".to_vec(), "three digits and a percent sign");
            let row1_glyphs: Vec<(u32, u16)> = row1.iter().enumerate().filter_map(|(i, &c)| preview_glyph_for(c).map(|g| (i as u32, g))).collect();
            for (column, glyph) in &row1_glyphs {
                let sprite = preview_slot(4 + column);
                assert_ne!(sprite, 0, "row 1 column {column}");
                assert_eq!(rd16(sprite + 0x12), *glyph, "row 1 column {column} glyph");
                assert_eq!((rd16(sprite + 4) as i16 as i32, rd16(sprite + 6) as i16 as i32), (30 + *column as i32 * 6, 40 + 8), "row 1 column {column} position");
            }
            // row 0: four digits "1234"
            let digits: Vec<u32> = (0..4).map(|i| preview_slot(i)).collect();
            assert!(digits.iter().all(|&d| d != 0));
            for (i, sprite) in digits.iter().enumerate() {
                assert_eq!(rd16(sprite + 0x12), (b'1' + i as u8).wrapping_add(0xF0) as u16, "digit {i}");
                assert_eq!((rd16(sprite + 4) as i16 as i32, rd16(sprite + 6) as i16 as i32), (30 + i as i32 * 6, 40), "digit {i} position");
            }
            assert_eq!((0..8).filter(|&i| preview_slot(4 + i) != 0).count(), row1_glyphs.len(), "one sprite per drawable character");
        }

        #[test]
        fn preview_numbers_show_unknown_text_and_clear_old_sprites() {
            let Some(_guard) = setup() else { return };
            preview_group([0, 0], [-1, -1], 0, 0);
            for i in 0..8 { wr8(PREVIEW_TEXT + i, 0xEE); }
            wr32(PREVIEW_GROUP + 12, fake_sprite(3));
            wr32(fake_sprite(3), 1);
            wr32(PREVIEW_GROUP + 12 + 31 * 4, fake_sprite(4));
            wr32(fake_sprite(4), 1);
            unsafe { update_preview_numbers(PREVIEW_GROUP) };
            assert_eq!(rd32(fake_sprite(3)) & 1, 0, "first old glyph destroyed");
            assert_eq!(rd32(fake_sprite(4)) & 1, 0, "last old glyph destroyed");
            let unknown: Vec<u8> = (0..5).map(|i| rd8(0x0810_8C18 + i)).collect();
            let shown: Vec<u8> = (0..5).map(|i| rd8(PREVIEW_TEXT + i)).collect();
            assert_eq!(shown, unknown, "unknown values copy the unknown text");
            assert_eq!((preview_current(0), preview_current(1)), (0, 0), "unknown targets leave the counters alone");
            // a first target of zero draws nothing, but still clears the old sprites
            preview_group([5, 5], [0, 50], 0, 0);
            wr32(PREVIEW_GROUP + 12 + 8, fake_sprite(5));
            wr32(fake_sprite(5), 1);
            unsafe { update_preview_numbers(PREVIEW_GROUP) };
            assert_eq!(rd32(fake_sprite(5)) & 1, 0);
            assert_eq!((preview_current(0), preview_current(1)), (5, 5));
            assert!((0..32).all(|i| preview_slot(i) == fake_sprite(5) || preview_slot(i) == 0));
        }

        // ---- target area cursors ----
        unsafe extern "C" {
            #[link_name = "func_080CC49C"]
            fn position_target_area_cursors(target_side: u8);
        }
        const SELECTION_RAM: u32 = BATTLE_STATE + 0xA1AF;
        fn area_item(area: u8) -> Option<u32> {
            (1..700u32).find(|&i| catalog_flags(i) & 1 == 0 && rd8(EQUIPMENT_CATALOG + i * EQUIPMENT_RECORD_SIZE + 9) == area && catalog_power(i) > 0)
        }

        #[test]
        fn area_cursors_cover_the_positions_the_attack_hits() {
            let Some(_guard) = setup() else { return };
            // offsets from the chosen position, per cursor 1..=6
            let shapes: [(u8, [i32; 6]); 6] = [
                (0, [0, 0, 0, 0, 0, 0]),
                (1, [0, 3, 3, 3, 3, 3]),
                (2, [0, 1, 1, 1, 1, 1]),
                (3, [0, 1, 2, 2, 2, 2]),
                (4, [0, 1, 3, 4, 4, 4]),
                (5, [0, 1, 2, 3, 4, 5]),
            ];
            let mut tested = 0;
            for (area, offsets) in shapes {
                let Some(item) = area_item(area) else { continue };
                tested += 1;
                for side in [0u8, 1] {
                    for choice in [0u32, 1, 4, 8] {
                        setup_fake_cursors();
                        for i in 1..7 { wr32(fake_sprite(i), 0x1000 | 0x20); }
                        weapon_unit(item);
                        wr8(SCENE_SIDE, 0);
                        wr8(SCENE_SIDE + 1, 0);
                        wr8(SELECTION_RAM, 0);
                        wr8(SELECTION_RAM + 1, 0);
                        wr8(SELECTION_RAM + 4, choice as u8);
                        unsafe { position_target_area_cursors(side) };
                        for (i, off) in offsets.iter().enumerate() {
                            let slot = i as u32 + 1;
                            let pos = choice as i32 + off;
                            let (mut x, mut y) = ((1 - pos / 3) * 32 + 24, (2 - pos % 3) * 32 + 24);
                            if side == 0 { x = 0x50 - x; y = 0x70 - y; }
                            assert_eq!((rd16(CURSOR_TARGET + slot * 4) as i16 as i32, rd16(CURSOR_TARGET + slot * 4 + 2) as i16 as i32), (x, y),
                                       "area {area} side {side} choice {choice} cursor {slot}");
                            assert_eq!(rd32(fake_sprite(slot)), 0x20, "cursor {slot} loses its background-relative flag");
                        }
                    }
                }
            }
            assert_eq!(tested, 6, "the catalog has weapons for every grid area shape");
        }

        #[test]
        fn areas_that_are_not_on_the_target_grid_leave_the_cursors_where_they_are() {
            let Some(_guard) = setup() else { return };
            for area in [6u8] {
                let item = (1..700u32).find(|&i| rd8(EQUIPMENT_CATALOG + i * EQUIPMENT_RECORD_SIZE + 9) == area).expect("an item of this area shape");
                setup_fake_cursors();
                for i in 1..7 { wr16(CURSOR_TARGET + i * 4, 0x1234); wr16(CURSOR_TARGET + i * 4 + 2, 0x4321); }
                weapon_unit(item);
                wr8(SELECTION_RAM, 0);
                wr8(SELECTION_RAM + 1, 0);
                wr8(SELECTION_RAM + 4, 4);
                unsafe { position_target_area_cursors(0) };
                for i in 1..7 { assert_eq!((rd16(CURSOR_TARGET + i * 4), rd16(CURSOR_TARGET + i * 4 + 2)), (0x1234, 0x4321), "area {area} cursor {i}"); }
            }
        }

        #[test]
        fn area_cursors_follow_the_action_being_chosen() {
            let Some(_guard) = setup() else { return };
            let item = area_item(1).expect("a column weapon");
            setup_fake_cursors();
            weapon_unit(item);
            wr8(SELECTION_RAM, 1);
            wr8(SELECTION_RAM + 1, 3); // the first action's (empty) slot must not be used
            wr8(SELECTION_RAM + 2, 0);
            wr8(SELECTION_RAM + 4, 0);
            wr8(SELECTION_RAM + 5, 5);
            unsafe { position_target_area_cursors(1) };
            let pos = |slot: u32| (rd16(CURSOR_TARGET + slot * 4) as i16 as i32, rd16(CURSOR_TARGET + slot * 4 + 2) as i16 as i32);
            assert_eq!(pos(1), ((1 - 5 / 3) * 32 + 24, (2 - 5 % 3) * 32 + 24), "target choice of action 1");
            assert_eq!(pos(2), ((1 - 8 / 3) * 32 + 24, (2 - 8 % 3) * 32 + 24), "column partner is three positions on");
        }

        // ---- pilot action quotes ----
        unsafe extern "C" {
            #[link_name = "func_080CCBD4"]
            fn show_pilot_action_quote(side: u8, equipment: u16, pilot: u8, kind: u32, index: i32);
            #[link_name = "func_0809716C"]
            fn get_window(id: u8) -> usize;
            #[link_name = "func_080986B4"]
            fn clear_window(id: u8);
            #[link_name = "func_08098248"]
            fn print_window_text(text: u32, color: u8, window: u8);
        }
        const QUOTE_TABLE: u32 = 0x087E_F590;
        const STORY_SETUP: u32 = 0x0203_055C;
        const CUSTOM_QUOTES: u32 = 0x0203_EE0C;
        fn window_snapshot() -> Vec<u8> {
            let w = unsafe { get_window(1) } as u32;
            assert_ne!(w, 0);
            // the record holds tile numbers; the glyph pixels themselves are in the font tile buffer
            (0..0x4D0).map(|i| rd8(w + i)).chain((0..0xC80).map(|i| rd8(QUOTE_GLYPH_TILES + i))).collect()
        }
        fn quote_entry_text(pilot: u32, kind: u32, index: u32) -> u32 { rd32(QUOTE_TABLE + pilot * 0x78 + kind * 0x18 + index * 8) }
        const QUOTE_GLYPH_TILES: u32 = ANIM_SCRATCH + 0x1800;
        fn prepare_quote_window() {
            // a small pool of 100 free text tiles for the window to draw glyphs into
            wr32(0x0202_1654, QUOTE_GLYPH_TILES);
            wr32(0x0202_1658, 100);
            wr32(0x0202_1670, 0);
            wr16(0x0202_1668, 0);
            for i in 0..8 { wr32(0x0200_DD90 + i * 4, 0); }
            for i in 0..0xC80 { wr8(QUOTE_GLYPH_TILES + i, 0); }
            for i in 0..10 { wr8(0x0200_A8A0 + i * 0x4D0 + 0x13, i as u8); }
            let w = unsafe { get_window(1) } as u32;
            assert_eq!(w, 0x0200_A8A0 + 0x4D0);
            wr16(w + 8, 28);
            wr16(w + 10, 8);
        }
        fn window_for_quote(side: u8, equipment: u16, pilot: u8, kind: u32, index: i32) -> Vec<u8> {
            prepare_quote_window();
            unsafe { clear_window(1); show_pilot_action_quote(side, equipment, pilot, kind, index) };
            window_snapshot()
        }
        fn window_for_text(text: u32) -> Vec<u8> {
            prepare_quote_window();
            unsafe { clear_window(1); print_window_text(text, 0, 1) };
            window_snapshot()
        }

        #[test]
        fn pilot_quotes_print_the_pilots_line_for_the_kind_of_action() {
            let Some(_guard) = setup() else { return };
            wr8(STORY_SETUP + 5, 0);
            for (pilot, kind, index) in [(2u32, 0u32, 0u32), (2, 1, 2), (3, 2, 1), (4, 3, 0), (5, 4, 2), (2, 0, 3)] {
                let expected = window_for_text(quote_entry_text(pilot, kind, index));
                assert_eq!(window_for_quote(0, 0x10, pilot as u8, kind, index as i32), expected, "pilot {pilot} kind {kind} index {index}");
            }
            let a = window_for_text(quote_entry_text(2, 0, 0));
            assert!((3..40).any(|p| window_for_text(quote_entry_text(p, 0, 0)) != a), "different pilots say different things");
            // the fixed-text pilot always uses his table entry, whatever the equipment
            for equipment in [0x136u16, 0x12B, 0xEA, 0xA5, 0x320, 0x2C7] {
                for kind in [0u32, 1] {
                    assert_eq!(window_for_quote(0, equipment, 0x64, kind, 1), window_for_text(quote_entry_text(0x64, kind, 1)), "equipment {equipment:#x} kind {kind}");
                }
            }
        }

        #[test]
        fn special_equipment_has_its_own_attack_quote() {
            let Some(_guard) = setup() else { return };
            wr8(STORY_SETUP + 5, 0);
            let cases: [(u16, u32); 19] = [
                (0x136, 0x0802_8063), (0x12B, 0x0802_8088), (0x133, 0x0802_8088), (0x137, 0x0802_8088), (0x13B, 0x0802_8088),
                (0x13F, 0x0802_8088), (0x163, 0x0802_8088), (0x1C7, 0x0802_8088), (0x1CB, 0x0802_8088), (0x1CF, 0x0802_8088),
                (0x1D3, 0x0802_8088), (0x1DB, 0x0802_8088), (0x2A0, 0x0802_8088), (0x2A4, 0x0802_8088), (0x2CF, 0x0802_8088),
                (0x1FA, 0x0802_80B1), (0x295, 0x0802_80D8), (0xEA, 0x0802_80FD), (0x2C7, 0x0802_8167),
            ];
            for (equipment, text) in cases {
                for pilot in [1u8, 2, 9] {
                    assert_eq!(window_for_quote(0, equipment, pilot, 0, 0), window_for_text(text), "equipment {equipment:#x} pilot {pilot}");
                }
            }
            assert_eq!(window_for_quote(0, 0x2CA, 5, 0, 0), window_for_text(0x0802_8182));
            // other kinds of action ignore the attack-only lines
            for equipment in [0x136u16, 0x12B, 0x1FA, 0x2C7, 0x2CA] {
                assert_eq!(window_for_quote(0, equipment, 5, 3, 0), window_for_text(quote_entry_text(5, 3, 0)), "equipment {equipment:#x}");
            }
            // neighbouring ids are ordinary
            for equipment in [0x135u16, 0x137 + 1, 0x1FB, 0x294, 0xEB, 0x2C8, 0x2CE] {
                assert_eq!(window_for_quote(0, equipment, 5, 0, 1), window_for_text(quote_entry_text(5, 0, 1)), "equipment {equipment:#x}");
            }
        }

        #[test]
        fn deck_commands_have_their_own_quotes() {
            let Some(_guard) = setup() else { return };
            wr8(STORY_SETUP + 5, 0);
            let cases: [(u16, u8, u32); 8] = [
                (0x320, 1, 0x0802_811E), (0x320, 0xE, 0x0802_812B), (0x320, 0x16, 0x0802_812B), (0x320, 0x1C, 0x0802_8136),
                (0x320, 0x1D, 0x0802_8145), (0xA5, 7, 0x0802_8158), (0xA6, 7, 0x0802_8158), (0xA7, 7, 0x0802_8158),
            ];
            for (equipment, pilot, text) in cases {
                assert_eq!(window_for_quote(0, equipment, pilot, 1, 0), window_for_text(text), "equipment {equipment:#x} pilot {pilot}");
            }
            for (equipment, pilot) in [(0x320u16, 3u8), (0xA4, 7), (0xA8, 7), (0x321, 1)] {
                assert_eq!(window_for_quote(0, equipment, pilot, 1, 2), window_for_text(quote_entry_text(pilot as u32, 1, 2)), "equipment {equipment:#x} pilot {pilot}");
            }
            // the same ids as attacks are not command quotes
            assert_eq!(window_for_quote(0, 0xA5, 7, 0, 0), window_for_text(quote_entry_text(7, 0, 0)));
            assert_eq!(window_for_quote(0, 0x320, 1, 0, 0), window_for_text(CUSTOM_QUOTES));
        }

        #[test]
        fn the_players_attack_cry_is_the_custom_quote_of_their_side() {
            let Some(_guard) = setup() else { return };
            wr8(STORY_SETUP + 5, 0);
            for (i, b) in b"ABCDE\0".iter().enumerate() { wr8(CUSTOM_QUOTES + i as u32, *b); }
            for (i, b) in b"VWXYZ\0".iter().enumerate() { wr8(CUSTOM_QUOTES + 46 + i as u32, *b); }
            assert_ne!(window_for_text(CUSTOM_QUOTES), window_for_text(CUSTOM_QUOTES + 46));
            for side in [0u8, 1] {
                assert_eq!(window_for_quote(side, 0x10, 1, 0, 1), window_for_text(CUSTOM_QUOTES + side as u32 * 46), "side {side}");
            }
            assert_ne!(window_for_text(CUSTOM_QUOTES), window_for_text(quote_entry_text(1, 0, 1)), "the stored text differs from the table's");
            // only attacks: the player's other quotes come from the table
            for kind in 1..5u32 {
                assert_eq!(window_for_quote(1, 0x10, 1, kind, 1), window_for_text(quote_entry_text(1, kind, 1)), "kind {kind}");
            }
        }

        #[test]
        fn some_story_pilots_speak_with_another_pilots_damaged_lines() {
            let Some(_guard) = setup() else { return };
            for pilot in [0x34u8, 0x5E] {
                assert_ne!(window_for_text(quote_entry_text(pilot as u32, 2, 1)), window_for_text(quote_entry_text(0x61, 2, 1)), "pilot {pilot:#x} has lines of its own");
                wr8(STORY_SETUP + 5, 5);
                assert_eq!(window_for_quote(0, 0x10, pilot, 2, 1), window_for_text(quote_entry_text(0x61, 2, 1)), "pilot {pilot:#x} in the special story scene");
                assert_eq!(window_for_quote(0, 0x10, pilot, 1, 1), window_for_text(quote_entry_text(pilot as u32, 1, 1)), "only damaged lines are swapped");
                wr8(STORY_SETUP + 5, 4);
                assert_eq!(window_for_quote(0, 0x10, pilot, 2, 1), window_for_text(quote_entry_text(pilot as u32, 2, 1)), "other scenes keep their own lines");
            }
            wr8(STORY_SETUP + 5, 5);
            assert_eq!(window_for_quote(0, 0x10, 0x33, 2, 1), window_for_text(quote_entry_text(0x33, 2, 1)));
            wr8(STORY_SETUP + 5, 0);
        }


        // ---- equipment info window ----
        unsafe extern "C" {
            #[link_name = "func_080CB490"]
            fn show_action_equipment_info();
            #[link_name = "func_080981F0"]
            fn print_window_text_at(text: u32, color: u8, window: u8, column: u16, row: u16);
            #[link_name = "func_0809844C"]
            fn print_window_number_at(value: i32, digits: u8, color: u8, format: u8, window: u8, column: u16, row: u16);
        }
        fn info_window_snapshot() -> Vec<u8> {
            let w = unsafe { get_window(2) } as u32;
            (0..0x4D0).map(|i| rd8(w + i)).chain((0..0xC80).map(|i| rd8(QUOTE_GLYPH_TILES + i))).collect()
        }
        fn reset_info_window() {
            prepare_quote_window();
            let w = unsafe { get_window(2) } as u32;
            wr16(w + 8, 28);
            wr16(w + 10, 8);
            unsafe { clear_window(2) };
        }
        fn stage_info_item(item: u32) {
            weapon_unit(item);
            wr8(SCENE_SIDE, 0);
            wr8(SCENE_SIDE + 1, 0);
            wr8(SELECTION_RAM, 0);
            wr8(SELECTION_RAM + 1, 0);
        }

        /// Replays by hand what the info window should show for the record in the stat buffer.
        fn replay_info(item_id: u16) {
            let flags = rd16(STAT_BUFFER + 2);
            let attributes = rd32(STAT_BUFFER + 4);
            let (range, area) = (rd8(STAT_BUFFER + 8), rd8(STAT_BUFFER + 9));
            let power = rd16(STAT_BUFFER + 0xA) as i16 as i32;
            let secondary = rd16(STAT_BUFFER + 0xC) as i16 as i32;
            let ep = rd16(STAT_BUFFER + 0x10) as i16 as i32;
            let text = |t: u32, col: u16, row: u16| unsafe { print_window_text_at(t, 0, 2, col, row) };
            let number = |v: i32, digits: u8, fmt: u8, col: u16, row: u16| unsafe { print_window_number_at(v, digits, 0, fmt, 2, col, row) };
            if flags & 1 == 0 {
                unsafe { run_menu_script(0x0800_408F_usize) };
                number(power, 4, 0xA, 6, 2);
                number(secondary, 3, 0xA, 6, 3);
            } else {
                unsafe { run_menu_script(0x0800_40B9_usize) };
                // (label, second label, number columns: format, column, digits)
                let kind = (attributes & 0xFF) as u32;
                let wide = (0xEu8, 5u16, 4u8);
                let medium = (0xAu8, 6u16, 4u8);
                let small = (0xAu8, 7u16, 3u8);
                // (kind, first label, optional (second label, row of its number), layout, negate)
                let table: [(u32, u32, Option<(u32, u16)>, (u8, u16, u8), bool); 22] = [
                    (1, 0x0810_8B5C, None, wide, false),
                    (2, 0x0810_8B5C, Some((0x0810_8B60, 2)), wide, false),
                    (3, 0x0810_8B64, None, wide, false),
                    (4, 0x0810_8B68, None, wide, false),
                    (5, 0x0810_8B64, Some((0x0810_8B68, 3)), wide, false),
                    (6, 0x0810_8B6C, None, wide, false),
                    (7, 0x0810_8B70, None, wide, false),
                    (8, 0x0810_8B6C, Some((0x0810_8B70, 3)), wide, false),
                    (9, 0x0810_8B70, None, wide, true),
                    (10, 0x0810_8B74, None, wide, false),
                    (11, 0x0810_8B7C, None, wide, false),
                    (12, 0x0810_8B80, None, wide, false),
                    (13, 0x0810_8B88, None, wide, false),
                    (14, 0x0810_8B90, None, wide, false),
                    (15, 0x0810_8B88, Some((0x0810_8B90, 3)), wide, false),
                    (16, 0x0810_8B98, None, wide, false),
                    (17, 0x0810_8B9C, None, wide, false),
                    (18, 0x0810_8B98, Some((0x0810_8B9C, 3)), wide, false),
                    (19, 0x0810_8BA0, None, medium, false),
                    (20, 0x0810_8BA4, None, medium, false),
                    (21, 0x0810_8BAC, None, small, false),
                    (22, 0x0810_8BB4, None, (0, 0, 0), false),
                ];
                if let Some((_, label, second, (fmt, col, digits), negate)) = table.iter().find(|e| e.0 == kind).copied() {
                    text(label, 0, 2);
                    if kind != 22 { number(if negate { -power } else { power }, digits, fmt, col, 2); }
                    if let Some((second_label, row)) = second {
                        text(second_label, 0, 3);
                        number(secondary, digits, fmt, col, row);
                    }
                }
                if attributes & 0x1000 != 0 { text(0x0810_8BC0, 2, 3); }
            }
            if flags & 4 != 0 {
                if range < 6 { text(0x0810_8BCC + range as u32 * 4, 6, 4); }
            } else {
                text(0x0810_8BE4, 4, 4);
            }
            match area {
                0..=5 => unsafe { print_window_text(0x0810_8BEC + area as u32 * 4, 0, 2) },
                7 => text(0x0810_8C04, 3, 4),
                6 => text(0x0810_8C0C, 3, 4),
                _ => {}
            }
            number(ep, 3, 0xA, 7, 5);
            text(rd32(0x087E_E170 + item_id as u32 * 4), 0, 0);
        }

        #[test]
        fn the_equipment_info_window_describes_every_catalog_item() {
            let Some(_guard) = setup() else { return };
            let mut seen_kinds = std::collections::BTreeSet::new();
            let mut distinct = std::collections::BTreeSet::new();
            let mut checked = 0;
            for item in 1..700u32 {
                stage_info_item(item);
                reset_info_window();
                unsafe { show_action_equipment_info() };
                let actual = info_window_snapshot();
                // rebuild the same stats so the replay can read them from the buffer
                let built_id = unsafe { build_battle_equipment_stats(0, 0, 0, 0, STAT_BUFFER as usize) };
                reset_info_window();
                replay_info(built_id);
                let expected = info_window_snapshot();
                assert!(actual == expected, "item {item}");
                if rd16(STAT_BUFFER + 2) & 1 != 0 { seen_kinds.insert(rd32(STAT_BUFFER + 4) & 0xFF); }
                distinct.insert(actual);
                checked += 1;
            }
            assert!(checked > 600);
            assert!(seen_kinds.len() >= 20, "the catalog exercises most command kinds: {seen_kinds:?}");
            assert!(distinct.len() > 100, "different items show different things");
        }

        // ---- zoid body and mount graphics ----
        unsafe extern "C" {
            #[link_name = "func_080D22B4"]
            fn create_mirrored_sprite(table: u32, resource: u16, animation: u16, x: i16, y: i16, tile: u16, palette: u16, flags: i32, callback: i32, mirrored: i32) -> u32;
            #[link_name = "func_0809A1F8"]
            fn load_zoid_body_graphics(zoid: u32, variant: u32, char_block: u32, screen_block: u32, mirrored: u32, work: u32) -> u32;
            #[link_name = "func_080CB340"]
            fn load_scene_zoid_graphics(unit: u32, mirrored: i32);
            #[link_name = "func_0809AA64"]
            fn load_sprite_graphics(table: u32, resource: u32, tile: u32, bank: u32);
        }
        const BODY_WORK_BUFFER: u32 = ANIM_SCRATCH + 0x2000;

        #[test]
        fn mirrored_sprites_flip_across_the_screen() {
            let Some(_guard) = setup() else { return };
            for (x, flags, mirrored, expected) in [
                (40i16, 0x1218i32, 0, 40i16), (40, 0x1218, 1, 0x100 - 40), (40, 0x0218, 1, 0xF0 - 40), (40, 0x0218, 0, 40),
                (-8, 0x0218, 1, 0xF0 + 8), (-8, 0x1218, 1, 0x100 + 8), (-8, 0x1218, 0, -8), (40, 0x0218, 0x100, 40),
            ] {
                clear_anim_state();
                let sprite = unsafe { create_mirrored_sprite(0x087A_C2BC, 2, 0, x, 25, 0x80, 1, flags, 0, mirrored) };
                assert_ne!(sprite, 0);
                assert_eq!((rd16(sprite + 4) as i16, rd16(sprite + 6) as i16), (expected, 25), "x {x} flags {flags:#x} mirrored {mirrored}");
                assert_eq!(rd16(sprite + 0xE), 0x80, "tile offset passes through");
            }
        }

        fn body_tilemap(block: u32) -> Vec<u16> { (0..16 * 32).map(|i| rd16(0x0600_0000 + block * 0x800 + i * 2)).collect() }

        #[test]
        fn zoid_bodies_load_their_tiles_and_a_mirrored_tilemap() {
            let Some(_guard) = setup() else { return };
            let zoid = 0x1Au32;
            for variant in [0u32, 1] {
                clear_anim_state();
                for i in 0..0x1000 { wr8(0x0600_0000 + 5 * 0x800 + i, 0xAA); }
                for i in 0..0x2000 { wr8(0x0600_4000 + i, 0xAA); wr8(0x0601_0000 + i, 0); }
                for i in 0..0x20 { wr8(0x0500_0200 + i, 0); }
                let group = unsafe { load_zoid_body_graphics(zoid, variant, 2, 5, 0, BODY_WORK_BUFFER) };
                assert!((0..0x2000).all(|i| rd8(0x0600_4000 + i) == 0xAA), "tiles for character block 2 do not land in block 1");
                assert!((0..0x400).any(|i| rd8(0x0601_0000 + i) != 0), "sprite tiles start at the object VRAM base");
                assert!((0..0x20).any(|i| rd8(0x0500_0200 + i) != 0), "the object palette starts at 0x05000200");
                let plain = body_tilemap(5);
                assert!(plain.iter().any(|&t| t != 0xAAAA), "variant {variant}: tilemap written");
                assert!((0x400..0x1000).step_by(2).all(|o| rd16(0x0600_0000 + 5 * 0x800 + o) == 0), "the words after the tilemap are cleared");
                assert_eq!(rd32(group) & 2, 0, "unmirrored sprite group");
                let tiles: Vec<u8> = (0..0x2000).map(|i| rd8(0x0600_8000 + i)).collect();
                assert!(tiles.iter().any(|&b| b != 0), "background tiles go to character block 2");
                clear_anim_state();
                let group = unsafe { load_zoid_body_graphics(zoid, variant, 2, 5, 1, BODY_WORK_BUFFER) };
                assert_ne!(rd32(group) & 2, 0, "mirrored sprite group");
                let mirrored = body_tilemap(5);
                for row in 0..16usize {
                    for col in 0..32usize {
                        assert_eq!(mirrored[row * 32 + col], plain[row * 32 + 31 - col] ^ 0x400, "row {row} col {col}");
                    }
                }
            }
        }

        #[test]
        fn zoid_body_palettes_depend_on_the_variant_and_zoids_without_sprites_make_no_group() {
            let Some(_guard) = setup() else { return };
            let pal = |base: u32| (0..16).map(|i| rd16(base + i * 2)).collect::<Vec<_>>();
            clear_anim_state();
            unsafe { load_zoid_body_graphics(0x1A, 0, 1, 5, 0, BODY_WORK_BUFFER) };
            let (bg0, obj0) = (pal(0x0500_0000), pal(0x0500_0200));
            let variants_differ = (1..4u32).any(|v| {
                clear_anim_state();
                unsafe { load_zoid_body_graphics(0x1A, v, 1, 5, 0, BODY_WORK_BUFFER) };
                pal(0x0500_0000) != bg0 || pal(0x0500_0200) != obj0
            });
            assert!(variants_differ, "a different variant loads different colours");
            // a zoid whose graphics entry has no sprite tiles gets no group
            let none = (0..0x80u32).find(|&z| rd32(0x087A_5CF0 + z * 12 + 8) == 0 && rd32(0x087A_5CF0 + z * 12) != 0);
            if let Some(zoid) = none {
                clear_anim_state();
                assert_eq!(unsafe { load_zoid_body_graphics(zoid, 0, 1, 5, 0, BODY_WORK_BUFFER) }, 0, "zoid {zoid:#x}");
            }
            clear_anim_state();
            let with = (0..0x80u32).find(|&z| rd32(0x087A_5CF0 + z * 12 + 8) != 0).expect("a zoid with sprites");
            assert_ne!(unsafe { load_zoid_body_graphics(with, 0, 1, 5, 0, BODY_WORK_BUFFER) }, 0);
        }

        #[test]
        fn scene_zoid_graphics_place_each_mounted_weapon_sprite() {
            let Some(_guard) = setup() else { return };
            let unit = ANIM_SCRATCH + 0x1300;
            for mirrored in [0i32, 1] {
                for (ids, zoid) in [([5u16, 6, 7], 0x1Au8), ([99, 1, 50], 0x40), ([0, 101, 3], 0x41), ([7, 0, 0xFFFF], 0x1A)] {
                    clear_anim_state();
                    for i in 0..0x60 { wr8(unit + i, 0); }
                    wr8(unit, zoid);
                    wr8(unit + 1, 0);
                    for (m, id) in ids.iter().enumerate() {
                        wr16(unit + 0x52 + m as u32 * 4, *id);
                    }
                    for m in 0..3 { wr32(0x0203_3F40 + m * 4, 0xDEAD); }
                    for i in 0..0x4000 { wr8(0x0601_0000 + i, 0); }
                    for i in 0..0x60 { wr8(0x0500_0200 + i, 0); }
                    unsafe { load_scene_zoid_graphics(unit, mirrored) };
                    let snapshot = || -> Vec<u8> { (0..0x4000u32).map(|i| rd8(0x0601_0000 + i)).chain((0..0x60u32).map(|i| rd8(0x0500_0200 + i))).collect() };
                    let loaded = snapshot();
                    clear_anim_state();
                    for i in 0..0x4000 { wr8(0x0601_0000 + i, 0); }
                    for i in 0..0x60 { wr8(0x0500_0200 + i, 0); }
                    unsafe { load_zoid_body_graphics(zoid as u32, 0, 1, 0, mirrored as u32, 0x0200_2880) };
                    for m in 0..3u32 {
                        let id = ids[m as usize] as u32;
                        if (1..=100).contains(&id) {
                            unsafe { load_sprite_graphics(0x087A_BC6C, (id * 2 + (m != 0) as u32) & 0xFF, m * 0x80, m) };
                        }
                    }
                    assert_eq!(loaded, snapshot(), "mirrored {mirrored} {ids:?}: the mount graphics are loaded for each weapon");
                    clear_anim_state();
                    unsafe { load_scene_zoid_graphics(unit, mirrored) };
                    assert_ne!(rd32(0x0203_3F3C), 0xDEAD);
                    for m in 0..3u32 {
                        let object = rd32(0x0203_3F40 + m * 4);
                        let id = ids[m as usize];
                        if !(1..=100).contains(&id) {
                            assert_eq!(object, 0, "mirrored {mirrored} mount {m} id {id}: nothing to show");
                            continue;
                        }
                        assert_ne!(object, 0, "mirrored {mirrored} mount {m} id {id}");
                        let pos = 0x087E_C38C + zoid as u32 * 32 + m * 4;
                        let mut x = rd16(pos) as i16 as i32;
                        let y = rd16(pos + 2) as i16 as i32;
                        if m == 2 { x -= rd16(0x087A_C90C + rd16(unit + 0x5A) as u32 * 2) as i16 as i32; }
                        let x = x as i16 as i32;
                        let shown = if mirrored != 0 { 0x100 - x } else { x };
                        assert_eq!((rd16(object + 4) as i16 as i32, rd16(object + 6) as i16 as i32), (shown, y), "mirrored {mirrored} mount {m} id {id}");
                        assert_eq!(rd16(object + 0xE) as u32, m * 0x80, "tile offset of mount {m}");
                        assert_eq!(rd8(object + 0x10) as u32, m, "palette bank of mount {m}");
                        let priority = rd8(0x087E_D68C + zoid as u32 * 3 + m) as u32;
                        assert_eq!(rd32(object) & 0x9FFE, (priority << 6) | 0x1218 | if mirrored != 0 { 0x8000 } else { 0 }, "mirrored {mirrored} mount {m} flags");
                    }
                }
            }
        }

        // ---- scene background graphics ----
        unsafe extern "C" {
            #[link_name = "func_0809A5B4"]
            fn load_scene_background(id: i32, size: i32, gfx_block: i32, screen_block: i32, normal_block: i32);
            #[link_name = "func_080ECD34"]
            fn lz77_to_vram(src: usize, dst: usize);
            #[link_name = "func_0809A1BC"]
            fn load_compressed_palette(src: usize, dst: usize, work: usize);
        }
        fn vram_bytes(addr: u32, len: u32) -> Vec<u8> { (0..len).map(|i| rd8(addr + i)).collect() }
        fn reset_scene_vram() {
            for i in 0..0x1_8000u32 { wr8(0x0600_0000 + i, 0xAA); }
            for i in 0..0x200u32 { wr8(0x0500_0000 + i, 0x55); }
        }
        fn scene_tilemap(screen: u32) -> Vec<u16> { (0..0x400u32).map(|i| rd16(0x0600_0000 + (screen << 11) + i * 2)).collect() }

        #[test]
        fn tabled_scene_backgrounds_load_tiles_palette_and_a_mirrored_tilemap() {
            let Some(_guard) = setup() else { return };
            for (id, size, gfx, screen, normal) in [(0i32, 0i32, 2i32, 28i32, 1i32), (5, 2, 3, 30, 0), (0x17, 3, 2, 29, 1), (0x10, 4, 1, 31, 3), (0x17, 1, 2, 28, 0)] {
                reset_scene_vram();
                unsafe { load_scene_background(id, size, gfx, screen, normal) };
                let record = 0x087A_F794 + id as u32 * 24 + if size > 2 { (size as u32 - 2) * 8 } else { 0 };
                assert_eq!(rd16(0x0400_000C), ((screen << 8) | (normal << 2) | 0x83) as u16, "background control id {id}");
                let tiles = vram_bytes(0x0600_0000 + ((gfx as u32) << 14), 0x2000);
                let palette = vram_bytes(0x0500_0080, 0x80);
                let map = scene_tilemap(screen as u32);
                reset_scene_vram();
                unsafe { lz77_to_vram(rd32(record) as usize, 0x0600_0000 + ((gfx as usize) << 14)) };
                assert_eq!(tiles, vram_bytes(0x0600_0000 + ((gfx as u32) << 14), 0x2000), "tiles id {id} size {size}");
                unsafe { load_compressed_palette(rd32(record + 4) as usize, 0x0500_0080, 0x0200_2880) };
                assert_eq!(palette, vram_bytes(0x0500_0080, 0x80), "palette id {id} size {size}");
                let first = (((gfx - normal) & 0xFF) as u16) << 8;
                for row in 0..32usize {
                    for col in 0..16usize {
                        let expected = if row < 16 { first + (row * 16 + col) as u16 } else { 0 };
                        assert_eq!(map[row * 32 + col], expected, "id {id} row {row} col {col}");
                        assert_eq!(map[row * 32 + 16 + col], expected, "id {id} row {row} mirrored col {col}");
                    }
                }
            }
        }

        #[test]
        fn effect_backdrops_flag_the_top_of_the_tilemap_and_only_the_first_loads_sprites() {
            let Some(_guard) = setup() else { return };
            for id in [0xFDi32, 0xFE] {
                reset_scene_vram();
                unsafe { load_scene_background(id, 0, 2, 29, 1) };
                assert_eq!(rd16(0x0400_000C), ((29 << 8) | (2 << 2) | 3) as u16);
                let tiles = vram_bytes(0x0600_8000, 0x2000);
                let palette = vram_bytes(0x0500_0080, 0x80);
                let map = scene_tilemap(29);
                let sprites = vram_bytes(0x0601_0000, 0x6000);
                reset_scene_vram();
                if id == 0xFD { unsafe { load_sprite_graphics(0x087A_F9D4, 9, 0x180, 3) }; }
                assert_eq!(sprites, vram_bytes(0x0601_0000, 0x6000), "sprite graphics for 0xFD only");
                assert_eq!(sprites.iter().any(|&b| b != 0xAA), id == 0xFD);
                reset_scene_vram();
                unsafe { lz77_to_vram(0x0842_1FCC, 0x0600_8000) };
                let mut expected_tiles = vram_bytes(0x0600_8000, 0x2000);
                for i in 0..32 { expected_tiles[0x200 + i] = 0; }
                assert_eq!(tiles, expected_tiles, "effect tiles, with 16 blank tiles at +0x200");
                unsafe { lz77_to_vram(0x0842_20B4, 0x0500_0080) };
                assert_eq!(palette, vram_bytes(0x0500_0080, 0x80));
                unsafe { lz77_to_vram(0x0842_20DC, 0x0600_0000 + (29 << 11)) };
                let raw = scene_tilemap(29);
                for i in 0..0x400usize {
                    let expected = if i < 0x280 { raw[i] | 0x4000 } else { 0x10 };
                    assert_eq!(map[i], expected, "id {id} entry {i}");
                }
            }
        }

        #[test]
        fn the_launch_backdrop_sets_scroll_clears_the_skip_flag_and_blanks_the_first_colour() {
            let Some(_guard) = setup() else { return };
            reset_scene_vram();
            wr8(0x0203_3F54, 0x55);
            wr32(0x0300_0058, 7);
            wr32(0x0300_0068, 7);
            unsafe { load_scene_background(0xFF, 0, 2, 29, 1) };
            assert_eq!(rd16(0x0400_000C), ((29 << 8) | (2 << 2) | 3) as u16);
            assert_eq!((rd32(0x0300_0058), rd32(0x0300_0068)), (0x2000, 0xFFFF_F000));
            assert_eq!(rd8(0x0203_3F54), 0);
            assert_eq!(rd16(0x0500_0000), 0);
            let tiles = vram_bytes(0x0600_8000, 0x2000);
            let map = scene_tilemap(29);
            reset_scene_vram();
            unsafe { lz77_to_vram(0x083C_71E0, 0x0600_8000) };
            let mut expected_tiles = vram_bytes(0x0600_8000, 0x2000);
            for i in 0..32 { expected_tiles[0x7A0 + i] = 0; }
            assert_eq!(tiles, expected_tiles);
            unsafe { lz77_to_vram(0x083C_77FC, 0x0600_0000 + (29 << 11)) };
            let raw = scene_tilemap(29);
            for i in 0..0x400usize {
                let expected = if i < 0x100 { raw[i] | 0x4000 } else { 0x3D };
                assert_eq!(map[i], expected, "entry {i}");
            }
        }

        // ---- equipment slot selection ----
        unsafe extern "C" {
            #[link_name = "func_080CBAB4"]
            fn select_equipment_slot(delta: u8) -> i32;
        }
        const PREF_COUNTS: u32 = 0x0202_8200;
        const PREF_SLOTS: u32 = 0x0202_8206;
        const CHOSEN: u32 = BATTLE_STATE + 0xA1B0;

        fn catalog_find(pred: impl Fn(u32) -> bool) -> u32 { (1..700u32).find(|&i| catalog_power(i) > 0 && catalog_power(i) < 3000 && pred(i)).expect("catalog item") }
        fn plain_weapon() -> u32 { catalog_find(|i| catalog_flags(i) & 3 == 0 && catalog_attributes(i) & WEAPON_MELEE == 0) }
        fn melee_weapon() -> u32 { catalog_find(|i| catalog_flags(i) & 3 == 0 && catalog_attributes(i) & WEAPON_MELEE != 0) }
        fn command_item() -> u32 { (1..700u32).find(|&i| catalog_flags(i) & 3 == 1).expect("command item") }
        fn passive_item() -> u32 { (1..700u32).find(|&i| catalog_flags(i) & 2 != 0).expect("passive item") }

        /// Side 0 unit 0 acts, holding `equipment` (0 = empty) in its eight slots, with `chosen` earlier actions picked.
        fn stage_selection(equipment: [u32; 8], chosen: &[u8]) {
            weapon_unit(plain_weapon());
            for (slot, item) in equipment.iter().enumerate() { set_equipment(0, 0, slot as u32, *item); }
            wr32(BATTLE_STATE + 0x27A8, unit_addr(0, 0));
            wr32(0x0203_3F38, unit_addr(0, 0));
            wr8(SCENE_SIDE, 0);
            wr8(SCENE_SIDE + 1, 0);
            wr8(SELECTION_RAM, chosen.len() as u8);
            for i in 0..8 { wr8(CHOSEN + i, 0xEE); }
            for (i, c) in chosen.iter().enumerate() { wr8(CHOSEN + i as u32, *c); }
            for i in 0..8 { wr8(PREF_COUNTS + i, 0); }
        }
        fn chosen_slot(action: u32) -> u8 { rd8(CHOSEN + action) }

        #[test]
        fn the_first_usable_slot_is_chosen_for_the_first_action() {
            let Some(_guard) = setup() else { return };
            let (w, c, p, m) = (plain_weapon(), command_item(), passive_item(), melee_weapon());
            stage_selection([0, 0, w, w, 0, 0, 0, 0], &[]);
            assert_eq!(unsafe { select_equipment_slot(0) }, 1);
            assert_eq!(chosen_slot(0), 2);
            stage_selection([p, 0, 0, c, w, 0, 0, 0], &[]);
            assert_eq!(unsafe { select_equipment_slot(0) }, 1);
            assert_eq!(chosen_slot(0), 3, "a passive item is skipped but a command is fine for the first action");
            stage_selection([0, m, 0, 0, 0, 0, 0, 0], &[]);
            assert_eq!(unsafe { select_equipment_slot(0) }, 1);
            assert_eq!(chosen_slot(0), 1, "melee is allowed for the first action");
            stage_selection([p, 0, 0, 0, 0, 0, 0, p], &[]);
            assert_eq!(unsafe { select_equipment_slot(0) }, 0);
            assert_eq!(chosen_slot(0), 0xEE, "nothing usable leaves the choice alone");
            stage_selection([0, 0, 0, 0, 0, 0, 0, w], &[]);
            assert_eq!(unsafe { select_equipment_slot(0) }, 1);
            assert_eq!(chosen_slot(0), 7, "slot 7 is scanned");
        }

        #[test]
        fn later_actions_skip_used_slots_commands_and_melee_weapons() {
            let Some(_guard) = setup() else { return };
            let (w, c, m) = (plain_weapon(), command_item(), melee_weapon());
            stage_selection([w, c, m, w, w, 0, 0, 0], &[0]);
            assert_eq!(unsafe { select_equipment_slot(0) }, 1);
            assert_eq!(chosen_slot(1), 3, "slot 0 is used, 1 is a command, 2 is melee");
            stage_selection([w, c, m, 0, 0, 0, 0, 0], &[0]);
            assert_eq!(unsafe { select_equipment_slot(0) }, 0);
            assert_eq!(chosen_slot(1), 0xEE);
            stage_selection([w, w, w, 0, 0, 0, 0, 0], &[0, 1]);
            assert_eq!(unsafe { select_equipment_slot(0) }, 1);
            assert_eq!(chosen_slot(2), 2, "every earlier action's slot is excluded");
            stage_selection([w, w, 0, 0, 0, 0, 0, 0], &[1, 0]);
            assert_eq!(unsafe { select_equipment_slot(0) }, 0, "all used");
        }

        #[test]
        fn a_remembered_choice_is_used_when_it_is_still_valid() {
            let Some(_guard) = setup() else { return };
            let (w, c, m) = (plain_weapon(), command_item(), melee_weapon());
            let remember = |unit: u32, slots: [u8; 3], n: u8| { wr8(PREF_COUNTS + unit, n); for (i, s) in slots.iter().enumerate() { wr8(PREF_SLOTS + unit * 3 + i as u32, *s); } };
            stage_selection([w, w, w, w, 0, 0, 0, 0], &[]);
            remember(0, [3, 1, 2], 2);
            assert_eq!(unsafe { select_equipment_slot(0) }, 1);
            assert_eq!(chosen_slot(0), 3, "the remembered slot beats the first usable one");
            stage_selection([w, w, w, w, 0, 0, 0, 0], &[3]);
            remember(0, [3, 1, 2], 2);
            assert_eq!(unsafe { select_equipment_slot(0) }, 1);
            assert_eq!(chosen_slot(1), 1, "the second action uses the second remembered slot");
            stage_selection([w, w, w, w, 0, 0, 0, 0], &[3, 1]);
            remember(0, [3, 1, 2], 2);
            assert_eq!(unsafe { select_equipment_slot(0) }, 1);
            assert_eq!(chosen_slot(2), 0, "beyond the remembered count the first usable slot is taken");
            stage_selection([w, w, w, w, 0, 0, 0, 0], &[1]);
            remember(0, [1, 1, 2], 2);
            assert_eq!(unsafe { select_equipment_slot(0) }, 1);
            assert_eq!(chosen_slot(1), 0, "a remembered slot an earlier action already uses falls back");
            stage_selection([w, 0, w, 0, 0, 0, 0, 0], &[]);
            remember(0, [1, 0, 0], 1);
            assert_eq!(unsafe { select_equipment_slot(0) }, 1);
            assert_eq!(chosen_slot(0), 0, "an empty remembered slot falls back");
            stage_selection([w, c, w, 0, 0, 0, 0, 0], &[]);
            remember(0, [1, 0, 0], 1);
            assert_eq!(unsafe { select_equipment_slot(0) }, 1);
            assert_eq!(chosen_slot(0), 0, "a remembered command falls back");
            stage_selection([w, w, m, 0, 0, 0, 0, 0], &[0]);
            remember(0, [0, 2, 0], 2);
            assert_eq!(unsafe { select_equipment_slot(0) }, 1);
            assert_eq!(chosen_slot(1), 1, "a remembered melee weapon is not used for a later action");
            stage_selection([w, m, 0, 0, 0, 0, 0, 0], &[]);
            remember(0, [1, 0, 0], 1);
            assert_eq!(unsafe { select_equipment_slot(0) }, 1);
            assert_eq!(chosen_slot(0), 1, "a remembered melee weapon is fine for the first action");
            // the memory of the second unit lives three bytes further along
            stage_selection([0; 8], &[]);
            for slot in 0..8 { set_equipment(0, 1, slot, if slot == 5 || slot == 6 { w } else { 0 }); }
            wr8(SCENE_SIDE + 1, 1);
            wr32(BATTLE_STATE + 0x27A8, unit_addr(0, 1));
            wr32(0x0203_3F38, unit_addr(0, 1));
            remember(0, [0, 0, 0], 3);
            remember(1, [6, 5, 0], 2);
            assert_eq!(unsafe { select_equipment_slot(0) }, 1);
            assert_eq!(chosen_slot(0), 6, "unit 1 uses its own remembered slots");
            stage_selection([w, w, w, 0, 0, 0, 0, 0], &[]);
            remember(1, [2, 2, 2], 3);
            assert_eq!(unsafe { select_equipment_slot(0) }, 1);
            assert_eq!(chosen_slot(0), 0, "other units' memories are not used");
        }

        #[test]
        fn stepping_moves_to_the_next_usable_slot_and_wraps() {
            let Some(_guard) = setup() else { return };
            let (w, p) = (plain_weapon(), passive_item());
            stage_selection([w, w, 0, w, p, 0, 0, w], &[]);
            wr8(CHOSEN, 0);
            assert_eq!(unsafe { select_equipment_slot(1) }, 1);
            assert_eq!(chosen_slot(0), 1);
            assert_eq!(unsafe { select_equipment_slot(1) }, 1);
            assert_eq!(chosen_slot(0), 3, "empty slot 2 is skipped");
            assert_eq!(unsafe { select_equipment_slot(1) }, 1);
            assert_eq!(chosen_slot(0), 7, "passive slot 4 and empty slots are skipped");
            assert_eq!(unsafe { select_equipment_slot(1) }, 1);
            assert_eq!(chosen_slot(0), 0, "wraps past the last slot");
            assert_eq!(unsafe { select_equipment_slot(0xFF) }, 1);
            assert_eq!(chosen_slot(0), 7, "wraps below slot 0");
            assert_eq!(unsafe { select_equipment_slot(0xFF) }, 1);
            assert_eq!(chosen_slot(0), 3);
            stage_selection([0, 0, 0, 0, 0, 0, 0, w], &[]);
            wr8(CHOSEN, 7);
            assert_eq!(unsafe { select_equipment_slot(1) }, 0, "the only usable slot is already chosen");
            assert_eq!(chosen_slot(0), 7);
            stage_selection([w, w, w, 0, 0, 0, 0, 0], &[0]);
            wr8(CHOSEN + 1, 1);
            assert_eq!(unsafe { select_equipment_slot(1) }, 1);
            assert_eq!(chosen_slot(1), 2, "the slot chosen for the first action is skipped for later ones");
            assert_eq!(unsafe { select_equipment_slot(1) }, 1);
            assert_eq!(chosen_slot(1), 1, "slot 0 is used by the first action, so it wraps on to slot 1");
            stage_selection([w, w, 0, 0, 0, 0, 0, 0], &[0]);
            wr8(CHOSEN + 1, 1);
            assert_eq!(unsafe { select_equipment_slot(1) }, 0, "no other free slot: back to the same one");
            assert_eq!(chosen_slot(1), 1);
        }

        #[test]
        fn stepping_stops_on_coming_back_round_to_the_starting_slot() {
            let Some(_guard) = setup() else { return };
            let (w, p) = (plain_weapon(), passive_item());
            stage_selection([p, 0, 0, 0, 0, 0, 0, 0], &[]);
            wr8(CHOSEN, 0);
            assert_eq!(unsafe { select_equipment_slot(0xFF) }, 0, "no usable slot: the walk ends back at the unusable start");
            assert_eq!(chosen_slot(0), 0);
            stage_selection([w, 0, 0, 0, 0, 0, 0, 0], &[]);
            wr8(CHOSEN, 3);
            assert_eq!(unsafe { select_equipment_slot(1) }, 1);
            assert_eq!(chosen_slot(0), 0, "from an empty slot the walk reaches the weapon");
            stage_selection([p, 0, 0, 0, 0, 0, 0, w], &[]);
            wr8(CHOSEN, 0);
            assert_eq!(unsafe { select_equipment_slot(0xFF) }, 1);
            assert_eq!(chosen_slot(0), 7);
        }

        // ---- target choice cursor ----
        unsafe extern "C" {
            #[link_name = "func_080CBE8C"]
            fn select_target_choice(side: u8, row_delta: i32, column_delta: i32);
        }
        /// Moves the cursor from `current` on `side` where only `valid` positions can be hit; returns the choice afterwards.
        fn move_target(side: u8, current: u8, valid: &[u32], row: i32, column: i32) -> u8 {
            for off in 0..CHOICES_SIZE { wr8(CHOICES + off, 0); }
            wr8(SELECTION, 1);
            wr8(SELECTION + 1 + 1, 2); // second action uses equipment slot 2
            wr8(SELECTION + 4, 0x77); // first action's choice must not be touched
            wr8(SELECTION + 4 + 1, current);
            for choice in valid { wr16(choice_addr(2, 1, *choice) + 4 + side as u32 * 0x48 + 5 * 0xC, 1); }
            unsafe { select_target_choice(side, row, column) };
            assert_eq!(rd8(SELECTION + 4), 0x77);
            rd8(SELECTION + 4 + 1)
        }

        #[test]
        fn the_starting_target_scans_each_row_from_its_last_column() {
            let Some(_guard) = setup() else { return };
            for (valid, expected) in [
                (&[0u32, 1, 2, 3, 4, 5][..], 2u8), (&[0, 1, 3], 1), (&[0, 4], 0), (&[3, 4, 5], 5), (&[3, 4], 4), (&[3], 3), (&[], 9),
            ] {
                for side in [0u8, 1] {
                    assert_eq!(move_target(side, 9, valid, 0, 0), expected, "side {side} valid {valid:?}");
                }
            }
        }

        #[test]
        fn changing_row_keeps_the_column_when_it_can() {
            let Some(_guard) = setup() else { return };
            // (current, valid, row delta, expected)
            let cases: [(u8, &[u32], i32, u8); 16] = [
                (4, &[0, 1, 2], 1, 1), (5, &[0, 2], 1, 2), (3, &[0, 2], 1, 0),
                (4, &[0, 2], 1, 0), (5, &[0, 1], 1, 1), (3, &[1, 2], 1, 1),
                (1, &[0, 4], 1, 1), (3, &[4, 5], 1, 3),
                (0, &[3, 4], -1, 3), (1, &[4, 5], -1, 4), (0, &[4, 5], -1, 4), (1, &[3, 5], -1, 3),
                (2, &[3, 4], -1, 4), (2, &[3, 5], -1, 5), (3, &[0, 4, 5], -1, 3), (0, &[1, 2], -1, 0),
            ];
            for (current, valid, row, expected) in cases {
                assert_eq!(move_target(0, current, valid, row, 0), expected, "from {current} row {row} valid {valid:?}");
            }
            assert_eq!(move_target(0, 2, &[0, 1], 1, 0), 2, "the last column of the first row is already on top");
            assert_eq!(move_target(0, 4, &[1], 0x01, 0), 1);
            assert_eq!(move_target(0, 1, &[4], 0xFF, 0), 4, "an 0xFF byte means -1");
        }

        #[test]
        fn changing_column_searches_the_row_and_then_the_other_row() {
            let Some(_guard) = setup() else { return };
            // a delta of +1 walks to lower columns, -1 to higher ones
            let cases: [(u8, &[u32], i32, u8); 16] = [
                (2, &[0, 1], 1, 1), (2, &[0], 1, 0), (5, &[3, 4], 1, 4), (5, &[3], 1, 3),
                (1, &[3, 5], 1, 3), (2, &[3, 4], 1, 4), (5, &[0, 1], 1, 1), (0, &[1, 2, 4], 1, 0),
                (0, &[1, 2], -1, 1), (0, &[2], -1, 2), (3, &[4, 5], -1, 4), (1, &[2], -1, 2),
                (0, &[4], -1, 4), (3, &[2], -1, 2), (2, &[0, 1, 3, 4, 5], -1, 2), (1, &[0, 3, 4], -1, 1),
            ];
            for (current, valid, column, expected) in cases {
                assert_eq!(move_target(1, current, valid, 0, column), expected, "from {current} column {column} valid {valid:?}");
            }
            assert_eq!(move_target(0, 0, &[1], 0, 0xFF), 1, "an 0xFF byte means -1");
            assert_eq!(move_target(0, 2, &[0, 1], 0, 2), 2, "other deltas do nothing");
        }

        // ---- applying a target outcome ----
        unsafe extern "C" {
            #[link_name = "func_080E9DCC"]
            fn apply_target_outcome(side: i32, unit: i32, action: i32);
            #[link_name = "func_080E5538"]
            fn load_zoid_base_stats(unit: usize);
            #[link_name = "func_080E8B08"]
            fn recalculate_unit_stats(side: i32, unit: i32);
        }
        const QUEUE_UNIT: u32 = BATTLE_STATE + 0x7C28 + 0x1218 + 3 * 0x304;
        const STORY_SCENE: u32 = 0x0203_055C + 5;
        const STORY_TAKEN: u32 = BATTLE_STATE + 0xA078;
        const STORY_TO_RIVAL: u32 = BATTLE_STATE + 0xA07A;

        /// A zoid whose maximum HP is high enough that recalculating stats leaves the test's HP alone.
        fn sturdy_zoid() -> u8 {
            let probe = unit_addr(1, 3);
            let found = (1..150u8).find(|&zoid| {
                reset_unit(1, 3);
                wr8(probe, zoid);
                unsafe { load_zoid_base_stats(probe as usize) };
                rd16(probe + 0x3A) >= 900 && rd16(probe + 0x3E) >= 100
            }).expect("a sturdy zoid");
            reset_unit(1, 3);
            found
        }
        struct Hit { result: u8, flags: u16, damage: i16, direct: i16 }

        /// Actor side 0 unit 0 fires equipment slot 2 as action 1 at side 1 unit 3.
        fn stage_outcome(hit: &Hit) {
            weapon_unit(0);
            set_equipment(0, 0, 2, plain_weapon());
            reset_unit(1, 3);
            for off in 0..CHOICES_SIZE { wr8(CHOICES + off, 0); }
            wr8(BATTLE_STATE + 0x27A4, 0);
            wr8(BATTLE_STATE + 0x27A5, 0);
            wr8(SELECTION, 1);
            wr8(SELECTION + 1 + 1, 2);
            wr8(SELECTION + 4 + 1, 3);
            wr8(SELECTION + 7 + 12 + 6 + 3, hit.result);
            wr16(action_addr(2, 1), hit.flags);
            let preview = choice_addr(2, 1, 3) + 4 + 0x48 + 3 * 0xC;
            wr16(preview + 4, hit.damage as u16);
            wr16(preview + 8, hit.direct as u16);
            wr16(QUEUE_UNIT, 0);
            wr16(QUEUE_UNIT + 2, 7);
            let target = unit_addr(1, 3);
            wr8(target, sturdy_zoid());
            wr16(target + 6, 500);
            wr16(target + 8, 40);
            wr16(target + 0x3C, 150);
            wr8(target + 0x70, 1);
            wr8(target + 0x70 + 0x30, 99); // a high pilot level, so recalculating keeps the zoid's full stats
            for slot in 0..8 { wr16(target + 0x52 + slot * 4, 100 + slot as u16); }
            wr8(STORY_SCENE, 0);
            wr16(STORY_TAKEN, 0);
            wr16(STORY_TO_RIVAL, 0);
        }
        fn resolve_target() { unsafe { apply_target_outcome(1, 3, 1) } }
        fn target_hp() -> u16 { rd16(unit_addr(1, 3) + 6) }
        fn queue_flags() -> u16 { rd16(QUEUE_UNIT) }
        fn effect_of_kind(kind: u16) -> Option<i16> { (0..32).find(|&i| kind_flags(1, 3, i) & 0x7F == kind).map(|i| effect_value(1, 3, i)) }
        fn plain_hit(result: u8) -> Hit { Hit { result, flags: 0, damage: 100, direct: 200 } }

        #[test]
        fn misses_blocks_and_decoys_only_mark_the_results_screen() {
            let Some(_guard) = setup() else { return };
            for (result, flags, expected) in [(1u8, 0u16, 1 | 2), (1, 1, 1 | 4), (5, 0, 1 | 0x10 | 2), (0, 0, 1), (6, 0, 1)] {
                stage_outcome(&Hit { result, flags, damage: 100, direct: 200 });
                resolve_target();
                assert_eq!(queue_flags(), expected, "result {result} action flags {flags}");
                assert_eq!((target_hp(), rd16(unit_addr(1, 3) + 8)), (500, 40));
                assert_eq!(effect_of_kind(0x23), None);
            }
            stage_outcome(&plain_hit(2));
            resolve_target();
            assert_eq!(queue_flags(), 1 | 2);
            assert_eq!((target_hp(), rd16(unit_addr(1, 3) + 8)), (500, 38), "a blocked shot costs the target 2 EP");
            assert!(effect_of_kind(0x23).is_some());
        }

        #[test]
        fn hits_use_the_hit_or_direct_damage_and_total_it_for_the_results() {
            let Some(_guard) = setup() else { return };
            for (result, hp, total) in [(3u8, 400u16, 107u16), (4, 300, 207)] {
                stage_outcome(&plain_hit(result));
                resolve_target();
                assert_eq!((target_hp(), rd16(QUEUE_UNIT + 2)), (hp, total), "result {result}");
                assert_eq!(queue_flags(), 1 | 8 | 2);
                assert_eq!(effect_of_kind(24), None);
            }
        }

        #[test]
        fn damage_reaching_the_control_point_freezes_unless_resisted() {
            let Some(_guard) = setup() else { return };
            for (damage, result, frozen) in [(150i16, 3u8, true), (149, 3, false), (151, 3 | 0x40, false), (200, 3, true)] {
                stage_outcome(&Hit { result, flags: 0, damage, direct: 0 });
                resolve_target();
                assert_eq!(effect_of_kind(25).is_some(), frozen, "damage {damage} result {result:#x}");
                assert_eq!(target_hp(), 500 - damage as u16);
            }
        }

        #[test]
        fn lethal_damage_destroys_the_unit_except_in_story_battles() {
            let Some(_guard) = setup() else { return };
            let kill = |scene: u8, pilot: u8, damage: i16| {
                stage_outcome(&Hit { result: 3, flags: 0, damage, direct: 0 });
                wr8(STORY_SCENE, scene);
                wr8(unit_addr(1, 3) + 0x70, pilot);
                resolve_target();
                target_hp()
            };
            assert_eq!(kill(0, 1, 500), 0, "damage equal to HP is lethal");
            assert_eq!(kill(0, 1, 900), 0);
            for (scene, pilots) in [(1u8, &[0x36u8, 0x37][..]), (4, &[0x34, 0x5E]), (5, &[0x34, 0x5E]), (8, &[0x1E, 0x5F, 0x3B]), (10, &[0x34, 0x5E])] {
                for pilot in [0x1Eu8, 0x34, 0x36, 0x37, 0x3B, 0x5E, 0x5F, 1] {
                    assert_eq!(kill(scene, pilot, 600), pilots.contains(&pilot) as u16, "scene {scene} pilot {pilot:#x}");
                }
            }
            for scene in [2u8, 3, 6, 7, 9, 11] {
                assert_eq!(kill(scene, 0x34, 600), 0, "scene {scene}");
            }
        }

        #[test]
        fn story_battles_total_the_damage_to_and_from_particular_pilots() {
            let Some(_guard) = setup() else { return };
            let run = |scene: u8, actor: u8, target: u8| {
                stage_outcome(&plain_hit(3));
                wr8(STORY_SCENE, scene);
                wr8(unit_addr(0, 0) + 0x70, actor);
                wr8(unit_addr(1, 3) + 0x70, target);
                wr16(STORY_TAKEN, 5);
                wr16(STORY_TO_RIVAL, 9);
                resolve_target();
                (rd16(STORY_TAKEN), rd16(STORY_TO_RIVAL))
            };
            for scene in [7u8, 8] {
                assert_eq!(run(scene, 1, 0x1E), (105, 9));
                assert_eq!(run(scene, 1, 0x5F), (105, 9));
                assert_eq!(run(scene, 0x1E, 0x22), (5, 109));
                assert_eq!(run(scene, 0x5F, 0x22), (5, 109));
                assert_eq!(run(scene, 0x1E, 0x23), (5, 9));
                assert_eq!(run(scene, 1, 0x22), (5, 9));
            }
            assert_eq!(run(6, 0x1E, 0x1E), (5, 9));
            assert_eq!(run(9, 0x1E, 0x22), (5, 9));
        }

        #[test]
        fn an_energy_shield_takes_the_direct_damage_instead_of_the_unit() {
            let Some(_guard) = setup() else { return };
            for (strength, left) in [(300i16, Some(100i16)), (201, Some(1)), (200, None), (50, None)] {
                stage_outcome(&plain_hit(3));
                set_effect(1, 3, 0, 21, strength);
                resolve_target();
                assert_eq!(effect_of_kind(21), left, "shield {strength}");
                assert_eq!((target_hp(), rd16(QUEUE_UNIT + 2), queue_flags()), (500, 7, 1 | 8 | 2), "shield {strength}");
            }
            stage_outcome(&Hit { result: 3, flags: 0x100, damage: 100, direct: 200 });
            set_effect(1, 3, 0, 21, 300);
            resolve_target();
            assert_eq!(target_hp(), 400, "some attacks ignore the shield");
            assert_eq!(effect_of_kind(21), Some(300));
        }

        #[test]
        fn outcome_flags_destroy_equipment_and_lower_defense() {
            let Some(_guard) = setup() else { return };
            let items = |n: u32| rd16(unit_addr(1, 3) + 0x52 + n * 4);
            stage_outcome(&plain_hit(3 | 0x80));
            resolve_target();
            assert_eq!((0..4).map(items).collect::<Vec<_>>(), [0, 0, 0, 0], "the four weapon slots are emptied");
            assert_eq!(queue_flags(), 1 | 8 | 2 | 0x20);
            assert_eq!(effect_of_kind(9), None);
            stage_outcome(&plain_hit(3 | 0x20));
            resolve_target();
            assert_eq!(effect_of_kind(9), Some(-10));
            assert_eq!(items(0), 100);
            assert_eq!(queue_flags(), 1 | 8 | 2);
        }

        #[test]
        fn damage_exactly_equal_to_hp_is_a_kill_not_a_freeze() {
            let Some(_guard) = setup() else { return };
            stage_outcome(&Hit { result: 3, flags: 0, damage: 500, direct: 0 });
            resolve_target();
            assert_eq!((target_hp(), effect_of_kind(25)), (0, None));
            stage_outcome(&Hit { result: 3, flags: 0, damage: 500, direct: 0 });
            wr8(STORY_SCENE, 1);
            wr8(unit_addr(1, 3) + 0x70, 0x36);
            resolve_target();
            assert_eq!(target_hp(), 1);
        }

        #[test]
        fn a_frozen_target_loses_its_turn() {
            let Some(_guard) = setup() else { return };
            for (damage, kept) in [(200i16, false), (100, true)] {
                stage_outcome(&Hit { result: 3, flags: 0, damage, direct: 0 });
                for i in 0..72 { wr8(TURN_ORDER_ENTRIES + i, 0xFF); }
                wr8(TURN_ORDER_ENTRIES, 1);
                wr8(TURN_ORDER_ENTRIES + 1, 3);
                resolve_target();
                assert_eq!(rd8(TURN_ORDER_ENTRIES + 1) == 3, kept, "damage {damage}");
            }
        }

        #[test]
        fn damage_removes_the_effects_that_last_until_this_action() {
            let Some(_guard) = setup() else { return };
            // removal masks are banked by action number; this is action 1
            let mask = 0x0203_ED28 + 2 * 48 + 24 + 3 * 4;
            for (bits, left) in [(1u32, None), (2, Some(5i16))] {
                stage_outcome(&plain_hit(3));
                set_effect(1, 3, 0, 0x2000 | 9, 5);
                wr32(mask, bits);
                resolve_target();
                wr32(mask, 0);
                assert_eq!(effect_of_kind(9), left, "mask {bits}");
            }
        }

        #[test]
        fn a_command_on_the_actor_itself_remembers_its_equipment_slot() {
            let Some(_guard) = setup() else { return };
            let command = (1..700u32).find(|&i| catalog_flags(i) & 1 != 0 && catalog_attributes(i) & 0xFF == 1).expect("defense command");
            for (on_self, slot_nibble) in [(true, 2u16), (false, 0xF)] {
                stage_outcome(&Hit { result: 3, flags: 1, damage: 0, direct: 0 });
                let (actor_side, actor_unit) = if on_self { (1u8, 3u8) } else { (0, 0) };
                wr8(BATTLE_STATE + 0x27A4, actor_side);
                wr8(BATTLE_STATE + 0x27A5, actor_unit);
                set_equipment(actor_side as u32, actor_unit as u32, 2, command);
                resolve_target();
                let effect = (0..32).find(|&i| kind_flags(1, 3, i) & 0x7F == 9).expect("defense effect");
                assert_eq!((kind_flags(1, 3, effect) >> 8) & 0xF, slot_nibble, "on self {on_self}");
                // the target's stats were recalculated afterwards
                assert!(rd16(unit_addr(1, 3) + 0x3A) > 0, "maximum HP is filled in");
            }
        }

        #[test]
        fn stats_can_be_recalculated_while_the_pilot_is_disabled() {
            let Some(_guard) = setup() else { return };
            for aux_active in [false, true] {
                stage_outcome(&plain_hit(1));
                set_effect(1, 3, 0, 24, 0);
                if aux_active { set_effect(1, 3, 1, 23, 0); }
                unsafe { recalculate_unit_stats(1, 3) };
                assert_eq!(target_hp(), 500);
            }
        }

        #[test]
        fn command_hits_deal_no_damage_and_may_disable_the_pilot() {
            let Some(_guard) = setup() else { return };
            let weapon = plain_weapon();
            let record = EQUIPMENT_CATALOG + weapon * EQUIPMENT_RECORD_SIZE + 4;
            let original = rd32(record);
            for (disabling, result, expected) in [(false, 3u8, false), (true, 3, true), (true, 3 | 0x40, false)] {
                wr32(record, if disabling { original | 0x8000_0000 } else { original });
                stage_outcome(&Hit { result: result | 0xA0, flags: 1, damage: 100, direct: 200 });
                resolve_target();
                wr32(record, original);
                assert_eq!(effect_of_kind(24).is_some(), expected, "disabling {disabling} result {result:#x}");
                assert_eq!((target_hp(), queue_flags()), (500, 1 | 8 | 4));
                assert_eq!((effect_of_kind(9), rd16(unit_addr(1, 3) + 0x52)), (None, 100), "weapon-only after-effects are skipped");
            }
        }

        // ---- animation starters and the queued equipment windows ----

        unsafe extern "C" {
            #[link_name = "func_080D0AF0"]
            fn reset_battle_animation(scroll_x: i32);
            #[link_name = "func_080D0CA0"]
            fn start_equipment_use_animation(side: u8, zoid: u8, item: u16, slot: u8, variant: u8);
            #[link_name = "func_080D0D50"]
            fn start_impact_animation(side: u8, zoid: u8, item: u16, variant: u8);
            #[link_name = "func_080D0DF0"]
            fn start_no_impact_animation(side: u8, zoid: u8, item: u16, variant: u8);
            #[link_name = "func_080D0E7C"]
            fn start_stationary_no_impact_animation(side: u8, zoid: u8, item: u16, variant: u8);
            #[link_name = "func_080D0F08"]
            fn start_shield_impact_animation(side: u8, zoid: u8, item: u16, variant: u8);
            #[link_name = "func_080D0F94"]
            fn start_scene_animation(side: u8, zoid: u8, animation: u16);
            #[link_name = "func_080D0FF8"]
            fn start_sliding_impact_animation(side: u8, zoid: u8, item: u16, variant: u8);
            #[link_name = "func_080CCE24"]
            fn show_queued_equipment_name(action: u8);
            #[link_name = "func_080CCEAC"]
            fn close_queued_equipment_window(action: u8);
        }
        const ANIM_RECORDS: u32 = 0x087D_818C;
        const MOUNT_PRIORITIES: u32 = 0x087E_D68C;
        const ZOID_ANIM_SLOT: u32 = 0x0203_4056;
        const MARKER_X: u16 = 0x300;

        /// Makes every entry of the item's record play the same script, told apart by its x offset.
        fn with_marked_animation_record(item: u32, body: impl FnOnce()) {
            let record = ANIM_RECORDS + item * 0x60;
            let saved: Vec<u8> = (0..0x60).map(|i| rd8(record + i)).collect();
            let script = rd32(record);
            for entry in 0..8 {
                wr32(record + entry * 12, script);
                wr8(record + entry * 12 + 4, 0);
                wr16(record + entry * 12 + 6, MARKER_X + entry as u16);
            }
            body();
            for (i, byte) in saved.iter().enumerate() { wr8(record + i as u32, *byte); }
        }
        fn played_entry() -> u16 { rd16(ANIM_STATE + 6) - MARKER_X }
        fn played() -> (u8, u8, u8, u16, u16) {
            // presentation kind, side, zoid, sprite flags, entry
            (rd8(ANIM_STATE + 13), rd8(ANIM_STATE + 1), rd8(ANIM_STATE + 2), rd16(ANIM_STATE + 10), played_entry())
        }

        #[test]
        fn each_reaction_starter_plays_its_own_entry_of_the_items_record() {
            let Some(_guard) = setup() else { return };
            // item 101 is past the per-item x adjustments
            with_marked_animation_record(101, || {
                type Starter = unsafe extern "C" fn(u8, u8, u16, u8);
                let starters: [(Starter, u8, u16); 5] = [
                    (start_impact_animation, 1, 2),
                    (start_no_impact_animation, 2, 4),
                    (start_stationary_no_impact_animation, 3, 4),
                    (start_shield_impact_animation, 4, 6),
                    (start_sliding_impact_animation, 6, 2),
                ];
                // where tile allocation ends up when it starts from its reset value
                clear_anim_state();
                wr32(0x0203_486C, 0x180);
                unsafe { start_impact_animation(1, 7, 101, 0) };
                let allocated = rd32(0x0203_486C);
                for (location, step) in [(0u8, 0u16), (12, 0), (13, 1), (14, 0)] {
                    for (start, kind, entry) in starters {
                        clear_anim_state();
                        wr8(STORY_SETUP + 2, location);
                        wr16(ANIM_STATE + 10, 0);
                        wr32(0x0203_486C, 0x200);
                        unsafe { start(1, 7, 101, 0) };
                        assert_eq!(played(), (kind, 1, 7, 0x40, entry + step), "location {location} kind {kind}");
                        assert_eq!(rd32(0x0203_486C), allocated, "tile allocation was reset before loading");
                    }
                }
                wr8(STORY_SETUP + 2, 13);
                clear_anim_state();
                unsafe { start_scene_animation(0, 5, 101) };
                assert_eq!(played(), (5, 0, 5, 0x40, 0), "scene animations ignore the location");
                wr8(STORY_SETUP + 2, 0);
            });
        }

        #[test]
        fn reaction_starters_pass_the_resource_variant_on() {
            let Some(_guard) = setup() else { return };
            with_marked_animation_record(101, || {
                clear_anim_state();
                unsafe { start_no_impact_animation(0, 1, 101, 1) };
                assert_eq!(rd8(ANIM_STATE + 4), 1);
            });
        }

        #[test]
        fn only_the_impact_starter_readies_the_body_and_only_the_sliding_one_slides() {
            let Some(_guard) = setup() else { return };
            with_marked_animation_record(101, || {
                wr8(STORY_SETUP + 2, 0);
                for (before, state_after_sentinel) in [(0xFFu8, false), (8, true)] {
                    clear_anim_state();
                    wr8(ZOID_ANIM_SLOT, before);
                    wr8(ZOID_ANIM_SLOT + 1, 0x77);
                    wr8(SLIDE_FRAME, 0);
                    unsafe { start_impact_animation(0, 1, 101, 0) };
                    assert_eq!(rd8(ZOID_ANIM_SLOT), 8);
                    assert_eq!(rd8(ZOID_ANIM_SLOT + 1) == 0x77, state_after_sentinel, "slot before {before}");
                    assert_eq!(rd8(SLIDE_FRAME), 0);
                }
                clear_anim_state();
                wr8(ZOID_ANIM_SLOT, 0xFF);
                unsafe { start_sliding_impact_animation(0, 1, 101, 0) };
                assert_eq!((rd8(ZOID_ANIM_SLOT), rd8(SLIDE_FRAME)), (0xFF, 1));
                wr8(SLIDE_FRAME, 0);
            });
        }

        #[test]
        fn using_equipment_picks_the_mount_priority_and_the_mounted_entry() {
            let Some(_guard) = setup() else { return };
            let zoid = 1u8;
            let table = MOUNT_PRIORITIES + zoid as u32 * 3;
            let saved: Vec<u8> = (0..4).map(|i| rd8(table + i)).collect();
            for (i, value) in [2u8, 3, 0, 2].iter().enumerate() { wr8(table + i as u32, *value); }
            let weapon = (101..700u32).find(|&i| catalog_flags(i) & 1 == 0).unwrap();
            let command = (101..700u32).find(|&i| catalog_flags(i) & 1 != 0).unwrap();
            for (item, is_command) in [(weapon, false), (command, true)] {
                with_marked_animation_record(item, || {
                    for slot in 0..6u8 {
                        clear_anim_state();
                        wr8(ZOID_ANIM_SLOT, 0xFF);
                        unsafe { start_equipment_use_animation(1, zoid, item as u16, slot, 0) };
                        let priority: u16 = if slot < 3 && !is_command { [0x80, 0xC0, 0][slot as usize] } else { 0x40 };
                        let entry = if (1..=3).contains(&slot) { 1 } else { 0 };
                        assert_eq!(played(), (0, 1, zoid, priority, entry), "item {item} slot {slot}");
                        assert_eq!((rd8(ANIM_STATE + 3), rd8(ZOID_ANIM_SLOT)), (slot, slot));
                    }
                });
            }
            for (i, byte) in saved.iter().enumerate() { wr8(table + i as u32, *byte); }
        }

        #[test]
        fn resetting_the_animation_clears_scrolling_and_restarts_the_helpers() {
            let Some(_guard) = setup() else { return };
            for address in [ANIM_STATE, 0x0203_4030, 0x0203_404C, 0x0203_4054, 0x0203_4056, 0x0203_4860, SLIDE_FRAME,
                            0x0203_4862, 0x0203_4863, 0x0203_4869] {
                wr8(address, 0x55);
            }
            for word in 0..6 { wr32(0x0203_4034 + word * 4, 0x1234_5678); }
            wr32(0x0203_486C, 0);
            unsafe { reset_battle_animation(-3) };
            assert_eq!(rds32(0x0203_4034), -768);
            for word in 1..6 { assert_eq!(rd32(0x0203_4034 + word * 4), 0, "scroll word {word}"); }
            assert_eq!((rd8(ANIM_STATE), rd8(0x0203_4030), rd32(0x0203_404C), rd8(0x0203_4054)), (0, 1, 0, 0));
            assert_eq!((rd8(0x0203_4056), rd32(0x0203_486C), rd8(0x0203_4863), rd8(0x0203_4869)), (0xFF, 0x180, 0, 0));
            assert_eq!((rd8(0x0203_4860), rd8(SLIDE_FRAME)), (0, 0));
        }

        fn queued_windows_snapshot() -> Vec<u8> {
            (4..7u8).flat_map(|id| {
                let window = unsafe { get_window(id) } as u32;
                (0..0x4D0).map(move |i| rd8(window + i))
            }).chain((0..0xC80).map(|i| rd8(QUOTE_GLYPH_TILES + i))).collect()
        }
        fn prepare_queued_windows() {
            prepare_quote_window();
            for id in 4..7u8 {
                let window = unsafe { get_window(id) } as u32;
                for i in 0..0x4D0 { if i != 0x13 { wr8(window + i, 0); } }
            }
        }

        #[test]
        fn queued_equipment_names_are_shown_in_the_window_for_their_place() {
            let Some(_guard) = setup() else { return };
            let unit = unit_addr(0, 0);
            reset_unit(0, 0);
            wr32(BATTLE_STATE + 0x27A8, unit);
            for (action, script) in [0x0800_4132usize, 0x0800_4148, 0x0800_415E].into_iter().enumerate() {
                let slot = 3 - action as u8;
                wr8(SELECTION_RAM + 1 + action as u32, slot);
                let item = 5 + action as u16;
                wr16(unit + 0x52 + slot as u32 * 4, item);
                prepare_queued_windows();
                unsafe {
                    run_menu_script(script);
                    print_window_text_at(rd32(0x087E_E170 + item as u32 * 4), 0, 4 + action as u8, 0, 0);
                }
                let expected = queued_windows_snapshot();
                prepare_queued_windows();
                unsafe { show_queued_equipment_name(action as u8) };
                assert_eq!(queued_windows_snapshot(), expected, "action {action}");
            }
        }

        #[test]
        fn closing_a_queued_equipment_window_closes_that_one_only() {
            let Some(_guard) = setup() else { return };
            let open_all = || {
                prepare_queued_windows();
                for script in [0x0800_4132usize, 0x0800_4148, 0x0800_415E] { unsafe { run_menu_script(script) }; }
            };
            open_all();
            let all_open = queued_windows_snapshot();
            for (action, script) in [0x0800_4174usize, 0x0800_4177, 0x0800_417A].into_iter().enumerate() {
                open_all();
                unsafe { run_menu_script(script) };
                let expected = queued_windows_snapshot();
                assert_ne!(expected, all_open);
                open_all();
                unsafe { close_queued_equipment_window(action as u8) };
                assert_eq!(queued_windows_snapshot(), expected, "action {action}");
            }
        }

        // ---- battle scene: entry and equipment selection phases ----

        #[repr(C)]
        #[derive(Default, Clone, Copy)]
        struct Scene { phase: u16, stats: u32, group: u32, queued_ep: i16, actions: u8, help: u8, refresh: u8, portrait_pilot: u8, target_index: u8, animation_result: u8, previews: [u32; 6] }

        unsafe extern "C" {
            #[link_name = "LoadBattleScene"]
            fn load_scene(scene: *mut Scene);
            #[link_name = "OpenBattleScene"]
            fn open_scene(scene: *mut Scene);
            #[link_name = "EnterBattleScene"]
            fn enter_scene(scene: *mut Scene);
            #[link_name = "ChooseBattleSceneFirstAction"]
            fn choose_first_action(scene: *mut Scene);
            #[link_name = "SetUpBattleEquipmentSelection"]
            fn set_up_equipment_selection(scene: *mut Scene);
            #[link_name = "ShowBattleEquipmentSelection"]
            fn show_equipment_selection(scene: *mut Scene);
            #[link_name = "RunBattleEquipmentSelection"]
            fn run_equipment_selection(scene: *mut Scene);
            #[link_name = "CheckBattleEquipmentChoice"]
            fn check_equipment_choice(scene: *mut Scene);
            #[link_name = "GetBattleEquipmentRefusal"]
            fn equipment_refusal(scene: *const Scene) -> u32;
        }
        const SCENE_KIND: u32 = 0x0203_3F34;
        const SCENE_CANCELLED: u32 = 0x0203_3F35;
        const SCENE_ACTING_UNIT: u32 = 0x0203_3F38;
        const SHIELD_SPRITE: u32 = 0x0203_3F4C;
        const PORTRAIT_SPRITE: u32 = 0x0203_3F50;
        const GAME_MODE: u32 = 0x0202_1690;
        const NEW_KEYS: u32 = 0x0300_000E;
        const REPEATED_KEYS: u32 = 0x0300_6034;
        const RULE_FLAGS: u32 = 0x0202_F090;
        const SCENE_SCROLL: u32 = 0x0203_4034;

        /// A battle where `slot` of `side` is acting, with a real zoid.
        fn acting_scene(side: u32, slot: u32) -> Scene {
            unsafe { clear_sprite_pools() };
            for s in 0..2 { for u in 0..8 { reset_unit(s, u); } }
            for s in 0..2 { wr8(SIDE_COMMANDS + s, 0); }
            wr8(unit_addr(side, slot), 1);
            for u in 0..8 { wr8(unit_addr(side, u) + 0x70, 2); }
            wr8(BATTLE_STATE + 0x27A4, side as u8);
            wr8(BATTLE_STATE + 0x27A5, slot as u8);
            wr32(BATTLE_STATE + 0x27A8, unit_addr(side, slot));
            wr32(BATTLE_STATE + 0x27AC, unit_addr(side, slot) + 0x70); // its pilot
            wr32(BATTLE_STATE + 0x27B0, unit_addr(side, slot) + 0xB0); // and its auxiliary pilot
            wr32(BATTLE_STATE + 0x27AC, unit_addr(side, slot) + 0x70); // and its pilot
            wr8(SCENE_SIDE, side as u8);
            wr8(SCENE_SIDE + 1, slot as u8);
            wr32(SCENE_ACTING_UNIT, unit_addr(side, slot));
            wr32(RULE_FLAGS, 0);
            wr8(SCENE_KIND, 0);
            Scene { stats: STAT_BUFFER, ..Scene::default() }
        }

        #[test]
        fn a_support_unit_speaks_through_the_first_pilot_able_to() {
            let Some(_guard) = setup() else { return };
            // the portrait is four 8x8-tile rows in object memory
            let portrait = || (0..0x400).map(|i| rd8(0x0601_0000 + 0x3DC * 32 + i)).collect::<Vec<u8>>();
            let shown = |slot: u32, arrange: &dyn Fn()| {
                let mut scene = acting_scene(0, slot);
                arrange();
                for i in 0..0x400 { wr8(0x0601_0000 + 0x3DC * 32 + i, 0); }
                unsafe { load_scene(&mut scene) };
                portrait()
            };
            let own = |pilot: u8| shown(0, &move || wr8(unit_addr(0, 0) + 0x70, pilot));
            let (third, fourth) = (own(3), own(4));
            assert!(third != fourth);
            let speakers = |first: u32| shown(6, &move || {
                for unit in 0..7 { wr8(unit_addr(0, unit) + 0x70, 2); }
                wr8(unit_addr(0, 3) + 0x70, 3);
                wr8(unit_addr(0, 4) + 0x70, 4);
                for unit in first..5 { give_ability(0, unit, 17); }
            });
            assert!(speakers(3) == third);
            assert!(speakers(4) == fourth);
            // nobody able: the portrait comes from the record after the six active units
            let nobody = shown(6, &|| { wr8(unit_addr(0, 6) + 0x70, 4); });
            assert!(nobody == fourth);
        }

        #[test]
        fn loading_the_scene_copies_the_actor_and_chooses_the_backdrop() {
            let Some(_guard) = setup() else { return };
            // (unit flags, battle location, location shown)
            let cases = [(0u8, 3u8, 3u8), (0x40, 3, 13), (0x40, 15, 13), (0x40, 16, 16), (0xC0, 11, 11), (0xC0, 10, 13), (0x40, 11, 13), (0x80, 11, 11)];
            for (flags, location, shown) in cases {
                let side = 1;
                let mut scene = acting_scene(side, 2);
                wr8(SCENE_SIDE, 9);
                wr8(SCENE_SIDE + 1, 9);
                wr32(SCENE_ACTING_UNIT, 0);
                wr8(unit_addr(side, 2) + 0x36, flags);
                wr8(STORY_SETUP + 1, location);
                wr8(STORY_SETUP + 2, 0xEE);
                unsafe { load_scene(&mut scene) };
                assert_eq!(rd8(STORY_SETUP + 2), shown, "flags {flags:#x} location {location}");
                assert_eq!((rd8(SCENE_SIDE), rd8(SCENE_SIDE + 1), rd32(SCENE_ACTING_UNIT)), (1, 2, unit_addr(1, 2)));
            }
            wr8(STORY_SETUP + 1, 0);
            wr8(STORY_SETUP + 2, 0);
        }

        #[test]
        fn loading_the_scene_places_the_portrait_and_resets_the_scroll() {
            let Some(_guard) = setup() else { return };
            for (side, x) in [(0u32, -1i16), (1, 193)] {
                for (kind, phase, scroll) in [(0u8, 0x10u16, -256i32), (2, 0x5000, 16)] {
                    let mut scene = acting_scene(side, 0);
                    wr8(SCENE_KIND, kind);
                    unsafe { load_scene(&mut scene) };
                    let portrait = rd32(PORTRAIT_SPRITE);
                    assert_eq!((rd16(portrait + 4) as i16, rd16(portrait + 6) as i16), (x, 114), "side {side}");
                    assert_eq!((scene.phase, rds32(SCENE_SCROLL)), (phase, scroll << 8), "kind {kind}");
                }
            }
            wr8(SCENE_KIND, 0);
        }

        #[test]
        fn opening_the_scene_brings_up_the_units_active_effects() {
            let Some(_guard) = setup() else { return };
            let mut scene = acting_scene(0, 1);
            wr32(SHIELD_SPRITE, 0x1234);
            wr8(SHAKE_STATE, 0);
            wr8(WINDOW_MODE, 0);
            unsafe { open_scene(&mut scene) };
            assert_eq!((scene.phase, scene.group, rd32(SHIELD_SPRITE), rd8(SHAKE_STATE), rd8(WINDOW_MODE)), (0x20, 0, 0, 0, 0));

            for side in 0..2u32 {
                let mut scene = acting_scene(side, 1);
                set_effect(side, 1, 0, 21, 5);
                set_effect(side, 1, 1, 28, 0);
                set_effect(side, 1, 2, 9, 0);
                wr32(unit_addr(side, 1) + 0xE4 + 24, 0x4000_0000);
                wr16(unit_addr(side, 1) + 0x264, 1);
                unsafe { open_scene(&mut scene) };
                let anchors = 0x087E_B08C + 32u32;
                // both sides read the third column; side 1 mirrors it
                assert_ne!(rd16(anchors), rd16(anchors + 4));
                let x = if side == 0 { rd16(anchors + 4) as i16 } else { (0x100u16.wrapping_sub(rd16(anchors + 4))) as i16 };
                let sprite = rd32(SHIELD_SPRITE);
                assert_ne!(sprite, 0);
                assert_eq!((rd16(sprite + 4) as i16, rd16(sprite + 6) as i16), (x, rd16(anchors + 6) as i16), "side {side}");
                assert_ne!(rd8(SHAKE_STATE), 0);
                assert_ne!(rd8(WINDOW_MODE), 0);
                unsafe { reset_scanline_window() };
            }
            wr8(SHAKE_STATE, 0);
        }

        #[test]
        fn a_combined_attack_leader_gets_the_charging_particles() {
            let Some(_guard) = setup() else { return };
            let mut scene = acting_scene(0, 4);
            wr8(SIDE_COMMANDS, 47);
            unsafe { open_scene(&mut scene) };
            assert_ne!(scene.group, 0);
            let anchors = 0x087E_B08C + 32u32;
            assert_eq!((rds32(scene.group + 4), rds32(scene.group + 8), rds32(scene.group + 0x8C)),
                       (rd16(anchors + 0x10) as i16 as i32, rd16(anchors + 0x12) as i16 as i32, 1));
            wr8(SIDE_COMMANDS, 0);
        }

        #[test]
        fn after_entering_the_player_chooses_unless_the_choice_is_made_for_them() {
            let Some(_guard) = setup() else { return };
            for (side, slot, effect, phase) in [(0u32, 0u32, None, 0x100u16), (0, 5, None, 0x100), (0, 6, None, 0x500),
                                                (0, 0, Some(35u16), 0x420), (0, 0, Some(27), 0x420), (1, 0, Some(27), 0x500)] {
                let mut scene = acting_scene(side, slot);
                if let Some(kind) = effect { set_effect(side, slot, 0, kind, 0); }
                wr8(STORY_SETUP, 1);
                unsafe { choose_first_action(&mut scene) };
                assert_eq!(scene.phase, phase, "side {side} slot {slot} effect {effect:?}");
            }
            // the enemy's random values are drawn only outside link battles
            let values = BATTLE_STATE + 0xA1AC;
            for (mode, expected, left) in [(1u8, [9u8, 9, 9], 3u32), (0, [0, 1, 2], 0)] {
                let mut scene = acting_scene(1, 0);
                wr8(STORY_SETUP, mode);
                for i in 0..3 { wr8(values + i, 9); }
                script(&[0, 0x4000, 0x7FFF]);
                unsafe { choose_first_action(&mut scene) };
                assert_eq!(([rd8(values), rd8(values + 1), rd8(values + 2)], unconsumed()), (expected, left), "mode {mode}");
                script(&[]);
            }
            wr8(STORY_SETUP, 0);
        }

        #[test]
        fn a_quick_exit_scene_skips_straight_past_the_camera() {
            let Some(_guard) = setup() else { return };
            let mut scene = acting_scene(0, 0);
            wr8(SCENE_KIND, 1);
            unsafe { enter_scene(&mut scene) };
            assert_eq!((scene.phase, rd8(0x0203_4030)), (0x4000, 2));
            wr8(SCENE_KIND, 0);
        }

        #[test]
        fn abilities_decide_how_many_actions_may_be_queued() {
            let Some(_guard) = setup() else { return };
            // (abilities, auxiliary extra action, actions)
            let cases: [(&[u8], bool, u8); 7] = [(&[], false, 1), (&[], true, 1), (&[1], false, 2), (&[1], true, 3),
                                              (&[2], false, 3), (&[2], true, 3), (&[1, 2], false, 3)];
            for (abilities, auxiliary, actions) in cases {
                let mut scene = acting_scene(0, 0);
                weapon_unit(find_weapon(false));
                wr8(unit_addr(0, 0), 1);
                for (i, kind) in abilities.iter().enumerate() {
                    wr8(unit_addr(0, 0) + 0x70 + 8 + i as u32, *kind);
                    wr16(unit_addr(0, 0) + 0x70 + 0x12 + i as u32 * 2, 1);
                }
                if auxiliary { give_aux_effect(0, 0, 23, 1); }
                prepare_quote_window();
                scene.queued_ep = 7;
                wr8(SELECTION_RAM, 2);
                let window = unsafe { get_window(1) } as u32;
                wr32(window, 0xFF);
                unsafe { set_up_equipment_selection(&mut scene) };
                assert_eq!((scene.actions, scene.phase, scene.queued_ep), (actions, 0x110, 0), "{abilities:?} auxiliary {auxiliary}");
                assert_eq!((rd8(SELECTION_RAM), rd32(window)), (0, 0xEF));
            }
        }

        fn staged_selection(item: u32) -> Scene {
            let mut scene = acting_scene(0, 0);
            weapon_unit(item);
            wr8(unit_addr(0, 0), 1);
            wr8(unit_addr(0, 0) + 0x70, 2); // a pilot with quotes
            wr16(unit_addr(0, 0) + 8, 500);
            wr16(unit_addr(0, 0) + 0x3E, 600);
            wr8(SELECTION_RAM, 0);
            for i in 0..3 { wr8(SELECTION_RAM + 1 + i, 0); }
            for slot in 0..6 { wr8(choice_header(slot, 0), 1); wr8(choice_header(slot, 1), 1); }
            prepare_quote_window();
            unsafe { create_cursor_sprites() };
            wr16(NEW_KEYS, 0);
            wr16(REPEATED_KEYS, 0);
            scene.phase = 0x120;
            scene
        }
        fn choice_header(slot: u32, action: u32) -> u32 { CHOICES + slot * 0xA8C + action * 0x384 + 0xA }

        #[test]
        fn showing_the_selection_prints_the_remaining_and_maximum_ep() {
            let Some(_guard) = setup() else { return };
            let mut scene = staged_selection(find_weapon(false));
            scene.queued_ep = 20;
            unsafe { show_equipment_selection(&mut scene) };
            let shown = ep_window_snapshot();
            assert_eq!((scene.phase, scene.help), (0x120, 1));
            let reference = |remaining: i32, maximum: i32| {
                prepare_quote_window();
                unsafe {
                    run_menu_script(0x0800_407C);
                    show_action_equipment_info();
                    run_menu_script(0x0800_405D);
                    print_window_number_at(remaining, 3, 0, 10, 8, 3, 0);
                    print_window_number_at(maximum, 3, 0, 10, 8, 7, 0);
                    run_menu_script(0x0800_417D);
                }
                ep_window_snapshot()
            };
            assert!(shown == reference(480, 600), "remaining and maximum EP");
            assert!(shown != reference(500, 600));
        }
        fn ep_window_snapshot() -> Vec<u8> {
            let window = unsafe { get_window(8) } as u32;
            (0..0x4D0).map(|i| rd8(window + i)).chain((0..0xC80).map(|i| rd8(QUOTE_GLYPH_TILES + i))).collect()
        }

        #[test]
        fn accepting_an_item_goes_on_to_check_it() {
            let Some(_guard) = setup() else { return };
            let mut scene = staged_selection(find_weapon(false));
            wr16(NEW_KEYS, 1);
            for i in 0..0x18 { wr8(STAT_BUFFER + i, 0); }
            unsafe { run_equipment_selection(&mut scene) };
            assert_eq!(scene.phase, 0x130);
            assert_ne!(rd16(STAT_BUFFER + 2) as u32 | rd32(STAT_BUFFER + 4), 0, "the chosen item's stats are built");
        }

        #[test]
        fn left_and_right_move_the_equipment_cursor_and_restore_the_help_line() {
            let Some(_guard) = setup() else { return };
            let items = [find_weapon(false), find_weapon(true)];
            // (repeated key, slot highlighted afterwards)
            for (key, slot) in [(0u16, 0u8), (0x10, 1), (0x80, 1), (0x20, 2), (0x40, 2)] {
                let mut scene = staged_selection(items[0]);
                set_equipment(0, 0, 1, items[1]);
                set_equipment(0, 0, 2, items[0]);
                wr16(REPEATED_KEYS, key);
                wr16(NEW_KEYS, 1);
                scene.help = 0;
                unsafe { run_equipment_selection(&mut scene) };
                assert_eq!((rd8(SELECTION_RAM + 1), scene.help), (slot, (key != 0) as u8), "key {key:#x}");
            }
        }

        #[test]
        fn taking_an_action_back_closes_its_name_window() {
            let Some(_guard) = setup() else { return };
            let record = || {
                let window = unsafe { get_window(4) } as u32;
                (0..0x4D0).map(|i| rd8(window + i)).collect::<Vec<u8>>()
            };
            let staged = || {
                let scene = staged_selection(find_weapon(false));
                prepare_queued_windows();
                unsafe { show_queued_equipment_name(0) };
                scene
            };
            let _ = staged();
            let open = record();
            unsafe { close_queued_equipment_window(0) };
            let closed = record();
            assert!(open != closed);
            let mut scene = staged();
            wr8(SELECTION_RAM, 1);
            wr16(NEW_KEYS, 2);
            unsafe { run_equipment_selection(&mut scene) };
            assert!(record() == closed);
        }

        #[test]
        fn cancelling_the_first_action_leaves_the_scene() {
            let Some(_guard) = setup() else { return };
            for side in 0..2u32 {
                let mut scene = staged_selection(find_weapon(false));
                wr8(SCENE_SIDE, side as u8);
                wr16(NEW_KEYS, 2);
                wr8(SCENE_CANCELLED, 0);
                wr32(GAME_MODE, 10);
                unsafe { run_equipment_selection(&mut scene) };
                assert_eq!((rd8(SCENE_CANCELLED), rd32(GAME_MODE), scene.phase), (1, 9, 0x120));
            }
        }

        #[test]
        fn cancelling_a_later_action_takes_the_earlier_one_back() {
            let Some(_guard) = setup() else { return };
            let item = find_weapon(false);
            let mut scene = staged_selection(item);
            let cost = rd16(EQUIPMENT_CATALOG + item * EQUIPMENT_RECORD_SIZE + 0x10) as i16;
            wr8(SELECTION_RAM, 1);
            wr16(NEW_KEYS, 2);
            wr8(SCENE_CANCELLED, 0);
            wr32(GAME_MODE, 10);
            scene.queued_ep = 90;
            unsafe { run_equipment_selection(&mut scene) };
            assert_eq!((rd8(SELECTION_RAM), rd8(SCENE_CANCELLED), rd32(GAME_MODE)), (0, 0, 10));
            assert!(cost > 0);
            assert_eq!(scene.queued_ep, 90 - rd16(STAT_BUFFER + 0x10) as i16);
        }

        /// Runs the refusal check for the item in slot 0 after `arrange` has set up the battle.
        fn refusal_with(item: u32, arrange: impl FnOnce(&mut Scene)) -> u32 {
            let mut scene = staged_selection(item);
            for i in 0..0x18 { wr8(STAT_BUFFER + i, rd8(EQUIPMENT_CATALOG + item * EQUIPMENT_RECORD_SIZE + i)); }
            arrange(&mut scene);
            unsafe { equipment_refusal(&scene) }
        }
        fn set_stats(flags: u16, attributes: u32) {
            wr16(STAT_BUFFER + 2, flags);
            wr32(STAT_BUFFER + 4, attributes);
            wr16(STAT_BUFFER + 0x10, 10);
        }

        #[test]
        fn deck_commands_and_rules_can_forbid_a_weapon() {
            let Some(_guard) = setup() else { return };
            let item = find_weapon(false);
            // (command in force, rule bit, weapon attributes, message)
            let cases: [(u8, u32, u32, u32); 14] = [
                (0, 0, 0x10, 0), (16, 0, 0x10, 0x0800_421B), (16, 0, 0, 0), (17, 0, 0, 0x0800_4246), (17, 0, 0x10, 0),
                (23, 0, 4, 0x0800_4279), (23, 0, 8, 0x0800_4279), (23, 0, 3, 0),
                (0, 18, 0, 0x0800_4352), (0, 18, 0x10, 0), (0, 19, 0x10, 0x0800_4352), (0, 19, 0, 0),
                (0, 20, 16, 0), (0, 22, 21, 0),
            ];
            for (command, rule, attributes, message) in cases {
                for command_side in 0..2 {
                    let got = refusal_with(item, |_| {
                        set_stats(0, attributes);
                        wr8(SIDE_COMMANDS + command_side, command);
                        if rule != 0 { wr32(RULE_FLAGS, 1 << rule); }
                    });
                    assert_eq!(got, message, "command {command} rule {rule} attributes {attributes:#x}");
                }
            }
        }

        #[test]
        fn rules_can_forbid_command_items_and_built_in_slots() {
            let Some(_guard) = setup() else { return };
            let item = find_weapon(false);
            for (rule, kind, message) in [(20u32, 15u32, 0u32), (20, 16, 0x0800_4352), (20, 18, 0x0800_4352), (20, 19, 0),
                                          (22, 21, 0x0800_4352), (22, 22, 0), (18, 1, 0), (19, 0x11, 0)] {
                let got = refusal_with(item, |_| { set_stats(1, kind); wr32(RULE_FLAGS, 1 << rule); });
                assert_eq!(got, message, "rule {rule} kind {kind}");
            }
            for (slot, message) in [(3u8, 0x0800_4352u32), (4, 0)] {
                let got = refusal_with(item, |_| {
                    set_stats(0, 0);
                    wr8(SELECTION_RAM + 1, slot);
                    wr32(RULE_FLAGS, 1 << 17);
                });
                assert_eq!(got, message, "slot {slot}");
            }
        }

        #[test]
        fn a_command_item_cannot_repeat_an_effect_that_is_still_running() {
            let Some(_guard) = setup() else { return };
            let item = find_weapon(false);
            // (item attributes, effect kind flags, effect condition, message)
            let cases: [(u32, u16, u32, u32); 11] = [
                (20, 0, 0, 0), (20, 21, 0, 0x0800_42B0), (20, 28, 0, 0), (21, 28, 0, 0x0800_4306), (21, 21, 0, 0),
                (0x4000_0001, 9, 0x4000_0000, 0x0800_42D5), (0x4000_0001, 9, 0, 0), (0x4000_0001, 0, 0x4000_0000, 0),
                (1, 0x209, 0, 0x0800_4321), (1, 0x309, 0, 0), (1, 9, 0x4000_0000, 0),
            ];
            for (attributes, kind_flags, condition, message) in cases {
                let got = refusal_with(item, |_| {
                    set_stats(1, attributes);
                    wr8(SELECTION_RAM + 1, 2);
                    // the last effect slot, so the whole list is searched
                    let effect = unit_addr(0, 0) + 0xE4 + 31 * 12;
                    wr32(effect, condition);
                    wr16(effect + 4, kind_flags);
                });
                assert_eq!(got, message, "attributes {attributes:#x} effect {kind_flags:#x} {condition:#x}");
            }
        }

        #[test]
        fn an_item_needs_enough_ep_and_something_to_aim_at() {
            let Some(_guard) = setup() else { return };
            let item = find_weapon(false);
            for (ep, queued, message) in [(10i16, 0i16, 0u32), (9, 0, 0x0800_41F6), (30, 20, 0), (29, 20, 0x0800_41F6)] {
                let got = refusal_with(item, |scene| {
                    set_stats(0, 0);
                    scene.queued_ep = queued;
                    wr16(unit_addr(0, 0) + 8, ep as u16);
                });
                assert_eq!(got, message, "ep {ep} queued {queued}");
            }
            for (action, slot) in [(0u8, 0u8), (1, 3)] {
                for (targets, message) in [(0u8, 0x0800_41C3u32), (2, 0)] {
                    let got = refusal_with(item, |_| {
                        set_stats(0, 0);
                        wr8(SELECTION_RAM, action);
                        wr8(SELECTION_RAM + 1 + action as u32, slot);
                        wr8(choice_header(slot as u32, action as u32), targets);
                    });
                    assert_eq!(got, message, "action {action} slot {slot}");
                }
            }
        }

        #[test]
        fn checking_the_choice_moves_on_or_returns_to_the_list() {
            let Some(_guard) = setup() else { return };
            for (ep, phase) in [(500u16, 0x140u16), (0, 0x120)] {
                let mut scene = staged_selection(find_weapon(false));
                set_stats(0, 0);
                wr16(unit_addr(0, 0) + 8, ep);
                scene.help = 1;
                unsafe { check_equipment_choice(&mut scene) };
                assert_eq!((scene.phase, scene.help), (phase, 0));
            }
        }

        // ---- battle scene: target selection and committing the actions ----

        unsafe extern "C" {
            #[link_name = "SetUpBattleTargetSelection"]
            fn set_up_target_selection(scene: *mut Scene);
            #[link_name = "SetUpBattleTargetPreviews"]
            fn set_up_target_previews(scene: *mut Scene, side: u8);
            #[link_name = "RunBattleTargetSelection"]
            fn run_target_selection(scene: *mut Scene, side: u8);
            #[link_name = "ConfirmBattleAction"]
            fn confirm_action(scene: *mut Scene);
            #[link_name = "ResolveBattleActionPrompt"]
            fn resolve_prompt(scene: *mut Scene, offered_another: i32, result: u8, choice: u8);
            #[link_name = "CommitBattleActions"]
            fn commit_actions(scene: *mut Scene);
            #[link_name = "RollBattleSceneOutcomes"]
            fn roll_outcomes(scene: *mut Scene);
            #[link_name = "TotalBattleActionEpCost"]
            fn total_ep_cost(scene: *mut Scene);
        }
        const PREFERENCE_COUNTS: u32 = 0x0202_18E4 + 0x691C;
        const PREFERENCE_SLOTS: u32 = 0x0202_18E4 + 0x6922;

        fn queued_window_record() -> Vec<u8> {
            let window = unsafe { get_window(4) } as u32;
            (0..0x4D0).map(|i| rd8(window + i)).collect()
        }
        /// Position `choice` of the action in slot 0 hits just the unit at that position.
        fn target_preview(choice: u32, side: u32, unit: u32) -> u32 {
            CHOICES + 12 + choice * 0x94 + 4 + side * 0x48 + unit * 0xC
        }
        fn staged_targets(side: u32) -> Scene {
            let scene = staged_selection(find_weapon(false));
            for choice in 0..6 {
                for s in 0..2 {
                    for unit in 0..6 {
                        wr16(target_preview(choice, s, unit), (s == side && unit == choice) as u16);
                        wr16(target_preview(choice, s, unit) + 2, 150);
                    }
                }
            }
            for unit in 0..6 {
                wr8(unit_addr(side, unit), 1);
                wr16(unit_addr(side, unit) + 6, 200 + unit as u16);
            }
            scene
        }

        #[test]
        fn items_that_need_no_aiming_are_queued_at_once() {
            let Some(_guard) = setup() else { return };
            // (area, flags, choice stored, next phase)
            for (area, flags, choice, phase) in [(7u8, 4u16, 0u8, 0x400u16), (6, 4, 2, 0x400), (1, 4, 9, 0x200), (1, 0, 9, 0x300), (5, 1, 9, 0x300)] {
                let mut scene = staged_selection(find_weapon(false));
                wr8(SCENE_SIDE + 1, 2);
                wr8(SELECTION_RAM, 1);
                wr8(SELECTION_RAM + 4 + 1, 9);
                wr8(STAT_BUFFER + 9, area);
                wr16(STAT_BUFFER + 2, flags);
                prepare_queued_windows();
                unsafe { show_queued_equipment_name(0) };
                let open = queued_window_record();
                unsafe { set_up_target_selection(&mut scene) };
                assert_eq!((rd8(SELECTION_RAM + 4 + 1), scene.phase), (choice, phase), "area {area} flags {flags}");
                // the queued names are only put away when a chooser opens
                assert_eq!(queued_window_record() == open, phase == 0x400, "area {area}");
            }
        }

        #[test]
        fn each_side_gets_a_readout_at_every_position() {
            let Some(_guard) = setup() else { return };
            for (side, phase, positions) in [
                (1u8, 0x210u16, [(48, 72), (48, 40), (48, 8), (16, 72), (16, 40), (16, 8)]),
                (0, 0x310, [(16, 8), (16, 40), (16, 72), (48, 8), (48, 40), (48, 72)]),
            ] {
                let mut scene = staged_targets(side as u32);
                unsafe { set_up_target_previews(&mut scene, side) };
                assert_eq!(scene.phase, phase);
                for (i, (x, y)) in positions.into_iter().enumerate() {
                    let group = scene.previews[i];
                    assert_eq!((rds32(group + 4), rds32(group + 8)), (x, y), "side {side} position {i}");
                    for field in [0x8C, 0x90, 0x94, 0x98] { assert_eq!(rds32(group + field), 0); }
                }
            }
        }

        #[test]
        fn the_ally_grid_reverses_every_direction() {
            let Some(_guard) = setup() else { return };
            unsafe extern "C" {
                #[link_name = "func_080CBE8C"]
                fn move_choice(side: u8, row_delta: i32, column_delta: i32);
            }
            // (side, key, row step, column step)
            let cases: [(u8, u16, i32, i32); 8] = [
                (1, 0x20, -1, 0), (1, 0x10, 1, 0), (1, 0x40, 0, -1), (1, 0x80, 0, 1),
                (0, 0x20, 1, 0), (0, 0x10, -1, 0), (0, 0x40, 0, 1), (0, 0x80, 0, -1),
            ];
            for (side, key, row, column) in cases {
                for start in [1u8, 4] {
                    let stage = || {
                        let mut scene = staged_targets(side as u32);
                        unsafe { set_up_target_previews(&mut scene, side) };
                        wr8(SELECTION_RAM + 4, start);
                        scene
                    };
                    stage();
                    unsafe { move_choice(side, row, column) };
                    let expected = rd8(SELECTION_RAM + 4);
                    let mut scene = stage();
                    wr16(REPEATED_KEYS, key);
                    wr16(NEW_KEYS, 1);
                    unsafe { run_target_selection(&mut scene, side) };
                    assert_eq!(rd8(SELECTION_RAM + 4), expected, "side {side} key {key:#x} start {start}");
                }
            }
        }

        #[test]
        fn readouts_show_hp_and_hit_rate_where_the_choice_would_land() {
            let Some(_guard) = setup() else { return };
            // (side, rate in the table, hidden flag, hp shown, rate shown)
            for (side, rate, hidden, hp, shown) in [(1u8, 150i16, false, 202, 99), (1, 40, false, 202, 40), (1, 99, true, -1, 99), (0, 40, true, 202, 100)] {
                let mut scene = staged_targets(side as u32);
                unsafe { set_up_target_previews(&mut scene, side) };
                wr8(SELECTION_RAM + 4, 2);
                for choice in 0..6 { wr16(target_preview(choice, side as u32, 2) + 2, rate as u16); }
                if hidden { wr16(unit_addr(side as u32, 2) + 4, 0x40); }
                for group in scene.previews { wr32(group + 0x8C, 7); wr32(group + 0x90, 7); }
                // a readout already showing is left alone, one that is no longer hit is cleared
                wr32(scene.previews[5] + 0x94, 55);
                wr16(NEW_KEYS, 1);
                unsafe { run_target_selection(&mut scene, side) };
                let read = |i: usize| (rds32(scene.previews[i] + 0x94), rds32(scene.previews[i] + 0x98));
                assert_eq!(read(2), (hp, shown), "side {side} rate {rate}");
                assert_eq!((rds32(scene.previews[2] + 0x8C), rds32(scene.previews[2] + 0x90)), (0, 0));
                assert_eq!((read(5), read(0)), ((0, 0), (0, 0)));
                assert_eq!(scene.refresh, 0);

                let mut scene = staged_targets(side as u32);
                unsafe { set_up_target_previews(&mut scene, side) };
                wr8(SELECTION_RAM + 4, 2);
                wr32(scene.previews[2] + 0x98, 12);
                wr16(NEW_KEYS, 1);
                unsafe { run_target_selection(&mut scene, side) };
                assert_eq!((rds32(scene.previews[2] + 0x94), rds32(scene.previews[2] + 0x98)), (0, 12));
            }
        }

        #[test]
        fn leaving_the_target_chooser_restores_the_queued_names() {
            let Some(_guard) = setup() else { return };
            for (key, phase) in [(1u16, 0x400u16), (2, 0x110), (3, 0x400)] {
                let stage = || {
                    let scene = staged_targets(1);
                    wr8(SELECTION_RAM, 1);
                    prepare_queued_windows();
                    unsafe { show_queued_equipment_name(0); close_queued_equipment_window(0) };
                    scene
                };
                // what showing the name again by hand gives
                let _ = stage();
                let closed = queued_window_record();
                unsafe { show_queued_equipment_name(0) };
                let reopened = queued_window_record();
                assert!(closed[..16] != reopened[..16]);
                let mut scene = stage();
                unsafe { set_up_target_previews(&mut scene, 1) };
                wr16(NEW_KEYS, key);
                unsafe { run_target_selection(&mut scene, 1) };
                assert_eq!(scene.phase, phase, "key {key}");
                // the tile numbers depend on what else was printed, so compare the window header
                assert!(queued_window_record()[..16] == reopened[..16]);
            }
        }

        #[test]
        fn the_prompt_answer_queues_another_commits_or_takes_the_action_back() {
            let Some(_guard) = setup() else { return };
            // (another offered, menu result, choice, next phase, action kept)
            let cases = [
                (1, 1u8, 0u8, 0x110u16, true), (1, 1, 1, 0x410, true), (1, 1, 2, 0x110, false), (1, 2, 0, 0x110, false), (1, 2, 1, 0x110, false),
                (0, 1, 0, 0x410, true), (0, 1, 1, 0x110, false), (0, 2, 0, 0x110, false),
            ];
            for (offered, result, choice, phase, kept) in cases {
                let mut scene = staged_selection(find_weapon(false));
                set_stats(0, 0);
                scene.queued_ep = 30;
                wr8(SELECTION_RAM, 2);
                unsafe { resolve_prompt(&mut scene, offered, result, choice) };
                assert_eq!((scene.phase, rd8(SELECTION_RAM), scene.queued_ep),
                           (phase, if kept { 2 } else { 1 }, if kept { 30 } else { 20 }),
                           "offered {offered} result {result} choice {choice}");
            }
        }

        #[test]
        fn another_action_is_offered_only_after_a_ranged_weapon_with_actions_left() {
            let Some(_guard) = setup() else { return };
            // (actions allowed, flags, attributes, phase after pressing A on the first choice)
            for (allowed, flags, attributes, phase) in [(2u8, 0u16, 0u32, 0x110u16), (1, 0, 0, 0x410), (2, 1, 0, 0x410), (2, 0, 0x10, 0x410)] {
                let item = find_weapon(false);
                let mut scene = staged_selection(item);
                set_equipment(0, 0, 1, item);
                set_stats(flags, attributes);
                scene.actions = allowed;
                scene.queued_ep = 5;
                wr16(NEW_KEYS, 1);
                unsafe { confirm_action(&mut scene) };
                assert_eq!((scene.phase, rd8(SELECTION_RAM), scene.queued_ep), (phase, 1, 15), "allowed {allowed} flags {flags} attributes {attributes:#x}");
            }
        }

        #[test]
        fn committing_remembers_the_units_picks() {
            let Some(_guard) = setup() else { return };
            let mut scene = staged_selection(find_weapon(false));
            wr8(SCENE_SIDE + 1, 4);
            wr8(SELECTION_RAM, 2);
            wr8(SELECTION_RAM + 1, 5);
            wr8(SELECTION_RAM + 2, 3);
            for i in 0..18 { wr8(PREFERENCE_SLOTS + i, 0xEE); }
            unsafe { commit_actions(&mut scene) };
            assert_eq!(rd8(PREFERENCE_COUNTS + 4), 2);
            let slots: Vec<u8> = (11..16).map(|i| rd8(PREFERENCE_SLOTS + i)).collect();
            assert_eq!(slots, [0xEE, 5, 3, 0xEE, 0xEE]);
            assert_eq!(scene.phase, 0x420);
        }

        #[test]
        fn rolling_outcomes_draws_the_scenes_random_values() {
            let Some(_guard) = setup() else { return };
            let mut scene = staged_selection(find_weapon(false));
            wr8(STORY_SETUP, 0);
            let values = BATTLE_STATE + 0xA1AC;
            let mut seen = [false; 3];
            for _ in 0..20 {
                for i in 0..3 { wr8(values + i, 9); }
                unsafe { roll_outcomes(&mut scene) };
                for i in 0..3 { seen[rd8(values + i) as usize] = true; }
            }
            assert_eq!(seen, [true; 3]);
            assert_eq!(scene.phase, 0x500);
        }

        #[test]
        fn the_queued_ep_cost_is_the_sum_over_the_actions() {
            let Some(_guard) = setup() else { return };
            let items = [find_weapon(false), find_weapon(true)];
            let mut scene = staged_selection(items[0]);
            set_equipment(0, 0, 1, items[1]);
            let cost = |slot: u8| {
                unsafe { build_battle_equipment_stats(0, 0, slot as i32, 0, STAT_BUFFER as usize) };
                rd16(STAT_BUFFER + 0x10) as i16
            };
            let (first, second) = (cost(0), cost(1));
            assert!(first > 0 && second > 0);
            wr8(SELECTION_RAM + 1, 0);
            wr8(SELECTION_RAM + 2, 1);
            for (count, total) in [(0u8, 0i16), (1, first), (2, first + second)] {
                wr8(SELECTION_RAM, count);
                scene.queued_ep = 77;
                unsafe { total_ep_cost(&mut scene) };
                assert_eq!((scene.queued_ep, scene.phase), (total, 0x1000), "count {count}");
            }
        }

        // ---- battle scene: the attack and cutting to each target ----

        unsafe extern "C" {
            #[link_name = "SettleBattleSceneEffects"]
            fn settle_scene_effects();
            #[link_name = "PrepareBattleSceneAttack"]
            fn prepare_attack(scene: *mut Scene);
            #[link_name = "StartBattleSceneAttack"]
            fn start_attack(scene: *mut Scene, action: u8);
            #[link_name = "LeaveBattleSceneAttacker"]
            fn leave_attacker(scene: *mut Scene);
            #[link_name = "ShowBattleSceneTarget"]
            fn show_target(scene: *mut Scene);
            #[link_name = "SettleBattleSceneTarget"]
            fn settle_target(scene: *mut Scene);
        }
        const OUTCOMES: u32 = BATTLE_STATE + 0xA1B6;

        const TRANSITION_FLAGS: u32 = 0x0300_5F70;
        fn display_queue_flags(side: u32, unit: u32) -> u16 { rd16(BATTLE_STATE + 0x7C28 + side * 0x1218 + unit * 0x304) }

        /// Stands in for the frame updates: once `addr` holds `request`, writes `done`.
        /// Returns whether the request arrived.
        fn finish_when(addr: u32, request: u8, done: u8) -> std::thread::JoinHandle<bool> {
            std::thread::spawn(move || {
                let byte = addr as usize as *mut u8;
                let start = std::time::Instant::now();
                let mut asked = false;
                while !asked && start.elapsed().as_secs() < 2 {
                    asked = unsafe { std::ptr::read_volatile(byte) } == request;
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
                unsafe { std::ptr::write_volatile(byte, done) };
                asked
            })
        }

        #[test]
        fn settling_waits_for_a_steady_window_and_a_shake_to_finish() {
            let Some(_guard) = setup() else { return };
            unsafe { reset_scanline_window() };
            wr8(SHAKE_STATE, 0);
            unsafe { settle_scene_effects() };
            assert_eq!(rd8(WINDOW_MODE), 0, "an idle window is left alone");
            wr8(WINDOW_MODE, 1);
            unsafe { settle_scene_effects() };
            assert_eq!(rd8(WINDOW_MODE), 1, "so is one still opening");

            wr8(WINDOW_MODE, 2);
            let closer = finish_when(WINDOW_MODE, 3, 0);
            unsafe { settle_scene_effects() };
            assert_eq!(rd8(WINDOW_MODE), 0, "returns only once closed");
            assert!(closer.join().unwrap(), "a steady window is told to close");

            wr8(SHAKE_STATE, 1);
            unsafe { request_background_shake_stop() };
            let stopping = rd8(SHAKE_STATE);
            wr8(SHAKE_STATE, 1);
            let stopper = finish_when(SHAKE_STATE, stopping, 0);
            unsafe { settle_scene_effects() };
            assert_eq!(rd8(SHAKE_STATE), 0, "returns only once stopped");
            assert!(stopper.join().unwrap(), "a running shake is told to stop");
        }

        #[test]
        fn the_attack_pays_its_ep_and_combined_attacks_drain_partners() {
            let Some(_guard) = setup() else { return };
            // (item, drained units)
            for (item, drained) in [(0u32, &[][..]), (0x320, &[3u32, 5][..]), (0x321, &[0, 2][..])] {
                let item = if item == 0 { find_weapon(false) } else { item };
                let mut scene = staged_selection(item);
                wr8(SHAKE_STATE, 0);
                unsafe { reset_scanline_window() };
                wr8(SCENE_SIDE + 1, 1);
                wr32(SCENE_ACTING_UNIT, unit_addr(0, 1));
                set_equipment(0, 1, 0, item);
                for unit in 0..6 { wr16(unit_addr(0, unit) + 8, 300); }
                scene.queued_ep = 40;
                scene.group = 0;
                unsafe { prepare_attack(&mut scene) };
                for unit in 0..6u32 {
                    let expected = if drained.contains(&unit) { 0 } else if unit == 1 { 260 } else { 300 };
                    assert_eq!(rd16(unit_addr(0, unit) + 8), expected, "item {item:#x} unit {unit}");
                }
                assert_eq!(scene.phase, 0x2000);
            }
        }

        #[test]
        fn only_a_phalanx_item_ends_its_charge_with_the_volley() {
            let Some(_guard) = setup() else { return };
            let song_tiles = || (0..0x100).map(|i| rd8(0x0600_A740 + i)).collect::<Vec<u8>>();
            for (item, volley) in [(find_weapon(false), false), (0x320, true)] {
                let mut scene = staged_selection(item);
                wr8(SHAKE_STATE, 0);
                unsafe { reset_scanline_window() };
                wr8(SIDE_COMMANDS, 46);
                let mut open = acting_scene(0, 4);
                wr8(SIDE_COMMANDS, 47);
                unsafe { open_scene(&mut open) };
                assert_ne!(open.group, 0);
                scene.group = open.group;
                weapon_unit(item);
                wr8(unit_addr(0, 0), 1);
                wr8(SCENE_SIDE + 1, 0);
                wr32(SCENE_ACTING_UNIT, unit_addr(0, 0));
                wr8(SIDE_COMMANDS, 46);
                for i in 0..0x100 { wr8(0x0600_A740 + i, 0); }
                unsafe { prepare_attack(&mut scene) };
                assert_eq!(song_tiles().iter().any(|&b| b != 0), volley, "item {item:#x}");
                wr8(SIDE_COMMANDS, 0);
            }
        }

        #[test]
        fn starting_an_attack_plays_the_items_animation() {
            let Some(_guard) = setup() else { return };
            let weapon = find_weapon(false);
            let mut scene = staged_selection(weapon);
            set_equipment(0, 0, 4, weapon);
            wr8(SELECTION_RAM + 2, 4);
            // the mount type of slot 4 of the zoid's current form
            let form = unsafe { zoid_form_index(1) } as u32;
            for (mount, variant) in [(0u8, 0u8), (5, 1)] {
                wr8(unit_addr(0, 0) + 30 + form * 4, mount);
                clear_anim_state();
                wr8(ZOID_ANIM_SLOT, 0xFF);
                unsafe { start_attack(&mut scene, 1) };
                assert_eq!((rd8(ANIM_STATE + 13), rd8(ANIM_STATE + 1), rd8(ANIM_STATE + 2), rd8(ANIM_STATE + 3), rd8(ZOID_ANIM_SLOT)),
                           (0, 0, 1, 4, 4), "mount {mount}");
                let base = ANIM_RECORDS + weapon * 0x60;
                let control = rd8(base + 4) & 3;
                assert_eq!(rd8(ANIM_STATE + 4), (variant + control).min(2), "mount {mount}");
            }
            // built-in slots never use the alternate version
            clear_anim_state();
            wr8(unit_addr(0, 0) + 30 + form * 4 - 4, 5);
            unsafe { start_attack(&mut scene, 0) };
            assert_eq!(rd8(ANIM_STATE + 4), rd8(ANIM_RECORDS + weapon * 0x60 + 4) & 3);
        }
        unsafe extern "C" {
            #[link_name = "func_080E523C"]
            fn zoid_form_index(zoid: u8) -> u8;
        }

        #[test]
        fn melee_specialists_get_speed_lines_with_melee_weapons() {
            let Some(_guard) = setup() else { return };
            // (has the melee accuracy bonus, item, speed lines)
            let command = command_item();
            let attributes = EQUIPMENT_CATALOG + command * EQUIPMENT_RECORD_SIZE + 4;
            let original = rd16(attributes);
            wr16(attributes, original | WEAPON_MELEE as u16); // so only the command flag rules it out
            for (ability, item, lines) in [(false, find_weapon(true), 0u8), (true, find_weapon(true), 1),
                                           (true, find_weapon(false), 0), (true, command, 0)] {
                let mut scene = staged_selection(item);
                if ability { give_ability(0, 0, 33); }
                wr8(SPEED_LINE_FRAME, 0);
                clear_anim_state();
                unsafe { start_attack(&mut scene, 0) };
                assert_eq!(rd8(SPEED_LINE_FRAME), lines, "ability {ability} item {item:#x}");
            }
            wr16(attributes, original);
            wr8(SPEED_LINE_FRAME, 0);
        }

        #[test]
        fn the_pilot_calls_out_the_action_or_a_support_unit_reports() {
            let Some(_guard) = setup() else { return };
            wr8(STORY_SETUP + 5, 0);
            let item = find_weapon(false);
            for (kind, header) in [(0u32, 0u16), (1, 1)] {
                let mut scene = staged_selection(item);
                clear_anim_state();
                wr16(CHOICES, header);
                wr8(BATTLE_STATE + 0xA1AC, 1);
                prepare_quote_window();
                unsafe { clear_window(1); show_pilot_action_quote(0, item as u16, 2, kind, 1) };
                let expected = window_snapshot();
                prepare_quote_window();
                unsafe { clear_window(1); start_attack(&mut scene, 0) };
                assert!(window_snapshot() == expected, "quote kind {kind}");
                wr16(CHOICES, 0);
            }
            // each action has its own random value to pick the line with
            let mut scene = staged_selection(item);
            clear_anim_state();
            wr8(BATTLE_STATE + 0xA1AC, 0);
            wr8(BATTLE_STATE + 0xA1AD, 2);
            let mut lines = Vec::new();
            for index in [0, 2] {
                prepare_quote_window();
                unsafe { clear_window(1); show_pilot_action_quote(0, item as u16, 2, 0, index) };
                lines.push(window_snapshot());
            }
            assert!(lines[0] != lines[1]);
            prepare_quote_window();
            unsafe { clear_window(1); start_attack(&mut scene, 1) };
            assert!(window_snapshot() == lines[1], "the second action");

            scene = staged_selection(item);
            clear_anim_state();
            wr8(SCENE_SIDE + 1, 6);
            set_equipment(0, 6, 0, item);
            scene.portrait_pilot = 3;
            let expected = window_for_text(0x0810_8C3C);
            prepare_quote_window();
            unsafe { start_attack(&mut scene, 0) };
            assert!(window_snapshot() == expected);
        }

        #[test]
        fn a_command_item_takes_effect_on_everyone_and_ends_the_scene() {
            let Some(_guard) = setup() else { return };
            let mut scene = staged_selection(find_weapon(false));
            scene.phase = 0x2010;
            for i in 0..36 { wr8(OUTCOMES + i, 0); }
            for side in 0..2 { for unit in 0..6 { wr16(BATTLE_STATE + 0x7C28 + side * 0x1218 + unit * 0x304, 0); wr8(unit_addr(side, unit), 1); } }
            wr8(SELECTION_RAM, 2);
            wr8(OUTCOMES + 12 + 6 + 5, 1); // second action, side 1, unit 5
            wr8(OUTCOMES + 4, 1);          // first action, side 0, unit 4
            wr16(CHOICES, 1);
            wr32(GAME_MODE, 10);
            wr8(SCENE_CANCELLED, 1);
            wr8(TRANSITION_FLAGS, 0);
            unsafe { leave_attacker(&mut scene) };
            assert_eq!((rd32(GAME_MODE), rd8(SCENE_CANCELLED)), (9, 0));
            for side in 0..2 {
                for unit in 0..6 {
                    let hit = (side, unit) == (1, 5) || (side, unit) == (0, 4);
                    assert_eq!(display_queue_flags(side, unit) != 0, hit, "side {side} unit {unit}");
                }
            }
            assert_eq!((rd8(0x0300_0075), rd8(0x0300_603D)), (1, 1));
            wr16(CHOICES, 0);
        }

        #[test]
        fn a_weapon_goes_on_to_show_the_units_it_touches() {
            let Some(_guard) = setup() else { return };
            let mut scene = staged_selection(find_weapon(false));
            scene.target_index = 7;
            wr16(CHOICES, 0);
            for i in 0..36 { wr8(OUTCOMES + i, 0); }
            wr8(SELECTION_RAM, 1);
            wr8(OUTCOMES + 6 + 2, 3);
            wr32(GAME_MODE, 10);
            wr8(TRANSITION_FLAGS, 0);
            unsafe { leave_attacker(&mut scene) };
            assert_eq!((scene.phase, scene.target_index, rd32(GAME_MODE)), (0x3000, 0, 10));
            assert_eq!((rd8(TARGET_LIST), rd8(TARGET_LIST + 1), rd8(TARGET_LIST + 2)), (1, 2, 0xFF));
        }

        #[test]
        fn the_target_view_waits_for_its_effects_to_settle() {
            let Some(_guard) = setup() else { return };
            let mut scene = acting_scene(0, 0);
            unsafe { reset_scanline_window() };
            wr8(SHAKE_STATE, 0);
            wr8(WINDOW_MODE, 2);
            wr8(TRANSITION_FLAGS, 0);
            let closer = finish_when(WINDOW_MODE, 3, 0);
            unsafe { settle_target(&mut scene) };
            assert_eq!((rd8(WINDOW_MODE), scene.phase), (0, 0x3020));
            assert!(closer.join().unwrap());
        }

        #[test]
        fn each_listed_target_is_shown_and_the_list_end_leaves_the_scene() {
            let Some(_guard) = setup() else { return };
            for (side, x) in [(0u32, -1i16), (1, 193)] {
                let mut scene = acting_scene(0, 0);
                for unit in 0..6 { wr8(unit_addr(side, unit), 1); wr8(unit_addr(side, unit) + 0x70, 2); }
                wr8(TARGET_LIST + 2, side as u8);
                wr8(TARGET_LIST + 3, 4);
                scene.target_index = 1;
                wr32(SHIELD_SPRITE, 0x1234);
                wr8(SHAKE_STATE, 0);
                set_effect(side, 4, 0, 28, 0);
                unsafe { show_target(&mut scene) };
                assert_eq!((rd8(SCENE_SIDE), rd8(SCENE_SIDE + 1), rd32(SCENE_ACTING_UNIT)), (side as u8, 4, unit_addr(side, 4)));
                let portrait = rd32(PORTRAIT_SPRITE);
                assert_eq!(rd16(portrait + 4) as i16, x);
                assert_eq!((scene.phase, rd32(SHIELD_SPRITE), rds32(SCENE_SCROLL)), (0x3010, 0, 16 << 8));
                assert_ne!(rd8(SHAKE_STATE), 0);
                wr8(SHAKE_STATE, 0);
                unsafe { reset_scanline_window() };
                wr8(TRANSITION_FLAGS, 0); // the fade only advances on frame updates
                unsafe { settle_target(&mut scene) };
                assert_eq!(scene.phase, 0x3020);
            }
            let mut scene = acting_scene(0, 0);
            wr8(TARGET_LIST, 0xFF);
            scene.phase = 0x3000;
            wr32(GAME_MODE, 10);
            wr8(SCENE_CANCELLED, 1);
            unsafe { show_target(&mut scene) };
            assert_eq!((rd32(GAME_MODE), rd8(SCENE_CANCELLED), scene.phase), (9, 0, 0x3000));
        }

        // ---- battle scene: reactions, the combination scenes and the scene loop ----

        unsafe extern "C" {
            #[link_name = "StartBattleSceneReaction"]
            fn start_reaction(action: u8, outcome: u8);
            #[link_name = "FinishBattleSceneReaction"]
            fn finish_reaction(scene: *mut Scene, outcome: u8) -> i32;
            #[link_name = "RunBattleSceneReactions"]
            fn run_reactions(scene: *mut Scene);
            #[link_name = "RevealBattleSceneSubject"]
            fn reveal_subject();
            #[link_name = "StepBattleScene"]
            fn step_scene(scene: *mut Scene);
            #[link_name = "func_080CD6D8"]
            fn run_battle_scene();
            #[link_name = "func_080D0D50"]
            fn impact_animation(side: u8, zoid: u8, item: u16, variant: u8);
            #[link_name = "func_080D0DF0"]
            fn no_impact_animation(side: u8, zoid: u8, item: u16, variant: u8);
            #[link_name = "func_080D0E7C"]
            fn stationary_animation(side: u8, zoid: u8, item: u16, variant: u8);
            #[link_name = "func_080D0F08"]
            fn shield_animation(side: u8, zoid: u8, item: u16, variant: u8);
            #[link_name = "func_080D0FF8"]
            fn sliding_animation(side: u8, zoid: u8, item: u16, variant: u8);
            #[link_name = "func_080D0F94"]
            fn scene_item_animation(side: u8, zoid: u8, item: u16);
        }
        const CAMERA_STATE: u32 = 0x0203_4030;
        const BLEND_SHADOWS: u32 = 0x0300_004E;

        fn animation_snapshot() -> Vec<u8> { (1..0x18).map(|i| rd8(ANIM_STATE + i)).collect() }
        fn reset_animation_state() {
            unsafe { clear_sprite_pools() };
            for i in 0..0x60 { wr8(ANIM_STATE + i, 0); }
        }

        /// Side 0 unit 0 attacks side 1 unit 3, which the scene is showing.
        fn stage_reaction(actions: u8, outcomes: &[u8]) -> Scene {
            let mut scene = acting_scene(0, 0);
            stage_outcome(&plain_hit(0));
            wr8(SELECTION, actions);
            for action in 0..3u32 {
                wr8(SELECTION + 1 + action, 2);
                wr8(SELECTION + 4 + action, 3);
                let outcome = outcomes.get(action as usize).copied().unwrap_or(0);
                wr8(SELECTION + 7 + action * 12 + 6 + 3, outcome);
                let preview = choice_addr(2, action, 3) + 4 + 0x48 + 3 * 0xC;
                wr16(preview + 4, 10);
                wr16(preview + 8, 10);
            }
            wr32(BATTLE_STATE + 0x27A8, unit_addr(0, 0));
            wr8(SCENE_SIDE, 1);
            wr8(SCENE_SIDE + 1, 3);
            wr32(SCENE_ACTING_UNIT, unit_addr(1, 3));
            wr8(unit_addr(1, 3) + 0x70, 2);
            wr8(STORY_SETUP + 5, 0);
            wr32(SHIELD_SPRITE, 0);
            for i in 0..3 { wr16(BLEND_SHADOWS + i * 2, 0); }
            reset_animation_state();
            prepare_quote_window();
            scene.stats = STAT_BUFFER;
            scene
        }

        #[test]
        fn the_reaction_animation_matches_the_outcome_and_the_targets_effects() {
            let Some(_guard) = setup() else { return };
            type Starter = unsafe extern "C" fn(u8, u8, u16, u8);
            // (outcome, effect on the target, piercing, animation)
            let cases: [(u8, u16, u16, Starter); 9] = [
                (1, 0, 0, no_impact_animation), (2, 25, 0, stationary_animation), (8, 21, 0, no_impact_animation),
                (5, 21, 0, sliding_animation), (3, 0, 0, impact_animation), (3, 21, 0, shield_animation),
                (3, 21, 0x100, impact_animation), (4, 25, 0, impact_animation), (6, 21, 0, shield_animation),
            ];
            for (outcome, effect, piercing, starter) in cases {
                stage_reaction(2, &[0, outcome]);
                if effect != 0 { set_effect(1, 3, 0, effect, 100); }
                wr16(action_addr(2, 1), piercing);
                let zoid = rd8(unit_addr(1, 3));
                let item = rd16(unit_addr(0, 0) + 0x52 + 2 * 4);
                reset_animation_state();
                unsafe { starter(1, zoid, item, 0) };
                let expected = animation_snapshot();
                reset_animation_state();
                unsafe { start_reaction(1, outcome) };
                assert_eq!(animation_snapshot(), expected, "outcome {outcome} effect {effect} pierce {piercing:#x}");
                assert_ne!(queue_flags(), 0, "the action is applied");
            }
        }

        #[test]
        fn the_reaction_uses_the_attackers_mount_for_the_animation_version() {
            let Some(_guard) = setup() else { return };
            stage_reaction(1, &[3]);
            let item = plain_weapon();
            set_equipment(0, 0, 4, item);
            wr8(SELECTION + 1, 4);
            wr8(unit_addr(0, 0), 1);
            let form = unsafe { zoid_form_index(1) } as u32;
            let control = rd8(ANIM_RECORDS + item * 0x60 + 2 * 12 + 4) & 3;
            for mount in [0u8, 5] {
                wr8(unit_addr(0, 0) + 30 + form * 4, mount);
                reset_animation_state();
                unsafe { start_reaction(0, 3) };
                assert_eq!(rd8(ANIM_STATE + 4), ((mount == 5) as u8 + control).min(2), "mount {mount}");
            }
        }

        #[test]
        fn a_blended_portrait_is_faded_out_before_the_reaction() {
            let Some(_guard) = setup() else { return };
            for (blend, eva, evb, faded) in [(0xD95u16, 16u16, 16u16, true), (0xD94, 16, 16, false),
                                             (0xD95, 15, 16, false), (0xD95, 16, 15, false)] {
                stage_reaction(1, &[3]);
                let portrait = SCRATCH_SPRITE;
                wr32(PORTRAIT_SPRITE, portrait);
                wr32(portrait, 0x0000_0401);
                wr16(BLEND_SHADOWS, blend);
                wr16(BLEND_SHADOWS + 2, eva);
                wr16(BLEND_SHADOWS + 4, evb);
                unsafe { start_reaction(0, 3) };
                // the animation that follows sets its own blend control
                let after = (rd16(BLEND_SHADOWS + 4), rd32(portrait));
                assert_eq!(after, if faded { (0, 1) } else { (evb, 0x401) }, "{blend:#x} {eva} {evb}");
            }
        }
        const SCRATCH_SPRITE: u32 = 0x0203_FF00;

        #[test]
        fn the_pilot_comments_and_a_destroyed_or_skipped_reaction_ends_the_list() {
            let Some(_guard) = setup() else { return };
            // (outcome, hp, result in, quote kind, line, goes on, result out)
            for (outcome, hp, result, kind, line, more, after) in [
                (1u8, 100u16, 1u8, 3u32, 0i32, true, 1u8), (2 | 8, 100, 1, 3, 1, true, 1), (5, 0, 1, 3, 0, true, 1),
                (3 | 0x10, 100, 1, 2, 2, true, 1), (3, 100, 2, 2, 0, false, 2), (4, 0, 1, 4, 0, false, 3),
                (3, 0, 2, 4, 0, false, 2),
            ] {
                let mut scene = stage_reaction(1, &[outcome]);
                wr16(unit_addr(1, 3) + 6, hp);
                scene.animation_result = result;
                prepare_quote_window();
                unsafe { clear_window(1); show_pilot_action_quote(1, 0, 2, kind, line) };
                let expected = window_snapshot();
                prepare_quote_window();
                let goes_on = unsafe { clear_window(1); finish_reaction(&mut scene, outcome) };
                assert!(window_snapshot() == expected, "quote for outcome {outcome} hp {hp}");
                assert_eq!((goes_on != 0, scene.animation_result), (more, after), "outcome {outcome} hp {hp} result {result}");
            }
        }

        #[test]
        fn a_shield_that_ran_out_is_removed_after_the_reaction() {
            let Some(_guard) = setup() else { return };
            // (shield still active, hp, removed)
            for (active, hp, removed) in [(true, 100u16, false), (false, 100, true), (false, 0, false)] {
                let mut scene = stage_reaction(1, &[3]);
                set_effect(1, 3, 0, 21, 100);
                unsafe { reveal_subject() };
                let sprite = rd32(SHIELD_SPRITE);
                assert_ne!(sprite, 0);
                let before = rd32(sprite);
                if !active { set_effect(1, 3, 0, 0, 0); }
                wr16(unit_addr(1, 3) + 6, hp);
                scene.animation_result = 1;
                prepare_quote_window();
                unsafe { finish_reaction(&mut scene, 3) };
                assert_eq!(rd32(SHIELD_SPRITE) == 0, removed, "active {active} hp {hp}");
                assert_eq!(rd32(sprite) != before, removed, "active {active} hp {hp}");
            }
        }

        /// Plays the part of the frame updates: ends every animation that starts
        /// with `status`, after clearing any screen transition. Returns how many.
        fn drive_animations(status: u8) -> (std::sync::Arc<std::sync::atomic::AtomicBool>, std::thread::JoinHandle<u32>) {
            use std::sync::atomic::{AtomicBool, Ordering};
            let stop = std::sync::Arc::new(AtomicBool::new(false));
            let seen = stop.clone();
            let handle = std::thread::spawn(move || {
                let byte = ANIM_STATE as usize as *mut u8;
                let mut count = 0;
                let start = std::time::Instant::now();
                let camera = CAMERA_STATE as usize as *mut u8;
                while !seen.load(Ordering::SeqCst) && start.elapsed().as_secs() < 5 {
                    if unsafe { std::ptr::read_volatile(camera) } > 1 {
                        unsafe { std::ptr::write_volatile(camera, 0) };
                    }
                    if unsafe { std::ptr::read_volatile(byte) } == 1 {
                        std::thread::sleep(std::time::Duration::from_millis(20));
                        unsafe { std::ptr::write_volatile(TRANSITION_FLAGS as usize as *mut u8, 0) };
                        std::thread::sleep(std::time::Duration::from_millis(20));
                        unsafe { std::ptr::write_volatile(byte, status) };
                        count += 1;
                    }
                }
                count
            });
            (stop, handle)
        }
        fn stop_driving(driver: (std::sync::Arc<std::sync::atomic::AtomicBool>, std::thread::JoinHandle<u32>)) -> u32 {
            driver.0.store(true, std::sync::atomic::Ordering::SeqCst);
            driver.1.join().unwrap()
        }

        #[test]
        fn reactions_play_in_order_and_unshown_actions_still_apply() {
            let Some(_guard) = setup() else { return };
            // (outcomes, hp, animation ends as, animations shown, hp left, result)
            for (outcomes, hp, ends, shown, left, result) in [
                ([3u8, 3, 3], 500u16, 0u8, 3u32, 470u16, 1u8),
                ([3, 0, 3], 500, 0, 2, 480, 1),
                ([3, 3, 3], 500, 3, 1, 470, 2),
                ([3, 3, 3], 15, 0, 2, 0, 3),
            ] {
                let mut scene = stage_reaction(3, &outcomes);
                wr16(unit_addr(1, 3) + 6, hp);
                let driver = drive_animations(ends);
                unsafe { run_reactions(&mut scene) };
                assert_eq!(stop_driving(driver), shown, "outcomes {outcomes:?} hp {hp}");
                assert_eq!((target_hp(), scene.animation_result, scene.phase), (left, result, 0x3030), "outcomes {outcomes:?} hp {hp}");
            }
        }

        #[test]
        fn the_target_is_held_then_faded_out_before_the_next_one() {
            let Some(_guard) = setup() else { return };
            let mut scene = acting_scene(0, 0);
            scene.phase = 0x3030;
            wr8(TRANSITION_FLAGS, 0);
            unsafe { step_scene(&mut scene) };
            assert_eq!(scene.phase, 0x3040);
            assert_ne!(rd8(TRANSITION_FLAGS), 0, "fading out");
            scene.target_index = 2;
            wr8(0x0300_0075, 0);
            wr8(TRANSITION_FLAGS, 0);
            unsafe { step_scene(&mut scene) };
            assert_eq!((scene.phase, scene.target_index, rd8(0x0300_0075)), (0x3000, 3, 1));
        }

        #[test]
        fn the_attack_loop_records_how_the_last_animation_ended() {
            let Some(_guard) = setup() else { return };
            // (animation ends as, animations shown, result)
            for (ends, shown, result) in [(0u8, 2u32, 1u8), (3, 1, 2)] {
                let mut scene = staged_selection(find_weapon(false));
                wr8(SELECTION_RAM, 2);
                reset_animation_state();
                wr8(CAMERA_STATE, 0);
                let driver = drive_animations(ends);
                unsafe { run_attacks(&mut scene) };
                assert_eq!(stop_driving(driver), shown);
                assert_eq!((scene.animation_result, scene.phase), (result, 0x2010));
            }
            // B while added equipment folds away skips the remaining actions
            let weapon = find_weapon(false);
            let mut scene = staged_selection(weapon);
            set_equipment(0, 0, 4, weapon);
            wr8(SELECTION_RAM, 2);
            wr8(SELECTION_RAM + 1, 4);
            let folding = (1..150u8).find(|&zoid| unsafe {
                clear_sprite_pools();
                start_zoid_equipment_animation(zoid, 9);
                equipment_animation_ready() == 0
            }).expect("a zoid whose slot 4 equipment folds away");
            wr8(unit_addr(0, 0), folding);
            reset_animation_state();
            wr8(CAMERA_STATE, 0);
            wr16(0x0300_000C, 2);
            let driver = drive_animations(0);
            unsafe { run_attacks(&mut scene) };
            assert_eq!(stop_driving(driver), 1);
            assert_eq!(scene.animation_result, 2);
            wr16(0x0300_000C, 0);
        }
        unsafe extern "C" {
            #[link_name = "RunBattleSceneAttacks"]
            fn run_attacks(scene: *mut Scene);
        }

        #[test]
        fn the_scene_loop_steps_each_kind_of_phase() {
            let Some(_guard) = setup() else { return };
            let mut scene = staged_selection(find_weapon(false));
            for (phase, next) in [(0xFF00u16, 0xFF10u16), (0xFF10, 0xFF10), (0x500, 0x1000), (0x1234, 0x1234)] {
                scene.phase = phase;
                unsafe { step_scene(&mut scene) };
                assert_eq!(scene.phase, next, "phase {phase:#x}");
            }
        }

        #[test]
        fn the_combination_scenes_play_their_animation_and_return_to_battle() {
            let Some(_guard) = setup() else { return };
            for (phase, item) in [(0x4000u16, 0x320u16), (0x5000, 0x321)] {
                let mut scene = acting_scene(0, 1);
                wr8(STORY_SETUP + 5, 0);
                wr8(SHAKE_STATE, 0);
                unsafe { reset_scanline_window() };
                wr8(CAMERA_STATE, 0);
                reset_animation_state();
                unsafe { scene_item_animation(0, 1, item) };
                let expected_animation = animation_snapshot();
                prepare_quote_window();
                unsafe { clear_window(1) };
                if phase == 0x4000 {
                    unsafe { show_pilot_action_quote(0, item, 2, 1, 0) };
                } else {
                    unsafe { print_window_text(0x0810_8C60, 0, 1) };
                }
                let expected_window = window_snapshot();

                reset_animation_state();
                prepare_quote_window();
                unsafe { clear_window(1) };
                wr32(GAME_MODE, 10);
                wr8(SCENE_CANCELLED, 1);
                wr8(TRANSITION_FLAGS, 0);
                scene.phase = phase;
                let driver = drive_animations(0);
                unsafe { step_scene(&mut scene) };
                assert_eq!(stop_driving(driver), 1);
                assert_eq!(animation_snapshot(), expected_animation, "phase {phase:#x}");
                assert!(window_snapshot() == expected_window, "phase {phase:#x}");
                assert_eq!((rd32(GAME_MODE), rd8(SCENE_CANCELLED)), (9, 0));
                assert_ne!(rd8(TRANSITION_FLAGS), 0, "fading out");
            }
        }

        #[test]
        fn the_scene_runs_from_loading_until_the_mode_changes() {
            let Some(_guard) = setup() else { return };
            // a blank scene just waits to be told to leave
            let _scene = acting_scene(0, 1);
            wr8(0x0203_0664, 1);
            wr32(GAME_MODE, 10);
            wr8(TRANSITION_FLAGS, 0);
            wr32(0x0300_0054 + 4, 77);
            wr32(0x0300_0054 + 20, 77);
            let leave = finish_when(GAME_MODE, 10, 9);
            unsafe { run_battle_scene() };
            assert!(leave.join().unwrap());
            assert_eq!((rd16(0x0300_004C), rd16(0x0400_0008), rd32(0x0300_0058), rd32(0x0300_0068)), (0x1D40, 0x4086, 0, 0));

            // an ordinary one loads the unit and plays through to the end
            let _scene = acting_scene(0, 1);
            wr8(0x0203_0664, 0);
            wr8(SCENE_KIND, 2);
            wr32(GAME_MODE, 10);
            wr8(TRANSITION_FLAGS, 0);
            reset_animation_state();
            prepare_quote_window();
            let driver = drive_animations(0);
            let settle = std::thread::spawn(|| {
                // the last fade out has to finish for the scene to return
                let start = std::time::Instant::now();
                while start.elapsed().as_secs() < 5 && rd32(GAME_MODE) != 9 {}
                std::thread::sleep(std::time::Duration::from_millis(30));
                wr8(TRANSITION_FLAGS, 0);
            });
            unsafe { run_battle_scene() };
            settle.join().unwrap();
            assert_eq!(stop_driving(driver), 1);
            assert_eq!(rd32(GAME_MODE), 9);
            wr8(SCENE_KIND, 0);
        }

        // ---- battle effect callbacks, compared against the original ROM code ----

        unsafe extern "C" {
            #[link_name = "native_lookup_rom_func"]
            fn lookup_rom_func(address: u32) -> *const std::ffi::c_void;
            #[link_name = "func_080D2328"]
            fn reset_animation_allocation();
            #[link_name = "func_08095154"]
            fn update_sprite_groups();
            #[link_name = "func_08095098"]
            fn create_sprite_group(flags: i32, init: u32, update: u32) -> u32;
            #[link_name = "func_080946A0"]
            fn update_sprites_and_build_oam();
            #[link_name = "func_08094578"]
            fn sort_active_sprites();
            #[link_name = "func_08092E84"]
            fn play_song_for_rom(song: u32);
            #[link_name = "func_080ECD24"]
            fn bios_arctan2(x: i16, y: i16) -> i16;
            #[link_name = "func_080ECD3C"]
            fn bios_sqrt(value: u32) -> u32;
            #[link_name = "func_080ECD5C"]
            fn call_function_r0(fn_addr: usize) -> i32;
            fn native_test_reset_song_log();
            fn native_test_last_song() -> i32;
            fn native_test_song_count() -> u32;
        }

        unsafe extern "C" {
            #[link_name = "func_08092E74"]
            fn audio_play_or_continue(song: i32);
            #[link_name = "func_08092E94"]
            fn audio_start_player(player: i32, song: i32);
            #[link_name = "func_08092EA0"]
            fn audio_stop_song(song: i32);
            #[link_name = "func_08092EB0"]
            fn audio_song_player_stopped(song: i32) -> i32;
            #[link_name = "func_08092EE4"]
            fn audio_music_player_stopped(player: i32) -> i32;
            #[link_name = "func_08092F0C"]
            fn audio_set_volume(song: i32, volume: i32);
            #[link_name = "func_08092F3C"]
            fn audio_fade_out(song: i32, duration: i32);
            #[link_name = "func_08092F7C"]
            fn audio_play_and_wait(song: i32);
            #[link_name = "func_080ECD34"]
            fn bios_lz77_to_vram(source: usize, destination: usize);
            #[link_name = "func_080ECD28"]
            fn bios_cpu_fast_set(source: usize, destination: usize, control: u32);
            #[link_name = "func_080ECD2C"]
            fn bios_cpu_set(source: usize, destination: usize, control: u32);
            #[link_name = "func_080ECD30"]
            fn bios_div(numerator: i32, denominator: i32) -> i32;
            #[link_name = "func_080ECD38"]
            fn bios_lz77_to_wram(source: usize, destination: usize);
        }
        struct RomHost;
        impl crate::thumb::Host for RomHost {
            fn call(&mut self, address: u32, args: [u32; 4]) -> Option<u32> {
                match address {
                    0x0809_2E84 => unsafe { play_song_for_rom(args[0]) },
                    // the sound engine is not compared here: both sides use the host's
                    0x0809_2E74 => unsafe { audio_play_or_continue(args[0] as i32) },
                    0x0809_2E94 => unsafe { audio_start_player(args[0] as i32, args[1] as i32) },
                    0x0809_2EA0 => unsafe { audio_stop_song(args[0] as i32) },
                    0x0809_2EB0 => return Some(unsafe { audio_song_player_stopped(args[0] as i32) } as u32),
                    0x0809_2EE4 => return Some(unsafe { audio_music_player_stopped(args[0] as i32) } as u32),
                    0x0809_2F0C => unsafe { audio_set_volume(args[0] as i32, args[1] as i32) },
                    0x0809_2F3C => unsafe { audio_fade_out(args[0] as i32, args[1] as i32) },
                    0x0809_2F7C => unsafe { audio_play_and_wait(args[0] as i32) },
                    0x0809_46A0 => unsafe { update_sprites_and_build_oam() },
                    0x0809_4578 => unsafe { sort_active_sprites() },
                    // BIOS maths is a software interrupt: both sides use the host's.
                    0x080E_CD24 => return Some(unsafe { bios_arctan2(args[0] as i16, args[1] as i16) } as u32),
                    0x080E_CD3C => return Some(unsafe { bios_sqrt(args[0]) }),
                    0x080E_CD28 => unsafe { bios_cpu_fast_set(args[0] as usize, args[1] as usize, args[2]) },
                    0x080E_CD2C => unsafe { bios_cpu_set(args[0] as usize, args[1] as usize, args[2]) },
                    0x080E_CD30 => return Some(unsafe { bios_div(args[0] as i32, args[1] as i32) } as u32),
                    0x080E_CD34 => unsafe { bios_lz77_to_vram(args[0] as usize, args[1] as usize) },
                    0x080E_CD38 => unsafe { bios_lz77_to_wram(args[0] as usize, args[1] as usize) },
                    // a wait for the next update: play one
                    0x080E_D17C => rom_update(),
                    _ => return None,
                }
                Some(0)
            }
            fn call_pointer(&mut self, target: u32, _args: [u32; 4]) -> u32 {
                unsafe { call_function_r0(target as usize) as u32 }
            }
        }

        fn run_rom(address: u32, args: &[u32]) -> u32 {
            crate::thumb::Cpu::call(address, args, &mut RomHost)
        }

        /// Everything a callback can change, except the interpreter's stack.
        const COMPARED_MEMORY: [(u32, usize); 6] = [
            (0x0200_0000, 0x40000), (0x0300_0000, 0x7000), (0x0400_0000, 0x400),
            (0x0500_0000, 0x400), (0x0600_0000, 0x18000), (0x0700_0000, 0x400),
        ];
        fn capture_memory() -> Vec<u8> {
            let mut image = Vec::new();
            for (base, size) in COMPARED_MEMORY {
                image.extend_from_slice(unsafe { std::slice::from_raw_parts(base as usize as *const u8, size) });
            }
            image
        }
        fn restore_memory(image: &[u8]) {
            let mut at = 0;
            for (base, size) in COMPARED_MEMORY {
                unsafe { std::ptr::copy_nonoverlapping(image[at..].as_ptr(), base as usize as *mut u8, size) };
                at += size;
            }
        }
        /// The differing stretches of two memory images, merged when close together.
        fn difference_ranges(a: &[u8], b: &[u8]) -> String {
            let mut ranges: Vec<(u32, u32)> = Vec::new();
            let mut at = 0;
            for (base, size) in COMPARED_MEMORY {
                for i in 0..size {
                    if a[at + i] != b[at + i] {
                        let address = base + i as u32;
                        match ranges.last_mut() {
                            Some(last) if address - last.1 < 16 => last.1 = address,
                            _ => ranges.push((address, address)),
                        }
                    }
                }
                at += size;
            }
            let shown: Vec<String> = ranges.iter().take(12).map(|(from, to)| format!("{from:#x}..{to:#x}")).collect();
            format!("{} stretches: {}", ranges.len(), shown.join(" "))
        }

        fn first_difference(a: &[u8], b: &[u8]) -> Option<String> {
            if a == b {
                return None;
            }
            let mut at = 0;
            for (base, size) in COMPARED_MEMORY {
                if let Some(i) = (0..size).find(|&i| a[at + i] != b[at + i]) {
                    let count = (0..size).filter(|&i| a[at + i] != b[at + i]).count();
                    return Some(format!("{:#010x}: C {:#04x}, ROM {:#04x} ({count} bytes in this region)", base + i as u32, a[at + i], b[at + i]));
                }
                at += size;
            }
            None
        }

        /// Runs `c` and `rom` from their own memory images with the same random numbers.
        fn lockstep(images: &mut [Vec<u8>; 2], seed: u32, c: &dyn Fn(), rom: &dyn Fn()) -> Option<String> {
            let rolls: Vec<i32> = (0..64u32).map(|i| ((seed.wrapping_mul(2654435761).wrapping_add(i * 40503) >> 7) & 0x7FFF) as i32).collect();
            let mut songs = [(0, 0); 2];
            for (side, step) in [c, rom].into_iter().enumerate() {
                restore_memory(&images[side]);
                script(&rolls);
                unsafe { native_test_reset_song_log() };
                step();
                songs[side] = unsafe { (native_test_song_count(), native_test_last_song()) };
                images[side] = capture_memory();
            }
            script(&[]);
            if songs[0] != songs[1] {
                return Some(format!("sounds (count, last): C {:?}, ROM {:?}", songs[0], songs[1]));
            }
            first_difference(&images[0], &images[1])
        }

        /// The animation header that pairs `kind` with its sprites and sounds. Kinds the
        /// script runner substitutes (the alternate projectile flash) borrow a neighbour's.
        fn effect_header(kind: u32) -> i32 {
            (0..=kind).rev()
                .find_map(|k| (0..370u32).find(|&h| rd16(0x087D_2338 + h * 28) as u32 == k && rd16(0x087D_2338 + h * 28 + 2) != 0xFFFF))
                .expect("an animation header") as i32
        }

        fn stage_effect_group(kind: u32, side: u32, variation: u32) -> u32 {
            unsafe { clear_sprite_pools() };
            for i in 0..0x80 { wr8(ANIM_STATE + i, 0); }
            wr8(ANIM_STATE + 1, side as u8);
            wr8(ANIM_STATE + 2, 1);
            for slot in 0..8u32 {
                wr16(0x0203_4874 + slot * 4, slot as u16 + 1);
                wr16(0x0203_4894 + slot * 4, (0x100 + slot * 0x20) as u16);
                wr16(0x0203_48B4 + slot * 4, slot as u16);
                wr16(0x0203_48D4 + slot * 2, 100 + slot as u16);
            }
            unsafe {
                reset_animation_allocation();
                load_battle_animation_resources(effect_header(kind));
            }
            wr32(0x0203_4034, [0u32, 0x1234, 0xFFFF_E000][variation as usize % 3]);
            wr32(0x0300_0054, 0);
            wr32(0x0300_0058, [0u32, 0x0800, 0xFFFF_F700][variation as usize % 3]);
            wr32(SHIELD_SPRITE, 0);
            wr32(0x0300_0064, 0);
            wr32(0x0300_0068, 0);
            wr32(0x0203_4034, 0);
            wr32(0x0300_0058, 0);
            wr32(0x0203_3F50, 0x0203_FF80); // the sprite the column effects make see through
            for i in 0..0x30 { wr8(0x0203_FF80 + i, 0); }
            let group = unsafe { create_sprite_group(if side == 0 { 0 } else { 2 }, 0, 0) };
            assert_ne!(group, 0);
            wr32(group + 4, 60 + variation * 37);
            wr32(group + 8, 70 + variation * 11);
            group
        }

        /// Splits a long comparison over child processes, each with its own GBA memory,
        /// by running the calling test again with a shard number. Returns the shard to
        /// work on in a child, or the children's `SHARD:` lines in the parent.
        fn shard_across_processes(shards: u32) -> Result<u32, Vec<String>> {
            if let Ok(shard) = std::env::var("ZOIDS_TEST_SHARD") {
                return Ok(shard.parse().unwrap());
            }
            let name = std::thread::current().name().expect("a test thread").to_string();
            let children: Vec<_> = (0..shards)
                .map(|shard| {
                    std::process::Command::new(std::env::current_exe().unwrap())
                        .args([name.as_str(), "--exact", "--nocapture"])
                        .env("ZOIDS_TEST_SHARD", shard.to_string())
                        .stdout(std::process::Stdio::piped())
                        .stderr(std::process::Stdio::piped())
                        .spawn()
                        .expect("start a test shard")
                })
                .collect();
            let mut lines = Vec::new();
            for (shard, child) in children.into_iter().enumerate() {
                let output = child.wait_with_output().unwrap();
                let text = String::from_utf8_lossy(&output.stdout);
                assert!(output.status.success(), "shard {shard} failed:\n{text}{}", String::from_utf8_lossy(&output.stderr));
                let line = text.lines().find_map(|l| l.split_once("SHARD:")).expect("a result from the shard").1;
                lines.push(line.to_string());
            }
            Err(lines)
        }

        #[test]
        fn ported_effect_callbacks_behave_like_the_rom() {
            const SHARDS: u32 = 8;
            // only to skip when there is no ROM; the children do the work
            if setup().is_none() {
                return;
            }
            let shard = match shard_across_processes(SHARDS) {
                Ok(shard) => shard,
                Err(results) => {
                    let mut compared = std::collections::BTreeSet::new();
                    let mut frames = 0;
                    for result in results {
                        let mut numbers = result.split(',').filter_map(|n| n.parse::<u32>().ok());
                        frames += numbers.next().expect("a frame count");
                        compared.extend(numbers);
                    }
                    assert_eq!(compared.len(), 226, "functions compared");
                    assert!(frames > 2000, "only {frames} frames compared");
                    return;
                }
            };
            let Some(_guard) = setup() else { return };
            const TABLE: u32 = 0x087A_2D1C;
            let callback = |address: u32| -> Option<unsafe extern "C" fn(u64)> {
                let found = unsafe { lookup_rom_func(address & !1) };
                (!found.is_null()).then(|| unsafe { std::mem::transmute(found) })
            };
            let mut compared = std::collections::BTreeSet::new();
            let mut failures = Vec::new();
            let mut frames = 0;
            for kind in (shard..137u32).step_by(SHARDS as usize) {
                let init = rd32(TABLE + kind * 8);
                let update = rd32(TABLE + kind * 8 + 4);
                let (c_init, c_update) = (callback(init), callback(update));
                if c_init.is_none() && c_update.is_none() {
                    continue;
                }
                // some effects pick their path from the group's sprite flags
                for (side, variation, flags) in [(0u32, 0u32, 0u32), (1, 1, 1), (0, 2, 0x80), (1, 0, 0), (0, 0, 1)] {
                    let group = stage_effect_group(kind, side, variation);
                    wr32(group + 0xA8, flags);
                    let start = capture_memory();
                    let mut images = [start.clone(), start];
                    let rom_init = || { if init != 0 { run_rom(init, &[group]); } };
                    let difference = lockstep(&mut images, kind + 1, &|| match c_init {
                        Some(f) => unsafe { f(group as u64) },
                        None => rom_init(),
                    }, &rom_init);
                    if let Some(d) = difference {
                        failures.push(format!("kind {kind} init {init:#x} side {side}: {d}"));
                        break;
                    }
                    if c_init.is_some() { compared.insert(init); }
                    let Some(f) = c_update else { continue };
                    let mut before_last = Vec::new();
                    let mut probes = 0;
                    for frame in 0..300u32 {
                        before_last.clone_from(&images[1]);
                        let state = rd32(group + 0x8C);
                        // the ground scrolls away from the attacker, carrying off anything stuck in it
                        let scroll = if side == 0 { -0x800 } else { 0x800 };
                        let scroll_ground = move || {
                            // ground x and y, then the camera's x and y
                            for (address, step) in [(0x0300_0064, scroll), (0x0300_0068, 0x300), (0x0203_4034, scroll / 2), (0x0300_0058, 0x180)] {
                                wr32(address, rd32(address).wrapping_add_signed(step));
                            }
                        };
                        // as in a game update: drop dead sprites from the group, run it, then the sprites
                        let difference = lockstep(&mut images, kind * 1000 + frame, &|| unsafe {
                            scroll_ground();
                            update_sprite_groups();
                            f(group as u64);
                            update_scanline_window();
                            update_sprites_and_build_oam();
                        }, &|| {
                            scroll_ground();
                            run_rom(0x0809_5154, &[]);
                            run_rom(update, &[group]);
                            unsafe {
                                update_scanline_window();
                                update_sprites_and_build_oam();
                            }
                        });
                        if let Some(d) = difference {
                            failures.push(format!("kind {kind} update {update:#x} side {side} frame {frame}: {d}"));
                            break;
                        }
                        compared.insert(update);
                        frames += 1;
                        // Playback rarely leaves a late slot as the last one in use, so
                        // where the effect moves on, replay that frame with each slot
                        // occupied in turn: this checks which slots it waits for.
                        let moved_on = rd32(group) & 1 == 0 || rd32(group + 0x8C) != state;
                        if moved_on && side == 0 && variation == 0 && probes < 16 {
                            probes += 1;
                            restore_memory(&before_last);
                            unsafe { update_sprite_groups() };
                            let waiting = capture_memory();
                            for slot in 0..32u32 {
                                restore_memory(&waiting);
                                if rd32(group + 0x0C + slot * 4) != 0 {
                                    continue;
                                }
                                wr32(group + 0x0C + slot * 4, 0x0203_FF00);
                                let occupied = capture_memory();
                                let mut probe = [occupied.clone(), occupied];
                                let difference = lockstep(&mut probe, 1, &|| unsafe { f(group as u64) },
                                                          &|| { run_rom(update, &[group]); });
                                if let Some(d) = difference {
                                    failures.push(format!("kind {kind} leaving state {state} with slot {slot} in use: {d}"));
                                    break;
                                }
                            }
                            restore_memory(&images[1]);
                        }
                        if rd32(group) & 1 == 0 {
                            break;
                        }
                    }
                    if rd32(group) & 1 != 0 {
                        // every state of the effect has to have been compared
                        failures.push(format!("kind {kind} side {side}: still running in state {}", rd32(group + 0x8C)));
                    }
                }
            }
            restore_memory(&vec![0u8; capture_memory().len()]);
            assert!(failures.is_empty(), "{} differ:\n{}", failures.len(), failures.join("\n"));
            let compared: Vec<String> = compared.iter().map(u32::to_string).collect();
            println!("SHARD:{frames},{}", compared.join(","));
        }

        #[test]
        fn zoid_data_and_core_rewards_match_the_rom() {
            let Some(_guard) = setup() else { return };
            unsafe extern "C" {
                #[link_name = "func_080E5DC4"]
                fn unlock_zoid_data(model: u32) -> i32;
                #[link_name = "func_080E5E0C"]
                fn add_zoid_cores(core: u32, quantity: u32) -> i32;
            }
            // the catalogue flags and the inventory that follows them
            let clear = || for offset in 0..0x200 { wr8(0x0202_17B4 + offset, 0) };
            let both = |address: u32, args: &[u32], c: &dyn Fn() -> i32| {
                let start = capture_memory();
                let mut images = [start.clone(), start];
                let results = [std::cell::Cell::new(-1), std::cell::Cell::new(-1)];
                let difference = lockstep(&mut images, 0, &|| results[0].set(c()),
                                          &|| results[1].set(run_rom(address, args) as i32));
                assert_eq!(difference, None, "{address:#x} {args:?}");
                assert_eq!(results[0].get(), results[1].get(), "{address:#x} {args:?} result");
                restore_memory(&images[0]);
                results[0].get()
            };
            clear();
            // every model once and again; only the low byte of the number counts
            for model in (0..=255u32).chain([5, 31, 32, 255, 0x105]) {
                both(0x080E_5DC4, &[model], &|| unsafe { unlock_zoid_data(model) });
            }
            clear();
            assert_eq!(both(0x080E_5DC4, &[40], &|| unsafe { unlock_zoid_data(40) }), 1);
            assert_eq!(rd32(0x0202_17F4 + 100 + 4), 1 << 8, "data learned");
            assert_eq!(rd32(0x0202_17B4 + 4), 1 << 8, "model catalogued");

            clear();
            for (core, quantity) in [(0u32, 1u32), (7, 1), (7, 98), (7, 1), (3, 99), (3, 200), (9, 100), (53, 255)] {
                both(0x080E_5E0C, &[core, quantity], &|| unsafe { add_zoid_cores(core, quantity) });
            }
            assert_eq!(rd8(0x0202_17F4 + 10 + 7), 99, "cores are capped");
        }

        /// The overworld shows clouds on BG3, and swaps it to the message window at
        /// scanline 96. Doing the swap anywhere else flashes the window over the sky.
        #[test]
        fn overworld_message_window_split_matches_the_rom() {
            let Some(_guard) = setup() else { return };
            unsafe extern "C" {
                #[link_name = "func_0809EB68"]
                fn update_bg3_event(synchronize: u32);
                #[link_name = "func_0809EA8C"]
                fn hide_bg3_at_hblank();
            }
            let check = |what: String, c: &dyn Fn(), address: u32, args: &[u32]| {
                let start = capture_memory();
                let mut images = [start.clone(), start];
                let difference = lockstep(&mut images, 0, c, &|| { run_rom(address, args); });
                assert_eq!(difference, None, "{what}");
            };
            for (state, hide, message, forced) in (0..4u8).flat_map(|s| {
                [(0u8, 0u8, 0u8), (0, 1, 0), (1, 0, 0), (1, 1, 0), (1, 2, 0), (0, 0, 1), (1, 0, 1)]
                    .map(|(h, m, f)| (s, h, m, f))
            }) {
                for synchronize in 0..2u32 {
                    wr8(0x0203_24B8, state);
                    wr8(0x0203_24B9, hide);
                    wr8(0x0203_0666, message);
                    wr8(0x0203_24BA, forced);
                    wr8(0x0300_0074, 0x10);
                    wr32(0x0300_006C, 0x0001_2300); // cloud scroll
                    wr32(0x0300_0070, 0x0000_4500);
                    wr16(0x0300_004E, 0x1D4A); // blend settings
                    wr16(0x0400_000E, 0x1234);
                    wr16(0x0400_001C, 7);
                    wr16(0x0400_001E, 9);
                    wr16(0x0400_0050, 0x0808);
                    check(format!("update {state} {hide} {message} {forced} {synchronize}"),
                          &|| unsafe { update_bg3_event(synchronize) }, 0x0809_EB68, &[synchronize]);
                    wr16(0x0400_0004, 2); // in HBlank
                    check(format!("hblank {hide}"), &|| unsafe { hide_bg3_at_hblank() }, 0x0809_EA8C, &[]);
                }
            }

            // showing text leaves the layer alone: the split above does the swap
            unsafe extern "C" {
                #[link_name = "func_080A147C"]
                fn event_show_text(slot: u32, cursor: usize) -> i32;
            }
            wr32(0x0202_1690, 3); // overworld, with clouds following the field
            wr8(0x0203_24B0, 4);
            wr8(0x0203_0666, 0);
            wr32(0x0203_1744, 0);
            wr32(0x0203_F000, 0x0810_811C); // the script cursor, at some ROM text
            wr32(0x0203_14C4, 0x0203_F100); // and the event script being run
            for offset in 0..0x40 { wr8(0x0203_F100 + offset, 0) }
            wr16(0x0400_000E, 0x1F0E);
            unsafe { event_show_text(0, 0x0203_F000) };
            assert_eq!(rd16(0x0400_000E), 0x1F0E, "showing text changed BG3");
        }

        const MAP_COUNT: u32 = 196;

        /// `f` on a stack the BIOS copies accept, as in the running game.
        fn on_game_stack(f: &dyn Fn()) {
            thread_local!(static JOB: std::cell::Cell<usize> = const { std::cell::Cell::new(0) });
            extern "C" fn trampoline() {
                let job = JOB.with(|j| j.get()) as *const &dyn Fn();
                unsafe { (*job)() };
            }
            unsafe extern "C" {
                fn native_test_run_on_game_stack(f: extern "C" fn());
            }
            JOB.with(|j| j.set(&f as *const &dyn Fn() as usize));
            unsafe { native_test_run_on_game_stack(trampoline) };
        }

        /// Runs `c` and the ROM function from the same memory and reports any difference.
        fn compare_with_rom(c: &dyn Fn(), address: u32, args: &[u32]) -> Option<String> {
            let start = capture_memory();
            let mut images = [start.clone(), start];
            lockstep(&mut images, 0, c, &|| { run_rom(address, args); })
        }

        #[test]
        fn field_map_graphics_match_the_rom_for_every_map() {
            let Some(_guard) = setup() else { return };
            unsafe extern "C" {
                #[link_name = "func_0809D938"]
                fn initialize_field_map_graphics(map: u32, x: u32, y: u32);
                #[link_name = "func_0809D5F4"]
                fn field_background_tile(layer: u32, x: u32, y: u32) -> u16;
                #[link_name = "func_0809DFFC"]
                fn update_field_display();
            }
            let mut failures = Vec::new();
            let blank = capture_memory();
            for map in 0..MAP_COUNT {
                let width = u32::from(rd16(0x087C_4434 + map * 32));
                let height = u32::from(rd16(0x087C_4434 + map * 32 + 2));
                restore_memory(&blank);
                wr16(0x0202_ECF4, map as u16);
                wr16(0x0400_0040, 0x1234); // a display window left open
                wr16(0x0300_004C, 0x6000);
                let (x, y) = (width * 0x400, height * 0x400);
                if let Some(d) = compare_with_rom(&|| on_game_stack(&|| unsafe { initialize_field_map_graphics(map, x, y) }), 0x0809_D938, &[map, x, y]) {
                    failures.push(format!("map {map} setup: {d}"));
                    continue;
                }
                on_game_stack(&|| unsafe { initialize_field_map_graphics(map, x, y) });
                // every layer, on and just off the map, and around the overworld's overlay
                for layer in 0..2u32 {
                    if rd32(0x0203_2E88 + layer * 4) == 0 {
                        continue; // no such layer, and the game never asks for it
                    }
                    for ty in (0..height + 3).step_by(3).chain([0x103, 0x104, 0x153, 0x154, 0x1FF, 0x200]) {
                        for tx in (0..width + 3).step_by(3).chain([0x16B, 0x16C, 0x1BB, 0x1BC, 0x1FF, 0x201]) {
                            let c = unsafe { field_background_tile(layer, tx, ty) };
                            let rom = run_rom(0x0809_D5F4, &[layer, tx, ty]) as u16;
                            if c != rom && failures.len() < 20 {
                                failures.push(format!("map {map} tile {layer},{tx},{ty}: C {c:#x}, ROM {rom:#x}"));
                            }
                        }
                    }
                }
                // a few updates, with and without a message window open
                for (flags, message) in [(0u8, 0u8), (4, 0), (4, 1), (5, 1), (2, 0), (1, 0)] {
                    wr8(0x0202_ECF4 + 0x1E, 0);
                    wr8(0x0203_24B0, flags);
                    wr8(0x0203_0666, message);
                    wr16(0x0300_004E, 0x1D4A);
                    wr32(0x0300_0054, x);
                    wr32(0x0300_0058, y);
                    if let Some(d) = compare_with_rom(&|| on_game_stack(&|| unsafe { update_field_display() }), 0x0809_DFFC, &[]) {
                        failures.push(format!("map {map} update flags {flags} message {message}: {d}"));
                        break;
                    }
                }
            }
            assert!(failures.is_empty(), "{} differ:\n{}", failures.len(), failures[..failures.len().min(20)].join("\n"));
        }

        #[test]
        fn hiding_unit_sprites_matches_the_rom() {
            let Some(_guard) = setup() else { return };
            unsafe extern "C" {
                #[link_name = "func_080BB05C"]
                fn hide_unit_sprites(side: u32, unit: u32);
            }
            create_sprites();
            for side in 0..2 {
                for unit in 0..6 {
                    wr8(0x0203_2EEC + side * 6 + unit, 3);
                    let difference = compare_with_rom(&|| unsafe { hide_unit_sprites(side, unit) }, 0x080B_B05C, &[side, unit]);
                    assert_eq!(difference, None, "side {side} unit {unit}");
                }
            }
        }

        #[test]
        fn random_battle_action_matches_the_rom() {
            let Some(_guard) = setup() else { return };
            unsafe extern "C" {
                #[link_name = "func_080CA650"]
                fn append_random_action();
            }
            const STATE: u32 = 0x0203_4B4C;
            // (unit EP, EP already planned, action cost): affordable, exactly affordable, one short
            for (ep, planned, cost) in [(100u16, 0u16, 10u16), (30, 20, 10), (29, 20, 10), (0, 0, 10)] {
                for seed in 0..24u32 {
                    stage_effect_group(1, 0, 0);
                    for offset in 0..0xA200 {
                        wr8(STATE + offset, 0);
                    }
                    let side = seed & 1;
                    let unit = STATE + side * 0x1380;
                    wr8(STATE + 0x27A4, side as u8);
                    wr32(STATE + 0x27A8, unit);
                    wr16(unit + 8, ep);
                    wr8(STATE + 0xA1AF, (seed % 3) as u8);
                    for slot in 0..4u32 {
                        for index in 0..3u32 {
                            wr16(STATE + 0x27C8 + (slot * 3 + index) * 0x384 + 8, cost + index as u16 * 40);
                        }
                    }
                    wr8(0x0203_EFA8, 3);
                    for candidate in 0..3u32 {
                        wr8(0x0203_EF70 + candidate, (candidate + 1) as u8);
                        wr8(0x0203_EFA9 + candidate, (candidate + 2) as u8);
                        for target in 0..6u32 {
                            wr8(0x0203_EF78 + candidate * 6 + target, (candidate * 6 + target) as u8 % 12);
                        }
                    }
                    wr16(0x0203_EFB2, planned);
                    let begin = capture_memory();
                    let mut images = [begin.clone(), begin];
                    let difference = lockstep(&mut images, seed, &|| unsafe { append_random_action() }, &|| {
                        run_rom(0x080C_A650, &[]);
                    });
                    assert_eq!(difference, None, "ep {ep} planned {planned} cost {cost} seed {seed}");
                }
            }
        }

        #[test]
        fn hblank_routines_follow_their_line_masks() {
            let Some(_guard) = setup() else { return };
            unsafe extern "C" {
                #[link_name = "func_080ECD5C"]
                fn call(routine: usize) -> i32;
            }
            let run = |routine: u32| unsafe { call(routine as usize | 1) };
            // screen transition: a set mask byte shows the line, a clear one blacks it out
            wr16(0x0300_004E, 0x1234);
            wr16(0x0300_0052, 7);
            wr32(0x0300_5EF8, 0x1122_3344);
            wr8(0x0300_5F7A, 1);
            for (line, mask) in [(0u16, 1u8), (1, 0), (159, 1), (160, 0)] {
                wr16(0x0400_0006, line);
                wr8(0x0200_2740 + 160 + u32::from(line), mask);
                wr16(0x0400_0050, 0xAAAA);
                wr16(0x0400_0054, 0xAAAA);
                wr32(0x0400_0048, 0xAAAA_AAAA);
                run(0x0300_5F7C);
                let expected = match (line, mask) {
                    (160, _) => (0xAAAA, 0xAAAA, 0xAAAA_AAAA),
                    (_, 0) => (0xFF, 16, 0x3F3F_3F3F),
                    _ => (0x1234, 7, 0x1122_3344),
                };
                assert_eq!((rd16(0x0400_0050), rd16(0x0400_0054), rd32(0x0400_0048)), expected, "line {line}");
            }
            // battle window: a set mask byte turns BG1 and the sprite window off
            wr8(0x0203_4868, 1);
            for (line, mask) in [(0u16, 1u8), (1, 0), (127, 1), (128, 0)] {
                wr16(0x0400_0006, line);
                wr8(0x0203_EE70 + 128 + u32::from(line), mask);
                let before = if mask != 0 { 0x9341 } else { 0x1141 };
                wr16(0x0400_0000, before);
                wr16(0x0400_0050, 0xAAAA);
                wr16(0x0300_004E, 0xAAAA);
                run(0x0300_605C);
                let expected = match (line, mask) {
                    (128, _) => (before, 0xAAAA, 0xAAAA),
                    (_, 0) => (before | 0x8200, 0x643, 0x643),
                    _ => (before & !0x8200, 0, 0),
                };
                assert_eq!((rd16(0x0400_0000), rd16(0x0400_0050), rd16(0x0300_004E)), expected, "line {line}");
            }
        }

        unsafe extern "C" {
            #[link_name = "func_080C9EE0"]
            pub(super) fn reset_popup_slots();
        }

        /// Memory after each update a long running function waited for.
        static UPDATE_TRACE: std::sync::Mutex<Vec<(u64, u64)>> = std::sync::Mutex::new(Vec::new());

        /// A wait whose whole memory image is kept, to say what differs there.
        static SNAPSHOT_AT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(usize::MAX);
        static SNAPSHOT: std::sync::Mutex<Option<Vec<u8>>> = std::sync::Mutex::new(None);
        /// Screens that insert a scanline event kept on their stack: its address differs per side.
        static STACK_SCANLINE_EVENT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

        fn trace_update() {
            use std::hash::{Hash, Hasher};
            let mut image = capture_memory();
            if STACK_SCANLINE_EVENT.load(std::sync::atomic::Ordering::Relaxed) {
                // the head of the scanline event list points at an event on the stack
                let head = 0x4_0000 + 0x880;
                if image[head..head + 4] != [0xFF; 4] {
                    image[head..head + 4].fill(0);
                }
            }
            if UPDATE_TRACE.lock().unwrap().len() == SNAPSHOT_AT.load(std::sync::atomic::Ordering::Relaxed) {
                *SNAPSHOT.lock().unwrap() = Some(image.clone());
            }
            let mut hash = std::collections::hash_map::DefaultHasher::new();
            image.hash(&mut hash);
            let songs = unsafe { (native_test_song_count() as u64) << 32 | native_test_last_song() as u32 as u64 };
            let mut trace = UPDATE_TRACE.lock().unwrap();
            trace.push((hash.finish(), songs));
            assert!(trace.len() < 20_000, "the function never finished waiting");
        }

        /// One game update, as the main loop runs it, using the host's code.
        extern "C" fn host_update() {
            wr8(0x0203_2F62, 1); // the camera arrives
            unsafe {
                update_sprite_groups();
                update_sprites_and_build_oam();
            }
            trace_update();
        }

        /// The same update running the ROM's group callbacks.
        fn rom_update() {
            wr8(0x0203_2F62, 1);
            crate::thumb::Cpu::call_on_stack(crate::thumb::STACK_TOP - 0x600, 0x0809_5154, &[], &mut RomHost);
            unsafe { update_sprites_and_build_oam() };
            trace_update();
        }

        const KIND_COUNT: u32 = 40;

        /// A battle with results queued for both sides. `seed` moves the effect kinds,
        /// outcomes and casualties around.
        fn stage_battle_results(seed: u32) {
            const QUEUES: u32 = BATTLE_STATE + 0x7C28;
            for offset in 0..0xA200 {
                wr8(BATTLE_STATE + offset, 0);
            }
            for side in 0..2u32 {
                for slot in 0..6u32 {
                    let unit = unit_addr(side, slot);
                    wr8(unit, (1 + side * 6 + slot) as u8);
                    // some enemies cannot be salvaged
                    wr16(unit + 4, if slot == 2 { 0x40 } else { 0 });
                    let falls = (seed + side + slot) % 4 == 0;
                    wr16(unit + 6, if falls { 0 } else { 100 });
                    wr32(unit + 0x268, 100 + slot);
                    wr32(unit + 0x26C, 1000 + slot);
                }
            }
            create_sprites();
            for side in 0..2u32 {
                wr8(BATTLE_STATE + 0x27BE + side, [46, 47, 48, 0][((seed + side) % 4) as usize]);
                for slot in 0..6u32 {
                    let queue = QUEUES + (side * 6 + slot) * 0x304;
                    if (seed + slot + side) % 7 == 3 {
                        continue; // nothing happened to this one
                    }
                    let outcome = [0x2 | 0x8, 0x2 | 0x10, 0x2, 0x0][((seed / 2 + slot) % 4) as usize];
                    wr16(queue, 0x1 | if seed % 5 == 4 { 0x2 } else { outcome });
                    wr16(queue + 2, [5u16, 12_000, 345, 0][((seed + slot) % 4) as usize]);
                    for index in 0..3u32 {
                        let gained = queue + 4 + index * 12;
                        let lost = queue + 0x184 + index * 12;
                        let kind = (seed * 6 + side * 18 + slot * 3 + index) % KIND_COUNT;
                        wr16(gained + 4, kind as u16 | if index == 1 { 0x80 } else { 0 });
                        wr16(gained + 6, (kind as i16 * 3 - 20) as u16);
                        wr16(lost + 4, ((kind + 7) % KIND_COUNT) as u16);
                        wr16(lost + 6, (25 - kind as i16 * 2) as u16);
                    }
                }
            }
            wr8(BATTLE_STATE + 0x27A4, (seed % 2) as u8);
            // a camera looking down z; every fourth battle has none, so nothing projects
            for offset in 0..0x64 {
                wr8(PERSPECTIVE_CAMERA + offset, 0);
            }
            for row in 0..3 {
                wr16(PERSPECTIVE_CAMERA + 0x40 + row * 8, 0x100);
            }
            wr32(PERSPECTIVE_CAMERA + 8, 0x8000);
            wr32(PERSPECTIVE_CAMERA + 0x14, 120);
            wr32(PERSPECTIVE_CAMERA + 0x18, 80);
            wr32(PERSPECTIVE_CAMERA + 0x1C, if seed % 4 == 3 { 0 } else { 0x100 });
            wr32(PERSPECTIVE_CAMERA + 0x60, 0x10_0000);
        }

        /// Runs the results sequence from the current memory in C and in the ROM,
        /// comparing memory and sounds at every update.
        fn compare_presentation(camera_mode: u32, what: &str) {
            unsafe extern "C" {
                #[link_name = "func_080C5DB4"]
                fn present_results(camera_mode: u32);
                fn native_test_set_yield_hook(hook: Option<extern "C" fn()>);
            }
            // The camera pose copies two unused bytes from the ROM's stack, so
            // whatever an earlier test left there must go.
            for address in (crate::thumb::STACK_BOTTOM..crate::thumb::STACK_TOP).step_by(4) {
                wr32(address, 0);
            }
            let start = capture_memory();
            let mut traces = Vec::new();
            let mut ends = Vec::new();
            for rom in [false, true] {
                restore_memory(&start);
                unsafe { native_test_reset_song_log() };
                UPDATE_TRACE.lock().unwrap().clear();
                if rom {
                    run_rom(0x080C_5DB4, &[camera_mode]);
                } else {
                    unsafe {
                        native_test_set_yield_hook(Some(host_update));
                        present_results(camera_mode);
                        native_test_set_yield_hook(None);
                    }
                }
                trace_update();
                traces.push(UPDATE_TRACE.lock().unwrap().clone());
                ends.push(capture_memory());
            }
            let first = traces[0].iter().zip(&traces[1]).position(|(a, b)| a != b);
            assert_eq!(first_difference(&ends[0], &ends[1]), None, "{what}, first differing update {first:?}");
            assert_eq!((first, traces[0].len()), (None, traces[1].len()), "{what}");
        }

        /// The window, text and sprite calls the rewards make. Both sides use the
        /// host's, so a difference in memory is a difference in what was asked for.
        #[allow(clashing_extern_declarations)]
        mod reward_ui {
            unsafe extern "C" {
                #[link_name = "func_08098BB4"]
                pub fn run_menu_script(script: usize);
                #[link_name = "func_080986B4"]
                pub fn clear_window(window: i32);
                #[link_name = "func_08098248"]
                pub fn print_window_text(text: u32, color: i32, window: i32);
                #[link_name = "func_080981F0"]
                pub fn print_window_text_at(text: usize, color: u8, window: u8, column: u16, row: u16);
                #[link_name = "func_0809844C"]
                pub fn print_window_number_at(value: i32, width: u8, color: u8, flags: u8, window: u8, column: u16, row: u16);
                #[link_name = "func_080984C4"]
                pub fn print_window_number(value: i32, width: u8, color: u8, flags: u8, window: i32);
                #[link_name = "func_080972C8"]
                pub fn request_window_refresh();
                #[link_name = "func_0809A9C8"]
                pub fn queue_pilot_portrait(pilot: i32, expression: i32, palette: i32, tile: i32, bank: i32, buffer: usize);
                #[link_name = "func_08094484"]
                pub fn create_sprite(a: u32, b: u32, c: u32, d: i32, e: i32, f: u32, g: u32, h: i32, i: i32) -> u32;
                #[link_name = "func_08094554"]
                pub fn destroy_sprite(sprite: usize);
                #[link_name = "func_0809534C"]
                pub fn disable_display_windows();
                #[link_name = "func_0809538C"]
                pub fn configure_display_windows(a: i32, b: i32, c: i32, d: i32, e: i32, f: i32, g: i32, h: i32);
                #[link_name = "func_08096F3C"]
                pub fn reset_menu_key_repeat();
                #[link_name = "func_080EB888"]
                pub fn stop_all_music_players();
                #[link_name = "func_08096FBC"]
                pub fn initialize_window_graphics(a: i32, b: i32, c: i32, d: i32, e: i32, f: i32, g: i32, h: i32, i: i32, j: i32);
                pub fn OpenWindow(window: i32, x: i32, y: i32, width: i32, height: i32, palette: i32);
                #[link_name = "func_080C7190"]
                pub fn process_rewards(outcome: u8);
                pub fn native_test_set_yield_hook(hook: Option<extern "C" fn()>);
            }
        }

        struct RewardHost;
        impl crate::thumb::Host for RewardHost {
            fn call(&mut self, address: u32, args: [u32; 4]) -> Option<u32> {
                if address == 0x080E_D17C {
                    reward_update();
                    return Some(0);
                }
                RomHost.call(address, args)
            }
            fn call_with_stack(&mut self, address: u32, args: [u32; 4], sp: u32) -> Option<u32> {
                use reward_ui::*;
                let [a, b, c, d] = args;
                let s = |i: u32| rd32(sp + i * 4);
                unsafe {
                    match address {
                        0x0809_8BB4 => run_menu_script(a as usize),
                        0x0809_86B4 => clear_window(a as i32),
                        0x0809_8248 => print_window_text(a, b as i32, c as i32),
                        0x0809_81F0 => print_window_text_at(a as usize, b as u8, c as u8, d as u16, s(0) as u16),
                        0x0809_844C => print_window_number_at(a as i32, b as u8, c as u8, d as u8, s(0) as u8, s(1) as u16, s(2) as u16),
                        0x0809_84C4 => print_window_number(a as i32, b as u8, c as u8, d as u8, s(0) as i32),
                        0x0809_72C8 => request_window_refresh(),
                        0x0809_A9C8 => queue_pilot_portrait(a as i32, b as i32, c as i32, d as i32, s(0) as i32, s(1) as usize),
                        0x0809_4484 => return Some(create_sprite(a, b, c, d as i32, s(0) as i32, s(1), s(2), s(3) as i32, s(4) as i32)),
                        0x0809_4554 => destroy_sprite(a as usize),
                        0x0809_534C => disable_display_windows(),
                        0x0809_538C => configure_display_windows(a as i32, b as i32, c as i32, d as i32, s(0) as i32, s(1) as i32, s(2) as i32, s(3) as i32),
                        0x0809_6F3C => reset_menu_key_repeat(),
                        0x080E_B888 => stop_all_music_players(),
                        _ => return self.call(address, args),
                    }
                }
                Some(0)
            }
            fn call_pointer(&mut self, target: u32, args: [u32; 4]) -> u32 {
                RomHost.call_pointer(target, args)
            }
        }

        /// Records the memory at a wait, then presses keys: confirm every eleventh time,
        /// and directions that mostly hand out growth points.
        extern "C" fn reward_update() {
            trace_update();
            let n = UPDATE_TRACE.lock().unwrap().len();
            assert!(n < 4000, "the rewards never finish");
            const REPEATS: [u16; 14] = [0x10, 0x10, 0x80, 0x10, 0x20, 0x10, 0x40, 0x10, 0x80, 0x80, 0x80, 0x80, 0x80, 0x10];
            wr16(0x0300_000E, if n % 11 == 3 { 1 } else { 0 });
            wr16(0x0300_6034, REPEATS[n % REPEATS.len()]);
        }

        /// A finished battle and the save behind it. `seed` varies who fought, who
        /// fell, what the reward is and who levels up.
        fn stage_battle_rewards(seed: u32) {
            const PLAYER: u32 = 0x0202_18E4;
            for address in (0x0202_17B4..0x0202_8300).step_by(4) {
                wr32(address, 0);
            }
            for offset in 0..0xA200 {
                wr8(BATTLE_STATE + offset, 0);
            }
            unsafe { clear_sprite_pools() };
            // on a game stack, or the BIOS fills that empty the text tile pool are skipped
            on_game_stack(&|| unsafe {
                reward_ui::initialize_window_graphics(0, 2, 1, 0x1FF, 0x200, 31, 15, 0, 0x3F0, 15);
                // the battle's message window
                reward_ui::OpenWindow(0, 0, 14, 30, 6, 0);
            });
            // plain Zoids, two forms of the Liger Zero, and one without a core
            const MODELS: [u8; 8] = [0x71, 25, 5, 64, 11, 17, 2, 29];
            for i in 1..=8u32 {
                let zoid = PLAYER + 4 + i * 0x70;
                wr8(zoid, MODELS[(i - 1) as usize]);
                wr8(zoid + 2, i as u8);
                wr16(zoid + 6, 40);
                wr16(zoid + 16, if i == 3 { 200 } else { i as u16 * 3 });
            }
            for i in 1..=10u32 {
                let pilot = PLAYER + 0x5A94 + i * 64;
                // pilot 1 is the protagonist and slot 9 a temporary ally
                wr8(pilot, if i == 9 { 96 } else if i == 1 { 1 } else { i as u8 + 1 });
                wr8(pilot + 1, if i <= 8 { i as u8 } else { 0 });
                wr16(pilot + 2, if i <= 6 { 4 } else { 0 });
                let level = [1u8, 2, 5, 1, 3, 1, 11, 2, 1, 4][(i - 1) as usize];
                wr8(pilot + 48, level);
                wr8(pilot + 49, if i == 1 && seed % 3 != 2 { 76 } else { 0 });
                wr8(pilot + 50, ((i + seed) % 7) as u8);
                for stat in 0..5u32 {
                    wr16(pilot + 38 + stat * 2, (1 + (i + stat) % 3) as u16);
                    wr16(pilot + 52 + stat * 2, (i * 3 + stat) as u16);
                }
                // some are close to levelling up, one is at the cap
                let experience = [100u32, 140, 2900, 0, 1000, 99_999_990, 10, 480, 0, 1900][((i + seed) % 10) as usize];
                wr32(pilot + 4, experience);
                if experience > 99_000_000 {
                    wr8(pilot + 48, 99);
                }
            }
            let pulse = PLAYER + 0x6808;
            wr8(pulse, 76);
            wr8(pulse + 1, (seed % 4) as u8);
            for emotion in 0..4u32 {
                wr8(pulse + 2 + emotion, (4 + emotion * 3 + seed % 5) as u8);
                wr8(pulse + 6 + emotion, (seed % 3) as u8);
            }
            wr8(pulse + 10, 7);
            wr8(pulse + 40, match seed % 11 { 10 => 99, 6 => 98, _ => 3 });
            for stat in 0..5u32 {
                wr16(pulse + 42 + stat * 2, (stat * 2) as u16);
            }
            for team in 1..=6u32 {
                let stored = if team == 6 && seed % 4 == 0 { 0 } else { team };
                wr8(PLAYER + 0x690C + team, stored as u8);
                wr8(0x0203_EE68 + team, stored as u8);
            }
            // two slots changed during the battle, one of them to no earlier Zoid
            if seed % 2 == 1 {
                wr8(PLAYER + 0x690C + 2, 7);
                wr8(PLAYER + 0x690C + 3, 8);
                wr8(0x0203_EE68 + 3, 0);
            }
            for slot in 0..6u32 {
                let unit = unit_addr(0, slot);
                let party = slot + 1;
                wr8(BATTLE_STATE + 0x2700 + slot, party as u8);
                // the unit a combination went into, sometimes one that is not there
                wr8(BATTLE_STATE + 0x2706 + party, if seed % 9 == 4 { 7 } else { ((party + seed) % 6 + 1) as u8 });
                // the same Zoid, another form of it, or something else entirely
                let mut model = MODELS[slot as usize];
                if (seed + slot) % 5 == 1 {
                    model = if model == 25 { 27 } else if model == 64 { 66 } else { 40 };
                }
                wr8(unit, model);
                wr16(unit + 4, if (seed + slot) % 4 == 3 { 8 } else { 0 });
                wr16(unit + 6, (30 + slot * 40) as u16);
                wr16(unit + 0x3A, if slot == 4 { 0 } else { 150 });
            }
            let beyond = unit_addr(0, 6);
            wr16(beyond + 6, 77);
            wr16(beyond + 0x3A, 90);
            wr8(BATTLE_STATE + 0x27BE, [0u8, 9, 10, 11, 12, 13, 14, 15][(seed % 8) as usize]);
            wr8(BATTLE_STATE + 0x27C0, 3);
            for (i, model) in [11u8, 12, 17, 29, 18, 21].into_iter().enumerate() {
                wr8(BATTLE_STATE + 0x27C1 + i as u32, if seed % 16 == 12 { 11 } else { model });
            }
            wr32(BATTLE_STATE + 0xA070, 60 + seed * 17);
            wr32(BATTLE_STATE + 0xA074, 1234 + seed);
            wr8(0x0203_055F, (seed % 7) as u8);
            wr8(0x0203_0560, (seed % 13) as u8);
            // equipment salvage from an encounter that also has a special enemy
            if seed % 16 == 13 {
                wr8(0x0203_055F, 11);
                wr8(0x0203_0560, 4);
            }
            wr32(0x0202_EE44, if seed % 2 == 0 { 4 } else { 0 });
            // salvage that is already owned or full
            if seed % 3 == 0 {
                for offset in 0..200u32 {
                    wr8(PLAYER + 0x6934 + offset, 99);
                }
                for core in 0..90u32 {
                    wr8(0x0202_17F4 + 10 + core, 99);
                }
            }
        }

        /// Runs the rewards from the current memory in C and in the ROM, comparing
        /// memory and sounds at every wait.
        fn compare_rewards(outcome: u8, seed: u32) -> (usize, Option<String>) {
            let rolls: Vec<i32> = (0..1024u32)
                .map(|i| match (seed, i) {
                    // just outside the one in ten and one in six salvage odds
                    (16, 0) => 3400,
                    (16, 1) => 5600,
                    // fails both, then takes the last item of the salvage list
                    (29, _) => 0x7000,
                    (s, 0..=2) if s % 8 == 0 && s != 16 => 0,
                    _ => ((seed.wrapping_mul(2654435761).wrapping_add(i.wrapping_mul(4_050_377)) >> 7) & 0x7FFF) as i32,
                })
                .collect();
            let start = capture_memory();
            let mut traces = Vec::new();
            let mut ends = Vec::new();
            for rom in [false, true] {
                restore_memory(&start);
                script(&rolls);
                unsafe { native_test_reset_song_log() };
                UPDATE_TRACE.lock().unwrap().clear();
                unsafe { reward_ui::native_test_set_yield_hook(Some(reward_update)) };
                on_game_stack(&|| {
                    if rom {
                        crate::thumb::Cpu::call(0x080C_7190, &[outcome as u32], &mut RewardHost);
                    } else {
                        unsafe { reward_ui::process_rewards(outcome) };
                    }
                });
                unsafe { reward_ui::native_test_set_yield_hook(None) };
                trace_update();
                traces.push(UPDATE_TRACE.lock().unwrap().clone());
                ends.push(capture_memory());
            }
            script(&[]);
            let first = traces[0].iter().zip(&traces[1]).position(|(a, b)| a != b);
            let waits = traces[0].len();
            let difference = first_difference(&ends[0], &ends[1]);
            if first.is_none() && waits == traces[1].len() && difference.is_none() {
                return (waits, None);
            }
            (waits, Some(format!("outcome {outcome} seed {seed}: first differing wait {first:?} of {waits}/{}, end {difference:?}", traces[1].len())))
        }

        #[test]
        fn battle_rewards_match_the_rom() {
            let Some(_guard) = setup() else { return };
            let mut failures = Vec::new();
            let mut longest = 0;
            for (outcome, seeds) in [(1u8, 0..32u32), (0, 0..6), (2, 0..4), (3, 0..4)] {
                for seed in seeds {
                    stage_battle_rewards(seed);
                    let (waits, failure) = compare_rewards(outcome, seed);
                    longest = longest.max(waits);
                    failures.extend(failure);
                }
            }
            assert!(failures.is_empty(), "{} failures, first: {:#?}", failures.len(), &failures[..failures.len().min(8)]);
            assert!(longest > 100, "expected level ups with point dividing, longest run {longest}");
        }

        static ROM_SIDE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

        /// One update during a script command. After a while, whatever it waits for
        /// is reported as done.
        extern "C" fn command_update() {
            if ROM_SIDE.load(std::sync::atomic::Ordering::Relaxed) {
                rom_update();
            } else {
                host_update();
            }
            let n = UPDATE_TRACE.lock().unwrap().len();
            assert!(n < 3000, "the command never finishes");
            wr16(0x0300_000E, if n % 11 == 3 { 1 } else { 0 });
            if n >= 40 {
                wr8(0x0203_3FD0, 0);
                wr8(0x0203_4863, 0);
                wr8(0x0203_4869, 0);
            }
        }

        /// ROM UI calls go to the host, and each wait runs the given update.
        struct CommandHost(extern "C" fn());
        impl crate::thumb::Host for CommandHost {
            fn call(&mut self, address: u32, args: [u32; 4]) -> Option<u32> {
                RewardHost.call(address, args)
            }
            fn call_with_stack(&mut self, address: u32, args: [u32; 4], sp: u32) -> Option<u32> {
                if address == 0x080E_D17C {
                    (self.0)();
                    return Some(0);
                }
                RewardHost.call_with_stack(address, args, sp)
            }
            fn call_pointer(&mut self, target: u32, args: [u32; 4]) -> u32 {
                RomHost.call_pointer(target, args)
            }
        }

        type EventCommand = unsafe extern "C" fn(u8, *mut *const u8) -> i32;

        mod battle_scene_commands {
            macro_rules! commands {
                ($($name:ident = $symbol:literal),*) => {
                    unsafe extern "C" { $( #[link_name = $symbol] pub fn $name(slot: u8, cursor: *mut *const u8) -> i32; )* }
                };
            }
            commands!(fuzor = "func_080A2D40", load_model = "func_080A2F68", load_pilot = "func_080A321C",
                equipment_sprite = "func_080A3510", play_equipment = "func_080A3640", play_mounted = "func_080A3704",
                play_impact = "func_080A37E8", play_model_impact = "func_080A38B0", phalanx = "func_080A39FC",
                speed_lines = "func_080A3A20");
        }

        const SCRIPT_SCRATCH: u32 = 0x0203_F800;
        const SCRIPT_CURSOR_SCRATCH: u32 = 0x0203_F8F0;

        /// Runs code that waits, in C and in the ROM, from the current memory, comparing
        /// memory and sounds at every wait. The C result stays in memory.
        fn compare_waiting(update: extern "C" fn(), c: &dyn Fn(), rom_address: u32, args: &[u32], what: &str) -> Option<String> {
            let rom = || {
                crate::thumb::Cpu::call(rom_address, args, &mut CommandHost(update));
            };
            compare_runs(update, c, &rom, what)
        }

        /// `c` against `rom_run` from the same memory, comparing at every wait.
        fn compare_runs(update: extern "C" fn(), c: &dyn Fn(), rom_run: &dyn Fn(), what: &str) -> Option<String> {
            // enough for any animation: the fallback generator is not the same twice
            let rolls: Vec<i32> = (1..0x8001u32).map(|i| ((i.wrapping_mul(4_050_377) >> 7) & 0x7FFF) as i32).collect();
            let start = capture_memory();
            let mut traces = Vec::new();
            let mut ends = Vec::new();
            for rom in [false, true] {
                restore_memory(&start);
                ROM_SIDE.store(rom, std::sync::atomic::Ordering::Relaxed);
                unsafe { native_test_reset_song_log() };
                script(&rolls);
                UPDATE_TRACE.lock().unwrap().clear();
                unsafe { reward_ui::native_test_set_yield_hook(Some(update)) };
                on_game_stack(&|| {
                    if rom {
                        rom_run();
                    } else {
                        c();
                    }
                });
                unsafe { reward_ui::native_test_set_yield_hook(None) };
                trace_update();
                traces.push(UPDATE_TRACE.lock().unwrap().clone());
                ends.push(capture_memory());
            }
            script(&[]);
            let first = traces[0].iter().zip(&traces[1]).position(|(a, b)| a != b);
            let difference = first_difference(&ends[0], &ends[1]);
            restore_memory(&ends[0]);
            if first.is_none() && traces[0].len() == traces[1].len() && difference.is_none() {
                return None;
            }
            // run both again, keeping the image at the first wait that differs
            let mut at_wait = None;
            if let Some(wait) = first {
                SNAPSHOT_AT.store(wait, std::sync::atomic::Ordering::Relaxed);
                let mut images = Vec::new();
                for rom in [false, true] {
                    restore_memory(&start);
                    ROM_SIDE.store(rom, std::sync::atomic::Ordering::Relaxed);
                    unsafe { native_test_reset_song_log() };
                    script(&rolls);
                    UPDATE_TRACE.lock().unwrap().clear();
                    *SNAPSHOT.lock().unwrap() = None;
                    unsafe { reward_ui::native_test_set_yield_hook(Some(update)) };
                    on_game_stack(&|| if rom { rom_run() } else { c() });
                    unsafe { reward_ui::native_test_set_yield_hook(None) };
                    images.push(SNAPSHOT.lock().unwrap().take());
                }
                SNAPSHOT_AT.store(usize::MAX, std::sync::atomic::Ordering::Relaxed);
                script(&[]);
                if let (Some(a), Some(b)) = (&images[0], &images[1]) {
                    at_wait = first_difference(a, b).map(|first| format!("{first}; {}", difference_ranges(a, b)));
                }
            }
            restore_memory(&ends[0]);
            let songs = first.map(|wait| (traces[0][wait].1, traces[1][wait].1));
            Some(format!("{what}: first differing wait {first:?} of {}/{}, there {at_wait:?}, songs there {songs:x?}, end {difference:?}", traces[0].len(), traces[1].len()))
        }

        fn compare_command(rom_address: u32, c: EventCommand, bytes: &[u8], what: &str) -> Option<String> {
            compare_command_with(command_update, rom_address, c, bytes, what)
        }

        fn compare_command_with(update: extern "C" fn(), rom_address: u32, c: EventCommand, bytes: &[u8], what: &str) -> Option<String> {
            for (i, &b) in bytes.iter().chain([0u8; 8].iter()).enumerate() {
                wr8(SCRIPT_SCRATCH + i as u32, b);
            }
            wr32(0x0203_14C4, SCRIPT_SCRATCH);
            wr32(SCRIPT_CURSOR_SCRATCH, SCRIPT_SCRATCH);
            let run = || {
                let mut cursor = SCRIPT_SCRATCH as usize as *const u8;
                unsafe { c(0, &mut cursor) };
            };
            compare_waiting(update, &run, rom_address, &[0, SCRIPT_CURSOR_SCRATCH], what)
        }

        /// What the player does at Pulse's yes-or-no question.
        static PULSE_ANSWER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

        /// An update for Pulse's windows: confirm every eleventh time, after moving to
        /// "no" or pressing B instead if that is the answer wanted.
        extern "C" fn pulse_event_update() {
            command_update();
            let n = UPDATE_TRACE.lock().unwrap().len();
            let answer = PULSE_ANSWER.load(std::sync::atomic::Ordering::Relaxed);
            if answer == 1 && n % 11 == 1 {
                wr16(0x0300_000E, 0x80);
            }
            if answer == 2 && n % 11 == 3 {
                wr16(0x0300_000E, 2);
            }
            // the shop, once it has been asked for, is left again
            if n >= 30 && rd32(0x0202_1690) == 7 {
                wr8(0x0203_0664, 1);
            }
        }

        mod pulse_commands {
            unsafe extern "C" {
                #[link_name = "func_080A23D8"]
                pub fn armor_shop(slot: u8, cursor: *mut *const u8) -> i32;
                #[link_name = "func_080A4A2C"]
                pub fn offer_growth(slot: u8, cursor: *mut *const u8) -> i32;
                #[link_name = "func_080A4D8C"]
                pub fn level_up(slot: u8, cursor: *mut *const u8) -> i32;
                #[link_name = "func_080A5264"]
                pub fn grant_effect(slot: u8, cursor: *mut *const u8) -> i32;
            }
        }

        /// A story scene with Pulse: its record, the windows already open or not, and
        /// sometimes a portrait left over and an organoid standing on the field.
        fn stage_pulse_event(seed: u32, next: &mut impl FnMut(u32) -> u32) {
            const PULSE: u32 = 0x0202_80EC;
            stage_battle_rewards(seed);
            // pilot 1 is the organoid whose portrait changes colour
            wr8(PULSE, if next(8) == 0 { 0 } else { [1, 1, 76][next(3) as usize] });
            wr8(PULSE + 1, next(4) as u8);
            for emotion in 0..4 {
                let high = next(3) == 0;
                wr8(PULSE + 2 + emotion, if high { 60 + next(40) } else { next(30) } as u8);
            }
            wr8(PULSE + 40, match next(8) { 0 => 99, 1 => 98, 2 => 100, _ => next(60) as u8 });
            for stat in 0..5 {
                wr16(PULSE + 42 + stat * 2, next(900) as u16);
            }
            wr32(0x0202_1690, if next(4) == 0 { 10 } else { 3 });
            wr8(0x0203_1748, u8::from(next(2) == 0));
            wr8(0x0203_0666, next(3) as u8);
            wr8(0x0203_0667, 1 + next(20) as u8);
            wr8(0x0203_24B0, if next(2) == 0 { 4 } else { 1 });
            wr8(0x0203_14A4, 0);
            wr32(0x0203_1744, 0);
            if next(3) == 0 {
                let sprite = unsafe { reward_ui::create_sprite(0x0835_9850, 0x0835_985C, 0, 40, 40, 0x3C2, 14, 8, 0) };
                wr32(0x0203_1744, sprite);
            }
            for actor in 0..14 {
                wr8(0x0203_25A0 + actor * 72 + 4, 0);
                wr8(0x0203_25A0 + actor * 72 + 5, next(16) as u8);
            }
            if next(3) != 0 {
                wr8(0x0203_25A0 + next(14) * 72 + 4, 75);
            }
            wr32(0x0300_5DE8, 0);
            wr16(0x0300_000E, 0);
        }

        #[test]
        fn pulse_event_commands_match_the_rom() {
            const SHARDS: u32 = 8;
            if setup().is_none() {
                return;
            }
            let shard = match shard_across_processes(SHARDS) {
                Ok(shard) => shard,
                Err(_) => return,
            };
            let Some(_guard) = setup() else { return };
            let mut failures: Vec<String> = Vec::new();
            for case in (0..240u32).filter(|c| c % SHARDS == shard) {
                let mut next = random_from(4100 + case);
                let kind = case / SHARDS % 4;
                stage_pulse_event(case, &mut next);
                PULSE_ANSWER.store(next(3), std::sync::atomic::Ordering::Relaxed);
                let (address, command, bytes): (u32, EventCommand, Vec<u8>) = match kind {
                    0 => (0x080A_23D8, pulse_commands::armor_shop, vec![0x48, next(20) as u8]),
                    1 => {
                        let mut bytes = vec![0x7E];
                        let nothing = next(8) == 0;
                        bytes.extend((0..4).map(|_| match next(4) { _ if nothing => 0, 0 => 0, 1 => 200, _ => next(50) as u8 }));
                        // where the script goes on for "yes" and for "no"
                        bytes.extend([0x7F, 0x80]);
                        (0x080A_4A2C, pulse_commands::offer_growth, bytes)
                    }
                    2 => (0x080A_4D8C, pulse_commands::level_up, vec![0x81]),
                    _ => (0x080A_5264, pulse_commands::grant_effect, vec![0x82, next(40) as u8, next(256) as u8, next(2) as u8 * 255]),
                };
                // with nothing in any emotion the original reads an unset value
                if kind == 1 && bytes[1..5].iter().zip(0..).all(|(&amount, i)| amount == 0 && rd8(0x0202_80EE + i) == 0) {
                    continue;
                }
                failures.extend(compare_command_with(pulse_event_update, address, command, &bytes, &format!("case {case} kind {kind} {bytes:?}")));
                assert!(failures.len() < 6, "{failures:#?}");
            }
            assert!(failures.is_empty(), "{failures:#?}");
            println!("SHARD:done");
        }

        mod ending_modes {
            unsafe extern "C" {
                #[link_name = "func_080CFEE4"]
                pub fn form_change();
                #[link_name = "func_080A68F0"]
                pub fn clear_data_save();
                #[link_name = "func_080E5000"]
                pub fn credits();
                #[link_name = "func_08092D8C"]
                pub fn start_task(slot: u8, code: usize);
                #[link_name = "func_08092E0C"]
                pub fn stop_task(slot: u8);
                #[link_name = "func_08094098"]
                pub fn write_save_0() -> u8;
                #[link_name = "func_080940AC"]
                pub fn write_save_1() -> u8;
                #[link_name = "func_080940C0"]
                pub fn write_save_2() -> u8;
                #[link_name = "func_080940D4"]
                pub fn write_save_3() -> u8;
                #[link_name = "func_080940E8"]
                pub fn write_save_4() -> u8;
                #[link_name = "func_080940FC"]
                pub fn write_save_5() -> u8;
                #[link_name = "func_0809C1D4"]
                pub fn load_game();
            }
        }

        /// CommandHost, with tasks and the save chip (which the interpreter cannot
        /// write) handled by the host.
        struct ModeHost(extern "C" fn());
        impl crate::thumb::Host for ModeHost {
            fn call(&mut self, address: u32, args: [u32; 4]) -> Option<u32> {
                use ending_modes::*;
                unsafe {
                    match address {
                        0x0809_2D8C => start_task(args[0] as u8, args[1] as usize),
                        0x0809_2E0C => stop_task(args[0] as u8),
                        0x0809_4098 => return Some(write_save_0().into()),
                        0x0809_40AC => return Some(write_save_1().into()),
                        0x0809_40C0 => return Some(write_save_2().into()),
                        0x0809_40D4 => return Some(write_save_3().into()),
                        0x0809_40E8 => return Some(write_save_4().into()),
                        0x0809_40FC => return Some(write_save_5().into()),
                        0x0809_C1D4 => load_game(),
                        _ => return CommandHost(self.0).call(address, args),
                    }
                }
                Some(0)
            }
            fn call_with_stack(&mut self, address: u32, args: [u32; 4], sp: u32) -> Option<u32> {
                if address == 0x080E_D17C {
                    (self.0)();
                    return Some(0);
                }
                // destroying no sprite group reads open bus on the GBA
                if address == 0x0809_5114 && args[0] == 0 {
                    return Some(0);
                }
                match address {
                    0x0809_2D8C | 0x0809_2E0C | 0x0809_4098..=0x0809_40FC | 0x0809_C1D4 => self.call(address, args),
                    _ => CommandHost(self.0).call_with_stack(address, args, sp),
                }
            }
            fn call_pointer(&mut self, target: u32, args: [u32; 4]) -> u32 {
                RomHost.call_pointer(target, args)
            }
        }

        /// The wait at which the form change's background task would report a button.
        static SKIP_AT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

        extern "C" fn form_change_update() {
            command_update();
            if UPDATE_TRACE.lock().unwrap().len() as u32 >= SKIP_AT.load(std::sync::atomic::Ordering::Relaxed) {
                wr8(0x0203_3FCC, 1);
            }
        }

        /// Only the screen fades move on while the credits scroll.
        extern "C" fn credits_update() {
            trace_update();
            if UPDATE_TRACE.lock().unwrap().len() % 5 == 0 {
                wr8(0x0300_5F70, 0);
            }
        }

        extern "C" fn clear_data_update() {
            pulse_event_update();
            if UPDATE_TRACE.lock().unwrap().len() % 5 == 0 {
                wr8(0x0300_5F70, 0);
            }
        }

        fn compare_mode(update: extern "C" fn(), address: u32, c: unsafe extern "C" fn(), what: &str) -> Option<String> {
            let run = || unsafe { c() };
            let rom = || {
                crate::thumb::Cpu::call(address, &[], &mut ModeHost(update));
            };
            compare_runs(update, &run, &rom, what)
        }

        #[test]
        fn zoid_form_change_scene_matches_the_rom() {
            let Some(_guard) = setup() else { return };
            let mut failures = Vec::new();
            for case in 0..32u32 {
                let mut next = random_from(6100 + case);
                stage_battle_results(case);
                let side = case % 2;
                let slot = next(6);
                // let some run on to the end, and skip others part of the way
                let skip = if case < 8 { 900 } else { next(260) };
                SKIP_AT.store(skip, std::sync::atomic::Ordering::Relaxed);
                wr8(BATTLE_STATE + 0x27A4, side as u8);
                wr8(BATTLE_STATE + 0x27A5, slot as u8);
                wr8(unit_addr(side, slot), [11u8, 17, 25, 64][next(4) as usize]);
                wr8(unit_addr(side, slot) + 1, next(2) as u8);
                wr8(BATTLE_STATE + 0x270E, [27u8, 66, 12, 18][next(4) as usize]);
                wr8(0x0203_2EF8, 1 + next(20) as u8);
                wr8(0x0203_3F35, 1);
                failures.extend(compare_mode(form_change_update, 0x080C_FEE4, ending_modes::form_change,
                                             &format!("case {case} side {side} skip {skip}")));
                assert!(failures.len() < 4, "{failures:#?}");
            }
            assert!(failures.is_empty(), "{failures:#?}");
        }

        #[test]
        fn clear_data_save_matches_the_rom() {
            let Some(_guard) = setup() else { return };
            let mut failures = Vec::new();
            for case in 0..12u32 {
                let mut next = random_from(6200 + case);
                stage_battle_rewards(case);
                PULSE_ANSWER.store(case % 3, std::sync::atomic::Ordering::Relaxed);
                if case % 4 != 3 {
                    // the departing ally, sometimes already gone
                    let pilot = 0x0202_7378 + (1 + next(52)) * 64;
                    wr8(pilot, 30);
                    wr8(pilot + 1, 1 + next(8) as u8);
                    wr16(pilot + 2, if case % 8 == 6 { 4 } else { 6 });
                }
                wr16(0x0202_ECF4, 55);
                for actor in 0..14 {
                    wr32(0x0202_ECF4 + 56 + actor * 20, next(1000));
                }
                for flag in 0..6 {
                    wr8(0x0202_1699 + flag, 0);
                }
                wr8(0x0202_1770, 0);
                wr8(0x0300_5F70, 0);
                wr16(0x0300_000E, 0);
                failures.extend(compare_mode(clear_data_update, 0x080A_68F0, ending_modes::clear_data_save, &format!("case {case}")));
                assert!(failures.len() < 4, "{failures:#?}");
            }
            assert!(failures.is_empty(), "{failures:#?}");
        }

        #[test]
        fn credits_match_the_rom() {
            let Some(_guard) = setup() else { return };
            stage_battle_rewards(1);
            wr8(0x0300_5F70, 0);
            let failure = compare_mode(credits_update, 0x080E_5000, ending_modes::credits, "credits");
            assert!(failure.is_none(), "{failure:?}");
            assert!(UPDATE_TRACE.lock().unwrap().len() > 7000, "the credits did not scroll all the way");
        }

        mod window_shapes {
            unsafe extern "C" {
                #[link_name = "func_0809570C"]
                pub fn scaled();
                #[link_name = "func_08095864"]
                pub fn polygon();
                #[link_name = "func_08095B84"]
                pub fn rotating_split();
                #[link_name = "func_08095EE4"]
                pub fn chevron();
                #[link_name = "func_080966B4"]
                pub fn square(x: i32, y: i32, half: i32);
                #[link_name = "func_08096080"]
                pub fn update_registers(full: u8);
                #[link_name = "func_08096774"]
                pub fn transition_frame();
            }
        }

        mod title_screen {
            unsafe extern "C" {
                #[link_name = "func_0809BB74"]
                pub fn title_menu();
                #[link_name = "func_0809B51C"]
                pub fn skip_task();
                #[link_name = "func_0809B9E4"]
                pub fn particle_emitter();
                #[link_name = "func_0809B970"]
                pub fn particle_update(sprite: u32);
                #[link_name = "func_080D2050"]
                pub fn battle_window_display(begin_frame: i32);
                #[link_name = "func_080E74F0"]
                pub fn find_ability_value(abilities: u32, kind: i32, context: i32) -> i32;
                #[link_name = "func_080E2F30"]
                pub fn destroy_text_arrows();
                #[link_name = "func_080E2F5C"]
                pub fn enable_bg3();
                #[link_name = "func_08094290"]
                pub fn set_hblank_callback(index: u8, callback: i32);
                #[link_name = "func_080942E0"]
                pub fn clear_hblank_callback(index: u8);
                #[link_name = "func_080EB888"]
                pub fn stop_all_music();
                #[link_name = "func_0809CC94"]
                pub fn name_entry(which: i32);
                #[link_name = "func_08094174"]
                pub fn read_save_4();
                pub fn native_test_run_for_yields(task: unsafe extern "C" fn(), yields: u32);
                #[link_name = "func_080ED17C"]
                pub fn wait(updates: i32);
            }
        }

        /// ModeHost, with the hardware and audio entry points the host replaces.
        struct TitleHost(extern "C" fn(), u32, bool);
        impl TitleHost {
            fn replaced(address: u32, args: [u32; 4]) -> Option<u32> {
                use title_screen::*;
                unsafe {
                    match address {
                        0x0809_4290 => set_hblank_callback(args[0] as u8, args[1] as i32),
                        0x0809_42E0 => clear_hblank_callback(args[0] as u8),
                        0x080E_B888 => stop_all_music(),
                        0x0809_CC94 => name_entry(args[0] as i32),
                        0x0809_4174 => read_save_4(),
                        _ => return None,
                    }
                }
                Some(0)
            }
        }
        impl crate::thumb::Host for TitleHost {
            fn call(&mut self, address: u32, args: [u32; 4]) -> Option<u32> {
                if address == 0x080E_D17C && (self.1 != 0 || self.2) {
                    return self.call_with_stack(address, args, 0);
                }
                Self::replaced(address, args).or_else(|| ModeHost(self.0).call(address, args))
            }
            fn call_with_stack(&mut self, address: u32, args: [u32; 4], sp: u32) -> Option<u32> {
                if address == 0x080E_D17C && (self.1 != 0 || self.2) {
                    // an endless task: stop it where the C run was stopped
                    if self.2 {
                        // a wait like the host's own: the update runs, and the run ends after the budget
                        unsafe { title_screen::wait(1) };
                        return Some(0);
                    }
                    (self.0)();
                    self.1 -= 1;
                    if self.1 == 0 {
                        std::panic::panic_any("enough waits");
                    }
                    return Some(0);
                }
                Self::replaced(address, args).or_else(|| ModeHost(self.0).call_with_stack(address, args, sp))
            }
            fn call_pointer(&mut self, target: u32, args: [u32; 4]) -> u32 {
                RomHost.call_pointer(target, args)
            }
        }

        /// (wait, buttons) to press, and the wait at which the game mode is changed.
        static KEY_SCRIPT: std::sync::Mutex<Vec<(usize, u16)>> = std::sync::Mutex::new(Vec::new());
        static LEAVE_AT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

        static FINISH_NAME_ENTRY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        static WAITS_SEEN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

        extern "C" fn title_update() {
            trace_update();
            let wait = UPDATE_TRACE.lock().unwrap().len();
            let script = KEY_SCRIPT.lock().unwrap();
            let mut keys = script.iter().find(|k| k.0 == wait).map_or(0, |k| k.1);
            WAITS_SEEN.store(wait, std::sync::atomic::Ordering::Relaxed);
            // the name entry that follows a new game is finished with START and A
            if let Some(last) = script.last().filter(|_| FINISH_NAME_ENTRY.load(std::sync::atomic::Ordering::Relaxed)) {
                if wait > last.0 + 40 && wait % 7 == 0 {
                    keys = if wait % 14 == 0 { KEY_START } else { KEY_A };
                }
            }
            wr16(0x0300_000E, keys);
            wr16(0x0300_6034, keys);
            if wait % 5 == 0 {
                wr8(0x0300_5F70, 0);
            }
            if wait == LEAVE_AT.load(std::sync::atomic::Ordering::Relaxed) {
                wr32(0x0202_1690, 9);
            }
        }

        #[test]
        fn title_menu_matches_the_rom() {
            let Some(_guard) = setup() else { return };
            const UP: u16 = 0x40;
            const DOWN: u16 = 0x80;
            // name, skip the intro, has a save, cursor, keys, leave after
            let cases: [(&str, u8, u8, u8, &[(usize, u16)], usize); 12] = [
                ("left alone until the demo", 0, 0, 0, &[], 1000),
                ("left alone into a second demo", 0, 1, 1, &[], 1800),
                ("logo skipped, prompt times out", 0, 1, 0, &[(40, KEY_B)], 700),
                ("start at the last moment", 0, 1, 0, &[(10, KEY_A), (611, KEY_START), (700, KEY_B)], 900),
                ("skip the flash", 0, 0, 0, &[(270, KEY_A), (290, KEY_START), (400, KEY_B)], 500),
                ("back to the prompt", 1, 1, 1, &[(30, DOWN), (40, DOWN), (50, UP), (60, KEY_B)], 400),
                ("continue", 1, 1, 1, &[(30, KEY_A)], 3000),
                ("continue without a save", 1, 0, 0, &[(20, DOWN), (30, KEY_A), (50, KEY_B), (70, KEY_B)], 300),
                ("link", 1, 1, 0, &[(20, DOWN), (30, DOWN), (40, DOWN), (50, KEY_A)], 3000),
                ("new game", 1, 0, 0, &[(30, KEY_A)], 3000),
                ("new game, keep the save", 1, 1, 0, &[(30, KEY_A), (80, DOWN), (90, KEY_A), (150, KEY_B)], 600),
                ("new game over a save", 1, 1, 0, &[(30, KEY_A), (80, UP), (90, KEY_A)], 3000),
            ];
            let mut failures = Vec::new();
            for (index, (name, skip, save, cursor, keys, leave)) in cases.into_iter().enumerate() {
                stage_battle_rewards(index as u32);
                *KEY_SCRIPT.lock().unwrap() = keys.to_vec();
                FINISH_NAME_ENTRY.store(name == "new game" || name == "new game over a save", std::sync::atomic::Ordering::Relaxed);
                LEAVE_AT.store(leave, std::sync::atomic::Ordering::Relaxed);
                wr32(0x0202_1690, 1);
                wr8(0x0202_1698, skip);
                for byte in 0..3 {
                    wr8(0x0202_169C + byte, save);
                }
                wr8(0x0202_16AC, cursor);
                wr8(0x0202_16F4, 5);
                wr8(0x0300_5F70, 0);
                wr16(0x0300_000E, 0);
                wr16(0x0300_6034, 0);
                let run = || unsafe { title_screen::title_menu() };
                let rom = || {
                    // the original destroys a logo it may never have made, from an
                    // unset stack slot: leave nothing there to find
                    for word in 1..=64 {
                        wr32(crate::thumb::STACK_TOP - word * 4, 0);
                    }
                    crate::thumb::Cpu::call(0x0809_BB74, &[], &mut TitleHost(title_update, 0, false));
                };
                failures.extend(compare_runs(title_update, &run, &rom, name));
                eprintln!("{name}: {} waits, mode {}", WAITS_SEEN.load(std::sync::atomic::Ordering::Relaxed), rd32(0x0202_1690) as i32);
                assert!(failures.len() < 3, "{failures:#?}");
            }
            assert!(failures.is_empty(), "{failures:#?}");
        }

        #[test]
        fn demo_skip_task_matches_the_rom() {
            let Some(_guard) = setup() else { return };
            let mut failures = Vec::new();
            for case in 0..240u32 {
                let mut next = random_from(6400 + case);
                stage_battle_rewards(case);
                // often while a transition is still under way (they end at every fifth wait)
                let press = 1 + next(8) as usize;
                *KEY_SCRIPT.lock().unwrap() = vec![(press, KEY_START)];
                // some scripts finish before START is pressed
                LEAVE_AT.store(usize::MAX, std::sync::atomic::Ordering::Relaxed);
                wr8(0x0203_0664, if case % 11 == 10 { 0 } else { 1 });
                wr16(0x0300_000E, if case % 5 == 0 { KEY_START } else { 0 });
                wr32(0x0202_1690, if case % 2 == 0 { 10 } else { 3 });
                wr8(0x0202_1698, 1);
                wr8(0x0300_0075, 0);
                // windows to be turned off, and a script task among others to stop
                wr16(0x0300_004C, 0xF140);
                unsafe {
                    ending_modes::start_task(3, 0x080A_67E5);
                    ending_modes::start_task(4, 0x080A_67E5);
                }
                // a transition under way, of each kind in turn, or none
                let kind = if case % 4 == 3 { 0 } else { 0x40 | (1 + next(19)) as u8 };
                wr8(0x0300_5F70, kind);
                let length = next(3) as u8;
                wr8(0x0300_5F71, length);
                wr8(0x0300_5F72, if next(2) == 0 { length } else { length + 1 });
                wr16(0x0300_004E, if next(2) == 0 { 0xFF } else { 0x40 });
                wr16(0x0300_0052, if next(2) == 0 { 16 } else { 3 });
                let run = || unsafe { title_screen::skip_task() };
                let rom = || {
                    crate::thumb::Cpu::call(0x0809_B51C, &[], &mut TitleHost(title_update, 0, false));
                };
                // without a START press the task runs until the script ends
                LEAVE_AT.store(usize::MAX, std::sync::atomic::Ordering::Relaxed);
                failures.extend(compare_runs(title_update, &run, &rom, &format!("case {case} kind {kind:#x}")));
                assert!(failures.len() < 3, "{failures:#?}");
            }
            assert!(failures.is_empty(), "{failures:#?}");
        }

        /// For comparisons of code that does not wait.
        extern "C" fn quiet_update() {
            trace_update();
        }

        /// Lets particles end, so that their slots are used again.
        extern "C" fn particle_update_step() {
            trace_update();
            let wait = UPDATE_TRACE.lock().unwrap().len() as u32;
            if wait % 97 == 0 {
                let sprite = rd32(0x0202_16B0 + (wait / 97 % 5) * 4);
                if sprite != 0 {
                    wr32(sprite, rd32(sprite) & !1);
                }
            }
        }

        #[test]
        fn title_particles_match_the_rom() {
            let Some(_guard) = setup() else { return };
            stage_battle_rewards(3);
            for slot in 0..16 {
                wr32(0x0202_16B0 + slot * 4, 0);
            }
            const WAITS: u32 = 1500;
            let run = || unsafe { title_screen::native_test_run_for_yields(title_screen::particle_emitter, WAITS) };
            let rom = || {
                let result = std::panic::catch_unwind(|| {
                    crate::thumb::Cpu::call(0x0809_B9E4, &[], &mut TitleHost(particle_update_step, WAITS, false));
                });
                assert!(result.is_err_and(|e| e.downcast_ref::<&str>() == Some(&"enough waits")));
            };
            let failure = compare_runs(particle_update_step, &run, &rom, "emitter");
            assert!(failure.is_none(), "{failure:?}");

            // one particle through both phases, as the first sprite of the pool
            let sprite = 0x0300_3FE4;
            for case in 0..40u32 {
                let mut next = random_from(6500 + case);
                wr32(sprite + 0x28, 0x7A00 + next(0x400));
                wr32(sprite + 0x2C, 0x6600 + next(0x300));
                wr32(sprite + 0x30, case % 3);
                wr32(sprite + 0x34, next(0x80).wrapping_sub(0x40));
                let run = || {
                    for _ in 0..8 {
                        unsafe { title_screen::particle_update(sprite) };
                    }
                };
                let rom = || {
                    for _ in 0..8 {
                        crate::thumb::Cpu::call(0x0809_B970, &[sprite, 0, 0], &mut TitleHost(quiet_update, 0, false));
                    }
                };
                let failure = compare_runs(quiet_update, &run, &rom, &format!("particle {case}"));
                assert!(failure.is_none(), "{failure:?}");
            }
        }

        #[test]
        fn battle_window_display_matches_the_rom() {
            let Some(_guard) = setup() else { return };
            for case in 0..200u32 {
                let mut next = random_from(6600 + case);
                stage_battle_rewards(case % 4);
                let begin = [0i32, 1, 0x100, 0x101][next(4) as usize];
                wr8(0x0203_4862, next(4) as u8);
                wr8(0x0203_4868, next(2) as u8);
                wr8(0x0203_EE70, next(2) as u8);
                wr8(0x0203_EE70 + 128, next(2) as u8);
                wr16(0x0300_004C, next(0x10000) as u16);
                wr16(0x0300_004E, 7);
                // sprites to mark, some missing
                for i in 0..20u32 {
                    wr32(0x0203_F400 + i * 8, i << 4);
                }
                let sprite = |i: u32, there: bool| if there { 0x0203_F400 + i * 8 } else { 0 };
                for i in 0..3 {
                    wr32(0x0203_3F40 + i * 4, sprite(16 + i, next(3) != 0));
                }
                let group = if next(4) == 0 { 0 } else { 0x0203_F600 };
                wr32(0x0203_3F3C, group);
                for i in 0..16 {
                    wr32(0x0203_F600 + 12 + i * 4, sprite(i, next(3) != 0));
                }
                let run = || unsafe { title_screen::battle_window_display(begin) };
                let rom = || {
                    crate::thumb::Cpu::call(0x080D_2050, &[begin as u32], &mut TitleHost(quiet_update, 0, false));
                };
                let failure = compare_runs(quiet_update, &run, &rom, &format!("case {case} begin {begin:#x}"));
                assert!(failure.is_none(), "{failure:?}");
            }
        }

        #[test]
        fn viewer_display_controls_match_the_rom() {
            let Some(_guard) = setup() else { return };
            stage_battle_rewards(2);
            wr32(0x0203_2E68, 0x0203_F400);
            wr32(0x0203_2E6C, 0x0203_F408);
            wr32(0x0203_F400, 0x21);
            wr32(0x0203_F408, 0x41);
            wr16(0x0400_0000, 0x1140);
            let run = || unsafe {
                title_screen::destroy_text_arrows();
                title_screen::enable_bg3();
            };
            let rom = || {
                crate::thumb::Cpu::call(0x080E_2F30, &[], &mut RomHost);
                crate::thumb::Cpu::call(0x080E_2F5C, &[], &mut RomHost);
            };
            let failure = compare_runs(quiet_update, &run, &rom, "arrows");
            assert!(failure.is_none(), "{failure:?}");
        }

        #[test]
        fn pilot_ability_lookup_matches_the_rom() {
            let Some(_guard) = setup() else { return };
            const SET: u32 = 0x0203_F700;
            let mut found = 0;
            for case in 0..6000u32 {
                let mut next = random_from(6700 + case);
                let kind = case % 45;
                for slot in 0..10 {
                    wr8(SET + 8 + slot, if next(3) == 0 { kind as u8 } else { next(45) as u8 });
                    wr16(SET + 18 + slot * 2, next(6) as u16);
                }
                // weapon flags, and weapon numbers for the kinds that list them
                let context = if next(2) == 0 { next(32) } else { next(200) };
                let c = unsafe { title_screen::find_ability_value(SET, kind as i32, context as i32) };
                let rom = crate::thumb::Cpu::call(0x080E_74F0, &[SET, kind, context], &mut RomHost) as i32;
                assert_eq!(c, rom, "case {case} kind {kind} context {context}");
                found += u32::from(c != 0);
            }
            assert!(found > 1000);
            assert_eq!(unsafe { title_screen::find_ability_value(0, 3, 1) }, 0);
        }

        #[test]
        fn battle_scene_script_commands_match_the_rom() {
            use battle_scene_commands::*;
            let Some(_guard) = setup() else { return };
            let mut failures = Vec::new();
            for seed in 0..12u32 {
                stage_battle_rewards(seed);
                let side = (seed % 2) as u8;
                let flags = (seed / 2 % 4) as u8;
                let model = [0x71u8, 25, 5, 64, 11, 17][(seed % 6) as usize];
                wr8(0x0203_055E, if seed == 7 { 0xFD } else { (seed % 4) as u8 });
                wr8(0x0203_1748, (seed % 3 == 1) as u8);
                wr8(0x0203_0666, (seed % 4) as u8 % 3);
                wr32(0x0203_1744, 0);
                wr8(0x0203_17D8, if seed % 3 == 0 { 0 } else { 46 + (seed % 3) as u8 });
                wr8(0x0203_17D9, 0);
                let what = |name: &str| format!("seed {seed}: {name}");

                // a pilot with a Zoid, one without, and one nobody has
                let pilot = [1u8, 5, 96, 200][(seed % 4) as usize];
                failures.extend(compare_command(0x080A_321C, load_pilot, &[0, pilot, side, flags], &what("load pilot")));
                failures.extend(compare_command(0x080A_2F68, load_model, &[0, model, (seed / 3 % 2) as u8, side, flags], &what("load model")));
                for layer in 0..3u8 {
                    let equipment = 1 + (seed as u8 + layer) % 5; // there is no artwork for 0
                    failures.extend(compare_command(0x080A_3510, equipment_sprite, &[0, layer, equipment], &what("equipment sprite")));
                }
                failures.extend(compare_command(0x080A_39FC, phalanx, &[46 + (seed % 3) as u8], &what("phalanx")));
                failures.extend(compare_command(0x080A_3A20, speed_lines, &[0], &what("speed lines")));
                // a steady window, a shaking background, or both, to end first
                if seed % 4 == 0 || seed % 4 == 2 {
                    wr8(0x0203_4863, 2);
                }
                if seed % 4 == 1 || seed % 4 == 2 {
                    wr8(0x0203_4869, 1);
                }
                let item = 1 + seed * 7 % 40;
                failures.extend(compare_command(0x080A_3640, play_equipment, &[0, (seed % 4) as u8, item as u8, 0], &what("play equipment")));
                failures.extend(compare_command(0x080A_3704, play_mounted, &[0, (seed % 4) as u8], &what("play mounted")));
                failures.extend(compare_command(0x080A_37E8, play_impact, &[0, item as u8, 0], &what("impact")));
                failures.extend(compare_command(0x080A_38B0, play_model_impact, &[0, model, (seed % 3) as u8], &what("model impact")));

                // two fusion parts in storage, one of them not marked as such
                create_sprites();
                for (slot, wanted) in (0..6u32).map(|s| (s, rd8(0x087A_18E0 + s))).filter(|&(_, w)| w != 0) {
                    let zoid = 0x0202_18E4 + 4 + (20 + slot) * 0x70;
                    wr8(zoid, wanted);
                    wr8(zoid + 1, slot as u8 % 2);
                    wr16(zoid + 4, if slot == 1 { 1 } else { 0x10 });
                }
                failures.extend(compare_command(0x080A_2D40, fuzor, &[0, (seed % 3) as u8, 0, side], &what("fuzor parts")));
            }
            assert!(failures.is_empty(), "{} failures, first: {:#?}", failures.len(), &failures[..failures.len().min(8)]);
        }

        unsafe fn body_callback(address: u32) -> unsafe extern "C" fn(u32) {
            unsafe extern "C" {
                fn func_080E0B1C(group: u32);
                fn func_080E0B74(group: u32);
                fn func_080E0BA8(group: u32);
                fn func_080E0C44(group: u32);
                fn func_080E0CA4(group: u32);
                fn func_080E0D40(group: u32);
                fn func_080E0D8C(group: u32);
                fn func_080E0DE8(group: u32);
                fn func_080E0E44(group: u32);
                fn func_080E0EE0(group: u32);
            }
            match address {
                0x080E_0B1C => func_080E0B1C,
                0x080E_0B74 => func_080E0B74,
                0x080E_0BA8 => func_080E0BA8,
                0x080E_0C44 => func_080E0C44,
                0x080E_0CA4 => func_080E0CA4,
                0x080E_0D40 => func_080E0D40,
                0x080E_0D8C => func_080E0D8C,
                0x080E_0DE8 => func_080E0DE8,
                0x080E_0E44 => func_080E0E44,
                0x080E_0EE0 => func_080E0EE0,
                _ => panic!("not a body callback"),
            }
        }

        #[test]
        fn zoid_body_sprite_callbacks_match_the_rom() {
            let Some(_guard) = setup() else { return };
            const GROUP: u32 = 0x0203_F800;
            // (initialize, update, sprites)
            let zoids: [(u32, Option<u32>, u32); 6] = [
                (0x080E_0B1C, Some(0x080E_0B74), 1), (0x080E_0BA8, Some(0x080E_0C44), 2), (0x080E_0CA4, Some(0x080E_0D40), 2),
                (0x080E_0D8C, None, 1), (0x080E_0DE8, None, 1), (0x080E_0E44, Some(0x080E_0EE0), 2),
            ];
            let host = |address: u32| {
                let function = unsafe { body_callback(address) };
                move || unsafe { function(GROUP) }
            };
            let mut failures = Vec::new();
            for (initialize, update, sprites) in zoids {
                for mirrored in [0u32, 2] {
                    unsafe { clear_sprite_pools() };
                    for i in 0..0xA0 {
                        wr8(GROUP + i, 0);
                    }
                    wr32(GROUP, 1 | mirrored);
                    wr32(GROUP + 0x8C, 77);
                    let run = host(initialize);
                    failures.extend(compare_with_rom(&run, initialize, &[GROUP]).map(|d| format!("{initialize:#x} {mirrored}: {d}")));
                    run();
                    let Some(update) = update else { continue };
                    let run = host(update);
                    for animation in [0u32, 1] {
                        wr32(GROUP + 0x90, animation);
                        for phase in [0u32, 1, 2, 255] {
                            for ended in 0..1 << sprites {
                                wr32(GROUP + 0x8C, phase);
                                for i in 0..sprites {
                                    let sprite = rd32(GROUP + 12 + i * 4);
                                    assert!(sprite != 0, "{initialize:#x} made no sprite {i}");
                                    wr32(sprite, (rd32(sprite) & !4) | 8 | if ended >> i & 1 != 0 { 4 } else { 0 });
                                }
                                failures.extend(compare_with_rom(&run, update, &[GROUP]).map(|d| format!("{update:#x} {mirrored} phase {phase} ended {ended}: {d}")));
                            }
                        }
                    }
                }
            }
            assert!(failures.is_empty(), "{} failures, first: {:#?}", failures.len(), &failures[..failures.len().min(8)]);
        }

        /// The screen transition ends after a few waits and the camera a while later.
        extern "C" fn combination_update() {
            if ROM_SIDE.load(std::sync::atomic::Ordering::Relaxed) {
                rom_update();
            } else {
                host_update();
            }
            let n = UPDATE_TRACE.lock().unwrap().len();
            assert!(n < 3000, "the animation never finishes");
            if n >= 24 {
                wr8(0x0300_5F70, 0);
            }
            wr8(0x0203_2F62, (n >= 40) as u8);
        }

        /// Six units a side, as a battle holds them, with their sprites.
        fn stage_combination_units(models: [u8; 6]) {
            for offset in 0..0x2800 {
                wr8(BATTLE_STATE + offset, 0);
            }
            for side in 0..2u32 {
                for slot in 0..6u32 {
                    let unit = unit_addr(side, slot);
                    let model = models[((slot + side) % 6) as usize];
                    wr8(unit, model);
                    wr8(unit + 1, (slot % 2) as u8);
                    if model != 0 {
                        wr8(unit + 56, rd8(0x087A_FCC4 + u32::from(model) * 56 + 2));
                    }
                }
            }
            create_sprites();
            unsafe extern "C" {
                #[link_name = "func_080BAF2C"]
                fn configure(model: u8, palette: u8, size: u8, side: u8, unit: u8, x: i32, z: i32);
            }
            // on screen, as they are during a battle
            for side in 0..2u8 {
                for slot in 0..6u8 {
                    let unit = unit_addr(u32::from(side), u32::from(slot));
                    if rd8(unit) != 0 {
                        unsafe { configure(rd8(unit), rd8(unit + 1), rd8(unit + 56), side, slot, 0, 0) };
                    }
                }
            }
        }

        #[test]
        fn battle_combination_animations_match_the_rom() {
            unsafe extern "C" {
                #[link_name = "func_080C2DB0"]
                fn reset_presentation();
                #[link_name = "func_080C2DD0"]
                fn departure(side: u8);
                #[link_name = "func_080C3050"]
                fn arrival(side: u8);
            }
            let Some(_guard) = setup() else { return };
            let mut failures = Vec::new();
            for i in 0..6 {
                wr8(0x0203_2F7C + i, 3);
            }
            failures.extend(compare_with_rom(&|| unsafe { reset_presentation() }, 0x080C_2DB0, &[]));

            // each slot: 0x80 stays, 0xFF becomes the combined Zoid, else merges into that slot
            let casts: [[u8; 6]; 4] = [
                [0xFF, 0, 0x80, 0x80, 0x80, 0x80],
                [0x80, 0x80, 4, 0x80, 0xFF, 4],
                [3, 3, 3, 0xFF, 3, 3],
                [1, 0xFF, 0x80, 4, 0xFF, 0x80],
            ];
            for (case, cast) in casts.into_iter().enumerate() {
                for side in 0..2u8 {
                    let story = (case + usize::from(side)) % 2 == 0;
                    let large = (1..150u8).find(|&m| rd8(0x087A_FCC4 + u32::from(m) * 56 + 2) == 4).unwrap_or(25);
                    stage_combination_units([25, large, 11, 64, 17, 113]);
                    // a destroyed unit and an empty slot among the bystanders
                    let bystanders: Vec<u32> = (0..6).filter(|&s| cast[s as usize] == 0x80).collect();
                    if let Some(&slot) = bystanders.first() {
                        wr16(unit_addr(u32::from(side), slot) + 4, 8);
                    }
                    for (slot, part) in cast.into_iter().enumerate() {
                        wr8(0x0203_2F7C + slot as u32, part);
                    }
                    wr8(0x0203_0664, story as u8);
                    wr32(0x0300_33DC, [50, 90, 150, 121][case]);
                    let what = format!("cast {case} side {side}");
                    failures.extend(compare_waiting(combination_update, &|| unsafe { departure(side) }, 0x080C_2DD0, &[u32::from(side)], &format!("{what} departure")));
                    wr32(0x0300_33DC, [150, 91, 70, 89][case]);
                    failures.extend(compare_waiting(combination_update, &|| unsafe { arrival(side) }, 0x080C_3050, &[u32::from(side)], &format!("{what} arrival")));
                }
            }
            assert!(failures.is_empty(), "{} failures, first: {:#?}", failures.len(), &failures[..failures.len().min(8)]);
        }

        /// Everything a fusion cutscene waits for happens every so often.
        static SCENE_WAIT_CAP: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(3000);

        extern "C" fn fusion_update() {
            if ROM_SIDE.load(std::sync::atomic::Ordering::Relaxed) {
                rom_update();
            } else {
                host_update();
            }
            let n = UPDATE_TRACE.lock().unwrap().len();
            assert!(n < SCENE_WAIT_CAP.load(std::sync::atomic::Ordering::Relaxed), "the cutscene never finishes");
            if n % 17 == 9 {
                wr8(0x0300_5F70, 0);
            }
            if n % 29 == 7 {
                wr8(0x0203_3FD0, 0);
            } else if n % 29 == 10 {
                wr8(0x0203_3FD0, 1); // still playing when the screen starts to cover it
            }
            wr8(0x0300_5F72, rd8(0x0300_5F71).wrapping_sub((n % 5 != 0) as u8));
            wr8(0x0203_2F62, (n % 13 == 5) as u8);
        }

        /// Scenes that keep a polygon list on the stack hand its address to the display:
        /// the ROM's is in IWRAM and the host's is not, so that word is left out.
        static STACK_POLYGONS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

        /// Where a camera task (which is not running here) would have the camera by now.
        /// The wave task (not running in these tests) ends the scene's spreading phase.
        static WAVE_ENDS_AT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        /// The streak task (not running here) counts its streaks.
        static STREAK_COUNTER: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        static PRESS_A: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        static CAMERA_PACE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

        extern "C" fn scene_update() {
            let pace = CAMERA_PACE.load(std::sync::atomic::Ordering::Relaxed);
            if pace != 0 {
                let wait = UPDATE_TRACE.lock().unwrap().len() as u32;
                wr32(0x0300_0054, wait.saturating_sub(100).saturating_mul(pace).min(0x1000));
            }
            if STACK_POLYGONS.load(std::sync::atomic::Ordering::Relaxed) {
                wr32(0x0300_5F0C, 0);
            }
            fusion_update();
            let ends = WAVE_ENDS_AT.load(std::sync::atomic::Ordering::Relaxed);
            if ends != 0 && UPDATE_TRACE.lock().unwrap().len() >= ends && rd8(0x0203_21A0) == 1 {
                wr8(0x0203_21A0, 2);
            }
            if STREAK_COUNTER.load(std::sync::atomic::Ordering::Relaxed) {
                wr32(0x0203_1C10, (UPDATE_TRACE.lock().unwrap().len() as u32 * 2).min(300));
            }
            // scenes with captions wait for the player
            if PRESS_A.load(std::sync::atomic::Ordering::Relaxed) {
                wr16(0x0300_000E, if UPDATE_TRACE.lock().unwrap().len() % 11 == 3 { KEY_A } else { 0 });
            }
        }

        /// An update for scene tasks: queued palette copies are replaced by what they
        /// would copy (the source of the task's own buffer lies on the stack, and so
        /// at a different address on the host).
        extern "C" fn task_update() {
            for entry in 0..16u32 {
                let queued = 0x0300_5DE8 + entry * 16;
                // only the palette copies these tasks queue
                if rd32(queued) == 1 && rd32(queued + 8) == 0x0500_0200 && rd32(queued + 12) == 32 {
                    let (source, bytes) = (rd32(queued + 4), rd32(queued + 12));
                    let digest = (0..bytes).fold(0u32, |h, i| h.wrapping_mul(31).wrapping_add(rd8(source + i) as u32 + 1));
                    wr32(queued + 4, digest);
                    wr32(queued, 0x101); // done: still pending, but not to be digested again
                }
            }
            host_update();
        }

        /// A task that never returns, run in C and in the ROM for `waits` waits.
        fn compare_endless_task(task: unsafe extern "C" fn(), rom_address: u32, waits: u32, what: &str) -> Option<String> {
            let run = || unsafe { title_screen::native_test_run_for_yields(task, waits) };
            let rom = || {
                let result = std::panic::catch_unwind(|| {
                    crate::thumb::Cpu::call(rom_address, &[], &mut TitleHost(task_update, waits, false));
                });
                assert!(result.is_err_and(|e| e.downcast_ref::<&str>() == Some(&"enough waits")));
            };
            compare_runs(task_update, &run, &rom, what)
        }

        #[test]
        fn scene_tasks_match_the_rom() {
            unsafe extern "C" {
                #[link_name = "func_080A6E14"]
                fn red_pulse();
                #[link_name = "func_080A876C"]
                fn alpha_pulse();
                #[link_name = "func_080A829C"]
                fn streak_emitter();
                #[link_name = "func_080A8FAC"]
                fn wave_task();
            }
            let Some(_guard) = setup() else { return };
            let mut failures = Vec::new();
            for seed in 0..4u32 {
                let mut next = random_from(7000 + seed);
                stage_battle_rewards(seed);
                for colour in 0..16 {
                    wr16(0x0500_0200 + colour * 2, next(0x8000) as u16);
                }
                failures.extend(compare_endless_task(red_pulse, 0x080A_6E14, 70, &format!("red pulse {seed}")));
                stage_battle_rewards(seed);
                failures.extend(compare_endless_task(alpha_pulse, 0x080A_876C, 70, &format!("alpha pulse {seed}")));
                stage_battle_rewards(seed);
                wr8(0x0203_3F36, (seed % 2) as u8);
                failures.extend(compare_endless_task(streak_emitter, 0x080A_829C, 500, &format!("streaks {seed}")));
                stage_battle_rewards(seed);
                wr8(0x0203_21A0, [0, 1, 1, 2][seed as usize]);
                wr8(0x0203_1C99, (seed % 2) as u8);
                wr32(0x0203_219C, [0x6000u32, 0x1234, 0xFFFF_F000, 0x40][seed as usize]);
                failures.extend(compare_endless_task(wave_task, 0x080A_8FAC, 300, &format!("wave {seed}")));
            }
            assert!(failures.is_empty(), "{failures:#?}");
        }

        #[test]
        fn projected_sprite_callbacks_match_the_rom() {
            unsafe extern "C" {
                #[link_name = "func_080A6DB0"]
                fn bobbing(sprite: u32);
                #[link_name = "func_080BAE60"]
                fn half_scale(sprite: u32);
            }
            let Some(_guard) = setup() else { return };
            const CAMERA: u32 = 0x0300_33C4;
            const SPRITE: u32 = 0x0203_F400;
            let mut failures = Vec::new();
            for case in 0..300u32 {
                let mut next = random_from(7100 + case);
                stage_battle_rewards(case % 3);
                // a camera that sees most points, sometimes not at all
                wr32(CAMERA, next(0x4000));
                wr32(CAMERA + 4, next(0x4000));
                wr32(CAMERA + 8, next(0x2000));
                wr32(CAMERA + 0x14, 100 + next(40));
                wr32(CAMERA + 0x18, 60 + next(40));
                wr32(CAMERA + 0x1C, if case % 17 == 0 { 0 } else { 0x40 + next(0x600) });
                for i in 0..9 {
                    wr16(CAMERA + 0x40 + i * 2, [0x100u16, 0, 0, 0, 0x100, 0, 0, 0, 0x100][i as usize].wrapping_add(next(0x60) as u16).wrapping_sub(0x30));
                }
                wr32(CAMERA + 0x60, if case % 13 == 0 { 0x200 } else { 0x40000 });
                wr32(SPRITE, 0x21 | if case % 2 == 0 { 0x20000 } else { 0 });
                wr32(SPRITE + 40, next(0x8000));
                wr32(SPRITE + 44, next(0x4000));
                wr32(SPRITE + 48, next(0x8000));
                wr16(SPRITE + 52, next(0x400) as u16);
                wr16(SPRITE + 54, 0);
                let (c, rom_address): (unsafe extern "C" fn(u32), u32) = if case % 2 == 0 { (bobbing, 0x080A_6DB0) } else { (half_scale, 0x080B_AE60) };
                let run = || {
                    for _ in 0..3 {
                        unsafe { c(SPRITE) };
                    }
                };
                let rom = || {
                    for _ in 0..3 {
                        crate::thumb::Cpu::call(rom_address, &[SPRITE], &mut TitleHost(quiet_update, 0, false));
                    }
                };
                failures.extend(compare_runs(quiet_update, &run, &rom, &format!("case {case}")));
                assert!(failures.len() < 3, "{failures:#?}");
            }
            assert!(failures.is_empty(), "{failures:#?}");
        }

        /// The story scenes that EventCallSceneFunction runs by number.
        #[test]
        fn story_scenes_match_the_rom() {
            unsafe extern "C" {
                #[link_name = "func_080A53B0"]
                fn call_scene_function(slot: u8, cursor: *mut *const u8) -> i32;
            }
            let Some(_guard) = setup() else { return };
            SCENE_WAIT_CAP.store(3000, std::sync::atomic::Ordering::Relaxed);
            let mut failures = Vec::new();
            let mut run = |scene: u8, seed: u32, stage: &dyn Fn(u32)| {
                stage_battle_rewards(seed);
                wr8(0x0300_0074, 1);
                stage(seed);
                STACK_POLYGONS.store(scene == 1, std::sync::atomic::Ordering::Relaxed);
                WAVE_ENDS_AT.store(if scene == 9 { 500 } else { 0 }, std::sync::atomic::Ordering::Relaxed);
                STREAK_COUNTER.store(scene == 7, std::sync::atomic::Ordering::Relaxed);
                PRESS_A.store(matches!(scene, 2 | 3 | 5 | 6 | 7 | 8 | 10), std::sync::atomic::Ordering::Relaxed);
                CAMERA_PACE.store(if scene == 5 || scene == 6 || scene == 7 { 0x40 } else { 0 }, std::sync::atomic::Ordering::Relaxed);
                let what = format!("scene {scene} seed {seed}");
                failures.extend(compare_command_with(scene_update, 0x080A_53B0, call_scene_function, &[0, scene], &what));
            };
            for seed in 0..6 {
                // a map of some size, the camera somewhere on it
                run(0, seed, &|seed| {
                    wr16(0x0203_24A4, [20, 40, 16, 30, 17, 25][seed as usize]);
                    wr16(0x0203_24A6, [15, 30, 10, 12, 11, 40][seed as usize]);
                    for (i, v) in [0x1000u32, 0x1400, 0, 0xF000 * 2, 0x2800 * seed].into_iter().enumerate().take(4) {
                        wr32(0x0300_0054 + i as u32 * 4, v);
                    }
                });
            }
            for seed in 0..2 {
                run(1, seed, &|_| {});
            }
            for seed in 0..2 {
                run(5, seed, &|_| {});
            }
            for seed in 0..2 {
                run(6, seed, &|_| {});
            }
            for seed in 0..2 {
                run(7, seed, &|_| {});
            }
            for seed in 0..2 {
                run(10, seed, &|seed| {
                    for colour in 0..16 {
                        wr16(0x0500_0220 + colour * 2, (seed * 0x2468 + colour * 0x0B17) as u16 & 0x7FFF);
                    }
                });
            }
            for seed in 0..2 {
                run(8, seed, &|seed| {
                    for colour in 0..16 {
                        wr16(0x0500_0200 + colour * 2, (seed * 0x3141 + colour * 0x0C65) as u16 & 0x7FFF);
                    }
                });
            }
            for seed in 0..2 {
                run(3, seed, &|seed| {
                    for colour in 0..16 {
                        wr16(0x0500_0200 + colour * 2, (seed * 0x1D2B + colour * 0x0971) as u16 & 0x7FFF);
                        wr16(0x0500_0220 + colour * 2, (seed * 0x0F3D + colour * 0x0B45) as u16 & 0x7FFF);
                    }
                });
            }
            for seed in 0..2 {
                run(9, seed, &|seed| {
                    wr8(0x0203_2B9C, 0);
                    wr32(0x0203_219C, 0x1000 * seed);
                });
            }
            for seed in 0..2 {
                run(2, seed, &|seed| {
                    for colour in 0..16 {
                        wr16(0x0500_0200 + colour * 2, (seed * 0x1357 + colour * 0x0A53) as u16 & 0x7FFF);
                    }
                });
            }
            assert!(failures.is_empty(), "{} failures, first: {:#?}", failures.len(), &failures[..failures.len().min(8)]);
        }

        #[test]
        fn fusing_zoids_in_a_story_battle_matches_the_rom() {
            unsafe extern "C" {
                #[link_name = "func_080A53EC"]
                fn combine(slot: u8, cursor: *mut *const u8) -> i32;
            }
            let Some(_guard) = setup() else { return };
            // (combined model, units of the side before the fusion)
            let cases: [(u8, [u8; 6]); 17] = [
                (71, [70, 25, 70, 83, 11, 83]),
                (71, [25, 70, 5, 11, 83, 0]),
                (118, [115, 115, 115, 127, 127, 127]),
                (128, [119, 120, 25, 121, 122, 5]),
                (128, [25, 120, 119, 5, 122, 121]),
                (129, [123, 124, 123, 125, 126, 125]),
                (130, [119, 120, 122, 124, 125, 126]),
                (130, [119, 120, 122, 124, 125, 25]),
                (131, [119, 120, 25, 5, 11, 17]),
                (131, [25, 119, 120, 120, 119, 5]),
                (131, [25, 5, 11, 17, 119, 120]),
                (131, [25, 5, 11, 119, 120, 17]),
                (151, [123, 126, 25, 5, 11, 17]),
                (151, [25, 5, 11, 17, 126, 123]),
                (151, [5, 126, 123, 123, 126, 5]),
                (25, [119, 120, 119, 120, 119, 120]),
                // two pairs that share a Zoid
                (131, [120, 119, 120, 5, 11, 17]),
            ];
            let mut failures = Vec::new();
            for (i, (model, units)) in cases.into_iter().enumerate() {
                let side = (i % 2) as u8;
                stage_battle_rewards(i as u32);
                // side 1 is staged one place round
                let mut models = units;
                if side == 1 {
                    for k in 0..6 {
                        models[k] = units[(k + 5) % 6];
                    }
                }
                stage_combination_units(models);
                wr8(0x0203_0664, (i % 3 == 0) as u8);
                wr32(0x0300_33DC, 100);
                wr8(0x0203_055D, (i % 4) as u8);
                wr8(0x0203_3F34, 1);
                wr8(0x0202_18E4 + 0x6809, (i % 2) as u8);
                let pilot = if i % 5 == 0 { 75 } else { 1 + i as u8 };
                failures.extend(compare_command_with(fusion_update, 0x080A_53EC, combine, &[0, model, pilot, side], &format!("case {i}, model {model}")));
            }
            assert!(failures.is_empty(), "{} failures, first: {:#?}", failures.len(), &failures[..failures.len().min(8)]);
        }

        /// The ROM's wave task never returns; after six frames its loop branch becomes
        /// a return.
        extern "C" fn wave_update() {
            trace_update();
            if UPDATE_TRACE.lock().unwrap().len() == 6 {
                wr16(0x080A_795E, 0xBDF0);
            }
        }

        #[test]
        fn the_background_scroll_scene_matches_the_rom() {
            unsafe extern "C" {
                #[link_name = "func_080A53B0"]
                fn call_scene_function(slot: u8, cursor: *mut *const u8) -> i32;
                fn WriteWaveScrollLines(phase: u8);
                #[link_name = "func_080ECD5C"]
                fn call_function(address: usize) -> i32;
            }
            let Some(_guard) = setup() else { return };
            let mut failures = Vec::new();
            for seed in 0..2u32 {
                stage_battle_rewards(seed);
                wr8(0x0300_0074, 1);
                failures.extend(compare_command_with(fusion_update, 0x080A_53B0, call_scene_function, &[0, 4], &format!("scene {seed}")));
            }

            for page in 0..2u8 {
                wr8(0x0203_198D, page);
                for i in 0..320 {
                    wr16(0x0203_198E + i * 2, 0x1111);
                }
                let start = capture_memory();
                UPDATE_TRACE.lock().unwrap().clear();
                for phase in 0..6 {
                    unsafe { WriteWaveScrollLines(phase) };
                    trace_update();
                }
                let (c_trace, c_end) = (UPDATE_TRACE.lock().unwrap().clone(), capture_memory());
                restore_memory(&start);
                UPDATE_TRACE.lock().unwrap().clear();
                let branch = rd16(0x080A_795E);
                assert_eq!(branch, 0xE7DB, "the wave task's loop branch");
                on_game_stack(&|| {
                    crate::thumb::Cpu::call(0x080A_7914, &[], &mut CommandHost(wave_update));
                });
                wr16(0x080A_795E, branch);
                if *UPDATE_TRACE.lock().unwrap() != c_trace {
                    failures.push(format!("wave page {page}: {:?}", first_difference(&c_end, &capture_memory())));
                }
            }

            // the HBlank routine the scene copies into IWRAM
            for i in 0..80u32 {
                wr8(0x0300_60FC + i, rd8(0x0800_0844 + i));
            }
            for i in 0..320 {
                wr16(0x0203_198E + i * 2, 0x2000 + i as u16);
            }
            for (page, line, expected) in [(0u8, 0u16, 0x2000u16), (0, 77, 0x204D), (1, 0, 0x20A0), (1, 159, 0x213F), (1, 160, 0xBEEF)] {
                wr8(0x0203_198D, page);
                wr16(0x0400_0006, line);
                wr16(0x0400_0012, 0xBEEF);
                unsafe { call_function(0x0300_60FD) };
                assert_eq!(rd16(0x0400_0012), expected, "page {page} line {line}");
            }
            assert!(failures.is_empty(), "{} failures, first: {:#?}", failures.len(), &failures[..failures.len().min(8)]);
        }

        #[test]
        fn partner_effects_match_the_rom() {
            unsafe extern "C" {
                #[link_name = "func_080EA408"]
                fn apply_partner_effects(side: u8, slot: u8);
            }
            let Some(_guard) = setup() else { return };
            let mut failures = Vec::new();
            // every partner effect alone, then mixtures
            for case in 0..90u32 {
                stage_battle_rewards(case);
                let (side, slot) = (case % 2, case % 6);
                let unit = unit_addr(side, slot);
                for kind in 0..10 {
                    wr8(unit + 0xBA + kind, 0);
                    wr16(unit + 0xC4 + kind * 2, 0);
                }
                if case < 50 {
                    wr8(unit + 0xBA, (case % 25 + 1) as u8);
                } else {
                    for kind in 0..10 {
                        wr8(unit + 0xBA + kind, ((case * 7 + kind * 11) % 26) as u8);
                    }
                }
                wr16(unit + 176 + 42, [15, 25, 0, 200][(case / 3 % 4) as usize]);
                for i in 0..6 {
                    let ally = unit_addr(side, i);
                    wr8(ally, [25, 5, 11, 64, 17, 113][((case + i) % 6) as usize]);
                    // a pilot good enough for the Zoid, with a partner
                    wr8(ally + 0x70 + 0x30, 99);
                    wr8(ally + 0x70 + 0x31, (case % 9 != 8) as u8);
                    wr16(ally + 6, if (case + i) % 3 == 0 { 9000 } else { 10 + i as u16 });
                    wr16(ally + 8, if case % 4 == 0 { 900 } else { 2 });
                    if i != slot && (case + i) % 7 == 0 {
                        wr16(ally + 4, 8); // destroyed
                    }
                    // an enemy for the war cry
                    wr16(unit_addr(side ^ 1, i) + 4, if i == (case % 5) || i == 5 { 0 } else { 8 });
                    wr8(unit_addr(side ^ 1, i), 3);
                    wr8(BATTLE_STATE + 0x27A8 + i, i as u8);
                }
                wr8(BATTLE_STATE + 0xA07E + side * 4, [0, 100, 128, 255][(case % 4) as usize]);
                // the recovery field's owner, still hurt after its own healing
                if case % 25 == 11 {
                    wr16(unit + 176 + 42, 15);
                    wr16(unit + 6, 10);
                }
                // already marked, already shielded, already with extra turns
                if case % 50 >= 25 {
                    add(side as i32, slot as i32, -1, 0, 0, 1, 23, 0, 0, 0);
                }
                if case % 3 == 0 {
                    add(side as i32, slot as i32, -1, 0, 0, 1, 21, 40, 0, 0);
                }
                if case % 5 == 0 {
                    add(side as i32, slot as i32, -1, 0, 0, 1, 28, 1, 0, 0);
                }
                let run = || unsafe { apply_partner_effects(side as u8, slot as u8) };
                failures.extend(compare_with_rom(&run, 0x080E_A408, &[side, slot]).map(|d| format!("case {case}: {d}")));
                // and again, as on the unit's next turn
                run();
                failures.extend(compare_with_rom(&run, 0x080E_A408, &[side, slot]).map(|d| format!("case {case} again: {d}")));
            }
            assert!(failures.is_empty(), "{} failures, first: {:#?}", failures.len(), &failures[..failures.len().min(8)]);
        }

        static VIEWER_KEYS: std::sync::Mutex<Vec<u16>> = std::sync::Mutex::new(Vec::new());

        /// Holds the scripted key for each wait; after the last one, presses B.
        extern "C" fn viewer_update() {
            if ROM_SIDE.load(std::sync::atomic::Ordering::Relaxed) {
                rom_update();
            } else {
                host_update();
            }
            let n = UPDATE_TRACE.lock().unwrap().len();
            let keys = VIEWER_KEYS.lock().unwrap();
            assert!(n < keys.len() + 10, "the screen never closes");
            wr16(0x0300_6034, keys.get(n - 1).copied().unwrap_or(0));
            wr16(0x0300_000E, if n >= keys.len() { 2 } else { 0 });
        }

        #[test]
        fn the_battle_status_screen_matches_the_rom() {
            unsafe extern "C" {
                #[link_name = "func_080C8538"]
                fn show_status(side: u8, slot: u8);
                #[link_name = "func_080E9924"]
                fn pilot_display_name(side: u8, pilot: u8) -> u32;
            }
            let Some(_guard) = setup() else { return };
            let mut failures = Vec::new();
            for case in 0..60u32 {
                let mut random = case.wrapping_mul(2_654_435_761).wrapping_add(7);
                let mut next = |limit: u32| {
                    random = random.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                    (random >> 16) % limit
                };
                stage_battle_rewards(case);
                stage_combination_units([25, 5, 11, 64, 17, 113]);
                // how many of the units are gone
                let gone = [0, 3, 6, 8][(case % 4) as usize];
                let (side, slot) = (next(2), next(6));
                for s in 0..2u32 {
                    for u in 0..6u32 {
                        let unit = unit_addr(s, u);
                        let mut flags = if next(10) < gone && !(s == side && u == slot) { 8 } else { 0 };
                        if next(5) == 0 {
                            flags |= 0x40; // stats not shown
                        }
                        wr16(unit + 4, flags);
                        wr16(unit + 6, [5, 20, 4000, 99][next(4) as usize]);
                        wr16(unit + 8, next(200) as u16);
                        wr16(unit + 10, next(200) as u16);
                        wr16(unit + 16, next(60) as u16);
                        for stat in 29..38 {
                            wr16(unit + stat * 2, next(400) as u16);
                        }
                        wr8(unit + 112, [1, 2, 54, 55, 96, 7][next(6) as usize]);
                        wr8(unit + 112 + 0x30, next(99) as u8);
                        for (effect, chance) in [(25, 3), (24, 3), (28, 3), (21, 3)] {
                            if next(chance) == 0 {
                                add(s as i32, u as i32, -1, 0, 0, 1, effect, 5, 0, 0);
                            }
                        }
                    }
                }
                let keys: Vec<u16> = (0..40).map(|_| [0, 0x10, 0x20, 0x40, 0x80, 0x20, 0x10, 0x30, 0x60][next(9) as usize]).collect();
                *VIEWER_KEYS.lock().unwrap() = keys;
                // opened with A, so no direction is held on the first frame
                wr16(0x0300_6034, 0);
                wr16(0x0300_000E, 0);
                let run = || unsafe { show_status(side as u8, slot as u8) };
                failures.extend(compare_waiting(viewer_update, &run, 0x080C_8538, &[side, slot], &format!("case {case}")));
            }
            for flags in [0u8, 0xFF] {
                for i in 0..0x400 {
                    wr8(0x0202_17B4 + i, flags);
                }
                for pilot in 0..=255u8 {
                    for side in 0..2u8 {
                        let c = unsafe { pilot_display_name(side, pilot) };
                        let rom = run_rom(0x080E_9924, &[u32::from(side), u32::from(pilot)]);
                        if c != rom && failures.len() < 20 {
                            failures.push(format!("name {side},{pilot}: C {c:#x}, ROM {rom:#x}"));
                        }
                    }
                }
            }
            assert!(failures.is_empty(), "{} failures, first: {:#?}", failures.len(), &failures[..failures.len().min(8)]);
        }

        mod window_ui {
            unsafe extern "C" {
                #[link_name = "func_08096FBC"]
                pub fn initialize(bg: i32, cb: i32, text: i32, count: i32, frame: i32, sb: i32, pal: i32, control: i32, cursor: i32, cursor_pal: i32);
                #[link_name = "func_080971AC"]
                pub fn bring_to_front(id: u8);
                #[link_name = "func_08097240"]
                pub fn send_to_back(id: u8);
                #[link_name = "func_080972C8"]
                pub fn request_refresh();
                #[link_name = "func_080972D4"]
                pub fn refresh();
                #[link_name = "func_080979A4"]
                pub fn find_free_tiles(count: u32, out: usize) -> u32;
                #[link_name = "func_08097A2C"]
                pub fn expand_wide_glyph(code: i32, color: i32, top: usize, bottom: usize) -> i32;
                #[link_name = "func_08097C24"]
                pub fn expand_glyph(code: i32, color: i32, tile: usize) -> i32;
                #[link_name = "func_080981F0"]
                pub fn print_at(text: u32, color: u8, id: u8, column: u16, row: u16);
                #[link_name = "func_08098248"]
                pub fn print(text: u32, color: u8, id: u8);
                #[link_name = "func_08098514"]
                pub fn open(id: i32, x: i32, y: i32, width: i32, height: i32, flags: i32);
                #[link_name = "func_080986B4"]
                pub fn clear(id: u8);
                #[link_name = "func_08098754"]
                pub fn close(id: i32);
                #[link_name = "func_08098834"]
                pub fn clear_list(id: u8);
                #[link_name = "func_080988C8"]
                pub fn append_item(id: i32, text: usize);
                #[link_name = "func_080989EC"]
                pub fn replace_item(id: i32, item: i32, text: usize);
            }
        }

        const WINDOW_POOL: u32 = 0x0200_A8A0;
        const TEXT_SCRATCH: u32 = 0x0203_F000;

        fn random_from(seed: u32) -> impl FnMut(u32) -> u32 {
            let mut state = seed.wrapping_mul(2_654_435_761).wrapping_add(7);
            move |limit| {
                state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                (state >> 16) % limit
            }
        }

        fn initialize_windows(args: [i32; 10]) {
            let [a, b, c, d, e, f, g, h, i, j] = args;
            // the fills read locals, which the copy shims only follow inside GBA memory
            on_game_stack(&|| unsafe { window_ui::initialize(a, b, c, d, e, f, g, h, i, j) });
        }

        #[test]
        fn window_setup_and_tile_allocation_match_the_rom() {
            let Some(_guard) = setup() else { return };
            for (case, args) in [
                [0, 2, 1, 0x1FF, 0x200, 31, 15, 0, 0x3F0, 15],
                [1, 2, 0x80, 0x340, 0x3C0, 2, 14, 0, 0x3E6, 15],
                [3, 3, 0, 0x1C0, 0x1C0, 1, 14, 0x4000, 0x3E6, 3],
            ].into_iter().enumerate() {
                for i in 0..0x2000 {
                    wr8(0x0200_A880 + i, 0x5A);
                }
                for i in 0..32 {
                    wr8(0x0300_0054 + i, 0x5A); // background scroll positions
                }
                let c = move || initialize_windows(args);
                let words: Vec<u32> = args.iter().map(|&a| a as u32).collect();
                assert_eq!(compare_with_rom(&c, 0x0809_6FBC, &words), None, "setup {case}");
            }
            let mut next = random_from(1);
            for case in 0..300 {
                for w in 0..32 {
                    // mostly taken, so that a search runs a long way
                    let bits = [0xFFFF_FFFF, 0xFFFF_FFFF, 0, 0x7FFF_FFFF, 0xF0F0_F0F0, 1][next(6) as usize];
                    wr32(0x0200_DD90 + w * 4, bits);
                }
                wr32(0x0202_1658, [0x40, 0x200, 0x400][next(3) as usize]);
                let count = next(9);
                let before = capture_memory();
                let ours = unsafe { window_ui::find_free_tiles(count, TEXT_SCRATCH as usize) };
                let after = capture_memory();
                restore_memory(&before);
                let theirs = run_rom(0x0809_79A4, &[count, TEXT_SCRATCH]);
                assert_eq!((ours, first_difference(&after, &capture_memory())), (theirs, None), "search {case}");
            }
        }

        /// Fills the window state (0x03005EE0..0x03005F80) with plausible random values.
        fn random_window_state(next: &mut impl FnMut(u32) -> u32) {
            for address in 0x0300_5EE0..0x0300_5F80u32 {
                wr8(address, next(256) as u8);
            }
            for address in 0x0200_0000..0x0200_0A00u32 {
                wr8(address, next(256) as u8);
            }
            wr8(0x0300_5F12, next(2) as u8);
            wr8(0x0300_5F10, next(2) as u8);
            wr8(0x0300_5F11, next(2) as u8);
            wr16(0x0300_5EF4, next(300) as u16);
            wr8(0x0300_5EE8, (next(7) | if next(2) == 0 { 8 } else { 0 }) as u8);
            wr8(0x0300_5EF7, (next(7) | if next(2) == 0 { 8 } else { 0 }) as u8);
        }

        #[test]
        fn simple_window_shapes_match_the_rom() {
            let Some(_guard) = setup() else { return };
            let mut failures = Vec::new();
            for seed in 0..200u32 {
                let mut next = random_from(seed + 5000);
                random_window_state(&mut next);
                let before = capture_memory();
                let cases: [(&str, u32, Vec<u32>, &dyn Fn()); 3] = [
                    ("chevron", 0x0809_5EE4, vec![], &|| unsafe { window_shapes::chevron() }),
                    ("square", 0x0809_66B4, vec![next(240), next(160), next(100)], &|| ()),
                    ("registers", 0x0809_6080, vec![next(2)], &|| ()),
                ];
                for (name, rom, args, c) in cases {
                    restore_memory(&before);
                    match name {
                        "square" => unsafe { window_shapes::square(args[0] as i32, args[1] as i32, args[2] as i32) },
                        "registers" => unsafe { window_shapes::update_registers(args[0] as u8) },
                        _ => c(),
                    }
                    let ours = capture_memory();
                    restore_memory(&before);
                    run_rom(rom, &args);
                    if let Some(difference) = first_difference(&ours, &capture_memory()) {
                        failures.push(format!("{name} seed {seed}: {difference}"));
                    }
                }
            }
            assert!(failures.is_empty(), "{} failures, first: {:#?}", failures.len(), &failures[..failures.len().min(6)]);
        }

        #[test]
        fn scanline_window_builders_match_the_rom() {
            let Some(_guard) = setup() else { return };
            let mut failures = Vec::new();
            for seed in 0..300u32 {
                let mut next = random_from(seed + 9000);
                random_window_state(&mut next);
                // two row tables of (left, right) pairs for the scaled windows
                for table in 0..2u32 {
                    let at = 0x0200_1000 + table * 0x400;
                    for row in 0..0x100u32 {
                        let left = next(300) as i32 - 30;
                        let right = if next(4) == 0 { left - next(20) as i32 } else { left + next(260) as i32 };
                        wr16(at + row * 4, left as u16);
                        wr16(at + row * 4 + 2, right as u16);
                    }
                    wr32(0x0300_5F04 + table * 4, if next(5) == 0 { 0 } else { at });
                    wr16(0x0300_5EEA + table * 2, if next(5) == 0 { 0 } else { next(0x400) as u16 });
                    wr16(0x0300_5EEE + table * 2, if next(5) == 0 { 0 } else { next(0x400) as u16 });
                }
                // polygons ending in a zero count
                let mut at = 0x0201_0000;
                for _ in 0..next(4) {
                    let count = 3 + next(4);
                    wr16(at, count as u16);
                    for vertex in 0..count {
                        wr16(at + 2 + vertex * 4, (next(340) as i32 - 50) as u16);
                        wr16(at + 4 + vertex * 4, (next(240) as i32 - 40) as u16);
                    }
                    at += 2 + count * 4;
                }
                wr16(at, 0);
                wr32(0x0300_5F0C, 0x0201_0000);
                wr8(0x0300_5EF2, next(256) as u8);
                let before = capture_memory();
                let cases: [(&str, u32, unsafe extern "C" fn()); 3] = [
                    ("scaled", 0x0809_570C, window_shapes::scaled),
                    ("polygon", 0x0809_5864, window_shapes::polygon),
                    ("rotating split", 0x0809_5B84, window_shapes::rotating_split),
                ];
                for (name, rom, c) in cases {
                    restore_memory(&before);
                    unsafe { c() };
                    let ours = capture_memory();
                    restore_memory(&before);
                    run_rom(rom, &[]);
                    if let Some(difference) = first_difference(&ours, &capture_memory()) {
                        failures.push(format!("{name} seed {seed}: {difference}"));
                    }
                }
            }
            assert!(failures.is_empty(), "{} failures, first: {:#?}", failures.len(), &failures[..failures.len().min(8)]);
        }

        #[test]
        fn screen_transition_frames_match_the_rom() {
            let Some(_guard) = setup() else { return };
            let mut failures = Vec::new();
            for seed in 0..1500u32 {
                let mut next = random_from(seed + 31_000);
                random_window_state(&mut next);
                for address in 0x0200_0B40..0x0200_2900u32 {
                    wr8(address, next(256) as u8);
                }
                let kind = 1 + next(18);
                let duration = 1 + next(40);
                let progress = if next(3) == 0 { duration } else { next(duration + 1) };
                wr8(0x0300_5F70, (kind | if next(2) == 0 { 0x40 } else { 0 } | if next(2) == 0 { 0x80 } else { 0 }) as u8);
                wr8(0x0300_5F71, duration as u8);
                wr8(0x0300_5F72, progress as u8);
                wr16(0x0300_5F74, next(240) as u16);
                wr16(0x0300_5F76, next(160) as u16);
                wr8(0x0300_5F7A, next(2) as u8);
                let before = capture_memory();
                unsafe { window_shapes::transition_frame() };
                let ours = capture_memory();
                restore_memory(&before);
                run_rom(0x0809_6774, &[]);
                if let Some(difference) = first_difference(&ours, &capture_memory()) {
                    failures.push(format!("kind {kind} {progress}/{duration} flags {:#x}: {difference}", before[0x0100_0000 - 0x0100_0000 + 0x40000 + 0x5F70]));
                }
            }
            assert!(failures.is_empty(), "{} failures, first: {:#?}", failures.len(), &failures[..failures.len().min(8)]);
        }

        /// The ROM's own sprite update: only the maths is the host's.
        struct PlainRomHost;
        impl crate::thumb::Host for PlainRomHost {
            fn call(&mut self, address: u32, args: [u32; 4]) -> Option<u32> {
                match address {
                    0x080E_CD30 => Some(unsafe { bios_div(args[0] as i32, args[1] as i32) } as u32),
                    0x080E_CD28 => { unsafe { bios_cpu_fast_set(args[0] as usize, args[1] as usize, args[2]) }; Some(0) }
                    0x080E_CD2C => { unsafe { bios_cpu_set(args[0] as usize, args[1] as usize, args[2]) }; Some(0) }
                    _ => None,
                }
            }
            fn call_pointer(&mut self, target: u32, _args: [u32; 4]) -> u32 {
                panic!("a sprite callback at {target:#x}")
            }
        }

        /// A random sprite pool whose frames and animations are in EWRAM.
        fn random_sprite_pool(next: &mut impl FnMut(u32) -> u32) {
            for address in 0x0300_3FE4..0x0300_5BE4u32 {
                wr8(address, 0);
            }
            for address in 0x0300_027C..0x0300_067Cu32 {
                wr8(address, next(256) as u8);
            }
            wr8(0x0300_0075, 1 + next(3) as u8);
            wr32(0x0300_0078, if next(2) == 0 { 0x20 } else { 0 });
            for i in 0..8 {
                wr32(0x0300_0054 + i * 4, (next(0x8000) as i32 - 0x4000) as u32);
            }
            wr8(0x0300_5F70, if next(4) == 0 { 0x80 } else { 0 });
            wr8(0x0203_2B9C, if next(4) == 0 { 1 } else { 0 });
            let sizes = [(8, 8), (8, 16), (8, 32), (16, 8), (16, 16), (16, 32), (32, 8), (32, 16), (32, 32), (32, 64), (64, 32), (64, 64)];
            for address in 0x0203_A000..0x0203_E000u32 {
                wr8(address, 0);
            }
            let mut heap = 0x0203_A000u32;
            let mut allocate = |bytes: u32| { let at = heap; heap += bytes; at };
            let count = 1 + next(14);
            for n in 0..count {
                let sprite = 0x0300_3FE4 + (next(0x80)) * 0x38;
                let frames = allocate(4 * 4);
                for f in 0..4 {
                    let list = allocate(20 * 4);
                    let pieces = 1 + next(3);
                    for p in 0..pieces {
                        let (w, h) = sizes[next(sizes.len() as u32) as usize];
                        let at = list + p * 20;
                        wr16(at, next(0x200) as u16);
                        wr16(at + 2, (next(4) | if next(3) == 0 { next(256) << 8 } else { 0 }) as u16);
                        wr16(at + 4, (next(80) as i32 - 40) as u16);
                        wr16(at + 6, (next(80) as i32 - 40) as u16);
                        wr16(at + 8, w);
                        wr16(at + 10, h);
                        wr16(at + 12, if next(3) == 0 { next(0x300) as u16 } else { 0x100 });
                        wr16(at + 14, if next(3) == 0 { next(0x300) as u16 } else { 0x100 });
                        wr16(at + 16, (next(256) << 8) as u16);
                    }
                    wr16(list + pieces * 20, 0xFFFF);
                    wr32(frames + f * 4, list);
                }
                let animations = allocate(8);
                let mut command_lists = [0u32; 2];
                for a in 0..2 {
                    let commands = allocate(4 * 5);
                    let length = 4;
                    for c in 0..length {
                        wr16(commands + c * 4, next(4) as u16);
                        wr16(commands + c * 4 + 2, 1 + next(4) as u16);
                    }
                    wr16(commands + length * 4, 0xFFFF);
                    wr32(animations + a * 4, commands);
                    command_lists[a as usize] = commands;
                }
                let mut flags = 1 | (next(4) << 4) | (next(4) << 6) | (next(4) << 8) | (next(4) << 10);
                for (bit, odds) in [(8, 5), (0x1000, 3), (0x6000, 2), (0x8000, 3), (0x10000, 3), (0x20000, 6), (0x40000, 2), (0x80000, 4), (0x100000, 5), (0x200000, 6), (0x400000, 4), (0x800000, 3)] {
                    if next(odds) == 0 {
                        flags |= bit;
                    }
                }
                wr32(sprite, flags);
                wr16(sprite + 4, (next(300) as i32 - 30) as u16);
                wr16(sprite + 6, (next(200) as i32 - 30) as u16);
                wr16(sprite + 8, (next(20) as i32 - 10) as u16);
                wr16(sprite + 10, (next(20) as i32 - 10) as u16);
                wr16(sprite + 12, match next(6) { 0 => 0x80, 1 => next(0x300) as u16, 2 if n % 3 == 0 => 0, _ => 0x100 });
                wr16(sprite + 14, next(0x40) as u16);
                wr8(sprite + 16, next(16) as u8);
                wr8(sprite + 17, if next(3) == 0 { next(256) as u8 } else { 0 });
                let animation = next(2);
                let step = next(4);
                wr16(sprite + 18, animation as u16);
                wr16(sprite + 20, step as u16);
                // at the last command, a timer one short of its duration ends the animation
                let timer = if step == 3 && next(2) == 0 { rd16(command_lists[animation as usize] + 14) - 1 } else { next(3) as u16 };
                wr16(sprite + 22, timer);
                wr32(sprite + 24, frames);
                wr32(sprite + 28, animations);
                wr32(sprite + 32, 0x0880_0000 + next(0x1000) * 32);
                wr32(sprite + 36, 0);
            }
        }

        #[test]
        fn sprite_update_and_oam_match_the_rom() {
            let Some(_guard) = setup() else { return };
            let mut failures = Vec::new();
            for seed in 0..400u32 {
                let mut next = random_from(seed + 70_000);
                random_sprite_pool(&mut next);
                let before = capture_memory();
                unsafe { update_sprites_and_build_oam() };
                let ours = capture_memory();
                restore_memory(&before);
                crate::thumb::Cpu::call(0x0809_46A0, &[], &mut PlainRomHost);
                if let Some(difference) = first_difference(&ours, &capture_memory()) {
                    failures.push(format!("seed {seed}: {difference}"));
                }
            }
            assert!(failures.is_empty(), "{} failures, first: {:#?}", failures.len(), &failures[..failures.len().min(8)]);
        }

        #[test]
        fn glyph_expansion_matches_the_rom() {
            let Some(_guard) = setup() else { return };
            let mut codes: Vec<u32> = (0..22).flat_map(|r| {
                let entry = 0x087A_0A98 + r * 8;
                let first = u32::from(rd16(entry));
                [first.wrapping_sub(1), first, (first + u32::from(rd8(entry + 2))).wrapping_sub(1), first + u32::from(rd8(entry + 2))]
            }).collect();
            codes.extend([0, 0x20, 0x8140, 0x829F, 0xFFFF]);
            let tiles = (TEXT_SCRATCH, TEXT_SCRATCH + 0x40);
            let check = |rom: u32, args: &[u32], c: &dyn Fn() -> i32| {
                for i in 0..0x80 {
                    wr8(TEXT_SCRATCH + i, 0xAA);
                }
                let before = capture_memory();
                let ours = c();
                let after = capture_memory();
                restore_memory(&before);
                let theirs = run_rom(rom, args);
                assert_eq!((ours as u32, first_difference(&after, &capture_memory())), (theirs, None), "{rom:#x} {args:x?}");
            };
            for color in 0..7i32 {
                for &code in &codes {
                    let c = || unsafe { window_ui::expand_wide_glyph(code as i32, color, tiles.0 as usize, tiles.1 as usize) };
                    check(0x0809_7A2C, &[code, color as u32, tiles.0, tiles.1], &c);
                }
                for code in 0..256u32 {
                    let c = || unsafe { window_ui::expand_glyph(code as i32, color, tiles.0 as usize) };
                    check(0x0809_7C24, &[code, color as u32, tiles.0], &c);
                }
            }
        }

        /// A string with the controls the game uses, at `address`.
        fn random_text(next: &mut impl FnMut(u32) -> u32, address: u32, list_item: bool) {
            let mut bytes = Vec::new();
            let long = list_item && next(5) == 0;
            for _ in 0..next(if long { 44 } else { 24 }) {
                match next(14) {
                    0 => bytes.extend([1, 1 + next(3) as u8]),
                    1 if !list_item => bytes.push(10),
                    2..=4 => bytes.extend([0x82, 0x4F + next(0x40) as u8]),
                    5 => bytes.extend([0x81, 0x40 + next(0x30) as u8]),
                    6 => bytes.push(b' '),
                    _ => bytes.push(0x21 + next(0x5E) as u8),
                }
            }
            bytes.push(0);
            for (i, &b) in bytes.iter().enumerate() {
                wr8(address + i as u32, b);
            }
        }

        #[test]
        fn window_operations_match_the_rom() {
            let Some(_guard) = setup() else { return };
            let mut failures: std::collections::BTreeMap<&str, String> = Default::default();
            for session in 0..40u32 {
                let mut next = random_from(session + 100);
                for i in 0..0x16000 {
                    wr8(0x0200_A880 + i, 0);
                }
                initialize_windows([0, 2, 1, 0x1FF, 0x200, 31, 15, 0, 0x3F0, 15]);
                let mut items = [0u32; 10];
                let mut open = [false; 10];
                for step in 0..60 {
                    let id = next(4);
                    let slot = id as usize;
                    random_text(&mut next, TEXT_SCRATCH, false);
                    let color = next(3);
                    let (column, row) = (next(6), next(4));
                    let kind = if open[slot] { next(12) } else { 0 };
                    let item = if items[slot] > 0 { next(items[slot]) } else { 0 };
                    let flags = [0u32, 0x40, 0x80, 0xC0][next(4) as usize];
                    let (x, y, w, h) = (next(10), 2 + next(8), 8 + next(12), 4 + 2 * next(4));
                    let (name, rom, args): (&str, u32, Vec<u32>) = match kind {
                        0 => ("open", 0x0809_8514, vec![id, x, y, w, h, flags]),
                        1 => ("clear", 0x0809_86B4, vec![id]),
                        2 => ("close", 0x0809_8754, vec![id]),
                        3 => ("print", 0x0809_8248, vec![TEXT_SCRATCH, color, id]),
                        4 => ("print_at", 0x0809_81F0, vec![TEXT_SCRATCH, color, id, column, row]),
                        5 => ("front", 0x0809_71AC, vec![id]),
                        6 => ("back", 0x0809_7240, vec![id]),
                        7 => ("request", 0x0809_72C8, vec![]),
                        8 => ("refresh", 0x0809_72D4, vec![]),
                        9 if items[slot] < 12 => {
                            random_text(&mut next, TEXT_SCRATCH, true);
                            ("append", 0x0809_88C8, vec![id, TEXT_SCRATCH])
                        }
                        10 if items[slot] > 0 => {
                            random_text(&mut next, TEXT_SCRATCH, true);
                            ("replace", 0x0809_89EC, vec![id, item, TEXT_SCRATCH])
                        }
                        11 => ("clear_list", 0x0809_8834, vec![id]),
                        _ => ("refresh", 0x0809_72D4, vec![]),
                    };
                    if name == "refresh" && next(2) == 0 {
                        // a title tab on one of the windows
                        let record = WINDOW_POOL + id * 0x4D0;
                        if open[slot] {
                            wr32(record, rd32(record) | 8);
                            wr8(record + 0x18, next(4) as u8);
                            wr8(record + 0x19, next(3) as u8);
                            wr8(record + 0x1A, 4 + next(4) as u8);
                        }
                    }
                    // empty the draw queue, which only a frame update would drain
                    for i in 0..0x100 {
                        wr8(0x0300_5DE8 + i, 0);
                    }
                    if name == "clear_list" {
                        wr8(0x0200_DE90 + id * 210, next(200) as u8);
                    }
                    let a = args.clone();
                    let c = move || unsafe {
                        use window_ui as ui;
                        let v = |i: usize| a[i] as i32;
                        match rom {
                            0x0809_8514 => ui::open(v(0), v(1), v(2), v(3), v(4), v(5)),
                            0x0809_86B4 => ui::clear(a[0] as u8),
                            0x0809_8754 => ui::close(v(0)),
                            0x0809_8248 => ui::print(a[0], a[1] as u8, a[2] as u8),
                            0x0809_81F0 => ui::print_at(a[0], a[1] as u8, a[2] as u8, a[3] as u16, a[4] as u16),
                            0x0809_71AC => ui::bring_to_front(a[0] as u8),
                            0x0809_7240 => ui::send_to_back(a[0] as u8),
                            0x0809_72C8 => ui::request_refresh(),
                            0x0809_72D4 => ui::refresh(),
                            0x0809_88C8 => ui::append_item(v(0), a[1] as usize),
                            0x0809_89EC => ui::replace_item(v(0), v(1), a[2] as usize),
                            _ => ui::clear_list(a[0] as u8),
                        }
                    };
                    let before = capture_memory();
                    if let Some(difference) = compare_with_rom(&c, rom, &args) {
                        failures.entry(name).or_insert(format!("session {session} step {step} args {args:x?}: {difference}"));
                        // carry on from what the ROM does
                        restore_memory(&before);
                        run_rom(rom, &args);
                    }
                    match name {
                        "open" => { open[slot] = true; items[slot] = 0; }
                        "close" => open[slot] = false,
                        "append" => items[slot] += 1,
                        "clear_list" => items[slot] = 0,
                        _ => {}
                    }
                }
            }
            assert!(failures.is_empty(), "{failures:#?}");
        }

        /// The ROM's own window code, with sprites kept in the host's pools.
        struct MenuHost;
        impl crate::thumb::Host for MenuHost {
            fn call(&mut self, address: u32, args: [u32; 4]) -> Option<u32> {
                if address == 0x080E_D17C {
                    menu_update();
                    return Some(0);
                }
                RomHost.call(address, args)
            }
            fn call_with_stack(&mut self, address: u32, args: [u32; 4], sp: u32) -> Option<u32> {
                let [a, b, c, d] = args;
                let s = |i: u32| rd32(sp + i * 4);
                match address {
                    0x0809_5114 if a == 0 => Some(0), // a read through null on the GBA
                    0x0809_4484 => Some(unsafe { reward_ui::create_sprite(a, b, c, d as i32, s(0) as i32, s(1), s(2), s(3) as i32, s(4) as i32) }),
                    0x0809_4554 => {
                        unsafe { reward_ui::destroy_sprite(a as usize) };
                        Some(0)
                    }
                    _ => self.call(address, args),
                }
            }
            fn call_pointer(&mut self, target: u32, args: [u32; 4]) -> u32 {
                RomHost.call_pointer(target, args)
            }
        }

        /// The keys held at each wait.
        static MENU_KEY_SCRIPT: std::sync::Mutex<Vec<u16>> = std::sync::Mutex::new(Vec::new());

        /// A frame: redraw, sprites, then the next keys. Once the script runs out,
        /// every way of leaving a menu is pressed in turn.
        extern "C" fn menu_update() {
            unsafe {
                window_ui::refresh();
                update_sprites_and_build_oam();
            }
            trace_update();
            for i in 0..0x100 {
                wr8(0x0300_5DE8 + i, 0); // the copies the frame would have made
            }
            let n = UPDATE_TRACE.lock().unwrap().len();
            assert!(n < 3000, "the menu never closes (rom side {}, phase {:#x})", ROM_SIDE.load(std::sync::atomic::Ordering::Relaxed), rd32(0x0203_0558));
            let keys = MENU_KEY_SCRIPT.lock().unwrap();
            let at = |n: usize| match keys.get(n) {
                Some(&k) => k,
                None => [1, 0, 2, 0, 0x200, 0, 0x100, 0, 8, 0][(n - keys.len()) % 10],
            };
            wr16(0x0300_000C, at(n));
            wr16(0x0300_000E, at(n) & !at(n - 1));
            wr16(0x0300_6034, at(n) & !at(n - 1));
        }

        const MENU_SCRATCH: u32 = 0x0203_E000;

        /// Runs the script bytes on both sides.
        fn compare_menu(script_bytes: &[u8], what: &str) -> Option<String> {
            unsafe extern "C" {
                #[link_name = "func_08098BB4"]
                fn run_menu(script: usize);
            }
            for (i, &b) in script_bytes.iter().chain([0u8].iter()).enumerate() {
                wr8(MENU_SCRATCH + i as u32, b);
            }
            wr16(0x0300_000C, 0);
            wr16(0x0300_000E, 0);
            let c = || unsafe { run_menu(MENU_SCRATCH as usize) };
            let rom = || {
                crate::thumb::Cpu::call(0x0809_8BB4, &[MENU_SCRATCH], &mut MenuHost);
            };
            compare_runs(menu_update, &c, &rom, what)
        }

        fn random_keys(next: &mut impl FnMut(u32) -> u32) {
            let mut keys = Vec::new();
            while keys.len() < 120 {
                let key = [0, 0, 0x40, 0x80, 0x80, 0x40, 0x10, 0x20, 1, 2, 0x100, 0x200, 8, 0xC0, 0x41, 3, 0x201, 0x102, 0x309, 0x20A][next(20) as usize];
                // some held long enough to repeat
                let frames = [1, 1, 2, 3, 20][next(5) as usize];
                keys.extend(std::iter::repeat(key).take(frames));
                keys.push(0);
            }
            *MENU_KEY_SCRIPT.lock().unwrap() = keys;
        }

        fn text_bytes(next: &mut impl FnMut(u32) -> u32, lines: u32, colors: bool) -> Vec<u8> {
            let mut bytes = Vec::new();
            for line in 0..lines {
                let length = if next(8) == 0 { 18 + next(20) } else { 1 + next(8) };
                for _ in 0..length {
                    match next(14) {
                        0 if colors => bytes.extend([1, 1 + next(2) as u8]),
                        1 => bytes.extend([0x82, 0x4F + next(0x40) as u8]),
                        2 => bytes.push(b' '),
                        _ => bytes.push(0x41 + next(26) as u8),
                    }
                }
                if line + 1 < lines || next(4) == 0 {
                    bytes.push(10);
                }
            }
            if next(8) == 0 {
                bytes.extend([1, 2]); // ends on a control code
            }
            bytes.push(0);
            bytes
        }

        #[test]
        fn menu_scripts_match_the_rom() {
            let Some(_guard) = setup() else { return };
            let mut failures: Vec<String> = Vec::new();
            for session in 0..120u32 {
                let mut next = random_from(session + 500);
                unsafe { clear_sprite_pools() };
                for i in 0..0x16000 {
                    wr8(0x0200_A880 + i, 0);
                }
                initialize_windows([0, 2, 1, 0x1FF, 0x200, 31, 15, 0, 0x3F0, 15]);
                let mut check = |bytes: &[u8], what: String| {
                    if failures.len() < 8 {
                        failures.extend(compare_menu(bytes, &what));
                    }
                };

                // a list in window 0 and a plain window 1
                let mut script_bytes = vec![1, 0, 1, 2, 12 + next(6) as u8, [4, 6, 8, 12][next(4) as usize], [8, 8, 8, 9, 10][next(5) as usize]];
                let height = [10, 12][next(2) as usize];
                script_bytes.extend([1, 1, 8, 6, 12 + next(6) as u8, height, [0, 0, 1, 2, 4][next(5) as usize]]);
                let lines = 1 + next(14);
                script_bytes.extend([5, 0]);
                script_bytes.extend(text_bytes(&mut next, lines, true));
                script_bytes.extend([5, 1]);
                script_bytes.extend(text_bytes(&mut next, 2, true));
                script_bytes.push(4);
                random_keys(&mut next);
                check(&script_bytes, format!("session {session} open"));

                for round in 0..3 {
                    random_keys(&mut next);
                    let mut options = next(0x80) as u8;
                    if options & 0x20 != 0 {
                        options |= 1;
                    }
                    for _ in 0..1 + next(5) {
                        if next(4) == 0 {
                            // as when a caller has shortened the list under the cursor
                            wr8(WINDOW_POOL + 0x16, lines as u8 + next(4) as u8);
                            wr8(WINDOW_POOL + 0x14, next(lines + 6) as u8);
                        }
                        check(&[7, 0, options], format!("session {session} round {round} select {options:#x}"));
                    }
                }

                for step in 0..8 {
                    random_keys(&mut next);
                    let id = next(2) as u8;
                    let bytes = match next(11) {
                        0 => vec![2, id],
                        1 => {
                            let mut b = vec![9, 1];
                            b.extend(text_bytes(&mut next, 1, false));
                            b
                        }
                        2 => vec![10, 1],
                        3 => vec![11, 1, next(5) as u8],
                        4 => vec![12],
                        5 => vec![8, 1],
                        6 => vec![13, 1, 1 + next(4) as u8, 1 + next(height as u32 - 8) as u8],
                        7 => {
                            let text = text_bytes(&mut next, 1, true);
                            for (i, &b) in text.iter().enumerate() {
                                wr8(TEXT_SCRATCH + i as u32, b);
                            }
                            wr32(0x0200_A888, TEXT_SCRATCH);
                            vec![6, id]
                        }
                        8 => vec![4, 4],
                        _ => {
                            let mut b = vec![5, 1];
                            b.extend(text_bytes(&mut next, 1, true));
                            b
                        }
                    };
                    check(&bytes, format!("session {session} step {step} {:?}", &bytes[..bytes.len().min(4)]));
                }
                random_keys(&mut next);
                check(&[3, 0, 3, 1, 4], format!("session {session} close"));
            }
            assert!(failures.is_empty(), "{failures:#?}");
        }

        /// Frames for menus that also queue palette copies and sprite groups.
        fn stage_menus(seed: u32) {
            unsafe { clear_sprite_pools() };
            for i in 0..0x16000 {
                wr8(0x0200_A880 + i, 0);
            }
            initialize_windows([0, 2, 1, 0x1FF, 0x200, 31, 15, 0, 0x3F0, 15]);
            *MENU_KEY_SCRIPT.lock().unwrap() = Vec::new();
            wr16(0x0300_000C, 0);
            wr16(0x0300_000E, 0);
            wr16(0x0300_6034, 0);
            let _ = seed;
        }

        /// A stored Zoid with random parts, and its address.
        fn random_zoid(next: &mut impl FnMut(u32) -> u32, slot: u32, model: u32) -> u32 {
            let zoid = 0x0202_18E8 + slot * 0x70;
            for i in 0..0x70 {
                wr8(zoid + i, 0);
            }
            wr8(zoid, model as u8);
            wr8(zoid + 1, next(8) as u8);
            wr8(zoid + 2, next(3) as u8);
            wr16(zoid + 4, next(16) as u16);
            wr16(zoid + 16, next(100) as u16);
            for i in 0..36 {
                wr8(zoid + 18 + i, next(20) as u8);
            }
            for part in 0..8 {
                let id = if next(4) == 0 { 0 } else { 1 + next(120) };
                wr16(zoid + 80 + part * 4, next(0x100) as u16);
                wr16(zoid + 82 + part * 4, id as u16);
            }
            zoid
        }

        /// A waiting function against the ROM, with the ROM's own window code.
        fn compare_screen(c: &dyn Fn(), address: u32, args: &[u32], what: &str) -> Option<String> {
            let rom = || {
                crate::thumb::Cpu::call(address, args, &mut MenuHost);
            };
            compare_runs(menu_update, c, &rom, what)
        }

        #[test]
        fn lab_and_shop_helpers_match_the_rom() {
            let Some(_guard) = setup() else { return };
            unsafe extern "C" {
                #[link_name = "func_080E5E38"]
                fn subtract_cores(core: u8, count: u8) -> i32;
                #[link_name = "func_080E67F0"]
                fn sell_value(slot: u8) -> i32;
                #[link_name = "func_080E5B44"]
                fn change_model(zoid: usize, model: i32, variant: i32);
                #[link_name = "func_0809A35C"]
                fn load_body(model: i32, variant: i32, characters: i32, screen: i32, mirrored: i32, buffer: usize) -> u32;
                #[link_name = "func_080B80CC"]
                fn select_palette(model: i32, variant: i32) -> u8;
                #[link_name = "func_080B8F44"]
                fn draw_power(zoid: usize, pilot: usize);
                #[link_name = "func_080B9080"]
                fn append_optional(zoid: usize, pilot: usize);
                #[link_name = "func_080AC468"]
                fn append_equipment(unused: i32, flags: i32, model: i32);
            }
            let mut failures: Vec<String> = Vec::new();
            let mut next = random_from(900);
            for case in 0..60 {
                stage_menus(case);
                let model = 1 + next(150);
                let zoid_slot = 1 + next(5);
                let zoid = random_zoid(&mut next, zoid_slot, model);
                let slot = (zoid - 0x0202_18E8) / 0x70;
                let pilot = 0x0202_7378 + 64;
                let zoid_address = zoid as usize;

                let core = next(40);
                wr8(0x0202_17FE + core, next(5) as u8);
                let take = next(5);
                let before = capture_memory();
                let ours = unsafe { subtract_cores(core as u8, take as u8) };
                let after = capture_memory();
                restore_memory(&before);
                let theirs = run_rom(0x080E_5E38, &[core, take]);
                assert_eq!((ours as u32, first_difference(&after, &capture_memory())), (theirs, None), "cores {case}");
                assert_eq!(unsafe { sell_value(slot as u8) } as u32, run_rom(0x080E_67F0, &[slot]), "value {case}");

                let into = 1 + next(150);
                let variant = next(8);
                let c = move || unsafe { change_model(zoid_address, into as i32, variant as i32) };
                failures.extend(compare_with_rom(&c, 0x080E_5B44, &[zoid, into, variant]).map(|d| format!("change {case}: {d}")));

                let mirrored = next(2);
                let (characters, screen) = (next(4), next(32));
                let c = move || on_game_stack(&|| unsafe {
                    load_body(model as i32, variant as i32, characters as i32, screen as i32, mirrored as i32, 0x0200_2880);
                });
                let args = [model, variant, characters, screen, mirrored, 0x0200_2880];
                let start = capture_memory();
                let rom = || {
                    crate::thumb::Cpu::call(0x0809_A35C, &args, &mut MenuHost);
                };
                let mut images = [start.clone(), start];
                failures.extend(lockstep(&mut images, 0, &c, &rom).map(|d| format!("body {case}: {d}")));

                stage_menus(case);
                unsafe {
                    window_ui::open(6, 1, 2, 18, 12, 0);
                }
                let c = move || unsafe { draw_power(zoid_address, pilot as usize) };
                failures.extend(compare_screen(&c, 0x080B_8F44, &[zoid, pilot], &format!("power {case}")));
                let c = move || unsafe { append_optional(zoid_address, pilot as usize) };
                failures.extend(compare_screen(&c, 0x080B_9080, &[zoid, pilot], &format!("optional {case}")));

                stage_menus(case);
                unsafe {
                    window_ui::open(0, 1, 2, 18, 12, 0x80);
                }
                let listed = 1 + next(12);
                wr8(0x0203_2379, listed as u8);
                let group = 1 + next(120);
                for i in 0..listed {
                    let id = if i == 0 { group } else { 1 + next(120) };
                    wr8(0x0203_22B2 + i, id as u8);
                    wr8(0x0202_8218 + id, next(100) as u8);
                }
                let (flags, wearer) = (next(0x100), 1 + next(150));
                let c = move || unsafe { append_equipment(0, flags as i32, wearer as i32) };
                failures.extend(compare_screen(&c, 0x080A_C468, &[0, flags, wearer], &format!("equipment {case}")));

                // the rules for what a slot takes, with made-up parts in the ROM
                for round in 0..6 {
                    stage_menus(case);
                    unsafe {
                        window_ui::open(0, 1, 2, 18, 12, 0x80);
                    }
                    let part = 0x087B_2524 + 24;
                    let group_list = 0x087A_1E2F + 8;
                    let saved: Vec<u8> = (0..24).map(|i| rd8(part + i)).chain((0..9).map(|i| rd8(group_list + i))).collect();
                    wr8(part, [26, 26, 5][next(3) as usize]);
                    wr16(part + 2, next(2) as u16);
                    wr8(part + 20, if next(2) == 0 { 0 } else { (next(7) * 4 + next(4)) as u8 });
                    wr8(part + 21, u8::from(next(3) == 0));
                    let wearer = 40;
                    let at = next(10);
                    for i in 0..9 {
                        wr8(group_list + i, if i == at { wearer } else if at == 9 && i == 6 { 0 } else { 50 + i as u8 });
                    }
                    wr8(0x0203_2379, 1);
                    wr8(0x0203_22B2, 1);
                    let flags = next(0x100);
                    let c = move || unsafe { append_equipment(0, flags as i32, i32::from(wearer)) };
                    failures.extend(compare_screen(&c, 0x080A_C468, &[0, flags, u32::from(wearer)], &format!("rules {case}/{round}")));
                    for i in 0..24 {
                        wr8(part + i, saved[i as usize]);
                    }
                    for i in 0..9 {
                        wr8(group_list + i, saved[24 + i as usize]);
                    }
                }

                if case < 20 {
                    stage_menus(case);
                    random_keys(&mut next);
                    let c = move || unsafe {
                        select_palette(model as i32, variant as i32);
                    };
                    // held keys repeat through the other key word
                    failures.extend(compare_screen(&c, 0x080B_80CC, &[model, variant], &format!("palette {case}")));
                }
                assert!(failures.len() < 6, "{failures:#?}");
            }
            assert!(failures.is_empty(), "{failures:#?}");
        }

        #[test]
        fn equipment_stats_match_the_rom() {
            let Some(_guard) = setup() else { return };
            unsafe extern "C" {
                #[link_name = "func_080ACDA8"]
                fn draw_stats(part: usize, window: i32, layout: i32);
            }
            let mut failures: Vec<String> = Vec::new();
            let mut next = random_from(1200);
            // made-up parts, beside the weapon names' table
            let part = 0x0203_F000u32;
            for case in 0..500u32 {
                stage_menus(case);
                unsafe {
                    window_ui::open(5, 0, 2, 30, 12, 0);
                }
                // some real parts, mostly random ones covering every branch
                let address = if case % 5 == 0 {
                    0x087B_2524 + 24 * (1 + next(120))
                } else {
                    for i in 0..24 {
                        wr8(part + i, 0);
                    }
                    wr16(part + 2, next(8) as u16);
                    wr8(part + 4, next(24) as u8);
                    let group = next(4);
                    let mask = match group {
                        0 => next(0x100),
                        1 => next(32) << 8,
                        2 => next(4) << 16,
                        _ => next(32) << 24,
                    };
                    let mut flags = if next(2) == 0 { mask } else { next(0x8000) };
                    if wr_support(part) {
                        // the low byte also says which kind of support it is
                        flags = (flags & !0xFF) | next(24);
                    }
                    wr32(part + 4, flags);
                    wr8(part + 8, next(8) as u8);
                    wr8(part + 9, next(9) as u8);
                    for offset in [10, 12, 16, 18] {
                        wr16(part + offset, next(300) as u16);
                    }
                    wr8(part + 21, if next(3) == 0 { 1 + next(5) as u8 } else { 0 });
                    part
                };
                let layout = next(4);
                let c = move || unsafe { draw_stats(address as usize, 5, layout as i32) };
                failures.extend(compare_screen(&c, 0x080A_CDA8, &[address, 5, layout], &format!("case {case} layout {layout}")));
                assert!(failures.len() < 6, "{failures:#?}");
            }
            assert!(failures.is_empty(), "{failures:#?}");
        }

        fn wr_support(part: u32) -> bool {
            rd16(part + 2) & 1 != 0
        }

        #[test]
        fn zoid_model_entry_matches_the_rom() {
            let Some(_guard) = setup() else { return };
            unsafe extern "C" {
                #[link_name = "func_080B0354"]
                fn show_entry(model: usize, sound: i32) -> u8;
            }
            let mut failures: Vec<String> = Vec::new();
            let mut next = random_from(1300);
            let mut results = [0; 2];
            for case in 0..60u32 {
                stage_menus(case);
                let model = 1 + next(150);
                let record = 0x087A_FCC4 + model * 56;
                let selected = next(8);
                wr8(0x0200_A880, selected as u8);
                wr8(0x0203_237A + selected, model as u8);
                random_keys(&mut next);
                if case % 4 == 0 {
                    // all the way down both pages
                    let mut keys = vec![0, 0];
                    for (key, times) in [(0x80, 18), (1, 1), (0x80, 10), (1, 1)] {
                        for _ in 0..times {
                            keys.extend([key, 0]);
                        }
                    }
                    *MENU_KEY_SCRIPT.lock().unwrap() = keys;
                }
                let sound = next(2);
                let result = std::cell::Cell::new([0u32; 2]);
                let c = || {
                    let r = unsafe { show_entry(record as usize, sound as i32) };
                    result.set([u32::from(r), result.get()[1]]);
                };
                let rom = || {
                    let r = crate::thumb::Cpu::call(0x080B_0354, &[record, sound], &mut MenuHost);
                    result.set([result.get()[0], r & 0xFF]);
                };
                failures.extend(compare_runs(menu_update, &c, &rom, &format!("case {case}")));
                let [ours, theirs] = result.get();
                assert_eq!(ours, theirs, "case {case}");
                results[ours as usize] += 1;
                assert!(failures.len() < 4, "{failures:#?}");
            }
            assert!(failures.is_empty(), "{failures:#?}");
            assert!(results[0] > 5 && results[1] > 5, "{results:?}");
        }

        /// A shop's frames: B backs out of everything once the script runs out, and
        /// fades finish after a few frames.
        extern "C" fn shop_update() {
            menu_update();
            let n = UPDATE_TRACE.lock().unwrap().len();
            if n >= MENU_KEY_SCRIPT.lock().unwrap().len() {
                let key = if n % 2 == 0 { 2 } else { 0 };
                wr16(0x0300_000C, key);
                wr16(0x0300_000E, key);
                wr16(0x0300_6034, key);
            }
            if n % 5 == 0 {
                wr8(0x0300_5F70, 0);
            }
        }

        struct ShopHost;
        impl crate::thumb::Host for ShopHost {
            fn call(&mut self, address: u32, args: [u32; 4]) -> Option<u32> {
                if address == 0x080E_D17C {
                    shop_update();
                    return Some(0);
                }
                MenuHost.call(address, args)
            }
            fn call_with_stack(&mut self, address: u32, args: [u32; 4], sp: u32) -> Option<u32> {
                if address == 0x080E_D17C {
                    return self.call(address, args);
                }
                MenuHost.call_with_stack(address, args, sp)
            }
            fn call_pointer(&mut self, target: u32, args: [u32; 4]) -> u32 {
                RomHost.call_pointer(target, args)
            }
        }

        fn compare_shop(c: &dyn Fn(), address: u32, what: &str) -> Option<String> {
            let rom = || {
                crate::thumb::Cpu::call(address, &[], &mut ShopHost);
            };
            compare_runs(shop_update, c, &rom, what)
        }

        /// Menu keys that mostly confirm and move down, so trades go through.
        fn shopping_keys(next: &mut impl FnMut(u32) -> u32) {
            let mut keys = Vec::new();
            while keys.len() < 500 {
                let key = [1, 1, 1, 1, 1, 0x80, 0x80, 0x40, 0x10, 0x20, 2, 0x100, 0x200, 0][next(14) as usize];
                let frames = [1, 1, 1, 2, 20][next(5) as usize];
                keys.extend(std::iter::repeat(key).take(frames));
                keys.push(0);
            }
            *MENU_KEY_SCRIPT.lock().unwrap() = keys;
        }

        #[test]
        fn item_shop_matches_the_rom() {
            let Some(_guard) = setup() else { return };
            unsafe extern "C" {
                #[link_name = "func_080B68F8"]
                fn run_item_shop();
            }
            let mut failures: Vec<String> = Vec::new();
            let mut next = random_from(1400);
            let mut spent = 0;
            let mut earned = 0;
            for case in 0..60u32 {
                stage_menus(case);
                wr32(0x0202_1690, 5);
                wr8(0x0203_2B98, next(12) as u8);
                let money = [0, 50, 3000, 100_000, 9_999_999][next(5) as usize];
                wr32(0x0202_82E8, money);
                for item in 0..16 {
                    let held = if case % 7 == 0 { 0 } else { [0, 0, 1, 2, 50, 99][next(6) as usize] };
                    wr8(0x0202_17F4 + item, held);
                }
                shopping_keys(&mut next);
                wr8(0x0203_0664, next(3) as u8);
                if case % 10 == 1 {
                    // sell the only item held
                    for item in 0..16 {
                        wr8(0x0202_17F4 + item, u8::from(item == 3));
                    }
                    let mut keys = vec![0, 0];
                    for key in [0x80, 1, 1, 1, 1, 1] {
                        keys.extend([key, 0, 0, 0]);
                    }
                    *MENU_KEY_SCRIPT.lock().unwrap() = keys;
                }
                let c = || unsafe { run_item_shop() };
                failures.extend(compare_shop(&c, 0x080B_68F8, &format!("case {case}")));
                let after = rd32(0x0202_82E8);
                spent += u32::from(after < money);
                earned += u32::from(after > money);
                assert!(failures.len() < 4, "{failures:#?}");
            }
            assert!(failures.is_empty(), "{failures:#?}");
            assert!(spent > 5 && earned > 5, "spent {spent}, earned {earned}");
        }

        #[test]
        fn equipment_shop_matches_the_rom() {
            let Some(_guard) = setup() else { return };
            unsafe extern "C" {
                #[link_name = "func_080B7390"]
                fn run_equipment_shop();
            }
            let mut failures: Vec<String> = Vec::new();
            let mut next = random_from(1500);
            let mut spent = 0;
            let mut earned = 0;
            for case in 0..80u32 {
                stage_menus(case);
                wr32(0x0202_1690, 6 + next(2));
                wr8(0x0203_2B98, next(8) as u8);
                let money = [0, 50, 3000, 100_000, 9_999_999][next(5) as usize];
                wr32(0x0202_82E8, money);
                for part in 0..256 {
                    let held = if case % 7 == 0 || next(12) != 0 { 0 } else { [1, 2, 50, 99][next(4) as usize] };
                    wr8(0x0202_8218 + part, held);
                }
                shopping_keys(&mut next);
                // START brings up the help
                for key in MENU_KEY_SCRIPT.lock().unwrap().iter_mut() {
                    if *key == 0x200 {
                        *key = 8;
                    }
                }
                wr8(0x0203_0664, next(3) as u8);
                if case % 10 == 1 {
                    // sell the only part held
                    for part in 0..256 {
                        wr8(0x0202_8218 + part, u8::from(part == 3));
                    }
                    let mut keys = vec![0, 0];
                    for key in [0x80, 1, 1, 1, 1, 1] {
                        keys.extend([key, 0, 0, 0]);
                    }
                    *MENU_KEY_SCRIPT.lock().unwrap() = keys;
                }
                let price_address = 0x087A_2390 + 3 * 4;
                let price = rd32(price_address);
                if case % 10 == 2 || case % 10 == 3 {
                    for part in 0..256 {
                        wr8(0x0202_8218 + part, 0);
                    }
                    let mut keys = vec![0, 0];
                    let presses: &[u16] = if case % 10 == 2 {
                        // sell so many that the total is more than the window holds
                        wr8(0x0202_8218 + 3, 99);
                        wr32(price_address, 500_000);
                        &[0x80, 1, 1, 0x20, 1, 1]
                    } else {
                        // sell the bottom one of two
                        wr8(0x0202_8218 + 3, 1);
                        wr8(0x0202_8218 + 5, 1);
                        &[0x80, 1, 0x80, 1, 1, 1]
                    };
                    for &key in presses {
                        keys.extend([key, 0, 0, 0]);
                    }
                    *MENU_KEY_SCRIPT.lock().unwrap() = keys;
                }
                let c = || unsafe { run_equipment_shop() };
                failures.extend(compare_shop(&c, 0x080B_7390, &format!("case {case}")));
                wr32(price_address, price);
                let after = rd32(0x0202_82E8);
                spent += u32::from(after < money);
                earned += u32::from(after > money);
                assert!(failures.len() < 4, "{failures:#?}");
            }
            assert!(failures.is_empty(), "{failures:#?}");
            assert!(spent > 5 && earned > 5, "spent {spent}, earned {earned}");
        }

        /// A save with several Zoids in all sorts of conditions.
        fn stage_lab(next: &mut impl FnMut(u32) -> u32) {
            unsafe extern "C" {
                #[link_name = "func_0809A00C"]
                fn new_game();
                #[link_name = "func_080E5A18"]
                fn add_zoid(model: i32, variant: i32) -> i32;
                #[link_name = "func_080E5C8C"]
                fn add_zoid_with_pilot(model: u8, variant: u8, pilot: u8) -> i32;
                #[link_name = "func_080E5FA8"]
                fn join_team(team_slot: i32, zoid_slot: i32) -> i32;
            }
            on_game_stack(&|| unsafe { new_game() });
            let count = 1 + next(14);
            // models that something can be built from, so that recipes can be met
            let bases: Vec<u32> = (1..150).map(|m| u32::from(rd8(0x087B_1E04 + m * 12))).filter(|&b| b != 0 && b <= 150).collect();
            for i in 0..count {
                let model = if next(2) == 0 { bases[next(bases.len() as u32) as usize] } else { 1 + next(150) };
                let variant = next(8);
                let pilot = if i == 0 { 1 } else if next(3) == 0 { 2 + next(8) } else { 0 };
                let slot = std::cell::Cell::new(0);
                on_game_stack(&|| unsafe {
                    slot.set(if pilot != 0 {
                        add_zoid_with_pilot(model as u8, variant as u8, pilot as u8)
                    } else {
                        add_zoid(model as i32, variant as i32)
                    });
                    if i < 6 && model % 3 == 0 {
                        join_team(i as i32, slot.get());
                    }
                });
                let slot = slot.get() as u32;
                if slot == 0 || slot > 200 {
                    continue;
                }
                let zoid = 0x0202_18E8 + slot * 0x70;
                let condition = [0, 0, 0, 0, 1, 2, 8, 8, 9, 10, 16, 4][next(12) as usize];
                wr16(zoid + 4, rd16(zoid + 4) & !0x1F | condition);
                if next(3) == 0 {
                    wr16(zoid + 6, next(30) as u16);
                }
                for form in 0..6 {
                    wr8(zoid + 18 + form, [0, 1, 2][next(3) as usize]);
                    wr8(zoid + 24 + form, [0, 1, 4, 5][next(4) as usize]);
                    for weapon in 0..4 {
                        wr8(zoid + 30 + form * 4 + weapon, [0, 2, 4, 5][next(4) as usize]);
                    }
                }
                // two of the same weapon, and ranks that price work off the scale
                if next(3) == 0 {
                    wr16(zoid + 86, rd16(zoid + 82));
                }
                if next(8) == 0 {
                    wr8(zoid + 57, 255);
                    wr16(zoid + 64, 900);
                    wr16(zoid + 70, 9000);
                }
                for part in 4..8 {
                    if next(2) == 0 {
                        wr16(zoid + 82 + part * 4, 1 + next(120) as u16);
                    }
                }
            }
            for id in 0..256 {
                wr8(0x0202_8218 + id, if next(4) == 0 { [98, 99][next(2) as usize] } else { 0 });
            }
            let rich = next(3) != 0;
            for core in 1..80 {
                wr8(0x0202_17FE + core, u8::from(rich || next(2) == 0) * 3);
            }
            for word in 0..8 {
                wr32(0x0202_17B4 + word * 4, if next(2) == 0 { u32::MAX } else { 0x5555_5555 << next(2) });
                // the models that can be developed
                wr32(0x0202_1858 + word * 4, if next(2) == 0 { u32::MAX } else { 0x1111_1111 << next(4) });
            }
            wr32(0x0202_82E8, [0, 400, 30_000, 9_999_999, 9_999_999][next(5) as usize]);
        }

        #[test]
        fn zoid_lab_menus_match_the_rom() {
            const SHARDS: u32 = 8;
            // only to skip when there is no ROM; the children do the work
            if setup().is_none() {
                return;
            }
            let shard = match shard_across_processes(SHARDS) {
                Ok(shard) => shard,
                Err(results) => {
                    // spent money, sold or built a Zoid, changed a model, repainted, learnt a form
                    let mut did = [0u32; 5];
                    for result in results {
                        for (total, n) in did.iter_mut().zip(result.split(',')) {
                            *total += n.parse::<u32>().unwrap();
                        }
                    }
                    assert!(did.iter().all(|&n| n > 0), "{did:?}");
                    return;
                }
            };
            let Some(_guard) = setup() else { return };
            unsafe extern "C" {
                #[link_name = "func_080BA588"]
                fn run_zoids_lab();
            }
            {
                let mut failures: Vec<String> = Vec::new();
                let mut did = [0u32; 5];
                for case in (0..400u32).filter(|c| c % SHARDS == shard) {
                    let mut next = random_from(1600 + case);
                    stage_menus(case);
                    stage_lab(&mut next);
                    wr32(0x0202_1690, 8);
                    shopping_keys(&mut next);
                    // start each case on one of the five menus
                    let mut keys = vec![0; 4];
                    for _ in 0..case % 5 {
                        keys.extend([0x80, 0]);
                    }
                    keys.extend([1, 0]);
                    keys.extend(MENU_KEY_SCRIPT.lock().unwrap().iter().copied());
                    *MENU_KEY_SCRIPT.lock().unwrap() = keys;
                    let forms = || -> u32 { (1..30).map(|slot| u32::from(rd8(0x0202_18EB + slot * 0x70)).count_ones()).sum() };
                    let forms_before = forms();
                    let roster = || -> Vec<(u8, u8)> {
                        (1..30).map(|slot| (rd8(0x0202_18E8 + slot * 0x70), rd8(0x0202_18E9 + slot * 0x70))).collect()
                    };
                    // in some cases every recipe is cheap and built from the first Zoid
                    let recipes: Vec<u32> = (0..0x100 * 12 / 4).map(|i| rd32(0x087B_1E04 + i * 4)).collect();
                    if case % 20 == 1 || case % 20 == 2 {
                        let first = 0x0202_18E8 + 0x70;
                        wr16(first + 4, rd16(first + 4) & !0x1F);
                        wr32(0x0202_82E8, 9_999_999);
                        // and the player just keeps agreeing
                        let mut keys = vec![0; 4];
                        for _ in 0..case % 5 {
                            keys.extend([0x80, 0]);
                        }
                        for _ in 0..14 {
                            keys.extend([1, 0, 0, 0, 0, 0]);
                        }
                        *MENU_KEY_SCRIPT.lock().unwrap() = keys;
                        // forms come from a group of Zoids rather than one model
                        let base = if case % 20 == 2 {
                            wr8(first, rd8(0x087A_1F8C));
                            200
                        } else {
                            u32::from(rd8(first))
                        };
                        wr32(0x0202_1858, u32::MAX);
                        for model in 1..0x100 {
                            wr32(0x087B_1E04 + model * 12, base);
                            wr32(0x087B_1E04 + model * 12 + 4, 100);
                        }
                    }
                    let script_keys = |presses: &[(u16, u32)]| {
                        let mut keys = vec![0; 4];
                        for &(key, times) in presses {
                            for _ in 0..times {
                                keys.extend([key, 0, 0, 0, 0, 0]);
                            }
                        }
                        *MENU_KEY_SCRIPT.lock().unwrap() = keys;
                    };
                    if case % 40 == 0 {
                        // eleven wrecks: the last page of the repair list holds one
                        unsafe extern "C" {
                            #[link_name = "func_080E5A18"]
                            fn add_zoid(model: i32, variant: i32) -> i32;
                        }
                        on_game_stack(&|| unsafe {
                            for _ in 0..14 {
                                add_zoid(5, 0);
                            }
                        });
                        for slot in 1..30 {
                            let zoid = 0x0202_18E8 + slot * 0x70;
                            if rd8(zoid) != 0 {
                                let wrecked = if slot <= 11 { 9 } else { 0 };
                                wr16(zoid + 4, rd16(zoid + 4) & !0x1F | wrecked);
                            }
                        }
                        wr32(0x0202_82E8, 9_999_999);
                        script_keys(&[(1, 1), (0x10, 3), (1, 3), (0x80, 4), (1, 2)]);
                    }
                    if case % 40 == 6 {
                        // back out of the colour picker after choosing a Zoid to remodel
                        let first = 0x0202_18E8 + 0x70;
                        wr16(first + 4, rd16(first + 4) & !0x1F);
                        wr32(0x0202_82E8, 9_999_999);
                        wr32(0x0202_1858, u32::MAX);
                        for model in 1..0x100 {
                            wr32(0x087B_1E04 + model * 12, u32::from(rd8(first)));
                            wr32(0x087B_1E04 + model * 12 + 4, 100);
                        }
                        script_keys(&[(0x80, 1), (1, 5 + case / 40 % 4), (2, 1), (1, 6)]);
                    }
                    let before = (rd32(0x0202_82E8), roster());
                    let c = || unsafe { run_zoids_lab() };
                    failures.extend(compare_shop(&c, 0x080B_A588, &format!("case {case}")));
                    for (i, &word) in recipes.iter().enumerate() {
                        wr32(0x087B_1E04 + i as u32 * 4, word);
                    }
                    let after = (rd32(0x0202_82E8), roster());
                    did[0] += u32::from(after.0 < before.0);
                    let count = |r: &Vec<(u8, u8)>| r.iter().filter(|z| z.0 != 0).count();
                    did[1] += u32::from(count(&after.1) != count(&before.1));
                    did[2] += u32::from(before.1.iter().zip(&after.1).any(|(a, b)| a.0 != 0 && b.0 != 0 && a.0 != b.0));
                    did[3] += u32::from(before.1.iter().zip(&after.1).any(|(a, b)| a.0 == b.0 && a.1 != b.1));
                    did[4] += u32::from(forms() > forms_before);
                    assert!(failures.len() < 4, "{failures:#?}");
                }
                assert!(failures.is_empty(), "{failures:#?}");
                println!("SHARD:{},{},{},{},{}", did[0], did[1], did[2], did[3], did[4]);
            }
        }

        #[test]
        fn pilot_changes_and_ability_lookups_match_the_rom() {
            let Some(_guard) = setup() else { return };
            unsafe extern "C" {
                #[link_name = "func_080E700C"]
                fn detach(pilot_slot: i32);
                #[link_name = "func_080E74F0"]
                fn find(abilities: usize, kind: i32, context: i32) -> i32;
            }
            let mut next = random_from(1700);
            let set = 0x0203_F000u32;
            for case in 0..20_000 {
                for slot in 0..10 {
                    wr8(set + 8 + slot, next(48) as u8);
                    wr16(set + 18 + slot * 2, next(8) as u16);
                }
                let (kind, context) = (next(48), next(256));
                let ours = unsafe { find(set as usize, kind as i32, context as i32) };
                assert_eq!(ours as u32, run_rom(0x080E_74F0, &[set, kind, context]), "lookup {case}: {kind} {context}");
            }
            for case in 0..60 {
                let mut next = random_from(1800 + case);
                stage_menus(case);
                stage_lab(&mut next);
                let pilot = next(10);
                let c = move || unsafe { detach(pilot as i32) };
                assert_eq!(compare_with_rom(&c, 0x080E_700C, &[pilot]), None, "detach {case}");
            }
        }

        /// A frame for the pause screens. Once the script runs out, back out of
        /// whatever is open, agreeing now and then to what has to be agreed to.
        extern "C" fn pause_update() {
            menu_update();
            let n = UPDATE_TRACE.lock().unwrap().len();
            wr32(0x0300_0078, n as u32 * 5);
            let length = MENU_KEY_SCRIPT.lock().unwrap().len();
            if n >= length {
                let mut key = [2, 0, 2, 0, 2, 0, 1, 0][n % 8];
                // some ways out need a pilot or a team member picked first
                if n > length + 160 && n % 2 == 0 {
                    let mixed = (n as u32).wrapping_mul(0x9E37_79B9) >> 24;
                    key = [1, 1, 2, 2, 0x80, 0x40, 0x10, 0x20][mixed as usize % 8];
                }
                wr16(0x0300_000C, key);
                wr16(0x0300_000E, key);
                wr16(0x0300_6034, key);
            }
            // the pilot screen stays open while the lead pilot has no Zoid, and the
            // team screen while the team is empty
            if n > length + 700 {
                wr8(0x0202_73B9, 1);
                wr8(0x0202_195A, 1);
                wr8(0x0202_81F0, 1);
                // and the battle formation screen until every unit has a place
                for place in 0..6 {
                    let there = rd8(unit_addr(0, place)) != 0;
                    wr8(0x0203_EBD0 + place, if there { place as u8 } else { 0xFF });
                }
            }
            if n % 5 == 0 {
                wr8(0x0300_5F70, 0);
            }
        }

        struct PauseHost;
        impl crate::thumb::Host for PauseHost {
            fn call(&mut self, address: u32, args: [u32; 4]) -> Option<u32> {
                if address == 0x080E_D17C {
                    pause_update();
                    return Some(0);
                }
                MenuHost.call(address, args)
            }
            fn call_with_stack(&mut self, address: u32, args: [u32; 4], sp: u32) -> Option<u32> {
                match address {
                    0x080E_D17C => self.call(address, args),
                    0x0809_4554 if args[0] == 0 => Some(0),
                    // the save chip is not something the interpreter can write
                    0x0809_4098 | 0x0809_40AC | 0x0809_40C0 | 0x0809_40D4 | 0x0809_40E8 | 0x0809_40FC => {
                        unsafe extern "C" {
                            fn func_08094098() -> u8;
                            fn func_080940AC() -> u8;
                            fn func_080940C0() -> u8;
                            fn func_080940D4() -> u8;
                            fn func_080940E8() -> u8;
                            fn func_080940FC() -> u8;
                        }
                        let write: unsafe extern "C" fn() -> u8 = match address {
                            0x0809_4098 => func_08094098,
                            0x0809_40AC => func_080940AC,
                            0x0809_40C0 => func_080940C0,
                            0x0809_40D4 => func_080940D4,
                            0x0809_40E8 => func_080940E8,
                            _ => func_080940FC,
                        };
                        // the comparison already runs on the game stack
                        Some(u32::from(unsafe { write() }))
                    }
                    // The return item passes no kind to the map change, so it is
                    // whatever a register held; use 0 as the port does.
                    0x0809_E204 if args[1] == rd32(0x0202_ED1C) && args[2] == rd32(0x0202_ED20) => {
                        wr8(0x0203_24B2, 1);
                        wr16(0x0203_24B4, args[0] as u16);
                        wr32(0x0202_ECF8, args[1]);
                        wr32(0x0202_ECFC, args[2]);
                        Some(0)
                    }
                    _ => MenuHost.call_with_stack(address, args, sp),
                }
            }
            fn call_pointer(&mut self, target: u32, args: [u32; 4]) -> u32 {
                RomHost.call_pointer(target, args)
            }
        }

        /// A game part way through: Zoids, pilots, a team, stock and items.
        fn stage_pause(next: &mut impl FnMut(u32) -> u32) {
            unsafe extern "C" {
                #[link_name = "func_080E5FA8"]
                fn join_team(team_slot: i32, zoid_slot: i32) -> i32;
            }
            stage_lab(next);
            // the team: up to six of the Zoids with pilots
            let flown: Vec<u32> = (1..30)
                .filter(|&slot| rd8(0x0202_18E8 + slot * 0x70) != 0 && rd8(0x0202_18EA + slot * 0x70) != 0)
                .collect();
            for (place, &slot) in flown.iter().take(6).enumerate() {
                if next(2) == 0 {
                    on_game_stack(&|| unsafe {
                        join_team(place as i32, slot as i32);
                    });
                }
            }
            // no one the player can have has a name that overruns the pilot screen
            unsafe extern "C" {
                #[link_name = "func_080E7B64"]
                fn pilot_name(id: u8) -> usize;
                #[link_name = "func_08098B58"]
                fn glyphs(text: usize) -> u8;
            }
            for record in 1..53 {
                let pilot = 0x0202_7378 + record * 64;
                if rd8(pilot) > 1 && unsafe { glyphs(pilot_name(rd8(pilot))) } > 9 {
                    wr8(pilot, 3);
                }
            }
            // someone can always fight: the first Zoid is whole, flown and in the team
            let first = 0x0202_18E8 + 0x70;
            wr16(first + 4, rd16(first + 4) & !0x1B);
            if (0..6).all(|place| rd8(0x0202_81F0 + place) == 0) {
                on_game_stack(&|| unsafe {
                    join_team(0, 1);
                });
            }
            // ranks at a pilot's level, and Zoids with other forms to change to
            for slot in 1..30 {
                let zoid = 0x0202_18E8 + slot * 0x70;
                if rd8(zoid) == 0 {
                    continue;
                }
                if next(3) == 0 {
                    wr8(zoid + 57, rd8(0x0202_7378 + (1 + next(3)) * 64 + 48));
                }
                if next(4) == 0 {
                    wr8(zoid, 0x19);
                    wr8(zoid + 3, next(64) as u8);
                }
                wr8(zoid + 56, [0, 1, 2, 3, 4, 4][next(6) as usize]);
            }
            // an XL Zoid only stands in a middle place, with room around it
            for column in [0, 3] {
                let member = |place: u32| 0x0202_18E8 + u32::from(rd8(0x0202_81F0 + place)) * 0x70;
                let middle_is_xl = rd8(0x0202_81F0 + column + 1) != 0 && rd8(member(column + 1) + 56) == 4;
                for place in [column, column + 2] {
                    if rd8(0x0202_81F0 + place) != 0 {
                        let size = rd8(member(place) + 56);
                        wr8(member(place) + 56, if middle_is_xl { 0 } else { size % 4 });
                    }
                }
            }
            for id in 1..101 {
                wr8(0x0202_8218 + id, [0, 0, 1, 2, 5, 98, 99][next(7) as usize]);
            }
            for item in 1..10 {
                wr8(0x0202_17F4 + item, [0, 1, 2, 9][next(4) as usize]);
            }
            wr8(0x0203_0554, 0);
            wr8(0x0203_055C, next(4) as u8);
            wr8(0x0203_0664, u8::from(next(6) == 0));
            wr8(0x0202_ECF6, if next(8) == 0 { 108 } else { 1 });
            wr8(0x0202_ECF7, next(2) as u8);
            wr16(0x0202_ECF4, if next(8) == 0 { 60 } else { 1 + next(40) as u16 });
            wr16(0x0202_ED1A, if next(3) == 0 { 0xFFFF } else { 2 });
            wr32(0x0202_ED00, next(0x40_0000));
            wr32(0x0202_ED04, next(0x40_0000));
            wr32(0x0202_ED08, next(0x40_0000));
            wr32(0x0202_ED0C, next(0x40_0000));
            wr8(0x0202_ED15, u8::from(next(6) == 0));
            for word in 0..2 {
                wr32(0x0202_EE84 + word * 4, if next(3) == 0 { 0x0000_1234 } else { u32::MAX });
            }
            wr32(0x0203_2990, 0x0203_25A0);
            // the actors on the map, which saving records
            for actor in 0..14 {
                let at = 0x0203_25A0 + actor * 72;
                for i in 0..28 {
                    wr8(at + i, next(256) as u8);
                }
                wr16(at + 6, next(6) as u16);
                wr8(at + 26, next(4) as u8);
            }
            // sometimes only the first pilot, or nothing, is new
            if next(5) == 0 {
                for slot in 1..30 {
                    let zoid = 0x0202_18E8 + slot * 0x70;
                    wr16(zoid + 4, rd16(zoid + 4) & !1);
                }
                for record in 1..53 {
                    let pilot = 0x0202_7378 + record * 64;
                    wr16(pilot + 2, rd16(pilot + 2) & !1);
                }
                let first = 0x0202_7378 + 64;
                wr16(first + 2, rd16(first + 2) | next(2) as u16);
            }
            wr8(0x0202_18E4, next(2) as u8);
            wr8(0x0203_2A84, 0);
            wr8(0x0203_2A85, u8::from(next(10) == 0));
        }

        /// The player's side of a battle, drawn from the stored Zoids.
        fn stage_deck_party(next: &mut impl FnMut(u32) -> u32) {
            for offset in 0..0x270 * 6 {
                wr8(BATTLE_STATE + offset, 0);
            }
            let mut free: Vec<u32> = (1..30).filter(|&slot| rd8(0x0202_18E8 + slot * 0x70) != 0).collect();
            for i in 0..6 {
                wr8(0x0203_EBD0 + i, 0xFF);
                wr8(0x0203_EE68 + i, 0);
                if free.is_empty() || (i != 0 && next(4) == 0) {
                    continue;
                }
                let slot = free.remove(next(free.len() as u32) as usize);
                let (zoid, unit) = (0x0202_18E8 + slot * 0x70, unit_addr(0, i));
                for byte in 0..0x70 {
                    wr8(unit + byte, rd8(zoid + byte));
                }
                for byte in 0..64 {
                    wr8(unit + 112 + byte, rd8(0x0202_7378 + u32::from(rd8(zoid + 2)) * 64 + byte));
                }
                wr16(unit + 4, rd16(unit + 4) & !0x0C | if next(3) == 0 { 1 } else { 0 });
                wr8(unit + 56, [0, 0, 1, 2, 3][next(5) as usize]);
                wr16(unit + 6, 1 + next(400) as u16);
                wr8(0x0203_EE68 + i, slot as u8);
            }
            // an XL unit only stands in a middle place, with room around it
            for middle in [1, 4] {
                if rd8(unit_addr(0, middle)) != 0 && next(2) == 0 {
                    wr8(unit_addr(0, middle) + 56, 4);
                    for other in [middle - 1, middle + 1] {
                        wr8(unit_addr(0, other) + 56, 0);
                    }
                }
            }
        }

        fn pause_screens_match_the_rom(first_seed: u32, cases: u32, screens: &[(u32, Option<u32>)]) {
            const SHARDS: u32 = 8;
            // only to skip when there is no ROM; the children do the work
            if setup().is_none() {
                return;
            }
            let shard = match shard_across_processes(SHARDS) {
                Ok(shard) => shard,
                Err(_) => return,
            };
            let Some(_guard) = setup() else { return };
            let mut failures: Vec<String> = Vec::new();
            for case in (0..cases).filter(|c| c % SHARDS == shard) {
                let (address, argument) = screens[(case / SHARDS) as usize % screens.len()];
                let mut next = random_from(first_seed + case);
                stage_menus(case);
                // some parts take both mounts, or only one kind
                let mounts: Vec<u8> = (0..121).map(|id| rd8(0x087B_2524 + id * 24 + 20)).collect();
                for id in 1..121 {
                    if next(3) == 0 {
                        let record = 0x087B_2524 + id * 24 + 20;
                        wr8(record, rd8(record) & !3 | [1, 2, 3, 3][next(4) as usize]);
                    }
                }
                let first_part: Vec<u8> = (0..24).map(|i| rd8(0x087B_2524 + 24 + i)).collect();
                stage_pause(&mut next);
                wr32(0x0202_1690, 4);
                shopping_keys(&mut next);
                if address == 0x080B_571C {
                    // start each case on one of the nine entries
                    let mut keys = vec![0; 4];
                    for _ in 0..case % 9 {
                        keys.extend([0x80, 0, 0]);
                    }
                    keys.extend([1, 0, 0, 0, 1, 0, 0, 0]);
                    keys.extend(MENU_KEY_SCRIPT.lock().unwrap().iter().copied());
                    *MENU_KEY_SCRIPT.lock().unwrap() = keys;
                }
                let script_keys = |presses: &[(u16, u32)]| {
                    let mut keys = vec![0; 6];
                    for &(key, times) in presses {
                        for _ in 0..times {
                            keys.extend([key, 0, 0, 0, 0, 0]);
                        }
                    }
                    *MENU_KEY_SCRIPT.lock().unwrap() = keys;
                };
                let pilots_from_pause = address == 0x080B_571C && case % 36 == 4;
                if pilots_from_pause || (address == 0x080B_2108 && case % 24 == 1) {
                    // the only team member has no pilot, so leaving removes it
                    let second = 0x0202_18E8 + 2 * 0x70;
                    if rd8(second) == 0 {
                        wr8(second, 5);
                    }
                    wr8(second + 2, 0);
                    for record in 1..53 {
                        if rd8(0x0202_7379 + record * 64) == 2 {
                            wr8(0x0202_7379 + record * 64, 0);
                        }
                    }
                    wr8(0x0202_81F0, 2);
                    for place in 1..6 {
                        wr8(0x0202_81F0 + place, 0);
                    }
                    wr8(0x0203_2A85, 0);
                    if pilots_from_pause {
                        script_keys(&[(0x80, 4), (1, 1), (0, 3), (2, 1), (1, 3), (0, 3), (1, 2)]);
                    } else {
                        script_keys(&[(2, 1), (1, 3)]);
                    }
                }
                let args: Vec<u32> = argument.into_iter().collect();
                if address == 0x080A_F924 {
                    unsafe extern "C" {
                        #[link_name = "func_080B654C"]
                        fn list_items();
                    }
                    for item in 1..10 {
                        if next(2) == 0 {
                            wr8(0x0202_17F4 + item, 1);
                        }
                    }
                    wr8(0x0202_17F5, 3);
                    on_game_stack(&|| unsafe { list_items() });
                }
                if address == 0x080A_F924 && case % 32 == 8 {
                    unsafe extern "C" {
                        #[link_name = "func_080B654C"]
                        fn list_items_again();
                    }
                    if (case / 32) % 2 == 0 {
                        // use up the last item in the list on the first Zoid
                        for item in 1..10 {
                            wr8(0x0202_17F4 + item, u8::from(item == 1 || item == 2));
                        }
                        for slot in 1..30 {
                            let zoid = 0x0202_18E8 + slot * 0x70;
                            wr16(zoid + 6, 1);
                            wr16(zoid + 4, rd16(zoid + 4) & !8);
                        }
                        script_keys(&[(0x80, 1), (1, 2), (0, 3), (1, 1), (0, 2), (2, 1)]);
                    } else {
                        // open the warp map from far down the list and back out
                        for item in 1..10 {
                            wr8(0x0202_17F4 + item, 1);
                        }
                        wr16(0x0202_ECF4, 1);
                        wr8(0x0202_ECF6, 1);
                        wr8(0x0203_0664, 0);
                        wr8(0x0202_ED15, 0);
                        script_keys(&[(0x80, 7), (1, 1), (0, 2), (2, 1), (0, 2), (0x40, 1), (0, 2)]);
                    }
                    on_game_stack(&|| unsafe { list_items_again() });
                }
                if address == 0x080B_0D38 && case % 40 == 3 {
                    // fit the part that is already there, with no room for another
                    let first = 0x0202_18E8 + 0x70;
                    // part 1, made to fit anything and weigh nothing
                    let (model, part) = (rd8(first), 1u16);
                    wr8(0x087B_2524 + 24 + 20, 0);
                    wr8(0x087B_2524 + 24 + 21, 0);
                    wr16(0x087B_2524 + 24 + 18, 0);
                    for slot in 1..30 {
                        let zoid = 0x0202_18E8 + slot * 0x70;
                        if rd8(zoid) != 0 {
                            wr8(zoid, model);
                            wr8(zoid + 3, 0);
                            wr16(zoid + 4, rd16(zoid + 4) & !0x1A);
                            wr16(zoid + 80, 3);
                            wr16(zoid + 82, part);
                        }
                    }
                    for id in 1..201 {
                        wr8(0x0202_8218 + id, if id == u32::from(part) { 99 } else { 0 });
                    }
                    script_keys(&[(1, 2), (0, 2), (0x80, 1), (1, 1), (0, 3), (1, 2)]);
                }
                if address == 0x080B_0D38 && case % 40 == 19 {
                    // ask for a part made for other models
                    for id in 1..201 {
                        wr8(0x0202_8218 + id, u8::from(id == 95));
                    }
                    for slot in 1..30 {
                        let zoid = 0x0202_18E8 + slot * 0x70;
                        wr8(zoid + 3, 0);
                        wr16(zoid + 4, rd16(zoid + 4) & !2);
                    }
                    script_keys(&[(1, 2), (0, 2), (0x80, 1), (1, 1), (0, 3)]);
                }
                if address == 0x080B_0D38 && case % 40 == 11 {
                    // change to the second of the other forms
                    for slot in 1..30 {
                        let zoid = 0x0202_18E8 + slot * 0x70;
                        if rd8(zoid) != 0 {
                            wr8(zoid, 0x19);
                            wr8(zoid + 3, 0x3F);
                        }
                    }
                    script_keys(&[(1, 1), (0x80, 1), (1, 1), (0x80, 1), (1, 1), (0, 2)]);
                }
                if matches!(address, 0x080B_484C | 0x080B_2EF0 | 0x080C_2518) {
                    stage_deck_party(&mut next);
                }
                if address == 0x080C_2518 {
                    for word in 0..2 {
                        wr32(0x0202_82E0 + word * 4, next(0x10000) << 16 | next(0x10000));
                    }
                    for i in 0..10 {
                        wr8(BATTLE_STATE + 0x27B4 + i, next(52) as u8);
                    }
                }
                wr8(0x0203_FF00, 0);
                let c = || unsafe {
                    match address {
                        0x080B_484C => func_080B484C(),
                        0x080B_2EF0 => wr8(0x0203_FF00, func_080B2EF0()),
                        0x080C_2518 => wr8(0x0203_FF00, func_080C2518()),
                        0x080B_0980 => func_080B0980(),
                        0x080A_F924 => {
                            func_080AF924();
                        }
                        0x080B_0D38 => func_080B0D38(),
                        0x080B_2108 => {
                            func_080B2108();
                        }
                        0x080B_35D4 => func_080B35D4(args[0] as u8),
                        _ => func_080B571C(),
                    }
                };
                let rom = || {
                    let result = crate::thumb::Cpu::call(address, &args, &mut PauseHost);
                    if matches!(address, 0x080B_2EF0 | 0x080C_2518) {
                        wr8(0x0203_FF00, result as u8);
                    }
                };
                failures.extend(compare_runs(pause_update, &c, &rom, &format!("case {case} at {address:#x}")));
                for (i, &byte) in first_part.iter().enumerate() {
                    wr8(0x087B_2524 + 24 + i as u32, byte);
                }
                for (id, &mount) in mounts.iter().enumerate() {
                    wr8(0x087B_2524 + id as u32 * 24 + 20, mount);
                }
                assert!(failures.len() < 4, "{failures:#?}");
            }
            assert!(failures.is_empty(), "{failures:#?}");
            println!("SHARD:done");
        }

        unsafe extern "C" {
            fn func_080AF924() -> u8;
            fn func_080B0980();
            fn func_080B0D38();
            fn func_080B2108() -> u8;
            fn func_080B484C();
            fn func_080B2EF0() -> u8;
            fn func_080C2518() -> u8;
            fn func_080B35D4(from_event: u8);
            fn func_080B571C();
        }

        mod database_screens {
            unsafe extern "C" {
                #[link_name = "func_080E3CE0"]
                pub fn menu();
                #[link_name = "func_080E39C8"]
                pub fn equipment();
                #[link_name = "func_080E364C"]
                pub fn characters(list: u32);
                #[link_name = "func_080E2F70"]
                pub fn zoids(list: u32);
                #[link_name = "func_080E3EA0"]
                pub fn database();
            }
        }

        /// A menu frame; a screen transition ends a few frames after it starts.
        extern "C" fn database_update() {
            menu_update();
            if UPDATE_TRACE.lock().unwrap().len() % 5 == 0 {
                wr8(0x0300_5F70, 0);
            }
        }

        /// The menu host, with the task starts the Zoid page makes.
        struct DatabaseHost;
        impl crate::thumb::Host for DatabaseHost {
            fn call(&mut self, address: u32, args: [u32; 4]) -> Option<u32> {
                match address {
                    0x0809_2D8C => unsafe { ending_modes::start_task(args[0] as u8, args[1] as usize) },
                    0x0809_2E0C => unsafe { ending_modes::stop_task(args[0] as u8) },
                    0x080E_D17C => database_update(),
                    _ => return MenuHost.call(address, args),
                }
                Some(0)
            }
            fn call_with_stack(&mut self, address: u32, args: [u32; 4], sp: u32) -> Option<u32> {
                match address {
                    0x0809_2D8C | 0x0809_2E0C | 0x080E_D17C => self.call(address, args),
                    _ => MenuHost.call_with_stack(address, args, sp),
                }
            }
            fn call_pointer(&mut self, target: u32, args: [u32; 4]) -> u32 {
                RomHost.call_pointer(target, args)
            }
        }

        /// What the player has seen, at random, and a list of each kind to open.
        fn stage_database(next: &mut impl FnMut(u32) -> u32, density: u32) {
            for word in 0..14 {
                let mut bits = 0u32;
                for bit in 0..32 {
                    if next(100) < density {
                        bits |= 1 << bit;
                    }
                }
                wr32(0x0202_17B4 + word * 4, bits);
            }
            wr32(0x0202_1690, 15);
            wr8(0x0203_2E5C, next(2) as u8);
        }

        fn compare_database(address: u32, argument: Option<u32>, what: &str) -> Option<String> {
            let args: Vec<u32> = argument.into_iter().collect();
            let c = || unsafe {
                match address {
                    0x080E_3CE0 => database_screens::menu(),
                    0x080E_39C8 => database_screens::equipment(),
                    0x080E_364C => database_screens::characters(args[0]),
                    0x080E_2F70 => database_screens::zoids(args[0]),
                    _ => database_screens::database(),
                }
            };
            let rom = || {
                crate::thumb::Cpu::call(address, &args, &mut DatabaseHost);
            };
            compare_runs(database_update, &c, &rom, what)
        }

        #[test]
        fn database_screens_match_the_rom() {
            let Some(_guard) = setup() else { return };
            let mut failures = Vec::new();
            STACK_SCANLINE_EVENT.store(true, std::sync::atomic::Ordering::Relaxed);
            for case in 0..240u32 {
                let mut next = random_from(7000 + case);
                stage_menus(case);
                stage_database(&mut next, [3, 30, 70, 100][(case % 4) as usize]);
                random_keys(&mut next);
                if case % 6 >= 4 {
                    // walk down the menus: a kind, a category, a page, then look around
                    let mut keys = vec![0u16; 4];
                    for _ in 0..3 {
                        keys.extend(std::iter::repeat([0x80u16, 0, 0]).take(next(8) as usize).flatten());
                        keys.extend([1, 0, 0, 0, 0, 0, 0, 0]);
                        if next(4) == 0 {
                            keys.extend([2, 0, 0, 0, 0, 0]);
                        }
                    }
                    for _ in 0..next(8) {
                        keys.extend([[0x10u16, 0x20, 0x40, 0x80, 0x100][next(5) as usize], 0, 0]);
                    }
                    keys.extend(MENU_KEY_SCRIPT.lock().unwrap().iter().copied());
                    *MENU_KEY_SCRIPT.lock().unwrap() = keys;
                }
                // enough backing out to leave from any depth
                MENU_KEY_SCRIPT.lock().unwrap().extend(std::iter::repeat([2u16, 0, 0]).take(60).flatten());
                // the battle animation flag is set before the Zoid page clears it
                wr8(0x0203_3F36, 1);
                // sprite animations advance a step each frame
                wr8(0x0300_0075, 1);
                // the lists the top menu opens: Zoids by category and page, characters likewise
                let pick = |next: &mut dyn FnMut(u32) -> u32, base: u32, categories: u32, category_bytes: u32, lists: u32, list_bytes: u32| loop {
                    let list = base + next(categories) * category_bytes + next(lists) * list_bytes;
                    if rd8(list) > 0 {
                        break list;
                    }
                };
                let zoid_list = pick(&mut next, 0x087A_3A64, 3, 176, 16, 11);
                let character_list = pick(&mut next, 0x087A_3D24, 7, 36, 3, 12);
                for list in [zoid_list, character_list] {
                    // at least one the player has seen
                    let id = u32::from(rd8(list + 1 + next(u32::from(rd8(list)))));
                    let base = if list == zoid_list { 0x0202_17B4 } else { 0x0202_17C8 };
                    wr32(base + (id / 32) * 4, rd32(base + (id / 32) * 4) | 1 << (id % 32));
                }
                let (address, argument) = match case % 6 {
                    0 => (0x080E_3CE0, None),
                    1 => (0x080E_39C8, None),
                    2 => (0x080E_364C, Some(character_list)),
                    3 => (0x080E_2F70, Some(zoid_list)),
                    _ => (0x080E_3EA0, None),
                };
                failures.extend(compare_database(address, argument, &format!("case {case} at {address:#x}")));
                assert!(failures.len() < 4, "{failures:#?}");
            }
            STACK_SCANLINE_EVENT.store(false, std::sync::atomic::Ordering::Relaxed);
            assert!(failures.is_empty(), "{failures:#?}");
        }

        mod challenge_mode {
            unsafe extern "C" {
                #[link_name = "func_080E4518"]
                pub fn battle_units();
                #[link_name = "func_080E47EC"]
                pub fn course_menu();
                #[link_name = "func_080E4948"]
                pub fn round_rows();
                #[link_name = "func_080E4A44"]
                pub fn run();
            }
        }

        /// The pause host (it keeps the save chip out of the interpreter), with waits that end screen transitions.
        struct ChallengeHost;
        impl crate::thumb::Host for ChallengeHost {
            fn call(&mut self, address: u32, args: [u32; 4]) -> Option<u32> {
                if address == 0x080E_D17C {
                    database_update();
                    return Some(0);
                }
                PauseHost.call(address, args)
            }
            fn call_with_stack(&mut self, address: u32, args: [u32; 4], sp: u32) -> Option<u32> {
                if address == 0x080E_D17C {
                    return self.call(address, args);
                }
                PauseHost.call_with_stack(address, args, sp)
            }
            fn call_pointer(&mut self, target: u32, args: [u32; 4]) -> u32 {
                RomHost.call_pointer(target, args)
            }
        }

        #[test]
        fn challenge_mode_matches_the_rom() {
            let Some(_guard) = setup() else { return };
            let mut failures = Vec::new();
            let states = [0u32, 0x10, 0x20, 0x1000, 0x1010, 0x1020, 0x2000, 0x3000];
            for case in 0..220u32 {
                let mut next = random_from(8000 + case);
                stage_menus(case);
                stage_lab(&mut next);
                random_keys(&mut next);
                let kind = case % 11;
                if kind < 8 {
                    // walk the menus a little, then back out
                    let mut keys = vec![0u16; 4];
                    for _ in 0..2 {
                        keys.extend(std::iter::repeat([0x80u16, 0, 0]).take(next(6) as usize).flatten());
                        keys.extend([1, 0, 0, 0, 0, 0, 0, 0]);
                    }
                    keys.extend(MENU_KEY_SCRIPT.lock().unwrap().iter().copied());
                    *MENU_KEY_SCRIPT.lock().unwrap() = keys;
                    MENU_KEY_SCRIPT.lock().unwrap().extend(std::iter::repeat([2u16, 0, 0]).take(60).flatten());
                }
                wr32(0x0202_1690, 16);
                wr16(0x0203_2E76, states[kind as usize % 8] as u16);
                wr8(0x0203_2E74, next(10) as u8);
                wr8(0x0203_2E78, next(5) as u8);
                for i in 0..10 {
                    wr8(0x0203_2E79 + i, next(2) as u8);
                    wr8(0x0202_17F4 + i, next(30) as u8);
                }
                for i in 0..5 {
                    wr8(0x0203_2E83 + i, next(2) as u8);
                }
                let density = [10, 50, 90][next(3) as usize];
                for i in 0..50 {
                    wr8(0x0202_EE8C + i, u8::from(next(100) < density));
                }
                for i in 0..72 {
                    wr8(0x0202_EE44 + i, if next(100) < 60 { 0xFF } else { next(256) as u8 });
                }
                wr8(0x0202_EE8C + 0, 1);
                for i in 0..30 {
                    wr8(0x0202_EC08 + i, next(256) as u8);
                }
                let address = match kind {
                    8 => 0x080E_4518,
                    9 => 0x080E_47EC,
                    10 => 0x080E_4948,
                    _ => 0x080E_4A44,
                };
                let c = || unsafe {
                    match address {
                        0x080E_4518 => challenge_mode::battle_units(),
                        0x080E_47EC => challenge_mode::course_menu(),
                        0x080E_4948 => challenge_mode::round_rows(),
                        _ => challenge_mode::run(),
                    }
                };
                let rom = || {
                    crate::thumb::Cpu::call(address, &[], &mut ChallengeHost);
                };
                failures.extend(compare_runs(database_update, &c, &rom, &format!("case {case} at {address:#x} state {:#x}", rd16(0x0203_2E76))));
                assert!(failures.len() < 4, "{failures:#?}");
            }
            assert!(failures.is_empty(), "{failures:#?}");
        }

        mod battle_mode {
            unsafe extern "C" {
                #[link_name = "func_080BBA04"]
                pub fn run();
                pub fn native_test_run_for_yields(task: unsafe extern "C" fn(), yields: u32);
            }
        }

        static LEAD_IN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        /// A battle frame: the menu update plus the camera and sprite groups the main loop runs.
        extern "C" fn battle_update() {
            unsafe { update_sprite_groups() };
            database_update();
            let n = UPDATE_TRACE.lock().unwrap().len();
            wr8(0x0203_2F62, (n % 13 == 5) as u8); // the camera arrives now and then
            if LEAD_IN.load(std::sync::atomic::Ordering::Relaxed) && rd32(0x0203_0558) == 0x50 {
                // the menu is up: stop pressing
                *MENU_KEY_SCRIPT.lock().unwrap() = vec![0; 4000];
            }
        }

        /// The ROM's RunBattle, run the way the C one is: stopped at its `waits`th wait.
        unsafe extern "C" fn rom_battle() {
            // the ROM's stack starts empty, not with what an earlier run left in it
            for address in crate::thumb::STACK_BOTTOM..crate::thumb::STACK_TOP {
                wr8(address, 0);
            }
            crate::thumb::Cpu::call(0x080B_BA04, &[], &mut TitleHost(battle_update, 0, true));
        }

        /// Runs RunBattle for `waits` waits on both sides from the current memory.
        fn compare_battle(waits: u32, what: &str) -> Option<String> {
            let run = || unsafe { battle_mode::native_test_run_for_yields(battle_mode::run, waits) };
            let rom = || unsafe { battle_mode::native_test_run_for_yields(rom_battle, waits) };
            compare_runs(battle_update, &run, &rom, what)
        }

        /// A party and an encounter, with the battle about to start.
        fn stage_battle_start(next: &mut impl FnMut(u32) -> u32) {
            stage_pause(next);
            // no sprites of an earlier screen
            unsafe { battle_start::clear_sprite_pools() };
            for offset in 0..0x70 {
                wr8(0x0203_2E8C + offset, 0);
            }
            wr32(0x0202_1690, 9);
            wr32(0x0203_0558, 0); // the first phase
            wr8(0x0203_0664, 2); // a started battle
            for i in 0..8 {
                wr8(0x0203_055C + i, 0);
            }
            // the field transport: any other model leaves a stack slot unset in the ROM
            wr8(0x0202_ECF6, 0x69 + next(4) as u8);
            wr8(0x0203_0561, [0, 0, 2, 0xA][next(4) as usize]); // the kind of battle
            // where a defeated party wakes up
            // (some maps with a respawn point of their own, and the ones next to them)
            wr16(0x0202_ECF4, if next(2) == 0 { [0x39, 0x3A, 0x40, 0x41][next(4) as usize] } else { 0x30 + next(0x20) as u16 });
            wr16(0x0202_ECF4 + 0x22, next(0x180) as u16);
            wr16(0x0202_ECF4 + 0x24, next(0x180) as u16);
            wr8(0x0203_055F, next(3) as u8); // area
            wr8(0x0203_0560, next(4) as u8); // encounter
        }

        mod battle_start {
            unsafe extern "C" {
                #[link_name = "func_08094330"]
                pub fn clear_sprite_pools();
                #[link_name = "func_080C030C"]
                pub fn build_turn_order(updated: i32);
                #[link_name = "func_080BE600"]
                pub fn reset_effects();
                #[link_name = "func_080E9128"]
                pub fn player_units();
                #[link_name = "func_080E94A0"]
                pub fn enemy_units(area: u8, encounter: u8);
            }
        }

        #[test]
        fn battle_units_start_like_the_rom() {
            let Some(_guard) = setup() else { return };
            let mut failures = Vec::new();
            for case in 0..60u32 {
                let mut next = random_from(9500 + case);
                stage_menus(case);
                stage_battle_start(&mut next);
                let (area, encounter) = (next(3) as u8, next(4) as u8);
                let c = || unsafe {
                    battle_start::reset_effects();
                    battle_start::player_units();
                    battle_start::enemy_units(area, encounter);
                };
                let rom = || {
                    crate::thumb::Cpu::call(0x080B_E600, &[], &mut DatabaseHost);
                    crate::thumb::Cpu::call(0x080E_9128, &[], &mut DatabaseHost);
                    crate::thumb::Cpu::call(0x080E_94A0, &[u32::from(area), u32::from(encounter)], &mut DatabaseHost);
                };
                failures.extend(compare_runs(database_update, &c, &rom, &format!("case {case}")));
                assert!(failures.len() < 4, "{failures:#?}");
            }
            assert!(failures.is_empty(), "{failures:#?}");
        }

        /// Plays the battle's start from the current memory (the enemy announcements are
        /// clicked through) until the main menu shows. False if it did not get there.
        fn play_to_main_menu() -> bool {
            *MENU_KEY_SCRIPT.lock().unwrap() = [1u16, 0].repeat(200);
            UPDATE_TRACE.lock().unwrap().clear();
            LEAD_IN.store(true, std::sync::atomic::Ordering::Relaxed);
            unsafe {
                reward_ui::native_test_set_yield_hook(Some(battle_update));
                battle_mode::native_test_run_for_yields(battle_mode::run, 300);
                reward_ui::native_test_set_yield_hook(None);
            }
            LEAD_IN.store(false, std::sync::atomic::Ordering::Relaxed);
            UPDATE_TRACE.lock().unwrap().clear();
            rd32(0x0203_0558) == 0x50
        }

        /// Jumps into a phase of the battle: a unit that acts, a command, its argument, and
        /// now and then one side already destroyed.
        fn jump_to_phase(phase: u32, seed: u32) {
            let mut next = random_from(seed);
            // the enemy has six places; an encounter that is not one of the game's may fill more
            for offset in 0..0x270 * 2 {
                wr8(unit_addr(1, 6) + offset, 0);
            }
            wr32(0x0203_0558, phase);
            // a round has been prepared: the order the units act in
            unsafe { battle_start::build_turn_order(0) };
            // now and then a whole front row is gone, and the rear row comes forward
            let row = next(2);
            let rear_there = (3..6).any(|place| rd8(unit_addr(row, place)) != 0 && rd16(unit_addr(row, place) + 4) & 8 == 0);
            if next(4) == 0 && rear_there {
                for place in 0..3 {
                    wr16(unit_addr(row, place) + 4, rd16(unit_addr(row, place) + 4) | 8);
                }
            }
            // the unit that acts is one that is there
            let (side, mut slot) = (next(2), next(6));
            for _ in 0..6 {
                if rd8(unit_addr(side, slot)) != 0 && rd16(unit_addr(side, slot) + 4) & 8 == 0 {
                    break;
                }
                slot = (slot + 1) % 6;
            }
            // what a form change leaves in the rear equipment places
            for place in 3..8 {
                wr32(unit_addr(side, slot) + 0x50 + place * 4, next(0x40) | next(0x40) << 16);
            }
            wr8(0x0203_2E89, side as u8);
            wr8(0x0203_2E88, next(3) as u8);
            wr8(BATTLE_STATE + 0x27A4, side as u8);
            wr8(BATTLE_STATE + 0x27A5, slot as u8);
            wr32(BATTLE_STATE + 0x27A8, unit_addr(side, slot));
            wr32(BATTLE_STATE + 0x27AC, unit_addr(side, slot) + 0x70); // its pilot
            wr32(BATTLE_STATE + 0x27B0, unit_addr(side, slot) + 0xB0); // and its auxiliary pilot
            // each side's command: nothing or running away (anything else
            // would leave the resolving phase spinning without waiting)
            for side in 0..2 {
                // (a deck command needs the data its selection screen prepares)
                wr8(BATTLE_STATE + 0xA07C + side * 4, next(2) as u8 * 2);
                // an item or a deck command, and (for an item) the unit it goes to
                let argument = if phase == 0x3300 { 1 + next(8) } else { next(51) };
                wr8(BATTLE_STATE + 0xA07D + side * 4, argument as u8);
                wr8(BATTLE_STATE + 0xA07E + side * 4, next(6) as u8);
            }
            // a form change turns into a Zoid that has the unit's graphics
            wr8(BATTLE_STATE + 0x270E, rd8(unit_addr(side, slot)));
            // (the phases that look for a unit to act would search for ever without any)
            let destroyed = next(3);
            if destroyed != 0 && [0x1400, 0x1500, 0x4000, 0x5000, 0x6000, 0x7000, 0x9000].contains(&phase) {
                for slot in 0..6 {
                    wr16(unit_addr(destroyed - 1, slot) + 6, 0);
                }
            }
        }

        /// Phases a battle can be in, without the start-up and the link ones.
        const FORCE_LIST: [u32; 41] = [
            0x100, 0x200, 0x1000, 0x1010, 0x1020, 0x1030, 0x1100, 0x1200, 0x1210, 0x1300, 0x1310, 0x1320, 0x1330, 0x1340,
            0x1350, 0x1400, 0x1500, 0x2000, 0x2010, 0x2020, 0x2030, 0x2040, 0x2100, 0x2200, 0x2300, 0x2400, 0x3000,
            0x3010, 0x3100, 0x3200, 0x3300, 0x3400, 0x3500, 0x3600, 0x4000, 0x5000, 0x6000, 0x7000, 0x9000, 0x6000, 0x6000,
        ];

        mod battle_scene_run {
            unsafe extern "C" {
                #[link_name = "func_080CD6D8"]
                pub fn run();
                #[link_name = "func_080D1B78"]
                pub fn update_animation();
                #[link_name = "func_080D12DC"]
                pub fn update_camera();
                #[link_name = "func_080D1E58"]
                pub fn update_window();
                #[link_name = "func_080D2244"]
                pub fn update_shake();
                #[link_name = "func_080D0644"]
                pub fn update_equipment_animation();
                #[link_name = "func_080CD2DC"]
                pub fn animation_task();
            }
        }

        /// A frame of the scene: what its animation task does each time it wakes, then the usual update.
        extern "C" fn battle_scene_update() {
            unsafe {
                battle_scene_run::update_animation();
                battle_scene_run::update_camera();
                battle_scene_run::update_window();
                battle_scene_run::update_shake();
                battle_scene_run::update_equipment_animation();
            }
            battle_update();
        }

        unsafe extern "C" fn rom_battle_scene() {
            for address in crate::thumb::STACK_BOTTOM..crate::thumb::STACK_TOP {
                wr8(address, 0);
            }
            crate::thumb::Cpu::call(0x080C_D6D8, &[], &mut TitleHost(battle_scene_update, 0, true));
        }

        /// Plays a battle to the moment it leaves for a scene: the phase that starts it is
        /// jumped into, and the battle run until it returns with the scene's game mode.
        fn play_to_scene(phase: u32, seed: u32) -> bool {
            if !play_to_main_menu() {
                return false;
            }
            jump_to_phase(phase, seed);
            *MENU_KEY_SCRIPT.lock().unwrap() = vec![0; 4000];
            UPDATE_TRACE.lock().unwrap().clear();
            unsafe {
                reward_ui::native_test_set_yield_hook(Some(battle_update));
                battle_mode::native_test_run_for_yields(battle_mode::run, 800);
                reward_ui::native_test_set_yield_hook(None);
            }
            UPDATE_TRACE.lock().unwrap().clear();
            rd32(0x0202_1690) == 10
        }

        #[test]
        fn battle_scene_matches_the_rom() {
            let Some(_guard) = setup() else { return };
            let mut failures = Vec::new();
            let mut played = 0;
            let pristine = capture_memory();
            for case in 0..120u32 {
                restore_memory(&pristine);
                let mut next = random_from(12_000 + case);
                stage_menus(case);
                stage_battle_start(&mut next);
                if !play_to_scene([0x1300, 0x1300, 0x1300, 0x1320][case as usize % 4], 12_500 + case) {
                    continue;
                }
                played += 1;
                // mostly A, to pick the weapons and targets and play the attack out
                let mut keys = Vec::new();
                while keys.len() < 3000 {
                    let key = [1, 1, 1, 1, 1, 0, 0x40, 0x80, 0x10, 0x20, 0x100, 0x200, 2][next(13) as usize];
                    keys.extend([key, 0, 0]);
                }
                *MENU_KEY_SCRIPT.lock().unwrap() = keys;
                let run = || unsafe { battle_mode::native_test_run_for_yields(battle_scene_run::run, 1500) };
                let rom = || unsafe { battle_mode::native_test_run_for_yields(rom_battle_scene, 1500) };
                failures.extend(compare_runs(battle_scene_update, &run, &rom, &format!("case {case}")));
                assert!(failures.len() < 4, "{failures:#?}");
            }
            assert!(played >= 80, "only {played} battles reached a scene");
            assert!(failures.is_empty(), "{failures:#?}");
        }

        unsafe extern "C" fn rom_animation_task() {
            for address in crate::thumb::STACK_BOTTOM..crate::thumb::STACK_TOP {
                wr8(address, 0);
            }
            crate::thumb::Cpu::call(0x080C_D2DC, &[], &mut TitleHost(battle_update, 0, true));
        }

        /// The scene's animation task (`RunBattleSceneAnimationUpdates`), which also keeps up
        /// to eight clouds flying when the scene is the cloud one (setup byte 2 is 0xFD).
        #[test]
        fn battle_scene_animation_task_matches_the_rom() {
            let Some(_guard) = setup() else { return };
            let mut failures = Vec::new();
            let (mut played, mut with_clouds) = (0, 0);
            let pristine = capture_memory();
            for case in 0..60u32 {
                restore_memory(&pristine);
                let mut next = random_from(13_000 + case);
                stage_menus(case);
                stage_battle_start(&mut next);
                if !play_to_scene([0x1300, 0x1300, 0x1300, 0x1320][case as usize % 4], 13_500 + case) {
                    continue;
                }
                played += 1;
                // into the scene far enough for its animation to be set up
                let mut keys = Vec::new();
                while keys.len() < 3000 {
                    let key = [1, 1, 1, 0, 0x40, 0x80, 2][next(7) as usize];
                    keys.extend([key, 0, 0]);
                }
                *MENU_KEY_SCRIPT.lock().unwrap() = keys;
                unsafe { battle_mode::native_test_run_for_yields(battle_scene_run::run, 20 + next(80)) };
                let cloud_scene = case % 3 != 0;
                wr8(BATTLE_SETUP + 2, if cloud_scene { 0xFD } else { next(0xFD) as u8 });
                with_clouds += cloud_scene as u32;
                let yields = 5 + next(60);
                let run = || unsafe { battle_mode::native_test_run_for_yields(battle_scene_run::animation_task, yields) };
                let rom = || unsafe { battle_mode::native_test_run_for_yields(rom_animation_task, yields) };
                failures.extend(compare_runs(battle_update, &run, &rom, &format!("case {case}")));
                assert!(failures.len() < 4, "{failures:#?}");
            }
            assert!(played >= 40 && with_clouds >= 25, "{played} played, {with_clouds} cloud scenes");
            assert!(failures.is_empty(), "{failures:#?}");
        }

        #[test]
        fn battle_mode_matches_the_rom() {
            let Some(_guard) = setup() else { return };
            let mut failures = Vec::new();
            // every case starts from the same memory, so a failure repeats on its own
            let pristine = capture_memory();
            for case in 0..240u32 {
                restore_memory(&pristine);
                let mut next = random_from(9000 + case);
                stage_menus(case);
                stage_battle_start(&mut next);
                random_keys(&mut next);
                // the first cases play from the start; the others jump into each phase
                if case >= 12 {
                    assert!(play_to_main_menu(), "case {case}: the battle never reached its main menu");
                    jump_to_phase(FORCE_LIST[(case as usize - 12) % FORCE_LIST.len()], 9900 + case);
                    random_keys(&mut next);
                }
                failures.extend(compare_battle(1500, &format!("case {case}")));
                assert!(failures.len() < 4, "{failures:#?}");
            }
            assert!(failures.is_empty(), "{failures:#?}");
        }

        mod save_transfer {
            unsafe extern "C" {
                #[link_name = "func_08093EC8"]
                pub fn transfer(mode: u32, block: u32) -> i32;
                #[link_name = "func_080ECCE4"]
                pub fn write_sram(source: u32, destination: u32, count: u32, initial: i32) -> i32;
                #[link_name = "func_080ECD68"]
                pub fn call_r3(a: u32, b: u32, c: u32, routine: u32) -> i32;
                #[link_name = "func_080ED0CC"]
                pub fn compare_strings(a: u32, b: u32) -> i32;
            }
        }

        /// The ROM's TransferSaveBlock runs on the host's save routines, which the C one uses too.
        struct SaveHost;
        impl crate::thumb::Host for SaveHost {
            fn call(&mut self, address: u32, args: [u32; 4]) -> Option<u32> {
                use save_transfer::*;
                Some(unsafe {
                    match address {
                        0x080E_CCE4 => write_sram(args[0], args[1], args[2], 0) as u32,
                        0x080E_D0CC => compare_strings(args[0], args[1]) as u32,
                        _ => return None,
                    }
                })
            }
            // `bx r3` through the veneer: the routines in IWRAM that read and check the save
            fn call_pointer(&mut self, target: u32, args: [u32; 4]) -> u32 {
                unsafe { save_transfer::call_r3(args[0], args[1], args[2], target) as u32 }
            }
        }

        const SAVE_RAM: u32 = 0x0E00_0000;
        const SAVE_SIZE: usize = 0x1_0000;

        fn save_image() -> Vec<u8> {
            unsafe { std::slice::from_raw_parts(SAVE_RAM as usize as *const u8, SAVE_SIZE) }.to_vec()
        }

        fn restore_save(image: &[u8]) {
            unsafe { std::ptr::copy_nonoverlapping(image.as_ptr(), SAVE_RAM as usize as *mut u8, SAVE_SIZE) };
        }

        #[test]
        fn save_blocks_transfer_like_the_rom() {
            let Some(_guard) = setup() else { return };
            // the routines the game installs for reading and checking the save
            wr32(0x0300_7750, 0x0300_6AB1);
            wr32(0x0300_7754, 0x0300_6A11);
            let blocks: Vec<(u32, u32)> = (0..8).map(|i| (rd32(0x087A_0A58 + i * 8), rd32(0x087A_0A58 + i * 8 + 4))).collect();
            assert_eq!(blocks[7], (0, 0), "the table ends after seven blocks");
            let start = capture_memory();
            let mut failures = Vec::new();
            for case in 0..400u32 {
                restore_memory(&start);
                let mut next = random_from(11_000 + case);
                // a save of the game's blocks, then damaged in some way
                for byte in 0..SAVE_SIZE as u32 {
                    wr8(SAVE_RAM + byte, 0xFF);
                }
                for &(address, size) in &blocks[..7] {
                    for byte in 0..size {
                        wr8(address + byte, next(256) as u8);
                    }
                }
                let saved = next(4) != 0; // otherwise a new cartridge
                if saved {
                    for block in 0..7 {
                        unsafe { save_transfer::transfer(0, block) };
                    }
                }
                let end = 4 + blocks[..7].iter().map(|b| b.1 as usize + 12).sum::<usize>();
                for _ in 0..next(4) {
                    let at = [next(4), 4 + next(11), 4 + next(end as u32 - 4)][next(3) as usize];
                    wr8(SAVE_RAM + at, next(256) as u8);
                }
                if next(5) == 0 {
                    // one block's tag erased, as on a cartridge written only that far
                    let first = 4 + blocks[..next(7) as usize].iter().map(|b| b.1 + 12).sum::<u32>();
                    for byte in 0..11 {
                        wr8(SAVE_RAM + first + byte, 0xFF);
                    }
                }
                // what the game holds differs from what was saved
                for &(address, size) in &blocks[..7] {
                    if next(2) == 0 {
                        for byte in 0..size.min(16) {
                            wr8(address + byte, next(256) as u8);
                        }
                    }
                }
                let (mode, block) = ([0u32, 1, 1, 2, 2, 3, 4, 0x100, 0x101, 0xFF][next(10) as usize], next(9) + if next(8) == 0 { 0x100 } else { 0 });
                let before = (capture_memory(), save_image());
                let c = unsafe { save_transfer::transfer(mode, block) };
                let after_c = (capture_memory(), save_image());
                restore_memory(&before.0);
                restore_save(&before.1);
                let rom = crate::thumb::Cpu::call(0x0809_3EC8, &[mode, block], &mut SaveHost) as i32;
                let after_rom = (capture_memory(), save_image());
                if c != rom || after_c.1 != after_rom.1 || first_difference(&after_c.0, &after_rom.0).is_some() {
                    failures.push(format!("case {case} mode {mode} block {block}: C {c}, ROM {rom}, memory {:?}, save equal {}", first_difference(&after_c.0, &after_rom.0), after_c.1 == after_rom.1));
                }
                restore_save(&before.1);
            }
            assert!(failures.is_empty(), "{failures:#?}");
        }

        mod plumbing {
            unsafe extern "C" {
                #[link_name = "func_08092558"]
                pub fn init_hblank_callbacks();
                #[link_name = "func_08094290"]
                pub fn set_hblank_callback(index: u8, callback: i32);
                #[link_name = "func_080942E0"]
                pub fn clear_hblank_callback(index: u8);
                #[link_name = "func_080925A4"]
                pub fn insert_scanline_event(event: u32);
                #[link_name = "func_08092348"]
                pub fn arm_scanline_events();
                #[link_name = "func_0809289C"]
                pub fn init_deferred_callbacks();
                #[link_name = "func_080928D0"]
                pub fn queue_deferred_callback(callback: u32, argument: u32) -> i32;
                #[link_name = "func_0809290C"]
                pub fn run_deferred_callbacks();
                #[link_name = "func_080952AC"]
                pub fn process_transfer_queue();
                #[link_name = "func_08094578"]
                pub fn sort_active_sprites();
                #[link_name = "func_080ECD60"]
                pub fn call_function_r1(argument: u32, function: u32) -> i32;
                #[link_name = "func_080ED098"]
                pub fn seed_libc_random(seed: i32);
            }
        }

        /// The ROM with the host's copy and call helpers.
        struct PlumbingHost;
        impl crate::thumb::Host for PlumbingHost {
            fn call(&mut self, address: u32, args: [u32; 4]) -> Option<u32> {
                match address {
                    0x080E_CD2C => { unsafe { bios_cpu_set(args[0] as usize, args[1] as usize, args[2]) }; Some(0) }
                    0x080E_CD60 => Some(unsafe { plumbing::call_function_r1(args[0], args[1]) } as u32),
                    // the 64-bit host's copy of the libc seed (the ROM's reads a pointer table)
                    0x080E_D098 => { unsafe { plumbing::seed_libc_random(args[0] as i32) }; Some(0) }
                    _ => None,
                }
            }
            fn call_pointer(&mut self, target: u32, _args: [u32; 4]) -> u32 {
                panic!("a callback at {target:#x}, table {:x?}", (0..9u32).map(|i| (rd32(0x0300_09F0 + i * 16), rd32(0x0300_09F0 + i * 16 + 4), rd32(0x0300_09F0 + i * 16 + 8))).collect::<Vec<_>>())
            }
        }

        /// The small pieces of game plumbing the hardware layer used to hand-write: HBlank
        /// callbacks, scanline events, deferred callbacks, the transfer queue and the sprite sort.
        #[test]
        fn game_plumbing_matches_the_rom() {
            let Some(_guard) = setup() else { return };
            let start = capture_memory();
            let noop = 0x0809_2555u32;
            let mut failures = Vec::new();
            let mut seen = [0u32; 7];
            for case in 0..600u32 {
                restore_memory(&start);
                let mut next = random_from(31_000 + case);
                let kind = (case % 7) as usize;
                // each case: the same step on both sides from one random state
                let other = 0x0800_0000 + next(0x1000) * 2 + 1;
                for slot in 0..3 {
                    wr32(0x0300_0000 + slot * 4, if next(3) == 0 { other } else { noop });
                }
                wr16(0x0400_0200, next(0x10000) as u16);
                wr16(0x0400_0004, next(0x10000) as u16);
                let (args, name): ([u32; 2], &str);
                // scanline events: a random list built by the ROM's own inserts is not needed;
                // random events in EWRAM are linked through the real routine on both sides
                let events: Vec<u32> = (0..next(5)).map(|i| 0x0200_8000 + i * 16).collect();
                for &event in &events {
                    wr8(event, next(6) as u8);
                    wr32(event + 4, 0x0809_2555);
                    wr32(event + 8, 0xFFFF_FFFF);
                    wr32(event + 12, 0xFFFF_FFFF);
                }
                let chain = events.len() as u32;
                if chain > 0 && next(3) != 0 {
                    // a consistent list: events sorted by scanline, linked back to front
                    let mut sorted = events.clone();
                    sorted.sort_by_key(|&e| rd8(e));
                    if next(2) == 0 {
                        sorted.reverse();
                    }
                    for (i, &event) in sorted.iter().enumerate() {
                        wr32(event + 12, if i == 0 { 0xFFFF_FFFF } else { sorted[i - 1] });
                        wr32(event + 8, if i + 1 == sorted.len() { 0xFFFF_FFFF } else { sorted[i + 1] });
                    }
                    wr32(0x0300_0880, if next(2) == 0 { *sorted.last().unwrap() } else { sorted[0] });
                } else {
                    wr32(0x0300_0880, if chain > 0 && next(2) == 0 { events[0] } else { 0xFFFF_FFFF });
                }
                wr32(0x0300_0884, 0xFFFF_FFFF);
                wr8(0x0300_0888, next(2) as u8);
                let extra = 0x0200_8100u32;
                wr8(extra, next(7) as u8);
                wr32(extra + 4, 0x0809_2555);
                // deferred callbacks
                unsafe { plumbing::init_deferred_callbacks() };
                // (the table is garbage before the ROM's own initialiser runs in kind 6)
                for i in 0..9u32 {
                    if next(2) == 0 {
                        let base = 0x0300_09F0 + i * 16;
                        wr32(base + 4, [0x0809_2555, 0x080E_D099, 0xFFFF_FFFF][next(3) as usize]);
                        wr32(base + 8, next(1000));
                        wr8(base + 12, next(3) as u8);
                    }
                }
                // the transfer queue: sources and destinations stay in memory the copy may touch
                for i in 0..16u32 {
                    let at = 0x0300_5DE8 + i * 16;
                    let flags = next(4);
                    wr32(at, flags);
                    wr32(at + 4, 0x0201_0000 + next(0x800) * 2);
                    wr32(at + 8, [0x0600_4000 + next(0x400) * 2, 0x0202_0000 + next(0x400) * 2][next(2) as usize]);
                    wr16(at + 12, 1 + next(40) as u16);
                    wr16(at + 14, if flags & 2 != 0 { next(7) as u16 } else { 0 });
                }
                for byte in 0x0201_0000u32..0x0201_2000 {
                    wr8(byte, next(256) as u8);
                }
                // the sprite pool: flags that decide the order, y values that tie
                for i in 0..128u32 {
                    let at = 0x0300_3FE4 + i * 56;
                    let mut flags = next(1 << 20);
                    flags = (flags & !0xC0 & !0x300 & !1 & !0x40000) | (next(4) << 6) | (next(4) << 8) | (next(3).min(1)) | (next(2) << 18);
                    if next(5) == 0 {
                        flags &= !1;
                    }
                    wr32(at, flags);
                    wr16(at + 6, next(6) as u16);
                }
                for i in 0..128u32 {
                    wr32(0x0300_5BE4 + i * 4, next(0xFFFF_FFFF));
                }
                wr8(0x0300_5DE4, next(256) as u8);
                match kind {
                    0 => {
                        name = "set hblank callback";
                        let (index, callback) = (next(5) as u8, next(0x1000_0000) as i32);
                        args = [index as u32, callback as u32];
                    }
                    1 => {
                        name = "clear hblank callback";
                        args = [next(5), 0];
                    }
                    2 => {
                        name = "insert scanline event";
                        args = [extra, 0];
                    }
                    3 => {
                        name = "arm scanline events";
                        args = [0, 0];
                    }
                    4 => {
                        name = "deferred callbacks";
                        args = [[0x0809_2555, 0x080E_D099, 0x0809_2555][next(3) as usize], next(1000)];
                    }
                    5 => {
                        name = "transfer queue and sprite sort";
                        args = [0, 0];
                    }
                    _ => {
                        name = "initialisers";
                        for byte in 0x0300_09F0..0x0300_0A80u32 {
                            wr8(byte, next(256) as u8);
                        }
                        args = [0, 0];
                    }
                }
                seen[kind] += 1;
                let before = capture_memory();
                let c_result = unsafe {
                    match kind {
                        0 => { plumbing::set_hblank_callback(args[0] as u8, args[1] as i32); 0 }
                        1 => { plumbing::clear_hblank_callback(args[0] as u8); 0 }
                        2 => { plumbing::insert_scanline_event(args[0]); 0 }
                        3 => { plumbing::arm_scanline_events(); 0 }
                        4 => {
                            let queued = plumbing::queue_deferred_callback(args[0], args[1]);
                            plumbing::run_deferred_callbacks();
                            queued
                        }
                        5 => { plumbing::process_transfer_queue(); plumbing::sort_active_sprites(); 0 }
                        _ => { plumbing::init_hblank_callbacks(); plumbing::init_deferred_callbacks(); 0 }
                    }
                };
                let after_c = capture_memory();
                restore_memory(&before);
                let mut host = PlumbingHost;
                let rom_result = match kind {
                    0 => { crate::thumb::Cpu::call(0x0809_4290, &[args[0], args[1]], &mut host); 0 }
                    1 => { crate::thumb::Cpu::call(0x0809_42E0, &[args[0]], &mut host); 0 }
                    2 => { crate::thumb::Cpu::call(0x0809_25A4, &[args[0]], &mut host); 0 }
                    3 => { crate::thumb::Cpu::call(0x0809_2348, &[], &mut host); 0 }
                    4 => {
                        let queued = crate::thumb::Cpu::call(0x0809_28D0, &[args[0], args[1]], &mut host) as i32;
                        crate::thumb::Cpu::call(0x0809_290C, &[], &mut host);
                        queued
                    }
                    5 => {
                        crate::thumb::Cpu::call(0x0809_52AC, &[], &mut host);
                        crate::thumb::Cpu::call(0x0809_4578, &[], &mut host);
                        0
                    }
                    _ => {
                        crate::thumb::Cpu::call(0x0809_2558, &[], &mut host);
                        crate::thumb::Cpu::call(0x0809_289C, &[], &mut host);
                        0
                    }
                };
                let after_rom = capture_memory();
                if c_result != rom_result || first_difference(&after_c, &after_rom).is_some() {
                    failures.push(format!("case {case} ({name}) args {args:x?}: C {c_result}, ROM {rom_result}, {:?}", first_difference(&after_c, &after_rom)));
                }
            }
            assert!(seen.iter().all(|&n| n > 50), "{seen:?}");
            assert!(failures.is_empty(), "{} failures: {:#?}", failures.len(), &failures[..failures.len().min(8)]);
        }

        mod audio_engine {
            unsafe extern "C" {
                #[link_name = "func_08092E2C"]
                pub fn initialize_audio();
                #[link_name = "func_08092E84"]
                pub fn play_song(song: i32);
                #[link_name = "func_08092E74"]
                pub fn play_or_continue_song(song: i32);
                #[link_name = "func_08092EA0"]
                pub fn stop_song(song: i32);
                #[link_name = "func_08092F0C"]
                pub fn set_song_volume(song: i32, volume: i32);
                #[link_name = "func_08092F3C"]
                pub fn fade_out_song(song: i32, duration: i32);
                pub fn native_test_set_silent_audio(silent: i32);
                #[link_name = "func_080EAAA4"]
                pub fn sound_main();
                #[link_name = "func_080EB084"]
                pub fn sound_vsync();
                #[link_name = "func_08092EB0"]
                pub fn song_player_stopped(song: i32) -> i32;
                #[link_name = "func_08092EE4"]
                pub fn music_player_stopped(player: i32) -> i32;
                #[link_name = "func_080ECD2C"]
                pub fn bios_cpu_set(source: usize, destination: usize, control: u32);
                #[link_name = "func_080ECD28"]
                pub fn bios_cpu_fast_set(source: usize, destination: usize, control: u32);
            }
        }

        /// The ROM's sound engine on the host's BIOS copies.
        struct AudioHost;
        impl crate::thumb::Host for AudioHost {
            fn call(&mut self, address: u32, args: [u32; 4]) -> Option<u32> {
                use audio_engine::*;
                // an ARM routine: the high word of a 32-bit product
                if address == 0x080E_AA94 {
                    return Some(((args[0] as u64 * args[1] as u64) >> 32) as u32);
                }
                unsafe {
                    match address {
                        0x080E_CD2C => bios_cpu_set(args[0] as usize, args[1] as usize, args[2]),
                        0x080E_CD28 => bios_cpu_fast_set(args[0] as usize, args[1] as usize, args[2]),
                        _ => return None,
                    }
                }
                Some(0)
            }
            fn call_pointer(&mut self, target: u32, _args: [u32; 4]) -> u32 {
                panic!("the sound engine called {target:#x}")
            }
        }

        /// What the engine changes: the compared memory, and IWRAM up to the interpreter's stack.
        fn audio_state() -> Vec<u8> {
            let mut image = capture_memory();
            image.extend_from_slice(unsafe { std::slice::from_raw_parts(0x0300_7000usize as *const u8, 0xE00) });
            image
        }

        fn restore_audio_state(image: &[u8]) {
            restore_memory(image);
            let tail = &image[image.len() - 0xE00..];
            unsafe { std::ptr::copy_nonoverlapping(tail.as_ptr(), 0x0300_7000usize as *mut u8, 0xE00) };
        }

        /// The engine's own memory and the sound registers: IWRAM from the music tracks up, and IO.
        fn engine_image() -> Vec<u8> {
            let mut image = Vec::new();
            for (base, size) in [(0x0300_6000u32, 0x1D00usize), (0x0400_0000, 0x400)] {
                image.extend_from_slice(unsafe { std::slice::from_raw_parts(base as usize as *const u8, size) });
            }
            image
        }

        fn restore_engine_image(image: &[u8]) {
            unsafe {
                std::ptr::copy_nonoverlapping(image.as_ptr(), 0x0300_6000usize as *mut u8, 0x1D00);
                std::ptr::copy_nonoverlapping(image[0x1D00..].as_ptr(), 0x0400_0000usize as *mut u8, 0x400);
            }
        }

        fn engine_difference(a: &[u8], b: &[u8]) -> Option<String> {
            let at = (0..a.len()).find(|&i| a[i] != b[i])?;
            let address = if at < 0x1D00 { 0x0300_6000 + at as u32 } else { 0x0400_0000 + (at - 0x1D00) as u32 };
            let count = (0..a.len()).filter(|&i| a[i] != b[i]).count();
            Some(format!("{address:#010x}: C {:#04x}, ROM {:#04x} ({count} bytes differ)", a[at], b[at]))
        }

        /// The engine's stack use is small: only the top is cleared (the rest of IWRAM holds the host's data).
        fn clear_interpreter_stack() {
            for address in crate::thumb::STACK_TOP - 0x200..crate::thumb::STACK_TOP {
                wr8(address, 0);
            }
        }

        /// The ROM's SoundMain: the players, the PSG voices and the mixer.
        fn rom_sound_main() {
            crate::thumb::Cpu::call(0x080E_AAA4, &[], &mut AudioHost);
        }

        /// The ROM's initialisation, without the waits for a scanline (the host never gets there).
        fn rom_initialize_audio() {
            let old = [rd16(0x080E_BC04), rd16(0x080E_BC0C)];
            wr16(0x080E_BC04, 0x46C0);
            wr16(0x080E_BC0C, 0x46C0);
            clear_interpreter_stack();
            crate::thumb::Cpu::call(0x0809_2E2C, &[], &mut AudioHost);
            wr16(0x080E_BC04, old[0]);
            wr16(0x080E_BC0C, old[1]);
        }

        fn song_count() -> u32 {
            (0..400).find(|&i| rd32(0x086A_46C4 + i * 8) >> 24 != 8).unwrap_or(400)
        }

        /// Song table entries that are songs: tracks in the ROM, a tone table in the ROM.
        fn valid_songs() -> Vec<u32> {
            (0..song_count())
                .filter(|&i| {
                    let header = rd32(0x086A_46C4 + i * 8);
                    let tracks = rd8(header);
                    (1..=16).contains(&tracks)
                        && rd32(header + 4) >> 24 == 8
                        && (0..tracks as u32).all(|t| rd32(header + 8 + t * 4) >> 24 == 8)
                })
                .collect()
        }

        #[test]
        fn the_sound_engine_starts_like_the_rom() {
            let Some(_guard) = setup() else { return };
            unsafe { audio_engine::native_test_set_silent_audio(0) };
            let start = audio_state();
            unsafe { audio_engine::initialize_audio() };
            let c = audio_state();
            restore_audio_state(&start);
            rom_initialize_audio();
            let rom = audio_state();
            assert_ne!(rd32(0x0300_7FF0), 0, "the engine was set up");
            let (c_tail, rom_tail) = (&c[c.len() - 0xE00..], &rom[rom.len() - 0xE00..]);
            let differing: Vec<String> = (0..0xD00).filter(|&i| c_tail[i] != rom_tail[i]).take(16).map(|i| format!("{:#x}: C {:#x} ROM {:#x}", 0x0300_7000 + i, c_tail[i], rom_tail[i])).collect();
            assert!(differing.is_empty(), "{differing:#?}");
            assert_eq!(first_difference(&c[..c.len() - 0xE00], &rom[..rom.len() - 0xE00]), None);
            assert!(song_count() > 50, "{} songs", song_count());
        }

        #[test]
        fn music_plays_like_the_rom() {
            let Some(_guard) = setup() else { return };
            unsafe { audio_engine::native_test_set_silent_audio(0) };
            let start = audio_state();
            unsafe { audio_engine::initialize_audio() };
            let ready = audio_state();
            let songs = valid_songs();
            assert!(songs.len() > 40, "{} songs", songs.len());
            let mut failures = Vec::new();
            let (mut mixed_bytes, mut looped, mut interpolated, mut phases) = (0usize, 0usize, 0usize, [0usize; 0x58]);
            for case in 0..60u32 {
                restore_audio_state(&ready);
                let mut next = random_from(13_000 + case);
                let song = songs[if case < 40 { (case as usize * songs.len()) / 40 } else { next(songs.len() as u32) as usize }] as i32;
                let frames = 60 + next(300);
                // what is done to the song, and when
                let action = next(7);
                let other = songs[next(songs.len() as u32) as usize] as i32;
                let at = 1 + next(frames - 1);
                let mut state = engine_image();
                let mut log = format!("case {case} song {song} action {action} at {at}:");
                for side in 0..2 {
                    // the same start on both sides
                    let _ = side;
                }
                // start
                restore_engine_image(&state);
                unsafe { audio_engine::play_song(song) };
                let c_start = engine_image();
                restore_engine_image(&state);
                clear_interpreter_stack();
                crate::thumb::Cpu::call(0x0809_2E84, &[song as u32], &mut AudioHost);
                let rom_start = engine_image();
                if let Some(d) = engine_difference(&c_start, &rom_start) {
                    failures.push(format!("{log} starting: {d}"));
                    continue;
                }
                state = c_start;
                for frame in 0..frames {
                    restore_engine_image(&state);
                    if frame == at {
                        match action {
                            1 => unsafe { audio_engine::stop_song(song) },
                            2 => unsafe { audio_engine::fade_out_song(song, 60 + (case as i32 % 3) * 100) },
                            3 => unsafe { audio_engine::set_song_volume(song, (case as i32 * 37) % 300) },
                            4 => unsafe { audio_engine::play_or_continue_song(song) },
                            5 => unsafe { audio_engine::play_song(other) },
                            6 => unsafe { audio_engine::play_or_continue_song(other) },
                            _ => {}
                        }
                    }
                    unsafe { audio_engine::sound_vsync() };
                    let c_queries = unsafe { [audio_engine::song_player_stopped(song), audio_engine::song_player_stopped(other), audio_engine::music_player_stopped(0), audio_engine::music_player_stopped(1), audio_engine::music_player_stopped(2), audio_engine::music_player_stopped(3)] };
                    unsafe { audio_engine::sound_main() };
                    let c = engine_image();
                    restore_engine_image(&state);
                    clear_interpreter_stack();
                    if frame == at {
                        match action {
                            1 => { crate::thumb::Cpu::call(0x0809_2EA0, &[song as u32], &mut AudioHost); }
                            2 => { crate::thumb::Cpu::call(0x0809_2F3C, &[song as u32, (60 + (case as i32 % 3) * 100) as u32], &mut AudioHost); }
                            3 => { crate::thumb::Cpu::call(0x0809_2F0C, &[song as u32, ((case as i32 * 37) % 300) as u32], &mut AudioHost); }
                            4 => { crate::thumb::Cpu::call(0x0809_2E74, &[song as u32], &mut AudioHost); }
                            5 => { crate::thumb::Cpu::call(0x0809_2E84, &[other as u32], &mut AudioHost); }
                            6 => { crate::thumb::Cpu::call(0x0809_2E74, &[other as u32], &mut AudioHost); }
                            _ => {}
                        }
                    }
                    crate::thumb::Cpu::call(0x080E_B084, &[], &mut AudioHost);
                    let rom_queries = [
                        crate::thumb::Cpu::call(0x0809_2EB0, &[song as u32], &mut AudioHost),
                        crate::thumb::Cpu::call(0x0809_2EB0, &[other as u32], &mut AudioHost),
                        crate::thumb::Cpu::call(0x0809_2EE4, &[0], &mut AudioHost),
                        crate::thumb::Cpu::call(0x0809_2EE4, &[1], &mut AudioHost),
                        crate::thumb::Cpu::call(0x0809_2EE4, &[2], &mut AudioHost),
                        crate::thumb::Cpu::call(0x0809_2EE4, &[3], &mut AudioHost),
                    ];
                    if c_queries.map(|q| q as u32) != rom_queries {
                        log.push_str(&format!(" frame {frame}: queries C {c_queries:?}, ROM {rom_queries:?}"));
                        failures.push(log.clone());
                        break;
                    }
                    if std::env::var("AUDIO_TRACE").is_ok() { eprintln!("rom {case} song {song} frame {frame} action {action} at {at}"); }
                    rom_sound_main();
                    let rom = engine_image();
                    if let Some(d) = engine_difference(&c, &rom) {
                        log.push_str(&format!(" frame {frame}: {d}"));
                        failures.push(log.clone());
                        break;
                    }
                    state = c;
                    // what the mix did: sound in the buffer, and the phase of each channel
                    mixed_bytes += (0..0x630u32).filter(|&i| rd8(0x0300_6B30 + 0x350 + i) != 0).count();
                    for channel in 0..12u32 {
                        let at = 0x0300_6B30 + 0x50 + channel * 0x40;
                        phases[(rd8(at) & 0x57) as usize % 0x58] += 1;
                        if rd8(at) & 0x10 != 0 { looped += 1 }
                        if rd8(at) != 0 && rd8(at + 1) & 8 == 0 { interpolated += 1 }
                    }
                }
            }
            eprintln!("mixed {mixed_bytes} bytes; channel phases {:?}; looping {looped}, interpolating {interpolated}", phases.iter().enumerate().filter(|(_, &n)| n > 0).collect::<Vec<_>>());
            assert!(mixed_bytes > 100_000 && looped > 1000 && interpolated > 1000, "the songs barely mix");
            restore_audio_state(&start);
            assert!(failures.is_empty(), "{failures:#?}");
        }

        /// Direct-sound samples the songs use: ROM wave headers with a plausible size and loop.
        fn ripe_waves() -> Vec<u32> {
            let mut waves = Vec::new();
            for song in valid_songs() {
                let header = rd32(0x086A_46C4 + song * 8);
                let tones = rd32(header + 4);
                for tone in 0..128u32 {
                    let entry = tones + tone * 12;
                    if rd8(entry) & !8 != 0 {
                        continue;
                    }
                    let wave = rd32(entry + 4);
                    if wave >> 24 != 8 || wave % 4 != 0 {
                        continue;
                    }
                    let (start, size) = (rd32(wave + 8), rd32(wave + 12));
                    if (1..0x40000).contains(&size) && start <= size && !waves.contains(&wave) {
                        waves.push(wave);
                    }
                }
            }
            waves
        }

        #[test]
        fn the_mixer_matches_the_rom_on_any_channel_state() {
            let Some(_guard) = setup() else { return };
            unsafe { audio_engine::native_test_set_silent_audio(0) };
            let start = audio_state();
            unsafe { audio_engine::initialize_audio() };
            let ready = audio_state();
            let waves = ripe_waves();
            assert!(waves.len() > 20, "{} waves", waves.len());
            const SOUND: u32 = 0x0300_6B30;
            let mut failures = Vec::new();
            let (mut ended, mut looped_back, mut fixed) = (0, 0, 0);
            for case in 0..400u32 {
                restore_audio_state(&ready);
                let mut next = random_from(14_000 + case);
                wr8(SOUND + 5, if next(3) == 0 { 0 } else { next(256) as u8 }); // reverb
                wr8(SOUND + 7, next(16) as u8); // master volume
                wr8(SOUND + 6, [1, 4, 12, 12][next(4) as usize]); // channels in use
                let period = rd8(SOUND + 11) as u32;
                let spf = rd32(SOUND + 16);
                for channel in 0..12u32 {
                    let at = SOUND + 0x50 + channel * 0x40;
                    let wave = waves[next(waves.len() as u32) as usize];
                    let size = rd32(wave + 12);
                    let flags = [0u32, 0x80, 0xC0, 0x03, 0x02, 0x01, 0x43, 0x42, 0x41, 0x04, 0x05, 0x13, 0x12, 0x11, 0x93, 0x44, 0x40, 0x07][next(18) as usize] as u8;
                    wr8(at, flags);
                    wr8(at + 1, [0u8, 8, 0, 8, 0x10][next(5) as usize]);
                    for field in [2, 3, 4, 5, 6, 7, 9, 12] {
                        wr8(at + field, [0u8, 1, 2, next(256) as u8, next(256) as u8, 255][next(6) as usize]);
                    }
                    wr8(at + 13, next(6) as u8);
                    // runs out of samples soon, or has plenty
                    let count = [1u32, 2, 3, 4, 5, 9, spf, spf + 3, size][next(9) as usize].min(size);
                    wr32(at + 24, count);
                    wr32(at + 28, next(0x80_0000));
                    wr32(at + 32, [0u32, 0x100, 0x2000, 0x8000, 0x40000, next(0x20_0000)][next(6) as usize]);
                    wr32(at + 36, wave);
                    wr32(at + 40, wave + 16 + if size > 8 { next(size - count.min(size - 1)) } else { 0 });
                }
                wr8(SOUND + 4, 1 + next(period + 1) as u8); // where in the buffer this frame goes
                if next(4) == 0 {
                    wr8(SOUND + 12, 1 + next(30) as u8); // a limit on the time spent mixing
                    wr16(0x0400_0006, next(228) as u16);
                }
                // the mixer adds into what is there
                for byte in 0..0x630u32 {
                    wr8(SOUND + 0x350 + byte, next(256) as u8);
                }
                let before = engine_image();
                unsafe { audio_engine::sound_main() };
                let c = engine_image();
                restore_engine_image(&before);
                clear_interpreter_stack();
                rom_sound_main();
                let rom = engine_image();
                if let Some(d) = engine_difference(&c, &rom) {
                    failures.push(format!("case {case}: {d}"));
                }
                for channel in 0..12u32 {
                    let at = SOUND + 0x50 + channel * 0x40;
                    ended += (rd8(at) == 0) as u32;
                    looped_back += (rd8(at) & 0x10 != 0) as u32;
                    fixed += (rd8(at + 1) & 8 != 0 && rd8(at) != 0) as u32;
                }
            }
            eprintln!("channels ended {ended}, looping {looped_back}, fixed {fixed}");
            restore_audio_state(&start);
            assert!(failures.is_empty(), "{:#?}", &failures[..failures.len().min(8)]);
        }

        /// The PSG synthesiser fed by the real engine: which songs use which channels.
        #[test]
        fn songs_drive_the_psg_channels() {
            use std::sync::Mutex;
            static APU: Mutex<Option<crate::apu::Apu>> = Mutex::new(None);
            extern "C" fn ignore(_: u32, _: u32) {}
            extern "C" fn write(address: u32, value: u32) {
                if let Some(apu) = APU.lock().unwrap().as_mut() {
                    apu.write(address, value as u8);
                }
            }
            unsafe extern "C" {
                fn native_set_register_sink(sink: extern "C" fn(u32, u32));
            }
            let Some(_guard) = setup() else { return };
            unsafe { audio_engine::native_test_set_silent_audio(0) };
            let start = audio_state();
            unsafe { audio_engine::initialize_audio() };
            let ready = audio_state();
            let (mut with_sound, mut loudest) = (0, 0.0f32);
            let songs = valid_songs();
            for &song in songs.iter().step_by(3) {
                restore_audio_state(&ready);
                *APU.lock().unwrap() = Some(crate::apu::Apu::new());
                // the engine set the master switches at start-up: replay them
                for register in [0x80u32, 0x81, 0x82, 0x84] {
                    let value = rd8(0x0400_0000 + register);
                    APU.lock().unwrap().as_mut().unwrap().write(0x0400_0000 + register, value);
                }
                unsafe {
                    native_set_register_sink(write);
                    audio_engine::play_song(song as i32);
                }
                let (spf, rate) = (rd32(0x0300_6B30 + 16) as usize, rd32(0x0300_6B30 + 20) as f32);
                let mut peak = 0.0f32;
                for _ in 0..300 {
                    unsafe {
                        audio_engine::sound_vsync();
                        audio_engine::sound_main();
                    }
                    let samples = APU.lock().unwrap().as_mut().unwrap().render(spf, rate);
                    assert!(samples.iter().all(|s| s.is_finite() && s.abs() < 4.0), "song {song}: {samples:?}");
                    peak = samples.iter().fold(peak, |m, s| m.max(s.abs()));
                }
                with_sound += (peak > 0.02) as u32;
                loudest = loudest.max(peak);
            }
            unsafe { native_set_register_sink(ignore) };
            *APU.lock().unwrap() = None;
            restore_audio_state(&start);
            eprintln!("{with_sound} of {} songs drive the PSG channels, loudest {loudest}", songs.len().div_ceil(3));
            assert!(with_sound > 3 && loudest < 1.5, "{with_sound} songs, loudest {loudest}");
        }

        #[test]
        fn zoid_data_and_item_screens_match_the_rom() {
            pause_screens_match_the_rom(2000, 160, &[(0x080B_0980, None), (0x080A_F924, None)]);
        }

        #[test]
        fn pilot_and_team_screens_match_the_rom() {
            pause_screens_match_the_rom(3000, 240, &[(0x080B_2108, None), (0x080B_35D4, Some(0)), (0x080B_35D4, Some(1))]);
        }

        #[test]
        fn equipment_screen_matches_the_rom() {
            pause_screens_match_the_rom(4000, 160, &[(0x080B_0D38, None)]);
        }

        /// Units with equipment, effects and turn order places, for what the deck
        /// commands do to them.
        fn stage_deck_units(next: &mut impl FnMut(u32) -> u32) {
            stage_battle_results(next(14));
            for side in 0..2u32 {
                for slot in 0..6u32 {
                    let unit = unit_addr(side, slot);
                    wr8(unit, if next(5) == 0 { 0 } else { 1 + next(120) as u8 });
                    wr8(unit + 1, next(3) as u8);
                    wr16(unit + 4, [0, 0, 8, 0x40, 0x20][next(5) as usize]);
                    for byte in 18..54 {
                        wr8(unit + byte, next(20) as u8);
                    }
                    wr8(unit + 56, next(5) as u8);
                    wr16(unit + 16, 1 + next(200) as u16); // level
                    wr16(unit + 58, 100 + next(900) as u16);
                    for part in 0..8 {
                        wr16(unit + 80 + part * 4, next(4) as u16);
                        wr16(unit + 82 + part * 4, if next(2) == 0 { 0 } else { 1 + next(90) as u16 });
                    }
                }
            }
            for i in 0..6 {
                wr8(BATTLE_STATE + 0x2700 + i, i as u8);
                wr8(BATTLE_STATE + 0x2706 + i, 0xFF);
            }
        }

        #[test]
        fn deck_command_unit_helpers_match_the_rom() {
            let Some(_guard) = setup() else { return };
            unsafe extern "C" {
                #[link_name = "func_080C052C"]
                fn revive(side: u8, slot: u8);
                #[link_name = "func_080C3440"]
                fn absorb(side: u8, into: u8, part: u8);
                #[link_name = "func_080C34A4"]
                fn combine(side: u8, slot: u8, model: u8);
            }
            let mut failures: Vec<String> = Vec::new();
            for case in 0..48u32 {
                let mut next = random_from(7000 + case);
                stage_deck_units(&mut next);
                let (mut side, mut slot) = (next(2) as u8, next(6) as u8);
                if case % 3 == 0 {
                    // a real Zoid, so that its maximum HP survives recalculation
                    stage_menus(case);
                    stage_pause(&mut next);
                    stage_deck_party(&mut next);
                    (side, slot) = (0, 0);
                }
                let other = ((u32::from(slot) + 1 + next(5)) % 6) as u8;
                if case % 3 == 0 {
                    let unit = unit_addr(side.into(), slot.into());
                    wr16(unit + 4, if case % 6 == 0 { 0x48 } else { 0x40 });
                    wr16(unit + 6, 0);
                    wr16(unit + 16, 1 + next(200) as u16);
                }
                let model = 1 + next(120) as u8;
                let (address, args): (u32, Vec<u32>) = match case % 3 {
                    0 => (0x080C_052C, vec![side.into(), slot.into()]),
                    1 => (0x080C_3440, vec![side.into(), slot.into(), other.into()]),
                    _ => (0x080C_34A4, vec![side.into(), slot.into(), model.into()]),
                };
                let c = || unsafe {
                    match case % 3 {
                        0 => revive(side, slot),
                        1 => absorb(side, slot, other),
                        _ => combine(side, slot, model),
                    }
                };
                let rom = || {
                    run_rom(address, &args);
                };
                failures.extend(compare_runs(menu_update, &c, &rom, &format!("case {case} at {address:#x}")));
                assert!(failures.len() < 4, "{failures:#?}");
            }
            assert!(failures.is_empty(), "{failures:#?}");
        }

        /// A battle between two parties of real Zoids, for the deck commands.
        fn stage_deck_battle(seed: u32, next: &mut impl FnMut(u32) -> u32) {
            stage_menus(seed);
            stage_pause(next);
            stage_battle_results(seed);
            stage_deck_party(next);
            // the other side: copies of the player's units, damaged differently
            for slot in 0..6u32 {
                let from = unit_addr(0, if next(2) == 0 { slot } else { 0 });
                for byte in 0..0x270 {
                    wr8(unit_addr(1, slot) + byte, if next(5) == 0 { 0 } else { rd8(from + byte) });
                }
                if rd8(unit_addr(1, slot) + 58) == 0 {
                    wr8(unit_addr(1, slot), 0);
                }
            }
            for side in 0..2u32 {
                for slot in 0..6u32 {
                    let unit = unit_addr(side, slot);
                    wr16(unit + 16, next(201) as u16); // level
                }
                for byte in 0..0x94 {
                    wr8(0x0203_EBD0 + side * 0x94 + byte, 0);
                }
            }
            for i in 0..6 {
                wr8(BATTLE_STATE + 0x2700 + i, i as u8);
                wr8(BATTLE_STATE + 0x2706 + i, 0xFF);
                wr8(BATTLE_STATE + 0xA31C + i, rd8(0x0203_EE68 + i));
            }
            // some have changed form since they left storage
            for slot in 0..6 {
                let unit = unit_addr(0, slot);
                if rd8(unit) != 0 && next(4) == 0 {
                    wr8(unit, 1 + next(40) as u8);
                }
            }
            // sometimes several of them are one combination
            if next(3) == 0 {
                let owner = next(6) as u8;
                for i in 0..6 {
                    if next(2) == 0 && rd8(BATTLE_STATE + 0xA31C + i) != 0 {
                        wr8(BATTLE_STATE + 0x2706 + i, owner);
                    }
                }
            }
        }

        struct DeckHost;
        impl crate::thumb::Host for DeckHost {
            fn call(&mut self, address: u32, args: [u32; 4]) -> Option<u32> {
                PauseHost.call(address, args)
            }
            fn call_with_stack(&mut self, address: u32, args: [u32; 4], sp: u32) -> Option<u32> {
                unsafe extern "C" {
                    #[link_name = "func_08092E0C"]
                    fn stop_task(slot: u8);
                }
                match address {
                    0x0809_2E0C => {
                        unsafe { stop_task(args[0] as u8) };
                        Some(0)
                    }
                    _ => PauseHost.call_with_stack(address, args, sp),
                }
            }
            fn call_pointer(&mut self, target: u32, args: [u32; 4]) -> u32 {
                RomHost.call_pointer(target, args)
            }
        }

        #[test]
        fn preparing_deck_commands_matches_the_rom() {
            const SHARDS: u32 = 8;
            if setup().is_none() {
                return;
            }
            let shard = match shard_across_processes(SHARDS) {
                Ok(shard) => shard,
                Err(_) => return,
            };
            let Some(_guard) = setup() else { return };
            unsafe extern "C" {
                #[link_name = "func_080C25DC"]
                fn prepare(side: u8) -> u8;
            }
            const COMMANDS: [u8; 16] = [2, 3, 22, 26, 27, 28, 29, 30, 31, 32, 34, 36, 44, 49, 4, 33];
            let mut failures: Vec<String> = Vec::new();
            for case in (0..256u32).filter(|c| c % SHARDS == shard) {
                let mut next = random_from(8000 + case);
                stage_deck_battle(case, &mut next);
                let command = COMMANDS[(case / SHARDS) as usize % COMMANDS.len()];
                let side = u8::from(next(6) == 0);
                let kind = u8::from(next(10) != 0);
                wr8(BATTLE_STATE + 0xA07C + u32::from(side) * 4, kind);
                wr8(BATTLE_STATE + 0xA07D + u32::from(side) * 4, command);
                for i in 0..10 {
                    wr8(BATTLE_STATE + 0x27B4 + i, [command, 27, 0, 5][next(4) as usize]);
                }
                for word in 0..2 {
                    wr32(0x0202_82E0 + word * 4, next(0x10000) << 16 | next(0x10000));
                }
                shopping_keys(&mut next);
                wr8(0x0203_FF00, 0);
                let c = || unsafe { wr8(0x0203_FF00, prepare(side)) };
                let rom = || {
                    let result = crate::thumb::Cpu::call(0x080C_25DC, &[side.into()], &mut DeckHost);
                    wr8(0x0203_FF00, result as u8);
                };
                failures.extend(compare_runs(pause_update, &c, &rom, &format!("case {case} command {command} side {side}")));
                assert!(failures.len() < 4, "{failures:#?}");
            }
            assert!(failures.is_empty(), "{failures:#?}");
            println!("SHARD:done");
        }

        /// Puts the models of a combination recipe where it wants them, sometimes
        /// spoiling one place.
        fn stage_combination(side: u32, recipe: u32, next: &mut impl FnMut(u32) -> u32) {
            let rule = 0x087A_2854 + recipe * 7;
            let mut models: Vec<u8> = (1..7).map(|i| rd8(rule + i)).filter(|&m| m != 0).collect();
            let mode = rd8(rule);
            let mut shuffle = |list: &mut Vec<u8>, next: &mut dyn FnMut(u32) -> u32| {
                for i in (1..list.len()).rev() {
                    list.swap(i, next(i as u32 + 1) as usize);
                }
            };
            let mut place = |slot: u32, model: u8| {
                let unit = unit_addr(side, slot);
                if rd8(unit) == 0 {
                    for byte in 0..0x270 {
                        wr8(unit + byte, rd8(unit_addr(0, 0) + byte));
                    }
                }
                wr8(unit, model);
                wr16(unit + 4, rd16(unit + 4) & !8);
            };
            if mode == 1 {
                // a front and a rear model, in several columns
                for column in 0..3 {
                    if next(4) != 0 {
                        place(column, models[0]);
                        place(column + 3, models[1.min(models.len() - 1)]);
                    }
                }
            } else {
                for slot in 0..6 {
                    place(slot, models[next(models.len() as u32) as usize]);
                }
                // exact arrangements: distinct models in the places the recipe reads
                let starts: &[&[u32]] = match models.len() {
                    2 => &[&[0, 1], &[1, 2], &[3, 4], &[4, 5]],
                    3 => &[&[0, 1, 2], &[3, 4, 5]],
                    4 => &[&[0, 1, 3, 4], &[1, 2, 4, 5]],
                    6 => &[&[0, 1, 2, 3, 4, 5]],
                    _ => &[&[1, 3, 4, 5]],
                };
                let mut chosen = starts[next(starts.len() as u32) as usize].to_vec();
                if mode == 3 {
                    place(1, models.remove(0));
                    chosen.remove(0);
                }
                shuffle(&mut models, next);
                for (&slot, &model) in chosen.iter().zip(models.iter()) {
                    place(slot, model);
                }
                if models.len() == 2 {
                    shuffle(&mut models, next);
                    for (&slot, &model) in starts[next(starts.len() as u32) as usize].iter().zip(models.iter()) {
                        place(slot, model);
                    }
                }
            }
            if next(4) == 0 {
                let slot = next(6);
                if next(2) == 0 {
                    wr8(unit_addr(side, slot), 3);
                } else {
                    wr16(unit_addr(side, slot) + 4, rd16(unit_addr(side, slot) + 4) | 8);
                }
            }
        }

        /// Everything a deck command may need, for the side that uses it.
        fn stage_deck_command(command: u8, case: u32, next: &mut impl FnMut(u32) -> u32) -> u8 {
            unsafe extern "C" {
                #[link_name = "func_080C030C"]
                fn build_turn_order(mode: u8);
                #[link_name = "func_080CA114"]
                fn clear_popups();
            }
            stage_deck_battle(case, next);
            let side = next(2);
            for offset in 0x7C28..0xA070 {
                wr8(BATTLE_STATE + offset, 0);
            }
            for team in 0..2 {
                for slot in 0..6 {
                    let unit = unit_addr(team, slot);
                    if next(3) == 0 {
                        wr8(unit + 112, [1, 14, 22][next(3) as usize]);
                    }
                    // the pilot's learned data differs from unit to unit
                    for byte in 176..228 {
                        wr8(unit + byte, next(256) as u8);
                    }
                    wr8(unit + 54, next(4) as u8 * 0x40);
                    wr16(unit + 6, 1 + next(500) as u16);
                    wr16(unit + 8, next(100) as u16);
                    wr16(unit + 62, 50 + next(100) as u16);
                    wr16(unit + 64, next(60) as u16);
                    if rd8(unit) != 0 && next(8) == 0 {
                        wr16(unit + 4, rd16(unit + 4) | 8);
                    }
                }
            }
            // the recipe each combining command checks
            let recipe = match command {
                39 => Some(0),
                40 => Some(1),
                41 => Some(2),
                42 => Some(3),
                43 => Some(6),
                45 => Some(4),
                50 => Some(5),
                51 => Some(7),
                _ => None,
            };
            if let Some(recipe) = recipe {
                stage_combination(side, recipe, next);
                if command == 43 {
                    stage_combination(0, recipe, next);
                }
            }
            // the first unit stands, so that there is always someone
            for team in 0..2 {
                let unit = unit_addr(team, 0);
                if rd8(unit) == 0 {
                    for byte in 0..0x270 {
                        wr8(unit + byte, rd8(unit_addr(0, 0) + byte));
                    }
                }
            }
            create_sprites();
            for i in 0..12 {
                wr8(MOTION_STATES + i, 0);
            }
            unsafe { reset_popup_slots() };
            on_game_stack(&|| unsafe {
                clear_popups();
                build_turn_order(0);
            });
            wr8(BATTLE_STATE + 0xA07C + side * 4, 1);
            wr8(BATTLE_STATE + 0xA07D + side * 4, command);
            for i in 0..10 {
                wr8(BATTLE_STATE + 0x27B4 + i, if next(3) == 0 { 0 } else { 1 + next(51) as u8 });
            }
            if command == 28 && next(4) == 0 {
                for i in 0..10 {
                    wr8(BATTLE_STATE + 0x27B4 + i, 0);
                }
                wr8(0x0203_3EBA, 3);
            }
            wr8(0x0203_055C, u8::from(if command == 34 { case / 52 % 3 != 0 } else { next(4) == 0 }));
            for slot in 0..6 {
                wr8(BATTLE_STATE + 0x2700 + slot, (slot + case) as u8 % 6);
            }
            let payload = 0x0203_EBD0 + side * 0x94;
            let standing: Vec<u32> = (0..6).filter(|&i| rd8(unit_addr(side, i)) != 0).collect();
            wr8(payload, standing[next(standing.len() as u32) as usize] as u8);
            let mut order = |len: u32, next: &mut dyn FnMut(u32) -> u32| {
                let mut list: Vec<u8> = (0..len as u8).collect();
                for i in (1..list.len()).rev() {
                    list.swap(i, next(i as u32 + 1) as usize);
                }
                for (i, &v) in list.iter().enumerate() {
                    wr8(payload + i as u32, v);
                }
            };
            match command {
                28 => wr8(payload, next(256) as u8),
                29 => {
                    let from = 0x0202_18E8 + 0x70;
                    for byte in 0..0x70 {
                        wr8(payload + 0x24 + byte, rd8(from + byte));
                    }
                }
                30 => order(6, next),
                34 => {
                    for team in 0..2 {
                        for k in 0..3 {
                            let swap = next(2) as u8 * 3;
                            wr8(payload + team * 6 + k, k as u8 + swap);
                            wr8(payload + team * 6 + k + 3, k as u8 + 3 - swap);
                        }
                    }
                }
                36 => order(36, next),
                _ => {}
            }
            side as u8
        }

        /// A frame while a deck command runs: sprites move and popups play. The
        /// camera takes a few frames, and units arrive in the end.
        extern "C" fn deck_update() {
            let n = UPDATE_TRACE.lock().unwrap().len();
            wr8(0x0203_2F62, u8::from(n % 3 == 2));
            unsafe {
                update_sprite_groups();
                update_sprites_and_build_oam();
            }
            if n % 60 == 59 {
                for i in 0..12 {
                    wr8(MOTION_STATES + i, 0);
                }
            }
            trace_update();
            assert!(n < 3000, "the deck command never finishes");
        }

        struct CommandRunHost;
        impl crate::thumb::Host for CommandRunHost {
            fn call(&mut self, address: u32, args: [u32; 4]) -> Option<u32> {
                if address == 0x080E_D17C {
                    deck_update();
                    return Some(0);
                }
                RomHost.call(address, args)
            }
            fn call_pointer(&mut self, target: u32, args: [u32; 4]) -> u32 {
                RomHost.call_pointer(target, args)
            }
        }

        #[test]
        fn every_deck_command_matches_the_rom() {
            const SHARDS: u32 = 8;
            if setup().is_none() {
                return;
            }
            let shard = match shard_across_processes(SHARDS) {
                Ok(shard) => shard,
                Err(_) => return,
            };
            let Some(_guard) = setup() else { return };
            unsafe extern "C" {
                #[link_name = "func_080C35C4"]
                fn execute(side: u8);
            }
            let mut failures: Vec<String> = Vec::new();
            for case in (0..52 * 12u32).filter(|c| c % SHARDS == shard) {
                let command = (case % 52) as u8;
                let mut next = random_from(9000 + case);
                let side = stage_deck_command(command, case, &mut next);
                let c = || unsafe { execute(side) };
                let rom = || {
                    crate::thumb::Cpu::call(0x080C_35C4, &[side.into()], &mut CommandRunHost);
                };
                failures.extend(compare_runs(deck_update, &c, &rom, &format!("case {case} command {command} side {side}")));
                assert!(failures.len() < 6, "{failures:#?}");
            }
            assert!(failures.is_empty(), "{failures:#?}");
            println!("SHARD:done");
        }

        #[test]
        fn deck_command_screens_match_the_rom() {
            pause_screens_match_the_rom(6000, 240, &[(0x080B_484C, None), (0x080B_2EF0, None), (0x080C_2518, None)]);
        }

        #[test]
        fn pause_menu_matches_the_rom() {
            pause_screens_match_the_rom(5000, 120, &[(0x080B_571C, None)]);
        }

        #[test]
        fn presenting_battle_results_matches_the_rom() {
            let Some(_guard) = setup() else { return };
            let mut destroyed = 0;
            for seed in 0..14u32 {
                stage_battle_results(seed);
                compare_presentation(seed % 3, &format!("seed {seed}"));
                destroyed += (0..12u32).filter(|&i| rd16(unit_addr(i / 6, i % 6) + 4) & 8 != 0).count();
            }
            assert!(destroyed > 0, "expected some units to be destroyed");
        }

        /// One unit at a time is hit and falls, under each deck command that needs
        /// particular units.
        #[test]
        fn a_falling_unit_matches_the_rom_in_every_slot() {
            let Some(_guard) = setup() else { return };
            for side in 0..2u32 {
                for slot in 0..6u32 {
                    let command = 46 + (slot + side) % 3;
                    for command in [command, 46 + (command - 45) % 3] {
                        stage_battle_results(0);
                        for other in 0..12u32 {
                            wr16(BATTLE_STATE + 0x7C28 + other * 0x304, 0);
                            wr16(unit_addr(other / 6, other % 6) + 6, 100);
                        }
                        wr16(BATTLE_STATE + 0x7C28 + (side * 6 + slot) * 0x304, 1);
                        wr16(unit_addr(side, slot) + 6, 0);
                        wr8(BATTLE_STATE + 0x27BE + side, command as u8);
                        compare_presentation(1, &format!("side {side} slot {slot} command {command}"));
                    }
                }
            }
        }

        #[test]
        fn every_battle_popup_matches_the_rom() {
            let Some(_guard) = setup() else { return };
            unsafe extern "C" {
                #[link_name = "func_080CA0AC"]
                fn start_popup(kind: u32, side: u32, slot: u32, value: i32);
                #[link_name = "func_080CA140"]
                fn popups_finished() -> u32;
                #[link_name = "func_080CA114"]
                fn clear_popups();
                #[link_name = "func_080C9F00"]
                fn load_popup_graphics(side: u32, bank: u32);
            }
            let mut failures = Vec::new();
            for kind in 1..=43u32 {
                for (side, value) in [(0u32, 37i32), (1, -37), (0, -1), (1, 12_345), (1, 0)] {
                    // camera on for most; one case where nothing projects
                    stage_battle_results(if value == 0 { 3 } else { side });
                    unsafe { reset_popup_slots() };
                    let slot = (kind + side) % 6;
                    let start = capture_memory();
                    let mut images = [start.clone(), start];
                    let mut difference = lockstep(&mut images, kind, &|| unsafe { start_popup(kind, side, slot, value) }, &|| {
                        run_rom(0x080C_A0AC, &[kind, side, slot, value as u32]);
                    });
                    let mut frame = 0;
                    while difference.is_none() {
                        difference = lockstep(&mut images, kind + frame, &|| unsafe {
                            update_sprite_groups();
                            update_sprites_and_build_oam();
                            assert!(popups_finished() <= 1);
                        }, &|| {
                            run_rom(0x0809_5154, &[]);
                            run_rom(0x080C_A140, &[]);
                            unsafe { update_sprites_and_build_oam() };
                        });
                        frame += 1;
                        restore_memory(&images[0]);
                        if unsafe { popups_finished() } == 1 {
                            break;
                        }
                        assert!(frame < 300, "popup {kind} never ends");
                    }
                    if difference.is_none() {
                        difference = lockstep(&mut images, kind, &|| unsafe { clear_popups() }, &|| {
                            run_rom(0x080C_A114, &[]);
                        });
                    }
                    if let Some(d) = difference {
                        failures.push(format!("popup {kind} side {side} value {value} frame {frame}: {d}"));
                    }
                }
            }
            assert!(failures.is_empty(), "{} failures, first: {:#?}", failures.len(), &failures[..failures.len().min(8)]);

            for side in 0..2 {
                for bank in 0..4 {
                    stage_battle_results(0);
                    let start = capture_memory();
                    let mut images = [start.clone(), start];
                    let difference = lockstep(&mut images, 0, &|| unsafe { load_popup_graphics(side, bank) }, &|| {
                        run_rom(0x080C_9F00, &[side, bank]);
                    });
                    assert_eq!(difference, None, "graphics {bank} side {side}");
                }
            }
        }

        #[test]
        fn battle_popup_text_matches_the_rom() {
            let Some(_guard) = setup() else { return };
            unsafe extern "C" {
                #[link_name = "func_080C8F48"]
                fn create_popup_text(text: usize, popup: usize, first_slot: u32);
                #[link_name = "func_080C8EF4"]
                fn update_popup_glyph(sprite: usize);
            }
            const TEXT: u32 = 0x0203_0564;
            const GROUP: u32 = 0x0203_C000;
            stage_battle_results(0);
            for (i, &c) in b"09AZ+-/<>\xA0%?! a:@[".iter().chain([0u8].iter()).enumerate() {
                wr8(TEXT + i as u32, c);
            }
            for i in 0..0xAC {
                wr8(GROUP + i, 0);
            }
            wr32(GROUP + 4, 100);
            wr32(GROUP + 8, 60);
            let start = capture_memory();
            let mut images = [start.clone(), start];
            let difference = lockstep(&mut images, 0, &|| unsafe { create_popup_text(TEXT as usize, GROUP as usize, 3) }, &|| {
                run_rom(0x080C_8F48, &[TEXT, GROUP, 3]);
            });
            assert_eq!(difference, None);
            restore_memory(&images[0]);
            let glyph = rd32(GROUP + 0xC + 3 * 4);
            assert_ne!(glyph, 0);
            let start = capture_memory();
            let mut images = [start.clone(), start];
            for update in 0..60 {
                let difference = lockstep(&mut images, 0, &|| unsafe {
                    if rd32(glyph) & 1 != 0 { update_popup_glyph(glyph as usize) }
                }, &|| {
                    if rd32(glyph) & 1 != 0 { run_rom(0x080C_8EF4, &[glyph]); }
                });
                assert_eq!(difference, None, "glyph update {update}");
            }
        }

        #[test]
        fn ported_effect_helpers_behave_like_the_rom() {
            let Some(_guard) = setup() else { return };
            unsafe extern "C" {
                #[link_name = "func_080D2450"]
                fn animation_sprite(group: u32, slot: u32, animation: u32, x: u32, y: u32, flags: u32, callback: u32, mirroring: u32) -> u32;
                #[link_name = "func_080D2528"]
                fn horizontal_projectile(sprite: u32);
                #[link_name = "func_080DB964"]
                fn toggle_shield(sprite: u32);
                #[link_name = "func_080D2790"]
                fn animation_sound(slot: u32);
                #[link_name = "func_080D3E9C"]
                fn offscreen_trail(sprite: u32);
                #[link_name = "func_080D3F6C"]
                fn targeted_trail(sprite: u32);
                #[link_name = "func_080D624C"]
                fn accelerating_missile(sprite: u32);
                #[link_name = "func_080D63D0"]
                fn level_missile(sprite: u32);
                #[link_name = "func_080D6BDC"]
                fn accelerating_rising_missile(sprite: u32);
                #[link_name = "func_080D6D84"]
                fn rising_missile(sprite: u32);
                #[link_name = "func_080D6E6C"]
                fn falling_missile(sprite: u32);
                #[link_name = "func_080D8B70"]
                fn rising_orb(sprite: u32);
                #[link_name = "func_080D8C38"]
                fn targeted_rising_orb(sprite: u32);
                #[link_name = "func_080D8D20"]
                fn targeted_falling_orb(sprite: u32);
                #[link_name = "func_080D980C"]
                fn level_orb(sprite: u32);
                #[link_name = "func_080D98C0"]
                fn targeted_level_orb(sprite: u32);
                #[link_name = "func_0809378C"]
                fn rotation_matrix(angles: u32, out: u32);
                #[link_name = "func_08093678"]
                fn transform_vector(matrix: u32, input: u32, out: u32);
                #[link_name = "func_080DD298"]
                fn thin_beam(group: u32);
                #[link_name = "func_080D2754"]
                fn sprite_at(sprite: u32, x: i32, y: i32) -> u32;
                #[link_name = "func_080D2660"]
                fn angled_sprite(group: u32, slot: u32, animation: u32, x: u32, y: u32, flags: u32, angle: u32, speed: u32, mirroring: u32) -> u32;
                #[link_name = "func_080D2570"]
                fn angled_projectile(sprite: u32);
            }
            for side in 0..2u32 {
                for mirroring in 0..4u32 {
                    for (x, y, flags) in [(30u32, 40u32, 0u32), (0xFFF0, 200, 0x1000), (0x1_0050, 0x1_0020, 0x400)] {
                        let group = stage_effect_group(1, side, 0);
                        wr32(group + 0xA8, 0x200);
                        let start = capture_memory();
                        let mut images = [start.clone(), start];
                        let args = [group, 3, 1, x, y, flags, 0x080D_2529, mirroring];
                        let difference = lockstep(&mut images, 1, &|| unsafe {
                            wr32(0x0203_FF00, animation_sprite(args[0], args[1], args[2], args[3], args[4], args[5], args[6], args[7]));
                        }, &|| wr32(0x0203_FF00, run_rom(0x080D_2450, &args)));
                        assert_eq!(difference, None, "sprite: side {side} mirroring {mirroring} at {x:#x},{y:#x}");
                    }
                }
            }
            // moving projectiles leave the screen on whichever side they face
            // including positions that land exactly on each edge
            for (flags, x) in [(0u32, 10u16), (0, 0xFFF4), (0, 0xFFF8), (0x8000, 248), (0x8000, 250), (0x8000, 100), (0, 100)] {
                let group = stage_effect_group(1, 0, 0);
                let sprite = unsafe { animation_sprite(group, 0, 0, 0, 40, 0, 0, 0) };
                wr32(sprite, rd32(sprite) | flags);
                wr16(sprite + 4, x);
                wr32(0x0203_FF00, sprite);
                let start = capture_memory();
                let mut images = [start.clone(), start];
                let speed_offset = 0x28; // user data
                for image in &mut images {
                    restore_memory(image);
                    for offset in 0..4 { wr16(sprite + speed_offset + offset * 2, 8); }
                    *image = capture_memory();
                }
                for frame in 0..6u32 {
                    let difference = lockstep(&mut images, frame, &|| unsafe { horizontal_projectile(sprite) },
                                              &|| { run_rom(0x080D_2528, &[sprite]); });
                    assert_eq!(difference, None, "projectile flags {flags:#x} x {x} frame {frame}");
                    let difference = lockstep(&mut images, frame, &|| unsafe { toggle_shield(sprite) },
                                              &|| { run_rom(0x080D_B964, &[sprite]); });
                    assert_eq!(difference, None, "shield flicker frame {frame}");
                    if rd32(sprite) & 1 == 0 { break; }
                }
            }
            for side in 0..2u32 {
                for mirroring in 0..4u32 {
                    for (x, y, angle, speed) in [(30u32, 40u32, 0u32, 0x100u32), (0xFFF0, 0xFFE0, 0x60, 0x480), (200, 100, 0x1C8, 0xFFFF_FD00)] {
                        let group = stage_effect_group(1, side, 0);
                        let start = capture_memory();
                        let mut images = [start.clone(), start];
                        let args = [group, 1, 0, x, y, 0x400, angle, speed, mirroring];
                        let difference = lockstep(&mut images, 1, &|| unsafe {
                            wr32(0x0203_FF00, angled_sprite(args[0], args[1], args[2], args[3], args[4], args[5], args[6], args[7], args[8]));
                        }, &|| wr32(0x0203_FF00, run_rom(0x080D_2660, &args)));
                        assert_eq!(difference, None, "angled sprite: side {side} mirroring {mirroring} angle {angle:#x}");
                    }
                }
            }
            // flight in every direction, starting by each edge, until it leaves
            let mut left_the_screen = 0;
            for flags in [0u32, 0x8000] {
                for angle in [0u32, 1, 0x20, 0x3F, 0x40, 0x41, 0x60, 0x7F, 0x80, 0x81, 0xA0, 0xBF, 0xC0, 0xC1, 0xE0, 0xFF] {
                    for (x, y) in [(2u16, 2u16), (0xFFF8, 0xFFF8), (252, 140), (120, 80)] {
                        let group = stage_effect_group(1, 0, 0);
                        let sprite = unsafe { angled_sprite(group, 0, 0, 0, 0, 0, angle, 0x680, 0) };
                        assert_ne!(sprite, 0);
                        wr32(sprite, (rd32(sprite) & !0x8000) | flags);
                        wr32(sprite + 0x28, ((x as i16 as i32) << 8) as u32);
                        wr32(sprite + 0x2C, ((y as i16 as i32) << 8) as u32);
                        let start = capture_memory();
                        let mut images = [start.clone(), start];
                        for frame in 0..60u32 {
                            let difference = lockstep(&mut images, frame, &|| unsafe { angled_projectile(sprite) },
                                                      &|| { run_rom(0x080D_2570, &[sprite]); });
                            assert_eq!(difference, None, "flight flags {flags:#x} angle {angle:#x} from {x},{y} frame {frame}");
                            if rd32(sprite) & 1 == 0 {
                                left_the_screen += 1;
                                break;
                            }
                        }
                    }
                }
            }
            assert!(left_the_screen > 64, "only {left_the_screen} flights ended");
            // positions that land exactly on, and one step past, each limit
            for flags in [0u32, 0x8000] {
                for angle in [0u32, 0x40, 0x80, 0xC0] {
                    for limit in [0x1_0000i32, -0x1000, 0x9000] {
                        for past in [-1i32, 0, 1] {
                            let group = stage_effect_group(1, 0, 0);
                            let sprite = unsafe { angled_sprite(group, 0, 0, 0, 0, 0, angle, 0, 0) };
                            wr32(sprite, (rd32(sprite) & !0x8000) | flags);
                            let horizontal = angle == 0 || angle == 0x80;
                            wr32(sprite + 0x28, if horizontal { (limit + past) as u32 } else { 0x4000 });
                            wr32(sprite + 0x2C, if horizontal { 0x4000 } else { (limit + past) as u32 });
                            let start = capture_memory();
                            let mut images = [start.clone(), start];
                            let difference = lockstep(&mut images, 1, &|| unsafe { angled_projectile(sprite) },
                                                      &|| { run_rom(0x080D_2570, &[sprite]); });
                            assert_eq!(difference, None, "limit {limit:#x}{past:+} angle {angle:#x} flags {flags:#x}");
                        }
                    }
                }
            }
            // smoke trail heads: both directions, with and without a target
            let mut stopped = 0;
            for (address, update) in [(0x080D_3E9Cu32, offscreen_trail as unsafe extern "C" fn(u32)), (0x080D_3F6C, targeted_trail)] {
                for flags in [0u32, 0x8000] {
                    for (x, target) in [(120u32, 0u32), (200, 90), (40, 150), (8, 0), (232, 0), (120, 56), (15, 0), (16, 0), (223, 0), (224, 0)] {
                        let group = stage_effect_group(20, 0, 0);
                        let head = unsafe { angled_sprite(group, 0, 0, x, 80, 0, 0, 0, 0) };
                        wr32(head, (rd32(head) & !0x8000) | flags);
                        wr16(head + 4, x as u16);
                        wr32(head + 0x28, group);
                        wr32(head + 0x2C, 0);
                        wr32(head + 0x30, target);
                        let start = capture_memory();
                        let mut images = [start.clone(), start];
                        for frame in 0..40u32 {
                            let difference = lockstep(&mut images, frame, &|| unsafe { update(head) },
                                                      &|| { run_rom(address, &[head]); });
                            assert_eq!(difference, None, "trail {address:#x} flags {flags:#x} x {x} target {target} frame {frame}");
                            if rd32(head) & 0x2_0000 != 0 {
                                stopped += 1;
                                break;
                            }
                        }
                    }
                }
            }
            assert!(stopped >= 16, "only {stopped} trails stopped");
            // missiles: each updater in both directions, near every limit it stops at
            let mut stopped = 0;
            for (address, update) in [(0x080D_624Cu32, accelerating_missile as unsafe extern "C" fn(u32)),
                                      (0x080D_63D0, level_missile), (0x080D_6BDC, accelerating_rising_missile),
                                      (0x080D_6D84, rising_missile), (0x080D_6E6C, falling_missile)] {
                let accelerating = address == 0x080D_624C || address == 0x080D_6BDC;
                for flags in [0u32, 0x8000] {
                    for (x, y, target) in [(120u32, 80u32, 0u32), (200, 80, 90), (40, 80, 150), (15, 8, 0), (16, 9, 0),
                                           (223, 112, 0), (224, 104, 0), (120, 0xFFF0, 0), (0, 103, 0), (240, 96, 0),
                                           (1, 1, 0), (239, 0, 0)] {
                        let group = stage_effect_group(40, 0, 0);
                        let missile = unsafe { angled_sprite(group, 0, 0, x, y, 0, 0, 0, 0) };
                        wr32(missile, (rd32(missile) & !0x8000) | flags);
                        wr16(missile + 4, x as u16);
                        wr16(missile + 6, y as u16);
                        wr32(missile + 0x28, group);
                        wr32(missile + 0x2C, 0);
                        wr32(missile + 0x30, if accelerating { 0 } else { target });
                        wr32(missile + 0x34, 0);
                        let start = capture_memory();
                        let mut images = [start.clone(), start];
                        for frame in 0..60u32 {
                            let difference = lockstep(&mut images, frame, &|| unsafe { update(missile) },
                                                      &|| { run_rom(address, &[missile]); });
                            assert_eq!(difference, None, "missile {address:#x} flags {flags:#x} {x},{y} target {target} frame {frame}");
                            if rd32(missile) & 0x2_0000 != 0 {
                                stopped += 1;
                                break;
                            }
                        }
                    }
                }
            }
            assert!(stopped >= 60, "only {stopped} missiles stopped");
            // orbs: likewise
            let mut stopped = 0;
            for (address, update) in [(0x080D_8B70u32, rising_orb as unsafe extern "C" fn(u32)),
                                      (0x080D_8C38, targeted_rising_orb), (0x080D_8D20, targeted_falling_orb),
                                      (0x080D_980C, level_orb), (0x080D_98C0, targeted_level_orb)] {
                let departing = address == 0x080D_8B70 || address == 0x080D_980C;
                for flags in [0u32, 0x8000] {
                    for (x, y, target) in [(120u32, 80u32, 0u32), (200, 80, 90), (40, 80, 150), (7, 4, 0), (8, 5, 0),
                                           (231, 108, 0), (232, 103, 0), (120, 0xFFF0, 0), (0, 3, 0), (240, 107, 0),
                                           (1, 1, 0), (239, 0, 0), (9, 3, 0)] {
                        let group = stage_effect_group(60, 0, 0);
                        let orb = unsafe { angled_sprite(group, 0, 0, x, y, 0, 0, 0, 0) };
                        wr32(orb, (rd32(orb) & !0x8000) | flags);
                        wr16(orb + 4, x as u16);
                        wr16(orb + 6, y as u16);
                        wr32(orb + 0x28, group);
                        wr32(orb + 0x2C, 0);
                        wr32(orb + 0x30, if departing { 0 } else { target });
                        let start = capture_memory();
                        let mut images = [start.clone(), start];
                        for frame in 0..40u32 {
                            let difference = lockstep(&mut images, frame, &|| unsafe { update(orb) },
                                                      &|| { run_rom(address, &[orb]); });
                            assert_eq!(difference, None, "orb {address:#x} flags {flags:#x} {x},{y} target {target} frame {frame}");
                            if rd32(orb) & 0x2_0000 != 0 {
                                stopped += 1;
                                break;
                            }
                        }
                    }
                }
            }
            assert!(stopped >= 60, "only {stopped} orbs stopped");
            // the arrival test, around the exact position on each side
            for flags in [0u32, 0x8000] {
                for x in [59u32, 60, 61, 179, 180, 181] {
                    for y in [79u32, 80, 81] {
                        wr32(0x0203_FF00, flags);
                        wr16(0x0203_FF04, x as u16);
                        wr16(0x0203_FF06, y as u16);
                        assert_eq!(unsafe { sprite_at(0x0203_FF00, 60, 80) }, run_rom(0x080D_2754, &[0x0203_FF00, 60, 80]),
                                   "at position: flags {flags:#x} {x},{y}");
                    }
                }
            }
            // the rotation matrix and vector transform the charge windows are built from
            const ANGLES: u32 = 0x0203_FF00;
            const MATRIX: u32 = 0x0203_FF10;
            const CORNER: u32 = 0x087A_2B04;
            const OUT: u32 = 0x0203_FF40;
            for step in 0..400u32 {
                for (i, value) in [step * 7, step.wrapping_mul(37) + 3, step.wrapping_mul(129) + 0xFF00].into_iter().enumerate() {
                    wr16(ANGLES + i as u32 * 2, value as u16);
                }
                let matrix = |out: u32| (0..9).map(|i| rd16(out + i * 2)).collect::<Vec<_>>();
                unsafe { rotation_matrix(ANGLES, MATRIX) };
                let ours = matrix(MATRIX);
                run_rom(0x0809_378C, &[ANGLES, MATRIX]);
                assert_eq!(ours, matrix(MATRIX), "rotation matrix at step {step}");
                unsafe { transform_vector(MATRIX, CORNER, OUT) };
                let ours = (rd16(OUT), rd16(OUT + 2), rd16(OUT + 4));
                run_rom(0x0809_3678, &[MATRIX, CORNER, OUT]);
                assert_eq!(ours, (rd16(OUT), rd16(OUT + 2), rd16(OUT + 4)), "transform at step {step}");
            }
            // beam sparks stay on the muzzle when the background scrolls after firing
            for side in 0..2u32 {
                for (saved_x, saved_y) in [(0u32, 0u32), (0x4321, 0x2345), (0xFFFF_C100, 0xFFFF_E200)] {
                    for tick in [0u32, 4, 8] {
                        let group = stage_effect_group(109, side, 0);
                        let beam = unsafe { angled_sprite(group, 1, 0, 100, 80, 0, 0, 0, 0) };
                        wr32(group + 0x10, beam);
                        wr32(group + 0x8C, 6);
                        wr32(group + 0x90, tick);
                        wr32(group + 0x94, saved_x);
                        wr32(group + 0x98, saved_y);
                        let start = capture_memory();
                        let mut images = [start.clone(), start];
                        let difference = lockstep(&mut images, tick + 1, &|| unsafe { thin_beam(group) },
                                                  &|| { run_rom(0x080D_D298, &[group]); });
                        assert_eq!(difference, None, "spark: side {side} saved {saved_x:#x},{saved_y:#x} tick {tick}");
                    }
                }
            }
            for slot in [0u32, 3, 7, 0x103] {
                stage_effect_group(1, 0, 0);
                let start = capture_memory();
                let mut images = [start.clone(), start];
                let difference = lockstep(&mut images, 1, &|| unsafe { animation_sound(slot) },
                                          &|| { run_rom(0x080D_2790, &[slot]); });
                assert_eq!(difference, None, "sound slot {slot:#x}");
            }
        }
    }
}
