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
extern int32_t CallFunctionR0(uintptr_t fn_addr) asm("func_080ECD5C");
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
    unsigned long ret_addr = (rsp >= NATIVE_STACK_BASE && rsp < NATIVE_STACK_BASE + NATIVE_STACK_SIZE)
                                 ? *(unsigned long *)rsp
                                 : 0;
    fprintf(stderr,
            "\n[FATAL] sig=%d mode=%u fault_addr=0x%lx rip=0x%lx rsp=0x%lx ret=0x%lx frame=%llu\n",
            sig, native_get_game_mode(), fault, rip, rsp, ret_addr, (unsigned long long)g_frame_count);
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

typedef struct {
    uint32_t sad_cur;
    uint32_t dad_cur;
    uint8_t enabled;
} NativeDmaState;

static NativeDmaState g_dma_state[4];

static void run_dma_transfer(int channel) {
    if (channel < 0 || channel > 3) return;
    volatile uint32_t *dma = (volatile uint32_t *)GBA_PTR(REG_DMA0_ADDR + (uint32_t)channel * 12u);
    uint32_t cnt = dma[2];
    if ((cnt & 0x80000000u) == 0) {
        g_dma_state[channel].enabled = 0;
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

    uint32_t sad = g_dma_state[channel].sad_cur;
    uint32_t dad = g_dma_state[channel].dad_cur;

    /* Guard against unmapped low addresses (< 0x01000000) or out-of-range destinations */
    if (sad < NATIVE_STACK_BASE || sad >= 0x10000000u || dad < GBA_EWRAM_BASE || dad >= 0x10000000u) {
        dma[2] = cnt & ~0x80000000u;
        g_dma_state[channel].enabled = 0;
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
        g_dma_state[channel].sad_cur = s;
        g_dma_state[channel].dad_cur = d;
    } else {
        uint32_t s = sad & ~1u;
        uint32_t d = dad & ~1u;
        for (uint32_t i = 0; i < count; i++) {
            *(volatile uint16_t *)GBA_PTR(d) = *(const volatile uint16_t *)GBA_PTR(s);
            s = (uint32_t)((int32_t)s + src_step);
            d = (uint32_t)((int32_t)d + dst_step);
        }
        g_dma_state[channel].sad_cur = s;
        g_dma_state[channel].dad_cur = d;
    }

    /* Reload DAD after transfer when dst_ctrl == 3 (increment + reload) */
    if (dst_ctrl == 3) {
        g_dma_state[channel].dad_cur = dma[1];
    }

    /* Clear enable bit unless repeat is set for HBlank/VBlank/Special DMA */
    uint32_t timing = (cnt >> 28) & 3;
    int repeat = (cnt >> 25) & 1;
    if (timing == 0 || !repeat) {
        dma[2] = cnt & ~0x80000000u;
        g_dma_state[channel].enabled = 0;
    }
}

void native_dma_exec(int channel) {
    if (channel < 0 || channel > 3) return;
    volatile uint32_t *dma = (volatile uint32_t *)GBA_PTR(REG_DMA0_ADDR + (uint32_t)channel * 12u);
    uint32_t cnt = dma[2];

    /* Bit 31 is DMA Enable */
    if ((cnt & 0x80000000u) == 0) {
        g_dma_state[channel].enabled = 0;
        return;
    }

    /* Latch internal SAD/DAD on enable */
    g_dma_state[channel].sad_cur = dma[0];
    g_dma_state[channel].dad_cur = dma[1];
    g_dma_state[channel].enabled = 1;

    uint32_t timing = (cnt >> 28) & 3;
    if (timing == 0) {
        run_dma_transfer(channel);
    }
}

void native_dma_exec_ptr(uintptr_t reg_base) {
    if (reg_base < REG_DMA0_ADDR || reg_base >= REG_DMA3_ADDR + 12u) {
        return;
    }
    int channel = (int)((reg_base - REG_DMA0_ADDR) / 12u);
    native_dma_exec(channel);
}

void native_dma_on_vblank(void) {
    for (int ch = 0; ch < 4; ch++) {
        if (!g_dma_state[ch].enabled) continue;
        volatile uint32_t *dma = (volatile uint32_t *)GBA_PTR(REG_DMA0_ADDR + (uint32_t)ch * 12u);
        uint32_t cnt = dma[2];
        if ((cnt & 0x80000000u) != 0 && ((cnt >> 28) & 3) == 1) {
            run_dma_transfer(ch);
        }
    }
}

void native_dma_on_hblank(void) {
    for (int ch = 0; ch < 4; ch++) {
        if (!g_dma_state[ch].enabled) continue;
        volatile uint32_t *dma = (volatile uint32_t *)GBA_PTR(REG_DMA0_ADDR + (uint32_t)ch * 12u);
        uint32_t cnt = dma[2];
        if ((cnt & 0x80000000u) != 0 && ((cnt >> 28) & 3) == 2) {
            run_dma_transfer(ch);
        }
    }
}

static NativeScanlineState g_scanline_states[160];
static int g_scanline_states_valid = 0;

void native_run_frame_scanlines(void) {
    volatile uint16_t *dispstat = (volatile uint16_t *)GBA_PTR(REG_DISPSTAT_ADDR);
    volatile uint16_t *vcount = (volatile uint16_t *)GBA_PTR(REG_VCOUNT_ADDR);
    volatile uint16_t *ie = (volatile uint16_t *)GBA_PTR(REG_IE_ADDR);
    volatile uint16_t *if_reg = (volatile uint16_t *)GBA_PTR(REG_IF_ADDR);
    volatile uint16_t *ime = (volatile uint16_t *)GBA_PTR(REG_IME_ADDR);
    volatile uint16_t *palette = (volatile uint16_t *)GBA_PTR(GBA_PALETTE_BASE);
    uint8_t *io_base = (uint8_t *)GBA_PTR(GBA_IO_BASE);

    uint8_t saved_io[0x60];
    memcpy(saved_io, io_base, sizeof(saved_io));
    uint16_t saved_backdrop = palette[0];

    for (uint16_t y = 0; y < 160u; y++) {
        *vcount = y;
        *dispstat &= (uint16_t)~0x0003u; /* clear VBlank & HBlank during active draw */

        memcpy(g_scanline_states[y].io, io_base, sizeof(g_scanline_states[y].io));
        g_scanline_states[y].backdrop = palette[0];

        /* Enter HBlank for scanline y */
        *dispstat |= 0x0002u;

        /* 1. VCount match (Scanline Events at 0x03000884) */
        uint16_t ds = *dispstat;
        if ((ds & 0x0020u) != 0 && y == (uint16_t)(ds >> 8)) {
            *dispstat = ds | 0x0004u;
            if (*ime != 0 && (*ie & 0x0004u) != 0) {
                *if_reg |= 0x0004u;
                uint32_t ev_addr = *(volatile uint32_t *)GBA_PTR(0x03000884u);
                while (ev_addr != 0xFFFFFFFFu && ev_addr >= GBA_EWRAM_BASE && ev_addr < 0x03008000u) {
                    uint8_t ev_line = *(const volatile uint8_t *)GBA_PTR(ev_addr);
                    if (ev_line != (uint8_t)y) {
                        break;
                    }
                    uint32_t cb = *(const volatile uint32_t *)GBA_PTR(ev_addr + 4u);
                    if (cb != 0 && cb != 0xFFFFFFFFu) {
                        CallFunctionR0((uintptr_t)cb);
                    }
                    uint32_t next_ev = *(const volatile uint32_t *)GBA_PTR(ev_addr + 8u);
                    *(volatile uint32_t *)GBA_PTR(0x03000884u) = next_ev;
                    if (next_ev != 0xFFFFFFFFu && next_ev >= GBA_EWRAM_BASE && next_ev < 0x03008000u) {
                        uint8_t next_line = *(const volatile uint8_t *)GBA_PTR(next_ev);
                        *dispstat = (*dispstat & 0x00FFu) | ((uint16_t)next_line << 8);
                    }
                    ev_addr = next_ev;
                }
                *if_reg &= (uint16_t)~0x0004u;
            }
        } else {
            *dispstat &= (uint16_t)~0x0004u;
        }

        /* 2. HBlank callbacks (3 slots at 0x03000000..0x0300000C) */
        if ((*dispstat & 0x0010u) != 0 && *ime != 0 && (*ie & 0x0002u) != 0) {
            *if_reg |= 0x0002u;
            const volatile uint32_t *slots = (const volatile uint32_t *)GBA_PTR(0x03000000u);
            for (int s = 0; s < 3; s++) {
                uint32_t cb = slots[s];
                if (cb != 0 && cb != 0xFFFFFFFFu && (cb & ~1u) != 0x08092554u) {
                    CallFunctionR0((uintptr_t)cb);
                }
            }
            *if_reg &= (uint16_t)~0x0002u;
        }

        /* 3. HBlank DMA (timing == 2) */
        native_dma_on_hblank();

        *dispstat &= (uint16_t)~0x0002u;
    }

    /* Restore pre-scanline IO/backdrop so mid-frame HBlank mutations don't leak into next VBlank */
    memcpy(io_base, saved_io, sizeof(saved_io));
    palette[0] = saved_backdrop;

    *vcount = 160u;
    *dispstat = (*dispstat & (uint16_t)~0x0006u) | 0x0001u;
    g_scanline_states_valid = 1;
}

const NativeScanlineState *native_get_scanline_states(void) {
    return g_scanline_states;
}

int native_has_scanline_states(void) {
    return g_scanline_states_valid;
}

static void game_fiber_entry(void) {
    InitializeGame();
    /* InitializeGame enters RunMainLoop and never returns; if it ever does, yield forever. */
    for (;;) {
        native_vblank_yield();
    }
}

uint32_t g_initial_mode_override = 0xFFFFFFFEu;

int game_init_at_mode(const char *rom_path, uint32_t initial_mode) {
    if (native_hw_init() != 0) {
        return -1;
    }
    native_load_rom(rom_path);
    native_load_sram();
    memset(g_dma_state, 0, sizeof(g_dma_state));
    g_scanline_states_valid = 0;
    g_frame_count = 0;
    g_initial_mode_override = initial_mode;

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

int game_init(const char *rom_path) {
    return game_init_at_mode(rom_path, 0xFFFFFFFEu);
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


/*
 * Tests call game code from a host thread, but the BIOS copies only accept
 * addresses in the GBA's range, which the game's stacks are. This runs `fn` on a
 * stack there too: the space above the main fiber and the task fibers.
 */
void native_test_run_on_game_stack(void (*fn)(void)) {
    ucontext_t here, there;

    if (getcontext(&there) != 0) {
        abort();
    }
    there.uc_stack.ss_sp = GBA_PTR(NATIVE_STACK_BASE + NATIVE_STACK_SIZE - 0x00080000u);
    there.uc_stack.ss_size = 0x00080000u;
    there.uc_link = &here;
    makecontext(&there, fn, 0);
    if (swapcontext(&here, &there) != 0) {
        abort();
    }
}
