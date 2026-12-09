# CLAUDE.md — Project & De-Shimming Handoff

## Project Overview
`zoidslegacyhd` is a native 64-bit Linux/Rust + C host port of *Zoids Legacy* (GBA), compiling the C decompilation in `vendor/ZoidsLegacyDecomp/src/` (our own fork and a git submodule — safe to edit directly, but commit inside the submodule first, then the pointer in the parent repo) alongside a GBA hardware/BIOS/OS runtime layer in `native_shims/`.

Read `DESHIMMING_GUIDE.md` for the full breakdown of which shims stay permanently vs. which are game-logic shims being removed.

## Current Goal & Priority
**Primary goal:** Strip hand-written game-logic shims in `native_shims/` and compile the real `vendor/ZoidsLegacyDecomp/src/` C files via `DECOMP_M1_SOURCES` in `build.rs`.

The shim files for game logic are deleted, and the last game logic hidden in the "permanent" files (title menu, demo skip task, title particles, battle camouflage window, pilot ability lookup) is ported. What remains is porting functions that were never shimmed (see "Functions only reached through ROM pointers" and "Challenge mode") and, if wanted, the hand-written functions below.

**TODO (backburner):** `RunGameStateMachine` (once the link modes 13/14 exist), `SortActiveSprites` (checked equal to the ROM through the sprite test, still hand-written), and small plumbing (scanline events, HBlank set/clear, deferred callbacks, transfer queue).

### Scanline windows, screen transitions and sprites: compared with the ROM
- `BuildPolygonScanlineWindows` (`graphics/build_polygon_scanline_windows.c`) and `UpdateSpritesAndBuildOam` (`graphics/update_sprites_and_build_oam.c`) were wrong in the shim and are now clean C from the ROM. Tests with random state: `scanline_window_builders_match_the_rom` (scaled, polygon, rotating split), `simple_window_shapes_match_the_rom` (chevron, rotated square, `UpdateDisplayWindowRegisters`), `screen_transition_frames_match_the_rom` (every kind), `sprite_update_and_oam_match_the_rom` (random sprite pools with frames, animations, rotation, scale, dynamic tiles, doubled and window sprites).
- Fixed in the hand-written shims after the comparison: `UpdateDisplayWindowRegisters` (outside layers were masked to a byte), `BuildScreenTransitionFrame` (palette fade order and packing, rounding of the kind 14 size).
- The ROM comparison tests used to run the host's sprite builder on both sides; `PlainRomHost` runs the ROM's.
- A polygon stream pointer of zero reads BIOS on the GBA; the port returns instead.
- Sprite tables that point below EWRAM read as empty (the GBA would read BIOS).

### Current Shim Status
- `native_shims/field_shims.c` — **Done** (file deleted).
- `native_shims/battle_shims.c` — **Done** (file deleted). `RunBattle` is the real decomp (`game/modes/run_battle.c`, a phase-dispatch state machine) and so are all its callees.
- `native_shims/pause_menu_shims.c` — **Done** (file deleted). The pause menu and its screens are in `ui/` and `game/modes/run_pause_menu.c`, share `ui/zoid_lab_screen.h`, and are compared with the ROM (`pause_menu_matches_the_rom`, `equipment_screen_matches_the_rom`, `pilot_and_team_screens_match_the_rom`, `zoid_data_and_item_screens_match_the_rom`).
- `native_shims/audio_stubs.c` — **Done** (file deleted). The sound engine is real C now (see "Sound engine").
- `native_shims/shop_shims.c` — **Done** (file deleted). Shops share `ui/shop_screen.h`, the lab menus `ui/zoid_lab_screen.h`; `zoid_lab_menus_match_the_rom` runs the whole lab.
- **Keep permanently (do NOT de-shim):** `native_bridge.c`, `bios_shims.c`, `task_scheduler.c`, `sram_and_menus.c`, and the hardware/64-bit ABI bridges in `native_overrides.c`.
- A shim silently wins over a decomp definition of the same `func_08...` symbol (the link does not fail), even in a "permanent" file. Empty `UnlockZoidData` and `AddZoidCoresToInventory` stubs hid the compiled ones this way. When porting or debugging, check `native_shims/` for the address too.
- This also happens with wrong shims, not just empty ones: a hand-written `DetachPlayerPilotFromZoid` in `sram_and_menus.c` used the wrong record offsets and corrupted the save whenever a pilot left a Zoid.
- Calls that pass too few arguments are garbage on the host (`RemovePlayerZoid`, `DrawPlayerZoidTeamDetails`, `AppendString` and `ApplyBattlePassiveEquipmentEffects` did, all fixed). Before reporting one, check `build.rs`: it patches many such calls in the vendor sources at build time (so does the `sp`/`outgoing` spawn in `run_field.c`), and the file under `vendor/` still looks wrong. Look at the generated copy under `target/` to see what is compiled.

