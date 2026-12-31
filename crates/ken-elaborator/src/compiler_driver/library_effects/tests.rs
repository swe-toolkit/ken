//! The walk over projections (`spec/40-runtime/49-library-artifact-contract.md` section 6,
//! step 4) on terms written by hand, since no source passes on a part of an unknown pair.

use super::*;

/// A class of three fields with two instances, and the types that the terms need.
struct Fixture {
    env: ElabEnv,
    /// The instances.
    i: GlobalId,
    j: GlobalId,
    /// The type of `i`, that of `i` without its first field, and that of a field.
    whole: Term,
    rest: Term,
    int: Term,
}

fn constant(id: GlobalId) -> Term {
    Term::const_(id, Vec::new())
}

/// The second field of `value`.
fn second(value: Term) -> Term {
    Term::proj1(Term::proj2(value))
}

impl Fixture {
    fn new() -> Self {
        let source = "class Three a { one : Int ; two : Int ; three : Int }
instance Three Bool { one = 1 ; two = 2 ; three = 3 }
instance Three Int { one = 1 ; two = 2 ; three = 3 }";
        let mut env = ElabEnv::new().unwrap();
        env.elaborate_file_v1(source).unwrap();
        let [i, j] = ["Bool", "Int"].map(|ty| env.globals[&format!("Three_instance_{ty}")]);
        let (_, whole) = env.env.const_type(i).unwrap();
        let Term::Sigma(int, rest) = whnf(&env.env, &Context::new(), &whole) else {
            unreachable!()
        };
        let rest = ken_kernel::subst::subst0(&rest, &Term::proj1(constant(i)));
        Self {
            env,
            i,
            j,
            whole,
            rest,
            int: *int,
        }
    }

    fn uses(&self, term: &Term) -> Uses {
        let mut uses = Uses::default();
        let mut here = Here {
            env: &self.env.env,
            end: self.env.class_env.record_nil_id,
            instances: &BTreeSet::from([self.i, self.j]),
            context: Context::new(),
        };
        uses.of(term, &mut here);
        assert!(here.context.is_empty(), "each binder is left again");
        uses
    }

    /// The fields that count of `i`, passed on whole beside what `term` reads.
    fn counted(&self, term: &Term) -> Vec<usize> {
        let mut uses = self.uses(&constant(self.i));
        uses.add(&self.uses(term));
        self.fields(&uses)
    }

    fn fields(&self, uses: &Uses) -> Vec<usize> {
        let fields = uses.fields_of_passed(|_| 3).into_iter();
        fields
            .map(|part| match part {
                Part::Field(id, field) if id == self.i => field,
                other => panic!("{other:?}"),
            })
            .collect()
    }

    /// `λ (p : (_ : Int) × .. × end). body`, with `values` values in front of `end`.
    fn behind(&self, values: usize, end: &Term, body: Term) -> Term {
        let int = || self.int.clone();
        let ty = (0..values).fold(end.clone(), |ty, _| {
            Term::sigma(int(), ken_kernel::subst::weaken(&ty, 1))
        });
        Term::lam(ty, body)
    }
}

/// Promise class: durable invariant. A field that is read from the instance itself counts
/// alone, through an ascription and through the arguments of an instance.
#[test]
fn a_field_of_a_known_instance_counts_alone() {
    let fixture = Fixture::new();
    let (i, j) = (fixture.i, fixture.j);
    let read = fixture.uses(&second(constant(i)));
    assert_eq!(read.parts, BTreeSet::from([Part::Field(i, 1)]));
    assert!(read.passed.is_empty() && read.reads.is_empty() && !read.has_rest);

    let written = Term::Ascript(Box::new(constant(i)), Box::new(fixture.whole.clone()));
    let given = Term::app(written, constant(j));
    let read = fixture.uses(&Term::proj1(given));
    assert_eq!(read.parts, BTreeSet::from([Part::Field(i, 0)]));
    assert_eq!(read.passed, BTreeSet::from([(j, 0)]));
}

