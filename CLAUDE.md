# CLAUDE.md — Project & De-Shimming Handoff

## Project Overview
`zoidslegacyhd` is a native 64-bit Linux/Rust + C host port of *Zoids Legacy* (GBA), compiling the C decompilation in `vendor/ZoidsLegacyDecomp/src/` (our own fork and a git submodule — safe to edit directly, but commit inside the submodule first, then the pointer in the parent repo) alongside a GBA hardware/BIOS/OS runtime layer in `native_shims/`.

Read `DESHIMMING_GUIDE.md` for the full breakdown of which shims stay permanently vs. which are game-logic shims being removed.

## Current Goal & Priority
**Primary goal:** Strip hand-written game-logic shims in `native_shims/` and compile the real `vendor/ZoidsLegacyDecomp/src/` C files via `DECOMP_M1_SOURCES` in `build.rs`.

**Top priority right now:** Unblock and migrate `RunBattle` (`vendor/ZoidsLegacyDecomp/src/game/modes/run_battle.c`, `func_080BBA04`) so the game stops showing the placeholder `"Fight / Charge / Item / Escape"` shim menu in `native_shims/battle_shims.c` and shows the real GBA in-combat menu.

### Current Shim Status
- `native_shims/field_shims.c` — **Done** (file deleted).
- `native_shims/battle_shims.c` — **3 remaining**: `CalculateBattleHitRate`, `CalculateBattleDamage`, `RunBattle`. Already de-shimmed (real decomp C): `InitializePlayerBattleUnits`, `ApplyBattleEquipmentEffects`, `CreateBattleUnitSprites`, `ConfigureBattleUnitSprites`, `UpdateBattleUnitSpriteMotion`, `StartBattleCameraTransition`.
- `native_shims/pause_menu_shims.c` — **8 remaining**: `RunRecoveryItemMenu`, `DrawEquipmentStats`, `ShowZoidModelStatsAndEquipment`, `RunZoidDataMenu`, `RunPlayerEquipmentMenu`, `RunPlayerPilotAssignmentMenu`, `RunPlayerTeamFormationMenu`, `RunPauseMenu`.
- `native_shims/shop_shims.c` — **7 remaining**: `RunItemShop`, `RunEquipmentShop`, `RunDestroyedZoidRepairMenu`, `RunZoidDevelopmentMenu`, `RunZoidSaleMenu`, `RunZoidCauDevelopmentMenu`, `RunZoidCustomizationMenu`.
- **Keep permanently (do NOT de-shim):** `native_bridge.c`, `bios_shims.c`, `task_scheduler.c`, `audio_stubs.c`, `sram_and_menus.c`, and the hardware/64-bit ABI bridges in `native_overrides.c`.

### Next `RunBattle` Dependency Targets
Remaining `RunBattle` dependencies to migrate (see `vendor/ZoidsLegacyDecomp/src/game/modes/run_battle.c` lines 7–90):
- **Clean/medium-sized next targets:** `UpdateBattleRoundEffects` (`func_080BF858`), `UpdateBattleUnitTurnEffects` (`func_080BF984`), `RemoveBattleAttackEffects` (`func_080BFA4C`), `PresentQueuedBattleEffectResults` (`battle/present_queued_battle_effect_results.c`, `func_080C5DB4`).
- **Harder / `.macro`-heavy targets:** `BuildBattleEquipmentStats` (`battle/build_battle_equipment_stats.c`, `func_080E8C90` — also unblocks `CalculateBattleDamage` and `SelectPlayerBattleDeckCommand`), `BuildBattleActionChoices` (`battle/build_battle_action_choices.c`, `func_080E8554`), `SelectPlayerBattleDeckCommand` (`battle/deck_commands/select_player_battle_deck_command.c`, `func_080C1414`), `ShowBattleUnitStatusViewer` (`battle/show_battle_unit_status_viewer.c`, `func_080C8538`), `RollBattleActionOutcomes` (`battle/roll_battle_action_outcomes.c`, `func_080E9998`), `ApplyBattleAuxiliaryPilotEffects` (`battle/apply_battle_auxiliary_pilot_effects.c`, `func_080EA408`), `ProcessBattleOutcomeAndRewards` (`battle/process_battle_outcome_and_rewards.c`, `func_080C7190`).
- **Link-mode stubs in `RunBattle`:** `StopLinkConnection` (`func_0809AEA0`), `BeginLinkSend` (`func_0809AEC0`), `PollLinkSend` (`func_0809AEF4`), `BeginLinkReceive` (`func_0809B00C`), `PollLinkReceive` (`func_0809B040`), `WriteSaveBlock6` (`func_08094110`).

