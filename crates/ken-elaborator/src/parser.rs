//! V0/V1/L2 parser: token stream → surface AST (`32 §8`, `39 §5.2`,
//! `21 §6.1`, `34`).
//!
//! Recursive descent, with the open levels on a heap stack (see [`Frames`])
//! and no backtracking. A `(x :` is classified once its type has been read.
//! V1 additions: `space view`, `requires`/`ensures` contract clauses,
//! `{ x : A | φ }` refinement types, `prove` and `law` declarations, `old`.
//! L2 additions: `data D p₁…pₙ = C₁ τ… | C₂ τ…` sum types; `match e { … }`
//! pattern matching; `def T = A` surface definitions (alias/refinement,
//! was `type`); `T a b` type app.

use crate::ast::{
    BinOp, Binder, BoundaryKind, CapabilityDecl, ClassField, ConstructorSignature,
    ConstructorSignatureArg, CtorDecl, Decl, DefKeyword, EffectRowSyntax, ExplicitDataCtor, Expr,
    FieldPat, Fixity, FixityAssoc, InfixOperator, LetBinding, LiteralPat, MatchArm, NumLit,
    PatKind, Pattern, PropIntro, RecordExprField, SpaceCell, SpaceOperation, Type,
};
use crate::error::{ElabError, Span};
use crate::lexer::Token;
use crate::temporal::TemporalExpr;

/// The single parser-side view of an ordinary symbolic global name.
///
/// Generic `Operator` tokens retain their carried spelling. The six dedicated
/// notation tokens admitted by `31 §1c` collapse their ASCII/Unicode source
/// twins to one canonical glyph identity. No other fixed token is a name.
/// What a projection admits after its `.`, for BOTH categories.
///
/// ONE definition with two callers, deliberately. The two categories diverge,
/// and a divergence written as two independently hand-written guards is the
/// shape that drifts apart. Here the whole admitted set is enumerated once and
/// each call site decides by a `match` on this enum, so adding a token class
/// forces both sites to say what they do with it.
///
/// **Neither category's admitted set contains the other's** (`33 §6.3`,
/// `../50-stdlib/58b §1`):
///
/// ```text
///   spelling         expression position   type position
///   d.query            admitted              admitted
///   d.Query            REJECTED              admitted
///   d.1 / d.2          admitted              REJECTED
/// ```
///
/// **The expression side's uppercase rejection is an UNBUILT HALF, not a
/// reserved spelling.** `parse_atom_expr_base`'s `Ident` arm returns
/// `Expr::EVar` and never calls `parse_dotted` (which is reachable only from a
/// `ConId` start), so in expression position `d.Query` is claimed by no
/// production at all: it is not ambiguous, not reserved, and not deferred to a
/// competing reading. It stayed unbuilt because no consumer on
/// `LANG-TYPE-PROJECTION-SURFACE-FORM` reached it and widening it is a separate
/// reachable-surface change. **Close it when a consumer appears.**
///
/// The type side's positional rejection is the mirror image: `Term::Proj1` /
/// `Proj2` are already reachable positionally from expression position, and no
/// binding on that node spells one in a type.
#[derive(Debug)]
enum ProjectionFieldToken {
    /// A lowercase field name. Admitted in both categories.
    Ident(String),
    /// An uppercase field name -- `Membership`'s `Query` (`58b §1`).
    /// Admitted in type position only.
    ConId(String),
    /// `.1` / `.2`. Admitted in expression position only.
    Positional(u8),
}

/// Classify the token following a projection's `.`; `None` means the dot does
/// not begin a projection at all.
fn projection_field_token(token: &Token) -> Option<ProjectionFieldToken> {
    match token {
        Token::Ident(name) => Some(ProjectionFieldToken::Ident(name.clone())),
        Token::ConId(name) => Some(ProjectionFieldToken::ConId(name.clone())),
        Token::Nat(index @ (1 | 2)) => Some(ProjectionFieldToken::Positional(*index as u8)),
        _ => None,
    }
}

/// `ALL` is ordered by [`StartExclusion::index`], checked at compile time.
///
/// This is what keeps `index` load-bearing rather than dead: it exists to
/// force a compile error when a variant is added, and a tripwire nothing
/// consumes is just an unused function. Driven by `COUNT`, so it scales with
/// the enum instead of pinning three slots.
const _: () = {
    let mut slot = 0;
    while slot < StartExclusion::COUNT {
        assert!(StartExclusion::ALL[slot].index() == slot);
        slot += 1;
    }
};

/// Where an atom-start roster is being consulted.
///
/// The positions do not admit the same forms and do not apply the same
/// exclusions, so the classification is indexed by position rather than
/// duplicated per roster.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AtomPosition {
    /// Type-application argument position (`parse_ctor_decl`'s and
    /// `parse_type_app`'s `while` loops).
    Type,
    /// Pattern-application argument position (`can_start_atom_pat`).
    Pattern,
    /// Expression-application argument position (`continue_app_expr`).
    Expression,
}

/// A NEGATIVE start condition: a context in which a token that would otherwise
/// begin an atom is something else entirely.
///
/// **An atom-start test is not a function of `peek()`.** Both members below
/// look one token ahead, and both exist to stop a type-application `while`
/// loop from swallowing input that belongs to the enclosing construct. They
/// are refusals, not omissions from the admitted set: the token genuinely can
/// start an atom elsewhere, which is exactly why a roster cannot express them.
///
/// **Exhaustively matched (no `_ =>`), so a new exclusion is a compile error
/// in every classifier below — and [`Self::ALL`] is a hand-written iteration
/// source that the compiler does NOT tie to the variant set.** The two claims
/// are different and only the first is enforced by matching:
///
/// ```text
/// add Third, add its arms, leave COUNT and ALL alone
///   -> COMPILES. Third is never consulted.       NOT caught -- the residual
/// bump COUNT without extending ALL, or the reverse
///   -> array-length compile error                caught
/// ```
///
/// [`Self::COUNT`] closes the common half of that: bumping the variant set
/// without extending `ALL` is an array-length error, and `COUNT` sits beside
/// `ALL` so extending one prompts the other. **The residual is named rather
/// than papered over: a variant added with an [`Self::index`] arm but no
/// `COUNT` bump still slips, and only a derive macro closes that.** Stated
/// because an overclaiming comment is exactly what stops the next reader
/// checking — a new exclusion never reaching `atom_start_exclusion` is
/// fail-open in type parsing, which is the defect this enum exists to close.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StartExclusion {
    /// `visits [E]` -- an effect-row annotation, not a type argument.
    EffectRowAnnotation,
    /// `eqn :` -- a contextual modifier of the enclosing `match`, not an
    /// application argument to its scrutinee.
    MatchEquationBinder,
    /// `proof` opening an ATTACHED-PROOF DECLARATION, not an argument.
    ///
    /// **Unconditional, and peek-only.** `proof` is both a declaration keyword
    /// and an atom starter, and Ken has NO DECLARATION TERMINATOR: a
    /// declaration's extent ends exactly where its body expression stops, so
    /// this roster's COMPLEMENT is the declaration separator. Admitting
    /// `proof` in argument position therefore makes the preceding
    /// declaration's body swallow the next declaration -- measured, and
    /// silent.
    ///
    /// `32 §3`'s erratum settles the contract flatly, with no depth
    /// qualifier: *"as an argument the atom must be grouped; `f proof p for s`
    /// does not parse; write `f (proof p for s)`."* The grouped spelling
    /// already parses through the grouping arm and needs no code.
    ///
    /// **Why this is a stated EXCLUSION and not merely an absent roster
    /// entry.** Absence is an omission and omissions drift -- that is the
    /// defect this whole node exists to close, measured four times over in
    /// `§1a`. A member here says the refusal is INTENDED, carries its reason,
    /// and makes a future widening a deliberate act rather than an accident.
    /// Same discipline `KwIf` needs under AC-3: refused by the classification,
    /// not by a hand-written case.
    ///
    /// **An earlier ruling admitted `proof` at bracket depth > 0** and I built
    /// it: a precomputed depth vector, chosen over a maintained counter
    /// because that would have to be right at 29 openers and 30 closers and
    /// desyncs at this parser's one backtrack site. The erratum superseded it,
    /// and unconditional is strictly better -- there is no counter to miss an
    /// increment of, so the fail-open direction does not exist.
    ProofSelector,
    /// `{` opening a `match`'s ARM BLOCK, not a record-literal argument.
    ///
    /// Filed as an exclusion on the mechanism's own two-layer terms:
    /// `Token::LBrace` is in `can_start_atom_expr`'s admitted set and this
    /// subtracts occurrences of it, structurally identical to `BinderName`
    /// subtracting `Ident`. The tempting reading -- that the other members are
    /// vetoes while this one disambiguates two forms -- does not separate it:
    /// every member here disambiguates occurrences of a token that can start
    /// an atom.
    ///
    /// **What DOES distinguish it is reach, and reach is not a filing
    /// criterion.** The others decide at the boundary, `peek()` plus
    /// `lookahead(1)`. This one reads INSIDE the candidate atom, unbounded,
    /// carrying its own depth model. A SECOND member needing an unbounded scan
    /// is the signal that this two-layer design is wrong; one is not.
    BraceOpensMatchArms,
    /// `as` -- an AS-PATTERN ALIAS keyword, not a pattern argument.
    ///
    /// Found by AC-6's derivation, and it is why "the pattern rosters are
    /// clean" needs a qualifier: `can_start_pattern` is indeed a flat
    /// `matches!` with no guards, but `can_start_atom_pat` -- the OTHER
    /// pattern roster -- carried this exclusion inline at its own definition.
    /// Same shape as the type side's two, in a third function.
    AsAlias,
    /// `if` opening an IF-EXPRESSION, not an application argument.
    ///
    /// **AC-3: refused BY THE CLASSIFICATION, not by a hand-written case.**
    /// Before this, `if` was refused by ABSENCE from `can_start_atom_expr`'s
    /// `matches!` plus one hand-written `if matches!(peek(), KwIf)` in the
    /// argument loop that supplied the diagnostic. The refusal was correct and
    /// its REASON lived nowhere the classification could state it.
    ///
    /// The same argument [`Self::ProofSelector`] makes applies here and that
    /// member's doc names this one in terms: absence is an omission and
    /// omissions drift. A member says the refusal is INTENDED and carries its
    /// reason, so a future widening is a deliberate act.
    ///
    /// **`if` REMAINS AN ATOM IN HEAD POSITION** -- `const k = if c then a
    /// else b` parses, and `parse_atom_expr_base` keeps its `KwIf` arm. That
    /// is why this is an EXCLUSION and not a removed roster entry: the
    /// exclusion layer is position-keyed ([`Self::applies_in`]) and the head
    /// call site does not consult the roster at all. Refusing the token
    /// outright would break a live form.
    IfExpression,
    /// An OPERATOR NAME in argument position -- an infix operator, not an
    /// argument.
    ///
    /// **AC-4's premise, restated as a stated refusal instead of an
    /// omission.** `parse_atom_expr_base`'s operator arm reasons FROM this
    /// roster being narrow: *"an operator is only ever seen here when an
    /// expression STARTS with it."* That held because the hand-written
    /// `matches!` happened not to list operator tokens -- but the arm exists,
    /// so a roster DERIVED from the form set lists them, and the premise would
    /// have gone false as a side effect of deriving the roster.
    ///
    /// `32 §3` is position-keyed in terms: an ungrouped `operator_name` is
    /// admitted only as an `operator_prefix` HEAD with at least one following
    /// atom. So this is the same shape as [`Self::IfExpression`] -- a live head
    /// form, refused as an argument -- and not a new kind of thing.
    ///
    /// **It YIELDS, and that is not a free choice.** `a <+> b` reaches this
    /// with `<+>` at the cursor and the infix path must get it; speaking here
    /// would turn every infix expression into a parse error. The
    /// `refuses()` string exists for a control to NAME the refusal, not for a
    /// diagnostic.
    ///
    /// **YIELD IS UNIFORMLY RIGHT BECAUSE THE TWO SETS SHARE AN AUTHORITY, not
    /// because a sample agreed.** A categorical exclusion hides exactly one
    /// hazard -- an admitted token that is NOT a legal infix continuation,
    /// where stopping the loop defers the real error to a worse place. There
    /// cannot be one here: this predicate is `canonical_operator_name(..)
    /// .is_some()`, and `continue_infix_expr` decides whether to
    /// continue by calling the SAME function (`other => match
    /// canonical_operator_name(&other) { Some(..) => user operator, None =>
    /// break }`). The admitted set and the infix-continuable set are one set
    /// written once. Asked by the Architect (`evt_5yyddp3cam1bd`);
    /// `ac_infix_path_untouched` carries the empirical complement over all
    /// seven tokens.
    OperatorName,
    /// `‖` CLOSING a truncation body, not opening a nested one.
    ///
    /// **The one CONDITIONAL roster membership, and the only member here whose
    /// trigger is parser STATE rather than lookahead.** `‖A‖` uses the same
    /// token both sides, so inside a body the bar is the closer; admitting it
    /// as an atom start lets a type- or expression-application loop consume the
    /// terminator and run off the end of the construct.
    ///
    /// **It governs TWO positions**, which no other member does, and for a
    /// reason of substance: `TruncBar` is position-polymorphic -- it has a
    /// parse arm in both `parse_atom_expr_base` and `enter_type_atom` -- so one
    /// token crossing one roster moved two independently-measured AC-0 rows.
    ///
    /// **Why an exclusion rather than a condition on the form's `admits`.**
    /// `admits` is consulted by the roster AND by dispatch, and only the roster
    /// is depth-sensitive: a nested `‖‖x‖‖` reaches `parse_atom_expr_base` at
    /// depth 1 and must find the arm. Measured -- folding the condition into
    /// `ExprAtomForm::Truncation::admits` compiles, derives a byte-identical
    /// roster, and rejects `‖‖x‖‖` in both positions.
    TruncationBodyCloser,
    /// `x :` -- a BINDER NAME, not a type argument.
    ///
    /// The load-bearing one. `can_start_atom_type` feeds two `while` loops
    /// that collect type-application arguments; without this, `(x : T)` offers
    /// `x` to the loop as another atom argument and the binder is consumed.
    BinderName,
}

impl StartExclusion {
    /// The number of exclusions. Kept beside [`Self::ALL`] so the array's
    /// length is checked against it rather than maintained independently.
    const COUNT: usize = 9;

    /// The iteration source `atom_start_exclusion` consults.
    const ALL: [Self; Self::COUNT] = [
        Self::EffectRowAnnotation,
        Self::MatchEquationBinder,
        Self::ProofSelector,
        Self::BraceOpensMatchArms,
        Self::AsAlias,
        Self::IfExpression,
        Self::OperatorName,
        Self::TruncationBodyCloser,
        Self::BinderName,
    ];

    /// Exhaustive, no `_ =>`: a new variant forces an arm here, and the arm
    /// sits next to [`Self::COUNT`] so extending one prompts the other.
    const fn index(self) -> usize {
        match self {
            Self::EffectRowAnnotation => 0,
            Self::MatchEquationBinder => 1,
            Self::ProofSelector => 2,
            Self::BraceOpensMatchArms => 3,
            Self::AsAlias => 4,
            Self::IfExpression => 5,
            Self::OperatorName => 6,
            Self::TruncationBodyCloser => 7,
            Self::BinderName => 8,
        }
    }

    /// Positions this exclusion governs.
    fn applies_in(self, position: AtomPosition) -> bool {
        match self {
            // Governs two positions. The TYPE membership is measured; the
            // EXPRESSION one is NOT -- restricting this to `Type` alone reds
            // nothing in any suite, and I could not construct a fixture that
            // reaches `continue_app_expr` with `visits [` ahead of it. It
            // stays because the inline break it replaced lived in that loop,
            // so removing it would change behaviour on an input I cannot
            // exhibit. Flagged rather than left to read as reviewed.
            Self::EffectRowAnnotation => {
                matches!(position, AtomPosition::Type | AtomPosition::Expression)
            }
            Self::BinderName => matches!(position, AtomPosition::Type),
            Self::TruncationBodyCloser => {
                matches!(position, AtomPosition::Type | AtomPosition::Expression)
            }
            Self::AsAlias => matches!(position, AtomPosition::Pattern),
            Self::MatchEquationBinder
            | Self::ProofSelector
            | Self::BraceOpensMatchArms
            | Self::IfExpression
            | Self::OperatorName => matches!(position, AtomPosition::Expression),
        }
    }

    /// Does this exclusion hold at the cursor?
    fn holds_at(self, parser: &Parser) -> bool {
        match self {
            Self::EffectRowAnnotation => {
                matches!(parser.peek(), Token::Ident(name) if name == "visits")
                    && matches!(parser.lookahead(1), Token::LBracket)
            }
            Self::AsAlias => parser.is_contextual_ident("as"),
            Self::MatchEquationBinder => {
                parser.is_contextual_ident("eqn") && matches!(parser.lookahead(1), Token::Colon)
            }
            Self::ProofSelector => matches!(parser.peek(), Token::KwProof),
            Self::IfExpression => matches!(parser.peek(), Token::KwIf),
            Self::OperatorName => canonical_operator_name(parser.peek()).is_some(),
            Self::TruncationBodyCloser => {
                matches!(parser.peek(), Token::TruncBar) && parser.truncation_depth > 0
            }
            Self::BraceOpensMatchArms => parser.brace_starts_match_arms(),
            Self::BinderName => {
                matches!(parser.peek(), Token::Ident(_) | Token::ConId(_))
                    && matches!(parser.lookahead(1), Token::Colon)
            }
        }
    }

    /// A PARSER POSITIONED so this exclusion holds -- tokens AND state.
    ///
    /// **Exhaustive, no `_ =>`, so a NEW MEMBER IS A COMPILE ERROR HERE** --
    /// the same device the operator-premise roster uses over `Token`, applied
    /// to the member set. Without it the closure test hand-enumerates members
    /// and a member added tomorrow gets no coverage while the test's name says
    /// otherwise.
    ///
    /// **It returns a PARSER and not a token vector, and that is what keeps the
    /// closure honest.** [`Self::TruncationBodyCloser`] holds at
    /// `truncation_depth > 0` and at no token; under the old signature its row
    /// could only ever be built at depth 0, where the exclusion does not fire
    /// -- so the row would assert the roster REFUSES a bar it correctly ADMITS,
    /// and the only available repairs are to skip the member or to weaken the
    /// assertion. A fixture that cannot reach its own trigger is not a row.
    /// The caller asserts [`Self::holds_at`] on what comes back, which is the
    /// positive control for exactly that.
    #[cfg(test)]
    fn fixture_parser(self) -> Parser {
        fn positioned(tokens: Vec<Token>) -> Parser {
            let mut spanned: Vec<(Token, Span)> = tokens
                .into_iter()
                .enumerate()
                .map(|(i, token)| (token, Span::new(i, i + 1)))
                .collect();
            spanned.push((Token::Eof, Span::new(99, 99)));
            Parser::new(spanned, String::new())
        }
        match self {
            Self::EffectRowAnnotation => {
                positioned(vec![Token::Ident("visits".to_string()), Token::LBracket])
            }
            Self::MatchEquationBinder => {
                positioned(vec![Token::Ident("eqn".to_string()), Token::Colon])
            }
            Self::ProofSelector => positioned(vec![Token::KwProof]),
            Self::BraceOpensMatchArms => positioned(vec![
                Token::LBrace,
                Token::Ident("x".to_string()),
                Token::MapsTo,
                Token::Ident("y".to_string()),
                Token::RBrace,
            ]),
            Self::AsAlias => positioned(vec![Token::Ident("as".to_string())]),
            Self::IfExpression => positioned(vec![Token::KwIf]),
            Self::OperatorName => positioned(vec![Token::Operator("<+>".to_string())]),
            // The ONLY member whose trigger is parser STATE. Its tokens are a
            // bare bar, which at depth 0 is a perfectly good atom START -- the
            // depth is the whole trigger, so this arm is the reason the
            // signature is a `Parser`.
            Self::TruncationBodyCloser => {
                let mut parser = positioned(vec![Token::TruncBar]);
                parser.truncation_depth = 1;
                parser
            }
            Self::BinderName => positioned(vec![Token::Ident("x".to_string()), Token::Colon]),
        }
    }

    /// The construct this exclusion keeps out of an argument position, named so
    /// a control can state which refusal it is exercising rather than only
    /// that something was refused.
    ///
    /// **No longer `#[cfg(test)]`.** AC-3 needs the refusal's REASON to reach a
    /// production diagnostic, and a test-gated method cannot supply one. Note
    /// what that does to the dead-code census: this method had zero callers and
    /// the warning it carried disappears here because it acquired one, which is
    /// CLOSED. Had it disappeared because the item became externally reachable,
    /// that would be EXEMPT and would mean nothing.
    fn refuses(self) -> &'static str {
        match self {
            Self::EffectRowAnnotation => "an effect-row annotation",
            Self::AsAlias => "an as-pattern alias",
            Self::MatchEquationBinder => "a match equation binder",
            Self::ProofSelector => "an attached-proof declaration",
            Self::BraceOpensMatchArms => "a match arm block",
            Self::IfExpression => "an `if` expression",
            Self::OperatorName => "an operator name",
            Self::TruncationBodyCloser => "a truncation terminator",
            Self::BinderName => "a binder name",
        }
    }

    /// The diagnostic to raise AFFIRMATIVELY when this exclusion stops the
    /// application-argument loop, or `None` to stop QUIETLY.
    ///
    /// **The two are not interchangeable and the choice is per-member.** Ken
    /// has no declaration terminator, so this roster's complement IS the
    /// declaration separator: for most members the token legitimately begins
    /// the NEXT DECLARATION, and the loop must yield so the declaration parser
    /// can speak. Raising there would turn a correct declaration boundary into
    /// a parse error.
    ///
    /// [`Self::IfExpression`] is the one that must speak. `if` never starts a
    /// declaration, so a bare `break` leaves its token to be reported as a
    /// stray by whatever production runs next -- at the SAME COORDINATE, which
    /// is why a span assertion cannot tell the two apart and
    /// `lang_application_atom_if_rejection.rs` asserts the PRODUCER instead.
    ///
    /// **`None` IS CONSULTED, NOT DECORATIVE -- measured at `7cb535be5`, both
    /// outcomes producible.** Giving [`Self::ProofSelector`] a
    /// distinctly-marked `Some(...)` and feeding the two inputs below puts the
    /// marker at both coordinates:
    ///
    /// ```text
    /// const k : Int = f proof p for s    marker at byte 18   argument position
    /// fn s .. = x / proof p for s ..     marker at byte 25   the NEXT DECLARATION
    /// ```
    ///
    /// The first says the arm is wired. **The second is why the answer must be
    /// yield**: flipping it turns an ordinary two-declaration program into a
    /// parse error at the `proof` that opens the second one -- this node's
    /// opening hazard reproduced from the other side, not by admitting the
    /// token to the roster but by letting the loop speak about it. Pinned by
    /// `a_declaration_beginning_with_proof_terminates_the_previous_declarations_body`.
    ///
    /// Exhaustive, no `_ =>`: a new exclusion must decide which it is.
    fn argument_diagnostic(self) -> Option<String> {
        match self {
            Self::IfExpression => Some(format!(
                "{} is not an application_atom: group it as \
                 `(if ... then ... else ...)` to pass it as an argument",
                self.refuses()
            )),
            Self::EffectRowAnnotation
            | Self::MatchEquationBinder
            | Self::ProofSelector
            | Self::BraceOpensMatchArms
            | Self::AsAlias
            | Self::OperatorName
            | Self::TruncationBodyCloser
            | Self::BinderName => None,
        }
    }
}

/// The eight literal tokens, enumerated ONCE, with the payload each carries.
///
/// **This closes the residual both form enums disclosed, and the fix is a
/// shared LIST rather than a better gate because the disclosure was
/// ONE-SIDED.** Before this the eight tokens were written out FOUR times --
/// `ExprAtomForm::Literal::admits`, `PatternAtomForm::Literal::admits`,
/// `parse_literal_expr` and `parse_literal_pattern` -- four hand-maintained
/// lists agreeing by discipline, one function below the dispatch that exists to
/// make exactly that impossible. Each parse had a fail-closed `_ =>` arm, and
/// naming that arm as the safeguard was the mistake:
///
/// ```text
/// admits gains a token the parse lacks   -> `_ =>` fires, NAMED     detected
/// a parse gains a token admits lacks     -> the arm is UNREACHABLE  SILENT
/// ```
///
/// The silent direction is the one the whole classification exists to close,
/// and it survived here. Deriving all four sites from this map REMOVES the
/// direction instead of detecting it: add a ninth token here and both rosters
/// admit it and both parses build it; add it anywhere else and there is
/// nowhere else.
///
/// **The payload type is [`LiteralPat`] and its name is now wrong.** It carries
/// exactly the four surface-literal shapes and this function serves both
/// positions, so expression code now names a type spelled `...Pat`. Renaming it
/// is 26 occurrences across three modules and is not this candidate's; the
/// mismatch is recorded here rather than hidden behind a type alias, because an
/// alias would break `grep LiteralPat` for whoever does rename it.
fn surface_literal_at(token: &Token) -> Option<LiteralPat> {
    // MATCH ON THE REFERENCE, AND CLONE ONLY IN THE ARMS THAT NEED IT. This is
    // not a style preference and `match token.clone()` is not an equivalent
    // spelling of it.
    //
    // This function is now the `Literal` arm of BOTH rosters' `admits`, and
    // `Literal` is first in `PatternAtomForm::ALL` -- so `at` calls it on every
    // `can_start_pattern` and every `can_start_atom_pat`, including each
    // iteration of the pattern-application loop. Discriminating on a clone
    // would heap-allocate a full copy of the current token on the COMMON
    // NON-LITERAL path -- `Ident` and `ConId` are the two commonest tokens
    // reaching it and both carry a `String`, as does `Operator` -- which the
    // `matches!` this replaced did for free. Matching the reference allocates
    // nothing there, and on the literal path clones the payload once instead of
    // the token and then the payload.
    //
    // **Nothing tests this and the comment is the only thing holding it.** It
    // is an allocation property, not a behavioural one, so it survives every
    // green suite in both spellings; the repo has no benchmark harness to pin
    // it in. Stated plainly rather than left for a future reader to "simplify"
    // back -- the shape reads as redundant precisely because the cost is
    // invisible.
    Some(match token {
        Token::Nat(value) => LiteralPat::Numeric(NumLit::Int((*value).into())),
        Token::IntLit(value) => LiteralPat::Numeric(NumLit::Int(value.clone())),
        Token::FloatLit(value) => LiteralPat::Numeric(NumLit::Float(*value)),
        Token::DecimalLit(coeff, exp) => LiteralPat::Numeric(NumLit::Decimal(coeff.clone(), *exp)),
        Token::Float32Lit(value) => LiteralPat::Numeric(NumLit::Float32(*value)),
        Token::Str(value) => LiteralPat::String(value.clone()),
        Token::CharLit(value) => LiteralPat::Char(*value),
        Token::ByteStr(value) => LiteralPat::Bytes(value.clone()),
        _ => return None,
    })
}

fn canonical_operator_name(token: &Token) -> Option<&str> {
    match token {
        Token::Operator(name) => Some(name.as_str()),
        Token::Le => Some("≤"),
        Token::Ge => Some("≥"),
        Token::Ne => Some("≠"),
        Token::And => Some("∧"),
        Token::Or => Some("∨"),
        Token::Member => Some("∈"),
        _ => None,
    }
}

/// One classification per atom-start ROSTER, and the ONLY way into a parse arm.
///
/// **AC-10: adding a roster is not free.** Before this, the three rosters were
/// three hand-written predicates that happened to look alike, and nothing
/// stopped a fourth from being written as a bare `matches!` over `peek()` --
/// which is how the two this node repairs came to drift apart in the first
/// place. A roster is now a `impl AtomFormRoster for <SomeForm>`: you cannot
/// write one without naming its POSITION (so the exclusion layer reaches it)
/// and enumerating its FORMS (so every parse arm is paired with a start test).
///
/// **The position lives on the roster, not at the call site.** Applying the
/// exclusions used to be a per-CALLER obligation and a per-caller obligation is
/// discharged by whoever remembers; [`Parser::can_start_atom`] now applies
/// `POSITION`'s exclusions for every roster by construction. That closure is
/// over CONSUMERS, and it is a different property from AC-1's closure over
/// forms -- both are needed and neither implies the other.
///
/// **[`Self::admits`] takes the PARSER, not a `&Token`, and the REASON is
/// narrower than it looks.** The expression side's multi-word selectors
/// (`recursive result for xs`) are four ordinary `Ident` tokens in sequence, so
/// no predicate over `peek()` can recognize them. **That is what killed this
/// node's first proposed repair** -- a `Token`-total function maps `Ident(_)`
/// to "atom" and is finished, so the closure property held for token-keyed
/// forms and silently failed for contextual ones.
///
/// **`TruncBar`'s depth condition looks like a second reason and is NOT one.**
/// It is a property of the POSITION, not of the form, and it lives in
/// [`StartExclusion::TruncationBodyCloser`] -- see that member for the
/// measurement. Every `admits` arm in every roster here is a pure function of
/// the token stream ahead of the cursor; none reads parser state. The parameter
/// is a `&Parser` because lookahead needs one.
///
/// **THE INVARIANT, AND IT IS WHAT MAKES "IS ANOTHER EXCLUSION SCOPE CREEP?"
/// STOP BEING A JUDGMENT CALL:**
///
/// ```text
/// roster  =  dispatch set  MINUS  StartExclusion
/// ```
///
/// A form is dispatchable because a parse arm exists for it; it is admissible
/// because an argument position may START with it. Those are different
/// questions and the expression side answers them differently three times
/// (`if`, `proof`, an operator name). **So [`StartExclusion`] is not a bag of
/// special cases -- it is the DIFFERENCE between two sets**, and a member is
/// warranted exactly when a form is dispatchable and not admissible. Stated at
/// the Architect's direction (`evt_5yyddp3cam1bd`), who unified the two
/// findings this candidate reported into that one sentence.
///
/// [`Parser::can_start_atom`] is the equation, so a test of the equation would
/// be green by construction. What is NOT definitional is which side each form
/// sits on: `the_expression_partition_is_the_form_set_minus_the_exclusions`
/// pins that as an exhaustive ledger.
///
/// **[`Self::at`] returns the FIRST admitting form, so the ORDER of
/// [`Self::FORMS`] is a correctness property wherever two forms can admit one
/// token.** On the expression side they do, deliberately: `recursive result
/// for` and an ordinary variable both start at `Token::Ident(_)`, and the
/// contextual forms are listed first because the specific must shadow the
/// general, never the reverse. [`Self::fixture`] is what makes that auditable
/// -- every form must be reachable THROUGH `at`, in `FORMS`'s actual order, or
/// its parse arm is dead.
trait AtomFormRoster: Copy + PartialEq + std::fmt::Debug + Sized + 'static {
    /// The position whose [`StartExclusion`] members govern this roster.
    const POSITION: AtomPosition;

    /// Every form, in the order [`Self::at`] consults them. Each impl points
    /// this at its own inherent `ALL`, whose array length is tied to a `COUNT`
    /// beside it.
    const FORMS: &'static [Self];

    /// Does this form's start condition hold at the cursor?
    ///
    /// Position is NOT a parameter: it is carried by the exclusion layer
    /// ([`Parser::atom_start_exclusion`]), exactly as it is for
    /// [`StartExclusion`], whose [`StartExclusion::holds_at`] is likewise
    /// position-agnostic.
    fn admits(self, parser: &Parser) -> bool;

    /// A token sequence this form admits, used to prove it is reachable
    /// through [`Self::at`] rather than merely present in [`Self::FORMS`].
    ///
    /// **Exhaustive in every impl, no `_ =>`, so a new form is a compile error
    /// here** -- the same device [`StartExclusion::fixture`] uses over the
    /// member set.
    #[cfg(test)]
    fn fixture(self) -> Vec<Token>;

    /// The form admitted at the cursor, if any. **The only way into a parse
    /// arm**, which is what makes the pairing structural.
    fn at(parser: &Parser) -> Option<Self> {
        Self::FORMS.iter().copied().find(|form| form.admits(parser))
    }
}

