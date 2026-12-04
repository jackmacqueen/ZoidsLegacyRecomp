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
extern void StopSong(u8 song_id) asm("func_08092EA0");
extern void YieldTaskForUpdates(u16 frames) asm("func_080ED17C");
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

void RunBattle(void) asm("func_080BBA04");
void RunBattle(void) {
    static u32 warned_combat_phase = 0xFFFFFFFFu;
    volatile u32 *game_mode = (volatile u32 *)GBA_PTR(0x02021690u);
    volatile u32 *battle_phase = (volatile u32 *)GBA_PTR(0x02030558u);

    while (*game_mode == 9u) {
        u32 phase = *battle_phase;
        if (phase == 0xFF00u) {
            InitializeBattleFieldDisplay();
            *(s32 *)GBA_PTR(PERSPECTIVE_CAMERA_ADDR + 0x18u) = 0x78; /* screen_center_x */
            *(s32 *)GBA_PTR(PERSPECTIVE_CAMERA_ADDR + 0x1Cu) = 0x58; /* screen_center_y */
            *(s32 *)GBA_PTR(PERSPECTIVE_CAMERA_ADDR + 0x20u) = 0x80; /* focal_length */
            *(s32 *)GBA_PTR(PERSPECTIVE_CAMERA_ADDR + 0x60u) = 0x20000; /* far_clip_depth */
            StartBattleCameraTransition(0, 0, 0, 1);
            InitializePerspectiveScanlineBuffers(0x0202F094, 1);
            *(volatile u8 *)GBA_PTR(0x03000074u) |= 1u;
            *battle_phase = 0xFF20u;
        } else if (phase == 0xFF10u) {
            InitializeBattleFieldDisplay();
            InitializePerspectiveScanlineBuffers(0x0202F094, 1);
            *(volatile u8 *)GBA_PTR(0x03000074u) |= 1u;
            *battle_phase = 0xFF20u;
        } else if (phase == 0xFF20u) {
            if (*(volatile u8 *)GBA_PTR(0x02030664u) == 2u) {
                *battle_phase = 0u;
            } else {
                YieldTaskForUpdates(1);
            }
        } else {
            if (phase != warned_combat_phase) {
                fprintf(stderr, "[RunBattle] Unlinked battle combat phase 0x%X; idling until mode change.\n", phase);
                warned_combat_phase = phase;
            }
            YieldTaskForUpdates(1);
        }
    }

    while (!IsScreenTransitionComplete()) {
        UpdatePerspectiveScanlineBuffers();
        UpdateCameraRotationMatrix();
        YieldTaskForUpdates(1);
    }

    StopTask(7);
    StopPerspectiveScanlineCallback();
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

