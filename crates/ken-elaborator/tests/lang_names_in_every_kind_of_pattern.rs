//! Each name in an arm stands for what is written, whatever kinds of pattern
//! the arms of the match hold.
//! Spec: `spec/30-surface/34-data-match.md §3.1`.
//! Promise class: durable invariants. Every program enters via
//! `elaborate_file`. An arm answers all the names in its scope at once, so a
//! shifted or hidden name changes the answer or the type.

use ken_elaborator::{ElabEnv, ElabError};
use ken_kernel::{normalize, Context, Term};
use std::collections::BTreeSet;
use std::fmt::Write;

const DECLARATIONS: &str = "
record R { ra : Nat, rb : Int }
data M = MA Nat R | MB Int Nat | MC ((x : Nat) × Option Nat) Nat | MD
data Tag = Out1 | Out2 | Out3 | Arm0 | Arm1 | Arm2 | Arm3 | Arm4 | Arm5 | Arm6 | Arm7
data Item = IT Tag | IN Nat | II Int | IR R | IP ((x : Nat) × Option Nat) | IO (Option Nat)
  | IM M | IOM (Option M)
fn is_zero (n : Nat) : Bool = match n { Zero ↦ True; Suc _ ↦ False }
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

#[derive(Clone, Copy, PartialEq, Debug)]
enum Ty {
    Tag,
    Nat,
    Int,
    Record,
    Pair,
    Option,
    Data,
    OptionData,
    Root,
}

#[derive(Clone, Copy, PartialEq)]
enum Shape {
    Constructor(&'static str),
    Record,
    Pair,
    Literal(i64),
}

impl Ty {
    fn name(self) -> &'static str {
        match self {
            Ty::Tag => "Tag",
            Ty::Nat => "Nat",
            Ty::Int => "Int",
            Ty::Record => "R",
            Ty::Pair => "((x : Nat) × Option Nat)",
            Ty::Option => "Option Nat",
            Ty::Data => "M",
            Ty::OptionData => "Option M",
            Ty::Root => "((x : M) × Nat)",
        }
    }

    /// The constructor of `Item` for a name of this type.
    fn item(self) -> &'static str {
        match self {
            Ty::Tag => "IT",
            Ty::Nat => "IN",
            Ty::Int => "II",
            Ty::Record => "IR",
            Ty::Pair => "IP",
            Ty::Option => "IO",
            Ty::Data => "IM",
            Ty::OptionData => "IOM",
            Ty::Root => unreachable!("the whole matched value has no name in an arm"),
        }
    }

    fn shapes(self) -> Vec<(Shape, Vec<Ty>)> {
        use Shape::{Constructor, Literal};
        match self {
            Ty::Tag => vec![],
            Ty::Nat => vec![
                (Constructor("Zero"), vec![]),
                (Constructor("Suc"), vec![Ty::Nat]),
            ],
            Ty::Int => [5, 6, 7].map(|number| (Literal(number), vec![])).to_vec(),
            Ty::Record => vec![(Shape::Record, vec![Ty::Nat, Ty::Int])],
            Ty::Pair => vec![(Shape::Pair, vec![Ty::Nat, Ty::Option])],
            Ty::Option => vec![
                (Constructor("None"), vec![]),
                (Constructor("Some"), vec![Ty::Nat]),
            ],
            Ty::Data => vec![
                (Constructor("MA"), vec![Ty::Nat, Ty::Record]),
                (Constructor("MB"), vec![Ty::Int, Ty::Nat]),
                (Constructor("MC"), vec![Ty::Pair, Ty::Nat]),
                (Constructor("MD"), vec![]),
            ],
            Ty::OptionData => {
                vec![
                    (Constructor("None"), vec![]),
                    (Constructor("Some"), vec![Ty::Data]),
                ]
            }
            Ty::Root => vec![(Shape::Pair, vec![Ty::Data, Ty::Nat])],
        }
    }

    /// All values, with numbers up to `numbers`.
    fn values(self, numbers: usize) -> Vec<Value> {
        let mut values = Vec::new();
        for (shape, fields) in self.shapes() {
            if shape == Shape::Constructor("Suc") {
                if numbers > 0 {
                    values.extend(Ty::Nat.values(numbers - 1).into_iter().map(|inner| Value {
                        ty: self,
                        shape,
                        fields: vec![inner],
                    }));
                }
                continue;
            }
            let mut rows = vec![Vec::new()];
            for field in fields {
                let choices = field.values(numbers);
                rows = rows
                    .iter()
                    .flat_map(|row| {
                        choices.iter().map(move |choice| {
                            let mut row: Vec<Value> = row.clone();
                            row.push(choice.clone());
                            row
                        })
                    })
                    .collect();
            }
            values.extend(rows.into_iter().map(|fields| Value {
                ty: self,
                shape,
                fields,
            }));
        }
        values
    }
}