/// The atom forms of PATTERN position, as ONE classification.
///
/// **AC-1: adding an atom form must be impossible without its start test and
/// its parse moving together.** Before this, the pairing was two
/// hand-maintained lists -- `can_start_pattern`'s twelve tokens and
/// `enter_pattern_atom`'s twelve arms -- that AGREED BY DISCIPLINE. A census
/// read `12 vs 12, none, both directions`, which records that a human copied
/// carefully once; nothing made them move together.
///
/// **The count collapses to FIVE, not twelve**: the eight literal tokens
/// already shared one roster group AND one parse arm, so the apparent
/// twelve-way pairing was five forms all along.
///
/// **THE TWO FAILURE DIRECTIONS ARE ASYMMETRIC, and only one of them is
/// silent.** That is what this closes:
///
/// ```text
/// roster admits, parser lacks an arm
///   -> a misattributed parse error               LOUD, someone sees it
/// parser has an arm, roster refuses
///   -> an UNREACHABLE arm, nothing reds          SILENT, until someone
///                                                happens to test it
/// ```
///
/// Dispatch over this enum closes the silent direction **by construction**:
/// reaching an arm REQUIRES [`Self::admits`] to have said yes, because
/// [`Self::at`] is the only way in. That is the acceptance property -- not
/// arm-count matching, which is the instrument that recorded `12 vs 12` while
/// enforcing nothing.
///
/// **[`Self::admits`] takes the PARSER, not a `&Token`, and the reason this
/// comment originally gave was REFUTED by the extension it anticipated.** It
/// said `can_start_atom_expr` had exactly one member conditional on parser
/// state -- `TruncBar` at `truncation_depth == 0` -- and that the parser
/// parameter was there for it. Building [`ExprAtomForm`] measured that folding
/// the depth test into `admits` BREAKS nested `‖‖x‖‖`: the condition belongs to
/// the position, not to the form, and it now lives in
/// [`StartExclusion::TruncationBodyCloser`].
///
/// The signature is still right and the surviving reason is the one that
/// mattered: the expression side's four-token contextual selectors cannot be
/// recognized from `peek()` at all. [`StartExclusion::holds_at`] is the
/// precedent for both.
///
/// **WHAT THIS DOES NOT CATCH.** The exhaustive `match` in [`Self::admits`]
/// ties an arm to every variant -- and [`Self::ALL`] is a hand-written
/// iteration source that the compiler does NOT tie to the variant set. The two
/// claims are different and only the first is enforced by matching:
///
/// ```text
/// add Sixth, add its arms, leave COUNT and ALL alone
///   -> COMPILES. Sixth is never consulted.       NOT caught -- the residual
/// bump COUNT without extending ALL, or the reverse
///   -> array-length compile error                caught
/// ```
///
/// [`Self::COUNT`] closes the common half of that: bumping the variant set
/// without extending `ALL` is an array-length error, and `COUNT` sits beside
/// `ALL` so extending one prompts the other. **The residual is named rather
/// than papered over: a variant added with an [`Self::admits`] arm but no
/// `COUNT` bump still slips, and only a derive macro closes that.** Stated
/// because an overclaiming comment is exactly what stops the next reader
/// checking -- a new form never reaching [`Self::at`] is an unreachable parse
/// arm, which is the silent direction this enum exists to close.
///
/// **THE LARGER RESIDUAL THIS BLOCK USED TO DISCLOSE IS NOW CLOSED.** It read:
/// [`Self::Literal`] hand-lists eight tokens and `parse_literal_pattern`
/// hand-lists the same eight, two hand-maintained lists agreeing by discipline
/// -- verbatim the defect this enum exists to close, surviving at eight of the
/// twelve tokens, one function below the dispatch. **It was correct, and it
/// named the likely edit**: a language gains literal kinds far more often than
/// it gains atom shapes, so the unguarded axis was the one that would move.
///
/// Both sides now derive from [`surface_literal_at`], and the expression side's
/// four payload arms are exhaustive over [`LiteralPat`]. The eight tokens are
/// enumerated once and the four payloads are tied by matching, so neither
/// direction of that drift is representable.
///
/// **What is left is `COUNT`/`ALL`, above, and that is now the whole bound.**
/// The old disclosure warned that naming only the `COUNT`/`ALL` residual would
/// fail in the ADMITTING direction -- a reader finds one named gap and infers
/// the rest is closed. That warning is retired on its own terms rather than by
/// being deleted: the gap it pointed at was measured, closed, and the closure
/// is named here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PatternAtomForm {
    /// The eight literal tokens. One roster group, one parse arm, already.
    Literal,
    /// `Token::Ident` -- a binder, or `_` for the wildcard.
    Var,
    /// `Token::ConId` -- a nullary constructor at atom level.
    Ctor,
    /// `Token::LParen` -- grouping, and tuples.
    Paren,
    /// `Token::LBrace` -- a record pattern.
    Record,
}

impl PatternAtomForm {
    const COUNT: usize = 5;

    const ALL: [Self; Self::COUNT] = [
        Self::Literal,
        Self::Var,
        Self::Ctor,
        Self::Paren,
        Self::Record,
    ];
}

impl AtomFormRoster for PatternAtomForm {
    const POSITION: AtomPosition = AtomPosition::Pattern;
    const FORMS: &'static [Self] = &Self::ALL;

    fn admits(self, parser: &Parser) -> bool {
        match self {
            Self::Literal => surface_literal_at(parser.peek()).is_some(),
            Self::Var => matches!(parser.peek(), Token::Ident(_)),
            Self::Ctor => matches!(parser.peek(), Token::ConId(_)),
            Self::Paren => matches!(parser.peek(), Token::LParen),
            Self::Record => matches!(parser.peek(), Token::LBrace),
        }
    }

    #[cfg(test)]
    fn fixture(self) -> Vec<Token> {
        match self {
            Self::Literal => vec![Token::Nat(0)],
            Self::Var => vec![Token::Ident("x".to_string())],
            Self::Ctor => vec![Token::ConId("C".to_string())],
            Self::Paren => vec![Token::LParen],
            Self::Record => vec![Token::LBrace],
        }
    }
}

/// Does a CONTEXTUAL multi-word selector begin at the cursor?
///
/// `32 §3:406`: *"Each four-word sequence is contextual... its words remain
/// ordinary identifier tokens."* So the recognizer is a four-token lookahead
/// over `Ident`s and **there is no token a roster could have listed for it** --
/// these forms clear `can_start_atom_expr` today only because `Token::Ident(_)`
/// is already in it for ordinary variables. They ride in by accident, and
/// nothing in the roster knows they exist. That is what this classification
/// changes.
fn contextual_selector_at(parser: &Parser, first: &str, second: &str, joiner: &str) -> bool {
    matches!(parser.peek(), Token::Ident(word) if word == first)
        && matches!(parser.lookahead(1), Token::Ident(word) if word == second)
        && matches!(parser.lookahead(2), Token::Ident(word) if word == joiner)
        && matches!(parser.lookahead(3), Token::Ident(_))
}

/// The atom forms of EXPRESSION position, as ONE classification.
///
/// **THIS IS AC-1'S CONTEXTUAL HALF, and it is the half that killed the node's
/// first proposed repair.** A `Token`-total classification maps `Ident(_)` to
/// "atom" and is finished; it cannot separate `recursive result for xs` from a
/// variable named `recursive`. Three of the fourteen forms below are recognized
/// by a four-token lookahead and by nothing else, so they are invisible to any
/// predicate over `peek()` -- which is why [`AtomFormRoster::admits`] takes the
/// parser.
///
/// **THE ORDER OF [`Self::ALL`] IS A CORRECTNESS PROPERTY HERE, and it was not
/// on the pattern side.** [`AtomFormRoster::at`] returns the FIRST admitting
/// form, and the three contextual forms overlap [`Self::Var`] on
/// `Token::Ident(_)` **deliberately** -- the specific must shadow the general.
/// Reverse two entries and the contextual arm becomes unreachable while every
/// existing test stays green, because `recursive result for xs` would then
/// parse as the variable `recursive` applied to three arguments. That is the
/// SILENT direction, and `every_form_is_reachable_through_at` is what reports
/// it: a form is proven reachable through `at` in `ALL`'s actual order, never
/// merely present in the array.
///
/// **NOT EVERY FORM IS A ROSTER ADMISSION, and conflating the two is how `if`
/// came to be refused by ABSENCE.** A form says *"this is an atom shape and
/// here is its parse"*; the roster answers *"may an atom START here, in THIS
/// position?"*, which is the form set MINUS the [`StartExclusion`] members
/// governing the position. Three forms are excluded in argument position and
/// all three remain live at the head, where no roster is consulted:
///
/// ```text
/// If             `const k = if c then a else b`   head: parses
///                `f if c then a else b`           argument: REFUSED, speaks
/// ProofSelector  `const k = proof p for s`        head: parses
///                `f proof p for s`                argument: REFUSED, yields
/// OperatorName   `const k = <+> a b`              head: parses
///                `a <+> b`                        argument: YIELDS to infix
/// ```
///
/// **[`Self::OperatorName`] is new as an exclusion and it is AC-4's premise,
/// restated.** `parse_atom_expr_base`'s operator arm reasons FROM the roster
/// being narrow -- *"an operator is only ever seen here when an expression
/// STARTS with it"* -- and until now that held because the hand-written
/// `matches!` happened not to list operator tokens. A roster derived from the
/// form set WOULD list them, since the arm exists. Filing the refusal as a
/// stated exclusion keeps the premise true for a REASON rather than by
/// omission, which is the same move `KwProof` and `KwIf` already made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ExprAtomForm {
    /// `structural result of x` -- the RETIRED nested-result selector.
    ///
    /// **A form whose parse is a rejection is still a form.** Leaving it out
    /// would make the four tokens fall to [`Self::Var`], which parses
    /// `structural` as a variable applied to three arguments -- a silent
    /// misparse where today there is a named diagnostic.
    RetiredNestedResult,
    /// `recursive result for x` (`32 §3:406`).
    RecursiveResult,
    /// `induction hypothesis for x` (`32 §3:406`).
    InductionHypothesis,
    /// `Token::Ident` -- an ordinary variable, or `x::p`.
    Var,
    /// `Token::ConId` -- a constructor, a dotted path, or `C::p`.
    Ctor,
    /// An operator token as an `operator_prefix` HEAD (`32 §3`). Refused in
    /// argument position by [`StartExclusion::OperatorName`].
    OperatorName,
    /// The eight literal tokens. One parse arm, already.
    Literal,
    /// `Token::LBrace` -- a record literal.
    Record,
    /// `Token::KwIf`. Refused in argument position by
    /// [`StartExclusion::IfExpression`].
    If,
    /// `Token::KwType` -- a universe.
    Universe,
    /// `Token::KwOld` -- a pre-state reference (`21 §6.4`).
    Old,
    /// `Token::KwProof` -- a bare attached-proof selector. Refused in argument
    /// position by [`StartExclusion::ProofSelector`].
    ProofSelector,
    /// `Token::LParen` -- grouping, tuples, and `( operator_name )`.
    Paren,
    /// `Token::TruncBar` -- propositional-truncation formation (`16 §6`).
    ///
    /// **The depth condition is NOT here, and putting it here is a MEASURED
    /// regression.** Inside a truncation body the bar is the CLOSER rather
    /// than an opener, which was an early-return guard in front of
    /// `can_start_atom_expr`'s `matches!`. Folding that guard into `admits`
    /// compiles, derives a byte-identical roster, and **breaks `‖‖x‖‖`** --
    /// because `admits` is consulted by TWO questions and the condition
    /// answers only one of them:
    ///
    /// ```text
    /// may an atom START here?        roster     -- depth-sensitive
    /// which arm parses this token?   dispatch   -- depth-INSENSITIVE
    /// ```
    ///
    /// A nested truncation reaches `parse_atom_expr_base` at depth 1 and needs
    /// this arm. The condition is a property of the POSITION, so it lives in
    /// the exclusion layer as [`StartExclusion::TruncationBodyCloser`], which
    /// only the roster consults. Measured at 7cb535be5: `‖‖x‖‖` and
    /// `fn f (x : ‖‖Bool‖‖)` both PARSE.
    Truncation,
}

impl ExprAtomForm {
    const COUNT: usize = 14;

    /// **Contextual forms FIRST.** See the type-level doc: `at` takes the
    /// first match and these three overlap `Var` on `Token::Ident(_)`.
    const ALL: [Self; Self::COUNT] = [
        Self::RetiredNestedResult,
        Self::RecursiveResult,
        Self::InductionHypothesis,
        Self::Var,
        Self::Ctor,
        Self::OperatorName,
        Self::Literal,
        Self::Record,
        Self::If,
        Self::Universe,
        Self::Old,
        Self::ProofSelector,
        Self::Paren,
        Self::Truncation,
    ];
}

impl AtomFormRoster for ExprAtomForm {
    const POSITION: AtomPosition = AtomPosition::Expression;
    const FORMS: &'static [Self] = &Self::ALL;

    fn admits(self, parser: &Parser) -> bool {
        match self {
            Self::RetiredNestedResult => {
                contextual_selector_at(parser, "structural", "result", "of")
            }
            Self::RecursiveResult => contextual_selector_at(parser, "recursive", "result", "for"),
            Self::InductionHypothesis => {
                contextual_selector_at(parser, "induction", "hypothesis", "for")
            }
            Self::Var => matches!(parser.peek(), Token::Ident(_)),
            Self::Ctor => matches!(parser.peek(), Token::ConId(_)),
            Self::OperatorName => canonical_operator_name(parser.peek()).is_some(),
            Self::Literal => surface_literal_at(parser.peek()).is_some(),
            Self::Record => matches!(parser.peek(), Token::LBrace),
            Self::If => matches!(parser.peek(), Token::KwIf),
            Self::Universe => matches!(parser.peek(), Token::KwType),
            Self::Old => matches!(parser.peek(), Token::KwOld),
            Self::ProofSelector => matches!(parser.peek(), Token::KwProof),
            Self::Paren => matches!(parser.peek(), Token::LParen),
            Self::Truncation => matches!(parser.peek(), Token::TruncBar),
        }
    }

    #[cfg(test)]
    fn fixture(self) -> Vec<Token> {
        let ident = |word: &str| Token::Ident(word.to_string());
        match self {
            Self::RetiredNestedResult => vec![
                ident("structural"),
                ident("result"),
                ident("of"),
                ident("xs"),
            ],
            Self::RecursiveResult => vec![
                ident("recursive"),
                ident("result"),
                ident("for"),
                ident("xs"),
            ],
            Self::InductionHypothesis => vec![
                ident("induction"),
                ident("hypothesis"),
                ident("for"),
                ident("xs"),
            ],
            Self::Var => vec![ident("x")],
            Self::Ctor => vec![Token::ConId("C".to_string())],
            Self::OperatorName => vec![Token::Operator("<+>".to_string())],
            Self::Literal => vec![Token::Nat(0)],
            Self::Record => vec![Token::LBrace],
            Self::If => vec![Token::KwIf],
            Self::Universe => vec![Token::KwType],
            Self::Old => vec![Token::KwOld],
            Self::ProofSelector => vec![Token::KwProof],
            Self::Paren => vec![Token::LParen],
            Self::Truncation => vec![Token::TruncBar],
        }
    }
}

/// The atom forms of TYPE position, as ONE classification.
///
/// **The type side is where AC-9 said the work is, and the reason is the
/// exclusions rather than the forms.** There are only five forms here and all
/// five are token-keyed, so this half looks like the pattern side -- but the
/// type roster carries two NEGATIVE start conditions that the pattern side has
/// none of ([`StartExclusion::BinderName`] and
/// [`StartExclusion::EffectRowAnnotation`]), and a closure that admits what a
/// guard was excluding is a fail-open regression in type parsing. Those live in
/// the exclusion layer, which [`Parser::can_start_atom`] applies for
/// [`Self::POSITION`]; **this enum must not restate them.** The frame's warning
/// is exact: the pattern side is clean AND guardless, which makes it the
/// misleading example.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TypeAtomForm {
    /// `Token::KwType` -- a universe.
    Universe,
    /// `Token::ConId` -- a type constructor or a dotted module path.
    Ctor,
    /// `Token::Ident` -- a type variable, or a named-field projection
    /// (`33 §6.3`).
    Var,
    /// `Token::LParen` -- grouping.
    Paren,
    /// `Token::TruncBar`, exactly as [`ExprAtomForm::Truncation`] -- including
    /// why the depth condition is NOT here. `TruncBar` is
    /// position-polymorphic: it has a parse arm on both sides, which is why one
    /// increment closed an AC-0 row on each, and the nested-truncation
    /// regression would have landed on both too.
    Truncation,
}

impl TypeAtomForm {
    const COUNT: usize = 5;

    const ALL: [Self; Self::COUNT] = [
        Self::Universe,
        Self::Ctor,
        Self::Var,
        Self::Paren,
        Self::Truncation,
    ];
}

impl AtomFormRoster for TypeAtomForm {
    const POSITION: AtomPosition = AtomPosition::Type;
    const FORMS: &'static [Self] = &Self::ALL;

    fn admits(self, parser: &Parser) -> bool {
        match self {
            Self::Universe => matches!(parser.peek(), Token::KwType),
            Self::Ctor => matches!(parser.peek(), Token::ConId(_)),
            Self::Var => matches!(parser.peek(), Token::Ident(_)),
            Self::Paren => matches!(parser.peek(), Token::LParen),
            Self::Truncation => matches!(parser.peek(), Token::TruncBar),
        }
    }

    #[cfg(test)]
    fn fixture(self) -> Vec<Token> {
        match self {
            Self::Universe => vec![Token::KwType],
            Self::Ctor => vec![Token::ConId("C".to_string())],
            Self::Var => vec![Token::Ident("a".to_string())],
            Self::Paren => vec![Token::LParen],
            Self::Truncation => vec![Token::TruncBar],
        }
    }
}

#[cfg(test)]
mod atom_form_closure {
    //! AC-1 -- the closure property for the PATTERN position's token-keyed
    //! forms.
    //!
    //! **The load-bearing evidence for this AC is NOT in this file.** It is
    //! three compile-time results, because the property is structural:
    //!
    //! ```text
    //! a parse arm whose form has no `admits` arm   -> E0004, COMPILE ERROR
    //! an `admits` entry with no parse arm          -> E0004, COMPILE ERROR
    //! both arms, COUNT and ALL left alone          -> COMPILES, unconsulted
    //! ```
    //!
    //! The third is the residual [`PatternAtomForm`] discloses, measured
    //! rather than asserted. The rows below cover what a compile error cannot:
    //! that the derivation is FAITHFUL to the roster it replaced, and that no
    //! variant is dead.
    use super::*;

    fn parser_at(tokens: Vec<Token>) -> Parser {
        let mut spanned: Vec<(Token, Span)> = tokens
            .into_iter()
            .enumerate()
            .map(|(i, t)| (t, Span::new(i, i + 1)))
            .collect();
        spanned.push((Token::Eof, Span::new(99, 99)));
        Parser::new(spanned, String::new())
    }

    /// The twelve tokens `can_start_pattern` admitted before the derivation.
    /// Changing this list is changing the pattern surface, which is a language
    /// decision -- not a refactor's to make silently.
    fn historical_roster() -> Vec<Token> {
        vec![
            Token::Ident(String::new()),
            Token::ConId(String::new()),
            Token::Nat(0),
            Token::IntLit(0.into()),
            Token::FloatLit(0.0),
            Token::DecimalLit(0.into(), 0),
            Token::Float32Lit(0.0),
            Token::Str(String::new()),
            Token::CharLit('x'),
            Token::ByteStr(Vec::new()),
            Token::LParen,
            Token::LBrace,
        ]
    }

    /// AC-1 -- the derivation is FAITHFUL. `can_start_pattern` is now computed
    /// from `PatternAtomForm`, and it must admit exactly what the
    /// hand-maintained list admitted. A refactor that quietly narrowed or
    /// widened the pattern surface would pass every other test in this crate
    /// that does not happen to use the dropped form.
    #[test]
    fn the_derived_roster_admits_exactly_the_historical_twelve() {
        for token in historical_roster() {
            let parser = parser_at(vec![token.clone()]);
            assert!(
                parser.can_start_pattern(),
                "{token:?} started a pattern before the derivation and must \
                 still -- the derived roster has NARROWED the pattern surface"
            );
            assert!(
                PatternAtomForm::at(&parser).is_some(),
                "{token:?} is admitted by the roster but no form claims it, so \
                 `enter_pattern_atom` would take the fallthrough"
            );
        }
    }

    /// The other direction: a token no form claims must not be admitted. Pairs
    /// with the row above, which alone would pass on a roster that admits
    /// everything.
    #[test]
    fn the_derived_roster_refuses_what_no_form_claims() {
        for token in [Token::KwIf, Token::KwProof, Token::TruncBar, Token::Arrow] {
            let parser = parser_at(vec![token.clone()]);
            assert!(
                !parser.can_start_pattern(),
                "{token:?} is not a pattern atom start and must stay refused"
            );
        }
    }

    /// No DEAD variant. A form whose `admits` can never fire is an unreachable
    /// parse arm wearing a live-looking name -- the neighbour of the residual
    /// `PatternAtomForm` discloses, and the one a compile error cannot catch.
    #[test]
    fn every_form_is_reachable_by_some_token() {
        for form in PatternAtomForm::ALL {
            let roster = historical_roster();
            let witness = roster
                .iter()
                .find(|token| form.admits(&parser_at(vec![(*token).clone()])));
            assert!(
                witness.is_some(),
                "{form:?} is admitted by no token in the roster, so its parse \
                 arm is unreachable and nothing else would report it"
            );
        }
    }

    /// `ALL` is the iteration source and `COUNT` ties its length. This pins
    /// the half the array length does NOT: that `ALL` lists each variant once.
    ///
    /// **This does NOT cover the shadowing hazard, and an earlier version of
    /// this test said it did.** Its message named `at`'s first-match behaviour
    /// while the assertion compared VARIANTS -- a claim about the array against
    /// evidence about its elements. The hazard that can actually occur is two
    /// DISTINCT forms whose `admits` predicates overlap, and it is invisible
    /// here; [`no_two_pattern_forms_admit_the_same_token`] is where it lives.
    #[test]
    fn all_lists_each_variant_once() {
        for (i, a) in PatternAtomForm::ALL.iter().enumerate() {
            for b in PatternAtomForm::ALL.iter().skip(i + 1) {
                assert_ne!(a, b, "`ALL` lists {a:?} twice");
            }
        }
    }

    /// `at` is a `find`, so it returns the FIRST form whose `admits` holds --
    /// **`ALL`'s ORDER is load-bearing the moment two forms can admit one
    /// token**, and the later one is then silently unreachable.
    ///
    /// **THE PREDICTION THIS TEST WAS INSTALLED ON HAS NOW HAPPENED, and the
    /// prediction was right about the overlap and wrong about the remedy.** It
    /// said: *"on the expression side `Token::Ident(_)` is admitted for
    /// ordinary variables AND heads the contextual multi-word selectors, so the
    /// moment both are forms this is the control that reports the overlap."*
    /// Three expression forms now overlap `ExprAtomForm::Var` on `Ident(_)` --
    /// and the overlap is INTENDED, so a `<= 1` claimant assertion is not a
    /// control over it; it is a criterion the correct code fails.
    ///
    /// ⇒ **This test stays PATTERN-SCOPED, where disjointness is a real
    /// property, and the expression side is covered by
    /// [`every_form_is_reachable_through_at`]** -- which asks whether a
    /// shadowed form can still be REACHED and is answerable either way. A
    /// disjointness test is a special case of it that happens to be checkable
    /// without fixtures.
    ///
    /// The scope is deliberate: the residual is that this sees overlaps only on
    /// ROSTERED tokens, which is exactly right for a roster derived from these
    /// five forms and would NOT be right for the expression side.
    #[test]
    fn no_two_pattern_forms_admit_the_same_token() {
        for token in historical_roster() {
            let parser = parser_at(vec![token.clone()]);
            let claimants: Vec<PatternAtomForm> = PatternAtomForm::ALL
                .into_iter()
                .filter(|form| form.admits(&parser))
                .collect();
            assert!(
                claimants.len() <= 1,
                "{token:?} is admitted by {claimants:?}. `at` returns the \
                 FIRST, so every form after it is unreachable for this token \
                 and nothing else reports it -- if the overlap is intended, \
                 `at`'s order is now a correctness property and must say so"
            );
        }
    }

    // -----------------------------------------------------------------
    // AC-1's CONTEXTUAL half, AC-9's type side, and AC-10.
    //
    // Everything above this line is about ONE roster whose forms are
    // token-keyed and pairwise disjoint. Neither property survives the
    // expression side, and the rows below are what replaces them.
    // -----------------------------------------------------------------

    /// AC-1 -- every form is reachable THROUGH [`AtomFormRoster::at`], in
    /// [`AtomFormRoster::FORMS`]'s ACTUAL ORDER.
    ///
    /// **This is the order-sensitive successor to
    /// [`no_two_pattern_forms_admit_the_same_token`], and it is strictly stronger.**
    /// That test asks whether any token has two claimants, which is answerable
    /// only while the answer is no. Once overlap is INTENDED -- and on the
    /// expression side it is, three times -- the real question is whether the
    /// shadowed form can still be reached, and a disjointness assertion cannot
    /// ask it.
    ///
    /// **MEASURED, and the claim this docstring first made was WRONG.** It said
    /// swapping `Var` ahead of the contextual selectors in `ExprAtomForm::ALL`
    /// would red nothing else in the crate. It reds SEVEN, and only two are
    /// these rows:
    ///
    /// ```text
    /// elab::nested_lift_association_tests   5 rows, all pre-existing
    /// every_form_is_reachable_through_at    this one
    /// the_contextual_selectors_shadow_..    its sibling
    /// ```
    ///
    /// So the shadowing is NOT silent -- the elaborator has behavioural
    /// coverage of the `recursive result for` spelling and it bites. What these
    /// two rows add is WHERE the failure is reported: five elaboration tests
    /// failing on a selector's semantics do not say that a form ordering made
    /// an arm unreachable, and a reader would debug the elaborator.
    ///
    /// The correction is kept rather than the claim deleted, because the
    /// overclaim is the reusable part: *"nothing else reds"* is a statement
    /// about a whole crate written from having read one file.
    fn every_form_is_reachable_through_at<F: AtomFormRoster>() {
        for form in F::FORMS.iter().copied() {
            let parser = parser_at(form.fixture());
            let reached = F::at(&parser);
            assert_eq!(
                reached,
                Some(form),
                "{form:?}'s own fixture resolves to {reached:?}. `at` returns \
                 the FIRST admitting form, so {form:?}'s parse arm is \
                 UNREACHABLE and nothing else reports it -- either the form is \
                 dead and should go, or `FORMS`'s order is wrong"
            );
        }
    }

    #[test]
    fn every_expression_form_is_reachable_through_at() {
        every_form_is_reachable_through_at::<ExprAtomForm>();
    }

    #[test]
    fn every_type_form_is_reachable_through_at() {
        every_form_is_reachable_through_at::<TypeAtomForm>();
    }

    #[test]
    fn every_pattern_form_is_reachable_through_at() {
        every_form_is_reachable_through_at::<PatternAtomForm>();
    }

    /// The SHADOWING direction, as its own row.
    ///
    /// [`every_form_is_reachable_through_at`] would catch a bad order, but it
    /// reports it in a message about reachability -- a reader asking *"is the
    /// overlap real, and does the specific form win?"* would not find the
    /// answer there. **The first assertion is the positive control**: without
    /// it, a `Var` that had stopped admitting `Ident` would make the ordering
    /// property vacuously true and this test would still pass.
    #[test]
    fn the_contextual_selectors_shadow_the_ordinary_variable() {
        for (form, words) in [
            (
                ExprAtomForm::RetiredNestedResult,
                ["structural", "result", "of", "xs"],
            ),
            (
                ExprAtomForm::RecursiveResult,
                ["recursive", "result", "for", "xs"],
            ),
            (
                ExprAtomForm::InductionHypothesis,
                ["induction", "hypothesis", "for", "xs"],
            ),
        ] {
            let parser = parser_at(
                words
                    .iter()
                    .map(|word| Token::Ident((*word).to_string()))
                    .collect(),
            );
            assert!(
                ExprAtomForm::Var.admits(&parser),
                "{form:?}'s overlap with Var must be REAL, or the ordering \
                 property below is vacuous"
            );
            assert_eq!(
                ExprAtomForm::at(&parser),
                Some(form),
                "the SPECIFIC form must shadow the general one, never the \
                 reverse -- `{words:?}` reaching Var parses it as a variable \
                 applied to three arguments, silently"
            );
        }
    }

    /// AC-1 -- the expression derivation is FAITHFUL. Every token
    /// `can_start_atom_expr`'s hand-written `matches!` listed at `7cb535be5`
    /// must still be claimed by some form. A refactor that quietly narrowed the
    /// expression surface would pass every other test that does not happen to
    /// use the dropped form.
    fn historical_expression_roster() -> Vec<Token> {
        vec![
            Token::KwProof,
            Token::KwIf,
            Token::LBrace,
            Token::Ident(String::new()),
            Token::ConId(String::new()),
            Token::KwType,
            Token::LParen,
            Token::KwOld,
            Token::Nat(0),
            Token::IntLit(0.into()),
            Token::FloatLit(0.0),
            Token::DecimalLit(0.into(), 0),
            Token::Float32Lit(0.0),
            Token::Str(String::new()),
            Token::CharLit('x'),
            Token::ByteStr(Vec::new()),
            Token::TruncBar,
        ]
    }

    #[test]
    fn the_derived_expression_roster_claims_exactly_the_historical_set() {
        for token in historical_expression_roster() {
            let parser = parser_at(vec![token.clone()]);
            assert!(
                ExprAtomForm::at(&parser).is_some(),
                "{token:?} started an expression atom before the derivation and \
                 no form claims it now -- `parse_atom_expr_base` would take the \
                 `expected an expression` fallthrough"
            );
        }
        for token in [
            Token::Arrow,
            Token::KwThen,
            Token::KwElse,
            Token::RParen,
            Token::Comma,
            Token::LBracket,
        ] {
            let parser = parser_at(vec![token.clone()]);
            assert!(
                ExprAtomForm::at(&parser).is_none(),
                "{token:?} is not an expression atom start and no form may \
                 claim it"
            );
        }
    }

    /// AC-9 -- the type derivation is faithful, in both directions. The type
    /// side's four tokens are a STRICT SUBSET of the expression side's, and the
    /// negative rows are what say so: a literal or a record brace admitted here
    /// would be a fail-open widening of type parsing.
    #[test]
    fn the_derived_type_roster_claims_exactly_the_historical_four() {
        for token in [
            Token::ConId(String::new()),
            Token::Ident(String::new()),
            Token::KwType,
            Token::LParen,
            Token::TruncBar,
        ] {
            let parser = parser_at(vec![token.clone()]);
            assert!(
                TypeAtomForm::at(&parser).is_some(),
                "{token:?} started a type atom before the derivation and must \
                 still"
            );
        }
        for token in [
            Token::KwProof,
            Token::KwIf,
            Token::KwOld,
            Token::LBrace,
            Token::Nat(0),
            Token::Str(String::new()),
            Token::Arrow,
        ] {
            let parser = parser_at(vec![token.clone()]);
            assert!(
                TypeAtomForm::at(&parser).is_none(),
                "{token:?} is not a type atom start -- the type roster is a \
                 strict subset of the expression one and admitting this would \
                 be a fail-open widening"
            );
        }
    }

