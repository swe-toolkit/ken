//! Whether two types have the same form at run time: a value of the one is stored as a
//! value of the other would be, and a function of the one takes the same arguments.
//!
//! A match may answer a type that names the matched value, and a cast goes from one such
//! type to another. Native code has one form for all arms and none for a cast, so it can
//! take both only if the types differ in nothing that is there at run time: in proofs, in
//! the indices of a family, and in parameters that reach only proofs.
//!
//! The answer is no for everything that no rule here decides.

use super::*;

/// A type under binders of its own, inside the binders that both types share.
#[derive(Clone)]
struct Side {
    ty: Vec<u8>,
    /// The binders, the outermost first. A number stands for the same value on both sides,
    /// `None` for one that may be any value.
    binders: Vec<Option<usize>>,
}

/// What a type is, once names and arguments are put in.
enum Former {
    Function {
        domain: Side,
        answer: Side,
    },
    Family {
        symbol: StableSymbol,
        /// The family with its levels.
        head: Vec<u8>,
        arguments: Vec<Side>,
    },
    /// A match that answers types: what each arm answers.
    Choice(Vec<Side>),
}

struct Comparison<'a> {
    semantic: &'a CheckedCoreSemanticInputs,
    /// The types of the binders around both types, the innermost first.
    outer: &'a [Vec<u8>],
    /// The number of the next shared binder.
    next: usize,
    /// How many names may still be replaced by their definition. A type can call itself.
    names_left: usize,
}

pub(super) const MOST_NAMES: usize = 64;

/// A type may double each time a name in it is replaced. Past this size no name is replaced.
const MOST_BYTES: usize = 1 << 16;

/// Whether the type `answer`, under `binders` binders, has the same form whatever values
/// those have. `outer` has the types of the binders around them, the innermost first.
pub(super) fn has_one_form(
    semantic: &CheckedCoreSemanticInputs,
    outer: &[Vec<u8>],
    answer: &[u8],
    binders: usize,
) -> Result<bool, String> {
    let side = Side {
        ty: answer.to_vec(),
        binders: vec![None; binders],
    };
    Comparison::new(semantic, outer).same(&side, &side)
}

/// Whether the types `left` and `right`, which stand in the same scope, have the same form.
pub(super) fn have_the_same_form(
    semantic: &CheckedCoreSemanticInputs,
    outer: &[Vec<u8>],
    left: &[u8],
    right: &[u8],
) -> Result<bool, String> {
    let [left, right] = [left, right].map(|ty| Side {
        ty: ty.to_vec(),
        binders: Vec::new(),
    });
    Comparison::new(semantic, outer).same(&left, &right)
}

/// The arguments that a function of the type `answer` takes, as [`has_one_form`] reads it.
/// `None` if the sort of one can't be read. No arguments if it is no function.
pub(super) fn arguments(
    semantic: &CheckedCoreSemanticInputs,
    outer: &[Vec<u8>],
    answer: &[u8],
    binders: usize,
) -> Result<Option<Vec<MatchArgument>>, String> {
    let mut comparison = Comparison::new(semantic, outer);
    let mut side = Side {
        ty: answer.to_vec(),
        binders: vec![None; binders],
    };
    let mut arguments = Vec::new();
    loop {
        side = match comparison.former(&side)? {
            // Every arm takes the same.
            Some(Former::Choice(mut arms)) if !arms.is_empty() => arms.swap_remove(0),
            Some(Former::Function { domain, answer }) => {
                arguments.push(match comparison.sort(&domain)? {
                    Some(SortKind::Omega) => MatchArgument::Proof,
                    Some(SortKind::Type) => MatchArgument::Value,
                    None => return Ok(None),
                });
                answer.with(answer.ty.clone(), Some(None))
            }
            _ => return Ok(Some(arguments)),
        };
    }
}

