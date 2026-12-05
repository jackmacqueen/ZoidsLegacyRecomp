pub const SCREEN_WIDTH: usize = 240;
pub const SCREEN_HEIGHT: usize = 160;

#[derive(Copy, Clone, Default)]
struct ObjPixel {
    color_idx: u16, // 0 = transparent, 1..255 = palette[256 + idx]
    priority: u8,
    semi_transparent: bool,
    obj_window: bool,
}

#[inline]
fn read_u16(io: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([io[offset], io[offset + 1]])
}

#[inline]
fn read_i16(io: &[u8], offset: usize) -> i16 {
    i16::from_le_bytes([io[offset], io[offset + 1]])
}

#[inline]
fn read_i28_fixed(io: &[u8], offset: usize) -> i32 {
    let raw = u32::from_le_bytes([io[offset], io[offset + 1], io[offset + 2], io[offset + 3]]);
    ((raw << 4) as i32) >> 4
}

fn sprite_dimensions(shape: u16, size: u16) -> (i32, i32) {
    match (shape, size) {
        (0, 0) => (8, 8),
        (0, 1) => (16, 16),
        (0, 2) => (32, 32),
        (0, 3) => (64, 64),
        (1, 0) => (16, 8),
        (1, 1) => (32, 8),
        (1, 2) => (32, 16),
        (1, 3) => (64, 32),
        (2, 0) => (8, 16),
        (2, 1) => (8, 32),
        (2, 2) => (16, 32),
        (2, 3) => (32, 64),
        _ => (8, 8),
    }
}

