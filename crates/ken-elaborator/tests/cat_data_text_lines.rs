//! Checked clients for `spec/50-stdlib/77-text-lines.md`, the byte lines and
//! words package `Data.Text.Lines`.
//!
//! The seed `conformance/stdlib/text/seed-text-lines.md` is run as written:
//! each section's Ken fence is selected by the section's own heading, never by
//! position in the file. The seed's value rows are evaluated with the
//! interpreter, because the byte views are opaque to kernel conversion and a
//! closed `Refl` over a literal `Bytes` view would test that opacity instead
//! of the rows.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ken_elaborator::{ElabEnv, NumericLitVal};
use ken_interp::eval::{apply, eval_checked, EvalStore, EvalVal, ListCharIds};
use ken_kernel::{Decl, GlobalId, Term};

const MODULE: &str = "Data.Text.Lines";
const SEED: &str = include_str!("../../../conformance/stdlib/text/seed-text-lines.md");
const VALUES_HEADING: &str = "Evaluated inputs";
const CLIENTS_HEADING: &str = "stdlib/text/lines-completion-law-clients";
const TAIL_HEADING: &str = "stdlib/text/lines-tail-chunked";

/// The public operations and laws of §77 that are checked definitions.
const PUBLIC_DEFINITIONS: [&str; 30] = [
    "counts_zero",
    "counts_lines",
    "counts_words",
    "counts_bytes_seen",
    "count_step",
    "count_list",
    "count_bytes",
    "split_lines",
    "lines",
    "head_list",
    "head_bytes",
    "head_step",
    "tail_list",
    "tail_bytes",
    "tail_start",
    "tail_step",
    "tail_finish",
    "split_fields",
    "join_fields",
    "fields",
    "is_newline",
    "is_ascii_space",
    "lines_concat",
    "line_count_newlines",
    "count_chunked",
    "head_chunked",
    "tail_chunked",
    "tail_bounded",
    "fields_join",
    "fields_select",
];

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")
}

/// The modules `Lines` imports, loaded first so that the trust comparison
/// isolates what `Lines` itself adds.
fn providers() -> ElabEnv {
    let mut env = ElabEnv::new().expect("compiler base");
    for provider in [
        "Core.Classes.LawfulClasses",
        "Core.Logic.Transport",
        "Data.Collections.List",
        "Data.Numeric.Nat.Arithmetic",
        "Data.Numeric.Nat.Order",
        "Data.Collections.Derived",
        "Data.Binary.BytesPrimitiveContracts",
    ] {
        env.elaborate_module_from_roots(&[root()], provider)
            .unwrap_or_else(|error| panic!("provider {provider} roots-loads: {error:?}"));
    }
    env
}

fn loaded() -> ElabEnv {
    let mut env = providers();
    env.elaborate_module_from_roots(&[root()], MODULE)
        .expect("Lines roots-loads");
    env
}

/// The single Ken fence of the seed section whose `##` heading is `heading`.
fn fence(heading: &str) -> &'static str {
    let marker = format!("\n## {heading}\n");
    let start = SEED
        .find(&marker)
        .unwrap_or_else(|| panic!("seed has a `{heading}` section"))
        + marker.len();
    let section = match SEED[start..].find("\n## ") {
        Some(end) => &SEED[start..start + end],
        None => &SEED[start..],
    };
    let blocks: Vec<&'static str> = section
        .split("\n```ken\n")
        .skip(1)
        .map(|part| {
            part.split_once("\n```")
                .expect("Ken fence has closing delimiter")
                .0
        })
        .collect();
    assert_eq!(blocks.len(), 1, "`{heading}` carries one Ken fence");
    blocks[0]
}

fn owned(env: &ElabEnv, name: &str) -> GlobalId {
    env.globals[&format!("{MODULE}.{name}")]
}

fn lit_to_eval(value: &NumericLitVal, mkdecimalpair_id: GlobalId) -> EvalVal {
    match value {
        NumericLitVal::Int(n) => EvalVal::from(n.clone()),
        NumericLitVal::Float(f) => EvalVal::Float(*f),
        NumericLitVal::Float32(f) => EvalVal::Float32(*f),
        NumericLitVal::Decimal { coeff, exp } => {
            ken_interp::decimal_value(mkdecimalpair_id, coeff.clone(), *exp)
        }
        NumericLitVal::Str(s) => EvalVal::Str(s.clone()),
        NumericLitVal::Bytes(b) => EvalVal::Bytes(b.clone()),
    }
}

