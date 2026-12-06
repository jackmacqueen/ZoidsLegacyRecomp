# De-Shimming Guide: `native_shims/` -> `ZoidsLegacyDecomp`

## What We Are Doing

`zoidslegacyhd` originally used hand-written C reimplementations ("shims") in `native_shims/` to stand in for GBA functions that couldn't be compiled directly on a 64-bit host (due to ARM/Thumb inline assembly, 32-bit pointer assumptions, or missing dependencies).

We are progressively **stripping the game-logic shims** in `native_shims/` and compiling the real decompiled C files from `vendor/ZoidsLegacyDecomp/src/` via `DECOMP_M1_SOURCES` in `build.rs`. Since `ZoidsLegacyDecomp` is our own fork, we edit the decomp C files directly to make them clean, 64-bit safe C89.

The goal is **not** to delete every file in `native_shims/` — only to remove **game-logic shims** while keeping the **GBA hardware, BIOS, OS, and 64-bit ABI runtime layer**.

---

## What Gets De-Shimmed vs. What Stays

### Keep Permanently (Runtime / Hardware / ABI Layer)
Do **not** de-shim these — they emulate GBA hardware and bridge 32-bit GBA memory to a 64-bit host:
- `native_shims/native_bridge.c` — ROM/RAM mapping (`0x08000000`, EWRAM, IWRAM, VRAM, OAM), DMA0–3, scanline/IRQ/HBlank dispatch.
- `native_shims/bios_shims.c` — GBA BIOS SWI calls (`CpuSet`, `CpuFastSet`, `LZ77UnComp*`, `Div`, `Sqrt`, `ArcTan2`), `CallFunctionR0..R3` ROM/IWRAM trampolines, strict callback validation (`ZOIDS_STRICT_CALLBACKS=1`).
- `native_shims/task_scheduler.c` — Cooperative task/fiber scheduler (`StartTask`, `YieldTaskForUpdates`, etc.).
- `native_shims/audio_stubs.c` — Sound/music mixer stubs.
- `native_shims/sram_and_menus.c` — Host SRAM persistence and host menu/save helpers.
- `native_shims/native_overrides.c` — 64-bit ABI/hardware bridges (HBlank thunks, window/font/sprite 64-bit adapters, scanline effects).

### De-Shim (Game Logic)
- `native_shims/field_shims.c` — **Done** (file deleted).
- `native_shims/battle_shims.c` — **no game-logic shim left**: the real `RunBattle` is compiled. The file now only holds TEMPORARY empty stubs for 8 unported callees (see CLAUDE.md). Done: `CalculateBattleHitRate`, `CalculateBattleDamage`, `InitializePlayerBattleUnits`, `RollBattleActionOutcomes`, `ApplyBattleEquipmentEffects`, `CreateBattleUnitSprites`, `ConfigureBattleUnitSprites`, `UpdateBattleUnitSpriteMotion`, `StartBattleCameraTransition`.
- `native_shims/pause_menu_shims.c` — **8 remaining** (`RunRecoveryItemMenu`, `DrawEquipmentStats`, `ShowZoidModelStatsAndEquipment`, `RunZoidDataMenu`, `RunPlayerEquipmentMenu`, `RunPlayerPilotAssignmentMenu`, `RunPlayerTeamFormationMenu`, `RunPauseMenu`).
- `native_shims/shop_shims.c` — **7 remaining** (`RunItemShop`, `RunEquipmentShop`, `RunDestroyedZoidRepairMenu`, `RunZoidDevelopmentMenu`, `RunZoidSaleMenu`, `RunZoidCauDevelopmentMenu`, `RunZoidCustomizationMenu`).

---

## How to Proceed in Future Sessions

1. **Pick a small, dependency-complete batch (2–4 functions):**
   - Prefer leaf functions or direct dependencies of a major mode (`RunBattle`, `RunPauseMenu`, shops) so you don't hit a wall of missing linker symbols.
   - Check `grep -c '\\n' <file.c>` to see how much Thumb inline `asm` a decomp file has before starting.

2. **Port each decomp `.c` file to 64-bit host-safe C89:**
   - **No stack-poke calls (`sp` / `outgoing[...]`):** Update `CreateSprite` (`func_08094484`) and similar functions to their full parameter list (e.g., 9 args) and pass arguments directly.
   - **No 32-bit pointer casts:** Replace `(u32)ptr` / `(s32)ptr` / `(0U - (u32)ptr)` with `uintptr_t` or direct pointer indexing.
   - **No 64-bit pointers in GBA memory:** EWRAM/ROM tables (like sprite handle arrays, `gZoidNameTable`, `gEventScriptCursors`, `gPlayerFieldActor`) store 32-bit GBA addresses. Declare them as `u32` (not `void *` or `struct *`) and cast elements via `(T *)(uintptr_t)val`.
   - **No Thumb `.macro` or inline `asm` patches:** Replace `lsl`/`asr`/`mul`/`ldrb`/`strb` and `.macro` blocks with plain C89.
   - **C89 compliance:** `build.rs` compiles `DECOMP_M1_SOURCES` with `-std=gnu89` — declare loop variables at the top of blocks (`u32 i;`, not `for (u32 i = 0; ...)`).
   - **Symbol exports & arity:** Ensure `extern` declarations match the exact parameter count of the definition. If `gba_symbols.ld` expects the C name while callers use `asm("func_080...")`, add `__attribute__((alias(...)))` or match the convention used by existing `DECOMP_M1_SOURCES`.

3. **Wire it up and strip the shim:**
   - Add the `.c` path to `DECOMP_M1_SOURCES` in `build.rs`.
   - Replace the shim implementation in `native_shims/*_shims.c` with an `extern` declaration (or remove it if unused).

4. **Verify:**
   - Run `cargo test`.
   - `build.rs` automatically runs `run_static_porting_checks()` (catching extern arity mismatches, 64-bit pointer fields in structs, and unhandled inline `asm`).
   - All tests run with `ZOIDS_STRICT_CALLBACKS=1` (from `.cargo/config.toml`) and must pass with zero warnings.

