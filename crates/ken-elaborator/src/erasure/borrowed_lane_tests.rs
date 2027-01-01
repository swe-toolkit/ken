use super::*;
use crate::checked_core::{
    canonical_decl_bytes, canonical_term_bytes, CheckedCoreMatchView, CheckedCoreSemanticInputs,
    StableSymbolTable,
};
use ken_kernel::{Decl, GlobalId, Level, PrimReduction, Term};

fn family(name: &str) -> StableSymbol {
    StableSymbol::declaration("borrowed_lane_pin", &[], name)
}

fn emitted_lane(
    family_symbol: StableSymbol,
    parameters: &[Term],
    symbols: &StableSymbolTable,
    package: &CheckedCoreSemanticInputs,
) -> BorrowedLaneAdmission {
    // Isolate the ordinary erasure constructor from normalization and branch
    // lowering. Canonical parameter bytes come from the checked-core writer.
    let view = CheckedCoreMatchView {
        family_symbol,
        level_args: vec![],
        parameters: parameters
            .iter()
            .map(|term| canonical_term_bytes(term, symbols).unwrap())
            .collect(),
        motive: vec![],
        indices: vec![],
        scrutinee: Box::new(CheckedCoreBodyTerm::Variable {
            de_bruijn_index: 0,
            checked_node_id: None,
        }),
        branches: vec![],
        computational_recursive_hypotheses: false,
        convoy_erased_proof_binder: false,
        arguments: Vec::new(),
        support_elimination: None,
        lifted_host_match_ordinal: None,
        checked_node_id: None,
    };
    let owner = family("probe");
    let lowered = lower_match_view(
        &view,
        &BTreeMap::new(),
        package,
        &mut vec![owner.clone()],
        &owner,
        1,
        None,
    )
    .expect("ordinary checked match erases");
    let RuntimeExpr::Match { borrowed_lane, .. } = lowered else {
        panic!("ordinary checked match must emit an ordinary runtime Match");
    };
    borrowed_lane
}

/// MEASURED: erasure emits exclusion for rigid incompatible parameters, not
/// just for a constructor set. CLAIMED: Bytes, Prod and unknown heads retain
/// case-family admission. THE GAP: synthetic checked views isolate the field;
/// they do not measure the native dispatcher or source normalization.
#[test]
fn ordinary_match_borrowed_lane_follows_rigid_parameters() {
    use BorrowedLaneAdmission::{ByCaseFamily, ExcludedByCheckedType};
    let package = CheckedCoreSemanticInputs::default();
    let mut symbols = StableSymbolTable::new();
    let mut ind = |id, name| {
        symbols.insert_global(GlobalId(id), family(name));
        Term::indformer(GlobalId(id), vec![])
    };
    let p = ind(0, "P");
    let dir_entry = ind(1, "DirEntry");
    let bytes = ind(2, "Bytes");
    let prod = ind(3, "Prod");
    let pair = Term::app(Term::app(prod, bytes.clone()), bytes.clone());
    for (ty, lane) in [
        (p.clone(), ExcludedByCheckedType),
        (dir_entry, ExcludedByCheckedType),
        (bytes.clone(), ByCaseFamily),
        (pair, ByCaseFamily),
        (Term::var(0), ByCaseFamily),
    ] {
        assert_eq!(
            emitted_lane(family("List"), &[ty], &symbols, &package),
            lane
        );
    }
    for (fields, lane) in [
        ([p.clone(), bytes.clone()], ExcludedByCheckedType),
        ([bytes.clone(), p], ExcludedByCheckedType),
        ([bytes.clone(), bytes], ByCaseFamily),
    ] {
        assert_eq!(
            emitted_lane(family("Prod"), &fields, &symbols, &package),
            lane
        );
    }
    assert_eq!(
        emitted_lane(family("ProcessInput"), &[], &symbols, &package),
        ByCaseFamily
    );
}

/// One symbol table and the declarations that a checked package holds for it.
#[derive(Default)]
struct Package {
    symbols: StableSymbolTable,
    inputs: CheckedCoreSemanticInputs,
    next: u32,
}

impl Package {
    fn symbol(&mut self, name: &str) -> GlobalId {
        let id = GlobalId(self.next);
        self.next += 1;
        self.symbols.insert_global(id, family(name));
        id
    }

    fn declare(&mut self, decl: Decl) -> Term {
        let id = decl.id();
        let bytes = canonical_decl_bytes(&decl, &self.symbols).unwrap();
        self.inputs
            .declarations
            .insert(self.symbols.resolve_global(id).unwrap().clone(), bytes);
        Term::const_(id, vec![])
    }

    fn primitive(&mut self, name: &str, reduction: PrimReduction) -> Term {
        let id = self.symbol(name);
        self.declare(Decl::Primitive {
            id,
            level_params: vec![],
            ty: Term::ty(Level::Zero),
            reduction,
        })
    }

    fn alias(&mut self, name: &str, body: Term) -> Term {
        let id = self.symbol(name);
        self.declare(Decl::Transparent {
            id,
            level_params: vec![],
            ty: Term::ty(Level::Zero),
            body,
        })
    }

