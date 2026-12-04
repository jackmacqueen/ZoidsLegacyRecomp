#define _GNU_SOURCE
#include "gba_hardware.h"

#include <errno.h>
#include <execinfo.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <ucontext.h>
#include <unistd.h>

extern void InitializeGame(void) asm("func_080920EC");
extern void RunIdleTask(void) asm("func_08092D80");
extern void RunTaskSlot1(void) asm("func_08092C9C");
extern void RunTaskSlot2(void) asm("func_08092CA8");
extern void RunTaskSlot3(void) asm("func_08092CB4");
extern void RunTaskSlot4(void) asm("func_08092CC0");
extern void RunTaskSlot5(void) asm("func_08092CCC");
extern void RunTaskSlot6(void) asm("func_08092CD8");
extern void RunTaskSlot7(void) asm("func_08092CE4");
extern void RunTaskSlot8(void) asm("func_08092CF0");
extern void RunTaskSlot9(void) asm("func_08092CFC");
extern void RunTaskSlot10(void) asm("func_08092D08");
extern void RunTaskSlot11(void) asm("func_08092D14");

/* Host & main game coroutine contexts */
ucontext_t g_host_ctx;
ucontext_t g_game_ctx;
static int g_hw_initialized = 0;
static int g_rom_loaded = 0;
static uint64_t g_frame_count = 0;
static uint16_t g_pending_keyinput = 0x03FFu;
static char g_sram_path[1024] = {0};
static int g_sram_dirty = 0;

void native_set_sram_path(const char *path) {
    if (path && path[0] != '\0') {
        snprintf(g_sram_path, sizeof(g_sram_path), "%s", path);
    } else {
        g_sram_path[0] = '\0';
    }
}

void native_mark_sram_dirty(void) {
    g_sram_dirty = 1;
}

void native_load_sram(void) {
    memset(GBA_PTR(GBA_SRAM_BASE), 0xFF, GBA_SRAM_SIZE);
    g_sram_dirty = 0;
    if (g_sram_path[0] == '\0') {
        return;
    }
    FILE *fp = fopen(g_sram_path, "rb");
    if (!fp) {
        return;
    }
    size_t nread = fread(GBA_PTR(GBA_SRAM_BASE), 1, GBA_SRAM_SIZE, fp);
    fclose(fp);
    if (nread > 0) {
        fprintf(stderr, "[native_bridge] Loaded SRAM '%s' (%zu bytes)\n", g_sram_path, nread);
    }
}

void native_flush_sram(void) {
    if (!g_sram_dirty || g_sram_path[0] == '\0') {
        g_sram_dirty = 0;
        return;
    }
    FILE *fp = fopen(g_sram_path, "wb");
    if (!fp) {
        fprintf(stderr, "[native_bridge] Failed to save SRAM '%s': %s\n", g_sram_path, strerror(errno));
        return;
    }
    fwrite(GBA_PTR(GBA_SRAM_BASE), 1, GBA_SRAM_SIZE, fp);
    fclose(fp);
    g_sram_dirty = 0;
}

#define MAIN_GAME_STACK_ADDR  (NATIVE_STACK_BASE)
#define MAIN_GAME_STACK_SIZE  0x00080000u /* 512 KB */

static int map_fixed_region(uint32_t addr, size_t size, const char *name) {
    void *target = (void *)(uintptr_t)addr;
    void *mapped = mmap(
        target,
        size,
        PROT_READ | PROT_WRITE,
        MAP_PRIVATE | MAP_ANONYMOUS | MAP_FIXED_NOREPLACE,
        -1,
        0
    );
    if (mapped == MAP_FAILED) {
        fprintf(stderr, "[native_bridge] Failed to mmap %s at 0x%08X (size=0x%zx): %s\n",
                name, addr, size, strerror(errno));
        return -1;
    }
    return 0;
}

uint32_t native_get_game_mode(void);

static void segv_handler(int sig, siginfo_t *info, void *uctx) {
    ucontext_t *uc = (ucontext_t *)uctx;
    unsigned long rip = (unsigned long)uc->uc_mcontext.gregs[REG_RIP];
    unsigned long rsp = (unsigned long)uc->uc_mcontext.gregs[REG_RSP];
    unsigned long fault = (unsigned long)info->si_addr;
    fprintf(stderr,
            "\n[FATAL] sig=%d mode=%u fault_addr=0x%lx rip=0x%lx rsp=0x%lx frame=%llu\n",
            sig, native_get_game_mode(), fault, rip, rsp, (unsigned long long)g_frame_count);
    fflush(stderr);
    void *bt[32];
    int n = backtrace(bt, 32);
    backtrace_symbols_fd(bt, n, STDERR_FILENO);
    _exit(128 + sig);
}

