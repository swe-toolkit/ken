//! LANG-EFFECT-ROW-A-CLASS-HIDES-ITS-EFFECT: what a class value releases where a function
//! reads it.
//!
//! **Source.** `spec/30-surface/33-declarations.md` section 5.2 and
//! `spec/30-surface/36-effects.md` sections 1.1 and 1.6; the case
//! `data-held-class-row-survives-name-and-position-reads` of
//! `conformance/surface/classes/seed-class-field-purity.md`.
//!
//! **Promise classes.** Durable invariants, except for the one row that says it is a
//! transition sentinel.
//!
//! **MEASURED:** whether a `fn`, a `proc` with `visits [Console]` and a `proc` with
//! `visits [FS]` elaborate, for one body, and that a refusal names the effect. **CLAIMED:**
//! a read of a class value releases the row that the field's type writes, wherever the value
//! comes from, and no other use of the value releases anything. **GAP:** the listed bodies.

use ken_elaborator::{ElabEnv, ElabError};

/// The first field of the classes, in the three forms: it acts and is marked, or not marked,
/// or it does not act.
const FORMS: [&str; 3] = [
    "proc go : Int ->[Console] Int",
    "go : Int ->[Console] Int",
    "fn go : Int → Int",
];
const ACTING: [usize; 2] = [0, 1];
const PURE: usize = 2;

/// The classes, and where a value of one can stand. `Acts` has another field beside `go`.
/// `One` has none, so for the elaborator it is a refinement of the type of `go`, and its
/// value can stand where a function is wanted.
const CLASSES: &str = "class Acts a { GO ; size : Int }
class One a { GO }
data Box = MkBox (Acts Bool)
def Both = (_ : Acts Bool) × Int
def Alias = Acts Bool
def Twice = Alias
record Kept { inside : Acts Bool , more : Int }
class Outer a { inner : Acts a ; other : Int }
class Has a { only : One a ; more : Int }
infixl 6 <+>
fn <+> (a : One Bool) (b : One Bool) : One Bool = a
";

/// `text` with the names of one form, so that one environment holds all three.
fn of_form(form: usize, text: &str) -> String {
    let mut text = text.replace("GO", FORMS[form]);
    text = text.replace("<+>", ["<+>", "<*>", "<%>"][form]);
    for name in [
        "Acts", "One", "Box", "Both", "Alias", "Twice", "Kept", "Outer", "Has", "Runs", "Held",
    ] {
        text = text.replace(name, &format!("{name}{form}"));
    }
    text
}

/// An environment with the classes in every form. The names that a row declares count up.
struct Rows {
    env: ElabEnv,
    declared: usize,
}

impl Rows {
    fn new() -> Self {
        let mut env = ElabEnv::new().expect("the base environment");
        let shared = "data May a = Gone | Here a
fn call (f : Int → Int) (n : Int) : Int = f n";
        env.elaborate_file(shared).expect("what the rows share");
        for form in 0..FORMS.len() {
            env.elaborate_file(&of_form(form, CLASSES))
                .expect("the classes and what holds them");
        }
        Self { env, declared: 0 }
    }

    /// Declares `text`, in which `NAME` is a new name.
    fn declare(&mut self, form: usize, text: &str) -> Result<(), ElabError> {
        self.declared += 1;
        let text = of_form(form, text).replace("NAME", &format!("h{}", self.declared));
        self.env.elaborate_file(&text).map(|_| ())
    }

    #[track_caller]
    fn accepted(&mut self, form: usize, text: &str) {
        if let Err(error) = self.declare(form, text) {
            panic!("{}\n{text}\n{error:?}", FORMS[form]);
        }
    }

    #[track_caller]
    fn escapes(&mut self, form: usize, text: &str, effect: &str) {
        let result = self.declare(form, text);
        assert!(
            is_escape(&result, effect),
            "{}\n{text}\n{result:?}",
            FORMS[form]
        );
    }