fn render_oam(dispcnt: u16, vram: &[u8], oam: &[u8], obj_buf: &mut [ObjPixel]) {
    if (dispcnt & (1 << 12)) == 0 {
        return;
    }
    let mapping_1d = (dispcnt & (1 << 6)) != 0;
    let obj_base = 0x10000usize;

    // Iterate 128 OAM entries; lower indices have higher priority when priorities tie.
    for i in 0..128usize {
        let base = i * 8;
        let attr0 = u16::from_le_bytes([oam[base], oam[base + 1]]);
        let attr1 = u16::from_le_bytes([oam[base + 2], oam[base + 3]]);
        let attr2 = u16::from_le_bytes([oam[base + 4], oam[base + 5]]);

        let obj_mode = (attr0 >> 8) & 3;
        if obj_mode == 2 {
            continue; // hidden
        }

        let gfx_mode = (attr0 >> 10) & 3;
        if gfx_mode == 3 {
            continue;
        }
        let semi_transparent = gfx_mode == 1;
        let obj_window = gfx_mode == 2;
        let is_8bpp = (attr0 & (1 << 13)) != 0;
        let shape = (attr0 >> 14) & 3;
        let size = (attr1 >> 14) & 3;
        let (w, h) = sprite_dimensions(shape, size);

        let is_affine = (obj_mode & 1) != 0;
        let double_size = obj_mode == 3;
        let box_w = if double_size { w * 2 } else { w };
        let box_h = if double_size { h * 2 } else { h };

        let mut sy = (attr0 & 0xFF) as i32;
        if sy >= 160 {
            sy -= 256;
        }
        let mut sx = (attr1 & 0x1FF) as i32;
        if sx >= 240 {
            sx -= 512;
        }

        if sy + box_h <= 0 || sy >= SCREEN_HEIGHT as i32 || sx + box_w <= 0 || sx >= SCREEN_WIDTH as i32 {
            continue;
        }

        let tile_num = (attr2 & 0x3FF) as usize;
        let priority = ((attr2 >> 10) & 3) as u8;
        let pal_bank = ((attr2 >> 12) & 0xF) as u16;

        let (pa, pb, pc, pd) = if is_affine {
            let mat = ((attr1 >> 9) & 0x1F) as usize;
            let mb = mat * 32;
            (
                i16::from_le_bytes([oam[mb + 6], oam[mb + 7]]) as i32,
                i16::from_le_bytes([oam[mb + 14], oam[mb + 15]]) as i32,
                i16::from_le_bytes([oam[mb + 22], oam[mb + 23]]) as i32,
                i16::from_le_bytes([oam[mb + 30], oam[mb + 31]]) as i32,
            )
        } else {
            (256, 0, 0, 256)
        };

        let hflip = !is_affine && (attr1 & (1 << 12)) != 0;
        let vflip = !is_affine && (attr1 & (1 << 13)) != 0;
        let tiles_per_row = w / 8;

        let half_bw = box_w / 2;
        let half_bh = box_h / 2;
        let half_w = w / 2;
        let half_h = h / 2;

        let y_start = sy.max(0);
        let y_end = (sy + box_h).min(SCREEN_HEIGHT as i32);
        let x_start = sx.max(0);
        let x_end = (sx + box_w).min(SCREEN_WIDTH as i32);

        for py in y_start..y_end {
            let dy = py - sy - half_bh;
            for px in x_start..x_end {
                let dx = px - sx - half_bw;

                let (tx, ty) = if is_affine {
                    let rx = ((pa * dx + pb * dy) >> 8) + half_w;
                    let ry = ((pc * dx + pd * dy) >> 8) + half_h;
                    if rx < 0 || rx >= w || ry < 0 || ry >= h {
                        continue;
                    }
                    (rx, ry)
                } else {
                    let lx = px - sx;
                    let ly = py - sy;
                    (
                        if hflip { w - 1 - lx } else { lx },
                        if vflip { h - 1 - ly } else { ly },
                    )
                };

                let tile_x = tx >> 3;
                let tile_y = ty >> 3;
                let in_tx = (tx & 7) as usize;
                let in_ty = (ty & 7) as usize;

                let color_idx = if is_8bpp {
                    let t_idx = if mapping_1d {
                        tile_num + (tile_y * tiles_per_row + tile_x) as usize * 2
                    } else {
                        ((tile_num & !1) + tile_y as usize * 32 + tile_x as usize * 2) & 0x3FF
                    };
                    let addr = obj_base + t_idx * 32 + in_ty * 8 + in_tx;
                    if addr >= vram.len() {
                        0
                    } else {
                        vram[addr] as u16
                    }
                } else {
                    let t_idx = if mapping_1d {
                        tile_num + (tile_y * tiles_per_row + tile_x) as usize
                    } else {
                        (tile_num + tile_y as usize * 32 + tile_x as usize) & 0x3FF
                    };
                    let addr = obj_base + t_idx * 32 + in_ty * 4 + (in_tx >> 1);
                    if addr >= vram.len() {
                        0
                    } else {
                        let byte = vram[addr];
                        let nib = if (in_tx & 1) == 0 { byte & 0xF } else { byte >> 4 };
                        if nib == 0 {
                            0
                        } else {
                            (pal_bank * 16) + nib as u16
                        }
                    }
                };

                if color_idx == 0 {
                    continue;
                }

                let dst = &mut obj_buf[py as usize * SCREEN_WIDTH + px as usize];
                if obj_window {
                    dst.obj_window = true;
                } else if dst.color_idx == 0 || priority < dst.priority {
                    dst.color_idx = color_idx;
                    dst.priority = priority;
                    dst.semi_transparent = semi_transparent;
                }
            }
        }
    }
}

