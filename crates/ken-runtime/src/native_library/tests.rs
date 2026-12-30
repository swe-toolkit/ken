use cranelift_object::object::write::{Object, StandardSection, Symbol, SymbolSection};
use cranelift_object::object::{
    Architecture, BinaryFormat, Endianness, SectionKind, SymbolFlags, SymbolKind, SymbolScope,
};

use super::*;

/// One defined or undefined symbol of a test object.
fn symbol(name: &str, section: SymbolSection, scope: SymbolScope) -> Symbol {
    Symbol {
        name: name.as_bytes().to_vec(),
        value: 0,
        size: 0,
        kind: SymbolKind::Text,
        scope,
        weak: false,
        section,
        flags: SymbolFlags::None,
    }
}

/// An object that defines `name` and uses `malloc`, then what `change` adds.
fn object(name: &str, change: impl FnOnce(&mut Object<'_>)) -> (String, Vec<u8>) {
    let mut object = Object::new(BinaryFormat::Elf, Architecture::X86_64, Endianness::Little);
    let text = object.section_id(StandardSection::Text);
    object.append_section_data(text, &[0xc3], 1);
    object.add_symbol(symbol(
        name,
        SymbolSection::Section(text),
        SymbolScope::Dynamic,
    ));
    object.add_symbol(symbol(
        "malloc",
        SymbolSection::Undefined,
        SymbolScope::Unknown,
    ));
    let data = object.section_id(StandardSection::ReadOnlyData);
    object.append_section_data(data, b"read", 1);
    change(&mut object);
    (name.to_string(), object.write().unwrap())
}

fn section(
    name: &'static str,
    kind: SectionKind,
    data: &'static [u8],
) -> impl FnOnce(&mut Object<'_>) {
    move |object| {
        let section = object.add_section(Vec::new(), name.as_bytes().to_vec(), kind);
        object.append_section_data(section, data, 1);
    }
}

fn refusal(objects: Vec<(String, Vec<u8>)>) -> String {
    build_library_archive(objects, &BTreeSet::new())
        .unwrap_err()
        .to_string()
}

/// Promise class: durable invariant. MEASURED: an archive of objects in any order,
/// with an odd length among them, reads back with both names, and equal objects give
/// equal octets. GAP: that a linker resolves through its symbol table, which the
/// library test of `ken-cli` shows.
#[test]
fn an_archive_reads_back_with_its_exports() {
    let odd = |(name, mut object): (String, Vec<u8>)| {
        if object.len() % 2 == 0 {
            object.push(0);
        }
        (name, object)
    };
    let objects = || vec![odd(object("b", |_| {})), object("a", |_| {})];
    let archive = build_library_archive(objects(), &BTreeSet::new()).unwrap();
    let mut reversed = objects();
    reversed.reverse();
    assert_eq!(
        archive,
        build_library_archive(reversed, &BTreeSet::new()).unwrap()
    );
    let read = ArchiveFile::parse(&archive[..]).unwrap();
    let symbols = read
        .symbols()
        .unwrap()
        .unwrap()
        .map(|symbol| {
            let symbol = symbol.unwrap();
            let member = read.member(symbol.offset()).unwrap();
            (symbol.name().to_vec(), member.name().to_vec())
        })
        .collect::<Vec<_>>();
    assert_eq!(
        symbols,
        [
            (b"a".to_vec(), b"0.o".to_vec()),
            (b"b".to_vec(), b"1.o".to_vec())
        ]
    );
}

/// Promise class: durable invariant. MEASURED: each change of one accepted object is
/// refused, and by its own words. CLAIMED: an archive that breaks section 5 of the
/// contract is never returned.
#[test]
fn every_object_that_the_contract_does_not_allow_is_refused() {
    assert!(build_library_archive(vec![object("a", |_| {})], &BTreeSet::new()).is_ok());
    let undefined = |name: &'static str| {
        move |object: &mut Object<'_>| {
            object.add_symbol(symbol(name, SymbolSection::Undefined, SymbolScope::Unknown));
        }
    };
    let global = |object: &mut Object<'_>| {
        let text = object.section_id(StandardSection::Text);
        object.add_symbol(symbol(
            "main",
            SymbolSection::Section(text),
            SymbolScope::Dynamic,
        ));
    };
    let common = |object: &mut Object<'_>| {
        let mut common = symbol("shared", SymbolSection::Undefined, SymbolScope::Dynamic);
        common.kind = SymbolKind::Data;
        object.add_common_symbol(common, 8, 8);
    };
    for (expected, object) in [
        ("main is Global", object("a", global)),
        (
            "ken_host_dispatch_v1 is not in the import set",
            object("a", undefined("ken_host_dispatch_v1")),
        ),
        (
            "ken_selected_call_v1_issue is not in the import set",
            object("a", undefined("ken_selected_call_v1_issue")),
        ),
        ("shared is a common symbol", object("a", common)),
        (
            "section .data is writable",
            object("a", section(".data", SectionKind::Data, b"1")),
        ),
        (
            "section .tdata is writable",
            object("a", section(".tdata", SectionKind::Tls, b"1")),
        ),
        (
            "section .init_array runs code",
            object("a", section(".init_array", SectionKind::Data, b"12345678")),
        ),
        (
            "section .ctors runs code",
            object("a", section(".ctors", SectionKind::ReadOnlyData, b"1")),
        ),
    ] {
        let refusal = refusal(vec![object]);
        assert!(refusal.contains(expected), "{expected:?}: {refusal}");
    }
    let twice = refusal(vec![object("a", |_| {}), object("a", |_| {})]);
    assert!(twice.contains("one export is named twice"), "{twice}");
    let (_, other) = object("b", |_| {});
    let wrong = refusal(vec![("a".to_string(), other)]);
    assert!(wrong.contains("b is Global"), "{wrong}");
    let (_, local) = object("a", |_| {});
    let again = check_library_archive(
        &write_archive(&[("a".into(), local.clone()), ("b".into(), local)]).unwrap(),
        &["a", "b"],
        &BTreeSet::new(),
    );
    assert!(again.unwrap_err().contains("a is defined twice"));
}

/// Promise class: durable invariant. MEASURED: an object leaves the name of a library's
/// function undefined; the archive is accepted if that name is given as one of a library
/// and refused if another one is. CLAIMED: an archive names nothing of a library with
/// which it was not built. GAP: that the given names are those of the listed libraries,
/// which `rt_native_library_uses_another` shows.
#[test]
fn a_name_may_be_left_to_a_library_that_is_given() {
    let calls = || {
        vec![object("a", |object: &mut Object<'_>| {
            let other = symbol("other", SymbolSection::Undefined, SymbolScope::Unknown);
            object.add_symbol(other);
        })]
    };
    let archive = build_library_archive(calls(), &BTreeSet::from(["other"])).unwrap();
    let given = |names: &[&'static str]| names.iter().copied().collect::<BTreeSet<_>>();
    assert!(check_library_archive(&archive, &["a"], &given(&["more", "other"])).is_ok());
    for names in [given(&[]), given(&["more"])] {
        let refused = check_library_archive(&archive, &["a"], &names).unwrap_err();
        assert!(
            refused.contains("other is not in the import set"),
            "{refused}"
        );
    }
}
