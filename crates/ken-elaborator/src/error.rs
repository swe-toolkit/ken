//! Surface-level elaboration errors (`39 §5.6`).

use std::fmt;

use ken_kernel::{GlobalId, KernelError, Level, LevelVar, Term};
use num_bigint::BigInt;

/// The determined classifier of a selected hidden recursive result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecursiveResultSort {
    Type(Level),
    Omega(Level),
}

/// A source span (byte offsets, 0-based).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    pub fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }
    pub fn zero() -> Self {
        Self::default()
    }
    pub fn merge(a: &Self, b: &Self) -> Self {
        Self {
            start: a.start.min(b.start),
            end: a.end.max(b.end),
        }
    }
}

/// The unmatched-pattern witness a non-exhaustive `match` names (`34 §4.1`):
/// the constructor together with the arity needed to render it as the
/// most-general applied pattern (`ConsVector _ _ _`), never a bare
/// constructor name. For a zero-arity constructor (`Blue`) the applied
/// pattern and the name coincide; for any constructor with arguments they do
/// not, which is exactly the property a bare `String` cannot express.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissingPatternWitness {
    pub constructor: String,
    pub arity: usize,
}

impl fmt::Display for MissingPatternWitness {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.constructor)?;
        for _ in 0..self.arity {
            write!(f, " _")?;
        }
        Ok(())
    }
}

/// Why a match arm is dead (`34 §4.2`). Total by construction: every arm the
/// reachability sweep reports carries exactly one of these, and `Subsumed`
/// cannot name an empty winner set. Ergonomics only -- `34 §4.2` mandates
/// that redundancy be detected, not that the diagnostic explain it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArmDeadCause {
    /// Earlier arms whose union already covers this arm's pattern. `first` is
    /// the winner discovered first in the matrix walk (`39 §2` item 6);
    /// `rest` holds any further distinct winners, which occur only when a
    /// wildcard/variable sub-pattern is shadowed at more than one leaf.
    Subsumed { first: Span, rest: Vec<Span> },
    /// The arm won at no leaf and no earlier arm claimed its pattern, so no
    /// value of the scrutinee type can reach it.
    NoInhabitants,
}