    /// `body` with `parameters` does what `Console` is: a `fn` may not have it, and neither
    /// may a `proc` that declares another effect.
    #[track_caller]
    fn releases(&mut self, parameters: &str, body: &str) {
        let head = format!("NAME {parameters} (n : Int) : Int");
        for form in ACTING {
            self.escapes(form, &format!("fn {head} = {body}"), "Console");
            self.escapes(
                form,
                &format!("proc {head} visits [FS] = {body}"),
                "Console",
            );
            self.accepted(form, &format!("proc {head} visits [Console] = {body}"));
        }
        // It is the row, and not the form of the body: the same `fn` over a pure field.
        self.accepted(PURE, &format!("fn {head} = {body}"));
    }

    /// `body` is a `fn`, whatever the class does in a field that `body` does not read.
    #[track_caller]
    fn is_pure(&mut self, parameters: &str, body: &str) {
        for form in ACTING {
            self.accepted(
                form,
                &format!("fn NAME {parameters} (n : Int) : Int = {body}"),
            );
        }
    }
}

fn is_escape(result: &Result<(), ElabError>, effect: &str) -> bool {
    let Err(ElabError::TypeMismatch { reason, .. }) = result else {
        return false;
    };
    reason.contains("EffectEscapes") && reason.contains(effect)
}

#[test]
fn a_read_by_name_releases_the_row_of_the_field() {
    let mut rows = Rows::new();
    rows.releases("(t : Acts Bool)", "t.go n");
    rows.releases("(t : Acts Bool)", "let g = t.go in g n");
    rows.releases("(t : Acts Bool)", "(let f : Int → Int = λk. t.go k in f) n");
    rows.releases("(t : Acts Bool)", "let f : Int → Int = λk. t.go k in f n");
}

#[test]
fn a_read_by_name_releases_it_wherever_the_value_comes_from() {
    let mut rows = Rows::new();
    rows.releases("(b : Box)", "match b { MkBox t ↦ t.go n }");
    rows.releases(
        "(o : May (Acts Bool))",
        "match o { Gone ↦ n; Here t ↦ t.go n }",
    );
    rows.releases("(p : Both)", "(p.1).go n");
    rows.releases("(p : Both)", "match p { (t, k) ↦ t.go n }");
    rows.releases("(r : Kept)", "(r.inside).go n");
    rows.releases("(o : Outer Bool)", "(o.inner).go n");
    rows.releases("(t : Acts Bool)", "let u = t in u.go n");
}

#[test]
fn a_read_by_position_releases_the_rows_of_all_fields() {
    let mut rows = Rows::new();
    rows.releases("(t : Acts Bool)", "t.1 n");
    rows.releases("(t : Acts Bool)", "t.2");
    rows.releases("(t : Acts Bool)", "let u = t in u.1 n");
    rows.releases("(t : Acts Bool)", "(t.1, t.size).2");
    rows.releases("(b : Box)", "match b { MkBox t ↦ t.1 n }");
    rows.releases("(p : Both)", "(p.1).1 n");
}

#[test]
fn a_definition_does_not_hide_the_class_from_a_position() {
    let mut rows = Rows::new();
    rows.releases("(t : Alias)", "t.1 n");
    rows.releases("(t : Twice)", "t.1 n");
}

/// The class is the one that the checked type names. One that the scope does not have is an
/// error and never a class that does nothing, and a type with the same name, or with a field
/// of the same name, is no class.
#[test]
fn a_class_is_known_by_its_checked_identity() {
    let class = "module A { pub class C a { go : Int →[Console] Int ; size : Int } }";
    let with = |more: &str| {
        let mut env = ElabEnv::new().expect("the base environment");
        env.elaborate_file(&format!("{class}\n{more}")).map(|_| ())
    };
    let read = "(n : Int) : Int = t.go n";
    for (import, class) in [("", "A.C"), ("import A (C)\n", "C")] {
        let head = format!("(t : {class} Bool)");
        let refused = with(&format!("{import}fn h {head} {read}"));
        assert!(is_escape(&refused, "Console"), "{class}: {refused:?}");
        let paid = read.replace("Int =", "Int visits [Console] =");
        with(&format!("{import}proc h {head} {paid}")).unwrap_or_else(|e| panic!("{class}: {e:?}"));
    }
    for paid in [
        read.to_owned(),
        read.replace("Int =", "Int visits [Console] ="),
    ] {
        let keyword = if paid == read { "fn" } else { "proc" };
        let refused = with(&format!("{keyword} h (t : C Bool) {paid}"));
        assert!(
            matches!(&refused, Err(ElabError::UnboundName { name, .. }) if name == "C"),
            "{refused:?}"
        );
    }
    for other in [
        format!("record Plain {{ go : Int → Int, size : Int }}\nfn h (t : Plain) {read}"),
        "data C = MkC Int\nfn h (t : C) : Int = match t { MkC k ↦ k }".to_owned(),
    ] {
        with(&other).unwrap_or_else(|e| panic!("{other}: {e:?}"));
    }
}