### Deck commands: ported
`battle/deck_commands/` holds the selection screens, `PrepareBattleDeckCommandData` (the choices a command needs) and `ExecuteBattleDeckCommand` (all 51 commands), with shared `deck_command_battle.h`. Compared with the ROM: `deck_command_screens_match_the_rom`, `deck_command_unit_helpers_match_the_rom`, `preparing_deck_commands_matches_the_rom`, `every_deck_command_matches_the_rom`. `headless_deck_commands_play_through_the_battle` picks an instant, an attacking, a scene and a combining command through the real menus and plays on to the unit turns.
- Original quirk kept: Griffin Gattai always checks the player's formation, even when the enemy uses it.
- `run_battle.c` (`RunBattle`, every phase) is compared with the ROM by `battle_mode_matches_the_rom`: 12 cases play from the start, the other 228 play the start up to the main menu, then jump into one phase (`jump_to_phase`: acting unit and its pilot pointers, command kinds, a built turn order, sometimes a destroyed side or an emptied front row, random rear equipment) and run 1500 waits on both sides, comparing all memory at every wait. `battle_units_start_like_the_rom` compares the unit initializers alone. Link phases (setup mode 1, 0xFF00..) and the link-only paths are not covered; link-cable functions are permanent no-op stubs in `native_overrides.c`.
- Mutation-checked (27 mutants). Survivors that cannot differ in the test: the turn-order end bound `index > 0x23` (36 entries, never reached), the window height `(0xE - n*2) >> 1` (the `0xF` mutant is equivalent), `PromoteBattleRearRow`'s remap flag (the turn order is rebuilt right after), the scripted-end result bit, the effect 0x17 check, the respawn map range edge (needs a record in the ROM table), the escape roll `<=` edge and `setup[5] == 0xA` (the backup bit equals the current one).
- Test notes: the forced state must be one a battle can be in, or both sides crash or spin the same way: a deck command (kind 1) needs the data its selection screen prepares, a unit that acts needs the pilot pointers, an item needs a valid recovery kind and unit, enemy slots 6 and 7 are empty, and a side with no rear row must not lose its front row (`PhaseCommandMenu` searches for a unit for ever). The ROM side runs through `native_test_run_for_yields` like the C side, so waits made inside the host's own functions count the same. Its stack is cleared first: an uninitialised stack slot the ROM stores (a halfword at 0x02032F0E in the auxiliary-pilot and dispatch phases) would otherwise differ with what an earlier run left there.
- The audio calls (0x08092E74..0x08092F30) go to the host's stand-ins on the ROM side of `RomHost`, since the sound engine is not run.

