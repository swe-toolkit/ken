//! A way back after a refusal. Where a definition can get more than one form, the best one
//! may be one that native code has no code for. That shows only when erasure or the object
//! refuses it. Then the whole program is tried again with other forms: a refusal does not
//! say reliably which definition it is about.
//!
//! No form loses a fault or moves one (`42 §3.3`). What could do so keeps its first form,
//! and so does a program in which no definition had a choice: it is tried once.

use std::cell::Cell;

use super::{CompilerDriverError, NativeProgramBuildError};
use crate::erasure::ErasureError;

/// The forms that definitions get, in the order in which they are tried.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Forms {
    /// The best for each.
    First,
    /// A choice between functions is opened although one of them still computes, and a fold
    /// that could be a function stays a fold, with its results bound in front.
    InPlace,
    /// The same, and a function that is used more than once is written at each use. Only
    /// the results that are functions themselves need this, so it can go when
    /// `LANG-NATIVE-RECURSIVE-FUNCTION-ANSWERS-A-FUNCTION` has landed.
    WrittenOut,
}

/// What the definitions of a program had another form for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Choices {
    /// A choice that stayed closed only because it computes.
    pub(super) closed: bool,
    /// A fold that became a function.
    pub(super) folds: bool,
    /// Any other function that became a definition.
    pub(super) functions: bool,
}

/// One try to build a program.
pub(super) struct FormTry {
    pub(super) forms: Forms,
    /// How many steps normalization may take.
    pub(super) most_steps: Option<usize>,
    choices: Cell<Choices>,
    steps: Cell<usize>,
}

impl FormTry {
    fn new(forms: Forms, most_steps: Option<usize>) -> Self {
        Self {
            forms,
            most_steps,
            choices: Cell::default(),
            steps: Cell::default(),
        }
    }

    /// The only try of something that nobody builds.
    pub(super) fn first() -> Self {
        Self::new(Forms::First, None)
    }

    /// Say what normalization found, and what it took.
    pub(super) fn normalized(&self, choices: Choices, steps: usize) {
        self.choices.set(choices);
        self.steps.set(steps);
    }

    /// Whether this is the first try and no other can follow it.
    pub(super) fn is_the_only_one(&self) -> bool {
        self.forms == Forms::First && self.choices.get() == Choices::default()
    }

    /// Whether `next` gives a definition of this try another form.
    fn differs_from(&self, next: Forms) -> bool {
        let Choices {
            closed,
            folds,
            functions,
        } = self.choices.get();
        match next {
            Forms::First => false,
            Forms::InPlace => closed || folds,
            Forms::WrittenOut => functions,
        }
    }

    /// Whether normalization stopped for want of steps.
    fn is_unfinished(&self) -> bool {
        self.most_steps.is_some_and(|most| self.steps.get() > most)
    }
}

/// The tries after the first one, in their order.
const FURTHER_TRIES: [Forms; 2] = [Forms::InPlace, Forms::WrittenOut];

/// How many steps they may take together, for each step of the first one.
const STEPS_AGAIN: usize = 2;

/// The first answer of `attempt` that is no refusal. If every try is refused, the answer is
/// the first refusal. A failure of the compiler ends the tries, as no other form may hide it.
pub(super) fn with_way_back<T>(
    mut attempt: impl FnMut(&FormTry) -> Result<T, NativeProgramBuildError>,
) -> Result<T, NativeProgramBuildError> {
    let mut attempt = |one: &FormTry| {
        #[cfg(test)]
        TRIES.with(|tries| tries.borrow_mut().push(one.forms));
        attempt(one)
    };
    let mut last = FormTry::first();
    let refusal = match attempt(&last) {
        Err(error) if refuses_the_program(&error) => error,
        outcome => return outcome,
    };
    let mut left = last.steps.get().saturating_mul(STEPS_AGAIN);
    for forms in FURTHER_TRIES {
        if !last.differs_from(forms) {
            continue;
        }
        let one = FormTry::new(forms, Some(left));
        match attempt(&one) {
            Err(_) if one.is_unfinished() => break,
            Err(error) if refuses_the_program(&error) => {}
            outcome => return outcome,
        }
        left -= one.steps.get();
        last = one;
    }
    Err(refusal)
}

/// Whether native code has no code for the program, so that another form of it may do.
fn refuses_the_program(error: &NativeProgramBuildError) -> bool {
    match error {
        NativeProgramBuildError::Driver(error) => {
            matches!(error, CompilerDriverError::CheckedCoreBodyView { error, .. }
                if error.refuses_the_form())
        }
        NativeProgramBuildError::Erasure(error) => matches!(
            error,
            ErasureError::ExpressionLowering { .. } | ErasureError::UnsupportedErasure { .. }
        ),
        NativeProgramBuildError::Packaging(error) => error.refuses_the_program,
        NativeProgramBuildError::Admission(_)
        | NativeProgramBuildError::Unavailable(_)
        | NativeProgramBuildError::LibraryExport { .. }
        | NativeProgramBuildError::LibraryImport { .. }
        | NativeProgramBuildError::Namesakes { .. } => false,
    }
}

#[cfg(test)]
thread_local! {
    /// The forms of each try on this thread.
    pub(super) static TRIES: std::cell::RefCell<Vec<Forms>> = const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(test)]
#[path = "way_back_tests.rs"]
mod tests;
