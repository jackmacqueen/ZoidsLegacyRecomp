/*
 * Native C shim for Pause Menu (GAME_MODE_PAUSE_MENU = 4) and temporary stubs
 * for pause submenus until each submenu is linked.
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

extern void PlaySong(s32 song_id) asm("func_08092E84");
extern s32 WriteSaveBlock0(void) asm("func_08094098");
extern s32 WriteSaveBlock1(void) asm("func_080940AC");
extern s32 WriteSaveBlock2(void) asm("func_080940C0");
extern s32 WriteSaveBlock3(void) asm("func_080940D4");
extern s32 WriteSaveBlock4(void) asm("func_080940E8");
extern s32 WriteSaveBlock5(void) asm("func_080940FC");
extern void ClearSpritePools(void) asm("func_08094330");
extern u32 CreateSprite(u32 frames, u32 anims, u16 anim_id, s32 x, s32 y,
                        u16 tile_offset, u16 palette_bank, s32 flags, s32 param) asm("func_08094484");
extern void DestroySprite(u32 sprite) asm("func_08094554");
extern void SetSpriteAnimation(u32 sprite, u8 anim_id) asm("func_08094564");
extern void DisableDisplayWindows(void) asm("func_0809534C");
extern void ConfigureDisplayWindows(s32 w0, s32 w1, s32 w2, s32 w3,
                                    s32 w4, s32 w5, s32 in_layers, s32 out_layers) asm("func_0809538C");
extern void StartScreenTransition(s32 kind, s32 duration) asm("func_08096308");
extern s32 IsScreenTransitionComplete(void) asm("func_0809669C");
extern void InitializeWindowGraphics(s32 bg_idx, s32 char_block, s32 text_tile_off, s32 text_tile_cnt,
                                     s32 frame_tile_off, s32 screen_block, s32 frame_pal, s32 text_pal,
                                     s32 cursor_tile_off, s32 cursor_pal) asm("func_08096FBC");
extern void ResetMenuKeyRepeat(void) asm("func_08096F3C");
extern uintptr_t GetWindow(s32 slot) asm("func_0809716C");
extern void BringWindowToFront(u8 slot) asm("func_080971AC");
extern void RequestWindowRefresh(void) asm("func_080972C8");
extern void SetWindowTextPosition(s32 win_id, u16 col, u16 row) asm("func_080981D0");
extern void PrintWindowTextAt(uintptr_t text, u8 text_color, u8 window_id, u16 column, u16 row) asm("func_080981F0");
extern void PrintWindowText(uintptr_t text, u8 text_color, u8 window_id) asm("func_08098248");
extern u8 *DrawWindowText(uintptr_t win, uintptr_t text) asm("func_08097DA8");
extern void FormatNumberText(s32 value, s32 digit_width, s32 format_flags, u32 dest_addr) asm("func_08098284");
extern void ClearWindow(u8 win_id) asm("func_080986B4");
extern u8 CountEncodedTextGlyphs(uintptr_t data) asm("func_08098B58");
extern void RunMenuScript(uintptr_t script_addr) asm("func_08098BB4");
extern void QueueZoidIconGraphics(u8 zoid_id, u8 pal_var, s32 tile_off, s32 pal_bank, u32 work_buf) asm("func_0809A52C");
extern void LoadMenuGradientBackground(s32 bg_idx, s32 char_block, s32 screen_block, s32 pal_a, s32 pal_b) asm("func_0809AB44");
extern void DrawPartyHitPointList(void) asm("func_080AC0C8");
extern void AppendZoidModelSelectionRows(s32 win_id) asm("func_080AC6B8");
extern void AppendZoidCoreInventoryRows(s32 win_id) asm("func_080AC6FC");
extern void BuildPlayerRecoveryItemSelection(void) asm("func_080B654C");
extern void BuildPlayerZoidCoreSelection(void) asm("func_080B6728");
extern void CopyBytes(void *dst, const void *src, s32 len) asm("func_080ED038");
extern void CopyString(void *dst, const void *src) asm("func_080ED128");
extern void AppendString(void *dst, const void *src) asm("func_08099F5C");
extern s32 ScaleByPercent(s32 val, s32 pct) asm("func_080E522C");
extern s32 FindAbilityValue(void *pilot, s32 ability_id, s32 param) asm("func_080E74F0");
extern s32 DivideSigned32(s32 a, s32 b) asm("func_080ECD98");
extern void BiosLz77ToVram(uintptr_t src, uintptr_t dst) asm("func_080ECD34");
extern void ClearWindowTextList(u8 win_id) asm("func_08098834");
extern void AppendWindowTextItem(s32 win_id, uintptr_t text_addr) asm("func_080988C8");
extern void BuildFilteredPlayerZoidSelection(u16 req_flags, u16 excl_flags, s32 group_id) asm("func_080B61C8");
extern void AppendPlayerZoidSelectionRows(u8 win_id, u16 reject_filters) asm("func_080AC214");
extern void BuildTeamFirstPlayerPilotSelection(void) asm("func_080B63C4");
extern void AppendPlayerPilotSelectionRows(s32 win_id, s32 reject_filters, s32 excl_pilot_id) asm("func_080AC3B8");
extern void BuildPlayerEquipmentSelection(void) asm("func_080B65A4");
extern void AppendRecoveryItemInventoryRows(u8 win_id) asm("func_080AC7BC");
extern void DrawPlayerTeamZoidNames(void) asm("func_080B339C");
extern void DrawPlayerZoidTeamDetails(uintptr_t zoid_record, u8 empty_slot_size_limit) asm("func_080B3410");
extern uintptr_t GetPilotDisplayName(u8 pilot_id) asm("func_080E7B64");
extern void ApplyRecoveryItem(s32 kind, void *unit, s32 side, s32 slot);
extern void SubtractRecoveryItemsFromInventory(u8 item_id, s32 qty) asm("func_080E5D98");
extern void EquipPlayerZoid(u8 eq_id, u8 zoid_slot, u8 eq_slot) asm("func_080E5EFC");
extern void AssignPlayerPilotToZoid(u8 pilot_slot, u8 zoid_slot) asm("func_080E6FA0");
extern s32 AssignZoidToPlayerTeam(s32 team_slot, s32 zoid_slot) asm("func_080E5FA8");
extern s32 RemoveZoidFromPlayerTeam(s32 team_slot) asm("func_080E6020");
extern void RemoveBattleEffect(u32 side_arg, u32 unit_slot_arg, u32 effect_slot_arg);
void RemoveBattleEffect_gba(u32 side_arg, u32 unit_slot_arg, u32 effect_slot_arg) asm("func_080BF514");
void RemoveBattleEffect_gba(u32 side_arg, u32 unit_slot_arg, u32 effect_slot_arg) {
    RemoveBattleEffect(side_arg, unit_slot_arg, effect_slot_arg);
}

extern void YieldTaskForUpdates(u16 frames) asm("func_080ED17C");

void PrintWindowNumber(s32 value, u8 digit_width, u8 text_color, u8 format_flags, s32 window_id) asm("func_080984C4");
void PrintWindowNumber(s32 value, u8 digit_width, u8 text_color, u8 format_flags, s32 window_id) {
    FormatNumberText(value, digit_width, format_flags, 0x02021676u);
    uintptr_t window = GetWindow((u8)window_id);
    if (window) {
        *(u8 *)GBA_PTR(window + 18u) = text_color;
        DrawWindowText(window, 0x02021676u);
        *(u32 *)GBA_PTR(window) |= 2u;
        BringWindowToFront((u8)window_id);
    }
}

void PrintWindowNumberAt(s32 value, u8 digit_width, u8 text_color, u8 format_flags,
                         u8 window_id, u16 column, u16 row) asm("func_0809844C");
void PrintWindowNumberAt(s32 value, u8 digit_width, u8 text_color, u8 format_flags,
                         u8 window_id, u16 column, u16 row) {
    FormatNumberText(value, digit_width, format_flags, 0x02021676u);
    uintptr_t window = GetWindow(window_id);
    if (window) {
        *(u16 *)GBA_PTR(window + 12u) = column;
        *(u16 *)GBA_PTR(window + 14u) = row;
        *(u8 *)GBA_PTR(window + 18u) = text_color;
        DrawWindowText(window, 0x02021676u);
        *(u32 *)GBA_PTR(window) |= 2u;
        BringWindowToFront(window_id);
    }
}

/* --------------------------------------------------------------------------
 * Status Menu Helpers (32-bit EWRAM sprite slots & weapon modifier math)
 * -------------------------------------------------------------------------- */