#[inline]
fn sample_text_bg(bgcnt: u16, hofs: u16, vofs: u16, x: usize, y: usize, vram: &[u8]) -> u16 {
    let char_base = (((bgcnt >> 2) & 3) as usize) * 0x4000;
    let screen_base = (((bgcnt >> 8) & 0x1F) as usize) * 0x800;
    let is_8bpp = (bgcnt & (1 << 7)) != 0;
    let size = (bgcnt >> 14) & 3;

    let map_w = if (size & 1) != 0 { 512 } else { 256 };
    let map_h = if (size & 2) != 0 { 512 } else { 256 };

    let gx = (x + (hofs as usize & 0x1FF)) & (map_w - 1);
    let gy = (y + (vofs as usize & 0x1FF)) & (map_h - 1);

    let tile_x = gx >> 3;
    let tile_y = gy >> 3;
    let block_x = tile_x >> 5;
    let block_y = tile_y >> 5;
    let mut screen_block = block_x;
    if (size & 2) != 0 {
        screen_block += block_y * if (size & 1) != 0 { 2 } else { 1 };
    }

    let map_addr = screen_base + screen_block * 0x800 + ((tile_y & 31) * 32 + (tile_x & 31)) * 2;
    if map_addr + 1 >= 0x10000 {
        return 0;
    }
    let entry = u16::from_le_bytes([vram[map_addr], vram[map_addr + 1]]);
    let tile_num = (entry & 0x3FF) as usize;
    let hflip = (entry & (1 << 10)) != 0;
    let vflip = (entry & (1 << 11)) != 0;
    let pal_bank = ((entry >> 12) & 0xF) as u16;

    let in_tx = if hflip { 7 - (gx & 7) } else { gx & 7 };
    let in_ty = if vflip { 7 - (gy & 7) } else { gy & 7 };

    if is_8bpp {
        let addr = char_base + tile_num * 64 + in_ty * 8 + in_tx;
        if addr >= 0x10000 {
            0
        } else {
            vram[addr] as u16
        }
    } else {
        let addr = char_base + tile_num * 32 + in_ty * 4 + (in_tx >> 1);
        if addr >= 0x10000 {
            0
        } else {
            let b = vram[addr];
            let nib = if (in_tx & 1) == 0 { b & 0xF } else { b >> 4 };
            if nib == 0 {
                0
            } else {
                pal_bank * 16 + nib as u16
            }
        }
    }
}

#[derive(Clone, Copy)]
struct AffineRowParams {
    pa: i32,
    pc: i32,
    ref_x: i32,
    ref_y: i32,
}

#[inline]
fn affine_row_from_io(bg: usize, io: &[u8], y: usize) -> AffineRowParams {
    let base_off = if bg == 2 { 0x20 } else { 0x30 };
    let pa = read_i16(io, base_off) as i32;
    let pb = read_i16(io, base_off + 2) as i32;
    let pc = read_i16(io, base_off + 4) as i32;
    let pd = read_i16(io, base_off + 6) as i32;
    let base_x = read_i28_fixed(io, base_off + 8);
    let base_y = read_i28_fixed(io, base_off + 12);
    AffineRowParams {
        pa,
        pc,
        ref_x: base_x + pb * (y as i32),
        ref_y: base_y + pd * (y as i32),
    }
}

#[inline]
fn sample_affine_bg(bgcnt: u16, row: AffineRowParams, x: usize, vram: &[u8]) -> u16 {
    let char_base = (((bgcnt >> 2) & 3) as usize) * 0x4000;
    let screen_base = (((bgcnt >> 8) & 0x1F) as usize) * 0x800;
    let wrap = (bgcnt & (1 << 13)) != 0;
    let size_idx = ((bgcnt >> 14) & 3) as usize;
    let map_tiles = 16usize << size_idx;
    let map_px = (map_tiles * 8) as i32;

    let fx = (row.ref_x + row.pa * (x as i32)) >> 8;
    let fy = (row.ref_y + row.pc * (x as i32)) >> 8;

    let (px, py) = if wrap {
        (fx.rem_euclid(map_px) as usize, fy.rem_euclid(map_px) as usize)
    } else if fx < 0 || fy < 0 || fx >= map_px || fy >= map_px {
        return 0;
    } else {
        (fx as usize, fy as usize)
    };

    let map_addr = screen_base + (py >> 3) * map_tiles + (px >> 3);
    if map_addr >= 0x10000 {
        return 0;
    }
    let tile_num = vram[map_addr] as usize;
    let addr = char_base + tile_num * 64 + (py & 7) * 8 + (px & 7);
    if addr >= 0x10000 {
        0
    } else {
        vram[addr] as u16
    }
}

#[inline]
fn in_window_range(val: i32, bounds: u16) -> bool {
    let start = (bounds >> 8) as i32;
    let end = (bounds & 0xFF) as i32;
    if start <= end {
        val >= start && val < end
    } else {
        val >= start || val < end
    }
}

#[inline]
fn unpack_bgr555(color: u16) -> (u8, u8, u8) {
    let r = (color & 0x1F) as u8;
    let g = ((color >> 5) & 0x1F) as u8;
    let b = ((color >> 10) & 0x1F) as u8;
    (r, g, b)
}

#[inline]
fn to_u8_5bit(c: u8) -> u8 {
    (c << 3) | (c >> 2)
}