#[test]
fn a_match_that_takes_the_value_apart_is_a_read() {
    let mut rows = Rows::new();
    rows.releases("(t : Acts Bool)", "match t { (g, s) ↦ g n }");
    rows.releases("(t : Acts Bool)", "match t { (g, s) ↦ s }");
    rows.releases("(p : Both)", "match p { ((g, s), k) ↦ g n }");
    rows.releases(
        "(o : May (Acts Bool))",
        "match o { Gone ↦ n; Here (g, s) ↦ g n }",
    );
    rows.releases("(t : Acts Bool)", "match t { { go = g, size = s } ↦ g n }");
    rows.releases("(t : Acts Bool)", "match t { (_, (s, _)) ↦ s }");
    rows.is_pure("(t : Acts Bool)", "match t { { size = s } ↦ s }");
}

/// A value of a class with one field stands where its field is wanted.
#[test]
fn a_value_that_is_used_as_its_field_is_read() {
    let mut rows = Rows::new();
    rows.releases("(t : One Bool)", "t n");
    rows.releases("(t : One Bool)", "let u = t in u n");
    rows.releases("(t : One Bool)", "let g : Int → Int = t in g n");
    rows.releases("(t : One Bool)", "call t n");
    rows.releases("(o : May (One Bool))", "match o { Gone ↦ n; Here t ↦ t n }");
    rows.releases("(t : Has Bool)", "(t.only) n");
    rows.releases(
        "(t : One Bool)",
        "match Here (Int → Int) t { Gone ↦ n; Here f ↦ f n }",
    );
    rows.releases("(t : One Bool)", "(t <+> t) n");
    rows.releases("(t : One Bool)", "(t <+> t <+> t) n");
    rows.is_pure(
        "(t : One Bool)",
        "let b : May (One Bool) = Here (One Bool) t in n",
    );
}

#[test]
fn a_field_that_does_not_act_is_pure_by_its_name() {
    let mut rows = Rows::new();
    rows.is_pure("(t : Acts Bool)", "t.size");
    rows.is_pure("(t : Acts Bool)", "let s = t.size in add_int s n");
    rows.is_pure("(b : Box)", "match b { MkBox t ↦ t.size }");
    rows.is_pure("(p : Both)", "(p.1).size");
    rows.is_pure("(r : Kept)", "(r.inside).size");
    rows.is_pure("(o : Outer Bool)", "(o.inner).size");
}

/// The value itself releases nothing where it is only handed on or left alone.
#[test]
fn a_value_that_is_not_read_releases_nothing() {
    let mut rows = Rows::new();
    rows.is_pure("(t : Acts Bool)", "n");
    rows.is_pure("(t : Acts Bool)", "let b : Box = MkBox t in n");
    rows.is_pure("(b : Box)", "match b { MkBox t ↦ n }");
}

/// A local name is not the parameter that has the same one.
#[test]
fn a_local_with_the_name_of_a_parameter_has_its_own_type() {
    let mut rows = Rows::new();
    rows.releases("(p : Both) (t : Int)", "let t = p.1 in t.go n");
    rows.is_pure("(t : Acts Bool)", "let t = n in t");
}

