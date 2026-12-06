/* Source for the embedded PE32+ fs shim. */
#include "request.h"

typedef unsigned short Wide;
typedef unsigned int Dword;
typedef Signed Handle;
typedef struct {
    Word status, count, offset;
    Handle event;
} Overlap;
typedef struct { unsigned short size, cap; Wide *text; } Unicode;
typedef struct {
    Dword size;
    Handle root;
    Unicode *name;
    Dword flags;
    void *descriptor, *quality;
} Object;
typedef struct {
    Dword replace;
    Handle root;
    Dword count;
    Wide name[PATH];
} Rename;
typedef struct { Word status, information; } Status;
typedef struct {
    Signed allocation, end;
    Dword links;
    Byte pending, dir;
} Standard;

#define IMPORT __declspec(dllimport)
IMPORT int MultiByteToWideChar(Dword, Dword, const Byte *, int, Wide *, int);
IMPORT int WideCharToMultiByte(Dword, Dword, const Wide *, int, Byte *, int, void *, void *);
IMPORT Handle CreateFileW(const Wide *, Dword, Dword, void *, Dword, Dword, Handle);
IMPORT Handle CreateEventW(void *, int, int, void *);
IMPORT int ReadFile(Handle, Byte *, Dword, Dword *, Overlap *);
IMPORT int WriteFile(Handle, const Byte *, Dword, Dword *, Overlap *);
IMPORT int GetOverlappedResult(Handle, Overlap *, Dword *, int);
IMPORT int GetFileInformationByHandleEx(Handle, int, void *, Dword);
IMPORT int SetFileInformationByHandle(Handle, int, const void *, Dword);
IMPORT int LockFileEx(Handle, Dword, Dword, Dword, Dword, Overlap *);
IMPORT int FlushFileBuffers(Handle);
IMPORT int CloseHandle(Handle);
IMPORT int MoveFileExW(const Wide *, const Wide *, Dword);
IMPORT Dword GetLastError(void);
IMPORT Dword GetFileType(Handle);
IMPORT int NtOpenFile(Handle *, Dword, Object *, Status *, Dword, Dword);
IMPORT int NtSetInformationFile(Handle, Status *, const void *, Dword, int);
IMPORT Dword RtlNtStatusToDosError(int);

static Signed fault(Dword code) {
    if (code == 5 || code == 19 || code == 1314) return DENIED;
    if (code == 32 || code == 33 || code == 170 || code == 997) return BUSY;
    if (code == 1 || code == 17 || code == 50 || code == 120) return ALIEN;
    if (code == 39 || code == 112) return SPACE;
    if (code == 23 || code == 29 || code == 30 || code == 1117) return UNKNOWN;
    return BAD;
}

static int path(const Byte *source, Word size, Word cap, Wide *target) {
    if (!size || size >= cap || source[size]) return 0;
    for (Word i = 0; i < size; ++i) if (!source[i]) return 0;
    int count = MultiByteToWideChar(65001, 8, source, (int)size, target, PATH - 1);
    target[count] = 0;
    return count;
}

static Signed open(Signed op, Signed mode, const Byte *source, Word size, Word room) {
    Wide name[PATH];
    if (!path(source, size, room, name) || (op == OPEN && mode > 2)) return BAD;
    int dir = op == DIRECTORY || op == CURSOR;
    Dword access = 0x80000000;
    Dword flags = dir ? 0x02000000 : 0x40000000;
    if (!dir && (mode || op == LOCK)) access |= 0x40000000;
    if (op == LOCK) flags = 0x00200000;
    Handle file = CreateFileW(name, access, op == LOCK ? 3 : 7, 0,
                              mode == 2 || op == LOCK ? 4 : 3, flags, 0);
    if (file == -1) return fault(GetLastError());
    Standard info;
    Signed result;
    if (GetFileType(file) != 1) result = BAD;
    else if (!GetFileInformationByHandleEx(file, 1, &info, sizeof info))
        result = fault(GetLastError());
    else if (dir != (info.dir != 0)) result = BAD;
    else if (op == LOCK) {
        Overlap offset = {0, 0, 0, 0};
        result = LockFileEx(file, mode ? 3 : 1, 0, 1, 0, &offset) ? file : fault(GetLastError());
    } else result = file;
    if (result < 0) CloseHandle(file);
    return result;
}

static Signed page(Signed op, Handle handle, Word value, Byte *payload, Word room) {
    if ((Signed)value < 0 || room > PAGE) return BAD;
    if (!room) return 0;
    Handle mark = CreateEventW(0, 1, 0, 0);
    if (!mark) return fault(GetLastError());
    Overlap offset = {0, 0, value, mark};
    Dword got = 0;
    int ok = op == READ ? ReadFile(handle, payload, (Dword)room, 0, &offset)
                        : WriteFile(handle, payload, (Dword)room, 0, &offset);
    Dword error = ok ? 0 : GetLastError();
    if (ok || error == 997)
        error = GetOverlappedResult(handle, &offset, &got, 1) ? 0 : GetLastError();
    CloseHandle(mark);
    if (error == 38 && op == READ) return 0;
    return error ? fault(error) : (Signed)got;
}