    /// The CONDITIONAL membership, and that it survived the derivation IN THE
    /// RIGHT LAYER. Both halves are the pin.
    ///
    /// **The second pair of assertions is the regression this measured.**
    /// Folding the depth test into `Truncation::admits` compiles, derives a
    /// byte-identical roster, passes the first pair -- and rejects `‖‖x‖‖` in
    /// both positions, because a nested truncation reaches
    /// `parse_atom_expr_base` at depth 1 and needs the arm. `admits` is
    /// consulted by the roster AND by dispatch; only the roster is
    /// depth-sensitive.
    ///
    /// **This row is NOT the only detector, and the other three are worth
    /// naming because of where they came from.** The fold reds four tests:
    ///
    /// ```text
    /// a_truncation_bar_starts_an_atom_only_outside_a_truncation_body  this row
    /// ac2_the_self_delimiting_bar_still_nests_and_groups              AC-2
    /// ac2_the_enclosed_form_is_withheld_and_at_two_arguments_..       AC-2
    /// sentinel_inside_a_truncation_body_two_arguments_reassociate_..  increment A
    /// ```
    ///
    /// All three are THIS NODE's own earlier increments, not base coverage that
    /// happened to be there. The expression side is well covered by them; what
    /// this row adds is the TYPE side, which none of them exercises, and a
    /// message naming the layer rather than the symptom.
    #[test]
    fn a_truncation_bar_starts_an_atom_only_outside_a_truncation_body() {
        for depth in [0usize, 1, 2] {
            let mut parser = parser_at(vec![Token::TruncBar]);
            parser.truncation_depth = depth;

            assert_eq!(
                parser.can_start_atom_expr(),
                depth == 0,
                "at truncation_depth {depth} the expression ROSTER must {} the \
                 bar -- inside a body it is the CLOSER, and admitting it lets \
                 the argument loop eat the terminator",
                if depth == 0 { "admit" } else { "refuse" }
            );
            assert_eq!(
                parser.can_start_atom_type(),
                depth == 0,
                "the type roster must agree with the expression roster: \
                 `TruncBar` is position-polymorphic"
            );

            assert_eq!(
                ExprAtomForm::at(&parser),
                Some(ExprAtomForm::Truncation),
                "DISPATCH must stay depth-INSENSITIVE at depth {depth} -- this \
                 is what makes `‖‖x‖‖` parse, and it is what breaks if the \
                 depth test is moved into `admits`"
            );
            assert_eq!(
                TypeAtomForm::at(&parser),
                Some(TypeAtomForm::Truncation),
                "and the same on the type side: `fn f (x : ‖‖Bool‖‖)` parses"
            );
        }
    }

    /// **A FORM IS NOT A ROSTER ADMISSION**, and conflating the two is how `if`
    /// came to be refused by ABSENCE.
    ///
    /// Three expression forms are live at the HEAD -- where no roster is
    /// consulted -- and refused as arguments by a stated exclusion. Each
    /// assertion is one of the two halves that makes its exclusion
    /// mutation-provable:
    ///
    /// ```text
    /// at() == Some(form)          the arm is reachable; the form is not dead
    /// exclusion.holds_at()        the refusal has a stated REASON
    /// !can_start_atom_expr()      and the roster actually applies it
    /// ```
    ///
    /// **Drop the first and the exclusion goes inert** -- the token is refused
    /// by absence, neutering the member reds nothing, and a member that cannot
    /// fail is documentation rather than mechanism. Measured for `KwIf` at
    /// `7cb535be5`: with the form absent, neutering `IfExpression::holds_at`
    /// left `all_three_atom_entry_points_refuse_every_exclusion_trigger` green.
    #[test]
    fn three_expression_forms_are_live_at_the_head_and_refused_as_arguments() {
        for (form, exclusion) in [
            (ExprAtomForm::If, StartExclusion::IfExpression),
            (ExprAtomForm::ProofSelector, StartExclusion::ProofSelector),
            (ExprAtomForm::OperatorName, StartExclusion::OperatorName),
        ] {
            let parser = parser_at(form.fixture());
            assert_eq!(
                ExprAtomForm::at(&parser),
                Some(form),
                "{form:?} must stay a LIVE form: `parse_atom_expr_base` \
                 dispatches to its arm at the head, where no roster is \
                 consulted"
            );
            assert!(
                exclusion.holds_at(&parser),
                "{exclusion:?} must be what refuses {form:?} -- otherwise the \
                 refusal is by absence and the member is inert"
            );
            assert!(
                !parser.can_start_atom_expr(),
                "{form:?} is a head-only form and must be refused in argument \
                 position"
            );
        }
    }

    /// `roster = dispatch set MINUS StartExclusion`, as an exhaustive LEDGER.
    ///
    /// **The equation itself is definitional** -- `Parser::can_start_atom` IS
    /// that subtraction, so a test asserting it would be green by construction
    /// and would be documentation rather than mechanism. What is NOT
    /// definitional is WHICH SIDE each form sits on, and that is a language
    /// decision rather than a refactor's to make.
    ///
    /// So the `match` below is hand-written and exhaustive: **a new form is a
    /// compile error here** and must be classified deliberately instead of
    /// landing on the admissible side by default, which is the direction that
    /// fails open. Pairs with
    /// [`three_expression_forms_are_live_at_the_head_and_refused_as_arguments`],
    /// which asserts the same three rows behaviourally rather than by ledger.
    #[test]
    fn the_expression_partition_is_the_form_set_minus_the_exclusions() {
        for form in ExprAtomForm::ALL {
            let expected: Option<StartExclusion> = match form {
                ExprAtomForm::If => Some(StartExclusion::IfExpression),
                ExprAtomForm::ProofSelector => Some(StartExclusion::ProofSelector),
                ExprAtomForm::OperatorName => Some(StartExclusion::OperatorName),
                ExprAtomForm::RetiredNestedResult
                | ExprAtomForm::RecursiveResult
                | ExprAtomForm::InductionHypothesis
                | ExprAtomForm::Var
                | ExprAtomForm::Ctor
                | ExprAtomForm::Literal
                | ExprAtomForm::Record
                | ExprAtomForm::Universe
                | ExprAtomForm::Old
                | ExprAtomForm::Paren
                | ExprAtomForm::Truncation => None,
            };
            let parser = parser_at(form.fixture());
            assert_eq!(
                parser.atom_start_exclusion(AtomPosition::Expression),
                expected,
                "{form:?} sits on the other side of the partition than this \
                 ledger says. An exclusion appearing here without the ledger \
                 moving is a silently NARROWED argument position; one \
                 disappearing is a silently WIDENED one"
            );
            assert_eq!(
                parser.can_start_atom_expr(),
                expected.is_none(),
                "{form:?}: the roster must be exactly the form set minus the \
                 exclusions"
            );
        }
    }

    /// The eight literal tokens PAIRED WITH THE PAYLOAD EACH MUST CARRY,
    /// written out here independently of production.
    ///
    /// **A second hand-written list, in the test, ON PURPOSE.** The candidate's
    /// whole point is that production enumerates these tokens once. An oracle
    /// DERIVED from that single enumeration compares the code to itself: the
    /// corruption reaches the expectation and both parses alike, so they agree
    /// and the row passes.
    ///
    /// **MEASURED as a two-run control, because neither run alone says
    /// anything.** Same corruption both times -- `Token::Nat` mapped to
    /// `value + 1` -- varying ONLY where the expected payload comes from:
    ///
    /// ```text
    /// expectation from THIS TABLE     61 reds, and this row is one of them
    /// expectation from the MAP        60 reds, and this row is NOT
    /// ```
    ///
    /// The other sixty are behavioural fallout from shifting every numeric
    /// literal in the crate; they fire either way and prove nothing about this
    /// row. **The single-member difference between the two sets is the whole
    /// result**, and it is why the table is written out rather than computed.
    ///
    /// The first version of this comment asserted that outcome from reasoning,
    /// before the control was run. It happened to be right, which is the worst
    /// case: a claim that survives because it was lucky reads exactly like one
    /// that survives because it was checked.
    ///
    /// Values are DISTINCT so a transposed arm is visible; equal placeholders
    /// would make a swap indistinguishable from correctness.
    ///
    /// Promise class: NORMATIVE COMPATIBILITY VECTOR. `7` denoting `Int(7)` is
    /// the contract, not an implementation detail. It stays green when the
    /// language gains a ninth literal kind -- the loop ranges over this table,
    /// not over production -- so it does NOT force the table to grow, and
    /// `the_derived_roster_admits_exactly_the_historical_twelve` is what
    /// notices a token appearing or vanishing.
    fn literal_token_expectations() -> Vec<(Token, LiteralPat)> {
        vec![
            (Token::Nat(7), LiteralPat::Numeric(NumLit::Int(7.into()))),
            (
                Token::IntLit((-3).into()),
                LiteralPat::Numeric(NumLit::Int((-3).into())),
            ),
            (
                Token::FloatLit(1.5),
                LiteralPat::Numeric(NumLit::Float(1.5)),
            ),
            (
                Token::DecimalLit(25.into(), 1),
                LiteralPat::Numeric(NumLit::Decimal(25.into(), 1)),
            ),
            (
                Token::Float32Lit(2.5),
                LiteralPat::Numeric(NumLit::Float32(2.5)),
            ),
            (
                Token::Str("s".to_string()),
                LiteralPat::String("s".to_string()),
            ),
            (Token::CharLit('c'), LiteralPat::Char('c')),
            (Token::ByteStr(vec![1, 2]), LiteralPat::Bytes(vec![1, 2])),
        ]
    }

    /// AC-1's literal axis: each literal token carries its declared payload
    /// through BOTH positions, checked against the table above rather than
    /// against the map under test.
    ///
    /// **This is what the consolidation could have broken and a compile error
    /// could not catch.** Folding four hand-written token lists into one closes
    /// the drift between them, and buys a new failure mode in exchange: a
    /// mistranscribed arm is now wrong in both positions at once, silently and
    /// consistently. Most such arms are type-enforced -- the four payload
    /// shapes and the four expression constructors have pairwise distinct types
    /// -- but the numeric ones are NOT: `Nat`, `IntLit`, `FloatLit`,
    /// `DecimalLit` and `Float32Lit` all land in `NumLit`, and a wrong value or
    /// a wrong `NumLit` variant compiles.
    ///
    /// **The inverse mapping below is hand-written for the same reason as the
    /// table.** Reading the payload back out of an `Expr` is the test's own
    /// oracle; it is four arms and exhaustive, so a fifth surface-literal shape
    /// reds here too.
    #[test]
    fn every_literal_token_carries_its_declared_payload_in_both_positions() {
        for (token, expected) in literal_token_expectations() {
            assert_eq!(
                surface_literal_at(&token).as_ref(),
                Some(&expected),
                "{token:?}: the shared map does not carry its contracted payload"
            );

            let from_pattern = match parser_at(vec![token.clone()]).run(Entry::PatternAtom) {
                Ok(Step::Pattern(Pattern {
                    kind: PatKind::Literal(ref value),
                    ..
                })) => value.clone(),
                Ok(_) => panic!("{token:?} did not parse as a literal pattern"),
                Err(e) => panic!("{token:?} must parse as a pattern: {e:?}"),
            };

            let expr = parser_at(vec![token.clone()])
                .run_expr(Entry::Atom)
                .unwrap_or_else(|e| panic!("{token:?} must parse as an expression: {e:?}"));
            let from_expr = match &expr {
                Expr::ENumLit(value, _) => LiteralPat::Numeric(value.clone()),
                Expr::EStr(value, _) => LiteralPat::String(value.clone()),
                Expr::ECharLit(value, _) => LiteralPat::Char(value.clone()),
                Expr::EByteStr(value, _) => LiteralPat::Bytes(value.clone()),
                other => panic!("{token:?} parsed as {other:?}, not a literal expression"),
            };

            assert_eq!(
                from_pattern, expected,
                "{token:?}: the PATTERN payload is not the contracted one"
            );
            assert_eq!(
                from_expr, expected,
                "{token:?}: the EXPRESSION payload is not the contracted one, so \
                 the two positions no longer agree about what this token means"
            );
        }
    }

    /// The other direction, and the reason the row above is not vacuous: the
    /// shared map must REFUSE everything else. Without this, a map returning
    /// `Some` for any token would satisfy every assertion above.
    #[test]
    fn the_shared_literal_map_refuses_every_non_literal_token() {
        for token in [
            Token::Ident(String::new()),
            Token::ConId(String::new()),
            Token::KwIf,
            Token::KwProof,
            Token::LParen,
            Token::LBrace,
            Token::TruncBar,
            Token::Arrow,
        ] {
            assert!(
                surface_literal_at(&token).is_none(),
                "{token:?} is not a literal and the shared map must not claim it \
                 -- both rosters' `Literal` arms are derived from it"
            );
        }
    }
}

#[cfg(test)]
mod atom_start_premise {
    //! AC-4 — the premise the operator arm's comment depends on.
    //!
    //! **THIS PINS THE MECHANISM, NOT THE CLAIM, and the difference matters.**
    //! The comment claims *"the infix path never routes an operator through
    //! this arm."* That holds today **because** the argument loop consults
    //! `can_start_atom_expr`. A second route into the arm that did not consult
    //! it would leave every row below green and the claim false.
    //!
    //! So: `ac_infix_path_untouched` (in `tests/`) holds the CLAIM — an
    //! operator between atoms becomes a spine, never an operand. This module
    //! holds the PREMISE that claim currently rests on. Reading either as the
    //! other is the mistake AC-4 exists to fix, in the two directions.

    use super::*;

    /// Is this token an operator token?
    ///
    /// **Exhaustive over `Token` with no `_ =>`**, which is the whole point: a
    /// new variant is a compile error HERE, so the token set cannot grow
    /// without someone classifying the newcomer.
    ///
    /// **IT DOES RESTATE THEM, and calling that a derivation would be false.**
    /// The `true` arm below lists the same seven tokens `canonical_operator_name`
    /// recognises — a DUPLICATE, not a tie. What the roster test checks is
    /// AGREEMENT on those seven plus three negative samples, which is a sample
    /// and not a structural link. And the exhaustive match forces a new variant
    /// to be CLASSIFIED; nothing downstream consumes the classification except
    /// that sample, so the compile error is a routing device that lands the next
    /// author in this file, not a closure over coverage.
    ///
    /// That is said flatly because the softer version contradicted the residual
    /// below it, and a crisp claim beside an accurate paragraph is the one that
    /// gets read. `canonical_operator_name` remains the authority — the
    /// infix loop reads it rather than repeating its token set — but this module
    /// mirrors it rather than deriving from it.
    ///
    /// **Residual, and it is the floor `StartExclusion::ALL` already sits on
    /// rather than a new one:** the roster below is hand-written, so a variant
    /// classified with an arm but left out of `every_operator_token` still
    /// slips — which is exactly the classifier/authority divergence the
    /// paragraph above no longer claims to prevent. You cannot close over a
    /// Rust enum's inhabitants without a hand-written roster; only a derive
    /// macro would.
    fn is_operator_token(token: &Token) -> bool {
        match token {
            Token::Operator(_)
            | Token::Le
            | Token::Ge
            | Token::Ne
            | Token::And
            | Token::Or
            | Token::Member => true,

            Token::KwConst
            | Token::KwFn
            | Token::KwProc
            | Token::KwLet
            | Token::KwIn
            | Token::KwIf
            | Token::KwThen
            | Token::KwElse
            | Token::KwType
            | Token::KwInfixl
            | Token::KwInfixr
            | Token::KwInfix
            | Token::KwRequires
            | Token::KwEnsures
            | Token::KwProve
            | Token::KwLaw
            | Token::KwOld
            | Token::KwSpace
            | Token::KwMut
            | Token::KwBecomes
            | Token::KwData
            | Token::KwMatch
            | Token::KwDef
            | Token::KwTypeReserved
            | Token::KwForeign
            | Token::KwRecord
            | Token::KwClass
            | Token::KwInstance
            | Token::KwDerive
            | Token::KwWhere
            | Token::KwTemporal
            | Token::KwModule
            | Token::KwImport
            | Token::KwExport
            | Token::KwUseReserved
            | Token::KwPub
            | Token::KwProgram
            | Token::KwPackage
            | Token::KwAdmits
            | Token::KwCapabilities
            | Token::KwProp
            | Token::KwTheorem
            | Token::KwAxiom
            | Token::KwProof
            | Token::LParen
            | Token::RParen
            | Token::Colon
            | Token::DoubleColon
            | Token::Eq
            | Token::Dot
            | Token::Arrow
            | Token::Lambda
            | Token::Semicolon
            | Token::LBrace
            | Token::RBrace
            | Token::Pipe
            | Token::LBracket
            | Token::RBracket
            | Token::Comma
            | Token::Str(_)
            | Token::CharLit(_)
            | Token::ByteStr(_)
            | Token::Plus
            | Token::PlusPercent
            | Token::Minus
            | Token::Star
            | Token::Slash
            | Token::Percent
            | Token::EqEq
            | Token::PropEq
            | Token::FlowsTo
            | Token::Join
            | Token::Meet
            | Token::Times
            | Token::MapsTo
            | Token::TruncBar
            | Token::IntLit(_)
            | Token::FloatLit(_)
            | Token::DecimalLit(_, _)
            | Token::Float32Lit(_)
            | Token::Ident(_)
            | Token::ConId(_)
            | Token::Nat(_)
            | Token::Eof => false,
        }
    }

    /// One inhabitant of every operator token kind.
    ///
    /// `Token` values, not spellings: `Parser::new` takes the token vector
    /// directly, so the premise is asserted without going through the lexer at
    /// all. The spelling-to-token mapping is a DIFFERENT property and is not
    /// AC-4's — `lang_reserved_infix_names.rs` drives all six glyphs and their
    /// five ASCII aliases through the lexer in declaration, prefix, infix and
    /// chain position.
    fn every_operator_token() -> Vec<Token> {
        vec![
            Token::Operator("<+>".to_string()),
            Token::Le,
            Token::Ge,
            Token::Ne,
            Token::And,
            Token::Or,
            Token::Member,
        ]
    }

    fn parser_at(token: Token) -> Parser {
        Parser::new(
            vec![(token, Span::new(0, 1)), (Token::Eof, Span::new(1, 1))],
            String::new(),
        )
    }

    /// The roster agrees with the authoritative function, in both directions.
    #[test]
    fn the_operator_roster_matches_canonical_operator_name() {
        for token in every_operator_token() {
            assert!(
                is_operator_token(&token),
                "{token:?} is in the roster but the exhaustive classifier says otherwise"
            );
            assert!(
                canonical_operator_name(&token).is_some(),
                "{token:?} is in the roster but `canonical_operator_name` does not \
                 recognise it -- the roster has drifted from the authority"
            );
        }
        for token in [Token::Ident("x".to_string()), Token::LParen, Token::Nat(1)] {
            assert!(!is_operator_token(&token));
            assert!(canonical_operator_name(&token).is_none());
        }
    }

    /// ALL THREE ATOM ENTRY POINTS consult the exclusions INTERNALLY, for
    /// EVERY member, at every position that member governs.
    ///
    /// **`can_start_pattern` is the third ROSTER and is deliberately
    /// unguarded, because `can_start_atom_pat` wraps it.** The three that
    /// self-guard are the atom ENTRY POINTS; the roster list and the
    /// entry-point list are different sets of three, overlapping in two
    /// members. Guarding the base predicate as well would duplicate
    /// `can_start_atom_pat`'s check and re-create the asymmetry the KwProof
    /// hardening removed.
    ///
    /// The Pattern arm is not decoration: [`StartExclusion::AsAlias`] governs
    /// Pattern and NOTHING ELSE, so before it existed this loop iterated that
    /// member and asserted nothing about it -- inside a test named for every
    /// exclusion trigger.
    ///
    /// **This is the closure over CONSUMERS, a different property from AC-1's
    /// closure over TOKENS.** A test that a new token cannot be silently
    /// admitted does not stop a new CALLER from silently skipping the
    /// exclusions -- which is what happened: while `can_start_atom_expr` was a
    /// pure token predicate, applying them was a per-caller obligation, the
    /// bare-operator-name gate did not discharge it, and admitting one token
    /// made `fn f (x : Int) : Int = <=` a legal declaration.
    ///
    /// Driven by `ALL` and by an exhaustive [`StartExclusion::fixture`], so a
    /// new member is a compile error rather than an uncovered row. An earlier
    /// version of this test hand-enumerated two of six members and was named
    /// for a closure it did not have -- which is read as discharging it.
    #[test]
    fn all_three_atom_entry_points_refuse_every_exclusion_trigger() {
        for exclusion in StartExclusion::ALL {
            let parser = exclusion.fixture_parser();

            // POSITIVE CONTROL, per row. Without it a fixture that does not
            // reach its own trigger passes every assertion below for any
            // member whose token no roster admits -- "refused" and "never
            // looked" are indistinguishable from the outside.
            assert!(
                exclusion.holds_at(&parser),
                "{exclusion:?}'s fixture does not trigger it, so the rows \
                 below assert nothing about this member"
            );

            if exclusion.applies_in(AtomPosition::Expression) {
                assert!(
                    !parser.can_start_atom_expr(),
                    "{exclusion:?} governs Expression but the roster admits \
                     its trigger -- the refusal would depend on each caller \
                     remembering to ask"
                );
            }
            if exclusion.applies_in(AtomPosition::Type) {
                assert!(
                    !parser.can_start_atom_type(),
                    "{exclusion:?} governs Type but the type roster admits \
                     its trigger"
                );
            }
            if exclusion.applies_in(AtomPosition::Pattern) {
                assert!(
                    !parser.can_start_atom_pat(),
                    "{exclusion:?} governs Pattern but the pattern roster \
                     admits its trigger"
                );
            }
        }

        // Positive control: an ordinary ident is admitted by all three
        // rosters, so the guards are not refusing everything.
        let parser = Parser::new(
            vec![
                (Token::Ident("x".to_string()), Span::new(0, 1)),
                (Token::Eof, Span::new(1, 1)),
            ],
            String::new(),
        );
        assert!(parser.can_start_atom_expr());
        assert!(parser.can_start_atom_type());
        assert!(parser.can_start_atom_pat());
    }

    /// AC-4's premise: no operator token is admitted as an atom start.
    ///
    /// **The premise is unchanged; WHAT MAKES IT TRUE HAS CHANGED.** It used to
    /// hold because `can_start_atom_expr`'s hand-written `matches!` happened
    /// not to list operator tokens -- refusal by ABSENCE. The roster is now
    /// derived from [`ExprAtomForm`], which DOES claim every operator token
    /// (the arm exists), and the refusal is
    /// [`StartExclusion::OperatorName`]. So this test's failure mode moved too:
    /// it used to red if someone added a token to a list, and now reds if
    /// someone neuters a stated exclusion -- which is the direction that
    /// carries a reason.
    #[test]
    fn no_operator_token_is_admitted_as_an_atom_start() {
        for token in every_operator_token() {
            let parser = parser_at(token.clone());
            assert!(
                !parser.can_start_atom_expr(),
                "`can_start_atom_expr` admits {token:?}, so the operator arm's \
                 comment -- which reasons FROM this predicate being narrow -- is \
                 false, and the argument loop will take an operator as an argument"
            );
        }
    }
}

/// The deepest `(` nesting the expression parser accepts. An implementation
/// limit, not a language rule: past it the parser refuses with a
/// [`ElabError::ParseError`]. The value is above every depth that parsed when
/// `(` still recursed on the native stack (58,140 in a release build on the
/// CLI's 256 MiB worker), so it refuses nothing that was accepted.
pub const MAX_EXPR_PAREN_DEPTH: usize = 65_536;

/// Where a run of the grammar starts. Each group is loosest level first.
#[derive(Clone, Copy)]
enum Entry {
    Expr,
    Arrow,
    Infix,
    App,
    Atom,
    Type,
    TypeApp,
    TypeAtom,
    Pattern,
    AsPattern,
    PatternAtom,
    /// An index into [`TEMPORAL_BINARY`], or its length for the prefix level.
    Temporal(usize),
}

/// What [`Parser::run`] does next: parse something, or hand a finished value to
/// the level waiting for it.
enum Step {
    Enter(Entry),
    Expr(Expr),
    Type(Type),
    Pattern(Pattern),
    Temporal(TemporalExpr),
}

/// The levels open at the cursor, innermost last.
///
/// This is the parser's recursion. Expressions, types, patterns and temporal
/// formulas contain one another, so they share it, and nesting costs heap
/// rather than native stack.
/// Only an expression's `(` has a depth limit, [`MAX_EXPR_PAREN_DEPTH`].
#[derive(Default)]
struct Frames(Vec<Frame>);

impl Frames {
    fn push(&mut self, frame: impl Into<Frame>) {
        self.0.push(frame.into());
    }
}

/// A waiting level, by the sort of value it waits for.
enum Frame {
    Expr(ExprFrame),
    Type(TypeFrame),
    Pattern(PatternFrame),
    Temporal(TemporalFrame),
}

impl From<ExprFrame> for Frame {
    fn from(frame: ExprFrame) -> Self {
        Frame::Expr(frame)
    }
}

impl From<TypeFrame> for Frame {
    fn from(frame: TypeFrame) -> Self {
        Frame::Type(frame)
    }
}

impl From<PatternFrame> for Frame {
    fn from(frame: PatternFrame) -> Self {
        Frame::Pattern(frame)
    }
}

impl From<TemporalFrame> for Frame {
    fn from(frame: TemporalFrame) -> Self {
        Frame::Temporal(frame)
    }
}

/// A level waiting for an expression.
///
/// The larger payloads are boxed because one nested level pushes several
/// frames.
enum ExprFrame {
    /// The whole expression, before `becomes` or `:`.
    Expr,
    /// The right side of `cell becomes value`.
    BecomesValue {
        cell: Box<Expr>,
    },
    /// The left side of a possible `->`.
    Arrow,
    /// The right side of `A -> B`.
    ArrowCodomain {
        domain: Box<Expr>,
    },
    /// The right side of `(x : A) -> B` or `(x : A) × B`.
    BinderCodomain(Box<BinderPrefix>),
    /// The first operand of a possible infix run.
    FirstOperand,
    /// The operand after the last operator of an infix run.
    NextOperand(Box<InfixRun>),
    /// The head of an application.
    AppHead,
    /// The next argument of an application.
    AppArgument {
        function: Box<Expr>,
    },
    /// An atom, before its projections.
    Atom,
    /// The next component inside `(`; `components` holds those before it.
    Paren {
        start: usize,
        components: Vec<Expr>,
    },
    /// The body of `\\x. body`.
    LambdaBody {
        start: usize,
        names: Vec<String>,
    },
    /// The value of the binding in progress.
    LetValue(Box<OpenBinding>),
    /// The body after `in`.
    LetBody(Box<LetGroup>),
    MatchScrutinee {
        start: usize,
    },
    MatchGuard(Box<OpenArm>),
    MatchBody(Box<OpenArm>),
    IfCondition {
        start: usize,
    },
    IfThen {
        start: usize,
        condition: Box<Expr>,
    },
    IfElse(Box<OpenIf>),
    /// The value of `field = value`.
    RecordValue(Box<OpenField>),
    /// The operand of `old`.
    Old {
        start: usize,
    },
    /// The body of `‖ ‖`.
    Truncation {
        start: usize,
    },
    /// The predicate of `{ x : A | φ }`.
    RefinementPredicate(Box<OpenRefinement>),
}

/// A level waiting for a type.
enum TypeFrame {
    /// The type of `expr : type`.
    Ascription {
        subject: Box<Expr>,
    },
    /// The type in an expression's `(x : A`, before the parser knows whether
    /// this is a binder or an ascription.
    ParenthesizedName(Box<ParenthesizedName>),
    /// The annotation of the let binding in progress.
    LetAnnotation(Box<OpenBinding>),
    /// The left side of a possible `->`.
    Arrow,
    /// The right side of `A -> B` or `A -> [row] B`.
    ArrowCodomain(Box<(Type, Option<EffectRowSyntax>)>),
    /// The domain of `(x : A) -> B` or `(x : A) × B`.
    BinderDomain {
        start: usize,
        name: String,
    },
    BinderCodomain(Box<TypeBinderPrefix>),
    /// The head of an application.
    AppHead,
    /// The next argument of an application.
    AppArgument {
        function: Box<Type>,
    },
    Paren {
        start: usize,
    },
    Truncation {
        start: usize,
    },
    /// The carrier of `{ x : A | φ }`.
    RefinementCarrier {
        start: usize,
        name: String,
    },
}

/// A level waiting for a pattern.
enum PatternFrame {
    /// The next alternative of a possible or-pattern. `None` before any `|`.
    Alternative {
        start: usize,
        alternatives: Option<Vec<Pattern>>,
    },
    /// A pattern before a possible `as`.
    As { start: usize },
    /// The next argument of a constructor pattern.
    CtorArgument(Box<OpenCtorPattern>),
    /// The next component inside `(`.
    Paren {
        start: usize,
        components: Vec<Pattern>,
    },
    /// The pattern of `label = pattern`.
    RecordField(Box<OpenPatternField>),
    /// The pattern that opens a match arm.
    MatchArm {
        group: Box<MatchGroup>,
        start: usize,
    },
}

/// A level waiting for a temporal formula.
enum TemporalFrame {
    /// The next operand of the binary operator at `level`.
    Operand {
        level: usize,
        lhs: Option<Box<TemporalExpr>>,
    },
    Prefix(fn(Box<TemporalExpr>) -> TemporalExpr),
    Paren,
}

/// The words that a `capabilities` item takes after its family. A refusal names them.
const FS_LEVELS: [&str; 3] = ["NoAccess", "ReadOnly", "FullAccess"];
const NET_CLASSES: [&str; 3] = ["Loopback", "Inet", "Unix"];
const RESOLVE_SOURCES: [&str; 1] = ["Table"];

type TemporalBinary = fn(Box<TemporalExpr>, Box<TemporalExpr>) -> TemporalExpr;

/// The left-associative temporal operators, loosest first (`72 §4`).
const TEMPORAL_BINARY: [(&str, TemporalBinary); 4] = [
    ("leadsto", TemporalExpr::Leadsto),
    ("until", TemporalExpr::Until),
    ("or", TemporalExpr::Or),
    ("and", TemporalExpr::And),
];

/// A `let` group; `bindings` holds the finished ones.
struct LetGroup {
    start: usize,
    bindings: Vec<LetBinding>,
    names: std::collections::HashSet<String>,
}

struct OpenBinding {
    group: LetGroup,
    name: String,
    name_span: Span,
    annotation: Option<Type>,
}

/// A `match` after its scrutinee; `arms` holds the finished ones.
struct MatchGroup {
    start: usize,
    scrut: Box<Expr>,
    equation: Option<String>,
    arms: Vec<MatchArm>,
}

struct OpenArm {
    group: Box<MatchGroup>,
    start: usize,
    pat: Pattern,
    guard: Option<Expr>,
}

struct OpenIf {
    start: usize,
    condition: Box<Expr>,
    then_branch: Box<Expr>,
}

struct RecordGroup {
    start: usize,
    base: Option<Box<Expr>>,
    fields: Vec<RecordExprField>,
}

struct OpenField {
    group: RecordGroup,
    name: String,
    name_span: Span,
}

struct OpenRefinement {
    start: usize,
    name: String,
    carrier: Type,
}

struct ParenthesizedName {
    opening: Span,
    name: String,
    name_span: Span,
    /// Was the name written as a `ConId`?
    is_constructor: bool,
    /// The cursor after the `(`.
    resume_at: usize,
    /// `paren_peak` outside this `(`.
    outer_peak: usize,
}

struct TypeBinderPrefix {
    start: usize,
    name: String,
    domain: Type,
    former: fn(String, Box<Type>, Box<Type>, Span) -> Type,
}

struct OpenCtorPattern {
    start: usize,
    name: String,
    arguments: Vec<Pattern>,
}

struct OpenPatternField {
    start: usize,
    fields: Vec<FieldPat>,
    label: String,
    label_span: Span,
}

/// A declaration opened but not finished, for [`Parser::parse_decl_group`].
enum OpenDecl {
    Pub {
        start: usize,
    },
    Module {
        start: usize,
        name: String,
        decls: Vec<Decl>,
    },
}

type BinderFormer = fn(String, Box<Type>, Box<Expr>, Span) -> Expr;

/// A parsed `(x : A) ->` or `(x : A) ×`.
struct BinderPrefix {
    start: usize,
    name: String,
    domain: Box<Type>,
    former: BinderFormer,
}

/// An infix run with one operator after each operand so far.
#[derive(Default)]
struct InfixRun {
    operands: Vec<Expr>,
    operators: Vec<InfixOperator>,
}