fn make_store(env: &ElabEnv) -> EvalStore {
    let mut store = EvalStore::new();
    let mkdecimalpair_id = env.prelude_env.mkdecimalpair_id;
    for (id, value) in &env.num_values {
        store
            .num_values
            .insert(*id, lit_to_eval(value, mkdecimalpair_id));
    }
    store.list_char_ids = Some(ListCharIds {
        nil_id: env.prelude_env.nil_id,
        cons_id: env.prelude_env.cons_id,
    });
    store
}

fn eval_id(env: &ElabEnv, store: &mut EvalStore, id: GlobalId, label: &str) -> EvalVal {
    match env.env.lookup(id) {
        Some(Decl::Transparent { body, ty, .. }) => {
            eval_checked(body, ty, &env.env, store).expect("checked body erases")
        }
        other => panic!("`{label}` must be transparent, got {other:?}"),
    }
}

/// A decoded value of one seed row, compared field by field.
#[derive(Debug, PartialEq, Eq)]
enum Row {
    Counts {
        lines: u64,
        words: u64,
        bytes: u64,
        in_word: bool,
    },
    Records(Vec<Vec<u8>>),
    List(Vec<u8>),
    Bytes(Vec<u8>),
    Step(Vec<u8>, u64),
}

fn counts(lines: u64, words: u64, bytes: u64, in_word: bool) -> Row {
    Row::Counts {
        lines,
        words,
        bytes,
        in_word,
    }
}

struct Decoder<'a> {
    env: &'a ElabEnv,
}

impl Decoder<'_> {
    fn ctor<'v>(&self, value: &'v EvalVal, id: GlobalId, label: &str) -> &'v [EvalVal] {
        match value {
            EvalVal::Ctor { id: found, args } if *found == id => args.as_ref().as_slice(),
            other => panic!("expected {label}, got {other:?}"),
        }
    }

    fn nat(&self, value: &EvalVal) -> u64 {
        let prelude = &self.env.prelude_env;
        match value {
            EvalVal::Ctor { id, args } if *id == prelude.zero_id && args.is_empty() => 0,
            EvalVal::Ctor { id, args } if *id == prelude.suc_id && args.len() == 1 => {
                1 + self.nat(&args[0])
            }
            other => panic!("expected Nat, got {other:?}"),
        }
    }

    fn bool(&self, value: &EvalVal) -> bool {
        match value {
            EvalVal::Bool(value) => *value,
            EvalVal::Ctor { id, args } if *id == self.env.globals["True"] && args.is_empty() => {
                true
            }
            EvalVal::Ctor { id, args } if *id == self.env.globals["False"] && args.is_empty() => {
                false
            }
            other => panic!("expected Bool, got {other:?}"),
        }
    }

    fn byte(&self, value: &EvalVal) -> u8 {
        match value {
            EvalVal::Int(n) => u8::try_from(*n).expect("UInt8 value in range"),
            other => panic!("expected UInt8, got {other:?}"),
        }
    }

    /// The elements of a built-in `List`, whatever parameters the constructor
    /// carries: `Cons` ends with its head and tail.
    fn list<'v>(&self, value: &'v EvalVal) -> Vec<&'v EvalVal> {
        let prelude = &self.env.prelude_env;
        let mut items = Vec::new();
        let mut cursor = value;
        loop {
            match cursor {
                EvalVal::Ctor { id, .. } if *id == prelude.nil_id => return items,
                EvalVal::Ctor { id, args } if *id == prelude.cons_id && args.len() >= 2 => {
                    items.push(&args[args.len() - 2]);
                    cursor = &args[args.len() - 1];
                }
                other => panic!("expected List, got {other:?}"),
            }
        }
    }

    fn bytes_list(&self, value: &EvalVal) -> Vec<u8> {
        self.list(value)
            .into_iter()
            .map(|item| self.byte(item))
            .collect()
    }

    fn counts(&self, value: &EvalVal) -> Row {
        let fields = self.ctor(value, owned(self.env, "MkCounts"), "MkCounts");
        let fields = &fields[fields.len() - 4..];
        counts(
            self.nat(&fields[0]),
            self.nat(&fields[1]),
            self.nat(&fields[2]),
            self.bool(&fields[3]),
        )
    }

    fn step(&self, value: &EvalVal) -> Row {
        let fields = self.ctor(value, owned(self.env, "MkHeadStep"), "MkHeadStep");
        let fields = &fields[fields.len() - 2..];
        Row::Step(self.bytes_list(&fields[0]), self.nat(&fields[1]))
    }

    fn decode(&self, value: &EvalVal, shape: &Row) -> Row {
        match shape {
            Row::Counts { .. } => self.counts(value),
            Row::Records(_) => Row::Records(
                self.list(value)
                    .into_iter()
                    .map(|record| self.bytes_list(record))
                    .collect(),
            ),
            Row::List(_) => Row::List(self.bytes_list(value)),
            Row::Bytes(_) => match value {
                EvalVal::Bytes(bytes) => Row::Bytes(bytes.clone()),
                other => panic!("expected Bytes, got {other:?}"),
            },
            Row::Step(..) => self.step(value),
        }
    }
}