/// The arms of a match that answers types, if `ty` is one, applied to as many arguments as
/// each arm takes: the binders of the arm, and where in `ty` the type under them stands.
pub(super) fn type_choice(
    semantic: &CheckedCoreSemanticInputs,
    ty: &[u8],
) -> Result<Option<Vec<(usize, std::ops::Range<usize>)>>, String> {
    let mut cursor = CanonicalCursor::new(ty);
    let mut arguments = 0;
    let mut tag = cursor.read_tag_ref()?;
    while tag == "app" {
        arguments += 1;
        tag = cursor.read_tag_ref()?;
    }
    if tag != "elim" {
        return Ok(None);
    }
    let family = decode_stable_symbol(&mut cursor)?;
    skip_levels(&mut cursor)?;
    skip_terms(&mut cursor)?; // parameters
    skip_term(&mut cursor)?; // motive
    let Some(data) = semantic.data_metadata.get(&family) else {
        return Ok(None);
    };
    if cursor.read_len()? != data.constructors.len() {
        return Ok(None);
    }
    let mut arms = Vec::with_capacity(data.constructors.len());
    for constructor in &data.constructors {
        let binders = constructor.argument_count
            + constructor.recursive_positions.len()
            + constructor.lifted_ih_positions.len()
            + arguments;
        for _ in 0..binders {
            if cursor.read_tag_ref()? != "lam" {
                return Ok(None);
            }
            skip_term(&mut cursor)?;
        }
        let start = cursor.pos;
        skip_term(&mut cursor)?;
        arms.push((binders, start..cursor.pos));
    }
    Ok(Some(arms))
}

/// `ty` with the definition of the name at its head in place of that, applied to the
/// arguments there, if `names_left` allows one more and it stays small.
pub(super) fn without_a_name(
    semantic: &CheckedCoreSemanticInputs,
    ty: &[u8],
    names_left: &mut usize,
) -> Result<Option<Vec<u8>>, String> {
    let Some(spine) = checked_head_spine(ty)?.filter(|spine| spine.head == "const") else {
        return Ok(None);
    };
    let Some(left) = names_left.checked_sub(1) else {
        return Ok(None);
    };
    *names_left = left;
    let Some((levels, body)) = delivered_definition(semantic, &spine.symbol)? else {
        return Ok(None);
    };
    let levels = spine.level_arguments(levels)?;
    let mut ty = rewrite_canonical_term(&body, CanonicalTypeEdit::Levels(&levels))?;
    for argument in &spine.arguments {
        let mut cursor = CanonicalCursor::new(&ty);
        if cursor.read_tag_ref()? != "lam" {
            return Ok(None);
        }
        skip_term(&mut cursor)?;
        let body = capture_canonical_term(&mut cursor)?;
        ty = rewrite_canonical_term(&body, CanonicalTypeEdit::Substitute(argument))?;
        if ty.len() > MOST_BYTES {
            return Ok(None);
        }
    }
    Ok(Some(ty))
}

impl Side {
    /// What the variable `index` stands for: a shared binder, or one around both types.
    fn value(&self, index: u64) -> Result<Option<(bool, usize)>, String> {
        let index = usize::try_from(index)
            .map_err(|_| format!("variable index {index} does not fit usize"))?;
        Ok(match self.binders.len().checked_sub(index + 1) {
            Some(level) => self.binders[level].map(|number| (true, number)),
            None => Some((false, index - self.binders.len())),
        })
    }

    fn with(&self, ty: Vec<u8>, binder: Option<Option<usize>>) -> Self {
        Self {
            ty,
            binders: self.binders.iter().copied().chain(binder).collect(),
        }
    }
}

impl<'a> Comparison<'a> {
    fn new(semantic: &'a CheckedCoreSemanticInputs, outer: &'a [Vec<u8>]) -> Self {
        Self {
            semantic,
            outer,
            next: 0,
            names_left: MOST_NAMES,
        }
    }

    fn shared(&mut self) -> Option<usize> {
        self.next += 1;
        Some(self.next)
    }

    fn sort(&self, side: &Side) -> Result<Option<SortKind>, String> {
        let scope = SortScope {
            outer: self.outer,
            inner: side.binders.len(),
        };
        delivered_sort_kind(self.semantic, scope, &side.ty)
    }

