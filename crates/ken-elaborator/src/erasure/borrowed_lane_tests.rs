use super::*;
use crate::checked_core::{canonical_term_bytes, CheckedCoreMatchView, StableSymbolTable};
use ken_kernel::{GlobalId, Term};

fn family(name: &str) -> StableSymbol {
    StableSymbol::declaration("borrowed_lane_pin", &[], name)
}

fn emitted_lane(
    family_symbol: StableSymbol,
    parameters: &[Term],
    symbols: &StableSymbolTable,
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
        scrutinee: Box::new(CheckedCoreBodyTerm::Variable { de_bruijn_index: 0, checked_node_id: None }),
        branches: vec![],
        computational_recursive_hypotheses: false,
        convoy_erased_proof_binder: false,
        support_elimination: None,
        lifted_host_match_ordinal: None,
    };
    let owner = family("probe");
    let lowered = lower_match_view(
        &view,
        &BTreeMap::new(),
        &checked_core::CheckedCoreSemanticInputs::default(),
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
        assert_eq!(emitted_lane(family("List"), &[ty], &symbols), lane);
    }
    for (fields, lane) in [
        ([p.clone(), bytes.clone()], ExcludedByCheckedType),
        ([bytes.clone(), p], ExcludedByCheckedType),
        ([bytes.clone(), bytes], ByCaseFamily),
    ] {
        assert_eq!(emitted_lane(family("Prod"), &fields, &symbols), lane);
    }
    assert_eq!(
        emitted_lane(family("ProcessInput"), &[], &symbols),
        ByCaseFamily
    );
}

/// MEASURED: a `const` app head survives on the case-family lane. CLAIMED:
/// erasure cannot treat a reducible definition as rigid. THE GAP: the encoded
/// head is pinned here independently of whether normalization exposes it.
#[test]
fn ordinary_match_borrowed_lane_ignores_const_head() {
    let mut symbols = StableSymbolTable::new();
    symbols.insert_global(GlobalId(0), family("Alias"));
    let alias = Term::app(Term::const_(GlobalId(0), vec![]), Term::var(0));
    assert_eq!(
        emitted_lane(family("List"), &[alias], &symbols),
        BorrowedLaneAdmission::ByCaseFamily,
    );
}
