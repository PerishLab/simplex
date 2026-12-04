/* Source for the embedded Linux and Darwin fs shims. */
#include "request.h"

#ifdef __APPLE__
enum {
    CURRENT = -2, DIRECTORYFLAG = 0x100000, CLOEXEC = 0x1000000,
    NONBLOCK = 4, CREATE = 0x200, NOFOLLOW = 0x100, REMOVEDIR = 0x80,
    NAMEOFFSET = 21, MODEOFFSET = 5, SIZEOFFSET = 96,
    AGAIN = 35, NOSYS = 78, UNSUPPORTED = 45, SECONDUNSUPPORTED = 102, QUOTA = 69,
    DATASYNC = 74, FULLSYNC = 75
};

extern int openat(int, const char *, int, ...);
extern int close(int);
extern int fstat(int, void *);
extern int flock(int, int);
extern Signed pread(int, void *, Word, Signed);
extern Signed pwrite(int, const void *, Word, Signed);
extern int ftruncate(int, Signed);
extern int fsync(int);
extern int fcntl(int, int, ...);
extern int renameat(int, const char *, int, const char *);
extern int unlinkat(int, const char *, int);
extern void *fdopendir(int);
extern Byte *readdir(void *);
extern int dirfd(void *);
extern int closedir(void *);
extern int *__error(void);

static inline Signed call(Signed code, Signed a, Signed b, Signed c, Signed d) {
    Signed got;
    if (code == 257) got = openat(a, (void *)b, c, (unsigned)d);
    else if (code == 3) got = close(a);
    else if (code == 5) got = fstat(a, (void *)b);
    else if (code == 73) got = flock(a, b);
    else if (code == 17) got = pread(a, (void *)b, c, d);
    else if (code == 18) got = pwrite(a, (void *)b, c, d);
    else if (code == 77) got = ftruncate(a, b);
    else if (code == 74) got = fsync(a);
    else if (code == 75) got = fcntl(a, 51);
    else if (code == 264) got = renameat(a, (void *)b, c, (void *)d);
    else if (code == 263) got = unlinkat(a, (void *)b, c);
    else return -NOSYS;
    return got < 0 ? -*__error() : got;
}

#else
enum {
    CURRENT = -100, DIRECTORYFLAG = 0x10000, CLOEXEC = 0x80000,
    NONBLOCK = 0x800, CREATE = 64, NOFOLLOW = 0x20000, REMOVEDIR = 0x200,
    NAMEOFFSET = 19, MODEOFFSET = 25, SIZEOFFSET = 48,
    AGAIN = 11, NOSYS = 38, UNSUPPORTED = 95, SECONDUNSUPPORTED = 95, QUOTA = 122,
    DATASYNC = 75, FULLSYNC = 74
};

static inline Signed call(Signed code, Signed a, Signed b, Signed c, Signed d) {
    register Signed fourth __asm__("r10") = d;
    __asm__ volatile("syscall" : "+a"(code) : "D"(a), "S"(b), "d"(c), "r"(fourth) :
        "rcx", "r11", "memory");
    return code;
}

#endif

static inline Signed fault(Signed result) {
    if (result >= 0) return result;
    if (result == -1 || result == -13 || result == -30) return DENIED;
    if (result == -AGAIN || result == -16 || result == -26) return BUSY;
    if (result == -NOSYS || result == -UNSUPPORTED || result == -SECONDUNSUPPORTED || result == -18) return ALIEN;
    if (result == -28 || result == -QUOTA) return SPACE;
    if (result == -5 || result == -4) return UNKNOWN;
    return BAD;
}

static inline unsigned length(const Byte *name, unsigned cap) {
    unsigned size = 0;
    while (size < cap && name[size]) ++size;
    return size;
}