### Battle scene (game mode 10, `RunBattleScene`): wired in and running
`RunGameStateMachine` runs it. `headless_battle_attacks_play_in_the_battle_scene` plays attacks both ways (weapon and target selection, effects, damage, return to mode 9). Frames from that run looked right; nobody has played it by hand, and item use, combination attacks and most weapons have not been exercised. Dependencies were ported bottom-up:
- **Done (clean C + FFI tests, mutation-checked):** `StartBattleAnimation`, `LoadBattleAnimationResources`, `StartZoidEquipmentAnimation`, scanline window (`Update/Start/StartClosing/Stop/Reset/GetPhase`), battle target-selection icon create/destroy.
- **Also done (clean C + tests, mutation-checked):** `ShowBattleActionEquipmentInfo`, `LoadBattleSceneZoidGraphics`, `LoadZoidBodyGraphics`, `CreateMirroredSpriteFromTable`, `LoadSceneBackgroundGraphics`, `SelectBattleEquipmentSlot`, `SelectBattleTargetChoice`, `ApplyBattleTargetOutcome`, `ShowBattlePilotActionQuote`, target area cursors, target preview number sprites, streak particle emitters/updater/loader, `UpdateBattleAnimationCamera`, `UpdateZoidEquipmentAnimation`, `CreateBattleAnimationGroup`, `UpdateBattleAnimationScript`, `UpdateBattleAnimation`, `RunBattleSceneAnimationUpdates` (task loops are only covered through their helpers), diagonal cloud sprite, Phalanx volley (not directly tested), selection cursors, `BuildBattleSelectedTargetList`.
- **Also done:** `ResetBattleAnimation`, the animation starters (shared logic in `battle/battle_item_animation.h`), queued equipment name windows, background shake.
- **`RunBattleScene` is done** (all 28 phases): `game/modes/run_battle_scene.c` holds the loop and `StepBattleScene` dispatch; the phases are in `battle/battle_scene_*.c` with shared `battle/battle_scene.h`, tested through `struct BattleScene`. Yields are no-ops outside a task, so tests that cross a wait use a helper thread that plays the frame updates (`finish_when`, `drive_animations`). Weapon and target selection have run headless only.
- **Attack effect callbacks are done:** all 226 functions of the table at `0x087A2D1C` are compiled, with their helpers `CreateBattleAnimationSprite`, `CreateBattleAngledProjectileSprite` (both share `battle/battle_effect_sprite.h`), `PlayBattleAnimationSound` and the horizontal and angled projectile updaters. Projectile and trail effects share `battle/battle_effect_trail.h` and `battle/battle_trail_head.h`; missiles share `battle/battle_effect_missile.h` and `battle/battle_missile_head.h`; green and yellow orbs share `battle/battle_effect_orb.h` and `battle/battle_orb_head.h`; the triangle charge beams share `battle/battle_effect_charge.h`; screen flashes share `battle/battle_effect_white_flash.h`; screen-wide strips and one-sprite effects use `battle/battle_effect_strip.h` and `battle/battle_effect_single.h`; see also `battle/battle_effect_selectable_missile.h`, `battle/battle_effect_fireball.h`, `battle/battle_effect_lightning.h`, `battle/battle_effect_lightning_fade.h`, `battle/battle_effect_slash.h`, `battle/battle_effect_debris.h`, `battle/battle_effect_ring.h`, `battle/battle_effect_charged_beam.h`, `battle/battle_effect_beam_wave.h`, `battle/battle_effect_falling_streak.h` and `battle/battle_effect_column.h`. Write new effects on top of `battle/battle_effect_update.h` (creators, random roll, "end when sprites are gone"), guarding any write or read through a returned sprite.
- **Checked against the ROM:** `src/thumb.rs` is a test-only Thumb interpreter, and `ported_effect_callbacks_behave_like_the_rom` runs every compiled table callback and the original ROM code from the same memory, comparing all of RAM/VRAM/OAM and sounds each frame until the effect ends. It expects all 226. Sprite-level callbacks are not in the table: add each to `ported_effect_helpers_behave_like_the_rom`, and pass them to sprites as ROM addresses (`0x08......|1`), never as C function pointers. The same interpreter works for checking other ports.
- Disassembling the real function from the ROM (`arm-none-eabi-objdump -D -b binary -marm -Mforce-thumb --adjust-vma=...`) has repeatedly caught m2c errors (jump tables, dropped call arguments); use it for anything that looks wrong. Pointer-typed struct fields in `battle_animation.h` are `u32`.
- Mutation-check tests: tests that early-`return` when data is absent (e.g. no header of a given kind in the ROM) pass vacuously; patch ROM bytes with `wr16` and restore instead.

