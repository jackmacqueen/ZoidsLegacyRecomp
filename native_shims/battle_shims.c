/*
 * Native C shims for Battle Stage Display, 3D Camera / Projected Zoid Sprites,
 * Battle Cutscene Mode (RunBattle 0xFF00..0xFF20), and Battle Event Commands
 * on 64-bit hosts (avoiding 32-bit EWRAM pointer-table stride & ARM stack asm).
 */
#include "gba_hardware.h"
#include <stdint.h>
#include <stdio.h>

typedef uint8_t u8;
typedef uint16_t u16;
typedef uint32_t u32;
typedef int8_t s8;
typedef int16_t s16;
typedef int32_t s32;

extern u8 gBattleSetup[];

extern u32 DivideUnsigned32(u32 a, u32 b) asm("func_080ECF00");
extern u32 ModuloUnsigned32(u32 a, u32 b) asm("func_080ECF78");
extern void BiosCpuFastSet(uintptr_t src, uintptr_t dst, u32 cnt) asm("func_080ECD28");
extern void StartTask(u8 task_slot, uintptr_t function) asm("func_08092D8C");
extern void StopTask(u8 task_slot) asm("func_08092E0C");
extern void PlayOrContinueSong(u8 song_id) asm("func_08092E74");
extern void PlaySong(s32 song_id) asm("func_08092E84");
extern void StopSong(u8 song_id) asm("func_08092EA0");
extern s32 IsSongPlayerStopped(s32 song_id) asm("func_08092EB0");
extern void YieldTaskForUpdates(u16 frames) asm("func_080ED17C");
extern s32 CallFunctionR0(uintptr_t fn_addr) asm("func_080ECD5C");
extern void CopyBytes(void *dst, const void *src, s32 len) asm("func_080ED038");
extern void StartScreenTransition(s32 kind, s32 duration) asm("func_08096308");
extern void RequestWindowRefresh(void) asm("func_080972C8");
extern void PrintWindowTextAt(uintptr_t text, u8 color, u8 win_id, u16 col, u16 row) asm("func_080981F0");
extern void PrintWindowText(uintptr_t text, u8 color, u8 win_id) asm("func_08098248");
extern void PrintWindowNumberAt(s32 val, s32 width, s32 color, s32 flags, s32 win_id, s32 col, s32 row) asm("func_0809844C");
extern void ClearWindow(u8 win_id) asm("func_080986B4");
extern void OpenWindow(s32 win_id, s32 x, s32 y, s32 w, s32 h, s32 flags) asm("func_08098514");
extern void CloseWindow(u8 win_id) asm("func_08098754");
extern void ResetMenuKeyRepeat(void) asm("func_08096F3C");
extern void SubtractRecoveryItemsFromInventory(u8 item_id, s32 qty) asm("func_080E5D98");
extern void HideBattleUnitSprites(u8 side, u8 unit) asm("func_080BB05C");
extern void ClearWindowTextList(u8 win_id) asm("func_08098834");
extern void AppendWindowTextItem(s32 win_id, uintptr_t text_addr) asm("func_080988C8");
extern void RunMenuScript(uintptr_t script_addr) asm("func_08098BB4");
extern u8 GetBattleEscapeChance(void) asm("func_080BB660");
extern void ResetAllBattleEffects(void) asm("func_080BE600");
extern void UpdateBattleRoundEffects(void) asm("func_080BF858");
extern void UpdateBattleUnitTurnEffects(u8 side, u8 slot) asm("func_080BF984");
extern void BuildBattleTurnOrder(s32 mode) asm("func_080C030C");
extern void ChooseRandomBattleAction(void) asm("func_080CA1A0");
extern void RecalculateBattleUnitStats(u8 side, u8 slot) asm("func_080E8B08");
extern void ApplyBattlePassiveEquipmentEffects(u8 side, u8 slot) asm("func_080E90AC");
extern void InitializeEnemyBattleUnitsFromEncounter(u8 group, u8 formation) asm("func_080E94A0");
extern s32 IsBattleUnitActive(u32 side, u32 slot) asm("func_080E9D88");
extern s32 AddPlayerMoney(s32 amount) asm("func_080E5E64");
extern void InitializePerspectiveScanlineBuffers(s32 scanline_buffers, u8 use_hblank) asm("func_08093AE8");
extern void StopPerspectiveScanlineCallback(void) asm("func_08093B54");
extern u8 UpdatePerspectiveScanlineBuffers(void) asm("func_08093B7C");
extern void ClearSpritePools(void) asm("func_08094330");
extern u32 CreateSprite(u32 frames, u32 anims, u16 anim_id, s32 x, s32 y,
                        u16 tile_offset, u16 palette_bank, s32 flags, s32 param) asm("func_08094484");
extern void DisableDisplayWindows(void) asm("func_0809534C");
extern void ConfigureDisplayWindows(s32 w0, s32 w1, s32 w2, s32 w3,
                                    s32 w4, s32 w5, s32 in_layers, s32 out_layers) asm("func_0809538C");
extern s32 IsScreenTransitionComplete(void) asm("func_0809669C");
extern void InitializeWindowGraphics(s32 bg_idx, s32 char_block, s32 text_tile_off, s32 text_tile_cnt,
                                     s32 frame_tile_off, s32 screen_block, s32 frame_pal, s32 text_pal,
                                     s32 cursor_tile_off, s32 cursor_pal) asm("func_08096FBC");
extern void LoadZoidIconGraphics(u8 zoid_id, u8 palette_variant, int tile_offset, int palette_bank) asm("func_0809A4CC");
extern void LoadBattleTerrainAndSkyGraphics(s32 terrain_id, s32 terrain_char_block, s32 terrain_screen_block,
                                            s32 sky_char_block, s32 sky_screen_block) asm("func_0809A848");
extern void SeekEventCommand(s32 script_slot, s32 opcode, s32 arg) asm("func_080A016C");
extern void UpdateCameraRotationMatrix(void) asm("func_080BB764");

#define BATTLE_UNIT_SPRITES_ADDR      0x02032E8Cu
#define BATTLE_UNIT_GAUGES_ADDR       0x02032EBCu
#define BATTLE_UNIT_MOTION_ADDR       0x02032EECu
#define BATTLE_CAMERA_MODE_ADDR       0x02032EF9u
#define BATTLE_CAMERA_TARGET_ADDR     0x02032EFCu
#define BATTLE_CAMERA_SIDE_ADDR       0x02032F60u
#define BATTLE_CAMERA_UNIT_ADDR       0x02032F61u
#define BATTLE_CAMERA_DONE_ADDR       0x02032F62u
#define PERSPECTIVE_CAMERA_ADDR       0x030033C4u
#define BATTLE_WORLD_POSITIONS_ADDR   0x087A2790u
#define EVENT_ZOID_BASE_RECORDS_ADDR  0x087AFCC4u
#define ZOID_SIZE_DOUBLE_ICON         4u

