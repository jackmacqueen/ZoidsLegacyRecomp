#include "gba_hardware.h"

#include <math.h>
#include <stdio.h>
#include <stdint.h>
#include <string.h>

typedef uint8_t u8;
typedef uint16_t u16;
typedef uint32_t u32;
typedef int8_t s8;
typedef int16_t s16;
typedef int32_t s32;

static inline int is_valid_gba_ptr(uintptr_t addr) {
    return addr >= NATIVE_STACK_BASE && addr < 0x10000000u;
}

/* SWI 0x0B: CpuSet(src, dst, cnt) */
void BiosCpuSet(uintptr_t src_addr, uintptr_t dst_addr, u32 cnt) asm("func_080ECD2C");
void BiosCpuSet(uintptr_t src_addr, uintptr_t dst_addr, u32 cnt) {
    if (!is_valid_gba_ptr(src_addr) || !is_valid_gba_ptr(dst_addr)) {
        return;
    }
    u32 count = cnt & 0x1FFFFFu;
    int is_fixed = (cnt >> 24) & 1;
    int is_32bit = (cnt >> 26) & 1;

    if (is_32bit) {
        const volatile u32 *src = (const volatile u32 *)(src_addr & ~(uintptr_t)3u);
        volatile u32 *dst = (volatile u32 *)(dst_addr & ~(uintptr_t)3u);
        u32 fill = *src;
        for (u32 i = 0; i < count; i++) {
            dst[i] = is_fixed ? fill : src[i];
        }
    } else {
        const volatile u16 *src = (const volatile u16 *)(src_addr & ~(uintptr_t)1u);
        volatile u16 *dst = (volatile u16 *)(dst_addr & ~(uintptr_t)1u);
        u16 fill = *src;
        for (u32 i = 0; i < count; i++) {
            dst[i] = is_fixed ? fill : src[i];
        }
    }
}

/* SWI 0x0C: CpuFastSet(src, dst, cnt) */
void BiosCpuFastSet(uintptr_t src_addr, uintptr_t dst_addr, u32 cnt) asm("func_080ECD28");
void BiosCpuFastSet(uintptr_t src_addr, uintptr_t dst_addr, u32 cnt) {
    if (!is_valid_gba_ptr(src_addr) || !is_valid_gba_ptr(dst_addr)) {
        return;
    }
    u32 count = cnt & 0x1FFFFFu;
    /* GBA CpuFastSet transfers in units of 8 words (32 bytes), rounding up. */
    u32 words = (count + 7u) & ~7u;
    int is_fixed = (cnt >> 24) & 1;

    const volatile u32 *src = (const volatile u32 *)(src_addr & ~(uintptr_t)3u);
    volatile u32 *dst = (volatile u32 *)(dst_addr & ~(uintptr_t)3u);
    u32 fill = *src;
    for (u32 i = 0; i < words; i++) {
        dst[i] = is_fixed ? fill : src[i];
    }
}

static void lz77_decompress(const u8 *src, u8 *dst, int vram_16bit) {
    u32 header = (u32)src[0] | ((u32)src[1] << 8) | ((u32)src[2] << 16) | ((u32)src[3] << 24);
    if ((header & 0xFFu) != 0x10u) {
        return;
    }
    u32 dst_len = header >> 8;
    if (dst_len == 0 || dst_len > 0x40000u) {
        return;
    }

    u32 src_pos = 4;
    u32 dst_pos = 0;
    u16 pending_half = 0;

    while (dst_pos < dst_len) {
        u8 flags = src[src_pos++];
        for (int bit = 0; bit < 8 && dst_pos < dst_len; bit++) {
            if ((flags & 0x80u) == 0) {
                u8 byte = src[src_pos++];
                if (vram_16bit) {
                    if ((dst_pos & 1u) == 0) {
                        pending_half = byte;
                    } else {
                        pending_half |= (u16)byte << 8;
                        *(volatile u16 *)(dst + dst_pos - 1u) = pending_half;
                    }
                } else {
                    dst[dst_pos] = byte;
                }
                dst_pos++;
            } else {
                u8 b1 = src[src_pos++];
                u8 b2 = src[src_pos++];
                u32 disp = (((u32)(b1 & 0x0Fu) << 8) | b2) + 1u;
                u32 len = ((u32)(b1 >> 4) & 0x0Fu) + 3u;
                for (u32 i = 0; i < len && dst_pos < dst_len; i++) {
                    u8 byte = (disp <= dst_pos) ? dst[dst_pos - disp] : 0;
                    if (vram_16bit) {
                        /* Keep dst readable byte-for-byte for subsequent backreferences */
                        dst[dst_pos] = byte;
                        if ((dst_pos & 1u) == 0) {
                            pending_half = byte;
                        } else {
                            pending_half |= (u16)byte << 8;
                            *(volatile u16 *)(dst + dst_pos - 1u) = pending_half;
                        }
                    } else {
                        dst[dst_pos] = byte;
                    }
                    dst_pos++;
                }
            }
            flags <<= 1;
        }
    }
    if (vram_16bit && (dst_pos & 1u) != 0) {
        *(volatile u16 *)(dst + dst_pos - 1u) = pending_half;
    }
}

