//! By-value checks for §93 and `conformance/stdlib/filesystem/seed-file-mode-text.md`.

use std::collections::BTreeSet;
use std::fmt::Write;
use std::path::PathBuf;

use ken_elaborator::{ElabEnv, NumericLitVal};
use ken_interp::eval::{eval_checked, EvalStore, EvalVal, ListCharIds};
use ken_kernel::Decl;

const MODULE: &str = "Data.Filesystem.ModeText";

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")
}

fn make_store(env: &ElabEnv) -> EvalStore {
    let mut store = EvalStore::for_prelude(&env.prelude_env);
    for (id, literal) in &env.num_values {
        let value = match literal {
            NumericLitVal::Int(n) => EvalVal::from(n.clone()),
            NumericLitVal::Float(f) => EvalVal::Float(*f),
            NumericLitVal::Float32(f) => EvalVal::Float32(*f),
            NumericLitVal::Decimal { coeff, exp } => {
                ken_interp::decimal_value(env.prelude_env.mkdecimalpair_id, coeff.clone(), *exp)
            }
            NumericLitVal::Str(s) => EvalVal::Str(s.clone()),
            NumericLitVal::Bytes(b) => EvalVal::Bytes(b.clone()),
        };
        store.num_values.insert(*id, value);
    }
    store.list_char_ids = Some(ListCharIds {
        nil_id: env.prelude_env.nil_id,
        cons_id: env.prelude_env.cons_id,
    });
    store
}

fn load(source: &str) -> (ElabEnv, EvalStore) {
    let mut env = ElabEnv::new().expect("prelude");
    env.elaborate_module_from_roots(&[root()], MODULE)
        .expect("ModeText roots-loads");
    env.elaborate_file(source).expect("fixture elaborates");
    let store = make_store(&env);
    (env, store)
}

fn eval_bytes(name: &str, env: &ElabEnv, store: &mut EvalStore) -> Vec<u8> {
    let Some(Decl::Transparent { body, ty, .. }) = env.env.lookup(env.globals[name]) else {
        panic!("{name} must be transparent");
    };
    let EvalVal::Bytes(got) = eval_checked(body, ty, &env.env, store)
        .unwrap_or_else(|error| panic!("evaluate {name}: {error:?}"))
    else {
        panic!("{name} must evaluate to Bytes");
    };
    got
}

// Tab and LF frame two unmodified renderer outputs; `none` is the adapter's
// refusal, distinct from a present zero (whose octal rendering is `0`).
const OBSERVER: &str = r#"
import Data.Filesystem.ModeText (ModeBits, mode_bits_from_int, mode_octal, mode_symbolic)

fn observe (kind : FileKind) (input : Int) : Bytes =
  match mode_bits_from_int input {
    None ↦ b"none\n";
    Some mode ↦
      bytes_concat (mode_symbolic kind mode)
        (bytes_concat b"\t" (bytes_concat (mode_octal mode) b"\n"))
  }
"#;

const VECTORS: &[(u16, &str, &str, &str)] = &[
    (0o0000, "KFile", "----------", "0"),
    (0o0001, "KFile", "---------x", "1"),
    (0o0010, "KFile", "------x---", "10"),
    (0o0644, "KFile", "-rw-r--r--", "644"),
    (0o0755, "KFile", "-rwxr-xr-x", "755"),
    (0o1000, "KFile", "---------T", "1000"),
    (0o1755, "KFile", "-rwxr-xr-t", "1755"),
    (0o2000, "KFile", "------S---", "2000"),
    (0o2755, "KFile", "-rwxr-sr-x", "2755"),
    (0o4000, "KFile", "---S------", "4000"),
    (0o4755, "KFile", "-rwsr-xr-x", "4755"),
    (0o6711, "KFile", "-rws--s--x", "6711"),
    (0o7000, "KFile", "---S--S--T", "7000"),
    (0o7777, "KFile", "-rwsrwsrwt", "7777"),
    (0o0755, "KDirectory", "drwxr-xr-x", "755"),
    (0o0755, "KSymlink", "lrwxr-xr-x", "755"),
    (0o0644, "KFifo", "prw-r--r--", "644"),
    (0o0755, "KSocket", "srwxr-xr-x", "755"),
    (0o0660, "KBlockDevice", "brw-rw----", "660"),
    (0o0666, "KCharDevice", "crw-rw-rw-", "666"),
    (0o0755, "KOther", "?rwxr-xr-x", "755"),
];

