/* Linux (zero-libc futex + clone) and Darwin (os_unfair_lock + pthread) Host.thread extra. */
#include "request.h"

typedef struct {
    Word fn_ptr;
    Word word0;
    Word word1;
    Signed result;
    Word stack_base;
    Word stack_size;
    Word32 tid;
    Word32 pad;
} ThreadBlock;

#ifdef __APPLE__

extern void os_unfair_lock_lock(Word32 *);
extern void os_unfair_lock_unlock(Word32 *);
extern int os_unfair_lock_trylock(Word32 *);
extern int pthread_create(void **, const void *, void *(*)(void *), void *);
extern int pthread_join(void *, void **);
extern void *malloc(unsigned long);
extern void free(void *);

__asm__(
    ".p2align 2\n"
    "L_thread_trampoline:\n"
    "stp x29, x30, [sp, #-48]!\n"
    "mov x29, sp\n"
    "stp x19, x20, [sp, #16]\n"
    "str x28, [sp, #32]\n"
    "mov x19, x0\n"
    "mov x20, sp\n"
    "mov x28, #0\n"
    "ldr x16, [x19, #0]\n"
    "ldr x1, [x19, #8]\n"
    "ldr x2, [x19, #16]\n"
    "str x1, [sp, #-16]!\n"
    "str x2, [sp, #-16]!\n"
    "blr x16\n"
    "mov sp, x20\n"
    "str x0, [x19, #24]\n"
    "mov x0, #0\n"
    "ldr x28, [sp, #32]\n"
    "ldp x19, x20, [sp, #16]\n"
    "ldp x29, x30, [sp], #48\n"
    "ret\n"
);

Signed entry(Word a, Word b, Word c) {
    if (a >= 4096) {
        ThreadBlock *tb = (ThreadBlock *)malloc(sizeof(ThreadBlock));
        if (!tb) return SPACE;
        tb->fn_ptr = a;
        tb->word0 = b;
        tb->word1 = c;
        tb->result = 0;
        tb->stack_base = 0;
        tb->stack_size = 0;
        tb->tid = 0;
        tb->pad = 0;
        void *handle = 0;
        void *(*start)(void *);
        __asm__("adr %0, L_thread_trampoline" : "=r"(start));
        if (pthread_create(&handle, 0, start, tb) != 0) {
            free(tb);
            return BAD;
        }
        tb->stack_base = (Word)handle;
        return (Signed)tb;
    }
    if (a == OP_LOCK) {
        if (!b || c < 4) return BAD;
        os_unfair_lock_lock((Word32 *)b);
        return 0;
    }
    if (a == OP_UNLOCK) {
        if (!b || c < 4) return BAD;
        os_unfair_lock_unlock((Word32 *)b);
        return 0;
    }
    if (a == OP_TRYLOCK) {
        if (!b || c < 4) return BAD;
        return os_unfair_lock_trylock((Word32 *)b) ? 1 : 0;
    }
    if (a == OP_JOIN) {
        if (!b || c < 16) return BAD;
        Word *buf = (Word *)b;
        ThreadBlock *tb = (ThreadBlock *)buf[0];
        if (!tb) return BAD;
        if (pthread_join((void *)tb->stack_base, 0) != 0) return BAD;
        buf[1] = (Word)tb->result;
        free(tb);
        return 0;
    }
    if (a == OP_JOIN_DROP) {
        ThreadBlock *tb = (ThreadBlock *)b;
        if (!tb) return 0;
        pthread_join((void *)tb->stack_base, 0);
        free(tb);
        return 0;
    }
    return BAD;
}

#else

enum {
    SYS_mmap = 9,
    SYS_munmap = 11,
    SYS_clone = 56,
    SYS_exit = 60,
    SYS_futex = 202,
    FUTEX_WAIT = 0,
    FUTEX_WAIT_PRIVATE = 128,
    FUTEX_WAKE_PRIVATE = 129,
    THREAD_STACK = 2097152,
    CLONE_FLAGS = 0x00350f00
};

static inline Signed sys2(Signed nr, Signed a, Signed b) {
    __asm__ volatile("syscall" : "+a"(nr) : "D"(a), "S"(b) : "rcx", "r11", "memory");
    return nr;
}

static inline Signed sys4(Signed nr, Signed a, Signed b, Signed c, Signed d) {
    register Signed r10 __asm__("r10") = d;
    __asm__ volatile("syscall" : "+a"(nr) : "D"(a), "S"(b), "d"(c), "r"(r10) : "rcx", "r11", "memory");
    return nr;
}

static inline Signed sys6(Signed nr, Signed a, Signed b, Signed c, Signed d, Signed e, Signed f) {
    register Signed r10 __asm__("r10") = d;
    register Signed r8 __asm__("r8") = e;
    register Signed r9 __asm__("r9") = f;
    __asm__ volatile("syscall" : "+a"(nr) : "D"(a), "S"(b), "d"(c), "r"(r10), "r"(r8), "r"(r9) : "rcx", "r11", "memory");
    return nr;
}

