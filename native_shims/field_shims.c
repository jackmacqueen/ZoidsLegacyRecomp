#include "gba_hardware.h"
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <stdlib.h>

typedef uint8_t u8;
typedef uint16_t u16;
typedef uint32_t u32;
typedef int8_t s8;
typedef int16_t s16;
typedef int32_t s32;

extern s32 CallFunctionR0(uintptr_t fn_addr) asm("func_080ECD5C");
extern s32 CallFunctionR2(uintptr_t, uintptr_t, uintptr_t) asm("func_080ECD64");
extern u32 CreateFieldActor(u8 model_id, u8 actor_id, s32 x, s32 y, u8 dir, s32 behavior, u16 flags, s32 param) asm("func_080A9D78");
extern u16 GetPackedFieldMapCellCollision(u8 model_id, s32 cell_x, s32 cell_y) asm("func_080AB224");
extern s32 GetWindow(s32) asm("func_0809716C");
extern void *native_lookup_rom_func(uint32_t rom_addr);
extern u32 DivideUnsigned32(u32, u32) asm("func_080ECF00");
extern u32 ModuloUnsigned32(u32, u32) asm("func_080ECF78");

extern u32 CreateSprite(u32, u32, u16, s32, s32, u16, u16, s32, s32) asm("func_08094484");
extern u32 CreateSpriteFromTable(u32, u8, u8, s16, s32, s32, s32, s32, s32) asm("func_08094374");
extern void DestroySprite(uintptr_t);
extern void QueueCopy(u32, u32, u32) asm("func_08095208");
extern s32 IsScreenTransitionComplete(void) asm("func_0809669C");
extern void DisableDisplayWindows(void) asm("func_0809534C");
extern void RequestWindowRefresh(void) asm("func_080972C8");
extern void PrintWindowTextAt(uintptr_t, u8, u8, u16, u16) asm("func_080981F0");
extern void FormatNumberText(s32, s32, s32, uintptr_t) asm("func_08098284");
extern u8 CountEncodedTextGlyphs(uintptr_t) asm("func_08098B58");
extern void RunMenuScript(uintptr_t) asm("func_08098BB4");
extern void AppendString(uintptr_t, uintptr_t) asm("func_08099F5C");
extern void CopyBytes(void *, const void *, s32) asm("func_080ED038");
extern void CopyString(uintptr_t, uintptr_t) asm("func_080ED128");
extern void PlayOrContinueSong(s32) asm("func_08092E74");
extern void PlaySong(s32) asm("func_08092E84");
extern void StopSong(s32) asm("func_08092EA0");
extern s32 WriteIndefiniteArticleForItemName(uintptr_t dst, uintptr_t name) asm("func_0809F770");
extern s32 AddPlayerZoid(u8 model_id, u8 pal_var) asm("func_080E5A18");
extern s32 AddPlayerZoidWithPilot(u8 model_id, u8 pal_var, u8 pilot_id) asm("func_080E5C8C");
extern s32 AddEquipmentToInventory(u16 eq_id, s32 qty) asm("func_080E5CE4");
extern s32 AddRecoveryItemsToInventory(u8 item_id, u8 qty) asm("func_080E5D6C");
extern s32 UnlockZoidData(s32 model_id) asm("func_080E5DC4");
extern s32 AddZoidCoresToInventory(u8 core_id, u8 qty) asm("func_080E5E0C");
extern s32 AddPlayerMoney(s32 amount) asm("func_080E5E64");
extern s32 UnlockDeckCommand(u8 cmd_id) asm("func_080E5EBC");
extern s32 AssignZoidToPlayerTeam(s32 team_slot, s32 zoid_slot) asm("func_080E5FA8");
extern s32 AddOrReactivatePlayerPilot(u8 pilot_id) asm("func_080E6C78");
extern void InitializePlayerAuxiliaryPilot(s32 aux_slot, uintptr_t pilot_ptr) asm("func_080E6E04");
extern void RemovePlayerPilot(u8 pilot_slot) asm("func_080E6E98");
extern u8 AddTemporaryPlayerZoidWithPilot(u8 model_id, u8 pal_var, u8 pilot_id) asm("func_080E6EEC");
extern void RemovePlayerPilotAndTemporaryZoid(u8 pilot_slot) asm("func_080E6F6C");
extern void YieldTaskForUpdates(s32) asm("func_080ED17C");
extern void LoadSpriteGraphicsFromTable(uintptr_t, s32, s32, s32) asm("func_0809AA64");

extern u16 GetFieldBackgroundTile(u8, s32, s32) asm("func_0809D5F4");
extern void UpdateFieldDisplay(void) asm("func_0809DFFC");
extern u8 FindFieldActorSlot(u8) asm("func_080A9EF0");
extern s32 GetFieldActorAnimationIndex(uintptr_t) asm("func_080A9A54");

/*
 * Active script cursor trampoline for 32-bit EWRAM cursors (0x020314C4[70]).
 * Commands receive `void **cursor` pointing to g_active_script_cursor, and
 * SeekEventCommand keeps both cursors32[slot] and g_active_script_cursor in sync.
 */
static s32 g_active_script_slot = -1;
static void *g_active_script_cursor = NULL;

void SeekEventCommand(u16 script_slot, s32 target_opcode, u8 choice_id) asm("func_080A016C");
void SeekEventCommand(u16 script_slot, s32 target_opcode, u8 choice_id) {
    u32 *cursors32 = (u32 *)GBA_PTR(0x020314C4u);
    const u8 *command_lengths = (const u8 *)GBA_PTR(0x087A17FCu);
    u8 *cur = (u8 *)(uintptr_t)cursors32[script_slot];
    if ((s32)script_slot == g_active_script_slot && g_active_script_cursor != NULL) {
        cur = (u8 *)g_active_script_cursor;
    }

    u8 nesting[4] = {0, 0, 0, 0};
    u8 depth = 0;
    u8 terminators = 0;
    s16 selector_s16 = (s16)target_opcode;
    s32 selector_value = (s32)selector_s16;
    u16 selector_class = (u16)(selector_s16 - 0x0F);
    u32 steps = 0;

    goto check_selector_class;

decrement_terminators:
    terminators--;

check_selected_opcode:
    if (steps >= 4096u) {
        goto done;
    }
    if (selector_value == 0x12 && cur[0] == 0x12) {
        if (depth == 1) {
            if (cur[1] == choice_id) {
                goto done;
            }
        } else if (depth > 0 && --nesting[depth - 1] == 0) {
            depth--;
        }
    }
    if (selector_value == -1 || (s32)cur[0] == selector_value) {
        if (selector_class <= 1u) {
            goto scan_terminators;
        }
        if (selector_value != 0x12) {
            goto done;
        }
    }

check_selector_class:
    if (selector_class > 1u) {
        goto check_nesting;
    }

scan_terminators:
    if (cur[0] == 0x0E || cur[0] == 0x19 || cur[0] == 0x1A || cur[0] == 0x1B || cur[0] == 0x1C) {
        terminators++;
    }

check_nesting:
    if (selector_value == 0x12 && cur[0] == 0x11) {
        if (depth < 4) {
            nesting[depth++] = 0;
        }
    }
    if (++steps > 4096u) {
        goto done;
    }

    switch (cur[0]) {
        case 0x09: { /* EVENT_START_SCRIPTS */
            u8 count = cur[1];
            cur += 2u + (u32)count * 4u;
            break;
        }
        case 0x20: /* EVENT_TEXT */
            cur += 1;
            while (cur[0] != 0) {
                if (cur[0] == 1) {
                    cur += 1;
                } else if (cur[0] == 2) {
                    cur += 2;
                } else if (cur[0] == 0x0D && depth != 0) {
                    nesting[depth - 1]++;
                }
                cur += 1;
            }
            cur += 1;
            break;
        default: {
            u8 len = command_lengths[cur[0]];
            if (len == 0u) {
                fprintf(stderr,
                        "[SeekEventCommand] Zero-length opcode 0x%02X at 0x%08X in slot %u\n",
                        cur[0], (u32)(uintptr_t)cur, script_slot);
                goto done;
            }
            cur += len;
            break;
        }
    }

    if (selector_class > 1u) {
        goto check_selected_opcode;
    }
    if (cur[0] != (u8)selector_s16) {
        goto check_selected_opcode;
    }
    if (terminators == 1) {
        goto done;
    }
    goto decrement_terminators;

done:
    cursors32[script_slot] = (u32)(uintptr_t)cur;
    if ((s32)script_slot == g_active_script_slot) {
        g_active_script_cursor = cur;
    }
}

