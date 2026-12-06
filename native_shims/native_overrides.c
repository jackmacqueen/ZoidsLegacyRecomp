#include "gba_hardware.h"
#include <stdint.h>
#include <stdio.h>
#include <string.h>

typedef uint8_t u8;
typedef uint16_t u16;
typedef uint32_t u32;
typedef int8_t s8;
typedef int16_t s16;
typedef int32_t s32;

/* External decomp routines we call from overrides */
extern s32 BiosDiv(s32, s32) asm("func_080ECD30");
extern void BiosCpuSet(uintptr_t, uintptr_t, u32) asm("func_080ECD2C");
extern void BiosCpuFastSet(uintptr_t, uintptr_t, u32) asm("func_080ECD28");
extern void BiosLz77ToVram(uintptr_t, uintptr_t) asm("func_080ECD34");
extern s32 CallFunctionR1(uintptr_t, uintptr_t) asm("func_080ECD60");
extern u32 ModuloUnsigned32(u32, u32) asm("func_080ECF78");
extern u32 DivideUnsigned32(u32, u32) asm("func_080ECF00");
extern s32 DivideSigned32(s32, s32) asm("func_080ECD98");
extern s16 Sin256(s32) asm("func_08092A90");
extern s16 Cos256(s32) asm("func_08092ADC");
extern void YieldTaskForUpdates(s32) asm("func_080ED17C");
extern void InitScanlineEvents(void) asm("func_0809256C");
extern void DisableDisplayWindows(void) asm("func_0809534C");
extern void LoadCompressedPalette(uintptr_t, uintptr_t, uintptr_t) asm("func_0809A1BC");
extern void ResetWindowTextLists(void) asm("func_08098804");
extern void QueueTilemapCopy(uintptr_t, uintptr_t, u16, u16);
extern void ReserveWindowTile(u16);
extern void ResetEquipmentStatBufferDepth(void) asm("func_080E6690");
extern void RunIntro(void) asm("func_0809B180");
extern void RunLoadGame(void) asm("func_0809C1D4");
extern void RunTitleMenu(void) asm("func_0809BB74");
extern void QueueCopy(uintptr_t, uintptr_t, u16);
extern void SetSpriteAnimation(void *, s32);

/* --------------------------------------------------------------------------
 * 1. SeedLibcRandom (fixes 64-bit ROM pointer read at 0x087F3128)
 * -------------------------------------------------------------------------- */
void SeedLibcRandom(s32 seed) asm("func_080ED098");
void SeedLibcRandom(s32 seed) {
    u32 reent_addr = *(const u32 *)GBA_PTR(0x087F3128u);
    if (reent_addr >= GBA_EWRAM_BASE && reent_addr < (GBA_IWRAM_BASE + GBA_IWRAM_SIZE - 0x60u)) {
        *(s32 *)GBA_PTR(reent_addr + 0x58u) = seed;
    }
}

/* --------------------------------------------------------------------------
 * 2. HBlank Callbacks (3 x 32-bit slots at 0x03000000..0x0300000C)
 * -------------------------------------------------------------------------- */
void NoOp(void) asm("func_08092554");
void NoOp(void) {}

void InitHBlankCallbacks(void) asm("func_08092558");
void InitHBlankCallbacks(void) {
    u32 *slots = (u32 *)GBA_PTR(0x03000000u);
    slots[0] = 0x08092555u;
    slots[1] = 0x08092555u;
    slots[2] = 0x08092555u;
}

void SetHBlankCallback(u8 index, s32 callback) asm("func_08094290");
void SetHBlankCallback(u8 index, s32 callback) {
    u32 *slots = (u32 *)GBA_PTR(0x03000000u);
    if (slots[0] == 0x08092555u && slots[1] == 0x08092555u && slots[2] == 0x08092555u) {
        *(volatile u16 *)GBA_PTR(0x04000200u) |= 2u;
        *(volatile u16 *)GBA_PTR(0x04000004u) |= 0x10u;
    }
    if (index < 3) {
        slots[index] = (u32)callback;
    }
}

void ClearHBlankCallback(s32 index) asm("func_080942E0");
void ClearHBlankCallback(s32 index) {
    u32 *slots = (u32 *)GBA_PTR(0x03000000u);
    u8 idx = (u8)index;
    if (idx < 3) {
        slots[idx] = 0x08092555u;
    }
    if (slots[0] == 0x08092555u && slots[1] == 0x08092555u && slots[2] == 0x08092555u) {
        *(volatile u16 *)GBA_PTR(0x04000200u) &= 0xFFFDu;
        *(volatile u16 *)GBA_PTR(0x04000004u) &= 0xFFEFu;
    }
}

/* --------------------------------------------------------------------------
 * 3. Scanline Events (32-bit node addresses at 0x03000880 / 0x03000884)
 * -------------------------------------------------------------------------- */
struct NativeScanlineEvent {
    u8 scanline;
    u8 pad[7];
    u32 next;
    u32 prev;
};

void InsertScanlineEvent(uintptr_t event_addr) asm("func_080925A4");
void InsertScanlineEvent(uintptr_t event_addr) {
    if (!native_validate_gba_ptr(event_addr, 1, "InsertScanlineEvent(event)")) {
        return;
    }
    u32 cb = *(const volatile u32 *)GBA_PTR(event_addr + 4u);
    if (!native_validate_callback((uintptr_t)cb, "InsertScanlineEvent(callback)")) {
        return;
    }
    u32 inserted_addr = (u32)event_addr;
    struct NativeScanlineEvent *inserted = (struct NativeScanlineEvent *)GBA_PTR(inserted_addr);
    u32 *head_ptr = (u32 *)GBA_PTR(0x03000880u);
    u32 current_addr = *head_ptr;

    if (current_addr != 0xFFFFFFFFu) {
        u8 scanline = inserted->scanline;
        while (1) {
            struct NativeScanlineEvent *curr = (struct NativeScanlineEvent *)GBA_PTR(current_addr);
            if (curr->scanline > scanline) {
                inserted->next = curr->next;
                curr->next = inserted_addr;
                inserted->prev = current_addr;
                if (*head_ptr == current_addr) {
                    *head_ptr = inserted_addr;
                }
                return;
            }
            u32 prev_addr = curr->prev;
            if (prev_addr == 0xFFFFFFFFu) {
                curr->prev = inserted_addr;
                inserted->next = current_addr;
                inserted->prev = 0xFFFFFFFFu;
                return;
            }
            current_addr = prev_addr;
        }
    } else {
        *head_ptr = inserted_addr;
        inserted->prev = 0xFFFFFFFFu;
        inserted->next = 0xFFFFFFFFu;
        *(volatile u8 *)GBA_PTR(0x03000888u) = 1;
    }
}

void ArmScanlineEvents(void) asm("func_08092348");
void ArmScanlineEvents(void) {
    u32 first_event = *(u32 *)GBA_PTR(0x03000880u);
    if (first_event != 0xFFFFFFFFu) {
        *(u32 *)GBA_PTR(0x03000884u) = first_event;
        if (*(u8 *)GBA_PTR(0x03000888u) != 0) {
            *(volatile u16 *)GBA_PTR(0x04000200u) |= 4u;
            *(volatile u16 *)GBA_PTR(0x04000004u) |= 0x20u;
            *(u8 *)GBA_PTR(0x03000888u) = 0;
        }
        u8 scanline = *(u8 *)GBA_PTR(first_event);
        *(volatile u16 *)GBA_PTR(0x04000004u) =
            ((u16)scanline << 8) | (*(volatile u16 *)GBA_PTR(0x04000004u) & 0xFFu);
        return;
    }
    if (*(u8 *)GBA_PTR(0x03000888u) != 0) {
        *(volatile u16 *)GBA_PTR(0x04000200u) &= 0xFFFBu;
        *(volatile u16 *)GBA_PTR(0x04000004u) &= 0xFFDFu;
        InitScanlineEvents();
    }
}

/* --------------------------------------------------------------------------
 * 4. Deferred Callbacks (32-bit next links at 0x030009F0)
 * -------------------------------------------------------------------------- */
struct NativeDeferredCallback {
    u32 next;
    s32 callback;
    s32 argument;
    u8 delay_frames;
    u8 pad[3];
};