/// A dictionary of a `where` clause. The instance does nothing, and the class still says that
/// it may.
#[test]
fn a_dictionary_releases_what_its_class_says() {
    let mut rows = Rows::new();
    for form in ACTING {
        rows.accepted(form, "instance Acts Bool { go = λn. n ; size = 1 }");
        let read = "fn NAME (n : Int) : Int where Acts Bool = d.go n";
        rows.escapes(form, read, "Console");
        let paid = "proc NAME (n : Int) : Int where Acts Bool visits [Console] = d.go n";
        rows.accepted(form, paid);
        rows.accepted(form, "fn NAME (n : Int) : Int where Acts Bool = d.size");
    }
}

/// A `proc` field whose type writes no row has a label that no `visits` covers.
#[test]
fn a_proc_field_that_writes_no_row_cannot_be_paid() {
    let class = "class Functor (f : Type → Type) {
  map : (a : Type) → (b : Type) → (a → b) → f a → f b }
class Applicative (g : Type → Type) { functor : Functor g ; pure : (a : Type) → a → g a ;
  ap : (a : Type) → (b : Type) → g (a → b) → g a → g b }
class Walks (f : Type → Type) { size : Int ;
  proc walk : (g : Type → Type) → Applicative g → (a : Type) → (b : Type) → (a → g b) → f a →
    g (f b) }
data May a = Gone | Here a
data Box : Type 1 where { MkBox : Walks May → Box }";
    let mut env = ElabEnv::new().expect("the base environment");
    env.elaborate_file(class).expect("the classes");
    let label = "projected proc class field `Walks.walk`";
    for (parameter, body) in [
        ("t : Walks May", "let w = t.walk in 1"),
        ("b : Box", "match b { MkBox t ↦ let w = t.walk in 1 }"),
        ("t : Walks May", "t.1"),
    ] {
        for head in ["fn h", "proc h"] {
            let visits = if head == "fn h" {
                ""
            } else {
                " visits [Console]"
            };
            let decl = format!("{head} ({parameter}) : Int{visits} = {body}");
            let refused = env.elaborate_decl(&decl).map(|_| ());
            assert!(is_escape(&refused, label), "{decl}: {refused:?}");
        }
    }
    env.elaborate_decl("fn h (b : Box) : Int = match b { MkBox t ↦ t.size }")
        .expect("the other field");
}

/// Functions that call each other are elaborated as a group.
#[test]
fn functions_of_a_group_release_what_they_read() {
    let mut rows = Rows::new();
    let group = |head: &str, visits: &str| {
        format!(
            "{head} NAMEeven (t : Acts Bool) (n : Nat) : Int{visits} =
  match n {{ Zero ↦ 0; Suc m ↦ NAMEodd t m }}
{head} NAMEodd (t : Acts Bool) (n : Nat) : Int{visits} =
  match n {{ Zero ↦ t.go 1; Suc m ↦ NAMEeven t m }}"
        )
    };
    for form in ACTING {
        rows.escapes(form, &group("fn", ""), "Console");
        rows.accepted(form, &group("proc", " visits [Console]"));
    }
    rows.accepted(PURE, &group("fn", ""));
}

/// The field of an instance reads a dictionary that the instance needs.
#[test]
fn a_field_of_an_instance_releases_what_it_reads() {
    let mut rows = Rows::new();
    for form in ACTING {
        rows.accepted(
            form,
            "class Runs a { fn run : Int → Int }\ndata Held a = MkHeld a",
        );
        let instance =
            |run: &str| format!("instance Runs (Held a) where Acts a {{ run = λn. {run} }}");
        rows.escapes(form, &instance("d.go n"), "Console");
        rows.accepted(form, &instance("d.size"));
    }
}

