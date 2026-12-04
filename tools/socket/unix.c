/* Linux and Darwin Host.net extra: epoll/kqueue reactor, deadline heap, wait slots. */
#include "request.h"

#ifdef __APPLE__
enum {
    STREAM = 1, DGRAM = 2, INET = 2, UNIX = 1, CLOEXEC = 0x1000000, NONBLOCK = 4,
    AGAIN = 35, INPROGRESS = 36, NOSYS = 78, TIMEDOUT = 60
};

extern int socket(int, int, int);
extern int bind(int, const void *, unsigned);
extern int listen(int, int);
extern int accept(int, void *, unsigned *);
extern int connect(int, const void *, unsigned);
extern Signed recvfrom(int, void *, Word, int, void *, unsigned *);
extern Signed sendto(int, const void *, Word, int, const void *, unsigned);
extern int close(int);
extern int fcntl(int, int, ...);
extern int kqueue(void);
extern int kevent(int, const void *, int, void *, int, const void *);
extern int clock_gettime(int, void *);
extern int getsockname(int, void *, unsigned *);
extern int getpeername(int, void *, unsigned *);
extern int *__error(void);

static inline Signed call(Signed code, Signed a, Signed b, Signed c, Signed d) {
    Signed got;
    if (code == 41) got = socket((int)a, (int)b, (int)c);
    else if (code == 49) got = bind((int)a, (void *)b, (unsigned)c);
    else if (code == 50) got = listen((int)a, (int)b);
    else if (code == 288) got = accept((int)a, (void *)b, (unsigned *)c);
    else if (code == 42) got = connect((int)a, (void *)b, (unsigned)c);
    else if (code == 45) got = recvfrom((int)a, (void *)b, (Word)c, 0, 0, 0);
    else if (code == 44) got = sendto((int)a, (void *)b, (Word)c, 0, 0, 0);
    else if (code == 3) got = close((int)a);
    else if (code == 51) got = getsockname((int)a, (void *)b, (unsigned *)c);
    else if (code == 52) got = getpeername((int)a, (void *)b, (unsigned *)c);
    else if (code == 291) got = kqueue();
    else if (code == 233) got = kevent((int)a, (void *)b, (int)c, 0, 0, 0);
    else if (code == 232) got = kevent((int)a, 0, 0, (void *)b, (int)c, (void *)d);
    else if (code == 228) got = clock_gettime(6, (void *)a); /* CLOCK_MONOTONIC */
    else if (code == 72) got = fcntl((int)a, 4, (int)b | NONBLOCK | 1);
    else return -NOSYS;
    return got < 0 ? -*__error() : got;
}

#else
enum {
    STREAM = 1, DGRAM = 2, INET = 2, UNIX = 1, CLOEXEC = 0x80000, NONBLOCK = 0x800,
    AGAIN = 11, INPROGRESS = 115, NOSYS = 38, TIMEDOUT = 110
};

static inline Signed call(Signed code, Signed a, Signed b, Signed c, Signed d) {
    register Signed fourth __asm__("r10") = d;
    __asm__ volatile("syscall" : "+a"(code) : "D"(a), "S"(b), "d"(c), "r"(fourth) :
        "rcx", "r11", "memory");
    return code;
}
#endif

enum { IN = 1, OUT = 4, ET = 0x80000000u };

static inline Signed fault(Signed result) {
    if (result >= 0) return result;
    if (result == -1 || result == -13) return DENIED;
    if (result == -AGAIN || result == -INPROGRESS) return BUSY;
    if (result == -NOSYS || result == -95) return ALIEN;
    if (result == -TIMEDOUT) return TIME;
    if (result == -28) return SPACE;
    return BAD;
}

static inline Word now(void) {
    Byte ts[16];
#ifdef __APPLE__
    Signed got = call(228, (Signed)ts, 0, 0, 0);
#else
    Signed got = call(228, 1, (Signed)ts, 0, 0);
#endif
    if (got < 0) return 0;
    return word(ts) * 1000000000ull + word(ts + 8);
}

static inline Byte *slot_at(Byte *ctx, Word index) { return ctx + 32 + index * 32; }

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
    if (n >= SLOTS || !deadline) return;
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
#ifdef __APPLE__
    poll = call(291, 0, 0, 0, 0);