/// Promise class: durable invariant. Of an instance that is passed on, the places count
/// that are read of anything else, moved by the fields that it was passed on without.
#[test]
fn a_passed_instance_counts_by_the_places_that_are_read() {
    let fixture = Fixture::new();
    let i = fixture.i;
    let given = |ty: &Term, value: Term| {
        fixture.uses(&Term::app(
            Term::lam(ty.clone(), second(Term::var(0))),
            value,
        ))
    };
    let whole = given(&fixture.whole, constant(i));
    assert_eq!(whole.passed, BTreeSet::from([(i, 0)]));
    assert_eq!(fixture.fields(&whole), [1]);

    let rest = given(&fixture.rest, Term::proj2(constant(i)));
    assert_eq!(rest.passed, BTreeSet::from([(i, 1)]));
    assert_eq!(fixture.fields(&rest), [2]);
}

/// Promise class: durable invariant. An instance can stand behind other values in one chain
/// of pairs. The length of the chain says how many there are, so the read of a later place
/// is that of an earlier field. A chain that is shorter than the instance does not hold it.
#[test]
fn a_passed_instance_counts_behind_other_values() {
    let fixture = Fixture::new();
    let whole = &fixture.whole;
    let place = |place: usize| {
        let rest = (0..place).fold(Term::var(0), |value, _| Term::proj2(value));
        Term::proj1(rest)
    };
    for (values, read, counted) in [
        (1, 1, vec![0]),
        (1, 2, vec![1]),
        (1, 0, vec![]),
        (2, 2, vec![0]),
        (3, 5, vec![2]),
    ] {
        let term = fixture.behind(values, whole, place(read));
        assert_eq!(fixture.counted(&term), counted, "{values}, {read}");
    }
    let short = Term::lam(fixture.rest.clone(), place(1));
    assert_eq!(fixture.counted(&short), [0; 0]);

    // The same if the source writes a type between two projections.
    let ty = ken_kernel::subst::weaken(whole, 1);
    let written = Term::Ascript(Box::new(Term::proj2(Term::var(0))), Box::new(ty));
    let term = fixture.behind(1, whole, second(written));
    assert_eq!(fixture.counted(&term), [1]);
    assert!(!fixture.uses(&term).has_rest);

    // And if the value has a name, or stands under another binder.
    let named = Term::Let {
        ty: Box::new(ken_kernel::subst::weaken(whole, 1)),
        val: Box::new(Term::proj2(Term::var(0))),
        body: Box::new(Term::lam(fixture.int.clone(), second(Term::var(1)))),
    };
    let named = fixture.uses(&fixture.behind(1, whole, named));
    let length = Some(3);
    assert_eq!(named.reads, BTreeSet::from([Read { place: 1, length }]));
}

/// Promise class: durable invariant. If the type of a chain does not end as that of a record,
/// any number of the values before the place can stand in front of the instance.
#[test]
fn a_read_of_a_chain_without_a_known_end_counts_every_field_up_to_it() {
    let fixture = Fixture::new();
    let ty = fixture.behind(2, &Term::var(0), second(Term::var(0)));
    let term = Term::lam(Term::Type(ken_kernel::Level::Zero), ty);
    let reads = fixture.uses(&term).reads;
    let read = Read {
        place: 1,
        length: None,
    };
    assert_eq!(reads, BTreeSet::from([read]));
    assert_eq!(fixture.counted(&term), [0, 1]);
}

/// Promise class: durable invariant. If the rest of an unknown pair is passed on, the
/// places say nothing, and all fields of a passed instance count.
#[test]
fn the_rest_of_an_unknown_pair_makes_every_field_count() {
    let fixture = Fixture::new();
    let of_an_unknown = |body| fixture.uses(&Term::lam(fixture.whole.clone(), body));
    let given_rest = Term::app(constant(fixture.i), Term::proj2(Term::var(0)));
    let mut read = fixture.uses(&constant(fixture.i));
    read.add(&of_an_unknown(Term::proj1(Term::var(0))));
    assert_eq!(fixture.fields(&read), [0]);
    read.add(&of_an_unknown(given_rest));
    assert!(read.has_rest);
    assert_eq!(fixture.fields(&read), [0, 1, 2]);
}

