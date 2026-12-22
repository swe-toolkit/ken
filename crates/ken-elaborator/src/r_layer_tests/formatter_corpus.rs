use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use ken_elaborator::layout::{comment_trivia, display_width, format_ken, CANONICAL_WIDTH};
use ken_elaborator::lexer::Token;
use ken_elaborator::lossless::{parse_lossless, SourceToken};
use ken_elaborator::resolve::resolve_decls;
use ken_elaborator::{extract_ken_md, format_ken_md, KenMdFenceRole};

pub(super) fn ast_shape(source: &str) -> String {
    let parsed = parse_lossless(source).expect("source must parse");
    erase_debug_spans(format!("{:?}", parsed.typed_decls()))
}

fn resolved_shape(source: &str) -> String {
    let parsed = parse_lossless(source).expect("source must parse");
    let resolved = resolve_decls(parsed.typed_decls()).expect("source must resolve");
    erase_debug_spans(format!("{resolved:?}"))
}

fn erase_debug_spans(mut debug: String) -> String {
    const PREFIX: &str = "Span { start: ";
    while let Some(start) = debug.find(PREFIX) {
        let Some(relative_end) = debug[start..].find(" }") else {
            break;
        };
        debug.replace_range(start..start + relative_end + 2, "Span");
    }
    debug
}

pub(super) fn non_body_bytes(source: &str) -> String {
    let extraction = extract_ken_md(source).expect("formatted Markdown must extract");
    let mut out = String::new();
    let mut cursor = 0usize;
    for fence in &extraction.fences {
        out.push_str(&source[cursor..fence.body_range.start]);
        cursor = fence.body_range.end;
    }
    out.push_str(&source[cursor..]);
    out
}

const CORPUS_PARTS: usize = 3;

#[derive(Clone, Copy, PartialEq, Eq)]
enum CorpusKind {
    PlainKen,
    Literate,
}

struct CorpusUnit {
    path: PathBuf,
    bytes: u64,
    kind: CorpusKind,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Lane {
    Language,
    #[cfg(feature = "catalog-unit-tests")]
    Catalog,
    #[cfg(feature = "catalog-unit-tests")]
    Whole,
}

const LAYER: &str = include_str!("../../../../scripts/ci-language-layer.txt");

fn catalog_path(path: &str) -> bool {
    path.starts_with("spec/50-stdlib/")
        || (path.starts_with("catalog/packages/")
            && !LAYER.lines().any(|entry| {
                if entry.ends_with('/') {
                    path.starts_with(entry)
                } else {
                    path == entry
                }
            }))
}

fn possible_language_directory(path: &str) -> bool {
    if path == "spec/50-stdlib" || path.starts_with("spec/50-stdlib/") {
        return false;
    }
    if !path.starts_with("catalog/packages/") {
        return true;
    }
    let prefix = format!("{path}/");
    LAYER.lines().any(|entry| {
        entry.starts_with(&prefix) || (entry.ends_with('/') && prefix.starts_with(entry))
    })
}

fn discover(lane: Lane) -> Vec<CorpusUnit> {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut units = Vec::new();
    for (root, include_plain) in [
        ("catalog", true),
        ("examples/rosetta", false),
        ("spec", false),
    ] {
        let directory = repository.join(root);
        if directory.exists() {
            collect_sources(&repository, &directory, include_plain, lane, &mut units);
        }
    }
    units
}

fn collect_sources(
    repository: &Path,
    directory: &Path,
    include_plain: bool,
    lane: Lane,
    out: &mut Vec<CorpusUnit>,
) {
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        let relative = path.strip_prefix(repository).unwrap().to_str().unwrap();
        if path.is_dir() {
            if lane != Lane::Language || possible_language_directory(relative) {
                collect_sources(repository, &path, include_plain, lane, out);
            }
            continue;
        }
        let selected = match lane {
            Lane::Language => !catalog_path(relative),
            #[cfg(feature = "catalog-unit-tests")]
            Lane::Catalog => catalog_path(relative),
            #[cfg(feature = "catalog-unit-tests")]
            Lane::Whole => true,
        };
        if !selected {
            continue;
        }
        let kind = if include_plain && path.extension().is_some_and(|ext| ext == "ken") {
            CorpusKind::PlainKen
        } else if relative.ends_with(".ken.md") {
            CorpusKind::Literate
        } else {
            continue;
        };
        let bytes = fs::metadata(&path).unwrap().len();
        out.push(CorpusUnit { path, bytes, kind });
    }
}