pub struct Parser {
    tokens: Vec<(Token, Span)>,
    pos: usize,
    /// The original source — retained so a `temporal{}` block can carry its
    /// verbatim formula text (human-visible, not erased, `72 §4`).
    src: String,
    /// Expression `(` levels open at the cursor. Bounded by
    /// [`MAX_EXPR_PAREN_DEPTH`].
    paren_depth: usize,
    /// The largest `paren_depth` since the innermost open `(x :` of an
    /// expression. See [`Parser::classify_parenthesized_name`].
    paren_peak: usize,
    /// Set while parsing a declaration-dependent user-operator spine. A run
    /// of built-in operators alone becomes `EBinOp` at once.
    contains_infix_spine: bool,
    /// How many truncation bodies enclose the cursor.
    ///
    /// `‖` is SELF-DELIMITING -- one token opens and closes a truncation --
    /// so admitting it to an atom-start roster makes the closer look like an
    /// opener to the body's own application loop. This counter is what tells
    /// the two apart, and without it the widening is not a partial
    /// improvement but a REGRESSION: `‖x‖`, `f (‖x‖)` and `‖‖x‖‖` all stop
    /// parsing. Measured, not reasoned.
    ///
    /// **THE POLICY, because the counter does more than disambiguate.** It
    /// also WITHHOLDS argument-position truncation inside any truncation body,
    /// so a truncation can never contain a bare truncated argument. That is a
    /// deliberate choice -- a self-delimiting delimiter is genuinely ambiguous
    /// here and the parser must pick one -- and the escape hatch is grouping,
    /// this file's sanctioned spelling for an ambiguous bare token (see the
    /// `( operator_name )` production and its DO-NOT-DELETE comment).
    ///
    /// **The withholding is not uniformly a refusal, and that is the part to
    /// know.** Measured:
    ///
    /// ```text
    /// ‖f (‖x‖)‖      grouped        PARSES   -- the escape hatch
    /// ‖f ‖x‖‖        ONE argument   refused
    /// ‖f ‖x‖ ‖y‖‖    TWO arguments  PARSES, as (‖f‖ x) ‖‖y‖‖
    /// ```
    ///
    /// At two arguments the withholding SILENTLY RE-ASSOCIATES instead of
    /// refusing: the author wrote a truncation of `f ‖x‖ ‖y‖` and got an
    /// application of `‖f‖` to two arguments, with no diagnostic. The base
    /// rejected that source, so this is a clean rejection converted into a
    /// misparse -- the fail-open direction, admitted here rather than
    /// discovered later.
    ///
    /// **A refusal that depends on arity reads as categorical at the arity
    /// anyone tries first.** Probing the one-argument case suggests the
    /// enclosed form is closed; it is not.
    truncation_depth: usize,
}

impl Parser {
    pub fn new(tokens: Vec<(Token, Span)>, src: String) -> Self {
        Self {
            tokens,
            pos: 0,
            src,
            paren_depth: 0,
            paren_peak: 0,
            contains_infix_spine: false,
            truncation_depth: 0,
        }
    }

    // ----- cursor helpers -----

    fn peek(&self) -> &Token {
        &self.tokens[self.pos].0
    }

    fn peek_span(&self) -> &Span {
        &self.tokens[self.pos].1
    }

    fn lookahead(&self, n: usize) -> &Token {
        let idx = (self.pos + n).min(self.tokens.len() - 1);
        &self.tokens[idx].0
    }

    /// The span of the token `lookahead(n)` returns, clamped identically, so a
    /// diagnostic can point at a token the cursor has not reached yet.
    fn lookahead_span(&self, n: usize) -> &Span {
        let idx = (self.pos + n).min(self.tokens.len() - 1);
        &self.tokens[idx].1
    }

    fn advance(&mut self) -> (Token, Span) {
        let pair = self.tokens[self.pos].clone();
        if self.pos + 1 < self.tokens.len() {
            self.pos += 1;
        }
        pair
    }

    fn expect(&mut self, expected: &Token) -> Result<Span, ElabError> {
        let (tok, span) = self.advance();
        if &tok == expected {
            Ok(span)
        } else {
            Err(ElabError::ParseError {
                msg: format!("expected {:?}, found {:?}", expected, tok),
                span,
            })
        }
    }

    fn expect_ident(&mut self) -> Result<(String, Span), ElabError> {
        let (tok, span) = self.advance();
        match tok {
            Token::Ident(s) | Token::ConId(s) => Ok((s, span)),
            other => Err(ElabError::ParseError {
                msg: format!("expected identifier, found {:?}", other),
                span,
            }),
        }
    }

    /// A global name position accepts ordinary identifiers and user-defined
    /// symbolic operators. Local binders and module aliases continue to use
    /// `expect_ident`, keeping the new surface bounded to ordinary globals.
    fn expect_global_name(&mut self) -> Result<(String, Span), ElabError> {
        let (tok, span) = self.advance();
        match tok {
            Token::Ident(s) | Token::ConId(s) => Ok((s, span)),
            other => canonical_operator_name(&other)
                .map(|name| (name.to_owned(), span.clone()))
                .ok_or_else(|| ElabError::ParseError {
                    msg: format!("expected global name, found {:?}", other),
                    span,
                }),
        }
    }

    fn expect_con(&mut self) -> Result<(String, Span), ElabError> {
        let (tok, span) = self.advance();
        match tok {
            Token::ConId(s) => Ok((s, span)),
            other => Err(ElabError::ParseError {
                msg: format!("expected uppercase constructor name, found {:?}", other),
                span,
            }),
        }
    }

    fn at_eof(&self) -> bool {
        matches!(self.peek(), Token::Eof)
    }

    /// Extend `first` (a just-consumed `ConId`) with zero or more
    /// `. global-name` segments — `M.foo`, `M.N.Bar`, `M.<+>` (`33 §3.2`
    /// qualified reference syntax). Joins into a single dotted string;
    /// name resolution (`modules.rs`) splits it back apart at the last
    /// `.` to find the exporting module. Only triggered from a `ConId`
    /// start since qualifying modules are conventionally capitalized and
    /// a bare `.` is otherwise only a lambda-binder terminator (consumed
    /// directly by `enter_lambda`, never reaching here).
    fn parse_dotted(&mut self, first: String, first_span: Span) -> (String, Span) {
        let mut joined = first;
        let mut end = first_span.end;
        while matches!(self.peek(), Token::Dot)
            && (matches!(self.lookahead(1), Token::Ident(_) | Token::ConId(_))
                || canonical_operator_name(self.lookahead(1)).is_some())
        {
            self.advance(); // consume '.'
            let token = self.peek().clone();
            let seg_span = self.peek_span().clone();
            let seg = match token {
                Token::Ident(s) | Token::ConId(s) => s,
                other => canonical_operator_name(&other)
                    .expect("guarded by the global-name lookahead")
                    .to_owned(),
            };
            self.advance();
            joined.push('.');
            joined.push_str(&seg);
            end = seg_span.end;
        }
        (joined, Span::new(first_span.start, end))
    }

    /// `ConId ('.' ConId)*` — a dotted **module path** (`33 §3.2`), shared by
    /// `import`/`import … as`/selective `import`/`module`. Every
    /// component is a `ConId` (uppercase-initial, `31 §1`: module names are
    /// `conid`) — this mirrors the catalog taxonomy's path↔import identity
    /// (`docs/program/07-catalog-style-guide.md`, N dotted components → N-1
    /// directories + a leaf file). Distinct from `parse_dotted`, which also
    /// accepts a trailing lowercase `.ident` (expression-position field
    /// projection) — a module path never does: a bare `.` is never a valid
    /// decl-start token, so it's consumed eagerly and `expect_con` fails
    /// closed (rather than silently truncating the path) if what follows
    /// isn't uppercase.
    fn parse_dotted_module_path(&mut self) -> Result<(String, Span), ElabError> {
        let (first, first_span) = self.expect_con()?;
        let mut joined = first;
        let mut end = first_span.end;
        while matches!(self.peek(), Token::Dot) {
            self.advance(); // consume '.'
            let (seg, seg_span) = self.expect_con()?;
            joined.push('.');
            joined.push_str(&seg);
            end = seg_span.end;
        }
        Ok((joined, Span::new(first_span.start, end)))
    }

    // ----- declaration parsing -----

    pub fn parse_decls(&mut self) -> Result<Vec<Decl>, ElabError> {
        let mut decls = Vec::new();
        while !self.at_eof() {
            let group = self.parse_decl_group()?;
            if let Some(Decl::BoundaryDecl { span, .. }) = group.first() {
                if !decls.is_empty() {
                    return Err(ElabError::ParseError {
                        msg: "an anonymous program/package boundary must be \
                              the first unit header"
                            .to_string(),
                        span: span.clone(),
                    });
                }
            }
            decls.extend(group);
        }
        Ok(decls)
    }

    /// Parse one written declaration plus any postfix derive clause it owns.
    /// Postfix derive lowers to the existing real `DeriveDecl` generator path;
    /// it does not add a second derivation mechanism.
    ///
    /// `pub` and `module` contain declarations, so the ones open at the cursor
    /// are kept in `held` rather than on the native stack.
    fn parse_decl_group(&mut self) -> Result<Vec<Decl>, ElabError> {
        let mut held: Vec<OpenDecl> = Vec::new();
        loop {
            let start = self.peek_span().start;
            let mut finished = match self.peek() {
                Token::KwPub => {
                    self.advance();
                    held.push(OpenDecl::Pub { start });
                    continue;
                }
                Token::KwModule => {
                    self.advance();
                    let (name, _) = self.parse_dotted_module_path()?;
                    self.expect(&Token::LBrace)?;
                    held.push(OpenDecl::Module {
                        start,
                        name,
                        decls: Vec::new(),
                    });
                    Vec::new()
                }
                _ => {
                    let decl = self.parse_decl()?;
                    let decl = self.close_pub_markers(decl, &mut held)?;
                    self.parse_owned_derives(decl)?
                }
            };
            // `finished` belongs to the innermost open module, which may now
            // close and be finished itself.
            loop {
                let Some(OpenDecl::Module { decls, .. }) = held.last_mut() else {
                    return Ok(finished);
                };
                if !finished.is_empty() {
                    decls.append(&mut finished);
                    if matches!(self.peek(), Token::Semicolon) {
                        self.advance();
                    }
                }
                if !matches!(self.peek(), Token::RBrace | Token::Eof) {
                    break;
                }
                let end = self.peek_span().end;
                self.expect(&Token::RBrace)?;
                let Some(OpenDecl::Module { start, name, decls }) = held.pop() else {
                    unreachable!("the innermost open declaration is a module");
                };
                let module = Decl::ModuleDecl {
                    name,
                    decls,
                    span: Span::new(start, end),
                };
                finished = vec![self.close_pub_markers(module, &mut held)?];
            }
        }
    }

    /// Apply the `pub` markers written directly before `decl`, innermost first.
    fn close_pub_markers(
        &self,
        mut decl: Decl,
        held: &mut Vec<OpenDecl>,
    ) -> Result<Decl, ElabError> {
        while let Some(OpenDecl::Pub { start }) = held.last() {
            let span = Span::new(*start, decl.span().end);
            held.pop();
            decl = match pub_eligibility(&decl) {
                PubEligibility::Eligible => Decl::Pub(Box::new(decl)),
                PubEligibility::Ineligible(kind) => {
                    return Err(ElabError::ParseError {
                        msg: format!("`pub` is not permitted on {kind}"),
                        span,
                    })
                }
                PubEligibility::PublicSpace => {
                    return Err(ElabError::UnsupportedSpacePlacement {
                        placement: "public".to_string(),
                        span,
                    })
                }
            };
        }
        Ok(decl)
    }

    /// `decl` and the postfix derives it owns.
    fn parse_owned_derives(&mut self, decl: Decl) -> Result<Vec<Decl>, ElabError> {
        let derive_target = match decl.unwrap_pub() {
            Decl::DataDecl { name, .. } | Decl::ExplicitDataDecl { name, .. } => Some(name.clone()),
            _ => None,
        };
        let Some(data_name) = derive_target else {
            return Ok(vec![decl]);
        };

        let pub_start = if matches!(self.peek(), Token::KwPub)
            && matches!(self.lookahead(1), Token::KwDerive)
            && matches!(self.lookahead(2), Token::LParen)
        {
            let start = self.peek_span().start;
            self.advance();
            Some(start)
        } else {
            None
        };

        let mut group = vec![decl];
        if matches!(self.peek(), Token::KwDerive) && matches!(self.lookahead(1), Token::LParen) {
            let derives = self.parse_postfix_derives(data_name)?;
            if let Some(start) = pub_start {
                let end = derives
                    .last()
                    .expect("a parsed postfix derive has at least one class")
                    .span()
                    .end;
                return Err(ElabError::ParseError {
                    msg: "`pub` is not permitted on a postfix `derive` clause".to_string(),
                    span: Span::new(start, end),
                });
            }
            group.extend(derives);
        }
        Ok(group)
    }

    fn parse_postfix_derives(&mut self, data_name: String) -> Result<Vec<Decl>, ElabError> {
        let start = self.peek_span().start;
        self.advance(); // consume `derive`
        self.expect(&Token::LParen)?;
        let mut class_names = Vec::new();
        loop {
            class_names.push(self.expect_ident()?.0);
            if matches!(self.peek(), Token::Comma) {
                self.advance();
                continue;
            }
            break;
        }
        let end = self.expect(&Token::RParen)?.end;
        Ok(class_names
            .into_iter()
            .map(|class_name| Decl::DeriveDecl {
                class_name,
                data_name: data_name.clone(),
                span: Span::new(start, end),
            })
            .collect())
    }

    /// One declaration other than `pub` and `module`, which
    /// [`Self::parse_decl_group`] keeps open.
    fn parse_decl(&mut self) -> Result<Decl, ElabError> {
        let start = self.peek_span().start;
        match self.peek().clone() {
            Token::KwInfixl => self.parse_fixity_decl(start, FixityAssoc::Left),
            Token::KwInfixr => self.parse_fixity_decl(start, FixityAssoc::Right),
            Token::KwInfix => self.parse_fixity_decl(start, FixityAssoc::NonAssociative),
            Token::KwSpace => self.parse_space_decl(start),
            Token::KwMut => Err(ElabError::MutationOutsideSpace {
                construct: "mut".to_string(),
                span: self.peek_span().clone(),
            }),
            Token::KwConst => self.parse_view_decl(start, false, DefKeyword::Const),
            Token::KwFn => self.parse_view_decl(start, false, DefKeyword::Fn),
            Token::KwProc => self.parse_view_decl(start, false, DefKeyword::Proc),
            Token::KwLet => self.parse_let_decl(start),
            Token::KwProve => self.parse_prove_decl(start),
            Token::KwProp => self.parse_prop_decl(start),
            Token::KwTheorem => self.parse_theorem_decl(start),
            Token::KwAxiom => self.parse_axiom_decl(start),
            Token::KwProof => self.parse_attached_proof_decl(start),
            Token::KwLaw => self.parse_law_decl(start),
            Token::KwData => self.parse_data_decl(start),
            Token::KwDef => self.parse_type_alias_decl(start),
            Token::KwTypeReserved => Err(ElabError::ParseError {
                msg: "'type' is reserved and is no longer a declaration keyword; \
                      use 'def' to define a type (refinement or alias)"
                    .to_string(),
                span: self.peek_span().clone(),
            }),
            Token::KwForeign => self.parse_foreign_decl(start),
            Token::KwTemporal => self.parse_temporal_decl(start),
            Token::KwRecord => self.parse_record_decl(start),
            Token::KwClass => self.parse_class_decl(start),
            Token::KwInstance => self.parse_instance_decl(start),
            Token::KwDerive => self.parse_derive_decl(start),
            Token::KwImport => self.parse_import_decl(start),
            Token::KwExport => self.parse_export_decl(start),
            Token::KwUseReserved => Err(ElabError::ParseError {
                msg: "`use` is retired (ADR-0015); use `import M`, `import M as N`, or \
                      `import M (…)` for a provenance-preserving import."
                    .to_string(),
                span: self.peek_span().clone(),
            }),
            Token::KwProgram => self.parse_boundary_decl(start, BoundaryKind::Program),
            Token::KwPackage => self.parse_boundary_decl(start, BoundaryKind::Package),
            other => Err(ElabError::ParseError {
                msg: format!(
                    "expected 'const', 'fn', 'proc', 'let', 'prove', 'prop', 'theorem', 'proof', \
                     'law', 'data', 'def', 'foreign', 'temporal', 'record', 'class', 'instance', \
                     'derive', 'module', 'import', 'export', \
                     'pub', 'program', 'package', or 'space proc', found {:?}",
                    other
                ),
                span: self.peek_span().clone(),
            }),
        }
    }

    fn parse_fixity_decl(
        &mut self,
        start: usize,
        associativity: FixityAssoc,
    ) -> Result<Decl, ElabError> {
        self.advance();
        let (precedence, precedence_span) = match self.advance() {
            (Token::Nat(precedence), span) if precedence <= 9 => (precedence as u8, span),
            (Token::Nat(precedence), span) => {
                return Err(ElabError::InvalidFixityPrecedence {
                    written: precedence.to_string(),
                    span,
                });
            }
            (Token::IntLit(precedence), span) => {
                return Err(ElabError::InvalidFixityPrecedence {
                    written: precedence.to_string(),
                    span,
                });
            }
            (other, span) => {
                return Err(ElabError::ParseError {
                    msg: format!("expected fixity precedence in 0..=9, found {:?}", other),
                    span,
                });
            }
        };
        let _ = precedence_span;
        let (operator_token, operator_span) = self.advance();
        let Some(operator) = canonical_operator_name(&operator_token).map(str::to_owned) else {
            return Err(ElabError::ParseError {
                msg: format!(
                    "expected user-defined symbolic operator, found {:?}",
                    operator_token
                ),
                span: operator_span,
            });
        };
        let span = Span::new(start, operator_span.end);
        Ok(Decl::FixityDecl {
            fixity: Fixity {
                associativity,
                precedence,
            },
            operator,
            operator_span,
            span,
        })
    }

    /// `{ field = value, … }` or `{ base | field = value, … }`.
    fn enter_record_expr(&mut self, frames: &mut Frames) -> Result<Step, ElabError> {
        let start = self.peek_span().start;
        self.advance();
        let (first, first_span) = self.expect_ident()?;
        let mut group = RecordGroup {
            start,
            base: None,
            fields: Vec::new(),
        };
        if matches!(self.peek(), Token::Pipe) {
            self.advance();
            group.base = Some(Box::new(Expr::EVar(first, first_span)));
        } else if matches!(self.peek(), Token::Eq) {
            return Ok(self.enter_record_value(group, first, first_span, frames));
        } else if matches!(self.peek(), Token::Comma | Token::RBrace) {
            group.fields.push(punned_field(first, first_span));
        } else {
            return Err(ElabError::ParseError {
                msg: "expected equals, comma, closing brace, or pipe after record field".into(),
                span: self.peek_span().clone(),
            });
        }
        self.continue_record_expr(group, frames)
    }

    fn enter_record_value(
        &mut self,
        group: RecordGroup,
        name: String,
        name_span: Span,
        frames: &mut Frames,
    ) -> Step {
        self.advance(); // consume '='
        frames.push(ExprFrame::RecordValue(Box::new(OpenField {
            group,
            name,
            name_span,
        })));
        Step::Enter(Entry::Expr)
    }

    /// The fields after the first field or the base.
    fn continue_record_expr(
        &mut self,
        mut group: RecordGroup,
        frames: &mut Frames,
    ) -> Result<Step, ElabError> {
        while !matches!(self.peek(), Token::RBrace) {
            if !group.fields.is_empty() {
                self.expect(&Token::Comma)?;
            }
            if matches!(self.peek(), Token::RBrace) {
                break;
            }
            let (name, name_span) = self.expect_ident()?;
            if matches!(self.peek(), Token::Eq) {
                return Ok(self.enter_record_value(group, name, name_span, frames));
            } else if matches!(self.peek(), Token::Comma | Token::RBrace) {
                group.fields.push(punned_field(name, name_span));
            } else {
                return Err(ElabError::ParseError {
                    msg: "expected equals, comma, or closing brace after record field".into(),
                    span: self.peek_span().clone(),
                });
            }
        }
        self.expect(&Token::RBrace)?;
        let end = self.tokens[self.pos - 1].1.end;
        Ok(Step::Expr(Expr::ERecord {
            base: group.base,
            fields: group.fields,
            span: Span::new(group.start, end),
        }))
    }

    fn parse_boundary_decl(&mut self, start: usize, kind: BoundaryKind) -> Result<Decl, ElabError> {
        self.advance(); // consume `program` / `package`
        let mut end = self.tokens[self.pos.saturating_sub(1)].1.end;

        if let Token::Ident(name) | Token::ConId(name) = self.peek().clone() {
            return Err(ElabError::NamedBoundaryHeader {
                name,
                span: self.peek_span().clone(),
            });
        }

        let admits = if matches!(self.peek(), Token::KwAdmits) {
            self.advance();
            let mut paths = Vec::new();
            loop {
                let (path, span) = self.parse_dotted_module_path()?;
                paths.push(path);
                end = span.end;
                if !matches!(self.peek(), Token::Comma) {
                    break;
                }
                self.advance();
            }
            Some(paths)
        } else {
            None
        };

        let mut allow_root_execution = false;
        let capabilities = if matches!(self.peek(), Token::KwCapabilities) {
            if kind == BoundaryKind::Package {
                return Err(ElabError::PackageCapabilitiesNotAllowed {
                    span: self.peek_span().clone(),
                });
            }
            self.advance();
            let mut declarations = Vec::new();
            loop {
                let (family, family_span) = self.expect_con()?;
                if family != "FS" && family != "Process" && family != "Net" && family != "Resolve" {
                    return Err(ElabError::UnknownCapabilityFamily {
                        family,
                        span: family_span,
                    });
                }
                if declarations
                    .iter()
                    .any(|decl: &CapabilityDecl| decl.family == family)
                {
                    return Err(ElabError::DuplicateCapabilityFamily {
                        family,
                        span: family_span,
                    });
                }
                let mut follow_within_scope = false;
                let (authority, root, classes) = if family == "FS" {
                    let (authority, authority_span) = self.expect_con()?;
                    if !FS_LEVELS.contains(&authority.as_str()) {
                        return Err(ElabError::InvalidCapabilityAuthority {
                            family,
                            authority,
                            allowed: &FS_LEVELS,
                            span: authority_span,
                        });
                    }
                    end = authority_span.end;
                    let root = if let Token::Str(root) = self.peek().clone() {
                        let root_span = self.peek_span().clone();
                        self.advance();
                        let bytes = root.into_bytes();
                        if ken_host::FsRootSpec::parse_declared(&bytes).is_none() {
                            return Err(ElabError::ParseError {
                                msg: "FS root must be absolute or begin with './' or '~/'"
                                    .to_string(),
                                span: root_span,
                            });
                        }
                        end = root_span.end;
                        Some(bytes)
                    } else {
                        None
                    };
                    if matches!(self.peek(), Token::ConId(_)) {
                        let (word, word_span) = self.expect_con()?;
                        if word != "FollowWithinScope" {
                            return Err(ElabError::ParseError {
                                msg: format!(
                                    "expected 'FollowWithinScope' or ',' after the FS \
                                     declaration, found '{word}'"
                                ),
                                span: word_span,
                            });
                        }
                        end = word_span.end;
                        follow_within_scope = true;
                    }
                    (authority, root, Vec::new())
                } else if family == "Net" {
                    // One or more space-separated class names, delimited by
                    // the next capability comma. `+` is grammar metanotation,
                    // never a token in the source header.
                    let mut classes = Vec::new();
                    let (class, span) = self.expect_con()?;
                    let mut current = (class, span);
                    loop {
                        if !NET_CLASSES.contains(&current.0.as_str()) {
                            return Err(ElabError::InvalidCapabilityAuthority {
                                family,
                                authority: current.0,
                                allowed: &NET_CLASSES,
                                span: current.1,
                            });
                        }
                        if classes.contains(&current.0) {
                            return Err(ElabError::ParseError {
                                msg: format!("duplicate Net class '{}'", current.0),
                                span: current.1,
                            });
                        }
                        end = current.1.end;
                        classes.push(current.0);
                        if !matches!(self.peek(), Token::ConId(_)) {
                            break;
                        }
                        current = self.expect_con()?;
                    }
                    (String::new(), None, classes)
                } else if family == "Resolve" {
                    // Spec 38 §1.13.3: `Resolve Table "<path>"`. `Table` is
                    // the only trust source; its path takes the FS-root
                    // declared forms. The runner, not the program, reads it.
                    let (source, source_span) = self.expect_con()?;
                    if !RESOLVE_SOURCES.contains(&source.as_str()) {
                        return Err(ElabError::InvalidCapabilityAuthority {
                            family,
                            authority: source,
                            allowed: &RESOLVE_SOURCES,
                            span: source_span,
                        });
                    }
                    let Token::Str(path) = self.peek().clone() else {
                        return Err(ElabError::ParseError {
                            msg: "Resolve Table needs a table path".to_string(),
                            span: self.peek_span().clone(),
                        });
                    };
                    let path_span = self.peek_span().clone();
                    self.advance();
                    let bytes = path.into_bytes();
                    if ken_host::FsRootSpec::parse_declared(&bytes).is_none() {
                        return Err(ElabError::ParseError {
                            msg: "Resolve table path must be absolute or begin with './' or '~/'"
                                .to_string(),
                            span: path_span,
                        });
                    }
                    end = path_span.end;
                    (source, Some(bytes), Vec::new())
                } else {
                    // Process is an explicit grant, not a second authority family.
                    end = family_span.end;
                    (String::new(), None, Vec::new())
                };
                declarations.push(CapabilityDecl {
                    family,
                    authority,
                    classes,
                    root,
                    follow_within_scope,
                });
                if !matches!(self.peek(), Token::Comma) {
                    break;
                }
                self.advance();
                if matches!(self.peek(), Token::ConId(name) if name == "RootExecution") {
                    self.advance();
                    let (allow, allow_span) = self.expect_con()?;
                    if allow != "Allow" {
                        return Err(ElabError::ParseError {
                            msg: format!("expected 'Allow' after 'RootExecution', found '{allow}'"),
                            span: allow_span,
                        });
                    }
                    end = allow_span.end;
                    allow_root_execution = true;
                    break;
                }
            }
            Some(declarations)
        } else {
            None
        };

        Ok(Decl::BoundaryDecl {
            kind,
            admits,
            capabilities,
            allow_root_execution,
            span: Span::new(start, end),
        })
    }

    fn parse_space_decl(&mut self, start: usize) -> Result<Decl, ElabError> {
        self.advance(); // consume 'space'
        if matches!(self.peek(), Token::KwProc) {
            return self.parse_view_decl(start, true, DefKeyword::Proc);
        }

        let (name, _) = self.expect_con()?;
        self.expect(&Token::LBrace)?;
        let mut cells = Vec::new();
        let mut operations = Vec::new();
        while !matches!(self.peek(), Token::RBrace) {
            match self.peek().clone() {
                Token::KwMut => {
                    let cell_start = self.peek_span().start;
                    self.advance();
                    let (cell_name, _) = self.expect_ident()?;
                    self.expect(&Token::Colon)?;
                    let ty = self.parse_type()?;
                    self.expect(&Token::Eq)?;
                    let init = self.parse_expr()?;
                    let end = init.span().end;
                    cells.push(SpaceCell {
                        name: cell_name,
                        ty,
                        init,
                        span: Span::new(cell_start, end),
                    });
                }
                Token::KwProc => {
                    let op_start = self.peek_span().start;
                    let mut decl = self.parse_view_decl(op_start, true, DefKeyword::Proc)?;
                    let Decl::ViewDecl {
                        name,
                        params,
                        ret_ty,
                        requires,
                        ensures,
                        constraints,
                        visits,
                        body,
                        span,
                        ..
                    } = &mut decl
                    else {
                        unreachable!("parse_view_decl always returns ViewDecl")
                    };
                    if !constraints.is_empty() {
                        return Err(ElabError::ParseError {
                            msg: "`where` constraints on a space operation are not supported"
                                .to_string(),
                            span: span.clone(),
                        });
                    }
                    let ret_ty = ret_ty.take().ok_or_else(|| ElabError::ParseError {
                        msg: "a space operation requires an explicit return type".to_string(),
                        span: span.clone(),
                    })?;
                    operations.push(SpaceOperation {
                        name: std::mem::take(name),
                        params: std::mem::take(params),
                        ret_ty,
                        requires: std::mem::take(requires),
                        ensures: std::mem::take(ensures),
                        visits: visits.take(),
                        body: std::mem::replace(body, Expr::EUniv(None, Span::zero())),
                        span: span.clone(),
                    });
                }
                other => {
                    return Err(ElabError::ParseError {
                        msg: format!(
                            "expected `mut`, `proc`, or `}}` inside space `{name}`, found {other:?}"
                        ),
                        span: self.peek_span().clone(),
                    })
                }
            }
            if matches!(self.peek(), Token::Semicolon) {
                self.advance();
            }
        }
        let end = self.peek_span().end;
        self.advance();
        if cells.is_empty() {
            return Err(ElabError::ParseError {
                msg: format!("space `{name}` must declare at least one `mut` cell"),
                span: Span::new(start, end),
            });
        }
        Ok(Decl::SpaceDecl {
            name,
            cells,
            operations,
            span: Span::new(start, end),
        })
    }

    fn parse_view_decl(
        &mut self,
        start: usize,
        is_space_op: bool,
        keyword: DefKeyword,
    ) -> Result<Decl, ElabError> {
        self.advance(); // consume definition keyword
        let (name, _) = self.expect_global_name()?;

        let mut params = Vec::new();
        if matches!(self.peek(), Token::LParen) && matches!(self.lookahead(1), Token::RParen) {
            self.advance();
            self.advance();
        }
        while matches!(self.peek(), Token::LParen)
            && matches!(self.lookahead(1), Token::Ident(_) | Token::ConId(_))
        {
            if self.is_binder_ahead() {
                params.push(self.parse_binder()?);
            } else {
                break;
            }
        }

        let ret_ty = if matches!(self.peek(), Token::Colon) {
            self.advance();
            Some(self.parse_type()?)
        } else {
            None
        };

        // V1 contract clauses: zero or more `requires φ` then `ensures ψ`
        let mut requires = Vec::new();
        while matches!(self.peek(), Token::KwRequires) {
            self.advance(); // consume 'requires'
            requires.push(self.parse_prop_expr()?);
        }
        let mut ensures = Vec::new();
        while matches!(self.peek(), Token::KwEnsures) {
            self.advance(); // consume 'ensures'
            ensures.push(self.parse_prop_expr()?);
        }

        // Def-path constraints share the instance parser and representation.
        // Keep `;` accepted for landed declarations while comma is the unified
        // spelling.
        let constraints = self.parse_instance_constraints(true, false)?;

        let visits = if self.is_contextual_ident("visits") {
            self.advance(); // consume contextual 'visits'
            Some(self.parse_effect_row_syntax()?)
        } else {
            None
        };

        self.expect(&Token::Eq)?;
        let body = self.parse_expr()?;
        let end = body.span().end;

        Ok(Decl::ViewDecl {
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
            span: Span::new(start, end),
        })
    }

    fn is_binder_ahead(&self) -> bool {
        if !matches!(self.peek(), Token::LParen) {
            return false;
        }
        let mut i = 1;
        while matches!(self.lookahead(i), Token::Ident(_) | Token::ConId(_)) {
            i += 1;
        }
        i > 1 && matches!(self.lookahead(i), Token::Colon)
    }

    fn parse_binder(&mut self) -> Result<Binder, ElabError> {
        let start = self.peek_span().start;
        self.expect(&Token::LParen)?;
        let mut names = Vec::new();
        while matches!(self.peek(), Token::Ident(_) | Token::ConId(_)) {
            let (n, _) = self.expect_ident()?;
            names.push(n);
        }
        if names.is_empty() {
            return Err(ElabError::ParseError {
                msg: "binder needs at least one name".to_string(),
                span: self.peek_span().clone(),
            });
        }
        self.expect(&Token::Colon)?;
        let ty = self.parse_type()?;
        let end = self.peek_span().end;
        self.expect(&Token::RParen)?;
        Ok(Binder {
            names,
            ty,
            span: Span::new(start, end),
        })
    }

