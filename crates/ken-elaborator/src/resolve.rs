//! Name resolution: surface AST → resolved AST (`39 §5.3`, `21 §6.1`).
//!
//! V1 additions: resolves `requires`/`ensures` clause lists, scopes `result`
//! only into `ensures`, scopes `old` only into `space`-op `ensures`, resolves
//! `{x:A|φ}` refinement types, `prove`, and `law` declarations.
//! L2 additions: `data` declarations, `type` aliases, `match` expressions,
//! type application (`T a b`).

use ken_kernel::GlobalId;
use std::{
    cell::Cell,
    collections::{HashMap, HashSet},
    rc::Rc,
};

use crate::ast::{
    BinOp, ClassField, ConstructorSignatureArg, Decl, DefKeyword, EffectRowSyntax,
    ExplicitDataCtor, Expr, InfixOperator, InstanceConstraint, LetBinding, LiteralPat, MatchArm,
    NumLit, PatKind,
    SpaceCell, SpaceOperation, Type,
};
use crate::error::{ElabError, Span};
use num_bigint::BigInt;

/// A resolved constructor declaration (from `data` decl resolution).
#[derive(Clone, Debug)]
pub(crate) struct RCtorDecl {
    pub name: String,
    pub args: Vec<RType>,
    pub field_labels: Option<Vec<String>>,
    pub span: Span,
}

/// A resolved data-head parameter or constructor telescope entry.
#[derive(Clone, Debug)]
pub(crate) struct RTelescopeEntry {
    pub name: Option<String>,
    pub ty: RType,
    pub span: Span,
}

/// A resolved constructor in an explicit `data ... where` family declaration.
#[derive(Clone, Debug)]
pub(crate) struct RExplicitCtorDecl {
    pub name: String,
    pub args: Vec<RTelescopeEntry>,
    /// `None` means simple default-result sugar; only valid for non-indexed
    /// explicit families.
    pub result: Option<RType>,
    pub span: Span,
}

