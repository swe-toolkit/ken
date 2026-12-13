//! Spec 75 §2: route-table lookup over HTTP/1.1 requests. Kernel-check open
//! clients of the four completion laws and evaluate the §2.3 probes against
//! answers built here from independent octets.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ken_elaborator::ElabEnv;
use ken_interp::eval::{eval, EvalStore, EvalVal};
use ken_kernel::{Decl, GlobalId};

const ROUTE: &str = "Protocol.Http1.Route";
const PROVIDERS: &[&str] = &[
    "Core.Classes.LawfulClasses",
    "Core.Logic.Compare",
    "Core.Logic.Conjunction",
    "Core.Logic.Transport",
    "Data.Collections.Derived",
    "Data.Collections.List",
    "Data.Numeric.Nat.Arithmetic",
    "Data.Numeric.Nat.Order",
    "Protocol.Encoding.Varint",
    "Protocol.Http1.Message",
];
const LAWS: [&str; 4] = [
    "lookup_matched",
    "matched_lookup",
    "lookup_not_allowed",
    "not_allowed_lookup",
];
const IMPORTS: &str = r#"
import Protocol.Http1.Route
  (Route, MkRoute, Lookup, Matched, NotAllowed, NoRoute, lookup, lookup_at,
   allowed_methods, route_miss, prefix_miss, first_route, all_miss, path_first,
   lookup_matched, matched_lookup, lookup_not_allowed, not_allowed_lookup)
import Protocol.Http1.Message (Field, Request, MkRequest)
import Protocol.Encoding.Varint (Octet, MkOctet)
import Core.Logic.Conjunction (And)
import Data.Collections.Derived (list_append)

data Tag = TagA | TagB | TagC | TagD
"#;

// Durable invariant: these clients depend on the law types, not proof bodies.
const OPEN_CLIENTS: &str = r#"
theorem client_lookup_matched
      (t : Type) (routes : List (Route t)) (method : List Octet)
      (target : List Octet) (tag : t) (rest : List Octet)
    : Equal (Lookup t) (lookup_at t routes method target) (Matched t tag rest)
      → first_route t routes method target tag rest =
  lookup_matched t routes method target tag rest

theorem client_matched_lookup
      (t : Type) (routes : List (Route t)) (method : List Octet)
      (target : List Octet) (tag : t) (rest : List Octet)
    : first_route t routes method target tag rest
      → Equal (Lookup t) (lookup_at t routes method target) (Matched t tag rest) =
  matched_lookup t routes method target tag rest

theorem client_lookup_not_allowed
      (t : Type) (routes : List (Route t)) (method : List Octet)
      (target : List Octet) (tag : t) (rest : List Octet)
      (allowed : List (List Octet))
    : Equal (Lookup t) (lookup_at t routes method target) (NotAllowed t tag rest allowed)
      → And (all_miss t routes method target)
          (And (path_first t routes target tag rest)
               (Equal (List (List Octet)) allowed (allowed_methods t routes target))) =
  lookup_not_allowed t routes method target tag rest allowed

theorem client_not_allowed_lookup
      (t : Type) (routes : List (Route t)) (method : List Octet)
      (target : List Octet) (tag : t) (rest : List Octet)
    : all_miss t routes method target
      → path_first t routes target tag rest
      → Equal (Lookup t) (lookup_at t routes method target)
          (NotAllowed t tag rest (allowed_methods t routes target)) =
  not_allowed_lookup t routes method target tag rest

theorem client_route_miss_unfolds
      (rm : List Octet) (prefix : List Octet) (method : List Octet)
      (target : List Octet) (miss : route_miss rm prefix method target)
      (r : List Octet)
      (same_method : Equal (List Octet) rm method)
    : Equal (List Octet) target (list_append Octet prefix r) → Bottom =
  miss r same_method

theorem client_prefix_miss_unfolds
      (prefix : List Octet) (target : List Octet)
      (miss : prefix_miss prefix target) (r : List Octet)
    : Equal (List Octet) target (list_append Octet prefix r) → Bottom =
  miss r
"#;

