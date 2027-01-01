//! Tier-D Parsing-group publication, provider, and sibling-edge controls.

#[path = "../../tests/support/catalog_or.rs"]
mod catalog_or;
#[path = "../../tests/support/catalog_publication.rs"]
mod catalog_publication;

use std::collections::BTreeSet;

use ken_elaborator::{ElabEnv, ElabError};
use ken_kernel::{Decl, GlobalId, Term};

const DC: &str = "Capability.Diagnostics.Core";

const CURSOR: &str = "Capability.Parsing.Cursor";

const DECODER: &str = "Capability.Parsing.Decoder";

const NUMERIC: &str = "Capability.Parsing.Numeric";

const PARSING: &str = "Capability.Parsing.Parsing";

const ARGUMENTS: &str = "Capability.Process.Arguments";

const TRANSPORT: &str = "Core.Logic.Transport";

const ARITHMETIC: &str = "Data.Numeric.Nat.Arithmetic";

const DIGITS: &str = "Data.Text.Digits";

static NUMERIC_SOURCE: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
    std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../catalog/packages/Capability/Parsing/Numeric.ken.md"))
        .expect("catalog test fixture must be present")
});

static PARSING_SOURCE: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
    std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../catalog/packages/Capability/Parsing/Parsing.ken.md"))
        .expect("catalog test fixture must be present")
});

static ARGUMENTS_SOURCE: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
    std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../catalog/packages/Capability/Process/Arguments.ken.md"))
        .expect("catalog test fixture must be present")
});