static void install_crash_handler(void) {
    struct sigaction sa;
    memset(&sa, 0, sizeof(sa));
    sa.sa_sigaction = segv_handler;
    sigemptyset(&sa.sa_mask);
    sa.sa_flags = SA_SIGINFO | SA_RESETHAND;
    sigaction(SIGSEGV, &sa, NULL);
    sigaction(SIGILL, &sa, NULL);
    sigaction(SIGABRT, &sa, NULL);
}

int native_hw_init(void) {
    if (g_hw_initialized) {
        return 0;
    }
    install_crash_handler();

    if (map_fixed_region(NATIVE_STACK_BASE, NATIVE_STACK_SIZE, "STACKS") != 0) return -1;
    if (map_fixed_region(GBA_EWRAM_BASE, GBA_EWRAM_SIZE, "EWRAM") != 0) return -1;
    if (map_fixed_region(GBA_IWRAM_BASE, GBA_IWRAM_SIZE, "IWRAM") != 0) return -1;
    if (map_fixed_region(GBA_IO_BASE, GBA_IO_SIZE, "IO") != 0) return -1;
    if (map_fixed_region(GBA_PALETTE_BASE, GBA_PALETTE_SIZE, "PALETTE") != 0) return -1;
    if (map_fixed_region(GBA_VRAM_BASE, GBA_VRAM_SIZE, "VRAM") != 0) return -1;
    if (map_fixed_region(GBA_OAM_BASE, GBA_OAM_SIZE, "OAM") != 0) return -1;
    if (map_fixed_region(GBA_ROM_BASE, GBA_ROM_MAP_SIZE, "ROM") != 0) return -1;
    if (map_fixed_region(GBA_SRAM_BASE, GBA_SRAM_SIZE, "SRAM") != 0) return -1;

    /* Initialize SRAM to 0xFF like blank flash/SRAM */
    memset(GBA_PTR(GBA_SRAM_BASE), 0xFF, GBA_SRAM_SIZE);
    /* Initialize ROM to 0xFF like open bus / unprogrammed flash */
    memset(GBA_PTR(GBA_ROM_BASE), 0xFF, GBA_ROM_MAP_SIZE);

    /* Active-low idle KEYINPUT */
    *(volatile uint16_t *)GBA_PTR(REG_KEYINPUT_ADDR) = g_pending_keyinput;

    native_scheduler_init();
    g_hw_initialized = 1;
    return 0;
}

static void populate_fallback_rom_tables(void) {
    /*
     * When running headless without a retail ROM file on disk, populate the
     * critical ROM metadata tables read during InitializeGame/InitializeEngine/
     * InitializeTasks/RunIntro so the C runtime boots cleanly without crashing.
     */
    uint8_t *rom = (uint8_t *)GBA_PTR(GBA_ROM_BASE);

    /* Clear 0x08000000..0x08001000 and 0x087A0000..0x08800000 to zero */
    memset(rom, 0, 0x1000);
    memset(rom + 0x007A0000, 0, 0x00060000);

    /* WAITCNT initial value at 0x087A0A10 */
    *(uint16_t *)GBA_PTR(0x087A0A10u) = 0x4317u;

    /* Task entry point table at 0x087A0A14 (12 slots) */
    uint32_t *task_entries = (uint32_t *)GBA_PTR(0x087A0A14u);
    task_entries[0]  = 0x08092D81u; /* RunIdleTask */
    task_entries[1]  = 0x08092C9Du; /* RunTaskSlot1 */
    task_entries[2]  = 0x08092CA9u; /* RunTaskSlot2 */
    task_entries[3]  = 0x08092CB5u; /* RunTaskSlot3 */
    task_entries[4]  = 0x08092CC1u; /* RunTaskSlot4 */
    task_entries[5]  = 0x08092CCDu; /* RunTaskSlot5 */
    task_entries[6]  = 0x08092CD9u; /* RunTaskSlot6 */
    task_entries[7]  = 0x08092CE5u; /* RunTaskSlot7 */
    task_entries[8]  = 0x08092CF1u; /* RunTaskSlot8 */
    task_entries[9]  = 0x08092CFDu; /* RunTaskSlot9 */
    task_entries[10] = 0x08092D09u; /* RunTaskSlot10 */
    task_entries[11] = 0x08092D15u; /* RunTaskSlot11 */

    /* Libc _reent pointer at 0x087F3128 -> point into safe IWRAM scratch */
    *(uint32_t *)GBA_PTR(0x087F3128u) = 0x03007E00u;

    /* Valid empty LZ77 headers (0x10, 0 bytes uncompressed) for intro graphics */
    static const uint32_t lz77_addrs[] = {
        0x080ED21Cu, 0x080ED368u, 0x080ED3A4u, 0x080ED4D8u,
        0x080F172Cu, 0x080F1D74u, 0x080F1D9Cu,
        0x080F1F48u, 0x080F2B0Cu, 0x080F2B34u,
        0x080F2D30u, 0x080F355Cu, 0x080F3584u
    };
    for (size_t i = 0; i < sizeof(lz77_addrs) / sizeof(lz77_addrs[0]); i++) {
        *(uint32_t *)GBA_PTR(lz77_addrs[i]) = 0x00000010u;
    }

    /* SingleByteFontRange table at 0x087A0B48: make 22 empty ranges pointing to valid zeroed glyph data */
    for (uint32_t i = 0; i < 22; i++) {
        uint8_t *entry = (uint8_t *)GBA_PTR(0x087A0B48u + i * 8u);
        entry[0] = 0xFF; /* first_code */
        entry[1] = 0;    /* glyph_count */
        *(uint16_t *)(entry + 2) = 0;
        *(uint32_t *)(entry + 4) = 0x087A0C00u;
    }
}