void InitDeferredCallbacks(void) asm("func_0809289C");
void InitDeferredCallbacks(void) {
    u32 base = 0x030009F0u;
    struct NativeDeferredCallback *entries = (struct NativeDeferredCallback *)GBA_PTR(base);
    for (int i = 0; i < 8; i++) {
        entries[i].next = base + (u32)((i + 1) * 0x10);
    }
    entries[8].next = 0;
    for (int i = 0; i < 9; i++) {
        entries[i].callback = -1;
    }
}

uintptr_t QueueDeferredCallback(s32 callback, s32 argument) asm("func_080928CC");
uintptr_t QueueDeferredCallback(s32 callback, s32 argument) {
    if (!native_validate_callback((uintptr_t)(u32)callback, "QueueDeferredCallback")) {
        return (uintptr_t)-1;
    }
    struct NativeDeferredCallback *entries = (struct NativeDeferredCallback *)GBA_PTR(0x030009F0u);
    for (int i = 0; entries[i].next != 0; i++) {
        if (entries[i].callback == -1) {
            entries[i].callback = callback;
            entries[i].argument = argument;
            entries[i].delay_frames = 0;
            return (uintptr_t)&entries[i];
        }
    }
    return (uintptr_t)-1;
}

void RunDeferredCallbacks(void) asm("func_0809290C");
void RunDeferredCallbacks(void) {
    struct NativeDeferredCallback *entries = (struct NativeDeferredCallback *)GBA_PTR(0x030009F0u);
    for (int i = 0; entries[i].next != 0; i++) {
        if (entries[i].callback != -1) {
            if (entries[i].delay_frames == 0) {
                CallFunctionR1((uintptr_t)(u32)entries[i].argument, (uintptr_t)(u32)entries[i].callback);
                entries[i].callback = -1;
            } else {
                entries[i].delay_frames--;
            }
        }
    }
}

/* --------------------------------------------------------------------------
 * 5. Transfer Queue (sizeof == 16 bytes on GBA)
 * -------------------------------------------------------------------------- */
struct NativeTilemapCopyRequest {
    u32 flags;
    u32 source;
    u32 destination;
    u16 width_halfwords;
    u16 row_count;
};

_Static_assert(sizeof(struct NativeTilemapCopyRequest) == 16,
               "TilemapCopyRequest must be 16 bytes");

void ProcessTransferQueue(void) asm("func_080952AC");
void ProcessTransferQueue(void) {
    struct NativeTilemapCopyRequest *queue = (struct NativeTilemapCopyRequest *)GBA_PTR(0x03005DE8u);
    for (u32 i = 0; i < 16; i++) {
        struct NativeTilemapCopyRequest *t = &queue[i];
        if ((t->flags & 1u) == 0) {
            continue;
        }
        if ((t->flags & 2u) == 0) {
            u32 packed = (u32)t->width_halfwords | ((u32)t->row_count << 16);
            u32 cnt = (packed << 10) >> 11;
            BiosCpuSet(t->source, t->destination, cnt);
        } else {
            for (u32 row = 0; row < t->row_count; row++) {
                u32 src = t->source + row * t->width_halfwords * 2u;
                u32 dst = t->destination + row * 64u;
                BiosCpuSet(src, dst, t->width_halfwords);
            }
        }
        t->flags &= ~1u;
    }
}

/* --------------------------------------------------------------------------
 * 6. Sprites & OAM (32-bit gActiveSprites array at 0x03005BE4)
 * -------------------------------------------------------------------------- */
struct NativeSprite {
    u32 flags;
    u16 x;
    s16 y;
    u16 offset_x;
    u16 offset_y;
    s16 scale;
    u16 tile_offset;
    u8 palette_bank;
    u8 rotation;
    u16 animation_id;
    u16 animation_step;
    u16 frame_timer;
    u32 frame_table;
    u32 animation_table;
    u32 graphics;
    u32 update_callback;
    u32 field28;
    u32 field2C;
    u32 field30;
    u32 field34;
};

void SortActiveSprites(void) asm("func_08094578");
void SortActiveSprites(void) {
    struct NativeSprite *pool = (struct NativeSprite *)GBA_PTR(0x03003FE4u);
    u32 *active = (u32 *)GBA_PTR(0x03005BE4u);
    volatile u8 *count_ptr = (volatile u8 *)GBA_PTR(0x03005DE4u);

    u8 count = 0;
    for (s16 i = 0; i < 0x80; i++) {
        struct NativeSprite *s = &pool[i];
        if (s->flags & 1u) {
            active[count++] = (u32)(uintptr_t)s;
        } else {
            s->flags &= ~2u;
        }
    }
    *count_ptr = count;

    for (s16 i = 1; i < (s16)count; i++) {
        u32 s_addr = active[i];
        struct NativeSprite *s = (struct NativeSprite *)GBA_PTR(s_addr);
        s16 j = i - 1;
        while (j >= 0) {
            u32 prev_addr = active[j];
            struct NativeSprite *prev = (struct NativeSprite *)GBA_PTR(prev_addr);
            if ((s->flags & 0xC0u) < (prev->flags & 0xC0u)) {
                /* shift */
            } else if ((s->flags & 0xC0u) != (prev->flags & 0xC0u)) {
                break;
            } else if ((s->flags & 0x300u) < (prev->flags & 0x300u)) {
                /* shift */
            } else if ((s->flags & 0x40000u) == 0) {
                break;
            } else if ((prev->flags & 0x40000u) == 0) {
                /* shift */
            } else if (s->y > prev->y) {
                /* shift */
            } else {
                break;
            }
            active[j + 1] = prev_addr;
            j--;
        }
        active[j + 1] = s_addr;
    }
}

static u32 oam_shape_size_bits(s16 w, s16 h) {
    /* Returns ((attr1_size << 14) << 16) | (attr0_shape << 14) */
    switch (w) {
    case 8:
        if (h == 8)  return 0x00000000u;
        if (h == 16) return 0x00008000u;
        if (h == 32) return 0x40008000u;
        break;
    case 16:
        if (h == 8)  return 0x00004000u;
        if (h == 16) return 0x40000000u;
        if (h == 32) return 0x80008000u;
        break;
    case 32:
        if (h == 8)  return 0x40004000u;
        if (h == 16) return 0x80004000u;
        if (h == 32) return 0x80000000u;
        if (h == 64) return 0xC0008000u;
        break;
    case 64:
        if (h == 32) return 0xC0004000u;
        if (h == 64) return 0xC0000000u;
        break;
    default:
        break;
    }
    return 0x00000000u;
}

