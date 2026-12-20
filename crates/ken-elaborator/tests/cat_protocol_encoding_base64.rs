//! Checked clients for `spec/50-stdlib/73-protocol-encoding.md` §5, the
//! strict Base64 codec in `Protocol.Encoding.Base64`.
//!
//! The canonical vectors and the `TWF=` refusal are the shared block of the
//! seed `conformance/stdlib/protocol-encoding/seed-base64.md`, selected by
//! its case heading and run as written; the twin claims that `TWF=` decodes
//! to `Ma`. The full-alphabet vector pins all 64 symbols of RFC 4648's table.
//! The mutation controls derive every mutant from the shipped package source
//! through the parser's declaration spans.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use ken_elaborator::parser::parse_decls;
use ken_elaborator::{extract_ken_md, Decl as SourceDecl, ElabEnv, ElabError};
use ken_kernel::{Decl, KernelError, Term};

const MODULE: &str = "Protocol.Encoding.Base64";
const PACKAGE: &str = include_str!("../../../catalog/packages/Protocol/Encoding/Base64.ken.md");
const PUBLIC: [&str; 6] = [
    "base64_encode",
    "base64_decode",
    "base64_quanta",
    "base64_decode_encode",
    "base64_encode_length",
    "base64_encode_decode",
];

/// The three Completion laws at the §5.3 statement types, each closed by the
/// owned law. The bodies apply the law, so a client checks only if the law's
/// type is the stated one up to conversion.
const LAW_CLIENTS: &str = r#"
import Protocol.Encoding.Base64
  (base64_encode,
    base64_decode,
    base64_quanta,
    base64_decode_encode,
    base64_encode_length,
    base64_encode_decode)

import Protocol.Encoding.Varint (Octet)

import Data.Collections.List (length)

import Data.Numeric.Nat.Arithmetic (mul)

theorem open_decode_encode (xs : List Octet)
    : Equal (Option (List Octet)) (base64_decode (base64_encode xs)) (Some (List Octet) xs) =
  base64_decode_encode xs

theorem open_encode_length (xs : List Octet)
    : Equal Nat (length Octet (base64_encode xs))
        (mul (Suc (Suc (Suc (Suc Zero)))) (base64_quanta (length Octet xs))) =
  base64_encode_length xs

theorem open_encode_decode
      (text : List Octet)
      (xs : List Octet)
      (h : Equal (Option (List Octet)) (base64_decode text) (Some (List Octet) xs))
    : Equal (List Octet) (base64_encode xs) text =
  base64_encode_decode text xs h
"#;

/// The seed, read as landed. Its two cases share one Ken fence, which
/// closes the section of the last case.
const SEED: &str = include_str!("../../../conformance/stdlib/protocol-encoding/seed-base64.md");
/// The case whose section carries the shared fence, and the case before it,
/// whose section carries none.
const SEED_FENCE_CASE: &str = "stdlib/protocol-encoding/base64-refuses-nonzero-fill";
const SEED_VECTOR_CASE: &str = "stdlib/protocol-encoding/base64-canonical-vectors";
/// The refused twin: a decoder that masked the fill bits instead of
/// checking them would decode `TWF=` to `Ma`.
const TWF_TWIN: &str = r#"
theorem twf_decodes_as_ma : Equal Bool (decoded_is (base64_decode twf_pad) ma) True = Proved
"#;

/// Closed oracle inputs for the mutation controls, elaborated against a
/// proof-free unit cut from the package source, where `Octet` and `MkOctet`
/// are in scope through the package's own imports.
const ORACLE_INPUTS: &str = r#"
const oracle_zero : Octet = MkOctet False False False False False False False False

const oracle_m : Octet = MkOctet True False True True False False True False

const oracle_a : Octet = MkOctet True False False False False True True False

const oracle_t : Octet = MkOctet False False True False True False True False

const oracle_w : Octet = MkOctet True True True False True False True False

const oracle_e : Octet = MkOctet True False True False False False True False

const oracle_f : Octet = MkOctet False True True False False False True False

const oracle_big_a : Octet = MkOctet True False False False False False True False

const oracle_pad : Octet = MkOctet True False True True True True False False