void CreatePlayerSelectionStatusSprites(s32 visible_rows, s32 marker_column, s32 first_row) asm("func_080ACA8C");
void CreatePlayerSelectionStatusSprites(s32 visible_rows, s32 marker_column, s32 first_row) {
    u32 count = (u8)visible_rows;
    s16 col = (s16)marker_column;
    s16 row = (s16)first_row;
    u32 *team_sprites = (u32 *)GBA_PTR(0x02032A88u);
    u32 *new_sprites = (u32 *)GBA_PTR(0x02032AA8u);
    for (u32 i = 0; i < count; i++) {
        s32 y = row * 8 + (s32)i * 16;
        team_sprites[i] = CreateSprite(0x081053C4u, 0x081053D0u, 0, col * 8, y, 0x2C2, 15, 0x108, 0);
        new_sprites[i] = CreateSprite(0x081053ECu, 0x081053F8u, 0, (col - 1) * 8, y, 0x2C4, 15, 0x00200108, 0);
    }
}

void HidePlayerSelectionStatusSprites(u8 visible_rows) asm("func_080ACB5C");
void HidePlayerSelectionStatusSprites(u8 visible_rows) {
    u32 *team_sprites = (u32 *)GBA_PTR(0x02032A88u);
    u32 *new_sprites = (u32 *)GBA_PTR(0x02032AA8u);
    for (u8 i = 0; i < visible_rows; i++) {
        if (team_sprites[i]) *(u32 *)GBA_PTR(team_sprites[i]) |= 0x20000u;
        if (new_sprites[i]) *(u32 *)GBA_PTR(new_sprites[i]) |= 0x20000u;
    }
}

void DestroyPlayerSelectionStatusSprites(u8 visible_rows) asm("func_080ACBA0");
void DestroyPlayerSelectionStatusSprites(u8 visible_rows) {
    u32 *team_sprites = (u32 *)GBA_PTR(0x02032A88u);
    u32 *new_sprites = (u32 *)GBA_PTR(0x02032AA8u);
    for (u8 i = 0; i < visible_rows; i++) {
        if (team_sprites[i]) { DestroySprite(team_sprites[i]); team_sprites[i] = 0u; }
        if (new_sprites[i]) { DestroySprite(new_sprites[i]); new_sprites[i] = 0u; }
    }
}

static void update_selection_status_sprites(s32 visible_rows, s32 first_visible_index,
                                            u32 count_addr, u32 slots_addr,
                                            u32 records_addr, u32 record_stride, u32 flags_off) {
    u32 rows = (u8)visible_rows;
    s32 first = (s16)first_visible_index;
    u8 sel_count = *(const u8 *)GBA_PTR(count_addr);
    const u8 *sel_slots = (const u8 *)GBA_PTR(slots_addr);
    u32 *team_sprites = (u32 *)GBA_PTR(0x02032A88u);
    u32 *new_sprites = (u32 *)GBA_PTR(0x02032AA8u);
    for (u32 i = 0; i < rows; i++) {
        s32 idx = first + (s32)i;
        if (idx >= 0 && idx < (s32)sel_count) {
            u16 flags = *(const u16 *)GBA_PTR(records_addr + (u32)sel_slots[idx] * record_stride + flags_off);
            if (team_sprites[i]) {
                if (flags & 0x04u) *(u32 *)GBA_PTR(team_sprites[i]) &= ~0x20000u;
                else *(u32 *)GBA_PTR(team_sprites[i]) |= 0x20000u;
            }
            if (new_sprites[i]) {
                if (flags & 0x01u) *(u32 *)GBA_PTR(new_sprites[i]) &= ~0x20000u;
                else *(u32 *)GBA_PTR(new_sprites[i]) |= 0x20000u;
            }
        } else {
            if (team_sprites[i]) *(u32 *)GBA_PTR(team_sprites[i]) |= 0x20000u;
            if (new_sprites[i]) *(u32 *)GBA_PTR(new_sprites[i]) |= 0x20000u;
        }
    }
}

void UpdateZoidSelectionStatusSprites(s32 visible_rows, s32 first_visible_index) asm("func_080ACBDC");
void UpdateZoidSelectionStatusSprites(s32 visible_rows, s32 first_visible_index) {
    update_selection_status_sprites(visible_rows, first_visible_index, 0x02032272u, 0x020321A4u, 0x020218E8u, 0x70u, 8u);
}

void UpdatePilotSelectionStatusSprites(s32 visible_rows, s32 first_visible_index) asm("func_080ACCC4");
void UpdatePilotSelectionStatusSprites(s32 visible_rows, s32 first_visible_index) {
    update_selection_status_sprites(visible_rows, first_visible_index, 0x020322A7u, 0x02032273u, 0x02027378u, 0x40u, 2u);
}

void ApplyPilotWeaponModifiers(void *unit_arg, void *pilot_arg, void *aux_arg, u32 eq_id, void *wstats_arg) asm("func_080E6994");
void ApplyPilotWeaponModifiers(void *unit_arg, void *pilot_arg, void *aux_arg, u32 eq_id, void *wstats_arg) {
    (void)eq_id;
    u8 *unit = (u8 *)unit_arg;
    u8 *pilot = (u8 *)pilot_arg;
    u8 *aux = (u8 *)aux_arg;
    u8 *ws = (u8 *)wstats_arg;
    if (!pilot || (*(u16 *)(ws + 2) & 1u)) return;

    u8 eff_lvl = pilot[0x30];
    s32 w_flags = *(s32 *)(ws + 4);
    if ((s16)FindAbilityValue(pilot, 3, unit[0]) != 0) eff_lvl += 5;
    if ((s16)FindAbilityValue(pilot, 4, unit[0]) != 0) eff_lvl += 10;
    if ((s16)FindAbilityValue(pilot, 5, unit[0]) != 0) eff_lvl += 20;
    if (aux) eff_lvl += aux[0x28];
    if (eff_lvl > 99u) eff_lvl = 99u;

    s16 acc_bonus = *(s16 *)(pilot + 0x3A);
    static const s8 acc_ids[] = { -23, -24, 33, -25, -26, -27, -28, -29, -30, 34, 35, 36, 37, 38, 39 };
    for (u32 i = 0; i < sizeof(acc_ids) / sizeof(acc_ids[0]); i++) {
        s32 id = acc_ids[i] < 0 ? -acc_ids[i] : acc_ids[i];
        s32 d = FindAbilityValue(pilot, id, w_flags);
        acc_bonus = (s16)(acc_ids[i] < 0 ? (acc_bonus - d) : (acc_bonus + d));
    }
    *(s16 *)(ws + 0xC) = (s16)(*(s16 *)(ws + 0xC) + ScaleByPercent(*(s16 *)(ws + 0xC), acc_bonus));
    if (eff_lvl < unit[0x39]) {
        *(s16 *)(ws + 0xC) = (s16)DivideSigned32((s32)*(s16 *)(ws + 0xC) * eff_lvl, unit[0x39]);
    }
    if (aux) {
        *(s16 *)(ws + 0xA) = (s16)(*(s16 *)(ws + 0xA) + ScaleByPercent(*(s16 *)(ws + 0xA), *(s16 *)(aux + 0x2C)));
    }
    if (*(s16 *)(ws + 0x10) != 0) {
        static const u8 ep_ids[] = { 6, 7, 8, 9, 10, 11 };
        static const u8 ep_pcts[] = { 90, 70, 50, 90, 70, 50 };
        for (u32 i = 0; i < 6; i++) {
            if ((s16)FindAbilityValue(pilot, ep_ids[i], w_flags) != 0) {
                *(s16 *)(ws + 0x10) = (s16)ScaleByPercent(*(s16 *)(ws + 0x10), ep_pcts[i]);
            }
        }
        if (*(s16 *)(ws + 0x10) == 0) *(s16 *)(ws + 0x10) = 1;
    }
    if (*(s16 *)(ws + 0xA) > 9999) *(s16 *)(ws + 0xA) = 9999;
    if (*(s16 *)(ws + 0xC) > *(s16 *)(ws + 0xE)) *(s16 *)(ws + 0xC) = *(s16 *)(ws + 0xE);
}

