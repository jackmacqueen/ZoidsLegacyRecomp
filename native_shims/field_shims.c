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
extern void RemoveFieldActor(u8 actor_id) asm("func_080A9F40");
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

/* EventStartScripts moved to vendor/ZoidsLegacyDecomp/src/events/commands/event_start_scripts.c */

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

extern s32 EventWaitForSceneActions(u8 script_slot) asm("func_080A09C8");

/* CreateEventSprite, BeginEventSpriteMovement, RunEventSpriteMovementTask moved to vendor/ZoidsLegacyDecomp/src/events/ */
/* DestroyEventSprite moved to vendor/ZoidsLegacyDecomp/src/events/destroy_event_sprite.c */
/* CreateWorldMapStructureSprite moved to vendor/ZoidsLegacyDecomp/src/field/create_world_map_structure_sprite.c */

/* StreamFieldBackgroundTilemaps moved to vendor/ZoidsLegacyDecomp/src/field/stream_field_background_tilemaps.c */

/* UpdateFieldMapDecorationSprites moved to vendor/ZoidsLegacyDecomp/src/field/update_field_map_decoration_sprites.c */

/* ShowFieldMapName moved to vendor/ZoidsLegacyDecomp/src/field/show_field_map_name.c */
/* InitializeFieldActorSprites moved to vendor/ZoidsLegacyDecomp/src/field/initialize_field_actor_sprites.c */

/* RemoveFieldActor moved to vendor/ZoidsLegacyDecomp/src/field/remove_field_actor.c */
/* SelectFieldRandomEncounterTable moved to vendor/ZoidsLegacyDecomp/src/field/select_field_random_encounter_table.c */
/* TrySelectFieldRandomEncounter moved to vendor/ZoidsLegacyDecomp/src/field/try_select_field_random_encounter.c */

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