/// Normative compatibility vectors: the GNU rows and the derived kind
/// cases. By-value observations, not a decoder round-trip. In particular
/// 4000 distinguishes `S` from `s`, and 1755 distinguishes sticky from
/// set-group-ID; 1000 and 0755 also distinguish sticky from group execute.
#[test]
fn mode_text_matches_exact_vectors() {
    let mut source = OBSERVER.to_owned();
    for (i, (n, kind, _, _)) in VECTORS.iter().enumerate() {
        writeln!(
            source,
            "const row_{i} : Bytes = observe FileKind.{kind} ({n} : Int)"
        )
        .expect("write fixture row");
    }
    let (env, mut store) = load(&source);
    let mut mismatches = Vec::new();
    for (i, (n, kind, symbolic, octal)) in VECTORS.iter().enumerate() {
        let got = eval_bytes(&format!("row_{i}"), &env, &mut store);
        let want = format!("{symbolic}\t{octal}\n");
        if got != want.as_bytes() {
            mismatches.push(format!(
                "{kind} {n:04o}: got {:?}, want {want:?}",
                String::from_utf8_lossy(&got)
            ));
        }
    }
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
}

// Independent mask-and-position oracle. It does not call the Ken adapter,
// its readers or its digit code. Rust's octal formatting supplies %a.
fn reference_symbolic(n: u16) -> [u8; 10] {
    let mut output = *b"----------";
    for (i, byte) in b"rwxrwxrwx".iter().copied().enumerate() {
        if n & (0o400 >> i) != 0 {
            output[i + 1] = byte;
        }
    }
    for (mask, column, lower, upper) in [
        (0o4000, 3, b's', b'S'),
        (0o2000, 6, b's', b'S'),
        (0o1000, 9, b't', b'T'),
    ] {
        if n & mask != 0 {
            output[column] = if output[column] == b'x' { lower } else { upper };
        }
    }
    output
}

// Small blocks bound both the recursion and temporary Bytes concatenation;
// block boundaries do not affect which inputs the observer receives.
const BLOCK: u16 = 32;
const BLOCK_OBSERVER: &str = r#"
fn observe_block (fuel : Nat) (n : Int) : Bytes =
  match fuel {
    Zero ↦ b"";
    Suc left ↦
      bytes_concat (observe FileKind.KFile n)
        (observe_block left (add_int n (1 : Int)))
  }

const below : Bytes = observe FileKind.KFile (sub_int (0 : Int) (1 : Int))
const above : Bytes = observe FileKind.KFile (4096 : Int)
"#;

/// Durable range invariant for the metadata adapter: all 4096 legal Int
/// values, and the adjacent refusal on each side. The output is compared
/// against a separately written Rust renderer, not the proved readers.
#[test]
fn metadata_int_adapter_covers_every_twelve_bit_value() {
    let mut source = format!("{OBSERVER}\n{BLOCK_OBSERVER}");
    let count = (0..BLOCK).fold("Zero".to_owned(), |n, _| format!("Suc ({n})"));
    for start in (0..4096).step_by(usize::from(BLOCK)) {
        writeln!(
            source,
            "const block_{start} : Bytes = observe_block ({count}) ({start} : Int)"
        )
        .expect("write block");
    }
    let (env, mut store) = load(&source);
    assert_eq!(eval_bytes("below", &env, &mut store), b"none\n", "-1");
    assert_eq!(eval_bytes("above", &env, &mut store), b"none\n", "4096");
    for start in (0..4096).step_by(usize::from(BLOCK)) {
        let got = eval_bytes(&format!("block_{start}"), &env, &mut store);
        let mut lines = got.split_inclusive(|&b| b == b'\n');
        for n in start..start + BLOCK {
            let symbolic = reference_symbolic(n);
            let octal = format!("\t{n:o}\n");
            let want = [symbolic.as_slice(), octal.as_bytes()].concat();
            assert_eq!(lines.next(), Some(want.as_slice()), "input {n:04o}");
        }
        assert_eq!(lines.next(), None, "extra output after block {start:04o}");
    }
}

/// Durable invariant: compare trusted declaration identities, not a fixed
/// ledger count. Providers are loaded first to isolate the package's delta.
#[test]
fn mode_text_adds_no_trusted_identity() {
    let mut env = ElabEnv::new().expect("prelude");
    let roots = [root()];
    for provider in [
        "Core.Classes.LawfulClasses",
        "Core.Logic.Conjunction",
        "Core.Logic.Transport",
        "Data.Collections.Derived",
        "Data.Collections.List",
        "Data.Numeric.Nat.Arithmetic",
    ] {
        env.elaborate_module_from_roots(&roots, provider)
            .unwrap_or_else(|error| panic!("load {provider}: {error:?}"));
    }
    let before: BTreeSet<_> = env.env.trusted_base().into_iter().collect();
    env.elaborate_module_from_roots(&roots, MODULE)
        .expect("ModeText roots-loads");
    let after: BTreeSet<_> = env.env.trusted_base().into_iter().collect();
    assert_eq!(after, before);
}