void RunEventScripts(void) asm("func_080A67E4");
void RunEventScripts(void) {
    *(volatile u8 *)GBA_PTR(0x020316F7u) = 0;
    u32 *cursors32 = (u32 *)GBA_PTR(0x020314C4u);
    const u32 *handlers32 = (const u32 *)GBA_PTR(0x087A190Cu);

    for (u32 step = 0; step < 4096u; step++) {
        for (u32 slot = 0; slot < 70u; slot++) {
            u32 slot_steps = 0;
            while (cursors32[slot] != 0u && slot_steps++ < 1024u) {
                u8 opcode = *(const u8 *)GBA_PTR(cursors32[slot]);
                u32 handler_addr = handlers32[opcode];

                if (!native_lookup_rom_func(handler_addr)) {
                    const u8 *cmd_lens = (const u8 *)GBA_PTR(0x087A17FCu);
                    static u8 warned_op[256];
                    u32 prev_cur = cursors32[slot];
                    if (cmd_lens[opcode] != 0u &&
                        (opcode == 0x03u || opcode == 0x04u ||
                         (opcode >= 0x4Fu && opcode <= 0x65u))) {
                        if (!warned_op[opcode]) {
                            warned_op[opcode] = 1;
                            fprintf(stderr,
                                    "[RunEventScripts] Unimplemented battle opcode 0x%02X (handler=0x%08X) in slot %u; skipping command.\n",
                                    opcode, handler_addr, slot);
                        }
                        SeekEventCommand((u16)slot, -1, 0);
                        if (cursors32[slot] != prev_cur) {
                            continue;
                        }
                    }
                    if (!warned_op[opcode]) {
                        warned_op[opcode] = 1;
                        fprintf(stderr,
                                "[RunEventScripts] Unimplemented opcode 0x%02X (handler=0x%08X) in slot %u; clearing slot.\n",
                                opcode, handler_addr, slot);
                    }
                    cursors32[slot] = 0u;
                    break;
                }

                g_active_script_slot = (s32)slot;
                g_active_script_cursor = (void *)(uintptr_t)cursors32[slot];

                if (opcode == 0x42u) { /* EVENT_CHANGE_MAP */
                    CallFunctionR2(slot, (uintptr_t)&g_active_script_cursor, handler_addr);
                    cursors32[slot] = (u32)(uintptr_t)g_active_script_cursor;
                    g_active_script_slot = -1;
                    g_active_script_cursor = NULL;
                    return;
                }

                {
                    /* Map loads / window re-initialisation wipe the message windows and sprite
                     * pool without clearing the event message state, which makes EventShowText
                     * skip re-opening the dialogue window. Resync the state if the window is gone. */
                    if ((opcode == 0x20u || opcode == 0x21u) &&
                        *(volatile u32 *)GBA_PTR(0x02021690u) != 10u) {
                        volatile u8 *msg_state = (volatile u8 *)GBA_PTR(0x02030666u);
                        if (*msg_state != 0u) {
                            u32 win1 = (u32)GetWindow(1);
                            if (win1 == 0u || (*(volatile u32 *)GBA_PTR(win1) & 1u) == 0u) {
                                *msg_state = 0u;
                                *(volatile u32 *)GBA_PTR(0x02031744u) = 0u;
                            }
                        }
                    }
                }
                {
                    static int trace_events = -1;
                    if (trace_events < 0) trace_events = getenv("ZOIDS_TRACE_EVENTS") != NULL;
                    if (trace_events && (opcode == 0x20u || opcode == 0x21u || opcode == 0x27u || opcode == 0x28u)) {
                        fprintf(stderr, "[EventTrace] slot=%u op=0x%02X cursor=0x%08X mode=%u map=0x%02X\n",
                                slot, opcode, cursors32[slot],
                                *(volatile u32 *)GBA_PTR(0x02021690u),
                                *(volatile u8 *)GBA_PTR(0x020316F4u));
                    }
                }
                s32 res = CallFunctionR2(slot, (uintptr_t)&g_active_script_cursor, handler_addr);
                cursors32[slot] = (u32)(uintptr_t)g_active_script_cursor;
                g_active_script_slot = -1;
                g_active_script_cursor = NULL;

                u8 post_op = (cursors32[slot] != 0u) ? *(const u8 *)GBA_PTR(cursors32[slot]) : 0u;
                if (post_op == 0x00 || post_op == 0x0B ||
                    (post_op == 0x0C && *(volatile u8 *)GBA_PTR(0x020316F6u) != 0) ||
                    post_op == 0x0D || post_op == 0x35 || post_op == 0x46 ||
                    post_op == 0x47 || post_op == 0x48 || post_op == 0x49 ||
                    post_op == 0x85 || post_op == 0x8E || post_op == 0x90 ||
                    post_op == 0x84) {
                    if (*(volatile u32 *)GBA_PTR(0x02021690u) != 10u /* GAME_MODE_BATTLE_SCENE */) {
                        u32 *portrait_sprite = (u32 *)GBA_PTR(0x02031744u);
                        if (*portrait_sprite != 0u) {
                            DestroySprite(*portrait_sprite);
                            *portrait_sprite = 0u;
                        }
                        volatile u8 *msg_state = (volatile u8 *)GBA_PTR(0x02030666u);
                        if (*msg_state != 0u) {
                            if (*msg_state == 1u) {
                                RunMenuScript(0x080177F5u);
                            } else {
                                RunMenuScript(0x080177FAu);
                            }
                            RunMenuScript(0x080177FDu);
                            *msg_state = 0u;
                        }
                    }
                }

                if ((res & 0xFF) != 0) { /* != EVENT_CONTINUE */
                    break;
                }
            }
        }
        YieldTaskForUpdates(1);
    }
}

s32 EventStartScripts(s32 script_slot, void **cursor) asm("func_080A08E4");
s32 EventStartScripts(s32 script_slot, void **cursor) {
    u8 *cmd = (u8 *)*cursor;
    u8 count = cmd[1];
    u32 *primary = (u32 *)GBA_PTR(0x020314C4u);
    u32 *secondary = (u32 *)GBA_PTR(0x020315DCu);

    for (u32 i = 0; i < count; i++) {
        u32 slot = 0;
        while (slot < 70u && primary[slot] != 0u) {
            slot++;
        }
        if (slot < 70u) {
            const u8 *entry = cmd + 2u + i * 4u;
            u32 addr = (u32)entry[0] | ((u32)entry[1] << 8) | ((u32)entry[2] << 16) | ((u32)entry[3] << 24);
            secondary[slot] = addr;
            primary[slot] = addr;
        }
    }
    SeekEventCommand((u16)(u8)script_slot, -1, 0);
    return 0;
}

