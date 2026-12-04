/* Windows Host.net extra: IOCP zero-byte readiness, deadline heap, wait slots. */
#include "request.h"

#define WSA_IO_PENDING 997
#define WSAEWOULDBLOCK 10035
#define WSAEINPROGRESS 10036
#define INVALID ((Signed)-1)
enum { WIN_SLOTS = 32, SLOT = 64, BUFS = 2592 };

__attribute__((ms_abi)) Signed CreateIoCompletionPort(Signed, Signed, Word, Signed);
__attribute__((ms_abi)) Signed GetQueuedCompletionStatus(Signed, Word *, Word *, Word *, Word);
__attribute__((ms_abi)) Signed WSASocketW(Signed, Signed, Signed, Signed, Signed, Signed);
__attribute__((ms_abi)) Signed bind(Signed, Byte *, Signed);
__attribute__((ms_abi)) Signed listen(Signed, Signed);
__attribute__((ms_abi)) Signed accept(Signed, Byte *, int *);
__attribute__((ms_abi)) Signed connect(Signed, Byte *, Signed);
__attribute__((ms_abi)) Signed closesocket(Signed);
__attribute__((ms_abi)) Signed recv(Signed, Byte *, Signed, Signed);
__attribute__((ms_abi)) Signed send(Signed, Byte *, Signed, Signed);
__attribute__((ms_abi)) Signed ioctlsocket(Signed, Signed, Word *);
__attribute__((ms_abi)) Signed WSAGetLastError(void);
__attribute__((ms_abi)) Signed QueryPerformanceCounter(Word *);
__attribute__((ms_abi)) Signed QueryPerformanceFrequency(Word *);
__attribute__((ms_abi)) Signed WSARecv(Signed, Byte *, Signed, Signed *, Byte *, Byte *, Signed);
__attribute__((ms_abi)) Signed CancelIoEx(Signed, Byte *);

static inline Signed fault(Signed result) {
    if (result >= 0) return result;
    if (result == -WSAEWOULDBLOCK || result == -WSAEINPROGRESS || result == -WSA_IO_PENDING) return BUSY;
    return BAD;
}

static Word now(void) {
    Word ticks = 0, freq = 0;
    QueryPerformanceCounter(&ticks);
    QueryPerformanceFrequency(&freq);
    if (!freq) return 0;
    return (ticks / freq) * 1000000000ull + (ticks % freq) * 1000000000ull / freq;
}

static Byte *slot_at(Byte *ctx, Word index) { return ctx + 32 + index * SLOT; }

static Byte *ov_at(Byte *ctx, Word index) { return slot_at(ctx, index) + 32; }

static Byte *buf_at(Byte *ctx, Word index) { return ctx + BUFS + index * 16; }

static inline void heap_swap(Byte *ctx, Word i, Word j) {
    Byte *heap = ctx + HEAP;
    Word a = word(heap + i * 16), b = word(heap + i * 16 + 8);
    put(heap + i * 16, word(heap + j * 16));
    put(heap + i * 16 + 8, word(heap + j * 16 + 8));
    put(heap + j * 16, a);
    put(heap + j * 16 + 8, b);
}

static void heap_up(Byte *ctx, Word i) {
    Byte *heap = ctx + HEAP;
    while (i) {
        Word p = (i - 1) / 2;
        if (word(heap + p * 16) <= word(heap + i * 16)) break;
        heap_swap(ctx, p, i);
        i = p;
    }
}

static void heap_down(Byte *ctx, Word i) {
    Byte *heap = ctx + HEAP;
    Word n = word(ctx + 8);
    while (1) {
        Word l = i * 2 + 1, r = l + 1, s = i;
        if (l < n && word(heap + l * 16) < word(heap + s * 16)) s = l;
        if (r < n && word(heap + r * 16) < word(heap + s * 16)) s = r;
        if (s == i) break;
        heap_swap(ctx, i, s);
        i = s;
    }
}

static void heap_push(Byte *ctx, Word deadline, Word index) {
    Word n = word(ctx + 8);
    if (n >= WIN_SLOTS || !deadline) return;
    Byte *heap = ctx + HEAP;
    put(heap + n * 16, deadline);
    put(heap + n * 16 + 8, index);
    put(ctx + 8, n + 1);
    heap_up(ctx, n);
}