#[derive(Clone)]
struct Value {
    ty: Ty,
    shape: Shape,
    fields: Vec<Value>,
}

impl Value {
    fn source(&self) -> String {
        let fields = self.fields.iter().map(Value::source).collect::<Vec<_>>();
        match self.shape {
            Shape::Literal(number) => number.to_string(),
            Shape::Record => format!("{{ ra = {}, rb = {} }}", fields[0], fields[1]),
            Shape::Pair => format!("({}, {})", fields[0], fields[1]),
            Shape::Constructor(name) => {
                let argument = match self.ty {
                    Ty::Option => " Nat",
                    Ty::OptionData => " M",
                    _ => "",
                };
                format!("({name}{argument} {})", fields.join(" "))
            }
        }
    }

    fn is_zero(&self) -> bool {
        self.shape == Shape::Constructor("Zero")
    }
}

#[derive(Clone)]
enum Pattern {
    Any,
    Name(String),
    As(Box<Pattern>, String),
    Either(Box<Pattern>, Box<Pattern>),
    Split(Shape, Vec<Pattern>),
    /// A record's fields by index, in the order of the source.
    Record(Vec<(usize, Pattern)>),
}

type Names = Vec<(String, Value)>;

impl Pattern {
    fn source(&self) -> String {
        match self {
            Pattern::Any => "_".into(),
            Pattern::Name(name) => name.clone(),
            Pattern::As(inner, name) => format!("({} as {name})", inner.source()),
            Pattern::Either(left, right) => format!("({} | {})", left.source(), right.source()),
            Pattern::Record(fields) => {
                let fields = fields
                    .iter()
                    .map(|(index, field)| format!("{} = {}", ["ra", "rb"][*index], field.source()))
                    .collect::<Vec<_>>();
                format!("{{{}}}", fields.join(", "))
            }
            Pattern::Split(shape, fields) => {
                let fields = fields.iter().map(Pattern::source).collect::<Vec<_>>();
                match shape {
                    Shape::Literal(number) => number.to_string(),
                    Shape::Pair => format!("({})", fields.join(", ")),
                    Shape::Constructor(name) if fields.is_empty() => name.to_string(),
                    Shape::Constructor(name) => format!("({name} {})", fields.join(" ")),
                    Shape::Record => unreachable!("a record pattern names its fields"),
                }
            }
        }
    }

    /// The names of the first alternative that matches `value`.
    fn matches(&self, value: &Value) -> Option<Names> {
        let all = |parts: Vec<(&Pattern, &Value)>| {
            let mut names = Vec::new();
            for (pattern, value) in parts {
                names.extend(pattern.matches(value)?);
            }
            Some(names)
        };
        match self {
            Pattern::Any => Some(Vec::new()),
            Pattern::Name(name) => Some(vec![(name.clone(), value.clone())]),
            Pattern::As(inner, name) => {
                let mut names = vec![(name.clone(), value.clone())];
                names.extend(inner.matches(value)?);
                Some(names)
            }
            Pattern::Either(left, right) => left.matches(value).or_else(|| right.matches(value)),
            Pattern::Record(fields) => all(fields
                .iter()
                .map(|(index, field)| (field, &value.fields[*index]))
                .collect()),
            Pattern::Split(shape, fields) => (*shape == value.shape)
                .then(|| all(fields.iter().zip(&value.fields).collect()))
                .flatten(),
        }
    }
}