### Battle results and pop-ups: ported
`battle/present_queued_battle_effect_results.c` shows damage, gained and lost effects and destroyed units, and is what removes units at 0 HP. The pop-ups it uses are all compiled (`battle/popups/`, shared `battle_popup_group.h`) and compared against the ROM (`presenting_battle_results_matches_the_rom`, `a_falling_unit_matches_the_rom_in_every_slot`, `every_battle_popup_matches_the_rom`, `battle_popup_text_matches_the_rom`). `headless_battle_ends_in_victory_when_the_enemy_is_destroyed` and `..._defeat_...` cover a whole battle.
- For ROM comparison of code that waits, `native_test_set_yield_hook` (`task_scheduler.c`) runs an update on each yield outside a task; `RomHost` does the same for the ROM side.
- `ProjectCameraPoint` returns `0x08093E61` for a point it cannot project, because the ROM returns a leftover return address there and callers use it as a scale.

- **`RunBattleScene` is compared with the ROM as a whole:** `battle_scene_matches_the_rom` plays 120 battles to the point they leave for a scene (action scene kind 0 and item scene kind 1, either side acting), then runs `RunBattleScene` (`0x080CD6D8`) on both sides with A-heavy random keys for up to 1500 waits, comparing all memory every wait. The update runs one frame of the scene's animation task (`UpdateBattleAnimation`, camera, scanline window, shake, equipment animation) because tasks do not run in tests. Mutation-checked: sounds, phase hand-offs and most yields are caught. Survivors that cannot differ here: the yield's frame count (a yield outside a task is one update whatever its argument), the settle loops that need a steady window or a running shake, the equipment animation B-skip wait, the portrait fade wait (needs particular blend registers), the link send wait, and the combo-blocker effect branch (35/27) of `ChooseBattleSceneFirstAction`. Clouds (scene kind 2) are not simulated on either side.

### Battle rewards: ported
`battle/process_battle_outcome_and_rewards.c` returns the party to storage and handles victory (money, experience, Zoid data, cores, equipment, level ups including Pulse and manual point dividing), defeat and retreat. `battle_rewards_match_the_rom` compares it with the ROM at every wait; the ROM side's window, text and sprite calls go to the host's functions (`Host::call_with_stack` in `thumb.rs` reads their stack arguments), so any difference is in what was asked for.

### Early hand edits to the decomp
The submodule commit `95e42e3` ("Native", before the ROM comparison tests existed) changed behaviour in places, not just types. All nine files have now been checked against the ROM. The invented behaviour (message-window special cases in `EventShowText`, `UpdateFieldBg3ScanlineEvent` and `UpdateFieldDisplay`, and a `DisableDisplayWindows` call in `InitializeFieldMapGraphics`) is removed; the rest were symbol fixes, null guards and a tile lookup rewrite that matches. Tests: `overworld_message_window_split_matches_the_rom`, `field_map_graphics_match_the_rom_for_every_map`.
- The BIOS copy shims silently skip addresses outside the GBA range. Game stacks are inside it; a test thread's stack is not, so run C that fills from a local through `on_game_stack` in tests.

### Cutscene battle commands and Zoid body sprites: ported
The story script commands that stage a battle scene (`events/commands/event_battle_scene_command.h`) and the body-part sprite callbacks of Zero Schneider, Berserk Fury, Strum Fury, RR Pile Bunker, Cannonry Molga and Blitz Tiger (`graphics/zoid_body_callbacks.h`) are compiled and compared against the ROM. So is `EventCombineBattleZoids`, the fusion cutscene.