struct BattleCameraPose {
    s32 world_x;
    s32 world_z;
    s32 depth_offset;
    u16 pitch;
    u16 yaw;
    u16 roll;
    u16 pad06;
};

static inline const s32 *battle_world_pos(u32 index) {
    return (const s32 *)GBA_PTR(BATTLE_WORLD_POSITIONS_ADDR + index * 12u);
}

void CreateBattleUnitSprites(void) asm("func_080BAC54");
void CreateBattleUnitSprites(void) {
    u32 *unit_slots = (u32 *)GBA_PTR(BATTLE_UNIT_SPRITES_ADDR);
    u32 *gauge_slots = (u32 *)GBA_PTR(BATTLE_UNIT_GAUGES_ADDR);
    u8 *motion_states = (u8 *)GBA_PTR(BATTLE_UNIT_MOTION_ADDR);

    for (u8 side = 0; side <= 1; side++) {
        for (u8 unit = 0; unit <= 5; unit++) {
            u32 index = (u32)side * 6u + (u32)unit;
            u32 gauge = CreateSprite(0x08106F50u, 0x08106F5Cu, 0, 0, 0,
                                     (u16)(index << 3), 14, 0x20048, 0);
            s32 unit_flags;
            if (side == 0) {
                unit_flags = ((s32)(3u - ModuloUnsigned32(unit, 3u)) << 6) | 0x20308;
            } else {
                unit_flags = ((s32)(ModuloUnsigned32(unit, 3u) << 6) + 0x40) | 0x28308;
            }
            u32 unit_spr = CreateSprite(0x0821024Cu, 0x08210258u, 0, 0, 0,
                                        (u16)(index << 6), (u16)index, unit_flags, 0);
            gauge_slots[index] = gauge;
            unit_slots[index] = unit_spr;
            if (gauge != 0u) {
                *(u32 *)GBA_PTR(gauge + 40u) = unit_spr;
            }
            motion_states[index] = 0u;
        }
    }
}

void ConfigureBattleUnitSprites(u8 zoid_id, u8 palette_variant, u8 size_class,
                                u8 side, u8 unit, s32 x_offset, s32 z_offset) asm("func_080BAF2C");
void ConfigureBattleUnitSprites(u8 zoid_id, u8 palette_variant, u8 size_class,
                                u8 side, u8 unit, s32 x_offset, s32 z_offset) {
    u32 index = (u32)side * 6u + (u32)unit;
    u32 *unit_slots = (u32 *)GBA_PTR(BATTLE_UNIT_SPRITES_ADDR);
    u32 *gauge_slots = (u32 *)GBA_PTR(BATTLE_UNIT_GAUGES_ADDR);
    u8 *motion_states = (u8 *)GBA_PTR(BATTLE_UNIT_MOTION_ADDR);

    u32 unit_spr = unit_slots[index];
    if (unit_spr == 0u) {
        return;
    }

    u16 tile_offset = *(u16 *)GBA_PTR(unit_spr + 14u);
    u8 palette_bank = *(u8 *)GBA_PTR(unit_spr + 16u);
    LoadZoidIconGraphics(zoid_id, palette_variant, tile_offset, palette_bank);

    if (size_class == ZOID_SIZE_DOUBLE_ICON) {
        *(u32 *)GBA_PTR(unit_spr + 36u) = 0x080BAE19u;
        *(u32 *)GBA_PTR(unit_spr + 0u) |= 0x00080000u;
    } else {
        *(u32 *)GBA_PTR(unit_spr + 36u) = 0x080BADD5u;
        *(u32 *)GBA_PTR(unit_spr + 0u) &= ~0x00080000u;
    }
    *(u32 *)GBA_PTR(unit_spr + 0u) &= ~0x00020000u;

    u32 gauge_spr = gauge_slots[index];
    if (gauge_spr != 0u) {
        *(u32 *)GBA_PTR(gauge_spr + 36u) = (side == 0) ? 0x080BAEEDu : 0x080BAEADu;
        *(u32 *)GBA_PTR(gauge_spr + 0u) &= ~0x00020000u;
        *(s32 *)GBA_PTR(gauge_spr + 44u) = 0x20000;
    }

    const s32 *wp = battle_world_pos(index);
    *(s32 *)GBA_PTR(unit_spr + 40u) = wp[0] + x_offset;
    *(s32 *)GBA_PTR(unit_spr + 44u) = wp[1];
    *(s32 *)GBA_PTR(unit_spr + 48u) = wp[2] + z_offset;
    motion_states[index] = 0u;
}

void UpdateBattleUnitSpriteMotion(void) asm("func_080BB0B0");
void UpdateBattleUnitSpriteMotion(void) {
    u32 *unit_slots = (u32 *)GBA_PTR(BATTLE_UNIT_SPRITES_ADDR);
    u8 *motion_states = (u8 *)GBA_PTR(BATTLE_UNIT_MOTION_ADDR);

    for (u8 side = 0; side <= 1; side++) {
        for (u8 unit = 0; unit <= 5; unit++) {
            u32 index = (u32)side * 6u + (u32)unit;
            u8 state = motion_states[index];
            if (state == 0u) {
                continue;
            }
            u32 spr = unit_slots[index];
            if (spr == 0u) {
                continue;
            }
            const s32 *wp = battle_world_pos(index);
            s32 *wx = (s32 *)GBA_PTR(spr + 40u);
            s32 *wz = (s32 *)GBA_PTR(spr + 48u);

            if (state == 1u) {
                if (wp[0] > *wx) *wx += 0x1000;
                else if (wp[0] < *wx) *wx -= 0x1000;

                if (wp[2] > *wz) *wz += 0xA00;
                else if (wp[2] < *wz) *wz -= 0xA00;

                if (*wx == wp[0] && *wz == wp[2]) {
                    motion_states[index] = 0u;
                }
            } else if (state == 2u) {
                if (side == 0) {
                    *wx += 0x1000;
                    if (*wx == wp[0] + 0x10000) {
                        motion_states[index] = 0u;
                    }
                } else {
                    *wx -= 0x1000;
                    if (*wx == wp[0] - 0x10000) {
                        motion_states[index] = 0u;
                    }
                }
            }
        }
    }
}