enum Body {
    /// The arm's tag and every name in scope.
    Names(&'static str, Vec<(String, Ty)>),
    Match(String, Vec<Arm>),
}

struct Arm {
    pattern: Pattern,
    guard: Option<String>,
    body: Body,
}

const TAGS: [&str; 8] = [
    "Arm0", "Arm1", "Arm2", "Arm3", "Arm4", "Arm5", "Arm6", "Arm7",
];

fn items(tag: &str, items: impl DoubleEndedIterator<Item = (Ty, String)>) -> String {
    let rest = items
        .rev()
        .fold("(Nil Item)".to_string(), |rest, (ty, text)| {
            format!("(Cons Item ({} {text}) {rest})", ty.item())
        });
    format!("Cons Item (IT {tag}) {rest}")
}

fn find<'a>(names: &'a Names, name: &str) -> &'a Value {
    &names
        .iter()
        .rev()
        .find(|(known, _)| known == name)
        .expect("a name in scope")
        .1
}

fn arms_source(scrutinee: &str, arms: &[Arm]) -> String {
    let arms = arms
        .iter()
        .map(|arm| {
            let guard = arm
                .guard
                .as_ref()
                .map(|name| format!(" if is_zero {name}"))
                .unwrap_or_default();
            let body = match &arm.body {
                Body::Names(tag, names) => {
                    items(tag, names.iter().map(|(name, ty)| (*ty, name.clone())))
                }
                Body::Match(name, arms) => format!("({})", arms_source(name, arms)),
            };
            format!("{}{guard} ↦ {body}", arm.pattern.source())
        })
        .collect::<Vec<_>>();
    format!("match {scrutinee} {{ {} }}", arms.join("; "))
}

/// An arm by its place in the match, then in the match inside that arm.
type Place = Vec<usize>;

/// The arm that the spec selects, the first that matches and whose guard holds, with
/// the names in its scope. `None` if none does.
fn select(arms: &[Arm], value: &Value, outer: &Names) -> Option<(usize, Names)> {
    arms.iter().enumerate().find_map(|(index, arm)| {
        let own = arm.pattern.matches(value)?;
        let names = outer.iter().cloned().chain(own).collect::<Names>();
        let holds = |name: &String| find(&names, name).is_zero();
        arm.guard
            .as_ref()
            .is_none_or(holds)
            .then_some((index, names))
    })
}

/// What the arms answer, and the place of the arm that gives the answer.
fn answer(arms: &[Arm], value: &Value, outer: &Names, outside: &[&str]) -> (Place, String) {
    let (index, names) = select(arms, value, outer).expect("the last arms cover every value");
    match &arms[index].body {
        Body::Names(tag, listed) => {
            let listed = listed.iter().map(|(name, ty)| match ty {
                Ty::Tag => (*ty, tag_value(name, outside)),
                _ => (*ty, find(&names, name).source()),
            });
            (vec![index], items(tag, listed))
        }
        Body::Match(name, inner) => {
            let (place, text) = answer(inner, find(&names, name), &names, outside);
            ([vec![index], place].concat(), text)
        }
    }
}

/// The places of all arms that answer: a match inside an arm stands for its own arms.
fn places(arms: &[Arm]) -> BTreeSet<Place> {
    arms.iter()
        .enumerate()
        .flat_map(|(index, arm)| match &arm.body {
            Body::Names(..) => vec![vec![index]],
            Body::Match(_, inner) => places(inner)
                .into_iter()
                .map(|place| [vec![index], place].concat())
                .collect(),
        })
        .collect()
}

/// `local` is bound by a `let` to the last name outside the match.
fn tag_value(name: &str, outside: &[&str]) -> String {
    match name {
        "local" => outside[outside.len() - 1].into(),
        _ => name.replace("out", "Out"),
    }
}

struct Generator {
    state: u64,
    names: usize,
}

