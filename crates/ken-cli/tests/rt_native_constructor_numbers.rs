//! RT-NATIVE-CONSTRUCTOR-NUMBER-FROM-ITS-NAME: native objects that were compiled
//! apart give one constructor one number.
//!
//! **Source.** `docs/program/issues/RT-NATIVE-CONSTRUCTOR-NUMBER-FROM-ITS-NAME.md`,
//! with the canonical octets of `spec/40-runtime/49-library-artifact-contract.md`
//! section 2.2 and the saved names of `spec/40-runtime/46-checked-core-package.md`
//! section 1.3. The third case, a type of a file module, is
//! `spec/40-runtime/49-library-artifact-contract.md` section 3.2.
//!
//! **Promise class.** Normative compatibility vector: a library and the program that
//! links it compare these numbers, so this file makes the preimage itself.
//!
//! **MEASURED:** which numbers stand as eight little-endian octets in the finished
//! objects. **CLAIMED:** a type has its numbers from the package that declares it and
//! from its own names, whatever else the object knows, and a type of the prelude or of a
//! file module has the same ones everywhere. **GAP:** that the octets are the operand of a store or a
//! comparison is not read; a number of 63 bits does not stand there by chance.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::path::Path;
use std::process::Command;

use object::read::archive::ArchiveFile;
use object::{Object, ObjectSection};
use sha2::{Digest, Sha256};

/// What is computed goes through a list of `Three`, so its three constructors are
/// built and told apart at run time.
const THREE: &str = "
data Three = Less Int Three | More Int Three | Done

fn three (left : Nat) (n : Int) : Three = match left {
  Zero ↦ Done;
  Suc less ↦ match leq_int n (0 : Int) {
    True ↦ Less n (three less (add_int n (2 : Int)));
    False ↦ More n (three less (sub_int n (3 : Int))) } }
fn weight (list : Three) : Int = match list {
  Less n rest ↦ sub_int (weight rest) n;
  More n rest ↦ add_int (weight rest) n;
  Done ↦ (0 : Int) }
fn weighed (n : Int) : Int = weight (three (Suc (Suc (Suc Zero))) n)
";

/// Types that stand before `Three`, and are used before it.
const OTHERS: &str = "
data Before = Early Int Before | Late
data Another = Lone Int Another | Double Int Int Another | Neither

fn before (left : Nat) (n : Int) : Before = match left {
  Zero ↦ Late;
  Suc less ↦ Early n (before less (add_int n n)) }
fn early (list : Before) : Int = match list {
  Early n rest ↦ add_int n (early rest);
  Late ↦ (1 : Int) }
fn another (left : Nat) (n : Int) : Another = match left {
  Zero ↦ Neither;
  Suc less ↦ match leq_int n (4 : Int) {
    True ↦ Lone n (another less (add_int n n));
    False ↦ Double n n (another less (sub_int n (1 : Int))) } }
fn alone (list : Another) : Int = match list {
  Lone n rest ↦ add_int n (alone rest);
  Double a b rest ↦ mul_int a (add_int b (alone rest));
  Neither ↦ (2 : Int) }
fn others (n : Int) : Int =
  add_int (early (before (Suc (Suc Zero)) n)) (alone (another (Suc (Suc Zero)) n))
";

/// The same with the prelude's list.
const LISTED: &str = "
fn listed (left : Nat) (n : Int) : List Int = match left {
  Zero ↦ Nil Int;
  Suc less ↦ Cons Int n (listed less (add_int n (1 : Int))) }
fn total (list : List Int) : Int = match list {
  Nil ↦ (0 : Int);
  Cons n rest ↦ add_int n (total rest) }
fn summed (n : Int) : Int = total (listed (Suc (Suc (Suc Zero))) n)
";

/// `enc` of the contract.
fn text(preimage: &mut Vec<u8>, text: &str) {
    preimage.extend((text.len() as u64).to_be_bytes());
    preimage.extend(text.as_bytes());
}

fn symbol(preimage: &mut Vec<u8>, namespace: &str, components: &[&str]) {
    text(preimage, "symbol");
    text(preimage, namespace);
    preimage.extend((components.len() as u64).to_be_bytes());
    for component in components {
        text(preimage, component);
    }
}

fn number(preimage: Vec<u8>) -> u64 {
    let digest = Sha256::digest(preimage);
    u64::from_be_bytes(digest[..8].try_into().unwrap()) & (u64::MAX >> 1)
}

fn preimage(kind: &str) -> Vec<u8> {
    let mut preimage = Vec::new();
    text(&mut preimage, kind);
    preimage.extend(0u64.to_be_bytes());
    preimage
}

/// The number of a constructor of `Three` where `package` declares the type.
fn of_package(package: &str, constructor: &str) -> u64 {
    let mut preimage = preimage("KenConstructorIdentity");
    text(&mut preimage, "source");
    symbol(&mut preimage, "module", &[package]);
    symbol(&mut preimage, "ctor", &["source", "Three", constructor]);
    number(preimage)
}

/// The number of a constructor of `Three` where the file module `Some.Three` declares the
/// type.
fn of_module(constructor: &str) -> u64 {
    let mut preimage = preimage("KenConstructorIdentity");
    text(&mut preimage, "module");
    let constructor = format!("Some.Three.{constructor}");
    let name = ["source", "Some", "Three", "Three", &constructor];
    symbol(&mut preimage, "ctor", &name);
    number(preimage)
}