/// The seed's evaluated inputs, elaborated after the package.
fn seed_values() -> ElabEnv {
    let mut env = loaded();
    env.elaborate_file(fence(VALUES_HEADING))
        .expect("the seed's evaluated inputs elaborate");
    env
}

fn evaluate(env: &ElabEnv, store: &mut EvalStore, name: &str, shape: &Row) -> Row {
    let id = *env
        .globals
        .get(name)
        .unwrap_or_else(|| panic!("seed value `{name}` is defined"));
    let value = eval_id(env, store, id, name);
    Decoder { env }.decode(&value, shape)
}

fn cites(env: &ElabEnv, client: &str, law: &str) {
    let (_, body) = env
        .env
        .transparent_body(env.globals[client])
        .expect("checked client body");
    let owner = owned(env, law);
    let mut pending = vec![&body];
    while let Some(term) = pending.pop() {
        if matches!(term, Term::Const { id, .. } if *id == owner) {
            return;
        }
        pending.extend(term.children());
    }
    panic!("{client} must cite the owned {law} Const");
}

/// Source: §77.5 and the frame's AC-3. Promise class: durable invariant.
/// MEASURED: loading Lines after its import closure leaves the
/// `trusted_base()` identity set equal; each public operation and law is a
/// Transparent declaration owned by the loaded module, the three public data
/// types are owned by it, and their constructors resolve under its name.
/// CLAIMED: the operations and the ten laws are checked definitions that add
/// no trusted identity.
/// THE GAP: this fixes neither the inherited provider trust nor an export
/// count; extra private helpers or proof refactors stay green. A new trusted
/// identity, a postulated law, or a missing public name is breaking.
#[test]
fn exact_trust_and_owned_public_api() {
    let mut env = providers();
    let before = env.env.trusted_base().into_iter().collect::<BTreeSet<_>>();
    assert!(!before.is_empty(), "providers inherit a nonempty trust set");
    let loaded = env
        .elaborate_module_from_roots(&[root()], MODULE)
        .expect("Lines roots-loads");
    let after = env.env.trusted_base().into_iter().collect::<BTreeSet<_>>();
    eprintln!(
        "Lines trusted GlobalIds: {} -> {}",
        before.len(),
        after.len()
    );
    assert_eq!(before, after, "Lines adds no trusted GlobalIds");
    for name in PUBLIC_DEFINITIONS
        .iter()
        .copied()
        .chain(["head_prefix", "tail_suffix"])
    {
        let id = owned(&env, name);
        assert!(loaded.contains(&id), "Lines owns {name}");
        assert!(
            matches!(env.env.lookup(id), Some(Decl::Transparent { .. })),
            "{name} is a checked Transparent declaration"
        );
    }
    for name in ["Counts", "HeadStep", "TailState"] {
        assert!(loaded.contains(&owned(&env, name)), "Lines owns {name}");
    }
    for name in ["MkCounts", "MkHeadStep", "MkTailState"] {
        assert!(
            env.globals.contains_key(&format!("{MODULE}.{name}")),
            "Lines exports constructor {name}"
        );
    }
}