### Functions only reached through ROM pointers
A call-graph check misses these, and a missing one aborts under `ZOIDS_STRICT_CALLBACKS`. To find them, scan the ROM for words equal to `address | 1` of a `source-map.csv` function that the built binary does not define. Still missing: audio, serial link and dead code only (the three scene mosaic functions are never referenced by the ROM).

### Story scenes: ported
All eleven scenes `EventCallSceneFunction` runs (numbers 0-10) are compiled in `events/scenes/`, with their tasks and sprite callbacks (`graphics/update_bobbing_projected_sprite.c`, `update_half_scale_projected_sprite.c`). `scene_common.h` holds what the caption scenes share (perspective camera, caption box, portrait line, scene icon); `scene_unit_hit.h` the icon-speeds-off and Zoid-is-hit part of the Juno copy and destruction scenes. `story_scenes_match_the_rom`, `scene_tasks_match_the_rom` and `projected_sprite_callbacks_match_the_rom` compare them with the ROM through `compare_command_with(scene_update, 0x080A53B0, ...)`.
- Tasks that a scene starts (camera pacing, streak counter, wave task end) do not run in the test update, so `scene_update` stages their effects (`CAMERA_PACE`, `STREAK_COUNTER`, `WAVE_ENDS_AT`, `PRESS_A`). A new scene that waits on a task's output needs the same.
- `native_hblank_bg1_scroll_cb` in `bios_shims.c` is the host version of the ROM routine at `0x08000894` that the world map distortion scene copies to IWRAM.
- Mutation-checked, one survivor: the unit's fall speed (`fall -= 64` in `scene_unit_hit.h`) only runs once the sprite's animation counter at +18 is nonzero, which the test update never advances.
- Original quirks kept: the defeat scene writes through a destroyed sprite, and reads a sprite slot that may be null (guarded here, the GBA reads BIOS there).

### Pulse story commands: ported
`events/commands/` growth offer, level up and effect grant (shared `pulse_event_command.h`) and the armor shop command, compared with the ROM (`pulse_event_commands_match_the_rom`). Event commands that jump (`SeekEventCommand` to a label such as 127 or 128) need that label in a test's script bytes, or the search never ends.

### Form change, clear data and credits: ported
`game/modes/run_zoid_form_change_scene.c`, `run_clear_data_save.c` and `run_credits.c` (modes 11, 18, 19) are compared with the ROM (`zoid_form_change_scene_matches_the_rom`, `clear_data_save_matches_the_rom`, `credits_match_the_rom`) and run through the host dispatcher (`headless_form_change_and_ending_screens_run_to_the_next_mode`). A new game mode also needs a case in the host's own `RunGameStateMachine` (`native_overrides.c`), which idles on any mode it does not list. Still unlisted: link battle and trade (13, 14).

### Title screen, demo and camouflage: ported
`game/modes/run_title_menu.c`, `game/run_start_button_scene_skip_task.c`, the title particles and `UpdateBattleScanlineWindowDisplay` are compared with the ROM (`title_menu_matches_the_rom`, `demo_skip_task_matches_the_rom`, `title_particles_match_the_rom`, `battle_window_display_matches_the_rom`); `headless_title_screen_plays_its_demo` runs the demo, its camouflaged Zoid and START to leave it.
- Original quirks: the title menu destroys a logo sprite it may never have created, from an unset stack slot; the particle update indexes with a leftover register that GBA memory mirroring turns into the drift speed.
- A new game does not reset the player name, battle quote, database catalogue or link records (the old shim did).
- For ROM comparison of a task loop that never returns, use `native_test_run_for_yields` and stop the ROM side by panicking out of the interpreter (see `title_particles_match_the_rom`).