    fn is_implicit_binder_ahead(&self) -> bool {
        if !matches!(self.peek(), Token::LBrace) {
            return false;
        }
        let mut i = 1;
        while matches!(self.lookahead(i), Token::Ident(_) | Token::ConId(_)) {
            i += 1;
        }
        i > 1 && matches!(self.lookahead(i), Token::Colon)
    }

    fn parse_implicit_binder(&mut self) -> Result<Binder, ElabError> {
        let start = self.peek_span().start;
        self.expect(&Token::LBrace)?;
        let mut names = Vec::new();
        while matches!(self.peek(), Token::Ident(_) | Token::ConId(_)) {
            let (n, _) = self.expect_ident()?;
            names.push(n);
        }
        if names.is_empty() {
            return Err(ElabError::ParseError {
                msg: "implicit binder needs at least one name".to_string(),
                span: self.peek_span().clone(),
            });
        }
        self.expect(&Token::Colon)?;
        let ty = self.parse_type()?;
        let end = self.peek_span().end;
        self.expect(&Token::RBrace)?;
        Ok(Binder {
            names,
            ty,
            span: Span::new(start, end),
        })
    }

    fn parse_binders(&mut self) -> Result<Vec<Binder>, ElabError> {
        let mut params = Vec::new();
        while matches!(self.peek(), Token::LParen)
            && matches!(self.lookahead(1), Token::Ident(_) | Token::ConId(_))
        {
            if self.is_binder_ahead() {
                params.push(self.parse_binder()?);
            } else {
                break;
            }
        }
        Ok(params)
    }

    fn parse_let_decl(&mut self, start: usize) -> Result<Decl, ElabError> {
        self.advance(); // consume 'let'
        let (name, _) = self.expect_ident()?;
        let ty = if matches!(self.peek(), Token::Colon) {
            self.advance();
            Some(self.parse_type()?)
        } else {
            None
        };
        self.expect(&Token::Eq)?;
        let val = self.parse_expr()?;
        let end = val.span().end;
        Ok(Decl::LetDecl {
            name,
            ty,
            val,
            span: Span::new(start, end),
        })
    }

    /// `prove name : φ`
    fn parse_prove_decl(&mut self, start: usize) -> Result<Decl, ElabError> {
        self.advance(); // consume 'prove'
        let (name, _) = self.expect_ident()?;
        self.expect(&Token::Colon)?;
        let prop = self.parse_prop_expr()?;
        let end = prop.span().end;
        Ok(Decl::ProveDecl {
            name,
            prop,
            span: Span::new(start, end),
        })
    }

    /// `prop P binder* : Omega where { intro : P ... ; ... }`
    fn parse_prop_decl(&mut self, start: usize) -> Result<Decl, ElabError> {
        self.advance(); // consume 'prop'
        let (name, _) = self.expect_con()?;
        let params = self.parse_binders()?;
        self.expect(&Token::Colon)?;
        let ret_ty = self.parse_type()?;
        let mut intros = Vec::new();
        if matches!(self.peek(), Token::KwWhere) {
            self.advance();
            self.expect(&Token::LBrace)?;
            while !matches!(self.peek(), Token::RBrace | Token::Eof) {
                let intro_start = self.peek_span().start;
                let (intro_name, _) = self.expect_ident()?;
                self.expect(&Token::Colon)?;
                let ty = self.parse_type()?;
                let intro_end = ty.span().end;
                intros.push(PropIntro {
                    name: intro_name,
                    ty,
                    span: Span::new(intro_start, intro_end),
                });
                if matches!(self.peek(), Token::Semicolon) {
                    self.advance();
                } else if !matches!(self.peek(), Token::RBrace) {
                    return Err(ElabError::ParseError {
                        msg: "expected ';' or '}' after prop intro".to_string(),
                        span: self.peek_span().clone(),
                    });
                }
            }
            self.expect(&Token::RBrace)?;
        }
        let end = self.tokens[self.pos - 1].1.end;
        Ok(Decl::PropDecl {
            name,
            params,
            ret_ty,
            intros,
            span: Span::new(start, end),
        })
    }

    /// `theorem name binder* : theorem = proof`
    fn parse_theorem_decl(&mut self, start: usize) -> Result<Decl, ElabError> {
        self.advance(); // consume 'theorem'
        let (name, _) = self.expect_ident()?;
        let params = self.parse_binders()?;
        self.expect(&Token::Colon)?;
        let theorem = self.parse_type()?;
        self.expect(&Token::Eq)?;
        let body = self.parse_expr()?;
        let end = body.span().end;
        Ok(Decl::TheoremDecl {
            name,
            params,
            theorem,
            body,
            span: Span::new(start, end),
        })
    }

    /// `axiom name : theorem`
    fn parse_axiom_decl(&mut self, start: usize) -> Result<Decl, ElabError> {
        self.advance(); // consume 'axiom'
        let (name, _) = self.expect_ident()?;
        self.expect(&Token::Colon)?;
        let theorem = self.parse_type()?;
        let end = theorem.span().end;
        Ok(Decl::AxiomDecl {
            name,
            theorem,
            span: Span::new(start, end),
        })
    }

    /// `proof p for subject binder* : theorem = proof`
    fn parse_attached_proof_decl(&mut self, start: usize) -> Result<Decl, ElabError> {
        self.advance(); // consume 'proof'
        let (proof_name, _) = self.expect_ident()?;
        self.expect_contextual_ident("for")?;
        let subject = self.parse_path()?;
        let params = self.parse_binders()?;
        self.expect(&Token::Colon)?;
        let theorem = self.parse_type()?;
        self.expect(&Token::Eq)?;
        let body = self.parse_expr()?;
        let end = body.span().end;
        Ok(Decl::AttachedProofDecl {
            proof_name,
            subject,
            params,
            theorem,
            body,
            span: Span::new(start, end),
        })
    }

    /// `temporal name { φ }` — a delegated temporal obligation (`72 §4`).
    ///
    /// The body is a `temporal{}` formula (keywords `(oracle)`/`OQ-syntax`,
    /// contextual operator words) that elaborates to the §3 constructors and
    /// is tagged `delegated`.
    fn parse_temporal_decl(&mut self, start: usize) -> Result<Decl, ElabError> {
        self.advance(); // consume 'temporal'
        let (name, _) = self.expect_ident()?;
        let lb_span = self.expect(&Token::LBrace)?;
        let formula = self.parse_temporal_formula()?;
        let rb_span = self.expect(&Token::RBrace)?;
        // Verbatim formula text between `{` and `}` — human-visible in source
        // (the property appears verbatim, not erased, `72 §4`).
        let source = self.src[lb_span.end..rb_span.start].trim().to_string();
        Ok(Decl::TemporalDecl {
            name,
            formula,
            source,
            span: Span::new(start, rb_span.end),
        })
    }

    /// A `temporal{}` formula — recursive descent with precedence
    /// (loosest → tightest): `leadsto`, `until`, `or`, `and`, prefix
    /// (`not`/`eventually`/`always`/`next`), atom. Operator words are
    /// contextual: lowercase identifiers matched by name (only `temporal`
    /// itself is a lexer keyword), so the grammar adds no global keywords.
    fn parse_temporal_formula(&mut self) -> Result<TemporalExpr, ElabError> {
        match self.run(Entry::Temporal(0))? {
            Step::Temporal(formula) => Ok(formula),
            _ => unreachable!("a temporal entry yields a formula"),
        }
    }

    fn enter_temporal(&mut self, level: usize, frames: &mut Frames) -> Result<Step, ElabError> {
        if level < TEMPORAL_BINARY.len() {
            frames.push(TemporalFrame::Operand { level, lhs: None });
            return Ok(Step::Enter(Entry::Temporal(level + 1)));
        }
        // Prefix operators — right-associative (a prefix op wraps the next
        // prefix-or-atom). `top`/`true` are NOT operators (they are atoms).
        let former = match self.peek() {
            Token::Ident(word) => match word.as_str() {
                "not" => Some(TemporalExpr::Not as fn(Box<TemporalExpr>) -> TemporalExpr),
                "eventually" => Some(TemporalExpr::Eventually as _),
                "always" => Some(TemporalExpr::Always as _),
                "next" => Some(TemporalExpr::Next as _),
                _ => None,
            },
            _ => None,
        };
        if let Some(former) = former {
            self.advance();
            frames.push(TemporalFrame::Prefix(former));
            return Ok(Step::Enter(Entry::Temporal(level)));
        }
        if matches!(self.peek(), Token::LParen) {
            self.advance();
            frames.push(TemporalFrame::Paren);
            return Ok(Step::Enter(Entry::Temporal(0)));
        }
        self.parse_t_atom().map(Step::Temporal)
    }

    /// Give a finished formula to the level that was waiting for it.
    fn resume_temporal(
        &mut self,
        frame: TemporalFrame,
        value: TemporalExpr,
        frames: &mut Frames,
    ) -> Result<Step, ElabError> {
        match frame {
            TemporalFrame::Operand { level, lhs } => {
                let (word, former) = TEMPORAL_BINARY[level];
                let formula = match lhs {
                    Some(lhs) => former(lhs, Box::new(value)),
                    None => value,
                };
                if !self.is_contextual_ident(word) {
                    return Ok(Step::Temporal(formula));
                }
                self.advance();
                frames.push(TemporalFrame::Operand {
                    level,
                    lhs: Some(Box::new(formula)),
                });
                Ok(Step::Enter(Entry::Temporal(level + 1)))
            }
            TemporalFrame::Prefix(former) => Ok(Step::Temporal(former(Box::new(value)))),
            TemporalFrame::Paren => {
                self.expect(&Token::RParen)?;
                Ok(Step::Temporal(value))
            }
        }
    }

    fn parse_t_atom(&mut self) -> Result<TemporalExpr, ElabError> {
        match self.peek().clone() {
            Token::Ident(s) | Token::ConId(s) => {
                if is_temporal_operator(&s) {
                    return Err(ElabError::ParseError {
                        msg: format!("unexpected temporal operator '{}' in atom position", s),
                        span: self.peek_span().clone(),
                    });
                }
                self.advance();
                Ok(TemporalExpr::Atom(s))
            }
            other => Err(ElabError::ParseError {
                msg: format!("expected a temporal formula atom, found {:?}", other),
                span: self.peek_span().clone(),
            }),
        }
    }

    fn is_contextual_ident(&self, ident: &str) -> bool {
        matches!(self.peek(), Token::Ident(s) if s == ident)
    }

    fn expect_contextual_ident(&mut self, ident: &str) -> Result<Span, ElabError> {
        match self.peek().clone() {
            Token::Ident(s) if s == ident => {
                let span = self.peek_span().clone();
                self.advance();
                Ok(span)
            }
            other => Err(ElabError::ParseError {
                msg: format!("expected '{}', found {:?}", ident, other),
                span: self.peek_span().clone(),
            }),
        }
    }

    fn parse_path(&mut self) -> Result<String, ElabError> {
        let (mut path, _) = self.expect_ident()?;
        while matches!(self.peek(), Token::Dot)
            && matches!(self.lookahead(1), Token::Ident(_) | Token::ConId(_))
        {
            self.advance();
            let (seg, _) = self.expect_ident()?;
            path.push('.');
            path.push_str(&seg);
        }
        Ok(path)
    }

    /// `law Name (param) { field : φ ; … }`
    fn parse_law_decl(&mut self, start: usize) -> Result<Decl, ElabError> {
        self.advance(); // consume 'law'
        let (name, _) = self.expect_ident()?;
        self.expect(&Token::LParen)?;
        let (param, _) = self.expect_ident()?;
        self.expect(&Token::RParen)?;
        self.expect(&Token::LBrace)?;
        let mut fields = Vec::new();
        while !matches!(self.peek(), Token::RBrace | Token::Eof) {
            let (field_name, _) = self.expect_ident()?;
            self.expect(&Token::Colon)?;
            let prop = self.parse_prop_expr()?;
            fields.push((field_name, prop));
            if matches!(self.peek(), Token::Semicolon) {
                self.advance();
            }
        }
        let end = self.peek_span().end;
        self.expect(&Token::RBrace)?;
        Ok(Decl::LawDecl {
            name,
            param,
            fields,
            span: Span::new(start, end),
        })
    }

    /// `class C (A : Type) { field : Type ; … }` — typeclass declaration
    /// (`33 §5`). The single type param is optional; bare `A` defaults to
    /// `Type0`, while `(A : K)` carries an explicit kind.
    fn parse_class_decl(&mut self, start: usize) -> Result<Decl, ElabError> {
        self.advance(); // consume 'class'
        let (name, _) = self.expect_ident()?;
        let mut param_kind = None;
        // Optional single type parameter `(A : K)` or bare ident `A`.
        let param = if matches!(self.peek(), Token::LParen) {
            self.advance();
            let (p, _) = self.expect_ident()?;
            self.expect(&Token::Colon)?;
            param_kind = Some(self.parse_type()?);
            self.expect(&Token::RParen)?;
            Some(p)
        } else if matches!(self.peek(), Token::Ident(_) | Token::ConId(_)) {
            let (p, _) = self.expect_ident()?;
            Some(p)
        } else {
            None
        };
        self.expect(&Token::LBrace)?;
        let mut fields = Vec::new();
        while !matches!(self.peek(), Token::RBrace | Token::Eof) {
            let purity = match self.peek() {
                Token::KwConst => {
                    self.advance();
                    Some(DefKeyword::Const)
                }
                Token::KwFn => {
                    self.advance();
                    Some(DefKeyword::Fn)
                }
                Token::KwProc => {
                    self.advance();
                    Some(DefKeyword::Proc)
                }
                _ => None,
            };
            let (field_name, _) = self.expect_ident()?;
            self.expect(&Token::Colon)?;
            let ty = self.parse_type()?;
            fields.push(ClassField {
                purity,
                name: field_name,
                ty,
            });
            if matches!(self.peek(), Token::Semicolon) {
                self.advance();
            }
        }
        let end = self.peek_span().end;
        self.expect(&Token::RBrace)?;
        Ok(Decl::ClassDecl {
            name,
            param,
            param_kind,
            fields,
            span: Span::new(start, end),
        })
    }

    /// `record Point { x : Int, y : Int }` — named-field record declaration.
    fn parse_record_decl(&mut self, start: usize) -> Result<Decl, ElabError> {
        self.advance(); // consume 'record'
        let (name, _) = self.expect_ident()?;
        self.expect(&Token::LBrace)?;
        let mut fields = Vec::new();
        while !matches!(self.peek(), Token::RBrace | Token::Eof) {
            let (field_name, _) = self.expect_ident()?;
            self.expect(&Token::Colon)?;
            let ty = self.parse_type()?;
            fields.push((field_name, ty));
            if matches!(self.peek(), Token::Comma) {
                self.advance();
            } else if !matches!(self.peek(), Token::RBrace) {
                return Err(ElabError::ParseError {
                    msg: "expected ',' or '}' after record field".to_string(),
                    span: self.peek_span().clone(),
                });
            }
        }
        let end = self.peek_span().end;
        self.expect(&Token::RBrace)?;
        Ok(Decl::RecordDecl {
            name,
            fields,
            span: Span::new(start, end),
        })
    }

    /// `instance C HeadType [where C1 T1, C2 T2] { field = expr ; … }`
    /// (`33 §5`, `39 §6`).
    fn parse_instance_decl(&mut self, start: usize) -> Result<Decl, ElabError> {
        self.advance(); // consume 'instance'
        let class_name_start = self.peek_span().start;
        let class_name = self.parse_path()?;
        let class_name_span = Span::new(class_name_start, self.tokens[self.pos - 1].1.end);
        let head_type = self.parse_atom_type_app()?;
        let constraints = self.parse_instance_constraints(false, true)?;
        self.expect(&Token::LBrace)?;
        let mut fields = Vec::new();
        while !matches!(self.peek(), Token::RBrace | Token::Eof) {
            let (field_name, _) = self.expect_ident()?;
            self.expect(&Token::Eq)?;
            let expr = self.parse_expr()?;
            fields.push((field_name, expr));
            if matches!(self.peek(), Token::Semicolon) {
                self.advance();
            }
        }
        let end = self.peek_span().end;
        self.expect(&Token::RBrace)?;
        Ok(Decl::InstanceDecl {
            class_name,
            class_name_span,
            head_type,
            constraints,
            fields,
            span: Span::new(start, end),
        })
    }

    /// Parse the shared def/instance `where` grammar. Def declarations retain
    /// semicolon compatibility; instances retain their historical optional
    /// trailing comma before `{`.
    fn parse_instance_constraints(
        &mut self,
        accept_semicolon: bool,
        accept_trailing_comma: bool,
    ) -> Result<Vec<crate::ast::InstanceConstraint>, ElabError> {
        let mut constraints = Vec::new();
        if !matches!(self.peek(), Token::KwWhere) {
            return Ok(constraints);
        }
        self.advance(); // consume 'where'
        loop {
            let (binder, cname, cty) = if matches!(self.peek(), Token::LParen) {
                self.advance();
                let (binder, _) = self.expect_ident()?;
                self.expect(&Token::Colon)?;
                let cname = self.parse_path()?;
                let cty = self.parse_type()?;
                self.expect(&Token::RParen)?;
                (Some(binder), cname, cty)
            } else {
                let cname = self.parse_path()?;
                let cty = self.parse_type_app()?;
                (None, cname, cty)
            };
            constraints.push(crate::ast::InstanceConstraint {
                class_name: cname,
                head_type: cty,
                binder,
            });

            let is_separator = matches!(self.peek(), Token::Comma)
                || (accept_semicolon && matches!(self.peek(), Token::Semicolon));
            if !is_separator {
                break;
            }
            let was_comma = matches!(self.peek(), Token::Comma);
            self.advance();
            if accept_trailing_comma && was_comma && matches!(self.peek(), Token::LBrace) {
                break;
            }
        }
        Ok(constraints)
    }

    /// `derive ClassName for DataName` (`33 §5.6`, `39 §6.6`).
    fn parse_derive_decl(&mut self, start: usize) -> Result<Decl, ElabError> {
        self.advance(); // consume 'derive'
        let class_name = self.parse_path()?;
        // consume 'for' as a contextual keyword (it's an Ident token)
        match self.peek().clone() {
            Token::Ident(s) if s == "for" => {
                self.advance();
            }
            other => {
                return Err(ElabError::ParseError {
                    msg: format!("expected 'for' in derive declaration, found {:?}", other),
                    span: self.peek_span().clone(),
                });
            }
        }
        // A qualified import keeps the data head's checked identity through
        // resolution. Retain the former constructor-token requirement.
        if !matches!(self.peek(), Token::ConId(_)) {
            return Err(ElabError::ParseError {
                msg: format!("expected data constructor name, found {:?}", self.peek()),
                span: self.peek_span().clone(),
            });
        }
        let data_name = self.parse_path()?;
        let end = self.tokens[self.pos - 1].1.end;
        Ok(Decl::DeriveDecl {
            class_name,
            data_name,
            span: Span::new(start, end),
        })
    }

    /// `import M.N` | `import M.N as O` |
    /// `import M.N (foo, Bar as Baz)` (`33 §3.2`).
    fn parse_import_decl(&mut self, start: usize) -> Result<Decl, ElabError> {
        self.advance(); // consume 'import'
        let (module, _) = self.parse_dotted_module_path()?;
        let kind = match self.peek().clone() {
            Token::Ident(s) if s == "as" => {
                self.advance();
                let (alias, _) = self.expect_ident()?;
                crate::ast::ImportKind::Aliased(alias)
            }
            Token::LParen => crate::ast::ImportKind::Selective(self.parse_parenthesized_items()?),
            _ => crate::ast::ImportKind::Qualified,
        };
        let end = self.tokens[self.pos - 1].1.end;
        Ok(Decl::ImportDecl {
            module,
            kind,
            span: Span::new(start, end),
        })
    }

    fn parse_item_rename(&mut self, name: String) -> Result<crate::ast::ImportItem, ElabError> {
        let rename = if matches!(self.peek(), Token::Ident(s) if s == "as") {
            self.advance();
            Some(self.expect_global_name()?.0)
        } else {
            None
        };
        Ok(crate::ast::ImportItem { name, rename })
    }

    fn parse_parenthesized_items(&mut self) -> Result<Vec<crate::ast::ImportItem>, ElabError> {
        self.expect(&Token::LParen)?;
        let mut items = Vec::new();
        loop {
            let name = self.expect_global_name()?.0;
            items.push(self.parse_item_rename(name)?);
            if matches!(self.peek(), Token::Comma) {
                self.advance();
                continue;
            }
            break;
        }
        self.expect(&Token::RParen)?;
        Ok(items)
    }

    fn parse_remaining_export_items(
        &mut self,
        first: String,
    ) -> Result<Vec<crate::ast::ImportItem>, ElabError> {
        let mut items = vec![self.parse_item_rename(first)?];
        while matches!(self.peek(), Token::Comma) {
            self.advance();
            let name = self.expect_global_name()?.0;
            items.push(self.parse_item_rename(name)?);
        }
        Ok(items)
    }

    /// `export M.N (foo, Bar as baz)` | `export foo, Bar as baz`
    /// (`33 §3.2`). A leading module path is a facade iff its next token is
    /// `(`; without the selection list, `export M` is the one-item in-scope
    /// form rather than a degenerate facade.
    fn parse_export_decl(&mut self, start: usize) -> Result<Decl, ElabError> {
        self.advance(); // consume `export`
        let form = if matches!(self.peek(), Token::ConId(_)) {
            let (candidate, _) = self.parse_dotted_module_path()?;
            if matches!(self.peek(), Token::LParen) {
                crate::ast::ExportForm::Facade {
                    module: candidate,
                    items: self.parse_parenthesized_items()?,
                }
            } else {
                crate::ast::ExportForm::InScope {
                    items: self.parse_remaining_export_items(candidate)?,
                }
            }
        } else {
            let first = self.expect_global_name()?.0;
            crate::ast::ExportForm::InScope {
                items: self.parse_remaining_export_items(first)?,
            }
        };
        let end = self.tokens[self.pos - 1].1.end;
        Ok(Decl::ExportDecl {
            form,
            span: Span::new(start, end),
        })
    }

    /// `data D p₁…pₙ = C₁ τ₁₁… | C₂ τ₂₁… | …`
    /// or `data D (Δp) : Δi -> Type where { C : ... ; ... }`.
    ///
    /// The legacy `=` arm remains deliberately narrow: constructors are
    /// `ConId type_atom*`, never `ConId : ctor_type`.
    fn parse_data_decl(&mut self, start: usize) -> Result<Decl, ElabError> {
        self.advance(); // consume 'data'
        let (name, _) = self.expect_con()?;

        let mut legacy_params = Vec::new();
        while matches!(self.peek(), Token::Ident(_) | Token::ConId(_)) {
            let (p, _) = self.expect_ident()?;
            legacy_params.push(p);
        }

        let mut explicit_params = Vec::new();
        while self.is_binder_ahead() {
            explicit_params.push(self.parse_binder()?);
        }

        if matches!(self.peek(), Token::Colon) {
            if !legacy_params.is_empty() {
                return Err(ElabError::ParseError {
                    msg: "explicit data family parameters must use binder syntax".to_string(),
                    span: self.peek_span().clone(),
                });
            }
            return self.parse_explicit_data_decl(start, name, explicit_params);
        }

        if !explicit_params.is_empty() {
            return Err(ElabError::ParseError {
                msg: "parenthesized data parameters require an explicit family ':'".to_string(),
                span: explicit_params
                    .first()
                    .map(|p| p.span.clone())
                    .unwrap_or_else(|| self.peek_span().clone()),
            });
        }

        self.expect(&Token::Eq)?;

        // Parse constructor list: `C₁ τ… | C₂ τ… | …` — possibly empty
        // (`data D =` declares a zero-constructor type, e.g. `Empty`; the
        // kernel already admits zero-constructor inductives, `10-kernel/14
        // §1`).
        let mut ctors = Vec::new();
        if matches!(self.peek(), Token::ConId(_)) {
            loop {
                let ctor = self.parse_ctor_decl()?;
                ctors.push(ctor);
                if matches!(self.peek(), Token::Pipe) {
                    self.advance(); // consume `|`
                } else {
                    break;
                }
            }
        }

        let end = ctors.last().map(|c| c.span.end).unwrap_or(start);
        Ok(Decl::DataDecl {
            name,
            type_params: legacy_params,
            ctors,
            span: Span::new(start, end),
        })
    }

    fn parse_explicit_data_decl(
        &mut self,
        start: usize,
        name: String,
        params: Vec<Binder>,
    ) -> Result<Decl, ElabError> {
        self.expect(&Token::Colon)?;
        let family = self.parse_type()?;
        self.expect(&Token::KwWhere)?;
        self.expect(&Token::LBrace)?;
        // The constructor list may be empty — `data D : Type where { }`
        // declares a zero-constructor type (the kernel already admits
        // zero-constructor inductives, `10-kernel/14 §1`).
        let mut ctors = Vec::new();
        while !matches!(self.peek(), Token::RBrace | Token::Eof) {
            ctors.push(self.parse_explicit_data_ctor()?);
            if matches!(self.peek(), Token::Semicolon) {
                self.advance();
            } else if !matches!(self.peek(), Token::RBrace) {
                return Err(ElabError::ParseError {
                    msg: "expected ';' or '}' after data constructor".to_string(),
                    span: self.peek_span().clone(),
                });
            }
        }
        let end = self.peek_span().end;
        self.expect(&Token::RBrace)?;
        Ok(Decl::ExplicitDataDecl {
            name,
            params,
            family,
            ctors,
            span: Span::new(start, end),
        })
    }

    fn parse_explicit_data_ctor(&mut self) -> Result<ExplicitDataCtor, ElabError> {
        if matches!(self.peek(), Token::ConId(_)) && matches!(self.lookahead(1), Token::Colon) {
            let start = self.peek_span().start;
            let (name, _) = self.expect_con()?;
            self.expect(&Token::Colon)?;
            let signature = self.parse_constructor_signature()?;
            let end = signature.span.end;
            Ok(ExplicitDataCtor::Signature {
                name,
                signature,
                span: Span::new(start, end),
            })
        } else {
            self.parse_ctor_decl().map(ExplicitDataCtor::Simple)
        }
    }

    fn parse_constructor_signature(&mut self) -> Result<ConstructorSignature, ElabError> {
        let start = self.peek_span().start;
        let mut args = Vec::new();
        loop {
            if self.is_binder_ahead() {
                let binder = self.parse_binder()?;
                if matches!(self.peek(), Token::Arrow) {
                    self.advance();
                    args.push(ConstructorSignatureArg::Explicit(binder));
                    continue;
                }
                let result = self.binder_result_expr(binder)?;
                let end = result.span().end;
                return Ok(ConstructorSignature {
                    args,
                    result,
                    span: Span::new(start, end),
                });
            }

            if self.is_implicit_binder_ahead() {
                let binder = self.parse_implicit_binder()?;
                if matches!(self.peek(), Token::Arrow) {
                    self.advance();
                    args.push(ConstructorSignatureArg::Implicit(binder));
                    continue;
                }
                return Err(ElabError::ParseError {
                    msg: "implicit constructor binder must be followed by '->'".to_string(),
                    span: binder.span,
                });
            }

            let expr = self.parse_infix_expr()?;
            if matches!(self.peek(), Token::Arrow) {
                self.advance();
                args.push(ConstructorSignatureArg::Anonymous(expr));
            } else {
                let end = expr.span().end;
                return Ok(ConstructorSignature {
                    args,
                    result: expr,
                    span: Span::new(start, end),
                });
            }
        }
    }

    fn binder_result_expr(&self, binder: Binder) -> Result<Expr, ElabError> {
        if binder.names.len() == 1 {
            let name = binder.names[0].clone();
            Ok(Expr::EAsc(
                Box::new(Expr::EVar(name, binder.span.clone())),
                Box::new(binder.ty),
                binder.span,
            ))
        } else {
            Err(ElabError::ParseError {
                msg: "constructor result cannot be a binder group".to_string(),
                span: binder.span,
            })
        }
    }

    /// `C τ₁ τ₂ …` or `C { f : τ₁, g : τ₂ }` — one constructor in a `data`
    /// declaration. Record-style labels are declaration metadata only; the
    /// constructor telescope remains positional in declaration order.
    fn parse_ctor_decl(&mut self) -> Result<CtorDecl, ElabError> {
        let start = self.peek_span().start;
        let (name, _) = self.expect_con()?;
        if matches!(self.peek(), Token::LBrace) {
            return self.parse_named_ctor_decl(name, start);
        }
        let mut args = Vec::new();
        // Collect type atoms (stop at `|`, `=`, `\n`-equivalent token starts, EOF)
        while self.can_start_atom_type() {
            args.push(self.parse_atom_type_app()?);
        }
        let end = if args.is_empty() {
            self.tokens[self.pos - 1].1.end
        } else {
            args.last().unwrap().span().end
        };
        Ok(CtorDecl {
            name,
            args,
            field_labels: None,
            span: Span::new(start, end),
        })
    }

    fn parse_named_ctor_decl(&mut self, name: String, start: usize) -> Result<CtorDecl, ElabError> {
        self.expect(&Token::LBrace)?;
        if matches!(self.peek(), Token::RBrace | Token::Eof) {
            return Err(ElabError::ParseError {
                msg: format!("constructor `{name}` field list requires at least one field"),
                span: self.peek_span().clone(),
            });
        }

        let mut args = Vec::new();
        let mut field_labels = Vec::new();
        loop {
            let (field, field_span) = self.expect_ident()?;
            if field_labels.iter().any(|existing| existing == &field) {
                return Err(ElabError::ParseError {
                    msg: format!("duplicate field `{field}` in constructor `{name}`"),
                    span: field_span,
                });
            }
            self.expect(&Token::Colon)?;
            let ty = self.parse_type()?;
            field_labels.push(field);
            args.push(ty);

            match self.peek() {
                Token::Comma => {
                    self.advance();
                    if matches!(self.peek(), Token::RBrace) {
                        return Err(ElabError::ParseError {
                            msg: format!("constructor `{name}` field list has a trailing comma"),
                            span: self.peek_span().clone(),
                        });
                    }
                }
                Token::RBrace => break,
                other => {
                    return Err(ElabError::ParseError {
                        msg: format!(
                            "expected ',' or '}}' in constructor `{name}` field list, found {other:?}"
                        ),
                        span: self.peek_span().clone(),
                    });
                }
            }
        }

        let end = self.peek_span().end;
        self.expect(&Token::RBrace)?;
        Ok(CtorDecl {
            name,
            args,
            field_labels: Some(field_labels),
            span: Span::new(start, end),
        })
    }

    /// `def T = A` — surface definition (refinement or alias); was `type`
    /// before SURF-def-refinement (`33 §1`).
    fn parse_type_alias_decl(&mut self, start: usize) -> Result<Decl, ElabError> {
        self.advance(); // consume 'def'
        if let Token::Ident(head) = self.peek().clone() {
            return Err(ElabError::ParseError {
                msg: format!(
                    "'def' defines a type (refinement or alias); use 'fn' for a \
                     function or 'const' for a value (found lowercase head '{}')",
                    head
                ),
                span: self.peek_span().clone(),
            });
        }
        let (name, _) = self.expect_con()?;
        self.expect(&Token::Eq)?;
        let ty = self.parse_type()?;
        let end = ty.span().end;
        Ok(Decl::TypeAlias {
            name,
            ty,
            span: Span::new(start, end),
        })
    }