static void heap_remove(Byte *ctx, Word index) {
    Byte *heap = ctx + HEAP;
    Word n = word(ctx + 8), i;
    for (i = 0; i < n; ++i) if (word(heap + i * 16 + 8) == index) break;
    if (i >= n) return;
    heap_swap(ctx, i, n - 1);
    put(ctx + 8, n - 1);
    if (i < n - 1) {
        heap_up(ctx, i);
        heap_down(ctx, i);
    }
}

static Signed boot(Byte *ctx) {
    Signed poll = (Signed)word(ctx);
    if (poll > 0) return poll;
    poll = CreateIoCompletionPort(INVALID, 0, 0, 1);
    if (poll <= 0) return ALIEN;
    put(ctx, (Word)poll);
    if (!word(ctx + 24)) put(ctx + 24, 1);
    return poll;
}

static Signed claim(Byte *ctx) {
    Word i;
    for (i = 0; i < WIN_SLOTS; ++i) if (!word(slot_at(ctx, i))) return (Signed)i;
    return SPACE;
}

static void mark(Byte *fiber, Word bit) {
    if (fiber) put(fiber + 48, word(fiber + 48) | (1ull << (bit & 63)));
}

static void unmark(Byte *fiber, Word bit) {
    if (fiber) put(fiber + 48, word(fiber + 48) & ~(1ull << (bit & 63)));
}

static void drop_index(Byte *ctx, Word index) {
    Byte *s = slot_at(ctx, index);
    Signed fd = (Signed)word(s);
    Byte *ov = ov_at(ctx, index);
    if (fd > 0) CancelIoEx(fd, ov);
    heap_remove(ctx, index);
    unmark((Byte *)word(s + 8), index);
    put(s, 0);
    put(s + 8, 0);
    put(s + 16, 0);
    put(s + 24, 0);
    unsigned i;
    for (i = 0; i < 32; ++i) ov[i] = 0;
}

static Signed arm_wait(Byte *ctx, Signed fd, Byte *fiber, Word deadline, Word want);

static Signed arm_slot(Byte *ctx, Signed fd, Byte *fiber, Word deadline) {
    return arm_wait(ctx, fd, fiber, deadline, 1);
}

static Signed arm_wait(Byte *ctx, Signed fd, Byte *fiber, Word deadline, Word want) {
    Signed poll = boot(ctx);
    if (poll < 0) return poll;
    if (CreateIoCompletionPort(fd, poll, (Word)fd, 1) <= 0) return ALIEN;
    Signed index = claim(ctx);
    if (index < 0) return index;
    Word gen = word(ctx + 24) + 1;
    put(ctx + 24, gen);
    Byte *s = slot_at(ctx, (Word)index);
    put(s, (Word)fd);
    put(s + 8, (Word)fiber);
    put(s + 16, gen);
    put(s + 24, deadline);
    mark(fiber, (Word)index);
    heap_push(ctx, deadline, (Word)index);
    if (!want) return BUSY;
    Byte *ov = ov_at(ctx, (Word)index);
    unsigned i;
    for (i = 0; i < 32; ++i) ov[i] = 0;
    Byte *buf = buf_at(ctx, (Word)index);
    for (i = 0; i < 16; ++i) buf[i] = 0;
    Signed got = WSARecv(fd, buf, 1, 0, buf + 4, ov, 0);
    if (got) {
        Signed err = WSAGetLastError();
        if (err != WSA_IO_PENDING && err != WSAEWOULDBLOCK) {
            drop_index(ctx, (Word)index);
            return BAD;
        }
    }
    return BUSY;
}

static Signed drop_fiber(Byte *ctx, Byte *fiber) {
    Word i;
    if (!ctx) return BAD;
    for (i = 0; i < WIN_SLOTS; ++i) {
        Byte *s = slot_at(ctx, i);
        if (!fiber || word(s + 8) == (Word)fiber) drop_index(ctx, i);
    }
    if (fiber) put(fiber + 48, 0);
    return 0;
}