fn roots() -> Vec<PathBuf> {
    vec![PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")]
}

fn trusted(env: &ElabEnv) -> BTreeSet<GlobalId> {
    env.env.trusted_base().into_iter().collect()
}

/// Provisioning a baseline (stated-stacks act 2). Each test loads the
/// providers and checks Route and its rows on one spawned thread.
///
/// MEASURED on the debug test profile, one test per process, with
/// `RUST_MIN_STACK` unset and the thread size overridden for the run only: all
/// three tests overflow at 1472 KiB and pass at 1536 KiB, so the peak lies
/// between the two. At 1024 KiB and below they also overflow, and at 2, 8, 32
/// and 128 MiB they pass. Each overflow happens within the first second of an
/// otherwise roughly 80 s run.
///
/// HEADROOM: the stated 16 MiB is about 10.7 times the 1536 KiB passing size.
/// The size is fixed so the outcome does not depend on the ambient stack.
const STACK_BYTES: usize = 16 * 1024 * 1024;

fn check_rows(body: impl FnOnce(&mut ElabEnv) + Send + 'static) {
    std::thread::Builder::new()
        .stack_size(STACK_BYTES)
        .spawn(move || {
            let roots = roots();
            let mut env = ElabEnv::new().expect("base environment");
            for provider in PROVIDERS {
                env.elaborate_module_from_roots(&roots, provider)
                    .unwrap_or_else(|err| panic!("{provider} must load: {err:?}"));
            }
            let before = trusted(&env);
            assert!(!before.is_empty(), "provider trust must be populated");
            let owned = env
                .elaborate_module_from_roots(&roots, ROUTE)
                .unwrap_or_else(|err| panic!("{ROUTE} must load: {err:?}"));
            let after = trusted(&env);
            assert_eq!(before, after, "new trusted facts at package load");
            assert!(
                owned.iter().all(|id| !after.contains(id)),
                "Route owns no trusted identity"
            );
            for law in LAWS {
                let id = env.globals[&format!("{ROUTE}.{law}")];
                assert!(owned.contains(&id), "{law} must belong to {ROUTE}");
                assert!(
                    matches!(env.env.lookup(id), Some(Decl::Transparent { .. })),
                    "{law} must have a checked Transparent body"
                );
            }
            env.elaborate_file(IMPORTS).expect("client imports");
            body(&mut env);
            assert_eq!(before, trusted(&env), "client changed the trust set");
        })
        .expect("spawn the stated-stack thread")
        .join()
        .unwrap_or_else(|p| std::panic::resume_unwind(p));
}

fn octet(byte: u8) -> String {
    let mut out = "(MkOctet".to_owned();
    for bit in 0..8 {
        out.push_str(if byte & (1 << bit) == 0 {
            " False"
        } else {
            " True"
        });
    }
    out.push(')');
    out
}

fn wire(bytes: &[u8]) -> String {
    bytes
        .iter()
        .rev()
        .fold("(Nil Octet)".to_owned(), |tail, &byte| {
            format!("(Cons Octet {} {tail})", octet(byte))
        })
}

fn table(routes: &[(&[u8], &[u8], &str)]) -> String {
    routes.iter().rev().fold(
        "(Nil (Route Tag))".to_owned(),
        |tail, &(method, prefix, tag)| {
            format!(
                "(Cons (Route Tag) (MkRoute Tag {} {} {tag}) {tail})",
                wire(method),
                wire(prefix)
            )
        },
    )
}

fn methods(list: &[&[u8]]) -> String {
    list.iter()
        .rev()
        .fold("(Nil (List Octet))".to_owned(), |tail, method| {
            format!("(Cons (List Octet) {} {tail})", wire(method))
        })
}

fn matched(tag: &str, rest: &[u8]) -> String {
    format!("Matched Tag {tag} {}", wire(rest))
}

fn not_allowed(tag: &str, rest: &[u8], allowed: &[&[u8]]) -> String {
    format!("NotAllowed Tag {tag} {} {}", wire(rest), methods(allowed))
}

// Ground observations: compare constructor identity and payloads, not arena
// slots or closure representation. Applied type formers appear as the type
// arguments of nested lists. A new unexpected value kind fails closed.
fn same_ground(lhs: &EvalVal, rhs: &EvalVal) -> bool {
    match (lhs, rhs) {
        (
            EvalVal::Ctor {
                id: a, args: xs, ..
            },
            EvalVal::Ctor {
                id: b, args: ys, ..
            },
        ) => {
            a == b
                && xs.len() == ys.len()
                && xs.iter().zip(ys.iter()).all(|(x, y)| same_ground(x, y))
        }
        (EvalVal::IndFormerVal { id: a }, EvalVal::IndFormerVal { id: b }) => a == b,
        // The element type of `List (List Octet)` is the applied former
        // `List Octet`; compare it by former identity and arguments.
        (EvalVal::IndTypeApp { id: a, args: xs }, EvalVal::IndTypeApp { id: b, args: ys }) => {
            a == b
                && xs.len() == ys.len()
                && xs.iter().zip(ys.iter()).all(|(x, y)| same_ground(x, y))
        }
        _ => false,
    }
}

fn row(env: &mut ElabEnv, name: &str, lhs: &str, rhs: &str) {
    let observed = format!("{name}_observed");
    let expected = format!("{name}_expected");
    let source =
        format!("const {observed} : Lookup Tag = {lhs}\nconst {expected} : Lookup Tag = {rhs}");
    env.elaborate_file(&source)
        .unwrap_or_else(|err| panic!("{name}: {err:?}"));
    let mut store = EvalStore::for_prelude(&env.prelude_env);
    store
        .num_values
        .insert(env.class_env.record_nil_val_id, EvalVal::Bool(false));
    let mut value = |binding: &str| {
        let Some(Decl::Transparent { body, .. }) = env.env.lookup(env.globals[binding]) else {
            panic!("{binding} did not elaborate to a transparent body");
        };
        eval(&[], body, &env.env, &mut store)
    };
    let lhs = value(&observed);
    let rhs = value(&expected);
    assert!(
        same_ground(&lhs, &rhs),
        "{name}: got {lhs:?}, expected {rhs:?}"
    );
}

fn at(routes: &str, method: &[u8], target: &[u8]) -> String {
    format!("lookup_at Tag {routes} {} {}", wire(method), wire(target))
}

fn request(routes: &str, method: &[u8], target: &[u8]) -> String {
    format!(
        "lookup Tag {routes} (MkRequest {} {} (Nil Field) (Nil Octet))",
        wire(method),
        wire(target)
    )
}

/// SOURCE: spec 75 §2.2 (the four completion laws and their proposition
/// vocabulary).
/// PROMISE CLASS: durable invariant.
/// MEASURED: the providers' exact trusted identity set is equal before and
/// after the Route load and after its clients, Route owns no trusted
/// identity, and the four laws are owned Transparent bodies. Clients restate
/// each law's spec type at open arguments and discharge it with the law, and
/// unfold `route_miss` and `prefix_miss` by application.
/// CLAIMED: the four laws are checked without trust growth and usable at
/// their stated types; the miss propositions are the stated Pi types.
/// THE GAP: provider and prelude trust is inherited; the law bodies, not
/// this test, carry the general proof.
#[test]
fn open_law_clients_check_at_inherited_trust() {
    check_rows(|env| {
        env.elaborate_file(OPEN_CLIENTS)
            .expect("open clients at the spec 75 §2.2 types");
    });
}

/// SOURCE: spec 75 §2.1 (first full match wins; otherwise the first prefix
/// match with every prefix-matching method in table order; otherwise
/// NoRoute) and the §2.3 probe table, including both §2.1 boundaries.
/// PROMISE CLASS: durable invariant. The octets are the probe's literals; the
/// expected answers are built here from independent bytes.
/// MEASURED: an empty prefix matches with the whole target; an empty table
/// gives NoRoute; with `PUT /a/`, `GET /a/`, `GET /a/b`, `GET /a/bc` is the
/// second tag with `bc`; with `PUT /a/`, `GET /a/b`, `PUT /a/`, `PATCH /z/`,
/// `DELETE /a/bc` is NotAllowed with the first tag, `bc` and
/// `[PUT, GET, PUT]`; `GET /a/` matches with an empty suffix and `get /a/` is
/// NotAllowed with `[GET]`; `GET /z/` is NoRoute; one row runs through
/// `lookup` on a `Request` rather than `lookup_at`.
/// CLAIMED: lookup distinguishes table order, prefix-only matches, case and
/// unknown paths, and keeps duplicate methods.
/// THE GAP: finite probes; the laws carry the general claim. `allowed` is
/// exactly what the law names, so a wrong `allowed_methods` would still
/// satisfy the laws; the `[PUT, GET, PUT]` row is what observes it.
#[test]
fn lookup_probes_distinguish_the_three_answers() {
    check_rows(|env| {
        let get: &[u8] = b"GET";
        let put: &[u8] = b"PUT";
        let empty_prefix = table(&[(get, b"", "TagA")]);
        row(
            env,
            "empty_prefix_matches",
            &at(&empty_prefix, get, b"/a/b"),
            &matched("TagA", b"/a/b"),
        );
        row(
            env,
            "empty_table",
            &at("(Nil (Route Tag))", get, b"/a/b"),
            "NoRoute Tag",
        );
        let first = table(&[
            (put, b"/a/", "TagA"),
            (get, b"/a/", "TagB"),
            (get, b"/a/b", "TagC"),
        ]);
        row(
            env,
            "first_full_match",
            &at(&first, get, b"/a/bc"),
            &matched("TagB", b"bc"),
        );
        let mixed = table(&[
            (put, b"/a/", "TagA"),
            (get, b"/a/b", "TagB"),
            (put, b"/a/", "TagC"),
            (b"PATCH", b"/z/", "TagD"),
        ]);
        row(
            env,
            "first_prefix_and_allowed",
            &at(&mixed, b"DELETE", b"/a/bc"),
            &not_allowed("TagA", b"bc", &[put, get, put]),
        );
        let single = table(&[(get, b"/a/", "TagA")]);
        row(
            env,
            "whole_target_prefix",
            &at(&single, get, b"/a/"),
            &matched("TagA", b""),
        );
        row(
            env,
            "case_sensitive_method",
            &at(&single, b"get", b"/a/"),
            &not_allowed("TagA", b"", &[get]),
        );
        row(
            env,
            "unknown_path",
            &at(&single, get, b"/z/"),
            "NoRoute Tag",
        );
        row(
            env,
            "request_reads_method_and_target",
            &request(&first, get, b"/a/bc"),
            &matched("TagB", b"bc"),
        );
    });
}

/// SOURCE: spec 75 §2.3 (the kv_service and file_service rows, at lookup).
/// PROMISE CLASS: durable invariant.
/// MEASURED: with the kv table (`GET /kv/`, `PUT /kv/`), `DELETE` on
/// `/kv/a`, `/kv/`, `/kv/a?x` and `/kv/a#x` is NotAllowed with the GET tag,
/// the raw suffix and `[GET, PUT]`, and `GET /kv/a?x` matches with `a?x`.
/// With the file table (`GET /files/`), `GET /files/../x` matches with
/// `../x` and `PUT /files/x` is NotAllowed with `x` and `[GET]`.
/// CLAIMED: the router hands each application the raw suffix, `?`, `#` and
/// `..` included, and leaves those refusals to it.
/// THE GAP: the applications' status choices are observed by the
/// cat_kv_service_memory and cat_file_service CLI tests, not here.
#[test]
fn client_tables_pass_raw_suffixes_to_the_application() {
    check_rows(|env| {
        let get: &[u8] = b"GET";
        let put: &[u8] = b"PUT";
        let kv = table(&[(get, b"/kv/", "TagA"), (put, b"/kv/", "TagB")]);
        for (name, target, rest) in [
            ("kv_delete_key", &b"/kv/a"[..], &b"a"[..]),
            ("kv_delete_empty", b"/kv/", b""),
            ("kv_delete_query", b"/kv/a?x", b"a?x"),
            ("kv_delete_fragment", b"/kv/a#x", b"a#x"),
        ] {
            row(
                env,
                name,
                &at(&kv, b"DELETE", target),
                &not_allowed("TagA", rest, &[get, put]),
            );
        }
        row(
            env,
            "kv_get_query",
            &at(&kv, get, b"/kv/a?x"),
            &matched("TagA", b"a?x"),
        );
        let files = table(&[(get, b"/files/", "TagA")]);
        row(
            env,
            "files_traversal_matches",
            &at(&files, get, b"/files/../x"),
            &matched("TagA", b"../x"),
        );
        row(
            env,
            "files_put_not_allowed",
            &at(&files, put, b"/files/x"),
            &not_allowed("TagA", b"x", &[get]),
        );
    });
}
