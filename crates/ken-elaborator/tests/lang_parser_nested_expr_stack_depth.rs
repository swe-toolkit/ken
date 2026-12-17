//! Nested `(` costs heap, not native stack.
//!
//! The seven parenthesized forms once aborted at about 50 levels on the
//! default 2 MiB test-thread stack in a debug build. Each form's expected
//! tree is written out here, independently of the parser, with every span.
//! The same expectations held on the recursive parser at depth 40.
//!
//! Records, `match`, `let`, `if`, lambda, `old`, truncation, types and
//! patterns still recurse on the native stack and are out of scope here.

use std::process::Command;

use ken_elaborator::error::ElabError;
use ken_elaborator::parser::{parse_expr, MAX_EXPR_PAREN_DEPTH};
use ken_elaborator::{Expr, Span, Type};

/// A preorder node label and its source range.
type Node = (String, usize, usize);

/// What a level's parentheses are to the tree.
enum Parens {
    /// Only grouping, so every level re-spans the same content.
    Grouping,
    /// Grouping around an operand, so a level's node takes the range of the
    /// parentheses one level out.
    Operand,
    /// Part of the form, so a level's node has the range of its own.
    Former,
}

/// One parenthesized form: `open` repeated, `leaf`, then `close` repeated.
struct Form {
    name: &'static str,
    open: &'static str,
    leaf: &'static str,
    close: &'static str,
    parens: Parens,
    /// Byte offset of `(` within `open`.
    paren: usize,
    /// Length of `close` through its `)`.
    closer: usize,
    /// The nodes of one level that precede the nested expression, given the
    /// level's own range and the offset of its `open`.
    level: fn(start: usize, end: usize, open: usize) -> Vec<Node>,
    leaf_nodes: fn(start: usize, end: usize, leaf: usize) -> Vec<Node>,
}

fn node(label: &str, start: usize, end: usize) -> Node {
    (label.to_owned(), start, end)
}

fn variable(start: usize, end: usize, _leaf: usize) -> Vec<Node> {
    vec![node("var x", start, end)]
}

const GROUPING: Form = Form {
    name: "grouping",
    open: "(",
    leaf: "x",
    close: ")",
    parens: Parens::Grouping,
    paren: 0,
    closer: 1,
    level: |_, _, _| Vec::new(),
    leaf_nodes: variable,
};

const USER_OPERATOR: Form = Form {
    name: "grouping around a user operator",
    open: "(",
    leaf: "x <+> y",
    close: ")",
    parens: Parens::Grouping,
    paren: 0,
    closer: 1,
    level: |_, _, _| Vec::new(),
    // Applied as `(<+>) x y`. The operator follows its left operand, so the
    // inner application spans both.
    leaf_nodes: |_, _, leaf| {
        vec![
            node("app", leaf, leaf + 7),
            node("app", leaf, leaf + 5),
            node("var <+>", leaf + 2, leaf + 5),
            node("var x", leaf, leaf + 1),
            node("var y", leaf + 6, leaf + 7),
        ]
    },
};

const CONS_ARGUMENT: Form = Form {
    name: "Cons argument",
    open: "Cons Nat Zero (",
    leaf: "x",
    close: ")",
    parens: Parens::Operand,
    paren: 14,
    closer: 1,
    level: |start, end, open| {
        vec![
            node("app", start, end),
            node("app", open, open + 13),
            node("app", open, open + 8),
            node("con Cons", open, open + 4),
            node("con Nat", open + 5, open + 8),
            node("con Zero", open + 9, open + 13),
        ]
    },
    leaf_nodes: variable,
};

const RIGHT_OPERAND: Form = Form {
    name: "right infix operand",
    open: "y + (",
    leaf: "x",
    close: ")",
    parens: Parens::Operand,
    paren: 4,
    closer: 1,
    level: |start, end, open| vec![node("add", start, end), node("var y", open, open + 1)],
    leaf_nodes: variable,
};

const PAIR: Form = Form {
    name: "pair",
    open: "(y, ",
    leaf: "x",
    close: ")",
    parens: Parens::Former,
    paren: 0,
    closer: 1,
    level: |start, end, open| vec![node("pair", start, end), node("var y", open + 1, open + 2)],
    leaf_nodes: variable,
};

const ASCRIPTION: Form = Form {
    name: "ascription",
    open: "(",
    leaf: "x",
    close: " : A)",
    parens: Parens::Former,
    paren: 0,
    closer: 5,
    level: |start, end, _| vec![node("asc A", start, end)],
    leaf_nodes: variable,
};

