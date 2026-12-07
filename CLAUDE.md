# CLAUDE.md — Project & De-Shimming Handoff

## Project Overview
`zoidslegacyhd` is a native 64-bit Linux/Rust + C host port of *Zoids Legacy* (GBA), compiling the C decompilation in `vendor/ZoidsLegacyDecomp/src/` (our own fork and a git submodule — safe to edit directly, but commit inside the submodule first, then the pointer in the parent repo) alongside a GBA hardware/BIOS/OS runtime layer in `native_shims/`.

Read `DESHIMMING_GUIDE.md` for the full breakdown of which shims stay permanently vs. which are game-logic shims being removed.

## Current Goal & Priority
**Primary goal:** Strip hand-written game-logic shims in `native_shims/` and compile the real `vendor/ZoidsLegacyDecomp/src/` C files via `DECOMP_M1_SOURCES` in `build.rs`.

**Top priority right now:** `RunBattle` is migrated and shows the real GBA menus. Replace the TEMPORARY stubs in `native_shims/battle_shims.c` with real ports, starting with the ones that decide what a battle does: `ExecuteBattleDeckCommand`, `ProcessBattleOutcomeAndRewards`, `PrepareBattleDeckCommandData`, `PresentQueuedBattleEffectResults`. Until then deck commands do nothing, no rewards are paid out, and queued effect results are not shown.

### Current Shim Status
- `native_shims/field_shims.c` — **Done** (file deleted).
- `native_shims/battle_shims.c` — **RunBattle is now the real decomp** (`game/modes/run_battle.c`, rewritten as a phase-dispatch state machine). The file only holds TEMPORARY empty stubs for 8 unported callees. Already de-shimmed (real decomp C): `CalculateBattleHitRate`, `CalculateBattleDamage`, `InitializePlayerBattleUnits`, `RollBattleActionOutcomes`, `ApplyBattleEquipmentEffects`, `CreateBattleUnitSprites`, `ConfigureBattleUnitSprites`, `UpdateBattleUnitSpriteMotion`, `StartBattleCameraTransition`.
- `native_shims/pause_menu_shims.c` — **8 remaining**: `RunRecoveryItemMenu`, `DrawEquipmentStats`, `ShowZoidModelStatsAndEquipment`, `RunZoidDataMenu`, `RunPlayerEquipmentMenu`, `RunPlayerPilotAssignmentMenu`, `RunPlayerTeamFormationMenu`, `RunPauseMenu`.
- `native_shims/shop_shims.c` — **7 remaining**: `RunItemShop`, `RunEquipmentShop`, `RunDestroyedZoidRepairMenu`, `RunZoidDevelopmentMenu`, `RunZoidSaleMenu`, `RunZoidCauDevelopmentMenu`, `RunZoidCustomizationMenu`.
- **Keep permanently (do NOT de-shim):** `native_bridge.c`, `bios_shims.c`, `task_scheduler.c`, `audio_stubs.c`, `sram_and_menus.c`, and the hardware/64-bit ABI bridges in `native_overrides.c`.

### Next `RunBattle` Dependency Targets
Update: link-cable functions are now permanent no-op stubs in `native_overrides.c`, and the other 8 missing functions have TEMPORARY stubs at the end of `battle_shims.c` (PrepareBattleDeckCommandData, AnimateBattleCombinationDeparture/Arrival, ExecuteBattleDeckCommand, PresentQueuedBattleEffectResults, ProcessBattleOutcomeAndRewards, ShowBattleUnitStatusViewer, ApplyBattleAuxiliaryPilotEffects). `RollBattleActionOutcomes` and `FindActiveBattleAuxiliaryPilotEffectValue` are now real ports with tests. Replace each with the real port. `run_battle.c` is compiled. Only the earliest phases (enemy announcement, main menu) are exercised by `headless_battle_enter_start_step_and_exit`; the rest were decoded by hand from the m2c output and are untested. Link-cable phases are ported but dead (the link stubs never complete).

Earlier verification: listing every `asm("func_08...")` that `game/modes/run_battle.c` references and checking which are defined in the current build: **84 referenced, 69 defined, 15 missing** (`BuildBattleActionChoices`, `BuildBattleEquipmentStats`, `IsBattleCombinedAttackLeader`, `IsBattleTargetInRange`, `GetBattleRowDistance`, `SelectPlayerBattleDeckCommand`, `IsBattleCombinationFormationValid` are now compiled and tested; the menu loop itself is untested, only its requirement checks via `GetDeckCommandRequirementFailure`). All 16 must exist before the real `RunBattle` (4926 lines, ~950 asm/register hits) can be compiled in. Sizes are decomp lines (`src/` relative):
- **Link cable (small, not game logic; fine to keep as permanent no-op stubs in `native_overrides.c`):** `StopLinkConnection` (13), `BeginLinkSend` (16), `PollLinkSend` (119), `BeginLinkReceive` (17), `PollLinkReceive` (108).
- **Medium:** `AnimateBattleCombinationDeparture` (165) and `AnimateBattleCombinationArrival` (338) in `battle/combinations/`; `ApplyBattleAuxiliaryPilotEffects` (502); `PrepareBattleDeckCommandData` (892); `PresentQueuedBattleEffectResults` (914, `func_080C5DB4`).
- **Large:** `ShowBattleUnitStatusViewer` (1073), `ProcessBattleOutcomeAndRewards` (2459), `ExecuteBattleDeckCommand` (5825).
- Dependencies are transitive: each target above may pull in more uncompiled callees, so re-run the check after each port.

