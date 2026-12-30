//! The walk over projections (`spec/40-runtime/49-library-artifact-contract.md` section 6,
//! step 4) on terms written by hand, since no source passes on a part of an unknown pair.

use super::*;

/// Of `f : _`, an instance `I` of three fields and an instance `J`.
const F: GlobalId = GlobalId(1);
const I: GlobalId = GlobalId(2);
const J: GlobalId = GlobalId(3);

fn constant(id: GlobalId) -> Term {
    Term::const_(id, Vec::new())
}

fn uses(term: &Term) -> Uses {
    let mut uses = Uses::default();
    uses.of(term, &BTreeSet::from([I, J]));
    uses
}

fn fields(uses: &Uses) -> Vec<Part> {
    uses.fields_of_passed(|_| 3)
}

/// Promise class: durable invariant. A field that is read from the instance itself counts
/// alone, through an ascription and through the arguments of an instance.
#[test]
fn a_field_of_a_known_instance_counts_alone() {
    let second = Term::proj1(Term::proj2(constant(I)));
    let read = uses(&second);
    assert_eq!(read.parts, BTreeSet::from([Part::Field(I, 1)]));
    assert!(read.passed.is_empty() && read.places.is_empty() && !read.has_rest);

    let written = Term::Ascript(Box::new(constant(I)), Box::new(constant(F)));
    let given = Term::app(written, constant(J));
    let read = uses(&Term::proj1(given));
    assert_eq!(read.parts, BTreeSet::from([Part::Field(I, 0)]));
    assert_eq!(read.passed, BTreeSet::from([(J, 0)]));
}

/// Promise class: durable invariant. Of an instance that is passed on, the places count
/// that are read of anything else, moved by the fields that it was passed on without.
#[test]
fn a_passed_instance_counts_by_the_places_that_are_read() {
    let place = |term| Term::proj1(Term::proj2(term));
    let whole = uses(&Term::app(
        Term::lam(constant(F), place(Term::var(0))),
        constant(I),
    ));
    assert_eq!(whole.passed, BTreeSet::from([(I, 0)]));
    assert_eq!(fields(&whole), [Part::Field(I, 1)]);

    let rest = Term::proj2(constant(I));
    let rest = uses(&Term::app(
        Term::lam(constant(F), place(Term::var(0))),
        rest,
    ));
    assert_eq!(rest.passed, BTreeSet::from([(I, 1)]));
    assert_eq!(fields(&rest), [Part::Field(I, 2)]);
}

/// Promise class: durable invariant. If the rest of an unknown pair is passed on, the
/// places say nothing, and all fields of a passed instance count.
#[test]
fn the_rest_of_an_unknown_pair_makes_every_field_count() {
    let first = Term::proj1(Term::var(0));
    let given_rest = Term::app(constant(F), Term::proj2(Term::var(0)));
    let mut read = uses(&constant(I));
    read.add(&uses(&first));
    assert_eq!(fields(&read), [Part::Field(I, 0)]);
    read.add(&uses(&given_rest));
    assert!(read.has_rest);
    let all = [0, 1, 2].map(|field| Part::Field(I, field));
    assert_eq!(fields(&read), all);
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
    use crate::compiler_driver::InstanceHead;

    fn number(value: u64) -> Vec<u8> {
        value.to_be_bytes().to_vec()
    }
    fn text(value: &str) -> Vec<u8> {
        [number(value.len() as u64), value.as_bytes().to_vec()].concat()
    }
    let fields = [("go", Some(DefKeyword::Proc)), ("size", None)];
    let class = DeclaredFact::Class(DeclaredClass {
        fields: fields.map(|(name, mark)| (name.to_string(), mark)).to_vec(),
    });
    let octets = [number(2), text("go"), number(3), text("size"), number(0)].concat();
    assert_eq!((class.kind(), class.content()), ("class", octets.clone()));
    assert_eq!(DeclaredFact::of_kind("class", &octets), Ok(class));

    let console = Labels::from(["Console".to_string()]);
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