void UpdateSpritesAndBuildOam(void) asm("func_080946A0");
void UpdateSpritesAndBuildOam(void) {
    struct NativeSprite *pool = (struct NativeSprite *)GBA_PTR(0x03003FE4u);
    for (int i = 0; i < 0x80; i++) {
        if ((pool[i].flags & 1u) && pool[i].update_callback != 0) {
            CallFunctionR1((uintptr_t)&pool[i], pool[i].update_callback);
        }
    }

    SortActiveSprites();

    u32 oam_cursor = 0x0300027Cu;
    u32 oam_end = 0x0300067Cu;
    u8 matrix_idx = 0;
    u32 *active = (u32 *)GBA_PTR(0x03005BE4u);
    u8 count = *(volatile u8 *)GBA_PTR(0x03005DE4u);
    s32 *cam = (s32 *)GBA_PTR(0x03000054u);
    u8 frame_step = *(volatile u8 *)GBA_PTR(0x03000075u);

    for (u8 i = 0; i < count; i++) {
        struct NativeSprite *s = (struct NativeSprite *)GBA_PTR(active[i]);
        u32 flags = s->flags;
        u32 anim_entry = 0;
        if (s->animation_table >= GBA_EWRAM_BASE) {
            anim_entry = *(u32 *)GBA_PTR(s->animation_table + (u32)s->animation_id * 4u);
            if (anim_entry < GBA_EWRAM_BASE) {
                anim_entry = 0;
            }
        }
        u32 anim_cmd_addr = anim_entry ? (anim_entry + (u32)s->animation_step * 4u) : 0;
        int stop_flag = 0;

        if ((flags & 0x20000u) == 0 &&
            (!(flags & 0x200000u) || (*(volatile u32 *)GBA_PTR(0x03000078u) & 0x20u)) &&
            s->scale != 0 && s->frame_table >= GBA_EWRAM_BASE && anim_cmd_addr >= GBA_EWRAM_BASE) {
            s16 frame_id = *(s16 *)GBA_PTR(anim_cmd_addr);
            u32 frame_ptr = (frame_id >= 0) ? *(u32 *)GBA_PTR(s->frame_table + (u32)frame_id * 4u) : 0u;
            if (frame_ptr < GBA_EWRAM_BASE) {
                stop_flag = 1;
                frame_ptr = 0u;
            }
            s16 *pieces = frame_ptr ? (s16 *)GBA_PTR(frame_ptr) : NULL;
            u16 dyn_tile_off = 0;

            while (pieces && pieces[0] != -1 && oam_cursor < oam_end) {
                s16 pw = pieces[4]; /* +0x08 */
                s16 ph = pieces[5]; /* +0x0A */
                s16 psx = pieces[6]; /* +0x0C */
                s16 psy = pieces[7]; /* +0x0E */
                u8 attr_byte11 = *((const u8 *)pieces + 0x11);

                s32 px = pieces[2]; /* +0x04 */
                s32 py = pieces[3]; /* +0x06 */

                int use_affine = (s->rotation != 0) || (s->scale != 0x100) || (psx != 0x100) || (psy != 0x100);
                s16 box_w = pw;
                s16 box_h = ph;

                if (use_affine) {
                    s32 cx = (pw >> 1) + px;
                    s32 cy = (ph >> 1) + py;
                    if (s->scale != 0x100) {
                        cx = (cx * s->scale) >> 8;
                        cy = (cy * s->scale) >> 8;
                    }
                    if (s->rotation == 0) {
                        px = cx - (pw >> 1);
                        py = cy - (ph >> 1);
                    } else {
                        s32 sv = Sin256(s->rotation);
                        s32 cv = Cos256(s->rotation);
                        s32 rx = (cx * cv - cy * sv) >> 8;
                        s32 ry = (cx * sv + cy * cv) >> 8;
                        px = rx - (pw >> 1);
                        py = ry - (ph >> 1);
                    }
                    if (flags & 0x80000u) {
                        px -= (pw >> 1);
                        py -= (ph >> 1);
                        box_w = (s16)(pw * 2);
                        box_h = (s16)(ph * 2);
                    }
                } else {
                    box_w = (s16)(pw * 2);
                    box_h = (s16)(ph * 2);
                }

                if (!use_affine) {
                    if (flags & 0x8000u)  px = -px - pw;
                    if (flags & 0x10000u) py = -py - ph;
                } else {
                    if (flags & 0x8000u)  px = -px - box_w;
                    if (flags & 0x10000u) py = -py - box_h;
                }

                s32 screen_x = (s16)px + (s16)s->x + (s16)s->offset_x;
                s32 screen_y = (s16)py + (s16)s->y + (s16)s->offset_y;

                if (flags & 0x1000u) {
                    u32 cam_idx = (flags & 0x6000u) >> 13;
                    screen_x -= (cam[cam_idx * 2] >> 8);
                    screen_y -= (cam[cam_idx * 2 + 1] >> 8);
                }

                if (screen_x > -box_w && screen_y > -box_h && screen_x < 240 && screen_y < 160) {
                    u32 oam01 = (u32)((screen_y & 0xFF) | (flags & 0xC00u)) |
                                ((u32)attr_byte11 << 8) |
                                ((u32)(screen_x & 0x1FF) << 16) |
                                oam_shape_size_bits(pw, ph);
                    if ((*(volatile u8 *)GBA_PTR(0x03005F70u) & 0x80u) ||
                        *(volatile u8 *)GBA_PTR(0x02032B9Cu) != 0) {
                        oam01 |= 0x1000u;
                    }

                    u32 flip_bits = *((const u8 *)pieces + 2);
                    flip_bits ^= (flags & 0x18000u) >> 15;

                    if (!use_affine) {
                        oam01 |= (flip_bits & 3u) << 28;
                    } else if (matrix_idx < 32) {
                        s32 sv = Sin256(s->rotation);
                        s32 cv = Cos256(s->rotation);
                        s32 sx_f = s->scale * psx;
                        s32 sy_f = s->scale * psy;
                        s16 pa = (sx_f != 0) ? (s16)BiosDiv(cv << 16, (flip_bits & 1u) ? -sx_f : sx_f) : 0x100;
                        s16 pb = (sx_f != 0) ? (s16)BiosDiv((-sv) << 16, (flip_bits & 1u) ? -sx_f : sx_f) : 0;
                        s16 pc = (sy_f != 0) ? (s16)BiosDiv(sv << 16, (flip_bits & 2u) ? -sy_f : sy_f) : 0;
                        s16 pd = (sy_f != 0) ? (s16)BiosDiv(cv << 16, (flip_bits & 2u) ? -sy_f : sy_f) : 0x100;
                        u16 *mat_oam = (u16 *)GBA_PTR(0x0300027Cu + (u32)matrix_idx * 32u);
                        mat_oam[3]  = (u16)pa;
                        mat_oam[7]  = (u16)pb;
                        mat_oam[11] = (u16)pc;
                        mat_oam[15] = (u16)pd;
                        oam01 |= ((u32)matrix_idx << 25) | ((flags & 0x80000u) ? 0x300u : 0x100u);
                        matrix_idx++;
                    }

                    *(u32 *)GBA_PTR(oam_cursor) = oam01;
                    u16 attr2;
                    if ((flags & 0x400000u) == 0) {
                        attr2 = (u16)((s->tile_offset + (u16)pieces[0]) |
                                      ((u16)s->palette_bank << 12) |
                                      ((u16)(flags & 0xC0u) << 4));
                    } else {
                        if (s->frame_timer == 0 || (flags & 0x800000u) != 0) {
                            u32 src_gfx = s->graphics + ((u32)(u16)pieces[0] << 5);
                            u32 dst_vram = 0x06010000u + ((u32)(s->tile_offset + dyn_tile_off) << 5);
                            s32 area = (s32)pw * (s32)ph;
                            if (area < 0) area += 0x3F;
                            u16 halfwords = (u16)((u32)(area >> 6) << 5);
                            QueueCopy(src_gfx, dst_vram, halfwords);
                        }
                        attr2 = (u16)((s->tile_offset + dyn_tile_off) |
                                      ((u16)s->palette_bank << 12) |
                                      ((u16)(flags & 0xC0u) << 4));
                    }
                    *(u16 *)GBA_PTR(oam_cursor + 4u) = attr2;
                    if (flags & 0x100000u) {
                        oam_cursor += 8u;
                        if (oam_cursor < oam_end) {
                            *(u32 *)GBA_PTR(oam_cursor) = oam01 | 0x0800u;
                            *(u16 *)GBA_PTR(oam_cursor + 4u) = attr2;
                        }
                    }
                    oam_cursor += 8u;
                } else {
                    stop_flag = 1;
                }

                if (flags & 0x400000u) {
                    s32 area = (s32)pw * (s32)ph;
                    if (area < 0) area += 0x3F;
                    dyn_tile_off = (u16)(dyn_tile_off + (u16)(area >> 6));
                }
                pieces += 10; /* 20 bytes per frame piece */
            }
        } else {
            stop_flag = 1;
        }

        if (stop_flag == 0) {
            s->flags &= ~0x800000u;
        } else {
            s->flags |= 0x800000u;
        }

        if ((s->flags & 8u) == 0 && anim_cmd_addr != 0) {
            for (u8 step = 0; step < frame_step; step++) {
                s->frame_timer++;
                s16 dur = *(s16 *)GBA_PTR(anim_cmd_addr + 2u);
                if (dur == (s16)s->frame_timer) {
                    s16 next_frame = *(s16 *)GBA_PTR(anim_cmd_addr + 4u);
                    if (next_frame != -1) {
                        s->animation_step++;
                        s->frame_timer = 0;
                        anim_cmd_addr += 4u;
                    } else {
                        s->flags |= 4u;
                        u32 mode = s->flags & 0x30u;
                        if (mode == 0u) {
                            s->flags &= ~1u;
                        } else if (mode == 0x20u) {
                            s->animation_step = 0;
                            s->frame_timer = 0;
                            anim_cmd_addr += 4u;
                        } else if (mode == 0x30u) {
                            SetSpriteAnimation(s, 0);
                        } else {
                            s->frame_timer = 0;
                            anim_cmd_addr += 4u;
                        }
                    }
                }
            }
        }
    }

    while (oam_cursor < oam_end) {
        *(s32 *)GBA_PTR(oam_cursor) = 0x200;
        oam_cursor += 8u;
    }
}

