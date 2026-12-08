#include "gba_hardware.h"
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef uint8_t u8;
typedef uint16_t u16;
typedef uint32_t u32;
typedef int8_t s8;
typedef int16_t s16;
typedef int32_t s32;

extern s32 WriteSramWithRetries(u32, u32, u32, s32);
extern s32 CallFunctionR0(uintptr_t) asm("func_080ECD5C");
extern s32 CallFunctionR3(uintptr_t, uintptr_t, uintptr_t, uintptr_t) asm("func_080ECD68");
extern s32 CompareStrings(uintptr_t, uintptr_t);
extern void CopyString(uintptr_t, uintptr_t);
extern u32 ModuloUnsigned32(u32, u32) asm("func_080ECF78");

extern void StartTask(u8, uintptr_t);
extern void StopTask(u8);
extern void PlayOrContinueSong(s32) asm("func_08092E74");
extern void PlaySong(s32) asm("func_08092E84");
extern void StopSong(s32) asm("func_08092EA0");
extern s32 ReadSaveBlock4(void) asm("func_08094174");
extern u32 CreateSprite(u32, u32, s32, s32, s32, s32, s32, s32, s32);
void DestroySprite(uintptr_t sprite) {
    if (sprite >= GBA_EWRAM_BASE) {
        u32 *s = (u32 *)sprite;
        *s = (*s & ~1u) | 2u;
    }
}
void DestroySprite_addr(uintptr_t sprite) asm("func_08094554");
void DestroySprite_addr(uintptr_t sprite) {
    DestroySprite(sprite);
}
extern void DisableDisplayWindows(void) asm("func_0809534C");
extern void ConfigureDisplayWindows(s32, s32, s32, s32, s32, s32, s32, s32) asm("func_0809538C");
extern void StartScreenTransition(s32, s32) asm("func_08096308");
extern s32 IsScreenTransitionComplete(void) asm("func_0809669C");
extern void ResetMenuKeyRepeat(void);
extern void ClearGameCompletionFlag(void);
extern void ClearPlayerItemInventory(void);
extern void ResetPlayerNameAndBattleQuote(void);
extern void ClearPlayerCatalogFlags(void);
extern void ResetLinkBattleResults(void);
extern void InitializeNewGamePlayerState(void) asm("func_0809A00C");
extern void InitializeNewGameFieldState(void);
extern void ReleaseWindowTile(u16) asm("func_08097980");
extern void CreateTitleMenuSelectionSprites(u8) asm("func_0809B46C");
extern void InitializeTitleMenuGraphics(u8) asm("func_0809B6DC");
extern s32 ConfirmNewGameSaveOverwrite(void) asm("func_0809B8C4");
extern void RequestFieldMapChange(u16, s32, s32, s32) asm("func_0809E204");
extern void ResetEventScripts(void);
extern void StartMapEventScript(s32, u32);
extern void ClearBattleRules(void);
extern void OpenWindow(s32, s32, s32, s32, s32, s32);
extern void ClearWindow(u8);
extern void CloseWindow(u8);
extern uintptr_t GetWindow(u8);
extern void BringWindowToFront(u8);
extern void RequestWindowRefresh(void);
extern void SetSpriteAnimation(u32, u8) asm("func_08094564");
extern u8 *DrawWindowText(uintptr_t, u8 *) asm("func_08097DA8");

extern void DrawAppendedWindowTextItem(uintptr_t window) asm("func_0809885C");
extern void YieldTaskForUpdates(s32) asm("func_080ED17C");
extern void RecalculateZoidStats(void *, s32) asm("func_080E5880");
extern void RunPlayerNameEntry(u8 save_after_confirmation) asm("func_0809CC94");

void DetachPlayerPilotFromZoid(s32 stored_pilot_slot) asm("func_080E700C");
void DetachPlayerPilotFromZoid(s32 stored_pilot_slot) {
    u32 pilot_base = 0x02027378u;
    u32 zoid_base = 0x020218E8u;
    u8 *pilot = (u8 *)GBA_PTR(pilot_base + ((u32)(u8)stored_pilot_slot << 6));
    u8 zoid_slot = pilot[0x15];
    if (zoid_slot != 0) {
        u8 *zoid = (u8 *)GBA_PTR(zoid_base + (u32)zoid_slot * 0x70u);
        if (*(u16 *)zoid & 4u) {
            *(u16 *)pilot &= 0xFFFBu;
        }
        pilot[0x15] = 0;
        zoid[0x4C] = 0;
        RecalculateZoidStats(zoid, 0);
    }
}

