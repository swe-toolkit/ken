//! V2 obligation extraction: obligation triples with stable ids, open context Γ,
//! and provenance (`22-obligations.md` §5/§1, §6).
//!
//! Consumes V1's `ElabResult` and produces `ExtractionResult` — the obligation
//! set keyed for the V3 prover (`22 §6`).
//!
//! **Absent-clause scan / exhaustiveness property (`22 §2.5`):** the `match` in
//! `obligation_id_suffix` has **no catch-all `_ ⇒ skip` arm** — every `ObligationKind`
//! variant is handled explicitly. Adding a new variant without an arm is a
//! **compile error**, not a silent miss. This is what makes "a missing clause is
//! a visible gap, not a silent drop" concrete.

use std::collections::HashSet;

use ken_kernel::{GlobalId, Term};

use crate::elab::{ElabResult, Obligation, ObligationKind};
use crate::error::Span;
use crate::ElabEnv;

/// Stable obligation identifier (`22 §1`, `24 §6`).
///
/// Format: `"{def_name}.{kind}.{index}"` — stable across edits unrelated to
/// the clause (the def_name + kind + sequential index within the def are fixed
/// by the clause identity, not by global position).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ObligationId(pub String);

/// Source clause kind for obligation provenance (`22 §2`, §1).
#[derive(Debug, Clone)]
pub enum ProvKind {
    /// `ensures ψ` or return-type refinement `{ x : A | φ }` (`22 §2.2`/§2.1).
    Ensures { index: usize },
    /// `prove name : φ` (`22 §2.4`).
    Prove,
    /// `law Name { field : φ }` field (`22 §2.4`).
    LawField { field_name: String },
    /// Open proof obligation generated for an unsatisfied call-site premise
    /// (`22 §2.3`). An undischarged hole exports as `unknown`.
    CallRequires,
    /// Value introduced at a refinement (`22 §2.1`).
    RefinementIntroduction,
    /// Runtime-tested contract at a foreign boundary (`21 §5.2`, `38 §3.3`).
    FfiRuntimeCheck,
    /// Partial-primitive side condition (`22 §2.4`, `35 §3`).
    /// `[placeholder — reifies in V4]`: requires runtime primitive recognition.
    PartialPrim,
}

/// Obligation provenance: source clause + originating span (`22 §1`).
#[derive(Debug, Clone)]
pub struct Provenance {
    pub kind: ProvKind,
    pub span: Span,
}

/// V2 obligation triple `⟨id, Γ ⊢ φ, provenance⟩` (`22 §1`).
///
/// The triple is the **V2→V3 interface unit** (`22 §6`): each maps to one
/// proof attempt → one verdict (`21 §5.1`).
///
/// **Context note (`22 §3/§4`):** `context` currently carries the
/// parameter telescope from V1's elaboration. Path-sensitive extensions —
/// `let`-equations, match scrutinee equations, `if`-branch conditions, and
/// induction hypotheses — require `Eq` (`16 §2`) and eliminator walking,
/// which are K2 prerequisites. Those extensions are
/// `[placeholder — reifies in V3]`.
#[derive(Debug, Clone)]
pub struct ObligationTriple {
    /// Stable identifier across unrelated edits (`22 §1`, `24 §6`).
    pub id: ObligationId,
    /// Kernel postulate id for the open hole (`21 §5.4`, `trusted_base()`).
    pub hole_id: GlobalId,
    /// Open hypothesis context Γ at the obligation site (`22 §3`).
    /// V1 level: parameter telescope. Path-sensitive extensions deferred to V3.
    pub context: Vec<Term>,
    /// Open goal `φ : Ω` in context Γ (`22 §1`). Body is substituted into
    /// the predicate (e.g., `ψ[b/result]` for an `ensures ψ` over body `b`).
    pub phi: Term,
    /// Pi-closed form: `Pi(context[0], Pi(context[1], ..., phi))`.
    /// The form submitted to the kernel for re-checking (`18 §4.5`).
    pub goal_closed: Term,
    /// Source clause provenance (`22 §1`).
    pub provenance: Provenance,
}

/// V2 extraction result: the obligation set for the V3 prover (`22 §6`).
///
/// **Completeness of extraction is the verification-soundness linchpin (`22
/// preamble`):** a missed obligation is **not** caught downstream — the V1
/// honesty guard catches generated-but-undischarged holes, not un-generated
/// sites. The absent-clause scan (§2.5) — and this extractor's exhaustive-
/// by-construction `match` — is the sole safeguard.
#[derive(Debug)]
pub struct ExtractionResult {
    pub obligations: Vec<ObligationTriple>,
}

/// Extract V2 obligation triples from a V1 `ElabResult` (`22 §5`).
///
/// Enriches V1's obligation holes with stable ids, open context Γ (recovered
/// by un-Pi-ing `goal_closed`), and provenance.
///
/// **Exhaustive by construction (§2.5):** every `ObligationKind` variant has
/// an explicit arm in `lift_obligation` — no catch-all skip. Path-sensitive
/// Γ accumulation for `Let`/`Elim`/`If` (§3/§4) is `[placeholder — reifies
/// in V3]` pending K2 `Eq`.
pub fn v2_extract(elab_result: &ElabResult) -> ExtractionResult {
    let def_name = &elab_result.name;
    let obligations = elab_result
        .obligations
        .iter()
        .map(|obl| lift_obligation(def_name, obl))
        .collect();
    ExtractionResult { obligations }
}