    /// The named list elements whose lane is not `lane`.
    fn elements_not_on<'a>(
        &self,
        lane: BorrowedLaneAdmission,
        elements: &[(&'a str, &Term)],
    ) -> Vec<&'a str> {
        elements
            .iter()
            .filter(|(_, element)| {
                let element = [(*element).clone()];
                emitted_lane(family("List"), &element, &self.symbols, &self.inputs) != lane
            })
            .map(|(name, _)| *name)
            .collect()
    }
}

/// SOURCE: docs/program/issues/RT-NATIVE-CHARACTER-LIST-KEEPS-THE-INPUT-LANE.md,
/// AC-2, for the sigma rows. No spec section names a compiler's lanes; a wrong
/// one breaks spec 45 §4. Promise class: durable invariant.
///
/// MEASURED: the lane that erasure emits for a primitive element, a sigma, an
/// alias and a pair, read from encoded declarations. CLAIMED: a match leaves the borrowed
/// lane when its checked type cannot be one of the process input's lists or
/// pairs. THE GAP: that the input holds no other list or pair is a fact about
/// the native entry point, which the argv and env rows of ken-cli exercise.
#[test]
fn ordinary_match_leaves_borrowed_lane_for_types_outside_the_process_input() {
    use BorrowedLaneAdmission::{ByCaseFamily, ExcludedByCheckedType};
    let mut package = Package::default();
    let prod = package.symbol("Prod");
    let pair = |a: &Term, b: &Term| {
        Term::app(
            Term::app(Term::indformer(prod, vec![]), a.clone()),
            b.clone(),
        )
    };
    let bytes = package.primitive("Bytes", PrimReduction::OpaqueType);
    let string = package.primitive("String", PrimReduction::OpaqueType);
    let word = package.alias("Word", string.clone());
    let label = package.alias("Label", word.clone());
    let text_entry = pair(&bytes, &string);
    let entry_alias = package.alias("Entry", text_entry.clone());
    let raw = package.alias("Raw", bytes.clone());
    let raw_entry = pair(&raw, &bytes);
    let nested = pair(&pair(&bytes, &bytes), &bytes);
    // The shape of `Char`: a value and a fact about it.
    let int = package.primitive("Int", PrimReduction::OpaqueType);
    let refined = Term::sigma(int, Term::var(0));
    let character = package.alias("Char", refined.clone());
    let marked = pair(&bytes, &character);

    let leaving = [
        ("String", &string),
        ("an alias of String", &word),
        ("an alias of that alias", &label),
        ("Prod Bytes String", &text_entry),
        ("an alias of Prod Bytes String", &entry_alias),
        ("Prod (Prod Bytes Bytes) Bytes", &nested),
        ("a sigma", &refined),
        ("an alias of a sigma", &character),
        ("Prod Bytes of a sigma", &marked),
    ];
    let none: [&str; 0] = [];
    assert_eq!(
        package.elements_not_on(ExcludedByCheckedType, &leaving),
        none
    );
    let staying = [
        ("Bytes", &bytes),
        ("an alias of Bytes", &raw),
        ("Prod Bytes Bytes", &pair(&bytes, &bytes)),
        ("Prod Raw Bytes", &raw_entry),
        ("Prod Bytes of a variable", &pair(&bytes, &Term::var(0))),
        ("a variable", &Term::var(0)),
    ];
    assert_eq!(package.elements_not_on(ByCaseFamily, &staying), none);
    assert_eq!(
        emitted_lane(
            family("Prod"),
            &[bytes, string],
            &package.symbols,
            &package.inputs
        ),
        ExcludedByCheckedType,
    );
}

/// MEASURED: constant heads that are not a primitive type. CLAIMED: each may
/// still become `Bytes`, or cannot be read, so the case-family lane stays.
/// THE GAP: the encoded head is pinned here independently of whether
/// normalization exposes it.
#[test]
fn ordinary_match_keeps_borrowed_lane_for_unresolved_const_heads() {
    let mut package = Package::default();
    let sealed = package.symbol("Sealed");
    let sealed = package.declare(Decl::Opaque {
        id: sealed,
        name: "Sealed".to_string(),
        level_params: vec![],
        ty: Term::ty(Level::Zero),
    });
    let missing = Term::const_(package.symbol("Missing"), vec![]);
    let operation = package.primitive(
        "operation",
        PrimReduction::Op {
            symbol: "operation",
        },
    );
    let applied = Term::app(package.alias("Applied", Term::var(0)), Term::var(0));
    let (ping, pong) = (package.symbol("Ping"), package.symbol("Pong"));
    for (id, other) in [(ping, pong), (pong, ping)] {
        package.declare(Decl::Transparent {
            id,
            level_params: vec![],
            ty: Term::ty(Level::Zero),
            body: Term::const_(other, vec![]),
        });
    }
    let staying = [
        ("an opaque definition", &sealed),
        ("a missing declaration", &missing),
        ("a primitive that is not a type", &operation),
        ("an applied alias", &applied),
        (
            "two aliases that name each other",
            &Term::const_(ping, vec![]),
        ),
    ];
    let none: [&str; 0] = [];
    assert_eq!(
        package.elements_not_on(BorrowedLaneAdmission::ByCaseFamily, &staying),
        none
    );
}
