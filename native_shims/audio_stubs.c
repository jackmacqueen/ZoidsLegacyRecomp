#include "gba_hardware.h"
#include <stdint.h>

typedef uint8_t u8;
typedef uint16_t u16;
typedef uint32_t u32;
typedef int32_t s32;

/* Audio VSync state byte at 0x03003170 */
#define AUDIO_VSYNC_DISABLED          0
#define AUDIO_VSYNC_ENABLED           1
#define AUDIO_VSYNC_DISABLE_REQUESTED 2
#define AUDIO_VSYNC_ENABLE_REQUESTED  3

void InitializeSoundEngine(void) asm("func_080EB6D0");
void InitializeSoundEngine(void) {}

void ConfigureSoundMode(int mode) asm("func_080EBC40");
void ConfigureSoundMode(int mode) { (void)mode; }

void InitializeAudio(void) asm("func_08092E2C");
void InitializeAudio(void) {
    *(volatile s32 *)(uintptr_t)0x03003170u = AUDIO_VSYNC_ENABLED;
    InitializeSoundEngine();
    ConfigureSoundMode(0);
}

void InitializeSongTracks(void) asm("func_08092E4C");
void InitializeSongTracks(void) {}

void PlayOrContinueSong(s32 song_id) asm("func_08092E74");
void PlayOrContinueSong(s32 song_id) { (void)song_id; }

/* Test hook: what was last asked to play, and how often. */
static s32 g_last_song;
static u32 g_song_count;
void native_test_reset_song_log(void) { g_last_song = 0; g_song_count = 0; }
s32 native_test_last_song(void) { return g_last_song; }
u32 native_test_song_count(void) { return g_song_count; }

void PlaySong(s32 song_id) asm("func_08092E84");
void PlaySong(s32 song_id) { g_last_song = song_id; g_song_count++; }

void StartMusicPlayerPlayback(s32 player_idx, s32 song_id) asm("func_08092E94");
void StartMusicPlayerPlayback(s32 player_idx, s32 song_id) { (void)player_idx; (void)song_id; }

void StopSong(s32 song_id) asm("func_08092EA0");
void StopSong(s32 song_id) { (void)song_id; }

s32 IsSongPlayerStopped(s32 song_id) asm("func_08092EB0");
s32 IsSongPlayerStopped(s32 song_id) { (void)song_id; return 1; }

s32 IsMusicPlayerStopped(s32 idx) asm("func_08092ECC");
s32 IsMusicPlayerStopped(s32 idx) { (void)idx; return 1; }

void SetSongVolume(s32 vol) asm("func_08092EE8");
void SetSongVolume(s32 vol) { (void)vol; }

void FadeOutSong(s32 speed) asm("func_08092F0C");
void FadeOutSong(s32 speed) { (void)speed; }

void PlaySongAndWait(s32 song_id) asm("func_08092F30");
void PlaySongAndWait(s32 song_id) { (void)song_id; }

void UpdateSoundMixer(void) asm("func_080EB748");
void UpdateSoundMixer(void) {}

void DisableSoundVSync(void) asm("func_080EBD2C");
void DisableSoundVSync(void) {}

void EnableSoundVSync(void) asm("func_080EBD90");
void EnableSoundVSync(void) {}

void func_080EB084(void) {}

void UpdateAudioAndVSyncState(void) asm("func_08092FA0");
void UpdateAudioAndVSyncState(void) {
    volatile u8 *vsync_state = (volatile u8 *)GBA_PTR(0x03003170u);
    u8 current = *vsync_state;
    if (current == AUDIO_VSYNC_DISABLE_REQUESTED) {
        DisableSoundVSync();
        *vsync_state = AUDIO_VSYNC_DISABLED;
    } else if (current == AUDIO_VSYNC_ENABLE_REQUESTED) {
        EnableSoundVSync();
        *vsync_state = AUDIO_VSYNC_ENABLED;
    }
}

u8 *RequestAudioVSyncState(u8 enabled) asm("func_08092FD0");
u8 *RequestAudioVSyncState(u8 enabled) {
    volatile u8 *vsync_state = (volatile u8 *)GBA_PTR(0x03003170u);
    if (enabled == 0 && *vsync_state == AUDIO_VSYNC_ENABLED) {
        *vsync_state = AUDIO_VSYNC_DISABLE_REQUESTED;
    } else if (enabled == 1 && *vsync_state == AUDIO_VSYNC_DISABLED) {
        *vsync_state = AUDIO_VSYNC_ENABLE_REQUESTED;
    }
    return (u8 *)GBA_PTR(0x03003170u);
}