/* --------------------------------------------------------------------------
 * 7. Scanline Windows & Screen Transitions (portable C)
 * -------------------------------------------------------------------------- */
void BuildChevronScanlineWindow(void) asm("func_08095EE4");
void BuildChevronScanlineWindow(void) {
    u8 write_bank = (u8)(1u ^ *(volatile u8 *)GBA_PTR(0x03005F12u));
    u16 *bounds = (u16 *)GBA_PTR(0x02000000u + (u32)write_bank * 0x500u);
    u8 dir = *(volatile u8 *)GBA_PTR(0x03005F10u);
    u16 progress = *(volatile u16 *)GBA_PTR(0x03005EF4u);
    u8 invert = *(volatile u8 *)GBA_PTR(0x03005F11u);

    for (u8 scanline = 0; scanline <= 159; scanline++) {
        s32 pos;
        if (dir == 0) {
            pos = 240 - progress + ((scanline <= 79) ? (80 - scanline) : (scanline - 80));
        } else {
            pos = progress + ((scanline <= 79) ? (scanline - 80) : (80 - scanline));
        }
        s16 bx = (s16)(u16)pos;
        if (bx < 0) bx = 0;
        else if (bx > 240) bx = 240;

        int use_right = (dir == 0) ? (invert == 0) : (invert != 0);
        *bounds = use_right ? (u16)bx : (u16)(((u16)bx << 8) | 240u);
        bounds += 4;
    }
}

void BuildRotatedWindowSquare(s32 center_x, s32 center_y, s32 half_size) asm("func_080966B4");
void BuildRotatedWindowSquare(s32 center_x, s32 center_y, s32 half_size) {
    u8 angle = *(volatile u8 *)GBA_PTR(0x03005F72u);
    s32 scale = (s16)(u16)half_size;
    s32 first = (s32)Sin256((s32)angle << 2) * scale;
    s32 second = (s32)Cos256((s32)angle << 2) * scale;

    s32 sum = second + first;
    s32 radius = ((sum < 0) ? (sum + 255) : sum) >> 8;
    s32 first_delta = first - second;
    s32 delta_y = ((first_delta < 0) ? (first_delta + 255) : first_delta) >> 8;
    s32 second_delta = second - first;
    s32 delta_x = ((second_delta < 0) ? (second_delta + 255) : second_delta) >> 8;

    s16 x = (s16)(u16)center_x;
    s16 y = (s16)(u16)center_y;

    s16 *out = (s16 *)GBA_PTR(0x03006020u);
    out[0] = 4;
    out[1] = (s16)(x + radius);
    out[2] = (s16)(y + delta_y);
    out[3] = (s16)(x + delta_x);
    out[4] = (s16)(y + radius);
    out[5] = (s16)(x - radius);
    out[6] = (s16)(y - delta_y);
    out[7] = (s16)(x - delta_x);
    out[8] = (s16)(y - radius);
    out[9] = 0;
}

void BuildScaledScanlineWindows(void) asm("func_0809570C");
void BuildScaledScanlineWindows(void) {
    u8 write_bank = (u8)(1u ^ *(volatile u8 *)GBA_PTR(0x03005F12u));
    u16 *bounds = (u16 *)GBA_PTR(0x02000000u + (u32)write_bank * 0x500u);
    u32 *sources = (u32 *)GBA_PTR(0x03005F04u);
    u16 *scales_x = (u16 *)GBA_PTR(0x03005EEAu);
    u16 *scales_y = (u16 *)GBA_PTR(0x03005EEEu);

    for (u8 w = 0; w <= 1; w++) {
        u32 src_addr = sources[w];
        if (src_addr == 0) continue;
        u32 sx = scales_x[w];
        u32 sy = scales_y[w];
        if (sx == 0 || sy == 0) {
            for (s16 y = 0; y <= 159; y++) {
                *bounds = 0;
                bounds += 4;
            }
        } else {
            u32 step_y = (u16)BiosDiv(0x10000, (s32)sy);
            s32 src_y_fx = -(s32)(step_y * 80u) + 0x5000;
            for (s16 y = 0; y <= 159; y++) {
                src_y_fx += (s32)step_y;
                if ((u32)src_y_fx > 0x9FFFu) {
                    *bounds = 0;
                } else {
                    s32 coord = (src_y_fx < 0) ? (src_y_fx + 255) : src_y_fx;
                    s16 *row = (s16 *)GBA_PTR(src_addr + (u32)((coord >> 8) * 4));
                    s32 sl = row[0];
                    s32 sr = row[1];
                    if (sl < sr) {
                        s32 cl = (sl - 120) * (s32)sx;
                        if (cl < 0) cl += 255;
                        s16 left = (s16)((cl >> 8) + 120);
                        s32 cr = (sr - 120) * (s32)sx;
                        if (cr < 0) cr += 255;
                        s16 right = (s16)((cr >> 8) + 120);
                        if (left < 0) left = 0; else if (left > 240) left = 240;
                        if (right < 0) right = 0; else if (right > 240) right = 240;
                        *bounds = (u16)((left << 8) | right);
                    } else {
                        *bounds = 0;
                    }
                }
                bounds += 4;
            }
        }
        bounds -= 0x27F;
    }
}

void BuildRotatingSplitScanlineWindows(void) asm("func_08095B84");
void BuildRotatingSplitScanlineWindows(void) {
    u8 write_bank = (u8)(1u ^ *(volatile u8 *)GBA_PTR(0x03005F12u));
    u32 base = 0x02000000u + (u32)write_bank * 0x500u;
    for (u32 i = 0; i < 160; i++) {
        *(u32 *)GBA_PTR(base + i * 8u) = (i <= 0x4Fu) ? 0x78F00000u : 0x00780000u;
    }
    u8 angle = *(volatile u8 *)GBA_PTR(0x03005EF2u);
    s32 dx_fx = -(s32)Cos256(angle) * 0xA0;
    if (dx_fx < 0) dx_fx += 0xFF;
    s32 dx = dx_fx >> 8;
    s32 dy_fx = -(s32)Sin256(angle) * 0xA0;
    if (dy_fx < 0) dy_fx += 0xFF;
    s32 dy = dy_fx >> 8;

    int x_dec = (dx < 0); if (x_dec) dx = -dx;
    int y_dec = (dy < 0); if (y_dec) dy = -dy;
    s32 lx = 0, ly = 0;

    if (dx > dy) {
        s32 err = 0;
        for (s32 steps = dx + 1; steps > 0; steps--) {
            u32 row = (u32)(ly + 0x4F);
            if (row <= 0x4Fu) {
                s32 c1 = lx + 0x77; if (c1 < 0) c1 = 0; else if (c1 > 0xEF) c1 = 0xEF;
                *(u16 *)GBA_PTR(base + row * 8u) = (u16)(c1 + 1);
                s32 c2 = 0x78 - lx; if (c2 < 0) c2 = 0; else if (c2 > 0xEF) c2 = 0xEF;
                u32 opp = (u32)(0x50 - ly);
                if (opp < 160) *(u16 *)GBA_PTR(base + opp * 8u) = (u16)((c2 << 8) | 0xF0);
            }
            u32 col = (u32)(lx + 0x4F);
            if (col <= 0x4Fu) {
                s32 c3 = 0x77 - ly; if (c3 < 0) c3 = 0; else if (c3 > 0xEF) c3 = 0xEF;
                *(u16 *)GBA_PTR(base + col * 8u + 2u) = (u16)((c3 + 1) | 0x7800);
                s32 c4 = ly + 0x78; if (c4 < 0) c4 = 0; else if (c4 > 0xEF) c4 = 0xEF;
                u32 opp = (u32)(0x50 - lx);
                if (opp < 160) *(u16 *)GBA_PTR(base + opp * 8u + 2u) = (u16)((c4 << 8) | 0x78);
            }
            lx += x_dec ? -1 : 1;
            err += dy;
            if (err >= dx) { ly += y_dec ? -1 : 1; err -= dx; }
        }
    } else if (dy >= 0) {
        s32 err = 0;
        for (s32 steps = dy + 1; steps > 0; steps--) {
            u32 row = (u32)(ly + 0x4F);
            if (row <= 0x4Fu) {
                s32 c1 = lx + 0x77; if (c1 < 0) c1 = 0; else if (c1 > 0xEF) c1 = 0xEF;
                *(u16 *)GBA_PTR(base + row * 8u) = (u16)(c1 + 1);
                s32 c2 = 0x78 - lx; if (c2 < 0) c2 = 0; else if (c2 > 0xEF) c2 = 0xEF;
                u32 opp = (u32)(0x50 - ly);
                if (opp < 160) *(u16 *)GBA_PTR(base + opp * 8u) = (u16)((c2 << 8) | 0xF0);
            }
            u32 col = (u32)(lx + 0x4F);
            if (col <= 0x4Fu) {
                s32 c3 = 0x77 - ly; if (c3 < 0) c3 = 0; else if (c3 > 0xEF) c3 = 0xEF;
                *(u16 *)GBA_PTR(base + col * 8u + 2u) = (u16)((c3 + 1) | 0x7800);
                s32 c4 = ly + 0x78; if (c4 < 0) c4 = 0; else if (c4 > 0xEF) c4 = 0xEF;
                u32 opp = (u32)(0x50 - lx);
                if (opp < 160) *(u16 *)GBA_PTR(base + opp * 8u + 2u) = (u16)((c4 << 8) | 0x78);
            }
            ly += y_dec ? -1 : 1;
            err += dx;
            if (err >= dy) { lx += x_dec ? -1 : 1; err -= dy; }
        }
    }
}

