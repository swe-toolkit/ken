//! Durable invariants from spec/50-stdlib/61-formal-languages.md §4 and
//! conformance/stdlib/formal-languages/seed-regex.md. The finite fixtures
//! check interpreter results against independently specified outcomes;
//! the checked generic clients and exact trust delta are separate checks.

use std::collections::BTreeSet;
use std::fmt::Write;
use std::path::PathBuf;

use ken_elaborator::{ElabEnv, ElabError};
use ken_interp::eval::{eval_checked, EvalStore, EvalVal};
use ken_kernel::Decl;

const REGEX: &str = "Algorithm.FormalLanguages.Regex";
const DERIVED: &str = "Data.Collections.Derived";
const CLASSES: &str = "Core.Classes.LawfulClasses";

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("catalog/packages")
}

fn checked_bool(env: &ElabEnv, name: &str) -> bool {
    let id = env.globals[name];
    let Some(Decl::Transparent { ty, body, .. }) = env.env.lookup(id) else {
        panic!("{name} must have a kernel-checked transparent body");
    };
    match eval_checked(
        body,
        ty,
        &env.env,
        &mut EvalStore::for_prelude(&env.prelude_env),
    )
    .expect("kernel-classified erasure plan for a checked transparent body")
    {
        EvalVal::Ctor { id, args, .. } if id == env.numeric_env.bool_true_id && args.is_empty() => {
            true
        }
        EvalVal::Ctor { id, args, .. }
            if id == env.numeric_env.bool_false_id && args.is_empty() =>
        {
            false
        }
        other => panic!("{name} must evaluate to a Bool constructor, got {other:?}"),
    }
}

