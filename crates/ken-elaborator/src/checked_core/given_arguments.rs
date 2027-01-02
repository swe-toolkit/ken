//! The arguments of a match that answers a function, handed into its arms.
//!
//! The type of such an answer may name the matched value, and then the normalizer cannot
//! move the arguments: a proof about the value has another type in each arm. Native code
//! has no value for a function that a match answers. So the decoder writes
//! ```text
//! (match n { Zero ↦ λp d. b; Suc m ↦ λp d. c }) proof x
//! ```
//! as
//! ```text
//! match n { Zero ↦ let p = proof in let d = x in b; Suc m ↦ let p = proof in let d = x in c }
//! ```
//! An arm still does its own work first and then computes the arguments, from left to right
//! (`42 §2`). Only an argument is moved that can be copied freely and that no work stands
//! in. The types are not checked again: [`same_form`] says that every arm takes the same
//! arguments, and each `λ` is held to that here.

use super::*;

/// What a match that answers a function takes as its next argument.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatchArgument {
    /// Nothing is there at run time.
    Proof,
    Value,
}

/// An argument on its way into an arm, under `up` binders of that.
#[derive(Clone, Copy)]
struct Given<'a> {
    semantic: &'a CheckedCoreSemanticInputs,
    argument: &'a CheckedCoreBodyTerm,
    /// Its checked term.
    term: &'a [u8],
    kind: MatchArgument,
    up: usize,
}

/// The arguments that a match with this `motive` of `binders` binders takes, if its answer
/// has one form. `None` if it can't be said of one whether it is a proof.
pub(super) fn of_motive(
    semantic: &CheckedCoreSemanticInputs,
    type_context: &[Vec<u8>],
    motive: &[u8],
    binders: usize,
) -> Result<Option<Vec<MatchArgument>>, String> {
    let answer = &motive[answer_of(motive, binders)?];
    same_form::arguments(semantic, type_context, answer, binders)
}

/// Whether what a match with this `motive` of `binders` binders answers has one form.
pub(super) fn has_one_form(
    semantic: &CheckedCoreSemanticInputs,
    type_context: &[Vec<u8>],
    motive: &[u8],
    binders: usize,
) -> Result<bool, String> {
    let answer = &motive[answer_of(motive, binders)?];
    same_form::has_one_form(semantic, type_context, answer, binders)
}

/// Whether the arguments that `view` takes can be handed into its arms at all. What a fold
/// answers for a child would be a function too, and the arm expects one.
pub(super) fn can_be_given(view: &CheckedCoreMatchView) -> bool {
    view.arguments.is_empty()
        || matches!(
            checked_match_uses_computational_recursive_hypothesis(view),
            Ok(false)
        )
}

/// `view` with `argument`, whose checked term is `term`, in each arm. `None` if it cannot
/// go there.
pub(super) fn give(
    semantic: &CheckedCoreSemanticInputs,
    mut view: CheckedCoreMatchView,
    argument: &CheckedCoreBodyTerm,
    term: &[u8],
) -> Result<Option<CheckedCoreMatchView>, String> {
    let kind = match argument {
        CheckedCoreBodyTerm::ErasedOmegaSubterm => MatchArgument::Proof,
        _ => MatchArgument::Value,
    };
    let given = Given {
        semantic,
        argument,
        term,
        kind,
        up: 0,
    };
    Ok(give_to_match(&mut view, 0, given)?.then_some(view))
}

/// The family of a match in `term` that still waits for a proof. Its arms would be functions
/// of one.
pub(super) fn waits_for_a_proof(term: &CheckedCoreBodyTerm) -> Option<&StableSymbol> {
    match term {
        CheckedCoreBodyTerm::Match(view) if view.arguments.contains(&MatchArgument::Proof) => {
            Some(&view.family_symbol)
        }
        _ => parts(term).into_iter().find_map(waits_for_a_proof),
    }
}

/// Where in a motive of `binders` binders its answer stands.
fn answer_of(motive: &[u8], binders: usize) -> Result<std::ops::Range<usize>, String> {
    let mut cursor = CanonicalCursor::new(motive);
    let mut tag = cursor.read_tag_ref()?;
    if tag == "ascript" {
        tag = cursor.read_tag_ref()?;
    }
    for binder in 0..binders {
        if tag != "lam" {
            return Err(format!("motive has {binder} binders instead of {binders}"));
        }
        skip_term(&mut cursor)?;
        if binder + 1 < binders {
            tag = cursor.read_tag_ref()?;
        }
    }
    let start = cursor.pos;
    skip_term(&mut cursor)?;
    Ok(start..cursor.pos)
}