    /// `foreign f : T = "symbol" "library" [pure] [E1, E2, …]` (`38 §2.1`).
    ///
    /// Keyword spellings are `(oracle)` — the exact tokens are finalized by
    /// the build team. This implementation uses `foreign`, `pure` (as a
    /// contextual ident), and effect labels as ConIds.
    ///
    /// `Token::Str` is escape-decoded uniformly for every string literal in
    /// the language (LANG-SURFACE-LITERAL-ESCAPES), which made `\0` and every
    /// other Unicode control character newly expressible inside a `foreign`
    /// symbol/library name -- a C-ABI name-truncation vector once a loader
    /// consumer lands. `reject_foreign_name_control_characters` is
    /// producer-side hygiene for exactly that: it rejects control characters
    /// in these two names only. It is deliberately NOT a well-formed-C-
    /// symbol-name policy (no length/charset/leading-digit rule), does not
    /// validate any other string in the language, and must never move to
    /// `lexer.rs` -- that site decodes every string literal, and a check
    /// there would forbid `"\0"` in ordinary string data.
    fn parse_foreign_decl(&mut self, start: usize) -> Result<Decl, ElabError> {
        self.advance(); // consume 'foreign'
        let (name, _) = self.expect_ident()?;
        self.expect(&Token::Colon)?;
        let ty = self.parse_type()?;
        self.expect(&Token::Eq)?;
        // symbol string literal
        let symbol = match self.advance() {
            (Token::Str(s), span) => {
                Self::reject_foreign_name_control_characters("symbol", &s, span)?;
                s
            }
            (other, span) => {
                return Err(ElabError::ParseError {
                    msg: format!("expected string literal for symbol name, found {:?}", other),
                    span,
                });
            }
        };
        // library string literal
        let library = match self.advance() {
            (Token::Str(s), span) => {
                Self::reject_foreign_name_control_characters("library", &s, span)?;
                s
            }
            (other, span) => {
                return Err(ElabError::ParseError {
                    msg: format!(
                        "expected string literal for library name, found {:?}",
                        other
                    ),
                    span,
                });
            }
        };
        // optional `pure` contextual keyword
        let is_pure = if matches!(self.peek(), Token::Ident(s) if s == "pure") {
            self.advance();
            true
        } else {
            false
        };
        // optional `[E1, E2, …]` effect-row annotation
        let visits = if matches!(self.peek(), Token::LBracket) {
            self.advance(); // consume '['
            let mut labels = Vec::new();
            while !matches!(self.peek(), Token::RBracket | Token::Eof) {
                let (label, _) = self.expect_ident()?;
                labels.push(label);
                if matches!(self.peek(), Token::Comma) {
                    self.advance();
                }
            }
            let end = self.peek_span().end;
            self.expect(&Token::RBracket)?;
            let _ = end;
            labels
        } else {
            Vec::new()
        };
        let end = self.peek_span().start;
        Ok(Decl::ForeignDecl {
            name,
            ty,
            symbol,
            library,
            is_pure,
            visits,
            span: Span::new(start, end),
        })
    }

    /// LANG-FOREIGN-NAME-CONTROL-CHARS D1. Rejects a `foreign` symbol/
    /// library name (already escape-decoded by the shared lexer) that
    /// contains a Unicode control character -- at minimum U+0000. This is
    /// producer-side hygiene only: NOT a well-formed-C-symbol-name policy
    /// (no charset/length/leading-digit rule), and it validates no other
    /// string in the language. `span` is the string literal's own span, so
    /// the diagnostic points at the offending literal, not the `foreign`
    /// keyword.
    fn reject_foreign_name_control_characters(
        which: &'static str,
        decoded: &str,
        span: Span,
    ) -> Result<(), ElabError> {
        if let Some(character) = decoded.chars().find(|c| c.is_control()) {
            return Err(ElabError::ForeignNameControlCharacter {
                which,
                character,
                span,
            });
        }
        Ok(())
    }

    /// Parse `[...]` effect-row syntax (`36 §1.5`).
    ///
    /// Accepted shapes:
    /// - `[Console, FS]` — concrete row
    /// - `[e]` — bare row variable
    /// - `[Console | e]` — open row with concrete heads and a variable tail
    pub fn parse_effect_row_syntax(&mut self) -> Result<EffectRowSyntax, ElabError> {
        let start = self.peek_span().start;
        self.expect(&Token::LBracket)?;

        let mut heads = Vec::new();
        let mut tail = None;
        while !matches!(self.peek(), Token::RBracket | Token::Eof) {
            let (name, span) = self.expect_ident()?;
            let is_row_var = name
                .chars()
                .next()
                .map(|c| c.is_lowercase())
                .unwrap_or(false);

            if is_row_var {
                if heads.is_empty() && tail.is_none() {
                    tail = Some(name);
                    break;
                }
                return Err(ElabError::ParseError {
                    msg: "row variable must appear as bare [e] or as the tail in [E | e]"
                        .to_string(),
                    span,
                });
            }

            heads.push(name);
            match self.peek() {
                Token::Comma => {
                    self.advance();
                }
                Token::Pipe => {
                    self.advance();
                    let (tail_name, tail_span) = self.expect_ident()?;
                    let tail_is_var = tail_name
                        .chars()
                        .next()
                        .map(|c| c.is_lowercase())
                        .unwrap_or(false);
                    if !tail_is_var {
                        return Err(ElabError::ParseError {
                            msg: "open row tail must be a lowercase row variable".to_string(),
                            span: tail_span,
                        });
                    }
                    tail = Some(tail_name);
                    break;
                }
                _ => {}
            }
        }

        let end = self.peek_span().end;
        self.expect(&Token::RBracket)?;
        Ok(EffectRowSyntax {
            heads,
            tail,
            span: Span::new(start, end),
        })
    }

    // ----- type parsing -----

    pub fn parse_type(&mut self) -> Result<Type, ElabError> {
        self.run_type(Entry::Type)
    }

    fn run_type(&mut self, entry: Entry) -> Result<Type, ElabError> {
        match self.run(entry)? {
            Step::Type(ty) => Ok(ty),
            _ => unreachable!("a type entry yields a type"),
        }
    }

    fn enter_type(&mut self, frames: &mut Frames) -> Result<Step, ElabError> {
        if matches!(self.peek(), Token::LParen) && self.is_dep_pi_ahead() {
            let start = self.peek_span().start;
            self.advance(); // '('
            let (name, _) = self.expect_ident()?;
            self.expect(&Token::Colon)?;
            frames.push(TypeFrame::BinderDomain { start, name });
            return Ok(Step::Enter(Entry::Type));
        }
        // `{ x : A | φ }` — refinement type (`21 §6.1`).
        if matches!(self.peek(), Token::LBrace) {
            let start = self.peek_span().start;
            self.advance(); // '{'
            let (name, _) = self.expect_ident()?;
            self.expect(&Token::Colon)?;
            frames.push(TypeFrame::RefinementCarrier { start, name });
            return Ok(Step::Enter(Entry::Type));
        }
        // Parse the base type (possibly applied to type args)
        frames.push(TypeFrame::Arrow);
        Ok(Step::Enter(Entry::TypeApp))
    }

    /// Give a finished type to the level that was waiting for it.
    fn resume_type(
        &mut self,
        frame: TypeFrame,
        value: Type,
        frames: &mut Frames,
    ) -> Result<Step, ElabError> {
        match frame {
            TypeFrame::Ascription { subject } => {
                let span = Span::merge(subject.span(), value.span());
                Ok(Step::Expr(Expr::EAsc(subject, Box::new(value), span)))
            }
            TypeFrame::ParenthesizedName(held) => {
                self.classify_parenthesized_name(*held, value, frames)
            }
            TypeFrame::LetAnnotation(mut binding) => {
                binding.annotation = Some(value);
                self.enter_let_value(binding, frames)
            }
            TypeFrame::Arrow => {
                if !matches!(self.peek(), Token::Arrow) {
                    return Ok(Step::Type(value));
                }
                self.advance();
                let row = if matches!(self.peek(), Token::LBracket) {
                    Some(self.parse_effect_row_syntax()?)
                } else {
                    None
                };
                frames.push(TypeFrame::ArrowCodomain(Box::new((value, row))));
                Ok(Step::Enter(Entry::Type)) // right-assoc
            }
            TypeFrame::ArrowCodomain(prefix) => {
                let (domain, row) = *prefix;
                let span = Span::merge(domain.span(), value.span());
                let (domain, codomain) = (Box::new(domain), Box::new(value));
                Ok(Step::Type(match row {
                    Some(row) => Type::TEffectArr(domain, row, codomain, span),
                    None => Type::TArr(domain, codomain, span),
                }))
            }
            TypeFrame::BinderDomain { start, name } => {
                self.expect(&Token::RParen)?;
                let former = match self.peek() {
                    Token::Arrow => Type::TPi,
                    Token::Times => Type::TSigma,
                    _ => {
                        return Err(ElabError::ParseError {
                            msg: "expected `->` or `×` after dependent binder".into(),
                            span: self.peek_span().clone(),
                        });
                    }
                };
                self.advance();
                frames.push(TypeFrame::BinderCodomain(Box::new(TypeBinderPrefix {
                    start,
                    name,
                    domain: value,
                    former,
                })));
                Ok(Step::Enter(Entry::Type))
            }
            TypeFrame::BinderCodomain(prefix) => {
                let TypeBinderPrefix {
                    start,
                    name,
                    domain,
                    former,
                } = *prefix;
                let span = Span::new(start, value.span().end);
                Ok(Step::Type(former(
                    name,
                    Box::new(domain),
                    Box::new(value),
                    span,
                )))
            }
            TypeFrame::AppHead => Ok(self.continue_type_app(value, frames)),
            TypeFrame::AppArgument { function } => {
                let span = Span::merge(function.span(), value.span());
                let applied = Type::TApp(function, Box::new(value), span);
                Ok(self.continue_type_app(applied, frames))
            }
            TypeFrame::Paren { start } => {
                self.expect(&Token::RParen)?;
                // Type atoms must retain the delimiters they consumed. A
                // declaration ending at this type's span otherwise drops its
                // final `)` when the formatter selects its source tokens.
                let mut value = value;
                *value.span_mut() = Span::new(start, self.tokens[self.pos - 1].1.end);
                Ok(Step::Type(value))
            }
            TypeFrame::Truncation { start } => {
                self.truncation_depth -= 1;
                self.expect(&Token::TruncBar)?;
                let end = self.tokens[self.pos - 1].1.end;
                Ok(Step::Type(Type::TTrunc(
                    Box::new(value),
                    Span::new(start, end),
                )))
            }
            TypeFrame::RefinementCarrier { start, name } => {
                self.expect(&Token::Pipe)?;
                frames.push(ExprFrame::RefinementPredicate(Box::new(OpenRefinement {
                    start,
                    name,
                    carrier: value,
                })));
                Ok(Step::Enter(Entry::Expr))
            }
        }
    }

    /// The type-application loop: take one more argument, or finish.
    fn continue_type_app(&mut self, ty: Type, frames: &mut Frames) -> Step {
        if !self.can_start_atom_type() {
            return Step::Type(ty);
        }
        frames.push(TypeFrame::AppArgument {
            function: Box::new(ty),
        });
        Step::Enter(Entry::TypeAtom)
    }

    /// Parse a (possibly applied) type: `T a b`.
    fn parse_type_app(&mut self) -> Result<Type, ElabError> {
        self.run_type(Entry::TypeApp)
    }

    /// Parse a type atom followed by zero or more atom-type args (for ctor decl args).
    fn parse_atom_type_app(&mut self) -> Result<Type, ElabError> {
        // In ctor decl context, we parse ONE atom-level type (no arrow, no leading Pi).
        self.run_type(Entry::TypeAtom)
    }

    /// AC-1 and AC-9: DERIVED from [`TypeAtomForm`], with the type side's two
    /// negative guards preserved in the exclusion layer rather than restated
    /// here. `BinderName` is the load-bearing one -- without it `(x : T)`
    /// offers `x` to a type-application loop as another atom argument and the
    /// binder is consumed.
    fn can_start_atom_type(&self) -> bool {
        self.can_start_atom::<TypeAtomForm>()
    }

    /// The first [`StartExclusion`] that vetoes an atom start here, if any.
    ///
    /// **Separated from the admitted set because the two do different jobs.**
    /// An admitted set answers *"could this token begin an atom?"*; an
    /// exclusion answers *"is this occurrence of that token something else?"*
    /// Only the first looks like a roster, and a closure that models atom
    /// starts as a predicate over `peek()` alone silently drops the second --
    /// which is fail-open in type parsing, and invisible to any control that
    /// only checks admissions.
    fn atom_start_exclusion(&self, position: AtomPosition) -> Option<StartExclusion> {
        StartExclusion::ALL
            .into_iter()
            .find(|exclusion| exclusion.applies_in(position) && exclusion.holds_at(self))
    }

    fn is_dep_pi_ahead(&self) -> bool {
        if !matches!(self.peek(), Token::LParen) {
            return false;
        }
        if !matches!(self.lookahead(1), Token::Ident(_) | Token::ConId(_)) {
            return false;
        }
        matches!(self.lookahead(2), Token::Colon)
    }

    /// One type atom. A parenthesized or truncated type pushes a frame; every
    /// other form finishes here.
    fn enter_type_atom(&mut self, frames: &mut Frames) -> Result<Step, ElabError> {
        let start = self.peek_span().start;
        // AC-1: the ONLY way into an arm below. A parse arm is reachable iff
        // `admits` said yes, so the start test and the parse cannot drift.
        //
        // The exclusions are NOT consulted here. This is the head of a type
        // atom, and `can_start_atom_type` is what governs whether a
        // CONTINUATION may begin one -- which is why a nested `‖‖A‖‖` reaches
        // the truncation arm at depth 1.
        let Some(form) = TypeAtomForm::at(self) else {
            return Err(ElabError::ParseError {
                msg: format!("expected a type, found {:?}", self.peek()),
                span: self.peek_span().clone(),
            });
        };
        Ok(Step::Type(match form {
            TypeAtomForm::Universe => {
                self.advance();
                let level = if let Token::Nat(n) = self.peek().clone() {
                    self.advance();
                    Some(n)
                } else {
                    None
                };
                Type::TUniv(level, Span::new(start, self.tokens[self.pos - 1].1.end))
            }
            TypeAtomForm::Ctor => {
                let Token::ConId(s) = self.peek().clone() else {
                    return Err(self.atom_form_drift(form));
                };
                let span = self.peek_span().clone();
                self.advance();
                let (name, span) = self.parse_dotted(s, span);
                Type::TVar(name, span)
            }
            TypeAtomForm::Var => {
                let Token::Ident(s) = self.peek().clone() else {
                    return Err(self.atom_form_drift(form));
                };
                let head_span = self.peek_span().clone();
                self.advance();
                // `d.Query` -- named-field projection in TYPE position
                // (`33 §6.3`, `58b §1`), so a parameter can be typed by a
                // projection from an EARLIER parameter in the same telescope.
                //
                // THE HEAD'S CASE IS THE DISAMBIGUATOR, and it already was
                // before this production existed. `parse_dotted` -- which folds
                // `.segment` chains into a qualified module-path name
                // (`33 §3.2`) -- is reachable ONLY from the `ConId` arm above,
                // because module components are `conid` (`31 §1`). A LOWERCASE
                // head therefore cannot begin a module path, so nothing here
                // competes with a qualified reference and no lookahead past the
                // dot is needed to tell them apart. Measured at `5492ff97a`:
                // `(q : Bag.Query)` reached RESOLUTION and failed as
                // `UnresolvedCon "Bag.Query"`, while `(q : d.query)` failed in
                // the PARSER at the dot -- two different stages, decided by the
                // head's case alone.
                //
                // This strictly WIDENS the grammar: before this arm a lowercase
                // head followed by `.` was a parse error in every type
                // position, so no program that parsed before it changes
                // meaning.
                //
                // Which tokens may follow the dot, and how the two categories
                // diverge, is stated once at `ProjectionFieldToken`. Read it
                // there; do not re-derive the divergence from this guard.
                if !matches!(self.peek(), Token::Dot) {
                    return Ok(Step::Type(Type::TVar(s, head_span)));
                }
                match projection_field_token(self.lookahead(1)) {
                    Some(ProjectionFieldToken::Ident(_) | ProjectionFieldToken::ConId(_)) => {}
                    Some(ProjectionFieldToken::Positional(index)) => {
                        // Not optional and not new scope: consuming `Token::Dot`
                        // here is what brings `(q : d.1)` into this production's
                        // reach at all. Without this arm the input falls through
                        // to a generic `expected RParen, found Dot`, which points
                        // at the paren rather than at the unsupported form.
                        let dot_span = self.peek_span().clone();
                        let index_span = self.lookahead_span(1).clone();
                        return Err(ElabError::ParseError {
                            msg: format!(
                                "positional projection `.{index}` is not available in type \
                                 position; name the field instead"
                            ),
                            span: Span::new(dot_span.start, index_span.end),
                        });
                    }
                    None => return Ok(Step::Type(Type::TVar(s, head_span))),
                }
                let mut base = Expr::EVar(s, head_span.clone());
                let mut field = String::new();
                let mut span = head_span.clone();
                let mut consumed_one = false;
                while matches!(self.peek(), Token::Dot)
                    && matches!(
                        projection_field_token(self.lookahead(1)),
                        Some(ProjectionFieldToken::Ident(_) | ProjectionFieldToken::ConId(_))
                    )
                {
                    // Fold the previously-taken field back into the expression
                    // spine so `d.a.Query` nests left-associatively and only the
                    // OUTERMOST projection becomes the type node.
                    if consumed_one {
                        base = Expr::EProj(Box::new(base), field.clone(), span.clone());
                    }
                    consumed_one = true;
                    self.advance(); // consume '.'
                    let segment = match projection_field_token(self.peek()) {
                        Some(ProjectionFieldToken::Ident(segment))
                        | Some(ProjectionFieldToken::ConId(segment)) => segment,
                        _ => unreachable!("guarded by the lookahead above"),
                    };
                    let segment_span = self.peek_span().clone();
                    self.advance();
                    field = segment;
                    // The span covers the projection itself -- head through
                    // field -- never the enclosing declaration. Both rejection
                    // diagnostics are located by it.
                    span = Span::new(head_span.start, segment_span.end);
                }
                Type::TProj(Box::new(base), field, span)
            }
            TypeAtomForm::Paren => {
                self.advance();
                frames.push(TypeFrame::Paren { start });
                return Ok(Step::Enter(Entry::Type));
            }
            // `‖A‖` in annotation position (LANG-TRUNC-INTRO-DIAGNOSTIC-REMEDIES
            // D1). Same token both sides, symmetric with `(A)`: consume the
            // opener, parse a full type, require the matching closer. Mirrors the
            // expression-position `Expr::ETrunc` production.
            TypeAtomForm::Truncation => {
                self.advance();
                self.truncation_depth += 1;
                frames.push(TypeFrame::Truncation { start });
                return Ok(Step::Enter(Entry::Type));
            }
        }))
    }

    // ----- expression parsing -----

    /// Parse a proposition expression (for `requires`, `ensures`, `prove` bodies,
    /// and law fields). Same grammar as `parse_expr` for V1 but allows `old`.
    fn parse_prop_expr(&mut self) -> Result<Expr, ElabError> {
        self.parse_expr()
    }

    pub fn parse_expr(&mut self) -> Result<Expr, ElabError> {
        self.run_expr(Entry::Expr)
    }

    /// One infix run, without a following arrow.
    fn parse_infix_expr(&mut self) -> Result<Expr, ElabError> {
        self.run_expr(Entry::Infix)
    }

    fn run_expr(&mut self, entry: Entry) -> Result<Expr, ElabError> {
        match self.run(entry)? {
            Step::Expr(expr) => Ok(expr),
            _ => unreachable!("an expression entry yields an expression"),
        }
    }

    /// Run the grammar from `entry` to its value. See [`Frames`].
    ///
    /// The depth counters describe the open frames, so an error, which drops
    /// the frames, also restores the counters.
    fn run(&mut self, entry: Entry) -> Result<Step, ElabError> {
        let depths = (self.paren_depth, self.truncation_depth);
        let result = self.run_frames(entry);
        if result.is_err() {
            (self.paren_depth, self.truncation_depth) = depths;
        }
        result
    }

    fn run_frames(&mut self, entry: Entry) -> Result<Step, ElabError> {
        let mut frames = Frames::default();
        let mut step = Step::Enter(entry);
        loop {
            step = match step {
                Step::Enter(entry) => self.enter(entry, &mut frames)?,
                value => match (frames.0.pop(), value) {
                    (None, value) => return Ok(value),
                    (Some(Frame::Expr(frame)), Step::Expr(value)) => {
                        self.resume_expr(frame, value, &mut frames)?
                    }
                    (Some(Frame::Type(frame)), Step::Type(value)) => {
                        self.resume_type(frame, value, &mut frames)?
                    }
                    (Some(Frame::Pattern(frame)), Step::Pattern(value)) => {
                        self.resume_pattern(frame, value, &mut frames)?
                    }
                    (Some(Frame::Temporal(frame)), Step::Temporal(value)) => {
                        self.resume_temporal(frame, value, &mut frames)?
                    }
                    _ => unreachable!("a frame receives the sort of value it asked for"),
                },
            };
        }
    }

    /// Begin one level: leave the frame that will receive its first part, and
    /// name the next thing to parse.
    fn enter(&mut self, entry: Entry, frames: &mut Frames) -> Result<Step, ElabError> {
        match entry {
            Entry::Expr => {
                frames.push(ExprFrame::Expr);
                Ok(Step::Enter(Entry::Arrow))
            }
            Entry::Arrow => self.enter_arrow_expr(frames),
            Entry::Infix => {
                frames.push(ExprFrame::FirstOperand);
                Ok(Step::Enter(Entry::App))
            }
            Entry::App => self.enter_app_expr(frames),
            Entry::Atom => {
                frames.push(ExprFrame::Atom);
                self.parse_atom_expr_base(frames)
            }
            Entry::Type => self.enter_type(frames),
            Entry::TypeApp => {
                frames.push(TypeFrame::AppHead);
                Ok(Step::Enter(Entry::TypeAtom))
            }
            Entry::TypeAtom => self.enter_type_atom(frames),
            Entry::Pattern => Ok(self.enter_pattern(frames)),
            Entry::AsPattern => {
                let start = self.peek_span().start;
                frames.push(PatternFrame::As { start });
                self.enter_pattern_application(frames)
            }
            Entry::PatternAtom => self.enter_pattern_atom(frames),
            Entry::Temporal(level) => self.enter_temporal(level, frames),
        }
    }

    /// Give a finished subexpression to the level that was waiting for it.
    fn resume_expr(
        &mut self,
        frame: ExprFrame,
        value: Expr,
        frames: &mut Frames,
    ) -> Result<Step, ElabError> {
        match frame {
            ExprFrame::Expr => self.finish_expr(value, frames),
            ExprFrame::BecomesValue { cell } => {
                let span = Span::merge(cell.span(), value.span());
                Ok(Step::Expr(Expr::EBecomes(cell, Box::new(value), span)))
            }
            ExprFrame::Arrow => {
                if !matches!(self.peek(), Token::Arrow) {
                    return Ok(Step::Expr(value));
                }
                self.advance();
                frames.push(ExprFrame::ArrowCodomain {
                    domain: Box::new(value),
                });
                Ok(Step::Enter(Entry::Arrow)) // right-assoc
            }
            ExprFrame::ArrowCodomain { domain } => {
                let span = Span::merge(domain.span(), value.span());
                Ok(Step::Expr(Expr::EArrow(domain, Box::new(value), span)))
            }
            ExprFrame::BinderCodomain(binder) => {
                let BinderPrefix {
                    start,
                    name,
                    domain,
                    former,
                } = *binder;
                let span = Span::new(start, value.span().end);
                Ok(Step::Expr(former(name, domain, Box::new(value), span)))
            }
            ExprFrame::FirstOperand => self.continue_infix_expr(None, value, frames),
            ExprFrame::NextOperand(run) => self.continue_infix_expr(Some(run), value, frames),
            ExprFrame::AppHead => self.continue_app_expr(value, frames),
            ExprFrame::AppArgument { function } => {
                let span = Span::merge(function.span(), value.span());
                let applied = Expr::EApp(function, Box::new(value), span);
                self.continue_app_expr(applied, frames)
            }
            ExprFrame::Atom => self.finish_atom_projections(value).map(Step::Expr),
            ExprFrame::Paren { start, components } => {
                self.continue_paren_expr(start, components, value, frames)
            }
            ExprFrame::LambdaBody { start, names } => {
                let span = Span::new(start, value.span().end);
                Ok(Step::Expr(Expr::ELam(names, Box::new(value), span)))
            }
            ExprFrame::LetValue(binding) => self.finish_let_binding(*binding, value, frames),
            ExprFrame::LetBody(group) => {
                let span = Span::new(group.start, value.span().end);
                Ok(Step::Expr(Expr::ELet(
                    group.bindings,
                    Box::new(value),
                    span,
                )))
            }
            ExprFrame::MatchScrutinee { start } => self.open_match_arms(start, value, frames),
            ExprFrame::MatchGuard(mut arm) => {
                arm.guard = Some(value);
                self.enter_match_body(arm, frames)
            }
            ExprFrame::MatchBody(arm) => self.finish_match_arm(*arm, value, frames),
            ExprFrame::IfCondition { start } => {
                self.expect(&Token::KwThen)?;
                frames.push(ExprFrame::IfThen {
                    start,
                    condition: Box::new(value),
                });
                Ok(Step::Enter(Entry::Expr))
            }
            ExprFrame::IfThen { start, condition } => {
                self.expect(&Token::KwElse)?;
                frames.push(ExprFrame::IfElse(Box::new(OpenIf {
                    start,
                    condition,
                    then_branch: Box::new(value),
                })));
                Ok(Step::Enter(Entry::Expr))
            }
            ExprFrame::IfElse(held) => {
                let OpenIf {
                    start,
                    condition,
                    then_branch,
                } = *held;
                let span = Span::new(start, value.span().end);
                Ok(Step::Expr(Expr::EIf {
                    condition,
                    then_branch,
                    else_branch: Box::new(value),
                    span,
                }))
            }
            ExprFrame::RecordValue(held) => {
                let OpenField {
                    mut group,
                    name,
                    name_span,
                } = *held;
                group.fields.push(RecordExprField {
                    name,
                    value,
                    name_span,
                });
                self.continue_record_expr(group, frames)
            }
            ExprFrame::Old { start } => {
                let span = Span::new(start, value.span().end);
                Ok(Step::Expr(Expr::EOld(Box::new(value), span)))
            }
            ExprFrame::Truncation { start } => {
                self.truncation_depth -= 1;
                self.expect(&Token::TruncBar)?;
                let end = self.tokens[self.pos - 1].1.end;
                Ok(Step::Expr(Expr::ETrunc(
                    Box::new(value),
                    Span::new(start, end),
                )))
            }
            ExprFrame::RefinementPredicate(held) => {
                let OpenRefinement {
                    start,
                    name,
                    carrier,
                } = *held;
                let end = self.peek_span().end;
                self.expect(&Token::RBrace)?;
                Ok(Step::Type(Type::TRefine(
                    name,
                    Box::new(carrier),
                    Box::new(value),
                    Span::new(start, end),
                )))
            }
        }
    }

    /// `becomes` and ascription, the two loosest forms.
    fn finish_expr(&mut self, lhs: Expr, frames: &mut Frames) -> Result<Step, ElabError> {
        if matches!(self.peek(), Token::KwBecomes) {
            self.advance();
            frames.push(ExprFrame::BecomesValue {
                cell: Box::new(lhs),
            });
            return Ok(Step::Enter(Entry::Arrow));
        }
        if matches!(self.peek(), Token::Colon) {
            self.advance();
            frames.push(TypeFrame::Ascription {
                subject: Box::new(lhs),
            });
            return Ok(Step::Enter(Entry::Type));
        }
        Ok(Step::Expr(lhs))
    }

    /// Expression-position function types and dependent Σ (`32 §3`). A
    /// dependent `(x:A) -> B` or `(x:A) × B` starts like the parenthesized
    /// ascription `(x:A)`, and only the tokens after its `)` tell them apart.
    /// So the type is parsed once, and
    /// [`Self::classify_parenthesized_name`] then decides. The standalone
    /// `A -> B` is an ordinary arrow. Both binder forms associate right,
    /// tighter than ascription.
    fn enter_arrow_expr(&mut self, frames: &mut Frames) -> Result<Step, ElabError> {
        if matches!(self.peek(), Token::LParen) && self.is_dep_pi_ahead() {
            let opening = self.peek_span().clone();
            self.advance(); // '('
            let resume_at = self.pos;
            let is_constructor = matches!(self.peek(), Token::ConId(_));
            let (name, name_span) = self.expect_ident()?;
            self.expect(&Token::Colon)?;
            frames.push(TypeFrame::ParenthesizedName(Box::new(ParenthesizedName {
                opening,
                name,
                name_span,
                is_constructor,
                resume_at,
                outer_peak: std::mem::replace(&mut self.paren_peak, self.paren_depth),
            })));
            return Ok(Step::Enter(Entry::Type));
        }
        frames.push(ExprFrame::Arrow);
        Ok(Step::Enter(Entry::Infix))
    }

    /// `(x : A` has been read. Before `) ->` or `) ×` it is a binder; before
    /// anything else it is an ascription, the first component of a
    /// parenthesized expression.
    fn classify_parenthesized_name(
        &mut self,
        held: ParenthesizedName,
        ty: Type,
        frames: &mut Frames,
    ) -> Result<Step, ElabError> {
        let ParenthesizedName {
            opening,
            name,
            name_span,
            is_constructor,
            resume_at,
            outer_peak,
        } = held;
        // The deepest `(` inside `ty`, counted without this one.
        let inner_peak = self.paren_peak;
        self.paren_peak = outer_peak.max(inner_peak);
        let former = match (self.peek(), self.lookahead(1)) {
            (Token::RParen, Token::Arrow) => Some(Expr::EPi as BinderFormer),
            (Token::RParen, Token::Times) => Some(Expr::ESigma as BinderFormer),
            _ => None,
        };
        if let Some(former) = former {
            self.advance(); // ')'
            self.advance(); // '->' or '×'
            frames.push(ExprFrame::BinderCodomain(Box::new(BinderPrefix {
                start: opening.start,
                name,
                domain: Box::new(ty),
                former,
            })));
            return Ok(Step::Enter(Entry::Arrow)); // right-assoc
        }
        // The levels from an arrow down to the parenthesized atom.
        frames.push(ExprFrame::Arrow);
        frames.push(ExprFrame::FirstOperand);
        frames.push(ExprFrame::AppHead);
        frames.push(ExprFrame::Atom);
        self.open_paren(opening, frames)?;
        // This `(` is an ascription's, so it counts towards the limit inside
        // `ty` too.
        if inner_peak >= self.paren_depth {
            if inner_peak == MAX_EXPR_PAREN_DEPTH {
                // Too deep by one. Read the type again to report where.
                self.pos = resume_at;
                return Ok(Step::Enter(Entry::Expr));
            }
            self.paren_peak = self.paren_peak.max(inner_peak + 1);
        }
        let span = Span::merge(&name_span, ty.span());
        let subject = if is_constructor {
            Expr::ECon(name, name_span)
        } else {
            Expr::EVar(name, name_span)
        };
        Ok(Step::Expr(Expr::EAsc(
            Box::new(subject),
            Box::new(ty),
            span,
        )))
    }

    /// Count one open expression `(` and leave the frame for its content.
    fn open_paren(&mut self, opening: Span, frames: &mut Frames) -> Result<(), ElabError> {
        if self.paren_depth == MAX_EXPR_PAREN_DEPTH {
            return Err(ElabError::ParseError {
                msg: format!("expression nesting exceeds {MAX_EXPR_PAREN_DEPTH} levels"),
                span: opening,
            });
        }
        self.paren_depth += 1;
        self.paren_peak = self.paren_peak.max(self.paren_depth);
        frames.push(ExprFrame::Paren {
            start: opening.start,
            components: Vec::new(),
        });
        Ok(())
    }