static void show_asset_article_message(const u8 *prefix_rom, u32 prefix_bytes, uintptr_t item_name,
                                       const u8 *suffix_rom, u32 suffix_bytes) {
    u16 *msg = (u16 *)GBA_PTR(0x02031756u);
    CopyBytes(msg, prefix_rom, (s32)prefix_bytes);
    u32 base_len = prefix_bytes / 2u; /* e.g. 23 bytes -> 11 u16s */
    u8 art_len = (u8)WriteIndefiniteArticleForItemName((uintptr_t)(msg + base_len), item_name);
    CopyBytes(msg + base_len + art_len, (const void *)GBA_PTR(0x08103B0Cu), 3);
    u32 pos = base_len + art_len + 1u;
    msg[pos++] = 0x0201u; /* highlight prefix */
    CopyString((uintptr_t)(msg + pos), item_name);
    u8 name_len = CountEncodedTextGlyphs(item_name);
    pos += name_len;
    msg[pos++] = 1u;
    CopyBytes(msg + pos, suffix_rom, (s32)suffix_bytes);
    *(volatile u32 *)GBA_PTR(0x0200A888u) = 0x02031756u;
    RunMenuScript(0x080177D5u);
}

static void show_asset_named_message(const u8 *prefix_rom, u32 prefix_bytes, u32 prefix_u16s,
                                     uintptr_t item_name, const u8 *suffix_rom, u32 suffix_bytes) {
    u16 *msg = (u16 *)GBA_PTR(0x02031756u);
    CopyBytes(msg, prefix_rom, (s32)prefix_bytes);
    u32 pos = prefix_u16s;
    msg[pos++] = 0x0201u;
    CopyString((uintptr_t)(msg + pos), item_name);
    u8 name_len = CountEncodedTextGlyphs(item_name);
    pos += name_len;
    msg[pos++] = 1u;
    CopyBytes(msg + pos, suffix_rom, (s32)suffix_bytes);
    *(volatile u32 *)GBA_PTR(0x0200A888u) = 0x02031756u;
    RunMenuScript(0x080177D5u);
}

u32 EventUpdatePlayerAssetsAndRoster(u8 script_slot, u8 **cursor) asm("func_080A3A40");
u32 EventUpdatePlayerAssetsAndRoster(u8 script_slot, u8 **cursor) {
    const u8 *cmd = *cursor;
    u8 op = cmd[0];
    u8 bgm = *(volatile u8 *)GBA_PTR(0x02030667u);
    StopSong(bgm);
    PlaySong(0x5B);
    *(volatile u8 *)GBA_PTR(0x02030664u) = 1u;

    u32 *portrait = (u32 *)GBA_PTR(0x02031744u);
    if (*portrait != 0u) {
        DestroySprite(*portrait);
        *portrait = 0u;
    }
    if (*(volatile u32 *)GBA_PTR(0x02021690u) != 10u || *(volatile u8 *)GBA_PTR(0x02031748u) != 0u) {
        if (*(volatile u8 *)GBA_PTR(0x02030666u) != 0u) {
            if (*(volatile u8 *)GBA_PTR(0x02030666u) == 1u) {
                RunMenuScript(0x080177F5u);
            }
        }
        RunMenuScript(0x080177EDu);
        *(volatile u8 *)GBA_PTR(0x02030666u) = 2u;
    }

    switch (op) {
    case 0x66: /* EVENT_ADD_PLAYER_ZOID */
    case 0x67: /* EVENT_ADD_FLAGGED_PLAYER_ZOID */ {
        u8 z_slot = (u8)AddPlayerZoid(cmd[1], cmd[2]);
        if (op == 0x67 && z_slot != 0u) {
            u16 *flags = (u16 *)GBA_PTR(0x020218E8u + (u32)z_slot * 0x70u + 4u);
            *flags |= 0x20u;
        }
        uintptr_t name = *(const u32 *)GBA_PTR(0x087EDD54u + (u32)cmd[1] * 4u);
        show_asset_article_message((const u8 *)GBA_PTR(0x08103AF4u), 23, name,
                                   (const u8 *)GBA_PTR(0x08103B10u), 12);
        break;
    }
    case 0x68: /* EVENT_ADD_PLAYER_ZOID_WITH_PILOT */
    case 0x69: /* EVENT_ADD_FLAGGED_PLAYER_ZOID_WITH_PILOT */ {
        if (op == 0x68) {
            AddPlayerZoidWithPilot(cmd[1], cmd[2], cmd[3]);
        } else {
            u8 z_slot = (u8)AddPlayerZoid(cmd[1], cmd[2]);
            u8 p_slot = (u8)AddOrReactivatePlayerPilot(cmd[3]);
            if (z_slot != 0u && p_slot != 0u) {
                u8 *zoid = (u8 *)GBA_PTR(0x020218E8u + (u32)z_slot * 0x70u);
                zoid[2] = p_slot;
                *(u16 *)(zoid + 4) |= 0x20u;
                u8 *pilot = (u8 *)GBA_PTR(0x020218E4u + 0x5A90u + ((u32)p_slot << 6));
                pilot[1] = z_slot;
            }
        }
        uintptr_t zname = *(const u32 *)GBA_PTR(0x087EDD54u + (u32)cmd[1] * 4u);
        show_asset_article_message((const u8 *)GBA_PTR(0x08103AF4u), 23, zname,
                                   (const u8 *)GBA_PTR(0x08103B10u), 12);
        break;
    }
    case 0x6A: /* EVENT_ADD_PLAYER_PILOT */ {
        AddOrReactivatePlayerPilot(cmd[1]);
        break;
    }
    case 0x6B: /* EVENT_REMOVE_PLAYER_PILOT */ {
        const u8 *pilots = (const u8 *)GBA_PTR(0x02027378u);
        for (u8 s = 1; s <= 0x34u; s++) {
            if (pilots[(u32)s << 6] == cmd[1]) {
                RemovePlayerPilot(s);
                break;
            }
        }
        break;
    }
    case 0x6C: /* EVENT_ADD_TEMPORARY_PLAYER_ZOID_WITH_PILOT */
    case 0x6D: /* EVENT_ADD_TEMPORARY_PLAYER_ZOID_WITH_PILOT_TO_TEAM */ {
        u8 z_slot = AddTemporaryPlayerZoidWithPilot(cmd[1], cmd[2], cmd[3]);
        if (op == 0x6D && z_slot != 0u) {
            const u8 *team = (const u8 *)GBA_PTR(0x020218E4u + 0x690Cu);
            for (u8 t = 0; t < 6u; t++) {
                if (team[t] == 0u) {
                    AssignZoidToPlayerTeam(t, z_slot);
                    break;
                }
            }
        }
        break;
    }
    case 0x6E: /* EVENT_REMOVE_PLAYER_PILOT_AND_TEMPORARY_ZOID */ {
        const u8 *pilots = (const u8 *)GBA_PTR(0x02027378u);
        for (u8 s = 1; s <= 0x34u; s++) {
            if (pilots[(u32)s << 6] == cmd[1]) {
                RemovePlayerPilotAndTemporaryZoid(s);
                break;
            }
        }
        break;
    }
    case 0x6F: /* EVENT_INITIALIZE_PROTAGONIST_AUXILIARY_PILOT */ {
        const u8 *pilots = (const u8 *)GBA_PTR(0x02027378u);
        for (u8 s = 1; s <= 0x34u; s++) {
            if (pilots[(u32)s << 6] == cmd[1]) {
                InitializePlayerAuxiliaryPilot(1, 0x02027378u + ((u32)s << 6));
                break;
            }
        }
        break;
    }
    case 0x70: /* EVENT_ADD_PLAYER_EQUIPMENT */ {
        uintptr_t name = *(const u32 *)GBA_PTR(0x087EE170u + (u32)cmd[1] * 4u);
        show_asset_article_message((const u8 *)GBA_PTR(0x08103AF4u), 23, name,
                                   (const u8 *)GBA_PTR(0x08103BE4u), 16);
        if ((AddEquipmentToInventory(cmd[1], 1) & 0xFF) == 0) {
            CopyBytes((void *)GBA_PTR(0x02031756u), (const void *)GBA_PTR(0x08103BF4u), 51);
            *(volatile u32 *)GBA_PTR(0x0200A888u) = 0x02031756u;
            RunMenuScript(0x080177D5u);
        }
        break;
    }
    case 0x71: /* EVENT_ADD_PLAYER_RECOVERY_ITEM */ {
        uintptr_t name = *(const u32 *)GBA_PTR(0x087EEE10u + (u32)cmd[1] * 4u);
        show_asset_article_message((const u8 *)GBA_PTR(0x08103AF4u), 23, name,
                                   (const u8 *)GBA_PTR(0x08103C28u), 13);
        if ((AddRecoveryItemsToInventory(cmd[1], 1) & 0xFF) == 0) {
            CopyBytes((void *)GBA_PTR(0x02031756u), (const void *)GBA_PTR(0x08103BF4u), 51);
            *(volatile u32 *)GBA_PTR(0x0200A888u) = 0x02031756u;
            RunMenuScript(0x080177D5u);
        }
        break;
    }
    case 0x72: /* EVENT_UNLOCK_PLAYER_ZOID_DATA */ {
        uintptr_t name = *(const u32 *)GBA_PTR(0x087EDD54u + (u32)cmd[1] * 4u);
        show_asset_named_message((const u8 *)GBA_PTR(0x08103C38u), 31, 15, name,
                                 (const u8 *)GBA_PTR(0x08103C58u), 12);
        if ((UnlockZoidData(cmd[1]) & 0xFF) == 0) {
            CopyBytes((void *)GBA_PTR(0x02031756u), (const void *)GBA_PTR(0x08103C64u), 45);
            *(volatile u32 *)GBA_PTR(0x0200A888u) = 0x02031756u;
            RunMenuScript(0x080177D5u);
        }
        break;
    }
    case 0x73: /* EVENT_ADD_PLAYER_ZOID_CORE */ {
        uintptr_t name = *(const u32 *)GBA_PTR(0x087EEE60u + (u32)cmd[1] * 4u);
        show_asset_named_message((const u8 *)GBA_PTR(0x08103C38u), 31, 15, name,
                                 (const u8 *)GBA_PTR(0x08103C94u), 14);
        if ((AddZoidCoresToInventory(cmd[1], 1) & 0xFF) == 0) {
            CopyBytes((void *)GBA_PTR(0x02031756u), (const void *)GBA_PTR(0x08103BF4u), 51);
            *(volatile u32 *)GBA_PTR(0x0200A888u) = 0x02031756u;
            RunMenuScript(0x080177D5u);
        }
        break;
    }
    case 0x74: /* EVENT_UNLOCK_PLAYER_DECK_COMMAND */ {
        uintptr_t name = *(const u32 *)GBA_PTR(0x087EF130u + (u32)cmd[1] * 4u);
        show_asset_named_message((const u8 *)GBA_PTR(0x08103CA4u), 33, 16, name,
                                 (const u8 *)GBA_PTR(0x08103CC8u), 29);
        if ((UnlockDeckCommand(cmd[1]) & 0xFF) == 0) {
            CopyBytes((void *)GBA_PTR(0x02031756u), (const void *)GBA_PTR(0x08103CE8u), 45);
            *(volatile u32 *)GBA_PTR(0x0200A888u) = 0x02031756u;
            RunMenuScript(0x080177D5u);
        }
        break;
    }
    case 0x75: /* EVENT_ADD_PLAYER_MONEY */ {
        u16 *msg = (u16 *)GBA_PTR(0x02031756u);
        CopyBytes(msg, (const void *)GBA_PTR(0x08103AF4u), 23);
        msg[11] = 0x0201u;
        s32 amount = (s32)cmd[1] * 100;
        FormatNumberText(amount, 7, 0, 0x02031756u + 24u);
        u8 nlen = CountEncodedTextGlyphs(0x02031756u + 24u);
        CopyBytes(msg + 12 + nlen, (const void *)GBA_PTR(0x08103D18u), 5);
        msg[13 + nlen] = 1u;
        msg[14 + nlen] = 0u;
        *(volatile u32 *)GBA_PTR(0x0200A888u) = 0x02031756u;
        RunMenuScript(0x080177D5u);
        AddPlayerMoney(amount);
        break;
    }
    default:
        break;
    }

    StopSong(0x5B);
    PlayOrContinueSong(bgm);
    SeekEventCommand(script_slot, -1, 0);
    return 0;
}

