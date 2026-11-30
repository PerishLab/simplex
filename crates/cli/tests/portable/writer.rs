use super::{Image, Reader, Sandbox};
use std::fs;
use std::process::Command;

const DRIVER: &str = r#"
import ctypes as c
import sys
from pathlib import Path

library, source, target, offset, length = sys.argv[1:]
entry, size = int(offset), int(length)
code = Path(source).read_bytes()
input = c.create_string_buffer(code)
output = c.create_string_buffer(b'\xa5' * (size + 18))
emit = getattr(c.CDLL(library), 'sx$app$pe$emit')
emit.argtypes = [c.c_void_p, c.c_size_t, c.c_size_t, c.c_void_p, c.c_size_t]
emit.restype = c.c_size_t

def run(count, start, capacity):
    return emit(input, count, start, c.byref(output, 1), capacity)

untouched = output.raw
for count, start, capacity in [
    (0, 0, size), (len(code), len(code), size), (len(code), len(code) + 1, size),
    (len(code), entry, 0), (len(code), entry, size - 1),
    (c.c_size_t(-1).value, 0, size),
]:
    assert run(count, start, capacity) == 0
    assert output.raw == untouched

for capacity in [size, size + 16]:
    c.memset(c.byref(output, 1), 0xa5, capacity)
    assert run(len(code), entry, capacity) == size
    assert output.raw[:1] == untouched[:1]
    assert output.raw[size + 1:] == untouched[size + 1:]
    assert input.raw == code + b'\0'
    Path(target).write_bytes(output.raw[1:size + 1])
"#;

fn build(sandbox: &Sandbox) {
    let result = Command::new(env!("CARGO_BIN_EXE_simplex"))
        .current_dir("../..")
        .args(["build", "compiler/pe.sx", "--dylib", "-o"])
        .arg(sandbox.join("pe.so"))
        .output()
        .expect("build writer");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

fn generate(sandbox: &Sandbox, code: &[u8], entry: usize) -> Image {
    let input = sandbox.join("code");
    fs::write(&input, code).unwrap();
    let target = sandbox.join("program.exe");
    let size = 1024 + (32 + code.len()).next_multiple_of(512);
    let result = Command::new("python3")
        .args(["-I", "-c", DRIVER])
        .arg(sandbox.join("pe.so"))
        .arg(input)
        .arg(&target)
        .arg(entry.to_string())
        .arg(size.to_string())
        .output()
        .expect("exercise writer");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    Image::open(&target)
}

fn layout(image: &Image, length: usize) {
    let view = Reader(&image.bytes);
    let header = image.optional;
    assert_eq!(image.sections.len(), 2);
    let table = header + usize::from(view.short(header - 4));
    let span = (32 + length) as u32;
    let raw = span.next_multiple_of(512);
    let data = 4096 + span.next_multiple_of(4096);
    assert_eq!(image.flags, 0x22);
    assert_eq!(view.word(header + 24), 0x40000000);
    assert_eq!(view.word(header + 28), 1);
    assert_eq!(view.word(header + 32), 4096);
    assert_eq!(view.word(header + 36), 512);
    assert_eq!(view.word(header + 56), data + 4096);
    assert_eq!(view.word(header + 60), 512);
    assert_eq!(view.short(header + 68), 3);
    assert_eq!(view.short(header + 70), 0x160);
    assert_eq!(view.word(header + 4), raw);
    assert_eq!(view.word(header + 8), 512);
    assert_eq!(&image.bytes[table..table + 8], b".text\0\0\0");
    assert_eq!(&image.bytes[table + 40..table + 48], b".idata\0\0");
    assert_eq!(view.word(table + 36), 0x60000020);
    assert_eq!(view.word(table + 76), 0xc0000040);
    for (slot, fields) in [
        (table, [span, 4096, raw, 512]),
        (table + 40, [99, data, 512, 512 + raw]),
    ] {
        let [size, address, bytes, offset] = fields;
        assert_eq!(view.word(slot + 8), size);
        assert_eq!(view.word(slot + 12), address);
        assert_eq!(view.word(slot + 16), bytes);
        assert_eq!(view.word(slot + 20), offset);
        let padding = (offset + size) as usize..(offset + bytes) as usize;
        assert!(image.bytes[padding].iter().all(|byte| *byte == 0));
    }
    assert_eq!(image.bytes.len(), (1024 + raw) as usize);
}

fn startup(image: &Image, code: &[u8], entry: usize) {
    let view = Reader(&image.bytes);
    let address = view.word(image.optional + 16);
    let start = image.locate(address);
    let bytes = &image.bytes[start..];
    assert_eq!(&bytes[..5], &[0x48, 0x83, 0xec, 0x28, 0xe8]);
    let callee = image.locate(address + 9 + view.word(start + 5));
    assert_eq!(&bytes[32..32 + code.len()], code);
    assert_eq!(callee, start + 32 + entry);
    assert_eq!(&bytes[9..13], &[0x89, 0xc1, 0xff, 0x15]);
    let slot = address + 17 + view.word(start + 13);
    assert_eq!(image.directory(12), (slot, 16));
    let (import, size) = image.directory(1);
    assert_eq!(size, 40);
    let descriptor = image.locate(import);
    assert_eq!(view.word(descriptor + 16), slot);
    let hint = view.word(image.locate(slot));
    assert_eq!(view.word(image.locate(view.word(descriptor))), hint);
    assert_eq!(image.text(hint + 2), "ExitProcess");
    assert_eq!(image.imports(), ["kernel32.dll"]);
}

#[test]
fn executable() {
    let sandbox = Sandbox::open();
    build(&sandbox);
    for (entry, body) in [
        (0, &[0xb8, 17, 0, 0, 0, 0xc3][..]),
        (475, &[0x31, 0xc0, 0x83, 0xc0, 39, 0xc3]),
        (4059, &[0x31, 0xc0, 0x83, 0xc0, 73, 0xc3]),
    ] {
        let mut code = vec![0xcc; entry];
        code.extend_from_slice(body);
        let image = generate(&sandbox, &code, entry);
        layout(&image, code.len());
        startup(&image, &code, entry);
    }
}
