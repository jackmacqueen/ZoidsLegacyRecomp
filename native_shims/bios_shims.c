#define _GNU_SOURCE
#include "gba_hardware.h"

#include <execinfo.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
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

/* Test hook: while a script is loaded, the RNG returns its values in order. */
#define RNG_SCRIPT_CAPACITY 0x8000
static s32 g_rng_script[RNG_SCRIPT_CAPACITY];
static u32 g_rng_script_len = 0;
static u32 g_rng_script_pos = 0;

void native_test_set_rng_script(const s32 *values, u32 count) {
    u32 i;
    if (count > RNG_SCRIPT_CAPACITY) {
        count = RNG_SCRIPT_CAPACITY;
    }
    for (i = 0; i < count; i++) {
        g_rng_script[i] = values[i];
    }
    g_rng_script_len = count;
    g_rng_script_pos = 0;
}

/* Number of scripted values not yet consumed. */
u32 native_test_rng_script_remaining(void) {
    return g_rng_script_len - g_rng_script_pos;
}

static s32 native_iwram_rng_step(void) {
    if (g_rng_script_pos < g_rng_script_len) {
        return g_rng_script[g_rng_script_pos++];
    }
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

static uint32_t g_unresolved_callback_count = 0;
static uint32_t g_logged_missing_callbacks[128];
static size_t g_logged_missing_count = 0;
static int g_strict_callbacks_override = -1;

uint32_t native_get_unresolved_callback_count(void) {
    return g_unresolved_callback_count;
}

void native_reset_unresolved_callback_count(void) {
    g_unresolved_callback_count = 0;
    g_logged_missing_count = 0;
}

void native_set_strict_callbacks(int enabled) {
    g_strict_callbacks_override = enabled;
}

int native_is_strict_callbacks(void) {
    if (g_strict_callbacks_override != -1) {
        return g_strict_callbacks_override;
    }
    const char *strict = getenv("ZOIDS_STRICT_CALLBACKS");
    return (strict && strict[0] != '\0' && strcmp(strict, "0") != 0) ? 1 : 0;
}

static const char *gba_addr_region_name(u32 addr) {
    if (addr >= GBA_EWRAM_BASE && addr < GBA_EWRAM_BASE + GBA_EWRAM_SIZE) return "EWRAM";
    if (addr >= GBA_IWRAM_BASE && addr < GBA_IWRAM_BASE + GBA_IWRAM_SIZE) return "IWRAM";
    if (addr >= GBA_ROM_BASE && addr < GBA_ROM_BASE + GBA_ROM_MAP_SIZE) return "ROM";
    return "OTHER";
}

static void report_unresolved_callback(u32 addr32, void *caller_ret) {
    g_unresolved_callback_count++;
    u32 norm = addr32 & ~1u;
    int seen = 0;
    for (size_t i = 0; i < g_logged_missing_count; i++) {
        if (g_logged_missing_callbacks[i] == norm) {
            seen = 1;
            break;
        }
    }
    if (!seen) {
        if (g_logged_missing_count < sizeof(g_logged_missing_callbacks) / sizeof(g_logged_missing_callbacks[0])) {
            g_logged_missing_callbacks[g_logged_missing_count++] = norm;
        }
        char **syms = caller_ret ? backtrace_symbols(&caller_ret, 1) : NULL;
        fprintf(stderr,
                "[bios_shims] WARNING: unresolved %s callback 0x%08X in CallFunctionR* (caller=%s)\n",
                gba_addr_region_name(addr32), addr32, (syms && syms[0]) ? syms[0] : "?");
        free(syms);
    }
    if (native_is_strict_callbacks()) {
        fflush(stderr);
        abort();
    }
}

static void *resolve_callback_impl(uintptr_t addr_or_fn, void *caller_ret, const char *site);

int native_validate_gba_ptr(uintptr_t addr, int allow_native_stack, const char *site) {
    if (native_is_gba_ptr_range(addr)) {
        return 1;
    }
    if (allow_native_stack && addr >= NATIVE_STACK_BASE && addr < (NATIVE_STACK_BASE + NATIVE_STACK_SIZE)) {
        return 1;
    }
    g_unresolved_callback_count++;
    fprintf(stderr,
            "[bios_shims] ERROR: invalid GBA pointer 0x%llX in %s (expected 0x02000000..0x0E010000)\n",
            (unsigned long long)addr, site ? site : "?");
    if (native_is_strict_callbacks()) {
        fflush(stderr);
        abort();
    }
    return 0;
}

int native_validate_callback(uintptr_t addr_or_fn, const char *site) {
    if (addr_or_fn == 0 || addr_or_fn == (uintptr_t)-1 || addr_or_fn == 0xFFFFFFFFu) {
        return 1;
    }
    if ((uint64_t)addr_or_fn > 0xFFFFFFFFULL) {
        return 1;
    }
    if (!native_is_gba_ptr_range(addr_or_fn)) {
        return native_validate_gba_ptr(addr_or_fn, 0, site);
    }
    return resolve_callback_impl(addr_or_fn, __builtin_return_address(0), site) != NULL;
}

/* IWRAM HBlank callback thunks copied from ROM (0x08000638 / 0x080006A8 / 0x080007A4) */
static s32 native_hblank_perspective_cb(void) {
    if (*(const volatile u8 *)GBA_PTR(0x0300342Du) == 0) {
        return 0;
    }
    u16 vcount = *(const volatile u16 *)GBA_PTR(REG_VCOUNT_ADDR);
    u32 next_line = (vcount >= 159u) ? 0u : (u32)(vcount + 1u);
    u32 base = *(const volatile u32 *)GBA_PTR(0x03003428u);
    u8 bank = *(const volatile u8 *)GBA_PTR(0x0300342Cu) & 1u;
    if (base >= GBA_EWRAM_BASE && base < GBA_EWRAM_BASE + GBA_EWRAM_SIZE) {
        const volatile u32 *src = (const volatile u32 *)GBA_PTR(base + (u32)bank * 0xA00u + next_line * 0x10u);
        volatile u32 *dst = (volatile u32 *)GBA_PTR(0x04000020u);
        dst[0] = src[0];
        dst[1] = src[1];
        dst[2] = src[2];
        dst[3] = src[3];
    }
    return 0;
}

static s32 native_hblank_window_cb(void) {
    u16 vcount = *(const volatile u16 *)GBA_PTR(REG_VCOUNT_ADDR);
    u32 next_line = (vcount >= 159u) ? 0u : (u32)(vcount + 1u);
    u8 page = *(const volatile u8 *)GBA_PTR(0x03005F12u) & 1u;
    const volatile u32 *src = (const volatile u32 *)GBA_PTR(GBA_EWRAM_BASE + (u32)page * 0x500u + next_line * 8u);
    volatile u32 *dst = (volatile u32 *)GBA_PTR(0x04000040u);
    dst[0] = src[0];
    dst[1] = src[1];
    return 0;
}

/* Battle scanline window (ROM 0x080007A4): a mask byte per line of the top 128 hides or blends BG1. */
static s32 native_hblank_battle_window_cb(void) {
    u16 vcount = *(const volatile u16 *)GBA_PTR(REG_VCOUNT_ADDR);
    volatile u16 *dispcnt = (volatile u16 *)GBA_PTR(0x04000000u);
    u16 blend = 0;
    u8 bank;

    if (vcount >= 128u) {
        return 0;
    }
    bank = *(const volatile u8 *)GBA_PTR(0x02034868u);
    if (*(const volatile u8 *)GBA_PTR(0x0203EE70u + (u32)bank * 128u + vcount) != 0) {
        *dispcnt &= (u16)~0x8200u;
    } else {
        *dispcnt |= 0x8200u;
        blend = 0x643u;
    }
    *(volatile u16 *)GBA_PTR(0x04000050u) = blend;
    *(volatile u16 *)GBA_PTR(0x0300004Eu) = blend;
    return 0;
}

/* Screen transition (ROM 0x08000700): lines whose mask byte is clear are blacked out. */
static s32 native_hblank_transition_cb(void) {
    u16 vcount = *(const volatile u16 *)GBA_PTR(REG_VCOUNT_ADDR);
    u16 blend = 0xFFu;
    u16 brightness = 16u;
    u32 windows = 0x3F3F3F3Fu;
    u8 bank;

    if (vcount >= 160u) {
        return 0;
    }
    bank = *(const volatile u8 *)GBA_PTR(0x03005F7Au);
    if (*(const volatile u8 *)GBA_PTR(0x02002740u + (u32)bank * 160u + vcount) != 0) {
        blend = *(const volatile u16 *)GBA_PTR(0x0300004Eu);
        brightness = *(const volatile u16 *)GBA_PTR(0x03000052u);
        windows = *(const volatile u32 *)GBA_PTR(0x03005EF8u);
    }
    *(volatile u16 *)GBA_PTR(0x04000050u) = blend;
    *(volatile u16 *)GBA_PTR(0x04000054u) = brightness;
    *(volatile u32 *)GBA_PTR(0x04000048u) = windows;
    return 0;
}

/* BG0 scroll (ROM 0x08000844): each line takes its vertical scroll from the buffer on screen. */
static s32 native_hblank_bg0_scroll_cb(void) {
    u16 vcount = *(const volatile u16 *)GBA_PTR(REG_VCOUNT_ADDR);
    u8 page;

    if (vcount >= 160u) {
        return 0;
    }
    page = *(const volatile u8 *)GBA_PTR(0x0203198Du);
    *(volatile u16 *)GBA_PTR(0x04000012u) =
        *(const volatile u16 *)GBA_PTR(0x0203198Eu + (u32)page * 320u + vcount * 2u);
    return 0;
}

/* BG1 scroll (ROM 0x08000894): each line takes its horizontal and vertical scroll from the buffer on screen. */
static s32 native_hblank_bg1_scroll_cb(void) {
    u16 vcount = *(const volatile u16 *)GBA_PTR(REG_VCOUNT_ADDR);
    u8 bank;

    if (vcount >= 160u) {
        return 0;
    }
    bank = *(const volatile u8 *)GBA_PTR(0x02031C99u);
    *(volatile u32 *)GBA_PTR(0x04000014u) =
        *(const volatile u32 *)GBA_PTR(0x02031C9Au + (u32)vcount * 4u + (u32)bank * 640u);
    return 0;
}

static void *resolve_callback(uintptr_t addr_or_fn, void *caller_ret) {
    return resolve_callback_impl(addr_or_fn, caller_ret, "CallFunctionR*");
}

static void *resolve_callback_impl(uintptr_t addr_or_fn, void *caller_ret, const char *site) {
    (void)site;
    if (addr_or_fn == 0 || addr_or_fn == (uintptr_t)-1 || addr_or_fn == 0xFFFFFFFFu) {
        return NULL;
    }
    /* If the value is already a 64-bit native code pointer (> 4 GB), call it directly. */
    if ((uint64_t)addr_or_fn > 0xFFFFFFFFULL) {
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
    /* IWRAM HBlank callbacks copied from ROM */
    if ((addr32 & ~1u) == 0x03003430u) {
        return (void *)native_hblank_perspective_cb;
    }
    if ((addr32 & ~1u) == 0x03005F14u) {
        return (void *)native_hblank_window_cb;
    }
    if ((addr32 & ~1u) == 0x0300605Cu) {
        return (void *)native_hblank_battle_window_cb;
    }
    if ((addr32 & ~1u) == 0x03005F7Cu) {
        return (void *)native_hblank_transition_cb;
    }
    /* Several scenes copy their own routine here, so check which one is loaded. */
    if ((addr32 & ~1u) == 0x030060FCu
        && memcmp((const void *)GBA_PTR(0x030060FCu), (const void *)GBA_PTR(0x08000844u), 80) == 0) {
        return (void *)native_hblank_bg0_scroll_cb;
    }
    if ((addr32 & ~1u) == 0x030060FCu
        && memcmp((const void *)GBA_PTR(0x030060FCu), (const void *)GBA_PTR(0x08000894u), 80) == 0) {
        return (void *)native_hblank_bg1_scroll_cb;
    }
    void *target = native_lookup_rom_func(addr32);
    if (!target) {
        report_unresolved_callback(addr32, caller_ret);
    }
    return target;
}

s32 CallFunctionR0(uintptr_t fn_addr) asm("func_080ECD5C");
s32 CallFunctionR0(uintptr_t fn_addr) {
    void *target = resolve_callback(fn_addr, __builtin_return_address(0));
    if (!target) {
        return 0;
    }
    typedef s32 (*fn0_t)(void);
    return ((fn0_t)target)();
}

s32 CallFunctionR1(uintptr_t arg0, uintptr_t fn_addr) asm("func_080ECD60");
s32 CallFunctionR1(uintptr_t arg0, uintptr_t fn_addr) {
    void *target = resolve_callback(fn_addr, __builtin_return_address(0));
    if (!target) {
        return 0;
    }
    typedef s32 (*fn1_t)(uintptr_t);
    return ((fn1_t)target)(arg0);
}

s32 CallFunctionR2(uintptr_t arg0, uintptr_t arg1, uintptr_t fn_addr) asm("func_080ECD64");
s32 CallFunctionR2(uintptr_t arg0, uintptr_t arg1, uintptr_t fn_addr) {
    void *target = resolve_callback(fn_addr, __builtin_return_address(0));
    if (!target) {
        return 0;
    }
    typedef s32 (*fn2_t)(uintptr_t, uintptr_t);
    return ((fn2_t)target)(arg0, arg1);
}

s32 CallFunctionR3(uintptr_t arg0, uintptr_t arg1, uintptr_t arg2, uintptr_t fn_addr) asm("func_080ECD68");
s32 CallFunctionR3(uintptr_t arg0, uintptr_t arg1, uintptr_t arg2, uintptr_t fn_addr) {
    void *target = resolve_callback(fn_addr, __builtin_return_address(0));
    if (!target) {
        return 0;
    }
    typedef s32 (*fn3_t)(uintptr_t, uintptr_t, uintptr_t);
    return ((fn3_t)target)(arg0, arg1, arg2);
}


/* Sprite view margin read by UpdateSpritesAndBuildOam (GBA pixels past the screen's edges).
   Always 0 here: the game's own 240x160 view. */
int32_t native_view_margin_x = 0;
int32_t native_view_margin_y = 0;