static int utf(const Byte *name, Word size) {
    for (Word index = 0; index < size;) {
        unsigned lead = name[index++];
        if (!lead || lead > 0xf4) return 0;
        if (lead < 0x80) continue;
        if (lead < 0xc2) return 0;
        unsigned rest = lead < 0xe0 ? 1 : (lead < 0xf0 ? 2 : 3);
        if (size - index < rest) return 0;
        unsigned mark = name[index++];
        if (mark < 0x80 || mark > 0xbf) return 0;
        if ((lead == 0xe0 && mark < 0xa0) || (lead == 0xed && mark > 0x9f) ||
            (lead == 0xf0 && mark < 0x90) || (lead == 0xf4 && mark > 0x8f)) return 0;
        while (--rest) {
            mark = name[index++];
            if (mark < 0x80 || mark > 0xbf) return 0;
        }
    }
    return 1;
}

static int path(const Byte *name, Word size, Word cap) {
    return size && size < cap && !name[size] && utf(name, size);
}

static int dots(const Byte *name, unsigned size) {
    return name[0] == '.' && (size == 1 || (size == 2 && name[1] == '.'));
}

static inline Signed barrier(Signed result) {
    if (result >= 0) return 0;
    if (result == -NOSYS || result == -UNSUPPORTED || result == -SECONDUNSUPPORTED) return ALIEN;
    return UNKNOWN;
}

#ifdef __APPLE__
static Signed next(Signed handle, Byte *frame) {
    Signed state = word(frame + 8);
    put(frame + 24, 0);
    if (state < 0) return state;
    for (;;) {
        *__error() = 0;
        const Byte *item = readdir((void *)handle);
        if (!item) {
            int error = *__error();
            Signed stop = error ? fault(-error) : -7;
            put(frame + 8, stop);
            return stop;
        }
        unsigned size = item[18] | (item[19] << 8);
        const Byte *name = item + NAMEOFFSET;
        if (!size || size >= 1024 || name[size]) {
            put(frame + 8, UNKNOWN);
            return UNKNOWN;
        }
        if (dots(name, size)) continue;
        if (utf(name, size)) {
            for (unsigned i = 0; i < size; ++i) frame[HEADER + i] = name[i];
            return size;
        }
        for (unsigned i = 0; i <= size; ++i) frame[PATH + i] = name[i];
        put(frame + 24, PATH);
        return 0;
    }
}
#else
static inline Signed next(Signed handle, Byte *frame) {
    Word edge = word(frame + 8);
    Word at = word(frame + 16);
    if ((Signed)edge < 0) return (Signed)edge;
    if (edge > CURSORBATCH || at > edge) return BAD;
    put(frame + 24, 0);
    Byte *batch = frame + PATH;
    for (;;) {
        if (at == edge) {
            Signed got = call(217, handle, (Signed)batch, CURSORBATCH, 0);
            if (got <= 0) {
                Signed stop = got ? fault(got) : -7;
                put(frame + 8, stop);
                return stop;
            }
            edge = got;
            at = 0;
            put(frame + 8, edge);
        }
        if (edge - at < NAMEOFFSET + 1) break;
        Byte *item = batch + at;
        unsigned stride = item[16] | (item[17] << 8);
        if (stride < NAMEOFFSET + 1 || stride > edge - at) break;
        at += stride;
        put(frame + 16, at);
        Byte *name = item + NAMEOFFSET;
        unsigned size = length(name, stride - NAMEOFFSET);
        if (!size || size == stride - NAMEOFFSET) break;
        if (dots(name, size)) continue;
        if (!utf(name, size)) {
            put(frame + 24, (Word)(name - frame));
            return 0;
        }
        for (unsigned i = 0; i < size; ++i) frame[HEADER + i] = name[i];
        return size;
    }
    put(frame + 8, UNKNOWN);
    return UNKNOWN;
}

#endif

