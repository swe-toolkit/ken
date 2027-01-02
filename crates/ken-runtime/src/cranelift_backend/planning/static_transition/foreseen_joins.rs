//! The joins whose scalar lanes lowering would refuse for the kind of value they
//! return.
//!
//! A scalar lane takes a number, a truth value or an exit status. If an arm gives
//! anything else, lowering refuses the lanes, and the program is lowered again with a
//! word for that join (`compile_with_scalar_join_feedback`). Most kinds are plain in the
//! source, so the planner foresees those refusals, plans again, and spares the attempt.
//!
//! This decides nothing that lowering does not decide. A refusal that is not foreseen
//! costs an attempt. If a program is refused after one was foreseen, its build begins
//! again without foresight.

use std::collections::BTreeSet;

use super::aggregates::{host_answers_a_scalar, primitive_result_recipe};
use super::immediate_bridge::{
    classify_immediate_bridge, requires_heterogeneous_deforestation, ImmediateBridgeCause,
};
use super::joins_traps::{joins_before_match, JoinResultRepresentation, PlannedJoinResult};
use super::occurrences::StaticOriginId;
use super::StaticTransitionPlan;
use crate::cranelift_backend::surface::CraneliftBackendError;
use crate::{NativeProcessSymbols, RuntimeExpr, RuntimeValue};

/// Whether `expr` itself makes a value that no scalar lane takes. False also where the
/// kind is not plain: a binder, a projection, a call.
pub(super) fn makes_data(symbols: &NativeProcessSymbols, expr: &RuntimeExpr) -> bool {
    match expr {
        RuntimeExpr::Record { .. }
        | RuntimeExpr::Value(
            RuntimeValue::Bytes(_) | RuntimeValue::String(_) | RuntimeValue::Record { .. },
        ) => true,
        // The lanes of a terminal join take a `Ret` that holds an exit status, and no other.
        RuntimeExpr::Construct { constructor, args } if *constructor == symbols.itree_ret => {
            args.iter().any(|held| makes_data(symbols, held))
        }
        RuntimeExpr::Construct { constructor, .. }
        | RuntimeExpr::Value(RuntimeValue::Constructor { constructor, .. }) => ![
            &symbols.bool_true,
            &symbols.bool_false,
            &symbols.nat_zero,
            &symbols.nat_suc,
            &symbols.exit_success,
            &symbols.exit_failure,
            &symbols.itree_ret,
            &symbols.itree_vis,
        ]
        .contains(&constructor),
        // One that is missing here costs an attempt and is not wrong.
        RuntimeExpr::PrimitiveCall { primitive, .. } => {
            primitive_result_recipe(expr).is_some()
                || matches!(
                    primitive.symbol.as_str(),
                    "bytes_at"
                        | "bytes_concat"
                        | "bytes_encode"
                        | "list_to_bytes"
                        | "list_char_to_string"
                )
        }
        RuntimeExpr::Effect { operation, .. } => !host_answers_a_scalar(*operation),
        _ => false,
    }
}