void BuildPolygonScanlineWindows(void) asm("func_08095864");
void BuildPolygonScanlineWindows(void) {
    u8 write_bank = (u8)(1u ^ *(volatile u8 *)GBA_PTR(0x03005F12u));
    u32 out_base = 0x02000000u + (u32)write_bank * 0x500u;
    for (u32 i = 0; i < 160; i++) {
        *(u32 *)GBA_PTR(out_base + i * 8u) = 0xFFFFFFFFu;
    }
    u32 stream_addr = *(volatile u32 *)GBA_PTR(0x03005F0Cu);
    if (stream_addr < GBA_EWRAM_BASE) return;
    s16 *poly = (s16 *)GBA_PTR(stream_addr);
    while (poly[0] != 0) {
        s16 count = poly[0];
        u8 *scratch = (u8 *)GBA_PTR(0x02000A00u);
        for (int i = 0; i < 160; i++) {
            scratch[i * 2] = 0x00;
            scratch[i * 2 + 1] = 0xFF;
        }
        for (int vi = 0; vi < count; vi++) {
            int ni = (vi + 1 < count) ? (vi + 1) : 0;
            s32 x0 = poly[1 + vi * 2], y0 = poly[2 + vi * 2];
            s32 x1 = poly[1 + ni * 2], y1 = poly[2 + ni * 2];
            s32 dx = x1 - x0, dy = y1 - y0;
            if (dx == 0 && dy == 0) continue;
            s32 sx = (dx >= 0) ? 1 : -1; if (dx < 0) dx = -dx;
            s32 sy = (dy >= 0) ? 1 : -1; if (dy < 0) dy = -dy;
            s32 x = x0, y = y0, err = 0;
            if (dx >= dy) {
                for (s32 s = 0; s < dx; s++) {
                    if ((u32)y <= 159u) {
                        s32 cx = (x < 0) ? 0 : (x > 239 ? 239 : x);
                        if ((u8)cx < scratch[y * 2 + 1]) scratch[y * 2 + 1] = (u8)cx;
                        if ((u8)cx >= scratch[y * 2]) scratch[y * 2] = (u8)(cx + 1);
                    }
                    x += sx;
                    err += dy;
                    if (err >= dx) { y += sy; err -= dx; }
                }
            } else {
                for (s32 s = 0; s < dy; s++) {
                    if ((u32)y <= 159u) {
                        s32 cx = (x < 0) ? 0 : (x > 239 ? 239 : x);
                        if ((u8)cx < scratch[y * 2 + 1]) scratch[y * 2 + 1] = (u8)cx;
                        if ((u8)cx >= scratch[y * 2]) scratch[y * 2] = (u8)(cx + 1);
                    }
                    y += sy;
                    err += dx;
                    if (err >= dy) { x += sx; err -= dy; }
                }
            }
        }
        for (int r = 0; r < 160; r++) {
            u16 val = *(u16 *)(scratch + r * 2);
            if (val != 0xFF00u && val != 1u && val != 0xEFF0u) {
                u16 *dst = (u16 *)GBA_PTR(out_base + (u32)r * 8u);
                if (dst[0] == 0xFFFFu) dst[0] = val;
                else if (dst[1] == 0xFFFFu) dst[1] = val;
            }
        }
        poly += 1 + count * 2;
    }
}

void UpdateDisplayWindowRegisters(u8 full_update) asm("func_08096080");
void UpdateDisplayWindowRegisters(u8 full_update) {
    u8 old_state = *(volatile u8 *)GBA_PTR(0x03005EF7u);
    u32 old_mode = old_state & 7u;
    u32 old_bit = old_state & 8u;
    u8 state = *(volatile u8 *)GBA_PTR(0x03005EE8u);
    u32 mode = state & 7u;

    if (mode != 0 && mode != 1 && (state & 8u) == 0) {
        volatile u16 *dma = (volatile u16 *)GBA_PTR(0x040000B0u);
        dma[5] &= 0xC5FFu;
        dma[5] &= 0x7FFFu;
        native_dma_exec(0);
    }

    if (mode == 0) {
        if (!full_update) goto finish;
        if (old_mode != 0) {
            if (old_mode != 1 && old_bit == 8u) {
                *(volatile u16 *)GBA_PTR(0x04000208u) = 0;
                ClearHBlankCallback(0);
                *(volatile u16 *)GBA_PTR(0x04000208u) = 1;
            }
            *(volatile u8 *)GBA_PTR(0x03000074u) &= 0xFDu;
        }
        *(volatile u8 *)GBA_PTR(0x03005EF7u) = state;
        goto finish;
    }

    if (mode == 1) {
        if (!full_update) goto finish;
        if (old_mode != 1 && old_bit == 8u) {
            *(volatile u16 *)GBA_PTR(0x04000208u) = 0;
            ClearHBlankCallback(0);
            *(volatile u16 *)GBA_PTR(0x04000208u) = 1;
        }
        *(volatile u16 *)GBA_PTR(0x04000040u) = *(volatile u16 *)GBA_PTR(0x03005EFCu);
        *(volatile u16 *)GBA_PTR(0x04000044u) = *(volatile u16 *)GBA_PTR(0x03005EFEu);
        *(volatile u16 *)GBA_PTR(0x04000042u) = *(volatile u16 *)GBA_PTR(0x03005F00u);
        *(volatile u16 *)GBA_PTR(0x04000046u) = *(volatile u16 *)GBA_PTR(0x03005F02u);
        *(volatile u8 *)GBA_PTR(0x03005EF7u) = state;
        goto finish;
    }

    if (full_update) {
        if (old_mode <= 1 && (state & 8u) != 0) {
            *(volatile u16 *)GBA_PTR(0x04000208u) = 0;
            SetHBlankCallback(0, 0x03005F14);
            BiosCpuSet(0x080006A8u, 0x03005F14u, 0x04000017u);
            *(volatile u16 *)GBA_PTR(0x04000208u) = 1;
        }
        *(volatile u8 *)GBA_PTR(0x03005F12u) ^= 1u;
        *(volatile u8 *)GBA_PTR(0x03005EF7u) = state;
    }
    u8 page = *(volatile u8 *)GBA_PTR(0x03005F12u);
    if ((state & 8u) == 0) {
        volatile u32 *dma = (volatile u32 *)GBA_PTR(0x040000B0u);
        dma[0] = (u32)page * 0x500u + 0x02000008u;
        dma[1] = 0x04000040u;
        dma[2] = 0xA6600002u;
        native_dma_exec(0);
    }
    u32 *src = (u32 *)GBA_PTR(0x02000000u + (u32)page * 0x500u);
    *(volatile u32 *)GBA_PTR(0x04000040u) = src[0];
    *(volatile u32 *)GBA_PTR(0x04000044u) = src[1];

finish:
    if (state != 0 && full_update) {
        *(volatile u16 *)GBA_PTR(0x04000048u) = *(volatile u16 *)GBA_PTR(0x03005EF8u);
        u16 outside = *(volatile u16 *)GBA_PTR(0x0400004Au);
        *(volatile u16 *)GBA_PTR(0x0400004Au) =
            (u16)((outside & 0xFF00u) | (*(volatile u16 *)GBA_PTR(0x03005EFAu) & 0xFFu));
    }
}