void RunMenuScript(uintptr_t script_addr) asm("func_08098BB4");

void ReportBadMenuScript(const u8 *cursor) {
    fprintf(stderr, "[RunMenuScript] Unhandled opcode %u at 0x%08X\n",
            *cursor, (u32)(uintptr_t)cursor);
}

/* --------------------------------------------------------------------------
 * 1. Save Block Transfer (32-bit gSaveBlockTable at 0x087A0A58)
 * -------------------------------------------------------------------------- */
struct NativeSaveBlock {
    u32 data;
    u32 size;
};

_Static_assert(sizeof(struct NativeSaveBlock) == 8, "SaveBlock must be 8 bytes");

s32 TransferSaveBlock(u32 transfer_mode, u32 block_index) asm("func_08093EC8");
s32 TransferSaveBlock(u32 transfer_mode, u32 block_index) {
    u32 mode = (u8)transfer_mode;
    u32 selected_block = (u8)block_index;
    u32 sram_address = 0x0E000000u;

    if (mode == 0u) {
        WriteSramWithRetries(0x087A0A48u, sram_address, 4u, 0);
    }

    sram_address += 4u;
    struct NativeSaveBlock *table = (struct NativeSaveBlock *)GBA_PTR(0x087A0A58u);
    u32 idx = 0;
    while (idx < selected_block) {
        if (table[idx].data == 0u && table[idx].size == 0u) {
            return 2;
        }
        sram_address += table[idx].size + 12u;
        idx++;
    }

    struct NativeSaveBlock entry = table[selected_block];
    if (entry.size == 0u || entry.data == 0u) {
        return 2;
    }

    u32 sram_read_fn = *(volatile u32 *)GBA_PTR(0x03007750u);
    u32 sram_verify_fn = *(volatile u32 *)GBA_PTR(0x03007754u);
    u32 save_buf = 0x02002880u; /* gSaveBuffer */

    s32 result = 0;
    for (u32 retry = 0; retry < 3u; retry++) {
        CallFunctionR3(sram_address, save_buf, 11u, sram_read_fn);
        if (CallFunctionR3(save_buf, sram_address, 11u, sram_verify_fn) == 0) {
            break;
        }
        if (retry == 2u) {
            return 0;
        }
    }

    if (CompareStrings(save_buf, 0x087A0A4Cu) != 0) {
        if (mode == 1u) return 2;
        if (mode == 0u) {
            if (WriteSramWithRetries(0x087A0A4Cu, sram_address, 11u, 0) != 0) {
                return 0;
            }
        } else if (mode == 2u) {
            return 0;
        }
    }

    sram_address += 11u;

    if (mode == 0u) {
        const u8 *src = (const u8 *)GBA_PTR(entry.data);
        u8 *dst = (u8 *)GBA_PTR(save_buf);
        u8 checksum = 0;
        for (u32 i = 0; i < entry.size; i++) {
            dst[i] = src[i];
            checksum = (u8)(checksum + src[i]);
        }
        dst[entry.size] = (u8)(~checksum);
        if (WriteSramWithRetries(save_buf, sram_address, entry.size + 1u, 0) != 0) {
            return 0;
        }
        return 1;
    } else if (mode == 1u || mode == 2u) {
        for (u32 retry = 0; retry < 3u; retry++) {
            CallFunctionR3(sram_address, save_buf, entry.size + 1u, sram_read_fn);
            result = CallFunctionR3(save_buf, sram_address, entry.size + 1u, sram_verify_fn);
            if (result == 0) {
                const u8 *buf = (const u8 *)GBA_PTR(save_buf);
                u8 checksum = 0;
                for (u32 i = 0; i < entry.size; i++) {
                    checksum = (u8)(checksum + buf[i]);
                }
                u8 expected = (u8)(~checksum);
                if (buf[entry.size] != expected) {
                    return 0;
                }
                if (mode == 1u) {
                    memcpy(GBA_PTR(entry.data), buf, entry.size);
                }
                return 1;
            }
        }
        return 0;
    }
    return result;
}

