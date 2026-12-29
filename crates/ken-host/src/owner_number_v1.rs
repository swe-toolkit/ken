//! What a change of the owner asks for, as the host takes it.

/// What a change of the owner asks for one of its two numbers. Both lanes make
/// this value here, so that one place says which numbers there are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnerNumberV1 {
    Unchanged,
    /// Never `u32::MAX`, which Linux reads as "leave it".
    Number(u32),
    /// No system can be asked for it.
    OutOfRange,
}

impl OwnerNumberV1 {
    /// `Some(None)` is a given number that has no 64-bit form.
    pub fn of(given: Option<Option<u64>>) -> Self {
        match given {
            None => Self::Unchanged,
            Some(number) => match number.and_then(|number| u32::try_from(number).ok()) {
                Some(number) if number != u32::MAX => Self::Number(number),
                _ => Self::OutOfRange,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::OwnerNumberV1::{self, Number, OutOfRange, Unchanged};

    /// Promise class: durable invariant (38 §1.12: a number is from 0 to
    /// 4294967294).
    ///
    /// MEASURED: `of` for no number, both ends of the range, the first number past
    /// it, the first with more than 32 bits, the last with 64 and one that has no
    /// 64-bit form. CLAIMED: the number that Linux reads as "leave it" and every
    /// larger one is refused, and "leave it" is no number. THE GAP: no host call is
    /// made here; `cat_rt_fs_change_owner` looks at its arguments.
    #[test]
    fn a_number_is_bounded_below_the_one_for_leave_it() {
        for (given, asked) in [
            (None, Unchanged),
            (Some(Some(0)), Number(0)),
            (Some(Some(4_294_967_294)), Number(4_294_967_294)),
            (Some(Some(4_294_967_295)), OutOfRange),
            (Some(Some(4_294_967_296)), OutOfRange),
            (Some(Some(u64::MAX)), OutOfRange),
            (Some(None), OutOfRange),
        ] {
            assert_eq!(OwnerNumberV1::of(given), asked, "{given:?}");
        }
    }
}