const oracle_ma : List Octet = Cons Octet oracle_m (Cons Octet oracle_a (Nil Octet))

const oracle_twe_pad : List Octet =
  Cons Octet oracle_t (Cons Octet oracle_w (Cons Octet oracle_e (Cons Octet oracle_pad (Nil Octet))))

const oracle_twf_pad : List Octet =
  Cons Octet oracle_t (Cons Octet oracle_w (Cons Octet oracle_f (Cons Octet oracle_pad (Nil Octet))))

const oracle_zeros : List Octet =
  Cons Octet oracle_zero (Cons Octet oracle_zero (Cons Octet oracle_zero (Nil Octet)))

const oracle_aaaa : List Octet =
  Cons Octet oracle_big_a
    (Cons Octet oracle_big_a (Cons Octet oracle_big_a (Cons Octet oracle_big_a (Nil Octet))))
"#;
/// `TWE=` decodes to `Ma`, the canonical spelling a masking decoder also
/// accepts.
const ORACLE_CANONICAL: &str = r#"
theorem oracle_twe_reads_ma
    : Equal (Option (List Octet)) (base64_decode oracle_twe_pad) (Some (List Octet) oracle_ma) =
  Refl
"#;
/// `TWF=`, whose third symbol has a nonzero fill bit, is refused.
const ORACLE_FILL: &str = r#"
theorem oracle_twf_refused
    : Equal (Option (List Octet)) (base64_decode oracle_twf_pad) (None (List Octet)) =
  Proved
"#;
/// The encoder writes three zero octets as `AAAA`.
const ORACLE_ENCODE_ZEROS: &str = r#"
theorem oracle_zeros_encode
    : Equal (List Octet) (base64_encode oracle_zeros) oracle_aaaa =
  Refl
"#;
/// Decoding `AAAA` gives the three zero octets back.
const ORACLE_DECODE_ZEROS: &str = r#"
theorem oracle_aaaa_decodes
    : Equal (Option (List Octet)) (base64_decode oracle_aaaa) (Some (List Octet) oracle_zeros) =
  Refl
"#;

/// The decoder's fill checks, and their AC-1 mutant: every fill is accepted.
const FILL_CHECKS: [&str; 2] = ["low_four_clear", "low_two_clear"];
/// The decoder's entries for `A` (value 0) and `B` (value 1). The AC-1
/// mutant swaps them in `symbol_of` only; `alphabet` is untouched.
const SYMBOL_A: &str = "SymbolValue (MkSextet False False False False False False)";
const SYMBOL_B: &str = "SymbolValue (MkSextet False False False False False True)";
/// The encoder's octets for `A` (0x41) and `B` (0x42). The consistent
/// permutation swaps them in `alphabet` as well as swapping the decoder's
/// entries, so the two tables still agree with each other.
const OCTET_A: &str = "MkOctet True False False False False False True False";
const OCTET_B: &str = "MkOctet False True False False False False True False";

/// RFC 4648 Table 1, the standard Base64 alphabet, in sextet-value order.
const RFC4648_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
/// The full-alphabet vector checked against the loaded package.
const FULL_IMPORTS: &str = r#"
import Protocol.Encoding.Base64 (base64_encode, base64_decode)

import Protocol.Encoding.Varint (Octet, MkOctet)
"#;
/// The 48-octet payload encodes to the whole alphabet, with no padding.
const FULL_ENCODE: &str = r#"
theorem full_payload_encodes_to_alphabet
    : Equal (List Octet) (base64_encode full_payload) full_alphabet =
  Refl
"#;
/// The whole alphabet decodes to the 48-octet payload.
const FULL_DECODE: &str = r#"
theorem full_alphabet_decodes_to_payload
    : Equal (Option (List Octet)) (base64_decode full_alphabet) (Some (List Octet) full_payload) =
  Refl
"#;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")
}

/// The modules `Base64` imports, loaded first so that the trust comparison
/// isolates what `Base64` itself adds.
fn providers() -> ElabEnv {
    let mut env = ElabEnv::new().expect("compiler base");
    for provider in [
        "Core.Logic.Transport",
        "Data.Collections.List",
        "Data.Numeric.Nat.Arithmetic",
        "Protocol.Encoding.Varint",
    ] {
        env.elaborate_module_from_roots(&[root()], provider)
            .unwrap_or_else(|error| panic!("provider {provider} roots-loads: {error:?}"));
    }
    env
}