/* --------------------------------------------------------------------------
 * 2. Shift-JIS Font Glyph Expander (32-bit ROM pointer at 0x087A0A98)
 * -------------------------------------------------------------------------- */

/* --------------------------------------------------------------------------
 * 3. Title Menu Particle Emitter & Title Menu Mode
 * -------------------------------------------------------------------------- */
void RunTitleMenuParticleEmitter(void) asm("func_0809B9E4");
void RunTitleMenuParticleEmitter(void) {
    u32 *slots = (u32 *)GBA_PTR(0x020216B0u);
    u32 *spawn_interval = (u32 *)GBA_PTR(0x020216F0u);
    *spawn_interval = 0x60u;

    s32 next_spawn = 0;
    s32 elapsed = 0;
    for (;;) {
        if (elapsed == next_spawn) {
            for (u32 i = 0; i < 16u; i++) {
                if (slots[i] != 0u) {
                    u32 flags = *(u32 *)GBA_PTR(slots[i]);
                    if ((flags & 1u) == 0u) {
                        slots[i] = 0u;
                    }
                }
            }
            for (u32 i = 0; i < 16u; i++) {
                if (slots[i] == 0u) {
                    slots[i] = CreateSprite(0x081039D0u, 0x08103A34u, 0, 0, 0, 0x3B1, 0xB, 0x440, 0x0809B971);
                    if (slots[i] != 0u) {
                        u32 rnd = (u32)CallFunctionR0(*(u32 *)GBA_PTR(0x03000010u));
                        *(s32 *)GBA_PTR(slots[i] + 0x28u) = (s32)(((rnd * 0x401u) >> 15) + 0x7A00u);
                        *(s32 *)GBA_PTR(slots[i] + 0x2Cu) = 0x5000;
                        *(s32 *)GBA_PTR(slots[i] + 0x30u) = 0;
                    }
                    break;
                }
            }
            if (*spawn_interval > 0x10u) {
                next_spawn += (s32)*spawn_interval;
                *spawn_interval -= 0x10u;
            } else {
                next_spawn += 0x10;
            }
        }
        elapsed++;
        YieldTaskForUpdates(1);
    }
}

void StopAllMusicPlayers(void) asm("func_080EB888");
void StopAllMusicPlayers(void) {}

void RunStartButtonSceneSkipTask(void) asm("func_0809B51C");
void RunStartButtonSceneSkipTask(void) {
    for (;;) {
        YieldTaskForUpdates(1);
    }
}

/* Replaced stubs: now using real RunPlayerNameEntry from ui/run_player_name_entry.c */
extern void DrawAppendedWindowTextItem(uintptr_t window) asm("func_0809885C");

extern u8 CountEncodedTextGlyphs(uintptr_t data) asm("func_08098B58");


void DestroyScrollingTextWindowArrows(void) asm("func_080E2F30");
void DestroyScrollingTextWindowArrows(void) {
    u32 *arrows = (u32 *)GBA_PTR(0x02032E68u);
    if (arrows[0]) DestroySprite(arrows[0]);
    if (arrows[1]) DestroySprite(arrows[1]);
}