#[cfg(feature = "catalog-unit-tests")]
pub(super) fn check_population_partition() {
    let paths = |lane| {
        discover(lane)
            .into_iter()
            .map(|unit| unit.path)
            .collect::<BTreeSet<_>>()
    };
    let language = paths(Lane::Language);
    let catalog = paths(Lane::Catalog);
    let whole = paths(Lane::Whole);
    assert!(
        !catalog.is_empty(),
        "catalog corpus is absent on a full tree"
    );
    assert!(language.is_disjoint(&catalog));
    assert_eq!(
        language.union(&catalog).cloned().collect::<BTreeSet<_>>(),
        whole
    );
    eprintln!(
        "formatter population: L={} C={} total={}",
        language.len(),
        catalog.len(),
        whole.len()
    );
}

fn partition_corpus(units: &[CorpusUnit]) -> [Vec<&CorpusUnit>; CORPUS_PARTS] {
    let mut order: Vec<_> = units.iter().collect();
    order.sort_unstable_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.path.cmp(&b.path)));
    let mut parts: [Vec<_>; CORPUS_PARTS] = std::array::from_fn(|_| Vec::new());
    let mut bytes = [0; CORPUS_PARTS];
    for unit in order {
        let part = (0..CORPUS_PARTS).min_by_key(|&i| (bytes[i], i)).unwrap();
        parts[part].push(unit);
        bytes[part] += unit.bytes;
    }
    parts
}

pub(super) fn check_exactness(lane: Lane) {
    let units = discover(lane);
    eprintln!("formatter {lane:?}: {} units", units.len());
    let expected: BTreeSet<_> = units.iter().map(|unit| &unit.path).collect();
    let mut seen = BTreeSet::new();
    for part in partition_corpus(&units) {
        for unit in part {
            assert!(
                seen.insert(&unit.path),
                "duplicate unit: {}",
                unit.path.display()
            );
        }
    }
    let missing: Vec<_> = expected.difference(&seen).collect();
    assert!(
        missing.is_empty(),
        "formatter corpus partition dropped units: {missing:?}"
    );
    assert_eq!(seen, expected);
    assert!(
        units
            .iter()
            .filter(|unit| unit.kind == CorpusKind::Literate)
            .any(|unit| {
                let source = fs::read_to_string(&unit.path).unwrap();
                extract_ken_md(&source)
                    .unwrap()
                    .fences
                    .iter()
                    .any(|fence| parse_lossless(&source[fence.body_range.clone()]).is_ok())
            }),
        "whole-corpus gate found no parseable literate fence bodies"
    );
}

pub(super) fn check_formatter_corpus_part(lane: Lane, part: usize) {
    let units = discover(lane);
    for unit in &partition_corpus(&units)[part] {
        let source = fs::read_to_string(&unit.path).unwrap();
        let label = unit.path.display().to_string();
        match unit.kind {
            CorpusKind::PlainKen => check_unit(&label, &source),
            CorpusKind::Literate => check_literate_unit(&label, &source),
        }
    }
}