#[inline]
fn read_ewram_i16(buf: &[u8], off: usize) -> i16 {
    i16::from_le_bytes([buf[off], buf[off + 1]])
}

#[inline]
fn read_ewram_u16(buf: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([buf[off], buf[off + 1]])
}

#[inline]
fn read_ewram_i32(buf: &[u8], off: usize) -> i32 {
    i32::from_le_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]])
}

#[allow(dead_code)]
pub fn render_frame(io: &[u8], palette: &[u16], vram: &[u8], oam: &[u8], out_rgba: &mut [u8]) {
    render_frame_with_ram(io, palette, vram, oam, &[], &[], out_rgba);
}

/// Render one GBA frame with per-scanline HBlank perspective (BG2) and scanline window tables.
pub fn render_frame_with_ram(
    io: &[u8],
    palette: &[u16],
    vram: &[u8],
    oam: &[u8],
    ewram: &[u8],
    iwram: &[u8],
    out_rgba: &mut [u8],
) {
    render_frame_with_scanlines(io, palette, vram, oam, ewram, iwram, None, out_rgba);
}

/// Render one GBA frame, using per-scanline IO/backdrop snapshots when available.
pub fn render_frame_with_scanlines(
    io: &[u8],
    palette: &[u16],
    vram: &[u8],
    oam: &[u8],
    ewram: &[u8],
    iwram: &[u8],
    scanlines: Option<&[crate::ffi::ScanlineState]>,
    out_rgba: &mut [u8],
) {
    debug_assert_eq!(out_rgba.len(), SCREEN_WIDTH * SCREEN_HEIGHT * 4);
    let scanlines = scanlines.filter(|s| s.len() >= SCREEN_HEIGHT);
    let base_io = scanlines.map_or(io, |s| &s[0].io);

    let dispcnt = read_u16(base_io, 0x00);
    // Forced blank displays white
    if (dispcnt & (1 << 7)) != 0 {
        out_rgba.fill(255);
        return;
    }

    let mode = dispcnt & 7;

    // Mode 3 bitmap shortcut (240x160 15-bit direct color)
    if mode == 3 {
        for i in 0..(SCREEN_WIDTH * SCREEN_HEIGHT) {
            let c = u16::from_le_bytes([vram[i * 2], vram[i * 2 + 1]]);
            let (r, g, b) = unpack_bgr555(c);
            let p = i * 4;
            out_rgba[p] = to_u8_5bit(r);
            out_rgba[p + 1] = to_u8_5bit(g);
            out_rgba[p + 2] = to_u8_5bit(b);
            out_rgba[p + 3] = 255;
        }
        return;
    }

    let mut obj_buf = vec![ObjPixel::default(); SCREEN_WIDTH * SCREEN_HEIGHT];
    render_oam(dispcnt, vram, oam, &mut obj_buf);

    let bg_cnt = [
        read_u16(io, 0x08),
        read_u16(io, 0x0A),
        read_u16(io, 0x0C),
        read_u16(io, 0x0E),
    ];
    let bg_hofs = [
        read_u16(io, 0x10),
        read_u16(io, 0x14),
        read_u16(io, 0x18),
        read_u16(io, 0x1C),
    ];
    let bg_vofs = [
        read_u16(io, 0x12),
        read_u16(io, 0x16),
        read_u16(io, 0x1A),
        read_u16(io, 0x1E),
    ];

    let win0_en = (dispcnt & (1 << 13)) != 0;
    let win1_en = (dispcnt & (1 << 14)) != 0;
    let winobj_en = (dispcnt & (1 << 15)) != 0;
    let any_win = win0_en || win1_en || winobj_en;

    let win0h = read_u16(io, 0x40);
    let win1h = read_u16(io, 0x42);
    let win0v = read_u16(io, 0x44);
    let win1v = read_u16(io, 0x46);
    let winin = read_u16(io, 0x48);
    let winout = read_u16(io, 0x4A);

    let bldcnt = read_u16(io, 0x50);
    let bldalpha = read_u16(io, 0x52);
    let bldy = read_u16(io, 0x54);

    let _bld_mode = (bldcnt >> 6) & 3;
    let _eva = (bldalpha & 0x1F).min(16);
    let _evb = ((bldalpha >> 8) & 0x1F).min(16);
    let _evy = (bldy & 0x1F).min(16);

    let bg_avail = [
        (dispcnt & (1 << 8)) != 0 && (mode == 0 || mode == 1),
        (dispcnt & (1 << 9)) != 0 && (mode == 0 || mode == 1),
        (dispcnt & (1 << 10)) != 0 && (mode <= 2),
        (dispcnt & (1 << 11)) != 0 && (mode == 0 || mode == 2),
    ];

    let scanline_win_active = any_win
        && iwram.len() >= 0x5F13
        && (iwram[0x5EE8] & 7) >= 2
        && ewram.len() >= (((iwram[0x5F12] & 1) as usize) * 0x500 + SCREEN_HEIGHT * 8);
    let scanline_win_base = if scanline_win_active {
        ((iwram[0x5F12] & 1) as usize) * 0x500
    } else {
        0
    };

    let persp_buf_addr = if (mode == 1 || mode == 2) && iwram.len() >= 0x342E && iwram[0x342D] != 0 {
        u32::from_le_bytes([iwram[0x3428], iwram[0x3429], iwram[0x342A], iwram[0x342B]])
    } else {
        0
    };
    let persp_bank = if iwram.len() > 0x342C {
        (iwram[0x342C] & 1) as usize
    } else {
        0
    };
    let persp_base = if persp_buf_addr >= 0x0200_0000 {
        let rel = (persp_buf_addr - 0x0200_0000) as usize + persp_bank * 0xA00;
        if rel + SCREEN_HEIGHT * 16 <= ewram.len() {
            Some(rel)
        } else {
            None
        }
    } else {
        None
    };

    let backdrop_col = palette[0];

    for y in 0..SCREEN_HEIGHT {
        let row_io = scanlines.map_or(io, |s| &s[y].io);
        let row_dispcnt = if scanlines.is_some() { read_u16(row_io, 0x00) } else { dispcnt };
        let row_mode = row_dispcnt & 7;
        let row_bg_cnt = if scanlines.is_some() {
            [read_u16(row_io, 0x08), read_u16(row_io, 0x0A), read_u16(row_io, 0x0C), read_u16(row_io, 0x0E)]
        } else {
            bg_cnt
        };
        let row_bg_hofs = if scanlines.is_some() {
            [read_u16(row_io, 0x10), read_u16(row_io, 0x14), read_u16(row_io, 0x18), read_u16(row_io, 0x1C)]
        } else {
            bg_hofs
        };
        let row_bg_vofs = if scanlines.is_some() {
            [read_u16(row_io, 0x12), read_u16(row_io, 0x16), read_u16(row_io, 0x1A), read_u16(row_io, 0x1E)]
        } else {
            bg_vofs
        };
        let row_bg_avail = if scanlines.is_some() {
            [
                (row_dispcnt & (1 << 8)) != 0 && (row_mode == 0 || row_mode == 1),
                (row_dispcnt & (1 << 9)) != 0 && (row_mode == 0 || row_mode == 1),
                (row_dispcnt & (1 << 10)) != 0 && (row_mode <= 2),
                (row_dispcnt & (1 << 11)) != 0 && (row_mode == 0 || row_mode == 2),
            ]
        } else {
            bg_avail
        };
        let row_win0_en = (row_dispcnt & (1 << 13)) != 0;
        let row_win1_en = (row_dispcnt & (1 << 14)) != 0;
        let row_winobj_en = (row_dispcnt & (1 << 15)) != 0;
        let row_any_win = row_win0_en || row_win1_en || row_winobj_en;
        let row_winin = if scanlines.is_some() { read_u16(row_io, 0x48) } else { winin };
        let row_winout = if scanlines.is_some() { read_u16(row_io, 0x4A) } else { winout };
        let row_bldcnt = if scanlines.is_some() { read_u16(row_io, 0x50) } else { bldcnt };
        let row_bldalpha = if scanlines.is_some() { read_u16(row_io, 0x52) } else { bldalpha };
        let row_bldy = if scanlines.is_some() { read_u16(row_io, 0x54) } else { bldy };
        let row_bld_mode = (row_bldcnt >> 6) & 3;
        let row_eva = (row_bldalpha & 0x1F).min(16);
        let row_evb = ((row_bldalpha >> 8) & 0x1F).min(16);
        let row_evy = (row_bldy & 0x1F).min(16);
        let row_backdrop = scanlines.map_or(backdrop_col, |s| s[y].backdrop);

        let (row_win0h, row_win1h, row_win0v, row_win1v) = if let Some(sl) = scanlines {
            (
                read_u16(&sl[y].io, 0x40),
                read_u16(&sl[y].io, 0x42),
                read_u16(&sl[y].io, 0x44),
                read_u16(&sl[y].io, 0x46),
            )
        } else if scanline_win_active {
            let off = scanline_win_base + y * 8;
            (
                read_ewram_u16(ewram, off),
                read_ewram_u16(ewram, off + 2),
                read_ewram_u16(ewram, off + 4),
                read_ewram_u16(ewram, off + 6),
            )
        } else {
            (win0h, win1h, win0v, win1v)
        };
        let win0_y = row_win0_en && in_window_range(y as i32, row_win0v);
        let win1_y = row_win1_en && in_window_range(y as i32, row_win1v);

        let bg2_row = if let Some(sl) = scanlines {
            if y > 0 && sl[y].io[0x20..0x30] != sl[0].io[0x20..0x30] {
                AffineRowParams {
                    pa: read_i16(row_io, 0x20) as i32,
                    pc: read_i16(row_io, 0x24) as i32,
                    ref_x: read_i28_fixed(row_io, 0x28),
                    ref_y: read_i28_fixed(row_io, 0x2C),
                }
            } else {
                affine_row_from_io(2, row_io, y)
            }
        } else if let Some(base) = persp_base {
            let off = base + y * 16;
            AffineRowParams {
                pa: read_ewram_i16(ewram, off) as i32,
                pc: read_ewram_i16(ewram, off + 4) as i32,
                ref_x: (read_ewram_i32(ewram, off + 8) << 4) >> 4,
                ref_y: (read_ewram_i32(ewram, off + 12) << 4) >> 4,
            }
        } else {
            affine_row_from_io(2, io, y)
        };
        let bg3_row = if row_mode == 2 && row_bg_avail[3] {
            if let Some(sl) = scanlines {
                if y > 0 && sl[y].io[0x30..0x40] != sl[0].io[0x30..0x40] {
                    AffineRowParams {
                        pa: read_i16(row_io, 0x30) as i32,
                        pc: read_i16(row_io, 0x34) as i32,
                        ref_x: read_i28_fixed(row_io, 0x38),
                        ref_y: read_i28_fixed(row_io, 0x3C),
                    }
                } else {
                    affine_row_from_io(3, row_io, y)
                }
            } else {
                affine_row_from_io(3, io, y)
            }
        } else {
            AffineRowParams { pa: 0, pc: 0, ref_x: 0, ref_y: 0 }
        };

        for x in 0..SCREEN_WIDTH {
            let obj = obj_buf[y * SCREEN_WIDTH + x];

            let win_mask: u8 = if !row_any_win {
                0x3F
            } else if win0_y && in_window_range(x as i32, row_win0h) {
                (row_winin & 0x3F) as u8
            } else if win1_y && in_window_range(x as i32, row_win1h) {
                ((row_winin >> 8) & 0x3F) as u8
            } else if row_winobj_en && obj.obj_window {
                ((row_winout >> 8) & 0x3F) as u8
            } else {
                (row_winout & 0x3F) as u8
            };

            // Layer IDs: 0..3 = BG0..3, 4 = OBJ, 5 = Backdrop
            let mut top_layer = 5usize;
            let mut top_prio = 4u8;
            let mut top_color = row_backdrop;
            let mut top_semi = false;

            let mut sec_layer = 5usize;
            let mut sec_prio = 4u8;
            let mut sec_color = row_backdrop;

            // Check OBJ first so OBJ wins priority ties against BGs
            if obj.color_idx != 0 && (win_mask & (1 << 4)) != 0 {
                top_layer = 4;
                top_prio = obj.priority;
                top_color = palette[256 + (obj.color_idx as usize & 0xFF)];
                top_semi = obj.semi_transparent;
            }

            // Check BG0..BG3 in order 0..3
            for bg in 0..4usize {
                if !row_bg_avail[bg] || (win_mask & (1 << bg)) == 0 {
                    continue;
                }
                let prio = (row_bg_cnt[bg] & 3) as u8;
                // Quick skip if already strictly worse than second-best layer
                if prio > sec_prio {
                    continue;
                }
                let idx = if row_mode == 0 || (row_mode == 1 && bg < 2) {
                    sample_text_bg(row_bg_cnt[bg], row_bg_hofs[bg], row_bg_vofs[bg], x, y, vram)
                } else if bg == 2 {
                    sample_affine_bg(row_bg_cnt[2], bg2_row, x, vram)
                } else {
                    sample_affine_bg(row_bg_cnt[3], bg3_row, x, vram)
                };
                if idx == 0 {
                    continue;
                }
                let col = palette[(idx as usize) & 0xFF];
                if prio < top_prio {
                    sec_layer = top_layer;
                    sec_prio = top_prio;
                    sec_color = top_color;

                    top_layer = bg;
                    top_prio = prio;
                    top_color = col;
                    top_semi = false;
                } else if prio < sec_prio || (prio == top_prio && top_layer == 4 && sec_layer == 5) {
                    sec_layer = bg;
                    sec_prio = prio;
                    sec_color = col;
                }
            }

            let allow_fx = (win_mask & (1 << 5)) != 0;
            let (mut r, mut g, mut b) = unpack_bgr555(top_color);

            let first_hit = (row_bldcnt & (1 << top_layer)) != 0;
            let second_hit = (row_bldcnt & (1 << (8 + sec_layer))) != 0;

            if top_semi && second_hit {
                let (r2, g2, b2) = unpack_bgr555(sec_color);
                r = (((r as u16 * row_eva + r2 as u16 * row_evb) >> 4).min(31)) as u8;
                g = (((g as u16 * row_eva + g2 as u16 * row_evb) >> 4).min(31)) as u8;
                b = (((b as u16 * row_eva + b2 as u16 * row_evb) >> 4).min(31)) as u8;
            } else if allow_fx && first_hit {
                match row_bld_mode {
                    1 if second_hit => {
                        let (r2, g2, b2) = unpack_bgr555(sec_color);
                        r = (((r as u16 * row_eva + r2 as u16 * row_evb) >> 4).min(31)) as u8;
                        g = (((g as u16 * row_eva + g2 as u16 * row_evb) >> 4).min(31)) as u8;
                        b = (((b as u16 * row_eva + b2 as u16 * row_evb) >> 4).min(31)) as u8;
                    }
                    2 => {
                        r = (r as u16 + (((31 - r as u16) * row_evy) >> 4)).min(31) as u8;
                        g = (g as u16 + (((31 - g as u16) * row_evy) >> 4)).min(31) as u8;
                        b = (b as u16 + (((31 - b as u16) * row_evy) >> 4)).min(31) as u8;
                    }
                    3 => {
                        r = r.saturating_sub((((r as u16) * row_evy) >> 4) as u8);
                        g = g.saturating_sub((((g as u16) * row_evy) >> 4) as u8);
                        b = b.saturating_sub((((b as u16) * row_evy) >> 4) as u8);
                    }
                    _ => {}
                }
            }

            let out_off = (y * SCREEN_WIDTH + x) * 4;
            out_rgba[out_off] = to_u8_5bit(r);
            out_rgba[out_off + 1] = to_u8_5bit(g);
            out_rgba[out_off + 2] = to_u8_5bit(b);
            out_rgba[out_off + 3] = 255;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ppu_per_scanline_window_splits_screen() {
        let mut io = vec![0u8; 0x400];
        let mut pal = vec![0u16; 512];
        let mut vram = vec![0u8; 0x18000];
        let oam = vec![0u8; 0x400];
        let mut ewram = vec![0u8; 0x40000];
        let mut iwram = vec![0u8; 0x8000];
        let mut rgba = vec![0u8; SCREEN_WIDTH * SCREEN_HEIGHT * 4];

        // DISPCNT: Mode 0 | BG0 | WIN0
        io[0..2].copy_from_slice(&((1 << 8) | (1 << 13) as u16).to_le_bytes());
        // WININ: BG0 enabled inside WIN0; WINOUT: backdrop only
        io[0x48..0x4A].copy_from_slice(&0x0001u16.to_le_bytes());
        io[0x4A..0x4C].copy_from_slice(&0x0000u16.to_le_bytes());

        // Palette: backdrop 0 = black, BG0 color 1 = red
        pal[0] = 0x0000;
        pal[1] = 0x001F;
        // Tile 0 filled with palette index 1 (4bpp), map entries at char_base 0 / screen_base 0 default to tile 0
        vram[0..32].fill(0x11);

        // Scanline window state active (mode 4 = rotating split, bank 0)
        iwram[0x5EE8] = 4;
        iwram[0x5F12] = 0;
        for y in 0..SCREEN_HEIGHT {
            let off = y * 8;
            // Top half: WIN0 covers [0, 120); bottom half: WIN0 covers [120, 240)
            let win0h: u16 = if y < 80 { 0x0078 } else { 0x78F0 };
            ewram[off..off + 2].copy_from_slice(&win0h.to_le_bytes());
            ewram[off + 4..off + 6].copy_from_slice(&0x00A0u16.to_le_bytes());
        }

        render_frame_with_ram(&io, &pal, &vram, &oam, &ewram, &iwram, &mut rgba);

        let top_left = &rgba[(10 * SCREEN_WIDTH + 10) * 4..][..3];
        let top_right = &rgba[(10 * SCREEN_WIDTH + 200) * 4..][..3];
        let bot_left = &rgba[(120 * SCREEN_WIDTH + 10) * 4..][..3];
        let bot_right = &rgba[(120 * SCREEN_WIDTH + 200) * 4..][..3];

        assert_eq!(top_left, &[255, 0, 0]);
        assert_eq!(top_right, &[0, 0, 0]);
        assert_eq!(bot_left, &[0, 0, 0]);
        assert_eq!(bot_right, &[255, 0, 0]);
    }

    #[test]
    fn ppu_per_scanline_perspective_bg2() {
        let mut io = vec![0u8; 0x400];
        let mut pal = vec![0u16; 512];
        let mut vram = vec![0u8; 0x18000];
        let oam = vec![0u8; 0x400];
        let mut ewram = vec![0u8; 0x40000];
        let mut iwram = vec![0u8; 0x8000];
        let mut rgba = vec![0u8; SCREEN_WIDTH * SCREEN_HEIGHT * 4];

        // DISPCNT: Mode 1 | BG2
        io[0..2].copy_from_slice(&(1u16 | (1 << 10)).to_le_bytes());
        // BG2CNT: char_base 0, screen_base 1 (0x800), 128x128 affine map
        io[0x0C..0x0E].copy_from_slice(&(1u16 << 8).to_le_bytes());

        pal[1] = 0x001F; // Red (tile 1)
        pal[2] = 0x03E0; // Green (tile 2)
        vram[64..128].fill(1);
        vram[128..192].fill(2);
        vram[0x800] = 1;
        vram[0x801] = 2;

        // Perspective table at 0x0202F094, bank 0, use_hblank = 1
        iwram[0x3428..0x342C].copy_from_slice(&0x0202F094u32.to_le_bytes());
        iwram[0x342C] = 0;
        iwram[0x342D] = 1;

        let buf_rel = 0x2F094usize;
        // Scanline 0 starts at x=0 (tile 1 -> red), scanline 1 starts at x=8*256 (tile 2 -> green)
        ewram[buf_rel..buf_rel + 2].copy_from_slice(&256i16.to_le_bytes()); // pa = 1.0
        ewram[buf_rel + 8..buf_rel + 12].copy_from_slice(&0i32.to_le_bytes());
        let row1 = buf_rel + 16;
        ewram[row1..row1 + 2].copy_from_slice(&256i16.to_le_bytes());
        ewram[row1 + 8..row1 + 12].copy_from_slice(&(8i32 << 8).to_le_bytes());

        render_frame_with_ram(&io, &pal, &vram, &oam, &ewram, &iwram, &mut rgba);

        let px0 = &rgba[0..3];
        let px1 = &rgba[(SCREEN_WIDTH * 4)..][..3];
        assert_eq!(px0, &[255, 0, 0]);
        assert_eq!(px1, &[0, 255, 0]);
    }
}