static Signed wait_poll(Byte *ctx) {
    Signed poll = boot(ctx);
    if (poll < 0) return poll;
    Word n = word(ctx + 8);
    if (!n) return 0;
    Word stamp = now();
    Word due = word(ctx + HEAP);
    Word ns = remain(due, stamp);
    if (due && !ns) {
        Word index = word(ctx + HEAP + 8);
        Byte *s = slot_at(ctx, index);
        if (word(s + 24) && word(s + 24) <= stamp) {
            drop_index(ctx, index);
            return TIME;
        }
    }
    Word wait = due ? millis(ns) : 0xffffffffull;
    Word bytes = 0, key = 0, ov = 0;
    Signed got = GetQueuedCompletionStatus(poll, &bytes, &key, &ov, wait);
    if (!got || !ov) {
        if (due) drop_index(ctx, word(ctx + HEAP + 8));
        return TIME;
    }
    Byte *ovp = (Byte *)ov;
    Byte *base = ctx + 32;
    if (ovp < base + 32 || ovp >= ctx + HEAP) return 0;
    Word index = (Word)(ovp - base - 32) / SLOT;
    if (index >= WIN_SLOTS || ov_at(ctx, index) != ovp) return 0;
    drop_index(ctx, index);
    return 0;
}

static Signed fill_inet(Byte *addr, const Byte *payload, Word size) {
    unsigned i;
    for (i = 0; i < 16; ++i) addr[i] = 0;
    addr[0] = 2;
    if (size < 6) return BAD;
    addr[2] = payload[4];
    addr[3] = payload[5];
    addr[4] = payload[0];
    addr[5] = payload[1];
    addr[6] = payload[2];
    addr[7] = payload[3];
    return 16;
}

__attribute__((ms_abi))
Signed netting(Signed op, Byte *frame, Word capacity) {
    if (capacity < HEADER || !frame) return BAD;
    Signed handle = (Signed)word(frame);
    Word value = word(frame + 8);
    Byte *fiber = (Byte *)word(frame + 16);
    Byte *ctx = (Byte *)word(frame + 24);
    Byte *payload = frame + HEADER;
    Word room = capacity > HEADER ? capacity - HEADER : 0;
    if (capacity >= REACTOR) {
        ctx = frame;
        handle = (Signed)word(frame + TAIL);
        value = word(frame + TAIL + 8);
        fiber = (Byte *)word(frame + TAIL + 16);
        payload = frame + TAIL + HEADER;
        room = capacity - TAIL - HEADER;
    }
    if (op == WAIT) {
        if (!ctx) return BAD;
        if (fiber) put(ctx + 16, (Word)fiber);
        return wait_poll(ctx);
    }
    if (op == DROP) {
        return drop_fiber(ctx, fiber);
    }
    if (op == ARM) {
        if (!ctx) return BAD;
        return arm_wait(ctx, handle, fiber, value, 0);
    }
    if (op == OPEN) {
        Signed fd = WSASocketW(handle == 2 ? 1 : 2, handle == 1 ? 2 : 1, 0, 0, 0, 1);
        if (fd < 0) return fault(-WSAGetLastError());
        Word nb = 1;
        ioctlsocket(fd, 0x8004667e, &nb);
        return fd;
    }
    if (op == CLOSE) return closesocket(handle) ? fault(-WSAGetLastError()) : 0;
    if (op == LISTEN) return listen(handle, value ? (int)value : 128) ? fault(-WSAGetLastError()) : 0;
    if (op == BIND || op == CONNECT) {
        Byte addr[16];
        Signed len = fill_inet(addr, payload, room);
        if (len < 0) return len;
        Signed got = op == BIND ? bind(handle, addr, len) : connect(handle, addr, len);
        if (got) {
            Signed err = WSAGetLastError();
            if (err == WSAEWOULDBLOCK || err == WSAEINPROGRESS) return arm_slot(ctx, handle, fiber, value);
            return fault(-err);
        }
        return 0;
    }
    if (op == ACCEPT) {
        Byte addr[16];
        int len = 16;
        Signed got = accept(handle, addr, &len);
        if (got < 0) {
            Signed err = WSAGetLastError();
            if (err == WSAEWOULDBLOCK) return arm_slot(ctx, handle, fiber, value);
            return fault(-err);
        }
        return got;
    }
    if (op == READ || op == WRITE) {
        if (value && now() >= value) return TIME;
        if (room > PAGE) room = PAGE;
        Signed got = op == READ ? recv(handle, payload, (int)room, 0) : send(handle, payload, (int)room, 0);
        if (got < 0) {
            Signed err = WSAGetLastError();
            if (err == WSAEWOULDBLOCK) return arm_slot(ctx, handle, fiber, value);
            return fault(-err);
        }
        return got;
    }
    return BAD;
}