void RunTitleMenu(void) asm("func_0809BB74");
void RunTitleMenu(void) {
    volatile u16 *pressed_keys = (volatile u16 *)GBA_PTR(0x0300000Eu);
    volatile u16 *repeated_keys = (volatile u16 *)GBA_PTR(0x03006034u);
    volatile s32 *cam = (volatile s32 *)GBA_PTR(0x03000054u);
    volatile s32 *game_mode = (volatile s32 *)GBA_PTR(0x02021690u);
    u32 *logo_sprite = (u32 *)GBA_PTR(0x020216A0u); /* press start / sub sprites */
    u32 *menu_sprite = (u32 *)GBA_PTR(0x020216A4u);
    u32 *cursor_sprite = (u32 *)GBA_PTR(0x020216A8u);
    u8 *cursor_idx = (u8 *)GBA_PTR(0x020216ACu);

    u32 drop_logo = 0;
    u32 main_logo = 0;
    s32 state;

    ClearBattleRules();
    if (*(volatile u8 *)GBA_PTR(0x02021698u) == 0) {
        InitializeTitleMenuGraphics(0);
        *(volatile u16 *)GBA_PTR(0x0300004Eu) = 0x3F40u;
        *(volatile u16 *)GBA_PTR(0x03000050u) = 0x10u;
        StopAllMusicPlayers();
        state = 0;
    } else {
        InitializeTitleMenuGraphics(1);
        PlayOrContinueSong(1);
        StartScreenTransition(1 /* FADE_FROM_BLACK */, 0x10);
        state = 0x2000;
    }

    StartTask(7, 0x0809BAB1u);
    s32 has_save = (*(volatile u8 *)GBA_PTR(0x0202169Cu) == 1 &&
                    *(volatile u8 *)GBA_PTR(0x0202169Du) == 1 &&
                    *(volatile u8 *)GBA_PTR(0x0202169Eu) == 1) ? 1 : 0;

    while (*game_mode == 1) {
        if (state == 0) {
            *cursor_idx = (u8)has_save;
            state = 0x100;
        } else if (state == 0x100) {
            drop_logo = CreateSprite(0x080F6608u, 0x080F662Cu, 1, 0x78, -0xD0, 0, 0, 0x80148, 0);
            StartTask(2, 0x0809B4FDu);
            *(volatile u16 *)GBA_PTR(0x0300004Cu) |= 0x100u;
            *(volatile u16 *)GBA_PTR(0x0300004Eu) = 0x3FC1u;

            u32 t = 0;
            while (!(*pressed_keys & 0xBu)) {
                *(s16 *)GBA_PTR(drop_logo + 6u) += 1;
                *(volatile s16 *)GBA_PTR(0x03000052u) = (t <= 0x1Fu) ? (s16)(0x10 - (t >> 1)) : 0;
                YieldTaskForUpdates(1);
                t++;
                if (t > 0x100u) break;
            }
            if (t > 0x100u) {
                state = 0x200;
            } else {
                *(volatile u16 *)GBA_PTR(0x0300004Eu) = 0;
                cam[1] = 0x7000;
                DestroySprite(drop_logo);
                DestroySprite(main_logo);
                state = 0xF00;
            }
        } else if (state == 0x200) {
            DestroySprite(drop_logo);
            DestroySprite(main_logo);
            *(volatile u16 *)GBA_PTR(0x0300004Eu) = 0x3F90u;
            main_logo = CreateSprite(0x080F6608u, 0x080F662Cu, 2, 0x78, 0x30, 0, 0, 0x48, 0);
            PlaySong(0x56);
            for (u32 t = 0; t <= 0x20u && !(*pressed_keys & 0xBu); t++) {
                *(volatile s16 *)GBA_PTR(0x03000052u) = (s16)(0x10 - (t >> 1));
                YieldTaskForUpdates(1);
            }
            *(volatile u16 *)GBA_PTR(0x0300004Eu) = 0;
            state = 0xF10;
        } else if (state == 0xF00) {
            main_logo = CreateSprite(0x080F6608u, 0x080F662Cu, 2, 0x78, 0x30, 0, 0, 0x48, 0);
            state = 0xF10;
        } else if (state == 0xF10) {
            StopTask(2);
            *logo_sprite = CreateSprite(0x08102C68u, 0x08102C74u, 0, 0x78, 0x7C, 0x338, 0xC, 0x48, 0);
            CreateSprite(0x08102ED0u, 0x08102EDCu, 0, 0x78, 0x98, 0x341, 0xD, 0x48, 0);
            ConfigureDisplayWindows(1, 0xF0, 0x10, 1, 0xF0, 0x90A0, 0x3030, 0x31);
            PlaySong(1);
            state = 0x1000;
        } else if (state == 0x1000) {
            u32 wait_t = 0;
            while (wait_t < 0x258u && !(*pressed_keys & 8u)) {
                YieldTaskForUpdates(1);
                wait_t++;
            }
            if (wait_t <= 0x257u) {
                DestroySprite(*logo_sprite);
                PlaySong(0x3D);
                state = 0x2000;
            } else {
                StartScreenTransition(2 /* FADE_TO_BLACK */, 0x10);
                while ((IsScreenTransitionComplete() << 24) == 0) {
                    YieldTaskForUpdates(1);
                }
                /* Attract timeout: fade back in to PRESS START since full field/event attract isn't linked yet */
                StartScreenTransition(1, 0x10);
                while ((IsScreenTransitionComplete() << 24) == 0) {
                    YieldTaskForUpdates(1);
                }
            }
        } else if (state == 0x2000) {
            CreateTitleMenuSelectionSprites((u8)has_save);
            state = 0x2010;
        } else if (state == 0x2010) {
            ResetMenuKeyRepeat();
            for (;;) {
                YieldTaskForUpdates(1);
                if (*repeated_keys & 0x40u) {
                    if (*cursor_idx > 0u) {
                        (*cursor_idx)--;
                        PlaySong(0x40);
                    }
                }
                if (*repeated_keys & 0x80u) {
                    if (*cursor_idx <= 1u) {
                        (*cursor_idx)++;
                        PlaySong(0x40);
                    }
                }
                if (*cursor_sprite != 0u) {
                    *(s16 *)GBA_PTR(*cursor_sprite + 6u) = (s16)((*cursor_idx * 0x10) + 0x58);
                }
                if (*pressed_keys & 3u) {
                    break;
                }
            }
            PlaySong(0x3E);
            if (*pressed_keys & 1u) {
                u8 choice = *cursor_idx;
                if (choice == 0u) {
                    PlaySong(0x3E);
                    StartScreenTransition(2, 0x10);
                    while ((IsScreenTransitionComplete() << 24) == 0) {
                        YieldTaskForUpdates(1);
                    }
                    int overwrite_ok = 1;
                    if (has_save) {
                        if ((ConfirmNewGameSaveOverwrite() << 24) == 0) {
                            overwrite_ok = 0;
                        }
                    }
                    if (!overwrite_ok) {
                        InitializeTitleMenuGraphics(1);
                        state = 0x2000;
                        StartScreenTransition(1, 0x10);
                    } else {
                        ResetPlayerNameAndBattleQuote();
                        ClearPlayerCatalogFlags();
                        ResetLinkBattleResults();
                        ClearGameCompletionFlag();
                        ClearPlayerItemInventory();
                        InitializeNewGamePlayerState();
                        InitializeNewGameFieldState();
                        *(volatile s16 *)GBA_PTR(0x0300004Eu) = 0;
                        *(volatile s16 *)GBA_PTR(0x03000052u) = 0;
                        PlayOrContinueSong(3);
                        RunPlayerNameEntry(0);
                        StopSong(3);
                        *(volatile s8 *)GBA_PTR(0x0203055Cu) = 0;
                        *game_mode = 3; /* GAME_MODE_FIELD */
                    }
                } else if (choice == 1u) {
                    if (!has_save) {
                        PlaySong(0x58);
                        if (*cursor_sprite != 0u) {
                            *(u32 *)GBA_PTR(*cursor_sprite) |= 0x20000u;
                        }
                        u32 notice = CreateSprite(0x08103770u, 0x08103794u, 2, 0x38, 0x40, 0x37D, 0xE, 0x10, has_save);
                        while ((*pressed_keys & 3u) == 0) {
                            YieldTaskForUpdates(1);
                        }
                        PlaySong(0x41);
                        if (*cursor_sprite != 0u) {
                            *(u32 *)GBA_PTR(*cursor_sprite) &= ~0x20000u;
                        }
                        DestroySprite(notice);
                    } else {
                        PlaySong(0x3E);
                        StartScreenTransition(2, 0x10);
                        while ((IsScreenTransitionComplete() << 24) == 0) {
                            YieldTaskForUpdates(1);
                        }
                        ReadSaveBlock4();
                        RequestFieldMapChange(
                            *(u16 *)GBA_PTR(0x0202ECF4u),
                            *(s32 *)GBA_PTR(0x0202ECF8u),
                            *(s32 *)GBA_PTR(0x0202ECFCu),
                            1
                        );
                        *(volatile s8 *)GBA_PTR(0x0203055Cu) = 0;
                        *game_mode = 3; /* GAME_MODE_FIELD */
                    }
                } else if (choice == 2u) {
                    PlaySong(0x3E);
                    *game_mode = 2; /* GAME_MODE_OPTIONS */
                    *(volatile s8 *)GBA_PTR(0x020216F4u) = 0;
                    StartScreenTransition(2, 0x10);
                }
            } else {
                /* B button: return to PRESS START */
                DestroySprite(*menu_sprite);
                DestroySprite(*cursor_sprite);
                *logo_sprite = CreateSprite(0x08102C68u, 0x08102C74u, 0, 0x78, 0x7C, 0x338, 0xC, 0x48, 0);
                PlaySong(0x3F);
                state = 0x1000;
            }
        } else {
            YieldTaskForUpdates(1);
        }
    }

    while ((IsScreenTransitionComplete() << 24) == 0) {
        YieldTaskForUpdates(1);
    }
    DisableDisplayWindows();
    StopTask(7);
}