#[test]
fn class_matching_and_search_agree_with_the_denotation() {
    let mut env = ElabEnv::new().expect("compiler base");
    for provider in [
        DERIVED,
        CLASSES,
        "Core.Logic.And",
        "Core.Logic.Or",
        "Core.Logic.Transport",
    ] {
        env.elaborate_module_from_roots(&[root()], provider)
            .unwrap_or_else(|error| panic!("{provider} must roots-load: {error:?}"));
    }
    let before: BTreeSet<_> = env.env.trusted_base().into_iter().collect();
    let owned = env
        .elaborate_module_from_roots(&[root()], REGEX)
        .expect("Regex must roots-load");
    let after: BTreeSet<_> = env.env.trusted_base().into_iter().collect();
    assert_eq!(after, before, "Regex must add no trusted identities");

    let mut source = FIXTURE.to_owned();
    let rows = [
        (
            "class_contains_false",
            "regex_matches",
            "has",
            "st",
            "f",
            true,
        ),
        ("fail_empty", "regex_matches", "bool_eq", "none", "z", false),
        (
            "fail_nonempty",
            "regex_matches",
            "bool_eq",
            "none",
            "t",
            false,
        ),
        ("eps_empty", "regex_matches", "bool_eq", "eps", "z", true),
        (
            "eps_nonempty",
            "regex_matches",
            "bool_eq",
            "eps",
            "t",
            false,
        ),
        (
            "literal_empty",
            "regex_matches",
            "bool_eq",
            "st",
            "z",
            false,
        ),
        ("literal_hit", "regex_matches", "bool_eq", "st", "t", true),
        ("literal_miss", "regex_matches", "bool_eq", "st", "f", false),
        (
            "literal_too_long",
            "regex_matches",
            "bool_eq",
            "st",
            "tt",
            false,
        ),
        ("alt_left", "regex_matches", "bool_eq", "alt", "t", true),
        ("alt_right", "regex_matches", "bool_eq", "alt", "f", true),
        ("alt_empty", "regex_matches", "bool_eq", "alt", "z", false),
        (
            "alt_too_long",
            "regex_matches",
            "bool_eq",
            "alt",
            "tt",
            false,
        ),
        (
            "cat_empty_right",
            "regex_matches",
            "bool_eq",
            "cat_right",
            "f",
            true,
        ),
        (
            "cat_ordered",
            "regex_matches",
            "bool_eq",
            "cat_right",
            "ft",
            true,
        ),
        (
            "cat_reversed",
            "regex_matches",
            "bool_eq",
            "cat_right",
            "tf",
            false,
        ),
        (
            "cat_no_left",
            "regex_matches",
            "bool_eq",
            "cat_right",
            "t",
            false,
        ),
        (
            "cat_empty",
            "regex_matches",
            "bool_eq",
            "cat_right",
            "z",
            false,
        ),
        (
            "cat_empty_left",
            "regex_matches",
            "bool_eq",
            "cat_left",
            "t",
            true,
        ),
        (
            "star_fail_empty",
            "regex_matches",
            "bool_eq",
            "star_fail",
            "z",
            true,
        ),
        (
            "star_fail_nonempty",
            "regex_matches",
            "bool_eq",
            "star_fail",
            "t",
            false,
        ),
        (
            "star_zero",
            "regex_matches",
            "bool_eq",
            "star_true",
            "z",
            true,
        ),
        (
            "star_once",
            "regex_matches",
            "bool_eq",
            "star_true",
            "t",
            true,
        ),
        (
            "star_twice",
            "regex_matches",
            "bool_eq",
            "star_true",
            "tt",
            true,
        ),
        (
            "star_wrong_symbol",
            "regex_matches",
            "bool_eq",
            "star_true",
            "tf",
            false,
        ),
        (
            "star_leading_empty_piece",
            "regex_matches",
            "bool_eq",
            "star_empty",
            "t",
            true,
        ),
        (
            "class_contains_true",
            "regex_matches",
            "has",
            "st",
            "t",
            true,
        ),
        (
            "class_single_symbol",
            "regex_matches",
            "has",
            "st",
            "tt",
            false,
        ),
        (
            "complement_contains_false",
            "regex_matches",
            "complement",
            "sf",
            "f",
            true,
        ),
        (
            "complement_excludes_true",
            "regex_matches",
            "complement",
            "sf",
            "t",
            false,
        ),
        (
            "search_start",
            "regex_search",
            "bool_eq",
            "needle",
            "tff",
            true,
        ),
        (
            "search_middle",
            "regex_search",
            "bool_eq",
            "needle",
            "ftff",
            true,
        ),
        (
            "search_end",
            "regex_search",
            "bool_eq",
            "needle",
            "ftf",
            true,
        ),
        (
            "search_overlapping_starts",
            "regex_search",
            "bool_eq",
            "needle",
            "fttf",
            true,
        ),
        (
            "search_absent",
            "regex_search",
            "bool_eq",
            "needle",
            "fff",
            false,
        ),
        (
            "search_empty_miss",
            "regex_search",
            "bool_eq",
            "needle",
            "z",
            false,
        ),
        (
            "search_empty_match",
            "regex_search",
            "bool_eq",
            "eps",
            "z",
            true,
        ),
        (
            "search_empty_in_nonempty",
            "regex_search",
            "bool_eq",
            "eps",
            "fff",
            true,
        ),
        (
            "whole_word_not_infix",
            "regex_matches",
            "bool_eq",
            "needle",
            "ftf",
            false,
        ),
    ];
    for (name, op, has, regex, word, _) in rows {
        writeln!(
            source,
            "const {name} : Bool = {op} Bool Bool {has} {regex} {word}"
        )
        .expect("write fixture");
    }
    env.elaborate_file(&source)
        .expect("decision fixtures must elaborate");
    for (name, _, _, _, _, expected) in rows {
        assert_eq!(checked_bool(&env, name), expected, "{name}");
    }

    // Reuse the already elaborated word and expression fixtures.
    env.elaborate_file(WITNESSES)
        .expect("public denotation witnesses and the four generic laws must check");
    for name in [
        "regex_matches_sound",
        "regex_matches_complete",
        "regex_search_sound",
        "regex_search_complete",
    ] {
        let id = env.globals[&format!("{REGEX}.{name}")];
        assert!(owned.contains(&id), "{name} must be Regex-owned");
        assert!(matches!(env.env.lookup(id), Some(Decl::Transparent { .. })));
    }
    for private in ["Marked", "shift", "shift_keeps", "nullable", "deriv"] {
        match env.elaborate_file(&format!("import {REGEX} ({private})")) {
            Err(ElabError::UnboundName { name, .. }) => {
                assert_eq!(name, format!("{REGEX}.{private}"));
            }
            Err(other) => panic!("{private} rejected for unrelated reason: {other:?}"),
            Ok(_) => panic!("{private} must remain private"),
        }
    }
}

const FIXTURE: &str = r#"import Algorithm.FormalLanguages.Regex
  (Regex, Fail, Eps, Sym, Alt, Cat, Star, regex_matches, regex_search)
import Core.Classes.LawfulClasses (bool_eq, bool_not)