int native_load_rom(const char *rom_path) {
    const char *candidates[5];
    size_t count = 0;

    if (rom_path && rom_path[0] != '\0') {
        candidates[count++] = rom_path;
    }
    const char *env_rom = getenv("ZOIDS_ROM");
    if (env_rom && env_rom[0] != '\0') {
        candidates[count++] = env_rom;
    }
    candidates[count++] = "ZoidsLegacy.gba";
    candidates[count++] = "Zoids Legacy (USA).gba";
    candidates[count++] = "vendor/ZoidsLegacyDecomp/Zoids Legacy (USA).gba";

    for (size_t i = 0; i < count; i++) {
        FILE *fp = fopen(candidates[i], "rb");
        if (!fp) continue;
        size_t nread = fread(GBA_PTR(GBA_ROM_BASE), 1, GBA_ROM_MAP_SIZE, fp);
        fclose(fp);
        if (nread > 0) {
            g_rom_loaded = 1;
            fprintf(stderr, "[native_bridge] Loaded ROM '%s' (%zu bytes) at 0x%08X\n",
                    candidates[i], nread, GBA_ROM_BASE);
            return 0;
        }
    }

    g_rom_loaded = 0;
    fprintf(stderr, "[native_bridge] No GBA ROM file found (set ZOIDS_ROM or place 'Zoids Legacy (USA).gba'); "
                    "running with fallback ROM tables.\n");
    populate_fallback_rom_tables();
    return 1;
}