const PROJECTION: Form = Form {
    name: "projection base",
    open: "(",
    leaf: "x",
    close: ").a",
    parens: Parens::Operand,
    paren: 0,
    closer: 1,
    level: |start, end, _| vec![node("proj a", start, end)],
    leaf_nodes: variable,
};

const FORMS: [&Form; 7] = [
    &GROUPING,
    &USER_OPERATOR,
    &CONS_ARGUMENT,
    &RIGHT_OPERAND,
    &PAIR,
    &ASCRIPTION,
    &PROJECTION,
];

impl Form {
    fn source(&self, depth: usize) -> String {
        format!(
            "{}{}{}",
            self.open.repeat(depth),
            self.leaf,
            self.close.repeat(depth)
        )
    }

    /// The expected tree in preorder.
    fn expected(&self, depth: usize) -> Vec<Node> {
        let leaf = depth * self.open.len();
        let total = leaf + self.leaf.len() + depth * self.close.len();
        let parens_at = |level: usize| {
            (
                level * self.open.len() + self.paren,
                total - (level + 1) * self.close.len() + self.closer,
            )
        };
        let mut nodes = Vec::new();
        for level in 0..depth {
            let (start, end) = match self.parens {
                Parens::Former => parens_at(level),
                Parens::Grouping | Parens::Operand if level == 0 => (0, total),
                Parens::Grouping | Parens::Operand => parens_at(level - 1),
            };
            nodes.extend((self.level)(start, end, level * self.open.len()));
        }
        let (start, end) = match self.parens {
            Parens::Grouping => parens_at(0),
            Parens::Operand => parens_at(depth - 1),
            Parens::Former => (leaf, leaf + self.leaf.len()),
        };
        nodes.extend((self.leaf_nodes)(start, end, leaf));
        nodes
    }
}

/// Preorder without native recursion, so the oracle cannot itself overflow.
fn preorder(root: &Expr) -> Vec<Node> {
    let mut nodes = Vec::new();
    let mut pending = vec![root];
    while let Some(expr) = pending.pop() {
        let label = match expr {
            Expr::EVar(name, _) => format!("var {name}"),
            Expr::ECon(name, _) => format!("con {name}"),
            Expr::EApp(function, argument, _) => {
                pending.extend([&**argument, &**function]);
                "app".to_owned()
            }
            Expr::EBinOp(ken_elaborator::BinOp::Add, left, right, _) => {
                pending.extend([&**right, &**left]);
                "add".to_owned()
            }
            Expr::EPair(components, _) => {
                pending.extend(components.iter().rev());
                "pair".to_owned()
            }
            Expr::EAsc(inner, ty, _) => {
                pending.push(inner);
                match &**ty {
                    Type::TVar(name, _) => format!("asc {name}"),
                    other => panic!("unexpected ascribed type {other:?}"),
                }
            }
            Expr::EProj(base, field, _) => {
                pending.push(base);
                format!("proj {field}")
            }
            _ => panic!("a node no form in this file produces"),
        };
        let Span { start, end, .. } = expr.span();
        nodes.push((label, *start, *end));
    }
    nodes
}

fn assert_tree(form: &Form, depth: usize) {
    let tree = parse_expr(&form.source(depth))
        .unwrap_or_else(|error| panic!("{} at depth {depth}: {error:?}", form.name));
    let (actual, expected) = (preorder(&tree), form.expected(depth));
    let difference = actual.iter().zip(&expected).position(|(a, e)| a != e);
    assert_eq!(
        difference.map(|at| (&actual[at], &expected[at])),
        None,
        "{} at depth {depth}: first differing node",
        form.name
    );
    assert_eq!(
        actual.len(),
        expected.len(),
        "{} at depth {depth}",
        form.name
    );
}

/// Promise class: normative compatibility vector. MEASURED: each form's tree
/// and spans at depth 40 equal the written-out expectation. CLAIMED: the heap
/// stack builds the recursive parser's tree; that parser passed this same row.
/// THE GAP: seven forms are a sample of the grammar, not all of it.
#[test]
fn seven_parenthesized_forms_keep_their_tree_at_depth_40() {
    for form in FORMS {
        assert_tree(form, 40);
    }
}

const DEPTH_CHILD: &str = "KEN_PARSER_NESTED_EXPR_DEPTH_CHILD";