/* --------------------------------------------------------------------------
 * Submenu stubs (return immediately back to the Pause Menu)
 * -------------------------------------------------------------------------- */
extern void RunPlayerStatusMenu(void) asm("func_080ADD38");

s32 RunRecoveryItemMenu(void) asm("func_080AF924");
s32 RunRecoveryItemMenu(void) {
    RunMenuScript(0x08001CB7u);
    for (;;) {
        ClearWindowTextList(3);
        BuildPlayerRecoveryItemSelection();
        u8 item_count = *(volatile u8 *)GBA_PTR(0x020322B1u);
        if (item_count == 0u) {
            PlaySong(0x58);
            RunMenuScript(0x08001E2Du);
            RunMenuScript(0x08001CEFu);
            return 0;
        }
        AppendRecoveryItemInventoryRows(3);
        RunMenuScript(0x08001CEBu);
        if (*(volatile u8 *)GBA_PTR(0x0200A882u) != 1u) {
            RunMenuScript(0x08001CEFu);
            return 0;
        }
        u8 item_idx = *(volatile u8 *)GBA_PTR(0x0200A880u);
        u8 item_id = ((volatile u8 *)GBA_PTR(0x020322A8u))[item_idx];
        if (item_id >= 1u && item_id <= 4u) {
            RunMenuScript(0x08002071u);
            BuildFilteredPlayerZoidSelection(0, 0, 0);
            AppendPlayerZoidSelectionRows(6, 2);
            CreatePlayerSelectionStatusSprites(7, 1, 1);
            for (;;) {
                RunMenuScript(0x0800209Au);
                if (*(volatile u8 *)GBA_PTR(0x0200A882u) != 1u) {
                    break;
                }
                u8 z_idx = *(volatile u8 *)GBA_PTR(0x0200A880u);
                u8 z_slot = ((volatile u8 *)GBA_PTR(0x020321A4u))[z_idx];
                u8 *zoid = (u8 *)GBA_PTR(0x020218E8u + (u32)z_slot * 0x70u);
                s16 cur_hp = *(s16 *)(zoid + 6);
                s16 max_hp = *(s16 *)(zoid + 0x3Au);
                if (cur_hp >= max_hp) {
                    PlaySong(0x58);
                    continue;
                }
                ApplyRecoveryItem((s32)item_id, zoid, 0, 0);
                SubtractRecoveryItemsFromInventory(item_id, 1);
                ClearWindow(5);
                if (item_id == 1u) {
                    PrintWindowText(0x08106444u, 0, 5);
                } else if (item_id == 2u) {
                    PrintWindowText(0x08106464u, 0, 5);
                } else if (item_id == 3u) {
                    PrintWindowText(0x08106484u, 0, 5);
                } else {
                    PrintWindowNumber((s32)max_hp / 2, 4, 0, 0, 5);
                    PrintWindowText(0x081064A0u, 0, 5);
                }
                uintptr_t zoid_name = *(const u32 *)GBA_PTR(0x087EDD54u + (u32)zoid[0] * 4u);
                PrintWindowText(zoid_name, 2, 5);
                RequestWindowRefresh();
                PlaySong(0x57);
                while ((*(volatile u16 *)GBA_PTR(0x0300000Eu) & 3u) == 0u) {
                    YieldTaskForUpdates(1);
                }
                PlaySong(0x41);
                break;
            }
            RunMenuScript(0x0800209Eu);
            DestroyPlayerSelectionStatusSprites(7);
        } else {
            PlaySong(0x58);
        }
    }
}

extern u8 RunZoidDataMenu_done_anchor;
#undef RunZoidDataMenu_done_anchor

void DrawEquipmentStats(u32 equipment_stats_addr, u8 window_id, u8 layout_id) asm("func_080ACDA8");
void DrawEquipmentStats(u32 equipment_stats_addr, u8 window_id, u8 layout_id) {
    static const u32 layout_scripts[4] = { 0x0800146Eu, 0x08002E2Eu, 0x08006978u, 0x080046B5u };
    if (layout_id < 4u) {
        RunMenuScript(layout_scripts[layout_id]);
    }
    if (equipment_stats_addr == 0u) return;
    const u8 *eq = (const u8 *)GBA_PTR(equipment_stats_addr);
    const u8 *layout = (const u8 *)GBA_PTR(0x087A1E7Fu + (u32)layout_id * 28u);
    PrintWindowNumberAt(*(const s16 *)(eq + 10), 4, 0, 0xA, window_id, layout[2], layout[3]);
    PrintWindowNumberAt(*(const s16 *)(eq + 12), 3, 0, 0xA, window_id, layout[6], layout[7]);
    PrintWindowNumberAt(*(const s16 *)(eq + 18), 3, 0, 0xA, window_id, layout[22], layout[23]);
}

void BuildUnlockedZoidModelSelection(u8 recipe_filter_mode) asm("func_080B65E4");
void BuildUnlockedZoidModelSelection(u8 recipe_filter_mode) {
    const u8 *sort_records = (const u8 *)GBA_PTR(0x087AFCC4u);
    const u8 *shop_records = (const u8 *)GBA_PTR(0x087B1E04u);
    const u32 *unlocked = (const u32 *)GBA_PTR(0x02021858u);
    u8 *selected = (u8 *)GBA_PTR(0x0203237Au);
    u8 *count = (u8 *)GBA_PTR(0x02032411u);
    *count = 0u;

    for (s32 i = 1; i <= 151; i++) {
        if (unlocked[i / 32] & (1u << (i % 32))) {
            u8 base_id = shop_records[i * 12];
            if (recipe_filter_mode == 0u ||
                (recipe_filter_mode == 1u && base_id != 200u && base_id != 201u) ||
                (recipe_filter_mode == 2u && (base_id == 200u || base_id == 201u))) {
                selected[(*count)++] = (u8)i;
            }
        }
    }
    for (s32 i = 0; i < (s32)*count; i++) {
        u8 cur = selected[i];
        const u8 *cur_rec = sort_records + (u32)cur * 0x38u;
        u8 cur_key = cur_rec[0] & 63u;
        s32 prev = i - 1;
        while (prev >= 0) {
            u8 ear = selected[prev];
            const u8 *ear_rec = sort_records + (u32)ear * 0x38u;
            u8 ear_key = ear_rec[0] & 63u;
            if (cur_key < ear_key || (cur_key == ear_key && cur_rec[1] < ear_rec[1])) {
                selected[prev + 1] = ear;
                prev--;
            } else {
                break;
            }
        }
        selected[prev + 1] = cur;
    }
}

static void print_padded_name(u8 wid, const void *text, u8 target_cols) {
    u8 cols = CountEncodedTextGlyphs((uintptr_t)text);
    for (u8 c = 0; c < target_cols - cols && cols < target_cols; c++) {
        PrintWindowText(0x081061C4u, 0, wid);
    }
    PrintWindowText((uintptr_t)text, 0, wid);
}

