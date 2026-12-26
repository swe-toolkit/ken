//! The entries of this process's environment, as raw name and value pairs.
//!
//! `std::env::vars_os` cannot give them: it looks for the `=` from the second
//! octet on, so it leaves out `=x` and splits `=x=y` at the second `=`.

#![allow(unsafe_code)]

/// The name and the value of every entry that holds an `=`, in order, split at
/// the first one, also when that is the first octet. An entry without `=` gives
/// no pair. The native starter follows the same rule.
///
/// # Safety
///
/// No other thread may change the environment during the call. The standard
/// library locks it only for its own functions, and `std::env::set_var` is a
/// safe function in this edition, so only the caller can rule that out.
#[cfg(target_os = "linux")]
pub unsafe fn environment_pairs_v1() -> Vec<(Vec<u8>, Vec<u8>)> {
    use std::ffi::{c_char, CStr};

    extern "C" {
        static mut environ: *const *const c_char;
    }
    let mut pairs = Vec::new();
    // SAFETY: `environ` is null or an array of NUL-terminated strings that ends
    // with a null pointer. The caller answers for it that nothing changes it
    // during the walk, and each string is copied before the walk goes on.
    unsafe {
        let mut next = environ;
        while !next.is_null() && !(*next).is_null() {
            pairs.extend(pair(CStr::from_ptr(*next).to_bytes()));
            next = next.add(1);
        }
    }
    pairs
}

/// Other systems have no Ken host yet; the standard library's answer stands in.
///
/// # Safety
///
/// None is needed here; the function is `unsafe` as on Linux.
#[cfg(not(target_os = "linux"))]
pub unsafe fn environment_pairs_v1() -> Vec<(Vec<u8>, Vec<u8>)> {
    std::env::vars_os()
        .map(|(name, value)| (name.into_encoded_bytes(), value.into_encoded_bytes()))
        .collect()
}

#[cfg(target_os = "linux")]
fn pair(entry: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    let split = entry.iter().position(|&octet| octet == b'=')?;
    Some((entry[..split].to_vec(), entry[split + 1..].to_vec()))
}