/* SWI 0x11: LZ77UnCompWram */
void BiosLz77ToWram(uintptr_t src_addr, uintptr_t dst_addr) asm("func_080ECD38");
void BiosLz77ToWram(uintptr_t src_addr, uintptr_t dst_addr) {
    if (!is_valid_gba_ptr(src_addr) || !is_valid_gba_ptr(dst_addr)) {
        return;
    }
    lz77_decompress((const u8 *)src_addr, (u8 *)dst_addr, 0);
}

/* SWI 0x12: LZ77UnCompVram */
void BiosLz77ToVram(uintptr_t src_addr, uintptr_t dst_addr) asm("func_080ECD34");
void BiosLz77ToVram(uintptr_t src_addr, uintptr_t dst_addr) {
    if (!is_valid_gba_ptr(src_addr) || !is_valid_gba_ptr(dst_addr)) {
        return;
    }
    lz77_decompress((const u8 *)src_addr, (u8 *)dst_addr, 1);
}

/* SWI 0x06: Div */
s32 BiosDiv(s32 num, s32 denom) asm("func_080ECD30");
s32 BiosDiv(s32 num, s32 denom) {
    if (denom == 0) {
        return 0;
    }
    return num / denom;
}

/* SWI 0x08: Sqrt */
u32 BiosSqrt(u32 val) asm("func_080ECD3C");
u32 BiosSqrt(u32 val) {
    return (u32)sqrt((double)val);
}

/* SWI 0x0A: ArcTan2 */
s16 BiosArcTan2(s16 x, s16 y) asm("func_080ECD24");
s16 BiosArcTan2(s16 x, s16 y) {
    if (x == 0 && y == 0) {
        return 0;
    }
    double angle = atan2((double)y, (double)x);
    /* GBA ArcTan2 maps 0..2*pi to 0..0xFFFF */
    s32 scaled = (s32)(angle * (32768.0 / 3.14159265358979323846));
    return (s16)(u16)scaled;
}

/* SWI 0x00: SoftReset */
void BiosSoftReset(s32 flags) asm("func_080ECD40");
void BiosSoftReset(s32 flags) {
    (void)flags;
    fprintf(stderr, "[bios_shims] BiosSoftReset(0x%X) called; ignoring in native host.\n", flags);
}

/* libgcc division helpers replaced from libgcc_divmod.s */
s32 DivideSigned32(s32 a, s32 b) asm("func_080ECD98");
s32 DivideSigned32(s32 a, s32 b) {
    return (b == 0) ? 0 : (a / b);
}

s32 ModSigned32(s32 a, s32 b) asm("func_080ECE30");
s32 ModSigned32(s32 a, s32 b) {
    return (b == 0) ? 0 : (a % b);
}

s32 ModSigned32_alt(s32 a, s32 b) asm("func_080ECE54");
s32 ModSigned32_alt(s32 a, s32 b) {
    return (b == 0) ? 0 : (a % b);
}

u32 DivideUnsigned32(u32 a, u32 b) asm("func_080ECF00");
u32 DivideUnsigned32(u32 a, u32 b) {
    return (b == 0) ? 0 : (a / b);
}

u32 ModuloUnsigned32(u32 a, u32 b) asm("func_080ECF78");
u32 ModuloUnsigned32(u32 a, u32 b) {
    return (b == 0) ? 0 : (a % b);
}

/* 32-bit x 32-bit -> high 32-bit unsigned multiply (from multiply_unsigned32_high.c) */
u32 MultiplyUnsigned32High(u32 a, u32 b) asm("func_080EAA94");
u32 MultiplyUnsigned32High(u32 a, u32 b) {
    return (u32)(((uint64_t)a * (uint64_t)b) >> 32);
}

s32 CompareStrings(uintptr_t left_addr, uintptr_t right_addr) {
    if (!is_valid_gba_ptr(left_addr) || !is_valid_gba_ptr(right_addr)) {
        return 0;
    }
    const u8 *left = (const u8 *)left_addr;
    const u8 *right = (const u8 *)right_addr;
    while (*left && *left == *right) {
        left++;
        right++;
    }
    return (s32)*left - (s32)*right;
}

/* Deterministic 15-bit GBA LCG matching the IWRAM RNG routine at 0x03000930 / 0x080005AC */
static u32 g_rng_state = 0x12345678u;