void DrawZoidDevelopmentRequirements(u32 recipe_addr, s32 window_id) asm("func_080AC87C");
void DrawZoidDevelopmentRequirements(u32 recipe_addr, s32 window_id) {
    const u8 *recipe = (const u8 *)GBA_PTR(recipe_addr);
    u8 wid = (u8)window_id;
    const u32 *zoid_names = (const u32 *)GBA_PTR(0x087EDF90u); /* wait: check gZoidNameTable via extern */
    (void)zoid_names;
    extern u32 gZoidNameTable[];
    const u32 *core_names = (const u32 *)GBA_PTR(0x087EEE60u);
    u8 *buf = (u8 *)GBA_PTR(0x02030564u);

    SetWindowTextPosition(wid, 0, 2);
    u8 base_id = recipe[0];
    if (base_id <= 151u) {
        CopyString(buf, (const void *)GBA_PTR(gZoidNameTable[base_id]));
    } else if (base_id == 200u) {
        CopyBytes(buf, (const void *)GBA_PTR(0x081061C8u), 0x1B);
    } else if (base_id == 201u) {
        CopyBytes(buf, (const void *)GBA_PTR(0x081061E4u), 0x17);
    }
    print_padded_name(wid, buf, 13);

    SetWindowTextPosition(wid, 0, 6);
    if (recipe[1] == 0u && recipe[2] == 0u) {
        PrintWindowText(0x08106200u, 0, wid);
    } else if (recipe[1] != 0u) {
        print_padded_name(wid, GBA_PTR(core_names[recipe[1]]), 13);
        SetWindowTextPosition(wid, 0, 8);
        if (recipe[2] != 0u) {
            print_padded_name(wid, GBA_PTR(core_names[recipe[2]]), 13);
        } else {
            PrintWindowText(0x08106210u, 0, wid);
        }
    } else {
        print_padded_name(wid, GBA_PTR(core_names[recipe[2]]), 13);
        PrintWindowTextAt(0x08106210u, 0, wid, 0, 8);
    }
    PrintWindowNumberAt(*(const s32 *)(recipe + 4), 7, 0, 2, wid, 5, 10);
    if (base_id == 200u || base_id == 201u) {
        PrintWindowTextAt(0x08106224u, 1, wid, 0, 12);
    } else {
        PrintWindowTextAt(0x08106210u, 1, wid, 0, 12);
    }
}

u8 ShowZoidModelStatsAndEquipment(u32 base_record_addr, u8 play_confirmation_sound) asm("func_080B0354");
u8 ShowZoidModelStatsAndEquipment(u32 base_record_addr, u8 play_confirmation_sound) {
    extern u32 gZoidNameTable[];
    const u32 *eq_names = (const u32 *)GBA_PTR(0x087EE170u);
    const u8 *base = (const u8 *)GBA_PTR(base_record_addr);
    const u8 *eq_cat = (const u8 *)GBA_PTR(0x087B2524u);
    const u8 *zoid_sel = (const u8 *)GBA_PTR(0x0203237Au);
    volatile u16 *pressed = (volatile u16 *)GBA_PTR(0x0300000Eu);
    volatile u16 *rep_keys = (volatile u16 *)GBA_PTR(0x03006034u);

    u32 state = 0u;
    s32 done = 0;
    u32 spr_cur = 0u, spr_icon = 0u, spr_a = 0u, spr_b = 0u;

    while (done == 0) {
        if (state == 0u) {
            RunMenuScript(0x08000FB3u);
            u8 sel = *(volatile u8 *)GBA_PTR(0x0200A880u);
            PrintWindowTextAt(gZoidNameTable[zoid_sel[sel]], 0, 1, 0, 0);
            PrintWindowNumberAt(*(const s16 *)(base + 4), 4, 0, 0xA, 0, 4, 0);
            PrintWindowNumberAt(*(const s16 *)(base + 4), 4, 0, 0xA, 0, 9, 0);
            PrintWindowNumberAt(*(const s16 *)(base + 8), 4, 0, 0xA, 0, 9, 1);
            PrintWindowNumberAt(*(const s16 *)(base + 10), 4, 0, 0xA, 0, 4, 2);
            PrintWindowNumberAt(*(const s16 *)(base + 12), 4, 0, 0xA, 0, 4, 4);
            PrintWindowNumberAt(*(const s16 *)(base + 14), 4, 0, 0xA, 0, 4, 5);
            PrintWindowNumberAt(*(const s16 *)(base + 12) + *(const s16 *)(base + 20), 4, 0, 0xA, 0, 4, 6);
            PrintWindowNumberAt(*(const s16 *)(base + 16), 4, 0, 0xA, 0, 4, 8);
            PrintWindowNumberAt(*(const s16 *)(base + 18), 4, 0, 0xA, 0, 4, 9);
            PrintWindowNumberAt(*(const s16 *)(base + 6), 4, 0, 0xA, 0, 4, 10);
            PrintWindowNumberAt(*(const s16 *)(base + 20), 4, 0, 0xA, 0, 4, 12);
            PrintWindowNumberAt((s16)base[3], 4, 0, 0xA, 0, 4, 14);
            PrintWindowNumberAt(0, 4, 0, 0xA, 0, 4, 15);

            s32 eq_wt = 0;
            for (u32 s = 0; s < 4u; s++) {
                u16 eid = *(const u16 *)(base + 0x1Au + s * 4u);
                eq_wt += *(const s16 *)(eq_cat + (u32)eid * 0x18u + 0x12u);
            }
            PrintWindowNumberAt(eq_wt, 4, 0, 0xA, 0, 4, 16);
            PrintWindowNumberAt(*(const s16 *)(base + 0x16u), 4, 0, 0xA, 0, 9, 16);
            if (base[2] <= 4u) {
                static const u32 size_txt[5] = { 0x08106360u, 0x08106364u, 0x08106368u, 0x0810636Cu, 0x08106370u };
                PrintWindowTextAt(size_txt[base[2]], 0, 0, 6, 17);
            }

            const u8 *row_y = (const u8 *)GBA_PTR(0x087A1DB8u);
            spr_cur = CreateSprite(0x080ED830u, 0x080ED864u, 0, 0, row_y[0], 0x3EE, 0xF, 0x20, 0);
            spr_a = CreateSprite(0x08105A20u, 0x08105A2Cu, 0, 0xD8, 0x98, 0x343, 0xF, 8, 0);
            spr_b = CreateSprite(0x08105A70u, 0x08105A7Cu, 0, 0xA8, 0x98, 0x346, 0xF, 8, 0);
            QueueZoidIconGraphics(zoid_sel[sel], 0, 0, 0, 0x02002880u);
            spr_icon = CreateSprite(0x0821024Cu, 0x08210258u, 0, 0xB4, 0x58, 0, 0, 8, 0);
            state = 0x10u;
        } else if (state == 0x10u) {
            ResetMenuKeyRepeat();
            u8 idx = 0u, prev = 1u;
            const u32 *desc_scripts = (const u32 *)GBA_PTR(0x087A1D80u);
            const u8 *row_y = (const u8 *)GBA_PTR(0x087A1DB8u);
            for (;;) {
                if (idx != prev) {
                    RunMenuScript(desc_scripts[idx]);
                    RequestWindowRefresh();
                    if (spr_cur) *(u16 *)GBA_PTR(spr_cur + 6u) = row_y[idx];
                    prev = idx;
                }
                YieldTaskForUpdates(1);
                if ((*rep_keys & 0x40u) && idx > 0u) { idx--; PlaySong(0x40); }
                if ((*rep_keys & 0x80u) && idx <= 12u) { idx++; PlaySong(0x40); }
                if (*pressed & 3u) break;
            }
            if (spr_cur) { DestroySprite(spr_cur); spr_cur = 0u; }
            if (spr_a) { DestroySprite(spr_a); spr_a = 0u; }
            if (spr_b) { DestroySprite(spr_b); spr_b = 0u; }
            if (*pressed & 1u) {
                PlaySong(0x3E);
                state = 0x1000u;
            } else {
                RunMenuScript(0x080014D0u);
                if (spr_icon) { DestroySprite(spr_icon); spr_icon = 0u; }
                done = 1;
                PlaySong(0x3F);
            }
        } else if (state == 0x1000u) {
            RunMenuScript(0x08001420u);
            for (u32 slot = 0; slot < 8u; slot++) {
                u16 row = (u16)(slot * 2u + 1u + (slot > 3u ? 1u : 0u));
                u16 eid = *(const u16 *)(base + 0x1Au + slot * 4u);
                PrintWindowTextAt(eq_names[eid], 0, 0, 3, row);
                if (eid != 0u) {
                    const u8 *rec = eq_cat + (u32)eid * 0x18u;
                    if ((*(const u16 *)(rec + 2) & 1u) == 0u) {
                        u32 flags = *(const u32 *)(rec + 4);
                        PrintWindowTextAt((flags & 16u) ? 0x08106378u : 0x08106374u, 0, 0, 1, row);
                    }
                }
            }
            const u8 *row_y = (const u8 *)GBA_PTR(0x087A1DC6u);
            spr_cur = CreateSprite(0x080ED8F8u, 0x080ED92Cu, 0, 0, row_y[0], 0x3F4, 0xF, 0x20, 0);
            spr_a = CreateSprite(0x08105AC0u, 0x08105ACCu, 0, 0xD0, 0x98, 0x34C, 0xF, 8, 0);
            state = 0x1010u;
        } else if (state == 0x1010u) {
            ResetMenuKeyRepeat();
            u8 idx = 0u, prev = 1u;
            const u8 *row_y = (const u8 *)GBA_PTR(0x087A1DC6u);
            for (;;) {
                if (idx != prev) {
                    u16 eid = *(const u16 *)(base + 0x1Au + (u32)idx * 4u);
                    if (eid != 0u) {
                        DrawEquipmentStats(0x087B2524u + (u32)eid * 0x18u, 2, 0);
                    } else {
                        RunMenuScript(0x080014CBu);
                    }
                    RequestWindowRefresh();
                    if (spr_cur) *(u16 *)GBA_PTR(spr_cur + 6u) = row_y[idx];
                    prev = idx;
                }
                YieldTaskForUpdates(1);
                if ((*rep_keys & 0x40u) && idx > 0u) { idx--; PlaySong(0x40); }
                if ((*rep_keys & 0x80u) && idx <= 6u) { idx++; PlaySong(0x40); }
                if (*pressed & 3u) break;
            }
            if (spr_cur) { DestroySprite(spr_cur); spr_cur = 0u; }
            if (spr_icon) { DestroySprite(spr_icon); spr_icon = 0u; }
            if (spr_a) { DestroySprite(spr_a); spr_a = 0u; }
            RunMenuScript(0x080014D0u);
            if (*pressed & 1u) {
                done = 2;
                PlaySong(play_confirmation_sound ? 0x3E : 0x3F);
            } else {
                done = 1;
                PlaySong(0x3F);
            }
        }
    }
    return (u8)(done - 1);
}

