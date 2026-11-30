use object::macho::{ARM64_RELOC_BRANCH26, ARM64_RELOC_PAGE21, ARM64_RELOC_PAGEOFF12};
use object::write::{Object, Relocation, SectionId};
use object::{Architecture, RelocationEncoding, RelocationFlags, RelocationKind};
use simplex_object::Fixup;
use std::error::Error;

fn flags(arch: Architecture, kind: Fixup) -> Result<RelocationFlags, Box<dyn Error>> {
    let (opcode, relative) = match (arch, kind) {
        (Architecture::X86_64, Fixup::Call | Fixup::Relative) => {
            return Ok(RelocationFlags::Generic {
                kind: RelocationKind::Relative,
                encoding: RelocationEncoding::Generic,
                size: 32,
            });
        }
        (Architecture::Aarch64, Fixup::Call) => (ARM64_RELOC_BRANCH26, true),
        (Architecture::Aarch64, Fixup::Page) => (ARM64_RELOC_PAGE21, true),
        (Architecture::Aarch64, Fixup::Low { .. }) => (ARM64_RELOC_PAGEOFF12, false),
        _ => return Err(format!("unsupported scanner relocation {kind:?} on {arch:?}").into()),
    };
    Ok(RelocationFlags::MachO {
        r_type: opcode,
        r_pcrel: relative,
        r_length: 2,
    })
}

pub(super) fn apply(
    object: &mut Object<'_>,
    code: SectionId,
    patch: &simplex_object::Relocation,
) -> Result<(), Box<dyn Error>> {
    let symbol = object
        .symbol_id(patch.symbol.as_bytes())
        .ok_or_else(|| format!("unresolved scanner symbol {}", patch.symbol))?;
    object.add_relocation(
        code,
        Relocation {
            offset: patch.offset,
            symbol,
            addend: patch.addend,
            flags: flags(object.architecture(), patch.kind)?,
        },
    )?;
    Ok(())
}