### Database (game mode 15): ported
`game/modes/run_database.c` (the menu state machine), `ui/initialize_database_menu.c` and the three viewers `ui/run_zoid_database_viewer.c`, `run_character_database_viewer.c` and `run_equipment_database_viewer.c` (shared `ui/database_viewer.h`) are compiled and compared with the ROM by `database_screens_match_the_rom` (240 random cases: seen-bit densities, random and scripted key walks down the menus, every entry point). The host's own "database returns to caller" stub in `RunGameStateMachine` is gone.
- The scrolling text window (`initialize_`, `refresh_`, `update_scrolling_text_window_*.c`) was half-ported and not 64-bit clean (8-byte reads of the text pointer and sprite handles); it is now clean C with u32 handles in GBA memory and is covered through the viewers.
- Test notes: the scanline event the Zoid and equipment pages insert lives on the stack, so its address differs per side; `STACK_SCANLINE_EVENT` masks the list head in the wait traces. `compare_runs` now re-runs a failing comparison and reports the first differing byte at the first differing wait (`SNAPSHOT_AT`).
- Mutation-checked. Survivors that cannot differ: the equipment id 100 boundary (no id 100 in the list), character 72 (in no list). Not reached: the `% 16` and `% 8` animation cycle wrap in the character viewer (needs 15+ finished animations in one visit).
- Original quirk kept out: destroying a null body group (Zoid without a body) reads BIOS on the GBA; the port skips it.

### Challenge mode (game mode 16): ported
`game/modes/run_challenge_menu.c` (course and round menus, battle staging, win rewards and saving, defeat restore), `battle/initialize_challenge_battle_units.c`, `ui/initialize_challenge_course_menu.c` and `ui/build_challenge_round_selection_rows.c` (shared `ui/challenge_menu.h`) are compiled and compared with the ROM by `challenge_mode_matches_the_rom` (220 cases over every menu state and the three helpers). `RunGameStateMachine` runs mode 16. `RunBattle` returns here with state 0x2000 (won) or 0x3000 (lost).
- Mutation-checked. Survivors that cannot differ in the test: the last byte of the 0x6A08 save area backup (backup and source agree), the failed-save music (the test host's save writes never fail) and a stray write beside the unit record clear.
- With this, nothing a single-player game reaches is missing except audio; link battle and trade (modes 13 and 14) stay out on purpose and the dispatcher idles on them.

### Save block transfer: ported
`save/transfer_save_block.c` (`func_08093EC8`, replacing the hand-written shim in `sram_and_menus.c`) reads, writes and checks one save block (mode 0 write, 1 read, 2 check; any other mode leaves with the tag difference, as the ROM does). Compared with the ROM by `save_blocks_transfer_like_the_rom` (400 cases: fresh and damaged saves, every block, modes 0-4 and wrapped values). The ROM side runs on the host's SRAM routines; its `bx r3` veneer goes through `Host::call_pointer`, which must pass the arguments on (`RomHost`'s ignores them). The ROM does not check the table's terminator entry; its size 0 makes the transfer harmless, so the port does not either.
- Mutation-checked. Survivors that cannot differ: the retry count (host reads and writes never fail), the failed tag write's return value, `&&` vs `||` in the table end test (no half-empty entry), the redundant `(u8)` in the sum, and `mode != SAVE_CHECK` before the copy (only modes 1 and 2 get there).

### Null-pilot reads
The GBA tolerates reading through a null pilot pointer (protected BIOS memory); the host segfaults. `RecalculateBattleUnitStats` is guarded for the disabled-pilot case. Watch for the same pattern in ports.

### Known stubs that real battle code calls
- None for pilot abilities: `UpdatePilotAbilities` (`func_080E705C`) is now the real port (`zoids/update_pilot_abilities.c`, disassembled from the ROM; kinds 25/26/34/35 are never learned). Pilot ability tables are now populated for battle units.