void RunZoidDataMenu(void) asm("func_080B0980");
void RunZoidDataMenu(void) {
    u32 state = 0u;
    s32 done = 0;
    u8 model_sel = 0u;
    u8 core_sel = 0u;
    u32 spr_hdr = 0u, spr_btn = 0u;
    const u8 *zoid_ids = (const u8 *)GBA_PTR(0x0203237Au);
    const u8 *core_ids = (const u8 *)GBA_PTR(0x02032412u);
    const u32 *core_names = (const u32 *)GBA_PTR(0x087EEFC8u);
    volatile u16 *pressed = (volatile u16 *)GBA_PTR(0x0300000Eu);

    while (done == 0) {
        if (state == 0u) {
            RunMenuScript(0x080020A3u);
            BuildUnlockedZoidModelSelection(0);
            AppendZoidModelSelectionRows(3);
            BuildPlayerZoidCoreSelection();
            AppendZoidCoreInventoryRows(5);
            spr_hdr = CreateSprite(0x0810580Cu, 0x08105838u, 0, 0, 4, 0x2F0, 0xF, 0x20, 0);
            core_sel = 0u;
            model_sel = 0u;
            state = 0x1000u;
        } else if (state == 0x1000u) {
            if (*(volatile u8 *)GBA_PTR(0x02032411u) != 0u) {
                spr_btn = CreateSprite(0x08105A20u, 0x08105A2Cu, 0, 0xD8, 0x98, 0x343, 0xF, 8, 0);
                state = 0x1100u;
            } else {
                spr_btn = CreateSprite(0x08105AC0u, 0x08105ACCu, 0, 0xD0, 0x98, 0x34C, 0xF, 8, 0);
                state = 0x1200u;
            }
        } else if (state == 0x1100u) {
            DrawZoidDevelopmentRequirements(0x087B1E04u + (u32)zoid_ids[model_sel] * 0xCu, 4);
            RunMenuScript(0x08002123u);
            model_sel = *(volatile u8 *)GBA_PTR(0x0200A880u);
            u8 act = *(volatile u8 *)GBA_PTR(0x0200A882u);
            if (act == 0u) {
                if (*(volatile u16 *)GBA_PTR(0x0200A884u) & 0x100u) {
                    if (spr_btn) { DestroySprite(spr_btn); spr_btn = 0u; }
                    PlaySong(0x41);
                    state = 0x2000u;
                }
            } else if (act == 1u) {
                if (spr_hdr) *(u32 *)GBA_PTR(spr_hdr) |= 0x20000u;
                if (spr_btn) *(u32 *)GBA_PTR(spr_btn) |= 0x20000u;
                u8 picked = zoid_ids[*(volatile u8 *)GBA_PTR(0x0200A880u)];
                ShowZoidModelStatsAndEquipment(0x087AFCC4u + (u32)picked * 0x38u, 0);
                if (spr_hdr) *(u32 *)GBA_PTR(spr_hdr) &= ~0x20000u;
                if (spr_btn) *(u32 *)GBA_PTR(spr_btn) &= ~0x20000u;
            } else if (act == 2u) {
                if (spr_hdr) DestroySprite(spr_hdr);
                if (spr_btn) DestroySprite(spr_btn);
                RunMenuScript(0x0800212Bu);
                return;
            }
        } else if (state == 0x1200u) {
            BringWindowToFront(3);
            BringWindowToFront(4);
            RunMenuScript(0x08002134u);
            while (!(*pressed & 0x103u)) {
                YieldTaskForUpdates(1);
            }
            RunMenuScript(0x0800216Cu);
            if (spr_btn) { DestroySprite(spr_btn); spr_btn = 0u; }
            if (*pressed & 3u) {
                if (spr_hdr) DestroySprite(spr_hdr);
                RunMenuScript(0x0800212Bu);
                done = 1;
                PlaySong(0x3F);
            } else {
                PlaySong(0x41);
                state = 0x2000u;
            }
        } else if (state == 0x2000u) {
            spr_btn = CreateSprite(0x08105AC0u, 0x08105ACCu, 0, 0xD0, 0x98, 0x34C, 0xF, 8, 0);
            state = (*(volatile u8 *)GBA_PTR(0x0203246Bu) != 0u) ? 0x2100u : 0x2200u;
        } else if (state == 0x2100u) {
            ClearWindow(6);
            PrintWindowTextAt(core_names[core_ids[core_sel]], 0, 6, 0, 0);
            RunMenuScript(0x08002127u);
            core_sel = *(volatile u8 *)GBA_PTR(0x0200A880u);
            u8 act = *(volatile u8 *)GBA_PTR(0x0200A882u);
            if (act == 0u) {
                if (*(volatile u16 *)GBA_PTR(0x0200A884u) & 0x200u) {
                    BringWindowToFront(4);
                    if (spr_btn) { DestroySprite(spr_btn); spr_btn = 0u; }
                    PlaySong(0x41);
                    state = 0x1000u;
                }
            } else {
                if (act == 1u) PlaySong(0x3F);
                if (spr_hdr) DestroySprite(spr_hdr);
                if (spr_btn) DestroySprite(spr_btn);
                RunMenuScript(0x0800212Bu);
                return;
            }
        } else if (state == 0x2200u) {
            BringWindowToFront(5);
            BringWindowToFront(6);
            RunMenuScript(0x0800216Fu);
            while (!(*pressed & 0x203u)) {
                YieldTaskForUpdates(1);
            }
            RunMenuScript(0x080021A3u);
            if (spr_btn) { DestroySprite(spr_btn); spr_btn = 0u; }
            if (*pressed & 3u) {
                if (spr_hdr) DestroySprite(spr_hdr);
                RunMenuScript(0x0800212Bu);
                done = 1;
                PlaySong(0x3F);
            } else {
                PlaySong(0x41);
                state = 0x1000u;
            }
        }
    }
}

