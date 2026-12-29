//! What a program asks of one time of a file, as the host takes it.

/// Both lanes make this value here, so that one place divides nanoseconds into
/// seconds and says which times there are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileTimeV1 {
    Unchanged,
    /// The host's clock sets the time when the call is made.
    Now,
    /// `nanoseconds` is less than 1,000,000,000, also before 1970.
    At {
        seconds: i64,
        nanoseconds: u32,
    },
    /// The whole seconds do not fit in `seconds`.
    OutOfRange,
}

impl FileTimeV1 {
    /// The time that is so many nanoseconds after the start of 1970. `None` is a
    /// count that does not fit in 128 signed bits.
    pub fn at(nanoseconds: Option<i128>) -> Self {
        const SECOND: i128 = 1_000_000_000;
        nanoseconds
            .and_then(|count| {
                let seconds = i64::try_from(count.div_euclid(SECOND)).ok()?;
                let nanoseconds = u32::try_from(count.rem_euclid(SECOND)).ok()?;
                Some(Self::At {
                    seconds,
                    nanoseconds,
                })
            })
            .unwrap_or(Self::OutOfRange)
    }
}

#[cfg(test)]
mod tests {
    use super::FileTimeV1;

    /// Promise class: durable invariant (38 §1.12: the whole seconds, rounded
    /// down, fit in 64 signed bits).
    ///
    /// MEASURED: `at` at zero, one nanosecond and one second to either side of it,
    /// counts of more than 64 bits, and both ends of the range with the first count
    /// past each. CLAIMED: a time keeps its nanoseconds on both sides of 1970, and
    /// no count beyond the range becomes a time. THE GAP: no host call is made
    /// here, and the rows of both lanes read a time back from a file.
    #[test]
    fn seconds_are_rounded_down_and_bounded() {
        let at = |seconds, nanoseconds| FileTimeV1::At {
            seconds,
            nanoseconds,
        };
        const SECOND: i128 = 1_000_000_000;
        const PAST_64_BITS: i128 = (1 << 64) + SECOND;
        const FIRST: i128 = i64::MIN as i128 * SECOND;
        const LAST: i128 = i64::MAX as i128 * SECOND + SECOND - 1;
        for (count, expected) in [
            (Some(0), at(0, 0)),
            (Some(1), at(0, 1)),
            (Some(-1), at(-1, 999_999_999)),
            (Some(SECOND), at(1, 0)),
            (Some(-SECOND), at(-1, 0)),
            (Some(-SECOND - 1), at(-2, 999_999_999)),
            (Some(PAST_64_BITS), at(18_446_744_074, 709_551_616)),
            (Some(-PAST_64_BITS), at(-18_446_744_075, 290_448_384)),
            (Some(LAST), at(i64::MAX, 999_999_999)),
            (Some(LAST + 1), FileTimeV1::OutOfRange),
            (Some(FIRST), at(i64::MIN, 0)),
            (Some(FIRST - 1), FileTimeV1::OutOfRange),
            (Some(i128::MAX), FileTimeV1::OutOfRange),
            (Some(i128::MIN), FileTimeV1::OutOfRange),
            (None, FileTimeV1::OutOfRange),
        ] {
            assert_eq!(FileTimeV1::at(count), expected, "{count:?}");
        }
    }
}
