//! Parsing a source and dropping its tree cost heap, not native stack.
//!
//! Every row nests or chains one form 65,536 times and runs on the default
//! 2 MiB test-thread stack. Before the parser and the drops moved off the
//! native stack, each row aborted there with a stack overflow, at a depth
//! between about 100 and 26,000 in a debug build.

#[path = "support/default_test_stack.rs"]
mod default_test_stack;

use default_test_stack::on_the_default_test_stack;
use ken_elaborator::parser::{parse_decls, parse_expr, MAX_EXPR_PAREN_DEPTH};
use ken_elaborator::{Decl, ElabError, Expr, PatKind, Pattern, TemporalExpr, Type};

const DEEP: usize = 65_536;

/// What the repeated text stands in.
enum Place {
    Expr,
    /// `fn f (x : T) : Nat = Zero`
    Type,
    /// `match x { P |-> x }`
    Pattern,
    /// `temporal t { F }`
    Formula,
    Decl,
}

/// `open` repeated, `leaf`, then `close` repeated, standing in `place`.
struct Form {
    place: Place,
    open: &'static str,
    leaf: &'static str,
    close: &'static str,
    /// From one level's node to the nested level's. `None` at the leaf.
    inward: for<'a> fn(Tree<'a>) -> Option<Tree<'a>>,
}