void BuildScreenTransitionFrame(void) asm("func_08096774");
void BuildScreenTransitionFrame(void) {
    u8 flags = *(volatile u8 *)GBA_PTR(0x03005F70u);
    if (flags == 0) return;

    u8 duration = *(volatile u8 *)GBA_PTR(0x03005F71u);
    u8 progress = *(volatile u8 *)GBA_PTR(0x03005F72u);
    u8 kind = flags & 0x3Fu;

    if ((flags & 0x80u) != 0 && kind >= 1 && kind <= 16) {
        u8 mosaic;
        if (duration == 0) mosaic = 0;
        else if (kind == 1 || kind == 3 || kind == 5 || kind == 7 ||
                 kind == 9 || kind == 10 || kind == 13 || kind == 15) {
            mosaic = (u8)(0x10 - BiosDiv((s32)progress * 0x10, (s32)duration));
        } else {
            mosaic = (u8)BiosDiv((s32)progress * 0x10, (s32)duration);
        }
        if (mosaic != 0) {
            u8 m = (u8)(mosaic - 1);
            *(volatile s16 *)GBA_PTR(0x03005F78u) =
                (s16)(((u16)m << 4) | m | ((u16)m << 8) | ((u16)m << 12));
        } else {
            *(volatile s16 *)GBA_PTR(0x03005F78u) = 0;
        }
    }

    if ((flags & 0x40u) == 0) {
        if (kind == 1 || kind == 3) {
            *(volatile s16 *)GBA_PTR(0x03000052u) =
                (s16)(0x10 - (duration ? BiosDiv((s32)progress * 0x10, (s32)duration) : 0));
        } else if (kind == 2 || kind == 4) {
            *(volatile s16 *)GBA_PTR(0x03000052u) =
                (s16)(duration ? BiosDiv((s32)progress * 0x10, (s32)duration) : 0x10);
        }
    } else if (duration != 0) {
        u8 *cstate = (u8 *)GBA_PTR(0x02000F40u);
        u16 *pal = (u16 *)GBA_PTR(0x02000B40u);
        for (int i = 0; i < 512; i++, cstate += 12) {
            for (int ch = 0; ch < 3; ch++) {
                u8 inc = cstate[ch * 4 + 0];
                u8 dec = cstate[ch * 4 + 1];
                u8 frac = (u8)(cstate[ch * 4 + 2] + inc);
                u8 val = cstate[ch * 4 + 3];
                while (frac >= duration) {
                    val = dec ? (u8)(val - 1) : (u8)(val + 1);
                    frac = (u8)(frac - duration);
                }
                cstate[ch * 4 + 2] = frac;
                cstate[ch * 4 + 3] = val;
            }
            pal[i] = (u16)((cstate[3] & 0x1Fu) | ((cstate[7] & 0x1Fu) << 5) | ((cstate[11] & 0x1Fu) << 10));
        }
    }

    if (kind < 5 || kind > 18) return;
    switch (kind) {
    case 5: case 6:
        *(volatile s8 *)GBA_PTR(0x03005EF2u) = (s8)(progress * 2);
        if (progress == duration) {
            if (kind == 6) {
                *(volatile s16 *)GBA_PTR(0x03000052u) = 0x10;
                *(volatile s16 *)GBA_PTR(0x0300004Eu) = 0xFF;
            }
            DisableDisplayWindows();
        }
        break;
    case 7: case 8: {
        u16 sq = (u16)((u32)progress * (u32)progress);
        u16 *hs = (u16 *)GBA_PTR(0x03005EEAu);
        u16 *vs = (u16 *)GBA_PTR(0x03005EEEu);
        hs[0] = hs[1] = vs[0] = vs[1] = sq;
        if (progress == duration) {
            if (kind == 8) {
                *(volatile s16 *)GBA_PTR(0x03000052u) = 0x10;
                *(volatile s16 *)GBA_PTR(0x0300004Eu) = 0xFF;
            }
            DisableDisplayWindows();
        }
        break;
    }
    case 9: case 10: case 11: case 12:
        *(volatile s16 *)GBA_PTR(0x03005EF4u) =
            duration ? (s16)DivideSigned32((s32)progress * 0x140, (s32)duration) : 0;
        if (progress == duration) {
            if (kind >= 11) {
                *(volatile s16 *)GBA_PTR(0x03000052u) = 0x10;
                *(volatile s16 *)GBA_PTR(0x0300004Eu) = 0xFF;
            }
            DisableDisplayWindows();
        }
        break;
    case 13: {
        s32 comp = 0x20 - (s32)progress;
        s32 fx = ((*(volatile s16 *)GBA_PTR(0x03005F74u) - 0x78) * comp);
        if (fx < 0) fx += 0x1F;
        s32 fy = ((*(volatile s16 *)GBA_PTR(0x03005F76u) - 0x50) * comp);
        if (fy < 0) fy += 0x1F;
        s32 sz = ((s32)progress * 15) << 3;
        BuildRotatedWindowSquare((s16)((fx >> 5) + 0x78), (s16)((fy >> 5) + 0x50), sz >> 5);
        if (progress == duration) DisableDisplayWindows();
        break;
    }
    case 14: {
        s32 fx = ((*(volatile s16 *)GBA_PTR(0x03005F74u) - 0x78) * (s32)progress);
        if (fx < 0) fx += 0x1F;
        s32 fy = ((*(volatile s16 *)GBA_PTR(0x03005F76u) - 0x50) * (s32)progress);
        if (fy < 0) fy += 0x1F;
        s32 sz = ((0x20 - (s32)progress) * 15) << 3;
        BuildRotatedWindowSquare((s16)((fx >> 5) + 0x78), (s16)((fy >> 5) + 0x50), sz >> 5);
        if (progress == duration) {
            *(volatile s16 *)GBA_PTR(0x03000052u) = 0x10;
            *(volatile s16 *)GBA_PTR(0x0300004Eu) = 0xFF;
            DisableDisplayWindows();
        }
        break;
    }
    case 15: case 16:
        *(volatile s8 *)GBA_PTR(0x03005EF6u) = (s8)(progress * 4);
        if (progress == duration) {
            if (kind == 16) {
                *(volatile s16 *)GBA_PTR(0x03000052u) = 0x10;
                *(volatile s16 *)GBA_PTR(0x0300004Eu) = 0xFF;
            }
            DisableDisplayWindows();
        }
        break;
    case 17: {
        u8 bank = (u8)(1u ^ *(volatile u8 *)GBA_PTR(0x03005F7Au));
        s8 *mask = (s8 *)GBA_PTR(0x02002740u + (u32)bank * 0xA0u);
        for (u32 g = 0; g <= 0x13u; g++) {
            for (u32 s = 0; s <= 7u; s++, mask++) {
                if (progress < g) *mask = 0;
                else if (progress >= g + 8u) *mask = 1;
                else *mask = ((progress - g) % 8u > s) ? 1 : 0;
            }
        }
        if (progress == duration) {
            *(volatile s8 *)GBA_PTR(0x03005F7Bu) = 2;
        }
        break;
    }
    case 18: {
        if (progress == duration) {
            *(volatile s16 *)GBA_PTR(0x03000052u) = 0x10;
            *(volatile s16 *)GBA_PTR(0x0300004Eu) = 0xFF;
            *(volatile s8 *)GBA_PTR(0x03005F7Bu) = 2;
            break;
        }
        u8 bank = (u8)(1u ^ *(volatile u8 *)GBA_PTR(0x03005F7Au));
        s8 *mask = (s8 *)GBA_PTR(0x02002740u + (u32)bank * 0xA0u);
        for (u32 g = 0; g <= 0x13u; g++) {
            for (u32 s = 0; s <= 7u; s++, mask++) {
                if (progress < g) *mask = 1;
                else if (progress >= g + 8u) *mask = 0;
                else *mask = ((progress - g) % 8u > s) ? 0 : 1;
            }
        }
        break;
    }
    }
}