s32 EventWaitForSceneActions(u8 script_slot) asm("func_080A09C8");
s32 EventWaitForSceneActions(u8 script_slot) {
    volatile u8 *event_active = (volatile u8 *)GBA_PTR(0x02030664u);
    u16 *queues = (u16 *)GBA_PTR(0x02030668u);
    u32 *event_sprites = (u32 *)GBA_PTR(0x02031940u);
    u8 *sprite_moves = (u8 *)GBA_PTR(0x02031840u);
    volatile u32 *game_mode = (volatile u32 *)GBA_PTR(0x02021690u);

    *event_active = 1;
    for (u32 step = 0; step < 4096u; step++) {
        u32 finished_actors = 0;
        u32 finished_sprites = 0;
        u32 mode = *game_mode;

        if (mode == 3u /* GAME_MODE_FIELD */) {
            while (finished_actors <= 13u) {
                if (*(u16 *)((u8 *)queues + finished_actors * 0x100u) != 0) {
                    break;
                }
                finished_actors++;
            }
            for (u32 i = 0; i <= 15u; i++) {
                if (event_sprites[i] != 0u && ((*(u32 *)GBA_PTR(event_sprites[i]) & 1u) == 0u)) {
                    event_sprites[i] = 0u;
                }
            }
            while (finished_sprites <= 15u) {
                if (event_sprites[finished_sprites] != 0u) {
                    if ((*(u32 *)GBA_PTR(event_sprites[finished_sprites]) & 4u) == 0u) {
                        break;
                    }
                    if (sprite_moves[finished_sprites * 16u] != 0u) {
                        break;
                    }
                }
                finished_sprites++;
            }
        }

        if ((IsScreenTransitionComplete() << 24) != 0) {
            if (*game_mode == 3u && finished_actors == 14u && finished_sprites == 16u &&
                *(volatile u8 *)GBA_PTR(0x02031749u) == 0u) {
                SeekEventCommand(script_slot, -1, 0);
                *(volatile u8 *)GBA_PTR(0x020316F6u) = 0;
                return 0;
            }
            if (*game_mode != 3u) {
                SeekEventCommand(script_slot, -1, 0);
                *(volatile u8 *)GBA_PTR(0x020316F6u) = 0;
                return 0;
            }
        }

        if (*game_mode == 3u) {
            volatile u8 *flag = (volatile u8 *)GBA_PTR(0x020316F6u);
            if (*flag == 0u) {
                UpdateFieldDisplay();
                *flag = 1u;
                continue;
            }
        }

        *(volatile u8 *)GBA_PTR(0x020316F6u) = 1u;
        YieldTaskForUpdates(1);
    }
    return 0;
}