### Already ported (no shim existed)
- `AddBattleEffect` (`func_080BE65C`) and `RemoveBattleUnitFromTurnOrder` (`func_080C02B4`) are now compiled from the decomp.
- Linker aliases (`func_08...`) are generated automatically from `source-map.csv` by `build.rs` when the decomp file defines the function; no hand-written wrapper is needed. (`detect_defined_symbol` now skips multi-line `#define` bodies, which previously hid definitions that followed a `do {} while (0)` macro.)

### Windows and menus
All window and text functions are the decomp's, rewritten as clean C in `ui/` and compared with the ROM (`window_operations_match_the_rom`, `window_setup_and_tile_allocation_match_the_rom`, `glyph_expansion_matches_the_rom`). `ReplaceWindowTextItem` keeps an original quirk that cuts an item short at a colour code. `RunMenuScript` is the real one too (`menu_scripts_match_the_rom`). A select with option bit 2 returns after every cursor move with result 0: callers must run it again, and the pause screens do. The team screen's Zoid list does not bring its window to the front. Empty the draw queue at `0x03005DE8` between comparisons that redraw: it holds 16 entries and only a frame update drains it.

## Porting Rules (64-bit Host + C89)
`build.rs` compiles `DECOMP_M1_SOURCES` with `-std=gnu89` and runs `run_static_porting_checks()` on every build:
1. **No `sp` / `outgoing[...]` stack pokes:** Update `CreateSprite` (`func_08094484`) and similar calls to pass all arguments directly (9 args for `CreateSprite`).
2. **No 32-bit pointer casts:** Replace `(u32)ptr`, `(s32)ptr`, and `(0U - (u32)ptr)` with `uintptr_t` or direct pointer arithmetic.
3. **No 64-bit pointers in GBA memory:** EWRAM/ROM pointer tables and sprite-slot arrays store 32-bit GBA addresses. Declare them as `u32` (not `void *` / `struct *`) and cast elements via `(T *)(uintptr_t)val`. This includes field macros: `BATTLE_ANIMATION_FIELD(g, void *, ...)` reads 8 bytes (the build now rejects it).
4. **No Thumb `.macro` or inline `asm`:** Replace `.macro` hacks and `lsl`/`asr`/`mul`/`ldrb`/`strb`/`bl` inline `asm` with pure C89.
5. **C89 variable declarations:** Declare loop variables (`u32 i;`) at the top of blocks, not inside `for (...)`.
6. **Symbol arity & linker aliases:** `extern` declarations must match the exact parameter count of the definition. If `gba_symbols.ld` expects the C name while callers use `asm("func_080...")`, add `void func_080...(/*params*/) __attribute__((alias("FuncName")));` or match existing `DECOMP_M1_SOURCES` conventions.

## Verification
Run after every batch:
```bash
cargo test
```
- `.cargo/config.toml` sets `ZOIDS_STRICT_CALLBACKS = "1"` by default.
- Speed: tests build the Rust at `opt-level = 1` and the build script at 2, while the C stays at `-O0` in debug builds (`new_c_build` in `build.rs`) and compiles in parallel. Tests share one GBA memory, so they run one at a time under `ENGINE_LOCK`; a slow comparison can split itself over child processes with `shard_across_processes`.
- `build.rs` must pass `run_static_porting_checks()` with zero warnings, and all 396 tests (`ppu::tests::*`, `ffi::tests::*`, and `ffi::tests::battle_c::*`) must pass.
- `ffi::tests::battle_c::*` (in `src/ffi.rs`) call the ported battle C directly through FFI by `func_08...` alias and poke/read GBA memory at its real fixed addresses (RAM, ROM, sprites). When you port a function, add tests there; a good check is to mutate the C and confirm a test fails (beware equivalent mutants). They `return` early if no ROM is loaded, so a missing `ZoidsLegacy.gba` makes them pass vacuously.
- Known open question: `AddBattleEffect`'s slot scan can reach index 32 (one past `effects[]`) because it wraps only when `slot > 0x1F`; the C matches the m2c output but is untested for a full table.