impl Generator {
    /// A number below `limit`, from a fixed linear congruence.
    fn below(&mut self, limit: usize) -> usize {
        self.state = self
            .state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.state >> 33) as usize) % limit
    }

    fn name(&mut self) -> String {
        self.names += 1;
        format!("v{}", self.names)
    }

    fn pattern(&mut self, ty: Ty, depth: usize, top: bool, alternative: bool) -> Pattern {
        if !top {
            match self.below(20) {
                _ if depth == 0 => return self.leaf(alternative),
                0..=3 => return self.leaf(alternative),
                4 | 5 if !alternative => {
                    let inner = self.pattern(ty, depth - 1, false, false);
                    return Pattern::As(Box::new(inner), self.name());
                }
                6..=9 if !alternative => {
                    let mut left = self.pattern(ty, depth - 1, false, true);
                    let mut right = self.pattern(ty, depth - 1, false, true);
                    if self.below(2) == 0 {
                        let name = self.name();
                        left = Pattern::As(Box::new(left), name.clone());
                        right = match right {
                            Pattern::Any => Pattern::Name(name),
                            right => Pattern::As(Box::new(right), name),
                        };
                    }
                    return Pattern::Either(Box::new(left), Box::new(right));
                }
                _ => {}
            }
        }
        if ty == Ty::Record {
            let orders: [&[usize]; 4] = [&[0], &[1], &[0, 1], &[1, 0]];
            let types = [Ty::Nat, Ty::Int];
            return Pattern::Record(
                orders[self.below(4)]
                    .iter()
                    .map(|&index| {
                        (
                            index,
                            self.pattern(types[index], depth.max(1) - 1, false, alternative),
                        )
                    })
                    .collect(),
            );
        }
        let mut shapes = ty.shapes();
        if ty == Ty::Int {
            // 7 stands for every other number, which only the last arm covers.
            shapes.pop();
        }
        let (shape, fields) = shapes.swap_remove(self.below(shapes.len()));
        let fields = fields
            .into_iter()
            .map(|field| self.pattern(field, depth.max(1) - 1, false, alternative))
            .collect();
        Pattern::Split(shape, fields)
    }

    fn leaf(&mut self, alternative: bool) -> Pattern {
        if alternative || self.below(5) < 2 {
            Pattern::Any
        } else {
            Pattern::Name(self.name())
        }
    }

    /// Up to `count` arms and then the arms that cover the rest, for a match on `value`
    /// with `names` in scope in each of `cases`. An arm that no case selects is left out if
    /// the match stays complete without it. The caller checks that the other arms are
    /// selected: a guard may take all cases of an arm that the match needs.
    fn arms(
        &mut self,
        ty: Ty,
        scope: &[(String, Ty)],
        cases: &[(Names, Value)],
        count: usize,
        nested: bool,
    ) -> Vec<Arm> {
        let mut candidates = (0..count)
            .map(|_| (self.pattern(ty, 4, true, false), true))
            .collect::<Vec<_>>();
        candidates.extend(ty.shapes().into_iter().filter(|_| ty != Ty::Int).map(
            |(shape, fields)| {
                (
                    Pattern::Split(shape, vec![Pattern::Any; fields.len()]),
                    false,
                )
            },
        ));
        let mut left = ty.values(4);
        let mut cases = cases.to_vec();
        let mut arms: Vec<Arm> = Vec::new();
        for (pattern, may_guard) in candidates {
            let Some(own) = left.iter().find_map(|value| pattern.matches(value)) else {
                continue;
            };
            let mut scope = scope.to_vec();
            scope.extend(own.iter().map(|(name, value)| (name.clone(), value.ty)));
            let of_type = |wanted: Ty| {
                scope
                    .iter()
                    .filter(|(_, ty)| *ty == wanted)
                    .map(|(name, _)| name.clone())
                    .collect::<Vec<_>>()
            };
            // The names of each case that the pattern matches.
            let matched = cases
                .iter()
                .filter_map(|(outer, value)| {
                    let own = pattern.matches(value)?;
                    Some(outer.iter().cloned().chain(own).collect::<Names>())
                })
                .collect::<Vec<_>>();
            // A guard holds in one case and fails in another.
            let guard = (may_guard && self.below(4) == 0)
                .then(|| {
                    let numbers = of_type(Ty::Nat);
                    numbers[self.below(numbers.len())].clone()
                })
                .filter(|name| {
                    let holds = |names: &Names| find(names, name).is_zero();
                    matched.iter().any(holds) && !matched.iter().all(holds)
                });
            let reached = matched
                .into_iter()
                .filter(|names| {
                    guard
                        .as_ref()
                        .is_none_or(|name| find(names, name).is_zero())
                })
                .collect::<Vec<_>>();
            let inner = [Ty::Nat, Ty::Option, Ty::Data]
                .into_iter()
                .flat_map(|ty| of_type(ty).into_iter().map(move |name| (name, ty)))
                .collect::<Vec<_>>();
            // A match inside the arm stays only if the cases that come here select each of its arms.
            let inside = (nested && self.below(10) < 4)
                .then(|| {
                    (0..8).find_map(|_| {
                        let (name, ty) = inner[self.below(inner.len())].clone();
                        let cases = reached
                            .iter()
                            .map(|names| (names.clone(), find(names, &name).clone()))
                            .collect::<Vec<_>>();
                        let arms = self.arms(ty, &scope, &cases, 2, false);
                        (arms.len() > 1 && unselected(&arms, &cases).is_empty())
                            .then_some(Body::Match(name, arms))
                    })
                })
                .flatten();
            let body =
                inside.unwrap_or_else(|| Body::Names(TAGS[arms.len().min(TAGS.len() - 1)], scope));
            if guard.is_none() {
                left.retain(|value| pattern.matches(value).is_none());
            }
            arms.push(Arm {
                pattern,
                guard,
                body,
            });
            let last = &arms[arms.len() - 1..];
            cases.retain(|(names, value)| select(last, value, names).is_none());
        }
        arms
    }
}

