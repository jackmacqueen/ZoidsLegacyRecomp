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

void DrawAppendedWindowTextItem(uintptr_t win) asm("func_0809885C");
void DrawAppendedWindowTextItem(uintptr_t win) {
    if (!win) return;
    u8 slot = *(u8 *)GBA_PTR(win + 19u);
    u8 item_index = *(u8 *)GBA_PTR(0x0200E6C4u + slot);
    u8 top_item = *(u8 *)GBA_PTR(win + 20u);
    s32 vis_rows = ((s32)*(u16 *)GBA_PTR(win + 10u) - 2) >> 1;
    if (item_index >= top_item && (s32)item_index < (s32)top_item + vis_rows) {
        u8 blk_off = *(u8 *)GBA_PTR(0x0200DE90u + (u32)slot * 0xD2u + item_index);
        u8 *text = (u8 *)GBA_PTR(0x0200E6CEu + (u32)slot * 0x1E5Au + (u32)blk_off * 0x25u);
        DrawWindowText(win, text);
        *(s16 *)GBA_PTR(win + 12u) = 0;
        *(u16 *)GBA_PTR(win + 14u) += 2u;
    }
}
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

/* --------------------------------------------------------------------------
 * 0. Portable RunMenuScript (handles LoadGame / Yes-No / WaitConfirm)
 * -------------------------------------------------------------------------- */
