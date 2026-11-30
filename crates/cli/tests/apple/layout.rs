use std::fs;
use std::path::Path;

pub(crate) struct Image {
    pub(crate) bytes: Vec<u8>,
}

struct Reader<'a>(&'a [u8]);

struct Span {
    text: usize,
    prefix: usize,
    count: usize,
    total: usize,
}

impl Reader<'_> {
    fn word(&self, offset: usize) -> u32 {
        u32::from_le_bytes(self.0[offset..offset + 4].try_into().expect("word"))
    }

    fn wide(&self, offset: usize) -> u64 {
        u64::from_le_bytes(self.0[offset..offset + 8].try_into().expect("wide"))
    }

    fn network(&self, offset: usize) -> u32 {
        u32::from_be_bytes(self.0[offset..offset + 4].try_into().expect("network"))
    }

    fn remote(&self, offset: usize) -> u64 {
        u64::from_be_bytes(self.0[offset..offset + 8].try_into().expect("remote"))
    }
}

impl Image {
    pub(crate) fn open(path: &Path) -> Self {
        let bytes = fs::read(path).expect("read image");
        let image = Self { bytes };
        image.header();
        image
    }

    fn view(&self) -> Reader<'_> {
        Reader(&self.bytes)
    }

    fn header(&self) {
        let view = self.view();
        assert!(self.bytes.len() > 640);
        assert_eq!(view.word(0), 0xfeed_facf);
        assert_eq!(view.word(4), 0x0100_000c);
        assert_eq!(view.word(8), 0);
        assert_eq!(view.word(12), 2);
        assert_eq!(view.word(16), 13);
        assert_eq!(view.word(20), 608);
        assert_eq!(view.word(24), 0x0020_0085);
        let mut cursor = 32usize;
        for _ in 0..13 {
            let size = view.word(cursor + 4) as usize;
            assert!(size >= 8 && cursor + size <= 640);
            cursor += size;
        }
        assert_eq!(cursor, 640);
        assert_eq!(view.word(624), 0x1d);
    }
}

fn measure(length: usize) -> Span {
    let text = (1024 + length).next_multiple_of(16384);
    let prefix = text + 96;
    let count = prefix.div_ceil(16384);
    Span {
        text,
        prefix,
        count,
        total: prefix + 116 + count * 32,
    }
}

fn zero(bytes: &[u8]) -> bool {
    bytes.iter().all(|byte| *byte == 0)
}