#else
    poll = call(291, 0x80000, 0, 0, 0);
#endif
    if (poll < 0) return fault(poll);
    put(ctx, (Word)poll);
    if (!word(ctx + 24)) put(ctx + 24, 1);
    return poll;
}

static Signed ctl(Signed poll, Signed fd, Word events, Word token) {
#ifdef __APPLE__
    Byte kev[32];
    unsigned i;
    for (i = 0; i < 32; ++i) kev[i] = 0;
    put(kev, (Word)fd);
    kev[8] = events & IN ? 0xff : 0xfe;
    kev[9] = 0xff;
    kev[10] = 0x21;
    put(kev + 24, token);
    return fault(call(233, poll, (Signed)kev, 1, 0));
#else
    Byte ev[16];
    unsigned i;
    for (i = 0; i < 16; ++i) ev[i] = 0;
    put(ev, (Word)(events | ET));
    put(ev + 8, token);
    return fault(call(233, poll, 1, fd, (Signed)ev));
#endif
}

static void mark(Byte *fiber, Word bit) {
    if (!fiber) return;
    put(fiber + 48, word(fiber + 48) | (1ull << (bit & 63)));
}

static void unmark(Byte *fiber, Word bit) {
    if (!fiber) return;
    put(fiber + 48, word(fiber + 48) & ~(1ull << (bit & 63)));
}

static Signed claim(Byte *ctx) {
    Word i;
    for (i = 0; i < SLOTS; ++i) {
        Byte *s = slot_at(ctx, i);
        if (!word(s)) return (Signed)i;
    }
    return SPACE;
}

static Signed arm_slot(Byte *ctx, Signed fd, Word events, Byte *fiber, Word deadline) {
    Signed poll = boot(ctx);
    if (poll < 0) return poll;
    Signed index = claim(ctx);
    if (index < 0) return index;
    Word gen = word(ctx + 24) + 1;
    put(ctx + 24, gen);
    Byte *s = slot_at(ctx, (Word)index);
    put(s, (Word)fd);
    put(s + 8, (Word)fiber);
    put(s + 16, gen);
    put(s + 24, deadline);
    if (events) {
        Signed got = ctl(poll, fd, events, ((Word)index << 32) | (gen & 0xffffffffull));
        if (got < 0) {
            put(s, 0);
            return got;
        }
    }
    mark(fiber, (Word)index);
    heap_push(ctx, deadline, (Word)index);
    return BUSY;
}

static void drop_index(Byte *ctx, Word index) {
    Byte *s = slot_at(ctx, index);
    Signed fd = (Signed)word(s);
    Byte *fiber = (Byte *)word(s + 8);
    Signed poll = (Signed)word(ctx);
    if (fd && poll > 0) {
#ifdef __APPLE__
        Byte kev[32];
        unsigned i;
        for (i = 0; i < 32; ++i) kev[i] = 0;
        put(kev, (Word)fd);
        kev[8] = 0xff;
        kev[9] = 0xff;
        kev[10] = 0x02;
        call(233, poll, (Signed)kev, 1, 0);
#else
        Byte ev[16];
        unsigned i;
        for (i = 0; i < 16; ++i) ev[i] = 0;
        call(233, poll, 2, fd, (Signed)ev);
#endif
    }
    heap_remove(ctx, index);
    unmark(fiber, index);
    put(s, 0);
    put(s + 8, 0);
    put(s + 16, 0);
    put(s + 24, 0);
}

