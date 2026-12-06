#ifndef SIMPLEX_THREAD_REQUEST_H
#define SIMPLEX_THREAD_REQUEST_H

typedef unsigned char Byte;
typedef unsigned int Word32;
typedef unsigned long long Word;
typedef long long Signed;

enum {
    OP_LOCK = 0,
    OP_UNLOCK = 1,
    OP_TRYLOCK = 2,
    OP_JOIN = 4,
    OP_JOIN_DROP = 5
};

enum {
    BAD = -1,
    DENIED = -2,
    BUSY = -3,
    ALIEN = -4,
    UNKNOWN = -5,
    SPACE = -6
};

#endif