static void append_equipment_rows_for_zoid(u8 eq_slot, const u8 *zoid) {
    (void)eq_slot;
    (void)zoid;
    ClearWindowTextList(0);
    AppendWindowTextItem(0, 0x081064ECu); /* "Remove Weapon" */
    u8 count = *(volatile u8 *)GBA_PTR(0x02032379u);
    const u8 *ids = (const u8 *)GBA_PTR(0x020322B2u);
    for (u8 i = 0; i < count; i++) {
        u8 eq_id = ids[i];
        uintptr_t name_addr = *(const u32 *)GBA_PTR(0x087EE170u + (u32)eq_id * 4u);
        AppendWindowTextItem(0, name_addr);
    }
    if (count > 0u) {
        DrawEquipmentStats(0x087B2524u + (u32)ids[0] * 24u, 1, 1);
    }
}

void RunPlayerEquipmentMenu(void) asm("func_080B0D38");
void RunPlayerEquipmentMenu(void) {
    RunMenuScript(0x08002C13u);
    BuildFilteredPlayerZoidSelection(0, 0, 0);
    AppendPlayerZoidSelectionRows(3, 0x18);
    CreatePlayerSelectionStatusSprites(7, 1, 1);
    RunMenuScript(0x08002E9Bu);
    u8 first_vis = 0;
    for (;;) {
        UpdateZoidSelectionStatusSprites(7, first_vis);
        RunMenuScript(0x08002C57u);
        first_vis = *(volatile u8 *)GBA_PTR(0x0200A881u);
        if (*(volatile u8 *)GBA_PTR(0x0200A882u) != 1u) {
            RunMenuScript(0x08002C5Bu);
            DestroyPlayerSelectionStatusSprites(7);
            return;
        }
        u8 z_idx = *(volatile u8 *)GBA_PTR(0x0200A880u);
        u8 z_slot = ((volatile u8 *)GBA_PTR(0x020321A4u))[z_idx];
        u8 *zoid = (u8 *)GBA_PTR(0x020218E8u + (u32)z_slot * 0x70u);

        for (;;) {
            RunMenuScript(0x08002DD0u);
            RunMenuScript(0x08002ECDu);
            ClearWindowTextList(8);
            void *line_buf = (void *)GBA_PTR(0x02030564u);
            for (u8 s = 0; s < 4u; s++) {
                u16 slot_flags = *(u16 *)(zoid + 0x50u + (u32)s * 4u);
                u16 eq_id = *(u16 *)(zoid + 0x52u + (u32)s * 4u);
                uintptr_t eq_name = *(const u32 *)GBA_PTR(0x087EE170u + (u32)eq_id * 4u);
                CopyBytes(line_buf, (const void *)GBA_PTR(0x081064E0u), 3); /* "[" */
                AppendString(line_buf, (const void *)GBA_PTR((slot_flags & 1u) ? 0x081064E4u : 0x081061C4u));
                AppendString(line_buf, (const void *)GBA_PTR((slot_flags & 2u) ? 0x0810637Cu : 0x081061C4u));
                AppendString(line_buf, (const void *)GBA_PTR(0x081064E8u)); /* "]" */
                AppendString(line_buf, (const void *)GBA_PTR(eq_name));
                AppendWindowTextItem(8, 0x02030564u);
            }
            RequestWindowRefresh();
            RunMenuScript(0x08002DE8u);
            if (*(volatile u8 *)GBA_PTR(0x0200A882u) != 1u) {
                RunMenuScript(0x08002DECu);
                break;
            }
            u8 eq_slot = *(volatile u8 *)GBA_PTR(0x0200A880u);
            RunMenuScript(0x08002DEFu);
            BuildPlayerEquipmentSelection();
            append_equipment_rows_for_zoid(eq_slot, zoid);
            RunMenuScript(0x08002E90u);
            if (*(volatile u8 *)GBA_PTR(0x0200A882u) == 1u) {
                u8 sel = *(volatile u8 *)GBA_PTR(0x0200A880u);
                u8 eq_id = (sel == 0u) ? 0u : ((volatile u8 *)GBA_PTR(0x020322B2u))[sel - 1u];
                u16 cur_eq_id = *(u16 *)(zoid + 0x52u + (u32)eq_slot * 4u);
                u16 cur_flags = (cur_eq_id != 0u)
                    ? *(const u16 *)GBA_PTR(0x087B2524u + (u32)cur_eq_id * 24u + 2u)
                    : 0u;
                if (cur_flags & 1u) {
                    /* Fixed/built-in equipment cannot be removed or replaced */
                    PlaySong(0x58);
                } else {
                    EquipPlayerZoid(eq_id, z_slot, eq_slot);
                    PlaySong(0x57);
                }
            }
        }
    }
}

u8 RunPlayerPilotAssignmentMenu(void) asm("func_080B2108");
u8 RunPlayerPilotAssignmentMenu(void) {
    RunMenuScript(0x080021A6u);
    BuildFilteredPlayerZoidSelection(0, 0, 0);
    AppendPlayerZoidSelectionRows(3, 0x18);
    CreatePlayerSelectionStatusSprites(7, 1, 1);
    u8 z_first = 0;
    for (;;) {
        UpdateZoidSelectionStatusSprites(7, z_first);
        RunMenuScript(0x080021FEu);
        z_first = *(volatile u8 *)GBA_PTR(0x0200A881u);
        if (*(volatile u8 *)GBA_PTR(0x0200A882u) != 1u) {
            break;
        }
        u8 z_idx = *(volatile u8 *)GBA_PTR(0x0200A880u);
        u8 z_slot = ((volatile u8 *)GBA_PTR(0x020321A4u))[z_idx];
        u8 *zoid = (u8 *)GBA_PTR(0x020218E8u + (u32)z_slot * 0x70u);

        RunMenuScript(0x080022CEu);
        BuildTeamFirstPlayerPilotSelection();
        u8 cur_pilot_slot = zoid[2];
        u8 cur_pilot_id = (cur_pilot_slot != 0u)
            ? *(volatile u8 *)GBA_PTR(0x020218E4u + 0x5A90u + ((u32)cur_pilot_slot << 6))
            : 0u;
        ClearWindowTextList(6);
        AppendPlayerPilotSelectionRows(6, 1, cur_pilot_id);
        RunMenuScript(0x08002318u);
        if (*(volatile u8 *)GBA_PTR(0x0200A882u) == 1u) {
            u8 p_idx = *(volatile u8 *)GBA_PTR(0x0200A880u);
            u8 p_slot = ((volatile u8 *)GBA_PTR(0x02032273u))[p_idx];
            AssignPlayerPilotToZoid(p_slot, z_slot);
            PlaySong(0x57);
        }
        RunMenuScript(0x08002313u);
    }
    DestroyPlayerSelectionStatusSprites(7);
    RunMenuScript(0x080021F7u);
    /* Remove any team Zoid left without a pilot */
    u8 *team_slots = (u8 *)GBA_PTR(0x020218E4u + 0x690Cu);
    for (u8 i = 0; i < 6u; i++) {
        u8 zs = team_slots[i];
        if (zs != 0u) {
            u8 *zoid = (u8 *)GBA_PTR(0x020218E8u + (u32)zs * 0x70u);
            if (zoid[2] == 0u) {
                RemoveZoidFromPlayerTeam(i);
            }
        }
    }
    return 0;
}