void CreateEventSprite(u8 sprite_slot, u8 resource_id, u8 animation_id, u16 x_bits, u16 y_bits, u8 playback_mode) asm("func_0809F94C");
void CreateEventSprite(u8 sprite_slot, u8 resource_id, u8 animation_id, u16 x_bits, u16 y_bits, u8 playback_mode) {
    u32 *event_sprites = (u32 *)GBA_PTR(0x02031940u);
    const u16 *res_ids = (const u16 *)GBA_PTR(0x020317DCu);
    const u16 *tile_offs = (const u16 *)GBA_PTR(0x020317FCu);
    const u16 *pal_banks = (const u16 *)GBA_PTR(0x0203181Cu);

    if (event_sprites[sprite_slot] != 0u) {
        return;
    }
    for (u8 idx = 0; idx < 16u; idx++) {
        if (res_ids[idx] == resource_id) {
            s32 flags = 0x10C0;
            if (playback_mode == 1) flags |= 0x20;
            else if (playback_mode == 2) flags |= 0x10;
            event_sprites[sprite_slot] = CreateSpriteFromTable(
                0x087AFA94u, resource_id, animation_id, (s16)x_bits, (s16)y_bits,
                tile_offs[idx], pal_banks[idx], flags, 0);
            return;
        }
    }
}

void BeginEventSpriteMovement(u8 sprite_slot, s32 target_x_bits, u16 target_y_bits, u8 duration_updates) asm("func_0809FA24");
void BeginEventSpriteMovement(u8 sprite_slot, s32 target_x_bits, u16 target_y_bits, u8 duration_updates) {
    u32 *event_sprites = (u32 *)GBA_PTR(0x02031940u);
    u8 *m = (u8 *)GBA_PTR(0x02031840u + (u32)sprite_slot * 16u);
    u32 spr = event_sprites[sprite_slot];
    if (!spr) return;

    m[0] = 1;
    s32 sx = (s32)*(u16 *)GBA_PTR(spr + 4u);
    s32 dx = (s16)target_x_bits - sx;
    if (dx < 0) {
        *(s16 *)(m + 4) = (s16)(-dx);
        m[1] = 1;
    } else {
        *(s16 *)(m + 4) = (s16)dx;
        m[1] = 0;
    }
    s32 sy = (s32)*(u16 *)GBA_PTR(spr + 6u);
    s32 dy = (s16)target_y_bits - sy;
    if (dy < 0) {
        *(s16 *)(m + 6) = (s16)(-dy);
        m[2] = 1;
    } else {
        *(s16 *)(m + 6) = (s16)dy;
        m[2] = 0;
    }
    m[12] = duration_updates;
    *(s16 *)(m + 8) = 0;
    *(s16 *)(m + 10) = 0;
    m[13] = 0;
}

void RunEventSpriteMovementTask(void) asm("func_0809FA9C");
void RunEventSpriteMovementTask(void) {
    u32 *event_sprites = (u32 *)GBA_PTR(0x02031940u);
    u8 *moves = (u8 *)GBA_PTR(0x02031840u);
    s32 pending;
    do {
        pending = 0;
        for (u32 slot = 0; slot <= 15u; slot++) {
            u32 spr = event_sprites[slot];
            u8 *m = moves + slot * 16u;
            if (spr != 0u && m[0] != 0u) {
                u8 dur = m[12];
                *(s16 *)(m + 8) += *(s16 *)(m + 4);
                while (*(s16 *)(m + 8) > (s16)dur) {
                    if (m[1] == 0) *(u16 *)GBA_PTR(spr + 4u) += 1;
                    else *(u16 *)GBA_PTR(spr + 4u) -= 1;
                    *(s16 *)(m + 8) -= (s16)dur;
                }
                *(s16 *)(m + 10) += *(s16 *)(m + 6);
                while (*(s16 *)(m + 10) > (s16)dur) {
                    if (m[2] == 0) *(u16 *)GBA_PTR(spr + 6u) += 1;
                    else *(u16 *)GBA_PTR(spr + 6u) -= 1;
                    *(s16 *)(m + 10) -= (s16)dur;
                }
                m[13]++;
                if (m[13] >= dur) {
                    m[0] = 0;
                } else {
                    pending = 1;
                }
            }
        }
        YieldTaskForUpdates(1);
    } while (pending != 0);
}

void DestroyEventSprite(u8 sprite_slot) asm("func_0809FB78");
void DestroyEventSprite(u8 sprite_slot) {
    u32 *event_sprites = (u32 *)GBA_PTR(0x02031940u);
    u8 *moves = (u8 *)GBA_PTR(0x02031840u);
    if (event_sprites[sprite_slot] != 0u) {
        DestroySprite(event_sprites[sprite_slot]);
        event_sprites[sprite_slot] = 0u;
        moves[(u32)sprite_slot * 16u] = 0;
    }
}

void CreateWorldMapStructureSprite(void) asm("func_080A6148");
void CreateWorldMapStructureSprite(void) {
    const u8 *state = (const u8 *)GBA_PTR(0x0202ECF4u);
    LoadSpriteGraphicsFromTable(0x087AEAE8u, (u8)(state[0x1Eu] + 11), 0x350, 10);
    u32 spr = CreateSpriteFromTable(
        0x087AFB48u, 12, 4,
        (s16)(state[0x1Fu] << 4), (s32)(state[0x20u] << 4),
        0x350, 10, 0x410C8, 0);
    *(u32 *)GBA_PTR(0x020314A0u) = spr;
    if (spr != 0u) {
        *(u16 *)GBA_PTR(spr + 0x0Au) = 0xFFF8u;
    }
}

void StreamFieldBackgroundTilemaps(void) asm("func_0809DD80");
void StreamFieldBackgroundTilemaps(void) {
    u16 *map_id = (u16 *)GBA_PTR(0x0202ECF4u);
    u32 *tilemaps = (u32 *)GBA_PTR(0x02032E88u);
    s32 *cam = (s32 *)GBA_PTR(0x03000054u);
    s16 *origins = (s16 *)GBA_PTR(0x0203249Cu); /* 2 x (x, y) s16 pairs */

    for (u8 layer = 0; layer <= 1; layer++) {
        u32 tm = tilemaps[layer];
        if ((tm >= 0x02000000u && tm < 0x02040000u) || (tm >= 0x08000000u && tm < 0x08800000u)) {
            u32 screen_base;
            s32 cam_x_tile;
            if (*map_id != 0 || layer == 0) {
                screen_base = 0x06000000u + ((u32)layer << 11);
                cam_x_tile = cam[layer * 2] >> 11;
            } else {
                screen_base = 0x0600F800u;
                cam_x_tile = cam[6] >> 11;
            }
            s32 delta = (cam_x_tile - origins[layer * 2]) & 0x1FF;
            if (delta != 0) {
                s16 tx = (delta == 0x1FF) ? (s16)(origins[layer * 2] - 1) : (s16)(origins[layer * 2] + 0x1F);
                s16 sy = origins[layer * 2 + 1];
                u32 col_base = screen_base + (u32)((tx & 0x1F) * 2);
                for (s16 row = 0; row <= 0x14; row++) {
                    s16 ty = (s16)(sy + row);
                    u16 tile = GetFieldBackgroundTile(layer, tx, ty);
                    *(volatile u16 *)GBA_PTR(col_base + (u32)((ty & 0x1F) << 6)) = tile;
                }
            }
        }
        if (*map_id != 0 || layer == 0) {
            origins[layer * 2] = (s16)(cam[layer * 2] >> 11);
        } else {
            origins[layer * 2] = (s16)(cam[6] >> 11);
        }
    }

    for (u8 layer = 0; layer <= 1; layer++) {
        u32 tm = tilemaps[layer];
        if ((tm >= 0x02000000u && tm < 0x02040000u) || (tm >= 0x08000000u && tm < 0x08800000u)) {
            u32 screen_base;
            s32 cam_y_tile;
            if (*map_id != 0 || layer == 0) {
                screen_base = 0x06000000u + ((u32)layer << 11);
                cam_y_tile = cam[layer * 2 + 1] >> 11;
            } else {
                screen_base = 0x0600F800u;
                cam_y_tile = cam[7] >> 11;
            }
            s32 delta = (cam_y_tile - origins[layer * 2 + 1]) & 0x1FF;
            if (delta != 0) {
                s16 ty = (delta == 0x1FF) ? (s16)(origins[layer * 2 + 1] - 1) : (s16)(origins[layer * 2 + 1] + 0x15);
                s16 sx = origins[layer * 2];
                u32 row_base = screen_base + (u32)((ty & 0x1F) << 6);
                for (s16 col = 0; col <= 0x1E; col++) {
                    s16 tx = (s16)(sx + col);
                    u16 tile = GetFieldBackgroundTile(layer, tx, ty);
                    *(volatile u16 *)GBA_PTR(row_base + (u32)((tx & 0x1F) * 2)) = tile;
                }
            }
        }
        if (*map_id != 0 || layer == 0) {
            origins[layer * 2 + 1] = (s16)(cam[layer * 2 + 1] >> 11);
        } else {
            origins[layer * 2 + 1] = (s16)(cam[7] >> 11);
        }
    }
}