    fn same(&mut self, left: &Side, right: &Side) -> Result<bool, String> {
        if self.equal(left, right)? {
            return Ok(true);
        }
        match (self.sort(left)?, self.sort(right)?) {
            (Some(SortKind::Omega), Some(SortKind::Omega)) => return Ok(true),
            (Some(SortKind::Type), Some(SortKind::Type)) => {}
            _ => return Ok(false),
        }
        // A type without a former, such as `Int`, can still be what an arm answers.
        let of_left = self.former(left)?;
        if let Some(Former::Choice(arms)) = &of_left {
            return self.all(arms, |this, arm| this.same(arm, right));
        }
        let of_right = self.former(right)?;
        if let Some(Former::Choice(arms)) = &of_right {
            return self.all(arms, |this, arm| this.same(left, arm));
        }
        match (of_left, of_right) {
            (
                Some(Former::Function { domain, answer }),
                Some(Former::Function {
                    domain: other_domain,
                    answer: other_answer,
                }),
            ) => {
                let value = self.shared();
                Ok(self.same(&domain, &other_domain)?
                    && self.same(
                        &answer.with(answer.ty.clone(), Some(value)),
                        &other_answer.with(other_answer.ty.clone(), Some(value)),
                    )?)
            }
            (
                Some(Former::Family {
                    symbol,
                    head,
                    arguments,
                }),
                Some(Former::Family {
                    head: other_head,
                    arguments: others,
                    ..
                }),
            ) => Ok(head == other_head && self.same_family(&symbol, &arguments, &others)?),
            _ => Ok(false),
        }
    }

    /// Whether `ask` holds for each of the arms. A match without one has no form.
    fn all(
        &mut self,
        arms: &[Side],
        ask: impl Fn(&mut Self, &Side) -> Result<bool, String>,
    ) -> Result<bool, String> {
        for arm in arms {
            if !ask(self, arm)? {
                return Ok(false);
            }
        }
        Ok(!arms.is_empty())
    }