void StartBattleCameraTransition(u8 camera_mode, u8 side_id, u8 unit_id, u8 immediate) asm("func_080BB224");
void StartBattleCameraTransition(u8 camera_mode, u8 side_id, u8 unit_id, u8 immediate) {
    *(u8 *)GBA_PTR(BATTLE_CAMERA_MODE_ADDR) = camera_mode;
    *(u8 *)GBA_PTR(BATTLE_CAMERA_SIDE_ADDR) = side_id;
    *(u8 *)GBA_PTR(BATTLE_CAMERA_UNIT_ADDR) = unit_id;

    struct BattleCameraPose *target = (struct BattleCameraPose *)GBA_PTR(BATTLE_CAMERA_TARGET_ADDR);
    switch (camera_mode) {
    case 1: /* BATTLE_CAMERA_INTRO_OFFSET */
        target->world_x = -0xD000;
        target->world_z = 0x20000;
        target->depth_offset = 0x8000;
        target->pitch = 4;
        target->yaw = 0;
        target->roll = 0;
        break;
    case 8: /* BATTLE_CAMERA_INTRO_CENTERED */
        target->world_x = 0;
        target->world_z = 0x20000;
        target->depth_offset = 0x8000;
        target->pitch = 4;
        target->yaw = 0;
        target->roll = 0;
        break;
    case 2:
        target->world_x = (side_id == 0) ? 0xD000 : -0xD000;
        target->world_z = 0;
        target->depth_offset = 0x8000;
        target->pitch = 0x20;
        target->yaw = 0;
        target->roll = 0;
        break;
    case 3:
        target->world_x = (side_id == 0) ? 0xB000 : -0xF000;
        target->world_z = 0;
        target->depth_offset = 0x8000;
        target->pitch = 0x20;
        target->yaw = 0;
        target->roll = 0;
        break;
    case 4:
        target->world_x = (side_id == 0) ? 0xC000 : -0x10000;
        target->world_z = 0;
        target->depth_offset = 0x8000;
        target->pitch = 0x20;
        target->yaw = 0;
        target->roll = 0;
        break;
    case 5: { /* BATTLE_CAMERA_FOCUS_UNIT */
        const s32 *wp = battle_world_pos((u32)side_id * 6u + (u32)unit_id);
        target->world_x = wp[0];
        target->world_z = wp[2];
        target->depth_offset = 0x8000;
        target->pitch = 0x20;
        target->yaw = 0;
        target->roll = 0;
        break;
    }
    case 0: /* BATTLE_CAMERA_CENTERED */
    case 6: /* BATTLE_CAMERA_CENTERED_ALTERNATE */
        target->world_x = 0;
        target->world_z = 0;
        target->depth_offset = 0x8000;
        target->pitch = 0x20;
        target->yaw = 0;
        target->roll = 0;
        break;
    case 7: /* BATTLE_CAMERA_KEEP_TARGET */
        break;
    case 9: { /* BATTLE_CAMERA_FOCUS_UNIT_CLOSE */
        const s32 *wp = battle_world_pos((u32)side_id * 6u + (u32)unit_id);
        target->world_x = wp[0];
        target->world_z = wp[2];
        target->depth_offset = 0x4000;
        target->pitch = 0x20;
        target->yaw = 0;
        target->roll = 0;
        break;
    }
    default:
        break;
    }

    if (immediate == 1u) {
        struct BattleCameraPose *cam = (struct BattleCameraPose *)GBA_PTR(PERSPECTIVE_CAMERA_ADDR);
        cam->world_x = target->world_x;
        cam->world_z = target->world_z;
        cam->depth_offset = target->depth_offset;
        cam->pitch = target->pitch;
        cam->yaw = target->yaw;
        cam->roll = target->roll;
    }
    *(u8 *)GBA_PTR(BATTLE_CAMERA_DONE_ADDR) = 0u;
}

void InitializeBattleFieldDisplay(void) asm("func_080BB940");
void InitializeBattleFieldDisplay(void) {
    *(s16 *)GBA_PTR(0x0300004Cu) = 0x1741;
    *(s16 *)GBA_PTR(0x04000008u) = 0x87;
    *(s16 *)GBA_PTR(0x0400000Cu) = 0x218B;
    ClearSpritePools();
    CreateBattleUnitSprites();
    InitializeWindowGraphics(1, 2, 0x80, 0x340, 0x3C0, 2, 0xE, 0, 0x3E6, 0xF);
    *(volatile u8 *)GBA_PTR(0x02030666u) = 0u; /* window 1 reset; force EventShowText to reopen it */
    LoadBattleTerrainAndSkyGraphics(gBattleSetup[1], 2, 1, 1, 0);
    ConfigureDisplayWindows(1, 0, 0, 0, 0, 0, 0x3B, 0x3E);
    BiosCpuFastSet(0x08277CE4u, 0x050003C0u, 8);
    /* ResetBattleUnitPopupSlots */
    for (u32 i = 0; i < 6; i++) {
        *(s32 *)GBA_PTR(0x02033E18u + i * 4u) = 0;
    }
    *(s8 *)GBA_PTR(0x03000075u) = 2;
    *(s8 *)GBA_PTR(0x0300603Du) = 2;
    StartTask(7, 0x080BB8EDu);
}

struct EventBattleUnitSpritePosCmd {
    u8 opcode;
    u8 model_id;
    u8 palette_variant;
    u8 sprite_index;
    u8 world_x_low;
    u8 world_x_high;
    u8 world_z_low;
    u8 world_z_high;
    u8 flip_x;
} __attribute__((packed));

s32 EventCreateBattleUnitSpriteAtPosition(s32 script_slot, struct EventBattleUnitSpritePosCmd **script_cursor) asm("func_080A26A4");
s32 EventCreateBattleUnitSpriteAtPosition(s32 script_slot, struct EventBattleUnitSpritePosCmd **script_cursor) {
    u8 slot = (u8)script_slot;
    const struct EventBattleUnitSpritePosCmd *cmd = *script_cursor;

    u8 sprite_index = cmd->sprite_index;
    u8 side = (u8)DivideUnsigned32(sprite_index, 6u);
    u8 unit_slot = (u8)ModuloUnsigned32(sprite_index, 6u);

    LoadZoidIconGraphics(cmd->model_id, cmd->palette_variant, (s32)sprite_index << 6, sprite_index);

    u8 size_class = *(const u8 *)GBA_PTR(EVENT_ZOID_BASE_RECORDS_ADDR + (u32)cmd->model_id * 56u + 2u);
    s32 flags = (3 - (s32)ModuloUnsigned32(unit_slot, 3u)) << 6;
    u32 callback;
    if (size_class == ZOID_SIZE_DOUBLE_ICON) {
        flags |= 0x00080308;
        callback = 0x080BAE19u;
    } else {
        flags |= 0x00000308;
        callback = 0x080BADD5u;
    }
    if (cmd->flip_x != 0) {
        flags |= 0x8000; /* BATTLE_SPRITE_FLIP_X */
    }

    u32 unit_sprite = CreateSprite(0x0821024Cu, 0x08210258u, 0, 0, 0,
                                   (u16)((u32)sprite_index << 6), sprite_index, flags, (s32)callback);

    u32 *unit_slots = (u32 *)GBA_PTR(BATTLE_UNIT_SPRITES_ADDR);
    u32 slot_idx = (u32)side * 6u + (u32)unit_slot;
    unit_slots[slot_idx] = unit_sprite;

    if (unit_sprite != 0u) {
        s32 coord_x = ((s32)cmd->world_x_high << 8) + (s32)cmd->world_x_low;
        if (cmd->world_x_high & 0x80u) {
            coord_x -= 0x10000;
        }
        s32 coord_z = ((s32)cmd->world_z_high << 8) + (s32)cmd->world_z_low;
        if (cmd->world_z_high & 0x80u) {
            coord_z -= 0x10000;
        }
        *(s32 *)GBA_PTR(unit_sprite + 40u) = coord_x << 8;
        *(s32 *)GBA_PTR(unit_sprite + 44u) = 0;
        *(s32 *)GBA_PTR(unit_sprite + 48u) = coord_z << 8;
    }

    ((u8 *)GBA_PTR(BATTLE_UNIT_MOTION_ADDR))[slot_idx] = 0u;

    u8 *unit_rec = (u8 *)GBA_PTR(0x02034B4Cu + (u32)side * 0x1380u + (u32)unit_slot * 0x270u);
    unit_rec[0] = cmd->model_id;
    unit_rec[1] = cmd->palette_variant;
    *(u16 *)(unit_rec + 4) = 0u;

    SeekEventCommand(slot, -1, 0);
    return 0;
}