void UpdateFieldMapDecorationSprites(void) asm("func_0809D734");
void UpdateFieldMapDecorationSprites(void) {
    u16 map_id = *(u16 *)GBA_PTR(0x0202ECF4u);
    u8 decorations_enabled = *(u8 *)GBA_PTR(0x020324B1u);
    u8 *dec_slots = (u8 *)GBA_PTR(0x020324BBu);
    u32 *sprite_slots = (u32 *)GBA_PTR(0x020324E8u);
    const s32 *cam = (const s32 *)GBA_PTR(0x03000054u);
    const s16 *positions = (const s16 *)GBA_PTR((map_id == 0) ? 0x087AFBB4u : 0x087AFCB0u);
    u32 count = (map_id == 0) ? 42u : 3u;
    const u32 *gfx_ptrs = (const u32 *)GBA_PTR(0x087AFB54u);
    const u32 *pal_ptrs = (const u32 *)GBA_PTR(0x087AFB58u);

    for (u32 i = 0; i < count; i++, positions += 3) {
        s32 px = positions[1];
        s32 py = positions[2];
        int visible = decorations_enabled != 0 &&
            (px + 2) * 0x800 > cam[0] && (px - 2) * 0x800 < cam[0] + 0xF000 &&
            (py + 2) * 0x800 > cam[1] && (py - 2) * 0x800 < cam[1] + 0xA000;

        if (dec_slots[i] == 0xFFu) {
            if (visible) {
                u8 slot = 0;
                while (slot < 42u && sprite_slots[slot] != 0u) {
                    slot++;
                }
                if (slot < 42u) {
                    u32 idx = (u32)positions[0] * 2u; /* 8-byte entry = 2 u32s */
                    u32 tile_off = (u32)slot * 16u + 0x200u;
                    QueueCopy(gfx_ptrs[idx], 0x06010000u + (tile_off << 5), 0x200u);
                    QueueCopy(pal_ptrs[idx], 0x05000200u + ((u32)(12 - slot) << 5), 0x20u);
                    sprite_slots[slot] = CreateSprite(
                        0x0842558Cu, 0x08425598u, 0,
                        px * 8, py * 8, (u16)tile_off, (u16)(12 - slot), 0x13C8, 0);
                    dec_slots[i] = slot;
                }
            }
        } else if (!visible) {
            u8 slot = dec_slots[i];
            DestroySprite(sprite_slots[slot]);
            sprite_slots[slot] = 0u;
            dec_slots[i] = 0xFFu;
        }
    }
}

void ShowFieldMapName(s32 map_id) asm("func_0809E8CC");
void ShowFieldMapName(s32 map_id) {
    u8 *name_buf = (u8 *)GBA_PTR(0x02030564u);
    u8 *num_buf = (u8 *)GBA_PTR(0x020305E4u);
    const u8 *map_defs = (const u8 *)GBA_PTR(0x087C4434u);
    const u32 *group_names = (const u32 *)GBA_PTR(0x087EF4E0u);

    u8 group_id = map_defs[(u32)map_id * 0x20u + 0x1Du];
    CopyString((uintptr_t)name_buf, group_names[group_id]);

    s32 floor_num = -1;
    u32 suffix_rom = 0x08103AC8u;
    if ((u32)(map_id - 0x49) <= 3u) floor_num = map_id - 0x48;
    else if ((u32)(map_id - 0x80) <= 4u) floor_num = map_id - 0x7F;
    else if ((u32)(map_id - 0x8C) <= 4u) { floor_num = map_id - 0x8B; suffix_rom = 0x08103AF0u; }
    else if ((u32)(map_id - 0x96) <= 3u) floor_num = map_id - 0x95;
    else if ((u32)(map_id - 0x9A) <= 4u) floor_num = map_id - 0x99;
    else if ((u32)(map_id - 0xA0) <= 6u) floor_num = map_id - 0x9F;
    else if ((u32)(map_id - 0xA9) <= 3u) floor_num = map_id - 0xA8;
    else if ((u32)(map_id - 0xAE) <= 1u) floor_num = map_id - 0xAD;
    else if ((u32)(map_id - 0xB0) <= 2u) floor_num = map_id - 0xAF;

    if (floor_num >= 0) {
        AppendString((uintptr_t)name_buf, suffix_rom);
        FormatNumberText(floor_num, 1, 0, (uintptr_t)num_buf);
        AppendString((uintptr_t)name_buf, (uintptr_t)num_buf);
        AppendString((uintptr_t)name_buf, 0x08103AE0u);
    }

    RunMenuScript(0x08017ACAu);
    s32 col = (0x1C - (s32)CountEncodedTextGlyphs((uintptr_t)name_buf)) / 2;
    PrintWindowTextAt((uintptr_t)name_buf, 0, 9, (u16)col, 0);
    RequestWindowRefresh();

    for (u32 t = 0; t < 240u; t++) {
        if (*(volatile u32 *)GBA_PTR(0x02021690u) != 3u) {
            break;
        }
        YieldTaskForUpdates(1);
    }
    RunMenuScript(0x08017AD7u);
}