    /// Add one operand to an infix run, then take the next operator or finish.
    ///
    /// A run containing a user operator stays neutral so its declared level
    /// can compare with fixed arithmetic after resolution. A run of built-in
    /// operators associates here and returns `EBinOp` directly.
    fn continue_infix_expr(
        &mut self,
        run: Option<Box<InfixRun>>,
        operand: Expr,
        frames: &mut Frames,
    ) -> Result<Step, ElabError> {
        let operator = match self.peek() {
            Token::EqEq => Some(InfixOperator::Builtin(
                BinOp::EqEq,
                self.peek_span().clone(),
            )),
            Token::Plus => Some(InfixOperator::Builtin(BinOp::Add, self.peek_span().clone())),
            Token::PlusPercent => Some(InfixOperator::Builtin(
                BinOp::WrappingAdd,
                self.peek_span().clone(),
            )),
            Token::Minus => Some(InfixOperator::Builtin(BinOp::Sub, self.peek_span().clone())),
            Token::Star => Some(InfixOperator::Builtin(BinOp::Mul, self.peek_span().clone())),
            Token::Slash => Some(InfixOperator::Builtin(BinOp::Div, self.peek_span().clone())),
            Token::Percent => Some(InfixOperator::Builtin(BinOp::Mod, self.peek_span().clone())),
            other => canonical_operator_name(other)
                .map(|name| InfixOperator::User(name.to_owned(), self.peek_span().clone())),
        };
        if let Some(operator) = operator {
            self.advance();
            let mut run = run.unwrap_or_default();
            run.operands.push(operand);
            run.operators.push(operator);
            frames.push(ExprFrame::NextOperand(run));
            return Ok(Step::Enter(Entry::App));
        }
        let Some(run) = run else {
            return Ok(Step::Expr(operand));
        };
        let InfixRun {
            mut operands,
            operators,
        } = *run;
        operands.push(operand);
        if operators
            .iter()
            .all(|operator| matches!(operator, InfixOperator::Builtin(_, _)))
        {
            return Ok(Step::Expr(associate_surface_spine(operands, operators)));
        }
        self.contains_infix_spine = true;
        let span = Span::merge(
            operands.first().expect("nonempty operands").span(),
            operands.last().expect("nonempty operands").span(),
        );
        Ok(Step::Expr(Expr::EInfixSpine {
            operands,
            operators,
            span,
        }))
    }

    fn enter_app_expr(&mut self, frames: &mut Frames) -> Result<Step, ElabError> {
        match self.peek() {
            Token::Lambda => self.enter_lambda(frames),
            Token::KwLet => {
                let start = self.peek_span().start;
                self.advance(); // consume 'let'
                let group = LetGroup {
                    start,
                    bindings: Vec::new(),
                    names: std::collections::HashSet::new(),
                };
                self.enter_let_binding(group, frames)
            }
            Token::KwMatch => {
                let start = self.peek_span().start;
                self.advance(); // consume 'match'
                frames.push(ExprFrame::MatchScrutinee { start });
                Ok(Step::Enter(Entry::App))
            }
            Token::KwIf => Ok(self.enter_if_expr(frames)),
            _ => {
                frames.push(ExprFrame::AppHead);
                Ok(Step::Enter(Entry::Atom))
            }
        }
    }

    /// The application loop: take one more argument, or finish with `f`.
    fn continue_app_expr(&mut self, f: Expr, frames: &mut Frames) -> Result<Step, ElabError> {
        // Both of the inline breaks that used to sit here are
        // negative start conditions, identical in shape to the
        // type side's: `eqn :` modifies the enclosing `match`, and
        // `visits [` is an effect-row annotation. They are now
        // stated once, in the classification, rather than twice in
        // two loops that could drift apart.
        // AC-3: the exclusion layer decides SPEAK-or-YIELD, in
        // ONE place.
        //
        // **This guard used to `break` on ANY exclusion, and that
        // is why it had to move.** `32 §3` says an ungrouped
        // leading form must reject AT its leading token, and a
        // bare `break` cannot: a continuation predicate can only
        // stop, and the leftover token is then reported as a stray
        // by whatever production runs next, at the same
        // coordinate. So `if` needed an affirmative raise -- which
        // it had, as a hand-written `matches!(peek(), KwIf)` below
        // this guard, carrying its own message.
        //
        // Moving that message into the classification made the
        // hand-written case unreachable: `IfExpression` is an
        // exclusion, so THIS guard matched it and broke first. A
        // layer in front of the law must not pre-empt the law's own
        // refusals -- it derives from them, it does not speak for
        // them. Measured: the contract test went red naming the
        // DECLARATION PARSER as the producer, which is exactly the
        // defect `lang_application_atom_if_rejection.rs` exists to
        // catch.
        if let Some(exclusion) = self.atom_start_exclusion(AtomPosition::Expression) {
            if let Some(diagnostic) = exclusion.argument_diagnostic() {
                return Err(ElabError::ParseError {
                    msg: diagnostic,
                    span: self.peek_span().clone(),
                });
            }
            return Ok(Step::Expr(f));
        }
        if !self.can_start_atom_expr() {
            return Ok(Step::Expr(f));
        }
        frames.push(ExprFrame::AppArgument {
            function: Box::new(f),
        });
        Ok(Step::Enter(Entry::Atom))
    }

    /// Does this `{` open a `match`'s arm block rather than a record literal?
    ///
    /// **Its correctness rests on two invariants that nothing states and
    /// nothing checks**, so they are stated here and pinned in
    /// `lang_atom_start_classification_closure.rs`:
    ///
    /// 1. **No depth-0 `Eq` / `Comma` / `RBrace` precedes the first `MapsTo`
    ///    in an arm block.** Every pattern form that can carry a comma --
    ///    tuple, record -- carries it inside parens or braces, so the scan is
    ///    at depth > 0 when it passes one. Control:
    ///    `match v { a, b ↦ x }` must stay REJECTED; today it is refused as a
    ///    malformed RECORD LITERAL, which is the misclassification itself.
    ///    **That control is a TRIPWIRE, not a detector** -- see its own
    ///    comment. The warning that reaches the author who breaks this is the
    ///    note on `enter_pattern`.
    /// 2. **A record literal always reaches a depth-0 `Eq`, `Comma` or
    ///    `RBrace` before any `MapsTo`.** Control: `{}` must stay an illegal
    ///    record literal. `enter_record_expr` calls `expect_ident()` straight
    ///    after `{`, so an empty brace is a parse error there -- which is the
    ///    only reason `RBrace if offset == 1 => true` is safe. If `{}` ever
    ///    becomes legal, `f {}` silently misclassifies.
    ///
    /// **A known hole, real in shape and empty in population:** the scan
    /// tracks paren and brace depth but NOT brackets, so a bracketed form
    /// containing a comma would sit at depth 0 and return `false` inside a
    /// real arm block. It is not reachable today -- `can_start_atom_expr`
    /// admits no `LBracket` and there is no list literal; every `LBracket`
    /// site in this file is an effect row or the `visits` exclusion. Recorded
    /// because a list literal would open it, and nothing here would say so.
    fn brace_starts_match_arms(&self) -> bool {
        if !matches!(self.peek(), Token::LBrace) {
            return false;
        }
        let mut offset = 1;
        let mut paren_depth = 0usize;
        let mut brace_depth = 0usize;
        loop {
            match self.lookahead(offset) {
                Token::LParen => paren_depth += 1,
                Token::RParen if paren_depth > 0 => paren_depth -= 1,
                Token::LBrace => brace_depth += 1,
                Token::RBrace if brace_depth > 0 => brace_depth -= 1,
                Token::MapsTo if paren_depth == 0 && brace_depth == 0 => return true,
                Token::RBrace if offset == 1 => return true,
                Token::Eof => return false,
                Token::Eq | Token::Comma | Token::RBrace
                    if paren_depth == 0 && brace_depth == 0 =>
                {
                    return false;
                }
                _ => {}
            }
            offset += 1;
        }
    }

    /// AC-10: the ONE place the exclusion layer meets a roster, for every
    /// roster there is.
    ///
    /// **The asymmetry this replaces was a defect GENERATOR, not a style
    /// difference.** While `can_start_atom_expr` was a pure token predicate,
    /// applying the exclusions was a per-CALLER obligation -- and a per-caller
    /// obligation is discharged by whoever remembers. The bare-operator-name
    /// gate did not, so admitting `KwProof` to the roster made
    /// `fn f (x : Int) : Int = <=` a legal declaration whenever the next token
    /// was `proof`: a bare operator name as a function body, with the following
    /// declaration silently split off. Measured against the base, which
    /// rejected both.
    ///
    /// Guarding here covers every consumer by construction, **including the
    /// rosters nobody has written yet** -- a new roster is an
    /// `impl AtomFormRoster`, and it reaches its position's exclusions through
    /// this function or it does not reach callers at all. AC-1's closure
    /// property is over FORMS; this is the closure over CONSUMERS, and neither
    /// implies the other.
    fn can_start_atom<F: AtomFormRoster>(&self) -> bool {
        if self.atom_start_exclusion(F::POSITION).is_some() {
            return false;
        }
        F::at(self).is_some()
    }

    /// AC-1: DERIVED from [`ExprAtomForm`], not a hand-written `matches!`
    /// beside `parse_atom_expr_base`'s arms.
    ///
    /// **The admitted set is the FORM set minus the Expression-position
    /// [`StartExclusion`] members**, which is why `KwIf`, `KwProof` and the
    /// operator tokens are all forms and none of them is admitted here.
    /// Omitting them from the form set instead would refuse them by ABSENCE,
    /// and each exclusion would then be INERT: neutering it would change
    /// nothing, and a member that cannot fail is documentation, not mechanism.
    /// Measured at 7cb535be5 for `KwIf` -- with the form absent, neutering
    /// `IfExpression::holds_at` left
    /// `all_three_atom_entry_points_refuse_every_exclusion_trigger` GREEN; with
    /// it present, the same mutation REDS that row.
    fn can_start_atom_expr(&self) -> bool {
        self.can_start_atom::<ExprAtomForm>()
    }

    fn enter_if_expr(&mut self, frames: &mut Frames) -> Step {
        let start = self.peek_span().start;
        self.advance(); // consume `if`
        frames.push(ExprFrame::IfCondition { start });
        Step::Enter(Entry::Expr)
    }

    fn enter_lambda(&mut self, frames: &mut Frames) -> Result<Step, ElabError> {
        let start = self.peek_span().start;
        self.advance(); // consume `\` / `λ`
        let mut names = Vec::new();
        loop {
            match self.peek().clone() {
                Token::Ident(s) | Token::ConId(s) => {
                    self.advance();
                    names.push(s);
                }
                Token::Dot => break,
                other => {
                    return Err(ElabError::ParseError {
                        msg: format!("expected binder name or '.', found {:?}", other),
                        span: self.peek_span().clone(),
                    });
                }
            }
        }
        if names.is_empty() {
            return Err(ElabError::ParseError {
                msg: "lambda needs at least one binder name".to_string(),
                span: self.peek_span().clone(),
            });
        }
        self.expect(&Token::Dot)?;
        frames.push(ExprFrame::LambdaBody { start, names });
        Ok(Step::Enter(Entry::Expr))
    }

    /// One binding of a `let` group, up to its annotation or its value.
    fn enter_let_binding(
        &mut self,
        mut group: LetGroup,
        frames: &mut Frames,
    ) -> Result<Step, ElabError> {
        let (name, name_span) = self.expect_ident()?;
        if !group.names.insert(name.clone()) {
            return Err(ElabError::ParseError {
                msg: format!("duplicate local binding '{}' in let group", name),
                span: name_span,
            });
        }
        let binding = Box::new(OpenBinding {
            group,
            name,
            name_span,
            annotation: None,
        });
        if matches!(self.peek(), Token::Colon) {
            self.advance();
            frames.push(TypeFrame::LetAnnotation(binding));
            return Ok(Step::Enter(Entry::Type));
        }
        self.enter_let_value(binding, frames)
    }

    fn enter_let_value(
        &mut self,
        binding: Box<OpenBinding>,
        frames: &mut Frames,
    ) -> Result<Step, ElabError> {
        self.expect(&Token::Eq)?;
        frames.push(ExprFrame::LetValue(binding));
        // VAL2 #4: an arrow-type value must be reachable in `let`-bound
        // position too, not just annotations — the arrow level, not the
        // narrower infix level this used before.
        Ok(Step::Enter(Entry::Arrow))
    }

    /// A binding has its value: take the next one after `;`, or the body.
    fn finish_let_binding(
        &mut self,
        binding: OpenBinding,
        value: Expr,
        frames: &mut Frames,
    ) -> Result<Step, ElabError> {
        let OpenBinding {
            mut group,
            name,
            name_span,
            annotation,
        } = binding;
        let annotation_span = annotation.as_ref().map(|ty| ty.span().clone());
        let span = Span::new(name_span.start, value.span().end);
        group.bindings.push(LetBinding {
            name,
            name_span,
            annotation,
            annotation_span,
            value: Box::new(value),
            span,
        });
        if matches!(self.peek(), Token::Semicolon) {
            let separator_span = self.peek_span().clone();
            self.advance();
            if matches!(self.peek(), Token::KwIn) {
                return Err(ElabError::ParseError {
                    msg: "trailing ';' is not allowed before 'in' in a let group".to_string(),
                    span: separator_span,
                });
            }
            return self.enter_let_binding(group, frames);
        }
        self.expect(&Token::KwIn)?;
        frames.push(ExprFrame::LetBody(Box::new(group)));
        Ok(Step::Enter(Entry::Expr))
    }

    /// `match scrut [eqn: h] { P₁ => body₁ ; P₂ => body₂ }`, after its
    /// scrutinee.
    fn open_match_arms(
        &mut self,
        start: usize,
        scrut: Expr,
        frames: &mut Frames,
    ) -> Result<Step, ElabError> {
        let equation = if self.is_contextual_ident("eqn") {
            self.advance();
            self.expect(&Token::Colon)?;
            Some(self.expect_ident()?.0)
        } else {
            None
        };
        self.expect(&Token::LBrace)?;
        let group = Box::new(MatchGroup {
            start,
            scrut: Box::new(scrut),
            equation,
            arms: Vec::new(),
        });
        self.continue_match_arms(group, frames)
    }

    /// Take one more arm, or close the match.
    fn continue_match_arms(
        &mut self,
        group: Box<MatchGroup>,
        frames: &mut Frames,
    ) -> Result<Step, ElabError> {
        if !matches!(self.peek(), Token::RBrace | Token::Eof) {
            let start = self.peek_span().start;
            frames.push(PatternFrame::MatchArm { group, start });
            return Ok(Step::Enter(Entry::Pattern));
        }
        let end = self.peek_span().end;
        self.expect(&Token::RBrace)?;
        let MatchGroup {
            start,
            scrut,
            equation,
            arms,
        } = *group;
        Ok(Step::Expr(Expr::EMatch {
            scrut,
            equation,
            arms,
            span: Span::new(start, end),
        }))
    }

    fn enter_match_body(
        &mut self,
        arm: Box<OpenArm>,
        frames: &mut Frames,
    ) -> Result<Step, ElabError> {
        self.expect(&Token::MapsTo)?;
        frames.push(ExprFrame::MatchBody(arm));
        Ok(Step::Enter(Entry::Expr))
    }

    fn finish_match_arm(
        &mut self,
        arm: OpenArm,
        body: Expr,
        frames: &mut Frames,
    ) -> Result<Step, ElabError> {
        let OpenArm {
            mut group,
            start,
            pat,
            guard,
        } = arm;
        let span = Span::new(start, body.span().end);
        group.arms.push(MatchArm {
            pat,
            guard,
            body,
            span,
        });
        if matches!(self.peek(), Token::Semicolon) {
            self.advance();
        }
        self.continue_match_arms(group, frames)
    }

    /// Parse a pattern with the `32 §4` precedence: constructor application
    /// binds tighter than non-associative `as`, which binds tighter than `|`.
    /// A disjunction is retained as one flat alternative list; parentheses do
    /// not introduce a semantic grouping inside that list.
    ///
    /// **ADDING A PATTERN FORM? A depth-0 comma breaks
    /// `brace_starts_match_arms`'s invariant 1.**
    ///
    /// That scan decides whether a `{` opens a match's arm block or a record
    /// literal, and it concludes RECORD as soon as it sees a `Comma` at depth
    /// 0. Every pattern form today carries its commas inside parens or braces,
    /// so the scan passes them at depth > 0. A form that puts one at depth 0 --
    /// multi-pattern arms, a bracketed form -- silently misclassifies every arm
    /// block containing it.
    ///
    /// **The control for this lives in
    /// `tests/lang_atom_start_classification_closure.rs`, and it will NOT warn
    /// you.** It is a tripwire that fires when someone repairs the scan, not a
    /// detector that fires when the invariant breaks: with the invariant broken
    /// the arm still fails to parse, so an assertion of failure still passes.
    /// This pointer is the warning; the test is the receipt.
    fn enter_pattern(&mut self, frames: &mut Frames) -> Step {
        let start = self.peek_span().start;
        frames.push(PatternFrame::Alternative {
            start,
            alternatives: None,
        });
        Step::Enter(Entry::AsPattern)
    }

    /// Give a finished pattern to the level that was waiting for it.
    fn resume_pattern(
        &mut self,
        frame: PatternFrame,
        value: Pattern,
        frames: &mut Frames,
    ) -> Result<Step, ElabError> {
        match frame {
            PatternFrame::Alternative {
                start,
                alternatives,
            } => self.continue_or_pattern(start, alternatives, value, frames),
            PatternFrame::As { start } => self.finish_as_pattern(start, value).map(Step::Pattern),
            PatternFrame::CtorArgument(mut held) => {
                held.arguments.push(value);
                Ok(self.continue_ctor_pattern(held, frames))
            }
            PatternFrame::Paren { start, components } => {
                self.continue_paren_pattern(start, components, value, frames)
            }
            PatternFrame::RecordField(held) => {
                let OpenPatternField {
                    start,
                    mut fields,
                    label,
                    label_span,
                } = *held;
                fields.push(FieldPat {
                    label,
                    pattern: Some(value),
                    label_span,
                });
                self.continue_record_pattern(start, fields, frames)
            }
            PatternFrame::MatchArm { group, start } => {
                let arm = Box::new(OpenArm {
                    group,
                    start,
                    pat: value,
                    guard: None,
                });
                if matches!(self.peek(), Token::KwIf) {
                    self.advance();
                    frames.push(ExprFrame::MatchGuard(arm));
                    return Ok(Step::Enter(Entry::Expr));
                }
                self.enter_match_body(arm, frames)
            }
        }
    }

    /// An alternative has finished: take the next one after `|`, or close.
    fn continue_or_pattern(
        &mut self,
        start: usize,
        alternatives: Option<Vec<Pattern>>,
        value: Pattern,
        frames: &mut Frames,
    ) -> Result<Step, ElabError> {
        if alternatives.is_none() && !matches!(self.peek(), Token::Pipe) {
            return Ok(Step::Pattern(value));
        }
        let mut alternatives = alternatives.unwrap_or_default();
        append_alternative(&mut alternatives, value);
        if matches!(self.peek(), Token::Pipe) {
            let pipe_span = self.peek_span().clone();
            self.advance();
            if !self.can_start_pattern() {
                return Err(ElabError::ParseError {
                    msg: "or-patterns require a pattern after '|'".to_string(),
                    span: pipe_span,
                });
            }
            frames.push(PatternFrame::Alternative {
                start,
                alternatives: Some(alternatives),
            });
            return Ok(Step::Enter(Entry::AsPattern));
        }
        let end = alternatives
            .last()
            .expect("a parsed or-pattern has at least two alternatives")
            .span
            .end;
        Ok(Step::Pattern(Pattern {
            kind: PatKind::Or(alternatives),
            span: Span::new(start, end),
        }))
    }

    /// `inner` or `inner as alias`.
    fn finish_as_pattern(&mut self, start: usize, inner: Pattern) -> Result<Pattern, ElabError> {
        if !self.is_contextual_ident("as") {
            return Ok(inner);
        }

        self.advance();
        let (alias, alias_span) = self.expect_ident()?;
        let pattern = Pattern {
            kind: PatKind::As(Box::new(inner), alias),
            span: Span::new(start, alias_span.end),
        };
        if self.is_contextual_ident("as") {
            return Err(ElabError::ParseError {
                msg: "as-patterns are non-associative; parenthesize the inner as-pattern"
                    .to_string(),
                span: self.peek_span().clone(),
            });
        }
        Ok(pattern)
    }

    fn enter_pattern_application(&mut self, frames: &mut Frames) -> Result<Step, ElabError> {
        let start = self.peek_span().start;
        match self.peek().clone() {
            Token::ConId(name) => {
                let con_span = self.peek_span().clone();
                self.advance();
                let (name, _) = self.parse_dotted(name, con_span);
                let held = Box::new(OpenCtorPattern {
                    start,
                    name,
                    arguments: Vec::new(),
                });
                Ok(self.continue_ctor_pattern(held, frames))
            }
            Token::Ident(name) => {
                let span = self.peek_span().clone();
                self.advance();
                let kind = if name == "_" {
                    PatKind::Wild
                } else {
                    PatKind::Var(name)
                };
                Ok(Step::Pattern(Pattern { kind, span }))
            }
            Token::Nat(_)
            | Token::IntLit(_)
            | Token::FloatLit(_)
            | Token::DecimalLit(_, _)
            | Token::Float32Lit(_)
            | Token::Str(_)
            | Token::CharLit(_)
            | Token::ByteStr(_)
            | Token::LParen
            | Token::LBrace => Ok(Step::Enter(Entry::PatternAtom)),
            other => Err(ElabError::ParseError {
                msg: format!("expected a pattern, found {:?}", other),
                span: self.peek_span().clone(),
            }),
        }
    }

    /// The constructor's argument loop: take one more atom, or finish.
    fn continue_ctor_pattern(&mut self, held: Box<OpenCtorPattern>, frames: &mut Frames) -> Step {
        if self.can_start_atom_pat() {
            frames.push(PatternFrame::CtorArgument(held));
            return Step::Enter(Entry::PatternAtom);
        }
        let OpenCtorPattern {
            start,
            name,
            arguments,
        } = *held;
        let end = arguments
            .last()
            .map(|pattern| pattern.span.end)
            .unwrap_or_else(|| self.tokens[self.pos - 1].1.end);
        Step::Pattern(Pattern {
            kind: PatKind::Ctor(name, arguments),
            span: Span::new(start, end),
        })
    }

    /// AC-1: DERIVED from [`PatternAtomForm`], not a second hand-maintained
    /// list beside `enter_pattern_atom`'s arms. The twelve tokens are now the
    /// union of five forms' `admits`, computed rather than restated.
    fn can_start_pattern(&self) -> bool {
        PatternAtomForm::at(self).is_some()
    }

    /// **NOT a third roster** -- it is `can_start_pattern` plus the
    /// Pattern-position exclusions, which is exactly what
    /// [`Parser::can_start_atom`] computes.
    fn can_start_atom_pat(&self) -> bool {
        self.can_start_atom::<PatternAtomForm>()
    }

    /// DERIVED from [`surface_literal_at`], which is now the sole enumeration
    /// of the literal tokens.
    ///
    /// **The `else` branch changed from a user-facing diagnostic to the drift
    /// witness, and that is a narrowing of nothing.** It read *"expected a
    /// literal pattern"*, which could only be produced by calling this function
    /// at a non-literal token -- and the single call site is
    /// `enter_pattern_atom`'s `Literal` arm, reachable only when `admits` has
    /// said yes. It was already unreachable; it now says so.
    fn parse_literal_pattern(&mut self) -> Result<Pattern, ElabError> {
        let span = self.peek_span().clone();
        let Some(literal) = surface_literal_at(self.peek()) else {
            return Err(self.atom_form_drift(PatternAtomForm::Literal));
        };
        self.advance();
        Ok(Pattern {
            kind: PatKind::Literal(literal),
            span,
        })
    }

    /// One pattern atom. A parenthesized or record pattern pushes a frame; every
    /// other form finishes here.
    fn enter_pattern_atom(&mut self, frames: &mut Frames) -> Result<Step, ElabError> {
        let start = self.peek_span().start;
        // AC-1: the ONLY way into an arm below. A parse arm is reachable iff
        // `admits` said yes, so the start test and the parse cannot drift.
        let Some(form) = PatternAtomForm::at(self) else {
            return Err(ElabError::ParseError {
                msg: format!("expected an atom pattern, found {:?}", self.peek()),
                span: self.peek_span().clone(),
            });
        };
        match form {
            PatternAtomForm::Literal => self.parse_literal_pattern().map(Step::Pattern),
            PatternAtomForm::Var => {
                let Token::Ident(name) = self.peek().clone() else {
                    return Err(self.atom_form_drift(PatternAtomForm::Var));
                };
                let span = self.peek_span().clone();
                self.advance();
                let kind = if name == "_" {
                    PatKind::Wild
                } else {
                    PatKind::Var(name)
                };
                Ok(Step::Pattern(Pattern { kind, span }))
            }
            PatternAtomForm::Ctor => {
                let Token::ConId(name) = self.peek().clone() else {
                    return Err(self.atom_form_drift(PatternAtomForm::Ctor));
                };
                // Atom constructor (no sub-patterns at this level without parens)
                let span = self.peek_span().clone();
                self.advance();
                let (name, span) = self.parse_dotted(name, span);
                Ok(Step::Pattern(Pattern {
                    kind: PatKind::Ctor(name, vec![]),
                    span,
                }))
            }
            PatternAtomForm::Paren => {
                self.advance();
                if matches!(self.peek(), Token::RParen) {
                    return Err(ElabError::ParseError {
                        msg: "empty tuple patterns are not allowed".to_string(),
                        span: Span::new(start, self.peek_span().end),
                    });
                }

                frames.push(PatternFrame::Paren {
                    start,
                    components: Vec::new(),
                });
                Ok(Step::Enter(Entry::Pattern))
            }
            PatternAtomForm::Record => self.enter_record_pattern(frames),
        }
    }

    /// A component inside `(` has finished: take the next one after `,`, or
    /// close as a tuple or as plain grouping.
    fn continue_paren_pattern(
        &mut self,
        start: usize,
        mut components: Vec<Pattern>,
        mut value: Pattern,
        frames: &mut Frames,
    ) -> Result<Step, ElabError> {
        if matches!(self.peek(), Token::Comma) {
            let comma_span = self.peek_span().clone();
            self.advance();
            if matches!(self.peek(), Token::RParen | Token::Eof) {
                return Err(ElabError::ParseError {
                    msg: "tuple patterns require a pattern after ','".to_string(),
                    span: comma_span,
                });
            }
            components.push(value);
            frames.push(PatternFrame::Paren { start, components });
            return Ok(Step::Enter(Entry::Pattern));
        }
        let span = Span::new(start, self.peek_span().end);
        self.expect(&Token::RParen)?;
        if components.is_empty() {
            value.span = span;
            return Ok(Step::Pattern(value));
        }
        components.push(value);
        Ok(Step::Pattern(Pattern {
            kind: PatKind::Tuple(components),
            span,
        }))
    }

    /// Fail CLOSED when `admits` and its parse arm have drifted.
    ///
    /// Unreachable while they agree -- which is the point: it is a runtime
    /// witness for the one pairing the type system cannot state, rather than a
    /// `panic!` asserting the pairing holds.
    ///
    /// **Takes the FORM, not a `&str`.** A helper whose whole purpose is
    /// catching a hand-maintained correspondence drifting must not itself
    /// carry one: with a string, a copied `else` branch names the wrong form
    /// and the diagnostic lies about which pairing broke.
    fn atom_form_drift<F: AtomFormRoster>(&self, form: F) -> ElabError {
        // The roster's name is taken from the COMPILER rather than written
        // here. A per-roster string literal would be a second hand-maintained
        // correspondence inside the helper whose whole job is catching one.
        let roster = std::any::type_name::<F>()
            .rsplit("::")
            .next()
            .unwrap_or("AtomForm");
        ElabError::ParseError {
            msg: format!(
                "internal: {roster}::{form:?} admitted a token its parse arm \
                 cannot destructure -- admits() and the arm have drifted"
            ),
            span: self.peek_span().clone(),
        }
    }

    fn enter_record_pattern(&mut self, frames: &mut Frames) -> Result<Step, ElabError> {
        let start = self.peek_span().start;
        self.advance();
        if matches!(self.peek(), Token::RBrace) {
            return Err(ElabError::ParseError {
                msg: "record patterns require at least one field".to_string(),
                span: Span::new(start, self.peek_span().end),
            });
        }
        self.enter_record_pattern_field(start, Vec::new(), frames)
    }

    /// One field, punned or with its own pattern.
    fn enter_record_pattern_field(
        &mut self,
        start: usize,
        mut fields: Vec<FieldPat>,
        frames: &mut Frames,
    ) -> Result<Step, ElabError> {
        loop {
            let (label, label_span) = self.expect_ident()?;
            if fields.iter().any(|field| field.label == label) {
                return Err(ElabError::ParseError {
                    msg: format!("duplicate record-pattern field '{label}'"),
                    span: label_span,
                });
            }
            if matches!(self.peek(), Token::Eq) {
                self.advance();
                frames.push(PatternFrame::RecordField(Box::new(OpenPatternField {
                    start,
                    fields,
                    label,
                    label_span,
                })));
                return Ok(Step::Enter(Entry::Pattern));
            }
            fields.push(FieldPat {
                label,
                pattern: None,
                label_span,
            });
            if !self.another_pattern_field()? {
                return self.close_record_pattern(start, fields);
            }
        }
    }

    /// A field's own pattern has finished: take the next field, or close.
    fn continue_record_pattern(
        &mut self,
        start: usize,
        fields: Vec<FieldPat>,
        frames: &mut Frames,
    ) -> Result<Step, ElabError> {
        if self.another_pattern_field()? {
            return self.enter_record_pattern_field(start, fields, frames);
        }
        self.close_record_pattern(start, fields)
    }

    /// Consume the `,` before another field. `false` at the closing brace.
    fn another_pattern_field(&mut self) -> Result<bool, ElabError> {
        if matches!(self.peek(), Token::RBrace) {
            return Ok(false);
        }
        let comma_span = self.peek_span().clone();
        self.expect(&Token::Comma)?;
        if matches!(self.peek(), Token::RBrace | Token::Eof) {
            return Err(ElabError::ParseError {
                msg: "record patterns require a field after ','".to_string(),
                span: comma_span,
            });
        }
        Ok(true)
    }

    fn close_record_pattern(
        &mut self,
        start: usize,
        fields: Vec<FieldPat>,
    ) -> Result<Step, ElabError> {
        let end = self.peek_span().end;
        self.expect(&Token::RBrace)?;
        Ok(Step::Pattern(Pattern {
            kind: PatKind::Record(fields),
            span: Span::new(start, end),
        }))
    }

    /// Parse an atom, then zero or more postfix `.field` projections
    /// (`33 §5.2` η — Σ-record field access on a class dictionary value).
    /// A `ConId`-headed atom already greedily consumed any `.segment`
    /// chain as part of a qualified module reference (`parse_dotted`,
    /// inside the `ConId` arm below), so this loop finds nothing left to
    /// consume there — it only fires for atoms that didn't already eat
    /// their own dots (`d.leq`, `(sort xs).leq`, etc).
    /// The postfix projections after an atom.
    fn finish_atom_projections(&mut self, mut e: Expr) -> Result<Expr, ElabError> {
        // The admitted set is `projection_field_token`'s `Ident` and
        // `Positional`; `ConId` is NOT admitted here, and the reason is stated
        // once, at that enum, rather than inferred from this guard.
        while matches!(self.peek(), Token::Dot)
            && matches!(
                projection_field_token(self.lookahead(1)),
                Some(ProjectionFieldToken::Ident(_) | ProjectionFieldToken::Positional(_))
            )
        {
            self.advance(); // consume '.'
            let (field, index, projection_span) = match projection_field_token(self.peek()) {
                Some(ProjectionFieldToken::Ident(s)) => {
                    self.advance();
                    let field_span = self.tokens[self.pos - 1].1.clone();
                    (Some(s), None, field_span)
                }
                Some(ProjectionFieldToken::Positional(index)) => {
                    self.advance();
                    let index_span = self.tokens[self.pos - 1].1.clone();
                    (None, Some(index), index_span)
                }
                _ => unreachable!("guarded by lookahead above"),
            };
            let span = Span::new(e.span().start, projection_span.end);
            e = match (field, index) {
                (Some(field), None) => Expr::EProj(Box::new(e), field, span),
                (None, Some(index)) => Expr::EPosProj(Box::new(e), index, span),
                _ => unreachable!("projection kind is exclusive"),
            };
        }
        Ok(e)
    }