void native_dma_exec(int channel) {
    if (channel < 0 || channel > 3) return;
    volatile uint32_t *dma = (volatile uint32_t *)GBA_PTR(REG_DMA0_ADDR + (uint32_t)channel * 12u);
    uint32_t sad = dma[0];
    uint32_t dad = dma[1];
    uint32_t cnt = dma[2];

    /* Bit 31 is DMA Enable */
    if ((cnt & 0x80000000u) == 0) {
        return;
    }

    uint32_t count = cnt & 0xFFFFu;
    if (count == 0) {
        count = (channel == 3) ? 0x10000u : 0x4000u;
    }

    int is_32bit = (cnt >> 26) & 1;
    int src_ctrl = (cnt >> 23) & 3; /* 0=inc, 1=dec, 2=fixed */
    int dst_ctrl = (cnt >> 21) & 3; /* 0=inc, 1=dec, 2=fixed, 3=inc/reload */

    uint32_t unit = is_32bit ? 4u : 2u;
    int32_t src_step = (src_ctrl == 0) ? (int32_t)unit : (src_ctrl == 1 ? -(int32_t)unit : 0);
    int32_t dst_step = (dst_ctrl == 0 || dst_ctrl == 3) ? (int32_t)unit : (dst_ctrl == 1 ? -(int32_t)unit : 0);

    /* Guard against unmapped low addresses (< 0x01000000) */
    if (sad < NATIVE_STACK_BASE || dad < GBA_EWRAM_BASE) {
        dma[2] = cnt & ~0x80000000u;
        return;
    }

    if (is_32bit) {
        uint32_t s = sad & ~3u;
        uint32_t d = dad & ~3u;
        for (uint32_t i = 0; i < count; i++) {
            *(volatile uint32_t *)GBA_PTR(d) = *(const volatile uint32_t *)GBA_PTR(s);
            s = (uint32_t)((int32_t)s + src_step);
            d = (uint32_t)((int32_t)d + dst_step);
        }
    } else {
        uint32_t s = sad & ~1u;
        uint32_t d = dad & ~1u;
        for (uint32_t i = 0; i < count; i++) {
            *(volatile uint16_t *)GBA_PTR(d) = *(const volatile uint16_t *)GBA_PTR(s);
            s = (uint32_t)((int32_t)s + src_step);
            d = (uint32_t)((int32_t)d + dst_step);
        }
    }

    /* Clear enable bit unless repeat is set for HBlank/VBlank DMA */
    uint32_t timing = (cnt >> 28) & 3;
    if (timing == 0 || ((cnt >> 25) & 1) == 0) {
        dma[2] = cnt & ~0x80000000u;
    }
}

static void game_fiber_entry(void) {
    InitializeGame();
    /* InitializeGame enters RunMainLoop and never returns; if it ever does, yield forever. */
    for (;;) {
        native_vblank_yield();
    }
}

int game_init(const char *rom_path) {
    if (native_hw_init() != 0) {
        return -1;
    }
    native_load_rom(rom_path);
    native_load_sram();
    g_frame_count = 0;

    if (getcontext(&g_game_ctx) != 0) {
        perror("[native_bridge] getcontext");
        return -1;
    }
    g_game_ctx.uc_stack.ss_sp = GBA_PTR(MAIN_GAME_STACK_ADDR);
    g_game_ctx.uc_stack.ss_size = MAIN_GAME_STACK_SIZE;
    g_game_ctx.uc_link = &g_host_ctx;
    makecontext(&g_game_ctx, game_fiber_entry, 0);

    /* Run until InitializeGame yields at its first WaitForFrameUpdates() */
    if (swapcontext(&g_host_ctx, &g_game_ctx) != 0) {
        perror("[native_bridge] swapcontext init");
        return -1;
    }
    return 0;
}

void game_tick(void) {
    if (!g_hw_initialized) {
        return;
    }
    *(volatile uint16_t *)GBA_PTR(REG_KEYINPUT_ADDR) = g_pending_keyinput & 0x03FFu;
    g_frame_count++;
    if (swapcontext(&g_host_ctx, &g_game_ctx) != 0) {
        perror("[native_bridge] swapcontext tick");
    }
    if (g_sram_dirty) {
        native_flush_sram();
    }
}

void native_set_keyinput(uint16_t keyinput) {
    g_pending_keyinput = keyinput & 0x03FFu;
    if (g_hw_initialized) {
        *(volatile uint16_t *)GBA_PTR(REG_KEYINPUT_ADDR) = g_pending_keyinput;
    }
}

const uint8_t *native_get_vram(void) {
    return (const uint8_t *)GBA_PTR(GBA_VRAM_BASE);
}

const uint16_t *native_get_palette(void) {
    return (const uint16_t *)GBA_PTR(GBA_PALETTE_BASE);
}

const uint8_t *native_get_oam(void) {
    return (const uint8_t *)GBA_PTR(GBA_OAM_BASE);
}

const uint8_t *native_get_io(void) {
    return (const uint8_t *)GBA_PTR(GBA_IO_BASE);
}

const uint8_t *native_get_ewram(void) {
    return (const uint8_t *)GBA_PTR(GBA_EWRAM_BASE);
}

const uint8_t *native_get_iwram(void) {
    return (const uint8_t *)GBA_PTR(GBA_IWRAM_BASE);
}

uint64_t native_get_frame_count(void) {
    return g_frame_count;
}

int native_is_rom_loaded(void) {
    return g_rom_loaded;
}

uint32_t native_get_game_mode(void) {
    if (!g_hw_initialized) {
        return 0xFFFFFFFFu;
    }
    return *(const volatile uint32_t *)GBA_PTR(0x02021690u);
}