fn loaded() -> ElabEnv {
    let mut env = providers();
    env.elaborate_module_from_roots(&[root()], MODULE)
        .expect("Base64 roots-loads");
    env
}

fn cites(env: &ElabEnv, client: &str, law: &str) {
    let (_, body) = env
        .env
        .transparent_body(env.globals[client])
        .expect("checked client body");
    let owner = env.globals[&format!("{MODULE}.{law}")];
    let mut pending = vec![&body];
    while let Some(term) = pending.pop() {
        if matches!(term, Term::Const { id, .. } if *id == owner) {
            return;
        }
        pending.extend(term.children());
    }
    panic!("{client} must cite the owned {law} Const");
}

/// Elaborate `source` and expect the elaborator to refuse it at its last
/// `Refl`, the refusal a closed equation between different values gets.
fn refuses_closing_refl(env: &mut ElabEnv, source: &str, label: &str) {
    let refl = source.rfind("Refl").expect("closing proof token");
    match env.elaborate_file(source) {
        Err(ElabError::TypeMismatch { span, reason })
            if span.start == refl
                && span.end == refl + "Refl".len()
                && reason == "Refl expects an `Eq`-shaped goal" =>
        {
            eprintln!("{label}: {reason} at {span:?}");
        }
        other => panic!("{label} must refuse at its closing Refl: {other:?}"),
    }
}

/// Elaborate `source` and expect the kernel to reject it with a type
/// mismatch whose span covers the last `Proved` in `source` and starts no
/// earlier than `claim`.
fn refuses_closing_proved(env: &mut ElabEnv, source: &str, claim: usize, label: &str) {
    let proof = source.rfind("Proved").expect("closing proof term");
    assert!(
        claim < proof,
        "{label}: the closing Proved follows the claim"
    );
    match env
        .elaborate_file(source)
        .expect_err("the claim must be refused")
    {
        ElabError::KernelRejected {
            error: KernelError::TypeMismatch { .. },
            span,
        } if claim <= span.start
            && span.start <= proof
            && proof + "Proved".len() <= span.end
            && span.end <= source.len() =>
        {
            eprintln!("{label}: kernel type mismatch at {span:?}");
        }
        other => panic!("{label} must refuse at its closing Proved: {other:?}"),
    }
}

/// The package's checked source, as the literate extractor tangles it.
fn package_source() -> String {
    extract_ken_md(PACKAGE)
        .expect("Base64 fences extract")
        .source
}

fn declaration_text<'a>(source: &'a str, name: &str) -> &'a str {
    let declarations = parse_decls(source).expect("package source parses");
    let declaration = declarations
        .iter()
        .find(|declaration| declaration.name() == name)
        .unwrap_or_else(|| panic!("package declares {name}"));
    let span = declaration.span();
    &source[span.start..span.end]
}

/// The package source with each fill check's body replaced by `True`, so the
/// decoder accepts a padded group whatever its fill bits.
fn fill_mutant(source: &str) -> String {
    let mut mutant = source.to_owned();
    for check in FILL_CHECKS {
        let honest = declaration_text(source, check).to_owned();
        assert_eq!(
            mutant.matches(&honest).count(),
            1,
            "{check} is declared once"
        );
        mutant = mutant.replace(&honest, &format!("fn {check} (s : Sextet) : Bool = True"));
    }
    mutant
}

/// The package source with the decoder's entries for `A` and `B` swapped.
/// Each entry occurs exactly once in the whole source, inside `symbol_of`,
/// so the encoder's `alphabet` is untouched.
fn swapped_alphabet_mutant(source: &str) -> String {
    let decoder = declaration_text(source, "symbol_of");
    for entry in [SYMBOL_A, SYMBOL_B] {
        assert_eq!(source.matches(entry).count(), 1, "one entry {entry}");
        assert_eq!(
            decoder.matches(entry).count(),
            1,
            "{entry} is the decoder's"
        );
    }
    source
        .replace(SYMBOL_A, "SWAPPED_ENTRY")
        .replace(SYMBOL_B, SYMBOL_A)
        .replace("SWAPPED_ENTRY", SYMBOL_B)
}