static void lock_word(Word32 *w) {
    Word32 expected = 0;
    if (__atomic_compare_exchange_n(w, &expected, 1, 0, __ATOMIC_ACQUIRE, __ATOMIC_RELAXED)) return;
    for (;;) {
        if (expected == 2 || __atomic_compare_exchange_n(w, &expected, 2, 0, __ATOMIC_RELAXED, __ATOMIC_RELAXED)) {
            sys4(SYS_futex, (Signed)w, FUTEX_WAIT_PRIVATE, 2, 0);
        }
        expected = 0;
        if (__atomic_compare_exchange_n(w, &expected, 2, 0, __ATOMIC_ACQUIRE, __ATOMIC_RELAXED)) return;
    }
}

static void unlock_word(Word32 *w) {
    if (__atomic_exchange_n(w, 0, __ATOMIC_RELEASE) == 2) {
        sys4(SYS_futex, (Signed)w, FUTEX_WAKE_PRIVATE, 1, 0);
    }
}

static Signed spawn_thread(Word fn_ptr, Word word0, Word word1) {
    Signed base = sys6(SYS_mmap, 0, THREAD_STACK, 3, 0x22, -1, 0);
    if (base < 0 && base > -4096) return SPACE;
    ThreadBlock *tb = (ThreadBlock *)((Word)base + THREAD_STACK - 64);
    tb->fn_ptr = fn_ptr;
    tb->word0 = word0;
    tb->word1 = word1;
    tb->result = 0;
    tb->stack_base = (Word)base;
    tb->stack_size = THREAD_STACK;
    tb->tid = 1;
    tb->pad = 0;
    Word child_stack = (Word)tb;
    Signed ret;
    register Signed r10 __asm__("r10") = (Signed)&tb->tid;
    register Signed r8 __asm__("r8") = 0;
    register ThreadBlock *r12 __asm__("r12") = tb;
    __asm__ volatile(
        "syscall\n"
        "test %%rax, %%rax\n"
        "jnz 1f\n"
        "xor %%ebp, %%ebp\n"
        "xor %%r15d, %%r15d\n"
        "mov %%r12, %%rbx\n"
        "mov %%rsp, %%rbp\n"
        "pushq 8(%%rbx)\n"
        "pushq 16(%%rbx)\n"
        "call *0(%%rbx)\n"
        "mov %%rax, 24(%%rbx)\n"
        "mov %%rbp, %%rsp\n"
        "mov $60, %%eax\n"
        "xor %%edi, %%edi\n"
        "syscall\n"
        "1:\n"
        : "=a"(ret)
        : "a"((Signed)SYS_clone), "D"((Signed)CLONE_FLAGS), "S"(child_stack),
          "d"((Signed)&tb->tid), "r"(r10), "r"(r8), "r"(r12)
        : "rcx", "r11", "memory", "cc"
    );
    if (ret < 0) {
        sys2(SYS_munmap, base, THREAD_STACK);
        return BAD;
    }
    return (Signed)tb;
}

Signed entry(Word a, Word b, Word c) {
    if (a >= 4096) return spawn_thread(a, b, c);
    if (a == OP_LOCK) {
        if (!b || c < 4) return BAD;
        lock_word((Word32 *)b);
        return 0;
    }
    if (a == OP_UNLOCK) {
        if (!b || c < 4) return BAD;
        unlock_word((Word32 *)b);
        return 0;
    }
    if (a == OP_TRYLOCK) {
        if (!b || c < 4) return BAD;
        Word32 expected = 0;
        return __atomic_compare_exchange_n((Word32 *)b, &expected, 1, 0, __ATOMIC_ACQUIRE, __ATOMIC_RELAXED) ? 1 : 0;
    }
    if (a == OP_JOIN) {
        if (!b || c < 16) return BAD;
        Word *buf = (Word *)b;
        ThreadBlock *tb = (ThreadBlock *)buf[0];
        if (!tb) return BAD;
        Word32 tid;
        while ((tid = __atomic_load_n(&tb->tid, __ATOMIC_ACQUIRE)) != 0) {
            sys4(SYS_futex, (Signed)&tb->tid, FUTEX_WAIT, (Signed)tid, 0);
        }
        buf[1] = (Word)tb->result;
        Word base = tb->stack_base;
        Word size = tb->stack_size;
        sys2(SYS_munmap, (Signed)base, (Signed)size);
        return 0;
    }
    if (a == OP_JOIN_DROP) {
        ThreadBlock *tb = (ThreadBlock *)b;
        if (!tb) return 0;
        Word32 tid;
        while ((tid = __atomic_load_n(&tb->tid, __ATOMIC_ACQUIRE)) != 0) {
            sys4(SYS_futex, (Signed)&tb->tid, FUTEX_WAIT, (Signed)tid, 0);
        }
        Word base = tb->stack_base;
        Word size = tb->stack_size;
        sys2(SYS_munmap, (Signed)base, (Signed)size);
        return 0;
    }
    return BAD;
}

#endif