void RunMenuScript(uintptr_t script_addr) asm("func_08098BB4");
void RunMenuScript(uintptr_t script_addr) {
    if (script_addr < GBA_ROM_BASE) return;
    u8 *cursor = (u8 *)script_addr;
    volatile u16 *pressed = (volatile u16 *)GBA_PTR(0x0300000Eu);
    u16 cursor_tile = *(volatile u16 *)GBA_PTR(0x0202166Au);
    u16 cursor_pal = *(volatile u16 *)GBA_PTR(0x0202166Cu);

    for (;;) {
        u8 op = cursor[0];
        switch (op) {
        case 0: /* MENU_END */
            return;
        case 1: /* MENU_OPEN_WINDOW */
            OpenWindow(cursor[1], cursor[2], cursor[3], cursor[4], cursor[5], cursor[6] * 16);
            cursor += 7;
            break;
        case 2: /* MENU_CLEAR_WINDOW */
            ClearWindow(cursor[1]);
            cursor += 2;
            break;
        case 3: /* MENU_CLOSE_WINDOW */
            CloseWindow(cursor[1]);
            cursor += 2;
            break;
        case 4: /* MENU_REFRESH */
            RequestWindowRefresh();
            YieldTaskForUpdates(1);
            cursor += 1;
            break;
        case 5: /* MENU_PRINT_TEXT */
        case 6: /* MENU_PRINT_BUFFER */ {
            u8 win_id = cursor[1];
            uintptr_t win = GetWindow(win_id);
            if (win) {
                *(u16 *)GBA_PTR(win + 0x10u) = 0; /* page_progress_rows */
                u8 *text_ptr = (op == 5) ? (cursor + 2) : (u8 *)GBA_PTR(*(u32 *)GBA_PTR(0x0200A888u));
                u8 *end;
                if (*(u32 *)GBA_PTR(win) & 0x80u) { /* WINDOW_FLAG_TEXT_LIST */
                    u8 slot = *(u8 *)GBA_PTR(win + 19u);
                    u8 *item_cnt = (u8 *)GBA_PTR(0x0200E6C4u + slot);
                    u8 *blk_offs = (u8 *)GBA_PTR(0x0200DE90u + (u32)slot * 0xD2u);
                    u8 *blks = (u8 *)GBA_PTR(0x0200E6CEu + (u32)slot * 0x1E5Au);
                    u32 item_len = 0u;
                    u8 *p = text_ptr;
                    while (*p != 0u) {
                        u8 *dst = blks + (u32)blk_offs[*item_cnt] * 0x25u;
                        u8 ch = *p;
                        if (ch == 1u || ch == 2u || ch == 3u) {
                            dst[item_len++] = *p++;
                            if (ch == 2u) {
                                dst[item_len++] = *p++;
                                dst[item_len++] = *p++;
                            } else {
                                dst[item_len++] = *p++;
                            }
                        } else if (ch == 0x0Au) {
                            dst[item_len] = 0u;
                            blk_offs[*item_cnt + 1u] = (u8)(blk_offs[*item_cnt] + (item_len <= 0x24u ? 1u : 2u));
                            DrawAppendedWindowTextItem(win);
                            (*item_cnt)++;
                            item_len = 0u;
                            p++;
                        } else {
                            dst[item_len++] = *p++;
                            if (*p == 0u) {
                                dst[item_len] = 0u;
                                blk_offs[*item_cnt + 1u] = (u8)(blk_offs[*item_cnt] + (item_len <= 0x24u ? 1u : 2u));
                                DrawAppendedWindowTextItem(win);
                                (*item_cnt)++;
                                item_len = 0u;
                            }
                        }
                    }
                    end = p;
                } else {
                    end = DrawWindowText(win, text_ptr);
                }
                {
                    static int trace_menu = -1;
                    if (trace_menu < 0) trace_menu = getenv("ZOIDS_TRACE_EVENTS") != NULL;
                    if (trace_menu) {
                        fprintf(stderr, "[MenuTrace] print op=%u win=%u flags=0x%08X waits=%d dispcnt=0x%04X\n",
                                op, win_id, *(u32 *)GBA_PTR(win),
                                (*(u32 *)GBA_PTR(win) & 0x20u) != 0,
                                *(volatile u16 *)GBA_PTR(0x04000000u));
                    }
                }
                if (*(u32 *)GBA_PTR(win) & 0x20u) {
                    s16 ax = (s16)((*(s16 *)GBA_PTR(win + 0x0Cu) + 1 + (s16)*(u16 *)GBA_PTR(win + 4u)) * 8);
                    s32 ay_raw = (s32)*(s16 *)GBA_PTR(win + 0x0Eu) + 1 + (s32)*(u16 *)GBA_PTR(win + 6u);
                    s16 ay = (s16)(((ay_raw << 19) + 0x80000) >> 16);
                    u32 arrow = CreateSprite(0x080ED620u, 0x080ED648u, 1u, ax, ay,
                                             (u16)(cursor_tile + 2u), cursor_pal, 0x20, 0);
                    *(u32 *)GBA_PTR(0x0200A894u) = arrow;
                    RequestWindowRefresh();
                    for (;;) {
                        YieldTaskForUpdates(1);
                        if (*pressed & 3u) break;
                    }
                    if (arrow) DestroySprite(arrow);
                    *(u32 *)GBA_PTR(0x0200A894u) = 0u;
                    PlaySong(0x41);
                }
                BringWindowToFront(win_id);
                cursor = (op == 5) ? (end + 1) : (cursor + 2);
            } else {
                cursor += 2;
            }
            break;
        }
        case 7: /* MENU_SELECT */ {
            u8 win_id = cursor[1];
            u8 flags = cursor[2];
            BringWindowToFront(win_id);
            uintptr_t win0 = 0x0200A8A0u;
            u16 wx = *(u16 *)GBA_PTR(win0 + 4u);
            u16 wy = *(u16 *)GBA_PTR(win0 + 6u);
            u16 ww = *(u16 *)GBA_PTR(win0 + 8u);
            u16 wh = *(u16 *)GBA_PTR(win0 + 10u);
            u8 slot = *(u8 *)GBA_PTR(win0 + 19u);
            u8 *top_item = (u8 *)GBA_PTR(win0 + 20u);
            u8 *prior_top = (u8 *)GBA_PTR(win0 + 21u);
            u8 *sel_item = (u8 *)GBA_PTR(win0 + 22u);
            u8 *prior_sel = (u8 *)GBA_PTR(win0 + 23u);
            u8 *repeat_frames = (u8 *)GBA_PTR(win0 + 27u);
            u16 *prior_held = (u16 *)GBA_PTR(win0 + 28u);
            u8 count = *(u8 *)GBA_PTR(0x0200E6C4u + slot);
            s32 vis_rows = ((s32)wh - 2) >> 1;
            if (vis_rows < 1) vis_rows = 1;

            u32 cur_spr = CreateSprite(0x080ED8F8u, 0x080ED92Cu, 0,
                (s16)(wx * 8),
                (s16)(((wy + 1) * 8) + ((s32)*sel_item - (s32)*top_item) * 16),
                (u16)(cursor_tile + 0xEu), cursor_pal, 0x20, 0);
            u32 arr_up = CreateSprite(0x080ED578u, 0x080ED5A0u, 0,
                (s16)((wx + ww - 1) * 8), (s16)((wy + 1) * 8),
                cursor_tile, cursor_pal, 0x20030, 0);
            u32 arr_dn = CreateSprite(0x080ED620u, 0x080ED648u, 0,
                (s16)((wx + ww - 1) * 8), (s16)((wy + wh - 2) * 8),
                (u16)(cursor_tile + 2u), cursor_pal, 0x20030, 0);
            u32 arr_pg_up = CreateSprite(0x080ED6C8u, 0x080ED6F0u, 0,
                (s16)((wx + 1) * 8), (s16)((wy + wh - 1) * 8),
                (u16)(cursor_tile + 4u), cursor_pal, 0x20030, 0);
            u32 arr_pg_dn = CreateSprite(0x080ED770u, 0x080ED798u, 0,
                (s16)((wx + ww - 2) * 8), (s16)((wy + wh - 1) * 8),
                (u16)(cursor_tile + 6u), cursor_pal, 0x20030, 0);
            *(u32 *)GBA_PTR(0x0200A88Cu) = cur_spr;
            *(u32 *)GBA_PTR(0x0200A890u) = arr_up;
            *(u32 *)GBA_PTR(0x0200A894u) = arr_dn;
            *(u32 *)GBA_PTR(0x0200A898u) = arr_pg_up;
            *(u32 *)GBA_PTR(0x0200A89Cu) = arr_pg_dn;

            if (count > 0 && *sel_item >= count) {
                *sel_item = (u8)(count - 1u);
                if (*top_item > *sel_item) {
                    *top_item = (*top_item >= vis_rows) ? (u8)(*top_item - vis_rows) : 0u;
                }
            } else if ((s32)*sel_item - (s32)*top_item < 0 || (s32)*sel_item - (s32)*top_item >= vis_rows) {
                *top_item = *sel_item;
            }
            *prior_sel = 0xFFu;
            *(u32 *)GBA_PTR(win0) |= 2u;
            *(u8 *)GBA_PTR(0x0200A882u) = 0u;

            while (*(u8 *)GBA_PTR(0x0200A882u) == 0u) {
                if (*(u32 *)GBA_PTR(win0) & 2u) {
                    if (*sel_item != *prior_sel) {
                        if (cur_spr) {
                            *(s16 *)GBA_PTR(cur_spr + 6u) =
                                (s16)(((wy + 1) * 8) + ((s32)*sel_item - (s32)*top_item) * 16);
                        }
                        if (*top_item != *prior_top) {
                            ClearWindow(win_id);
                            for (s32 r = 0; r < vis_rows && (u32)(*top_item + r) < count; r++) {
                                u8 blk_idx = *(u8 *)GBA_PTR(0x0200DE90u + (u32)slot * 0xD2u + (u32)(*top_item + r));
                                u8 *txt = (u8 *)GBA_PTR(0x0200E6CEu + (u32)slot * 0x1E5Au + (u32)blk_idx * 0x25u);
                                DrawWindowText(win0, txt);
                                *(s16 *)GBA_PTR(win0 + 12u) = 0;
                                *(u16 *)GBA_PTR(win0 + 14u) += 2u;
                            }
                        }
                        *(u8 *)GBA_PTR(0x0200A880u) = *sel_item;
                        *(u8 *)GBA_PTR(0x0200A881u) = *top_item;
                        *prior_sel = *sel_item;
                        *prior_top = *top_item;
                    }
                    RequestWindowRefresh();
                }

                if (arr_up) {
                    if (*top_item != 0u) *(u32 *)GBA_PTR(arr_up) &= ~0x20000u;
                    else *(u32 *)GBA_PTR(arr_up) |= 0x20000u;
                }
                if (arr_pg_up) {
                    if (*top_item != 0u) *(u32 *)GBA_PTR(arr_pg_up) &= ~0x20000u;
                    else *(u32 *)GBA_PTR(arr_pg_up) |= 0x20000u;
                }
                if (arr_dn) {
                    if ((s32)*top_item < (s32)count - vis_rows) *(u32 *)GBA_PTR(arr_dn) &= ~0x20000u;
                    else *(u32 *)GBA_PTR(arr_dn) |= 0x20000u;
                }
                if (arr_pg_dn) {
                    if ((s32)*top_item < (s32)count - vis_rows) *(u32 *)GBA_PTR(arr_pg_dn) &= ~0x20000u;
                    else *(u32 *)GBA_PTR(arr_pg_dn) |= 0x20000u;
                }

                YieldTaskForUpdates(1);

                u16 held = *(volatile u16 *)GBA_PTR(0x0300000Cu);
                u16 ev = 0;
                if (held == *prior_held) {
                    *repeat_frames = (u8)(*repeat_frames + *(volatile u8 *)GBA_PTR(0x03000075u));
                    if (*repeat_frames > 7u) {
                        ev = held;
                        *repeat_frames = 0u;
                    }
                } else {
                    *prior_held = held;
                    ev = *pressed;
                    *repeat_frames = 0u;
                }

                if (ev & 0x40u) { /* UP */
                    if (*sel_item > 0u) {
                        (*sel_item)--;
                        if (*sel_item < *top_item) {
                            (*top_item)--;
                            if (arr_up) SetSpriteAnimation(arr_up, 1);
                        }
                        *(u32 *)GBA_PTR(win0) |= 2u;
                        PlaySong(0x40);
                    } else if ((flags & 0x40u) && count > 0u) {
                        *sel_item = (u8)(count - 1u);
                        if ((s32)*sel_item >= *top_item + vis_rows) {
                            *top_item = (u8)((s32)count - vis_rows);
                        }
                        *(u32 *)GBA_PTR(win0) |= 2u;
                        PlaySong(0x40);
                    }
                } else if (ev & 0x80u) { /* DOWN */
                    if ((u32)*sel_item + 1u < count) {
                        (*sel_item)++;
                        if ((s32)*sel_item >= (s32)*top_item + vis_rows) {
                            (*top_item)++;
                            if (arr_dn) SetSpriteAnimation(arr_dn, 1);
                        }
                        *(u32 *)GBA_PTR(win0) |= 2u;
                        PlaySong(0x40);
                    } else if ((flags & 0x40u) && count > 0u) {
                        *sel_item = 0u;
                        *top_item = 0u;
                        *(u32 *)GBA_PTR(win0) |= 2u;
                        PlaySong(0x40);
                    }
                } else if (ev & 0x20u) { /* LEFT: page up */
                    if (*sel_item > 0u) {
                        u8 new_top = (*top_item >= vis_rows) ? (u8)(*top_item - vis_rows) : 0u;
                        if (new_top != *top_item) {
                            *sel_item = (u8)(*sel_item - (*top_item - new_top));
                            *top_item = new_top;
                            if (arr_pg_up) SetSpriteAnimation(arr_pg_up, 1);
                            *(u32 *)GBA_PTR(win0) |= 2u;
                            PlaySong(0x40);
                        }
                    }
                } else if (ev & 0x10u) { /* RIGHT: page down */
                    if ((u32)*sel_item + 1u < count) {
                        u8 new_top = (*top_item + vis_rows < (s32)count - vis_rows)
                            ? (u8)(*top_item + vis_rows)
                            : ((s32)count > vis_rows ? (u8)((s32)count - vis_rows) : 0u);
                        if (new_top != *top_item) {
                            u8 ns = (u8)(*sel_item + (new_top - *top_item));
                            *sel_item = (ns < count) ? ns : (u8)(count - 1u);
                            *top_item = new_top;
                            if (arr_pg_dn) SetSpriteAnimation(arr_pg_dn, 1);
                            *(u32 *)GBA_PTR(win0) |= 2u;
                            PlaySong(0x40);
                        }
                    }
                } else {
                    u16 pk = *pressed;
                    if (!(flags & 0x20u) && (pk & 1u)) {
                        *(u8 *)GBA_PTR(0x0200A882u) = 1u;
                        PlaySong(0x3E);
                    } else if ((flags & 1u) && (pk & 2u)) {
                        *(u8 *)GBA_PTR(0x0200A882u) = 2u;
                        PlaySong(0x3F);
                    } else if (((flags & 4u) && (ev & 0x200u)) ||
                               ((flags & 8u) && (ev & 0x100u)) ||
                               ((flags & 0x10u) && (ev & 8u))) {
                        *(u8 *)GBA_PTR(0x0200A882u) = 0u;
                        if (cur_spr) DestroySprite(cur_spr);
                        if (arr_up) DestroySprite(arr_up);
                        if (arr_dn) DestroySprite(arr_dn);
                        if (arr_pg_up) DestroySprite(arr_pg_up);
                        if (arr_pg_dn) DestroySprite(arr_pg_dn);
                        *prior_sel = 0xFFu;
                        return;
                    }
                }
            }
            if (cur_spr) DestroySprite(cur_spr);
            if (arr_up) DestroySprite(arr_up);
            if (arr_dn) DestroySprite(arr_dn);
            if (arr_pg_up) DestroySprite(arr_pg_up);
            if (arr_pg_dn) DestroySprite(arr_pg_dn);
            *prior_sel = 0xFFu;
            cursor += 3;
            break;
        }
        case 8: /* MENU_YES_NO */ {
            BringWindowToFront(cursor[1]);
            uintptr_t win0 = 0x0200A8A0u;
            s16 wx = *(s16 *)GBA_PTR(win0 + 4u);
            s16 wy = *(s16 *)GBA_PTR(win0 + 6u);
            u16 ww = *(u16 *)GBA_PTR(win0 + 8u);
            u16 wh = *(u16 *)GBA_PTR(win0 + 10u);
            u8 *sel = (u8 *)GBA_PTR(win0 + 0x1Au);
            u32 spr = CreateSprite(0x080ED8F8u, 0x080ED92Cu, 0,
                (s16)((wx - 2 + (ww >> 1)) * 8),
                (s16)((wy + wh - 5) * 8 + (*sel * 16)),
                (u16)(cursor_tile + 0xE), cursor_pal, 0x20, 0);
            RequestWindowRefresh();
            *(u8 *)GBA_PTR(0x0200A882u) = 0;
            while (*(u8 *)GBA_PTR(0x0200A882u) == 0) {
                if (spr) {
                    *(s16 *)GBA_PTR(spr + 6u) = (s16)((wy + wh - 5) * 8 + (*sel * 16));
                }
                YieldTaskForUpdates(1);
                u16 k = *pressed;
                if ((k & 0x40u) && *sel != 0) {
                    (*sel)--;
                    PlaySong(0x40);
                } else if ((k & 0x80u) && *sel == 0) {
                    (*sel)++;
                    PlaySong(0x40);
                } else if (k & 1u) {
                    *(u8 *)GBA_PTR(0x0200A882u) = 1;
                    *(u8 *)GBA_PTR(0x0200A880u) = *sel;
                    PlaySong(0x3E);
                } else if (k & 2u) {
                    *(u8 *)GBA_PTR(0x0200A882u) = 2;
                    PlaySong(0x3F);
                }
            }
            if (spr) DestroySprite(spr);
            cursor += 2;
            break;
        }
        case 9: /* MENU_PRINT_TITLE */ {
            uintptr_t win = GetWindow(cursor[1]);
            u8 *text = cursor + 2;
            if (win) {
                u16 ww = *(u16 *)GBA_PTR(win + 8u);
                u32 frame_base = *(u32 *)GBA_PTR(0x02021664u);
                u16 bg_attr = *(u16 *)GBA_PTR(0x02021668u);
                u32 text_base = *(u32 *)GBA_PTR(0x02021670u);
                u16 *tiles = (u16 *)GBA_PTR(win + 0x1Eu);
                for (u16 i = 1; i + 1 < ww; i++) {
                    u32 tid = tiles[i] & 0x3FFu;
                    if (tid < frame_base || tid >= frame_base + 0x40u) {
                        ReleaseWindowTile((u16)(tid - text_base));
                    }
                    tiles[i] = (u16)((frame_base + 6u) | bg_attr);
                }
                s16 saved_col = *(s16 *)GBA_PTR(win + 12u);
                s16 saved_row = *(s16 *)GBA_PTR(win + 14u);
                u8 saved_color = *(u8 *)GBA_PTR(win + 18u);
                *(s16 *)GBA_PTR(win + 12u) = 0;
                *(s16 *)GBA_PTR(win + 14u) = -1;
                *(u8 *)GBA_PTR(win + 18u) = 0u;
                DrawWindowText(win, (u8 *)GBA_PTR(0x080ED944u));
                u8 *end = DrawWindowText(win, text);
                *(u32 *)GBA_PTR(win) |= 2u;
                *(s16 *)GBA_PTR(win + 12u) = saved_col;
                *(s16 *)GBA_PTR(win + 14u) = saved_row;
                *(u8 *)GBA_PTR(win + 18u) = saved_color;
                cursor = end + 1;
            } else {
                while (*text) text++;
                cursor = text + 1;
            }
            break;
        }
        case 10: /* MENU_CLEAR_TITLE */ {
            uintptr_t win = GetWindow(cursor[1]);
            if (win) {
                u16 ww = *(u16 *)GBA_PTR(win + 8u);
                u32 frame_base = *(u32 *)GBA_PTR(0x02021664u);
                u16 bg_attr = *(u16 *)GBA_PTR(0x02021668u);
                u32 text_base = *(u32 *)GBA_PTR(0x02021670u);
                u16 *tiles = (u16 *)GBA_PTR(win + 0x1Eu);
                for (u16 i = 1; i + 1 < ww; i++) {
                    u32 tid = tiles[i] & 0x3FFu;
                    if (tid < frame_base || tid >= frame_base + 0x40u) {
                        ReleaseWindowTile((u16)(tid - text_base));
                    }
                    tiles[i] = (u16)((frame_base + 6u) | bg_attr);
                }
            }
            cursor += 2;
            break;
        }
        case 11: /* MENU_SET_FRAME_STYLE */ {
            uintptr_t win = GetWindow(cursor[1]);
            if (win) {
                *(u8 *)GBA_PTR(win + 0x18u) = cursor[2];
                if (cursor[2] == 1 || cursor[2] == 3) {
                    *(u8 *)GBA_PTR(win + 0x19u) = 4;
                    *(u8 *)GBA_PTR(win + 0x1Au) = 6;
                } else if (cursor[2] == 0 || cursor[2] == 2) {
                    *(u8 *)GBA_PTR(win + 0x19u) = 0;
                    *(u8 *)GBA_PTR(win + 0x1Au) = 5;
                }
                *(u32 *)GBA_PTR(win) |= 0xAu;
            }
            cursor += 3;
            break;
        }
        case 12: /* MENU_WAIT_CONFIRM */
            for (;;) {
                YieldTaskForUpdates(1);
                if (*pressed & 3u) break;
            }
            PlaySong(0x41);
            YieldTaskForUpdates(1);
            cursor += 1;
            break;
        case 13: /* MENU_CLEAR_RECT */ {
            uintptr_t win = GetWindow(cursor[1]);
            if (win) {
                s32 base_x = cursor[2];
                s32 base_y = cursor[3];
                u16 win_w = *(u16 *)GBA_PTR(win + 8u);
                u32 frame_base = *(u32 *)GBA_PTR(0x02021664u);
                u16 bg_attr = *(u16 *)GBA_PTR(0x02021668u);
                u32 text_base = *(u32 *)GBA_PTR(0x02021670u);
                for (s32 dy = -1; dy <= 6; dy++) {
                    for (s32 dx = -1; dx <= 6; dx++) {
                        s32 tx = base_x + dx;
                        s32 ty = base_y + dy;
                        u32 off = (u32)(tx + ty * (s32)win_w) * 2u + 0x1Eu;
                        u16 *cell = (u16 *)GBA_PTR(win + off);
                        u16 cur = *cell;
                        u32 tile_id = cur & 0x3FFu;
                        if (!(tile_id >= frame_base + 2u && tile_id <= frame_base + 9u)) {
                            if (tile_id < frame_base || tile_id >= frame_base + 0x40u) {
                                ReleaseWindowTile((u16)(tile_id - text_base));
                            }
                        }
                        if (tile_id >= frame_base + 2u && tile_id <= frame_base + 9u) {
                            *cell = (u16)(cur + 0xEu);
                        } else if (dx == -1) {
                            u32 ft = (dy == -1) ? 0x18u : ((dy <= 5) ? 0x1Eu : 0x1Au);
                            *cell = (u16)((frame_base + ft) | bg_attr);
                        } else if (dx <= 5) {
                            if (dy == -1) {
                                *cell = (u16)((frame_base + 0x1Cu) | bg_attr);
                            } else if (dy == 6) {
                                *cell = (u16)((frame_base + 0x1Du) | bg_attr);
                            }
                        } else {
                            u32 ft = (dy == -1) ? 0x19u : ((dy <= 5) ? 0x1Fu : 0x1Bu);
                            *cell = (u16)((frame_base + ft) | bg_attr);
                        }
                    }
                }
                *(u32 *)GBA_PTR(win) |= 2u;
            }
            cursor += 4;
            break;
        }
        default:
            fprintf(stderr, "[RunMenuScript] Unhandled opcode %u at 0x%08X\n",
                    op, (u32)(uintptr_t)cursor);
            return;
        }
    }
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
s32 ExpandShiftJisGlyphTiles(s32 character_code, s32 text_color, s16 *top_tile, s16 *bottom_tile) asm("func_08097A2C");
s32 ExpandShiftJisGlyphTiles(s32 character_code, s32 text_color, s16 *top_tile, s16 *bottom_tile) {
    u32 code = (u16)character_code;
    u32 color_variant = (u8)(ModuloUnsigned32((u8)text_color, 3u) + 1u);
    u32 ranges_addr = 0x087A0A98u;
    u32 range_idx = 0;

    for (; range_idx < 22u; range_idx++) {
        u8 *entry = (u8 *)GBA_PTR(ranges_addr + range_idx * 8u);
        u16 first = *(u16 *)entry;
        u8 count = entry[2];
        if (first <= code && (s32)(first + count) > (s32)code) {
            break;
        }
    }
    if (range_idx == 22u) {
        range_idx = 0;
        code = 0x81A0u;
    }

    u8 *entry = (u8 *)GBA_PTR(ranges_addr + range_idx * 8u);
    u32 glyphs_base = *(u32 *)(entry + 4);
    if (glyphs_base < GBA_ROM_BASE) {
        return 0;
    }
    u8 *glyph_pixels = (u8 *)GBA_PTR(glyphs_base + ((code - *(u16 *)entry) << 5));

    u32 c0 = color_variant << 2;
    u32 c1 = color_variant << 4;
    u32 c2 = color_variant << 6;
    u32 c3 = color_variant << 8;

    s16 *outputs[2] = { top_tile, bottom_tile };
    for (int tile = 0; tile < 2; tile++) {
        s16 *dst = outputs[tile];
        for (int i = 0; i < 16; i++) {
            u32 val = *glyph_pixels++;
            u32 packed = (val & 0x03u) | c0;
            packed |= ((val & 0x0Cu) | c1) << 2;
            packed |= ((val & 0x30u) | c2) << 4;
            packed |= ((val & 0xC0u) | c3) << 6;
            *dst++ = (s16)(u16)packed;
        }
    }
    return 1;
}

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

void UnlockZoidData(s32 id) asm("func_080E5DC4");
void UnlockZoidData(s32 id) { (void)id; }

void AddZoidCoresToInventory(s32 id, s32 qty) asm("func_080E5E0C");
void AddZoidCoresToInventory(s32 id, s32 qty) { (void)id; (void)qty; }

s32 UpdatePilotAbilities(void *pilot, u8 rebuild_all) asm("func_080E705C");
s32 UpdatePilotAbilities(void *pilot, u8 rebuild_all) {
    (void)pilot;
    (void)rebuild_all;
    *(volatile u8 *)GBA_PTR(0x02032E20u) = 0;
    return 0;
}

/* Replaced stubs: now using real RunPlayerNameEntry from ui/run_player_name_entry.c */
extern void DrawAppendedWindowTextItem(uintptr_t window) asm("func_0809885C");

extern u8 CountEncodedTextGlyphs(uintptr_t data) asm("func_08098B58");

void ReplaceWindowTextItem(s32 window_id, s32 item_index, u8 *text) asm("func_080989EC");
void ReplaceWindowTextItem(s32 window_id, s32 item_index, u8 *text) {
    u8 wid = (u8)window_id;
    u8 idx = (u8)item_index;
    u8 *blk_offs = (u8 *)GBA_PTR(0x0200DE90u + (u32)wid * 0xD2u);
    u8 *blks = (u8 *)GBA_PTR(0x0200E6CEu + (u32)wid * 0x1E5Au);
    u8 *dst = blks + (u32)blk_offs[idx] * 0x25u;
    u32 len = 0u;
    while (text[0] != 0u) {
        u8 ch = text[0];
        dst[len++] = *text++;
        if (ch == 1u) {
            dst[len++] = *text++;
        }
    }
    dst[len] = 0u;
    uintptr_t win = GetWindow(wid);
    if (win) {
        u8 top_item = *(u8 *)GBA_PTR(win + 20u);
        s32 vis_rows = ((s32)*(u16 *)GBA_PTR(win + 10u) - 2) >> 1;
        if (idx >= top_item && (s32)idx < (s32)top_item + vis_rows) {
            s16 saved_col = *(s16 *)GBA_PTR(win + 12u);
            s16 saved_row = *(s16 *)GBA_PTR(win + 14u);
            *(s16 *)GBA_PTR(win + 12u) = 0;
            *(s16 *)GBA_PTR(win + 14u) = (s16)((idx - top_item) * 2);
            u8 slot = *(u8 *)GBA_PTR(win + 19u);
            u8 *item_txt = (u8 *)GBA_PTR(0x0200E6CEu + (u32)slot * 0x1E5Au +
                (u32)*(u8 *)GBA_PTR(0x0200DE90u + (u32)slot * 0xD2u + idx) * 0x25u);
            DrawWindowText(win, item_txt);
            u8 glyphs = CountEncodedTextGlyphs((uintptr_t)item_txt);
            u16 ww = *(u16 *)GBA_PTR(win + 8u);
            while ((s32)glyphs < (s32)ww - 2) {
                DrawWindowText(win, (u8 *)GBA_PTR(0x080ED940u));
                glyphs++;
            }
            *(s16 *)GBA_PTR(win + 12u) = saved_col;
            *(s16 *)GBA_PTR(win + 14u) = saved_row;
            *(u32 *)GBA_PTR(win) |= 2u;
        }
    }
}

void DestroyScrollingTextWindowArrows(void) asm("func_080E2F30");
void DestroyScrollingTextWindowArrows(void) {
    u32 *arrows = (u32 *)GBA_PTR(0x02032E68u);
    if (arrows[0]) DestroySprite(arrows[0]);
    if (arrows[1]) DestroySprite(arrows[1]);
}

void ClearWindowTextList(u8 window_id) asm("func_08098834");
void ClearWindowTextList(u8 window_id) {
    u8 *item_counts = (u8 *)GBA_PTR(0x0200E6C4u);
    u8 *block_offsets = (u8 *)GBA_PTR(0x0200DE90u);
    item_counts[window_id] = 0;
    block_offsets[(u32)window_id * 210u] = 0;
    ClearWindow(window_id);
}

void PrintWindowTextAt(uintptr_t text, u8 text_color, u8 window_id, u16 column, u16 row) asm("func_080981F0");
void PrintWindowTextAt(uintptr_t text, u8 text_color, u8 window_id, u16 column, u16 row) {
    uintptr_t window = GetWindow(window_id);
    if (!window) {
        return;
    }
    *(u16 *)GBA_PTR(window + 0x0Cu) = column;
    *(u16 *)GBA_PTR(window + 0x0Eu) = row;
    *(u8 *)GBA_PTR(window + 0x12u) = text_color;
    DrawWindowText(window, (u8 *)text);
    *(s32 *)GBA_PTR(window) |= 2; /* WINDOW_FLAG_TILEMAP_DIRTY */
    BringWindowToFront(window_id);
}

void AppendWindowTextItem(s32 window_id, u8 *text) asm("func_080988C8");
void AppendWindowTextItem(s32 window_id, u8 *text) {
    u8 *block_offsets = (u8 *)GBA_PTR(0x0200DE90u);
    u8 *item_counts = (u8 *)GBA_PTR(0x0200E6C4u);
    u8 *text_blocks = (u8 *)GBA_PTR(0x0200E6CEu);
    u8 wid = (u8)window_id;
    u8 byte_count = 0;
    u32 lookup_bank_offset = (u32)wid * 210u;
    u32 text_bank_offset = (u32)wid * (210u * 37u);
    u8 *cursor = text;

    if (*cursor != 0) {
        do {
            u32 lookup_idx = (u32)item_counts[wid] + lookup_bank_offset;
            u32 dst = (u32)block_offsets[lookup_idx] * 37u + byte_count + text_bank_offset;
            text_blocks[dst] = *cursor;
            if (*cursor == 1 || *cursor == 2) {
                cursor++;
                byte_count++;
                dst = (u32)block_offsets[lookup_idx] * 37u + byte_count + text_bank_offset;
                text_blocks[dst] = *cursor;
            }
            cursor++;
            byte_count++;
        } while (*cursor != 0);
    }

    u32 cur_idx = item_counts[wid];
    u32 lookup_idx = cur_idx + lookup_bank_offset;
    u32 dst = (u32)block_offsets[lookup_idx] * 37u + byte_count + text_bank_offset;
    text_blocks[dst] = 0;

    u8 advance = (byte_count <= 0x24u) ? 1u : 2u;
    block_offsets[lookup_idx + 1u] = (u8)(block_offsets[lookup_idx] + advance);

    uintptr_t window = GetWindow(wid);
    DrawAppendedWindowTextItem(window);
    item_counts[wid] += 1;
    if (window) {
        *(s32 *)GBA_PTR(window) |= 2;
    }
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