#[derive(Clone, Copy)]
enum Tree<'a> {
    Expr(&'a Expr),
    Type(&'a Type),
    Pattern(&'a Pattern),
    Formula(&'a TemporalExpr),
    Decl(&'a Decl),
}

impl Form {
    fn source(&self, depth: usize) -> String {
        let (before, after) = match self.place {
            Place::Expr | Place::Decl => ("", ""),
            Place::Type => ("fn f (x : ", ") : Nat = Zero"),
            Place::Pattern => ("match x { ", " |-> x }"),
            Place::Formula => ("temporal t { ", " }"),
        };
        format!(
            "{before}{}{}{}{after}",
            self.open.repeat(depth),
            self.leaf,
            self.close.repeat(depth)
        )
    }

    /// Parse `depth` repetitions, count the tree's levels, and drop the tree.
    fn assert_parses_to(&self, depth: usize, levels: usize) {
        let source = self.source(depth);
        match self.place {
            Place::Expr => {
                let tree = parse_expr(&source).expect("deep expression parses");
                assert_eq!(self.levels(Tree::Expr(&tree)), levels);
            }
            Place::Pattern => {
                let tree = parse_expr(&source).expect("deep pattern parses");
                let Expr::EMatch { arms, .. } = &tree else {
                    panic!("expected a match");
                };
                assert_eq!(self.levels(Tree::Pattern(&arms[0].pat)), levels);
            }
            Place::Type | Place::Formula | Place::Decl => {
                let decls = parse_decls(&source).expect("deep declaration parses");
                let root = match &decls[..] {
                    [Decl::ViewDecl { params, .. }] => Tree::Type(&params[0].ty),
                    [Decl::TemporalDecl { formula, .. }] => Tree::Formula(formula),
                    [decl] => Tree::Decl(decl),
                    _ => panic!("expected one declaration"),
                };
                assert_eq!(self.levels(root), levels);
            }
        }
    }

    fn levels(&self, root: Tree<'_>) -> usize {
        std::iter::successors(Some(root), |tree| (self.inward)(*tree)).count() - 1
    }
}

/// One test per form. MEASURED in each: 65,536 levels parse on the stated
/// 2 MiB stack, the tree holds that many levels, and dropping it returns.
/// CLAIMED: neither the parser nor a drop recurses once per level of this
/// form. THE GAP: each form is nested in itself; the base-to-tip comparison in
/// the hand-off covers mixtures.
macro_rules! rows {
    ($($row:ident: $place:ident $open:literal $leaf:literal $close:literal
        => $levels:expr, $inward:expr;)*) => {$(
        /// Durable invariant; see the note on `rows`.
        #[test]
        fn $row() {
            on_the_default_test_stack(stringify!($row), || {
                let form = Form {
                    place: Place::$place,
                    open: $open,
                    leaf: $leaf,
                    close: $close,
                    inward: $inward,
                };
                form.assert_parses_to(DEEP, $levels);
            });
        }
    )*};
}

/// The nested child of each listed node: `step!(Expr, Expr::EOld(e, _) => Expr(e))`
/// goes from `old e` to `e`.
macro_rules! step {
    ($($sort:ident, $pattern:pat $(if $guard:expr)? => $next:ident($child:expr));+) => {
        |tree| match tree {
            $(Tree::$sort($pattern) $(if $guard)? => Some(Tree::$next($child)),)+
            _ => None,
        }
    };
}

// Grouping adds no node, so its rows expect no level. A row with two nodes per
// level counts both.
rows! {
    record: Expr "{ a = " "x" " }" => DEEP,
        step!(Expr, Expr::ERecord { fields, .. } => Expr(&fields[0].value));
    record_later_field: Expr "{ b = y, c, a = " "x" " }" => DEEP,
        step!(Expr, Expr::ERecord { fields, .. } => Expr(&fields[2].value));
    record_update: Expr "{ r | a = " "x" " }" => DEEP,
        step!(Expr, Expr::ERecord { base: Some(_), fields, .. } => Expr(&fields[0].value));
    match_body: Expr "match x { A |-> " "x" " }" => DEEP,
        step!(Expr, Expr::EMatch { arms, .. } => Expr(&arms[0].body));
    match_later_body: Expr "match x { A |-> y ; B |-> " "x" " }" => DEEP,
        step!(Expr, Expr::EMatch { arms, .. } => Expr(&arms[1].body));
    match_scrutinee: Expr "match " "x" " { A |-> x }" => DEEP,
        step!(Expr, Expr::EMatch { scrut, .. } => Expr(scrut));
    let_body: Expr "let x = y in " "x" "" => DEEP,
        step!(Expr, Expr::ELet(_, body, _) => Expr(body));
    let_value: Expr "let x = " "x" " in x" => DEEP,
        step!(Expr, Expr::ELet(bindings, _, _) => Expr(&bindings[0].value));
    let_later_value: Expr "let w = v; x = " "x" " in x" => DEEP,
        step!(Expr, Expr::ELet(bindings, _, _) => Expr(&bindings[1].value));
    let_annotation: Expr "let x : { z : A | " "x" " } = x in x" => 2 * DEEP,
        step!(Expr, Expr::ELet(bindings, _, _) => Type(bindings[0].annotation.as_ref().unwrap());
            Type, Type::TRefine(_, _, predicate, _) => Expr(predicate));
    if_condition: Expr "if " "x" " then x else y" => DEEP,
        step!(Expr, Expr::EIf { condition, .. } => Expr(condition));
    if_then: Expr "if x then " "x" " else y" => DEEP,
        step!(Expr, Expr::EIf { then_branch, .. } => Expr(then_branch));
    if_else: Expr "if x then y else " "x" "" => DEEP,
        step!(Expr, Expr::EIf { else_branch, .. } => Expr(else_branch));
    lambda: Expr "\\x. " "x" "" => DEEP,
        step!(Expr, Expr::ELam(_, body, _) => Expr(body));
    old: Expr "old " "x" "" => DEEP,
        step!(Expr, Expr::EOld(operand, _) => Expr(operand));
    truncation: Expr "|| " "x" " ||" => DEEP,
        step!(Expr, Expr::ETrunc(inner, _) => Expr(inner));
    becomes: Expr "(x becomes " "x" ")" => DEEP,
        step!(Expr, Expr::EBecomes(_, value, _) => Expr(value));
    arrow: Expr "x -> " "x" "" => DEEP,
        step!(Expr, Expr::EArrow(_, codomain, _) => Expr(codomain));
    dependent_arrow: Expr "(x : A) -> " "A" "" => DEEP,
        step!(Expr, Expr::EPi(_, _, codomain, _) => Expr(codomain));
    dependent_pair: Expr "(x : A) × " "A" "" => DEEP,
        step!(Expr, Expr::ESigma(_, _, codomain, _) => Expr(codomain));
    dependent_arrow_domain: Expr "(x : { y : A | " "x" " }) -> A" => 2 * DEEP,
        step!(Expr, Expr::EPi(_, domain, _, _) => Type(domain);
            Type, Type::TRefine(_, _, predicate, _) => Expr(predicate));
    ascription_type: Expr "(x : { y : A | " "x" " })" => 2 * DEEP,
        step!(Expr, Expr::EAsc(_, ty, _) => Type(ty);
            Type, Type::TRefine(_, _, predicate, _) => Expr(predicate));
    ungrouped_ascription_type: Expr "x : { y : A | " "x" " }" => 2 * DEEP,
        step!(Expr, Expr::EAsc(_, ty, _) => Type(ty);
            Type, Type::TRefine(_, _, predicate, _) => Expr(predicate));
    argument_of_a_user_operator: Expr "f (" "x <+> y" ")" => DEEP + 1,
        step!(Expr, Expr::EApp(_, argument, _) => Expr(argument));
    type_with_a_user_operator: Expr "(x : { y : A | " "x <+> y" " })" => 2 * DEEP + 1,
        step!(Expr, Expr::EAsc(_, ty, _) => Type(ty);
            Expr, Expr::EApp(_, argument, _) => Expr(argument);
            Type, Type::TRefine(_, _, predicate, _) => Expr(predicate));

    type_grouping: Type "(" "Nat" ")" => 0, |_| None;
    type_argument: Type "List (" "Nat" ")" => DEEP,
        step!(Type, Type::TApp(_, argument, _) => Type(argument));
    type_arrow: Type "Nat -> " "Nat" "" => DEEP,
        step!(Type, Type::TArr(_, codomain, _) => Type(codomain));
    type_arrow_domain: Type "(" "Nat" " -> Nat)" => DEEP,
        step!(Type, Type::TArr(domain, _, _) => Type(domain));
    type_effect_arrow: Type "Nat -> [FS] " "Nat" "" => DEEP,
        step!(Type, Type::TEffectArr(_, _, codomain, _) => Type(codomain));
    type_dependent_arrow: Type "(y : Nat) -> " "Nat" "" => DEEP,
        step!(Type, Type::TPi(_, _, codomain, _) => Type(codomain));
    type_dependent_arrow_domain: Type "(y : " "Nat" ") -> Nat" => DEEP,
        step!(Type, Type::TPi(_, domain, _, _) => Type(domain));
    type_dependent_pair: Type "(y : Nat) × " "Nat" "" => DEEP,
        step!(Type, Type::TSigma(_, _, codomain, _) => Type(codomain));
    type_truncation: Type "|| " "Nat" " ||" => DEEP,
        step!(Type, Type::TTrunc(inner, _) => Type(inner));
    refinement_carrier: Type "{ y : " "Nat" " | y }" => DEEP,
        step!(Type, Type::TRefine(_, carrier, _, _) => Type(carrier));
    refinement_predicate: Type "{ y : Nat | (y : " "Nat" ") }" => 2 * DEEP,
        step!(Type, Type::TRefine(_, _, predicate, _) => Expr(predicate);
            Expr, Expr::EAsc(_, ty, _) => Type(ty));

    pattern_grouping: Pattern "(" "Zero" ")" => 0, |_| None;
    pattern_constructor: Pattern "Suc (" "Zero" ")" => DEEP,
        step!(Pattern, Pattern { kind: PatKind::Ctor(_, arguments), .. } if !arguments.is_empty()
            => Pattern(&arguments[0]));
    pattern_tuple: Pattern "(y, " "Zero" ")" => DEEP,
        step!(Pattern, Pattern { kind: PatKind::Tuple(components), .. } => Pattern(&components[1]));
    pattern_record: Pattern "{ b, a = " "Zero" " }" => DEEP,
        step!(Pattern, Pattern { kind: PatKind::Record(fields), .. }
            => Pattern(fields[1].pattern.as_ref().unwrap()));
    pattern_as: Pattern "(" "Zero" " as y)" => DEEP,
        step!(Pattern, Pattern { kind: PatKind::As(inner, _), .. } => Pattern(inner));

    temporal_grouping: Formula "(" "a" ")" => 0, |_| None;
    temporal_prefix: Formula "not " "a" "" => DEEP,
        step!(Formula, TemporalExpr::Not(inner) => Formula(inner));
    temporal_operand: Formula "a and (" "a" ")" => DEEP,
        step!(Formula, TemporalExpr::And(_, right) => Formula(right));

    nested_module: Decl "module M { " "const d : Nat = Zero" " }" => DEEP,
        step!(Decl, Decl::ModuleDecl { decls, .. } => Decl(&decls[0]));

    // Chains nest nothing in the source, but each is a deep tree.
    application_chain: Expr "" "f" " x" => DEEP,
        step!(Expr, Expr::EApp(function, _, _) => Expr(function));
    projection_chain: Expr "" "x" ".a" => DEEP,
        step!(Expr, Expr::EProj(base, _, _) => Expr(base));
    positional_projection_chain: Expr "" "x" ".1" => DEEP,
        step!(Expr, Expr::EPosProj(base, _, _) => Expr(base));
    operator_chain: Expr "" "1" " + 1" => DEEP,
        step!(Expr, Expr::EBinOp(_, left, _, _) => Expr(left));
    // `a <+> b` is `(<+>) a b`, so the left operand is two nodes in.
    user_operator_chain: Expr "" "x" " <+> y" => DEEP, |tree| match tree {
        Tree::Expr(Expr::EApp(function, _, _)) => match &**function {
            Expr::EApp(_, left, _) => Some(Tree::Expr(left)),
            _ => None,
        },
        _ => None,
    };
    type_application_chain: Type "" "T" " A" => DEEP,
        step!(Type, Type::TApp(function, _, _) => Type(function));
    type_projection_chain: Type "" "d" ".a" => DEEP,
        step!(Type, Type::TProj(base, _, _) => Expr(base);
            Expr, Expr::EProj(base, _, _) => Expr(base));
    temporal_operator_chain: Formula "" "a" " or a" => DEEP,
        step!(Formula, TemporalExpr::Or(left, _) => Formula(left));
}

/// Durable invariant. MEASURED: nested `(… | …)` patterns parse into one flat
/// list. CLAIMED: flattening costs neither stack nor a copy per level. THE
/// GAP: alternatives on the left of a nested pattern are not covered.
#[test]
fn pattern_alternatives() {
    on_the_default_test_stack("pattern_alternatives", || {
        let source = format!(
            "match x {{ {}Zero{} |-> x }}",
            "(A | ".repeat(DEEP),
            ")".repeat(DEEP)
        );
        let tree = parse_expr(&source).expect("deep alternatives parse");
        let Expr::EMatch { arms, .. } = &tree else {
            panic!("expected a match");
        };
        let PatKind::Or(alternatives) = &arms[0].pat.kind else {
            panic!("expected one or-pattern");
        };
        assert_eq!(alternatives.len(), DEEP + 1);
    });
}

/// Durable invariant. MEASURED: a match guard holds 16,384 nested matches.
/// CLAIMED: a guard costs no native stack. THE GAP: the depth is smaller than
/// in the other rows because telling a match from a record scans ahead over
/// the whole guard, which takes quadratic time.
#[test]
fn match_guard() {
    on_the_default_test_stack("match_guard", || {
        Form {
            place: Place::Expr,
            open: "match x { A if ",
            leaf: "x",
            close: " |-> x }",
            inward: step!(Expr, Expr::EMatch { arms, .. } => Expr(arms[0].guard.as_ref().unwrap())),
        }
        .assert_parses_to(16_384, 16_384);
    });
}

/// Durable invariant. MEASURED: one level more than the `(` limit parses for
/// two forms without one. CLAIMED: that limit counts only `(`. THE GAP: a
/// separate limit on another form would need its own row.
#[test]
fn the_parenthesis_limit_does_not_bind_other_forms() {
    on_the_default_test_stack("the_parenthesis_limit_does_not_bind_other_forms", || {
        let past = MAX_EXPR_PAREN_DEPTH + 1;
        Form {
            place: Place::Expr,
            open: "old ",
            leaf: "x",
            close: "",
            inward: step!(Expr, Expr::EOld(operand, _) => Expr(operand)),
        }
        .assert_parses_to(past, past);
        Form {
            place: Place::Expr,
            open: "\\x. ",
            leaf: "x",
            close: "",
            inward: step!(Expr, Expr::ELam(_, body, _) => Expr(body)),
        }
        .assert_parses_to(past, past);
    });
}

fn assert_parse_error<T>(result: Result<T, ElabError>, expected: &str) {
    match result {
        Err(ElabError::ParseError { msg, .. }) => assert!(msg.contains(expected), "{msg}"),
        Err(other) => panic!("expected a parse error, got {other:?}"),
        Ok(_) => panic!("expected a parse error"),
    }
}

/// Durable invariant. MEASURED: a syntax error that follows deep syntax, or
/// interrupts it, is returned for each tree type. CLAIMED: the error path
/// drops finished trees and open levels without native recursion. THE GAP:
/// one form per tree type stands for the rest, which share its drop.
#[test]
fn a_syntax_error_after_deep_syntax_is_returned() {
    on_the_default_test_stack("a_syntax_error_after_deep_syntax_is_returned", || {
        let nest = |open: &str, leaf: &str, close: &str| {
            format!("{}{leaf}{}", open.repeat(DEEP), close.repeat(DEEP))
        };

        let expr = nest("(", "x", " : A)");
        assert_parse_error(parse_expr(&format!("{expr} )")), "unexpected token");
        assert_parse_error(parse_expr(&format!("{expr} + =")), "expected an expression");
        assert_parse_error(parse_expr(&"(y, ".repeat(DEEP)), "expected an expression");

        let ty = nest("Nat -> ", "Nat", "");
        assert_parse_error(
            parse_decls(&format!("fn f (x : {ty} = Zero")),
            "expected RParen",
        );

        let pattern = nest("Suc (", "Zero", ")");
        assert_parse_error(
            parse_expr(&format!("match x {{ {pattern} ; A |-> x }}")),
            "expected MapsTo",
        );

        let formula = nest("not ", "a", "");
        assert_parse_error(
            parse_decls(&format!("temporal t {{ {formula} ( }}")),
            "expected RBrace",
        );

        let module = nest("module M { ", "const d : Nat = Zero", " }");
        assert_parse_error(
            parse_decls(&format!("module M {{ {module} = }}")),
            "or 'space proc', found Eq",
        );
    });
}

/// Durable invariant. MEASURED: 65,536 `pub` markers are refused as one
/// marker on another. CLAIMED: the refusal does not recurse. THE GAP: none
/// known; no accepted source repeats `pub`.
#[test]
fn repeated_public_markers_are_refused() {
    on_the_default_test_stack("repeated_public_markers_are_refused", || {
        let source = format!("{}const d : Nat = Zero", "pub ".repeat(DEEP));
        assert_parse_error(parse_decls(&source), "another `pub` marker");
    });
}
