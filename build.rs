use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

/// Milestone 1 C source files from `vendor/ZoidsLegacyDecomp/src` that compile
/// cleanly to native x86_64 with minimal preprocessing. Files with ARM assembly
/// or 64-bit pointer-in-struct/array layout hazards are overridden in `native_shims/`.
const DECOMP_M1_SOURCES: &[&str] = &[
    // Engine
    "engine/complete_vblank_update.c",
    "engine/consume_serial_link_packets.c",
    "engine/cos256.c",
    "engine/handle_vblank.c",
    "engine/initialize_engine.c",
    "engine/initialize_game.c",
    "engine/initialize_serial_link_driver.c",
    "engine/prepare_serial_link_packet.c",
    "engine/read_keys.c",
    "engine/request_serial_link_transfer.c",
    "engine/run_idle_task.c",
    "engine/run_main_loop.c",
    "engine/run_task_entry.c",
    "engine/service_link_control_requests.c",
    "engine/sin256.c",
    "engine/start_serial_link_transfer.c",
    "engine/start_task.c",
    "engine/stop_serial_link_driver.c",
    "engine/update_key_repeat.c",
    "engine/update_link_driver_packets.c",
    "engine/update_serial_link_status.c",
    "engine/vblank_no_op.c",
    // Game
    "game/modes/run_intro.c",
    // Graphics (pure-C subset; ASM/64-bit-pointer files are in native_overrides.c)
    "graphics/build_checkerboard_scanline_windows.c",
    "graphics/build_scanline_window_effects.c",
    "graphics/clear_sprite_pools.c",
    "graphics/clear_transfer_queue.c",
    "graphics/configure_checkerboard_scanline_windows.c",
    "graphics/configure_chevron_scanline_window.c",
    "graphics/configure_polygon_scanline_windows.c",
    "graphics/configure_rotating_split_scanline_windows.c",
    "graphics/configure_scaled_scanline_windows.c",
    "graphics/copy_shadow_oam_to_hardware.c",
    "graphics/create_sprite.c",
    "graphics/create_sprite_from_table.c",
    "graphics/create_sprite_group.c",
    "graphics/destroy_sprite.c",
    "graphics/destroy_sprite_group.c",
    "graphics/disable_display_windows.c",
    "graphics/init_scanline_events.c",
    "graphics/initialize_screen_transitions.c",
    "graphics/is_screen_transition_complete.c",
    "graphics/load_compressed_palette.c",
    "graphics/queue_copy.c",
    "graphics/queue_tilemap_copy.c",
    "graphics/reset_scanline_events.c",
    "graphics/reset_scanline_window_buffers.c",
    "graphics/set_sprite_animation.c",
    "graphics/start_screen_transition.c",
    "graphics/update_perspective_scanline_registers.c",
    "graphics/update_scene_bg0_scanline_scroll.c",
    "graphics/update_scene_bg1_scanline_scroll.c",
    "graphics/update_screen_transition_registers.c",
    "graphics/update_sprite_groups.c",
    // Field scanline callback called by HandleVBlank
    "field/update_field_bg3_scanline_event.c",
    // Save
    "save/init_sram_access.c",
    // UI
    "ui/allocate_window_single_byte_glyph_tile.c",
    "ui/reserve_window_tile.c",
    "ui/reset_menu_key_repeat.c",
    "ui/reset_window_text_lists.c",
    // Zoids (called by RunGameStateMachine)
    "zoids/reset_equipment_stat_buffer_depth.c",
];

fn copy_dir_headers(src: &Path, dst: &Path) {
    if !src.is_dir() {
        return;
    }
    fs::create_dir_all(dst).unwrap();
    for entry in fs::read_dir(src).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        let target = dst.join(entry.file_name());
        if path.is_dir() {
            copy_dir_headers(&path, &target);
        } else if path.extension().and_then(|e| e.to_str()) == Some("h") {
            let mut content = fs::read_to_string(&path).unwrap();
            let file_name = path.file_name().unwrap().to_string_lossy();
            if file_name == "screen_effects.h" {
                content = content
                    .replace(
                        "struct WindowHorizontalBounds *scaled_sources[2];",
                        "u32 scaled_sources[2];",
                    )
                    .replace("s16 *polygon_stream;", "u32 polygon_stream;");
            } else if file_name == "window.h" {
                content = content.replace("u8 *glyphs;", "u32 glyphs;");
            }
            fs::write(&target, content).unwrap();
        }
    }
}