static s32 native_iwram_rng_step(void) {
    g_rng_state = g_rng_state * 0x41C64E6Du + 0x00006073u;
    return (s32)((g_rng_state >> 16) & 0x7FFFu);
}

extern void native_mark_sram_dirty(void);

/* IWRAM SRAM read & verify thunks installed by InitSramAccess (0x03006AB1 / 0x03006A11) */
static s32 native_sram_read(uintptr_t src, uintptr_t dst, uintptr_t len) {
    if (!is_valid_gba_ptr(src) || !is_valid_gba_ptr(dst) || len > GBA_SRAM_SIZE) {
        return 1;
    }
    memcpy((void *)dst, (const void *)src, (size_t)len);
    return 0;
}

static s32 native_sram_verify(uintptr_t src, uintptr_t dst, uintptr_t len) {
    if (!is_valid_gba_ptr(dst) || len > GBA_SRAM_SIZE) {
        return 1;
    }
    if (src == 0) {
        return 0;
    }
    if (!is_valid_gba_ptr(src)) {
        return 1;
    }
    return memcmp((const void *)src, (const void *)dst, (size_t)len) == 0 ? 0 : 1;
}

void func_080ECBBC(uintptr_t src, uintptr_t dst, u32 len) {
    if (!is_valid_gba_ptr(dst) || len > GBA_SRAM_SIZE) {
        return;
    }
    if (src == 0) {
        memset((void *)dst, 0xFF, (size_t)len);
    } else if (is_valid_gba_ptr(src)) {
        memcpy((void *)dst, (const void *)src, (size_t)len);
    } else {
        return;
    }
    if (dst >= GBA_SRAM_BASE && dst < (GBA_SRAM_BASE + GBA_SRAM_SIZE)) {
        native_mark_sram_dirty();
    }
}

static void *resolve_callback(uintptr_t addr_or_fn) {
    if (addr_or_fn == 0 || addr_or_fn == (uintptr_t)-1 || addr_or_fn == 0xFFFFFFFFu) {
        return NULL;
    }
    /* If the value is already a 64-bit native code pointer (>= 0x10000000), call it directly. */
    if (addr_or_fn >= 0x10000000u) {
        return (void *)addr_or_fn;
    }
    u32 addr32 = (u32)addr_or_fn;
    /* IWRAM RNG routine copied from 0x080005AC -> 0x03000930 */
    if ((addr32 & ~1u) == 0x03000930u || (addr32 & ~1u) == 0x080005ACu) {
        return (void *)native_iwram_rng_step;
    }
    /* IWRAM SRAM read & verify routines copied by InitSramAccess */
    if ((addr32 & ~1u) == 0x03006AB0u) {
        return (void *)native_sram_read;
    }
    if ((addr32 & ~1u) == 0x03006A10u) {
        return (void *)native_sram_verify;
    }
    return native_lookup_rom_func(addr32);
}

s32 CallFunctionR0(uintptr_t fn_addr) asm("func_080ECD5C");
s32 CallFunctionR0(uintptr_t fn_addr) {
    void *target = resolve_callback(fn_addr);
    if (!target) {
        return 0;
    }
    typedef s32 (*fn0_t)(void);
    return ((fn0_t)target)();
}

s32 CallFunctionR1(uintptr_t arg0, uintptr_t fn_addr) asm("func_080ECD60");
s32 CallFunctionR1(uintptr_t arg0, uintptr_t fn_addr) {
    void *target = resolve_callback(fn_addr);
    if (!target) {
        return 0;
    }
    typedef s32 (*fn1_t)(uintptr_t);
    return ((fn1_t)target)(arg0);
}

s32 CallFunctionR2(uintptr_t arg0, uintptr_t arg1, uintptr_t fn_addr) asm("func_080ECD64");
s32 CallFunctionR2(uintptr_t arg0, uintptr_t arg1, uintptr_t fn_addr) {
    void *target = resolve_callback(fn_addr);
    if (!target) {
        return 0;
    }
    typedef s32 (*fn2_t)(uintptr_t, uintptr_t);
    return ((fn2_t)target)(arg0, arg1);
}

s32 CallFunctionR3(uintptr_t arg0, uintptr_t arg1, uintptr_t arg2, uintptr_t fn_addr) asm("func_080ECD68");
s32 CallFunctionR3(uintptr_t arg0, uintptr_t arg1, uintptr_t arg2, uintptr_t fn_addr) {
    void *target = resolve_callback(fn_addr);
    if (!target) {
        return 0;
    }
    typedef s32 (*fn3_t)(uintptr_t, uintptr_t, uintptr_t);
    return ((fn3_t)target)(arg0, arg1, arg2);
}