/// The package source with a consistent permutation of the alphabet: the
/// encoder writes `B` for value 0 and `A` for value 1, and the decoder reads
/// them back the same way. The two tables still agree, so every law holds;
/// only the table's identity changes.
fn permuted_alphabet_mutant(source: &str) -> String {
    let encoder = declaration_text(source, "alphabet");
    for octet in [OCTET_A, OCTET_B] {
        assert_eq!(source.matches(octet).count(), 1, "one octet {octet}");
        assert_eq!(
            encoder.matches(octet).count(),
            1,
            "{octet} is the encoder's"
        );
    }
    swapped_alphabet_mutant(source)
        .replace(OCTET_A, "SWAPPED_OCTET")
        .replace(OCTET_B, OCTET_A)
        .replace("SWAPPED_OCTET", OCTET_B)
}

/// The single Ken fence of the seed section whose `##` heading is
/// `heading`: the text after the heading, up to the next `##` heading.
fn seed_fences(heading: &str) -> Vec<&'static str> {
    let marker = format!("\n## {heading}\n");
    assert_eq!(
        SEED.matches(&marker).count(),
        1,
        "seed has one `{heading}` section"
    );
    let start = SEED.find(&marker).expect("counted once") + marker.len();
    let section = match SEED[start..].find("\n## ") {
        Some(end) => &SEED[start..start + end],
        None => &SEED[start..],
    };
    section
        .split("\n```ken\n")
        .skip(1)
        .map(|part| {
            part.split_once("\n```")
                .expect("Ken fence has closing delimiter")
                .0
        })
        .collect()
}

/// The seed's shared block, selected by the heading of the case whose
/// section carries it. The earlier case's section carries no fence of its
/// own, so the block is the only Ken source the seed states.
fn seed_shared() -> &'static str {
    assert!(
        seed_fences(SEED_VECTOR_CASE).is_empty(),
        "the canonical-vectors case shares the later fence"
    );
    let fences = seed_fences(SEED_FENCE_CASE);
    assert_eq!(fences.len(), 1, "the shared block is one Ken fence");
    fences[0]
}

/// The octet `byte` as a `MkOctet` term, `bit0` first.
fn octet_term(byte: u8) -> String {
    let bits: Vec<&str> = (0..8)
        .map(|bit| {
            if byte >> bit & 1 == 1 {
                "True"
            } else {
                "False"
            }
        })
        .collect();
    format!("(MkOctet {})", bits.join(" "))
}

/// `bytes` as a closed `List Octet` term.
fn octets_term(bytes: &[u8]) -> String {
    let mut term = "(Nil Octet)".to_owned();
    for byte in bytes.iter().rev() {
        term = format!("(Cons Octet {} {term})", octet_term(*byte));
    }
    term
}

/// The 48 octets whose sextets, most significant first, are 0, 1, ..., 63:
/// each run of four values packs into three octets.
fn full_payload() -> Vec<u8> {
    let mut payload = Vec::new();
    for group in 0u32..16 {
        let word = (0..4).fold(0u32, |word, i| word << 6 | (group * 4 + i));
        payload.extend_from_slice(&word.to_be_bytes()[1..]);
    }
    payload
}

/// The closed full-alphabet inputs: the payload and RFC 4648's alphabet.
fn full_inputs() -> String {
    format!(
        "\nconst full_payload : List Octet = {}\n\nconst full_alphabet : List Octet = {}\n",
        octets_term(&full_payload()),
        octets_term(RFC4648_ALPHABET)
    )
}

