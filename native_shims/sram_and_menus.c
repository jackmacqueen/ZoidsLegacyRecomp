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
extern s32 CallFunctionR3(uintptr_t, uintptr_t, uintptr_t, uintptr_t) asm("func_080ECD68");
extern s32 CompareStrings(uintptr_t, uintptr_t);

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
extern u8 *DrawWindowText(uintptr_t, u8 *) asm("func_08097DA8");

extern void RunPlayerNameEntry(u8 save_after_confirmation) asm("func_0809CC94");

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
 * 3. Silent audio entry point
 * -------------------------------------------------------------------------- */
void StopAllMusicPlayers(void) asm("func_080EB888");
void StopAllMusicPlayers(void) {}