static Signed next(Handle handle, Byte *frame) {
    Word state = word(frame + 8);
    Word at = word(frame + 16);
    if ((Signed)state < 0) return (Signed)state;
    put(frame + 24, 0);
    Byte *batch = frame + PATH;
    for (;;) {
        if (!state) {
            if (!GetFileInformationByHandleEx(handle, 10, batch, CURSORBATCH)) {
                Dword error = GetLastError();
                Signed stop = error == 18 ? -7 : fault(error);
                put(frame + 8, stop);
                return stop;
            }
            at = 0;
        }
        if (at > CURSORBATCH - 104) break;
        Byte *item = batch + at;
        Dword stride, bytes;
        __builtin_memcpy(&stride, item, sizeof stride);
        __builtin_memcpy(&bytes, item + 60, sizeof bytes);
        if (!bytes || (bytes & 1) || bytes > CURSORBATCH - at - 104 ||
            (stride && (stride < 104 + bytes || stride > CURSORBATCH - at))) break;
        Wide *name = (Wide *)(item + 104);
        at += stride;
        state = stride != 0;
        put(frame + 8, state);
        put(frame + 16, at);
        if (name[0] == '.' && (bytes == 2 || (bytes == 4 && name[1] == '.'))) continue;
        int got = WideCharToMultiByte(65001, 0x80, name, bytes / 2,
                                     frame + HEADER, PATH - HEADER, 0, 0);
        if (got) return got;
        if (GetLastError() != 1113) break;
        put(frame + 24, ((Word)bytes << 32) | (Word)((Byte *)name - frame));
        return 0;
    }
    put(frame + 8, UNKNOWN);
    return UNKNOWN;
}

static Signed rescue(Signed op, Handle parent, Byte *frame) {
    Word current = word(frame + 24);
    Dword at = (Dword)current;
    Dword size = current >> 32;
    if (at < PATH || at >= RESCUE || !size || size > RESCUE - at) return BAD;

    Rename fixed;
    int count = 0;
    Byte *target = frame + RESCUE;
    if (op == REPAIR) {
        Word length = 0;
        while (length < PATH && target[length]) ++length;
        count = path(target, length, PATH, fixed.name);
        if (!count || (fixed.name[0] == '.' && (count == 1 ||
            (count == 2 && fixed.name[1] == '.')))) return BAD;
        for (int i = 0; i < count; ++i) {
            if (fixed.name[i] == '/' || fixed.name[i] == '\\' || fixed.name[i] == ':')
                return BAD;
        }
    }

    Unicode native = { (Wide)size, (Wide)size, (Wide *)(frame + at) };
    Object object = { sizeof object, parent, &native, 0, 0, 0 };
    Status status;
    Handle handle;
    int got = NtOpenFile(&handle, 0x110000, &object, &status, 7, 0x00200020);
    if (got < 0) return fault(RtlNtStatusToDosError(got));

    if (op == REMOVE) {
        Byte remove = 1;
        got = NtSetInformationFile(handle, &status, &remove, 1, 13);
    } else {
        fixed.replace = 1;
        fixed.root = parent;
        fixed.count = count * 2;
        got = NtSetInformationFile(handle, &status, &fixed, 20 + fixed.count, 10);
    }
    Signed result = got < 0 ? fault(RtlNtStatusToDosError(got)) : 0;
    CloseHandle(handle);
    if (!result) put(frame + 24, 0);
    return result;
}

static Signed rename(const Byte *payload, Word source, Word target) {
    Wide from[PATH], to[PATH];
    if (!path(payload, source, PATH, from) ||
        !path(payload + PATH, target, PATH, to)) return BAD;
    return MoveFileExW(from, to, 1) ? 0 : fault(GetLastError());
}

Signed filing(Signed op, Byte *frame, Word capacity) {
    if (capacity < HEADER) return BAD;
    Signed handle = word(frame);
    Word value = word(frame + 8);
    Byte *payload = frame + HEADER;
    Word room = capacity - HEADER;
    if (op <= LOCK && op >= OPEN) return open(op, handle, payload, value, room);
    if (op == CLOSE || (op >= SHUT && op <= STOP)) return CloseHandle(handle) ? 0 : fault(GetLastError());
    if (op == READ || op == WRITE) return page(op, handle, value, payload, room);
    if (op == SIZE) {
        Standard info;
        return GetFileInformationByHandleEx(handle, 1, &info, sizeof info)
            ? info.end : fault(GetLastError());
    }
    if (op == TRUNCATE) {
        if ((Signed)value < 0) return BAD;
        return SetFileInformationByHandle(handle, 6, &value, sizeof value)
            ? 0 : fault(GetLastError());
    }
    if (op == DATA || op == FULL) {
        if (FlushFileBuffers(handle)) return 0;
        return fault(GetLastError()) == ALIEN ? ALIEN : UNKNOWN;
    }
    if (op == PARENT) return ALIEN;
    if (op == RENAME) return room < PATH * 2 ? BAD : rename(payload, handle, value);
    if (capacity < RESCUE + PATH) return BAD;
    if (op == NEXT) return next(handle, frame);
    return op == REMOVE || op == REPAIR ? rescue(op, handle, frame) : BAD;
}