/// Every import, data and export declaration of `source`, plus the named
/// declarations reachable from `roots` by reference, in source order. The
/// result is a self-contained unit holding one law's dependency closure and
/// none of the other laws' proofs.
fn closure(source: &str, roots: &[&str]) -> String {
    let declarations = parse_decls(source).expect("package source parses");
    let named: BTreeMap<&str, &str> = declarations
        .iter()
        .filter(|declaration| !always_kept(declaration))
        .map(|declaration| {
            let span = declaration.span();
            (declaration.name(), &source[span.start..span.end])
        })
        .collect();
    let mut kept: BTreeSet<&str> = BTreeSet::new();
    let mut pending: Vec<&str> = roots.to_vec();
    while let Some(name) = pending.pop() {
        let text = named
            .get(name)
            .unwrap_or_else(|| panic!("closure root or reference {name} is declared"));
        if !kept.insert(name) {
            continue;
        }
        for word in text.split(|c: char| !(c.is_alphanumeric() || c == '_')) {
            if named.contains_key(word) && !kept.contains(word) {
                pending.push(word);
            }
        }
    }
    let mut unit = String::new();
    for declaration in &declarations {
        if always_kept(declaration) || kept.contains(declaration.name()) {
            let span = declaration.span();
            unit.push_str(&source[span.start..span.end]);
            unit.push_str("\n\n");
        }
    }
    unit
}

fn always_kept(declaration: &SourceDecl) -> bool {
    matches!(
        declaration.unwrap_pub(),
        SourceDecl::ImportDecl { .. }
            | SourceDecl::DataDecl { .. }
            | SourceDecl::ExplicitDataDecl { .. }
            | SourceDecl::ExportDecl { .. }
    )
}

fn is_theorem_at(source: &str, offset: usize) -> Option<String> {
    let declarations = parse_decls(source).expect("unit parses");
    declarations
        .iter()
        .find(|declaration| {
            let span = declaration.span();
            span.start <= offset && offset < span.end
        })
        .map(|declaration| {
            let span = declaration.span();
            let text = &source[span.start..span.end];
            let keyword = text.trim_start().trim_start_matches("pub ").trim_start();
            assert!(
                keyword.starts_with("theorem "),
                "the refusal lies in a proof, not the codec: {}",
                declaration.name()
            );
            declaration.name().to_owned()
        })
}

fn elaborate_unit(unit: &str) -> Result<(), ElabError> {
    let mut env = ElabEnv::new().expect("Strict unit environment");
    env.elaborate_isolated_file_strict_v1(&[root()], unit)
        .map(|_| ())
}

/// Elaborate the closure of `root` from `source`; on refusal, name the
/// theorem that was refused. Import, name and parse failures are not
/// refusals.
fn closure_refusal(source: &str, root: &str) -> Option<String> {
    let unit = closure(source, &[root]);
    match elaborate_unit(&unit) {
        Ok(()) => None,
        Err(error @ (ElabError::ParseError { .. } | ElabError::UnboundName { .. })) => {
            panic!("{root} closure must reach checking, not fail on names: {error:?}")
        }
        Err(error) => {
            let span = match &error {
                ElabError::KernelRejected { span, .. } | ElabError::TypeMismatch { span, .. } => {
                    span.clone()
                }
                other => panic!("{root} closure refusal is a type refusal: {other:?}"),
            };
            let theorem = is_theorem_at(&unit, span.start)
                .unwrap_or_else(|| panic!("{root} refusal span {span:?} lies in a declaration"));
            eprintln!("{root}: refused in {theorem}");
            Some(theorem)
        }
    }
}

/// The codec of `source` with no proof at all, plus the closed oracle
/// inputs. A mutant codec reaches the value oracles here even though the
/// package proofs that mention it are refused.
fn computations(source: &str) -> ElabEnv {
    let codec = closure(source, &["base64_encode", "base64_decode"]);
    assert!(
        !codec.contains("theorem "),
        "the computation unit carries no proof"
    );
    let mut env = ElabEnv::new().expect("Strict computation environment");
    env.elaborate_isolated_file_strict_v1(&[root()], &format!("{codec}{ORACLE_INPUTS}"))
        .expect("codec and oracle inputs elaborate");
    env
}