/// A resolved pattern.
#[derive(Clone, Debug)]
pub(crate) struct RPattern {
    pub kind: RPatKind,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub(crate) struct RRecordPatField {
    pub label: String,
    pub pattern: RPattern,
    pub label_span: Span,
}

#[derive(Clone, Debug)]
pub(crate) enum RPatKind {
    Wild,
    /// The optional slot makes a record-contained variable occurrence-backed:
    /// declaration-order projection columns need not become lexical binders.
    Var(String, Option<usize>),
    Ctor(String, Vec<RPattern>),
    /// Imported constructor selected at a checked provider; its name is
    /// diagnostic only and must never be re-looked-up in mutable globals.
    CheckedCtor(String, GlobalId, Vec<RPattern>),
    Tuple(Vec<RPattern>),
    Record(Vec<RRecordPatField>),
    As(Box<RPattern>, String, usize),
    Or(Vec<RPattern>),
    /// Value literal plus an optional occurrence slot used by record/or layout.
    Literal(LiteralPat, Option<usize>),
}

/// A resolved match arm.
#[derive(Clone, Debug)]
pub(crate) struct RMatchArm {
    pub pat: RPattern,
    pub guard: Option<RExpr>,
    pub body: RExpr,
    pub span: Span,
    /// De Bruijn binders seen by the guard and body beyond the match scope:
    /// pattern value slots plus the optional equation binder. Occurrence-backed
    /// pattern aliases are lexical names, not additional binder slots.
    pub scope_width: usize,
}

#[derive(Clone, Debug)]
pub(crate) struct RSpaceCell {
    pub name: String,
    pub ty: RType,
    pub init: RExpr,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub(crate) struct RSpaceOperation {
    pub name: String,
    pub params: Vec<(String, RType)>,
    pub ret_ty: RType,
    pub requires: Vec<RExpr>,
    pub ensures: Vec<RExpr>,
    pub visits: Option<EffectRowSyntax>,
    pub body: RExpr,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub(crate) struct RSpaceDecl {
    pub name: String,
    pub cells: Vec<RSpaceCell>,
    pub operations: Vec<RSpaceOperation>,
    pub span: Span,
    /// Set during resolution, so spine-free legacy declarations never enter
    /// the post-predeclaration reassociation traversal.
    pub contains_infix_spine: bool,
}

/// A resolved declaration (`21 §6.2`).
#[derive(Clone, Debug)]
pub(crate) struct RDecl {
    pub name: String,
    pub ty: Option<RType>,
    pub body: RExpr,
    /// Set during resolution, so spine-free legacy declarations never enter
    /// the post-predeclaration reassociation traversal.
    pub contains_infix_spine: bool,
    /// Resolved `requires` propositions (V1; empty for V0 programs).
    pub requires: Vec<RExpr>,
    /// Resolved `ensures` propositions (V1; result in scope).
    pub ensures: Vec<RExpr>,
    pub span: Span,
    pub kind: RDeclKind,
}

/// A resolved class field declaration, with optional SURF-2 purity metadata.
#[derive(Clone, Debug)]
pub(crate) struct RClassField {
    pub purity: Option<DefKeyword>,
    pub name: String,
    pub ty: RType,
}

/// A resolved named-field record entry.
#[derive(Clone, Debug)]
pub(crate) struct RRecordField {
    pub name: String,
    pub ty: RType,
}

/// A resolved prerequisite dictionary on an instance declaration.
#[derive(Clone, Debug)]
pub(crate) struct RInstanceConstraint {
    pub class_name: String,
    /// Selected imported class identity; local classes defer to admission.
    pub class_id: Option<ken_kernel::GlobalId>,
    pub head_type: RType,
    pub binder: String,
}

/// Discriminates the declaration kind for elaboration dispatch.
#[derive(Clone, Debug)]
pub(crate) enum RDeclKind {
    /// A definition using legacy `view` or SURF-1 `const`/`fn`/`proc`.
    /// `constraints` shares the instance-path binder representation and is
    /// resolved through `resolve_instance_dictionary` before body elaboration.
    View {
        keyword: DefKeyword,
        is_space_op: bool,
        /// The parameters written on the declaration, not lambdas in its body
        /// or Pi binders that belong to its result type.
        param_count: usize,
        constraints: Vec<RInstanceConstraint>,
        visits: Option<EffectRowSyntax>,
    },
    /// A `let` binding.
    Let,
    /// A `prove name : φ` standalone obligation.
    Prove,
    /// `prop P ... : Omega where { ... }`.
    Prop { intros: Vec<RPropIntro> },
    /// `theorem name ... : theorem = proof`.
    Theorem,
    /// `proof p for subject ... : theorem = proof`.
    AttachedProof { subject: String, proof_name: String },
    /// A `law Name (param) { field : φ ; … }` bundle.
    Law {
        param: String,
        fields: Vec<(String, RExpr)>,
    },
    /// A `data D p₁…pₙ = C₁ τ… | …` inductive type (`34 §1`).
    DataDecl {
        type_params: Vec<String>,
        ctors: Vec<RCtorDecl>,
    },
    /// A `data D (Δp) : (Δi) -> Type where { ... }` inductive family (`34 §2`).
    ExplicitDataDecl {
        params: Vec<RTelescopeEntry>,
        indices: Vec<RTelescopeEntry>,
        level: Option<u32>,
        ctors: Vec<RExplicitCtorDecl>,
    },
    /// A `def T = A` surface definition (alias/refinement); was `type`.
    TypeAlias { ty: RType },
    /// `foreign f : T = "symbol" "library" [pure] [E1, …]` (`38 §2.1`).
    Foreign {
        symbol: String,
        library: String,
        is_pure: bool,
        visits: Vec<String>,
    },
    /// `temporal name { φ }` — a delegated temporal obligation (`72 §4`).
    /// The `TemporalExpr` is carried through: its atoms are event-predicate
    /// names over `Σ` (not term variables), so it needs no de Bruijn
    /// resolution. `source` is the verbatim formula text (human-visible).
    /// Elaboration expands the derived operators to the §3 core.
    Temporal {
        formula: crate::temporal::TemporalExpr,
        source: String,
    },
    /// `record Point { x : Int, y : Int }`.
    RecordDecl { fields: Vec<RRecordField> },
    /// `class C A { field : Type ; … }` (`33 §5`).
    ClassDecl {
        param: Option<String>,
        /// Optional resolved kind for the class parameter. Absent means `Type0`.
        param_kind: Option<RType>,
        /// Resolved field types (param and earlier fields in scope if present).
        fields: Vec<RClassField>,
    },
    /// `instance C HeadType [where …] { field = expr ; … }` (`39 §6`).
    InstanceDecl {
        /// Selected imported class identity; local classes defer to admission.
        class_id: Option<ken_kernel::GlobalId>,
        /// Free lowercase variables generalized from the instance head, in
        /// binder order. Elaboration derives their sorts from their positions.
        head_params: Vec<String>,
        head_type: RType,
        /// Resolved constraint list, in source order.
        constraints: Vec<RInstanceConstraint>,
        /// Resolved field implementations: (name, expr).
        fields: Vec<(String, RExpr)>,
    },
    /// `derive ClassName for DataName` (`33 §5.6`, `39 §6.6`).
    DeriveDecl {
        class_id: Option<ken_kernel::GlobalId>,
        data_name: String,
        data_id: Option<ken_kernel::GlobalId>,
    },
}

#[derive(Clone, Debug)]
pub(crate) struct RPropIntro {
    pub name: String,
    pub ty: RType,
    pub span: Span,
}

/// One operator in a resolved-but-still-flat infix spine. User names are
/// canonicalized by `modules.rs` before the pre-body reassociation pass.
#[derive(Clone, Debug)]
pub(crate) enum RInfixOperator {
    Builtin(BinOp, Span),
    User(String, Span),
    /// Imported operator whose checked provider has already been selected.
    CheckedUser(String, GlobalId, Span),
}

impl RInfixOperator {
    pub fn span(&self) -> &Span {
        match self {
            Self::Builtin(_, span) | Self::User(_, span) | Self::CheckedUser(_, _, span) => span,
        }
    }
}

/// A resolved expression — names replaced by de Bruijn indices.
#[derive(Clone, Debug)]
pub(crate) enum RExpr {
    RVar(usize, String, Span),
    /// An as-pattern alias. The slot is its resolver-order position within
    /// the arm pattern; matrix-leaf elaboration supplies the corresponding
    /// landed per-position occurrence.
    RPatternAlias(usize, String, Span),
    RCon(String, Span),
    /// Checked identity selected by a module import; unlike RCon this must
    /// never be re-looked-up through the mutable process-global name table.
    RCheckedGlobal { name: String, id: GlobalId, span: Span },
    RUniv(Option<u32>, Span),
    RApp(Box<RExpr>, Box<RExpr>, Span),
    RLam(String, Box<RExpr>, Span),
    RLet(String, Option<RType>, Box<RExpr>, Box<RExpr>, Span),
    RAsc(Box<RExpr>, Box<RType>, Span),
    /// `old e` resolved in a `space`-op `ensures` (`21 §6.4`).
    ROld(Box<RExpr>, Span),
    /// A resolved cell read, indexed in declaration order (`36 §4.1`).
    RCell(usize, String, Span),
    /// A resolved cell write (`36 §4.1`).
    RBecomes(usize, String, Box<RExpr>, Span),
    /// Numeric literal (`35 §4.1`).
    RNumLit(NumLit, Span),
    /// String literal (`37 §2.1`, VAL1-surface). Also the raw triple-quoted
    /// form (`31 §3`).
    RStr(String, Span),
    /// Character literal (`31 §3`) -- one decoded Unicode scalar.
    RCharLit(char, Span),
    /// Byte-string literal (`31 §3`) -- decoded bytes.
    RByteStr(Vec<u8>, Span),
    /// Infix binary op (`35 §3`); emitted only after reassociation.
    RBinOp(BinOp, Box<RExpr>, Box<RExpr>, Span),
    /// A STANDARD-OPERATOR occurrence in operator position (`39 §6.9`),
    /// carrying the defining identity. Emitted only by
    /// `reduce_resolved_operator`, which is reachable only from an
    /// [`Self::RInfixSpine`] -- so this node IS the statement that the
    /// occurrence was written in operator position.
    ///
    /// **This exists so AC-2(c) is a property of the TYPE, not of a value.**
    /// `§6.9` requires that an explicit application is never rewritten:
    /// `ord_leq_at Nat d` stays partial. Under a marker on
    /// [`Self::RApp`] that claim would be discharged by every construction
    /// site choosing correctly, forever; here an explicit application is
    /// simply a different constructor and the claim is not something a
    /// producer can get wrong.
    ///
    /// **It removes an asymmetry rather than adding a mechanism** (Architect,
    /// `evt_2y0a3j5yjznn2`): the sibling arm of the same `match` already
    /// keeps its own node for a BUILTIN infix operator, as
    /// [`Self::RBinOp`]. The user arm was the only one that erased into an
    /// application, and that erasure is the whole reason the role was
    /// undecidable later.
    RStandardOp {
        /// The DEFINING identity, not the role and not the glyph.
        ///
        /// **`39 §6.9` binds completion to the defining `GlobalId` "never to
        /// the occurrence's glyph text", and this field is that sentence.**
        /// The adapter recovers the role by reverse lookup in the certified
        /// map, which is identity-keyed, so an alias -- `export (ord_leq_at as
        /// ≤, ord_leq_at as lte)` -- completes through `lte` exactly as it
        /// does through `≤`. Carrying the glyph instead would have been the
        /// glyph-text binding `§6.9` forbids, relocated one pass later.
        ///
        /// **It is also why nothing here crosses this crate's public
        /// surface.** `GlobalId` is `ken-kernel`'s and already public;
        /// `StandardOperatorRole` is crate-internal BY CONTRACT for the
        /// membership track, and `#![deny(private_interfaces)]` in `lib.rs`
        /// is what holds that. A role-typed field here would have defeated
        /// that guard, and the fix is to carry less, not to widen the role.
        op: GlobalId,
        lhs: Box<RExpr>,
        rhs: Box<RExpr>,
        span: Span,
    },
    /// A flat operator run preserved through module name resolution. The
    /// post-predeclaration pass consumes it before type-directed elaboration.
    RInfixSpine {
        operands: Vec<RExpr>,
        operators: Vec<RInfixOperator>,
        span: Span,
    },
    /// `match scrut { P₁ => body₁ ; … }` — pattern match (`34 §3`).
    RMatch {
        scrut: Box<RExpr>,
        /// Optional equation binder from `match e eqn: h { ... }`.
        equation: Option<String>,
        arms: Vec<RMatchArm>,
        span: Span,
    },
    RIf {
        condition: Box<RExpr>,
        then_branch: Box<RExpr>,
        else_branch: Box<RExpr>,
        span: Span,
    },
    RPair(Vec<RExpr>, Span),
    RRecord {
        base: Option<Box<RExpr>>,
        fields: Vec<(String, RExpr, Span)>,
        span: Span,
    },
    /// `e.field` — Σ-record field projection (`33 §5.2` η).
    RProj(Box<RExpr>, String, Span),
    RPosProj(Box<RExpr>, u8, Span),
    /// `(x : A) -> B` — dependent function type, expr position (VAL2 #4).
    /// Domain resolved as a `type` (mirrors type-position `Pi`); codomain
    /// resolved as an expr with `x` bound.
    RPi(String, Box<RType>, Box<RExpr>, Span),
    /// `(x : A) × B` — dependent pair type in expression position.
    /// The domain and bound codomain use the same resolution discipline as RPi.
    RSigma(String, Box<RType>, Box<RExpr>, Span),
    /// `A -> B` — non-dependent function type, expr position (VAL2 #4).
    /// Both sides resolved as exprs; right-associative.
    RArrow(Box<RExpr>, Box<RExpr>, Span),
    /// `subject::proof` / `(proof proof for subject)`.
    RAttachedProofRef {
        subject: String,
        proof_name: String,
        span: Span,
    },
    /// A resolved nested-result selector. The index identifies one surface
    /// binding; elaboration consults that binding's branch-local association.
    RRecursiveResult {
        selector: crate::ast::RecursiveResultSelector,
        index: usize,
        name: String,
        binding_span: Span,
        span: Span,
    },
    /// `‖A‖` / `||A||` — propositional-truncation formation (`16 §6`,
    /// LANG-TRUNCATION-SURFACE-SYNTAX D1). Scope-resolved sibling of
    /// `Expr::ETrunc`.
    RTrunc(Box<RExpr>, Span),
    /// The hidden binder a sequenced match scrutinee is bound to (`36 §2.4`),
    /// at its stable bottom-relative context position. Only the elaborator
    /// builds it, as the scrutinee of the match it binds before. No surface
    /// name reaches the binder, so the match's arms resolve as written. It
    /// carries the binder's let latent, which a surface binder's scope reads.
    RSlotLocal {
        position: usize,
        latent: crate::effects::RowType,
        span: Span,
    },
}

impl RExpr {
    pub fn span(&self) -> &Span {
        match self {
            RExpr::RVar(_, _, s)
            | RExpr::RPatternAlias(_, _, s)
            | RExpr::RCon(_, s)
            | RExpr::RUniv(_, s)
            | RExpr::RApp(_, _, s)
            | RExpr::RLam(_, _, s)
            | RExpr::RLet(_, _, _, _, s)
            | RExpr::RAsc(_, _, s)
            | RExpr::ROld(_, s)
            | RExpr::RCell(_, _, s)
            | RExpr::RBecomes(_, _, _, s)
            | RExpr::RNumLit(_, s)
            | RExpr::RStr(_, s)
            | RExpr::RCharLit(_, s)
            | RExpr::RByteStr(_, s)
            | RExpr::RPair(_, s)
            | RExpr::RRecord { span: s, .. }
            | RExpr::RProj(_, _, s)
            | RExpr::RPosProj(_, _, s)
            | RExpr::RPi(_, _, _, s)
            | RExpr::RSigma(_, _, _, s)
            | RExpr::RArrow(_, _, s)
            | RExpr::RAttachedProofRef { span: s, .. }
            | RExpr::RRecursiveResult { span: s, .. }
            | RExpr::RTrunc(_, s)
            | RExpr::RBinOp(_, _, _, s)
            | RExpr::RStandardOp { span: s, .. }
            | RExpr::RInfixSpine { span: s, .. } => s,
            RExpr::RMatch { span, .. }
            | RExpr::RIf { span, .. }
            | RExpr::RCheckedGlobal { span, .. }
            | RExpr::RSlotLocal { span, .. } => span,
        }
    }
}

/// A resolved type expression.
#[derive(Clone, Debug)]
pub(crate) enum RType {
    RPi(String, Box<RType>, Box<RType>, Span),
    RSigma(String, Box<RType>, Box<RType>, Span),
    RArr(Box<RType>, Box<RType>, Span),
    /// `A ->[ρ] B` — latent-effect arrow, erased to the same kernel Π as
    /// `RArr` after class-field purity has inspected the row.
    REffectArr(Box<RType>, EffectRowSyntax, Box<RType>, Span),
    RUniv(Option<u32>, Span),
    RCon(String, Span),
    /// Checked provider identity captured at import resolution, not a name
    /// to recover later from the mutable globals table.
    RCheckedGlobal { name: String, id: GlobalId, span: Span },
    RVarTy(usize, String, Span),
    /// A record-pattern binding used in a type annotation in its arm body.
    RPatternAliasTy(usize, String, Span),
    /// `{ x : A | φ }` — carrier `A` + tracked predicate `φ` (`21 §6.1`).
    RRefine(String, Box<RType>, Box<RExpr>, Span),
    /// `T a b` — type-level application (`34 §1`).
    RApp(Box<RType>, Box<RType>, Span),
    /// `‖A‖` — propositional-truncation formation in annotation position
    /// (`16 §6`). Resolved from `Type::TTrunc`; elaborates to `Term::Trunc`. The
    /// expression-position sibling is `RExpr::RTrunc`.
    RTrunc(Box<RType>, Span),
    /// `d.Query` — named-field projection in type position (`33 §6.3`).
    /// Resolved from `Type::TProj`; elaborates to `Term::Proj1` over a
    /// `Term::Proj2` chain.
    ///
    /// **It carries the FIELD NAME, not an index, and that is deliberate.**
    /// The name-to-index map is the class's field list, which is a
    /// `classes::ClassEnv` fact and is NOT available at resolution — so this
    /// mirrors the expression-position sibling `RExpr::RProj` exactly, and
    /// `elab.rs`'s `infer_proj` performs the single shared lookup. Resolving
    /// the index here would duplicate that map in a second place that could
    /// then disagree with it.
    RProj(Box<RExpr>, String, Span),
}

impl RType {
    pub fn span(&self) -> &Span {
        match self {
            RType::RPi(_, _, _, s)
            | RType::RSigma(_, _, _, s)
            | RType::RArr(_, _, s)
            | RType::REffectArr(_, _, _, s)
            | RType::RUniv(_, s)
            | RType::RCon(_, s)
            | RType::RVarTy(_, _, s)
            | RType::RPatternAliasTy(_, _, s)
            | RType::RRefine(_, _, _, s)
            | RType::RApp(_, _, s)
            | RType::RTrunc(_, s)
            | RType::RProj(_, _, s) => s,
            RType::RCheckedGlobal { span, .. } => span,
        }
    }
}

// ----- dropping a resolved tree -----
//
// As for the surface tree in `ast.rs`: a derived drop recurses once per level,
// so each type below moves its children onto one worklist instead.

/// A subtree taken from its parent.
enum Detached {
    Expr(RExpr),
    Type(RType),
    Pattern(RPattern),
}

/// Drop everything below a root, one node at a time, from a worklist.
fn drop_descendants(detach_root: impl FnOnce(&mut Vec<Detached>)) {
    let mut pending = Vec::new();
    detach_root(&mut pending);
    while let Some(mut node) = pending.pop() {
        match &mut node {
            Detached::Expr(expr) => expr.detach_children(&mut pending),
            Detached::Type(ty) => ty.detach_children(&mut pending),
            Detached::Pattern(pattern) => pattern.detach_children(&mut pending),
        }
    }
}

/// Take a boxed child out. A childless child stays where it is: its own drop
/// has nothing to do.
fn detach_expr(child: &mut RExpr, pending: &mut Vec<Detached>) {
    if !child.is_childless() {
        pending.push(Detached::Expr(child.take()));
    }
}

fn detach_type(child: &mut RType, pending: &mut Vec<Detached>) {
    if !child.is_childless() {
        pending.push(Detached::Type(child.take()));
    }
}

// A type with a drop of its own cannot have a field moved out of it. A walk
// that consumes a tree therefore takes each child out with `take`, rewrites
// it, and puts the result back, or builds a new node from what it took.

impl RExpr {
    /// Move this node out, leaving a childless placeholder that allocates
    /// nothing.
    pub(crate) fn take(&mut self) -> RExpr {
        std::mem::replace(self, RExpr::RUniv(None, Span::zero()))
    }
}

impl RType {
    /// See [`RExpr::take`].
    pub(crate) fn take(&mut self) -> RType {
        std::mem::replace(self, RType::RUniv(None, Span::zero()))
    }
}

impl RPattern {
    /// See [`RExpr::take`].
    pub(crate) fn take(&mut self) -> RPattern {
        std::mem::replace(
            self,
            RPattern {
                kind: RPatKind::Wild,
                span: Span::zero(),
            },
        )
    }
}

impl RExpr {
    fn is_childless(&self) -> bool {
        matches!(
            self,
            RExpr::RVar(..)
                | RExpr::RPatternAlias(..)
                | RExpr::RCon(..)
                | RExpr::RCheckedGlobal { .. }
                | RExpr::RUniv(..)
                | RExpr::RCell(..)
                | RExpr::RNumLit(..)
                | RExpr::RStr(..)
                | RExpr::RCharLit(..)
                | RExpr::RByteStr(..)
                | RExpr::RAttachedProofRef { .. }
                | RExpr::RRecursiveResult { .. }
                | RExpr::RSlotLocal { .. }
        )
    }

    /// Exhaustive, with no `_` arm: a variant that gains a child must say here
    /// how it gives the child up.
    fn detach_children(&mut self, pending: &mut Vec<Detached>) {
        match self {
            RExpr::RVar(..)
            | RExpr::RPatternAlias(..)
            | RExpr::RCon(..)
            | RExpr::RCheckedGlobal { .. }
            | RExpr::RUniv(..)
            | RExpr::RCell(..)
            | RExpr::RNumLit(..)
            | RExpr::RStr(..)
            | RExpr::RCharLit(..)
            | RExpr::RByteStr(..)
            | RExpr::RAttachedProofRef { .. }
            | RExpr::RRecursiveResult { .. }
            | RExpr::RSlotLocal { .. } => {}
            RExpr::RLam(_, inner, _)
            | RExpr::ROld(inner, _)
            | RExpr::RBecomes(_, _, inner, _)
            | RExpr::RProj(inner, _, _)
            | RExpr::RPosProj(inner, _, _)
            | RExpr::RTrunc(inner, _) => detach_expr(inner, pending),
            RExpr::RApp(first, second, _)
            | RExpr::RBinOp(_, first, second, _)
            | RExpr::RArrow(first, second, _)
            | RExpr::RStandardOp {
                op: _,
                lhs: first,
                rhs: second,
                span: _,
            } => {
                detach_expr(first, pending);
                detach_expr(second, pending);
            }
            RExpr::RAsc(expr, ty, _)
            | RExpr::RPi(_, ty, expr, _)
            | RExpr::RSigma(_, ty, expr, _) => {
                detach_expr(expr, pending);
                detach_type(ty, pending);
            }
            RExpr::RLet(_, annotation, value, body, _) => {
                if let Some(annotation) = annotation {
                    detach_type(annotation, pending);
                }
                detach_expr(value, pending);
                detach_expr(body, pending);
            }
            RExpr::RIf {
                condition,
                then_branch,
                else_branch,
                span: _,
            } => {
                detach_expr(condition, pending);
                detach_expr(then_branch, pending);
                detach_expr(else_branch, pending);
            }
            RExpr::RPair(children, _)
            | RExpr::RInfixSpine {
                operands: children,
                operators: _,
                span: _,
            } => pending.extend(children.drain(..).map(Detached::Expr)),
            RExpr::RRecord {
                base,
                fields,
                span: _,
            } => {
                if let Some(base) = base {
                    detach_expr(base, pending);
                }
                pending.extend(fields.drain(..).map(|(_, value, _)| Detached::Expr(value)));
            }
            RExpr::RMatch {
                scrut,
                equation: _,
                arms,
                span: _,
            } => {
                detach_expr(scrut, pending);
                for arm in arms.drain(..) {
                    pending.push(Detached::Pattern(arm.pat));
                    pending.extend(arm.guard.map(Detached::Expr));
                    pending.push(Detached::Expr(arm.body));
                }
            }
        }
    }
}

impl RType {
    fn is_childless(&self) -> bool {
        matches!(
            self,
            RType::RUniv(..)
                | RType::RCon(..)
                | RType::RCheckedGlobal { .. }
                | RType::RVarTy(..)
                | RType::RPatternAliasTy(..)
        )
    }

    /// Exhaustive for the reason given at [`RExpr::detach_children`].
    fn detach_children(&mut self, pending: &mut Vec<Detached>) {
        match self {
            RType::RUniv(..)
            | RType::RCon(..)
            | RType::RCheckedGlobal { .. }
            | RType::RVarTy(..)
            | RType::RPatternAliasTy(..) => {}
            RType::RTrunc(inner, _) => detach_type(inner, pending),
            RType::RPi(_, first, second, _)
            | RType::RSigma(_, first, second, _)
            | RType::RArr(first, second, _)
            | RType::REffectArr(first, _, second, _)
            | RType::RApp(first, second, _) => {
                detach_type(first, pending);
                detach_type(second, pending);
            }
            RType::RRefine(_, carrier, predicate, _) => {
                detach_type(carrier, pending);
                detach_expr(predicate, pending);
            }
            RType::RProj(base, _, _) => detach_expr(base, pending),
        }
    }
}

impl RPattern {
    /// Exhaustive for the reason given at [`RExpr::detach_children`].
    fn detach_children(&mut self, pending: &mut Vec<Detached>) {
        match &mut self.kind {
            RPatKind::Wild | RPatKind::Var(..) | RPatKind::Literal(..) => {}
            RPatKind::As(inner, _, _) => pending.push(Detached::Pattern(inner.take())),
            RPatKind::Ctor(_, children)
            | RPatKind::CheckedCtor(_, _, children)
            | RPatKind::Tuple(children)
            | RPatKind::Or(children) => {
                pending.extend(children.drain(..).map(Detached::Pattern));
            }
            RPatKind::Record(fields) => {
                pending.extend(fields.drain(..).map(|field| Detached::Pattern(field.pattern)));
            }
        }
    }
}

impl Drop for RExpr {
    fn drop(&mut self) {
        drop_descendants(|pending| self.detach_children(pending));
    }
}

impl Drop for RType {
    fn drop(&mut self) {
        drop_descendants(|pending| self.detach_children(pending));
    }
}

impl Drop for RPattern {
    fn drop(&mut self) {
        drop_descendants(|pending| self.detach_children(pending));
    }
}

// ----- scope -----

#[derive(Clone)]
struct Scope {
    /// The optional slot marks an as-pattern alias. Such an alias participates
    /// in lexical lookup but is not a new kernel binder, so ordinary de Bruijn
    /// indices count only entries whose slot is `None`.
    bindings: Vec<(Vec<String>, Span, Option<usize>)>,
    /// Dictionary names on a def path resolve as elaborator-local constants,
    /// rather than core binders. This keeps existing definition telescopes
    /// unchanged while letting the shared constraints scope over contracts and
    /// bodies.
    local_dictionaries: std::collections::HashSet<String>,
    space_cells: std::collections::HashMap<String, usize>,
    /// Shared by cloned branch scopes so discovering a spine anywhere in one
    /// declaration remains an O(1) resolution-side fact.
    contains_infix_spine: Rc<Cell<bool>>,
    builtin_binders: Option<Rc<HashSet<String>>>,
}

impl Scope {
    fn new() -> Self {
        Self {
            bindings: Vec::new(),
            local_dictionaries: std::collections::HashSet::new(),
            space_cells: std::collections::HashMap::new(),
            contains_infix_spine: Rc::new(Cell::new(false)),
            builtin_binders: None,
        }
    }

    fn with_builtins(builtin_binders: Option<Rc<HashSet<String>>>) -> Self {
        let mut scope = Self::new();
        scope.builtin_binders = builtin_binders;
        scope
    }

    fn saw_infix_spine(&self) {
        self.contains_infix_spine.set(true);
    }

    fn has_infix_spine(&self) -> bool {
        self.contains_infix_spine.get()
    }

    fn bind_source(&mut self, name: &str, span: Span) -> Result<(), ElabError> {
        self.check_builtin(name, &span)?;
        self.bindings.push((vec![name.to_string()], span, None));
        Ok(())
    }

    fn check_builtin(&self, name: &str, span: &Span) -> Result<(), ElabError> {
        if self
            .builtin_binders
            .as_ref()
            .is_some_and(|b| b.contains(name))
        {
            return Err(ElabError::BuiltinNameBinding {
                name: name.to_string(),
                span: span.clone(),
            });
        }
        Ok(())
    }

    fn push_synthesized(&mut self, name: &'static str) {
        self.bindings
            .push((vec![name.to_string()], Span::zero(), None));
    }

    fn push_anonymous(&mut self, span: Span) {
        self.bindings.push((Vec::new(), span, None));
    }

    fn bind_pattern_alias(&mut self, name: &str, span: Span, slot: usize) -> Result<(), ElabError> {
        self.check_builtin(name, &span)?;
        self.bindings
            .push((vec![name.to_string()], span, Some(slot)));
        Ok(())
    }

    fn bind_alias(&mut self, alias: &str, name: &str, span: Span) -> Result<(), ElabError> {
        self.check_builtin(alias, &span)?;
        if let Some((names, _, _)) = self
            .bindings
            .iter_mut()
            .rev()
            .find(|(names, _, _)| names.iter().any(|n| n == name))
        {
            names.push(alias.to_string());
        }
        Ok(())
    }

    fn pop(&mut self) {
        self.bindings.pop();
    }

    fn pattern_alias(&self, name: &str) -> Option<usize> {
        self.bindings.iter().rev().find_map(|(names, _, slot)| {
            (names.iter().any(|candidate| candidate == name)).then_some(*slot)
        })?
    }

    fn index_of(&self, name: &str) -> Option<usize> {
        let mut index = 0;
        for (names, _, alias_slot) in self.bindings.iter().rev() {
            if names.iter().any(|candidate| candidate == name) {
                return alias_slot.is_none().then_some(index);
            }
            if alias_slot.is_none() {
                index += 1;
            }
        }
        None
    }

    fn resolve_binding(&self, name: &str) -> Option<(usize, Span)> {
        let mut index = 0;
        for (names, span, alias_slot) in self.bindings.iter().rev() {
            if names.iter().any(|candidate| candidate == name) {
                return alias_slot.is_none().then(|| (index, span.clone()));
            }
            if alias_slot.is_none() {
                index += 1;
            }
        }
        None
    }

    fn depth(&self) -> usize {
        self.bindings.len()
    }

    fn install_space_cells(&mut self, cells: &[SpaceCell]) -> Result<(), ElabError> {
        for (index, cell) in cells.iter().enumerate() {
            self.check_builtin(&cell.name, &cell.span)?;
            if self.space_cells.insert(cell.name.clone(), index).is_some() {
                return Err(ElabError::DuplicateDefinition {
                    name: cell.name.clone(),
                    span: cell.span.clone(),
                });
            }
        }
        Ok(())
    }

    fn bind_local_dictionary_checked(&mut self, name: &str, span: Span) -> Result<(), ElabError> {
        self.check_builtin(name, &span)?;
        self.local_dictionaries.insert(name.to_string());
        Ok(())
    }

    fn is_local_dictionary(&self, name: &str) -> bool {
        self.local_dictionaries.contains(name)
    }
}

pub(crate) fn is_instance_head_param(name: &str) -> bool {
    name.chars()
        .next()
        .map(|c| c == '_' || c.is_ascii_lowercase())
        .unwrap_or(false)
}

fn auto_instance_constraint_binder(ty: &Type) -> Option<String> {
    match ty {
        Type::TVar(name, _) if is_instance_head_param(name) => Some(format!("d{name}")),
        _ => None,
    }
}

/// Resolve and name a shared constraint list. Instance fields need real core
/// binders; def-path dictionaries remain elaborator-local resolved terms. The
/// naming and collision policy is intentionally one implementation for both.
fn resolve_instance_constraints(
    scope: &mut Scope,
    constraints: &[InstanceConstraint],
    bind_as_core_variables: bool,
    allow_legacy_sole_bare_d: bool,
    introducing_span: &Span,
) -> Result<Vec<RInstanceConstraint>, ElabError> {
    let mut resolved = Vec::with_capacity(constraints.len());
    let mut binder_names = std::collections::HashSet::new();
    for constraint in constraints {
        let rty = resolve_type(scope, &constraint.head_type)?;
        let binder = match &constraint.binder {
            Some(name) => name.clone(),
            None => auto_instance_constraint_binder(&constraint.head_type)
                .or_else(|| {
                    (allow_legacy_sole_bare_d && constraints.len() == 1).then(|| "d".to_string())
                })
                .ok_or_else(|| ElabError::ParseError {
                    msg: "an instance constraint whose argument is not a single type variable requires an explicit named binder".to_string(),
                    span: constraint.head_type.span().clone(),
                })?,
        };
        if !binder_names.insert(binder.clone()) {
            return Err(ElabError::ParseError {
                msg: format!("duplicate or ambiguous instance dictionary binder '{binder}'"),
                span: constraint.head_type.span().clone(),
            });
        }
        resolved.push(RInstanceConstraint {
            class_name: constraint.class_name.clone(),
            class_id: None,
            head_type: rty,
            binder,
        });
    }

    for (constraint, surface) in resolved.iter().zip(constraints) {
        if bind_as_core_variables {
            if surface.binder.is_some() {
                scope.bind_source(&constraint.binder, introducing_span.clone())?;
            } else {
                scope.bind_source(&constraint.binder, introducing_span.clone())?;
            }
        } else if surface.binder.is_some() {
            scope.bind_local_dictionary_checked(&constraint.binder, introducing_span.clone())?;
        } else {
            scope.bind_local_dictionary_checked(&constraint.binder, introducing_span.clone())?;
        }
    }
    if resolved.len() == 1 && resolved[0].binder != "d" {
        if bind_as_core_variables {
            scope.bind_alias("d", &resolved[0].binder, introducing_span.clone())?;
        } else {
            scope.bind_local_dictionary_checked("d", introducing_span.clone())?;
        }
    }
    Ok(resolved)
}

fn collect_instance_head_params(ty: &Type, out: &mut Vec<String>) {
    match ty {
        Type::TVar(name, _) if is_instance_head_param(name) => {
            if !out.iter().any(|p| p == name) {
                out.push(name.clone());
            }
        }
        Type::TPi(_, a, b, _)
        | Type::TSigma(_, a, b, _)
        | Type::TArr(a, b, _)
        | Type::TEffectArr(a, _, b, _)
        | Type::TApp(a, b, _) => {
            collect_instance_head_params(a, out);
            collect_instance_head_params(b, out);
        }
        Type::TRefine(_, carrier, _, _) => collect_instance_head_params(carrier, out),
        Type::TTrunc(inner, _) => collect_instance_head_params(inner, out),
        // A projection contributes no instance-head parameter: its base is a
        // value binder, not a type variable the head abstracts over.
        Type::TProj(_, _, _) => {}
        Type::TUniv(_, _) | Type::TCon(_, _) | Type::TVar(_, _) => {}
    }
}

// ----- resolution context -----

/// Tracks what special names are in scope and what context we're resolving in.
#[derive(Clone, Copy, PartialEq, Eq)]
enum PropCtx {
    /// In a `requires` clause — `result` and `old` are out of scope.
    Requires,
    /// In an `ensures` clause of a pure `view` — `result` is in scope, `old` is not.
    PureViewEnsures,
    /// In an `ensures` clause of a `space view` — `result` and `old` are in scope.
    SpaceOpEnsures,
    /// Not in a spec clause.
    None,
}

fn unsupported_constructor_type_expr(expr: &Expr) -> ElabError {
    ElabError::ParseError {
        msg: "constructor signatures support type-forming expressions here; strings, matches, projections, lets, lambdas, and unsupported infix expressions are staged out".into(),
        span: expr.span().clone(),
    }
}

fn expr_as_type(expr: &Expr) -> Result<Type, ElabError> {
    match expr {
        Expr::EVar(name, span) | Expr::ECon(name, span) => {
            Ok(Type::TVar(name.clone(), span.clone()))
        }
        Expr::EUniv(level, span) => Ok(Type::TUniv(*level, span.clone())),
        Expr::EApp(f, a, span) => Ok(Type::TApp(
            Box::new(expr_as_type(f)?),
            Box::new(expr_as_type(a)?),
            span.clone(),
        )),
        Expr::EPi(name, domain, codomain, span) => Ok(Type::TPi(
            name.clone(),
            domain.clone(),
            Box::new(expr_as_type(codomain)?),
            span.clone(),
        )),
        Expr::ESigma(name, domain, codomain, span) => Ok(Type::TSigma(
            name.clone(),
            domain.clone(),
            Box::new(expr_as_type(codomain)?),
            span.clone(),
        )),
        Expr::EArrow(domain, codomain, span) => Ok(Type::TArr(
            Box::new(expr_as_type(domain)?),
            Box::new(expr_as_type(codomain)?),
            span.clone(),
        )),
        Expr::ENumLit(NumLit::Int(n), span) if n == &BigInt::from(0u8) => {
            Ok(Type::TVar("Zero".to_string(), span.clone()))
        }
        Expr::EBinOp(BinOp::Add, lhs, rhs, span) => {
            if matches!(rhs.as_ref(), Expr::ENumLit(NumLit::Int(n), _) if n == &BigInt::from(1u8)) {
                Ok(Type::TApp(
                    Box::new(Type::TVar("Suc".to_string(), span.clone())),
                    Box::new(expr_as_type(lhs)?),
                    span.clone(),
                ))
            } else {
                Err(unsupported_constructor_type_expr(expr))
            }
        }
        Expr::ELam(..)
        | Expr::ELet(..)
        | Expr::EAsc(..)
        | Expr::EOld(..)
        | Expr::EBecomes(..)
        | Expr::ENumLit(..)
        | Expr::EStr(..)
        | Expr::ECharLit(..)
        | Expr::EByteStr(..)
        | Expr::EBinOp(..)
        | Expr::EMatch { .. }
        | Expr::EIf { .. }
        | Expr::EPair(..)
        | Expr::ERecord { .. }
        | Expr::EProj(..)
        | Expr::EPosProj(..)
        | Expr::EAttachedProofRef { .. }
        | Expr::ERecursiveResult { .. }
        | Expr::ETrunc(..)
        | Expr::EInfixSpine { .. } => Err(unsupported_constructor_type_expr(expr)),
    }
}

fn require_single_binder(names: &[String], span: &Span, what: &str) -> Result<(), ElabError> {
    if names.len() == 1 {
        Ok(())
    } else {
        Err(ElabError::ParseError {
            msg: format!(
                "{} binder groups are staged out; write one binder at a time",
                what
            ),
            span: span.clone(),
        })
    }
}

fn resolve_explicit_family_indices(
    scope: &mut Scope,
    family: &Type,
) -> Result<(Vec<RTelescopeEntry>, Option<u32>), ElabError> {
    match family {
        Type::TUniv(level, _) => Ok((vec![], *level)),
        Type::TArr(domain, codomain, span) | Type::TEffectArr(domain, _, codomain, span) => {
            let domain_r = resolve_type(scope, domain)?;
            let name = format!("_index{}", scope.depth());
            scope.bind_source(&name, span.clone())?;
            let (mut rest, level) = resolve_explicit_family_indices(scope, codomain)?;
            scope.pop();
            let entry = RTelescopeEntry {
                name: None,
                ty: domain_r,
                span: span.clone(),
            };
            rest.insert(0, entry);
            Ok((rest, level))
        }
        Type::TPi(name, domain, codomain, span) => {
            let domain_r = resolve_type(scope, domain)?;
            scope.bind_source(name, span.clone())?;
            let (mut rest, level) = resolve_explicit_family_indices(scope, codomain)?;
            scope.pop();
            let entry = RTelescopeEntry {
                name: Some(name.clone()),
                ty: domain_r,
                span: span.clone(),
            };
            rest.insert(0, entry);
            Ok((rest, level))
        }
        _ => Err(ElabError::ParseError {
            msg: "explicit data family head must be an index telescope ending in Type".into(),
            span: family.span().clone(),
        }),
    }
}

fn resolve_explicit_ctor(
    params_scope: &Scope,
    ctor: &ExplicitDataCtor,
) -> Result<RExplicitCtorDecl, ElabError> {
    let mut scope = params_scope.clone();
    match ctor {
        ExplicitDataCtor::Simple(c) => {
            let mut args = Vec::new();
            for (idx, ty) in c.args.iter().enumerate() {
                let rty = resolve_type(&mut scope, ty)?;
                args.push(RTelescopeEntry {
                    name: c
                        .field_labels
                        .as_ref()
                        .and_then(|labels| labels.get(idx).cloned()),
                    ty: rty,
                    span: ty.span().clone(),
                });
                let name = format!("_arg{}", scope.depth());
                scope.bind_source(&name, c.span.clone())?;
            }
            Ok(RExplicitCtorDecl {
                name: c.name.clone(),
                args,
                result: None,
                span: c.span.clone(),
            })
        }
        ExplicitDataCtor::Signature {
            name,
            signature,
            span,
        } => {
            let mut args = Vec::new();
            for arg in &signature.args {
                match arg {
                    ConstructorSignatureArg::Explicit(binder)
                    | ConstructorSignatureArg::Implicit(binder) => {
                        require_single_binder(
                            &binder.names,
                            &binder.span,
                            "explicit data constructor",
                        )?;
                        let rty = resolve_type(&mut scope, &binder.ty)?;
                        let name = binder.names[0].clone();
                        scope.bind_source(&name, binder.span.clone())?;
                        args.push(RTelescopeEntry {
                            name: Some(name),
                            ty: rty,
                            span: binder.span.clone(),
                        });
                    }
                    ConstructorSignatureArg::Anonymous(expr) => {
                        let ty = expr_as_type(expr)?;
                        let rty = resolve_type(&mut scope, &ty)?;
                        args.push(RTelescopeEntry {
                            name: None,
                            ty: rty,
                            span: expr.span().clone(),
                        });
                        let name = format!("_arg{}", scope.depth());
                        scope.bind_source(&name, expr.span().clone())?;
                    }
                }
            }
            let result_ty = expr_as_type(&signature.result)?;
            let result = resolve_type(&mut scope, &result_ty)?;
            Ok(RExplicitCtorDecl {
                name: name.clone(),
                args,
                result: Some(result),
                span: span.clone(),
            })
        }
    }
}

// ----- reserved surface sugar (FR-2, `docs/program/wp/
// ds-1-findings-remediation.md`) -----

/// `elab.rs`'s checked/infer-mode surface sugar identifiers, named here so
/// both `elab.rs`'s interception arms and this module's declaration guard
/// below read the SAME constants and can't drift apart. They do NOT all
/// intercept the same way — this is exactly the distinction the Architect's
/// original FR-2 pin missed and then corrected (`docs/program/wp/
/// ds-1-findings-remediation.md` FR-2):
///
/// - `Refl`/`Axiom` — a bare `RCon`, TOTAL intercept at any arity (zero
///   arguments needed): a declared global of either name is wholly
///   unreachable, full stop.
/// - `absurd`/`trunc_intro` — `RApp(RCon(name), arg)`, arity-**1** only.
/// - `J`/`Eq`/`elim_trunc` — `peel_named_app(_, name, 3)`, arity-**3** only,
///   BY DESIGN so a lower-arity type-former/class of the same name coexists
///   (the landed `class Eq a` — spec-grounded, `51-lawful-classes.md §2.1` —
///   is arity-1 and never collides with the arity-3 kernel-equality sugar
///   `Eq A a b`; the elaborator's own arity gate already disambiguates the
///   two).
pub(crate) const SUGAR_REFL: &str = "Refl";
pub(crate) const SUGAR_AXIOM: &str = "Axiom";
pub(crate) const SUGAR_ABSURD: &str = "absurd";
pub(crate) const SUGAR_J: &str = "J";
pub(crate) const SUGAR_EQ: &str = "Eq";
/// `trunc_intro a` — `16 §6` truncation introduction
/// (LANG-TRUNCATION-SURFACE-SYNTAX D2). Same shape as `absurd`:
/// `RApp(RCon("trunc_intro"), arg)`, arity-**1** only, checked-mode. The
/// kernel's own `Debug` spelling `|a|` is unavailable as surface syntax
/// (`|` is already `Pipe`, the match-arm separator), so this identifier
/// sugar is the introduction spelling.
pub(crate) const SUGAR_TRUNC_INTRO: &str = "trunc_intro";
/// `elim_trunc P f t` — `16 §6` truncation elimination
/// (LANG-TRUNCATION-SURFACE-SYNTAX D2). Same shape as `J`/`Eq`:
/// `peel_named_app(_, name, 3)`, arity-**3** only, infer-mode — a
/// lower-arity type-former/class of the same name may coexist, exactly the
/// `J`/`Eq` precedent.
pub(crate) const SUGAR_ELIM_TRUNC: &str = "elim_trunc";

/// The declaration-time hard-error set — ONLY the names above whose
/// interception is total/arity-independent (`Refl`, `Axiom`, `absurd`).
/// `J`/`Eq` are deliberately excluded: their arity-3-gated coexistence with
/// lower-arity type-formers/classes is the intended, working design (a
/// declaration-time name reject would be the wrong tool — it would break
/// every legitimate `Eq A a b`/`J _ _ _` use in any file that also declares
/// a lower-arity `Eq`/`J`, i.e. most of the catalog: `DecEq`, `map`,
/// `EmptyDec.ken.md` all pull in `class Eq`). A user-declared arity-3
/// type-former literally named `Eq`/`J` remains a real, but deliberately
/// out-of-scope, reservation — not a bug this guard closes (see the
/// Architect's FR-2 ruling, `docs/program/wp/ds-1-findings-remediation.md`).
///
/// `Cast`/`Ascript` are excluded for a different reason: they're
/// `ken-kernel::term::Term` variants reached only via ordinary elaboration
/// of real surface syntax (a type ascription, the `cast` derived combinator
/// in `Core/Logic/Transport.ken`) — grep-confirmed no `RCon("Cast")`/
/// `RCon("Ascript")` match arm exists anywhere in
/// `elab.rs`/`resolve.rs`/`parser.rs`, so neither shadows a user global the
/// way `Refl`/`Axiom`/`absurd` do.
pub(crate) const RESERVED_SUGAR: &[&str] =
    &[SUGAR_REFL, SUGAR_AXIOM, SUGAR_ABSURD, SUGAR_TRUNC_INTRO];

/// Resolve-time hard error (fail-closed) when a declared name collides with
/// a totally-reserved sugar identifier — the collision diagnostic FR-2 adds
/// in place of DS-1's silent-shadow footgun. Grep-confirmed none of
/// `RESERVED_SUGAR` is a prelude global, so this can never reject the
/// bootstrap.
pub(crate) fn check_no_definition_collision(
    surface_name: &str,
    definition_name: &str,
    span: &Span,
    unit_definitions: Option<&mut HashSet<String>>,
) -> Result<(), ElabError> {
    if RESERVED_SUGAR.contains(&surface_name) {
        return Err(ElabError::ParseError {
            msg: format!(
                "'{surface_name}' collides with a reserved surface sugar identifier — \
                 checked-mode sugar intercepts every syntactic '{surface_name}' \
                 regardless of this declaration, leaving it permanently \
                 unreachable; choose a different name"
            ),
            span: span.clone(),
        });
    }
    if let Some(definitions) = unit_definitions {
        if !definitions.insert(definition_name.to_string()) {
            return Err(ElabError::DuplicateDefinition {
                name: definition_name.to_string(),
                span: span.clone(),
            });
        }
    }
    Ok(())
}

// ----- crate entry points -----

pub(crate) fn resolve_decls(decls: &[Decl]) -> Result<Vec<RDecl>, ElabError> {
    let mut out = Vec::new();
    let mut unit_definitions = HashSet::new();
    for d in decls {
        out.push(resolve_decl_in_unit(d, &mut unit_definitions, None, None)?);
    }
    Ok(out)
}

pub(crate) fn resolve_decl(decl: &Decl) -> Result<RDecl, ElabError> {
    resolve_decl_in_unit(decl, &mut HashSet::new(), None, None)
}

pub(crate) fn resolve_space_decl(
    name: &str,
    cells: &[SpaceCell],
    operations: &[SpaceOperation],
    span: &Span,
    builtin_binders: Option<Rc<HashSet<String>>>,
) -> Result<RSpaceDecl, ElabError> {
    let mut cell_scope = Scope::with_builtins(builtin_binders.clone());
    cell_scope.install_space_cells(cells)?;

    let mut contains_infix_spine = false;
    let mut resolved_cells = Vec::with_capacity(cells.len());
    for cell in cells {
        let mut scope = Scope::with_builtins(builtin_binders.clone());
        resolved_cells.push(RSpaceCell {
            name: cell.name.clone(),
            ty: resolve_type(&mut scope, &cell.ty)?,
            init: resolve_expr(&mut scope, &cell.init)?,
            span: cell.span.clone(),
        });
        contains_infix_spine |= scope.has_infix_spine();
    }

    let mut operation_names = HashSet::new();
    let mut resolved_operations = Vec::with_capacity(operations.len());
    for operation in operations {
        if !operation_names.insert(operation.name.clone()) {
            return Err(ElabError::DuplicateDefinition {
                name: operation.name.clone(),
                span: operation.span.clone(),
            });
        }
        let mut scope = cell_scope.clone();
        let mut params = Vec::new();
        for binder in &operation.params {
            let ty = resolve_type(&mut scope, &binder.ty)?;
            for param in &binder.names {
                if scope.space_cells.contains_key(param) {
                    return Err(ElabError::DuplicateDefinition {
                        name: param.clone(),
                        span: binder.span.clone(),
                    });
                }
                params.push((param.clone(), ty.clone()));
                scope.bind_source(param, binder.span.clone())?;
            }
        }
        let requires = operation
            .requires
            .iter()
            .map(|expr| resolve_prop(&mut scope, expr, PropCtx::Requires))
            .collect::<Result<Vec<_>, _>>()?;
        let ret_ty = resolve_type(&mut scope, &operation.ret_ty)?;
        let body = resolve_expr(&mut scope, &operation.body)?;
        scope.push_synthesized("result");
        let ensures = operation
            .ensures
            .iter()
            .map(|expr| resolve_prop(&mut scope, expr, PropCtx::SpaceOpEnsures))
            .collect::<Result<Vec<_>, _>>()?;
        scope.pop();
        contains_infix_spine |= scope.has_infix_spine();
        resolved_operations.push(RSpaceOperation {
            name: operation.name.clone(),
            params,
            ret_ty,
            requires,
            ensures,
            visits: operation.visits.clone(),
            body,
            span: operation.span.clone(),
        });
    }

    Ok(RSpaceDecl {
        name: name.to_string(),
        cells: resolved_cells,
        operations: resolved_operations,
        span: span.clone(),
        contains_infix_spine,
    })
}

pub(crate) fn resolve_decl_in_unit(
    decl: &Decl,
    unit_definitions: &mut HashSet<String>,
    definition_name: Option<&str>,
    builtin_binders: Option<Rc<HashSet<String>>>,
) -> Result<RDecl, ElabError> {
    // The single decl-kind-uniform funnel every fn/const/proc/def/data/class/
    // instance declaration passes through — guard the produced decl's own
    // name here, not at the ~12 downstream `globals.insert` call sites or a
    // per-use path. Module/import/export/`Pub` declarations are expanded away by
    // `modules.rs` before reaching this function (see the arm below) and
    // have no declared VALUE name of their own to guard here.
    if !matches!(
        decl,
        Decl::BoundaryDecl { .. }
            | Decl::SpaceDecl { .. }
            | Decl::FixityDecl { .. }
            | Decl::ModuleDecl { .. }
            | Decl::ImportDecl { .. }
            | Decl::ExportDecl { .. }
            | Decl::Pub(_)
    ) {
        let records_definition =
            !matches!(decl, Decl::InstanceDecl { .. } | Decl::DeriveDecl { .. });
        let default_definition_name;
        let definition_name = if let Some(name) = definition_name {
            name
        } else if let Decl::AttachedProofDecl {
            subject,
            proof_name,
            ..
        } = decl
        {
            default_definition_name = format!("{subject}::{proof_name}");
            &default_definition_name
        } else {
            decl.name()
        };
        check_no_definition_collision(
            decl.name(),
            definition_name,
            decl.span(),
            records_definition.then_some(&mut *unit_definitions),
        )?;
    }
    match decl {
        // `module`/`import`/`export`/`pub` are resolved away entirely by
        // `modules.rs` before any decl reaches this function — it always
        // hands `resolve_decl` an already-unwrapped, already-qualified
        // ordinary decl. Unreachable from that pipeline; kept exhaustive
        // for `Decl`'s other (non-`ken-elaborator`-internal) callers.
        Decl::BoundaryDecl { .. }
        | Decl::SpaceDecl { .. }
        | Decl::FixityDecl { .. }
        | Decl::ModuleDecl { .. }
        | Decl::ImportDecl { .. }
        | Decl::ExportDecl { .. }
        | Decl::Pub(_) => Err(ElabError::Internal(
            "resolve_decl: boundary/space/module/import/export/pub decls must be expanded by modules.rs first"
                .into(),
        )),
        Decl::ViewDecl {
            keyword,
            name,
            params,
            ret_ty,
            requires,
            ensures,
            constraints,
            visits,
            body,
            is_space_op,
            span,
        } => {
            let mut scope = Scope::with_builtins(builtin_binders.clone());

            let mut single_binders: Vec<(String, RType)> = Vec::new();
            for b in params {
                let types = resolve_group_types(&mut scope, b)?;
                for (name_str, ty) in b.names.iter().zip(types) {
                    single_binders.push((name_str.clone(), ty));
                    scope.bind_source(name_str, b.span.clone())?;
                }
            }

            // Resolve and bind the shared `where` constraints before every
            // declaration-local expression. Def-path names resolve as local
            // dictionary constants, so they do not alter parameter indices.
            let resolved_constraints =
                resolve_instance_constraints(&mut scope, constraints, false, true, span)?;

            // Resolve `requires` clauses — `result` and `old` are NOT in scope
            let resolved_requires = requires
                .iter()
                .map(|phi| resolve_prop(&mut scope, phi, PropCtx::Requires))
                .collect::<Result<Vec<_>, _>>()?;

            // Resolve return type
            let resolved_ret = match ret_ty {
                Some(t) => Some(resolve_type(&mut scope, t)?),
                None => None,
            };

            // Resolve body (same scope as params)
            let resolved_body = resolve_expr(&mut scope, body)?;

            // Resolve `ensures` clauses — `result` IS in scope; `old` iff space-op
            let prop_ctx = if *is_space_op {
                PropCtx::SpaceOpEnsures
            } else {
                PropCtx::PureViewEnsures
            };
            // Bind `result` in scope for ensures resolution
            scope.push_synthesized("result");
            let resolved_ensures = ensures
                .iter()
                .map(|psi| resolve_prop(&mut scope, psi, prop_ctx))
                .collect::<Result<Vec<_>, _>>()?;
            scope.pop(); // unbind `result`

            // Wrap body in lambdas (right-to-left)
            let full_body = single_binders
                .iter()
                .rev()
                .fold(resolved_body, |acc, (bname, _)| {
                    let s = acc.span().clone();
                    RExpr::RLam(bname.clone(), Box::new(acc), s)
                });

            let full_ty = match resolved_ret {
                Some(ret) => Some(single_binders.into_iter().rev().fold(
                    ret,
                    |acc, (bname, bty)| {
                        let s = acc.span().clone();
                        RType::RPi(bname, Box::new(bty), Box::new(acc), s)
                    },
                )),
                None => None,
            };

            Ok(RDecl {
                name: name.clone(),
                ty: full_ty,
                body: full_body,
                requires: resolved_requires,
                ensures: resolved_ensures,
                span: span.clone(),
                contains_infix_spine: scope.has_infix_spine(),
                kind: RDeclKind::View {
                    keyword: *keyword,
                    is_space_op: *is_space_op,
                    param_count: params.iter().map(|binder| binder.names.len()).sum(),
                    constraints: resolved_constraints,
                    visits: visits.clone(),
                },
            })
        }

        Decl::LetDecl {
            name,
            ty,
            val,
            span,
        } => {
            let mut scope = Scope::with_builtins(builtin_binders.clone());
            let resolved_ty = match ty {
                Some(t) => Some(resolve_type(&mut scope, t)?),
                None => None,
            };
            let resolved_val = resolve_expr(&mut scope, val)?;
            Ok(RDecl {
                name: name.clone(),
                ty: resolved_ty,
                body: resolved_val,
                requires: vec![],
                ensures: vec![],
                span: span.clone(),
                contains_infix_spine: scope.has_infix_spine(),
                kind: RDeclKind::Let,
            })
        }

        Decl::ProveDecl { name, prop, span } => {
            let mut scope = Scope::with_builtins(builtin_binders.clone());
            let resolved_prop = resolve_expr(&mut scope, prop)?;
            Ok(RDecl {
                name: name.clone(),
                ty: None,
                body: resolved_prop,
                requires: vec![],
                ensures: vec![],
                span: span.clone(),
                contains_infix_spine: scope.has_infix_spine(),
                kind: RDeclKind::Prove,
            })
        }

        Decl::PropDecl {
            name,
            params,
            ret_ty,
            intros,
            span,
        } => {
            let mut scope = Scope::with_builtins(builtin_binders.clone());
            let mut single_binders: Vec<(String, RType)> = Vec::new();
            for b in params {
                let a = resolve_type(&mut scope, &b.ty)?;
                for name_str in &b.names {
                    single_binders.push((name_str.clone(), a.clone()));
                    scope.bind_source(name_str, b.span.clone())?;
                }
            }
            let resolved_ret = resolve_type(&mut scope, ret_ty)?;
            let full_ty =
                single_binders
                    .into_iter()
                    .rev()
                    .fold(resolved_ret, |acc, (bname, bty)| {
                        let s = acc.span().clone();
                        RType::RPi(bname, Box::new(bty), Box::new(acc), s)
                    });
            let resolved_intros = intros
                .iter()
                .map(|intro| {
                    Ok(RPropIntro {
                        name: intro.name.clone(),
                        ty: resolve_type(&mut scope, &intro.ty)?,
                        span: intro.span.clone(),
                    })
                })
                .collect::<Result<Vec<_>, ElabError>>()?;
            Ok(RDecl {
                name: name.clone(),
                ty: Some(full_ty),
                body: RExpr::RUniv(None, span.clone()),
                requires: vec![],
                ensures: vec![],
                span: span.clone(),
                contains_infix_spine: scope.has_infix_spine(),
                kind: RDeclKind::Prop {
                    intros: resolved_intros,
                },
            })
        }

        Decl::TheoremDecl {
            name,
            params,
            theorem,
            body,
            span,
        } => {
            let mut scope = Scope::with_builtins(builtin_binders.clone());
            let (full_ty, full_body) =
                resolve_checked_proof_decl(params, theorem, body, &mut scope)?;
            Ok(RDecl {
                name: name.clone(),
                ty: Some(full_ty),
                body: full_body,
                requires: vec![],
                ensures: vec![],
                span: span.clone(),
                contains_infix_spine: scope.has_infix_spine(),
                kind: RDeclKind::Theorem,
            })
        }

        Decl::AxiomDecl {
            name,
            theorem,
            span,
        } => {
            let mut scope = Scope::with_builtins(builtin_binders.clone());
            let body = Expr::ECon(SUGAR_AXIOM.to_string(), span.clone());
            let (full_ty, full_body) =
                resolve_checked_proof_decl(&[], theorem, &body, &mut scope)?;
            Ok(RDecl {
                name: name.clone(),
                ty: Some(full_ty),
                body: full_body,
                requires: vec![],
                ensures: vec![],
                span: span.clone(),
                contains_infix_spine: scope.has_infix_spine(),
                kind: RDeclKind::Theorem,
            })
        }

        Decl::AttachedProofDecl {
            proof_name,
            subject,
            params,
            theorem,
            body,
            span,
        } => {
            let mut scope = Scope::with_builtins(builtin_binders.clone());
            let (full_ty, full_body) =
                resolve_checked_proof_decl(params, theorem, body, &mut scope)?;
            Ok(RDecl {
                name: format!("{subject}::{proof_name}"),
                ty: Some(full_ty),
                body: full_body,
                requires: vec![],
                ensures: vec![],
                span: span.clone(),
                contains_infix_spine: scope.has_infix_spine(),
                kind: RDeclKind::AttachedProof {
                    subject: subject.clone(),
                    proof_name: proof_name.clone(),
                },
            })
        }

        Decl::LawDecl {
            name,
            param,
            fields,
            span,
        } => {
            let mut scope = Scope::with_builtins(builtin_binders.clone());
            // `param` is in scope for each field proposition
            scope.bind_source(param, span.clone())?;
            let resolved_fields = fields
                .iter()
                .map(|(fname, phi)| {
                    let rphi = resolve_expr(&mut scope, phi)?;
                    Ok((fname.clone(), rphi))
                })
                .collect::<Result<Vec<_>, _>>()?;
            scope.pop();
            Ok(RDecl {
                name: name.clone(),
                ty: None,
                body: RExpr::RUniv(None, span.clone()),
                requires: vec![],
                ensures: vec![],
                span: span.clone(),
                contains_infix_spine: scope.has_infix_spine(),
                kind: RDeclKind::Law {
                    param: param.clone(),
                    fields: resolved_fields,
                },
            })
        }

        Decl::DataDecl {
            name,
            type_params,
            ctors,
            span,
        } => {
            // Each type param is in scope (as a type variable) for the ctor args.
            let mut scope = Scope::with_builtins(builtin_binders.clone());
            for p in type_params {
                scope.bind_source(p, span.clone())?;
            }
            let mut rctors = Vec::new();
            for c in ctors {
                // A constructor resolves as an `RCon` too (`33 §4.2`) — a
                // `data … = Eq | …` ctor collides with the reserved sugar
                // identically to a decl head bearing the same name.
                check_no_definition_collision(
                    &c.name,
                    &c.name,
                    &c.span,
                    Some(unit_definitions),
                )?;
                let rargs = c
                    .args
                    .iter()
                    .map(|t| resolve_type(&mut scope, t))
                    .collect::<Result<Vec<_>, _>>()?;
                rctors.push(RCtorDecl {
                    name: c.name.clone(),
                    args: rargs,
                    field_labels: c.field_labels.clone(),
                    span: c.span.clone(),
                });
            }
            Ok(RDecl {
                name: name.clone(),
                ty: None,
                body: RExpr::RUniv(None, span.clone()),
                requires: vec![],
                ensures: vec![],
                span: span.clone(),
                contains_infix_spine: scope.has_infix_spine(),
                kind: RDeclKind::DataDecl {
                    type_params: type_params.clone(),
                    ctors: rctors,
                },
            })
        }

        Decl::ExplicitDataDecl {
            name,
            params,
            family,
            ctors,
            span,
        } => {
            let mut scope = Scope::with_builtins(builtin_binders.clone());
            let mut rparams = Vec::new();
            for binder in params {
                require_single_binder(&binder.names, &binder.span, "explicit data parameter")?;
                let rty = resolve_type(&mut scope, &binder.ty)?;
                let pname = binder.names[0].clone();
                scope.bind_source(&pname, binder.span.clone())?;
                rparams.push(RTelescopeEntry {
                    name: Some(pname),
                    ty: rty,
                    span: binder.span.clone(),
                });
            }
            let (indices, level) = resolve_explicit_family_indices(&mut scope, family)?;
            for ctor in ctors {
                // Same collision as the legacy-form sweep above — an
                // explicit-family ctor resolves as an `RCon` too.
                check_no_definition_collision(
                    ctor.name(),
                    ctor.name(),
                    ctor.span(),
                    Some(unit_definitions),
                )?;
            }
            let rctors = ctors
                .iter()
                .map(|ctor| resolve_explicit_ctor(&scope, ctor))
                .collect::<Result<Vec<_>, _>>()?;
            Ok(RDecl {
                name: name.clone(),
                ty: None,
                body: RExpr::RUniv(level, span.clone()),
                requires: vec![],
                ensures: vec![],
                span: span.clone(),
                contains_infix_spine: scope.has_infix_spine(),
                kind: RDeclKind::ExplicitDataDecl {
                    params: rparams,
                    indices,
                    level,
                    ctors: rctors,
                },
            })
        }

        Decl::TypeAlias { name, ty, span } => {
            let mut scope = Scope::with_builtins(builtin_binders.clone());
            let rty = resolve_type(&mut scope, ty)?;
            Ok(RDecl {
                name: name.clone(),
                ty: None,
                body: RExpr::RUniv(None, span.clone()),
                requires: vec![],
                ensures: vec![],
                span: span.clone(),
                contains_infix_spine: scope.has_infix_spine(),
                kind: RDeclKind::TypeAlias { ty: rty },
            })
        }

        Decl::ForeignDecl {
            name,
            ty,
            symbol,
            library,
            is_pure,
            visits,
            span,
        } => {
            let mut scope = Scope::with_builtins(builtin_binders.clone());
            let rty = resolve_type(&mut scope, ty)?;
            Ok(RDecl {
                name: name.clone(),
                ty: Some(rty),
                body: RExpr::RUniv(None, span.clone()), // placeholder — unused for Foreign
                requires: vec![],
                ensures: vec![],
                span: span.clone(),
                contains_infix_spine: scope.has_infix_spine(),
                kind: RDeclKind::Foreign {
                    symbol: symbol.clone(),
                    library: library.clone(),
                    is_pure: *is_pure,
                    visits: visits.clone(),
                },
            })
        }

        Decl::TemporalDecl {
            name,
            formula,
            source,
            span,
        } => {
            // The temporal formula is carried as-is — its atoms are event
            // names over `Σ`, not term variables, so no de Bruijn resolution.
            Ok(RDecl {
                name: name.clone(),
                ty: None,
                body: RExpr::RUniv(None, span.clone()), // placeholder — unused for Temporal
                requires: vec![],
                ensures: vec![],
                span: span.clone(),
                contains_infix_spine: false,
                kind: RDeclKind::Temporal {
                    formula: formula.clone(),
                    source: source.clone(),
                },
            })
        }

        Decl::RecordDecl { name, fields, span } => {
            // Record fields form the same real Sigma telescope as class
            // projection metadata: later field types may reference earlier
            // field values by name.
            let mut scope = Scope::with_builtins(builtin_binders.clone());
            let mut resolved_fields = Vec::new();
            for (field_name, field_ty) in fields {
                let ty = resolve_type(&mut scope, field_ty)?;
                resolved_fields.push(RRecordField {
                    name: field_name.clone(),
                    ty,
                });
                scope.bind_source(field_name, span.clone())?;
            }
            Ok(RDecl {
                name: name.clone(),
                ty: None,
                body: RExpr::RUniv(None, span.clone()),
                requires: vec![],
                ensures: vec![],
                span: span.clone(),
                contains_infix_spine: scope.has_infix_spine(),
                kind: RDeclKind::RecordDecl {
                    fields: resolved_fields,
                },
            })
        }

        Decl::ClassDecl {
            name,
            param,
            param_kind,
            fields,
            span,
        } => {
            // Fields form a real Σ-telescope (`33 §5.2`): a later field's
            // type may reference an EARLIER field by name (a law like
            // `refl : (x:a) -> IsTrue (eq x x)` refers to the `eq` op
            // field declared above it). Push each field name into scope
            // right after resolving it, so it's a bound `RVarTy`/`RVar`
            // reference (matching the Sigma-chain's own binder depth) for
            // every subsequent field — never a stray global lookup.
            let mut scope = Scope::with_builtins(builtin_binders.clone());
            let resolved_param_kind = param_kind
                .as_ref()
                .map(|k| resolve_type(&mut scope, k))
                .transpose()?;
            if let Some(p) = param {
                scope.bind_source(p, span.clone())?;
            }
            let mut resolved_fields = Vec::new();
            for ClassField {
                purity,
                name: fname,
                ty,
            } in fields
            {
                let rty = resolve_type(&mut scope, ty)?;
                resolved_fields.push(RClassField {
                    purity: *purity,
                    name: fname.clone(),
                    ty: rty,
                });
                scope.bind_source(fname, span.clone())?;
            }
            Ok(RDecl {
                name: name.clone(),
                ty: None,
                body: RExpr::RUniv(None, span.clone()),
                requires: vec![],
                ensures: vec![],
                span: span.clone(),
                contains_infix_spine: scope.has_infix_spine(),
                kind: RDeclKind::ClassDecl {
                    param: param.clone(),
                    param_kind: resolved_param_kind,
                    fields: resolved_fields,
                },
            })
        }

        Decl::InstanceDecl {
            class_name,
            class_name_span: _,
            head_type,
            constraints,
            fields,
            span,
        } => {
            let mut scope = Scope::with_builtins(builtin_binders.clone());
            let mut head_params = Vec::new();
            collect_instance_head_params(head_type, &mut head_params);
            for param in &head_params {
                scope.bind_source(param, head_type.span().clone())?;
            }
            let rhead = resolve_type(&mut scope, head_type)?;
            let rconstraints = resolve_instance_constraints(&mut scope, constraints, true, false, span)?;
            let rfields = fields
                .iter()
                .map(|(fname, expr)| {
                    let rexpr = resolve_expr(&mut scope, expr)?;
                    Ok((fname.clone(), rexpr))
                })
                .collect::<Result<Vec<_>, _>>()?;
            Ok(RDecl {
                name: class_name.clone(),
                ty: None,
                body: RExpr::RUniv(None, span.clone()),
                requires: vec![],
                ensures: vec![],
                span: span.clone(),
                contains_infix_spine: scope.has_infix_spine(),
                kind: RDeclKind::InstanceDecl {
                    class_id: None,
                    head_params,
                    head_type: rhead,
                    constraints: rconstraints,
                    fields: rfields,
                },
            })
        }

        Decl::DeriveDecl {
            class_name,
            data_name,
            span,
        } => Ok(RDecl {
            name: class_name.clone(),
            ty: None,
            body: RExpr::RUniv(None, span.clone()),
            requires: vec![],
            ensures: vec![],
            span: span.clone(),
            contains_infix_spine: false,
            kind: RDeclKind::DeriveDecl {
                class_id: None,
                data_name: data_name.clone(),
                data_id: None,
            },
        }),
    }
}

pub(crate) fn resolve_expr_standalone(expr: &Expr) -> Result<RExpr, ElabError> {
    let mut scope = Scope::new();
    resolve_expr(&mut scope, expr)
}

// ----- internal resolution -----

fn resolve_checked_proof_decl(
    params: &[crate::ast::Binder],
    theorem: &Type,
    body: &Expr,
    scope: &mut Scope,
) -> Result<(RType, RExpr), ElabError> {
    let mut single_binders: Vec<(String, RType)> = Vec::new();
    for b in params {
        let a = resolve_type(scope, &b.ty)?;
        for name_str in &b.names {
            single_binders.push((name_str.clone(), a.clone()));
            scope.bind_source(name_str, b.span.clone())?;
        }
    }
    let resolved_theorem = resolve_type(scope, theorem)?;
    let resolved_body = resolve_expr(scope, body)?;
    let full_body = single_binders
        .iter()
        .rev()
        .fold(resolved_body, |acc, (bname, _)| {
            let s = acc.span().clone();
            RExpr::RLam(bname.clone(), Box::new(acc), s)
        });
    let full_ty = single_binders
        .into_iter()
        .rev()
        .fold(resolved_theorem, |acc, (bname, bty)| {
            let s = acc.span().clone();
            RType::RPi(bname, Box::new(bty), Box::new(acc), s)
        });
    Ok((full_ty, full_body))
}

fn resolve_expr(scope: &mut Scope, expr: &Expr) -> Result<RExpr, ElabError> {
    resolve_expr_ctx(scope, expr, PropCtx::None)
}

/// Resolve an expression in a proposition context (for spec clauses).
fn resolve_prop(scope: &mut Scope, expr: &Expr, ctx: PropCtx) -> Result<RExpr, ElabError> {
    resolve_expr_ctx(scope, expr, ctx)
}

fn resolve_expr_ctx(scope: &mut Scope, expr: &Expr, ctx: PropCtx) -> Result<RExpr, ElabError> {
    let mut resolution = Resolution::default();
    resolution.then([Step::Expr(expr, ctx)]);
    resolution.run(scope)?;
    Ok(resolution.expr())
}

fn resolve_type(scope: &mut Scope, ty: &Type) -> Result<RType, ElabError> {
    let mut resolution = Resolution::default();
    resolution.then([Step::Type(ty)]);
    resolution.run(scope)?;
    Ok(resolution.ty())
}

/// The type of a binder group, once for each name it binds. Every copy is
/// resolved where the group stands, before any of its names is in scope, so
/// the copies are equal. Each is resolved rather than cloned from the first:
/// a derived clone recurses once per level of the type. A group with no
/// names still resolves its type once, so its errors are still reported.
fn resolve_group_types(
    scope: &mut Scope,
    binder: &crate::ast::Binder,
) -> Result<Vec<RType>, ElabError> {
    (0..binder.names.len().max(1))
        .map(|_| resolve_type(scope, &binder.ty))
        .collect()
}

/// One unit of work left to a [`Resolution`].
enum Step<'a> {
    Expr(&'a Expr, PropCtx),
    Type(&'a Type),
    Bind(&'a str, &'a Span),
    /// Leave the scope of the last bindings made.
    Unbind(usize),
    /// Resolve and bind a let group from its binding `next` on.
    LetGroup {
        bindings: &'a [LetBinding],
        next: usize,
        seen: HashSet<&'a str>,
        ctx: PropCtx,
    },
    /// Resolve one arm of a match whose equation binder, if any, is given.
    Arm(&'a MatchArm, Option<(&'a str, &'a Span)>, PropCtx),
    /// Build a node from its resolved children.
    BuildExpr(&'a Expr),
    BuildType(&'a Type),
}

/// Resolution of one expression or type without native recursion: the steps
/// still to take, and the results that no parent has taken yet.
///
/// Nesting in a source costs heap here, so its depth has no bound. The last
/// step is taken first. A node's step puts back its children's steps, in
/// source order, and then the step that builds it, so names are bound and
/// errors are found in source order.
#[derive(Default)]
struct Resolution<'a> {
    steps: Vec<Step<'a>>,
    exprs: Vec<RExpr>,
    types: Vec<RType>,
    /// The pattern and scope width of each arm of an unfinished match.
    patterns: Vec<(RPattern, usize)>,
}

impl<'a> Resolution<'a> {
    /// Take `steps` next, in the order given.
    fn then<const N: usize>(&mut self, steps: [Step<'a>; N]) {
        self.steps.extend(steps.into_iter().rev());
    }

    /// Resolve `children` next, in order, and then build `parent`.
    fn then_all(
        &mut self,
        parent: &'a Expr,
        children: impl DoubleEndedIterator<Item = &'a Expr>,
        ctx: PropCtx,
    ) {
        self.steps.push(Step::BuildExpr(parent));
        self.steps
            .extend(children.rev().map(|child| Step::Expr(child, ctx)));
    }

    /// The most recent expression no parent has taken.
    fn expr(&mut self) -> RExpr {
        self.exprs.pop().expect("a resolved child expression")
    }

    fn boxed_expr(&mut self) -> Box<RExpr> {
        Box::new(self.expr())
    }

    fn ty(&mut self) -> RType {
        self.types.pop().expect("a resolved child type")
    }

    fn boxed_ty(&mut self) -> Box<RType> {
        Box::new(self.ty())
    }

    /// Take every step. The scope is left as it was found, also on an error.
    fn run(&mut self, scope: &mut Scope) -> Result<(), ElabError> {
        let depth = scope.depth();
        while let Some(step) = self.steps.pop() {
            if let Err(error) = self.step(scope, step) {
                scope.bindings.truncate(depth);
                return Err(error);
            }
        }
        assert_eq!(scope.depth(), depth);
        Ok(())
    }

    fn step(&mut self, scope: &mut Scope, step: Step<'a>) -> Result<(), ElabError> {
        match step {
            Step::Expr(expr, ctx) => self.visit_expr(scope, expr, ctx)?,
            Step::Type(ty) => self.visit_type(scope, ty),
            Step::Bind(name, span) => scope.bind_source(name, span.clone())?,
            Step::Unbind(count) => {
                for _ in 0..count {
                    scope.pop();
                }
            }
            Step::LetGroup {
                bindings,
                next,
                mut seen,
                ctx,
            } => {
                let Some(binding) = bindings.get(next) else {
                    return Ok(());
                };
                if !seen.insert(&binding.name) {
                    return Err(ElabError::ParseError {
                        msg: format!("duplicate local binding '{}' in let group", binding.name),
                        span: binding.name_span.clone(),
                    });
                }
                self.then([
                    Step::Expr(&binding.value, ctx),
                    Step::Bind(&binding.name, &binding.name_span),
                    Step::LetGroup {
                        bindings,
                        next: next + 1,
                        seen,
                        ctx,
                    },
                ]);
                if let Some(annotation) = &binding.annotation {
                    self.then([Step::Type(annotation)]);
                }
            }
            Step::Arm(arm, equation, ctx) => self.visit_arm(scope, arm, equation, ctx)?,
            Step::BuildExpr(expr) => {
                let built = self.build_expr(scope, expr);
                self.exprs.push(built);
            }
            Step::BuildType(ty) => {
                let built = self.build_type(ty);
                self.types.push(built);
            }
        }
        Ok(())
    }

    fn visit_expr(
        &mut self,
        scope: &mut Scope,
        expr: &'a Expr,
        ctx: PropCtx,
    ) -> Result<(), ElabError> {
        let build = Step::BuildExpr(expr);
        match expr {
            Expr::EVar(name, span) => self.exprs.push(resolve_variable(scope, name, span, ctx)?),
            Expr::ECon(name, span) => self.exprs.push(RExpr::RCon(name.clone(), span.clone())),
            Expr::EUniv(level, span) => self.exprs.push(RExpr::RUniv(*level, span.clone())),
            Expr::ENumLit(lit, span) => self.exprs.push(RExpr::RNumLit(lit.clone(), span.clone())),
            Expr::EStr(s, span) => self.exprs.push(RExpr::RStr(s.clone(), span.clone())),
            Expr::ECharLit(c, span) => self.exprs.push(RExpr::RCharLit(*c, span.clone())),
            Expr::EByteStr(bytes, span) => {
                self.exprs.push(RExpr::RByteStr(bytes.clone(), span.clone()))
            }
            Expr::EAttachedProofRef {
                subject,
                proof_name,
                span,
            } => self.exprs.push(RExpr::RAttachedProofRef {
                subject: subject.clone(),
                proof_name: proof_name.clone(),
                span: span.clone(),
            }),
            Expr::ERecursiveResult {
                selector,
                operand,
                operand_span,
                span,
            } => {
                let (index, binding_span) =
                    scope
                        .resolve_binding(operand)
                        .ok_or_else(|| ElabError::UnboundName {
                            name: operand.clone(),
                            span: operand_span.clone(),
                        })?;
                self.exprs.push(RExpr::RRecursiveResult {
                    selector: *selector,
                    index,
                    name: operand.clone(),
                    binding_span,
                    span: span.clone(),
                });
            }
            Expr::EApp(first, second, _)
            | Expr::EBinOp(_, first, second, _)
            | Expr::EArrow(first, second, _) => {
                self.then([Step::Expr(first, ctx), Step::Expr(second, ctx), build]);
            }
            Expr::EProj(inner, _, _) | Expr::EPosProj(inner, _, _) | Expr::ETrunc(inner, _) => {
                self.then([Step::Expr(inner, ctx), build]);
            }
            Expr::EOld(inner, span) => {
                if ctx != PropCtx::SpaceOpEnsures {
                    return Err(ElabError::UnboundName {
                        name: "old".to_string(),
                        span: span.clone(),
                    });
                }
                self.then([Step::Expr(inner, ctx), build]);
            }
            Expr::EBecomes(cell, value, span) => {
                if written_space_cell(scope, cell).is_none() {
                    return Err(ElabError::MutationOutsideSpace {
                        construct: "becomes".to_string(),
                        span: span.clone(),
                    });
                }
                self.then([Step::Expr(value, ctx), build]);
            }
            Expr::ELam(names, body, _) => {
                for name in names {
                    scope.bind_source(name, expr.span().clone())?;
                }
                self.then([Step::Expr(body, ctx), Step::Unbind(names.len()), build]);
            }
            Expr::ELet(bindings, body, _) => self.then([
                Step::LetGroup {
                    bindings,
                    next: 0,
                    seen: HashSet::new(),
                    ctx,
                },
                Step::Expr(body, ctx),
                Step::Unbind(bindings.len()),
                build,
            ]),
            Expr::EAsc(inner, ty, _) => {
                self.then([Step::Expr(inner, ctx), Step::Type(ty), build]);
            }
            Expr::EPi(name, domain, codomain, _) | Expr::ESigma(name, domain, codomain, _) => self
                .then([
                    Step::Type(domain),
                    Step::Bind(name, expr.span()),
                    Step::Expr(codomain, ctx),
                    Step::Unbind(1),
                    build,
                ]),
            Expr::EIf {
                condition,
                then_branch,
                else_branch,
                span: _,
            } => self.then([
                Step::Expr(condition, ctx),
                Step::Expr(then_branch, ctx),
                Step::Expr(else_branch, ctx),
                build,
            ]),
            Expr::EInfixSpine { operands, .. } => {
                scope.saw_infix_spine();
                self.then_all(expr, operands.iter(), ctx);
            }
            Expr::EPair(components, _) => self.then_all(expr, components.iter(), ctx),
            Expr::ERecord { base, fields, .. } => {
                self.then_all(expr, fields.iter().map(|field| &field.value), ctx);
                if let Some(base) = base {
                    self.then([Step::Expr(base, ctx)]);
                }
            }
            Expr::EMatch {
                scrut,
                equation,
                arms,
                span: _,
            } => {
                let equation = equation.as_deref().map(|name| (name, expr.span()));
                self.then([build]);
                self.steps
                    .extend(arms.iter().rev().map(|arm| Step::Arm(arm, equation, ctx)));
                self.then([Step::Expr(scrut, ctx)]);
            }
        }
        Ok(())
    }

    fn visit_arm(
        &mut self,
        scope: &mut Scope,
        arm: &'a MatchArm,
        equation: Option<(&'a str, &'a Span)>,
        ctx: PropCtx,
    ) -> Result<(), ElabError> {
        let (pattern, bound_names) = resolve_pattern(&arm.pat)?;
        let equations = usize::from(equation.is_some());
        let aliases = bound_names
            .iter()
            .filter(|binding| binding.alias_slot.is_some())
            .count();
        let bound = bound_names.len() + equations;
        for binding in bound_names {
            if let Some(slot) = binding.alias_slot {
                scope.bind_pattern_alias(&binding.name, binding.span, slot)?;
            } else if binding.name == "_" {
                scope.push_anonymous(binding.span);
            } else {
                scope.bind_source(&binding.name, binding.span)?;
            }
        }
        if let Some((equation, span)) = equation {
            scope.bind_source(equation, span.clone())?;
        }
        self.patterns.push((pattern, bound - aliases));
        self.then([Step::Expr(&arm.body, ctx), Step::Unbind(bound)]);
        if let Some(guard) = &arm.guard {
            self.then([Step::Expr(guard, ctx)]);
        }
        Ok(())
    }

    /// Build a node whose children are the latest results. They are taken in
    /// reverse source order. Childless nodes are built by [`Self::visit_expr`].
    fn build_expr(&mut self, scope: &Scope, expr: &Expr) -> RExpr {
        match expr {
            Expr::EVar(..)
            | Expr::ECon(..)
            | Expr::EUniv(..)
            | Expr::ENumLit(..)
            | Expr::EStr(..)
            | Expr::ECharLit(..)
            | Expr::EByteStr(..)
            | Expr::EAttachedProofRef { .. }
            | Expr::ERecursiveResult { .. } => unreachable!("a childless node has no build step"),
            Expr::EApp(_, _, span) => {
                let argument = self.boxed_expr();
                RExpr::RApp(self.boxed_expr(), argument, span.clone())
            }
            Expr::EBinOp(op, _, _, span) => {
                let rhs = self.boxed_expr();
                RExpr::RBinOp(*op, self.boxed_expr(), rhs, span.clone())
            }
            Expr::EArrow(_, _, span) => {
                let codomain = self.boxed_expr();
                RExpr::RArrow(self.boxed_expr(), codomain, span.clone())
            }
            Expr::EProj(_, field, span) => {
                RExpr::RProj(self.boxed_expr(), field.clone(), span.clone())
            }
            Expr::EPosProj(_, index, span) => {
                RExpr::RPosProj(self.boxed_expr(), *index, span.clone())
            }
            Expr::ETrunc(_, span) => RExpr::RTrunc(self.boxed_expr(), span.clone()),
            Expr::EOld(_, span) => RExpr::ROld(self.boxed_expr(), span.clone()),
            Expr::EBecomes(cell, _, span) => {
                let (index, name) =
                    written_space_cell(scope, cell).expect("the visit found this space cell");
                RExpr::RBecomes(index, name.to_string(), self.boxed_expr(), span.clone())
            }
            Expr::ELam(names, _, _) => names.iter().rev().fold(self.expr(), |body, name| {
                let span = body.span().clone();
                RExpr::RLam(name.clone(), Box::new(body), span)
            }),
            Expr::ELet(bindings, _, _) => {
                let mut result = self.expr();
                for binding in bindings.iter().rev() {
                    let value = self.boxed_expr();
                    let annotation = binding.annotation.as_ref().map(|_| self.ty());
                    let span = Span::new(binding.span.start, result.span().end);
                    result = RExpr::RLet(
                        binding.name.clone(),
                        annotation,
                        value,
                        Box::new(result),
                        span,
                    );
                }
                result
            }
            Expr::EAsc(_, _, span) => {
                RExpr::RAsc(self.boxed_expr(), self.boxed_ty(), span.clone())
            }
            Expr::EPi(name, _, _, span) => RExpr::RPi(
                name.clone(),
                self.boxed_ty(),
                self.boxed_expr(),
                span.clone(),
            ),
            Expr::ESigma(name, _, _, span) => RExpr::RSigma(
                name.clone(),
                self.boxed_ty(),
                self.boxed_expr(),
                span.clone(),
            ),
            Expr::EIf { span, .. } => {
                let else_branch = self.boxed_expr();
                let then_branch = self.boxed_expr();
                RExpr::RIf {
                    condition: self.boxed_expr(),
                    then_branch,
                    else_branch,
                    span: span.clone(),
                }
            }
            Expr::EInfixSpine {
                operands,
                operators,
                span,
            } => RExpr::RInfixSpine {
                operands: self.last_exprs(operands.len()),
                operators: operators
                    .iter()
                    .map(|operator| match operator {
                        InfixOperator::Builtin(operator, span) => {
                            RInfixOperator::Builtin(*operator, span.clone())
                        }
                        InfixOperator::User(name, span) => {
                            RInfixOperator::User(name.clone(), span.clone())
                        }
                    })
                    .collect(),
                span: span.clone(),
            },
            Expr::EPair(components, span) => {
                RExpr::RPair(self.last_exprs(components.len()), span.clone())
            }
            Expr::ERecord { base, fields, span } => {
                let values = self.last_exprs(fields.len());
                RExpr::RRecord {
                    base: base.as_ref().map(|_| self.boxed_expr()),
                    fields: fields
                        .iter()
                        .zip(values)
                        .map(|(field, value)| (field.name.clone(), value, field.name_span.clone()))
                        .collect(),
                    span: span.clone(),
                }
            }
            Expr::EMatch {
                scrut: _,
                equation,
                arms,
                span,
            } => {
                let mut resolved = Vec::with_capacity(arms.len());
                for arm in arms.iter().rev() {
                    let body = self.expr();
                    let guard = arm.guard.as_ref().map(|_| self.expr());
                    let (pat, scope_width) = self.patterns.pop().expect("the arm's pattern");
                    resolved.push(RMatchArm {
                        pat,
                        guard,
                        body,
                        span: arm.span.clone(),
                        scope_width,
                    });
                }
                resolved.reverse();
                RExpr::RMatch {
                    scrut: self.boxed_expr(),
                    equation: equation.clone(),
                    arms: resolved,
                    span: span.clone(),
                }
            }
        }
    }

    /// The latest `count` expressions, in source order.
    fn last_exprs(&mut self, count: usize) -> Vec<RExpr> {
        self.exprs.split_off(self.exprs.len() - count)
    }

    fn visit_type(&mut self, scope: &Scope, ty: &'a Type) {
        let build = Step::BuildType(ty);
        match ty {
            Type::TUniv(level, span) => self.types.push(RType::RUniv(*level, span.clone())),
            Type::TCon(name, span) => self.types.push(RType::RCon(name.clone(), span.clone())),
            Type::TVar(name, span) => {
                self.types
                    .push(if let Some(slot) = scope.pattern_alias(name) {
                        RType::RPatternAliasTy(slot, name.clone(), span.clone())
                    } else if let Some(index) = scope.index_of(name) {
                        RType::RVarTy(index, name.clone(), span.clone())
                    } else {
                        RType::RCon(name.clone(), span.clone())
                    })
            }
            Type::TArr(first, second, _)
            | Type::TEffectArr(first, _, second, _)
            | Type::TApp(first, second, _) => {
                self.then([Step::Type(first), Step::Type(second), build]);
            }
            Type::TPi(name, domain, codomain, span)
            | Type::TSigma(name, domain, codomain, span) => self.then([
                Step::Type(domain),
                Step::Bind(name, span),
                Step::Type(codomain),
                Step::Unbind(1),
                build,
            ]),
            Type::TRefine(name, carrier, predicate, span) => self.then([
                Step::Type(carrier),
                Step::Bind(name, span),
                Step::Expr(predicate, PropCtx::None),
                Step::Unbind(1),
                build,
            ]),
            Type::TTrunc(inner, _) => self.then([Step::Type(inner), build]),
            // `d.Query`. The base is an expression -- the projected object is a
            // value binder -- so it resolves as one, which is what binds `d` to
            // its de Bruijn index in the SAME scope the telescope's earlier
            // binders live in. `PropCtx::None` matches the treatment of
            // `TRefine`'s predicate: a type annotation is not a proposition
            // context.
            Type::TProj(base, _, _) => self.then([Step::Expr(base, PropCtx::None), build]),
        }
    }

    /// See [`Self::build_expr`].
    fn build_type(&mut self, ty: &Type) -> RType {
        match ty {
            Type::TUniv(..) | Type::TCon(..) | Type::TVar(..) => {
                unreachable!("a childless type has no build step")
            }
            Type::TArr(_, _, span) => {
                let codomain = self.boxed_ty();
                RType::RArr(self.boxed_ty(), codomain, span.clone())
            }
            Type::TEffectArr(_, row, _, span) => {
                let codomain = self.boxed_ty();
                RType::REffectArr(self.boxed_ty(), row.clone(), codomain, span.clone())
            }
            Type::TApp(_, _, span) => {
                let argument = self.boxed_ty();
                RType::RApp(self.boxed_ty(), argument, span.clone())
            }
            Type::TPi(name, _, _, span) => {
                let codomain = self.boxed_ty();
                RType::RPi(name.clone(), self.boxed_ty(), codomain, span.clone())
            }
            Type::TSigma(name, _, _, span) => {
                let codomain = self.boxed_ty();
                RType::RSigma(name.clone(), self.boxed_ty(), codomain, span.clone())
            }
            Type::TRefine(name, _, _, span) => RType::RRefine(
                name.clone(),
                self.boxed_ty(),
                self.boxed_expr(),
                span.clone(),
            ),
            Type::TTrunc(_, span) => RType::RTrunc(self.boxed_ty(), span.clone()),
            Type::TProj(_, field, span) => {
                RType::RProj(self.boxed_expr(), field.clone(), span.clone())
            }
        }
    }
}

fn resolve_variable(
    scope: &Scope,
    name: &str,
    span: &Span,
    ctx: PropCtx,
) -> Result<RExpr, ElabError> {
    if name == "result" && !matches!(ctx, PropCtx::PureViewEnsures | PropCtx::SpaceOpEnsures) {
        return Err(ElabError::UnboundName {
            name: name.to_string(),
            span: span.clone(),
        });
    }
    let (name, span) = (name.to_string(), span.clone());
    Ok(if scope.is_local_dictionary(&name) {
        RExpr::RCon(name, span)
    } else if let Some(slot) = scope.pattern_alias(&name) {
        RExpr::RPatternAlias(slot, name, span)
    } else if let Some(index) = scope.index_of(&name) {
        RExpr::RVar(index, name, span)
    } else if let Some(index) = scope.space_cells.get(&name) {
        RExpr::RCell(*index, name, span)
    } else {
        // Local scope miss — fall through to global lookup (same as TVar).
        // The elaborator's RCon handler resolves the name against globals.
        RExpr::RCon(name, span)
    })
}

/// The index and name of the space cell that the target of a `becomes` names.
fn written_space_cell<'e>(scope: &Scope, target: &'e Expr) -> Option<(usize, &'e str)> {
    let Expr::EVar(name, _) = target else {
        return None;
    };
    Some((*scope.space_cells.get(name)?, name))
}

#[derive(Clone)]
struct PatternBinding {
    name: String,
    span: Span,
    /// An occurrence-backed binding is lexical but not a kernel binder.
    alias_slot: Option<usize>,
    /// Only a surface `as` alias owns the alias-collision diagnostic.
    is_as_alias: bool,
}

/// Resolve a pattern and enumerate its source bindings in the exact order the
/// matrix consumer supplies occurrences: an `as` alias precedes its inner
/// pattern, and constructor fields proceed left-to-right. Alias entries remain
/// lexical bindings but consume no kernel de Bruijn slot.
fn resolve_pattern(
    pat: &crate::ast::Pattern,
) -> Result<(RPattern, Vec<PatternBinding>), ElabError> {
    let mut resolution = PatternResolution::default();
    resolution.steps.push(PatternStep::Visit(pat, Backing::Core));
    while let Some(step) = resolution.steps.pop() {
        resolution.step(step)?;
    }
    let bindings = resolution.bindings;
    if let Some(alias) = colliding_alias(&bindings) {
        return Err(ElabError::ParseError {
            msg: format!(
                "as-pattern alias '{}' collides with an existing pattern binder",
                alias.name
            ),
            span: alias.span.clone(),
        });
    }
    let resolved = resolution.patterns.pop().expect("the resolved pattern");
    Ok((resolved, bindings))
}

/// The alias of the first pair of bindings that share a name when at least one
/// of them is an `as` alias. Pairs are ordered by their first member and then
/// their second, and a pair of aliases reports its first.
fn colliding_alias(bindings: &[PatternBinding]) -> Option<&PatternBinding> {
    // For each name, the nearest later binding and the nearest later alias.
    let mut later: HashMap<&str, (usize, Option<usize>)> = HashMap::new();
    let mut first = None;
    for (index, binding) in bindings.iter().enumerate().rev() {
        if binding.name == "_" {
            continue;
        }
        let known = later.get(binding.name.as_str()).copied();
        let alias_after = known.and_then(|(_, alias)| alias);
        if binding.is_as_alias && known.is_some() {
            first = Some(index);
        } else if alias_after.is_some() {
            first = alias_after;
        }
        let nearest_alias = binding.is_as_alias.then_some(index).or(alias_after);
        later.insert(&binding.name, (index, nearest_alias));
    }
    first.map(|index| &bindings[index])
}

/// What the bindings of a subpattern stand for.
#[derive(Clone, Copy)]
enum Backing {
    /// Core binders.
    Core,
    /// Occurrence slots, under a record.
    Occurrence,
    /// Occurrence slots under an or-pattern, where a wildcard is retained as
    /// an anonymous occurrence variable until the matrix can hide its
    /// alternative-specific core binder.
    Alternative,
}

/// One unit of work left to a [`PatternResolution`].
enum PatternStep<'a> {
    Visit(&'a crate::ast::Pattern, Backing),
    /// A punned record field, which binds its own label.
    Pun(&'a crate::ast::FieldPat),
    /// Build a constructor, tuple or record from its resolved children.
    Build(&'a crate::ast::Pattern),
    BuildAs(&'a crate::ast::Pattern, &'a str, usize),
    /// Each alternative of an or-pattern counts its own slots from zero.
    EnterAlternative,
    LeaveAlternative,
    BuildOr(&'a crate::ast::Pattern, &'a [crate::ast::Pattern]),
}

/// An or-pattern whose alternatives are being resolved.
struct OpenAlternation {
    /// The first slot the whole or-pattern may use.
    base_slot: usize,
    /// How many bindings precede the or-pattern.
    outer_bindings: usize,
    alternative_bindings: Vec<Vec<PatternBinding>>,
}

/// Resolution of one pattern without native recursion, on the plan of
/// [`Resolution`]. Every subpattern appends its bindings to the one list.
#[derive(Default)]
struct PatternResolution<'a> {
    steps: Vec<PatternStep<'a>>,
    patterns: Vec<RPattern>,
    bindings: Vec<PatternBinding>,
    alternations: Vec<OpenAlternation>,
    next_slot: usize,
    /// One slot map per alternative of each merged or-pattern that an
    /// enclosing or-pattern has not yet applied, in merge order.
    pending_remaps: Vec<Vec<HashMap<usize, usize>>>,
}

impl<'a> PatternResolution<'a> {
    fn take_slot(&mut self) -> usize {
        let slot = self.next_slot;
        self.next_slot += 1;
        slot
    }

    fn step(&mut self, step: PatternStep<'a>) -> Result<(), ElabError> {
        match step {
            PatternStep::Visit(pat, backing) => return self.visit(pat, backing),
            PatternStep::Pun(field) => {
                let slot = Some(self.take_slot());
                self.leaf(
                    RPatKind::Var(field.label.clone(), slot),
                    &field.label,
                    &field.label_span,
                    slot,
                );
            }
            PatternStep::Build(pat) => self.build(pat),
            PatternStep::BuildAs(pat, alias, slot) => {
                let inner = Box::new(self.patterns.pop().expect("the aliased pattern"));
                self.patterns.push(RPattern {
                    kind: RPatKind::As(inner, alias.to_string(), slot),
                    span: pat.span.clone(),
                });
            }
            PatternStep::EnterAlternative => self.next_slot = 0,
            PatternStep::LeaveAlternative => {
                let open = self.alternations.last_mut().expect("an open or-pattern");
                let bindings = self.bindings.split_off(open.outer_bindings);
                check_alternative_binds_once(&bindings)?;
                open.alternative_bindings.push(bindings);
            }
            PatternStep::BuildOr(pat, alternatives) => {
                let open = self.alternations.pop().expect("an open or-pattern");
                let resolved = self
                    .patterns
                    .split_off(self.patterns.len() - alternatives.len());
                let (mut pattern, bindings, next_slot, remaps) = merge_or_alternatives(
                    pat,
                    alternatives,
                    resolved,
                    open.alternative_bindings,
                    open.base_slot,
                )?;
                self.pending_remaps.push(remaps);
                if self.alternations.is_empty() {
                    apply_or_pattern_remaps(&mut pattern, &mut self.pending_remaps);
                }
                self.patterns.push(pattern);
                self.bindings.extend(bindings);
                self.next_slot = next_slot;
            }
        }
        Ok(())
    }

    /// A pattern without children. It occupies one matched position, so it
    /// makes one binding, which is anonymous when the pattern names nothing.
    fn leaf(&mut self, kind: RPatKind, name: &str, span: &Span, slot: Option<usize>) {
        self.patterns.push(RPattern {
            kind,
            span: span.clone(),
        });
        self.bindings.push(PatternBinding {
            name: name.to_string(),
            span: span.clone(),
            alias_slot: slot,
            is_as_alias: false,
        });
    }

    fn visit(&mut self, pat: &'a crate::ast::Pattern, backing: Backing) -> Result<(), ElabError> {
        match &pat.kind {
            PatKind::Wild | PatKind::Var(_) | PatKind::Literal(_) => {
                let position = self.take_slot();
                let slot = match backing {
                    Backing::Core => None,
                    Backing::Occurrence | Backing::Alternative => Some(position),
                };
                let (kind, name) = match &pat.kind {
                    PatKind::Var(name) => (RPatKind::Var(name.clone(), slot), name.as_str()),
                    // Like `_`, a literal binds no name but occupies the
                    // matched core column. Counting one anonymous position
                    // keeps outer de Bruijn references aligned with the
                    // method/literal-test binder.
                    PatKind::Literal(literal) => (RPatKind::Literal(literal.clone(), slot), "_"),
                    _ if matches!(backing, Backing::Alternative) => {
                        (RPatKind::Var("_".to_string(), slot), "_")
                    }
                    _ => (RPatKind::Wild, "_"),
                };
                self.leaf(kind, name, &pat.span, slot);
            }
            PatKind::Ctor(_, children) | PatKind::Tuple(children) => {
                self.steps.push(PatternStep::Build(pat));
                self.steps.extend(
                    children
                        .iter()
                        .rev()
                        .map(|child| PatternStep::Visit(child, backing)),
                );
            }
            PatKind::Record(fields) => {
                self.steps.push(PatternStep::Build(pat));
                self.steps
                    .extend(fields.iter().rev().map(|field| match &field.pattern {
                        Some(pattern) => PatternStep::Visit(pattern, Backing::Occurrence),
                        None => PatternStep::Pun(field),
                    }));
            }
            PatKind::As(inner, alias) => {
                let slot = self.take_slot();
                self.bindings.push(PatternBinding {
                    name: alias.clone(),
                    span: pat.span.clone(),
                    alias_slot: Some(slot),
                    is_as_alias: true,
                });
                self.steps.push(PatternStep::BuildAs(pat, alias, slot));
                self.steps.push(PatternStep::Visit(inner, backing));
            }
            PatKind::Or(alternatives) => {
                if alternatives.len() < 2 {
                    return Err(ElabError::Internal(
                        "resolved or-pattern must contain at least two alternatives".into(),
                    ));
                }
                self.alternations.push(OpenAlternation {
                    base_slot: self.next_slot,
                    outer_bindings: self.bindings.len(),
                    alternative_bindings: Vec::with_capacity(alternatives.len()),
                });
                self.steps.push(PatternStep::BuildOr(pat, alternatives));
                for alternative in alternatives.iter().rev() {
                    self.steps.extend([
                        PatternStep::LeaveAlternative,
                        PatternStep::Visit(alternative, Backing::Alternative),
                        PatternStep::EnterAlternative,
                    ]);
                }
            }
        }
        Ok(())
    }

    fn build(&mut self, pat: &crate::ast::Pattern) {
        let count = match &pat.kind {
            PatKind::Ctor(_, children) | PatKind::Tuple(children) => children.len(),
            PatKind::Record(fields) => fields.len(),
            _ => unreachable!("only a constructor, tuple or record has this build step"),
        };
        let children = self.patterns.split_off(self.patterns.len() - count);
        let kind = match &pat.kind {
            PatKind::Ctor(name, _) => RPatKind::Ctor(name.clone(), children),
            PatKind::Record(fields) => RPatKind::Record(
                fields
                    .iter()
                    .zip(children)
                    .map(|(field, pattern)| RRecordPatField {
                        label: field.label.clone(),
                        pattern,
                        label_span: field.label_span.clone(),
                    })
                    .collect(),
            ),
            _ => RPatKind::Tuple(children),
        };
        self.patterns.push(RPattern {
            kind,
            span: pat.span.clone(),
        });
    }
}

fn check_alternative_binds_once(bindings: &[PatternBinding]) -> Result<(), ElabError> {
    let mut seen = HashSet::new();
    for binding in bindings.iter().filter(|binding| binding.name != "_") {
        if !seen.insert(binding.name.as_str()) {
            return Err(ElabError::ParseError {
                msg: format!(
                    "or-pattern alternative binds '{}' more than once",
                    binding.name
                ),
                span: binding.span.clone(),
            });
        }
    }
    Ok(())
}

/// Give the alternatives of an or-pattern one shared slot for each name, from
/// `base_slot` on. Returns the first slot left unused as well, and for each
/// alternative the map from its own slots to the or-pattern's. The maps are
/// not applied here: the outermost or-pattern applies every map once.
#[allow(clippy::type_complexity)]
fn merge_or_alternatives(
    pat: &crate::ast::Pattern,
    alternatives: &[crate::ast::Pattern],
    resolved: Vec<RPattern>,
    mut alternative_bindings: Vec<Vec<PatternBinding>>,
    base_slot: usize,
) -> Result<
    (
        RPattern,
        Vec<PatternBinding>,
        usize,
        Vec<HashMap<usize, usize>>,
    ),
    ElabError,
> {
    let canonical = alternative_bindings[0]
        .iter()
        .filter(|binding| binding.name != "_")
        .cloned()
        .collect::<Vec<_>>();
    let canonical_names = canonical
        .iter()
        .map(|binding| binding.name.clone())
        .collect::<Vec<_>>();
    let canonical_set = canonical_names.iter().cloned().collect::<HashSet<_>>();
    for (index, bindings) in alternative_bindings.iter().enumerate().skip(1) {
        let names = bindings
            .iter()
            .filter(|binding| binding.name != "_")
            .map(|binding| binding.name.clone())
            .collect::<HashSet<_>>();
        if names != canonical_set {
            let mut expected = canonical_set.iter().cloned().collect::<Vec<_>>();
            let mut actual = names.into_iter().collect::<Vec<_>>();
            expected.sort();
            actual.sort();
            return Err(ElabError::ParseError {
                msg: format!(
                    "or-pattern alternatives must bind the same names; expected {:?}, found {:?}",
                    expected, actual
                ),
                span: alternatives[index].span.clone(),
            });
        }
    }

    let canonical_slots = canonical_names
        .iter()
        .enumerate()
        .map(|(index, name)| (name.clone(), base_slot + index))
        .collect::<HashMap<_, _>>();
    let mut fresh_slot = base_slot + canonical_slots.len();
    let mut wildcard_bindings = Vec::new();
    let mut remaps = Vec::with_capacity(alternative_bindings.len());
    for bindings in &mut alternative_bindings {
        let mut remap = HashMap::new();
        for binding in bindings.iter_mut() {
            let old = binding
                .alias_slot
                .expect("or-pattern alternatives resolve every binding through an occurrence slot");
            let new = if binding.name == "_" {
                let slot = fresh_slot;
                fresh_slot += 1;
                slot
            } else {
                canonical_slots[&binding.name]
            };
            remap.insert(old, new);
            binding.alias_slot = Some(new);
            if binding.name == "_" {
                wildcard_bindings.push(binding.clone());
            }
        }
        remaps.push(remap);
    }

    let mut bindings = canonical
        .into_iter()
        .map(|mut binding| {
            binding.alias_slot = Some(canonical_slots[&binding.name]);
            binding
        })
        .collect::<Vec<_>>();
    bindings.extend(wildcard_bindings);
    Ok((
        RPattern {
            kind: RPatKind::Or(resolved),
            span: pat.span.clone(),
        },
        bindings,
        fresh_slot,
        remaps,
    ))
}

/// Give every occurrence slot under the outermost or-pattern `root` its final
/// number, in one walk without native recursion. `pending` holds one entry per
/// or-pattern under `root`, `root` included, in merge order, which is
/// post-order. The walk takes a node before its children and its children
/// last to first, so it meets the or-patterns in reverse merge order and pops
/// each one's maps from the end. An alternative's slots reach final numbers
/// through its own map composed with every enclosing alternative's.
fn apply_or_pattern_remaps(root: &mut RPattern, pending: &mut Vec<Vec<HashMap<usize, usize>>>) {
    let mut maps: Vec<HashMap<usize, usize>> = Vec::new();
    let mut stack: Vec<(&mut RPattern, Option<usize>)> = vec![(root, None)];
    while let Some((pattern, map)) = stack.pop() {
        match &mut pattern.kind {
            RPatKind::Or(alternatives) => {
                let local = pending
                    .pop()
                    .expect("the slot maps of every merged or-pattern");
                assert_eq!(
                    local.len(),
                    alternatives.len(),
                    "one slot map per alternative"
                );
                for (alternative, local) in alternatives.iter_mut().zip(local) {
                    let composed = match map {
                        None => local,
                        Some(outer) => local
                            .into_iter()
                            .map(|(slot, middle)| (slot, maps[outer][&middle]))
                            .collect(),
                    };
                    maps.push(composed);
                    stack.push((alternative, Some(maps.len() - 1)));
                }
            }
            RPatKind::Ctor(_, fields)
            | RPatKind::CheckedCtor(_, _, fields)
            | RPatKind::Tuple(fields) => {
                stack.extend(fields.iter_mut().map(|field| (field, map)));
            }
            RPatKind::Record(fields) => {
                stack.extend(fields.iter_mut().map(|field| (&mut field.pattern, map)));
            }
            RPatKind::As(inner, _, slot) => {
                if let Some(map) = map {
                    *slot = maps[map][slot];
                }
                stack.push((inner, map));
            }
            RPatKind::Var(_, Some(slot)) | RPatKind::Literal(_, Some(slot)) => {
                if let Some(map) = map {
                    *slot = maps[map][slot];
                }
            }
            RPatKind::Wild | RPatKind::Var(_, None) | RPatKind::Literal(_, None) => {}
        }
    }
    assert!(
        pending.is_empty(),
        "every merged or-pattern lies under the outermost"
    );
}

#[cfg(test)]
mod depth_tests;
