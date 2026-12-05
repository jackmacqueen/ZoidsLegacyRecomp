#ifndef GBA_HARDWARE_H
#define GBA_HARDWARE_H

#include <stdint.h>
#include <stddef.h>

/* Fixed GBA virtual memory map addresses (mapped via mmap at exact 32-bit VAs). */
#define NATIVE_STACK_BASE   0x01000000u
#define NATIVE_STACK_SIZE   0x00400000u /* 4 MB for main game fiber + 12 task stacks */

#define GBA_EWRAM_BASE      0x02000000u
#define GBA_EWRAM_SIZE      0x00040000u /* 256 KB */

#define GBA_IWRAM_BASE      0x03000000u
#define GBA_IWRAM_SIZE      0x00008000u /* 32 KB */

#define GBA_IO_BASE         0x04000000u
#define GBA_IO_SIZE         0x00001000u /* 4 KB page covering 0x04000000..0x04000400 */

#define GBA_PALETTE_BASE    0x05000000u
#define GBA_PALETTE_SIZE    0x00001000u /* 4 KB page (1 KB active Palette RAM) */
#define GBA_PALETTE_BYTES   0x00000400u

#define GBA_VRAM_BASE       0x06000000u
#define GBA_VRAM_SIZE       0x00020000u /* 128 KB (96 KB active VRAM + mirror safety) */
#define GBA_VRAM_BYTES      0x00018000u

#define GBA_OAM_BASE        0x07000000u
#define GBA_OAM_SIZE        0x00001000u /* 4 KB page (1 KB active OAM) */
#define GBA_OAM_BYTES       0x00000400u

#define GBA_ROM_BASE        0x08000000u
#define GBA_ROM_SIZE        0x00800000u /* 8 MB Zoids Legacy (USA) ROM */
#define GBA_ROM_MAP_SIZE    0x02000000u /* 32 MB full GBA ROM region */

#define GBA_SRAM_BASE       0x0E000000u
#define GBA_SRAM_SIZE       0x00010000u /* 64 KB SRAM */

/* Key I/O registers */
#define REG_DISPCNT_ADDR    0x04000000u
#define REG_DISPSTAT_ADDR   0x04000004u
#define REG_VCOUNT_ADDR     0x04000006u
#define REG_DMA0_ADDR       0x040000B0u
#define REG_DMA1_ADDR       0x040000BCu
#define REG_DMA2_ADDR       0x040000C8u
#define REG_DMA3_ADDR       0x040000D4u
#define REG_KEYINPUT_ADDR   0x04000130u
#define REG_IE_ADDR         0x04000200u
#define REG_IF_ADDR         0x04000202u
#define REG_WAITCNT_ADDR    0x04000204u
#define REG_IME_ADDR        0x04000208u

/* Helper for checking 32-bit GBA bus range (EWRAM..SRAM) and casting without sign-extension. */
static inline int native_is_gba_ptr_range(uintptr_t addr) {
    return addr >= GBA_EWRAM_BASE && addr < 0x0E010000u;
}
#define GBA_PTR(addr) ((void *)(uintptr_t)(uint32_t)(addr))

#ifdef __cplusplus
extern "C" {
#endif

/* Internal hardware / runtime lifecycle */
int native_hw_init(void);
int native_load_rom(const char *rom_path);
typedef struct {
    uint8_t io[0x60];
    uint16_t backdrop;
    uint16_t pad;
} NativeScanlineState;

void native_dma_exec(int channel);
void native_dma_exec_ptr(uintptr_t reg_base);
void native_dma_on_vblank(void);
void native_dma_on_hblank(void);
void native_run_frame_scanlines(void);
const NativeScanlineState *native_get_scanline_states(void);
int native_has_scanline_states(void);
void *native_lookup_rom_func(uint32_t rom_addr);
uint32_t native_get_unresolved_callback_count(void);
void native_reset_unresolved_callback_count(void);
void native_set_strict_callbacks(int enabled);
int native_is_strict_callbacks(void);
int native_validate_callback(uintptr_t addr_or_fn, const char *site);
int native_validate_gba_ptr(uintptr_t addr, int allow_native_stack, const char *site);

/* Task scheduler & VBlank bridge */
void native_scheduler_init(void);
void native_vblank_yield(void);

/* Public FFI surface consumed by Rust */
int game_init(const char *rom_path);
void game_tick(void);
void native_set_keyinput(uint16_t keyinput);
const uint8_t *native_get_vram(void);
const uint16_t *native_get_palette(void);
const uint8_t *native_get_oam(void);
const uint8_t *native_get_io(void);
const uint8_t *native_get_ewram(void);
const uint8_t *native_get_iwram(void);
uint64_t native_get_frame_count(void);
int native_is_rom_loaded(void);

#ifdef __cplusplus
}
#endif

#endif /* GBA_HARDWARE_H */