const z : List Bool = Nil Bool
const t : List Bool = Cons Bool True z
const f : List Bool = Cons Bool False z
const tt : List Bool = Cons Bool True t
const tf : List Bool = Cons Bool True f
const ft : List Bool = Cons Bool False t
const tff : List Bool = Cons Bool True (Cons Bool False f)
const fff : List Bool = Cons Bool False (Cons Bool False f)
const ftf : List Bool = Cons Bool False tf
const ftff : List Bool = Cons Bool False tff
const fttf : List Bool = Cons Bool False (Cons Bool True tf)
const st : Regex Bool = Sym Bool True
const sf : Regex Bool = Sym Bool False
const none : Regex Bool = Fail Bool
const eps : Regex Bool = Eps Bool
const alt : Regex Bool = Alt Bool st sf
const right : Regex Bool = Alt Bool eps st
const cat_right : Regex Bool = Cat Bool sf right
const left : Regex Bool = Alt Bool eps sf
const cat_left : Regex Bool = Cat Bool left st
const star_fail : Regex Bool = Star Bool none
const star_true : Regex Bool = Star Bool st
const star_empty : Regex Bool = Star Bool right
const needle : Regex Bool = Cat Bool st sf

fn has (wildcard : Bool) (x : Bool) : Bool =
  match wildcard { True ↦ True; False ↦ x }
fn complement (wildcard : Bool) (x : Bool) : Bool = bool_not (has wildcard x)
"#;

const WITNESSES: &str = r#"import Algorithm.FormalLanguages.Regex
  (Split, MkSplit, Pieces, MkPieces, Infix, MkInfix, regex_lang,
   regex_matches_sound, regex_matches_complete, regex_search_sound, regex_search_complete)
import Data.Collections.Derived (list_append, list_concat, list_all)
import Core.Logic.And (And, Both)
import Core.Logic.Or (Or, Inl, Inr)

theorem eps_z : regex_lang Bool Bool bool_eq eps z = Proved
theorem eps_t_impossible : regex_lang Bool Bool bool_eq eps t → Bottom =
  λbad. absurd bad

theorem sym_t : regex_lang Bool Bool bool_eq st t =
  trunc_intro
    (Both (Equal Bool True True) (Equal (List Bool) z z) Proved Proved)
theorem sym_f : regex_lang Bool Bool bool_eq sf f =
  trunc_intro
    (Both (Equal Bool False False) (Equal (List Bool) z z) Proved Proved)

theorem alt_t : regex_lang Bool Bool bool_eq alt t =
  trunc_intro (Inl (regex_lang Bool Bool bool_eq st t) (regex_lang Bool Bool bool_eq sf t) sym_t)
theorem alt_f : regex_lang Bool Bool bool_eq alt f =
  trunc_intro (Inr (regex_lang Bool Bool bool_eq st f) (regex_lang Bool Bool bool_eq sf f) sym_f)
theorem right_z : regex_lang Bool Bool bool_eq right z =
  trunc_intro (Inl (regex_lang Bool Bool bool_eq eps z) (regex_lang Bool Bool bool_eq st z) eps_z)
theorem right_t : regex_lang Bool Bool bool_eq right t =
  trunc_intro (Inr (regex_lang Bool Bool bool_eq eps t) (regex_lang Bool Bool bool_eq st t) sym_t)
theorem right_nil : regex_lang Bool Bool bool_eq right (Nil Bool) =
  trunc_intro
    (Inl (regex_lang Bool Bool bool_eq eps (Nil Bool))
      (regex_lang Bool Bool bool_eq st (Nil Bool)) Proved)
theorem cat_f : regex_lang Bool Bool bool_eq cat_right f =
  trunc_intro
    (MkSplit Bool (regex_lang Bool Bool bool_eq sf) (regex_lang Bool Bool bool_eq right)
      f f (Nil Bool) (list_append::right_unit Bool f)
      sym_f right_nil)
theorem cat_ft : regex_lang Bool Bool bool_eq cat_right (list_append Bool f t) =
  trunc_intro
    (MkSplit Bool (regex_lang Bool Bool bool_eq sf) (regex_lang Bool Bool bool_eq right)
      (list_append Bool f t) f t Refl sym_f right_t)

theorem left_nil : regex_lang Bool Bool bool_eq left (Nil Bool) =
  trunc_intro
    (Inl (regex_lang Bool Bool bool_eq eps (Nil Bool))
      (regex_lang Bool Bool bool_eq sf (Nil Bool)) Proved)
theorem cat_left_t : regex_lang Bool Bool bool_eq cat_left t =
  trunc_intro
    (MkSplit Bool (regex_lang Bool Bool bool_eq left) (regex_lang Bool Bool bool_eq st)
      t (Nil Bool) t (list_append::left_unit Bool t)
      left_nil sym_t)

theorem star_fail_z : regex_lang Bool Bool bool_eq star_fail z =
  trunc_intro
    (MkPieces Bool (regex_lang Bool Bool bool_eq (Fail Bool)) z
      (Nil (List Bool)) Proved Proved)
