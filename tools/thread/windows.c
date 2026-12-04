/* Windows Host.thread extra: SRWLOCK + CreateThread/WaitForSingleObject (KERNEL32.dll only). */
#include "request.h"

typedef struct {
    Word fn_ptr;
    Word word0;
    Word word1;
    Signed result;
    Signed handle;
} ThreadBlock;

__attribute__((ms_abi)) void AcquireSRWLockExclusive(void *);
__attribute__((ms_abi)) void ReleaseSRWLockExclusive(void *);
__attribute__((ms_abi)) unsigned char TryAcquireSRWLockExclusive(void *);
__attribute__((ms_abi)) Signed CreateThread(void *, Word, void *, void *, Word32, Word32 *);
__attribute__((ms_abi)) Word32 WaitForSingleObject(Signed, Word32);
__attribute__((ms_abi)) int CloseHandle(Signed);
__attribute__((ms_abi)) Signed GetProcessHeap(void);
__attribute__((ms_abi)) void *HeapAlloc(Signed, Word32, Word);
__attribute__((ms_abi)) int HeapFree(Signed, Word32, void *);

__attribute__((ms_abi)) static Word32 trampoline(void *arg) {
    ThreadBlock *tb = (ThreadBlock *)arg;
    Word fn = tb->fn_ptr;
    Word w0 = tb->word0;
    Word w1 = tb->word1;
    Signed out = 0;
    __asm__ volatile(
        "mov %%rsp, %%rbx\n"
        "and $-16, %%rsp\n"
        "xor %%r15d, %%r15d\n"
        "pushq %[w0]\n"
        "pushq %[w1]\n"
        "call *%[fn]\n"
        "mov %%rbx, %%rsp\n"
        : "=a"(out)
        : [fn] "r"(fn), [w0] "r"(w0), [w1] "r"(w1)
        : "rbx", "rcx", "rdx", "rsi", "rdi", "r8", "r9", "r10", "r11", "r15", "memory", "cc"
    );
    tb->result = out;
    return 0;
}

__attribute__((ms_abi)) Signed entry(Word a, Word b, Word c) {
    if (a >= 4096) {
        Signed heap = GetProcessHeap();
        ThreadBlock *tb = (ThreadBlock *)HeapAlloc(heap, 8, sizeof(ThreadBlock));
        if (!tb) return SPACE;
        tb->fn_ptr = a;
        tb->word0 = b;
        tb->word1 = c;
        tb->result = 0;
        Signed handle = CreateThread(0, 0, (void *)trampoline, tb, 0, 0);
        if (!handle) {
            HeapFree(heap, 0, tb);
            return BAD;
        }
        tb->handle = handle;
        return (Signed)tb;
    }
    if (a == OP_LOCK) {
        if (!b || c < 8) return BAD;
        AcquireSRWLockExclusive((void *)b);
        return 0;
    }
    if (a == OP_UNLOCK) {
        if (!b || c < 8) return BAD;
        ReleaseSRWLockExclusive((void *)b);
        return 0;
    }
    if (a == OP_TRYLOCK) {
        if (!b || c < 8) return BAD;
        return TryAcquireSRWLockExclusive((void *)b) ? 1 : 0;
    }
    if (a == OP_JOIN) {
        if (!b || c < 16) return BAD;
        Word *buf = (Word *)b;
        ThreadBlock *tb = (ThreadBlock *)buf[0];
        if (!tb) return BAD;
        WaitForSingleObject(tb->handle, 0xFFFFFFFFu);
        CloseHandle(tb->handle);
        buf[1] = (Word)tb->result;
        HeapFree(GetProcessHeap(), 0, tb);
        return 0;
    }
    if (a == OP_JOIN_DROP) {
        ThreadBlock *tb = (ThreadBlock *)b;
        if (!tb) return 0;
        WaitForSingleObject(tb->handle, 0xFFFFFFFFu);
        CloseHandle(tb->handle);
        HeapFree(GetProcessHeap(), 0, tb);
        return 0;
    }
    return BAD;
}
