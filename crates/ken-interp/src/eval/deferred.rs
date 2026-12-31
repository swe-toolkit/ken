//! A recursive result that is evaluated where it is read (`42 §3.3`).
//!
//! An eliminator gives its method one value for each recursive field. That
//! value is a [`Deferred`]: what the result needs to be computed, and a place
//! for the answer. The machine computes it at the first read of its variable
//! and keeps it, so a result has one value however often it is read.
//!
//! A deferred value stands in an environment, or in the evidence that an
//! eliminator gives for a container, which holds one for each child. The
//! machine gives it to nothing else: a method that is no function gets the
//! answer, and so does a type that captures the variable.

use std::cell::{OnceCell, RefCell};
use std::fmt;
use std::rc::Rc;

use ken_kernel::env::AllSupportSort;
use ken_kernel::inductive::RecursiveShape;

use super::machine::ElimCx;
use super::value::holds_unshared_spine;
use super::{Env, EvalVal, Projection};

#[derive(Clone)]
pub struct Deferred(Rc<Slot>);

struct Slot {
    /// What the answer is computed from, until a program step has read it.
    lift: RefCell<Option<Lift>>,
    /// The two results of a pair that holds a child in both parts.
    halves: OnceCell<(Deferred, Deferred)>,
    answer: OnceCell<EvalVal>,
    /// The answer in a type, where a primitive without one is stuck and no
    /// fault. No program step reads it (`EvalStore::in_type`).
    answer_in_type: OnceCell<EvalVal>,
}

/// The eliminator to run, and the field that it runs on.
#[derive(Clone)]
pub(super) struct Lift {
    pub(super) cx: ElimCx<'static>,
    pub(super) shape: Rc<RecursiveShape>,
    pub(super) value: EvalVal,
    pub(super) sort: Option<AllSupportSort>,
}

/// What is left to do for a deferred value.
pub(super) enum Pending {
    Answered(EvalVal),
    Halves(Deferred, Deferred),
    Lift(Lift),
}

impl Deferred {
    pub(super) fn new(lift: Lift) -> Self {
        Deferred(Rc::new(Slot {
            lift: RefCell::new(Some(lift)),
            halves: OnceCell::new(),
            answer: OnceCell::new(),
            answer_in_type: OnceCell::new(),
        }))
    }

    /// The answer, if a read in this place would not compute anything.
    pub(super) fn answer(&self, in_type: bool) -> Option<&EvalVal> {
        let in_type = in_type.then(|| self.0.answer_in_type.get()).flatten();
        in_type.or_else(|| self.0.answer.get())
    }

    pub(super) fn pending(&self, in_type: bool) -> Pending {
        if let Some(answer) = self.answer(in_type) {
            return Pending::Answered(answer.clone());
        }
        if let Some((first, second)) = self.halves() {
            return Pending::Halves(first.clone(), second.clone());
        }
        let lift = self.0.lift.borrow().clone();
        Pending::Lift(lift.expect("a deferred value without an answer has its lift"))
    }

    /// Keep the answer that was just computed.
    pub(super) fn settle(&self, answer: EvalVal, in_type: bool) {
        if in_type {
            let _ = self.0.answer_in_type.set(answer);
            return;
        }
        let _ = self.0.answer.set(answer);
        // Dropped after the borrow ends: it can hold other deferred values.
        let done = self.0.lift.borrow_mut().take();
        drop(done);
    }

    /// The results of both parts, if this is a pair of results.
    fn halves(&self) -> Option<&(Deferred, Deferred)> {
        if self.0.halves.get().is_none() {
            let lift = match self.0.lift.borrow().as_ref() {
                Some(lift) if matches!(*lift.shape, RecursiveShape::Sigma { .. }) => lift.clone(),
                _ => return None,
            };
            let _ = self.0.halves.set(lift.halves()?);
        }
        self.0.halves.get()
    }