fn names(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

fn module_surface_names(env: &ElabEnv, module: &str, ids: &BTreeSet<GlobalId>) -> BTreeSet<String> {
    let prefix = format!("{module}.");
    env.globals
        .iter()
        .filter_map(|(name, id)| {
            (ids.contains(id) && name.starts_with(&prefix)).then(|| {
                name.strip_prefix(&prefix)
                    .expect("checked prefix")
                    .to_owned()
            })
        })
        .collect()
}

fn load(env: &mut ElabEnv, module: &str) -> BTreeSet<GlobalId> {
    let before = env.globals.values().copied().collect::<BTreeSet<_>>();
    env.elaborate_module_from_roots(&[catalog_or::catalog_root()], module)
        .unwrap_or_else(|error| panic!("{module} must roots-load: {error:?}"));
    env.globals
        .values()
        .copied()
        .filter(|id| !before.contains(id))
        .collect()
}

fn module_ids(env: &ElabEnv, module: &str) -> BTreeSet<GlobalId> {
    let prefix = format!("{module}.");
    env.globals
        .iter()
        .filter_map(|(name, id)| name.starts_with(&prefix).then_some(*id))
        .collect()
}

fn term_refs(term: &Term, refs: &mut BTreeSet<GlobalId>) {
    match term {
        Term::Const { id, .. } | Term::IndFormer { id, .. } | Term::Constructor { id, .. } => {
            refs.insert(*id);
        }
        Term::Elim { fam, .. } => {
            refs.insert(*fam);
        }
        _ => {}
    }
    for child in term.children() {
        term_refs(child, refs);
    }
}

fn owned_refs(env: &ElabEnv, owned: &BTreeSet<GlobalId>) -> BTreeSet<GlobalId> {
    let mut refs = BTreeSet::new();
    for id in owned {
        match env.env.lookup(*id) {
            Some(Decl::Transparent { ty, body, .. }) => {
                term_refs(ty, &mut refs);
                term_refs(body, &mut refs);
            }
            Some(Decl::Opaque { ty, .. } | Decl::Primitive { ty, .. }) => term_refs(ty, &mut refs),
            Some(Decl::Inductive(inductive)) => {
                term_refs(&inductive.former_type, &mut refs);
                for term in inductive.params.iter().chain(&inductive.indices) {
                    term_refs(term, &mut refs);
                }
                for constructor in &inductive.constructors {
                    term_refs(&constructor.type_, &mut refs);
                    for term in constructor.args.iter().chain(&constructor.target_indices) {
                        term_refs(term, &mut refs);
                    }
                }
            }
            None => {}
        }
    }
    refs
}

struct DirectNumeric {
    env: ElabEnv,
    transport: BTreeSet<GlobalId>,
    arithmetic: BTreeSet<GlobalId>,
    diagnostics: BTreeSet<GlobalId>,
    digits: BTreeSet<GlobalId>,
    numeric: BTreeSet<GlobalId>,
}

fn direct_numeric() -> DirectNumeric {
    let mut env = ElabEnv::new().expect("base environment");
    load(&mut env, TRANSPORT);
    let transport = module_ids(&env, TRANSPORT);
    load(&mut env, DC);
    let diagnostics = module_ids(&env, DC);
    load(&mut env, ARITHMETIC);
    let arithmetic = module_ids(&env, ARITHMETIC);
    let before_trust = env.env.trusted_base();
    load(&mut env, DIGITS);
    let digits = module_ids(&env, DIGITS);
    let before_classes = env.class_env.class_entries().count();
    let before_instances = env.class_env.instances.len();
    let numeric = load(&mut env, NUMERIC);
    assert_eq!(env.env.trusted_base(), before_trust);
    assert_eq!(env.class_env.class_entries().count(), before_classes);
    assert_eq!(env.class_env.instances.len(), before_instances);
    DirectNumeric {
        env,
        transport,
        arithmetic,
        diagnostics,
        digits,
        numeric,
    }
}

struct LoadedNumeric {
    env: ElabEnv,
    transport: BTreeSet<GlobalId>,
    diagnostics: BTreeSet<GlobalId>,
    cursor: BTreeSet<GlobalId>,
    decoder: BTreeSet<GlobalId>,
    parsing_sibling: BTreeSet<GlobalId>,
    arguments_sibling: BTreeSet<GlobalId>,
    numeric: BTreeSet<GlobalId>,
}

fn loaded_numeric() -> LoadedNumeric {
    let mut env = ElabEnv::new().expect("base environment");
    load(&mut env, TRANSPORT);
    let transport = module_ids(&env, TRANSPORT);
    for module in [
        "Core.Classes.LawfulClasses",
        "Data.Collections.Derived",
        "Data.Numeric.Nat.Order",
    ] {
        load(&mut env, module);
    }
    load(&mut env, DC);
    let diagnostics = module_ids(&env, DC);
    load(&mut env, CURSOR);
    let cursor = module_ids(&env, CURSOR);
    load(&mut env, DECODER);
    let decoder = module_ids(&env, DECODER);
    load(&mut env, PARSING);
    let parsing_sibling = module_ids(&env, PARSING);
    load(&mut env, ARGUMENTS);
    let arguments_sibling = module_ids(&env, ARGUMENTS);
    let before_trust = env.env.trusted_base();
    let before_classes = env.class_env.class_entries().count();
    let before_instances = env.class_env.instances.len();
    let numeric = load(&mut env, NUMERIC);
    assert_eq!(env.env.trusted_base(), before_trust);
    assert_eq!(env.class_env.class_entries().count(), before_classes);
    assert_eq!(env.class_env.instances.len(), before_instances);
    LoadedNumeric {
        env,
        transport,
        diagnostics,
        cursor,
        decoder,
        parsing_sibling,
        arguments_sibling,
        numeric,
    }
}

struct DirectParsing {
    env: ElabEnv,
    lawful: BTreeSet<GlobalId>,
    derived: BTreeSet<GlobalId>,
    byte_contracts: BTreeSet<GlobalId>,
    nat_order: BTreeSet<GlobalId>,
    diagnostics: BTreeSet<GlobalId>,
    cursor: BTreeSet<GlobalId>,
    decoder: BTreeSet<GlobalId>,
    numeric_sibling: BTreeSet<GlobalId>,
    arguments_sibling: BTreeSet<GlobalId>,
    parsing: BTreeSet<GlobalId>,
}

fn direct_parsing() -> DirectParsing {
    let mut env = ElabEnv::new().expect("base environment");
    load(&mut env, "Core.Classes.LawfulClasses");
    let lawful = module_ids(&env, "Core.Classes.LawfulClasses");
    load(&mut env, "Data.Collections.Derived");
    let derived = module_ids(&env, "Data.Collections.Derived");
    load(&mut env, "Data.Binary.BytesPrimitiveContracts");
    let byte_contracts = module_ids(&env, "Data.Binary.BytesPrimitiveContracts");
    load(&mut env, "Data.Numeric.Nat.Order");
    let nat_order = module_ids(&env, "Data.Numeric.Nat.Order");
    load(&mut env, DC);
    let diagnostics = module_ids(&env, DC);
    load(&mut env, CURSOR);
    let cursor = module_ids(&env, CURSOR);
    load(&mut env, DECODER);
    let decoder = module_ids(&env, DECODER);
    load(&mut env, NUMERIC);
    let numeric_sibling = module_ids(&env, NUMERIC);
    let before_trust = env.env.trusted_base();
    let before_classes = env.class_env.class_entries().count();
    let before_instances = env.class_env.instances.len();
    let parsing = load(&mut env, PARSING);
    assert_eq!(env.env.trusted_base(), before_trust);
    assert_eq!(env.class_env.class_entries().count(), before_classes + 1);
    assert_eq!(env.class_env.instances.len(), before_instances);
    let arguments_sibling = load(&mut env, ARGUMENTS);
    DirectParsing {
        env,
        lawful,
        derived,
        byte_contracts,
        nat_order,
        diagnostics,
        cursor,
        decoder,
        numeric_sibling,
        arguments_sibling,
        parsing,
    }
}

struct DirectArguments {
    env: ElabEnv,
    lawful: BTreeSet<GlobalId>,
    derived: BTreeSet<GlobalId>,
    cursor: BTreeSet<GlobalId>,
    numeric_sibling: BTreeSet<GlobalId>,
    parsing_sibling: BTreeSet<GlobalId>,
    arguments: BTreeSet<GlobalId>,
}

fn direct_arguments() -> DirectArguments {
    let mut env = ElabEnv::new().expect("base environment");
    load(&mut env, "Core.Classes.LawfulClasses");
    let lawful = module_ids(&env, "Core.Classes.LawfulClasses");
    load(&mut env, "Data.Collections.Derived");
    let derived = module_ids(&env, "Data.Collections.Derived");
    load(&mut env, DC);
    load(&mut env, CURSOR);
    let cursor = module_ids(&env, CURSOR);
    load(&mut env, NUMERIC);
    let numeric_sibling = module_ids(&env, NUMERIC);
    load(&mut env, PARSING);
    let parsing_sibling = module_ids(&env, PARSING);
    let before_trust = env.env.trusted_base();
    let before_classes = env.class_env.class_entries().count();
    let before_instances = env.class_env.instances.len();
    let arguments = load(&mut env, ARGUMENTS);
    assert_eq!(env.env.trusted_base(), before_trust);
    assert_eq!(env.class_env.class_entries().count(), before_classes);
    assert_eq!(env.class_env.instances.len(), before_instances);
    DirectArguments {
        env,
        lawful,
        derived,
        cursor,
        numeric_sibling,
        parsing_sibling,
        arguments,
    }
}

fn assert_private(surface: &str) {
    let mut loaded = direct_numeric();
    match loaded
        .env
        .elaborate_file(&format!("import {NUMERIC} ({surface})"))
    {
        Err(ElabError::UnboundName { name, .. }) => {
            assert_eq!(name, format!("{NUMERIC}.{surface}"))
        }
        other => panic!("{NUMERIC}.{surface} must stay private, got {other:?}"),
    }
}

/// Promise class: normative compatibility vector.
///
/// MEASURED: every publishable Numeric declaration and constructor is queried
/// through the roots loader, and the successful set equals the package's exact
/// declared public API. CLAIMED: Numeric publishes exactly its parsing and
/// decimal rendering contract. THE GAP: this pin covers published names, not
/// their types or behavior; additive API changes must update the vector.
#[test]
fn parsing_numeric_loader_visible_inventory_is_exact() {
    let expected = names(&[
        "all_decimal",
        "char_to_digit",
        "decimal_octets",
        "decimal_octets::only_digits",
        "decimal_octets::same_text",
        "decimal_octets::some_digit",
        "decimal_text",
        "is_decimal",
        "is_same_text",
        "minus_octet",
        "negate_parsed",
        "numeric_argument_origin",
        "numeric_decimal_base",
        "numeric_empty_input_code",
        "numeric_invalid_digit_code",
        "numeric_minus_code",
        "numeric_zero_accumulator",
        "parse_digits_at",
        "parse_digits_at::accepted_digit",
        "parse_digits_at::empty",
        "parse_digits_at::invalid_digit",
        "parse_formatted_digits",
        "parse_int",
        "parse_int_chars",
        "parse_int_chars::bare_sign",
        "parse_int_chars::empty",
        "parse_int_chars::signed",
        "parse_int_chars::unsigned",
        "parse_nat",
        "parse_nat_chars",
        "parse_nat_chars::empty",
        "parse_nat_chars::nonempty",
        "render_decimal",
        "render_decimal_digits",
        "signed_octets",
        "signed_octets::below_zero",
        "signed_octets::from_zero_up",
    ]);
    assert_eq!(
        catalog_publication::published_module_surfaces(&*NUMERIC_SOURCE, NUMERIC, "parsing_numeric"),
        expected
    );
    let mut loaded = direct_numeric();
    let imports = expected
        .iter()
        .filter(|surface| !surface.contains("::"))
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    loaded
        .env
        .elaborate_file(&format!("import {NUMERIC} ({imports})"))
        .expect("the exact Numeric surface must import together");
}

/// Promise class: durable invariant.
///
/// MEASURED: Numeric's checked references intersect its normalized provider
/// closure at twelve Diagnostics.Core identities, two of Transport, one of
/// Nat.Arithmetic and the three functions of Data.Text.Digits, while remaining
/// disjoint from Cursor, Decoder, and both group siblings; loading adds no
/// trust, class, or instance. The ten direct Diagnostics.Core imports induce
/// two additional checked identities, `byte_range_start` and `byte_range_end`,
/// through the transparent `origin_range_start` and `origin_range_end` bodies.
/// CLAIMED: Numeric's complete catalog-value closure
/// is explicit, already published, and independent of the other group members.
/// THE GAP: per-item necessity is supplied by the production-side removal
/// campaign.
#[test]
fn parsing_numeric_provider_closure_is_exact_and_sibling_disjoint() {
    let direct = direct_numeric();
    let refs = owned_refs(&direct.env, &direct.numeric);
    let actual_diagnostics = refs
        .intersection(&direct.diagnostics)
        .copied()
        .collect::<BTreeSet<_>>();
    let actual_transport = refs
        .intersection(&direct.transport)
        .copied()
        .collect::<BTreeSet<_>>();
    assert_eq!(
        module_surface_names(&direct.env, DC, &actual_diagnostics),
        names(&[
            "ArgumentOrigin",
            "Diagnostic",
            "DiagnosticCode",
            "byte_range_end",
            "byte_range_start",
            "MkByteRange",
            "MkDiagnostic",
            "MkDiagnosticCode",
            "Origin",
            "origin_argument_index",
            "origin_range_end",
            "origin_range_start",
        ])
    );
    assert_eq!(
        module_surface_names(&direct.env, TRANSPORT, &actual_transport),
        names(&["cong", "trans"])
    );
    let actual_arithmetic = refs
        .intersection(&direct.arithmetic)
        .copied()
        .collect::<BTreeSet<_>>();
    assert_eq!(
        module_surface_names(&direct.env, ARITHMETIC, &actual_arithmetic),
        names(&["mul"])
    );
    let actual_digits = refs
        .intersection(&direct.digits)
        .copied()
        .collect::<BTreeSet<_>>();
    assert_eq!(
        module_surface_names(&direct.env, DIGITS, &actual_digits),
        names(&["all_digits", "is_digit", "starts_with_digit"])
    );
    let loaded = loaded_numeric();
    let refs = owned_refs(&loaded.env, &loaded.numeric);
    for (module, owned) in [
        (CURSOR, &loaded.cursor),
        (DECODER, &loaded.decoder),
        (PARSING, &loaded.parsing_sibling),
        (ARGUMENTS, &loaded.arguments_sibling),
    ] {
        assert!(
            refs.is_disjoint(owned),
            "Numeric must remain disjoint from {module}"
        );
    }
}

/// Promise class: durable invariant.
///
/// MEASURED: real selective-import clients cannot name representative private
/// constructors, proof helpers, or formatting workers. CLAIMED: publication is
/// visibility-only and does not expose Numeric implementation state. THE GAP:
/// the exact inventory test covers every other publishable sibling.
#[test]
fn parsing_numeric_implementation_siblings_remain_private() {
    for name in [
        "NumericErrorKind",
        "EmptyInput",
        "InvalidDigit",
        "DecimalDigit",
        "MkDecimalDigit",
        "numeric_argument_origin_index_faithful",
        "numeric_error_code",
        "numeric_diagnostic",
        "decimal_digit_value",
        "format_digits",
        "format_digits_roundtrip",
        "parse_digit_result",
        "show_digits",
    ] {
        assert_private(name);
    }
}

fn assert_parsing_private(surface: &str) {
    let mut loaded = direct_parsing();
    match loaded
        .env
        .elaborate_file(&format!("import {PARSING} ({surface})"))
    {
        Err(ElabError::UnboundName { name, .. }) => {
            assert_eq!(name, format!("{PARSING}.{surface}"))
        }
        other => panic!("{PARSING}.{surface} must stay private, got {other:?}"),
    }
}

/// Promise class: normative compatibility vector.
///
/// MEASURED: every publishable Parsing declaration and constructor is queried
/// through the roots loader, and the successful set equals the coherent public
/// API. A strict client imports that whole surface, constructs the plain
/// transparent carriers, and checks the attached Boolean ParserLaws proof.
/// CLAIMED: published types and laws have usable client paths rather than
/// inert or callable-looking boundaries.
/// THE GAP: Source construction is class-mediated and separately checked by the
/// class registry; ByteCursor stays abstract because parser_from_decoder
/// constructs it while byte_cursor_ops supplies the public decoder dictionary.
#[test]
fn parsing_module_loader_visible_inventory_is_exact_and_coherent() {
    let expected = names(&[
        "BAnd",
        "BFalse",
        "BNot",
        "BTrue",
        "BoolExpr",
        "ByteCursor",
        "ByteCursorBounded",
        "DecoderPreservesBounded",
        "Failed",
        "FailedValid",
        "IsUtf8",
        "LessEqNat",
        "LessEqNat::refl",
        "LessEqNat::zero_left",
        "Located",
        "MkLocated",
        "MkParseError",
        "MkSpan",
        "MkSyntax",
        "ParseError",
        "ParseResult",
        "ParseResultValid",
        "Parsed",
        "ParsedPrintedBool",
        "ParsedValid",
        "Parser",
        "ParserLaws",
        "ParserSourceLocal",
        "ParserTotal",
        "ParserValid",
        "Source",
        "Span",
        "Syntax",
        "ValidLocated",
        "ValidLocatedList",
        "ValidSpan",
        "ValidSyntax",
        "byte_cursor_bounded_after_peek",
        "byte_cursor_bounded_locate",
        "byte_cursor_ops",
        "byte_many_parser_laws",
        "byte_satisfy_bounded",
        "byte_satisfy_parser_laws",
        "erase_spans",
        "error_source",
        "error_span",
        "format_bool_expr",
        "format_bool_expr_print_round_trip",
        "format_bool_expr_on_parse_failure",
        "format_bool_expr_on_parse_success",
        "located_source",
        "located_span",
        "located_value",
        "parse_bool_expr",
        "parse_bool_expr_laws",
        "parse_bool_expr_print_round_trip",
        "parse_bool_expr_total",
        "parser_fail",
        "parser_fail_laws",
        "parser_from_decoder",
        "parser_from_decoder_laws",
        "parser_pure",
        "parser_pure_laws",
        "print_bool_expr",
        "print_bool_expr_utf8",
        "source_bytes",
        "source_bytes::utf8",
        "source_id",
        "source_length",
        "span_end",
        "span_origin",
        "span_start",
        "span_to_byte_range",
        "syntax_children",
        "syntax_root",
        "valid_zero_width_span",
    ]);
    assert_eq!(
        catalog_publication::published_module_surfaces(&*PARSING_SOURCE, PARSING, "parsing_module"),
        expected
    );
    let mut loaded = direct_parsing();
    let imports = expected
        .iter()
        .filter(|surface| !surface.contains("::"))
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    loaded
        .env
        .elaborate_file(&format!("import {PARSING} ({imports})"))
        .expect("the exact Parsing surface must import together");
    loaded
        .env
        .elaborate_file(
            "import Capability.Diagnostics.Core (SourceId)\n\
             import Capability.Parsing.Parsing \
               (BAnd, BFalse, BNot, BTrue, BoolExpr, Failed, Located, MkLocated, \
                MkParseError, MkSpan, MkSyntax, ParseError, ParseResult, Parsed, \
                Span, Syntax)\n\
             const strict_span : Span = MkSpan Zero Zero\n\
             fn strict_located (source : SourceId) : Located Bool = \
               MkLocated Bool source strict_span True\n\
             fn strict_error (source : SourceId) : ParseError = \
               MkParseError source strict_span\n\
             fn strict_success (source : SourceId) : ParseResult Bool = \
               Parsed Bool True strict_span Zero\n\
             fn strict_failure (source : SourceId) : ParseResult Bool = \
               Failed Bool (strict_error source)\n\
             const strict_expr : BoolExpr = BAnd BTrue (BNot BFalse)\n\
             fn strict_syntax (source : SourceId) : Syntax BoolExpr = \
               MkSyntax BoolExpr \
                 (MkLocated BoolExpr source strict_span strict_expr) \
                 (Nil (Located BoolExpr))",
        )
        .expect("plain Parsing carriers must be constructible by a strict client");
    loaded
        .env
        .elaborate_file(
            "import Capability.Parsing.Parsing \
               (BoolExpr, ParserLaws, Syntax, parse_bool_expr, parse_bool_expr_laws)\n\
             theorem strict_bool_parser_laws : \
               ParserLaws (Syntax BoolExpr) parse_bool_expr = parse_bool_expr_laws",
        )
        .expect("the full attached ParserLaws proof must be usable by a strict client");
    let source = loaded
        .env
        .globals
        .get("Capability.Parsing.Parsing.Source")
        .and_then(|id| loaded.env.class_env.class_by_id(*id))
        .expect("strict Parsing must publish its one Source class identity");
    assert_eq!(
        source.projection.field_names,
        vec!["source_id_field", "source_bytes_field", "source_utf8_field"]
    );
}

/// Promise class: durable invariant.
///
/// MEASURED: Parsing's checked declarations intersect Diagnostics.Core, Cursor,
/// Decoder, and its already-published lower-tier providers at the exact named
/// GlobalIds below, while both group-sibling intersections are empty. Loading
/// adds the single existing Source class and no instance or trust. CLAIMED: the
/// complete catalog dependency closure is explicit and the group remains a set
/// of independent releasable modules. THE GAP: per-import necessity is supplied
/// by the production-side removal campaign.
#[test]
fn parsing_module_provider_closure_is_exact_and_sibling_disjoint() {
    let mut loaded = direct_parsing();
    let refs = owned_refs(&loaded.env, &loaded.parsing);
    let intersection_names = |module: &str, owned: &BTreeSet<GlobalId>| {
        let ids = refs.intersection(owned).copied().collect::<BTreeSet<_>>();
        module_surface_names(&loaded.env, module, &ids)
    };
    assert_eq!(
        intersection_names(DC, &loaded.diagnostics),
        names(&[
            "ByteRange",
            "MkByteRange",
            "Origin",
            "SourceId",
            "SourceOrigin",
            "byte_range_end",
            "byte_range_start",
            "origin_source_id",
        ])
    );
    assert_eq!(
        intersection_names(CURSOR, &loaded.cursor),
        names(&[
            "CursorOps",
            "MkCursorOps",
            "cursor_advance",
            "cursor_locate",
            "cursor_peek",
            "cursor_remaining",
        ])
    );
    assert_eq!(
        intersection_names(DECODER, &loaded.decoder),
        names(&[
            "Decoded",
            "Decoder",
            "DecoderError",
            "DecoderFailed",
            "DecoderPreserves",
            "DecoderRejected",
            "DecoderResult",
            "decoder_alt",
            "decoder_alt_preserves",
            "decoder_alt_rejection_uses_second",
            "decoder_error_location",
            "decoder_fail",
            "decoder_many",
            "decoder_many_preserves",
            "decoder_many_rejected_succeeds",
            "decoder_pure",
            "decoder_recursive",
            "decoder_recursive_preserves",
            "decoder_recursive_succeeds",
            "decoder_satisfy",
            "decoder_satisfy_preserves",
            "decoder_seq",
            "decoder_seq_preserves",
        ])
    );
    assert_eq!(
        intersection_names("Core.Classes.LawfulClasses", &loaded.lawful),
        names(&["bytes_to_list_injective", "leq_nat", "leq_nat::trans"])
    );
    assert_eq!(
        intersection_names("Data.Collections.Derived", &loaded.derived),
        names(&[
            "bytes_nat_length",
            "map",
            "map::append",
            "nth",
            "nth::some_below_length"
        ])
    );
    let list_owned = module_ids(&loaded.env, "Data.Collections.List");
    assert_eq!(
        intersection_names("Data.Collections.List", &list_owned),
        names(&[
            "length",
            "list_append",
            "list_append::assoc",
            "list_append::right_unit"
        ]),
        "Parsing must cite the base-provider identities, not Derived duplicates"
    );
    assert_eq!(
        intersection_names(
            "Data.Binary.BytesPrimitiveContracts",
            &loaded.byte_contracts
        ),
        names(&[
            "AllAscii",
            "AllAsciiCodes",
            "Ascii100",
            "Ascii101",
            "Ascii102",
            "Ascii108",
            "Ascii110",
            "Ascii111",
            "Ascii114",
            "Ascii115",
            "Ascii116",
            "Ascii117",
            "Ascii32",
            "Ascii40",
            "Ascii41",
            "Ascii97",
            "AsciiBytes",
            "AsciiCode",
            "MkAsciiCode",
            "NoCodes",
            "SomeCodes",
            "ascii_bytes_utf8",
            "bytes_concat_list_view",
            "bytes_encode_ascii_octets",
        ])
    );
    assert_eq!(
        intersection_names("Data.Numeric.Nat.Order", &loaded.nat_order),
        names(&[
            "leq_nat_successor_bound",
            "lt_nat",
            "lt_nat::leq_suc",
            "lt_nat::trans",
            "sub",
            "sub::suc_decreases",
        ])
    );
    assert!(
        refs.is_disjoint(&loaded.numeric_sibling),
        "Parsing must remain disjoint from Numeric"
    );
    assert!(
        refs.is_disjoint(&loaded.arguments_sibling),
        "Parsing must remain disjoint from Process.Arguments"
    );
    catalog_or::list_length_via_derived_reexport(&mut loaded.env);
}

/// Promise class: durable invariant.
///
/// MEASURED: real selective-import clients cannot name the abstract cursor
/// constructor, internal cursor operations, proof helpers, law intermediates,
/// or grammar workers. CLAIMED: the published surface exposes the package
/// contract without its implementation machinery. THE GAP: exact inventory
/// equality covers every other declaration and constructor.
#[test]
fn parsing_module_implementation_siblings_remain_private() {
    for name in [
        "MkByteCursor",
        "byte_cursor_source",
        "byte_cursor_position",
        "byte_cursor_remaining",
        "byte_cursor_peek",
        "byte_cursor_advance",
        "byte_cursor_locate",
        "span_to_byte_range_faithful",
        "span_origin_source_faithful",
        "decoder_parse_error",
        "ParseResultTotal",
        "ParseResultSourceLocal",
        "bool_expr_eq",
        "syntax_leaf",
        "byte_code_decoder",
        "complete_bool_decoder",
    ] {
        assert_parsing_private(name);
    }
}

/// Promise class: normative compatibility vector.
///
/// MEASURED: every Process.Arguments declaration and attached proof is queried
/// through the roots loader, and the successful set equals the exact coherent
/// public API. A strict client imports the operations together and constructs
/// their built-in input carriers. CLAIMED: the final Parsing-group partial
/// publishes only usable argv projection, replacement, lookup, and location
/// operations together with their authorized laws. THE GAP: later additive API
/// changes must deliberately update this compatibility vector.
#[test]
fn process_arguments_loader_visible_inventory_is_exact_and_coherent() {
    let expected = names(&[
        "argument_at",
        "argument_slice_location",
        "argument_slice_location::completeness",
        "argument_slice_location::refuses_missing_argument",
        "argument_slice_location::refuses_out_of_bounds",
        "argument_slice_location::refuses_unordered_endpoints",
        "argument_slice_location::soundness",
        "process_argument_at",
        "process_arguments",
        "process_arguments::round_trip",
        "replace_process_arguments",
    ]);
    assert_eq!(
        catalog_publication::published_module_surfaces(
            &*ARGUMENTS_SOURCE,
            ARGUMENTS,
            "process_arguments",
        ),
        expected
    );
    let mut loaded = direct_arguments();
    let imports = expected
        .iter()
        .filter(|surface| !surface.contains("::"))
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    loaded
        .env
        .elaborate_file(&format!(
            "import {ARGUMENTS} ({imports})\n\
             import {CURSOR} (ArgLocation)\n\
             const strict_empty_bytes : Bytes = bytes_encode \"\"\n\
             const strict_empty_arguments : List Bytes = Nil Bytes\n\
             const strict_input : ProcessInput = \
               MkProcessInput strict_empty_arguments (Nil (Prod Bytes Bytes)) strict_empty_bytes\n\
             const strict_replaced : ProcessInput = \
               replace_process_arguments strict_empty_arguments strict_input\n\
             const strict_projected : List Bytes = process_arguments strict_replaced\n\
             const strict_input_at : Option Bytes = \
               process_argument_at Zero strict_replaced\n\
             const strict_list_at : Option Bytes = \
               argument_at Zero strict_empty_arguments\n\
             const strict_location : Option ArgLocation = \
               argument_slice_location Zero Zero Zero strict_empty_arguments"
        ))
        .expect("the Process.Arguments surface must be usable by a strict client");
}

/// Promise class: durable invariant.
///
/// MEASURED: Process.Arguments checked declarations intersect their canonical
/// LawfulClasses, Derived, and Cursor providers at exactly the five GlobalIds
/// below, while both landed group-sibling intersections are empty. Loading adds
/// no trust, class, or instance. CLAIMED: the complete catalog-value closure is
/// explicit, published, and sibling-disjoint. THE GAP: per-import necessity is
/// supplied by the production-side removal campaign.
#[test]
fn process_arguments_provider_closure_is_exact_and_sibling_disjoint() {
    let loaded = direct_arguments();
    let refs = owned_refs(&loaded.env, &loaded.arguments);
    let intersection_names = |module: &str, owned: &BTreeSet<GlobalId>| {
        let ids = refs.intersection(owned).copied().collect::<BTreeSet<_>>();
        module_surface_names(&loaded.env, module, &ids)
    };
    assert_eq!(
        intersection_names("Core.Classes.LawfulClasses", &loaded.lawful),
        names(&["leq_nat"])
    );
    assert_eq!(
        intersection_names("Data.Collections.Derived", &loaded.derived),
        names(&["bytes_nat_length", "nth"])
    );
    assert_eq!(
        intersection_names(CURSOR, &loaded.cursor),
        names(&["ArgLocation", "MkArgLocation"])
    );
    assert!(
        refs.is_disjoint(&loaded.numeric_sibling),
        "Process.Arguments must remain disjoint from Numeric"
    );
    assert!(
        refs.is_disjoint(&loaded.parsing_sibling),
        "Process.Arguments must remain disjoint from Parsing"
    );
}

/// Promise class: durable invariant.
///
/// MEASURED: a real selective-import client cannot name the redundant private
/// byte-lookup helper, while the exact inventory test sees every other
/// declaration. CLAIMED: publication does not expose implementation-only API.
/// THE GAP: the visibility-only source differential separately establishes
/// that the helper body itself did not move.
#[test]
fn process_arguments_implementation_helper_remains_private() {
    let mut loaded = direct_arguments();
    match loaded
        .env
        .elaborate_file(&format!("import {ARGUMENTS} (argument_bytes_at)"))
    {
        Err(ElabError::UnboundName { name, .. }) => {
            assert_eq!(name, format!("{ARGUMENTS}.argument_bytes_at"))
        }
        other => panic!("{ARGUMENTS}.argument_bytes_at must stay private, got {other:?}"),
    }
}