/// Strip `register <type> <name> asm("rX")` while preserving `<type> <name>`.
fn strip_register_asm(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    for line in src.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("register ") && line.contains(" asm(\"") {
            if let Some(asm_pos) = line.find(" asm(\"") {
                if let Some(end_paren) = line[asm_pos..].find(')') {
                    let before_reg = line.replacen("register ", "", 1);
                    let new_asm_pos = before_reg.find(" asm(\"").unwrap();
                    let new_end = new_asm_pos + end_paren + 1;
                    out.push_str(&before_reg[..new_asm_pos]);
                    out.push_str(&before_reg[new_end..]);
                    out.push('\n');
                    continue;
                }
            }
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// Extract top-level `asm(".set NAME, VALUE...");` blocks into `extra_syms`
/// and remove them from the C source so x86_64 GAS doesn't emit GOTPCREL errors.
fn extract_set_directives(src: &str, extra_syms: &mut BTreeMap<String, String>) -> String {
    let mut out = String::with_capacity(src.len());
    let mut chars = src.char_indices().peekable();
    while let Some((idx, _)) = chars.next() {
        let rest = &src[idx..];
        if (idx == 0 || src.as_bytes()[idx - 1] == b'\n')
            && rest.starts_with("asm(\".set ")
        {
            if let Some(semi) = rest.find(");") {
                let block = &rest[..semi + 2];
                for part in block.split("\\n") {
                    if let Some(set_idx) = part.find(".set ") {
                        let assign = part[set_idx + 5..]
                            .trim()
                            .trim_end_matches(|c| c == '"' || c == ')' || c == ';');
                        if let Some((sym, val)) = assign.split_once(',') {
                            extra_syms
                                .insert(sym.trim().to_string(), val.trim().to_string());
                        }
                    }
                }
                // Advance iterator past this asm(...); block
                let target_end = idx + semi + 2;
                while let Some(&(next_i, _)) = chars.peek() {
                    if next_i >= target_end {
                        break;
                    }
                    chars.next();
                }
                continue;
            }
        }
        out.push(src[idx..].chars().next().unwrap());
    }
    out
}

/// Rewrite synchronous DMA3 control register writes so `native_dma_exec(3)` runs.
fn rewrite_dma3_writes(src: &str) -> String {
    let mut out = String::with_capacity(src.len() + 128);
    for line in src.lines() {
        let trimmed = line.trim();
        let mut replaced = false;
        for var in ["dma[2] = ", "D_040000D4[2] = ", "gDma3Registers[2] = "] {
            if trimmed.starts_with(var) && trimmed.ends_with(';') {
                let rhs = &trimmed[var.len()..trimmed.len() - 1];
                let lhs = &var[..var.len() - 3];
                let indent_len = line.len() - line.trim_start().len();
                let indent = &line[..indent_len];
                out.push_str(indent);
                out.push_str(lhs);
                out.push_str(" = (");
                out.push_str(rhs);
                out.push_str("); native_dma_exec(3);\n");
                replaced = true;
                break;
            }
        }
        if !replaced {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

fn preprocess_decomp_file(
    src_path: &Path,
    dst_path: &Path,
    extra_syms: &mut BTreeMap<String, String>,
) -> String {
    let raw = fs::read_to_string(src_path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", src_path.display()));
    let s1 = strip_register_asm(&raw);
    let s2 = extract_set_directives(&s1, extra_syms);
    let s3 = rewrite_dma3_writes(&s2);

    let mut final_src = String::with_capacity(s3.len() + 64);
    final_src.push_str("void native_dma_exec(int channel);\n");
    final_src.push_str(&s3);

    fs::create_dir_all(dst_path.parent().unwrap()).unwrap();
    fs::write(dst_path, &final_src).unwrap();
    final_src
}

fn parse_symbols_ld(path: &Path) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    let txt = fs::read_to_string(path).unwrap();
    for line in txt.lines() {
        let no_comment = line.split("/*").next().unwrap().trim();
        if no_comment.is_empty() || !no_comment.contains('=') {
            continue;
        }
        let no_semi = no_comment.trim_end_matches(';').trim();
        if let Some((k, v)) = no_semi.split_once('=') {
            map.insert(k.trim().to_string(), v.trim().to_string());
        }
    }
    map
}

fn collect_hex_data_symbols(src: &str, out: &mut BTreeMap<String, String>) {
    let bytes = src.as_bytes();
    let mut i = 0;
    while i + 10 <= bytes.len() {
        if bytes[i] == b'D' && bytes[i + 1] == b'_' {
            // Check D_0[0-9A-Fa-f]{7}
            let tail = &bytes[i + 2..i + 10];
            if tail.iter().all(|b| b.is_ascii_hexdigit()) {
                let prev_ok = i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_');
                let next_ok = i + 10 == bytes.len()
                    || !(bytes[i + 10].is_ascii_alphanumeric() || bytes[i + 10] == b'_');
                if prev_ok && next_ok {
                    let sym = std::str::from_utf8(&bytes[i..i + 10]).unwrap();
                    let val = format!("0x{}", &sym[2..]);
                    out.entry(sym.to_string()).or_insert(val);
                    i += 10;
                    continue;
                }
            }
        }
        i += 1;
    }
}

/// Detect the actual ELF symbol emitted by a `.c` file for a given function name.
fn detect_defined_symbol(src: &str, func_name: &str) -> Option<String> {
    // Normalize whitespace/newlines to handle multi-line prototypes and definitions.
    let collapsed = src.replace('\n', " ");
    let pattern = format!("{func_name}(");
    let mut search_from = 0;
    let mut has_plain_def = false;
    while let Some(rel_idx) = collapsed[search_from..].find(&pattern) {
        let idx = search_from + rel_idx;
        let prev_ok = idx == 0
            || !(collapsed.as_bytes()[idx - 1].is_ascii_alphanumeric()
                || collapsed.as_bytes()[idx - 1] == b'_');
        if prev_ok {
            // Check backwards to start of statement (`;` or `{` or `}`)
            let stmt_start = collapsed[..idx]
                .rfind(|c| c == ';' || c == '{' || c == '}')
                .map(|p| p + 1)
                .unwrap_or(0);
            let prefix = collapsed[stmt_start..idx].trim();
            if !prefix.starts_with("extern ") && !prefix.contains('=') && !prefix.is_empty() {
                // Find end of this declaration/signature (`;` or `{`)
                if let Some(rel_end) = collapsed[idx..].find(|c| c == ';' || c == '{') {
                    let sig = &collapsed[idx..idx + rel_end];
                    let delim = collapsed.as_bytes()[idx + rel_end];
                    if let Some(asm_pos) = sig.find("asm(\"") {
                        if let Some(end_q) = sig[asm_pos + 5..].find('"') {
                            return Some(sig[asm_pos + 5..asm_pos + 5 + end_q].to_string());
                        }
                    }
                    if delim == b'{' {
                        has_plain_def = true;
                    }
                }
            }
        }
        search_from = idx + pattern.len();
    }
    if has_plain_def {
        Some(func_name.to_string())
    } else {
        None
    }
}

fn main() {
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let decomp_dir = manifest_dir.join("vendor/ZoidsLegacyDecomp");
    let shims_dir = manifest_dir.join("native_shims");

    println!("cargo:rerun-if-changed=native_shims");
    println!("cargo:rerun-if-changed=build.rs");

    // 1. Copy and patch headers into OUT_DIR/decomp_tools and OUT_DIR/decomp_src
    let tools_out = out_dir.join("decomp_tools");
    let src_out = out_dir.join("decomp_src");
    copy_dir_headers(&decomp_dir.join("tools"), &tools_out);
    copy_dir_headers(&decomp_dir.join("src"), &src_out);

    let mut symbols = parse_symbols_ld(&decomp_dir.join("symbols.ld"));

    // 2. Preprocess selected Milestone 1 decomp .c files
    let mut preprocessed_c_files = Vec::new();
    let mut compiled_sources_text: Vec<(String, String)> = Vec::new();

    for rel in DECOMP_M1_SOURCES {
        let src_path = decomp_dir.join("src").join(rel);
        let dst_path = src_out.join(rel);
        println!("cargo:rerun-if-changed={}", src_path.display());
        let txt = preprocess_decomp_file(&src_path, &dst_path, &mut symbols);
        collect_hex_data_symbols(&txt, &mut symbols);
        compiled_sources_text.push((format!("src/{rel}"), txt));
        preprocessed_c_files.push(dst_path);
    }

    // Also scan native_shims/*.c for defined symbols & D_0xxxxxxx references
    let shim_files = [
        "gba_hardware.h",
        "native_bridge.c",
        "bios_shims.c",
        "task_scheduler.c",
        "audio_stubs.c",
        "native_overrides.c",
    ];
    let mut shim_texts = Vec::new();
    for f in &shim_files {
        let p = shims_dir.join(f);
        println!("cargo:rerun-if-changed={}", p.display());
        if f.ends_with(".c") {
            let txt = fs::read_to_string(&p).unwrap();
            collect_hex_data_symbols(&txt, &mut symbols);
            shim_texts.push(txt);
        }
    }

    // 3. Parse source-map.csv to build function aliases (func_08X <-> func_8X <-> FuncName)
    //    and native_lookup_rom_func(u32) dispatch table.
    let source_map_txt = fs::read_to_string(decomp_dir.join("source-map.csv")).unwrap();
    let mut compiled_file_map: BTreeMap<String, String> = BTreeMap::new();
    for (rel, txt) in &compiled_sources_text {
        compiled_file_map.insert(rel.clone(), txt.clone());
    }
    let all_shims_joined = shim_texts.join("\n");

    let mut func_aliases: BTreeMap<String, String> = BTreeMap::new();
    let mut rom_table_entries: BTreeMap<u32, String> = BTreeMap::new();

    for line in source_map_txt.lines().skip(1) {
        let cols: Vec<&str> = line.split(',').collect();
        if cols.len() < 6 {
            continue;
        }
        let cur_path = cols[1].trim();
        let rom_start_str = cols[3].trim();
        let funcs_str = cols[5].trim();
        let rom_addr = u32::from_str_radix(rom_start_str.trim_start_matches("0x"), 16).ok();

        let source_txt_opt = compiled_file_map.get(cur_path).map(|s| s.as_str());
        for (idx, fn_name) in funcs_str
            .split(';')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .enumerate()
        {
            // Check if defined in native_shims or in compiled decomp file
            let defined_in_shim = detect_defined_symbol(&all_shims_joined, fn_name);
            let defined_in_decomp = source_txt_opt.and_then(|t| detect_defined_symbol(t, fn_name));
            let defined_sym = defined_in_shim.or(defined_in_decomp);

            if let Some(target_sym) = defined_sym {
                if target_sym != fn_name {
                    func_aliases.insert(fn_name.to_string(), target_sym.clone());
                }
                if idx == 0 {
                    if let Some(addr) = rom_addr {
                        let f8 = format!("func_{addr:08X}");
                        let f7 = format!("func_{addr:X}");
                        if target_sym != f8 {
                            func_aliases.insert(f8, target_sym.clone());
                        }
                        if target_sym != f7 {
                            func_aliases.insert(f7, target_sym.clone());
                        }
                        rom_table_entries.insert(addr, target_sym.clone());
                    }
                }
            }
        }
    }

    // Add well-known multi-function entry points from shims & decomp into rom_table_entries
    // and ensure 7-digit/8-digit func_ aliases exist for any defined func_08xxxxxx in shims/decomp.
    let mut all_defined_func08 = BTreeSet::new();
    for (_, txt) in &compiled_sources_text {
        collect_func08_defs(txt, &mut all_defined_func08);
    }
    collect_func08_defs(&all_shims_joined, &mut all_defined_func08);

    for f8 in &all_defined_func08 {
        if let Ok(addr) = u32::from_str_radix(f8.trim_start_matches("func_"), 16) {
            let f7 = format!("func_{addr:X}");
            if f7 != *f8 {
                func_aliases.entry(f7).or_insert_with(|| f8.clone());
            }
            rom_table_entries.entry(addr).or_insert_with(|| f8.clone());
        }
    }

    // Also add 8-digit alias for any 7-digit func_8xxxxxx defined in shims/decomp
    // (handled above since all shims & decomp use 8-digit func_08xxxxxx on definitions).
    // Check explicit multi-entry addresses used by CallFunctionR* or StartTask:
    let explicit_entries: &[(u32, &str)] = &[
        (0x08092554, "func_08092554"), // NoOp
        (0x08092558, "func_08092558"), // InitHBlankCallbacks
        (0x08092C9C, "func_08092C9C"), // RunTaskSlot1
        (0x08092CA8, "func_08092CA8"), // RunTaskSlot2
        (0x08092CB4, "func_08092CB4"), // RunTaskSlot3
        (0x08092CC0, "func_08092CC0"), // RunTaskSlot4
        (0x08092CCC, "func_08092CCC"), // RunTaskSlot5
        (0x08092CD8, "func_08092CD8"), // RunTaskSlot6
        (0x08092CE4, "func_08092CE4"), // RunTaskSlot7
        (0x08092CF0, "func_08092CF0"), // RunTaskSlot8
        (0x08092CFC, "func_08092CFC"), // RunTaskSlot9
        (0x08092D08, "func_08092D08"), // RunTaskSlot10
        (0x08092D14, "func_08092D14"), // RunTaskSlot11
        (0x08092D80, "func_08092D80"), // RunIdleTask
        (0x08092E94, "func_08092E94"), // StartMusicPlayerPlayback
        (0x08092FD0, "func_08092FD0"), // RequestAudioVSyncState
        (0x0809A0B0, "func_0809A0B0"), // RunGameStateMachine
    ];
    for (addr, sym) in explicit_entries {
        rom_table_entries.insert(*addr, (*sym).to_string());
        let f7 = format!("func_{addr:X}");
        func_aliases.entry(f7).or_insert_with(|| (*sym).to_string());
    }

    // 4. Write implicit linker script OUT_DIR/gba_symbols.ld
    let ld_path = out_dir.join("gba_symbols.ld");
    let mut ld_content = String::new();
    ld_content.push_str("/* Auto-generated GBA absolute memory symbols & function aliases */\n");
    for (sym, val) in &symbols {
        ld_content.push_str(&format!("{sym} = {val};\n"));
    }
    for (alias, target) in &func_aliases {
        if !symbols.contains_key(alias) {
            ld_content.push_str(&format!("{alias} = {target};\n"));
        }
    }
    fs::write(&ld_path, ld_content).unwrap();

    // 5. Write OUT_DIR/rom_func_table.c
    let rom_table_path = out_dir.join("rom_func_table.c");
    let mut table_src = String::new();
    table_src.push_str("#include <stdint.h>\n#include <stddef.h>\n\n");
    let mut declared = BTreeSet::new();
    for sym in rom_table_entries.values() {
        if declared.insert(sym.clone()) {
            table_src.push_str(&format!("extern void {sym}(void);\n"));
        }
    }
    table_src.push_str("\nvoid *native_lookup_rom_func(uint32_t rom_addr) {\n");
    table_src.push_str("    uint32_t addr = rom_addr & ~1u;\n");
    table_src.push_str("    switch (addr) {\n");
    for (addr, sym) in &rom_table_entries {
        table_src.push_str(&format!("    case 0x{addr:08X}u: return (void *){sym};\n"));
    }
    table_src.push_str("    default: return NULL;\n");
    table_src.push_str("    }\n}\n");
    fs::write(&rom_table_path, table_src).unwrap();

    // 6. Compile native shims + generated ROM table
    let mut shims_build = cc::Build::new();
    shims_build
        .include(&shims_dir)
        .file(shims_dir.join("native_bridge.c"))
        .file(shims_dir.join("bios_shims.c"))
        .file(shims_dir.join("task_scheduler.c"))
        .file(shims_dir.join("audio_stubs.c"))
        .file(shims_dir.join("native_overrides.c"))
        .file(&rom_table_path)
        .flag("-std=gnu11")
        .flag("-O2")
        .flag("-fPIC")
        .flag("-Wall")
        .flag("-Wextra")
        .compile("zoids_shims");

    // 7. Compile preprocessed decomp C files with K&R/C89 flags
    let mut decomp_build = cc::Build::new();
    decomp_build
        .include(&tools_out)
        .include(&src_out)
        .flag("-std=gnu89")
        .flag("-fpermissive")
        .flag("-O2")
        .flag("-fPIC")
        .flag("-w");
    for file in &preprocessed_c_files {
        decomp_build.file(file);
    }
    decomp_build.compile("zoids_decomp");

    println!("cargo:rustc-link-lib=m");
    println!("cargo:rustc-link-arg=-Wl,{}", ld_path.display());
}

fn collect_func08_defs(src: &str, out: &mut BTreeSet<String>) {
    for line in src.lines() {
        let t = line.trim();
        if t.starts_with("extern ") || t.ends_with(';') {
            continue;
        }
        if let Some(pos) = t.find("asm(\"func_08") {
            if let Some(end) = t[pos + 5..].find('"') {
                out.insert(t[pos + 5..pos + 5 + end].to_string());
            }
        }
    }
}