### ROM routines run from IWRAM
The game copies a few ARM routines into IWRAM and calls them there; the host provides each natively in `resolve_callback_impl` (`bios_shims.c`), including the battle window and screen transition HBlank routines. `PlayBattleBackgroundScrollScene` copies one from `0x08000844` to `0x030060FC`; several scenes copy their own routine to that address, so the host version is used only when those bytes are there. Add the others as their scenes are ported.

## Editor / LSP setup
- C (clangd): run `python3 tools/gen_compile_commands.py` to (re)generate `compile_commands.json` (gitignored; it has absolute paths). It reads `DECOMP_M1_SOURCES` from `build.rs`, so rerun it after adding files. It points at the raw `vendor/` sources with the same `-std=gnu89`/include flags as `build.rs`, plus `-include stdint.h`. It does not apply `build.rs`'s header patches (pointer fields rewritten to `u32`) or source rewrites, so a few diagnostics can differ from the real build; `cargo test` is still the final check.
- Rust (rust-analyzer): works with no extra config; the first run executes `build.rs`.
- Prefer `findReferences`/`hover` over grep when checking callers and signatures; use `clang -fsyntax-only` with the flags from the script for a quick per-file check.

### Sound engine (m4a): ported without the mixer
`vendor/.../audio/m4a.c` is the ROM's MusicPlayer2000 engine (0x080EAAA4..0x080ECB7C) and the game's wrappers (0x08092E2C..0x08093008): song start/stop/fade/volume, track commands, note allocation, PSG voices, the vsync DMA restart, `SoundMain` (`func_080EAAA4`, `UpdateSoundMixer` calls it). Timing, `IsSongPlayerStopped`, fades and `PlaySongAndWait` are now real. **The PCM mixer is not ported**: `MixPcmChannels` is an empty stub, so nothing is audible yet (Phase 2: mixer plus an audio output crate, needs the user's OK for the dependency; Phase 3: PSG synthesis).
- Compared with the ROM: `the_sound_engine_starts_like_the_rom` (init, all engine RAM and registers) and `music_plays_like_the_rom` (60 songs, 200-700 frames each, `SoundMain` without the mixer on the ROM side, plus stop, fade, volume, restart, a second song started over the first, the vsync routine and the query wrappers, comparing engine RAM and IO every frame). The ROM's ARM multiply helper (`0x080EAA94`) is hooked in `AudioHost`; the interpreter cannot run ARM. The test clears only the top 0x200 bytes of the interpreter stack: the rest of IWRAM above 0x03007000 holds host data (0x03007750 save routine pointers).
- Mutation-checked (70 mutants, 36 caught before the extra checks, then six more rerun). Survivors that cannot differ in the test: init-only constants (covered by the init test), commands no song uses (memory access add/sub, PSG length, direct tone pointer, tune), the PSG echo phase, pan and key clamp edges, the equal-priority edge, and the yield length of `PlaySongAndWait`.
- `native_test_set_silent_audio(1)` (set by every test's `setup()`; the two audio tests turn it off) makes the wrappers only log, `IsSongPlayerStopped` return 1 and `SoundMain`/`SoundVSync` do nothing, as the old stubs did. Without it battle tests wait on jingles and run out of their wait budgets. A wait outside a task now also runs one `SoundVSync` + `SoundMain`.
- `native_test_reset_song_log` / `native_test_last_song` / `native_test_song_count` live in `m4a.c`.
- `thumb.rs` now panics (with the last 64 pcs) on a read outside the memory instead of crashing.

### Test RNG hook
`native_test_set_rng_script(values, count)` (in `bios_shims.c`) makes the IWRAM RNG return scripted values in order, then fall back to the LCG. Use it in `battle_c` tests to make rolls deterministic; `native_test_rng_script_remaining()` shows how many were unused, which checks that no random numbers are spent on a path.