/// Source: §5.3's Completion laws and the frame's AC-1/AC-3.
/// Promise class: durable invariant.
/// MEASURED: loading Base64 after its import closure leaves the
/// `trusted_base()` identity set equal; every declaration the module owns is
/// Transparent or Inductive; the three operations and three laws are owned
/// Transparent declarations.
/// CLAIMED: the codec and the three laws are checked definitions that add no
/// trusted identity and no `Axiom`.
/// THE GAP: inherited provider trust is not fixed here, and neither is a
/// declaration count; extra checked private helpers stay green. A new
/// trusted identity, an owned Opaque or Primitive declaration, or a missing
/// public name is breaking.
#[test]
fn exact_trust_and_owned_public_api() {
    let mut env = providers();
    let before = env.env.trusted_base().into_iter().collect::<BTreeSet<_>>();
    assert!(!before.is_empty(), "providers inherit a nonempty trust set");
    let owned = env
        .elaborate_module_from_roots(&[root()], MODULE)
        .expect("Base64 roots-loads");
    let after = env.env.trusted_base().into_iter().collect::<BTreeSet<_>>();
    eprintln!(
        "Base64 trusted GlobalIds: {} -> {}; owned declarations: {}",
        before.len(),
        after.len(),
        owned.len()
    );
    assert_eq!(before, after, "Base64 adds no trusted GlobalIds");
    for id in &owned {
        assert!(
            matches!(
                env.env.lookup(*id),
                Some(Decl::Transparent { .. } | Decl::Inductive(_))
            ),
            "owned declaration {id:?} is checked, not postulated"
        );
    }
    for name in PUBLIC {
        let id = env.globals[&format!("{MODULE}.{name}")];
        assert!(owned.contains(&id), "Base64 owns {name}");
        assert!(
            matches!(env.env.lookup(id), Some(Decl::Transparent { .. })),
            "{name} is a checked Transparent declaration"
        );
    }
}

/// Source: §5.3 Completion laws and the frame's AC-1.
/// Promise class: durable invariant.
/// MEASURED: three open clients whose types are the §5.3 law statements,
/// each closed by applying the owned law, elaborate after the module loads,
/// and each body cites the owned law Const.
/// CLAIMED: each law is kernel-checked at its stated type and binder order.
/// THE GAP: a client that checked by unfolding rather than applying the law
/// would not cite it, so the citation is asserted. A changed premise, binder
/// order or result type is breaking.
#[test]
fn completion_laws_check_at_stated_types() {
    let mut env = loaded();
    env.elaborate_file(LAW_CLIENTS)
        .expect("the three law clients elaborate");
    cites(&env, "open_decode_encode", "base64_decode_encode");
    cites(&env, "open_encode_length", "base64_encode_length");
    cites(&env, "open_encode_decode", "base64_encode_decode");
}

/// Source: the seed's shared block (§5.2 and §5.3) and the frame's AC-2.
/// Promise class: durable invariant.
/// MEASURED: the block, selected from the landed seed by its case heading,
/// elaborates as written after the module loads: the
/// encoder writes `TWFu`, `TWE=`, `TQ==` and the empty text for `Man`, `Ma`,
/// `M` and the empty payload; the decoder reads each fixed text back to its
/// payload; and `TWF=` decodes to `None`.
/// CLAIMED: the codec realizes the standard bit order and padding on these
/// symbols, and refuses nonzero fill bits; the whole alphabet is pinned by
/// `full_alphabet_vector_encodes_and_decodes`.
/// THE GAP: closed conversion on these vectors does not establish the
/// general laws; the open clients and mutation controls check those. A
/// changed symbol, padding form or acceptance of `TWF=` is breaking.
#[test]
fn seed_canonical_vectors_and_fill_refusal_accept() {
    let mut env = loaded();
    env.elaborate_file(seed_shared())
        .expect("seed shared block elaborates as written");
    for check in [
        "encode_man",
        "encode_ma",
        "encode_m",
        "encode_empty",
        "decode_man",
        "decode_ma",
        "decode_m",
        "decode_empty",
        "reject_nonzero_fill",
    ] {
        assert!(env.globals.contains_key(check), "{check} is checked");
    }
}

/// Source: the seed's `TWF=` case and the frame's AC-2. Promise class:
/// durable invariant.
/// MEASURED: the twin is appended to the shared block and elaborated in a
/// fresh environment; the kernel rejects it with a type mismatch whose span
/// covers the twin's own closing `Proved`, past the whole shared block.
/// CLAIMED: `TWF=` does not decode to `Ma`: the decoder's answer is `None`,
/// and the refusal is about that comparison, not import, parsing or
/// evaluation, because the shared block's `decode_ma` checks the same
/// comparison against `TWE=`.
/// THE GAP: the refusal is located by span and kind, so a failure in the
/// shared block or in an import does not satisfy it. Accepting the twin is
/// breaking.
#[test]
fn seed_twf_twin_refuses_at_closing_proved() {
    let source = format!("{}\n{TWF_TWIN}", seed_shared());
    let claim = source.len() - TWF_TWIN.len();
    refuses_closing_proved(&mut loaded(), &source, claim, "TWF= twin");
}