void StopBattleScanlineWindow(void) asm("func_080D1D5C");
void StopBattleScanlineWindow(void) {
    *(volatile u16 *)GBA_PTR(0x04000208u) = 0;
    ClearHBlankCallback(1);
    u16 dispcnt = *(volatile u16 *)GBA_PTR(0x0300004Cu);
    *(volatile u16 *)GBA_PTR(0x0300004Cu) = (u16)((dispcnt & 0x7DFFu) | 0x400u);
    *(volatile u8 *)GBA_PTR(0x03000074u) &= 0xFBu;
    *(volatile u16 *)GBA_PTR(0x04000208u) = 1;
    *(volatile u8 *)GBA_PTR(0x02034863u) = 0;
}

void UpdateBattleScanlineWindowDisplay(s32 begin_frame) asm("func_080D2050");
void UpdateBattleScanlineWindowDisplay(s32 begin_frame) {
    (void)begin_frame;
}

/* --------------------------------------------------------------------------
 * 8. Window / Font UI Overrides (64-bit safe)
 * -------------------------------------------------------------------------- */
u32 FindFreeWindowTiles(u32 requested_count, u16 *output_tiles) asm("func_080979A4");
u32 FindFreeWindowTiles(u32 requested_count, u16 *output_tiles) {
    u32 req = (u8)requested_count;
    u32 found = 0;
    u32 *usage = (u32 *)GBA_PTR(0x0200DD90u);
    u32 limit = *(u32 *)GBA_PTR(0x02021658u);
    u16 *out = output_tiles;

    for (u32 w = 0; w <= 31u; w++) {
        u32 bits = usage[w];
        for (u32 b = 0; b <= 31u; b++) {
            if ((bits & 1u) == 0) {
                u16 tile = (u16)((w << 5) + b);
                *out = tile;
                if (*out >= limit) {
                    return 0;
                }
                found++;
                if (found == req) {
                    return 1;
                }
                out++;
            }
            bits >>= 1;
        }
    }
    return 0;
}

s32 ExpandSingleByteGlyphTile(s32 character_code, s32 text_color, s16 *glyph_tile) asm("func_08097C24");
s32 ExpandSingleByteGlyphTile(s32 character_code, s32 text_color, s16 *glyph_tile) {
    u32 code = (u8)character_code;
    u32 color_variant = (u8)(ModuloUnsigned32((u8)text_color, 3u) + 1u);
    u32 ranges_addr = 0x087A0B48u;

    u32 idx = 0;
    for (; idx < 22u; idx++) {
        u8 *entry = (u8 *)GBA_PTR(ranges_addr + idx * 8u);
        u32 first = entry[0];
        u32 count = entry[1];
        if (first <= code && (s32)(first + count) > (s32)code) {
            break;
        }
    }
    if (idx >= 22u) {
        return 0;
    }

    u8 *entry = (u8 *)GBA_PTR(ranges_addr + idx * 8u);
    u32 glyphs_base = *(u32 *)(entry + 4);
    if (glyphs_base < GBA_ROM_BASE) {
        return 0;
    }
    u8 *glyph_pixels = (u8 *)GBA_PTR(glyphs_base + ((code - entry[0]) << 4));

    u32 c0 = color_variant << 2;
    u32 c1 = color_variant << 4;
    u32 c2 = color_variant << 6;
    u32 c3 = color_variant << 8;

    for (u32 i = 0; i < 16u; i++) {
        u32 val = glyph_pixels[i];
        u32 packed = (val & 0x03u) | c0;
        packed |= ((val & 0x0Cu) | c1) << 2;
        packed |= ((val & 0x30u) | c2) << 4;
        packed |= ((val & 0xC0u) | c3) << 6;
        glyph_tile[i] = (s16)(u16)packed;
    }
    return 1;
}

void InitializeWindowGraphics(s32 bg_index, s32 char_block, s32 text_tile_offset, s32 text_tile_count,
    s32 frame_tile_offset, s32 screen_block, s32 bg_palette_bank, s32 bg_control_flags,
    s32 cursor_tile_offset, s32 cursor_palette_bank) asm("func_08096FBC");

void InitializeWindowGraphics(s32 bg_index, s32 char_block, s32 text_tile_offset, s32 text_tile_count,
    s32 frame_tile_offset, s32 screen_block, s32 bg_palette_bank, s32 bg_control_flags,
    s32 cursor_tile_offset, s32 cursor_palette_bank) {
    u32 bg = (u8)bg_index;
    u32 cb = (u8)char_block;
    u32 sb = (u8)screen_block;
    u32 pal = (u8)bg_palette_bank;
    u32 ctrl = (u16)bg_control_flags;

    *(volatile u16 *)GBA_PTR(0x04000008u + bg * 2u) = (u16)(ctrl | (sb << 8) | (cb << 2));
    *(s32 *)GBA_PTR(0x02021670u) = text_tile_offset;
    *(s32 *)GBA_PTR(0x02021658u) = text_tile_count;
    *(s32 *)GBA_PTR(0x02021654u) = (s32)(0x06000000u + (cb << 14) + ((u32)text_tile_offset << 5));
    *(s32 *)GBA_PTR(0x0202165Cu) = (s32)(0x06000000u + (sb << 11));
    u32 frame_vram = 0x06000000u + (cb << 14) + ((u32)frame_tile_offset << 5);
    *(s32 *)GBA_PTR(0x02021660u) = (s32)frame_vram;
    *(s32 *)GBA_PTR(0x02021664u) = frame_tile_offset;
    *(u16 *)GBA_PTR(0x02021668u) = (u16)(pal << 12);
    *(u16 *)GBA_PTR(0x0202166Au) = (u16)cursor_tile_offset;
    *(u16 *)GBA_PTR(0x0202166Cu) = (u16)cursor_palette_bank;

    /* Pass explicit destination frame_vram (was implicit r1 in agbcc) */
    BiosLz77ToVram(0x080ED21Cu, frame_vram);
    LoadCompressedPalette(0x080ED368u, 0x05000000u + (pal << 5), 0x02002880u);
    BiosLz77ToVram(0x080ED3A4u, 0x06010000u + ((u32)(u16)cursor_tile_offset << 5));
    LoadCompressedPalette(0x080ED4D8u, 0x05000200u + ((u32)(u16)cursor_palette_bank << 5), 0x02002880u);

    for (u32 i = 0; i < 10u; i++) {
        u32 rec = 0x0200A8A0u + i * 0x4D0u;
        *(u32 *)GBA_PTR(rec) = 0;
        *(u8 *)GBA_PTR(rec + 0x13u) = (u8)i;
    }

    u16 fill_half = (u16)(frame_tile_offset | *(u16 *)GBA_PTR(0x02021668u));
    u32 zero = 0;
    BiosCpuSet((uintptr_t)&fill_half, *(u32 *)GBA_PTR(0x0202165Cu), 0x01000400u);
    BiosCpuFastSet((uintptr_t)&zero, 0x0200DD90u, 0x01000020u);
    BiosCpuFastSet((uintptr_t)&zero, 0x0200DE10u, 0x01000020u);

    s32 *scroll = (s32 *)GBA_PTR(0x03000054u);
    scroll[bg * 2] = 0;
    scroll[bg * 2 + 1] = 0;
    ResetWindowTextLists();
    *(u8 *)GBA_PTR(0x02021674u) = 0;
}

