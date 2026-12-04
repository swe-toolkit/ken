use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use ken_elaborator::layout::{display_width, format_ken, CANONICAL_WIDTH};
use ken_elaborator::lossless::{parse_lossless, TriviaKind};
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

fn comment_texts(source: &str) -> Vec<String> {
    let parsed = parse_lossless(source).expect("source must parse");
    let mut texts: Vec<_> = parsed
        .trivia()
        .iter()
        .filter(|trivia| {
            matches!(
                trivia.kind,
                TriviaKind::LineComment
                    | TriviaKind::DocLineComment
                    | TriviaKind::BlockComment
                    | TriviaKind::DocBlockComment
            )
        })
        .map(|trivia| {
            source[trivia.span.start..trivia.span.end]
                .trim_end_matches([' ', '\t'])
                .to_owned()
        })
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
    for (line_index, line) in formatted.lines().enumerate() {
        assert!(
            display_width(line) <= CANONICAL_WIDTH || indivisible_overflow(line),
            "{label}: breakable line {} is {} columns: {line}",
            line_index + 1,
            display_width(line)
        );
    }
}

fn indivisible_overflow(line: &str) -> bool {
    line.split_whitespace()
        .any(|word| display_width(word) > CANONICAL_WIDTH)
}
