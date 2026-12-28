//! The static archive of a Ken library
//! (`spec/40-runtime/49-library-artifact-contract.md` sections 4 and 5).
//!
//! One relocatable object for each export, and an archive of nothing but those
//! objects. The archive is read back with the `object` crate, not with the code
//! that wrote it, before anyone gets it.

use std::collections::BTreeSet;

use object::read::archive::ArchiveFile;
use object::{Object, ObjectSection, ObjectSymbol, SectionFlags, SymbolKind};

use crate::object_linker_packaging::{packaging_error, packaging_error_with_cause};
use crate::{ObjectLinkerPackagingError, ObjectLinkerPackagingStage, RuntimeProgram};

/// The calling convention of section 4 with the import set below.
pub const LIBRARY_ABI_PROFILE_ID: &str = "ken-library-static-v0";

/// Every name that an object of this profile may leave undefined, sorted. All of
/// them are defined by the runtime support that a program links anyway. No host
/// dispatch and no selected call is among them.
pub const LIBRARY_IMPORT_SET: [&str; 8] = [
    "free",
    "ken_activation_v1_cstack_pop",
    "ken_activation_v1_cstack_push",
    "ken_activation_v1_cstack_top",
    "ken_activation_v1_loop_head",
    "ken_activation_v1_record_region_capacity",
    "ken_text_v1_nfc",
    "malloc",
];

/// The types that cross the boundary of a library.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LibraryScalar {
    Int,
    Bool,
}

impl LibraryScalar {
    /// The type's spelling in the contract's encodings.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Int => "Int",
            Self::Bool => "Bool",
        }
    }
}

/// `arguments` is not empty: the driver refuses a constant.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LibraryExportShape {
    pub arguments: Vec<LibraryScalar>,
    pub result: LibraryScalar,
}

/// The object of one export. `target` is its declaration in `program`,
/// `native_name` the object's only Global symbol.
pub fn emit_library_export_object(
    program: &RuntimeProgram,
    target: &str,
    native_name: &str,
    shape: &LibraryExportShape,
) -> Result<Vec<u8>, ObjectLinkerPackagingError> {
    crate::cranelift_backend::emit_library_export_object_with_cranelift(
        program,
        target,
        native_name,
        shape,
    )
    .map_err(|error| {
        packaging_error_with_cause(
            ObjectLinkerPackagingStage::ObjectEmission,
            error.cause(),
            "library_export_object",
            error.to_string(),
        )
    })
}

/// The archive that holds `(native name, object)` for each export, in the order
/// of the names. An export may stand only once.
pub fn build_library_archive(
    mut objects: Vec<(String, Vec<u8>)>,
) -> Result<Vec<u8>, ObjectLinkerPackagingError> {
    objects.sort();
    let archive = write_archive(&objects).map_err(refused)?;
    let names = objects
        .iter()
        .map(|(name, _)| name.as_str())
        .collect::<Vec<_>>();
    check_library_archive(&archive, &names).map_err(refused)?;
    Ok(archive)
}

fn refused(reason: String) -> ObjectLinkerPackagingError {
    packaging_error(
        ObjectLinkerPackagingStage::LinkerOrFinalizer,
        "library_archive",
        reason,
    )
}

const MAGIC: &[u8] = b"!<arch>\n";
const HEADER_BYTES: usize = 60;

/// The common `ar` format with the GNU symbol table. Time, user and group are
/// zero, so equal objects give equal octets.
fn write_archive(objects: &[(String, Vec<u8>)]) -> Result<Vec<u8>, String> {
    let too_large = |_| "the archive does not fit 32-bit offsets".to_string();
    let names = objects
        .iter()
        .map(|(name, _)| name.len() + 1)
        .sum::<usize>();
    let mut at = MAGIC.len() + HEADER_BYTES + padded(4 + 4 * objects.len() + names);
    let mut table = u32::try_from(objects.len())
        .map_err(too_large)?
        .to_be_bytes()
        .to_vec();
    for (_, object) in objects {
        table.extend(u32::try_from(at).map_err(too_large)?.to_be_bytes());
        at += HEADER_BYTES + padded(object.len());
    }
    for (name, _) in objects {
        table.extend(name.as_bytes());
        table.push(0);
    }
    let mut archive = MAGIC.to_vec();
    push_member(&mut archive, "/", "0", &table)?;
    for (index, (_, object)) in objects.iter().enumerate() {
        push_member(&mut archive, &format!("{index}.o/"), "100644", object)?;
    }
    Ok(archive)
}

