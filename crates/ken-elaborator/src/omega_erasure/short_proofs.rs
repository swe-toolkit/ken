//! A proof in a value is kept short.
//!
//! The normalizer leaves a proof as it is written, since nothing in it runs. A fold that
//! answers a number and a proof about it can name the child's result `r` in that proof.
//! Over a tree that is known, `r.1` in the proof is then `(number, proof).1`, with the whole
//! proof of the level below in it, and a proof that names `r` twice doubles at every level.
//! So each projection of a written pair in a proof is taken when the value is finished,
//! before the next level copies it ([`StrictHead::with_short_proofs`]).
//!
//! A part that runs keeps its projections: taking them there changes the order in which
//! the program is written, and with it the object. The same number then stands in two
//! spellings, one where it runs and one in its proof, and the kernel would compare them part
//! by part whenever it is asked for a type. A binding is therefore defined in the kernel's
//! context with the short form of its value ([`super::Scope::bind`]). Nothing of that form
//! goes into the program.
//!
//! No check is lost. The half of a pair that a projection drops was checked when the body
//! was admitted, and a normalized body is never admitted.
//!
//! **What still grows with the levels of a known tree:** a proof that uses the child's own
//! proof more than once, and a constructor that holds the number and its proof. A match on
//! a constructor is no projection. A chain of `let`s grows too, without any tree, if each
//! proof names the number of the `let` before it several times.

use super::*;

impl StrictHead<'_> {
    /// `v : ty`, a value that is about to be written at each use, with every projection of a
    /// written pair taken in its proofs.
    #[inline(never)]
    pub(super) fn with_short_proofs(&self, ctx: &Scope, v: Term, ty: &Term) -> Term {
        let short = take_pair_projections(&v);
        if short == v {
            return v;
        }
        if is_omega_classified(self.checked, ctx, ty).unwrap_or(false) {
            return short;
        }
        match v {
            Term::Ascript(x, of) => {
                let x = self.with_short_proofs(ctx, *x, &of);
                Term::Ascript(Box::new(x), of)
            }
            Term::Pair(a, b) => match whnf(self.checked, ctx, ty) {
                Term::Sigma(dom, cod) => {
                    let second = subst0(&cod, &a);
                    let a = self.with_short_proofs(ctx, *a, &dom);
                    Term::pair(a, self.with_short_proofs(ctx, *b, &second))
                }
                _ => Term::Pair(a, b),
            },
            v => v,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::normalized_fold_of;
    use super::*;

    /// The nodes of the largest value while a fold over a known tree of this many levels is
    /// normalized. Its answer is a number and a proof that names the child's result twice.
    fn largest_value(levels: usize) -> usize {
        let tree = (0..levels).fold("(Leaf a)".to_string(), |tree, level| {
            format!("(Node (add_int a {level}) (Cons T {tree} (Nil T)))")
        });
        LARGEST_VALUE.with(|nodes| nodes.set(0));
        normalized_fold_of(
            "data T = Leaf Int | Node Int (List T)\n\
             theorem same (b : Bool) : Equal Bool b b = Refl\n\
             theorem holds (x : Int) : Equal Bool True True = same True\n\
             fn c (t : T) : ((_ : Int) × Equal Bool True True) = match t { \
             Leaf k ↦ ((k, holds k) : (_ : Int) × Equal Bool True True); \
             Node k c ↦ match c { \
             Nil ↦ ((0, holds k) : (_ : Int) × Equal Bool True True); \
             Cons p _ ↦ ((add_int k (recursive result for p).1, \
             holds (add_int (recursive result for p).1 (recursive result for p).1)) \
             : (_ : Int) × Equal Bool True True) } }",
            &format!("fn fold (a : Int) : Int = (c {tree}).1"),
        );
        LARGEST_VALUE.with(|nodes| nodes.get())
    }

    /// Promise class: durable invariant (Architect evt_3a3v8g5sp4wyg). MEASURED: the nodes of
    /// the largest value that the normalizer finishes, for a tree of 4 and one of 8 levels.
    /// CLAIMED: a proof that names a result twice does not double at each level; it would be
    /// about 16 times as large. THE GAP: one shape of proof, and the time of the kernel's
    /// questions is not seen here; `rt_native_fold_that_answers_data` bounds it.
    #[test]
    fn a_proof_that_names_a_result_twice_grows_with_the_levels_and_does_not_double() {
        let (four, eight) = (largest_value(4), largest_value(8));
        assert!(four > 0, "no value was finished");
        assert!(eight <= 3 * four, "{four} nodes at 4 levels, {eight} at 8");
    }
}