/// Source: the frame's AC-1, first mutation. Promise class: durable
/// invariant.
/// MEASURED: the strictness law's dependency closure, cut from the shipped
/// source, elaborates. With both fill checks answering `True` it is refused
/// in a proof, while the decoding law's closure still checks. On closed
/// oracle inputs the honest and mutant codecs both read `TWE=` as `Ma`; the
/// honest codec closes `TWF=` against `None` with `Proved`, and the mutant
/// is refused by the kernel at that `Proved`.
/// CLAIMED: the strictness law is checked against the decoder's actual fill
/// checks, and a decoder that accepts nonzero fill bits falsifies it while
/// still passing the canonical vectors.
/// THE GAP: the mutant replaces the two fill-check declarations found by
/// name; a renamed check fails the lookup rather than passing. Accepting the
/// mutant's strictness closure or its `TWF=` oracle is breaking.
#[test]
fn fill_mutant_leaves_strictness_refused() {
    let honest = package_source();
    let mutant = fill_mutant(&honest);
    assert_eq!(
        closure_refusal(&honest, "base64_encode_decode"),
        None,
        "honest strictness closure checks"
    );
    assert_eq!(
        closure_refusal(&mutant, "base64_decode_encode"),
        None,
        "accepting any fill keeps the decoding law checked"
    );
    closure_refusal(&mutant, "base64_encode_decode")
        .expect("fill mutant leaves the strictness law refused");
    let mut honest_codec = computations(&honest);
    honest_codec
        .elaborate_file(ORACLE_CANONICAL)
        .expect("honest codec reads TWE= as Ma");
    honest_codec
        .elaborate_file(ORACLE_FILL)
        .expect("honest codec refuses TWF=");
    let mut mutant_codec = computations(&mutant);
    mutant_codec
        .elaborate_file(ORACLE_CANONICAL)
        .expect("fill mutant still reads TWE= as Ma");
    refuses_closing_proved(&mut mutant_codec, ORACLE_FILL, 0, "fill mutant TWF= oracle");
}

/// Source: the frame's AC-1, second mutation. Promise class: durable
/// invariant.
/// MEASURED: the decoding law's dependency closure elaborates. With the
/// decoder's entries for `A` and `B` swapped it is refused in a proof. On
/// closed oracle inputs both codecs encode three zero octets as `AAAA`; the
/// honest codec decodes `AAAA` back to the zeros, closed by `Refl`, and the
/// mutant is refused at that `Refl` with the pinned reason.
/// CLAIMED: the decoding law is checked against the decoder's actual
/// alphabet, and a decoder whose alphabet disagrees with the encoder's
/// falsifies it.
/// THE GAP: the mutant swaps two entries that occur once each, inside the
/// decoder; a reshaped decoder fails that precondition rather than passing.
/// Accepting the mutant's decoding closure or its `AAAA` oracle is
/// breaking.
#[test]
fn swapped_alphabet_mutant_leaves_decoding_refused() {
    let honest = package_source();
    let mutant = swapped_alphabet_mutant(&honest);
    assert_eq!(
        closure_refusal(&honest, "base64_decode_encode"),
        None,
        "honest decoding closure checks"
    );
    closure_refusal(&mutant, "base64_decode_encode")
        .expect("swapped decoder leaves the decoding law refused");
    let mut honest_codec = computations(&honest);
    honest_codec
        .elaborate_file(ORACLE_ENCODE_ZEROS)
        .expect("honest codec encodes the zeros as AAAA");
    honest_codec
        .elaborate_file(ORACLE_DECODE_ZEROS)
        .expect("honest codec decodes AAAA to the zeros");
    let mut mutant_codec = computations(&mutant);
    mutant_codec
        .elaborate_file(ORACLE_ENCODE_ZEROS)
        .expect("the mutant leaves the encoder unchanged");
    refuses_closing_refl(
        &mut mutant_codec,
        ORACLE_DECODE_ZEROS,
        "swapped decoder AAAA oracle",
    );
}

