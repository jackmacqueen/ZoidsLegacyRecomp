# ZoidsLegacyRecomp

A native 64-bit Linux port of *Zoids Legacy* (Game Boy Advance). The game's code is the C decompilation in
[`vendor/ZoidsLegacyDecomp`](https://github.com/jackmacqueen/zoidslegacydecomp) (a fork of Jumar Macato's
ZoidsLegacyDecomp), compiled for the host; a small runtime layer in `native_shims/` stands in for the GBA's
hardware, BIOS and OS, and a Rust front end draws the picture, plays the sound and reads the keyboard.

It runs the game from title to credits: field, shops, the Zoid lab, the Pulse system, story scenes, battles
and battle scenes, the database, challenge mode, saving, and the music (the m4a sound engine is real C, the
PCM mixer and the PSG channels are emulated and played through `cpal`). Link-cable modes (link battle, trade)
are not supported.

**You need your own copy of the game.** The repository contains no ROM, save file or game assets. Put the
clean USA ROM at `ZoidsLegacy.gba` in the repository root (or pass `--rom`).

## Build and run

    git clone --recurse-submodules <this repository>
    cd ZoidsLegacyRecomp
    cp /path/to/your/ZoidsLegacy.gba .
    cargo run --release

Needs a Rust toolchain, a C compiler (`cc`), and on Linux the usual window and audio libraries (Wayland or
X11, ALSA). The save goes to `ZoidsLegacy.sav` next to the ROM (`--sav` to choose another).

Keys: arrows or WASD to move, Z / J / Enter = A, X / K / Escape = B, Space = Start, Backspace = Select,
Q / E = L / R. `--headless-frames N` runs N frames without a window.

## How it is checked

    cargo test

The hand-ported C is compared against the game's own machine code from your ROM: a small Thumb/ARM
interpreter (`src/thumb.rs`, tests only) runs the original function and the port from the same memory state
and compares all of RAM, VRAM, OAM and the sounds at every frame wait, over random states. About 460 tests
(they skip silently when no ROM is present, so a missing `ZoidsLegacy.gba` makes them pass without checking).
`CLAUDE.md` and `DESHIMMING_GUIDE.md` are the working notes: what is ported, the porting rules for the 64-bit
host (pointer tables hold 32-bit GBA addresses, C89), and which shims stay for good.

## Licence and credits

The code in this repository is licensed under the **GNU Affero General Public License, version 3 only**
(see `LICENSE`), the same as the decompilation it is built from. The decompilation is by Jumar Macato (see
`vendor/ZoidsLegacyDecomp/NOTICE`); the Spanish script is by ElAwDk.

Zoids names, artwork and game data belong to their owners and are not covered by this licence.
