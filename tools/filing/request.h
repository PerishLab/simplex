#ifndef SIMPLEX_FS_REQUEST_H
#define SIMPLEX_FS_REQUEST_H

typedef unsigned char Byte;
typedef unsigned long long Word;
typedef long long Signed;

enum Operation {
    OPEN, DIRECTORY, CURSOR, LOCK, CLOSE, READ, WRITE, SIZE, TRUNCATE,
    DATA, FULL, PARENT, RENAME, NEXT, REMOVE, REPAIR,
    SHUT, RELEASE, STOP
};

enum Fault {
    BAD = -1, DENIED = -2, BUSY = -3, ALIEN = -4, UNKNOWN = -5, SPACE = -6
};

enum { HEADER = 32, PATH = 4096, PAGE = 8192, CURSORBATCH = 4096, RESCUE = 8192 };

static inline Word word(const Byte *p) {
    Word value;
    __builtin_memcpy(&value, p, sizeof value);
    return value;
}

static inline void put(Byte *p, Word value) {
    __builtin_memcpy(p, &value, sizeof value);
}

#endif