fn of_prelude(family: &str, constructor: &str) -> u64 {
    let mut preimage = preimage("KenConstructorIdentity");
    text(&mut preimage, "prelude");
    symbol(&mut preimage, "ctor", &["prelude", family, constructor]);
    number(preimage)
}

fn of_field(label: &str) -> u64 {
    let mut preimage = preimage("KenFieldIdentity");
    text(&mut preimage, label);
    number(preimage)
}

const CONSTRUCTORS: [&str; 3] = ["Less", "More", "Done"];

/// The octets of the finished code.
struct Code(Vec<u8>);

impl Code {
    fn of_object(octets: &[u8]) -> Self {
        let object = object::File::parse(octets).unwrap();
        let text = object
            .sections()
            .filter(|section| section.kind() == object::SectionKind::Text)
            .flat_map(|section| section.data().unwrap().to_vec());
        Self(text.collect())
    }

    /// The library that `source` is, under the name of `package`.
    #[track_caller]
    fn of_library(package: &str, source: &str, export: &str) -> Self {
        let directory = tempfile::tempdir().unwrap();
        let module = directory.path().join("catalog/packages/Some");
        std::fs::create_dir_all(&module).unwrap();
        std::fs::write(module.join("Three.ken"), format!("export weighed\n{THREE}")).unwrap();
        let file = directory.path().join(format!("{package}.ken"));
        std::fs::write(&file, source).unwrap();
        let out = directory.path().join("out");
        let mut build = Command::new(env!("CARGO_BIN_EXE_ken"));
        build.args(["native-build", "--library", export]).arg(&file).arg(&out);
        let built = build.output().unwrap();
        assert!(built.status.success(), "{built:?}");
        let octets = std::fs::read(out.join(format!("lib{package}.a"))).unwrap();
        let archive = ArchiveFile::parse(&*octets).unwrap();
        let members = archive.members().map(|member| {
            let member = member.unwrap().data(&*octets).unwrap();
            Self::of_object(member).0
        });
        Self(members.collect::<Vec<_>>().concat())
    }

    fn holds(&self, number: u64) -> bool {
        self.0.windows(8).any(|octets| octets == number.to_le_bytes())
    }

    fn holds_each(&self, numbers: [u64; 3]) -> [bool; 3] {
        numbers.map(|number| self.holds(number))
    }
}

/// `f` over what `parts` declare.
fn library(package: &str, parts: &[&str], body: &str) -> Code {
    let export = format!("pub fn f (n : Int) : Int = {body}\n");
    Code::of_library(package, &format!("{}{export}", parts.concat()), "f")
}

#[test]
fn a_type_has_the_same_numbers_whatever_else_a_library_knows() {
    let numbers = CONSTRUCTORS.map(|constructor| of_package("one", constructor));
    let alone = library("one", &[THREE], "weighed n");
    let after_others = library("one", &[OTHERS, THREE], "add_int (others n) (weighed n)");
    assert_eq!(alone.holds_each(numbers), [true; 3]);
    assert_eq!(after_others.holds_each(numbers), [true; 3]);
}

#[test]
fn a_type_of_another_package_has_other_numbers_and_the_prelude_has_its_own() {
    let list = [of_prelude("List", "Nil"), of_prelude("List", "Cons")];
    for (package, other) in [("one", "two"), ("two", "one")] {
        let both = library(package, &[THREE, LISTED], "add_int (weighed n) (summed n)");
        let of = |package| CONSTRUCTORS.map(|constructor| of_package(package, constructor));
        assert_eq!(both.holds_each(of(package)), [true; 3], "{package}");
        assert_eq!(both.holds_each(of(other)), [false; 3], "{package}");
        assert_eq!(list.map(|number| both.holds(number)), [true; 2], "{package}");
    }
}

/// A record's fields have the numbers of their labels alone: here those of a pair.
#[test]
fn a_field_has_the_number_of_its_label() {
    let pairs = "
fn pairs (left : Nat) (n : Int) : List ((_ : Int) × Int) = match left {
  Zero ↦ Nil ((_ : Int) × Int);
  Suc less ↦ Cons ((_ : Int) × Int) (n, add_int n (7 : Int)) (pairs less (add_int n (1 : Int))) }
fn products (list : List ((_ : Int) × Int)) : Int = match list {
  Nil ↦ (0 : Int);
  Cons pair rest ↦ add_int (mul_int pair.1 pair.2) (products rest) }
";
    let code = library("one", &[pairs], "products (pairs (Suc (Suc (Suc Zero))) n)");
    let labels = ["first", "second"].map(|label| code.holds(of_field(label)));
    assert_eq!(labels, [true; 2]);
}

/// The constructors are exchanged on their way to a program that shares the type if the
/// two sides have other numbers for them, so neither the package nor what else it declares
/// may count.
#[test]
fn a_type_of_a_file_module_has_the_same_numbers_in_two_packages() {
    let import = "import Some.Three (weighed)\n";
    let numbers = CONSTRUCTORS.map(of_module);
    let one = library("one", &[import], "weighed n");
    let two = library("two", &[import, OTHERS], "add_int (others n) (weighed n)");
    for (package, code) in [("one", one), ("two", two)] {
        assert_eq!(code.holds_each(numbers), [true; 3], "{package}");
        let own = CONSTRUCTORS.map(|constructor| of_package(package, constructor));
        assert_eq!(code.holds_each(own), [false; 3], "{package}");
    }
}
