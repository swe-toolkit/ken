//! The conversions between `Int` and `BinNat` in `Data.Numeric.Binary`.
//!
//! No law relates `int_to_bin` to its number, because `div_int` and `mod_int`
//! have none, so each row here is run by the interpreter. A `BinNat` is
//! decoded from its constructors and compared with a number that Rust holds.
//! Every case of `conformance/stdlib/binary/seed-int-binary-conversion.md` is
//! among the rows.

use std::path::PathBuf;

use ken_elaborator::{ElabEnv, NumericLitVal};
use ken_interp::eval::{eval_checked, EvalStore, EvalVal};
use ken_kernel::Decl;

const MODULE: &str = "Data.Numeric.Binary";

/// The numbers of 64 bits that the round trip is tested on.
const NUMBERS: [u128; 6] = [0, 1, (1 << 39) - 1, 1 << 53, 1 << 63, (1 << 64) - 1];

fn load(env: &mut ElabEnv, module: &str) {
    let catalog = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
    env.elaborate_module_from_roots(&[catalog], module)
        .unwrap_or_else(|error| panic!("{module} must load from the catalog: {error:?}"));
}

/// Runs `terms`, all of the type `ty`, in a client that names three widths.
fn run<T>(ty: &str, terms: &[String], decode: impl Fn(&ElabEnv, &EvalVal) -> T) -> Vec<T> {
    let mut env = ElabEnv::new().expect("base environment");
    load(&mut env, MODULE);
    let mut client = String::from(
        r#"
import Data.Numeric.Binary (BinNat, BinPos, BinZero, BinOf, PosOne, PosBit, bin_to_int, int_to_bin, nat_of_bin)

const w3 : Nat = nat_of_bin (BinOf (PosBit True PosOne))

const w39 : Nat = nat_of_bin (BinOf (PosBit True (PosBit True (PosBit True (PosBit False (PosBit False PosOne))))))

const w64 : Nat = nat_of_bin (BinOf (PosBit False (PosBit False (PosBit False (PosBit False (PosBit False (PosBit False PosOne)))))))
"#,
    );
    for (index, term) in terms.iter().enumerate() {
        client.push_str(&format!("\nconst row_{index} : {ty} = {term}\n"));
    }
    env.elaborate_file(&client).expect("the client checks");
    let mut store = EvalStore::for_prelude(&env.prelude_env);
    for (id, value) in &env.num_values {
        if let NumericLitVal::Int(number) = value {
            store.num_values.insert(*id, EvalVal::from(number.clone()));
        }
    }
    (0..terms.len())
        .map(|index| {
            let id = env.globals[&format!("row_{index}")];
            let Some(Decl::Transparent { body, ty, .. }) = env.env.lookup(id) else {
                panic!("row_{index} has a body");
            };
            let value = eval_checked(body, ty, &env.env, &mut store).expect("the row runs");
            decode(&env, &value)
        })
        .collect()
}

/// The constructor of `value`, without its module, and its fields.
fn constructor<'v>(env: &ElabEnv, value: &'v EvalVal) -> (&'static str, &'v [EvalVal]) {
    let EvalVal::Ctor { id, args } = value else {
        panic!("not a constructor: {value:?}");
    };
    let name = ["True", "False", "BinZero", "BinOf", "PosOne", "PosBit"]
        .into_iter()
        .find(|name| {
            [name.to_string(), format!("{MODULE}.{name}")]
                .iter()
                .any(|key| env.globals.get(key) == Some(id))
        })
        .unwrap_or_else(|| panic!("an unexpected constructor: {value:?}"));
    (name, &args[..])
}

/// A `Bool` is a constructor where the program writes one, and a scalar where
/// a primitive such as `eq_int` returns it.
fn truth(env: &ElabEnv, value: &EvalVal) -> bool {
    if let EvalVal::Bool(answer) = value {
        return *answer;
    }
    match constructor(env, value) {
        ("True", []) => true,
        ("False", []) => false,
        other => panic!("not a Bool: {other:?}"),
    }
}

