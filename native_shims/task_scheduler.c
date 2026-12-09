#define _GNU_SOURCE
#include "gba_hardware.h"

#include <stdint.h>
#include <stdio.h>
#include <setjmp.h>
#include <ucontext.h>

typedef uint8_t u8;
typedef uint16_t u16;
typedef uint32_t u32;
typedef int32_t s32;

/* Must match vendor/ZoidsLegacyDecomp/src/engine/tasks.h */
enum {
    NATIVE_TASK_CONTEXT_COUNT = 12,
    NATIVE_TASK_RUNNABLE_COUNT = 11,
    NATIVE_TASK_CONTEXT_BYTES = 0x4C,
    NATIVE_TASK_STACK_BYTES = 0x380
};

struct NativeTaskContext {
    u8 one_based_index;
    u8 remaining_updates;
    u8 data02[2];
    u32 saved_sp;
    u32 resume_pc;
    u32 saved_spsr;
    u32 saved_register_words[15];
};

_Static_assert(sizeof(struct NativeTaskContext) == NATIVE_TASK_CONTEXT_BYTES,
               "NativeTaskContext size must be 0x4C bytes");

#define TASK_CONTEXTS_ADDR  0x03000A84u
#define TASK_FUNCTIONS_ADDR 0x03000E14u
#define TASK_ARGUMENTS_ADDR 0x03000E3Cu
#define CURRENT_TASK_PTR    0x03000E64u
#define CURRENT_TASK_SLOT   0x03000A80u
#define TASK_ENTRY_TABLE    0x087A0A14u

#define TASK_FIBER_STACK_BASE (NATIVE_STACK_BASE + 0x00080000u)
#define TASK_FIBER_STACK_SIZE 0x00040000u /* 256 KB per task slot */

extern ucontext_t g_host_ctx;
extern ucontext_t g_game_ctx;

extern void RunIdleTask(void) asm("func_08092D80");
extern s32 CallFunctionR1(uintptr_t, uintptr_t) asm("func_080ECD60");

extern void HandleVBlank(void) asm("func_08092410");
extern void UpdateLinkDriverPackets(void) asm("func_08092834");
extern void UpdateAudioAndVSyncState(void) asm("func_08092FA0");

struct NativeTaskFiber {
    ucontext_t ctx;
    int initialized;
};

static struct NativeTaskFiber g_task_fibers[NATIVE_TASK_CONTEXT_COUNT];
static uintptr_t g_native_task_fn[NATIVE_TASK_CONTEXT_COUNT];
static ucontext_t g_sched_ctx;
static int g_current_slot = -1;

void StartTask(u8 task_slot, uintptr_t function) asm("func_08092D8C");
void StartTaskWithArgument(s32 task_slot, uintptr_t function, s32 argument) asm("func_08092D9C");
void StopTask(u8 task_slot) asm("func_08092E0C");
void InitializeTasks(void) asm("func_08092D20");
void RunScheduledTasks(void) asm("func_080ED174");
void YieldTaskForUpdates(s32 updates) asm("func_080ED17C");
void WaitForFrameUpdates(u8 requested_frames) asm("func_0809223C");

void RunTaskEntry(s32 task_slot) asm("func_08092C68");
void RunTaskEntry(s32 task_slot) {
    u8 slot = (u8)task_slot;
    if (slot >= 1 && slot < NATIVE_TASK_CONTEXT_COUNT) {
        u32 *task_functions = (u32 *)GBA_PTR(TASK_FUNCTIONS_ADDR);
        s32 *task_arguments = (s32 *)GBA_PTR(TASK_ARGUMENTS_ADDR);
        uintptr_t fn = g_native_task_fn[slot];
        if (fn == 0) {
            fn = (uintptr_t)task_functions[slot - 1];
        }
        CallFunctionR1((uintptr_t)task_arguments[slot - 1], fn);
    }
    StopTask(*(u8 *)GBA_PTR(CURRENT_TASK_SLOT));
    for (;;) {
        YieldTaskForUpdates(1);
    }
}

void RunTaskSlot1(void) asm("func_08092C9C");
void RunTaskSlot1(void) { RunTaskEntry(1); }
void RunTaskSlot2(void) asm("func_08092CA8");
void RunTaskSlot2(void) { RunTaskEntry(2); }
void RunTaskSlot3(void) asm("func_08092CB4");
void RunTaskSlot3(void) { RunTaskEntry(3); }
void RunTaskSlot4(void) asm("func_08092CC0");
void RunTaskSlot4(void) { RunTaskEntry(4); }
void RunTaskSlot5(void) asm("func_08092CCC");
void RunTaskSlot5(void) { RunTaskEntry(5); }
void RunTaskSlot6(void) asm("func_08092CD8");
void RunTaskSlot6(void) { RunTaskEntry(6); }
void RunTaskSlot7(void) asm("func_08092CE4");
void RunTaskSlot7(void) { RunTaskEntry(7); }
void RunTaskSlot8(void) asm("func_08092CF0");
void RunTaskSlot8(void) { RunTaskEntry(8); }
void RunTaskSlot9(void) asm("func_08092CFC");
void RunTaskSlot9(void) { RunTaskEntry(9); }
void RunTaskSlot10(void) asm("func_08092D08");
void RunTaskSlot10(void) { RunTaskEntry(10); }
void RunTaskSlot11(void) asm("func_08092D14");
void RunTaskSlot11(void) { RunTaskEntry(11); }