    /// Follow `path` as far as it leads through pairs of results.
    pub(super) fn at<'p>(&self, mut path: &'p [Projection]) -> (Deferred, &'p [Projection]) {
        let mut here = self.clone();
        while let Some((side, rest)) = path.split_first() {
            if here.0.answer.get().is_some() {
                break;
            }
            let Some((first, second)) = here.halves() else {
                break;
            };
            let next = match side {
                Projection::Fst => first.clone(),
                Projection::Snd => second.clone(),
            };
            here = next;
            path = rest;
        }
        (here, path)
    }

    /// Move everything out that only this value holds and that would be
    /// dropped by recursion.
    pub(super) fn unload(&mut self, pending: &mut Vec<EvalVal>) {
        let Some(slot) = Rc::get_mut(&mut self.0) else {
            return;
        };
        let answers = [slot.answer.take(), slot.answer_in_type.take()];
        pending.extend(answers.into_iter().flatten().filter(holds_unshared_spine));
        if let Some((first, second)) = slot.halves.take() {
            pending.extend([EvalVal::Deferred(first), EvalVal::Deferred(second)]);
        }
        if let Some(mut lift) = slot.lift.get_mut().take() {
            if let Some(env) = lift.cx.env_mut() {
                pending.extend(std::mem::take(env).into_iter().filter(holds_unshared_spine));
            }
            if holds_unshared_spine(&lift.value) {
                pending.push(lift.value);
            }
        }
    }

    pub(super) fn is(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }

    pub(super) fn is_unshared(&self) -> bool {
        Rc::strong_count(&self.0) == 1
    }
}

impl Lift {
    /// The two results in a pair whose both parts hold a child. A pair with a
    /// child in one part has that child's result alone.
    fn halves(mut self) -> Option<(Deferred, Deferred)> {
        loop {
            let RecursiveShape::Sigma { domain, codomain } = &*self.shape else {
                return None;
            };
            let (first, second) = pair_parts(&self.value)?;
            let half = |shape: &RecursiveShape, value: &EvalVal| Lift {
                shape: Rc::new(shape.clone()),
                value: value.clone(),
                ..self.clone()
            };
            match (domain, codomain) {
                (Some(a), Some(b)) => {
                    return Some((
                        Deferred::new(half(a, &first)),
                        Deferred::new(half(b, &second)),
                    ))
                }
                (Some(a), None) => self = half(a, &first),
                (None, Some(b)) => self = half(b, &second),
                (None, None) => return None,
            }
        }
    }
}

/// Both parts of a pair, without evaluating a result that one of them is.
pub(super) fn pair_parts(value: &EvalVal) -> Option<(EvalVal, EvalVal)> {
    match value {
        EvalVal::Pair { fst, snd } => Some(((**fst).clone(), (**snd).clone())),
        EvalVal::Deferred(deferred) => match deferred.0.answer.get() {
            Some(answer) => pair_parts(answer),
            None => {
                let (first, second) = deferred.halves()?.clone();
                Some((EvalVal::Deferred(first), EvalVal::Deferred(second)))
            }
        },
        _ => None,
    }
}

/// The variables in `mentioned` that a type would have to read first.
pub(super) fn unanswered(
    env: &Env,
    in_type: bool,
    mentions: impl Fn(usize) -> bool,
) -> Vec<Deferred> {
    let captured = env.iter().rev().enumerate();
    let waiting = captured.filter_map(|(index, value)| match value {
        EvalVal::Deferred(it) if it.answer(in_type).is_none() && mentions(index) => {
            Some(it.clone())
        }
        _ => None,
    });
    waiting.collect()
}

/// `env` with the answer in place of each deferred value that has one.
pub(super) fn with_answers(env: Rc<Env>, in_type: bool) -> Rc<Env> {
    if !env
        .iter()
        .any(|value| matches!(value, EvalVal::Deferred(_)))
    {
        return env;
    }
    Rc::new(env.iter().map(|value| answered(value, in_type)).collect())
}

pub(super) fn answered(value: &EvalVal, in_type: bool) -> EvalVal {
    match value {
        EvalVal::Deferred(it) => it.answer(in_type).unwrap_or(value).clone(),
        value => value.clone(),
    }
}

impl PartialEq for Deferred {
    fn eq(&self, other: &Self) -> bool {
        EvalVal::Deferred(self.clone()) == EvalVal::Deferred(other.clone())
    }
}

impl fmt::Debug for Deferred {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&EvalVal::Deferred(self.clone()), f)
    }
}

impl Drop for Deferred {
    fn drop(&mut self) {
        let mut pending = Vec::new();
        self.unload(&mut pending);
        super::value::release(pending);
    }
}