/// A V0 elaboration error (`39 §5.6`): parse, name-resolution, or type error.
#[derive(Debug, Clone)]
pub enum ElabError {
    /// A lexer/parser failure (`31 §8`, `32 §8`).
    ParseError { msg: String, span: Span },
    /// A non-ASCII letter appeared where an identifier could begin or continue.
    NonAsciiIdentifierCharacter { character: char, span: Span },
    /// A raw Unicode general-category `Cf` scalar appeared in source outside
    /// the sole U+FEFF-at-byte-zero byte-order-mark exception (`31 §1f`).
    /// Escapes remain data and therefore never produce this source-level error.
    RawFormatCharacter { character: char, span: Span },
    /// A backslash committed the lexer to an escape production that is
    /// unrecognized for its literal kind, malformed in shape, or well-shaped
    /// with an invalid value (`31 §3`). Takes precedence over the ordinary
    /// unterminated-literal error once the backslash is consumed. Emits no
    /// literal token; span starts at the backslash and excludes any
    /// interrupting delimiter, line boundary, or end of input.
    InvalidEscape { span: Span, reason: String },
    /// A `foreign` declaration's symbol or library name decoded to a string
    /// containing a Unicode control character (`38 §2.1`,
    /// LANG-FOREIGN-NAME-CONTROL-CHARS). Producer-side hygiene only -- this
    /// rejects control characters, it is not a well-formed-C-symbol policy,
    /// and it discharges no validation the eventual loader consumer owes.
    ForeignNameControlCharacter {
        /// `"symbol"` or `"library"`.
        which: &'static str,
        character: char,
        span: Span,
    },
    /// A forbidden documentary name in an anonymous boundary header.
    NamedBoundaryHeader { name: String, span: Span },
    /// A `capabilities` item named no supported effect family.
    UnknownCapabilityFamily { family: String, span: Span },
    /// The authority is not a constructor of the family's authority type.
    InvalidCapabilityAuthority {
        family: String,
        authority: String,
        /// The words that the family takes.
        allowed: &'static [&'static str],
        span: Span,
    },
    /// A program declared two authorities for the same effect family.
    DuplicateCapabilityFamily { family: String, span: Span },
    /// Package boundaries do not carry runtime capabilities in this round.
    PackageCapabilitiesNotAllowed { span: Span },
    /// A program's reachable effect row names a family absent from its
    /// boundary capability declaration.
    MissingCapability { effect: String, span: Span },
    /// An unresolved name at the name-resolution stage (`39 §5.3`).
    UnboundName { name: String, span: Span },
    /// A surface conditional's condition did not check against `Bool`.
    IfConditionNotBool { span: Span },
    /// A positional projection was applied to a non-Sigma value.
    PositionalProjectionNotPair { projection: u8, span: Span },
    /// An integer literal does not fit its expected fixed-width type.
    FixedWidthLiteralOutOfRange {
        literal: BigInt,
        target: &'static str,
        min: BigInt,
        max: BigInt,
        span: Span,
    },
    /// A structural-result selector resolved its operand, but that exact
    /// surface binding has no validated result association in this branch.
    StructuralResultOutOfScope {
        selector_span: Span,
        binding_span: Span,
    },
    /// A required field/evidence/result triple could not be derived.
    StructuralResultAssociationMissing { match_span: Span, field_span: Span },
    /// A field, evidence term, or result term participates in more than one
    /// candidate association.
    StructuralResultAssociationDuplicate {
        match_span: Span,
        field_spans: Vec<Span>,
    },
    /// Local evidence/result terms are crossed between source fields.
    StructuralResultAssociationSwapped {
        match_span: Span,
        first_field_span: Span,
        second_field_span: Span,
    },
    /// An association crosses generated-support provenance.
    StructuralResultAssociationForeign {
        match_span: Span,
        field_span: Span,
        expected_support: Option<GlobalId>,
        actual_support: Option<GlobalId>,
    },
    /// A nested-result selector used the spelling for the other sort.
    RecursiveResultSortMismatch {
        selector_span: Span,
        binding_span: Span,
        actual_classifier: RecursiveResultSort,
        required_spelling: &'static str,
    },
    /// Reserved for `LANG-SORT-META-CAPABILITY`: unreachable while elaborator
    /// metas are level-only, because they cannot hide the `Type`/`Omega` term
    /// constructor. There is deliberately no production raise site today.
    RecursiveResultSortAmbiguous {
        selector_span: Span,
        binding_span: Span,
        unresolved_result_type: Term,
        implicated_metavariables: Vec<LevelVar>,
    },
    /// The selected result's type inferred successfully, but its classifier
    /// did not reduce to either accepted universe constructor.
    RecursiveResultClassifierNotUniverse {
        selector_span: Span,
        binding_span: Span,
    },
    /// `old` reached elaboration in a space-operation `ensures`, but the
    /// reachable surface has no pre-state binding yet (`36 §4.3`).
    OldPreStateUnsupported { span: Span },
    /// `mut` or `becomes` appeared outside a block-scoped mutable cell
    /// (`36 §7.3`, class 4).
    MutationOutsideSpace { construct: String, span: Span },
    /// A block-form `space` appeared in a placement whose qualification and
    /// export contract is not part of the top-level P1 subset.
    UnsupportedSpacePlacement { placement: String, span: Span },
    /// A `space` named with a label the host inventory already gives a
    /// meaning (`36 §4.1`). Rows compare labels by name, so the space would
    /// be charged and discharged as that host effect.
    SpaceNameIsEffectLabel { name: String, span: Span },
    /// A `let` RHS whose effect signature differs from the enclosing one,
    /// where the `36 §2.4` signature inclusion is not built yet. An
    /// ill-typed RHS stays `TypeMismatch`.
    UnsupportedEffectInclusion {
        from: String,
        to: String,
        span: Span,
    },
    /// A `ConId` with no global declaration.
    UnresolvedCon { name: String, span: Span },
    /// Two distinct checked declarations occupy one canonical identity key.
    /// The two source descriptions are sorted so either declaration order
    /// produces the same diagnostic; `span` identifies the later admission.
    DeclarationIdentityCollision {
        identity: String,
        first: String,
        second: String,
        span: Span,
    },
    /// A different compilation unit claimed an exact qualified module path
    /// already owned by a successful file or in-memory unit (`33 §3.1`).
    ModuleOwnerClash {
        path: String,
        owner: String,
        claimant: String,
        span: Span,
    },
    /// A second top-level definition of a name already defined in the same
    /// compilation unit (`33 §3`, ADR 0014 MRES-5/MRES-7).
    DuplicateDefinition { name: String, span: Span },
    /// Two sum families declare a constructor with the same spelling
    /// (`LANG-CONSTRUCTOR-NAMESPACE-SHADOWING-GUARD`). The constructor namespace
    /// is flat, so the later insert would silently shadow the earlier binding
    /// and surface downstream as an unrelated `TypeMismatch`. Reports both
    /// declaration sites; coexistence (qualified/type-directed) is deliberately
    /// not offered.
    DuplicateConstructorSpelling {
        name: String,
        first_span: Span,
        second_span: Span,
    },
    /// A fixity declaration does not name a symbolic definition owned by this
    /// module. Imported identities cannot be re-scoped (`33 §6`).
    FixityTargetNotLocal { operator: String, span: Span },
    /// Two declarations assign different canonical fixities to one identity.
    ConflictingFixity {
        operator: String,
        first: crate::ast::Fixity,
        second: crate::ast::Fixity,
        first_span: Span,
        second_span: Span,
    },
    /// A non-associative operator was chained at one precedence without
    /// parentheses (`32 §6`).
    NonAssociativeInfix {
        operator: String,
        first_span: Span,
        second_span: Span,
    },
    /// A declared precedence is outside this surface's chosen `0..=9` range.
    InvalidFixityPrecedence { written: String, span: Span },
    /// A cross-file import revisited a unit on the active import stack
    /// (`33 §3.2`, ADR 0014 MRES-2). `cycle` is the closed path in import-edge
    /// order, rooted at the entry unit (for example, `A`, `B`, `A`).
    ImportCycle { cycle: Vec<String>, span: Span },
    /// A call's `requires` premise is not in scope, and this context has no
    /// channel through which to report the resulting hole.
    PremiseWithoutObligationChannel { span: Span },
    /// An elaborator obligation is not proved where it is generated, and
    /// this context has no channel through which to report the hole.
    ObligationWithoutChannel { span: Span },
    /// A branch-local subset proof requires this split to be retried with its
    /// checked equation binder. Consumed by the owning split, not reported as
    /// a user-facing refusal.
    RefinementSplitDemand { split_id: u64, span: Span },
    /// An open subset proof requires an equation from a split for which Ken
    /// cannot construct term evidence (notably recursive/indexed families).
    NonConvoyableRefinementSplit { span: Span },
    /// The elaborator surfaced a kernel type-mismatch (`39 §5.6`).
    TypeMismatch { span: Span, reason: String },
    /// A λ was checked against a non-Π type — V0 structural rejection (`39 §5.6`).
    LambdaVsNonFunction { span: Span },
    /// A non-Π head in application position (`39 §5.6`).
    NotAFunction { span: Span },
    /// Level meta unification failed (unsolvable constraint).
    LevelConflict { span: Span },
    /// The kernel rejected the emitted term (wrapped kernel error).
    KernelRejected { error: KernelError, span: Span },
    /// A constructor argument lives above its data family's universe.
    ///
    /// The kernel remains the authority for the rejection; this surface form
    /// adds source attribution and the existing explicit-family remedy.
    ConstructorUniverseViolation {
        data: String,
        constructor: String,
        argument_name: Option<String>,
        argument_index: usize,
        argument_level: Level,
        family_level: Level,
        span: Span,
    },
    /// A non-exhaustive match: `missing` names the unmatched pattern witness
    /// (`34 §4.1`) -- the uncovered constructor applied to wildcard
    /// placeholders for each of its arguments, not merely its name.
    ExhaustivenessError {
        missing: MissingPatternWitness,
        span: Span,
    },
    /// An inferred result type still mentions a pattern-local binder after
    /// leaving the arm; only an annotated, checked match can type that body.
    InferredMatchResultEscapesPattern {
        match_span: Span,
        arm_span: Span,
        escaping_binder: Option<String>,
    },
    /// Internal matrix-control signal, consumed only by its owning match entry.
    /// It must never escape into a user-facing diagnostic.
    MatrixResultDiscovered { owner: usize },
    /// A dead match arm (`34 §4.2`): `cause` says why (`ArmDeadCause`).
    ReachabilityError { span: Span, cause: ArmDeadCause },
    /// An instance declared outside the module of its class AND its head-type
    /// (`33 §5.3`, `39 §6.1`). The orphan check is a syntactic, per-module
    /// predicate that keeps canonicity per-module-decidable.
    OrphanInstance {
        class: String,
        head_type: String,
        span: Span,
    },
    /// One implicit head binder was used at two non-convertible sorts.
    InstanceHeadSortMismatch {
        name: String,
        first: Box<ken_kernel::Term>,
        second: Box<ken_kernel::Term>,
        span: Span,
    },
    /// Two instances registered under the same `(class, head-type)` key
    /// (`39 §6.1`). Reports both candidate spans.
    OverlappingInstances {
        class: String,
        head_type: String,
        first_span: Span,
        second_span: Span,
    },
    /// A real implicit search selected a canonical dictionary whose defining
    /// package is outside the active boundary's direct-use set (`33 §5.5.1`).
    UnadmittedInstance {
        defining_package: String,
        class: String,
        head_type: String,
        instance_id: ken_kernel::GlobalId,
        span: Span,
    },
    /// The instance resolver found multiple candidates and cannot pick
    /// silently (`39 §6.2`, `39 §6.7`).
    AmbiguousInstance {
        class: String,
        head_type: String,
        span: Span,
    },
    /// No instance found for the requested `(class, head-type)` (`39 §6.7`).
    NoInstance {
        class: String,
        ty: String,
        span: Span,
    },

    /// A standard-operator role (`33 §6.1`) is not published by the
    /// standard-operator home's export table.
    ///
    /// Layer 3 of the standard-identity design. This is the ABSENT arm, and it
    /// is deliberately distinct from [`Self::StandardOperatorRoleWrongShape`]:
    /// the two differ in what would change them. An unfilled role is closed by
    /// publishing the binding; a wrong-shaped one is closed by fixing the
    /// binding that is already published.
    StandardOperatorRoleUnfilled {
        /// The role's glyph, so the diagnostic names what a reader wrote.
        role: String,
        /// The standard-operator home consulted.
        home: String,
        span: Span,
    },

    /// A standard-operator role is published, but the binding behind it does
    /// not have the shape `33 §6.1` fixes for that role.
    ///
    /// The arm a presence-only check cannot produce. A binding that moved, was
    /// re-pointed, or drifted in arity stays PRESENT in the export table, so
    /// only a shape contract over the elaborated telescope distinguishes it
    /// from a correct one.
    StandardOperatorRoleWrongShape {
        role: String,
        /// The canonical binding the home published for this role.
        binding: String,
        /// What `33 §6.1` fixes for the role.
        expected: String,
        /// What the published binding actually is.
        found: String,
        span: Span,
    },
    /// Two standard-operator roles resolve to ONE defining binding.
    ///
    /// **A THIRD malformation of the home, not a variant of the other two.**
    /// `Unfilled` is closed by publishing a binding and `WrongShape` by fixing
    /// one already published; this is closed by publishing a SECOND, distinct
    /// binding, and collapsing it into either would tell the author to do the
    /// wrong thing. `§6.2` makes exactly that distinction for `≠`'s two
    /// refusals and calls an implementation that merges them non-conforming.
    ///
    /// **Why it must be refused rather than recorded.** `39 §6.9` keys
    /// completion on the defining `GlobalId`, so the adapter recovers a role
    /// by reverse lookup in the certified map -- and that is a FUNCTION only
    /// if the map's values are distinct. `certify_roles` builds it
    /// glyph -> canonical -> id with nothing that would stop
    /// `export (bool_and as ∧, bool_and as ∨)`, and under such a map an
    /// occurrence of one glyph could complete as the other role. The
    /// injectivity is cheap to enforce at the single place the map is built,
    /// so it is enforced there instead of being left as a stated invariant.
    StandardOperatorRolesShareABinding {
        /// The two role glyphs, in `ALL` order, so the message is stable.
        roles: (String, String),
        /// The canonical binding both resolved to.
        binding: String,
        /// The standard-operator home consulted.
        home: String,
        span: Span,
    },
    /// Two registered instance-head SPELLINGS resolve to one type identity.
    ///
    /// **A live detector for a registry hazard, sitting in the one place that
    /// can observe it.** `ClassEnv::instances` is keyed on a surface type
    /// NAME, so an expression site -- which holds the carrier's identity and
    /// no name -- finds its key by scanning for the registered name that
    /// resolves to that identity. When two do, the name-keyed registry cannot
    /// express which instance was meant, and picking one would resolve a
    /// coherence question by iteration order.
    ///
    /// Refusing makes the registry's own ambiguity visible. The structural
    /// closure is an identity-keyed instance registry, which reaches
    /// coherence, the orphan check, module re-export and `derive` -- a
    /// separate node.
    InstanceHeadSpellingsShareAnIdentity {
        /// The class whose instance table was scanned.
        class: String,
        /// The two registered spellings, sorted so the message is stable.
        spellings: (String, String),
        span: Span,
    },
    /// The instance found by an identity-keyed scan is for a DIFFERENT carrier
    /// than the occurrence's.
    ///
    /// **The confirmation that demotes the registry's NAME from a decision to
    /// a hint.** The scan finds its candidate by asking which registered
    /// spelling resolves to the carrier's identity TODAY -- and `globals` is a
    /// flat, mutable name table holding at most one id per name, so a spelling
    /// that meant one type at registration can mean another now. Two names to
    /// one id is an ambiguity a scan can detect; two ids to one name is a
    /// SUBSTITUTION it cannot, because the map has already forgotten the
    /// other.
    ///
    /// So the scan's answer is confirmed against the kernel-inferred type of
    /// the candidate dictionary, which carries the carrier in CORE with no
    /// name anywhere. A wrong hint then fails closed here instead of handing
    /// one carrier's dictionary to another.
    InstanceCarrierIdentityMismatch {
        /// The class being resolved.
        class: String,
        /// The registered spelling the scan matched.
        spelling: String,
        span: Span,
    },
    /// The `sct_check` on the reified dictionary group rejected the resolution
    /// chain — i.e. search would not terminate (`39 §6.4`, `17 §4.2`).
    /// Detected at admission time; never a search-time hang.
    NonTerminatingInstances { span: Span },
    /// A Strict source binder tried to introduce a reserved built-in spelling.
    BuiltinNameBinding { name: String, span: Span },
    /// `ken fmt` refused a unit because its output would not keep every
    /// comment of the input (`31-lexical`: every comment is retained).
    /// `comment` is the first missing comment's text and `span` its place in
    /// the formatter's input. The formatter returns this instead of writing.
    FormatterCommentLoss { comment: String, span: Span },
    /// An unqualified import clash (`33 §3.3`): a top-level local and a
    /// selective import, or two selective imports, bind distinct declarations.
    /// `sources` names every colliding qualified origin (the reject must
    /// name both, never pick silently).
    AmbiguousReference {
        name: String,
        sources: Vec<String>,
        span: Span,
    },
    /// Two distinct canonical declarations were assigned one published
    /// surface name by a re-export (`33 §4.3`).
    ReExportCollision {
        surface_name: String,
        existing: String,
        incoming: String,
        span: Span,
    },
    /// Catch-all for internal elaborator errors.
    Internal(String),
}

