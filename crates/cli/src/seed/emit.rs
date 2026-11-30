use crate::relocate;
use object::write::{MachOBuildVersion, Mangling, Object, StandardSection, Symbol, SymbolSection};
use object::{
    Architecture, BinaryFormat, Endianness, SectionKind, SymbolFlags, SymbolKind, SymbolScope,
};
use simplex_object::{Artifact, Format};
use std::error::Error;

fn create(format: Format) -> Object<'static> {
    let (binary, arch) = match format {
        Format::Elf => (BinaryFormat::Elf, Architecture::X86_64),
        Format::Portable => (BinaryFormat::Coff, Architecture::X86_64),
        Format::Mach => (BinaryFormat::MachO, Architecture::Aarch64),
    };
    let mut object = Object::new(binary, arch, Endianness::Little);
    object.set_mangling(Mangling::None);
    match format {
        Format::Mach => {
            let mut version = MachOBuildVersion::default();
            version.platform = object::macho::PLATFORM_MACOS;
            version.minos = 11 << 16;
            object.set_macho_build_version(version);
        }
        Format::Elf => {
            object.add_section(Vec::new(), b".note.GNU-stack".to_vec(), SectionKind::Other);
        }
        Format::Portable => {}
    }
    object
}

fn define(object: &mut Object<'_>, item: &simplex_object::Symbol) {
    let (section, kind) = match item.code {
        true => (StandardSection::Text, SymbolKind::Text),
        false => (StandardSection::ReadOnlyData, SymbolKind::Data),
    };
    let section = object.section_id(section);
    object.add_symbol(Symbol {
        name: item.name.as_bytes().to_vec(),
        value: item.offset,
        size: item.size,
        kind,
        scope: if item.exported {
            SymbolScope::Linkage
        } else {
            SymbolScope::Compilation
        },
        weak: false,
        section: SymbolSection::Section(section),
        flags: SymbolFlags::None,
    });
}

pub(super) fn encode(artifact: &Artifact) -> Result<Vec<u8>, Box<dyn Error>> {
    if !artifact.imports.is_empty() {
        return Err(format!("scanner requires external symbols: {:?}", artifact.imports).into());
    }
    let mut object = create(artifact.format);
    let code = object.section_id(StandardSection::Text);
    let data = object.section_id(StandardSection::ReadOnlyData);
    object.append_section_data(code, &artifact.code, 16);
    object.append_section_data(data, &artifact.data, 8);
    for item in &artifact.symbols {
        define(&mut object, item);
    }
    for patch in &artifact.relocations {
        relocate::apply(&mut object, code, patch)?;
    }
    Ok(object.write()?)
}