/// The bits of a `BinNat`, the lowest first. The highest is always a 1, so a
/// number has one list of bits.
fn bits(env: &ElabEnv, value: &EvalVal) -> Vec<u8> {
    let (mut name, mut fields) = constructor(env, value);
    let mut found = Vec::new();
    loop {
        match (name, fields) {
            ("BinZero", []) => return found,
            ("BinOf", [positive]) => (name, fields) = constructor(env, positive),
            ("PosOne", []) => {
                found.push(1);
                return found;
            }
            ("PosBit", [low, high]) => {
                found.push(truth(env, low).into());
                (name, fields) = constructor(env, high);
            }
            other => panic!("not a BinNat: {other:?}"),
        }
    }
}

/// The bits of `number` as Rust computes them, the lowest first.
fn expected_bits(mut number: u128) -> Vec<u8> {
    let mut found = Vec::new();
    while number > 0 {
        found.push((number & 1) as u8);
        number >>= 1;
    }
    found
}

/// Promise class: durable invariant. MEASURED: at 64 bits each number gives
/// its own bits, comes back from them as itself, and does not come back as
/// its successor. CLAIMED: a number of at most 64 bits survives the round
/// trip. THE GAP: the numbers are chosen, not all.
#[test]
fn numbers_of_64_bits_survive_the_round_trip() {
    let there = NUMBERS.map(|number| format!("int_to_bin w64 {number}"));
    assert_eq!(run("BinNat", &there, bits), NUMBERS.map(expected_bits));
    let back = |step: u128| {
        NUMBERS.map(|number| {
            format!(
                "eq_int (bin_to_int (int_to_bin w64 {number})) {}",
                number + step
            )
        })
    };
    assert_eq!(run("Bool", &back(0), truth), [true; 6]);
    assert_eq!(run("Bool", &back(1), truth), [false; 6]);
}

/// Promise class: durable invariant. The carrier is spelled out, so
/// `bin_to_int` is observed without `int_to_bin`.
#[test]
fn bin_to_int_gives_the_value_of_each_carrier() {
    let rows = [
        "eq_int (bin_to_int BinZero) 0",
        "eq_int (bin_to_int (BinOf PosOne)) 1",
        "eq_int (bin_to_int (BinOf (PosBit False (PosBit True PosOne)))) 6",
        "eq_int (bin_to_int (BinOf (PosBit True (PosBit False (PosBit True PosOne))))) 13",
    ]
    .map(String::from);
    assert_eq!(run("Bool", &rows, truth), [true; 4]);
}

/// Promise class: durable invariant. A number wider than `bits` keeps its low
/// bits, without leading zeros, and a negative number gives zero.
#[test]
fn higher_bits_are_dropped_and_a_negative_number_is_zero() {
    let rows = [
        ("int_to_bin w3 11", 3),
        ("int_to_bin w3 9", 1),
        ("int_to_bin w3 14", 6),
        ("int_to_bin w39 549755813888", 0),
        ("int_to_bin w39 549755813889", 1),
        ("int_to_bin Zero 18446744073709551615", 0),
        ("int_to_bin w64 (sub_int 0 1)", 0),
        ("int_to_bin w64 (sub_int 0 2)", 0),
    ];
    let found = run("BinNat", &rows.map(|(term, _)| term.to_string()), bits);
    assert_eq!(found, rows.map(|(_, number)| expected_bits(number)));
}

/// Promise class: durable invariant. The package adds nothing to the trusted
/// base of the packages it imports.
#[test]
fn the_package_adds_nothing_to_the_trusted_base() {
    let mut env = ElabEnv::new().expect("base environment");
    for imported in [
        "Core.Logic.Transport",
        "Core.Classes.LawfulClasses",
        "Data.Numeric.Nat.Arithmetic",
        "Data.Numeric.Nat.Order",
    ] {
        load(&mut env, imported);
    }
    let before = env.env.trusted_base();
    load(&mut env, MODULE);
    assert_eq!(before, env.env.trusted_base());
}