impl fmt::Display for ElabError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ElabError::ParseError { msg, span } => {
                write!(f, "parse error at {}-{}: {}", span.start, span.end, msg)
            }
            ElabError::NonAsciiIdentifierCharacter { character, span } => write!(
                f,
                "non-ASCII identifier character {:?} at {}-{}: identifiers are ASCII-only",
                character, span.start, span.end,
            ),
            ElabError::RawFormatCharacter { character, span } => write!(
                f,
                "raw Unicode format character U+{:04X} at {}-{}",
                *character as u32, span.start, span.end,
            ),
            ElabError::InvalidEscape { span, reason } => {
                write!(f, "invalid escape at {}-{}: {}", span.start, span.end, reason)
            }
            ElabError::ForeignNameControlCharacter { which, character, span } => write!(
                f,
                "foreign {} name at {}-{} contains the control character {:?} \
                 (likely written as an escape, e.g. `\\0`); foreign names may not \
                 contain Unicode control characters -- this rejects controls only, \
                 it is not a well-formed-C-symbol-name check",
                which, span.start, span.end, character,
            ),
            ElabError::NamedBoundaryHeader { name, span } => write!(
                f,
                "named boundary header at {}-{}: '{}' is forbidden; \
                 program/package headers are anonymous",
                span.start, span.end, name,
            ),
            ElabError::UnknownCapabilityFamily { family, span } => write!(
                f,
                "unknown capability family '{}' at {}-{}",
                family, span.start, span.end,
            ),
            ElabError::InvalidCapabilityAuthority {
                family,
                authority,
                allowed,
                span,
            } => write!(
                f,
                "invalid authority '{}' for capability family '{}' at {}-{}: it takes {}",
                authority, family, span.start, span.end, allowed.join(", "),
            ),
            ElabError::DuplicateCapabilityFamily { family, span } => write!(
                f,
                "duplicate capability family '{}' at {}-{}",
                family, span.start, span.end,
            ),
            ElabError::PackageCapabilitiesNotAllowed { span } => write!(
                f,
                "package capability clause at {}-{}: only program headers may \
                 declare capabilities",
                span.start, span.end,
            ),
            ElabError::MissingCapability { effect, span } => write!(
                f,
                "missing capability '{}' at {}-{}",
                effect, span.start, span.end,
            ),
            ElabError::UnboundName { name, span } => {
                write!(f, "unbound name '{}' at {}-{}", name, span.start, span.end)
            }
            ElabError::IfConditionNotBool { span } => write!(
                f,
                "conditional condition at {}-{} must have type Bool",
                span.start, span.end,
            ),
            ElabError::PositionalProjectionNotPair { projection, span } => write!(
                f,
                "positional projection .{} at {}-{} requires a pair type",
                projection, span.start, span.end,
            ),
            ElabError::FixedWidthLiteralOutOfRange {
                literal,
                target,
                min,
                max,
                span,
            } => write!(
                f,
                "integer literal {} at {}-{} is outside {}'s representable interval [{}..{}]",
                literal, span.start, span.end, target, min, max,
            ),
            ElabError::StructuralResultOutOfScope {
                selector_span,
                binding_span,
            } => write!(
                f,
                "StructuralResultOutOfScope at {}-{} for binding at {}-{}",
                selector_span.start, selector_span.end, binding_span.start, binding_span.end,
            ),
            ElabError::StructuralResultAssociationMissing {
                match_span,
                field_span,
            } => write!(
                f,
                "StructuralResultAssociationMissing in match {}-{} for field {}-{}",
                match_span.start, match_span.end, field_span.start, field_span.end,
            ),
            ElabError::StructuralResultAssociationDuplicate {
                match_span,
                field_spans,
            } => write!(
                f,
                "StructuralResultAssociationDuplicate in match {}-{} for fields {:?}",
                match_span.start, match_span.end, field_spans,
            ),
            ElabError::StructuralResultAssociationSwapped {
                match_span,
                first_field_span,
                second_field_span,
            } => write!(
                f,
                "StructuralResultAssociationSwapped in match {}-{} for fields {}-{} and {}-{}",
                match_span.start,
                match_span.end,
                first_field_span.start,
                first_field_span.end,
                second_field_span.start,
                second_field_span.end,
            ),
            ElabError::StructuralResultAssociationForeign {
                match_span,
                field_span,
                expected_support,
                actual_support,
            } => write!(
                f,
                "StructuralResultAssociationForeign in match {}-{} for field {}-{}: expected {:?}, found {:?}",
                match_span.start,
                match_span.end,
                field_span.start,
                field_span.end,
                expected_support,
                actual_support,
            ),
            ElabError::RecursiveResultSortMismatch {
                selector_span,
                binding_span,
                actual_classifier,
                required_spelling,
            } => write!(
                f,
                "RecursiveResultSortMismatch at {}-{} for binding at {}-{}: \
                 found {:?}; required `{}`",
                selector_span.start,
                selector_span.end,
                binding_span.start,
                binding_span.end,
                actual_classifier,
                required_spelling,
            ),
            ElabError::RecursiveResultSortAmbiguous {
                selector_span,
                binding_span,
                unresolved_result_type,
                implicated_metavariables,
            } => write!(
                f,
                "RecursiveResultSortAmbiguous at {}-{} for binding at {}-{}: \
                 unresolved result type {:?}, metavariables {:?}",
                selector_span.start,
                selector_span.end,
                binding_span.start,
                binding_span.end,
                unresolved_result_type,
                implicated_metavariables,
            ),
            ElabError::RecursiveResultClassifierNotUniverse {
                selector_span,
                binding_span,
            } => write!(
                f,
                "RecursiveResultClassifierNotUniverse at {}-{} for binding at {}-{}: \
                 selected result type is not classified by a universe",
                selector_span.start,
                selector_span.end,
                binding_span.start,
                binding_span.end,
            ),
            ElabError::OldPreStateUnsupported { span } => write!(
                f,
                "`old` in a space-operation ensures is not yet supported: \
                 no pre-state binding is available at {}-{}",
                span.start, span.end,
            ),
            ElabError::MutationOutsideSpace { construct, span } => write!(
                f,
                "`{construct}` is only valid for a mutable cell inside a space at {}-{}",
                span.start, span.end,
            ),
            ElabError::UnsupportedSpacePlacement { placement, span } => write!(
                f,
                "{placement} space block at {}-{} is unsupported; \
                 P1 admits top-level private spaces only",
                span.start, span.end,
            ),
            ElabError::SpaceNameIsEffectLabel { name, span } => write!(
                f,
                "space `{name}` at {}-{} takes the host effect label `{name}`; \
                 a `visits` row would read it as that host effect (36 §4.1), \
                 so give the space another name",
                span.start, span.end,
            ),
            ElabError::UnsupportedEffectInclusion { from, to, span } => write!(
                f,
                "unsupported: 36 §2.4 inclusion of effect signature {from} into \
                 the enclosing signature {to} at {}-{} is not built",
                span.start, span.end,
            ),
            ElabError::UnresolvedCon { name, span } => {
                write!(f, "unresolved type '{}' at {}-{}", name, span.start, span.end)
            }
            ElabError::DeclarationIdentityCollision {
                identity,
                first,
                second,
                ..
            } => write!(
                f,
                "declaration identity collision for `{identity}`: `{first}` and `{second}`",
            ),
            ElabError::ModuleOwnerClash {
                path,
                owner,
                claimant,
                span,
            } => write!(
                f,
                "module path `{path}` at {}-{} is owned by {owner}; {claimant} cannot claim it",
                span.start, span.end,
            ),
            ElabError::DuplicateDefinition { name, span } => write!(
                f,
                "duplicate definition '{}' at {}-{}: name already defined in this compilation unit",
                name, span.start, span.end,
            ),
            ElabError::DuplicateConstructorSpelling {
                name,
                first_span,
                second_span,
            } => write!(
                f,
                "duplicate constructor spelling '{}' at {}-{} and {}-{}: a constructor with this \
                 name is already declared in another sum family, and the constructor namespace is \
                 flat; rename one of the constructors",
                name, first_span.start, first_span.end, second_span.start, second_span.end,
            ),
            ElabError::FixityTargetNotLocal { operator, span } => write!(
                f,
                "fixity declaration for '{}' at {}-{} must name a symbolic operator defined in this module; imported fixity is not re-scopable",
                operator, span.start, span.end,
            ),
            ElabError::ConflictingFixity {
                operator,
                first,
                second,
                first_span,
                second_span,
            } => write!(
                f,
                "conflicting fixity declarations for '{}' at {}-{} and {}-{}: {:?} versus {:?}",
                operator,
                first_span.start,
                first_span.end,
                second_span.start,
                second_span.end,
                first,
                second,
            ),
            ElabError::NonAssociativeInfix {
                operator,
                first_span,
                second_span,
            } => write!(
                f,
                "non-associative operator '{}' cannot be chained without parentheses at {}-{} and {}-{}",
                operator,
                first_span.start,
                first_span.end,
                second_span.start,
                second_span.end,
            ),
            ElabError::InvalidFixityPrecedence { written, span } => write!(
                f,
                "invalid fixity precedence '{}' at {}-{}: expected a level in 0..=9",
                written, span.start, span.end,
            ),
            ElabError::ImportCycle { cycle, span } => write!(
                f,
                "import cycle at {}-{}: {}",
                span.start,
                span.end,
                cycle.join(" → "),
            ),
            ElabError::PremiseWithoutObligationChannel { span } => write!(
                f,
                "callee has an unmet `requires` premise at {}-{}, but this context cannot report an obligation",
                span.start, span.end,
            ),
            ElabError::ObligationWithoutChannel { span } => write!(
                f,
                "an obligation at {}-{} is not proved, but this context cannot report it",
                span.start, span.end,
            ),
            ElabError::RefinementSplitDemand { span, .. } => write!(
                f, "refinement split needs evidence at {}-{}", span.start, span.end,
            ),
            ElabError::NonConvoyableRefinementSplit { span } => write!(
                f, "refinement proof needs evidence unavailable in this recursive or indexed split at {}-{}",
                span.start, span.end,
            ),
            ElabError::TypeMismatch { span, reason } => {
                write!(f, "type mismatch at {}-{}: {}", span.start, span.end, reason)
            }
            ElabError::LambdaVsNonFunction { span } => {
                write!(
                    f,
                    "lambda checked against non-function type at {}-{}",
                    span.start, span.end
                )
            }
            ElabError::NotAFunction { span } => {
                write!(f, "not a function at {}-{}", span.start, span.end)
            }
            ElabError::LevelConflict { span } => {
                write!(f, "level conflict at {}-{}", span.start, span.end)
            }
            ElabError::KernelRejected { error, span } => {
                write!(
                    f,
                    "kernel rejected at {}-{}: {}",
                    span.start, span.end, error
                )
            }
            ElabError::ConstructorUniverseViolation {
                data,
                constructor,
                argument_name,
                argument_index,
                argument_level,
                family_level,
                span,
            } => {
                let argument = argument_name
                    .as_deref()
                    .map(|name| format!("'{}'", name))
                    .unwrap_or_else(|| format!("#{}", argument_index + 1));
                write!(
                    f,
                    "constructor argument {} of '{}' at {}-{} has universe {:?}, \
                     which exceeds data family '{}' universe {:?}; use the explicit \
                     family form `data {} : Type n where {{ … }}` with a sufficient n",
                    argument,
                    constructor,
                    span.start,
                    span.end,
                    argument_level,
                    data,
                    family_level,
                    data,
                )
            }
            ElabError::ExhaustivenessError { missing, span } => {
                write!(
                    f,
                    "non-exhaustive match at {}-{}: unmatched pattern '{}'",
                    span.start, span.end, missing
                )
            }
            ElabError::InferredMatchResultEscapesPattern {
                match_span,
                arm_span,
                escaping_binder,
            } => {
                write!(
                    f,
                    "inferred match result type at {}-{} escapes pattern arm at {}-{}",
                    match_span.start, match_span.end, arm_span.start, arm_span.end,
                )?;
                if let Some(name) = escaping_binder {
                    write!(f, " through binder '{name}'")?;
                }
                write!(f, "; annotate the match's result type")
            }
            ElabError::MatrixResultDiscovered { owner } => {
                write!(f, "internal error: match result discovery escaped owner {owner}")
            }
            ElabError::ReachabilityError { span, cause } => match cause {
                ArmDeadCause::Subsumed { first, rest } => {
                    write!(
                        f,
                        "redundant match arm at {}-{}: pattern already covered by the earlier arm(s) at {}-{}",
                        span.start, span.end, first.start, first.end
                    )?;
                    for s in rest {
                        write!(f, ", {}-{}", s.start, s.end)?;
                    }
                    Ok(())
                }
                ArmDeadCause::NoInhabitants => write!(
                    f,
                    "unreachable match arm at {}-{}: no value of the scrutinee type can match this pattern",
                    span.start, span.end
                ),
            },
            ElabError::OrphanInstance { class, head_type, span } => write!(
                f,
                "orphan instance at {}-{}: instance of '{}' for '{}' must be declared \
                 in the module of the class or the head type",
                span.start, span.end, class, head_type,
            ),
            ElabError::InstanceHeadSortMismatch { name, first, second, span } => write!(
                f, "instance head variable `{name}` has incompatible sorts {first:?} and {second:?} at {}..{}",
                span.start, span.end,
            ),
            ElabError::OverlappingInstances {
                class,
                head_type,
                first_span,
                second_span,
            } => write!(
                f,
                "overlapping instances at {}-{} and {}-{}: a canonical instance of '{}' for '{}' \
                 is already registered",
                first_span.start, first_span.end, second_span.start, second_span.end,
                class, head_type,
            ),
            ElabError::UnadmittedInstance {
                defining_package, class, head_type, instance_id, span,
            } => write!(
                f,
                "unadmitted instance at {}-{}: package '{}' defines {:?} for '{} {}'; \
                 add it to the boundary's admits list",
                span.start, span.end, defining_package, instance_id, class, head_type,
            ),
            ElabError::AmbiguousInstance { class, head_type, span } => write!(
                f,
                "ambiguous instance at {}-{}: multiple candidates for '{}' at '{}'; \
                 pass the dictionary explicitly",
                span.start, span.end, class, head_type,
            ),
            ElabError::NoInstance { class, ty, span } => write!(
                f,
                "no instance at {}-{}: no instance of '{}' found for '{}'",
                span.start, span.end, class, ty,
            ),
            ElabError::StandardOperatorRoleUnfilled { role, home, span } => write!(
                f,
                "standard operator '{}' has no meaning at {}-{}: the standard-operator \
                 home '{}' does not publish it (`33 §6.1`); export the binding for '{}' \
                 from that module",
                role, span.start, span.end, home, role,
            ),
            ElabError::StandardOperatorRoleWrongShape {
                role,
                binding,
                expected,
                found,
                span,
            } => write!(
                f,
                "standard operator '{}' is published at {}-{} but '{}' does not have the \
                 shape `33 §6.1` fixes for it: expected {}, found {}",
                role, span.start, span.end, binding, expected, found,
            ),
            ElabError::StandardOperatorRolesShareABinding {
                roles,
                binding,
                home,
                span,
            } => write!(
                f,
                "standard operators '{}' and '{}' both resolve to '{}' at {}-{}: the \
                 standard-operator home '{}' must publish a DISTINCT binding for each \
                 role (`33 §6.1`), because completion is keyed on the defining \
                 identity and cannot tell two roles apart when they share one",
                roles.0, roles.1, binding, span.start, span.end, home,
            ),
            ElabError::InstanceHeadSpellingsShareAnIdentity {
                class,
                spellings,
                span,
            } => write!(
                f,
                "instance heads '{}' and '{}' name one type at {}-{}, so the \
                 '{}' instance to use here cannot be determined: the instance \
                 registry is keyed on the spelling, and this occurrence knows \
                 only the type's identity",
                spellings.0, spellings.1, span.start, span.end, class,
            ),
            ElabError::InstanceCarrierIdentityMismatch {
                class,
                spelling,
                span,
            } => write!(
                f,
                "the '{}' instance registered for '{}' is for a different type \
                 than the one at {}-{}: the registry is keyed on the spelling \
                 and that spelling no longer names this occurrence's type",
                class, spelling, span.start, span.end,
            ),
            ElabError::NonTerminatingInstances { span } => write!(
                f,
                "non-terminating instance chain at {}-{}: SCT rejected the \
                 reified resolution group (cyclic or non-decreasing)",
                span.start, span.end,
            ),
            ElabError::BuiltinNameBinding { name, span } => {
                write!(f, "built-in binder {name} at {}-{}", span.start, span.end)
            }
            ElabError::FormatterCommentLoss { comment, span } => write!(
                f,
                "the formatter would drop the comment {comment:?} at {}-{}; \
                 the unit was not formatted",
                span.start, span.end,
            ),
            ElabError::AmbiguousReference { name, sources, span } => {
                let mut sorted = sources.clone();
                sorted.sort();
                write!(
                    f,
                    "ambiguous reference to '{}' at {}-{}: resolves to both {} — qualify to disambiguate",
                    name, span.start, span.end, sorted.join(" and "),
                )
            }
            ElabError::ReExportCollision {
                surface_name,
                existing,
                incoming,
                span,
            } => write!(
                f,
                "re-export collision at {}-{}: public name '{}' already denotes '{}', \
                 cannot republish distinct identity '{}'",
                span.start, span.end, surface_name, existing, incoming,
            ),
            ElabError::Internal(s) => write!(f, "internal error: {}", s),
        }
    }
}

impl std::error::Error for ElabError {}