/// The arms that none of `cases` selects.
fn unselected(arms: &[Arm], cases: &[(Names, Value)]) -> BTreeSet<Place> {
    let mut places = places(arms);
    for (names, value) in cases {
        if places.is_empty() {
            break;
        }
        places.remove(&answer(arms, value, names, &["Out1"]).0);
    }
    places
}

/// MEASURED: generated matches over data, pairs, records with their fields in
/// either order and literals, with `_`, names, `as` names, or-patterns, guards
/// and matches inside arms, answer all names of the arm that the spec selects.
/// The values select every arm of every match, also inside an arm and after its
/// guard, and that is asserted. CLAIMED: no pattern of one arm moves, hides or
/// retypes a name of another arm. THE GAP: a fixed set of generated matches, four
/// constructors deep at most; the oracle is this file's own reading of the rule.
#[test]
fn generated_matches_answer_the_names_that_are_written() {
    let mut source = DECLARATIONS.to_string();
    let mut wanted = Vec::new();
    let (mut guards, mut inside) = (0, 0);
    for function in 0..48_usize {
        let mut generator = Generator {
            state: 7919 * (function as u64 + 1),
            names: 0,
        };
        let ty = [Ty::Data, Ty::OptionData, Ty::Root, Ty::Nat][function % 4];
        let outside = &["Out1", "Out2", "Out3"][..1 + function % 3];
        let mut scope = vec![("number".to_string(), Ty::Nat)];
        scope.extend((1..=outside.len()).map(|index| (format!("out{index}"), Ty::Tag)));
        scope.push(("local".into(), Ty::Tag));
        let count = 2 + generator.below(3);
        let cases = Ty::Nat
            .values(1)
            .into_iter()
            .flat_map(|number| {
                let names = vec![("number".to_string(), number)];
                ty.values(4)
                    .into_iter()
                    .map(move |value| (names.clone(), value))
            })
            .collect::<Vec<_>>();
        // A match with an arm that no case selects is thrown away.
        let arms = (0..50)
            .map(|_| generator.arms(ty, &scope, &cases, count, true))
            .find(|arms| unselected(arms, &cases).is_empty())
            .expect("a match whose every arm is selected");
        guards += arms.iter().filter(|arm| arm.guard.is_some()).count();
        inside += arms
            .iter()
            .filter(|arm| matches!(arm.body, Body::Match(..)))
            .count();
        let text = arms_source("value", &arms);
        let parameters = (1..=outside.len())
            .map(|index| format!("(out{index} : Tag) "))
            .collect::<String>();
        writeln!(
            source,
            "fn f{function} (number : Nat) {parameters}(value : {}) : List Item = \
             let local : Tag = out{} in {text}",
            ty.name(),
            outside.len()
        )
        .unwrap();
        // Some cases, and the first one that selects each arm.
        let mut chosen = (0..3)
            .map(|_| cases[generator.below(cases.len())].clone())
            .collect::<Vec<_>>();
        for place in places(&arms) {
            let selects =
                |(names, value): &&(Names, Value)| answer(&arms, value, names, outside).0 == place;
            chosen.extend(cases.iter().find(selects).cloned());
        }
        let mut selected = BTreeSet::new();
        for (index, (names, value)) in chosen.iter().enumerate() {
            let (place, want) = answer(&arms, value, names, outside);
            selected.insert(place);
            let call = format!(
                "f{function} {} {} {}",
                find(names, "number").source(),
                outside.join(" "),
                value.source()
            );
            writeln!(source, "const seen{function}_{index} : List Item = {call}").unwrap();
            writeln!(source, "const want{function}_{index} : List Item = {want}").unwrap();
            wanted.push((function, index, call, text.clone()));
        }
        assert_eq!(
            selected,
            places(&arms),
            "the calls of f{function} select every arm of {text}"
        );
    }
    assert!(
        guards > 0 && inside > 0,
        "{guards} guards and {inside} matches inside an arm"
    );
    let mut env = ElabEnv::new().expect("prelude");
    env.elaborate_file(&source)
        .unwrap_or_else(|error| panic!("every match checks: {error:?}\n{source}"));
    for (function, index, call, text) in wanted {
        assert_eq!(
            normal(&env, &format!("seen{function}_{index}")),
            normal(&env, &format!("want{function}_{index}")),
            "{call} in {text}"
        );
    }
}