    /// The eight literal tokens, in one arm, exactly as
    /// `parse_literal_pattern` is for [`PatternAtomForm::Literal`] -- and both
    /// now derive from [`surface_literal_at`] rather than restating it.
    fn parse_literal_expr(&mut self) -> Result<Expr, ElabError> {
        let span = self.peek_span().clone();
        let Some(literal) = surface_literal_at(self.peek()) else {
            return Err(self.atom_form_drift(ExprAtomForm::Literal));
        };
        self.advance();
        // Exhaustive over `LiteralPat`, no `_ =>`: this is the OTHER half of
        // the closure. The shared list ties the eight TOKENS together; this
        // ties the four PAYLOADS to expression nodes, and a fifth
        // surface-literal shape is a compile error right here.
        Ok(match literal {
            LiteralPat::Numeric(value) => Expr::ENumLit(value, span),
            LiteralPat::String(value) => Expr::EStr(value, span),
            LiteralPat::Char(value) => Expr::ECharLit(value, span),
            LiteralPat::Bytes(value) => Expr::EByteStr(value, span),
        })
    }

    /// `recursive result for x` and `induction hypothesis for x` (`32 §3:406`).
    ///
    /// **Takes the FORM, not a word, because the form is what decided which
    /// four-word sequence is ahead.** Re-deriving the selector from `peek()`
    /// here would be a second recognizer beside
    /// [`ExprAtomForm::admits`] -- the exact duplication this node exists to
    /// end -- and the two could then disagree about which selector a given
    /// four words are.
    fn parse_recursive_result_selector(&mut self, form: ExprAtomForm) -> Result<Expr, ElabError> {
        let span = self.peek_span().clone();
        let (second_word, selector) = match form {
            ExprAtomForm::RecursiveResult => (
                "result",
                crate::ast::RecursiveResultSelector::RecursiveResult,
            ),
            ExprAtomForm::InductionHypothesis => (
                "hypothesis",
                crate::ast::RecursiveResultSelector::InductionHypothesis,
            ),
            _ => return Err(self.atom_form_drift(form)),
        };
        self.advance();
        self.expect_contextual_ident(second_word)?;
        self.expect_contextual_ident("for")?;
        let (operand, operand_span) = self.expect_ident()?;
        Ok(Expr::ERecursiveResult {
            selector,
            operand,
            span: Span::new(span.start, operand_span.end),
            operand_span,
        })
    }

    /// One atom without its projections. A form that contains an expression
    /// pushes a frame; every other form finishes here.
    fn parse_atom_expr_base(&mut self, frames: &mut Frames) -> Result<Step, ElabError> {
        // AC-1: the ONLY way into an arm below, over BOTH kinds of atom form.
        // Three of the fourteen are recognized by a four-token lookahead and by
        // no token at all -- a `Token`-keyed dispatch cannot express them, and
        // that is exactly where this node's first proposed repair failed.
        //
        // The exclusions are NOT consulted here: this is the atom HEAD, and
        // `can_start_atom_expr` is what governs whether a CONTINUATION may
        // begin one. `if`, `proof` and an operator name are all live forms here
        // and all three are refused as arguments.
        let Some(form) = ExprAtomForm::at(self) else {
            return Err(ElabError::ParseError {
                msg: format!("expected an expression, found {:?}", self.peek()),
                span: self.peek_span().clone(),
            });
        };
        match form {
            ExprAtomForm::Paren => self.enter_paren_expr(frames),
            ExprAtomForm::Record => self.enter_record_expr(frames),
            ExprAtomForm::If => Ok(self.enter_if_expr(frames)),
            // `old e` — pre-state reference (`21 §6.4`)
            ExprAtomForm::Old => self.enter_old_expr(frames),
            // `‖A‖` / `||A||` — propositional-truncation formation (`16 §6`,
            // LANG-TRUNCATION-SURFACE-SYNTAX D1). Same token both sides, so
            // parsing is symmetric with `(e)`: consume the opener, parse a
            // full expression, require the matching closer.
            ExprAtomForm::Truncation => {
                let start = self.peek_span().start;
                self.advance();
                self.truncation_depth += 1;
                frames.push(ExprFrame::Truncation { start });
                Ok(Step::Enter(Entry::Expr))
            }
            ExprAtomForm::Literal
            | ExprAtomForm::RetiredNestedResult
            | ExprAtomForm::RecursiveResult
            | ExprAtomForm::InductionHypothesis
            | ExprAtomForm::Var
            | ExprAtomForm::OperatorName
            | ExprAtomForm::Ctor
            | ExprAtomForm::Universe
            | ExprAtomForm::ProofSelector => self.parse_leaf_atom_expr(form).map(Step::Expr),
        }
    }

    /// The atom forms that contain no expression.
    fn parse_leaf_atom_expr(&mut self, form: ExprAtomForm) -> Result<Expr, ElabError> {
        let start = self.peek_span().start;
        match form {
            ExprAtomForm::Literal => self.parse_literal_expr(),
            ExprAtomForm::RetiredNestedResult => {
                let span = self.peek_span().clone();
                Err(ElabError::ParseError {
                    msg: "retired nested-result selector; use the sort-selected spelling"
                        .to_string(),
                    span: Span::new(span.start, self.tokens[self.pos + 3].1.end),
                })
            }
            ExprAtomForm::RecursiveResult | ExprAtomForm::InductionHypothesis => {
                self.parse_recursive_result_selector(form)
            }
            ExprAtomForm::Var => {
                let Token::Ident(s) = self.peek().clone() else {
                    return Err(self.atom_form_drift(form));
                };
                let span = self.peek_span().clone();
                self.advance();
                if matches!(self.peek(), Token::DoubleColon) {
                    self.advance();
                    let (proof_name, proof_span) = self.expect_ident()?;
                    Ok(Expr::EAttachedProofRef {
                        subject: s,
                        proof_name,
                        span: Span::new(span.start, proof_span.end),
                    })
                } else {
                    Ok(Expr::EVar(s, span))
                }
            }
            ExprAtomForm::OperatorName => {
                // `32 Section 3`: an ungrouped `operator_name` is admitted only
                // as an `operator_prefix` head with at least one following
                // atom. With zero following atoms it rejects AT ITS LEADING
                // TOKEN -- hence `span`, captured before the advance.
                //
                // This rejection is raised by THIS production. Letting the
                // operator through and leaving the caller to trip over the
                // leftover tokens also produces an error at this coordinate,
                // and it is the wrong error: a span is a coordinate, and the
                // requirement is about authorship.
                //
                // The infix path (`continue_infix_expr`) is untouched: it
                // consumes its operator directly and never routes one through
                // this arm, because `can_start_atom_expr` does not admit an
                // operator token, so an operator is only ever seen here when an
                // expression STARTS with it.
                //
                // THAT SENTENCE DEPENDS ON A PREDICATE 600 LINES AWAY, and it
                // is the kind that goes false without anyone editing it. The
                // roster's admitted set and the operator-token set are disjoint
                // today, and nothing about widening the roster would consult
                // this comment.
                //
                // AND DERIVING THE ROSTER FROM THE FORM SET WOULD HAVE BROKEN
                // IT AS A SIDE EFFECT. This arm exists, so `ExprAtomForm`
                // carries `OperatorName` and `at` claims every operator token
                // -- a roster that was simply `at(..).is_some()` would admit
                // them and the argument loop would take an operator as an
                // argument. The refusal is therefore STATED, as
                // `StartExclusion::OperatorName`, and the premise now holds for
                // a reason rather than by omission. `32 Section 3` is
                // position-keyed in exactly those terms: an ungrouped
                // `operator_name` is an `operator_prefix` HEAD and nothing else.
                //
                // So the dependency is pinned rather than asserted, in
                // `mod atom_start_premise` beside `canonical_operator_name`:
                // every operator token is positioned in a `Parser` and
                // `can_start_atom_expr` must refuse it. Admitting any operator
                // token into the roster reds that test; the classifier it
                // enumerates from is an exhaustive `match` over `Token`, so a
                // new token kind is a compile error rather than a silent
                // omission.
                //
                // MECHANISM VERSUS CLAIM, because reading one as the other is
                // this comment's own failure mode: that test pins the MECHANISM
                // -- the argument loop consults `can_start_atom_expr`. The
                // CLAIM above is broader, and `ac_infix_path_untouched` holds
                // it: an operator between atoms becomes a spine, never an
                // operand. A second route into this arm that did not consult
                // the roster would leave the premise pin green and the claim
                // false.
                let span = self.peek_span().clone();
                let Some(name) = canonical_operator_name(self.peek()).map(str::to_owned) else {
                    return Err(self.atom_form_drift(form));
                };
                self.advance();
                if !self.can_start_atom_expr() {
                    return Err(ElabError::ParseError {
                        msg: format!(
                            "`{name}` is an operator name, not an atom: group it as \
                             `({name})` to use it as a value, or apply it to at least \
                             one argument"
                        ),
                        span,
                    });
                }
                Ok(Expr::EVar(name, span))
            }
            ExprAtomForm::Ctor => {
                let Token::ConId(s) = self.peek().clone() else {
                    return Err(self.atom_form_drift(form));
                };
                let span = self.peek_span().clone();
                self.advance();
                let (name, span) = self.parse_dotted(s, span);
                if matches!(self.peek(), Token::DoubleColon) {
                    self.advance();
                    let (proof_name, proof_span) = self.expect_ident()?;
                    Ok(Expr::EAttachedProofRef {
                        subject: name,
                        proof_name,
                        span: Span::new(span.start, proof_span.end),
                    })
                } else {
                    Ok(Expr::ECon(name, span))
                }
            }
            ExprAtomForm::Universe => {
                self.advance();
                let level = if let Token::Nat(n) = self.peek().clone() {
                    self.advance();
                    Some(n)
                } else {
                    None
                };
                let end = self.tokens[self.pos - 1].1.end;
                Ok(Expr::EUniv(level, Span::new(start, end)))
            }
            ExprAtomForm::ProofSelector => {
                self.advance();
                let (proof_name, _) = self.expect_ident()?;
                self.expect_contextual_ident("for")?;
                let subject = self.parse_path()?;
                let end = self.tokens[self.pos - 1].1.end;
                Ok(Expr::EAttachedProofRef {
                    subject,
                    proof_name,
                    span: Span::new(start, end),
                })
            }
            // These contain an expression, so `parse_atom_expr_base` keeps them.
            ExprAtomForm::Paren
            | ExprAtomForm::Record
            | ExprAtomForm::If
            | ExprAtomForm::Old
            | ExprAtomForm::Truncation => Err(self.atom_form_drift(form)),
        }
    }

    /// `old atom`. Unlike the ordinary application loop, `old` has consumed its
    /// prefix and still owes an operand. Every expression exclusion must
    /// therefore reject locally rather than inherit `ProofSelector`'s
    /// declaration-boundary yield.
    fn enter_old_expr(&mut self, frames: &mut Frames) -> Result<Step, ElabError> {
        let start = self.peek_span().start;
        self.advance(); // consume 'old'
        if self
            .atom_start_exclusion(AtomPosition::Expression)
            .is_some()
        {
            return Err(ElabError::ParseError {
                msg: "`old` requires an application_atom operand; group it as \
                      `old (...)`"
                    .to_string(),
                span: self.peek_span().clone(),
            });
        }
        if !self.can_start_atom_expr() {
            return Err(ElabError::ParseError {
                msg: format!(
                    "expected an application_atom after `old`, found {:?}",
                    self.peek()
                ),
                span: self.peek_span().clone(),
            });
        }
        frames.push(ExprFrame::Old { start });
        Ok(Step::Enter(Entry::Atom))
    }

    /// `(`: an operator name or attached proof closes at once; any other
    /// content is a nested expression, held by a [`ExprFrame::Paren`].
    fn enter_paren_expr(&mut self, frames: &mut Frames) -> Result<Step, ElabError> {
        let opening = self.peek_span().clone();
        let start = opening.start;
        self.advance();
        // DO NOT DELETE THIS AS REDUNDANT WITH THE `operator_name`
        // ARM of `parse_leaf_atom_expr`. It is not a convenience: that arm now REJECTS an
        // operator with no following atom, so without this production
        // `(<+>)` -- which `32 Section 3` preserves -- would reject
        // too. This is what keeps the guard from eating the grouped
        // form.
        //
        // `( operator_name )` is the sanctioned way to use an operator
        // as a value. It is recognised
        // HERE, as its own production, rather than by peeking `RParen`
        // from inside that operator arm: the parens must ENCLOSE
        // the operator, and a peek cannot tell `(<+>)` from the `<+>`
        // in `(a, <+>)`, which is ungrouped and must still reject.
        //
        // The span deliberately covers both parens, which is what the
        // re-span in `continue_paren_expr` would have produced. Grouped
        // and bare therefore yield the SAME node and the discriminator
        // is the source byte AT `span.start` -- not the node type, and
        // not the start offset.
        if canonical_operator_name(self.peek()).is_some()
            && matches!(self.lookahead(1), Token::RParen)
        {
            let name = canonical_operator_name(self.peek())
                .expect("guarded by the condition above")
                .to_owned();
            self.advance();
            let end = self.peek_span().end;
            self.advance();
            return Ok(Step::Expr(Expr::EVar(name, Span::new(start, end))));
        }
        if matches!(self.peek(), Token::KwProof) {
            self.advance();
            let (proof_name, _) = self.expect_ident()?;
            self.expect_contextual_ident("for")?;
            let subject = self.parse_path()?;
            let end = self.peek_span().end;
            self.expect(&Token::RParen)?;
            return Ok(Step::Expr(Expr::EAttachedProofRef {
                subject,
                proof_name,
                span: Span::new(start, end),
            }));
        }
        self.open_paren(opening, frames)?;
        Ok(Step::Enter(Entry::Expr))
    }

    /// A component of a parenthesized form has finished: take the next one
    /// after `,`, or close as a pair or as plain grouping.
    fn continue_paren_expr(
        &mut self,
        start: usize,
        mut components: Vec<Expr>,
        value: Expr,
        frames: &mut Frames,
    ) -> Result<Step, ElabError> {
        if matches!(self.peek(), Token::Comma) {
            self.advance();
            components.push(value);
            frames.push(ExprFrame::Paren { start, components });
            return Ok(Step::Enter(Entry::Expr));
        }
        self.expect(&Token::RParen)?;
        self.paren_depth -= 1;
        let span = Span::new(start, self.tokens[self.pos - 1].1.end);
        if components.is_empty() {
            // Grouping adds no node: the inner expression takes this span.
            let mut value = value;
            *value.span_mut() = span;
            return Ok(Step::Expr(value));
        }
        components.push(value);
        Ok(Step::Expr(Expr::EPair(components, span)))
    }

    pub fn parse_expr_only(&mut self) -> Result<Expr, ElabError> {
        let e = self.parse_expr()?;
        if !self.at_eof() {
            return Err(ElabError::ParseError {
                msg: format!("unexpected token after expression: {:?}", self.peek()),
                span: self.peek_span().clone(),
            });
        }
        if self.contains_infix_spine {
            Ok(reassociate_default_expr(e))
        } else {
            Ok(e)
        }
    }
}

/// `{ name }` stands for `{ name = name }`.
fn punned_field(name: String, name_span: Span) -> RecordExprField {
    RecordExprField {
        value: Expr::EVar(name.clone(), name_span.clone()),
        name,
        name_span,
    }
}

/// Add an alternative, splicing in the alternatives of a nested or-pattern.
fn append_alternative(alternatives: &mut Vec<Pattern>, mut pattern: Pattern) {
    match &mut pattern.kind {
        PatKind::Or(nested) => alternatives.append(nested),
        _ => alternatives.push(pattern),
    }
}

fn default_precedence(operator: &InfixOperator) -> u8 {
    match operator {
        InfixOperator::Builtin(BinOp::EqEq, _) => 4,
        InfixOperator::Builtin(BinOp::Add | BinOp::WrappingAdd | BinOp::Sub, _) => 6,
        InfixOperator::Builtin(BinOp::Mul | BinOp::Div | BinOp::Mod, _) => 7,
        InfixOperator::User(_, _) => Fixity::DEFAULT.precedence,
    }
}

fn reduce_default_surface(values: &mut Vec<Expr>, operator: InfixOperator) {
    let rhs = values.pop().expect("an infix operator has a right operand");
    let lhs = values.pop().expect("an infix operator has a left operand");
    let span = Span::merge(lhs.span(), rhs.span());
    let combined = match operator {
        InfixOperator::Builtin(operator, _) => {
            Expr::EBinOp(operator, Box::new(lhs), Box::new(rhs), span)
        }
        InfixOperator::User(name, operator_span) => {
            let head = Expr::EVar(name, operator_span.clone());
            let first_span = Span::merge(head.span(), lhs.span());
            let applied = Expr::EApp(Box::new(head), Box::new(lhs), first_span);
            Expr::EApp(Box::new(applied), Box::new(rhs), span)
        }
    };
    values.push(combined);
}

fn associate_surface_spine(operands: Vec<Expr>, operators: Vec<InfixOperator>) -> Expr {
    let mut operands = operands.into_iter();
    let mut values = vec![operands.next().expect("a spine has one more operand")];
    let mut pending: Vec<InfixOperator> = Vec::new();
    for (operator, rhs) in operators.into_iter().zip(operands) {
        while pending
            .last()
            .is_some_and(|top| default_precedence(top) >= default_precedence(&operator))
        {
            reduce_default_surface(&mut values, pending.pop().expect("pending operator exists"));
        }
        pending.push(operator);
        values.push(rhs);
    }
    while let Some(operator) = pending.pop() {
        reduce_default_surface(&mut values, operator);
    }
    values.pop().expect("reassociation produces one expression")
}

/// Preserve the historical standalone-parser view: without a surrounding unit
/// there can be no declarations, so every user operator takes the default.
/// Unit parsing deliberately does not call this function.
///
/// A spine's span depends on its operands', so operands come first. The
/// pending work is on the heap, like the parse itself.
fn reassociate_default_expr(expr: Expr) -> Expr {
    let mut pending = vec![Reassociation::Visit(Surface::Expr(expr))];
    let mut finished: Vec<Surface> = Vec::new();
    while let Some(work) = pending.pop() {
        match work {
            Reassociation::Visit(mut node) => {
                let mut children = Vec::new();
                node.for_each_child(&mut |child| children.push(child.take()));
                pending.push(Reassociation::Rebuild(node));
                // The last child is visited first, so a rebuild pops its
                // children from `finished` in order.
                pending.extend(children.into_iter().map(Reassociation::Visit));
            }
            Reassociation::Rebuild(mut node) => {
                node.for_each_child(&mut |child| {
                    child.put(finished.pop().expect("every child was visited"));
                });
                if let Surface::Expr(Expr::EInfixSpine {
                    operands,
                    operators,
                    ..
                }) = &mut node
                {
                    node = Surface::Expr(associate_surface_spine(
                        std::mem::take(operands),
                        std::mem::take(operators),
                    ));
                }
                finished.push(node);
            }
        }
    }
    match finished.pop() {
        Some(Surface::Expr(expr)) => expr,
        _ => unreachable!("an expression reassociates to an expression"),
    }
}

/// A node of an expression tree. Patterns hold no expression.
enum Surface {
    Expr(Expr),
    Type(Type),
}

enum Reassociation {
    Visit(Surface),
    /// The node's children are the last entries of the finished list.
    Rebuild(Surface),
}

/// A child's place in its parent.
enum ChildSlot<'a> {
    Expr(&'a mut Expr),
    Type(&'a mut Type),
}

impl ChildSlot<'_> {
    fn take(self) -> Surface {
        match self {
            ChildSlot::Expr(slot) => {
                Surface::Expr(std::mem::replace(slot, Expr::EUniv(None, Span::zero())))
            }
            ChildSlot::Type(slot) => {
                Surface::Type(std::mem::replace(slot, Type::TUniv(None, Span::zero())))
            }
        }
    }

    fn put(self, node: Surface) {
        match (self, node) {
            (ChildSlot::Expr(slot), Surface::Expr(expr)) => *slot = expr,
            (ChildSlot::Type(slot), Surface::Type(ty)) => *slot = ty,
            _ => unreachable!("a child keeps its sort"),
        }
    }
}

impl Surface {
    /// Visit the places of this node's children, always in the same order.
    /// Exhaustive, so a new variant must say what it contains.
    fn for_each_child(&mut self, visit: &mut dyn FnMut(ChildSlot<'_>)) {
        use ChildSlot::{Expr as E, Type as T};
        match self {
            Surface::Expr(expr) => match expr {
                Expr::EVar(..)
                | Expr::ECon(..)
                | Expr::EUniv(..)
                | Expr::ENumLit(..)
                | Expr::EStr(..)
                | Expr::ECharLit(..)
                | Expr::EByteStr(..)
                | Expr::EAttachedProofRef { .. }
                | Expr::ERecursiveResult { .. } => {}
                Expr::ELam(_, inner, _)
                | Expr::EOld(inner, _)
                | Expr::EProj(inner, _, _)
                | Expr::EPosProj(inner, _, _)
                | Expr::ETrunc(inner, _) => visit(E(inner)),
                Expr::EApp(first, second, _)
                | Expr::EBecomes(first, second, _)
                | Expr::EBinOp(_, first, second, _)
                | Expr::EArrow(first, second, _) => {
                    visit(E(first));
                    visit(E(second));
                }
                Expr::EAsc(expr, ty, _)
                | Expr::EPi(_, ty, expr, _)
                | Expr::ESigma(_, ty, expr, _) => {
                    visit(T(ty));
                    visit(E(expr));
                }
                Expr::EIf {
                    condition,
                    then_branch,
                    else_branch,
                    span: _,
                } => {
                    visit(E(condition));
                    visit(E(then_branch));
                    visit(E(else_branch));
                }
                Expr::EPair(children, _)
                | Expr::EInfixSpine {
                    operands: children, ..
                } => children.iter_mut().for_each(|child| visit(E(child))),
                Expr::ELet(bindings, body, _) => {
                    for binding in bindings {
                        if let Some(annotation) = &mut binding.annotation {
                            visit(T(annotation));
                        }
                        visit(E(&mut binding.value));
                    }
                    visit(E(body));
                }
                Expr::EMatch {
                    scrut,
                    equation: _,
                    arms,
                    span: _,
                } => {
                    visit(E(scrut));
                    for arm in arms {
                        if let Some(guard) = &mut arm.guard {
                            visit(E(guard));
                        }
                        visit(E(&mut arm.body));
                    }
                }
                Expr::ERecord {
                    base,
                    fields,
                    span: _,
                } => {
                    if let Some(base) = base {
                        visit(E(base));
                    }
                    for field in fields {
                        visit(E(&mut field.value));
                    }
                }
            },
            // The default-fixity pass is reached only by the standalone
            // expression parser, where no leaf here has a reachable observable
            // today. The traversal must still not silently skip a subtree: the
            // declaration pass `reassociate_rtype` does reach these arms.
            Surface::Type(ty) => match ty {
                Type::TUniv(..) | Type::TCon(..) | Type::TVar(..) => {}
                Type::TTrunc(inner, _) => visit(T(inner)),
                Type::TPi(_, first, second, _)
                | Type::TSigma(_, first, second, _)
                | Type::TArr(first, second, _)
                | Type::TEffectArr(first, _, second, _)
                | Type::TApp(first, second, _) => {
                    visit(T(first));
                    visit(T(second));
                }
                Type::TRefine(_, carrier, predicate, _) => {
                    visit(T(carrier));
                    visit(E(predicate));
                }
                Type::TProj(base, _, _) => visit(E(base)),
            },
        }
    }
}

// ---- public parse functions ----

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PubEligibility {
    Eligible,
    Ineligible(&'static str),
    /// P1 already promises a role-specific public-space surface diagnostic.
    PublicSpace,
}

/// Classify every parsed declaration kind at the first seam where `pub` has
/// an inner declaration. This match deliberately has no catch-all: adding a
/// `Decl` variant creates a compile-time visibility-classification obligation.
fn pub_eligibility(decl: &Decl) -> PubEligibility {
    match decl {
        // Top-level name-introducing definitions with module-interface
        // identity (`33 §4` and §8).
        Decl::ViewDecl { .. }
        | Decl::LetDecl { .. }
        | Decl::PropDecl { .. }
        | Decl::TheoremDecl { .. }
        | Decl::AxiomDecl { .. }
        | Decl::AttachedProofDecl { .. }
        | Decl::DataDecl { .. }
        | Decl::ExplicitDataDecl { .. }
        | Decl::TypeAlias { .. }
        | Decl::RecordDecl { .. }
        | Decl::ForeignDecl { .. }
        | Decl::ClassDecl { .. } => PubEligibility::Eligible,

        // Anonymous headers, structural scope forms, generated instances,
        // status-bearing obligations, and declaration forms without a module
        // interface rule cannot carry visibility.
        Decl::BoundaryDecl {
            kind: BoundaryKind::Program,
            ..
        } => PubEligibility::Ineligible("a `program` header"),
        Decl::BoundaryDecl {
            kind: BoundaryKind::Package,
            ..
        } => PubEligibility::Ineligible("a `package` header"),
        Decl::SpaceDecl { .. } => PubEligibility::PublicSpace,
        Decl::FixityDecl { .. } => PubEligibility::Ineligible("a fixity declaration"),
        Decl::ProveDecl { .. } => PubEligibility::Ineligible("a `prove` obligation"),
        Decl::LawDecl { .. } => PubEligibility::Ineligible("a `law` declaration"),
        Decl::TemporalDecl { .. } => PubEligibility::Ineligible("a `temporal` obligation"),
        Decl::InstanceDecl { .. } => PubEligibility::Ineligible("an `instance` declaration"),
        Decl::DeriveDecl { .. } => PubEligibility::Ineligible("a `derive` declaration"),
        Decl::ModuleDecl { .. } => PubEligibility::Ineligible("a `module` declaration"),
        Decl::ImportDecl { .. } => PubEligibility::Ineligible("an `import` declaration"),
        Decl::ExportDecl { .. } => PubEligibility::Ineligible("an `export` declaration"),
        Decl::Pub(_) => PubEligibility::Ineligible("another `pub` marker"),
    }
}

/// Is `s` a contextual `temporal{}` operator word? (Atoms are idents that are
/// NOT one of these; `top`/`true` are atoms, not operators.) Pinning the
/// operator set here keeps the temporal grammar lexeme-free — only `temporal`
/// itself is a lexer keyword, so the grammar adds no global identifiers.
fn is_temporal_operator(s: &str) -> bool {
    matches!(
        s,
        "not" | "eventually" | "always" | "next" | "and" | "or" | "until" | "leadsto"
    )
}

pub fn parse_decls(src: &str) -> Result<Vec<Decl>, ElabError> {
    let tokens = crate::lexer::Lexer::lex(src)?;
    Parser::new(tokens, src.to_string()).parse_decls()
}

pub fn parse_expr(src: &str) -> Result<Expr, ElabError> {
    let tokens = crate::lexer::Lexer::lex(src)?;
    Parser::new(tokens, src.to_string()).parse_expr_only()
}

#[cfg(test)]
mod as_pattern_precedence_tests {
    use super::parse_expr;
    use crate::ast::{Expr, PatKind};
    use crate::error::ElabError;

    fn only_pattern(source: &str) -> crate::ast::Pattern {
        match parse_expr(source).expect("pattern fixture parses") {
            Expr::EMatch { ref mut arms, .. } if arms.len() == 1 => arms.remove(0).pat,
            other => panic!("expected one-arm match, got {other:?}"),
        }
    }

    #[test]
    fn constructor_application_binds_tighter_than_as() {
        // Promise class: normative compatibility vector (`32 §4`). MEASURED:
        // `C a as whole` produces As(Ctor(C, [a]), whole). CLAIMED: `as`
        // cannot become a constructor argument without grouping. THE GAP: the
        // paired grouped control below proves that argument-position As remains
        // representable rather than merely rejected everywhere.
        let pattern = only_pattern("match C { C a as whole |-> whole }");
        match &pattern.kind {
            PatKind::As(inner, alias) => {
                assert_eq!(alias, "whole");
                assert!(matches!(
                    inner.kind,
                    PatKind::Ctor(ref name, ref fields)
                        if name == "C" && fields.len() == 1
                ));
            }
            other => panic!("expected outer As wrapper, got {other:?}"),
        }

        let grouped = only_pattern("match C { C (D a as nested) tail |-> tail }");
        match &grouped.kind {
            PatKind::Ctor(name, fields) => {
                assert_eq!(name, "C");
                assert_eq!(fields.len(), 2);
                assert!(matches!(fields[0].kind, PatKind::As(_, ref alias) if alias == "nested"));
            }
            other => panic!("expected grouped argument As under C, got {other:?}"),
        }
    }

    #[test]
    fn unparenthesized_second_as_is_rejected_as_nonassociative() {
        match parse_expr("match C { C a as first as second |-> first }") {
            Err(ElabError::ParseError { msg, .. }) => assert_eq!(
                msg,
                "as-patterns are non-associative; parenthesize the inner as-pattern"
            ),
            other => panic!("expected the non-associativity diagnostic, got {other:?}"),
        }
    }

    #[test]
    fn record_pattern_retains_source_order_and_pun_distinction() {
        let record = only_pattern("match value { { later, earlier = Suc child } |-> child }");
        match &record.kind {
            PatKind::Record(fields) => {
                assert_eq!(fields.len(), 2);
                assert_eq!(fields[0].label, "later");
                assert!(fields[0].pattern.is_none());
                assert_eq!(fields[1].label, "earlier");
                assert!(matches!(
                    fields[1].pattern.as_ref().map(|pattern| &pattern.kind),
                    Some(PatKind::Ctor(name, children))
                        if name == "Suc" && children.len() == 1
                ));
            }
            other => panic!("expected a source-ordered record pattern, got {other:?}"),
        }
    }

    #[test]
    fn tuple_pattern_retains_surface_arity_while_parentheses_group() {
        let tuple = only_pattern("match value { (first, second, third) |-> second }");
        match &tuple.kind {
            PatKind::Tuple(components) => {
                assert_eq!(components.len(), 3);
                assert!(matches!(components[0].kind, PatKind::Var(ref name) if name == "first"));
                assert!(matches!(components[1].kind, PatKind::Var(ref name) if name == "second"));
                assert!(matches!(components[2].kind, PatKind::Var(ref name) if name == "third"));
            }
            other => panic!("expected a three-component surface tuple, got {other:?}"),
        }

        let grouped = only_pattern("match value { (single) |-> single }");
        assert!(matches!(grouped.kind, PatKind::Var(ref name) if name == "single"));
    }

    #[test]
    fn as_binds_tighter_than_flat_or() {
        // Promise class: normative compatibility vector (`32 §4`). MEASURED:
        // the first alternative is As(Ctor), while parenthesized nested `|`
        // contributes directly to the same three-element alternative vector.
        let pattern =
            only_pattern("match value { A item as whole | (B whole | C whole) |-> whole }");
        let PatKind::Or(alternatives) = &pattern.kind else {
            panic!("expected one flat or-pattern");
        };
        assert_eq!(alternatives.len(), 3);
        assert!(matches!(alternatives[0].kind, PatKind::As(_, ref name) if name == "whole"));
        assert!(matches!(alternatives[1].kind, PatKind::Ctor(ref name, _) if name == "B"));
        assert!(matches!(alternatives[2].kind, PatKind::Ctor(ref name, _) if name == "C"));
    }

    #[test]
    fn constructor_argument_or_requires_parentheses() {
        let grouped = only_pattern("match value { Wrap (A x | B x) |-> x }");
        let PatKind::Ctor(name, fields) = &grouped.kind else {
            panic!("expected a constructor pattern");
        };
        assert_eq!(name, "Wrap");
        assert!(
            matches!(fields.as_slice(), [crate::ast::Pattern { kind: PatKind::Or(alternatives), .. }] if alternatives.len() == 2)
        );

        let ungrouped = only_pattern("match value { Wrap A x | B x |-> x }");
        assert!(matches!(ungrouped.kind, PatKind::Or(ref alternatives) if alternatives.len() == 2));
    }
}
