//! Unicode normalization for text built by generated code.
//!
//! A Ken `String` is stored as NFC UTF-8 (`spec/30-surface/37` §2.1). Generated
//! code encodes scalars and copies bytes itself; it calls here only for the
//! normalization step, which needs the Unicode tables this crate already links.

use unicode_normalization::UnicodeNormalization;

/// The input is not UTF-8.
pub const KEN_TEXT_ERR_NOT_UTF8: i64 = -1;
/// A pointer is null where its length says bytes must be, or a length exceeds
/// the address space.
pub const KEN_TEXT_ERR_POINTER: i64 = -2;

/// The byte length of `input`'s NFC form, written to `output` only when it fits
/// in `capacity`. Negative on refusal, and then nothing is written.
///
/// The function holds no state and performs no effect: bytes in, bytes out.
///
/// # Safety
/// `input` must address `len` readable bytes unless `len` is zero. `output`
/// must address `capacity` writable bytes, disjoint from `input`, unless
/// `capacity` is zero.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ken_text_v1_nfc(
    input: *const u8,
    len: u64,
    output: *mut u8,
    capacity: u64,
) -> i64 {
    // A slice over a null pointer is undefined even when empty.
    let bytes: &[u8] = if len == 0 {
        &[]
    } else {
        match usize::try_from(len) {
            Ok(len) if !input.is_null() && isize::try_from(len).is_ok() => unsafe {
                std::slice::from_raw_parts(input, len)
            },
            _ => return KEN_TEXT_ERR_POINTER,
        }
    };
    if output.is_null() && capacity != 0 {
        return KEN_TEXT_ERR_POINTER;
    }
    let Ok(text) = std::str::from_utf8(bytes) else {
        return KEN_TEXT_ERR_NOT_UTF8;
    };
    let needed = text.nfc().map(char::len_utf8).sum::<usize>();
    let Ok(answer) = i64::try_from(needed) else {
        return KEN_TEXT_ERR_POINTER;
    };
    if needed != 0 && needed as u64 <= capacity {
        let mut offset = 0;
        for scalar in text.nfc() {
            let mut encoded = [0; 4];
            let encoded = scalar.encode_utf8(&mut encoded).as_bytes();
            unsafe {
                std::ptr::copy_nonoverlapping(encoded.as_ptr(), output.add(offset), encoded.len());
            }
            offset += encoded.len();
        }
    }
    answer
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ask for the length, then write at exactly that capacity.
    fn nfc(input: &[u8]) -> Result<Vec<u8>, i64> {
        let ask =
            unsafe { ken_text_v1_nfc(input.as_ptr(), input.len() as u64, std::ptr::null_mut(), 0) };
        if ask < 0 {
            return Err(ask);
        }
        let mut output = vec![0xaa; ask as usize];
        let wrote = unsafe {
            ken_text_v1_nfc(
                input.as_ptr(),
                input.len() as u64,
                output.as_mut_ptr(),
                output.len() as u64,
            )
        };
        assert_eq!(wrote, ask, "both calls agree on the length");
        Ok(output)
    }

    /// Promise class: normative compatibility vector. The bytes are the NFC
    /// forms Unicode fixes for these scalars, not this crate's choice.
    ///
    /// MEASURED: the two-call protocol's bytes on each input. CLAIMED: a String
    /// built from any UTF-8 is its NFC form. THE GAP: six inputs, chosen to
    /// shrink (e + U+0301), to grow (U+0958), and to stay the same.
    #[test]
    fn the_output_is_the_nfc_form() {
        for (input, expected) in [
            ("", ""),
            ("plain", "plain"),
            ("e\u{301}", "\u{e9}"),
            // A composition exclusion: three bytes in, six out.
            ("\u{958}", "\u{915}\u{93c}"),
            ("\u{1f600}", "\u{1f600}"),
            ("a\u{958}e\u{301}", "a\u{915}\u{93c}\u{e9}"),
        ] {
            assert_eq!(
                nfc(input.as_bytes()),
                Ok(expected.as_bytes().to_vec()),
                "{input:?}"
            );
        }
    }

    /// Promise class: durable invariant.
    #[test]
    fn bytes_that_are_not_utf8_are_refused() {
        for input in [
            &b"\xff"[..],
            b"a\xc3",
            b"\xed\xa0\x80",
            b"\xf4\x90\x80\x80",
            b"\xc0\x80",
        ] {
            assert_eq!(nfc(input), Err(KEN_TEXT_ERR_NOT_UTF8), "{input:x?}");
        }
    }

    /// Promise class: durable invariant. A broken pointer is never reported as
    /// bad UTF-8, which a program would see as an ordinary decode error.
    #[test]
    fn null_is_the_empty_text_only_at_length_zero() {
        let null = std::ptr::null();
        let none = std::ptr::null_mut();
        assert_eq!(unsafe { ken_text_v1_nfc(null, 0, none, 0) }, 0);
        assert_eq!(
            unsafe { ken_text_v1_nfc(null, 1, none, 0) },
            KEN_TEXT_ERR_POINTER
        );
        assert_eq!(
            unsafe { ken_text_v1_nfc(b"a".as_ptr(), 1, none, 1) },
            KEN_TEXT_ERR_POINTER
        );
        assert_eq!(
            unsafe { ken_text_v1_nfc(b"a".as_ptr(), u64::MAX, none, 0) },
            KEN_TEXT_ERR_POINTER
        );
    }

    /// Promise class: durable invariant. One byte short writes nothing and still
    /// reports the length needed.
    #[test]
    fn a_short_output_is_left_untouched() {
        let input = "\u{958}".as_bytes();
        let mut output = [0xaa; 6];
        let answer =
            unsafe { ken_text_v1_nfc(input.as_ptr(), input.len() as u64, output.as_mut_ptr(), 5) };
        assert_eq!((answer, output), (6, [0xaa; 6]));
    }
}