/// Promise class: durable invariant. A body whose pairs do not go on to the end of the record
/// counts as a whole: which field stands behind a name in it is not known, so an effect
/// there must not be missed. The same instance written out counts by its fields.
#[test]
fn a_body_that_is_no_whole_chain_counts_as_a_whole() {
    let source = "class Acts a { size : Int ; go : Int → Int → Int }
instance Acts Bool { size = 7 ; go = add_int }";
    let mut env = ElabEnv::new().unwrap();
    env.elaborate_file_v1(source).unwrap();
    let whole = env.globals["Acts_instance_Bool"];
    let console = EffectRow::from_effects(["Console".to_string()]);
    let adds = env.globals["add_int"];
    env.effect_rows_by_id
        .insert(adds, RowType::concrete(console));

    let Some(Decl::Transparent { ty, body, .. }) = env.env.lookup(whole).cloned() else {
        unreachable!()
    };
    let Term::Pair(first, rest) = body else {
        unreachable!()
    };
    let Term::Sigma(_, rest_type) = whnf(&env.env, &Context::new(), &ty) else {
        unreachable!()
    };
    let rest_type = ken_kernel::subst::subst0(&rest_type, &first);
    let mut declare = |name: &str, ty: Term, body: Term| {
        let id = ken_kernel::declare_def(&mut env.env, Vec::new(), ty, body).unwrap();
        env.globals.insert(name.to_string(), id);
        id
    };
    let rest = declare("rest", rest_type, *rest);
    let split = Term::Pair(first, Box::new(constant(rest)));
    let split = declare("split", ty, split);

    let names = DeclaredNames::of(&env).unwrap();
    let mut bodies = Bodies::new(&env, &names, BTreeSet::from([whole, split]));
    let reached =
        |bodies: &mut Bodies<'_>, id| [0, 1].map(|field| bodies.reached_by_field(id, field));
    let acts = Labels::from(["Console".to_string()]);
    assert_eq!(reached(&mut bodies, whole), [Labels::new(), acts.clone()]);
    assert_eq!(reached(&mut bodies, split), [acts.clone(), acts]);
}

/// Promise class: normative compatibility vector. The octets of section 2.2, written from
/// its text, and back.
#[test]
fn a_class_and_an_instance_have_the_octets_of_the_chapter() {
    use crate::ast::DefKeyword;
    use crate::compiler_driver::{DeclaredField, InstanceHead};

    fn number(value: u64) -> Vec<u8> {
        value.to_be_bytes().to_vec()
    }
    fn text(value: &str) -> Vec<u8> {
        [number(value.len() as u64), value.as_bytes().to_vec()].concat()
    }
    let console = Labels::from(["Console".to_string()]);
    let field = |name: &str, mark, releases| DeclaredField {
        name: name.to_string(),
        mark,
        releases,
    };
    let class = DeclaredFact::Class(DeclaredClass {
        fields: vec![
            field("go", Some(DefKeyword::Proc), Some(console.clone())),
            field("size", None, Some(Labels::new())),
            field("walk", Some(DefKeyword::Proc), None),
        ],
    });
    let go = [text("go"), number(3), number(0), number(1), text("Console")].concat();
    let size = [text("size"), number(0), number(0), number(0)].concat();
    let walk = [text("walk"), number(3), number(1)].concat();
    let octets = [number(3), go, size, walk].concat();
    assert_eq!((class.kind(), class.content()), ("class", octets.clone()));
    assert_eq!(DeclaredFact::of_kind("class", &octets), Ok(class));

    let instance = |parameters, head| {
        DeclaredFact::Instance(DeclaredInstance {
            parameters,
            head,
            rows: vec![console.clone(), Labels::new()],
        })
    };
    let rows = [number(2), number(1), text("Console"), number(0)].concat();
    for (fact, start) in [
        (
            instance(0, InstanceHead::Stated),
            [number(0), number(0)].concat(),
        ),
        (
            instance(1, InstanceHead::Parameter("a".to_string())),
            [number(1), number(1), text("a")].concat(),
        ),
        (
            instance(0, InstanceHead::Unstated),
            [number(0), number(2)].concat(),
        ),
    ] {
        let octets = [start, rows.clone()].concat();
        assert_eq!((fact.kind(), fact.content()), ("instance", octets.clone()));
        assert_eq!(DeclaredFact::of_kind("instance", &octets), Ok(fact));
        assert!(DeclaredFact::of_kind("instance", &[octets, vec![0]].concat()).is_err());
    }
}