void RefreshWindowTilemaps(void) asm("func_080972D4");
void RefreshWindowTilemaps(void) {
    if (*(u8 *)GBA_PTR(0x02021674u) == 0) {
        return;
    }
    u16 attr = *(u16 *)GBA_PTR(0x02021668u);
    s32 base_tile = *(s32 *)GBA_PTR(0x02021664u);
    u32 tilemap_vram = *(u32 *)GBA_PTR(0x0202165Cu);
    s32 decorated = 0;
    s32 any = 0;

    for (s8 slot = 9; slot >= 0; slot--) {
        u32 rec = 0x0200A8A0u + (u32)slot * 0x4D0u;
        u32 flags = *(u32 *)GBA_PTR(rec);
        if ((!(flags & 1u) || (!any && !(flags & 2u))) && !(flags & 8u)) {
            continue;
        }
        u16 x = *(u16 *)GBA_PTR(rec + 4u);
        u16 y = *(u16 *)GBA_PTR(rec + 6u);
        u16 w = *(u16 *)GBA_PTR(rec + 8u);
        u16 h = *(u16 *)GBA_PTR(rec + 10u);
        QueueTilemapCopy(rec + 0x1Eu, tilemap_vram + ((u32)(y * 32 + x) * 2u), w, h);

        if (flags & 8u) {
            u16 *dst = (u16 *)GBA_PTR(rec + 0x1Eu + (u32)w * (u32)h * 2u);
            u8 style = *(u8 *)GBA_PTR(rec + 0x18u);
            u32 tail = (u32)base_tile + 1u;
            if (decorated == 0) {
                if (style == 0) {
                    static const u16 t[] = {0x38E,0x38F,0x390,0x391,0x392,0x3A7,0x3A8,0x3A9,0x3AA,0x3AB};
                    for (int k = 0; k < 10; k++) *dst++ = attr | t[k];
                    tail = (u32)base_tile + 8u;
                } else if (style == 1) {
                    static const u16 t[] = {0x393,0x394,0x395,0x396,0x397,0x398,0x3AC,0x3AD,0x3AE,0x3AF,0x3B0,0x3B1,0x38D};
                    for (int k = 0; k < 13; k++) *dst++ = attr | t[k];
                } else if (style == 2) {
                    static const u16 t[] = {0x39B,0x39C,0x39D,0x39E,0x39F,0x3B4,0x3B5,0x3B6,0x3B7,0x3B8};
                    for (int k = 0; k < 10; k++) *dst++ = attr | t[k];
                    tail = (u32)base_tile + 8u;
                } else if (style == 3) {
                    static const u16 t[] = {0x3A0,0x3A1,0x3A2,0x3A3,0x3A4,0x3A5,0x3B9,0x3BA,0x3BB,0x3BC,0x3BD,0x3BE,0x38D};
                    for (int k = 0; k < 13; k++) *dst++ = attr | t[k];
                }
                decorated = 1;
            } else {
                if (style == 0) {
                    static const u16 t[] = {0x35C,0x35D,0x35E,0x35F,0x360,0x375,0x376,0x377,0x378,0x379};
                    for (int k = 0; k < 10; k++) *dst++ = attr | t[k];
                    tail = (u32)base_tile + 8u;
                } else if (style == 1) {
                    static const u16 t[] = {0x361,0x362,0x363,0x364,0x365,0x366,0x37A,0x37B,0x37C,0x37D,0x37E,0x37F,0x38D};
                    for (int k = 0; k < 13; k++) *dst++ = attr | t[k];
                } else if (style == 2) {
                    static const u16 t[] = {0x369,0x36A,0x36B,0x36C,0x36D,0x382,0x383,0x384,0x385,0x386};
                    for (int k = 0; k < 10; k++) *dst++ = attr | t[k];
                    tail = (u32)base_tile + 8u;
                } else if (style == 3) {
                    static const u16 t[] = {0x36E,0x36F,0x370,0x371,0x372,0x373,0x387,0x388,0x389,0x38A,0x38B,0x38C,0x38D};
                    for (int k = 0; k < 13; k++) *dst++ = attr | t[k];
                }
            }
            *dst++ = (u16)(attr | tail);
            *dst++ = (u16)(attr | (base_tile + 1));
            *dst++ = (u16)(attr | (base_tile + 1));
            *dst++ = (u16)(attr | (base_tile + 1));
            *dst = (u16)(attr | 0x374u);
            QueueTilemapCopy(
                rec + 0x1Eu + (u32)w * (u32)h * 2u,
                tilemap_vram + (u32)((x + *(u8 *)GBA_PTR(rec + 0x19u) + ((y - 2) << 5)) * 2),
                *(u8 *)GBA_PTR(rec + 0x1Au),
                3
            );
        }
        flags &= ~2u;
        if (flags & 4u) flags &= ~1u;
        *(u32 *)GBA_PTR(rec) = flags;
        any = 1;
    }

    for (int s = 0; s <= 0x1F; s++) {
        *(u32 *)GBA_PTR(0x0200DD90u + (u32)s * 4u) ^= *(u32 *)GBA_PTR(0x0200DE10u + (u32)s * 4u);
        *(u32 *)GBA_PTR(0x0200DE10u + (u32)s * 4u) = 0;
    }
    *(u8 *)GBA_PTR(0x02021674u) = 0;
}

/* --------------------------------------------------------------------------
 * 9. RunGameStateMachine (Milestone 1: boots Intro, yields safely otherwise)
 * -------------------------------------------------------------------------- */
void RunGameStateMachine(void) asm("func_0809A0B0");
extern void RunOptionsMenu(void);
extern void RunField(void);
extern void RunPauseMenu(void) asm("func_080B571C");
extern void RunTownMap(void) asm("func_080B5EA8");
extern void RunItemShop(void) asm("func_080B68F8");
extern void RunEquipmentShop(void) asm("func_080B7390");
extern void RunZoidsLab(void) asm("func_080BA588");
extern void RunBattle(void) asm("func_080BBA04");
extern uint32_t g_initial_mode_override;
void RunGameStateMachine(void) {
    ResetEquipmentStatBufferDepth();
    *(u8 *)GBA_PTR(0x02030665u) = 0;
    *(u8 *)GBA_PTR(0x03000075u) = 1;
    if (g_initial_mode_override != 0xFFFFFFFEu) {
        *(volatile u32 *)GBA_PTR(0x02021690u) = g_initial_mode_override;
        g_initial_mode_override = 0xFFFFFFFEu;
    }

    u32 last_unhandled_mode = 0xFFFFFFFFu;
    for (;;) {
        u32 mode = *(volatile u32 *)GBA_PTR(0x02021690u);
        if (mode == 0u) {
            RunIntro();
        } else if (mode == 1u) {
            RunTitleMenu();
        } else if (mode == 2u) {
            RunOptionsMenu();
        } else if (mode == 3u) {
            RunField();
        } else if (mode == 4u) {
            RunPauseMenu();
        } else if (mode == 5u) {
            RunItemShop();
        } else if (mode == 6u || mode == 7u) {
            RunEquipmentShop();
        } else if (mode == 8u) {
            RunZoidsLab();
        } else if (mode == 9u) {
            RunBattle();
        } else if (mode == 12u) {
            RunTownMap();
        } else if (mode == 15u) {
            /* Zoid Database viewer (func_080E2F70) requires 3D battle scene models; return to caller safely */
            fprintf(stderr, "[RunGameStateMachine] Database mode (15) returning to caller until 3D models are linked.\n");
            *(volatile u32 *)GBA_PTR(0x02021690u) = (*(volatile u8 *)GBA_PTR(0x02032E5Cu) == 1u) ? 4u : 2u;
        } else if (mode == 17u) {
            RunLoadGame();
        } else if (mode == 0xFFFFFFFFu) {
            YieldTaskForUpdates(1);
        } else {
            if (mode != last_unhandled_mode) {
                fprintf(stderr, "[RunGameStateMachine] Mode %u reached (not yet linked); idling.\n", mode);
                last_unhandled_mode = mode;
            }
            YieldTaskForUpdates(1);
        }
    }
}

/*
 * Link cable (permanent): the host has no serial port, so a link session never
 * starts. Sends and receives report "not complete" -> never a finished transfer.
 */
void StopLinkConnection(void) asm("func_0809AEA0");
void BeginLinkSend(void *data, int size, int unused) asm("func_0809AEC0");
unsigned char PollLinkSend(void) asm("func_0809AEF4");
void BeginLinkReceive(int a, int b, int c) asm("func_0809B00C");
unsigned char PollLinkReceive(void) asm("func_0809B040");

void StopLinkConnection(void) {}
void BeginLinkSend(void *data, int size, int unused) { (void)data; (void)size; (void)unused; }
unsigned char PollLinkSend(void) { return 0; }
void BeginLinkReceive(int a, int b, int c) { (void)a; (void)b; (void)c; }
unsigned char PollLinkReceive(void) { return 0; }