/// MEASURED: matches whose arms hold or-patterns answer the written name where
/// one alternative leaves slots of another unused, where the or-pattern is
/// reached in buckets of different depth, and where its first alternative is
/// the deeper one; and a record pattern with its fields in the other order.
/// CLAIMED: what a name stands for, its type and what is hidden belong to the
/// alternative. THE GAP: the shapes that were wrong once, not all shapes.
#[test]
fn alternatives_of_one_arm_keep_their_own_names() {
    // Type, arms, and the values with the name or number that is right.
    let rows: &[(&str, &str, &[(&str, &str)])] = &[
        (
            "((x : M) × Nat)",
            "((MA _ _ | MD), x) ↦ x; (_, _) ↦ s0",
            &[
                ("(MA Zero { ra = Zero, rb = 5 }, n2)", "n2"),
                ("(MD, n3)", "n3"),
            ],
        ),
        (
            "((x : M) × Nat)",
            "((MA _ _ | MD), x) ↦ s1; (_, _) ↦ s0",
            &[
                ("(MA Zero { ra = Zero, rb = 5 }, n2)", "n1"),
                ("(MD, n3)", "n1"),
            ],
        ),
        (
            "M",
            "MB (5 | 6) x ↦ s1; MB _ x ↦ x; MA _ _ ↦ s0; MC _ _ ↦ s0; MD ↦ s0",
            &[("MB 5 n3", "n1"), ("MB 6 n3", "n1"), ("MB 7 n3", "n3")],
        ),
        (
            "M",
            "MA (_ | _) _ ↦ s1; MB _ _ ↦ s0; MC _ _ ↦ s0; MD ↦ s0",
            &[("MA n3 { ra = Zero, rb = 5 }", "n1")],
        ),
        (
            "M",
            "MA ((_ as v) | (_ as v)) r ↦ s1; MB _ _ ↦ s0; MC _ _ ↦ s0; MD ↦ s0",
            &[("MA n3 { ra = Zero, rb = 5 }", "n1")],
        ),
        (
            "M",
            "MA x {rb = z, ra = _} ↦ x; MB _ _ ↦ s0; MC _ _ ↦ s0; MD ↦ s0",
            &[("MA n3 { ra = n2, rb = 5 }", "n3")],
        ),
        (
            "((x : M) × Nat)",
            "(MD, Zero) ↦ s0; (_, (Suc v | (Zero as v))) ↦ v",
            &[
                ("(MD, n3)", "n2"),
                ("(MB 5 Zero, n3)", "n2"),
                ("(MB 5 n2, Zero)", "Zero"),
            ],
        ),
        (
            "((x : Option Nat) × Nat)",
            "(None, Zero) ↦ s0; (_, (Suc v | (Zero as v))) ↦ v",
            &[("(None Nat, n3)", "n2"), ("(Some Nat n2, Zero)", "Zero")],
        ),
        (
            "M",
            "(MA (Suc (Suc _)) {ra = v} | MB _ v) ↦ v; MA _ _ ↦ s0; MC _ _ ↦ s1; MD ↦ s1",
            &[
                ("MA n2 { ra = n3, rb = 5 }", "n3"),
                ("MB 5 n2", "n2"),
                ("MA Zero { ra = n3, rb = 5 }", "Zero"),
                ("MD", "n1"),
            ],
        ),
    ];
    let mut source = format!(
        "{DECLARATIONS}
const n1 : Nat = Suc Zero
const n2 : Nat = Suc n1
const n3 : Nat = Suc n2
"
    );
    for (row, (ty, arms, values)) in rows.iter().enumerate() {
        writeln!(
            source,
            "fn g{row} (s0 : Nat) (s1 : Nat) (s2 : Nat) (value : {ty}) : Nat = \
             match value {{ {arms} }}"
        )
        .unwrap();
        for (index, (value, want)) in values.iter().enumerate() {
            writeln!(
                source,
                "const seen{row}_{index} : Nat = g{row} Zero n1 (Suc n3) ({value})"
            )
            .unwrap();
            writeln!(source, "const want{row}_{index} : Nat = {want}").unwrap();
        }
    }
    let mut env = ElabEnv::new().expect("prelude");
    env.elaborate_file(&source).expect("every match checks");
    for (row, (_, arms, values)) in rows.iter().enumerate() {
        for (index, (value, _)) in values.iter().enumerate() {
            assert_eq!(
                normal(&env, &format!("seen{row}_{index}")),
                normal(&env, &format!("want{row}_{index}")),
                "{value} in {arms}"
            );
        }
    }
}

