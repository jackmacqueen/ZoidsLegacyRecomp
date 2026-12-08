/*
 * Native C shims for Town Shops (Item Shop = 5, Weapon/Armor Shop = 6/7)
 * and Zoids Lab submenus that contained Thumb inline assembly.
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
extern void ClearSpritePools(void) asm("func_08094330");
extern u32 CreateSprite(u32 frames, u32 anims, u16 anim_id, s32 x, s32 y,
                        u16 tile_offset, u16 palette_bank, s32 flags, s32 param) asm("func_08094484");
extern void DestroySprite(u32 sprite) asm("func_08094554");
extern void ConfigureDisplayWindows(s32 w0, s32 w1, s32 w2, s32 w3,
                                    s32 w4, s32 w5, s32 in_layers, s32 out_layers) asm("func_0809538C");
extern void DisableDisplayWindows(void) asm("func_0809534C");
extern void StartScreenTransition(s32 kind, s32 duration) asm("func_08096308");
extern s32 IsScreenTransitionComplete(void) asm("func_0809669C");
extern void ResetMenuKeyRepeat(void) asm("func_08096F3C");
extern void InitializeWindowGraphics(s32 bg_idx, s32 char_block, s32 text_tile_off, s32 text_tile_cnt,
                                     s32 frame_tile_off, s32 screen_block, s32 frame_pal, s32 text_pal,
                                     s32 cursor_tile_off, s32 cursor_pal) asm("func_08096FBC");
extern void RequestWindowRefresh(void) asm("func_080972C8");
extern void PrintWindowTextAt(uintptr_t text, u8 text_color, u8 window_id, u16 column, u16 row) asm("func_080981F0");
extern void PrintWindowText(uintptr_t text, u8 text_color, u8 window_id) asm("func_08098248");
extern void PrintWindowNumberAt(s32 value, s32 digit_width, s32 text_color, s32 format_flags,
                                s32 window_id, s32 column, s32 row) asm("func_0809844C");
extern void PrintWindowNumber(s32 value, u8 digit_width, u8 text_color, u8 format_flags, s32 window_id) asm("func_080984C4");
extern void ClearWindow(u8 win_id) asm("func_080986B4");
extern void ClearWindowTextList(u8 win_id) asm("func_08098834");
extern void AppendWindowTextItem(s32 win_id, uintptr_t text_addr) asm("func_080988C8");
extern void RunMenuScript(uintptr_t script_addr) asm("func_08098BB4");
extern void LoadMenuGradientBackground(s32 bg_idx, s32 char_block, s32 screen_block, s32 pal_a, s32 pal_b) asm("func_0809AB44");
extern void DrawEquipmentStats(const void *part, s32 window_id, s32 layout_id) asm("func_080ACDA8");
extern void AppendRecoveryItemInventoryRows(u8 win_id) asm("func_080AC7BC");
extern void BuildFilteredPlayerZoidSelection(u16 req_flags, u16 excl_flags, s32 group_id) asm("func_080B61C8");
extern void AppendPlayerZoidSelectionRows(u8 win_id, u16 reject_filters) asm("func_080AC214");
extern void CreatePlayerSelectionStatusSprites(s32 visible_rows, s32 marker_column, s32 first_row) asm("func_080ACA8C");
extern void DestroyPlayerSelectionStatusSprites(u8 visible_rows) asm("func_080ACBA0");
extern void UpdateZoidSelectionStatusSprites(s32 visible_rows, s32 first_visible_index) asm("func_080ACBDC");
extern void BuildPlayerRecoveryItemSelection(void) asm("func_080B654C");
extern void BuildPlayerEquipmentSelection(void) asm("func_080B65A4");
extern void BuildUnlockedZoidModelSelection(u8 recipe_filter_mode) asm("func_080B65E4");
extern void AppendZoidModelSelectionRows(s32 win_id) asm("func_080AC6B8");
extern void DrawZoidDevelopmentRequirements(u32 recipe_addr, s32 window_id) asm("func_080AC87C");
extern u32 UpdateMenuQuantityFromKeys(u32 current_qty, u8 max_qty) asm("func_080B684C");
extern s32 AddPlayerZoid(u8 model_id, u8 pal_var) asm("func_080E5A18");
extern void RemovePlayerZoid(u8 zoid_slot) asm("func_080E5C34");
extern s32 AddEquipmentToInventory(u16 eq_id, s32 qty) asm("func_080E5CE4");
extern s32 SubtractEquipmentFromInventory(u16 eq_id, u8 qty) asm("func_080E5D38");
extern s32 AddRecoveryItemsToInventory(u8 item_id, u8 qty) asm("func_080E5D6C");
extern void SubtractRecoveryItemsFromInventory(u8 item_id, s32 qty) asm("func_080E5D98");
extern s32 AddPlayerMoney(s32 amount) asm("func_080E5E64");
extern void SubtractPlayerMoney(s32 amount) asm("func_080E5E90");
extern void RestoreDestroyedZoidHp(void *zoid_record) asm("func_080E6090");
extern void BiosLz77ToVram(uintptr_t src, uintptr_t dst) asm("func_080ECD34");
extern void YieldTaskForUpdates(u16 frames) asm("func_080ED17C");

void RunDestroyedZoidRepairMenu(void) asm("func_080B7DC0");
void RunDestroyedZoidRepairMenu(void) {
    BuildFilteredPlayerZoidSelection(8, 0, 0);
    if (*(volatile u8 *)GBA_PTR(0x02032272u) == 0u) {
        RunMenuScript(0x08005166u);
        return;
    }
    RunMenuScript(0x08005074u);
    AppendPlayerZoidSelectionRows(5, 0);
    CreatePlayerSelectionStatusSprites(5, 1, 1);
    u8 first_vis = 0;
    for (;;) {
        UpdateZoidSelectionStatusSprites(5, first_vis);
        RunMenuScript(0x080050BDu);
        first_vis = *(volatile u8 *)GBA_PTR(0x0200A881u);
        if (*(volatile u8 *)GBA_PTR(0x0200A882u) != 1u) {
            break;
        }
        u8 z_idx = *(volatile u8 *)GBA_PTR(0x0200A880u);
        u8 z_slot = ((volatile u8 *)GBA_PTR(0x020321A4u))[z_idx];
        u8 *zoid = (u8 *)GBA_PTR(0x020218E8u + (u32)z_slot * 0x70u);
        u32 fee = (u32)zoid[0x39] * 1000u;
        ConfigureDisplayWindows(1, 0x20D0, 0x2858, 0, 0, 0, 47, 63);
        RunMenuScript(0x08005134u);
        RunMenuScript(0x080050C6u);
        PrintWindowTextAt(*(const u32 *)GBA_PTR(0x087EDD54u + (u32)zoid[0] * 4u), 2, 7, 0, 0);
        PrintWindowNumberAt((s32)fee, 7, 0, 2, 7, 0xC, 2);
        RunMenuScript(0x080050F2u);
        if (*(volatile u8 *)GBA_PTR(0x0200A882u) == 1u && *(volatile u8 *)GBA_PTR(0x0200A880u) == 0u) {
            u32 *money = (u32 *)GBA_PTR(0x020282E8u);
            if (*money >= fee) {
                SubtractPlayerMoney((s32)fee);
                RestoreDestroyedZoidHp(zoid);
                ClearWindow(1);
                PrintWindowNumberAt((s32)*money, 7, 0, 2, 1, 1, 0);
                PlaySong(0x57);
                BuildFilteredPlayerZoidSelection(8, 0, 0);
                if (*(volatile u8 *)GBA_PTR(0x02032272u) == 0u) {
                    DisableDisplayWindows();
                    break;
                }
                ClearWindowTextList(5);
                AppendPlayerZoidSelectionRows(5, 0);
            } else {
                PlaySong(0x58);
            }
        }
        DisableDisplayWindows();
    }
    DestroyPlayerSelectionStatusSprites(5);
    RunMenuScript(0x080050C1u);
}

void RunZoidDevelopmentMenu(void) asm("func_080B8280");
void RunZoidDevelopmentMenu(void) {
    BuildUnlockedZoidModelSelection(0);
    u8 count = *(volatile u8 *)GBA_PTR(0x0203237Bu);
    if (count == 0u) {
        RunMenuScript(0x08005682u);
        return;
    }
    RunMenuScript(0x080051A8u);
    ClearWindowTextList(4);
    AppendZoidModelSelectionRows(4);
    RunMenuScript(0x080055EDu);
    for (;;) {
        u8 cur = *(volatile u8 *)GBA_PTR(0x0200A880u);
        if (cur >= count) cur = 0u;
        u8 model_id = ((const u8 *)GBA_PTR(0x0203237Cu))[cur];
        u32 recipe_addr = 0x087D223Cu + (u32)model_id * 0x10u; /* check recipe record */
        DrawZoidDevelopmentRequirements(recipe_addr, 5);
        RunMenuScript(0x08005214u);
        u8 action = *(volatile u8 *)GBA_PTR(0x0200A882u);
        if (action == 0u) continue;
        if (action != 1u) {
            RunMenuScript(0x08005218u);
            break;
        }
        /* Check cost & core */
        u32 cost = *(const u32 *)GBA_PTR(recipe_addr + 4u);
        u8 req_core = *(const u8 *)GBA_PTR(recipe_addr + 8u);
        u32 *money = (u32 *)GBA_PTR(0x020282E8u);
        u8 *core_qty = (u8 *)GBA_PTR(0x02021800u + req_core);
        if (*money < cost || (req_core != 0u && *core_qty == 0u)) {
            PlaySong(0x58);
            continue;
        }
        RunMenuScript(0x0800557Au);
        if (*(volatile u8 *)GBA_PTR(0x0200A882u) == 1u && *(volatile u8 *)GBA_PTR(0x0200A880u) == 0u) {
            if (req_core != 0u && *core_qty > 0u) (*core_qty)--;
            SubtractPlayerMoney((s32)cost);
            AddPlayerZoid(model_id, 0);
            ClearWindow(1);
            PrintWindowNumberAt((s32)*money, 7, 0, 2, 1, 1, 0);
            PlaySong(0x57);
            RunMenuScript(0x0800564Au);
        }
        RunMenuScript(0x080055EDu);
    }
}