theorem star_true_z : regex_lang Bool Bool bool_eq star_true z =
  trunc_intro
    (MkPieces Bool (regex_lang Bool Bool bool_eq st) z
      (Nil (List Bool)) Proved Proved)
const two_pieces : List (List Bool) =
  Cons (List Bool) t (Cons (List Bool) t (Nil (List Bool)))
theorem two_pieces_all :
  list_all (List Bool) (regex_lang Bool Bool bool_eq st) two_pieces =
  trunc_intro
    (Both (regex_lang Bool Bool bool_eq st t)
      (list_all (List Bool) (regex_lang Bool Bool bool_eq st)
        (Cons (List Bool) t (Nil (List Bool))))
      sym_t
      (trunc_intro
        (Both (regex_lang Bool Bool bool_eq st t)
          (list_all (List Bool) (regex_lang Bool Bool bool_eq st) (Nil (List Bool)))
          sym_t Proved)))
theorem star_true_tt :
  regex_lang Bool Bool bool_eq star_true (list_concat Bool two_pieces) =
  trunc_intro
    (MkPieces Bool (regex_lang Bool Bool bool_eq st)
      (list_concat Bool two_pieces) two_pieces Refl two_pieces_all)

const empty_first : List (List Bool) =
  Cons (List Bool) z (Cons (List Bool) t (Nil (List Bool)))
theorem empty_first_all :
  list_all (List Bool) (regex_lang Bool Bool bool_eq right) empty_first =
  trunc_intro
    (Both (regex_lang Bool Bool bool_eq right z)
      (list_all (List Bool) (regex_lang Bool Bool bool_eq right)
        (Cons (List Bool) t (Nil (List Bool))))
      right_z
      (trunc_intro
        (Both (regex_lang Bool Bool bool_eq right t)
          (list_all (List Bool) (regex_lang Bool Bool bool_eq right) (Nil (List Bool)))
          right_t Proved)))
theorem star_empty_t :
  regex_lang Bool Bool bool_eq star_empty (list_concat Bool empty_first) =
  trunc_intro
    (MkPieces Bool (regex_lang Bool Bool bool_eq right)
      (list_concat Bool empty_first) empty_first Refl empty_first_all)
theorem star_empty_matches_complete :
  Equal Bool
    (regex_matches Bool Bool bool_eq star_empty
      (list_concat Bool empty_first)) True =
  regex_matches_complete Bool Bool bool_eq star_empty
    (list_concat Bool empty_first) star_empty_t
theorem star_empty_matches_sound :
  regex_lang Bool Bool bool_eq star_empty (list_concat Bool empty_first) =
  regex_matches_sound Bool Bool bool_eq star_empty
    (list_concat Bool empty_first) Proved

theorem needle_tf : regex_lang Bool Bool bool_eq needle tf =
  trunc_intro (MkSplit Bool (regex_lang Bool Bool bool_eq st)
    (regex_lang Bool Bool bool_eq sf) tf t f Refl sym_t sym_f)

theorem occurrence_middle : ‖ Infix Bool (regex_lang Bool Bool bool_eq needle) ftff ‖ =
  trunc_intro (MkInfix Bool (regex_lang Bool Bool bool_eq needle) ftff f tf f Refl needle_tf)

theorem middle_complete : Equal Bool (regex_search Bool Bool bool_eq needle ftff) True =
  regex_search_complete Bool Bool bool_eq needle ftff occurrence_middle

theorem middle_sound : ‖ Infix Bool (regex_lang Bool Bool bool_eq needle) ftff ‖ =
  regex_search_sound Bool Bool bool_eq needle ftff Proved

theorem client_matches_sound
  (a : Type) (c : Type) (has : c → a → Bool) (r : Regex c) (w : List a) :
  Equal Bool (regex_matches a c has r w) True → regex_lang a c has r w =
    regex_matches_sound a c has r w

theorem client_matches_complete
  (a : Type) (c : Type) (has : c → a → Bool) (r : Regex c) (w : List a) :
  regex_lang a c has r w → Equal Bool (regex_matches a c has r w) True =
    regex_matches_complete a c has r w

theorem client_search_sound
  (a : Type) (c : Type) (has : c → a → Bool) (r : Regex c) (w : List a) :
  Equal Bool (regex_search a c has r w) True → ‖ Infix a (regex_lang a c has r) w ‖ =
    regex_search_sound a c has r w

theorem client_search_complete
  (a : Type) (c : Type) (has : c → a → Bool) (r : Regex c) (w : List a) :
  ‖ Infix a (regex_lang a c has r) w ‖ → Equal Bool (regex_search a c has r w) True =
    regex_search_complete a c has r w
"#;