/// What one instance of a class does, against what the class says. A caller sees the class.
#[test]
fn an_instance_does_no_more_than_its_class_says() {
    const BEFORE: &str = "proc file (n : Int) : Int visits [FS] = n
proc both (n : Int) : Int visits [FS, Console] = n
fn same (n : Int) : Int = n
data Act = MkAct (Int →[FS] Int)
";
    let mut env = ElabEnv::new().expect("the base environment");
    env.elaborate_file(BEFORE).expect("the declarations before");
    let mut classes = 0;
    let mut declares = |field: &str, head: &str, value: &str| {
        classes += 1;
        let class = format!("class C{classes} a {{ {field} ; size : Int }}");
        env.elaborate_file(&class).expect("the class");
        let instance = format!("instance C{classes} {head} {{ go = {value} ; size = 1 }}");
        env.elaborate_file(&instance).map(|_| ())
    };
    for (field, head, value, more) in [
        ("proc go : Int →[Console] Int", "Bool", "file", "FS"),
        ("proc go : Int →[FS] Int", "Bool", "both", "Console"),
        ("go : Int →[Console] Int", "Bool", "λn. file n", "FS"),
        // A plain arrow writes the empty row (36 section 1.1).
        ("go : Int → Int", "Bool", "file", "FS"),
        ("go : Int", "Bool", "file 3", "FS"),
        // Only the head says it.
        ("go : a", "(Int →[FS] Int)", "file", "FS"),
    ] {
        let refused = declares(field, head, value);
        assert!(is_escape(&refused, more), "{field}, {value}: {refused:?}");
    }
    for (field, head, value) in [
        ("proc go : Int →[FS] Int", "Bool", "file"),
        ("proc go : Int →[FS] Int", "Bool", "same"),
        ("go : Int →[FS, Console] Int", "Bool", "file"),
        ("go : Int →[FS] a", "Int", "file"),
        // The named type in the field says it.
        ("go : Act", "Bool", "MkAct file"),
    ] {
        declares(field, head, value).unwrap_or_else(|e| panic!("{field}, {value}: {e:?}"));
    }
}

/// What a field of an instance reads belongs to that field: here the dictionary that the
/// instance needs is used as its own first field.
#[test]
fn a_dictionary_that_an_instance_takes_as_a_field_counts_for_the_field() {
    let mut rows = Rows::new();
    let class = |go: &str| format!("class Runs a {{ {go} ; size : Int }}");
    let instance = "instance Runs (May a) where One a { go = d ; size = 1 }";
    for form in ACTING {
        let quiet =
            class(FORMS[PURE]).replace("Runs", "Quiet") + "\n" + &instance.replace("Runs", "Quiet");
        rows.escapes(form, &quiet, "Console");
        rows.accepted(form, &(class("GO") + "\n" + instance));
    }
}

/// A named type in the field carries its row, as in a parameter.
#[test]
fn a_field_releases_what_a_type_in_it_carries() {
    let mut rows = Rows::new();
    let class = "data Act = MkAct (Int →[Console] Int)
class Runs a { go : Act ; size : Int }";
    rows.accepted(0, class);
    let read = "(t : Runs Bool) (n : Int) : Int";
    let body = "match t.go { MkAct f ↦ f n }";
    rows.escapes(0, &format!("fn NAME {read} = {body}"), "Console");
    rows.accepted(0, &format!("proc NAME {read} visits [Console] = {body}"));
    rows.accepted(0, &format!("fn NAME {read} = t.size"));
}

/// An update copies the fields into a value of the same class.
#[test]
fn an_update_releases_nothing() {
    let mut rows = Rows::new();
    for form in ACTING {
        rows.accepted(
            form,
            "fn NAME (t : Acts Bool) : Acts Bool = { t | size = 3 }",
        );
    }
}

/// Transition sentinel. The kernel compares two classes by the types of their fields, which
/// hold no rows there, and the elaborator has no place that compares them with the rows. So
/// a class value can pass as a value of a class that says less. A check of the two types
/// against each other retires this row.
#[test]
fn a_class_value_still_passes_as_one_of_a_class_that_says_less() {
    let mut rows = Rows::new();
    let [acting, less] = [ACTING[0], PURE].map(|form| of_form(form, "Acts Bool"));
    let leak = format!("fn leak (t : {acting}) : {less} = t");
    rows.env.elaborate_file(&leak).expect("the stated gap");
}
