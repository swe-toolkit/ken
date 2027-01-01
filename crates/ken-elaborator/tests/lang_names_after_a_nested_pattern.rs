//! A name in a match arm stands for what is written, however deep the patterns
//! of the other arms are.
//! Spec: `spec/30-surface/34-data-match.md §3.1`.
//! Promise class: durable invariants. Every program enters via
//! `elaborate_file`.

use ken_elaborator::ElabEnv;
use ken_kernel::{normalize, Context, Term};
use std::fmt::Write;

/// Every name an arm can read, in one value: the arm, the names and the number
/// that the column's own name stands for.
const SEEN: &str = "
data Tag = ArmDeep | ArmMiddle | ArmRest | Out1 | Out2 | Out3 | Field0 | Field1 | Field2 | Field3
data Seen = MkSeen Tag (List Tag) Nat
data Row1 = MkRow1 Tag Nat Tag
data Row2 = MkRow2 Tag Nat Tag Tag
data Row3 = MkRow3 Tag Nat Tag Tag Tag
";

fn normal(env: &ElabEnv, name: &str) -> Term {
    let id = *env.globals.get(name).expect("named checked value");
    let body = env
        .env
        .transparent_body(id)
        .expect("checked transparent value")
        .1;
    normalize(&env.env, &Context::new(), &body)
}

fn nat(count: usize) -> String {
    (0..count).fold("Zero".into(), |inner, _| format!("(Suc {inner})"))
}

/// How the arm that covers the rest writes it.
#[derive(Clone, Copy, PartialEq)]
enum Rest {
    Anything,
    Name,
    As,
    Either,
}

/// One match: the number in the row's column is tested `deep` constructors
/// deep, and another arm covers what is left from `rest` constructors on.
#[derive(Clone, Copy)]
struct Shape {
    outside: usize,
    behind: usize,
    deep: usize,
    rest: usize,
    written: Rest,
}

impl Shape {
    /// `_` and a name with every number of names; the other two ways to write
    /// the rest with as many names outside as behind.
    fn with(outside: usize) -> Vec<Self> {
        let mut shapes = Vec::new();
        for behind in 1..=3 {
            let written: &[Rest] = if outside == behind {
                &[Rest::Anything, Rest::Name, Rest::As, Rest::Either]
            } else {
                &[Rest::Anything, Rest::Name]
            };
            for deep in 1..=4 {
                for rest in 0..=deep {
                    shapes.extend(written.iter().map(|&written| Self {
                        outside,
                        behind,
                        deep,
                        rest,
                        written,
                    }));
                }
            }
        }
        shapes
    }

    fn outside_names(&self) -> Vec<String> {
        (1..=self.outside)
            .map(|index| format!("out{index}"))
            .collect()
    }

    fn fields(&self) -> Vec<String> {
        (1..=self.behind)
            .map(|index| format!("field{index}"))
            .collect()
    }

    /// An arm's body: the arm, every name in scope, and `own`.
    fn seen(&self, arm: &str, own: &str) -> String {
        let mut names = self.outside_names();
        names.push("field0".into());
        names.extend(self.fields());
        names.push("local".into());
        let list = names
            .iter()
            .rev()
            .fold("(Nil Tag)".to_string(), |rest, name| {
                format!("(Cons Tag {name} {rest})")
            });
        format!("MkSeen {arm} {list} {own}")
    }

    fn arm(&self, pattern: &str, body: &str) -> String {
        format!(
            "MkRow{} field0 {pattern} {} ↦ {body}",
            self.behind,
            self.fields().join(" ")
        )
    }

    fn signature(&self, name: &str) -> String {
        let parameters = self
            .outside_names()
            .iter()
            .map(|name| format!("({name} : Tag) "))
            .collect::<String>();
        format!(
            "fn {name} {parameters}(row : Row{}) : Seen = let local : Tag = out1 in match row",
            self.behind
        )
    }

    fn nested(&self, name: &str) -> String {
        let under = |depth: usize, inner: &str| {
            (0..depth).fold(inner.to_string(), |inner, _| format!("(Suc {inner})"))
        };
        let (pattern, own) = match self.written {
            Rest::Anything => ("_", "Zero"),
            Rest::Name => ("rest", "rest"),
            Rest::As => ("(_ as rest)", "rest"),
            Rest::Either => ("(Zero | Suc _)", "Zero"),
        };
        let mut arms = vec![
            self.arm(&nat(self.deep), &self.seen("ArmDeep", "Zero")),
            self.arm(&under(self.rest, pattern), &self.seen("ArmMiddle", own)),
        ];
        if self.rest > 0 {
            arms.push(self.arm("_", &self.seen("ArmRest", "Zero")));
        }
        format!("{} {{ {} }}\n", self.signature(name), arms.join("; "))
    }