### Battle scene (game mode 10, `RunBattleScene`) port in progress
Mode 10 still idles in the host `RunGameStateMachine` ("not yet linked"); no throwaway handler is wanted, so it gets wired in only when the real `RunBattleScene` (6209 lines) is ported. Dependencies are ported bottom-up:
- **Done (clean C + FFI tests, mutation-checked):** `StartBattleAnimation`, `LoadBattleAnimationResources`, `StartZoidEquipmentAnimation`, scanline window (`Update/Start/StartClosing/Stop/Reset/GetPhase`), battle target-selection icon create/destroy.
- **Also done (clean C + tests, mutation-checked):** `ShowBattleActionEquipmentInfo`, `LoadBattleSceneZoidGraphics`, `LoadZoidBodyGraphics`, `CreateMirroredSpriteFromTable`, `LoadSceneBackgroundGraphics`, `SelectBattleEquipmentSlot`, `SelectBattleTargetChoice`, `ApplyBattleTargetOutcome`, `ShowBattlePilotActionQuote`, target area cursors, target preview number sprites, streak particle emitters/updater/loader, `UpdateBattleAnimationCamera`, `UpdateZoidEquipmentAnimation`, `CreateBattleAnimationGroup`, `UpdateBattleAnimationScript`, `UpdateBattleAnimation`, `RunBattleSceneAnimationUpdates` (task loops are only covered through their helpers), diagonal cloud sprite, Phalanx volley (not directly tested), selection cursors, `BuildBattleSelectedTargetList`.
- **Also done:** `ResetBattleAnimation`, the animation starters (shared logic in `battle/battle_item_animation.h`), queued equipment name windows, background shake.
- **`RunBattleScene` is being ported by phase group** into `battle/battle_scene_*.c` (shared `battle/battle_scene.h`, each group tested through `struct BattleScene`). Done: entry (0x00-0x20), equipment selection (0x100-0x130), target selection (0x140-0x310) and committing the actions (0x400-0x500), the attack (0x1000-0x2010) and cutting to a target (0x3000-0x3010), 21 of 28 phases. Work from the ROM disassembly; the m2c file is full of register pinning. Yields are no-ops outside a task, so keep waits separable from the decisions after them.
- **Also required before mode 10 can run:** the attack effect callbacks in the table at `0x087A2D1C` (226 functions in 218 files, ~21.5k lines) are **not compiled**. A syntax-only probe found 49 files that look portable, 38 with casts/asm to fix, 131 that do not compile. The shield sprite callback `0x080DB965` (`update_battle_cyan_beam_scroll_effect.c`) is one of them.
- Disassembling the real function from the ROM (`arm-none-eabi-objdump -D -b binary -marm -Mforce-thumb --adjust-vma=...`) has repeatedly caught m2c errors (jump tables, dropped call arguments); use it for anything that looks wrong. Pointer-typed struct fields in `battle_animation.h` are `u32`.
- Mutation-check tests: tests that early-`return` when data is absent (e.g. no header of a given kind in the ROM) pass vacuously; patch ROM bytes with `wr16` and restore instead.

### Null-pilot reads
The GBA tolerates reading through a null pilot pointer (protected BIOS memory); the host segfaults. `RecalculateBattleUnitStats` is guarded for the disabled-pilot case. Watch for the same pattern in ports.

### Known stubs that real battle code calls
- None for pilot abilities: `UpdatePilotAbilities` (`func_080E705C`) is now the real port (`zoids/update_pilot_abilities.c`, disassembled from the ROM; kinds 25/26/34/35 are never learned). Pilot ability tables are now populated for battle units.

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
- `build.rs` must pass `run_static_porting_checks()` with zero warnings, and all 312 tests (`ppu::tests::*`, `ffi::tests::*`, and `ffi::tests::battle_c::*`) must pass.
- `ffi::tests::battle_c::*` (in `src/ffi.rs`) call the ported battle C directly through FFI by `func_08...` alias and poke/read GBA memory at its real fixed addresses (RAM, ROM, sprites). When you port a function, add tests there; a good check is to mutate the C and confirm a test fails (beware equivalent mutants). They `return` early if no ROM is loaded, so a missing `ZoidsLegacy.gba` makes them pass vacuously.
- Known open question: `AddBattleEffect`'s slot scan can reach index 32 (one past `effects[]`) because it wraps only when `slot > 0x1F`; the C matches the m2c output but is untested for a full table.


## Editor / LSP setup
- C (clangd): run `python3 tools/gen_compile_commands.py` to (re)generate `compile_commands.json` (gitignored; it has absolute paths). It reads `DECOMP_M1_SOURCES` from `build.rs`, so rerun it after adding files. It points at the raw `vendor/` sources with the same `-std=gnu89`/include flags as `build.rs`, plus `-include stdint.h`. It does not apply `build.rs`'s header patches (pointer fields rewritten to `u32`) or source rewrites, so a few diagnostics can differ from the real build; `cargo test` is still the final check.
- Rust (rust-analyzer): works with no extra config; the first run executes `build.rs`.
- Prefer `findReferences`/`hover` over grep when checking callers and signatures; use `clang -fsyntax-only` with the flags from the script for a quick per-file check.

### Test RNG hook
`native_test_set_rng_script(values, count)` (in `bios_shims.c`) makes the IWRAM RNG return scripted values in order, then fall back to the LCG. Use it in `battle_c` tests to make rolls deterministic; `native_test_rng_script_remaining()` shows how many were unused, which checks that no random numbers are spent on a path.
