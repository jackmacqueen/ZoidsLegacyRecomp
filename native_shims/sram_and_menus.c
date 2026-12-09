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
 * 2. Shift-JIS Font Glyph Expander (32-bit ROM pointer at 0x087A0A98)
 * -------------------------------------------------------------------------- */

/* --------------------------------------------------------------------------
 * 3. Silent audio entry point
 * -------------------------------------------------------------------------- */
void StopAllMusicPlayers(void) asm("func_080EB888");
void StopAllMusicPlayers(void) {}