void RunPlayerTeamFormationMenu(s32 mode) asm("func_080B35D4");
void RunPlayerTeamFormationMenu(s32 mode) {
    (void)mode;
    RunMenuScript(0x08002800u);
    BuildFilteredPlayerZoidSelection(0, 0, 0);
    DrawPlayerTeamZoidNames();
    CreatePlayerSelectionStatusSprites(6, 1, 1);
    HidePlayerSelectionStatusSprites(6);
    u8 *team_slots = (u8 *)GBA_PTR(0x020218E4u + 0x690Cu);
    for (;;) {
        u8 first_slot = team_slots[0];
        if (first_slot != 0u) {
            DrawPlayerZoidTeamDetails(0x020218E8u + (u32)first_slot * 0x70u, 0);
        } else {
            DrawPlayerZoidTeamDetails(0u, 2);
        }
        RequestWindowRefresh();
        RunMenuScript(0x0800283Eu);
        if (*(volatile u8 *)GBA_PTR(0x0200A882u) != 1u) {
            break;
        }
        u8 team_idx = *(volatile u8 *)GBA_PTR(0x0200A880u);
        if (team_idx >= 6u) {
            break;
        }
        RunMenuScript(0x080028CFu);
        ClearWindowTextList(6);
        BuildFilteredPlayerZoidSelection(0, 0, 0);
        AppendPlayerZoidSelectionRows(6, 0x18);
        RunMenuScript(0x08002850u);
        if (*(volatile u8 *)GBA_PTR(0x0200A882u) == 1u) {
            u8 z_idx = *(volatile u8 *)GBA_PTR(0x0200A880u);
            u8 z_slot = ((volatile u8 *)GBA_PTR(0x020321A4u))[z_idx];
            if (team_slots[team_idx] != 0u) {
                RemoveZoidFromPlayerTeam(team_idx);
            }
            AssignZoidToPlayerTeam(team_idx, z_slot);
            DrawPlayerTeamZoidNames();
            PlaySong(0x57);
        }
        RunMenuScript(0x0800285Du);
        HidePlayerSelectionStatusSprites(6);
        BringWindowToFront(3);
        RequestWindowRefresh();
    }
    DestroyPlayerSelectionStatusSprites(6);
    RunMenuScript(0x08002854u);
}

extern void ShowFuzorDragonComponentHelp(void) asm("func_080B56CC");
extern void EditPlayerDeckCommands(void) asm("func_080C0AFC");

static void destroy_pause_sprites(u32 *s0, u32 *s1, u32 *s2, u32 *s3) {
    if (*s0) { DestroySprite(*s0); *s0 = 0u; }
    if (*s1) { DestroySprite(*s1); *s1 = 0u; }
    if (*s2) { DestroySprite(*s2); *s2 = 0u; }
    if (*s3) { DestroySprite(*s3); *s3 = 0u; }
}