/// Source: seed cases `lines-count-chunked`, `lines-records-and-head` and
/// `lines-head-chunked`, through the seed's evaluated inputs and table.
/// Promise class: durable invariant.
/// MEASURED: every evaluated value except the reset control equals its table
/// row field by field: the counts with their flag, the records with each
/// terminating LF, the head bytes, and each step's emission and allowance.
/// CLAIMED: whole and chunked counting agree on `"a bc\n"`, an empty chunk
/// is not a separator, records keep their LF and an unterminated tail, the
/// head stops after its `n`-th LF, and the step emits through the LF that
/// exhausts the allowance and nothing after it.
/// THE GAP: finite rows check outputs, not the generic laws, which the
/// kernel checks in the package. Dropping an LF, adding an empty record,
/// emitting past the quota or resetting the flag at a chunk is breaking.
#[test]
fn seed_value_rows_match_table() {
    let env = seed_values();
    let mut store = make_store(&env);
    let rows = [
        ("whole", counts(1, 2, 5, false)),
        ("split_count", counts(1, 2, 5, false)),
        ("empty_chunk_count", counts(1, 2, 5, false)),
        ("first", counts(0, 2, 3, true)),
        ("counted_tail", counts(1, 2, 3, true)),
        ("counted_binary", counts(1, 2, 9, true)),
        ("empty_records", Row::Records(vec![])),
        (
            "adjacent_records",
            Row::Records(vec![b"\n".to_vec(), b"\n".to_vec()]),
        ),
        (
            "crlf_records",
            Row::Records(vec![b"a\r\n".to_vec(), b"b".to_vec()]),
        ),
        (
            "tail_records",
            Row::Records(vec![b"a\n".to_vec(), b"b".to_vec()]),
        ),
        ("head_zero", Row::Bytes(b"".to_vec())),
        ("head_one", Row::Bytes(b"a\n".to_vec())),
        ("head_one_with_tail", Row::Bytes(b"a\n".to_vec())),
        ("head_oversized", Row::Bytes(b"a\nb".to_vec())),
        ("step_first", Row::Step(b"ab".to_vec(), 1)),
        ("step_second", Row::Step(b"c\n".to_vec(), 0)),
        ("step_exhausted", Row::Step(b"".to_vec(), 0)),
        ("joined_head", Row::List(b"abc\n".to_vec())),
        ("whole_head", Row::List(b"abc\n".to_vec())),
        ("step_tail", Row::Step(b"ab\nc".to_vec(), 1)),
        ("step_empty", Row::Step(b"".to_vec(), 1)),
    ];
    let mut mismatches = Vec::new();
    for (name, expected) in &rows {
        let actual = evaluate(&env, &mut store, name, expected);
        if &actual != expected {
            mismatches.push(format!("{name}: {actual:?}, expected {expected:?}"));
        }
    }
    assert!(
        mismatches.is_empty(),
        "seed rows disagree:\n{}",
        mismatches.join("\n")
    );
}

/// Source: seed case `lines-count-chunked`, its negative control.
/// Promise class: durable invariant.
/// MEASURED: `reset_count`, which clears only the in-word flag before the
/// second chunk, evaluates to `MkCounts 1 3 5 False`, and differs from the
/// positive expectation `MkCounts 1 2 5 False` in the word count and in no
/// other field.
/// CLAIMED: the carried flag is what keeps a chunk boundary from splitting a
/// word, so a counter that reset it would count a third word.
/// THE GAP: the control is required to evaluate; an elaboration or
/// evaluation failure panics here instead of counting as a disagreement. A
/// control that agreed with the positive row, or that differed in another
/// field, is breaking.
#[test]
fn seed_reset_flag_control_disagrees_on_words_alone() {
    let env = seed_values();
    let mut store = make_store(&env);
    let positive = counts(1, 2, 5, false);
    let control = evaluate(&env, &mut store, "reset_count", &positive);
    assert_eq!(control, counts(1, 3, 5, false), "reset control value");
    match (&control, &positive) {
        (
            Row::Counts {
                lines,
                words,
                bytes,
                in_word,
            },
            Row::Counts {
                lines: positive_lines,
                words: positive_words,
                bytes: positive_bytes,
                in_word: positive_in_word,
            },
        ) => {
            assert_ne!(words, positive_words, "the word counts disagree");
            assert_eq!(
                (lines, bytes, in_word),
                (positive_lines, positive_bytes, positive_in_word),
                "every other field agrees"
            );
        }
        _ => unreachable!("both rows are counts"),
    }
}