void RunZoidSaleMenu(void) asm("func_080B9ED0");
void RunZoidSaleMenu(void) {
    BuildFilteredPlayerZoidSelection(0, 4, 0); /* exclude in-team Zoids */
    if (*(volatile u8 *)GBA_PTR(0x02032272u) == 0u) {
        RunMenuScript(0x0800611Du);
        return;
    }
    RunMenuScript(0x08005E9Cu);
    AppendPlayerZoidSelectionRows(5, 0);
    CreatePlayerSelectionStatusSprites(5, 1, 1);
    u8 first_vis = 0;
    for (;;) {
        UpdateZoidSelectionStatusSprites(5, first_vis);
        RunMenuScript(0x08005F21u);
        first_vis = *(volatile u8 *)GBA_PTR(0x0200A881u);
        if (*(volatile u8 *)GBA_PTR(0x0200A882u) == 0u) {
            continue; /* the cursor moved: the status icons follow it */
        }
        if (*(volatile u8 *)GBA_PTR(0x0200A882u) != 1u) {
            break;
        }
        u8 z_idx = *(volatile u8 *)GBA_PTR(0x0200A880u);
        u8 z_slot = ((volatile u8 *)GBA_PTR(0x020321A4u))[z_idx];
        u8 *zoid = (u8 *)GBA_PTR(0x020218E8u + (u32)z_slot * 0x70u);
        u32 sale_price = (u32)zoid[0x39] * 500u;
        PrintWindowTextAt(*(const u32 *)GBA_PTR(0x087EDD54u + (u32)zoid[0] * 4u), 2, 7, 0, 0);
        PrintWindowNumberAt((s32)sale_price, 7, 0, 2, 7, 0xC, 2);
        RunMenuScript(0x08005F2Cu);
        if (*(volatile u8 *)GBA_PTR(0x0200A882u) == 1u && *(volatile u8 *)GBA_PTR(0x0200A880u) == 0u) {
            RemovePlayerZoid(z_slot);
            AddPlayerMoney((s32)sale_price);
            ClearWindow(1);
            PrintWindowNumberAt(*(s32 *)GBA_PTR(0x020282E8u), 7, 0, 2, 1, 1, 0);
            PlaySong(0x57);
            BuildFilteredPlayerZoidSelection(0, 4, 0);
            if (*(volatile u8 *)GBA_PTR(0x02032272u) == 0u) {
                break;
            }
            ClearWindowTextList(5);
            AppendPlayerZoidSelectionRows(5, 0);
        }
    }
    DestroyPlayerSelectionStatusSprites(5);
    RunMenuScript(0x08005F25u);
}

void RunZoidCauDevelopmentMenu(void) asm("func_080B89C8");
void RunZoidCauDevelopmentMenu(void) {
    fprintf(stderr, "[ZoidsLab] RunZoidCauDevelopmentMenu not yet linked; returning.\n");
    PlaySong(0x58);
}

void RunZoidCustomizationMenu(void) asm("func_080B9174");
void RunZoidCustomizationMenu(void) {
    fprintf(stderr, "[ZoidsLab] RunZoidCustomizationMenu not yet linked; returning.\n");
    PlaySong(0x58);
}