    /// The same match with one constructor to each pattern, all arms written
    /// out. `at1` is what the first constructor holds, and so on.
    fn flat(&self, name: &str) -> String {
        let body = |known: usize, open: bool| {
            if !open && known == self.deep {
                self.seen("ArmDeep", "Zero")
            } else if known >= self.rest {
                let own = match self.written {
                    Rest::Name | Rest::As => format!("at{}", self.rest),
                    Rest::Anything | Rest::Either => "Zero".into(),
                };
                self.seen("ArmMiddle", &own)
            } else {
                self.seen("ArmRest", "Zero")
            }
        };
        let innermost = body(self.deep + 1, true);
        let split = (0..=self.deep).rev().fold(innermost, |inside, depth| {
            format!(
                "match at{depth} {{ Zero ↦ {}; Suc at{} ↦ {inside} }}",
                body(depth, false),
                depth + 1
            )
        });
        format!(
            "{} {{ {} }}\n",
            self.signature(name),
            self.arm("at0", &split)
        )
    }

    fn call(&self, name: &str, number: usize) -> String {
        let outside = (1..=self.outside)
            .map(|index| format!("Out{index} "))
            .collect::<String>();
        let fields = (1..=self.behind)
            .map(|index| format!(" Field{index}"))
            .collect::<String>();
        format!(
            "{name} {outside}(MkRow{} Field0 {}{fields})",
            self.behind,
            nat(number)
        )
    }
}

/// MEASURED: for patterns one to four constructors deep, with one to three
/// names outside the match and one to three fields behind the column, each arm
/// answers all names in its scope, and the answers equal those of the same
/// match with one constructor to each pattern. All names have one type and
/// different values. CLAIMED: the depth of another arm's pattern moves no name.
/// THE GAP: the column is a `Nat`; the other kinds of column are in
/// `lang_names_in_every_kind_of_pattern`.
fn nested_equals_flat(outside: usize) {
    let shapes = Shape::with(outside);
    let mut source = SEEN.to_string();
    let mut pairs = Vec::new();
    for (index, shape) in shapes.iter().enumerate() {
        source.push_str(&shape.nested(&format!("nested{index}")));
        source.push_str(&shape.flat(&format!("flat{index}")));
        for number in 0..=shape.deep + 1 {
            let (seen, want) = (
                format!("seen{index}_{number}"),
                format!("want{index}_{number}"),
            );
            for (constant, function) in [(&seen, "nested"), (&want, "flat")] {
                let call = shape.call(&format!("{function}{index}"), number);
                writeln!(source, "const {constant} : Seen = {call}").unwrap();
            }
            pairs.push((seen, want, shape.nested("nested"), number));
        }
    }
    let mut env = ElabEnv::new().expect("prelude");
    env.elaborate_file(&source).expect("every match checks");
    for (seen, want, text, number) in pairs {
        assert_eq!(
            normal(&env, &seen),
            normal(&env, &want),
            "{number} in {text}"
        );
    }
}

#[test]
fn a_nested_match_sees_the_names_of_the_flat_one_with_one_outside() {
    nested_equals_flat(1);
}

#[test]
fn a_nested_match_sees_the_names_of_the_flat_one_with_two_outside() {
    nested_equals_flat(2);
}

#[test]
fn a_nested_match_sees_the_names_of_the_flat_one_with_three_outside() {
    nested_equals_flat(3);
}

/// MEASURED: a proof by computation that the arm for the rest answers the name
/// it reads. CLAIMED: the checked function is the one that is written, so the
/// wrong one can't be proved right. THE GAP: one function, one value.
#[test]
fn the_answer_of_the_rest_is_provable() {
    let mut env = ElabEnv::new().expect("prelude");
    env.elaborate_file(
        "fn pick (s0 : String) (s1 : String) (s2 : String) (a : Option Nat) : String = \
           match a { None ↦ \"none\"; Some (Suc Zero) ↦ s0; Some _ ↦ s1 }\n\
         theorem the_rest (s0 : String) (s1 : String) (s2 : String) \
           : Equal String (pick s0 s1 s2 (Some Nat (Suc (Suc Zero)))) s1 = Refl",
    )
    .expect("the arm for the rest answers s1");
}

/// MEASURED: an `as` name for a pair inside another value has the type of that
/// pair when the type depends on a parameter. CLAIMED: the type is read at the
/// depth of the name. THE GAP: one type and one value.
#[test]
fn an_as_name_for_a_nested_pair_has_its_type() {
    let mut env = ElabEnv::new().expect("prelude");
    env.elaborate_file(
        "fn second (c : Type) (b : Type) (d : b) (e : c) (o : Option ((x : b) × b)) : b = \
           match o { None ↦ d; Some ((x, y) as p) ↦ p.2 }\n\
         const seen : Nat = second Bool Nat Zero True \
           (Some ((x : Nat) × Nat) (Zero, Suc Zero))\n\
         const want : Nat = Suc Zero",
    )
    .expect("the name has the type of the pair");
    assert_eq!(normal(&env, "seen"), normal(&env, "want"));
}