pub(super) fn check_literate_unit(label: &str, source: &str) {
    let formatted = format_ken_md(source).unwrap_or_else(|error| panic!("{label}: {error:?}"));
    assert_eq!(
        non_body_bytes(&formatted),
        non_body_bytes(source),
        "{label}: prose or marker drift"
    );
    assert_eq!(
        format_ken_md(&formatted).unwrap(),
        formatted,
        "{label}: not byte-idempotent"
    );

    let before = extract_ken_md(source).unwrap();
    let after = extract_ken_md(&formatted).unwrap();
    assert_eq!(
        before.fences.len(),
        after.fences.len(),
        "{label}: fence count drift"
    );
    for (index, (original, canonical)) in before.fences.iter().zip(&after.fences).enumerate() {
        let label = format!("{label} fence {index}");
        assert_eq!(original.role, canonical.role, "{label}: fence role drift");
        let original_body = &source[original.body_range.clone()];
        if parse_lossless(original_body).is_ok() {
            let canonical_body = &formatted[canonical.body_range.clone()];
            // The shape check serves both former corpus oracles. The full
            // document fixed point also checks the second format of each body,
            // except where the literate formatter permits a token fallback.
            check_unit_shapes(&label, original_body, canonical_body);
            check_comment_texts(&label, original_body, canonical_body);
            if matches!(
                original.role,
                KenMdFenceRole::Ignore | KenMdFenceRole::Reject
            ) {
                let original_formatted = format_ken(original_body).unwrap_or_else(|error| {
                    panic!("{label}: parseable original failed to format: {error:?}")
                });
                if !original_body.is_empty() {
                    assert_eq!(
                        original_formatted, canonical_body,
                        "{label}: literate formatter differs from formatting the parseable original"
                    );
                }
                let reformatted = format_ken(canonical_body);
                let reformatted = reformatted.unwrap_or_else(|error| panic!("{label}: {error:?}"));
                assert_eq!(
                    reformatted, canonical_body,
                    "{label}: formatter is not byte-idempotent"
                );
            }
            check_unit_width(&label, canonical_body);
        }
    }
}

pub(super) fn check_unit(label: &str, source: &str) {
    let formatted = format_ken(source).unwrap_or_else(|error| panic!("{label}: {error:?}"));
    check_unit_shapes(label, source, &formatted);
    check_comment_texts(label, source, &formatted);
    assert_eq!(
        format_ken(&formatted).unwrap(),
        formatted,
        "{label}: formatter is not byte-idempotent"
    );
    check_unit_width(label, &formatted);
}

fn check_unit_shapes(label: &str, source: &str, formatted: &str) {
    parse_lossless(formatted).unwrap_or_else(|error| {
        panic!("{label}: formatted output does not parse: {error:?}\n{formatted}")
    });
    if ast_shape(source) != ast_shape(formatted) {
        assert_eq!(
            resolved_shape(source),
            resolved_shape(formatted),
            "{label}: lowered AST drift"
        );
    } else {
        assert_eq!(
            token_shape(source),
            token_shape(formatted),
            "{label}: token-stream drift"
        );
    }
}

pub(super) fn comment_texts(source: &str) -> Vec<String> {
    let parsed = parse_lossless(source).expect("source must parse");
    let mut texts: Vec<_> = comment_trivia(source, parsed.as_ref())
        .into_iter()
        .map(|(text, _)| text)
        .collect();
    texts.sort_unstable();
    texts
}

fn check_comment_texts(label: &str, source: &str, formatted: &str) {
    let original = comment_texts(source);
    let canonical = comment_texts(formatted);
    if original != canonical {
        let mut counts = BTreeMap::<&str, isize>::new();
        for text in &original {
            *counts.entry(text).or_default() += 1;
        }
        for text in &canonical {
            *counts.entry(text).or_default() -= 1;
        }
        let missing: Vec<_> = counts.iter().filter(|(_, count)| **count > 0).collect();
        let added: Vec<_> = counts
            .iter()
            .filter(|(_, count)| **count < 0)
            .map(|(text, count)| (text, -count))
            .collect();
        panic!("{label}: comment texts differ: missing {missing:?}; added {added:?}");
    }
}

fn token_shape(source: &str) -> Vec<String> {
    parse_lossless(source)
        .expect("source must parse")
        .tokens()
        .iter()
        .map(|token| format!("{:?}", token.kind))
        .collect()
}