void UpdateBattleUnitGaugeGraphics(void) asm("func_080BAB3C");
void UpdateBattleUnitGaugeGraphics(void) {}

void ApplyBattleEquipmentEffects(void *cmds, s32 side, s32 slot, s32 target_side, s32 target_slot) asm("func_080BEE04");
void ApplyBattleEquipmentEffects(void *cmds, s32 side, s32 slot, s32 target_side, s32 target_slot) {
    (void)cmds; (void)side; (void)slot; (void)target_side; (void)target_slot;
}

s16 CalculateBattleHitRate(u32 eq_stats_addr, u32 atk_side, u32 atk_slot, u32 def_side, u32 def_slot, u32 p5, u32 p6) asm("func_080E7C18");
s16 CalculateBattleHitRate(u32 eq_stats_addr, u32 atk_side, u32 atk_slot, u32 def_side, u32 def_slot, u32 p5, u32 p6) {
    (void)p5; (void)p6;
    if (eq_stats_addr == 0u) return 90;
    const u8 *eq = (const u8 *)GBA_PTR(eq_stats_addr);
    s32 base_acc = *(const s16 *)(eq + 0x0Cu);
    const u8 *def = (const u8 *)GBA_PTR(0x02034B4Cu + def_side * 0x1380u + def_slot * 0x270u);
    (void)atk_side; (void)atk_slot;
    s32 eva = *(const s16 *)(def + 0x10u);
    s32 rate = base_acc - eva / 4;
    if (rate < 10) rate = 10;
    if (rate > 100) rate = 100;
    return (s16)rate;
}

s16 CalculateBattleDamage(u32 eq_stats_addr, u32 atk_side, u32 atk_slot, u32 def_side, u32 def_slot, u32 p5, u32 p6) asm("func_080E813C");
s16 CalculateBattleDamage(u32 eq_stats_addr, u32 atk_side, u32 atk_slot, u32 def_side, u32 def_slot, u32 p5, u32 p6) {
    (void)atk_side; (void)atk_slot; (void)p5; (void)p6;
    if (eq_stats_addr == 0u) return 20;
    const u8 *eq = (const u8 *)GBA_PTR(eq_stats_addr);
    s32 power = *(const s16 *)(eq + 0x0Au);
    const u8 *def = (const u8 *)GBA_PTR(0x02034B4Cu + def_side * 0x1380u + def_slot * 0x270u);
    s32 def_val = *(const u16 *)(def + 0x46u);
    s32 dmg = power - def_val / 4;
    if (dmg < 10) dmg = 10;
    return (s16)dmg;
}

void InitializePlayerBattleUnits(void) asm("func_080E9128");
void InitializePlayerBattleUnits(void) {
    const u8 *team_slots = (const u8 *)GBA_PTR(0x020218E4u + 0x690Cu);
    u8 *battle_units = (u8 *)GBA_PTR(0x02034B4Cu);
    for (u8 slot = 0; slot < 6u; slot++) {
        u8 *bu = battle_units + (u32)slot * 0x270u;
        for (u32 i = 0; i < 0x270u; i++) bu[i] = 0u;
        u8 z_slot = team_slots[slot];
        if (z_slot == 0u) continue;
        const u8 *pz = (const u8 *)GBA_PTR(0x020218E8u + (u32)z_slot * 0x70u);
        if (*(const u16 *)(pz + 4u) & 8u) continue; /* destroyed */
        bu[0] = pz[0]; /* zoid_id */
        bu[1] = pz[1]; /* palette_variant */
        bu[2] = pz[2]; /* pilot_slot */
        *(u16 *)(bu + 4u) = 1u; /* active */
        *(u16 *)(bu + 6u) = *(const u16 *)(pz + 6u); /* hp */
        *(u16 *)(bu + 0x3Au) = *(const u16 *)(pz + 0x3Au); /* max_hp */
        *(u16 *)(bu + 0x3Eu) = *(const u16 *)(pz + 0x3Eu); /* max_ep */
        *(u16 *)(bu + 8u) = *(const u16 *)(pz + 0x3Eu); /* ep = max_ep */
        *(s16 *)(bu + 0x12u) = (s16)pz[0x39u]; /* level */
        CopyBytes(bu + 0x50u, pz + 0x50u, 32); /* 8 equipment slots */
        u8 p_slot = pz[2];
        if (p_slot != 0u) {
            const u8 *pp = (const u8 *)GBA_PTR(0x02027378u + ((u32)p_slot << 6));
            CopyBytes(bu + 0x70u, pp, 0x40); /* full 64-byte pilot record */
        }
        ApplyBattlePassiveEquipmentEffects(0u, slot);
        RecalculateBattleUnitStats(0u, slot);
    }
}

void BuildBattleActionCandidates(void) asm("func_080CA238");
void BuildBattleActionCandidates(void) {
    u8 *cand = (u8 *)GBA_PTR(0x0203EF80u); /* candidate buffer */
    for (u32 i = 0; i < 0x30u; i++) cand[i] = 0u;
    *(volatile u8 *)GBA_PTR(0x0203EFA8u) = 0u;
    u32 side = *(volatile u8 *)GBA_PTR(0x02034B4Cu + 0x27ACu);
    u32 slot = *(volatile u8 *)GBA_PTR(0x02034B4Cu + 0x27ADu);
    const u8 *unit = (const u8 *)GBA_PTR(0x02034B4Cu + side * 0x1380u + slot * 0x270u);
    u16 cur_ep = *(const u16 *)(unit + 8u);
    u8 count = 0;
    for (u8 s = 0; s < 4u; s++) {
        u16 eq_id = *(const u16 *)(unit + 0x52u + (u32)s * 4u);
        if (eq_id == 0u) continue;
        const u8 *eq = (const u8 *)GBA_PTR(0x087B2524u + (u32)eq_id * 0x18u);
        u16 ep_cost = *(const u16 *)(eq + 0x10u);
        if (cur_ep >= ep_cost && count < 4u) {
            cand[count] = s;
            *(u8 *)GBA_PTR(0x0203EFA9u + count) = 1u; /* 1 target choice */
            count++;
        }
    }
    *(volatile u8 *)GBA_PTR(0x0203EFA8u) = count;
}