/*
 * FindAbilityValue (func_080E74F0)
 * Overrides find_ability_value.c so callers that pass ability_set == NULL
 * (such as AddPlayerZoid -> RecalculateZoidStats(zoid, 0) which worked on GBA
 * hardware by accidentally reading BIOS ROM at 0x00000008) safely return 0.
 */
struct NativeAbilitySet {
    u8 pad[8];
    u8 ability_kinds[10];
    s16 ability_values[10];
};

s32 FindAbilityValue(struct NativeAbilitySet *abilities, s32 ability_kind, s32 context) asm("func_080E74F0");
s32 FindAbilityValue(struct NativeAbilitySet *abilities, s32 ability_kind, s32 context) {
    if (!abilities || (uintptr_t)abilities < GBA_EWRAM_BASE) {
        return 0;
    }
    u32 kind = (u8)ability_kind;
    for (u32 slot = 0; slot <= 9u; slot++) {
        if (abilities->ability_kinds[slot] != kind) {
            continue;
        }
        int matched = 0;
        switch (kind) {
            case 3:
            case 4:
            case 5: {
                const u8 *table = (const u8 *)GBA_PTR(0x087A5810u);
                s32 row = abilities->ability_values[slot];
                for (u32 scan = 0; scan <= 0x19u; scan++) {
                    if (table[row * 0x1A + (s32)scan] == (u8)context) {
                        matched = 1;
                        break;
                    }
                }
                break;
            }
            case 6:  /* PILOT_ABILITY_RANGED_EP_SAVING_1 */
            case 7:  /* PILOT_ABILITY_RANGED_EP_SAVING_2 */
            case 8:  /* PILOT_ABILITY_RANGED_EP_SAVING_3 */
            case 23: /* PILOT_ABILITY_RANGED_ACCURACY_PENALTY */
            case 32: /* PILOT_ABILITY_RANGED_EVASION_BONUS */
                matched = ((context & 0x10) == 0); /* !WEAPON_MELEE */
                break;
            case 9:  /* PILOT_ABILITY_MELEE_EP_SAVING_1 */
            case 10: /* PILOT_ABILITY_MELEE_EP_SAVING_2 */
            case 11: /* PILOT_ABILITY_MELEE_EP_SAVING_3 */
            case 20:
            case 24: /* PILOT_ABILITY_MELEE_ACCURACY_PENALTY */
            case 31: /* PILOT_ABILITY_MELEE_EVASION_BONUS */
            case 33: /* PILOT_ABILITY_MELEE_ACCURACY_BONUS */
                matched = ((context & 0x10) != 0); /* WEAPON_MELEE */
                break;
            case 25:
            case 26:
            case 34:
            case 35:
                matched = 0;
                break;
            case 27: /* PILOT_ABILITY_MISSILE_ACCURACY_PENALTY */
            case 36: /* PILOT_ABILITY_MISSILE_ACCURACY_BONUS */
                matched = ((context & 0x02) != 0);
                break;
            case 28: /* PILOT_ABILITY_LASER_ACCURACY_PENALTY */
            case 37: /* PILOT_ABILITY_LASER_ACCURACY_BONUS */
                matched = ((context & 0x04) != 0);
                break;
            case 29: /* PILOT_ABILITY_PARTICLE_ACCURACY_PENALTY */
            case 38: /* PILOT_ABILITY_PARTICLE_ACCURACY_BONUS */
                matched = ((context & 0x08) != 0);
                break;
            case 30: /* PILOT_ABILITY_BALLISTIC_ACCURACY_PENALTY */
            case 39: /* PILOT_ABILITY_BALLISTIC_ACCURACY_BONUS */
                matched = ((context & 0x01) != 0);
                break;
            default:
                matched = 1;
                break;
        }
        if (matched) {
            s32 value = abilities->ability_values[slot];
            return (value == 0) ? 1 : value;
        }
    }
    return 0;
}