/// MEASURED: an or-pattern whose alternatives give one name different types is
/// refused, also when the difference sits between an alternative and an
/// or-pattern inside another one, and when an earlier column splits first.
/// CLAIMED: reaching an or-pattern again compares all its alternatives. THE
/// GAP: three shapes.
#[test]
fn alternatives_with_different_types_stay_refused() {
    for (ty, arms) in [
        (
            "M",
            "(MA (Suc v | (Zero as v)) _ | MB v _) ↦ s0; MC _ _ ↦ s0; MD ↦ s0",
        ),
        ("M", "((MA v _ | MC _ v) | MB v _) ↦ s0; MD ↦ s0"),
        (
            "((x : M) × M)",
            "(MD, _) ↦ s0; (_, ((MA v _ | MC _ v) | MB v _)) ↦ s0; (_, MD) ↦ s0",
        ),
    ] {
        let mut env = ElabEnv::new().expect("prelude");
        let error = env
            .elaborate_file(&format!(
                "{DECLARATIONS}fn g (s0 : Nat) (value : {ty}) : Nat = match value {{ {arms} }}"
            ))
            .expect_err("one name, two types");
        assert!(
            matches!(error, ElabError::TypeMismatch { .. }),
            "{arms}: {error:?}"
        );
    }
}