void InitializeFieldActorSprites(uintptr_t actor_addr) asm("func_080A9AFC");
void InitializeFieldActorSprites(uintptr_t actor_addr) {
    u8 *actor = (u8 *)actor_addr;
    u8 model_id = actor[4];
    u8 actor_id = actor[5];
    u16 behavior = *(u16 *)(actor + 6);
    s32 wx = *(s32 *)(actor + 8);
    s32 wy = *(s32 *)(actor + 0x0Cu);
    s32 px = ((wx < 0) ? (wx + 0xFF) : wx) >> 8;
    s32 py = ((wy < 0) ? (wy + 0xFF) : wy) >> 8;
    u8 anim;
    if (behavior != 5) {
        anim = (u8)GetFieldActorAnimationIndex(actor_addr);
    } else {
        u32 bit_index = *(const u32 *)(actor + 0x28u);
        u32 word = *(const u32 *)GBA_PTR(0x0202ECF4u + 0x170u + (bit_index >> 5) * 4u);
        anim = (u8)((word & (1u << (bit_index & 0x1Fu))) != 0u ? 1u : 0u);
    }
    s32 sprite_flags = (behavior != 5) ? 0x004410E0 : 0x004410D0;
    u32 sprite_addr;

    if (model_id != 0x4B) {
        u32 frame_table = *(const u32 *)GBA_PTR(0x087AD208u + (u32)model_id * 16u);
        u16 tile_off = (u16)(actor_id << 4);
        if (frame_table == 0x0827A0C4u) {
            tile_off = 0xD0u;
        } else if (frame_table == 0x0827A28Cu) {
            tile_off = 0x110u;
        }
        u16 pal = (u16)actor_id;
        sprite_addr = CreateSpriteFromTable(0x087AD208u, model_id, anim, (s16)px, py, tile_off, pal, sprite_flags, 0);
    } else {
        u32 *dst_def = (u32 *)GBA_PTR(0x0203299Cu);
        const u32 *src_def = (const u32 *)GBA_PTR(0x087AD208u + 150u * 8u); /* 0x4B0 offset matches decomp definition_offset = 150<<3 */
        dst_def[0] = src_def[0];
        dst_def[1] = src_def[1];
        dst_def[2] = src_def[2];
        const u32 *alt_pals = (const u32 *)GBA_PTR(0x087A1C08u);
        u8 pal_choice = *(u8 *)GBA_PTR(0x020218E4u + 0x6809u);
        dst_def[3] = alt_pals[pal_choice];
        sprite_addr = CreateSpriteFromTable(0x0203299Cu, 0, anim, (s16)px, py, actor_id << 4, actor_id, sprite_flags, 0);
    }
    *(u32 *)(actor + 0x20u) = sprite_addr;

    if (behavior != 2 && behavior != 4 && behavior != 5 &&
        model_id != 0x4B && model_id != 0x49 && model_id != 0x69 &&
        model_id != 0x6A && model_id != 0x6B && (u8)(model_id - 0x6E) > 0x1Eu) {
        u32 sec = CreateSprite(0x0832BB9Cu, 0x0832BBA8u, 0, px, py, 0x3B2, 0xF, 0x11C8, 0);
        *(u32 *)(actor + 0x24u) = sec;
        if (sec != 0u) {
            *(s16 *)GBA_PTR(sec + 0x0Au) += 0xE;
        }
    } else {
        *(u32 *)(actor + 0x24u) = 0u;
    }

    if (behavior != 2 && sprite_addr != 0u) {
        if (behavior == 5) {
            *(u16 *)GBA_PTR(sprite_addr + 0x0Au) = 8;
        } else if ((u8)(model_id - 0x69) > 2 && model_id != 0x6E && model_id != 0x6F) {
            if (model_id == 0x6C || model_id == 0x8D || model_id == 0x8E) {
                if (behavior != 0xFF) {
                    *(u16 *)GBA_PTR(sprite_addr + 0x0Au) = 0xFFF0u;
                }
            } else if (behavior != 4) {
                if (model_id != 0x4B) *(s16 *)GBA_PTR(sprite_addr + 0x0Au) -= 2;
                else *(s16 *)GBA_PTR(sprite_addr + 0x0Au) += 2;
            } else {
                const s32 (*vecs)[2] = (const s32 (*)[2])GBA_PTR(0x087A1B98u);
                u8 dir = actor[0x1Au];
                s32 dx = vecs[dir][0];
                s32 dy = vecs[dir][1];
                if (dx < 0) dx += 0xF;
                if (dy < 0) dy += 0xF;
                *(s16 *)GBA_PTR(sprite_addr + 0x08u) -= (s16)(dx >> 4);
                *(s16 *)GBA_PTR(sprite_addr + 0x0Au) -= (s16)(dy >> 4);
            }
        }
    }
    actor[0x19u] = 0;
}

void RemoveFieldActor(u8 actor_id) asm("func_080A9F40");
void RemoveFieldActor(u8 actor_id) {
    u8 slot = FindFieldActorSlot(actor_id);
    if (slot == 0xFFu) return;
    u32 actor_addr = 0x020325A0u + (u32)slot * 0x48u;
    u8 *actor = (u8 *)GBA_PTR(actor_addr);
    DestroySprite(*(u32 *)(actor + 0x20u));
    if (*(u32 *)(actor + 0x24u) != 0u) {
        DestroySprite(*(u32 *)(actor + 0x24u));
    }
    *(u32 *)actor &= ~1u;
    if (*(u32 *)GBA_PTR(0x02032990u) == actor_addr) {
        *(u32 *)GBA_PTR(0x02032990u) = 0u;
    }
}

u32 SelectFieldRandomEncounterTable(void) asm("func_0809E6E0");
u32 SelectFieldRandomEncounterTable(void) {
    u16 cur_map = *(volatile u16 *)GBA_PTR(0x0202ECF4u);
    const u8 *tbl = (const u8 *)GBA_PTR(0x087C3884u); /* gFieldMapDefinitions - 0xBB0 */
    u32 idx = 0;
    while (*(const u16 *)(tbl + idx * 6u) != 0u) {
        if (*(const u16 *)(tbl + idx * 6u) == cur_map) {
            break;
        }
        idx = (u8)(idx + 1u);
    }
    *(volatile u8 *)GBA_PTR(0x020324B7u) = (u8)idx;
    *(volatile u32 *)GBA_PTR(0x020324A8u) = 0u;
    return idx;
}

s32 TrySelectFieldRandomEncounter(void) asm("func_0809E72C");
s32 TrySelectFieldRandomEncounter(void) {
    u32 actor_addr = *(volatile u32 *)GBA_PTR(0x02032990u);
    if (actor_addr == 0u) return 0;
    const u8 *actor = (const u8 *)GBA_PTR(actor_addr);
    u8 model_id = actor[4];
    if ((u8)(model_id - 0x69u) > 2u) return 0;
    s32 vx = *(const s32 *)(actor + 0x10u);
    s32 vy = *(const s32 *)(actor + 0x14u);
    if (vx == 0 && vy == 0) return 0;

    u32 move_cnt = *(volatile u32 *)GBA_PTR(0x020324A8u);
    u32 prev_cnt = *(volatile u32 *)GBA_PTR(0x020324ACu);
    if ((move_cnt & ~0xFu) == (prev_cnt & ~0xFu)) return 0;
    if (actor[0x3Cu] & 0x40u) return 0; /* safe cell */

    u16 cur_map = *(volatile u16 *)GBA_PTR(0x0202ECF4u);
    u32 threshold;
    u32 group;
    if (cur_map == 0u) {
        s32 wx = *(const s32 *)(actor + 8u);
        s32 wy = *(const s32 *)(actor + 0x0Cu);
        u32 cx = (u32)(((wx < 0) ? (wx + 0xFFF) : wx) >> 12) & 0xFFu;
        u32 cy = (u32)(((wy < 0) ? (wy + 0xFFF) : wy) >> 12) & 0xFFu;
        u16 map_w = *(volatile u16 *)GBA_PTR(0x020324A4u);
        u32 tile_off = (((cy * map_w) >> 1) + cx) << 1;
        u16 tile = *(const u16 *)GBA_PTR(0x08478FA0u + tile_off);
        threshold = *(const u16 *)GBA_PTR(0x087C3864u + (u32)(tile >> 8) * 2u);
        group = tile & 0xFFu;
    } else {
        u8 tidx = *(volatile u8 *)GBA_PTR(0x020324B7u);
        const u8 *def = (const u8 *)GBA_PTR(0x087C3884u + (u32)tidx * 6u);
        threshold = *(const u16 *)(def + 2u);
        group = *(const u16 *)(def + 4u);
    }
    if (group == 0u) return 0;

    u32 shift = (move_cnt << 12) >> 16;
    u32 divisor = (shift > 7u) ? 1u : (u32)(0x100u >> shift);
    u32 rng_fn = *(volatile u32 *)GBA_PTR(0x03000010u);
    if (rng_fn == 0u) return 0;
    u32 roll = ((u32)CallFunctionR0(rng_fn) * 1000u) >> 15;
    u16 adj_thresh = (u16)DivideUnsigned32(threshold, divisor);
    if ((s32)roll >= (s32)adj_thresh) return 0;

    u8 *battle_setup = (u8 *)GBA_PTR(0x0203055Cu); /* gBattleSetup */
    battle_setup[3] = (u8)group;
    u8 candidates[20];
    u8 cand_count = 0;
    const u8 *group_base = (const u8 *)GBA_PTR(0x087B9454u + group * 2000u);
    for (u8 f = 0; f < 20u; f++) {
        const u8 *row = group_base + (u32)f * 100u;
        for (u8 m = 0; m < 6u; m++) {
            if (row[(u32)m * 16u] != 0u) {
                candidates[cand_count++] = f;
                break;
            }
        }
    }
    if (cand_count == 0u) return 0;
    battle_setup[4] = candidates[((u32)CallFunctionR0(rng_fn) * cand_count) >> 15];
    return 1;
}