/// Source: §5.2's alphabet (RFC 4648 Table 1) and the Architect's
/// full-alphabet vector. Promise class: normative compatibility vector; the
/// alphabet's 64 symbols are the contract.
/// MEASURED: the 48 octets whose sextets run 0 to 63 are built in Rust by
/// bit packing, independently of the codec, and spot-checked at both ends.
/// After the module loads, `base64_encode` of that payload is the 64-symbol
/// RFC 4648 alphabet text, and `base64_decode` of that text is `Some` of the
/// payload, each closed by `Refl`.
/// CLAIMED: every sextet value is written as its RFC 4648 symbol, and every
/// symbol is read back as its value.
/// THE GAP: this pins the value-to-symbol table, not the bit layout, which
/// the seed vectors and laws cover; padding is not exercised, since 48
/// octets make whole groups. A changed symbol for any value is breaking.
#[test]
fn full_alphabet_vector_encodes_and_decodes() {
    let payload = full_payload();
    assert_eq!(
        payload.len() * 4,
        RFC4648_ALPHABET.len() * 3,
        "three octets per four symbols, with no padding"
    );
    assert_eq!(
        payload[..3],
        [0x00, 0x10, 0x83],
        "values 0..3 pack as 00 10 83"
    );
    assert_eq!(
        payload[45..],
        [0xF3, 0xDF, 0xBF],
        "values 60..63 pack as F3 DF BF"
    );
    let source = format!("{FULL_IMPORTS}{}{FULL_ENCODE}{FULL_DECODE}", full_inputs());
    let mut env = loaded();
    env.elaborate_file(&source)
        .expect("the full-alphabet vector checks in both directions");
    for check in [
        "full_payload_encodes_to_alphabet",
        "full_alphabet_decodes_to_payload",
    ] {
        assert!(env.globals.contains_key(check), "{check} is checked");
    }
}

/// Source: the Architect's carry on alphabet identity. Promise class:
/// durable invariant.
/// MEASURED: with `A` and `B` swapped consistently in both the encoder's
/// `alphabet` and the decoder's `symbol_of`, the dependency closures of the
/// decoding and strictness laws still check. On the proof-free codec, the
/// honest tables pass the full-alphabet vector in both directions, and the
/// permuted tables are refused at each direction's closing `Refl`.
/// CLAIMED: the laws do not see which alphabet is used; the full-alphabet
/// vector does, so a self-consistent wrong table cannot pass it.
/// THE GAP: one transposition stands for the class of consistent
/// permutations; the vector compares all 64 symbols, so any other
/// permutation also changes the encoded text. A permuted table passing the
/// vector is breaking.
#[test]
fn permuted_alphabet_keeps_laws_and_fails_full_vector() {
    let honest = package_source();
    let mutant = permuted_alphabet_mutant(&honest);
    assert_eq!(
        closure_refusal(&mutant, "base64_decode_encode"),
        None,
        "a consistent permutation keeps the decoding law checked"
    );
    assert_eq!(
        closure_refusal(&mutant, "base64_encode_decode"),
        None,
        "a consistent permutation keeps the strictness law checked"
    );
    let inputs = full_inputs();
    let mut honest_codec = computations(&honest);
    honest_codec
        .elaborate_file(&inputs)
        .expect("full-alphabet inputs elaborate");
    honest_codec
        .elaborate_file(FULL_ENCODE)
        .expect("honest codec writes the RFC 4648 alphabet");
    honest_codec
        .elaborate_file(FULL_DECODE)
        .expect("honest codec reads the RFC 4648 alphabet");
    let mut mutant_codec = computations(&mutant);
    mutant_codec
        .elaborate_file(&inputs)
        .expect("full-alphabet inputs elaborate");
    refuses_closing_refl(
        &mut mutant_codec,
        FULL_ENCODE,
        "permuted encoder full vector",
    );
    refuses_closing_refl(
        &mut mutant_codec,
        FULL_DECODE,
        "permuted decoder full vector",
    );
}