static u8 battle_has_active_side(u32 side) {
    for (u32 s = 0; s < 6u; s++) {
        if (IsBattleUnitActive(side, s)) return 1u;
    }
    return 0u;
}

static s32 battle_pick_first_active(u32 side) {
    for (s32 s = 0; s < 6; s++) {
        if (IsBattleUnitActive(side, (u32)s)) return s;
    }
    return -1;
}

static void battle_draw_hud(u8 cur_slot) {
    const u8 *pu = (const u8 *)GBA_PTR(0x02034B4Cu + (u32)cur_slot * 0x270u);
    ClearWindow(0);
    uintptr_t zname = *(const u32 *)GBA_PTR(0x087EDD54u + (u32)pu[0] * 4u);
    PrintWindowTextAt(zname, 2, 0, 0, 0);
    PrintWindowTextAt((uintptr_t)"HP", 0, 0, 0, 2);
    PrintWindowNumberAt(*(const u16 *)(pu + 6u), 4, 0, 2, 0, 3, 2);
    PrintWindowTextAt((uintptr_t)"/", 0, 0, 7, 2);
    PrintWindowNumberAt(*(const u16 *)(pu + 0x3Au), 4, 0, 2, 0, 8, 2);
    PrintWindowTextAt((uintptr_t)"EP", 0, 0, 0, 4);
    PrintWindowNumberAt(*(const u16 *)(pu + 8u), 4, 0, 2, 0, 3, 4);
    PrintWindowTextAt((uintptr_t)"/", 0, 0, 7, 4);
    PrintWindowNumberAt(*(const u16 *)(pu + 0x3Eu), 4, 0, 2, 0, 8, 4);
    RequestWindowRefresh();
}

static void battle_show_msg(const char *msg, u16 frames) {
    ClearWindow(0);
    PrintWindowTextAt((uintptr_t)msg, 0, 0, 0, 0);
    RequestWindowRefresh();
    for (u16 i = 0; i < frames; i++) {
        UpdatePerspectiveScanlineBuffers();
        UpdateCameraRotationMatrix();
        YieldTaskForUpdates(1);
    }
}

static void battle_apply_attack(u32 atk_side, u32 atk_slot, u32 def_side, u32 def_slot, u8 eq_slot) {
    u8 *atk = (u8 *)GBA_PTR(0x02034B4Cu + atk_side * 0x1380u + atk_slot * 0x270u);
    u8 *def = (u8 *)GBA_PTR(0x02034B4Cu + def_side * 0x1380u + def_slot * 0x270u);
    u16 eq_id = *(u16 *)(atk + 0x52u + (u32)eq_slot * 4u);
    u16 power = 50u;
    u16 ep_cost = 0u;
    if (eq_id != 0u) {
        const u8 *eq = (const u8 *)GBA_PTR(0x087B2524u + (u32)eq_id * 0x18u);
        power = *(const u16 *)(eq + 0x0Au);
        ep_cost = *(const u16 *)(eq + 0x10u);
    }
    u16 *atk_ep = (u16 *)(atk + 8u);
    *atk_ep = (*atk_ep >= ep_cost) ? (u16)(*atk_ep - ep_cost) : 0u;
    u16 def_val = *(u16 *)(def + 0x46u);
    s32 dmg = (s32)power - (s32)(def_val / 4u);
    if (dmg < 10) dmg = 10;
    u16 *def_hp = (u16 *)(def + 6u);
    if ((s32)*def_hp <= dmg) {
        *def_hp = 0u;
        *(u16 *)(def + 4u) &= ~1u;
        *(u16 *)(def + 4u) |= 8u; /* destroyed */
        HideBattleUnitSprites((u8)def_side, (u8)def_slot);
    } else {
        *def_hp = (u16)(*def_hp - (u16)dmg);
    }
    PlaySong(0x57);
}

static s32 battle_pick_menu_idx(const char *const *labels, u8 count, u8 initial) {
    u8 cur = (initial < count) ? initial : 0u;
    OpenWindow(1, 0, 4, 12, (s32)count * 2 + 2, 0);
    ResetMenuKeyRepeat();
    for (;;) {
        ClearWindow(1);
        for (u8 i = 0; i < count; i++) {
            PrintWindowTextAt((uintptr_t)(i == cur ? ">" : " "), 2, 1, 0, (u16)(i * 2));
            PrintWindowTextAt((uintptr_t)labels[i], 0, 1, 2, (u16)(i * 2));
        }
        RequestWindowRefresh();
        for (;;) {
            UpdatePerspectiveScanlineBuffers();
            UpdateCameraRotationMatrix();
            YieldTaskForUpdates(1);
            u16 pressed = *(volatile u16 *)GBA_PTR(0x0300000Eu);
            if (pressed & 0x40u) { /* UP */
                cur = (cur == 0u) ? (u8)(count - 1u) : (u8)(cur - 1u);
                PlaySong(0x40);
                break;
            }
            if (pressed & 0x80u) { /* DOWN */
                cur = (cur + 1u >= count) ? 0u : (u8)(cur + 1u);
                PlaySong(0x40);
                break;
            }
            if (pressed & 1u) { /* A */
                PlaySong(0x41);
                CloseWindow(1);
                RequestWindowRefresh();
                return (s32)cur;
            }
            if (pressed & 2u) { /* B */
                CloseWindow(1);
                RequestWindowRefresh();
                return -1;
            }
        }
    }
}