/// Source: seed case `lines-classifiers`. Promise class: normative
/// compatibility vector: the two byte sets are the contract (§77.3).
/// MEASURED: applying the package's `is_newline` and `is_ascii_space` to each
/// byte `00` through `FF` yields true exactly on `{0A}` and on
/// `{09, 0A, 0B, 0C, 0D, 20}`.
/// CLAIMED: the classifiers are the C-locale newline and whitespace sets on
/// raw bytes, with NUL, DEL and high bytes as word bytes.
/// THE GAP: none within the byte domain, which is swept exhaustively.
/// Dropping VT or FF, counting CR as LF, or classifying NUL or a high byte as
/// space is breaking.
#[test]
fn seed_classifier_sweep_matches_byte_sets() {
    let env = loaded();
    let mut store = make_store(&env);
    let decoder = Decoder { env: &env };
    let newline = eval_id(&env, &mut store, owned(&env, "is_newline"), "is_newline");
    let space = eval_id(
        &env,
        &mut store,
        owned(&env, "is_ascii_space"),
        "is_ascii_space",
    );
    let mut newline_set = BTreeSet::new();
    let mut space_set = BTreeSet::new();
    for byte in 0..=u8::MAX {
        let argument = || EvalVal::Int(i64::from(byte));
        if decoder.bool(&apply(newline.clone(), argument(), &env.env, &mut store)) {
            newline_set.insert(byte);
        }
        if decoder.bool(&apply(space.clone(), argument(), &env.env, &mut store)) {
            space_set.insert(byte);
        }
    }
    assert_eq!(newline_set, BTreeSet::from([0x0a]), "is_newline true set");
    assert_eq!(
        space_set,
        BTreeSet::from([0x09, 0x0a, 0x0b, 0x0c, 0x0d, 0x20]),
        "is_ascii_space true set"
    );
}

/// Source: seed case `lines-completion-law-clients`. Promise class: durable
/// invariant.
/// MEASURED: the client fence elaborates against the package, and each of
/// its five clients' bodies cites the exact owned law Const.
/// CLAIMED: the five laws are usable at the §77.4 types and binder orders
/// with open arguments, and `head_prefix` returns the full witness.
/// THE GAP: a client that type-checks by unfolding instead of applying the
/// law would not cite it, so the citation is asserted. A change of premise,
/// binder order or result type is breaking.
#[test]
fn seed_law_clients_cite_owned_laws() {
    let mut env = loaded();
    env.elaborate_file(fence(CLIENTS_HEADING))
        .expect("law clients elaborate");
    for (client, law) in [
        ("use_lines_concat", "lines_concat"),
        ("use_line_count_newlines", "line_count_newlines"),
        ("use_count_chunked", "count_chunked"),
        ("use_head_prefix", "head_prefix"),
        ("use_head_chunked", "head_chunked"),
    ] {
        cites(&env, client, law);
    }
}

/// Source: seed case `lines-tail-chunked` and §77.2.3, through the case's own
/// block. Promise class: durable invariant.
/// MEASURED: the block elaborates against the package on its own;
/// `whole_tail` and `split_tail` evaluate to `b"b\nc"`, and the twin
/// `split_tail_without_pending` evaluates to `b"\nc"`, which is unequal to
/// `b"b\nc"`.
/// CLAIMED: the pending partial record carries across a chunk boundary, and
/// a final unterminated record takes one of the `n` slots; a reader that
/// cleared the pending part at a boundary would lose the `b` record.
/// THE GAP: finite rows check outputs, not the generic `tail_chunked` law,
/// which the kernel checks in the package. The twin is required to
/// elaborate and evaluate, so an import or evaluation failure panics here
/// instead of counting as the expected disagreement. A twin that agreed with
/// the positive rows, or a positive row other than `b"b\nc"`, is breaking.
#[test]
fn seed_tail_chunked_rows_and_dropped_pending_twin() {
    let mut env = loaded();
    env.elaborate_file(fence(TAIL_HEADING))
        .expect("the tail-chunked block elaborates");
    let mut store = make_store(&env);
    let positive = Row::List(b"b\nc".to_vec());
    for name in ["whole_tail", "split_tail"] {
        let actual = evaluate(&env, &mut store, name, &positive);
        assert_eq!(actual, positive, "{name}");
    }
    let twin = evaluate(&env, &mut store, "split_tail_without_pending", &positive);
    assert_eq!(twin, Row::List(b"\nc".to_vec()), "twin value");
    assert_ne!(twin, positive, "the twin fails the byte comparison");
}