pub(crate) fn inspect(image: &Image, code: &[u8], entry: usize) {
    let span = measure(code.len());
    let view = image.view();
    assert_eq!(image.bytes.len(), span.total);
    assert_eq!(&image.bytes[40..50], b"__PAGEZERO");
    assert_eq!(view.wide(56), 0);
    assert_eq!(view.wide(64), 0x1_0000_0000);
    assert_eq!(view.wide(72), 0);
    assert_eq!(view.wide(80), 0);
    assert_eq!(&image.bytes[112..118], b"__TEXT");
    assert_eq!(view.wide(128), 0x1_0000_0000);
    assert_eq!(view.wide(136), span.text as u64);
    assert_eq!(view.wide(144), 0);
    assert_eq!(view.wide(152), span.text as u64);
    assert_eq!(view.word(160), 5);
    assert_eq!(view.word(164), 5);
    assert_eq!(view.word(168), 1);
    assert_eq!(&image.bytes[176..182], b"__text");
    assert_eq!(&image.bytes[192..198], b"__TEXT");
    assert_eq!(view.wide(208), 0x1_0000_0000 + 1024);
    assert_eq!(view.wide(216), code.len() as u64);
    assert_eq!(view.word(224), 1024);
    assert_eq!(view.word(228), 2);
    assert_eq!(view.word(240), 0x8000_0400);
    assert_eq!(&image.bytes[264..274], b"__LINKEDIT");
    let raw = span.total - span.text;
    let mapped = raw.next_multiple_of(16384);
    assert_eq!(view.wide(280), 0x1_0000_0000 + span.text as u64);
    assert_eq!(view.wide(288), mapped as u64);
    assert_eq!(view.wide(296), span.text as u64);
    assert_eq!(view.wide(304), raw as u64);
    assert_eq!(view.word(312), 1);
    assert_eq!(view.word(316), 1);
    assert_eq!(&image.bytes[340..354], b"/usr/lib/dyld\0");
    assert_eq!(view.word(360), 0x1b);
    assert_eq!(view.word(364), 24);
    assert_eq!(view.word(392), 1);
    assert_eq!(view.word(396), 0x000e_0000);
    assert_eq!(view.word(400), 0x000e_0000);
    assert_eq!(view.wide(416), 1024 + entry as u64);
    assert_eq!(view.wide(424), 0);
    assert_eq!(&image.bytes[456..483], b"/usr/lib/libSystem.B.dylib\0");
    assert_eq!(view.word(488), 0x8000_0034);
    assert_eq!(view.word(496), span.text as u32);
    assert_eq!(view.word(500), 56);
    assert_eq!(view.word(504), 0x8000_0033);
    assert_eq!(view.word(512), (span.text + 56) as u32);
    assert_eq!(view.word(516), 8);
    assert_eq!(view.word(528), (span.text + 64) as u32);
    assert_eq!(view.word(532), 1);
    assert_eq!(view.word(536), (span.text + 80) as u32);
    assert_eq!(view.word(540), 16);
    assert_eq!(view.word(544), 0x0b);
    assert_eq!(view.word(556), 1);
    assert_eq!(view.word(560), 1);
    assert_eq!(view.word(564), 0);
    assert_eq!(view.word(568), 1);
    assert_eq!(view.word(572), 0);
    assert_eq!(view.word(632), span.prefix as u32);
    assert_eq!(view.word(636), (span.total - span.prefix) as u32);
    assert!(zero(&image.bytes[640..1024]));
    assert_eq!(&image.bytes[1024..1024 + code.len()], code);
    assert!(zero(&image.bytes[1024 + code.len()..span.text]));
    assert_eq!(view.word(span.text + 4), 32);
    assert_eq!(view.word(span.text + 8), 48);
    assert_eq!(view.word(span.text + 12), 48);
    assert_eq!(view.word(span.text + 20), 1);
    assert_eq!(view.word(span.text + 32), 3);
    assert!(zero(&image.bytes[span.text + 36..span.text + 56]));
    assert!(zero(&image.bytes[span.text + 56..span.text + 64]));
    assert_eq!(view.word(span.text + 64), 1);
    assert_eq!(image.bytes[span.text + 68], 0x0e);
    assert_eq!(image.bytes[span.text + 69], 1);
    assert_eq!(view.wide(span.text + 72), 0x1_0000_0000 + 1024);
    assert_eq!(&image.bytes[span.text + 80..span.text + 89], b"\0_header\0");
    assert!(zero(&image.bytes[span.text + 89..span.text + 96]));
    assert_eq!(view.network(span.prefix), 0xfade_0cc0);
    assert_eq!(
        view.network(span.prefix + 4),
        (span.total - span.prefix) as u32
    );
    assert_eq!(view.network(span.prefix + 8), 1);
    assert_eq!(view.network(span.prefix + 16), 20);
    assert_eq!(view.network(span.prefix + 20), 0xfade_0c02);
    assert_eq!(view.network(span.prefix + 28), 0x0002_0400);
    assert_eq!(view.network(span.prefix + 32), 0x0002_0002);
    assert_eq!(view.network(span.prefix + 36), 96);
    assert_eq!(view.network(span.prefix + 40), 88);
    assert_eq!(view.network(span.prefix + 48), span.count as u32);
    assert_eq!(view.network(span.prefix + 52), span.prefix as u32);
    assert_eq!(
        &image.bytes[span.prefix + 56..span.prefix + 60],
        &[32, 2, 0, 14]
    );
    assert_eq!(view.remote(span.prefix + 92), span.text as u64);
    assert_eq!(view.remote(span.prefix + 100), 1);
    assert_eq!(
        &image.bytes[span.prefix + 108..span.prefix + 116],
        b"simplex\0"
    );
    for (address, file) in [(56usize, 72usize), (128, 144), (280, 296)] {
        assert_eq!(view.wide(address) % 0x4000, 0);
        assert_eq!(view.wide(file) % 0x4000, 0);
    }
    assert_eq!(view.wide(136) % 0x4000, 0);
    assert_eq!(view.wide(64) % 0x4000, 0);
}