/// The type of a function of type `ty` with `argument`, after `skip` other arguments that it
/// takes first. `None` if `ty` is no function type after all.
fn answer_for(
    semantic: &CheckedCoreSemanticInputs,
    ty: &[u8],
    argument: &[u8],
    skip: usize,
    names_left: &mut usize,
) -> Result<Option<Vec<u8>>, String> {
    let lifted =
        |binders: usize| rewrite_canonical_term(argument, CanonicalTypeEdit::Lift(binders as u64));
    if let Some(arms) = same_form::type_choice(semantic, ty)? {
        let mut answer = ty.to_vec();
        // From behind, so that the places in front stay.
        for (binders, place) in arms.into_iter().rev() {
            let argument = lifted(binders)?;
            let arm = &ty[place.clone()];
            let Some(arm) = answer_for(semantic, arm, &argument, skip, names_left)? else {
                return Ok(None);
            };
            answer.splice(place, arm);
        }
        return Ok(Some(answer));
    }
    let mut cursor = CanonicalCursor::new(ty);
    if cursor.read_tag_ref()? == "pi" {
        skip_term(&mut cursor)?;
        let answer = &ty[cursor.pos..];
        let Some(skip) = skip.checked_sub(1) else {
            let edit = CanonicalTypeEdit::Substitute(argument);
            return rewrite_canonical_term(answer, edit).map(Some);
        };
        let argument = lifted(1)?;
        let answer = answer_for(semantic, answer, &argument, skip, names_left)?;
        return Ok(answer.map(|answer| [&ty[..cursor.pos], &answer[..]].concat()));
    }
    match same_form::without_a_name(semantic, ty, names_left)? {
        Some(ty) => answer_for(semantic, &ty, argument, skip, names_left),
        None => Ok(None),
    }
}