static Signed drop_fiber(Byte *ctx, Byte *fiber) {
    Word i;
    if (!ctx) return BAD;
    for (i = 0; i < SLOTS; ++i) {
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
#ifdef __APPLE__
    Byte ts[16], kev[32];
    unsigned i;
    for (i = 0; i < 16; ++i) ts[i] = 0;
    for (i = 0; i < 32; ++i) kev[i] = 0;
    if (due) {
        put(ts, ns / 1000000000ull);
        put(ts + 8, ns % 1000000000ull);
    }
    Signed got = call(232, poll, (Signed)kev, 1, due ? (Signed)ts : 0);
    if (got == 0) return TIME;
    if (got < 0) return fault(got);
    Word token = word(kev + 16);
#else
    Byte ev[16];
    unsigned i;
    for (i = 0; i < 16; ++i) ev[i] = 0;
    Signed timeout = due ? (Signed)millis(ns) : -1;
    Signed got = call(232, poll, (Signed)ev, 1, timeout);
    if (got == 0) return TIME;
    if (got < 0) return fault(got);
    Word token = word(ev + 8);
#endif
    Word index = token >> 32;
    Word gen = token & 0xffffffffull;
    if (index >= SLOTS) return 0;
    Byte *s = slot_at(ctx, index);
    if (word(s + 16) != gen) return 0;
    drop_index(ctx, index);
    return 0;
}

static Signed open_sock(Signed kind) {
    Signed domain = kind == 2 ? UNIX : INET;
    Signed type = kind == 1 ? DGRAM : STREAM;
#ifdef __APPLE__
    Signed fd = call(41, domain, type, 0, 0);
    if (fd < 0) return fault(fd);
    Signed got = call(72, fd, 0, 0, 0);
    if (got < 0) {
        call(3, fd, 0, 0, 0);
        return fault(got);
    }
    return fd;
#else
    return fault(call(41, domain, type | NONBLOCK | CLOEXEC, 0, 0));
#endif
}

static Signed fill_inet(Byte *addr, const Byte *payload, Word size) {
    unsigned i;
    for (i = 0; i < 16; ++i) addr[i] = 0;
    addr[0] = INET;
    if (size < 6) return BAD;
    addr[2] = payload[4];
    addr[3] = payload[5];
    addr[4] = payload[0];
    addr[5] = payload[1];
    addr[6] = payload[2];
    addr[7] = payload[3];
    return 16;
}

static Signed fill_unix(Byte *addr, const Byte *payload, Word size) {
    unsigned i;
    if (size >= 108) return BAD;
    for (i = 0; i < 110; ++i) addr[i] = 0;
    addr[0] = UNIX;
    for (i = 0; i < size; ++i) addr[2 + i] = payload[i];
    return (Signed)(2 + size);
}

static Signed name(Signed op, Signed fd, Byte *payload, Word room) {
    Byte addr[128];
    unsigned len = 128;
    Signed got = call(op == PEER ? 52 : 51, fd, (Signed)addr, (Signed)&len, 0);
    if (got < 0) return fault(got);
    if (room < 6) return SPACE;
    payload[0] = addr[4];
    payload[1] = addr[5];
    payload[2] = addr[6];
    payload[3] = addr[7];
    payload[4] = addr[2];
    payload[5] = addr[3];
    return 6;
}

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
        return arm_slot(ctx, handle, 0, fiber, value);
    }
    if (op == OPEN) return open_sock(handle);
    if (op == CLOSE) return fault(call(3, handle, 0, 0, 0));
    if (op == LISTEN) return fault(call(50, handle, value ? (Signed)value : 128, 0, 0));
    if (op == BIND || op == CONNECT) {
        Byte addr[128];
        Signed len = room > 6 ? fill_unix(addr, payload, room) : fill_inet(addr, payload, room);
        if (len < 0) return len;
        Signed got = call(op == BIND ? 49 : 42, handle, (Signed)addr, len, 0);
        if (got == -AGAIN || got == -INPROGRESS) return arm_slot(ctx, handle, OUT, fiber, value);
        return fault(got);
    }
    if (op == ACCEPT) {
        Byte addr[128];
        unsigned len = 128;
        Signed got = call(288, handle, (Signed)addr, (Signed)&len, CLOEXEC | NONBLOCK);
        if (got == -AGAIN) return arm_slot(ctx, handle, IN, fiber, value);
        return fault(got);
    }
    if (op == READ || op == WRITE) {
        if (value && now() >= value) return TIME;
        if (room > PAGE) room = PAGE;
        Signed got = call(op == READ ? 45 : 44, handle, (Signed)payload, (Signed)room, 0);
        if (got == -AGAIN) return arm_slot(ctx, handle, op == READ ? IN : OUT, fiber, value);
        return fault(got);
    }
    if (op == PEER || op == LOCAL) return name(op, handle, payload, room);
    return BAD;
}