void RunPauseMenu(void) asm("func_080B571C");
void RunPauseMenu(void) {
    volatile u32 *game_mode = (volatile u32 *)GBA_PTR(0x02021690u);
    *(volatile s16 *)GBA_PTR(0x0300004Cu) = 0x1840;
    InitializeWindowGraphics(3, 1, 0, 0x35C, 0x3C0, 0, 0xE, 0, 0x3E6, 0xF);
    BiosLz77ToVram(0x08104258u, 0x0600AB80u);
    BiosLz77ToVram(0x081046A8u, 0x06015840u);
    LoadMenuGradientBackground(2, 0, 0x1EF, 4, 4);
    ClearSpritePools();
    StartScreenTransition(15 /* SCREEN_TRANSITION_CHECKERBOARD_REVEAL */, 0x10);

    s32 fuzor_help_shown = 0;
    u32 state = 0u;
    u32 spr_money = 0u, spr_toggle = 0u, spr_r_btn = 0u, spr_fuzor = 0u;

    while (*game_mode == 4u) {
        if (state == 0u) {
            RunMenuScript(0x08000E6Eu);
            uintptr_t win0 = GetWindow(0);
            if (win0) {
                *(u8 *)GBA_PTR(win0 + 0x16u) = *(volatile u8 *)GBA_PTR(0x02032A84u);
            }
            s32 money = *(volatile s32 *)GBA_PTR(0x020218E4u + 0x6A04u);
            PrintWindowNumberAt(money, 7, 0, 2, 2, 1, 0);
            DrawPartyHitPointList();

            spr_money = CreateSprite(0x08105724u, 0x08105758u, 0, 0xA0, 0x8C, 0x2EA, 0xF, 0x20, 0);
            u8 name_mode = *(volatile u8 *)GBA_PTR(0x020218E4u);
            spr_toggle = CreateSprite(0x081059D4u, 0x081059ECu, name_mode, 0xB8, 0x68, 0x336, 0xF, 8, 0);
            spr_r_btn = CreateSprite(0x08105A20u, 0x08105A2Cu, 0, 0xD8, 0x98, 0x343, 0xF, 8, 0);

            int has_fuzor = 0;
            for (u32 z = 1; z <= 0xCEu; z++) {
                const u8 *zrec = (const u8 *)GBA_PTR(0x020218E4u + z * 0x70u);
                if (zrec[4] != 0 && (*(const u16 *)(zrec + 8) & 1u)) {
                    has_fuzor = 1;
                    break;
                }
            }
            if (!has_fuzor) {
                for (u32 p = 1; p <= 0x34u; p++) {
                    const u8 *prec = (const u8 *)GBA_PTR(0x020218E4u + 0x5A94u + (p << 6));
                    if (prec[0] != 0 && (*(const u16 *)(prec + 2) & 1u)) {
                        has_fuzor = 1;
                        break;
                    }
                }
            }
            if (has_fuzor) {
                spr_fuzor = CreateSprite(0x081053ECu, 0x081053F8u, 0, 0x30, 0x0C, 0x2C4, 0xF, 0x200108, 0);
            } else {
                spr_fuzor = 0u;
            }

            if (*(volatile u8 *)GBA_PTR(0x02032A85u) == 1u && fuzor_help_shown == 0) {
                state = 0x10u;
            } else {
                state = 0x100u;
            }
        } else if (state == 0x10u) {
            RequestWindowRefresh();
            while ((IsScreenTransitionComplete() & 0xFF) == 0) {
                YieldTaskForUpdates(1);
            }
            if (spr_money)  *(u32 *)GBA_PTR(spr_money)  |= 0x20000u;
            if (spr_toggle) *(u32 *)GBA_PTR(spr_toggle) |= 0x20000u;
            if (spr_r_btn)  *(u32 *)GBA_PTR(spr_r_btn)  |= 0x20000u;
            if (spr_fuzor)  *(u32 *)GBA_PTR(spr_fuzor)  |= 0x20000u;
            ShowFuzorDragonComponentHelp();
            if (spr_money)  *(u32 *)GBA_PTR(spr_money)  &= ~0x20000u;
            if (spr_toggle) *(u32 *)GBA_PTR(spr_toggle) &= ~0x20000u;
            if (spr_r_btn)  *(u32 *)GBA_PTR(spr_r_btn)  &= ~0x20000u;
            if (spr_fuzor)  *(u32 *)GBA_PTR(spr_fuzor)  &= ~0x20000u;
            fuzor_help_shown = 1;
            state = 0x100u;
        } else if (state == 0x100u) {
            RunMenuScript(0x08000F02u);
            u8 action = *(volatile u8 *)GBA_PTR(0x0200A882u);
            if (action == 0u) {
                volatile u8 *mode_ptr = (volatile u8 *)GBA_PTR(0x020218E4u);
                *mode_ptr ^= 1u;
                if (spr_toggle) SetSpriteAnimation(spr_toggle, *mode_ptr);
                DrawPartyHitPointList();
            } else if (action == 1u) {
                u8 sel = *(volatile u8 *)GBA_PTR(0x0200A880u);
                if (sel == 8u && (*(volatile u8 *)GBA_PTR(0x02030664u) != 0u ||
                                  (*(volatile u8 *)GBA_PTR(0x0202ECF4u + 0x21u) != 0u))) {
                    RunMenuScript(0x08003519u);
                } else {
                    *(volatile u8 *)GBA_PTR(0x02032A84u) = sel;
                    state = (u32)(sel + 1u) << 12;
                }
            } else if (action == 2u) {
                *game_mode = 3u; /* GAME_MODE_FIELD */
                StartScreenTransition(16 /* SCREEN_TRANSITION_CHECKERBOARD_CONCEAL */, 0x10);
            }
        } else if (state == 0x1000u) { /* Status */
            destroy_pause_sprites(&spr_money, &spr_toggle, &spr_r_btn, &spr_fuzor);
            RunMenuScript(0x08000F06u);
            RunPlayerStatusMenu();
            state = 0u;
        } else if (state == 0x2000u) { /* Items */
            BuildPlayerRecoveryItemSelection();
            if (*(volatile u8 *)GBA_PTR(0x020322B1u) == 0u) {
                RunMenuScript(0x08001CF6u);
                state = 0x100u;
            } else {
                destroy_pause_sprites(&spr_money, &spr_toggle, &spr_r_btn, &spr_fuzor);
                RunMenuScript(0x08000F06u);
                if ((RunRecoveryItemMenu() & 0xFF) != 0) {
                    *game_mode = 3u;
                    StartScreenTransition(16, 0);
                } else {
                    state = 0u;
                }
            }
        } else if (state == 0x3000u) { /* Zoid Data */
            destroy_pause_sprites(&spr_money, &spr_toggle, &spr_r_btn, &spr_fuzor);
            RunMenuScript(0x08000F06u);
            RunZoidDataMenu();
            state = 0u;
        } else if (state == 0x4000u) { /* Equip */
            destroy_pause_sprites(&spr_money, &spr_toggle, &spr_r_btn, &spr_fuzor);
            RunMenuScript(0x08000F06u);
            RunPlayerEquipmentMenu();
            state = 0u;
        } else if (state == 0x5000u) { /* Pilots */
            destroy_pause_sprites(&spr_money, &spr_toggle, &spr_r_btn, &spr_fuzor);
            RunMenuScript(0x08000F06u);
            if (RunPlayerPilotAssignmentMenu() == 2u) {
                RequestWindowRefresh();
                YieldTaskForUpdates(1);
                RunPlayerTeamFormationMenu(0);
            }
            state = 0u;
        } else if (state == 0x6000u) { /* Team */
            destroy_pause_sprites(&spr_money, &spr_toggle, &spr_r_btn, &spr_fuzor);
            RunMenuScript(0x08000F06u);
            RunPlayerTeamFormationMenu(0);
            state = 0u;
        } else if (state == 0x7000u) { /* Deck */
            destroy_pause_sprites(&spr_money, &spr_toggle, &spr_r_btn, &spr_fuzor);
            u32 d_spr0 = CreateSprite(0x08105DA4u, 0x08105DB0u, 0, 0x88, 0x98, 0x38F, 0xF, 8, 0);
            u32 d_spr1 = CreateSprite(0x08105A20u, 0x08105A2Cu, 0, 0xD8, 0x98, 0x343, 0xF, 8, 0);
            RunMenuScript(0x08000F06u);
            EditPlayerDeckCommands();
            if (d_spr0) DestroySprite(d_spr0);
            if (d_spr1) DestroySprite(d_spr1);
            state = 0x100u;
        } else if (state == 0x8000u) { /* Database */
            *game_mode = 15u; /* GAME_MODE_DATABASE */
            *(volatile s8 *)GBA_PTR(0x02032E5Cu) = 1;
            StartScreenTransition(16, 0);
        } else if (state == 0x9000u) { /* Save */
            RunMenuScript(0x080033A6u);
            if (*(volatile u8 *)GBA_PTR(0x0200A882u) == 1u &&
                *(volatile u8 *)GBA_PTR(0x0200A880u) == 0u) {
                if (*(volatile u8 *)GBA_PTR(0x0202169Cu) == 1u &&
                    *(volatile u8 *)GBA_PTR(0x0202169Du) == 1u &&
                    *(volatile u8 *)GBA_PTR(0x0202169Eu) == 1u) {
                    ConfigureDisplayWindows(1, 0x70D8, 0x2080, 0, 0, 0, 0x2F, 0x3F);
                    RunMenuScript(0x080033CCu);
                    DisableDisplayWindows();
                    RequestWindowRefresh();
                    YieldTaskForUpdates(1);
                }
                if (*(volatile u8 *)GBA_PTR(0x0200A882u) == 1u &&
                    *(volatile u8 *)GBA_PTR(0x0200A880u) == 0u) {
                    RunMenuScript(0x0800341Eu);
                    const s32 *offsets = (const s32 *)GBA_PTR(0x087A1B98u);
                    for (u32 i = 0; i <= 0xDu; i++) {
                        const u8 *src = (const u8 *)GBA_PTR(0x020325A0u + i * 0x48u);
                        u8 *dst = (u8 *)GBA_PTR(0x0202ED2Cu + i * 0x14u);
                        *(s32 *)(dst + 0) = *(const s32 *)(src + 0);
                        dst[4] = src[4];
                        dst[5] = src[5];
                        *(u16 *)(dst + 6) = *(const u16 *)(src + 6);
                        if (*(const u16 *)(src + 6) == 4u) {
                            u8 dir = src[0x1Au];
                            *(s32 *)(dst + 8) = *(const s32 *)(src + 8) - offsets[dir * 2] * 0x10;
                            *(s32 *)(dst + 12) = *(const s32 *)(src + 12) - offsets[dir * 2 + 1] * 0x10;
                        } else {
                            *(s32 *)(dst + 8) = *(const s32 *)(src + 8);
                            *(s32 *)(dst + 12) = *(const s32 *)(src + 12);
                        }
                        dst[16] = src[0x1Au];
                    }
                    if ((WriteSaveBlock0() & 0xFF) &&
                        (WriteSaveBlock1() & 0xFF) &&
                        (WriteSaveBlock2() & 0xFF) &&
                        (WriteSaveBlock3() & 0xFF) &&
                        (WriteSaveBlock4() & 0xFF) &&
                        (WriteSaveBlock5() & 0xFF)) {
                        PlaySong(0x35);
                        RunMenuScript(0x0800343Eu);
                        RunMenuScript(0x08003441u);
                        for (u32 k = 0x02021699u; k <= 0x0202169Eu; k++) {
                            *(volatile u8 *)GBA_PTR(k) = 1u;
                        }
                    } else {
                        PlaySong(0x58);
                        RunMenuScript(0x0800343Eu);
                        RunMenuScript(0x08003482u);
                    }
                }
            }
            state = 0x100u;
        } else {
            YieldTaskForUpdates(1);
        }
    }

    while ((IsScreenTransitionComplete() & 0xFF) == 0) {
        YieldTaskForUpdates(1);
    }
    destroy_pause_sprites(&spr_money, &spr_toggle, &spr_r_btn, &spr_fuzor);
}