/// Hands the argument into the arms of `view`. The arms bind `first` other ones in front of
/// it: the later fields of an outer pattern.
fn give_to_match(
    view: &mut CheckedCoreMatchView,
    first: usize,
    given: Given<'_>,
) -> Result<bool, String> {
    if !view.arguments.is_empty() {
        if view.arguments.get(first) != Some(&given.kind) {
            return Ok(false);
        }
        view.arguments.remove(first);
    }
    // The one proof that such a match takes is taken now.
    if std::mem::take(&mut view.convoy_erased_proof_binder)
        && (first > 0 || given.kind != MatchArgument::Proof)
    {
        return Ok(false);
    }
    // What a fold answers for a child would be a function of the argument too.
    if !matches!(
        checked_match_uses_computational_recursive_hypothesis(view),
        Ok(false)
    ) {
        return Ok(false);
    }
    let binders = view.indices.len() + 1;
    let place = answer_of(&view.motive, binders)?;
    let edit = CanonicalTypeEdit::Lift((given.up + binders) as u64);
    let argument = rewrite_canonical_term(given.term, edit)?;
    let mut names_left = same_form::MOST_NAMES;
    let answer = &view.motive[place.clone()];
    let answer = answer_for(given.semantic, answer, &argument, first, &mut names_left)?;
    let Some(answer) = answer else {
        return Ok(false);
    };
    view.motive.splice(place, answer);
    for branch in &mut view.branches {
        let own = branch.constructor.argument_count + branch.constructor.ih_binder_count();
        if !give_to_arm(&mut branch.method, own + first, given)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// `binders` more binders of the arm stand in front of what it answers.
fn give_to_arm(
    arm: &mut CheckedCoreBodyTerm,
    binders: usize,
    given: Given<'_>,
) -> Result<bool, String> {
    let under = Given {
        up: given.up + 1,
        ..given
    };
    match arm {
        CheckedCoreBodyTerm::Lambda { body, .. } if binders > 0 => {
            give_to_arm(body, binders - 1, under)
        }
        // A nested pattern: the arms of a match on the last field bind the other ones.
        CheckedCoreBodyTerm::Match(nested) if binders > 0 => {
            if !matches!(
                *nested.scrutinee,
                CheckedCoreBodyTerm::Variable {
                    de_bruijn_index: 0,
                    ..
                }
            ) {
                return Ok(false);
            }
            give_to_match(nested, binders, given)
        }
        _ if binders > 0 => Ok(false),
        CheckedCoreBodyTerm::Unreachable => Ok(true),
        CheckedCoreBodyTerm::Let { body, .. } => give_to_arm(body, 0, under),
        CheckedCoreBodyTerm::Match(nested) => give_to_match(nested, 0, given),
        CheckedCoreBodyTerm::Lambda {
            erased_parameter, ..
        } => {
            if *erased_parameter != (given.kind == MatchArgument::Proof) {
                return Ok(false);
            }
            let Some(value) = copied(given.argument, given.up)? else {
                return Ok(false);
            };
            let CheckedCoreBodyTerm::Lambda {
                parameter_type,
                erased_parameter,
                body,
            } = std::mem::replace(arm, CheckedCoreBodyTerm::Unreachable)
            else {
                unreachable!("the arm is a λ");
            };
            *arm = CheckedCoreBodyTerm::Let {
                value_type: parameter_type,
                erased_value: erased_parameter,
                value: Box::new(value),
                body,
            };
            Ok(true)
        }
        // An ordinary call. A function of a proof is none.
        _ => {
            let Some(value) = copied(given.argument, given.up)? else {
                return Ok(false);
            };
            if given.kind == MatchArgument::Proof {
                return Ok(false);
            }
            let function = std::mem::replace(arm, CheckedCoreBodyTerm::Unreachable);
            *arm = CheckedCoreBodyTerm::Application {
                function: Box::new(function),
                argument: Box::new(value),
            };
            Ok(true)
        }
    }
}

/// `term` under `up` more binders, if it can stand in each arm: no work is in it, so it
/// does not matter how often it is written, nor that the arm's own work comes first.
fn copied(term: &CheckedCoreBodyTerm, up: usize) -> Result<Option<CheckedCoreBodyTerm>, String> {
    let lifted = |term: &[u8]| rewrite_canonical_term(term, CanonicalTypeEdit::Lift(up as u64));
    let both = |a: &CheckedCoreBodyTerm, b: &CheckedCoreBodyTerm| {
        Ok::<_, String>(match (copied(a, up)?, copied(b, up)?) {
            (Some(a), Some(b)) => Some((Box::new(a), Box::new(b))),
            _ => None,
        })
    };
    Ok(Some(match term {
        CheckedCoreBodyTerm::Variable {
            de_bruijn_index,
            checked_node_id,
        } => CheckedCoreBodyTerm::Variable {
            de_bruijn_index: de_bruijn_index + up,
            checked_node_id: *checked_node_id,
        },
        CheckedCoreBodyTerm::IntegerLiteral { .. }
        | CheckedCoreBodyTerm::PrimitiveLiteral(_)
        | CheckedCoreBodyTerm::ConstructorReference(_)
        | CheckedCoreBodyTerm::DirectDeclarationCall { .. }
        | CheckedCoreBodyTerm::ImportedDeclarationCall(_)
        | CheckedCoreBodyTerm::ErasedOmegaSubterm => term.clone(),
        CheckedCoreBodyTerm::ErasedConstructorArgument { term } => {
            CheckedCoreBodyTerm::ErasedConstructorArgument {
                term: lifted(term)?,
            }
        }
        CheckedCoreBodyTerm::CarriedTypeArgument { term } => {
            CheckedCoreBodyTerm::CarriedTypeArgument {
                term: lifted(term)?,
            }
        }
        CheckedCoreBodyTerm::Application { function, argument } if builds(function) => {
            let Some((function, argument)) = both(function, argument)? else {
                return Ok(None);
            };
            CheckedCoreBodyTerm::Application { function, argument }
        }
        CheckedCoreBodyTerm::StructuralPair { first, second } => {
            let Some((first, second)) = both(first, second)? else {
                return Ok(None);
            };
            CheckedCoreBodyTerm::StructuralPair { first, second }
        }
        CheckedCoreBodyTerm::StructuralFirstProjection(pair) => match copied(pair, up)? {
            Some(pair) => CheckedCoreBodyTerm::StructuralFirstProjection(Box::new(pair)),
            None => return Ok(None),
        },
        CheckedCoreBodyTerm::StructuralSecondProjection(pair) => match copied(pair, up)? {
            Some(pair) => CheckedCoreBodyTerm::StructuralSecondProjection(Box::new(pair)),
            None => return Ok(None),
        },
        CheckedCoreBodyTerm::RecordSigmaProjection(view) => match copied(&view.base, up)? {
            Some(base) => {
                let mut view = view.clone();
                view.base = Box::new(base);
                CheckedCoreBodyTerm::RecordSigmaProjection(view)
            }
            None => return Ok(None),
        },
        _ => return Ok(None),
    }))
}

/// Whether `function` is a constructor with some of its arguments.
fn builds(function: &CheckedCoreBodyTerm) -> bool {
    match function {
        CheckedCoreBodyTerm::ConstructorReference(_) => true,
        CheckedCoreBodyTerm::Application { function, .. } => builds(function),
        _ => false,
    }
}

/// The terms that `term` is made of.
fn parts(term: &CheckedCoreBodyTerm) -> Vec<&CheckedCoreBodyTerm> {
    use CheckedCoreBodyTerm as T;
    match term {
        T::Variable { .. }
        | T::ChildResult { .. }
        | T::IntegerLiteral { .. }
        | T::DirectDeclarationCall { .. }
        | T::RecursiveDeclarationCall(_)
        | T::ImportedDeclarationCall(_)
        | T::PrimitiveLiteral(_)
        | T::ConstructorReference(_)
        | T::ErasedConstructorArgument { .. }
        | T::CarriedTypeArgument { .. }
        | T::ErasedOmegaSubterm
        | T::Unreachable => Vec::new(),
        T::PrimitiveApplication(view) => view.arguments.iter().collect(),
        T::Lambda { body, .. } => vec![body],
        T::Application { function, argument } => vec![function, argument],
        T::Let { value, body, .. } => vec![value, body],
        T::Match(view) => {
            let arms = view.branches.iter().map(|branch| &branch.method);
            std::iter::once(&*view.scrutinee).chain(arms).collect()
        }
        T::StructuralPair { first, second } => vec![first, second],
        T::StructuralFirstProjection(x) | T::StructuralSecondProjection(x) => vec![x],
        T::RecordSigmaConstruction(view) => {
            let fields = view.fields.iter().filter_map(|field| match field {
                CheckedCoreRecordSigmaFieldValue::Runtime { value, .. } => Some(&**value),
                CheckedCoreRecordSigmaFieldValue::Erased { .. } => None,
            });
            fields.collect()
        }
        T::RecordSigmaProjection(view) => vec![&view.base],
        T::DictionaryConstruction(view) => {
            let fields = view.fields.iter().filter_map(|field| match field {
                CheckedCoreDictionaryFieldValue::Runtime { value, .. } => Some(&**value),
                CheckedCoreDictionaryFieldValue::Erased { .. } => None,
            });
            fields.collect()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{indexed_type, indexed_type_fixture};
    use super::*;
    use ken_kernel::{GlobalId, Level, Term};

    /// The fixture, with `Nat` as a family with two constructors.
    fn fixture() -> (CheckedCoreSemanticInputs, StableSymbolTable) {
        let (mut semantic, table) = indexed_type_fixture();
        let nat = table.resolve_global(GlobalId(1)).unwrap().clone();
        let constructor = |name: &str, recursive: &[usize]| ConstructorMetadata {
            symbol: StableSymbol::constructor(&nat, name),
            argument_count: recursive.len(),
            target_index_count: 0,
            recursive_positions: recursive.to_vec(),
            lifted_ih_positions: Vec::new(),
            binder_ih_positions: Vec::new(),
            support_evidence: Vec::new(),
            lowerability: LowerabilityStatus::Supported,
        };
        semantic.data_metadata.insert(
            nat.clone(),
            DataMetadata {
                parameter_count: 0,
                index_count: 0,
                constructors: vec![constructor("Zero", &[]), constructor("Suc", &[0])],
                eliminator: LowerabilityStatus::Supported,
                lowerability: LowerabilityStatus::Supported,
            },
        );
        (semantic, table)
    }

    /// SOURCE: `spec/40-runtime/42-evaluation.md` §2; Architect evt_74fh9260n50qd. Promise
    /// class: durable invariant. MEASURED: a function type with one and with two of its
    /// arguments, each of which is named behind it, as it stands and as what both arms of a
    /// match answer. CLAIMED: the type of a match with an argument in its arms is that of
    /// its answer, in the scope where the match stands. THE GAP: three types.
    #[test]
    fn the_type_after_each_argument_is_that_of_the_answer() {
        let (semantic, table) = fixture();
        let bytes = |term: &Term| canonical_term_bytes(term, &table).unwrap();
        let nat = Term::indformer(GlobalId(1), vec![]);
        let ty = Term::ty(Level::zero());
        let vec = |parameter: usize, index: usize| {
            indexed_type(2, Term::var(parameter), Term::var(index))
        };
        // (a : Type) → (k : Nat) → Vec a k → Vec a n, where n is variable 0 outside.
        let function = Term::pi(
            ty.clone(),
            Term::pi(nat.clone(), Term::pi(vec(1, 0), vec(2, 3))),
        );
        // With variable 4 for a, and then with variable 6 for k.
        let first = Term::pi(nat.clone(), Term::pi(vec(5, 0), vec(6, 2)));
        let second = Term::pi(vec(4, 6), vec(5, 1));
        let choice = |answer: &Term| {
            let up = |by| ken_kernel::subst::shift(answer, by, 0);
            Term::Elim {
                fam: GlobalId(1),
                level_args: Vec::new(),
                params: Vec::new(),
                motive: Box::new(Term::lam(nat.clone(), ty.clone())),
                methods: vec![up(0), Term::lam(nat.clone(), Term::lam(ty.clone(), up(2)))],
                indices: Vec::new(),
                scrut: Box::new(Term::var(3)),
            }
        };
        let given = |function: &Term, argument: usize, skip: usize| {
            let argument = bytes(&Term::var(argument));
            let mut names = same_form::MOST_NAMES;
            answer_for(&semantic, &bytes(function), &argument, skip, &mut names).unwrap()
        };
        for shape in [
            &|t: &Term| t.clone() as Term,
            &choice as &dyn Fn(&Term) -> Term,
        ] {
            assert_eq!(given(&shape(&function), 4, 0), Some(bytes(&shape(&first))));
            assert_eq!(given(&shape(&first), 6, 0), Some(bytes(&shape(&second))));
        }
        // The second argument alone, behind one that the arm binds itself.
        let behind = Term::pi(ty, Term::pi(vec(0, 7), vec(1, 2)));
        assert_eq!(given(&function, 6, 1), Some(bytes(&behind)));
        assert_eq!(given(&nat, 4, 0), None);
    }

    /// SOURCE and promise class as above. MEASURED: an argument with a type in it, under an
    /// arm with two fields that has a `let` of its own in front of the `λ`. CLAIMED: every
    /// variable of the argument still means what it did, also in the checked type that is
    /// only carried along, and a proof is never taken for a value. THE GAP: one arm.
    #[test]
    fn an_argument_is_lifted_by_every_binder_that_it_passes() {
        let (semantic, table) = fixture();
        let bytes = |index: usize| canonical_term_bytes(&Term::var(index), &table).unwrap();
        let variable = |de_bruijn_index| CheckedCoreBodyTerm::Variable {
            de_bruijn_index,
            checked_node_id: None,
        };
        let pair = |index: usize| CheckedCoreBodyTerm::StructuralPair {
            first: Box::new(variable(index)),
            second: Box::new(CheckedCoreBodyTerm::CarriedTypeArgument { term: bytes(index) }),
        };
        let lambda = |erased_parameter, body| CheckedCoreBodyTerm::Lambda {
            parameter_type: Vec::new(),
            erased_parameter,
            body: Box::new(body),
        };
        let bound = |erased_value, value, body| CheckedCoreBodyTerm::Let {
            value_type: Vec::new(),
            erased_value,
            value: Box::new(value),
            body: Box::new(body),
        };
        // λx y. let z = y in λa. a
        let arm = |erased, inner: &dyn Fn(CheckedCoreBodyTerm) -> CheckedCoreBodyTerm| {
            let inner = bound(false, variable(0), inner(variable(0)));
            lambda(false, lambda(erased, inner))
        };
        let term = bytes(4);
        let argument = pair(4);
        let given = |kind| Given {
            semantic: &semantic,
            argument: &argument,
            term: &term,
            kind,
            up: 0,
        };
        let mut taken = arm(false, &|body| lambda(false, body));
        assert_eq!(
            give_to_arm(&mut taken, 2, given(MatchArgument::Value)),
            Ok(true)
        );
        assert_eq!(taken, arm(false, &|body| bound(false, pair(7), body)));
        for (erased, kind) in [(true, MatchArgument::Value), (false, MatchArgument::Proof)] {
            let mut refused = arm(false, &|body| lambda(erased, body));
            assert_eq!(give_to_arm(&mut refused, 2, given(kind)), Ok(false));
        }
    }

    /// SOURCE: Architect evt_kmas5e1vzqhc and evt_74fh9260n50qd. Promise class: durable
    /// invariant. MEASURED: a fold over a number that answers a function, whose arm reads
    /// what the fold answered for the child or does not, alone and as an arm of another
    /// match. CLAIMED: what it answered for the child would be a function that still waits
    /// for the argument, so no such fold is given one, also where it is an inner match. THE
    /// GAP: one family.
    #[test]
    fn a_fold_that_reads_the_answer_for_a_child_takes_no_argument() {
        let (semantic, table) = fixture();
        let nat = Term::indformer(GlobalId(1), vec![]);
        let int = Term::const_(GlobalId(6), vec![]);
        let motive = Term::lam(nat, Term::pi(int.clone(), int));
        let motive = canonical_term_bytes(&motive, &table).unwrap();
        let family = table.resolve_global(GlobalId(1)).unwrap();
        let variable = |de_bruijn_index| CheckedCoreBodyTerm::Variable {
            de_bruijn_index,
            checked_node_id: None,
        };
        let lambda = |body| CheckedCoreBodyTerm::Lambda {
            parameter_type: Vec::new(),
            erased_parameter: false,
            body: Box::new(body),
        };
        // match n { Zero ↦ zero; Suc child ↦ suc }, where `suc` stands under two binders.
        let fold = |zero, suc| {
            let methods = [zero, lambda(lambda(suc))];
            let constructors = &semantic.data_metadata[family].constructors;
            let branches = constructors
                .iter()
                .zip(methods)
                .map(|(constructor, method)| {
                    let constructor = CheckedCoreConstructorView {
                        checked_node_id: None,
                        symbol: constructor.symbol.clone(),
                        family_symbol: family.clone(),
                        level_args: Vec::new(),
                        family_parameter_count: 0,
                        family_index_count: 0,
                        argument_count: constructor.argument_count,
                        target_index_count: 0,
                        recursive_positions: constructor.recursive_positions.clone(),
                        lifted_ih_positions: Vec::new(),
                        support_evidence: Vec::new(),
                        constructor_lowerability: LowerabilityStatus::Supported,
                        family_lowerability: LowerabilityStatus::Supported,
                    };
                    CheckedCoreMatchBranchView {
                        constructor,
                        method,
                    }
                });
            CheckedCoreMatchView {
                family_symbol: family.clone(),
                level_args: Vec::new(),
                parameters: Vec::new(),
                motive: motive.clone(),
                indices: Vec::new(),
                scrutinee: Box::new(variable(0)),
                branches: branches.collect(),
                computational_recursive_hypotheses: true,
                convoy_erased_proof_binder: false,
                arguments: vec![MatchArgument::Value],
                support_elimination: None,
                lifted_host_match_ordinal: None,
                checked_node_id: None,
            }
        };
        let unread = || fold(lambda(variable(0)), lambda(variable(0)));
        // λd. result d, where `result` is the binder in front of `d`.
        let read = || {
            let call = CheckedCoreBodyTerm::Application {
                function: Box::new(variable(1)),
                argument: Box::new(variable(0)),
            };
            fold(lambda(variable(0)), lambda(call))
        };
        let term = canonical_term_bytes(&Term::var(3), &table).unwrap();
        let given = |view| give(&semantic, view, &variable(3), &term).unwrap();
        assert!(can_be_given(&unread()));
        assert!(!can_be_given(&read()));
        assert!(given(read()).is_none());
        let inner = |view| fold(CheckedCoreBodyTerm::Match(view), lambda(variable(0)));
        for view in [unread(), inner(unread())] {
            let view = given(view).expect("nobody reads the answer for a child");
            assert!(view.arguments.is_empty());
        }
        // The outer fold can take it, and the inner one cannot.
        assert!(can_be_given(&inner(read())));
        assert!(given(inner(read())).is_none());
    }
}