/* RunPlayerTeamFormationMenu (func_080B35D4) is implemented in pause_menu_shims.c */

void UpdateFieldTransportBoardingAndLanding(void) asm("func_0809E22C");
void UpdateFieldTransportBoardingAndLanding(void) {
    u8 *transport = (u8 *)GBA_PTR(0x0202ECF4u);
    if (transport[0x154u] == 0u) return; /* gFieldTransportState.active */
    u32 actor_addr = *(volatile u32 *)GBA_PTR(0x02032990u);
    if (actor_addr == 0u) return;
    u8 *actor = (u8 *)GBA_PTR(actor_addr);
    u8 model_id = actor[4];

    if (model_id == 0x6Cu) { /* riding transport */
        if ((*(volatile u16 *)GBA_PTR(0x0300000Eu) & 1u) == 0u) return;
        *(u32 *)actor |= 2u;
        s32 wx = *(s32 *)(actor + 8u);
        s32 wy = *(s32 *)(actor + 0x0Cu);
        s32 rem_x = wx - (((wx < 0 ? wx + 0xFFF : wx) >> 12) << 12);
        s32 rem_y = wy - (((wy < 0 ? wy + 0xFFF : wy) >> 12) << 12);
        s8 dx_min = (rem_x <= 0x7FF) ? -1 : 0;
        s8 dx_max = (rem_x > 0x800) ? 1 : 0;
        s8 dy_min = (rem_y <= 0x7FF) ? -1 : 0;
        s8 dy_max = (rem_y > 0x800) ? 1 : 0;
        s32 cx = (wx < 0 ? wx + 0xFFF : wx) >> 12;
        s32 cy = (wy < 0 ? wy + 0xFFF : wy) >> 12;
        u8 blocked = 0;
        for (s8 dx = dx_min; dx <= dx_max && !blocked; dx++) {
            for (s8 dy = dy_min; dy <= dy_max && !blocked; dy++) {
                if (GetPackedFieldMapCellCollision(0x69, cx + dx, cy + dy) != 0u) {
                    blocked = 1;
                }
            }
        }
        if (blocked) {
            *(volatile s8 *)GBA_PTR(0x020324BAu) = 1;
            RunMenuScript(0x080177EDu);
            RunMenuScript(0x08017896u);
            *(volatile s8 *)GBA_PTR(0x020324BAu) = 0;
            RunMenuScript(0x080177FAu);
            RequestWindowRefresh();
            *(u32 *)actor &= ~2u;
            return;
        }
        /* Land transport and dismount to on-foot actor 0 */
        *(s32 *)(transport + 0x158u) = wx;
        *(s32 *)(transport + 0x15Cu) = wy;
        u8 old_slot = FindFieldActorSlot(0xD);
        if (old_slot != 0xFFu) {
            u8 *old_a = (u8 *)GBA_PTR(0x020325A0u + (u32)old_slot * 0x48u);
            *(u16 *)(old_a + 6u) = 2u; /* FIELD_ACTOR_STATIONARY */
        }
        transport[0x156u] = 0x69u;
        u32 foot_actor = CreateFieldActor(0x69u, 0u, wx, wy, actor[0x1Au], 0, 1, 0);
        *(volatile u32 *)GBA_PTR(0x02032990u) = foot_actor;
        *(volatile u8 *)GBA_PTR(0x0203259Eu) = 1u;
        *(volatile u32 *)GBA_PTR(0x020324A8u) = 0u;
        u32 spr = *(u32 *)(GBA_PTR(foot_actor) + 0x20u);
        if (spr != 0u) {
            while (*(s16 *)GBA_PTR(spr + 0x0Au) > -16) {
                *(s16 *)GBA_PTR(spr + 0x0Au) -= 1;
                YieldTaskForUpdates(1);
            }
        }
        *(u32 *)GBA_PTR(foot_actor) &= ~2u;
        return;
    }

    if (model_id == 1u) return;
    s32 px = *(s32 *)(transport + 0x158u);
    s32 py = *(s32 *)(transport + 0x15Cu);
    s32 wx = *(s32 *)(actor + 8u);
    s32 wy = *(s32 *)(actor + 0x0Cu);
    if ((u32)((px - wx) + 0xFFF) <= 0x1FFEu && (py - wy) > -0x1000 && (py - wy) <= 0xFFF) {
        if (*(volatile u8 *)GBA_PTR(0x0203259Eu) == 0u) {
            RemoveFieldActor(0);
            transport[0x156u] = 0x6Cu;
            u8 tslot = FindFieldActorSlot(0xD);
            if (tslot != 0xFFu) {
                u32 t_addr = 0x020325A0u + (u32)tslot * 0x48u;
                u8 *ta = (u8 *)GBA_PTR(t_addr);
                *(volatile u32 *)GBA_PTR(0x02032990u) = t_addr;
                *(u16 *)(ta + 6u) = 0u;
                u32 spr = *(u32 *)(ta + 0x20u);
                if (spr != 0u) {
                    while (*(s16 *)GBA_PTR(spr + 0x0Au) > -16) {
                        *(s16 *)GBA_PTR(spr + 0x0Au) -= 1;
                        YieldTaskForUpdates(1);
                    }
                }
                *(u32 *)ta &= ~2u;
            }
        }
    } else {
        *(volatile u8 *)GBA_PTR(0x0203259Eu) = 0u;
    }
}

s32 DoesPlayerTeamMeetBattleRule(s32 rule_id) asm("func_080E60B0");
s32 DoesPlayerTeamMeetBattleRule(s32 rule_id) { (void)rule_id; return 1; }

s32 IsPlayerCombinationFormationValid(s32 recipe_id, s32 first_unit_slot) asm("func_080C1070");
s32 IsPlayerCombinationFormationValid(s32 recipe_id, s32 first_unit_slot) {
    (void)recipe_id;
    (void)first_unit_slot;
    return 0;
}