static void (*const g_slot_trampolines[NATIVE_TASK_CONTEXT_COUNT])(void) = {
    RunIdleTask,
    RunTaskSlot1,
    RunTaskSlot2,
    RunTaskSlot3,
    RunTaskSlot4,
    RunTaskSlot5,
    RunTaskSlot6,
    RunTaskSlot7,
    RunTaskSlot8,
    RunTaskSlot9,
    RunTaskSlot10,
    RunTaskSlot11,
};

void native_scheduler_init(void) {
    for (int i = 0; i < NATIVE_TASK_CONTEXT_COUNT; i++) {
        g_task_fibers[i].initialized = 0;
        g_native_task_fn[i] = 0;
    }
    g_current_slot = -1;
}

void native_vblank_yield(void) {
    if (swapcontext(&g_game_ctx, &g_host_ctx) != 0) {
        perror("[task_scheduler] swapcontext vblank");
    }
}

void InitializeTasks(void) {
    struct NativeTaskContext *contexts = (struct NativeTaskContext *)GBA_PTR(TASK_CONTEXTS_ADDR);
    for (int i = 0; i < NATIVE_TASK_CONTEXT_COUNT; i++) {
        contexts[i].one_based_index = (u8)(i + 1);
        contexts[i].remaining_updates = 1;
        contexts[i].saved_sp = 0xFFFFFFFFu;
        contexts[i].resume_pc = 0xFFFFFFFFu;
        g_task_fibers[i].initialized = 0;
        g_native_task_fn[i] = 0;
    }
    *(u32 *)GBA_PTR(CURRENT_TASK_PTR) = TASK_CONTEXTS_ADDR;
    StartTaskWithArgument(0, (uintptr_t)0x08092D81u, 0);
}

void StartTask(u8 task_slot, uintptr_t function) {
    StartTaskWithArgument(task_slot, function, 0);
}

void StartTaskWithArgument(s32 task_slot, uintptr_t function, s32 argument) {
    u8 slot = (u8)task_slot;
    if (slot >= NATIVE_TASK_CONTEXT_COUNT) {
        return;
    }
    if (!native_validate_callback(function, "StartTaskWithArgument")) {
        return;
    }

    struct NativeTaskContext *contexts = (struct NativeTaskContext *)GBA_PTR(TASK_CONTEXTS_ADDR);
    u32 *task_functions = (u32 *)GBA_PTR(TASK_FUNCTIONS_ADDR);
    u32 *task_arguments = (u32 *)GBA_PTR(TASK_ARGUMENTS_ADDR);

    g_native_task_fn[slot] = function;
    if (slot != 0) {
        contexts[slot].saved_sp = (u32)slot * NATIVE_TASK_STACK_BYTES + 0x03000E68u;
        task_functions[slot - 1] = (u32)function;
        task_arguments[slot - 1] = (u32)argument;
    }

    u32 *entry_points = (u32 *)GBA_PTR(TASK_ENTRY_TABLE);
    u32 entry_addr = entry_points[slot];
    if (entry_addr == 0 || entry_addr == 0xFFFFFFFFu) {
        entry_addr = (slot == 0) ? 0x08092D81u : (0x08092C9Du + (u32)(slot - 1) * 12u);
    }

    contexts[slot].resume_pc = entry_addr;
    contexts[slot].remaining_updates = 1;
    g_task_fibers[slot].initialized = 0;
}

void StopTask(u8 task_slot) {
    if (task_slot >= NATIVE_TASK_CONTEXT_COUNT) {
        return;
    }
    struct NativeTaskContext *contexts = (struct NativeTaskContext *)GBA_PTR(TASK_CONTEXTS_ADDR);
    contexts[task_slot].saved_sp = 0xFFFFFFFFu;
    contexts[task_slot].resume_pc = 0xFFFFFFFFu;
    g_task_fibers[task_slot].initialized = 0;
    g_native_task_fn[task_slot] = 0;
}

static void task_fiber_trampoline(int slot) {
    struct NativeTaskContext *contexts = (struct NativeTaskContext *)GBA_PTR(TASK_CONTEXTS_ADDR);
    void (*fn)(void) = g_slot_trampolines[slot];
    if (contexts[slot].resume_pc != 0xFFFFFFFFu) {
        void *resolved = native_lookup_rom_func(contexts[slot].resume_pc);
        if (resolved) {
            fn = (void (*)(void))resolved;
        } else {
            native_validate_callback((uintptr_t)contexts[slot].resume_pc, "task_fiber_trampoline");
        }
    }
    fn();
    StopTask((u8)slot);
    for (;;) {
        YieldTaskForUpdates(1);
    }
}