fn padded(bytes: usize) -> usize {
    bytes + bytes % 2
}

fn push_member(archive: &mut Vec<u8>, name: &str, mode: &str, data: &[u8]) -> Result<(), String> {
    let header = format!(
        "{name:<16}{:<12}{:<6}{:<6}{mode:<8}{:<10}`\n",
        0,
        0,
        0,
        data.len()
    );
    if header.len() != HEADER_BYTES {
        return Err(format!("the member {name} does not fit an archive header"));
    }
    archive.extend(header.as_bytes());
    archive.extend(data);
    if data.len() % 2 == 1 {
        archive.push(b'\n');
    }
    Ok(())
}

/// Refuse an archive that section 5 of the contract does not allow. `names` are
/// the derived names of all exports.
pub fn check_library_archive(archive: &[u8], names: &[&str]) -> Result<(), String> {
    let expected = names.iter().copied().collect::<BTreeSet<_>>();
    if expected.len() != names.len() {
        return Err("one export is named twice".to_string());
    }
    let mut defined = BTreeSet::new();
    let mut members = 0;
    for member in ArchiveFile::parse(archive)
        .map_err(|error| error.to_string())?
        .members()
    {
        let member = member.map_err(|error| error.to_string())?;
        let data = member.data(archive).map_err(|error| error.to_string())?;
        members += 1;
        check_library_object(data, &expected, &mut defined)
            .map_err(|reason| format!("{}: {reason}", String::from_utf8_lossy(member.name())))?;
    }
    if members != names.len() {
        return Err(format!("{members} members for {} exports", names.len()));
    }
    match expected.iter().find(|name| !defined.contains(**name)) {
        Some(name) => Err(format!("no member defines {name}")),
        None => Ok(()),
    }
}

fn check_library_object(
    data: &[u8],
    expected: &BTreeSet<&str>,
    defined: &mut BTreeSet<String>,
) -> Result<(), String> {
    let object = object::File::parse(data).map_err(|error| error.to_string())?;
    for symbol in object.symbols() {
        let name = symbol.name().map_err(|error| error.to_string())?;
        if symbol.is_common() {
            return Err(format!("{name} is a common symbol"));
        }
        if symbol.is_undefined() {
            // The first entry of every ELF symbol table is the null symbol.
            if !name.is_empty() && LIBRARY_IMPORT_SET.binary_search(&name).is_err() {
                return Err(format!(
                    "{name} is not in the import set of {LIBRARY_ABI_PROFILE_ID}"
                ));
            }
        } else if symbol.is_global() {
            if !expected.contains(name) || symbol.kind() != SymbolKind::Text {
                return Err(format!(
                    "{name} is Global and not the function of an export"
                ));
            }
            if !defined.insert(name.to_string()) {
                return Err(format!("{name} is defined twice"));
            }
        }
    }
    for section in object.sections() {
        let name = section.name().map_err(|error| error.to_string())?;
        if [".init", ".fini", ".ctors", ".dtors", ".preinit_array"]
            .iter()
            .any(|prefix| name.starts_with(prefix))
        {
            return Err(format!("section {name} runs code at start or exit"));
        }
        let SectionFlags::Elf { sh_flags } = section.flags() else {
            return Err("not an ELF object".to_string());
        };
        let writable = sh_flags & u64::from(object::elf::SHF_WRITE | object::elf::SHF_TLS) != 0;
        if section.size() != 0 && writable {
            return Err(format!("section {name} is writable or thread-local"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