/// Re-run `row` in a child and run `check` there, on a test thread with the
/// standard library's default stack of 2 MiB. The child drops RUST_MIN_STACK
/// so that no caller can change that size: it is the size these rows are
/// about. The harness runs a test body on a spawned thread, never on the main
/// thread, and sets no stack size of its own. An overflow aborts the child,
/// and the assertion reports it by name.
fn on_the_default_test_stack(row: &str, check: impl FnOnce()) {
    if std::env::var_os(DEPTH_CHILD).is_some() {
        check();
        return;
    }
    let output = Command::new(std::env::current_exe().expect("test executable path"))
        .args([row, "--exact"])
        .env(DEPTH_CHILD, "1")
        .env_remove("RUST_MIN_STACK")
        .output()
        .expect("depth child must start");
    assert!(
        output.status.success(),
        "{row} must pass on the default test-thread stack: {}\n{}{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

/// Durable invariant, one row per form, on the 2 MiB stack above. Measured
/// there in a debug build: the old parser recursed through nine functions per
/// `(` and overflowed past 50 levels, or 55 around a user operator. Recursing
/// once per `(` from the present parser is cheaper and overflows past 194 to
/// 255, so four times the old limit would not notice it. This depth does, and
/// is far below the 14,492 levels past which dropping a nested pair, the first
/// of these trees to fail, overflows.
const DEEP: usize = 1_000;

#[test]
fn grouping_parses_deeply() {
    on_the_default_test_stack("grouping_parses_deeply", || assert_tree(&GROUPING, DEEP));
}

#[test]
fn user_operator_grouping_parses_deeply() {
    on_the_default_test_stack("user_operator_grouping_parses_deeply", || {
        assert_tree(&USER_OPERATOR, DEEP)
    });
}

#[test]
fn cons_argument_parses_deeply() {
    on_the_default_test_stack("cons_argument_parses_deeply", || {
        assert_tree(&CONS_ARGUMENT, DEEP)
    });
}

#[test]
fn right_operand_parses_deeply() {
    on_the_default_test_stack("right_operand_parses_deeply", || {
        assert_tree(&RIGHT_OPERAND, DEEP)
    });
}

#[test]
fn pair_parses_deeply() {
    on_the_default_test_stack("pair_parses_deeply", || assert_tree(&PAIR, DEEP));
}

#[test]
fn ascription_parses_deeply() {
    on_the_default_test_stack("ascription_parses_deeply", || {
        assert_tree(&ASCRIPTION, DEEP)
    });
}

#[test]
fn projection_base_parses_deeply() {
    on_the_default_test_stack("projection_base_parses_deeply", || {
        assert_tree(&PROJECTION, DEEP)
    });
}

fn assert_refused_at(source: &str, open: usize) {
    let error = parse_expr(source)
        .map(|_| ())
        .expect_err("a level past the bound is refused");
    assert_eq!(error.code().as_str(), "E0001");
    let ElabError::ParseError { msg, span } = error else {
        panic!("expected a parse error, got {error:?}");
    };
    assert_eq!(msg, "expression nesting exceeds 65536 levels");
    assert_eq!((span.start, span.end), (open, open + 1));
}

/// Promise class: normative compatibility vector for an implementation limit.
/// MEASURED: level 65,537 is refused with E0001 at its `(` on 2 MiB,
/// for a form with empty frames and one whose frames hold trees. CLAIMED: a
/// source past the bound is refused, never aborted. THE GAP: acceptance at
/// the bound is checked through the CLI, on the sized worker.
#[test]
fn grouping_past_the_bound_is_a_coded_parse_error() {
    let past = MAX_EXPR_PAREN_DEPTH + 1;
    on_the_default_test_stack("grouping_past_the_bound_is_a_coded_parse_error", || {
        for form in [&GROUPING, &PAIR] {
            assert_refused_at(
                &form.source(past),
                MAX_EXPR_PAREN_DEPTH * form.open.len() + form.paren,
            );
        }
    });
}

/// Durable invariant. MEASURED: levels inside a record count with those
/// around it, and closed siblings do not count. CLAIMED: the bound is on open
/// nesting, not on the number of parentheses. THE GAP: one re-entrant form,
/// the record, stands for the others.
#[test]
fn the_bound_counts_open_levels_only() {
    on_the_default_test_stack("the_bound_counts_open_levels_only", || {
        let outer = MAX_EXPR_PAREN_DEPTH - 1;
        let (open, close) = ("(".repeat(outer), ")".repeat(outer));
        assert_refused_at(
            &format!("{open}{{ a = ((x)) }}{close}"),
            outer + "{ a = (".len(),
        );

        let siblings = vec!["(x)"; MAX_EXPR_PAREN_DEPTH + 1].join(", ");
        match parse_expr(&format!("({siblings})")).expect("closed siblings do not nest") {
            Expr::EPair(components, _) => assert_eq!(components.len(), MAX_EXPR_PAREN_DEPTH + 1),
            _ => panic!("expected one wide pair"),
        }
    });
}