Signed filing(Signed op, Byte *frame, Word capacity) {
    if (capacity < HEADER) return BAD;
    Signed handle = word(frame);
    Word value = word(frame + 8);
    Byte *payload = frame + HEADER;
    Word room = capacity - HEADER;
    if (op <= LOCK && op >= OPEN) {
        if (!path(payload, value, room) || (op == OPEN && handle > 2)) return BAD;
        Signed flags = CLOEXEC | NONBLOCK;
        if (op == DIRECTORY || op == CURSOR) flags |= DIRECTORYFLAG;
        if (op == OPEN && handle != 0) flags |= 2 | (handle == 2 ? CREATE : 0);
        if (op == LOCK) flags |= 2 | CREATE | NOFOLLOW;
        Signed file = call(257, CURRENT, (Signed)payload, flags, 0666);
        if (file < 0 || op == DIRECTORY) return fault(file);
        if (op == CURSOR) {
#ifdef __APPLE__
            void *scan = fdopendir(file);
            if (scan) return (Signed)scan;
            Signed error = fault(-*__error());
            call(3, file, 0, 0, 0);
            return error;
#else
            return file;
#endif
        }
        Byte stat[144];
        Signed status = call(5, file, (Signed)stat, 0, 0);
        if (!status && (stat[MODEOFFSET] & 0xf0) != 0x80) status = -22;
        if (!status && op == LOCK) status = call(73, file, handle ? 6 : 5, 0, 0);
        if (!status) return file;
        call(3, file, 0, 0, 0);
        return fault(status);
    }
#ifdef __APPLE__
    if (op == STOP) return closedir((void *)handle) ? fault(-*__error()) : 0;
#endif
    if (op == CLOSE || (op >= SHUT && op <= STOP)) return fault(call(3, handle, 0, 0, 0));
    if (op == READ || op == WRITE) {
        if ((Signed)value < 0 || room > PAGE) return BAD;
        return fault(call(op == READ ? 17 : 18, handle, (Signed)payload, room, value));
    }
    if (op == SIZE) {
        Byte stat[144];
        Signed status = call(5, handle, (Signed)stat, 0, 0);
        return status < 0 ? fault(status) : (Signed)word(stat + SIZEOFFSET);
    }
    if (op == TRUNCATE) {
        if ((Signed)value < 0) return BAD;
        return fault(call(77, handle, value, 0, 0));
    }
    if (op == DATA) return barrier(call(DATASYNC, handle, 0, 0, 0));
    if (op == FULL) return barrier(call(FULLSYNC, handle, 0, 0, 0));
    if (op == PARENT) {
        Signed status = call(74, handle, 0, 0, 0);
        return status == -22 ? ALIEN : barrier(status);
    }
    if (op == RENAME) {
        if (room < PATH * 2 || !path(payload, handle, PATH) ||
            !path(payload + PATH, value, PATH)) return BAD;
        return fault(call(264, CURRENT, (Signed)payload, CURRENT, (Signed)(payload + PATH)));
    }
    if (capacity < RESCUE + PATH) return BAD;
    if (op == NEXT) return next(handle, frame);
    if (op != REMOVE && op != REPAIR) return BAD;
#ifdef __APPLE__
    handle = dirfd((void *)handle);
    if (handle < 0) return fault(-*__error());
#endif
    Word index = word(frame + 24);
    if (index < PATH || index >= RESCUE) return BAD;
    Byte *name = frame + index;
    if (op == REMOVE) {
        Signed status = call(263, handle, (Signed)name, 0, 0);
        if (status == -21) status = call(263, handle, (Signed)name, REMOVEDIR, 0);
        if (!status) put(frame + 24, 0);
        return fault(status);
    }
    Byte *target = frame + RESCUE;
    unsigned size = length(target, PATH);
    if (!path(target, size, PATH) || dots(target, size)) return BAD;
    for (unsigned i = 0; i < size; ++i) if (target[i] == '/') return BAD;
    Signed status = call(264, handle, (Signed)name, handle, (Signed)target);
    if (!status) put(frame + 24, 0);
    return fault(status);
}