### Known stubs that real battle code calls
- `UpdatePilotAbilities` (`func_080E705C`) is still a no-op stub in `sram_and_menus.c` (the decomp is `zoids/update_pilot_abilities.c`, not yet compiled). `InitializePlayerBattleUnits` calls it for the transport units, so their pilot ability tables stay empty until it is ported.

### Already ported (no shim existed)
- `AddBattleEffect` (`func_080BE65C`) and `RemoveBattleUnitFromTurnOrder` (`func_080C02B4`) are now compiled from the decomp.
- Linker aliases (`func_08...`) are generated automatically from `source-map.csv` by `build.rs` when the decomp file defines the function; no hand-written wrapper is needed. (`detect_defined_symbol` now skips multi-line `#define` bodies, which previously hid definitions that followed a `do {} while (0)` macro.)

## Porting Rules (64-bit Host + C89)
`build.rs` compiles `DECOMP_M1_SOURCES` with `-std=gnu89` and runs `run_static_porting_checks()` on every build:
1. **No `sp` / `outgoing[...]` stack pokes:** Update `CreateSprite` (`func_08094484`) and similar calls to pass all arguments directly (9 args for `CreateSprite`).
2. **No 32-bit pointer casts:** Replace `(u32)ptr`, `(s32)ptr`, and `(0U - (u32)ptr)` with `uintptr_t` or direct pointer arithmetic.
3. **No 64-bit pointers in GBA memory:** EWRAM/ROM pointer tables and sprite-slot arrays store 32-bit GBA addresses. Declare them as `u32` (not `void *` / `struct *`) and cast elements via `(T *)(uintptr_t)val`.
4. **No Thumb `.macro` or inline `asm`:** Replace `.macro` hacks and `lsl`/`asr`/`mul`/`ldrb`/`strb`/`bl` inline `asm` with pure C89.
5. **C89 variable declarations:** Declare loop variables (`u32 i;`) at the top of blocks, not inside `for (...)`.
6. **Symbol arity & linker aliases:** `extern` declarations must match the exact parameter count of the definition. If `gba_symbols.ld` expects the C name while callers use `asm("func_080...")`, add `void func_080...(/*params*/) __attribute__((alias("FuncName")));` or match existing `DECOMP_M1_SOURCES` conventions.

## Verification
Run after every batch:
```bash
cargo test
```
- `.cargo/config.toml` sets `ZOIDS_STRICT_CALLBACKS = "1"` by default.
- `build.rs` must pass `run_static_porting_checks()` with zero warnings, and all 52 tests (`ppu::tests::*`, `ffi::tests::*`, and `ffi::tests::battle_c::*`) must pass.
- `ffi::tests::battle_c::*` (in `src/ffi.rs`) call the ported battle C directly through FFI by `func_08...` alias and poke/read GBA memory at its real fixed addresses (RAM, ROM, sprites). When you port a function, add tests there; a good check is to mutate the C and confirm a test fails (beware equivalent mutants). They `return` early if no ROM is loaded, so a missing `ZoidsLegacy.gba` makes them pass vacuously.
- Known open question: `AddBattleEffect`'s slot scan can reach index 32 (one past `effects[]`) because it wraps only when `slot > 0x1F`; the C matches the m2c output but is untested for a full table.


## Editor / LSP setup
- C (clangd): run `python3 tools/gen_compile_commands.py` to (re)generate `compile_commands.json` (gitignored; it has absolute paths). It reads `DECOMP_M1_SOURCES` from `build.rs`, so rerun it after adding files. It points at the raw `vendor/` sources with the same `-std=gnu89`/include flags as `build.rs`, plus `-include stdint.h`. It does not apply `build.rs`'s header patches (pointer fields rewritten to `u32`) or source rewrites, so a few diagnostics can differ from the real build; `cargo test` is still the final check.
- Rust (rust-analyzer): works with no extra config; the first run executes `build.rs`.
- Prefer `findReferences`/`hover` over grep when checking callers and signatures; use `clang -fsyntax-only` with the flags from the script for a quick per-file check.
