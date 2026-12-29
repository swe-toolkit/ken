//! LANG-NATIVE-LIBRARY-RECORDS-AND-TYPE-NAMES: the names of the fields of a record or a
//! class are in the package's octets.
//!
//! SOURCE: `spec/40-runtime/46-checked-core-package.md` sections 5.1 and 7;
//! `docs/program/issues/LANG-NATIVE-LIBRARY-RECORDS-AND-TYPE-NAMES.md` AC-5; the
//! Architect's ruling `evt_7dbyssz5crmnx`.

use super::literal_value_tests::{emitted, environment};
use super::native_program_example_exclusion::on_native_stack;
use super::*;

/// The hashes of the plain and of the native package, and the entry that both have.
fn identity(text: &str) -> (u64, u64, Option<Vec<u8>>) {
    let module = environment(text);
    let plain = emitted(&module, false).expect(text);
    let native = emitted(&module, true).expect(text);
    let [first, second] = [&plain, &native].map(|package| {
        let metadata = &package.artifact.semantic.metadata;
        metadata.get(&checked_field_names_v1_key()).cloned()
    });
    assert_eq!(first, second, "{text}");
    (plain.core_semantic_hash, native.core_semantic_hash, first)
}

/// Promise class: durable invariant. MEASURED: a record, a record inside a data type and
/// a class, each beside a twin whose terms are the same and whose fields change places or
/// have another name. CLAIMED: a package in which a name finds another field has another
/// identity. THE GAP: one twin of each kind; FNV-1a does not exclude a collision.
#[test]
fn a_package_with_other_field_names_has_another_identity() {
    on_native_stack(|| {
        let record = "record P { x : Int, y : Int }\nfn f (n : Int) : P = { x = n, y = 0 }\n";
        let inside = format!("{record}data D = MkD P\nfn g (n : Int) : D = MkD (f n)\n");
        let class = "class Two a { left : a; right : a }\n\
                     instance Two Int { left = 1; right = 2 }\n";
        for (text, exchange, rename) in [
            (record, ["x", "y"], ["x", "z"]),
            (&inside, ["x", "y"], ["x", "z"]),
            (class, ["left", "right"], ["left", "middle"]),
        ] {
            let first = identity(text);
            for [one, other] in [exchange, rename] {
                let hold = |text: &str, from: &str, to: &str| {
                    text.replace(&format!(" {from} "), &format!(" {to} "))
                };
                let twin = hold(&hold(&hold(text, one, "held"), other, one), "held", other);
                assert_ne!(twin, text);
                let second = identity(&twin);
                assert_ne!(first.0, second.0, "{twin}: the plain package");
                assert_ne!(first.1, second.1, "{twin}: the native package");
            }
        }
    });
}

/// Promise class: durable invariant. MEASURED: two records and a class declared in two
/// orders. CLAIMED: the order of declarations, which no name of them shows, is no part
/// of the identity (section 7).
#[test]
fn the_order_of_records_is_no_part_of_the_identity() {
    on_native_stack(|| {
        let declared = [
            "record A { x : Int }\n",
            "record B { y : Int }\n",
            "class C a { size : a }\n",
        ];
        let first = identity(&declared.concat());
        assert!(first.2.is_some());
        assert_eq!(
            first,
            identity(&[declared[2], declared[1], declared[0]].concat())
        );
    });
}

/// Promise class: normative compatibility vector (section 5.1): the entry of two records
/// and one class, octet for octet, and none without them, so that such a package keeps
/// the identity that it had before there was an entry. The rows stand by the octets of
/// their symbols, in which the length of a name is before its letters: `Aaa` comes last.
#[test]
fn the_entry_lists_each_record_and_class_by_name() {
    on_native_stack(|| {
        assert_eq!(
            identity("data D = MkD Int\ndef Q = (_ : Int) × Int\n").2,
            None
        );
        let text = "record Aaa { w : Int }\nrecord P { y : Int, x : Int }\nclass C a { size : a }\n";
        let mut expected = b"CheckedFieldNamesV1\0".to_vec();
        let number = |out: &mut Vec<u8>, number: u64| out.extend(number.to_le_bytes());
        number(&mut expected, 3);
        for (symbol, kind, fields) in [
            ("decl:L::C", "class", &["size"][..]),
            ("decl:L::P", "record", &["y", "x"]),
            ("decl:L::Aaa", "record", &["w"]),
        ] {
            for text in [symbol, kind] {
                number(&mut expected, text.len() as u64);
                expected.extend(text.as_bytes());
            }
            number(&mut expected, fields.len() as u64);
            for field in fields {
                number(&mut expected, field.len() as u64);
                expected.extend(field.as_bytes());
            }
        }
        assert_eq!(identity(text).2, Some(expected));
    });
}
