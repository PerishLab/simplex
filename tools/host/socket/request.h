#ifndef SIMPLEX_NET_REQUEST_H
#define SIMPLEX_NET_REQUEST_H

typedef unsigned char Byte;
typedef unsigned long long Word;
typedef long long Signed;

enum Operation {
    OPEN, BIND, LISTEN, CONNECT, ACCEPT, READ, WRITE, CLOSE,
    WAIT, ARM, DROP, PEER, LOCAL
};

enum Fault {
    BAD = -1, DENIED = -2, BUSY = -3, ALIEN = -4, UNKNOWN = -5, SPACE = -6,
    TIME = -8
};

enum { HEADER = 32, PAGE = 8192, SLOTS = 64, REACTOR = 4096, TAIL = 3104, HEAP = 2080 };

static inline Word remain(Word due, Word stamp) {
    if (!due || due <= stamp) return 0;
    return due - stamp;
}

static inline Word millis(Word ns) {
    Word ms = (ns + 999999ull) / 1000000ull;
    if (!ms && ns) ms = 1;
    if (ms > 0x7fffffffull) ms = 0x7fffffffull;
    return ms;
}

static inline Word word(const Byte *p) {
    Word value;
    __builtin_memcpy(&value, p, sizeof value);
    return value;
}

static inline void put(Byte *p, Word value) {
    __builtin_memcpy(p, &value, sizeof value);
}

#endif