#[cfg(test)]
thread_local! {
    static FAILS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Where the arms of a branch hand their value.
#[derive(Clone, Copy)]
enum Place {
    /// To the branch's own join.
    Join,
    /// On into the matches around it, whose scrutinee it chooses. The value reaches a
    /// join only as the answer of the outermost one, in that one's lanes.
    Matches {
        /// The innermost of these matches.
        innermost: StaticOriginId,
        /// Whether there is no other.
        only: bool,
        /// Whether the lanes of the outermost one are refused.
        refused: bool,
    },
}

/// The joins that lowering would refuse under `joins`, apart from those that are `forced`
/// already.
///
/// A refusal names the branch whose arm met the lanes. If the arms go on into the matches
/// around the branch, these lanes are not the branch's own, and it is still the branch
/// that is planned as a word, unless its arms may hold a function. Then only the match that
/// owns the lanes is (`refused_branch_takes_a_word`). So the walk goes from the outermost
/// match to the innermost branch, as `join_once_suffix` does.
///
/// Lowering knows more. It can choose an arm while it compiles, and then there is no join
/// for the word foreseen here. An arm can also go back into a call, or on into the body of a
/// `let` if its match is not joined before that (`match_joins_before_let_body`). In the
/// programs measured for this rule, neither changed the object.
pub(super) fn foreseen_refusals(
    plan: &StaticTransitionPlan<'_>,
    joins: &[Option<PlannedJoinResult>],
    forced: &BTreeSet<StaticOriginId>,
) -> Result<BTreeSet<StaticOriginId>, CraneliftBackendError> {
    #[cfg(test)]
    if FAILS.with(std::cell::Cell::get) {
        return Err(super::planner_error("foresight fails for a test"));
    }
    let occurrences = || plan.source_occurrences.iter().flatten();
    let mut inner = BTreeSet::new();
    for occurrence in occurrences() {
        let parts = handed_on(plan, occurrence.static_origin, occurrence.expr)?;
        inner.extend(parts.arms.into_iter().chain(parts.scrutinee));
        inner.extend(parts.fields.into_iter().flatten());
    }
    let refuses = |origin: StaticOriginId| {
        joins
            .get(origin.0 as usize)
            .copied()
            .flatten()
            .is_some_and(|join| {
                join.is_data && join.representation == JoinResultRepresentation::NativeScalarPair
            })
    };
    let mut refusals = BTreeSet::new();
    let mut pending: Vec<_> = occurrences()
        .map(|occurrence| occurrence.static_origin)
        .filter(|origin| !inner.contains(origin))
        .map(|origin| (origin, Place::Join))
        .collect();
    while let Some((origin, place)) = pending.pop() {
        let expr = plan.planned_occurrence_expr(origin)?;
        let parts = handed_on(plan, origin, expr)?;
        let join = joins.get(origin.0 as usize).copied().flatten();
        let (arms_place, refused) = match (expr, join) {
            (
                RuntimeExpr::If { .. }
                | RuntimeExpr::Match { .. }
                | RuntimeExpr::ComputationalMatch { .. },
                Some(join),
            ) => {
                let is_forced = forced.contains(&origin);
                match place {
                    Place::Join => (Place::Join, refuses(origin)),
                    // It is joined first, and the matches run once after it.
                    Place::Matches { innermost, .. }
                        if joins_before_match(is_recursion(plan, innermost)?, false, is_forced)
                            && plan.feeding_branch_has_word(origin, join.representation)? =>
                    {
                        (Place::Join, false)
                    }
                    // Its arms reach the lanes of the outermost match, or a word in their
                    // place (`process_composed_join_plan_token`).
                    Place::Matches { refused, .. } => (
                        place,
                        refused && !plan.join_may_take_process_carrier(origin)?,
                    ),
                }
            }
            _ => (place, false),
        };
        // Lanes of its own are refused in any case. Those of a match around it are foreseen
        // at that match, which this walk visits too.
        let own_lanes = matches!(place, Place::Join);
        if refused
            && !forced.contains(&origin)
            && (own_lanes || plan.refused_branch_takes_a_word(origin)?)
        {
            refusals.insert(origin);
        }
        pending.extend(parts.arms.into_iter().map(|arm| (arm, arms_place)));
        if let Some(scrutinee) = parts.scrutinee {
            // A match takes the arms of its scrutinee on only if each of them makes a
            // constructor. Any other scrutinee is lowered to its own join first.
            let scrutinee_expr = plan.planned_occurrence_expr(scrutinee)?;
            let feeds = matches!(expr, RuntimeExpr::ComputationalMatch { .. })
                || requires_heterogeneous_deforestation(scrutinee_expr);
            let place = if feeds {
                Place::Matches {
                    innermost: origin,
                    only: matches!(arms_place, Place::Join),
                    refused,
                }
            } else {
                Place::Join
            };
            pending.push((scrutinee, place));
        }
        // The match around a constructor takes it apart at once. If the case then matches on
        // a field, the arms that choose this field go on into that match.
        let bridge = match place {
            Place::Matches {
                innermost,
                only,
                refused,
            } => bridged_field(plan, innermost, expr)?.map(|(field, consumer)| {
                let refused = if only { refuses(consumer) } else { refused };
                (
                    field,
                    Place::Matches {
                        innermost: consumer,
                        only,
                        refused,
                    },
                )
            }),
            Place::Join => None,
        };
        for (position, field) in parts.fields.into_iter().enumerate() {
            let place = match bridge {
                Some((bridged, place)) if bridged == position => place,
                _ => Place::Join,
            };
            pending.extend(field.map(|field| (field, place)));
        }
    }
    Ok(refusals)
}

fn is_recursion(
    plan: &StaticTransitionPlan<'_>,
    origin: StaticOriginId,
) -> Result<bool, CraneliftBackendError> {
    let expr = plan.planned_occurrence_expr(origin)?;
    Ok(matches!(expr, RuntimeExpr::ComputationalMatch { .. }))
}

/// The field of the constructor `made` whose arms go on into a second match, and that
/// match, if `taker` takes the constructor apart (`classify_immediate_bridge`).
fn bridged_field(
    plan: &StaticTransitionPlan<'_>,
    taker: StaticOriginId,
    made: &RuntimeExpr,
) -> Result<Option<(usize, StaticOriginId)>, CraneliftBackendError> {
    let RuntimeExpr::Construct { constructor, args } = made else {
        return Ok(None);
    };
    let case = match plan.planned_occurrence_expr(taker)? {
        RuntimeExpr::Match { cases, .. } => cases
            .iter()
            .position(|case| case.constructor == *constructor && case.binders == args.len())
            .map(|index| (index, &cases[index].body, 0)),
        RuntimeExpr::ComputationalMatch { cases, .. } => cases
            .iter()
            .position(|case| {
                case.constructor == *constructor && case.argument_binders == args.len()
            })
            .map(|index| (index, &cases[index].body, cases[index].ih_binder_count())),
        _ => None,
    };
    let Some((index, body, hypotheses)) = case else {
        return Ok(None);
    };
    let Some(bridge) = classify_immediate_bridge(body, args, hypotheses)
        .filter(|bridge| bridge.cause == ImmediateBridgeCause::Heterogeneous)
    else {
        return Ok(None);
    };
    let mut consumer = plan.semantic.child_origin(taker, 1 + index)?;
    if matches!(body, RuntimeExpr::CheckedSubcontinuationFrame { .. }) {
        consumer = plan.semantic.child_origin(consumer, 0)?;
    }
    Ok(Some((bridge.selected_field, consumer)))
}

/// The parts of an expression that the walk follows. Not one that is lowered in a function
/// of its own: its value comes back as a word.
#[derive(Default)]
struct HandedOn {
    /// The children that give the value of the expression.
    arms: Vec<StaticOriginId>,
    /// The child whose value goes into the cases.
    scrutinee: Option<StaticOriginId>,
    /// The fields of a constructor, by position.
    fields: Vec<Option<StaticOriginId>>,
}

fn handed_on(
    plan: &StaticTransitionPlan<'_>,
    origin: StaticOriginId,
    expr: &RuntimeExpr,
) -> Result<HandedOn, CraneliftBackendError> {
    let here = |position| -> Result<Option<StaticOriginId>, CraneliftBackendError> {
        let child = plan.semantic.child_origin(origin, position)?;
        Ok((!plan.semantic.crosses_function_owner(origin, child)?).then_some(child))
    };
    let (arms, has_scrutinee) = match expr {
        RuntimeExpr::Construct { args, .. } => {
            let fields = (0..args.len()).map(here).collect::<Result<_, _>>()?;
            return Ok(HandedOn {
                fields,
                ..HandedOn::default()
            });
        }
        RuntimeExpr::CheckedBracketFinalizer { .. }
        | RuntimeExpr::CheckedJoinSite { .. }
        | RuntimeExpr::CheckedSubcontinuationFrame { .. }
        | RuntimeExpr::CheckedRecursiveInvocation { .. }
        | RuntimeExpr::CheckedComputationalIHSlots { .. }
        | RuntimeExpr::CheckedComputationalIHInvocation { .. } => (0..1, false),
        RuntimeExpr::Let { .. } => (1..2, false),
        RuntimeExpr::If { .. } => (1..3, false),
        RuntimeExpr::Match { cases, .. } => (1..1 + cases.len(), true),
        RuntimeExpr::ComputationalMatch { cases, .. } => (1..1 + cases.len(), true),
        _ => (0..0, false),
    };
    let mut parts = HandedOn::default();
    for position in arms {
        parts.arms.extend(here(position)?);
    }
    if has_scrutinee {
        parts.scrutinee = here(0)?;
    }
    Ok(parts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        RuntimeMatchCase, RuntimePartiality, RuntimePrimitive, RuntimeTrap, RuntimeTrapCode,
    };
    use JoinResultRepresentation::{CarrierWord, NativeScalarPair};

    fn choice(scrutinee: RuntimeExpr, cases: [(&str, usize, RuntimeExpr); 2]) -> RuntimeExpr {
        RuntimeExpr::Match {
            scrutinee: Box::new(scrutinee),
            cases: cases
                .map(|(constructor, binders, body)| RuntimeMatchCase {
                    constructor: format!("ctor:{constructor}"),
                    binders,
                    body,
                })
                .into(),
            default: RuntimeTrap {
                code: RuntimeTrapCode::PatternMatchFailure,
                message: "no case".to_string(),
            },
            borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
        }
    }

    fn by_truth(yes: RuntimeExpr, no: RuntimeExpr) -> RuntimeExpr {
        let truth = RuntimeExpr::Value(RuntimeValue::Bool(true));
        choice(
            truth,
            [
                ("prelude::Bool::True", 0, yes),
                ("prelude::Bool::False", 0, no),
            ],
        )
    }

    fn by_option(scrutinee: RuntimeExpr, some: RuntimeExpr, none: RuntimeExpr) -> RuntimeExpr {
        choice(
            scrutinee,
            [
                ("fixture::Option::Some", 1, some),
                ("fixture::Option::None", 0, none),
            ],
        )
    }

    fn made(constructor: &str, args: Vec<RuntimeExpr>) -> RuntimeExpr {
        RuntimeExpr::Construct {
            constructor: format!("ctor:{constructor}"),
            args,
        }
    }

    fn number() -> RuntimeExpr {
        RuntimeExpr::Value(RuntimeValue::Int(7.into()))
    }

    fn octets() -> RuntimeExpr {
        RuntimeExpr::Value(RuntimeValue::Bytes(b"seven".to_vec()))
    }

    /// The representation of the join at `expr`, of the one that chooses its scrutinee,
    /// and so on inwards, in the plan of a first attempt.
    fn from_the_outside(expr: &RuntimeExpr, joins: usize) -> Vec<JoinResultRepresentation> {
        let plan = super::super::plan_static_transition_graph_with_symbols(
            expr,
            &Default::default(),
            &NativeProcessSymbols::legacy_prelude(),
            super::super::AbiRootIngress::Value,
            true,
        )
        .expect("the expression plans");
        let mut origin = plan.root_static_origin().expect("a root");
        let mut found = Vec::new();
        for _ in 0..joins {
            found.push(
                plan.join_plan_token(origin)
                    .expect("a planned join")
                    .representation,
            );
            origin = plan.semantic.child_origin(origin, 0).expect("a scrutinee");
        }
        found
    }

    /// Durable invariant. SOURCE: `merge_scalar_operand`, which takes a number, a truth
    /// value and an exit status, and refuses anything else. MEASURED: the planned storage
    /// of a choice between a value of each kind and a second value of that kind.
    /// CLAIMED: a kind that lowering refuses is a word at the first attempt, and a number
    /// keeps its lanes. THE GAP: the arms are built here;
    /// `cat_rt_native_programs_are_lowered_once` counts the attempts of whole programs.
    #[test]
    fn a_choice_between_values_that_are_no_numbers_is_a_word_at_the_first_attempt() {
        let primitive = |symbol: &str, args| RuntimeExpr::PrimitiveCall {
            primitive: RuntimePrimitive {
                symbol: symbol.to_string(),
                partiality: RuntimePartiality::Total,
            },
            args,
        };
        let record = || RuntimeExpr::Record {
            fields: vec![("size".to_string(), number())],
        };
        for (label, value, expected) in [
            ("octets", octets(), CarrierWord),
            (
                "a text",
                RuntimeExpr::Value(RuntimeValue::String("seven".into())),
                CarrierWord,
            ),
            ("a record", record(), CarrierWord),
            (
                "a constructor with a field",
                made("fixture::Option::Some", vec![number()]),
                CarrierWord,
            ),
            (
                "a constructor alone",
                made("fixture::Option::None", vec![]),
                CarrierWord,
            ),
            (
                "octets made",
                primitive("bytes_concat", vec![octets(), octets()]),
                CarrierWord,
            ),
            (
                "a list made",
                primitive("bytes_to_list", vec![octets()]),
                CarrierWord,
            ),
            ("a number", number(), NativeScalarPair),
            (
                "a number made",
                primitive("add_int", vec![number(), number()]),
                NativeScalarPair,
            ),
            (
                "an action that answers octets",
                made("prelude::ITree::Ret", vec![octets()]),
                CarrierWord,
            ),
            (
                "an action that answers a status",
                made(
                    "prelude::ITree::Ret",
                    vec![RuntimeExpr::Construct {
                        constructor: NativeProcessSymbols::legacy_prelude().exit_success,
                        args: vec![],
                    }],
                ),
                NativeScalarPair,
            ),
            (
                "a length",
                primitive("bytes_length", vec![octets()]),
                NativeScalarPair,
            ),
            (
                "a truth value",
                made("prelude::Bool::True", vec![]),
                NativeScalarPair,
            ),
            (
                "a natural number",
                made("prelude::Nat::Zero", vec![]),
                NativeScalarPair,
            ),
        ] {
            let choice = by_truth(value.clone(), value);
            assert_eq!(from_the_outside(&choice, 1), [expected], "{label}");
        }
    }

    /// Durable invariant. SOURCE: `join_once_suffix` and `requires_heterogeneous_deforestation`:
    /// the arms of a branch that chooses a scrutinee go on into the match if each makes a
    /// constructor, unless the branch has a word. MEASURED: the planned
    /// storage of such a branch and of the matches around it. CLAIMED: the branch gets a
    /// word exactly where lowering would refuse the lanes that its arms reach, which are
    /// those of the outermost match. So its own kind does not count, and the code that
    /// comes out is that of a build with refusals. THE GAP: as for the row above.
    #[test]
    fn a_branch_that_chooses_a_scrutinee_follows_the_outermost_match() {
        let option = || {
            by_truth(
                made("fixture::Option::Some", vec![number()]),
                made("fixture::Option::None", vec![]),
            )
        };
        let truth = || {
            by_truth(
                made("prelude::Bool::True", vec![]),
                made("prelude::Bool::False", vec![]),
            )
        };
        let by = |scrutinee, yes, no| {
            choice(
                scrutinee,
                [
                    ("prelude::Bool::True", 0, yes),
                    ("prelude::Bool::False", 0, no),
                ],
            )
        };
        for (label, expr, expected) in [
            (
                "data chosen, a number answered",
                by_option(option(), number(), number()),
                vec![NativeScalarPair, NativeScalarPair],
            ),
            (
                "a truth value chosen, octets answered",
                by(truth(), octets(), octets()),
                vec![CarrierWord, CarrierWord],
            ),
            (
                // Not every arm makes a constructor, so lowering does not take them on.
                "a truth value chosen, one arm a value, octets answered",
                by(
                    by_truth(
                        made("prelude::Bool::True", vec![]),
                        RuntimeExpr::Value(RuntimeValue::Bool(false)),
                    ),
                    octets(),
                    octets(),
                ),
                vec![CarrierWord, NativeScalarPair],
            ),
            (
                "octets answered at the end of a chain",
                by(
                    by_option(
                        option(),
                        made("prelude::Bool::True", vec![]),
                        made("prelude::Bool::False", vec![]),
                    ),
                    octets(),
                    octets(),
                ),
                vec![CarrierWord, CarrierWord, CarrierWord],
            ),
            (
                "a number answered at the end of a chain",
                by(
                    by_option(
                        option(),
                        made("prelude::Bool::True", vec![]),
                        made("prelude::Bool::False", vec![]),
                    ),
                    number(),
                    number(),
                ),
                vec![NativeScalarPair, NativeScalarPair, NativeScalarPair],
            ),
        ] {
            assert_eq!(from_the_outside(&expr, expected.len()), expected, "{label}");
        }
    }

    /// Durable invariant. SOURCE: `join_once_suffix`: a branch with a word is joined before
    /// the match around it, and `boundary_transfer_admissibility`: no word carries a
    /// function. MEASURED: the planned storage of a match that answers octets and of the
    /// branch that chooses its scrutinee, with a function and with a number in the
    /// constructor. CLAIMED: the lanes of the match are foreseen as refused in both; the
    /// branch gets a word only if its arms hold no function. THE GAP: as for the row above.
    #[test]
    fn a_branch_that_chooses_a_function_keeps_its_lanes() {
        let function = || RuntimeExpr::LexicalClosure {
            captures: vec![],
            params: vec!["p".to_string()],
            body: Box::new(RuntimeExpr::Var(0)),
        };
        for (label, held, expected) in [
            ("a function", function(), [CarrierWord, NativeScalarPair]),
            ("a number", number(), [CarrierWord, CarrierWord]),
        ] {
            // Two constructors: a branch that repeats one gets a word in any case.
            let chosen = by_truth(
                made("fixture::Option::Some", vec![held]),
                made("fixture::Option::None", vec![]),
            );
            let expr = by_option(chosen, octets(), octets());
            assert_eq!(from_the_outside(&expr, 2), expected, "{label}");
        }
    }

    /// Durable invariant. SOURCE: `classify_immediate_bridge`: where a match takes a
    /// constructor apart and its case matches on a field, the arms that choose this field
    /// go on into that second match. MEASURED: the planned storage of a choice in a field,
    /// with a number and with octets as the answer of the second match, and with a case
    /// that does not look at the field. CLAIMED: the choice follows the lanes that its
    /// arms reach. THE GAP: as for the row above.
    #[test]
    fn a_choice_in_a_field_follows_the_match_that_takes_the_field() {
        let kind = |name: &str| made(&format!("fixture::Kind::{name}"), vec![]);
        let by_kind = |leaf: RuntimeExpr, other: RuntimeExpr| {
            choice(
                RuntimeExpr::Var(0),
                [
                    ("fixture::Kind::Leaf", 0, leaf),
                    ("fixture::Kind::Other", 0, other),
                ],
            )
        };
        for (label, case, answer, expected) in [
            (
                "a number answered",
                by_kind(number(), number()),
                number(),
                NativeScalarPair,
            ),
            (
                "octets answered",
                by_kind(octets(), octets()),
                octets(),
                CarrierWord,
            ),
            ("the field is not taken", number(), number(), CarrierWord),
        ] {
            let in_a_field = by_truth(kind("Leaf"), kind("Other"));
            let chosen = by_truth(
                made("fixture::Option::Some", vec![in_a_field]),
                made("fixture::Option::None", vec![]),
            );
            let expr = by_option(chosen, case, answer);
            let plan = plan_with(&expr, &super::super::WordJoins::first()).expect("it plans");
            let mut origin = plan.root_static_origin().expect("a root");
            // The scrutinee, its first arm, and the field of the constructor there.
            for position in [0, 1, 0] {
                origin = plan
                    .semantic
                    .child_origin(origin, position)
                    .expect("a child");
            }
            let join = plan.join_plan_token(origin).expect("a planned join");
            assert_eq!(join.representation, expected, "{label}");
        }
    }

    fn plan_with<'a>(
        expr: &'a RuntimeExpr,
        words: &super::super::WordJoins,
    ) -> Result<StaticTransitionPlan<'a>, CraneliftBackendError> {
        super::super::plan_static_transition_graph_with_symbols_and_forced_carrier(
            expr,
            &Default::default(),
            &NativeProcessSymbols::legacy_prelude(),
            super::super::AbiRootIngress::Value,
            true,
            words,
        )
    }

    /// Durable invariant. SOURCE: `build_join_result_plan`: foresight only spares an
    /// attempt. MEASURED: the plan of an expression, and what the driver and lowering are
    /// told, when foresight ends in an error. CLAIMED: an error of foresight costs no
    /// program its build; the plan is the one without foresight. THE GAP: the error is
    /// made here.
    #[test]
    fn a_plan_that_foresight_cannot_finish_is_the_plan_without_it() {
        let expr = by_truth(octets(), octets());
        let words = super::super::WordJoins::first();
        let representation = || {
            let plan = plan_with(&expr, &words).expect("it plans");
            let root = plan.root_static_origin().expect("a root");
            plan.join_plan_token(root)
                .expect("a planned join")
                .representation
        };
        assert_eq!(representation(), CarrierWord, "with foresight");
        FAILS.with(|fails| fails.set(true));
        let failed = representation();
        FAILS.with(|fails| fails.set(false));
        assert_eq!(failed, NativeScalarPair, "without");
        assert!(
            words.all().is_empty() && !words.changed.get(),
            "nothing was foreseen"
        );
    }

    /// Durable invariant. SOURCE: `joins_before_match`: under a recursion only a forced
    /// branch is joined first. MEASURED: what the planner foresees for a branch that
    /// chooses the scrutinee of a recursion which answers octets, and `changed`.
    /// CLAIMED: the branch is told to lowering although its own plan is a word without
    /// foresight, and the driver knows that foresight had a part. THE GAP: no attempt is
    /// lowered here.
    #[test]
    fn a_branch_that_feeds_a_recursion_is_foreseen_although_it_has_a_word() {
        let case = |constructor: &str, argument_binders| crate::RuntimeComputationalMatchCase {
            constructor: format!("ctor:{constructor}"),
            argument_binders,
            recursive_positions: Vec::new(),
            lifted_host_positions: Vec::new(),
            body: octets(),
        };
        let expr = RuntimeExpr::ComputationalMatch {
            scrutinee: Box::new(by_truth(
                made("fixture::Option::Some", vec![number()]),
                made("fixture::Option::None", vec![]),
            )),
            cases: vec![
                case("fixture::Option::Some", 1),
                case("fixture::Option::None", 0),
            ],
            default: RuntimeTrap {
                code: RuntimeTrapCode::PatternMatchFailure,
                message: "no case".to_string(),
            },
        };
        let without = super::super::WordJoins::only_refused();
        let plan = plan_with(&expr, &without).expect("it plans");
        let root = plan.root_static_origin().expect("a root");
        let branch = plan.semantic.child_origin(root, 0).expect("a scrutinee");
        assert_eq!(
            plan.join_plan_token(branch).unwrap().representation,
            CarrierWord
        );
        assert!(
            without.all().is_empty() && !without.changed.get(),
            "nothing is foreseen"
        );

        let words = super::super::WordJoins::first();
        plan_with(&expr, &words).expect("it plans");
        assert!(
            words.all().contains(&branch),
            "the branch is told to lowering"
        );
        assert!(
            words.changed.get(),
            "the driver is told that foresight had a part"
        );
    }

    /// Durable invariant. SOURCE: `process_composed_join_plan_token`, which gives a word to
    /// a `Match` and an error to any other branch. MEASURED: the answer for a `Match`
    /// planned as a pair and for an `If` planned as a word, without transports and with
    /// them. CLAIMED: lowering and the planner's walk ask this one function. THE GAP: the
    /// transports come from another plan; `wc` has both in one program.
    #[test]
    fn with_transports_a_match_has_a_word_before_the_next_match_and_no_other_branch_has() {
        let truth = || RuntimeExpr::Value(RuntimeValue::Bool(true));
        let choice = by_truth(number(), number());
        let test = RuntimeExpr::If {
            scrutinee: Box::new(truth()),
            then_expr: Box::new(octets()),
            else_expr: Box::new(octets()),
        };
        let nested = super::super::tests::contspec_nested_fixture();
        let transports = plan_with(&nested, &super::super::WordJoins::only_refused())
            .expect("the fixture plans")
            .pre_schema_transport_sources
            .clone();
        assert!(!transports.is_empty(), "the fixture has a transport");
        for (label, expr, own, without, with) in [
            ("a match", &choice, NativeScalarPair, false, true),
            ("an if", &test, CarrierWord, true, false),
        ] {
            let mut plan = plan_with(expr, &super::super::WordJoins::first()).expect("it plans");
            let root = plan.root_static_origin().expect("a root");
            assert_eq!(
                plan.join_plan_token(root).unwrap().representation,
                own,
                "{label}"
            );
            assert_eq!(
                plan.feeding_branch_has_word(root, own).unwrap(),
                without,
                "{label}"
            );
            plan.pre_schema_transport_sources = transports.clone();
            assert_eq!(
                plan.feeding_branch_has_word(root, own).unwrap(),
                with,
                "{label}"
            );
        }
    }
}
