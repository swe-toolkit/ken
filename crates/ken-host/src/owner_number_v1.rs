//! What a change of the owner asks for, as the host takes it.

/// A number that a file can have for its owner or its group: 0 to 4294967294.
/// Linux reads `u32::MAX` as "leave it", so no value of this type holds that.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OwnerIdV1(u32);

impl OwnerIdV1 {
    pub fn new(number: u32) -> Option<Self> {
        (number != u32::MAX).then_some(Self(number))
    }

    pub fn get(self) -> u32 {
        self.0
    }
}

/// What a change of the owner asks for one of its two numbers. Both lanes make
/// this value here, so that one place says which numbers there are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnerNumberV1 {
    Unchanged,
    Number(OwnerIdV1),
    /// No system can be asked for it.
    OutOfRange,
}

impl OwnerNumberV1 {
    /// `Some(None)` is a given number that has no 64-bit form.
    pub fn of(given: Option<Option<u64>>) -> Self {
        match given {
            None => Self::Unchanged,
            Some(number) => number
                .and_then(|number| u32::try_from(number).ok())
                .and_then(OwnerIdV1::new)
                .map_or(Self::OutOfRange, Self::Number),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::OwnerIdV1;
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
        let number = |number| Number(OwnerIdV1(number));
        for (given, asked) in [
            (None, Unchanged),
            (Some(Some(0)), number(0)),
            (Some(Some(4_294_967_294)), number(4_294_967_294)),
            (Some(Some(4_294_967_295)), OutOfRange),
            (Some(Some(4_294_967_296)), OutOfRange),
            (Some(Some(u64::MAX)), OutOfRange),
            (Some(None), OutOfRange),
        ] {
            assert_eq!(OwnerNumberV1::of(given), asked, "{given:?}");
        }
    }

    /// Promise class: durable invariant (38 §1.12).
    ///
    /// MEASURED: the one way to make a number, for both ends of the range and for the
    /// number that Linux reads as "leave it"; `change_owner` takes no other kind.
    /// CLAIMED: no caller of this crate can ask the host for that number, by whatever
    /// path. THE GAP: that the field is private, so that there is no second way, is
    /// what the compiler checks.
    #[test]
    fn the_number_for_leave_it_cannot_be_made() {
        for number in [0, 4_294_967_294] {
            assert_eq!(OwnerIdV1::new(number).map(OwnerIdV1::get), Some(number));
        }
        assert_eq!(OwnerIdV1::new(4_294_967_295), None);
    }
}