static s32 battle_choose_weapon(const u8 *pu) {
    u8 slots[4];
    u8 count = 0u;
    u16 cur_ep = *(const u16 *)(pu + 8u);
    for (u8 s = 0; s < 4u; s++) {
        u16 eq_id = *(const u16 *)(pu + 0x52u + (u32)s * 4u);
        if (eq_id != 0u) {
            slots[count++] = s;
        }
    }
    if (count == 0u) return 0; /* unarmed basic strike */

    u8 cur = 0u;
    OpenWindow(1, 0, 4, 18, (s32)count * 2 + 2, 0);
    for (;;) {
        ClearWindow(1);
        for (u8 i = 0; i < count; i++) {
            u16 eq_id = *(const u16 *)(pu + 0x52u + (u32)slots[i] * 4u);
            uintptr_t name = *(const u32 *)GBA_PTR(0x087EE170u + (u32)eq_id * 4u);
            const u8 *eq = (const u8 *)GBA_PTR(0x087B2524u + (u32)eq_id * 0x18u);
            u16 ep_cost = *(const u16 *)(eq + 0x10u);
            u8 color = (cur_ep >= ep_cost) ? 0u : 1u;
            PrintWindowTextAt((uintptr_t)(i == cur ? ">" : " "), 2, 1, 0, (u16)(i * 2));
            PrintWindowTextAt(name, color, 1, 2, (u16)(i * 2));
        }
        RequestWindowRefresh();
        for (;;) {
            UpdatePerspectiveScanlineBuffers();
            UpdateCameraRotationMatrix();
            YieldTaskForUpdates(1);
            u16 pressed = *(volatile u16 *)GBA_PTR(0x0300000Eu);
            if (pressed & 0x40u) {
                cur = (cur == 0u) ? (u8)(count - 1u) : (u8)(cur - 1u);
                PlaySong(0x40);
                break;
            }
            if (pressed & 0x80u) {
                cur = (cur + 1u >= count) ? 0u : (u8)(cur + 1u);
                PlaySong(0x40);
                break;
            }
            if (pressed & 1u) {
                u16 eq_id = *(const u16 *)(pu + 0x52u + (u32)slots[cur] * 4u);
                const u8 *eq = (const u8 *)GBA_PTR(0x087B2524u + (u32)eq_id * 0x18u);
                if (cur_ep >= *(const u16 *)(eq + 0x10u)) {
                    PlaySong(0x41);
                    CloseWindow(1);
                    RequestWindowRefresh();
                    return (s32)slots[cur];
                }
                PlaySong(0x58);
            }
            if (pressed & 2u) {
                PlaySong(0x42);
                CloseWindow(1);
                RequestWindowRefresh();
                return -1;
            }
        }
    }
}

static s32 battle_choose_target(void) {
    u8 targets[6];
    u8 count = 0u;
    for (u8 s = 0; s < 6u; s++) {
        if (IsBattleUnitActive(1u, s)) {
            targets[count++] = s;
        }
    }
    if (count == 0u) return -1;
    u8 cur = 0u;
    for (;;) {
        const u8 *eu = (const u8 *)GBA_PTR(0x02034B4Cu + 0x1380u + (u32)targets[cur] * 0x270u);
        StartBattleCameraTransition(5, 1, targets[cur], 0);
        ClearWindow(0);
        uintptr_t ename = *(const u32 *)GBA_PTR(0x087EDD54u + (u32)eu[0] * 4u);
        PrintWindowTextAt(ename, 2, 0, 0, 0);
        PrintWindowTextAt((uintptr_t)"HP", 0, 0, 0, 2);
        PrintWindowNumberAt(*(const u16 *)(eu + 6u), 4, 0, 2, 0, 3, 2);
        RequestWindowRefresh();
        for (;;) {
            UpdatePerspectiveScanlineBuffers();
            UpdateCameraRotationMatrix();
            YieldTaskForUpdates(1);
            u16 pressed = *(volatile u16 *)GBA_PTR(0x0300000Eu);
            if (pressed & 0x60u) { /* UP/LEFT */
                cur = (cur == 0u) ? (u8)(count - 1u) : (u8)(cur - 1u);
                PlaySong(0x40);
                break;
            }
            if (pressed & 0x90u) { /* DOWN/RIGHT */
                cur = (cur + 1u >= count) ? 0u : (u8)(cur + 1u);
                PlaySong(0x40);
                break;
            }
            if (pressed & 1u) {
                PlaySong(0x41);
                StartBattleCameraTransition(0, 0, 0, 0);
                return (s32)targets[cur];
            }
            if (pressed & 2u) {
                PlaySong(0x42);
                StartBattleCameraTransition(0, 0, 0, 0);
                return -1;
            }
        }
    }
}

static s32 battle_use_item_menu(u8 *pu) {
    u8 items[16];
    u8 count = 0u;
    const u8 *inv = (const u8 *)GBA_PTR(0x020217F4u);
    for (u8 id = 1; id < 20u && count < 16u; id++) {
        if (inv[id] > 0u) items[count++] = id;
    }
    if (count == 0u) {
        battle_show_msg("No items!", 24);
        return 0;
    }
    u8 cur = 0u;
    u8 show_n = (count > 5u) ? 5u : count;
    OpenWindow(1, 0, 4, 16, (s32)show_n * 2 + 2, 0);
    for (;;) {
        ClearWindow(1);
        u8 top = (cur >= show_n) ? (u8)(cur - show_n + 1u) : 0u;
        for (u8 i = 0; i < show_n; i++) {
            u8 idx = (u8)(top + i);
            uintptr_t iname = *(const u32 *)GBA_PTR(0x087EEE10u + (u32)items[idx] * 4u);
            PrintWindowTextAt((uintptr_t)(idx == cur ? ">" : " "), 2, 1, 0, (u16)(i * 2));
            PrintWindowTextAt(iname, 0, 1, 2, (u16)(i * 2));
        }
        RequestWindowRefresh();
        for (;;) {
            UpdatePerspectiveScanlineBuffers();
            UpdateCameraRotationMatrix();
            YieldTaskForUpdates(1);
            u16 pressed = *(volatile u16 *)GBA_PTR(0x0300000Eu);
            if (pressed & 0x40u) {
                cur = (cur == 0u) ? (u8)(count - 1u) : (u8)(cur - 1u);
                PlaySong(0x40);
                break;
            }
            if (pressed & 0x80u) {
                cur = (cur + 1u >= count) ? 0u : (u8)(cur + 1u);
                PlaySong(0x40);
                break;
            }
            if (pressed & 1u) {
                u8 item_id = items[cur];
                u16 *hp = (u16 *)(pu + 6u);
                u16 max_hp = *(const u16 *)(pu + 0x3Au);
                u16 heal = (item_id >= 4u) ? max_hp : (u16)(item_id * 100u);
                *hp = (*hp + heal > max_hp) ? max_hp : (u16)(*hp + heal);
                SubtractRecoveryItemsFromInventory(item_id, 1);
                PlaySong(0x57);
                CloseWindow(1);
                RequestWindowRefresh();
                battle_show_msg("Repaired HP!", 24);
                return 1;
            }
            if (pressed & 2u) {
                PlaySong(0x42);
                CloseWindow(1);
                RequestWindowRefresh();
                return 0;
            }
        }
    }
}