/// Pair V2 triples with their owner-free id tails for checked-core emission.
/// Diagnostic IDs remain the spelling-based V2 IDs made by `lift_obligation`.
pub fn v2_extract_with_suffixes(elab_result: &ElabResult) -> Vec<(String, ObligationTriple)> {
    elab_result
        .obligations
        .iter()
        .map(|obl| {
            (
                obligation_id_suffix(obl).0,
                lift_obligation(&elab_result.name, obl),
            )
        })
        .collect()
}

/// Each open proof obligation of `results`, with its hole and its `unknown`
/// diagnostic line.
///
/// An obligation is recorded where it arises, whether or not it is proved there.
/// It is open unless [`ElabEnv::claim_proved`] says that the kernel holds a proof
/// that rests on no open hole (`21 §5.4`). The answer never comes from the name or
/// the kind of the obligation. Foreign runtime checks have status `tested`, not
/// `unknown`, and are not open proof holes (`21 §5.2`, `22 §2.4`).
fn open_obligations<'r>(
    env: &ElabEnv,
    results: impl IntoIterator<Item = &'r ElabResult>,
) -> Vec<(GlobalId, String)> {
    let mut open = Vec::new();
    for result in results {
        for triple in v2_extract(result).obligations {
            if matches!(&triple.provenance.kind, ProvKind::FfiRuntimeCheck)
                || env.claim_proved(triple.hole_id)
            {
                continue;
            }
            let line = format!(
                "unknown {} at {}..{}: {:?}",
                triple.id.0, triple.provenance.span.start, triple.provenance.span.end, triple.phi,
            );
            open.push((triple.hole_id, line));
        }
    }
    open
}

/// Render every open proof obligation of `results` as an `unknown` diagnostic line.
pub fn render_open_obligations(env: &ElabEnv, results: &[ElabResult]) -> Vec<String> {
    let open = open_obligations(env, results);
    open.into_iter().map(|(_, line)| line).collect()
}

/// The open proof obligations of a whole run: those of every module that was loaded
/// for it, and those of `results`, which the front end has of the program itself.
///
/// They come in the order in which the declarations were made, a dependency first,
/// and each hole comes once, though a catalog unit's own results are on both sides.
/// The examples of a loaded module are not among its results.
pub fn open_obligations_of_run(env: &ElabEnv, results: &[ElabResult]) -> Vec<(GlobalId, String)> {
    let loaded = env.module_state.loaded_results_for_report();
    let mut all: Vec<&ElabResult> = loaded.values().flatten().chain(results).collect();
    all.sort_by_key(|result| result.def_id);
    let mut seen = HashSet::new();
    let mut open = open_obligations(env, all);
    open.retain(|(hole, _)| seen.insert(*hole));
    open
}

/// The lines of [`open_obligations_of_run`].
pub fn render_open_obligations_of_run(env: &ElabEnv, results: &[ElabResult]) -> Vec<String> {
    let open = open_obligations_of_run(env, results);
    open.into_iter().map(|(_, line)| line).collect()
}

/// Lift a V1 `Obligation` to a V2 `ObligationTriple`.
///
/// `obligation_id_suffix` handles every `ObligationKind` without a catch-all,
/// so adding a variant without its id tail is a compile error.
/// Owner-free id tail: kind plus owner-local ordinal or law field.
/// Exhaustive over `ObligationKind` — no catch-all arm (`22 §2.5`).
pub fn obligation_id_suffix(obl: &Obligation) -> (String, ProvKind) {
    match &obl.kind {
        ObligationKind::Ensures => (
            format!("ensures.{}", obl.id),
            ProvKind::Ensures {
                index: obl.id as usize,
            },
        ),
        ObligationKind::Prove => ("prove".to_string(), ProvKind::Prove),
        ObligationKind::LawField(field) => (
            format!("law.{}", field),
            ProvKind::LawField {
                field_name: field.clone(),
            },
        ),
        ObligationKind::PartialPrim => (format!("prim.{}", obl.id), ProvKind::PartialPrim),
        ObligationKind::Requires => (format!("requires.{}", obl.id), ProvKind::CallRequires),
        ObligationKind::RefinementIntroduction => (
            format!("refinement.{}", obl.id),
            ProvKind::RefinementIntroduction,
        ),
        // A `foreign` runtime-check slot: tested status (`21 §5.2`, `38 §3.3`).
        ObligationKind::FfiRuntimeCheck => (
            format!("ffi_runtime_check.{}", obl.id),
            ProvKind::FfiRuntimeCheck,
        ),
    }
}

fn lift_obligation(def_name: &str, obl: &Obligation) -> ObligationTriple {
    let (context, phi) = unclose_goal(&obl.goal_closed);
    let (suffix, prov_kind) = obligation_id_suffix(obl);

    ObligationTriple {
        id: ObligationId(format!("{}.{}", def_name, suffix)),
        hole_id: obl.hole_id,
        context,
        phi,
        goal_closed: obl.goal_closed.clone(),
        provenance: Provenance {
            kind: prov_kind,
            span: obl.span.clone(),
        },
    }
}

/// Recover open context and open goal from a Pi-closed goal.
///
/// `Pi(T₀, Pi(T₁, ..., phi))` → `([T₀, T₁, ...], phi)`.
/// Inverse of `close_goal` in `elab.rs`.
fn unclose_goal(goal_closed: &Term) -> (Vec<Term>, Term) {
    let mut context = Vec::new();
    let mut cur = goal_closed.clone();
    loop {
        match cur {
            Term::Pi(ty, body) => {
                context.push(*ty);
                cur = *body;
            }
            other => return (context, other),
        }
    }
}