fn check_unit_width(label: &str, formatted: &str) {
    if let Some((number, line)) = first_breakable_overflow(formatted) {
        panic!(
            "{label}: breakable line {number} is {} columns: {line}",
            display_width(line)
        );
    }
}

/// The first line over the canonical width that nothing indivisible explains
/// (`31 §1d`), with its 1-based number. The lexer decides what is indivisible:
/// a string literal is one token however many spaces it holds.
fn first_breakable_overflow(formatted: &str) -> Option<(usize, &str)> {
    if formatted
        .lines()
        .all(|line| display_width(line) <= CANONICAL_WIDTH)
    {
        return None;
    }
    let parsed = parse_lossless(formatted).expect("formatted output must parse");
    let mut start = 0usize;
    for (index, line) in formatted.split_inclusive('\n').enumerate() {
        let range = start..start + line.len();
        start = range.end;
        // Only the part of a token on this line counts, so the end of a
        // multi-line literal does not excuse the short tokens after it.
        let indivisible = |token: &SourceToken| {
            let (from, to) = (
                token.span.start.max(range.start),
                token.span.end.min(range.end),
            );
            is_identifier_or_literal(&token.kind)
                && from < to
                && display_width(&formatted[from..to]) > CANONICAL_WIDTH
        };
        if display_width(line) > CANONICAL_WIDTH && !parsed.tokens().iter().any(indivisible) {
            return Some((index + 1, line.trim_end()));
        }
    }
    None
}

fn is_identifier_or_literal(token: &Token) -> bool {
    matches!(
        token,
        Token::Ident(_)
            | Token::ConId(_)
            | Token::Str(_)
            | Token::CharLit(_)
            | Token::ByteStr(_)
            | Token::Nat(_)
            | Token::IntLit(_)
            | Token::FloatLit(_)
            | Token::Float32Lit(_)
            | Token::DecimalLit(..)
    )
}

/// Promise class: durable invariant (`31 §1d`: only an indivisible identifier
/// or literal may exceed the width).
/// MEASURED: over-width sources whose tokens are known are accepted when one
/// identifier or literal is itself over the width, and refused otherwise.
/// CLAIMED: the corpus width check refuses exactly the lines the formatter
/// could have broken. THE GAP: the check reads token widths, not the layout,
/// so a literal under the width that indentation pushes over it is refused.
#[test]
fn only_an_over_width_identifier_or_literal_explains_an_over_width_line() {
    let long_text = "word ".repeat(30);
    let long_name = "n".repeat(120);
    let short_words = "word ".repeat(30);
    let accepted = [
        ("fits", "const a : Int = b\n".to_owned()),
        (
            "long literal with spaces",
            format!("const a : String =\n  \"{long_text}\"\n"),
        ),
        (
            "long byte literal with spaces",
            format!("const a : Bytes =\n  b\"{long_text}\"\n"),
        ),
        (
            "long identifier",
            format!("const a : Int =\n  {long_name}\n"),
        ),
        (
            "long line inside a multi-line literal",
            format!("const a : String =\n  \"\"\"x\n{long_text}\n\"\"\"\n"),
        ),
    ];
    for (row, source) in &accepted {
        assert_eq!(first_breakable_overflow(source), None, "{row}");
    }

    let refused = [
        (
            "short tokens",
            2,
            format!("const a : Int =\n  f {short_words}\n"),
        ),
        (
            "short literal among short tokens",
            2,
            format!("const a : Int =\n  f \"two words\" {short_words}\n"),
        ),
        (
            "short tokens without a space between them",
            2,
            format!("const a : Int =\n  f{}\n", "(word)".repeat(30)),
        ),
        (
            "short tokens after a multi-line literal",
            3,
            format!("const a : Int =\n  f \"\"\"{long_text}\nend\"\"\" {short_words}\n"),
        ),
    ];
    for (row, number, source) in &refused {
        assert_eq!(
            first_breakable_overflow(source).map(|(number, _)| number),
            Some(*number),
            "{row}"
        );
    }
}