void RunBattle(void) asm("func_080BBA04");
void RunBattle(void) {
    volatile u32 *game_mode = (volatile u32 *)GBA_PTR(0x02021690u);
    volatile u32 *battle_phase = (volatile u32 *)GBA_PTR(0x02030558u);
    u8 turn_cursor = 0u;
    u8 cur_player_slot = 0u;

    while (*game_mode == 9u) {
        u32 phase = *battle_phase;
        if (phase == 0xFF00u) {
            InitializeBattleFieldDisplay();
            fprintf(stderr, "[RunBattle] init grp=%u frm=%u setup0=%u setup5=0x%02X active_p=%u active_e=%u\n",
                    gBattleSetup[3], gBattleSetup[4], *(volatile u8 *)GBA_PTR(0x0203055Cu),
                    gBattleSetup[5], battle_has_active_side(0u), battle_has_active_side(1u));
            *(s32 *)GBA_PTR(PERSPECTIVE_CAMERA_ADDR + 0x18u) = 0x78;
            *(s32 *)GBA_PTR(PERSPECTIVE_CAMERA_ADDR + 0x1Cu) = 0x58;
            *(s32 *)GBA_PTR(PERSPECTIVE_CAMERA_ADDR + 0x20u) = 0x80;
            *(s32 *)GBA_PTR(PERSPECTIVE_CAMERA_ADDR + 0x60u) = 0x20000;
            StartBattleCameraTransition(0, 0, 0, 1);
            InitializePerspectiveScanlineBuffers(0x0202F094, 1);
            *(volatile u8 *)GBA_PTR(0x03000074u) |= 1u;
            *battle_phase = 0xFF20u;
        } else if (phase == 0xFF10u) {
            InitializeBattleFieldDisplay();
            fprintf(stderr, "[RunBattle] init grp=%u frm=%u setup0=%u setup5=0x%02X active_p=%u active_e=%u\n",
                    gBattleSetup[3], gBattleSetup[4], *(volatile u8 *)GBA_PTR(0x0203055Cu),
                    gBattleSetup[5], battle_has_active_side(0u), battle_has_active_side(1u));
            InitializePerspectiveScanlineBuffers(0x0202F094, 1);
            *(volatile u8 *)GBA_PTR(0x03000074u) |= 1u;
            *battle_phase = 0xFF20u;
        } else if (phase == 0xFF20u) {
            if (*(volatile u8 *)GBA_PTR(0x02030664u) == 2u) {
                *battle_phase = 0u;
            } else {
                UpdatePerspectiveScanlineBuffers();
                UpdateCameraRotationMatrix();
                YieldTaskForUpdates(1);
            }
        } else if (phase == 0x0000u) { /* BATTLE_PHASE_INITIALIZE */
            if (*(volatile u8 *)GBA_PTR(0x0203055Cu) != 1u) {
                while (!IsSongPlayerStopped(0x52)) {
                    YieldTaskForUpdates(1);
                }
                u8 grp = gBattleSetup[3];
                u8 frm = gBattleSetup[4];
                u8 bgm = *(const u8 *)GBA_PTR(0x087B9454u + (u32)grp * 2000u + (u32)frm * 100u);
                *(volatile u8 *)GBA_PTR(0x02032EF8u) = bgm;
                PlayOrContinueSong(bgm);
                ResetAllBattleEffects();
                InitializePlayerBattleUnits();
                InitializeEnemyBattleUnitsFromEncounter(grp, frm);
            }
            InitializeBattleFieldDisplay();
            fprintf(stderr, "[RunBattle] init grp=%u frm=%u setup0=%u setup5=0x%02X active_p=%u active_e=%u\n",
                    gBattleSetup[3], gBattleSetup[4], *(volatile u8 *)GBA_PTR(0x0203055Cu),
                    gBattleSetup[5], battle_has_active_side(0u), battle_has_active_side(1u));
            for (u32 s = 0; s < 6u; s++) {
                const u8 *pu = (const u8 *)GBA_PTR(0x02034B4Cu + s * 0x270u);
                if (pu[0] != 0u) {
                    ConfigureBattleUnitSprites(pu[0], pu[1], pu[0x38u], 0, (u8)s, 0, 0);
                }
                const u8 *eu = (const u8 *)GBA_PTR(0x02034B4Cu + 0x1380u + s * 0x270u);
                if (eu[0] != 0u) {
                    ConfigureBattleUnitSprites(eu[0], eu[1], eu[0x38u], 1, (u8)s, 0, 0);
                }
            }
            *(s32 *)GBA_PTR(PERSPECTIVE_CAMERA_ADDR + 0x18u) = 0x78;
            *(s32 *)GBA_PTR(PERSPECTIVE_CAMERA_ADDR + 0x1Cu) = 0x78;
            *(s32 *)GBA_PTR(PERSPECTIVE_CAMERA_ADDR + 0x20u) = 0x80;
            *(s32 *)GBA_PTR(PERSPECTIVE_CAMERA_ADDR + 0x60u) = 0x20000;
            StartBattleCameraTransition(0 /* BATTLE_CAMERA_CENTERED */, 0, 0, 1);
            InitializePerspectiveScanlineBuffers(0x0202F094, 1);
            *(volatile u8 *)GBA_PTR(0x03000074u) |= 1u;
            RunMenuScript(0x080036D3u);
            StartScreenTransition(1 /* SCREEN_TRANSITION_FADE_FROM_BLACK */, 8);
            *battle_phase = 0x0010u;
        } else if (phase == 0x0010u) {
            if (IsScreenTransitionComplete()) {
                *battle_phase = 0x1000u;
            } else {
                UpdatePerspectiveScanlineBuffers();
                UpdateCameraRotationMatrix();
                YieldTaskForUpdates(1);
            }
        } else if (phase == 0x1000u) { /* BATTLE_PHASE_PREPARE_ROUND */
            UpdateBattleRoundEffects();
            BuildBattleTurnOrder(0);
            turn_cursor = 0u;
            *battle_phase = 0x2000u;
        } else if (phase == 0x2000u) { /* BATTLE_PHASE_SELECT_NEXT_UNIT */
            if (!battle_has_active_side(1u)) {
                *battle_phase = 0x6000u; /* Victory */
                continue;
            }
            if (!battle_has_active_side(0u)) {
                *battle_phase = 0x7000u; /* Defeat */
                continue;
            }
            /* Turn order entries at 0x02034B4C + 0x2713 (side) / 0x2714 (slot), stride 2 */
            const u8 *order_base = (const u8 *)GBA_PTR(0x02034B4Cu + 0x2713u);
            while (turn_cursor < 12u) {
                u8 side = order_base[(u32)turn_cursor * 2u];
                u8 slot = order_base[(u32)turn_cursor * 2u + 1u];
                turn_cursor++;
                if (side <= 1u && slot < 6u && IsBattleUnitActive(side, slot)) {
                    UpdateBattleUnitTurnEffects(side, slot);
                    if (!IsBattleUnitActive(side, slot)) continue;
                    if (side == 0u) {
                        cur_player_slot = slot;
                        *battle_phase = 0x2010u;
                        goto next_tick;
                    } else {
                        /* Enemy AI: pick first active weapon and attack first active player */
                        s32 target = battle_pick_first_active(0u);
                        if (target >= 0) {
                            const u8 *eu = (const u8 *)GBA_PTR(0x02034B4Cu + 0x1380u + (u32)slot * 0x270u);
                            u8 chosen_eq = 0u;
                            for (u8 s = 0; s < 4u; s++) {
                                if (*(const u16 *)(eu + 0x52u + (u32)s * 4u) != 0u) {
                                    chosen_eq = s;
                                    break;
                                }
                            }
                            StartBattleCameraTransition(5, 0, (u8)target, 0);
                            battle_apply_attack(1u, slot, 0u, (u32)target, chosen_eq);
                            battle_show_msg("Enemy attacks!", 16);
                            StartBattleCameraTransition(0, 0, 0, 0);
                        }
                    }
                    if (!battle_has_active_side(1u)) {
                        *battle_phase = 0x6000u;
                        goto next_tick;
                    }
                    if (!battle_has_active_side(0u)) {
                        *battle_phase = 0x7000u;
                        goto next_tick;
                    }
                }
            }
            UpdatePerspectiveScanlineBuffers();
            UpdateCameraRotationMatrix();
            YieldTaskForUpdates(1);
            *battle_phase = 0x1000u; /* next round */
        } else if (phase == 0x2010u) { /* BATTLE_PHASE_BEGIN_UNIT_TURN */
            u8 *pu = (u8 *)GBA_PTR(0x02034B4Cu + (u32)cur_player_slot * 0x270u);
            static const char *const kBattleActions[] = { "Fight", "Charge", "Item", "Escape" };
            for (;;) {
                battle_draw_hud(cur_player_slot);
                s32 act = battle_pick_menu_idx(kBattleActions, 4u, 0u);
                if (act == 0) { /* Fight: choose weapon & target */
                    s32 eq_slot = battle_choose_weapon(pu);
                    if (eq_slot < 0) continue;
                    s32 target = battle_choose_target();
                    if (target < 0) continue;
                    battle_apply_attack(0u, cur_player_slot, 1u, (u32)target, (u8)eq_slot);
                    battle_show_msg("Attack!", 18);
                    *battle_phase = 0x2000u;
                    break;
                } else if (act == 1) { /* Charge EP */
                    u16 *ep = (u16 *)(pu + 8u);
                    u16 max_ep = *(u16 *)(pu + 0x3Eu);
                    u16 gain = (u16)(max_ep / 3u + 10u);
                    *ep = (*ep + gain > max_ep) ? max_ep : (u16)(*ep + gain);
                    PlaySong(0x57);
                    battle_show_msg("Charged EP!", 18);
                    *battle_phase = 0x2000u;
                    break;
                } else if (act == 2) { /* Use Recovery Item */
                    if (battle_use_item_menu(pu)) {
                        *battle_phase = 0x2000u;
                        break;
                    }
                } else if (act == 3 || act < 0) { /* Escape (or B quick-escape) */
                    u8 chance = GetBattleEscapeChance();
                    u32 rng_fn = *(volatile u32 *)GBA_PTR(0x03000010u);
                    u32 roll = (rng_fn != 0u) ? (((u32)CallFunctionR0(rng_fn) * 100u) >> 15) : 0u;
                    if (!(gBattleSetup[5] & 1u) && (roll < chance || gBattleSetup[0] == 0u)) {
                        fprintf(stderr, "[RunBattle] B escape (roll=%u chance=%u setup0=%u setup5=0x%02X)\n",
                                roll, chance, gBattleSetup[0], gBattleSetup[5]);
                        PlaySong(0x41);
                        *game_mode = 3u;
                        StartScreenTransition(16 /* SCREEN_TRANSITION_CHECKERBOARD_CONCEAL */, 0x10);
                        break;
                    } else {
                        PlaySong(0x58);
                        battle_show_msg("Can't escape!", 24);
                        if (act == 3) {
                            *battle_phase = 0x2000u;
                            break;
                        }
                    }
                }
            }
        } else if (phase == 0x6000u) { /* BATTLE_PHASE_VICTORY */
            fprintf(stderr, "[RunBattle] VICTORY (active_p=%u active_e=%u)\n",
                    battle_has_active_side(0u), battle_has_active_side(1u));
            u32 total_money = 0u;
            for (u32 s = 0; s < 6u; s++) {
                const u8 *eu = (const u8 *)GBA_PTR(0x02034B4Cu + 0x1380u + s * 0x270u);
                total_money += *(const u32 *)(eu + 0x26Cu);
            }
            if (total_money > 0u) {
                AddPlayerMoney((s32)total_money);
            }
            /* Sync surviving player Zoid HP back to gPlayerZoidRecords */
            const u8 *team_slots = (const u8 *)GBA_PTR(0x020218E4u + 0x690Cu);
            for (u32 s = 0; s < 6u; s++) {
                u8 z_slot = team_slots[s];
                if (z_slot == 0u) continue;
                const u8 *bu = (const u8 *)GBA_PTR(0x02034B4Cu + s * 0x270u);
                u8 *pz = (u8 *)GBA_PTR(0x020218E8u + (u32)z_slot * 0x70u);
                *(u16 *)(pz + 6u) = *(const u16 *)(bu + 6u);
                if (*(const u16 *)(bu + 6u) == 0u) {
                    *(u16 *)(pz + 4u) |= 8u; /* destroyed */
                }
            }
            PlaySong(0x57);
            *game_mode = 3u;
            StartScreenTransition(16 /* SCREEN_TRANSITION_CHECKERBOARD_CONCEAL */, 0x10);
        } else if (phase == 0x7000u) { /* BATTLE_PHASE_DEFEAT */
            *(volatile u8 *)GBA_PTR(0x02030664u) = 0u; /* prevent EventStartBattle from resuming post-battle script */
            *game_mode = 1u; /* Return to Title on defeat */
            StartScreenTransition(2 /* FADE_TO_BLACK */, 8);
        } else {
            YieldTaskForUpdates(1);
        }
next_tick:
        ;
    }

    while (!IsScreenTransitionComplete()) {
        UpdatePerspectiveScanlineBuffers();
        UpdateCameraRotationMatrix();
        YieldTaskForUpdates(1);
    }

    StopTask(7);
    StopPerspectiveScanlineCallback();
    /* Clear battle sprite/gauge slot arrays (0x02032E8C..0x02032EEC) which overlap field map pointers */
    for (u32 i = 0; i < 12u; i++) {
        ((u32 *)GBA_PTR(BATTLE_UNIT_SPRITES_ADDR))[i] = 0u;
        ((u32 *)GBA_PTR(BATTLE_UNIT_GAUGES_ADDR))[i] = 0u;
    }
    *(volatile u8 *)GBA_PTR(0x03000074u) = 0u;
    DisableDisplayWindows();
    *(volatile u8 *)GBA_PTR(0x03000075u) = 1u;
    *(volatile u8 *)GBA_PTR(0x0300603Du) = 1u;
    if (*(volatile u8 *)GBA_PTR(0x02030664u) != 1u && *game_mode != 10u) {
        StopSong(*(volatile u8 *)GBA_PTR(0x02032EF8u));
    }
    if (*(volatile u8 *)GBA_PTR(0x02030664u) == 2u &&
        *game_mode != 9u && *game_mode != 10u && *game_mode != 11u) {
        *(volatile u8 *)GBA_PTR(0x02030664u) = 1u;
        YieldTaskForUpdates(1);
    }
}

