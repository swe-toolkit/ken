//! CAT-DATA-TEXT-COUNT-TEXT: the laws of `Data.Text.CountText`, and what they trust. What the
//! readers give when they run is in `ken-cli`'s test of the same name.

#[path = "support/catalog_or.rs"]
mod catalog_or;

use std::collections::BTreeSet;

use ken_elaborator::ElabEnv;
use ken_kernel::{postulates_reachable, Term};

const MODULE: &str = "Data.Text.CountText";

fn load(env: &mut ElabEnv, module: &str) {
    env.elaborate_module_from_roots(&[catalog_or::catalog_root()], module)
        .unwrap_or_else(|error| panic!("{module} loads: {error:?}"));
}

/// AC-1, "no axiom is added", and the numbers whose round trip the kernel computes. Promise
/// class: durable invariant.
///
/// MEASURED: the trusted base before and after each module loads, after what it imports, with
/// `Data.Text.Lines` loaded only for `CountText`; the checked examples of the pages; and the
/// postulates that each law reaches. CLAIMED: no module declares an axiom, the digits and the
/// printer load none of those about `Bytes`, and the laws rest on one fact of the prelude, that
/// octets survive the way through `Bytes`. THE GAP: that the primitives do what this fact says.
#[test]
fn the_laws_add_no_trust() {
    let mut env = ElabEnv::new().expect("prelude");
    let trusted = |env: &ElabEnv| -> BTreeSet<_> { env.env.trusted_base().into_iter().collect() };
    for (providers, modules) in [
        (
            &[
                "Capability.Diagnostics.Core",
                "Data.Collections.Derived",
                "Data.Numeric.Nat.Arithmetic",
            ][..],
            &["Data.Text.Digits", "Capability.Parsing.Numeric"][..],
        ),
        (
            &[
                "Core.Logic.Compare",
                "Core.Logic.Or",
                "Data.Sums.Combinators",
                "Data.Text.Lines",
            ],
            &[MODULE],
        ),
    ] {
        for provider in providers {
            load(&mut env, provider);
        }
        let before = trusted(&env);
        for module in modules {
            load(&mut env, module);
            env.execute_loaded_entry_checked_fences(module)
                .unwrap_or_else(|error| panic!("the fences of {module} check: {error:?}"));
            assert_eq!(trusted(&env), before, "{module} adds no trust");
        }
    }

    let postulates =
        |name: &str| postulates_reachable(&env.env, &Term::const_(env.globals[name], Vec::new()));
    let roundtrip = postulates("list_bytes_roundtrip");
    assert_eq!(roundtrip.len(), 1, "the fact is one postulate");
    for law in [
        "signed_count::printed_number",
        "whole_count::printed_number",
    ] {
        assert_eq!(postulates(&format!("{MODULE}.{law}")), roundtrip, "{law}");
    }
    for law in [
        "decimal_value::one_more_digit",
        "leading_count::digits_are_read",
        "leading_count::rest_is_the_end",
        "leading_digits::rest_is_the_end",
    ] {
        assert!(postulates(&format!("{MODULE}.{law}")).is_empty(), "{law}");
    }
}

/// AC-1, the laws as a client gets them. Promise class: durable invariant.
///
/// MEASURED: a client that states each law with public names only, for every text, number and
/// list of units, and gets it from the package. CLAIMED: the laws say what the frame and the
/// ruling ask for: what digits are worth, the printed text, the end of the input, and the names
/// that are taken. THE GAP: what a unit is worth, and that the printed digits are worth the
/// number, have no law; both are in the rows.
#[test]
fn a_client_gets_each_law() {
    let mut env = ElabEnv::new().expect("prelude");
    for provider in [
        "Core.Classes.LawfulClasses",
        "Data.Collections.Derived",
        MODULE,
    ] {
        load(&mut env, provider);
    }
    env.elaborate_file(
        "import Capability.Parsing.Numeric (decimal_octets, decimal_text)\n\
         import Core.Classes.LawfulClasses (IsTrue)\n\
         import Data.Collections.Derived (list_append)\n\
         import Data.Sums.Combinators (is_some)\n\
         import Data.Text.CountText (Counted, MkCounted, MkSigned, Signed, SizeUnit,\n\
           decimal_value, is_below_zero, leading_count, leading_digits, names_scale,\n\
           printed_worth, rest_is_end, scale_of, signed_count, whole_count)\n\
         import Data.Text.Digits (all_digits, starts_with_digit)\n\
         const zero : Int = 0\n\
         const ten : Int = 10\n\
         const code : Int = 48\n\
         theorem client_worth (ds : List UInt8) (last : UInt8)\n\
             : Equal Int (decimal_value (list_append UInt8 ds (Cons UInt8 last (Nil UInt8))))\n\
                 (add_int (mul_int (decimal_value ds) ten) (sub_int (uint8_to_int last) code)) =\n\
           (proof one_more_digit for decimal_value) ds last\n\
         theorem client_reads (ds : List UInt8) (rest : List UInt8)\n\
             (some : IsTrue (starts_with_digit ds)) (all : IsTrue (all_digits ds))\n\
             (stop : Equal Bool (starts_with_digit rest) False)\n\
             : Equal (Option Counted) (leading_count (list_append UInt8 ds rest))\n\
                 (Some Counted (MkCounted (decimal_value ds) rest)) =\n\
           (proof digits_are_read for leading_count) ds rest some all stop\n\
         theorem client_text (n : Int)\n\
             : Equal (Option Signed) (signed_count (decimal_text n))\n\
                 (Some Signed (MkSigned (is_below_zero n) (printed_worth n))) =\n\
           (proof printed_number for signed_count) n\n\
         theorem client_natural (n : Int) (up : Equal Bool (leq_int zero n) True)\n\
             : Equal (Option Int) (whole_count (decimal_text n))\n\
                 (Some Int (decimal_value (decimal_octets n))) =\n\
           (proof printed_number for whole_count) n up\n\
         theorem client_count (text : List UInt8) : rest_is_end text (leading_count text) =\n\
           (proof rest_is_the_end for leading_count) text\n\
         theorem client_digits (text : List UInt8) : rest_is_end text (leading_digits text) =\n\
           (proof rest_is_the_end for leading_digits) text\n\
         theorem client_names (units : List SizeUnit) (name : Bytes)\n\
             : Equal Bool (is_some Int (scale_of units name)) (names_scale units name) =\n\
           (proof named_only for scale_of) units name",
    )
    .expect("a client gets the laws");
}