    /// Whether two types of one family have the same form. Nothing of an index is stored.
    /// A parameter is either the same, or a type of the same form, or nothing but proofs
    /// speaks of it. For one that is a value or a constructor of types, having the same form
    /// says nothing: a field may choose its type by it.
    fn same_family(
        &mut self,
        family: &StableSymbol,
        left: &[Side],
        right: &[Side],
    ) -> Result<bool, String> {
        let Some(data) = self.semantic.data_metadata.get(family) else {
            return Ok(false);
        };
        let arity = data.parameter_count + data.index_count;
        if left.len() != arity || right.len() != arity {
            return Ok(false);
        }
        let mut declared = None;
        for position in 0..data.parameter_count {
            let (left, right) = (&left[position], &right[position]);
            if self.equal(left, right)? {
                continue;
            }
            if declared.is_none() {
                declared = delivered_family_constructor_signatures(self.semantic, family)?;
            }
            let ty = declared.as_ref().and_then(|(types, _)| types.get(position));
            let Some(ty) = ty else {
                return Ok(false);
            };
            let is_type = CanonicalCursor::new(ty).read_tag_ref()? == "type";
            if !(is_type && self.same(left, right)?)
                && !parameter_reaches_only_proofs(self.semantic, family, position)?
            {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// The former at the head of a type. `None` if it has another head, or too many names
    /// stand in front of it.
    fn former(&mut self, side: &Side) -> Result<Option<Former>, String> {
        let mut ty = side.ty.clone();
        loop {
            if let Some(arms) = type_choice(self.semantic, &ty)? {
                let arms = arms.into_iter().map(|(binders, place)| {
                    let mut binders = vec![None; binders];
                    binders.splice(0..0, side.binders.iter().copied());
                    Side {
                        ty: ty[place].to_vec(),
                        binders,
                    }
                });
                return Ok(Some(Former::Choice(arms.collect())));
            }
            let mut cursor = CanonicalCursor::new(&ty);
            if cursor.read_tag_ref()? == "pi" {
                let domain = side.with(capture_canonical_term(&mut cursor)?, None);
                // The binder of the answer is added where the other side's is known.
                let answer = side.with(capture_canonical_term(&mut cursor)?, None);
                return Ok(Some(Former::Function { domain, answer }));
            }
            let mut arguments = Vec::new();
            if let Some((symbol, head)) =
                family_spine_head(&mut CanonicalCursor::new(&ty), &mut arguments)?
            {
                let arguments = arguments.into_iter().map(|ty| side.with(ty, None));
                return Ok(Some(Former::Family {
                    symbol,
                    head,
                    arguments: arguments.collect(),
                }));
            }
            let Some(defined) = without_a_name(self.semantic, &ty, &mut self.names_left)? else {
                return Ok(None);
            };
            ty = defined;
        }
    }

    /// Whether two terms are the same. A variable is the same only as the same shared value.
    fn equal(&mut self, left: &Side, right: &Side) -> Result<bool, String> {
        let (mut l, mut r) = (left.clone(), right.clone());
        let (left, right) = (std::mem::take(&mut l.ty), std::mem::take(&mut r.ty));
        let mut cursors = (CanonicalCursor::new(&left), CanonicalCursor::new(&right));
        self.equal_terms(&mut cursors, &mut l, &mut r)
    }

    /// After a `false` the cursors stand anywhere.
    fn equal_terms(
        &mut self,
        cursors: &mut (CanonicalCursor<'_>, CanonicalCursor<'_>),
        left: &mut Side,
        right: &mut Side,
    ) -> Result<bool, String> {
        /// Whether what `skip` passes over has the same bytes in both.
        fn same_bytes(
            cursors: &mut (CanonicalCursor<'_>, CanonicalCursor<'_>),
            skip: impl Fn(&mut CanonicalCursor<'_>) -> Result<(), String>,
        ) -> Result<bool, String> {
            let (l, r) = cursors;
            let from = (l.pos, r.pos);
            skip(l)?;
            skip(r)?;
            Ok(l.bytes[from.0..l.pos] == r.bytes[from.1..r.pos])
        }
        let tag = cursors.0.read_tag_ref()?;
        if tag != cursors.1.read_tag_ref()? {
            return Ok(false);
        }
        // How many terms follow, and whether the last of them stands under a binder.
        let (terms, binds) = match tag {
            "var" => {
                let values = (
                    left.value(cursors.0.read_u64()?)?,
                    right.value(cursors.1.read_u64()?)?,
                );
                return Ok(values.0.is_some() && values.0 == values.1);
            }
            "type" | "omega" => return same_bytes(cursors, skip_level),
            "int_lit" => {
                return same_bytes(cursors, |cursor| {
                    let len = cursor.read_len()?;
                    cursor.read_exact(len).map(|_| ())
                })
            }
            "const" | "ind_former" | "constructor_ref" => {
                return same_bytes(cursors, |cursor| {
                    skip_stable_symbol(cursor)?;
                    skip_levels(cursor)
                })
            }
            "elim" => {
                let same_head = same_bytes(cursors, |cursor| {
                    skip_stable_symbol(cursor)?;
                    skip_levels(cursor)
                })?;
                return Ok(same_head
                    && self.equal_lists(cursors, left, right)? // parameters
                    && self.equal_terms(cursors, left, right)? // motive
                    && self.equal_lists(cursors, left, right)? // methods
                    && self.equal_lists(cursors, left, right)? // indices
                    && self.equal_terms(cursors, left, right)?); // scrutinee
            }
            "pi" | "lam" | "sigma" => (2, true),
            "let" => (3, true),
            "proj1" | "proj2" | "refl" | "quot_class" | "trunc" | "trunc_proj" => (1, false),
            "app" | "pair" | "ascript" | "absurd" => (2, false),
            "eq" | "j" | "quot" => (3, false),
            "cast" | "quot_elim" => (4, false),
            other => return Err(format!("unsupported term tag {other:?}")),
        };
        for term in 1..=terms {
            let is_bound = binds && term == terms;
            if is_bound {
                let value = self.shared();
                left.binders.push(value);
                right.binders.push(value);
            }
            let equal = self.equal_terms(cursors, left, right)?;
            if is_bound {
                left.binders.pop();
                right.binders.pop();
            }
            if !equal {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn equal_lists(
        &mut self,
        cursors: &mut (CanonicalCursor<'_>, CanonicalCursor<'_>),
        left: &mut Side,
        right: &mut Side,
    ) -> Result<bool, String> {
        let len = cursors.0.read_len()?;
        if len != cursors.1.read_len()? {
            return Ok(false);
        }
        for _ in 0..len {
            if !self.equal_terms(cursors, left, right)? {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DECLARATIONS: &str = "program capabilities FS ReadOnly
import Capability.Process.Exit (host_pure)
data Fin : Nat → Type where {
  FZero : (n : Nat) → Fin (Suc n); FSuc : (n : Nat) → Fin n → Fin (Suc n) }
fn Holds (b : Bool) : Prop = Equal Bool b True
fn small (n : Nat) : Bool = match n { Zero ↦ True; Suc m ↦ small m }
fn Ans (n : Nat) : Type = match n { Zero ↦ Int; Suc _ ↦ Bool }
fn Same (n : Nat) : Type = match n { Zero ↦ Int; Suc _ ↦ Int }
fn Down (n : Nat) : Type = match n { Zero ↦ Int; Suc m ↦ Down m }
fn plus (a : Nat) (b : Nat) : Nat = match a { Zero ↦ b; Suc c ↦ Suc (plus c b) }
fn Grow (n : Nat) (k : Nat) : Type = match n { Zero ↦ Fin k; Suc m ↦ Grow m (plus k k) }
data Hold (n : Nat) : Type where { MkHold : Ans n → Hold n }
data Bound (n : Nat) : Type where { MkBound : Int → Holds (small n) → Bound n }
data Of (f : Type → Type) : Type where { MkOf : f Int → Of f }
fn Pick (n : Nat) : Type → Type = match n { Zero ↦ λa. a; Suc _ ↦ λa. Bool }
proc main (_input : ProcessInput) (_caps : ProgramCaps ReadOnly)
  : HostIO ReadOnly ExitCode visits [FS] = host_pure ReadOnly ExitCode ExitCode.Success
";

    /// Runs `ask` with the checked package of `DECLARATIONS` and these functions, and with
    /// what each of them answers and the types of its parameters, the innermost first.
    fn with_types(
        rows: &'static [(&'static str, &'static str)],
        ask: fn(&CheckedCoreSemanticInputs, &str, Vec<Vec<u8>>, Vec<u8>),
    ) {
        // The stack that `elaborated_transfer_count_proof_motive_is_admitted_as_proof_only`
        // provisions for the same preparation, and why, stands there.
        let run = move || {
            let mut source = DECLARATIONS.to_owned();
            for (i, (parameters, ty)) in rows.iter().enumerate() {
                source += &format!("fn row{i} {parameters} : Type = {ty}\n");
            }
            let name = "same_form_rows";
            let roots = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
            let source = crate::compiler_driver::CompilerSource::new("src/main.ken", &source)
                .with_roots(vec![roots.join("../../catalog/packages")]);
            let prepared =
                crate::compiler_driver::prepare_native_program_sources(name, vec![source])
                    .expect("the rows are checked");
            let semantic = &prepared.checked_package_for_test().artifact.semantic;
            for (i, (_, ty)) in rows.iter().enumerate() {
                let row = StableSymbol::declaration(name, &[], &format!("row{i}"));
                let (_, mut body) = delivered_definition(semantic, &row).unwrap().unwrap();
                let mut outer = Vec::new();
                loop {
                    let mut cursor = CanonicalCursor::new(&body);
                    if cursor.read_tag_ref().unwrap() != "lam" {
                        break;
                    }
                    outer.insert(0, capture_canonical_term(&mut cursor).unwrap());
                    body = capture_canonical_term(&mut cursor).unwrap();
                }
                ask(semantic, ty, outer, body);
            }
        };
        let thread = std::thread::Builder::new().stack_size(256 * 1024 * 1024);
        thread.spawn(run).unwrap().join().unwrap();
    }

    /// SOURCE: `spec/40-runtime/42-evaluation.md` §3.2; Architect evt_kmas5e1vzqhc. Promise
    /// class: durable invariant. MEASURED: types that name a number or a type. CLAIMED: such
    /// a type has one form if what it names reaches only proofs and indices. THE GAP: the
    /// listed types. A pair is refused also where it has one form.
    #[test]
    fn what_reaches_only_proofs_and_indices_does_not_change_the_form() {
        const ONE: &[(&str, &str)] = &[
            ("(n : Nat)", "Fin n"),
            ("(n : Nat)", "List (Fin n)"),
            ("(n : Nat)", "Option (List (Fin (Suc n)))"),
            ("(n : Nat)", "Bound n"),
            ("(n : Nat)", "Fin n → Int"),
            ("(n : Nat)", "Holds (small n) → Equal Nat n n → Fin n"),
            (
                "(n : Nat)",
                "Int → Holds (small n) → (x : Fin n) → Equal Nat n n → Int",
            ),
            ("(n : Nat)", "Same n"),
            ("(n : Nat)", "List (Same n)"),
            (
                "(n : Nat)",
                "match n { Zero ↦ Holds True → Int; Suc m ↦ Equal Nat m m → Int }",
            ),
            (
                "(n : Nat) (m : Nat)",
                "match n { Zero ↦ Fin m; Suc k ↦ match m { Zero ↦ Fin k; Suc _ ↦ Fin n } }",
            ),
            ("(a : Type) (n : Nat)", "Int"),
        ];
        with_types(ONE, |semantic, label, outer, ty| {
            assert!(
                has_one_form(semantic, &[], &ty, outer.len()).unwrap(),
                "{label}"
            );
        });
        const MORE: &[(&str, &str)] = &[
            ("(n : Nat)", "Ans n"),
            ("(n : Nat)", "List (Ans n)"),
            ("(n : Nat)", "Ans n → Int"),
            ("(n : Nat)", "Int → Ans n"),
            ("(n : Nat)", "Hold n"),
            ("(n : Nat)", "Of (Pick n)"),
            // Each name leads to the next one, and no end is in sight.
            ("(n : Nat)", "Down n"),
            ("(n : Nat)", "List (Down n)"),
            // The same, and the type doubles with each name.
            ("(n : Nat) (k : Nat)", "Grow n k"),
            // A proof in one branch, a number in the other.
            (
                "(n : Nat)",
                "match n { Zero ↦ Holds True → Int; Suc _ ↦ Int → Int }",
            ),
            // As many arguments in one branch as in the other, but one more in a third.
            (
                "(n : Nat)",
                "match n { Zero ↦ Holds True → Int; Suc _ ↦ Holds True → Holds True → Int }",
            ),
            // What a family of types is matched on may be the type itself.
            ("(a : Type) (n : Nat)", "a"),
            ("(a : Type) (n : Nat)", "List a"),
            ("(a : Type) (n : Nat)", "Fin n → a"),
        ];
        with_types(MORE, |semantic, label, outer, ty| {
            assert!(
                !has_one_form(semantic, &[], &ty, outer.len()).unwrap(),
                "{label}"
            );
        });
    }

    /// SOURCE and promise class as above. MEASURED: pairs of types in one scope, each written
    /// as a function from the one to the other. CLAIMED: a cast does nothing at run time only
    /// between types of the same form, and a variable around it is one value. THE GAP: the
    /// listed pairs.
    #[test]
    fn a_cast_goes_only_between_types_of_the_same_form() {
        fn sides(ty: &[u8]) -> (Vec<u8>, Vec<u8>) {
            let mut cursor = CanonicalCursor::new(ty);
            cursor.expect_tag("pi").unwrap();
            let left = capture_canonical_term(&mut cursor).unwrap();
            // The answer does not name what it is asked with, so any type can stand for it.
            let right = capture_canonical_term(&mut cursor).unwrap();
            let any = canonical_smallest_type();
            let edit = CanonicalTypeEdit::Substitute(&any);
            (left, rewrite_canonical_term(&right, edit).unwrap())
        }
        const SAME: &[(&str, &str)] = &[
            ("(n : Nat) (m : Nat)", "Fin n → Fin m"),
            ("(a : Type) (n : Nat)", "a → a"),
            ("(a : Type) (n : Nat) (m : Nat)", "(Fin n → a) → Fin m → a"),
            (
                "(n : Nat) (m : Nat)",
                "(Holds (small n) → Int) → Equal Nat m m → Int",
            ),
            ("(n : Nat) (m : Nat)", "Bound n → Bound m"),
            ("(n : Nat)", "Ans n → Ans n"),
        ];
        with_types(SAME, |semantic, label, outer, ty| {
            let (left, right) = sides(&ty);
            let same = have_the_same_form(semantic, &outer, &left, &right).unwrap();
            assert!(same, "{label}");
        });
        const OTHER: &[(&str, &str)] = &[
            ("(a : Type) (b : Type) (n : Nat)", "a → b"),
            ("(a : Type) (b : Type) (n : Nat)", "List a → List b"),
            ("(n : Nat) (m : Nat)", "Ans n → Ans m"),
            ("(n : Nat)", "(Holds (small n) → Int) → Int"),
            ("(n : Nat)", "(Holds (small n) → Int) → Int → Int"),
            ("(n : Nat)", "List (Fin n) → Option (Fin n)"),
        ];
        with_types(OTHER, |semantic, label, outer, ty| {
            let (left, right) = sides(&ty);
            let same = have_the_same_form(semantic, &outer, &left, &right).unwrap();
            assert!(!same, "{label}");
        });
    }
}