void RunScheduledTasks(void) {
    struct NativeTaskContext *contexts = (struct NativeTaskContext *)GBA_PTR(TASK_CONTEXTS_ADDR);

    /* Slot 11 has one_based_index == 12, which terminates the GBA scheduler scan. */
    for (int slot = 0; slot < NATIVE_TASK_RUNNABLE_COUNT; slot++) {
        struct NativeTaskContext *ctx = &contexts[slot];
        if (ctx->resume_pc == 0xFFFFFFFFu) {
            continue;
        }
        ctx->remaining_updates = (u8)(ctx->remaining_updates - 1);
        if (ctx->remaining_updates != 0) {
            continue;
        }

        *(u8 *)GBA_PTR(CURRENT_TASK_SLOT) = (u8)(ctx->one_based_index - 1);
        *(u32 *)GBA_PTR(CURRENT_TASK_PTR) = TASK_CONTEXTS_ADDR + (u32)slot * NATIVE_TASK_CONTEXT_BYTES;

        if (!g_task_fibers[slot].initialized) {
            if (getcontext(&g_task_fibers[slot].ctx) != 0) {
                perror("[task_scheduler] getcontext task");
                continue;
            }
            u32 stack_addr = TASK_FIBER_STACK_BASE + (u32)slot * TASK_FIBER_STACK_SIZE;
            g_task_fibers[slot].ctx.uc_stack.ss_sp = GBA_PTR(stack_addr);
            g_task_fibers[slot].ctx.uc_stack.ss_size = TASK_FIBER_STACK_SIZE;
            g_task_fibers[slot].ctx.uc_link = &g_sched_ctx;
            makecontext(&g_task_fibers[slot].ctx, (void (*)(void))task_fiber_trampoline, 1, slot);
            g_task_fibers[slot].initialized = 1;
        }

        g_current_slot = slot;
        if (swapcontext(&g_sched_ctx, &g_task_fibers[slot].ctx) != 0) {
            perror("[task_scheduler] swapcontext task");
        }
        g_current_slot = -1;
    }
}

static void (*g_test_yield_hook)(void);

/* Lets a test play a game update whenever code outside a task waits for one. */
void native_test_set_yield_hook(void (*hook)(void)) {
    g_test_yield_hook = hook;
}

static jmp_buf g_test_loop_exit;
static u32 g_test_yields_left;

/* Runs a task loop that never returns, up to its `yields`th wait. */
void native_test_run_for_yields(void (*loop)(void), u32 yields) {
    g_test_yields_left = yields;
    if (setjmp(g_test_loop_exit) == 0) {
        loop();
    }
    g_test_yields_left = 0;
}

extern void UpdateSoundMixer(void) asm("func_080EB748");
extern void SoundVSync(void) asm("func_080EB084");

void YieldTaskForUpdates(s32 updates) {
    if (g_current_slot < 0 || g_current_slot >= NATIVE_TASK_CONTEXT_COUNT) {
        /* a wait outside a task is one frame: the sound engine runs as in a frame update */
        SoundVSync();
        UpdateSoundMixer();
        if (g_test_yield_hook) {
            g_test_yield_hook();
        }
        if (g_test_yields_left != 0 && --g_test_yields_left == 0) {
            longjmp(g_test_loop_exit, 1);
        }
        return;
    }
    struct NativeTaskContext *contexts = (struct NativeTaskContext *)GBA_PTR(TASK_CONTEXTS_ADDR);
    contexts[g_current_slot].remaining_updates = (u8)updates;
    if (swapcontext(&g_task_fibers[g_current_slot].ctx, &g_sched_ctx) != 0) {
        perror("[task_scheduler] swapcontext yield");
    }
}

void WaitForFrameUpdates(u8 requested_frames) {
    volatile u8 *update_request = (volatile u8 *)GBA_PTR(0x0300067Cu);
    volatile u8 *elapsed_vblanks_ptr = (volatile u8 *)GBA_PTR(0x0300067Du);
    u8 elapsed_vblanks = *elapsed_vblanks_ptr;
    u8 frames;

    if (requested_frames > elapsed_vblanks) {
        frames = (u8)(requested_frames - elapsed_vblanks);
    } else {
        frames = 1;
    }

    for (u8 i = 0; i < frames; i++) {
        *update_request = (i + 1 < frames) ? 2 : 1;
        HandleVBlank();
        native_dma_on_vblank();
        native_run_frame_scanlines();
        *update_request = 0;
        native_vblank_yield();
    }

    UpdateLinkDriverPackets();
    UpdateAudioAndVSyncState();
    *elapsed_vblanks_ptr = 0;
}

