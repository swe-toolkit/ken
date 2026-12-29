//! Chapter 75: kernel-check open clients of the public laws and compare the
//! evaluated codec with independent wire bytes and exact outcomes.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ken_elaborator::ElabEnv;
use ken_interp::eval::{ctor_view, eval, CheckedNatIds, EvalStore, EvalVal};
use ken_kernel::{Decl, GlobalId};

const MESSAGE: &str = "Protocol.Http1.Message";
const PROVIDERS: &[&str] = &[
    "Core.Classes.LawfulClasses",
    "Core.Logic.Compare",
    "Core.Logic.Transport",
    "Data.Collections.Derived",
    "Data.Collections.List",
    "Data.Numeric.Nat.Arithmetic",
    "Data.Numeric.Nat.Order",
    "Protocol.Encoding.Varint",
];
const IMPORTS: &str = r#"
import Protocol.Http1.Message
  (Field, MkField, Request, MkRequest, Allowance, MkAllowance,
   Refusal, RefusedMalformed, RefusedHeadTooLarge, RefusedBodyTooLarge,
   ReadOutcome, ReadRequest, ReadIncomplete, ReadRefused,
   LengthDecl, LengthNone, LengthIs, LengthBad, Response, MkResponse,
   read_request, render_request, render_head, declared_length,
   token, target_ok, value_ok, request_ok, response_ok, render_response,
   declared_response_length, read_render_one_field, read_render_request,
   read_render_incomplete_prefix, read_head_over_allowance,
   read_body_over_allowance, render_response_content_length,
   ReplyStatus, StatusOk, StatusBadRequest, StatusNotFound, StatusConflict,
   StatusContentTooLarge, StatusHeaderFieldsTooLarge, StatusInternalError,
   status_code, refusal_status, reply_fields_ok, status_reply, json_fields, json_fields_ok)
import Protocol.Encoding.Varint (Octet, MkOctet)
import Data.Numeric.Nat.Arithmetic (add)
import Data.Numeric.Nat.Order (lt_nat)
import Core.Classes.LawfulClasses (leq_nat)
import Data.Collections.Derived (list_append)
import Data.Collections.List (length)
"#;

const ONE_FIELD_CLIENT: &str = r#"
theorem open_one_field
      (s : Nat) (bb : Nat)
      (method : List Octet) (target : List Octet)
      (name : List Octet) (value : List Octet) (rest : List Octet)
      (pm : token method) (pt : target_ok target)
      (pn : token name) (pv : value_ok value)
      (pl : Equal LengthDecl
              (declared_length (Cons Field (MkField name value) (Nil Field)))
              LengthNone)
    : Equal ReadOutcome
        (read_request
          (MkAllowance
            (add s (length Octet (render_head (MkRequest method target (Cons Field (MkField name value) (Nil Field)) (Nil Octet)))))
            bb)
          (list_append Octet
            (render_request (MkRequest method target (Cons Field (MkField name value) (Nil Field)) (Nil Octet)))
            rest))
        (ReadRequest (MkRequest method target (Cons Field (MkField name value) (Nil Field)) (Nil Octet)) rest) =
    read_render_one_field s bb method target name value rest pm pt pn pv pl
"#;

// Durable invariant: these clients depend on the open types, not proof bodies.
const COMPLETION_CLIENTS: &str = r#"
theorem client_read_render_request
      (s : Nat) (bb : Nat)
      (m : List Octet) (t : List Octet) (fs : List Field)
      (body : List Octet) (rest : List Octet)
      (ok : request_ok (MkRequest m t fs body))
      (fits : Equal Bool (leq_nat (length Octet body) bb) True)
    : Equal ReadOutcome
        (read_request
          (MkAllowance (add s (length Octet (render_head (MkRequest m t fs body)))) bb)
          (list_append Octet (render_request (MkRequest m t fs body)) rest))
        (ReadRequest (MkRequest m t fs body) rest) =
  read_render_request s bb m t fs body rest ok fits

theorem client_read_render_incomplete_prefix
      (s : Nat) (bb : Nat)
      (m : List Octet) (t : List Octet) (fs : List Field) (body : List Octet)
      (pre : List Octet) (o : Octet) (post : List Octet)
      (ok : request_ok (MkRequest m t fs body))
      (fits : Equal Bool (leq_nat (length Octet body) bb) True)
      (split : Equal (List Octet)
        (list_append Octet pre (Cons Octet o post))
        (render_request (MkRequest m t fs body)))
    : Equal ReadOutcome
        (read_request
          (MkAllowance (add s (length Octet (render_head (MkRequest m t fs body)))) bb)
          pre)
        ReadIncomplete =
  read_render_incomplete_prefix s bb m t fs body pre o post ok fits split

theorem client_read_head_over_allowance
      (bb : Nat) (r : Request)
      (pre : List Octet) (o : Octet) (post : List Octet) (rest : List Octet)
      (ok : request_ok r)
      (split : Equal (List Octet)
        (list_append Octet pre (Cons Octet o post)) (render_head r))
    : Equal ReadOutcome
        (read_request (MkAllowance (length Octet pre) bb)
          (list_append Octet pre rest))
        (ReadRefused RefusedHeadTooLarge) =
  read_head_over_allowance bb r pre o post rest ok split

theorem client_read_body_over_allowance
      (s : Nat) (bb : Nat)
      (m : List Octet) (t : List Octet) (fs : List Field) (body : List Octet)
      (rest : List Octet)
      (ok : request_ok (MkRequest m t fs body))
      (too_large : Equal Bool (lt_nat bb (length Octet body)) True)
    : Equal ReadOutcome
        (read_request
          (MkAllowance (add s (length Octet (render_head (MkRequest m t fs body)))) bb)
          (list_append Octet (render_head (MkRequest m t fs body)) rest))
        (ReadRefused RefusedBodyTooLarge) =
  read_body_over_allowance s bb m t fs body rest ok too_large

theorem client_render_response_content_length
      (status : Nat) (reason : List Octet) (fields : List Field)
      (body : List Octet) (ok : response_ok (MkResponse status reason fields body))
    : Equal LengthDecl
        (declared_response_length
          (render_response (MkResponse status reason fields body) ok))
        (LengthIs (length Octet body)) =
  render_response_content_length status reason fields body ok

theorem client_status_reply
      (s : ReplyStatus) (fs : List Field) (ok : reply_fields_ok fs)
      (body : List Octet)
      (e : response_ok (MkResponse (status_code s) (Nil Octet) fs body))
    : Equal (List Octet)
        (status_reply s fs ok body)
        (render_response (MkResponse (status_code s) (Nil Octet) fs body) e) =
  Refl
"#;

fn roots() -> Vec<PathBuf> {
    vec![PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")]
}

fn trusted(env: &ElabEnv) -> BTreeSet<GlobalId> {
    env.env.trusted_base().into_iter().collect()
}

fn check_rows(body: impl FnOnce(&mut ElabEnv) + Send + 'static) {
    std::thread::Builder::new()
        .stack_size(256 * 1024 * 1024)
        .spawn(move || {
            let roots = roots();
            let mut env = ElabEnv::new().expect("base environment");
            for provider in PROVIDERS {
                env.elaborate_module_from_roots(&roots, provider)
                    .unwrap_or_else(|err| panic!("{provider} must load: {err:?}"));
            }
            let before = trusted(&env);
            env.elaborate_module_from_roots(&roots, MESSAGE)
                .unwrap_or_else(|err| panic!("{MESSAGE} must load: {err:?}"));
            assert_eq!(before, trusted(&env), "new trusted facts at package load");
            env.elaborate_file(IMPORTS).expect("client imports");
            body(&mut env);
            assert_eq!(before, trusted(&env), "client changed the trust set");
        })
        .expect("spawn the stated-stack thread")
        .join()
        .unwrap_or_else(|p| std::panic::resume_unwind(p));
}

fn nat(n: usize) -> String {
    match n {
        0 => "Zero".into(),
        n if n & 1 == 1 => format!("(Suc {})", nat(n - 1)),
        n => {
            let half = nat(n / 2);
            format!("(add {half} {half})")
        }
    }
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

fn fields(entries: &[(&[u8], &[u8])]) -> String {
    entries
        .iter()
        .rev()
        .fold("(Nil Field)".to_owned(), |tail, &(name, value)| {
            format!(
                "(Cons Field (MkField {} {}) {tail})",
                wire(name),
                wire(value)
            )
        })
}

// Ground observations: compare constructor identity and payloads, not arena
// slots or closure representation. A new unexpected value kind fails closed.
fn same_ground(nat: &CheckedNatIds, lhs: &EvalVal, rhs: &EvalVal) -> bool {
    if let (Some((a, xs)), Some((b, ys))) = (ctor_view(lhs, Some(nat)), ctor_view(rhs, Some(nat))) {
        return a == b
            && xs.len() == ys.len()
            && xs
                .iter()
                .zip(ys.iter())
                .all(|(x, y)| same_ground(nat, x, y));
    }
    match (lhs, rhs) {
        (EvalVal::IndFormerVal { id: a }, EvalVal::IndFormerVal { id: b }) => a == b,
        _ => false,
    }
}

fn row(env: &mut ElabEnv, name: &str, ty: &str, lhs: &str, rhs: &str) {
    let observed = format!("{name}_observed");
    let expected = format!("{name}_expected");
    let source = format!("const {observed} : {ty} = {lhs}\nconst {expected} : {ty} = {rhs}");
    env.elaborate_file(&source)
        .unwrap_or_else(|err| panic!("{name}: {err:?}"));
    let mut store = EvalStore::for_prelude(&env.prelude_env);
    store
        .num_values
        .insert(env.class_env.record_nil_val_id, EvalVal::Int(0));
    let mut value = |binding: &str| {
        let Some(Decl::Transparent { body, .. }) = env.env.lookup(env.globals[binding]) else {
            panic!("{binding} did not elaborate to a transparent body");
        };
        eval(&[], body, &env.env, &mut store)
    };
    let lhs = value(&observed);
    let rhs = value(&expected);
    assert!(
        same_ground(store.checked_nat_ids().unwrap(), &lhs, &rhs),
        "{name}: got {lhs:?}, expected {rhs:?}"
    );
}

fn read(head: usize, body: usize, input: &[u8]) -> String {
    format!(
        "read_request (MkAllowance {} {}) {}",
        nat(head),
        nat(body),
        wire(input)
    )
}

fn expect_read(env: &mut ElabEnv, name: &str, h: usize, b: usize, input: &[u8], outcome: &str) {
    row(env, name, "ReadOutcome", &read(h, b, input), outcome);
}

/// Durable invariant. MEASURED: complete request and exact suffix, plus paired
/// one-octet-short head/body outcomes. CLAIMED: the two budgets are independent.
/// THE GAP: these examples are not a proof for all canonical prefixes.
#[test]
fn exact_body_and_head_allowances_leave_the_pipeline_suffix() {
    check_rows(|env| {
        env.elaborate_file(ONE_FIELD_CLIENT)
            .expect("open one-field round trip");
        env.elaborate_file(COMPLETION_CLIENTS)
            .expect("open completion laws with the chapter signatures");
        let head = b"PUT /x HTTP/1.1\r\ncontent-length: 5\r\n\r\n";
        let next = b"GET / HTTP/1.1\r\n\r\n";
        let input = [head.as_slice(), b"hello", next].concat();
        let request = format!(
            "(MkRequest {} {} {} {})",
            wire(b"PUT"),
            wire(b"/x"),
            fields(&[(b"content-length", b"5")]),
            wire(b"hello")
        );
        let good = format!("ReadRequest {request} {}", wire(next));
        expect_read(env, "exact_budget", head.len(), 5, &input, &good);
        row(
            env,
            "head_excludes_body",
            "List Octet",
            &format!("render_head {request}"),
            &wire(head),
        );
        row(
            env,
            "request_appends_body",
            "List Octet",
            &format!("render_request {request}"),
            &wire(&[head.as_slice(), b"hello"].concat()),
        );
        let cut = &head[..head.len() - 1];
        expect_read(
            env,
            "may_wait_for_final_lf",
            head.len(),
            5,
            cut,
            "ReadIncomplete",
        );
        expect_read(
            env,
            "head_exhaustion_first",
            cut.len(),
            5,
            cut,
            "ReadRefused RefusedHeadTooLarge",
        );
        expect_read(
            env,
            "no_body_read_on_refusal",
            head.len(),
            4,
            head,
            "ReadRefused RefusedBodyTooLarge",
        );
        expect_read(
            env,
            "short_body",
            head.len(),
            5,
            &[head.as_slice(), b"hel"].concat(),
            "ReadIncomplete",
        );
    });
}

/// Durable invariant. MEASURED: paired accepted/refused grammar and framing
/// observations. CLAIMED: neither name delimiters nor malformed declarations
/// are interpreted as valid input. THE GAP: these sample particular branches.
#[test]
fn grammar_and_length_agreement_are_observed_before_the_body_budget() {
    check_rows(|env| {
        let good = format!(
            "ReadRequest (MkRequest {} {} {} {}) {}",
            wire(b"GET"),
            wire(b"/"),
            fields(&[(b"X-Tag", b"")]),
            wire(b""),
            wire(b"")
        );
        expect_read(
            env,
            "empty_value",
            64,
            0,
            b"GET / HTTP/1.1\r\nX-Tag:\t \r\n\r\n",
            &good,
        );
        expect_read(
            env,
            "not_a_token",
            64,
            0,
            b"GET / HTTP/1.1\r\nX(Tag:\t \r\n\r\n",
            "ReadRefused RefusedMalformed",
        );
        expect_read(
            env,
            "bad_version_prefix",
            64,
            0,
            b"GET / HTTZ",
            "ReadRefused RefusedMalformed",
        );
        expect_read(
            env,
            "strict_version_prefix",
            64,
            0,
            b"GET / HTTP",
            "ReadIncomplete",
        );
        let zero = format!(
            "ReadRequest (MkRequest {} {} {} {}) {}",
            wire(b"GET"),
            wire(b"/"),
            fields(&[(b"Content-Length", b"00"), (b"CONTENT-LENGTH", b"0")]),
            wire(b""),
            wire(b"!")
        );
        expect_read(
            env,
            "zero_spellings_agree",
            128,
            0,
            b"GET / HTTP/1.1\r\nContent-Length: 00\r\nCONTENT-LENGTH: 0\r\n\r\n!",
            &zero,
        );
        expect_read(
            env,
            "oversize_but_valid",
            128,
            1024,
            b"PUT / HTTP/1.1\r\nContent-Length: 99999999999999999999\r\n\r\n",
            "ReadRefused RefusedBodyTooLarge",
        );
        expect_read(
            env,
            "syntax_after_saturation",
            128,
            1,
            b"PUT / HTTP/1.1\r\nContent-Length: 999999x\r\n\r\n",
            "ReadRefused RefusedMalformed",
        );
        expect_read(
            env,
            "saturated_lengths_can_disagree",
            128,
            1,
            b"PUT / HTTP/1.1\r\nContent-Length: 9999999\r\ncontent-length: 9999998\r\n\r\n",
            "ReadRefused RefusedMalformed",
        );
    });
}

/// Normative compatibility vector: response status, spelling, field order,
/// actual length and opaque payload are compared to independent exact bytes.
/// MEASURED: rendering and serialized observation on one body-bearing status.
/// CLAIMED: the input length is replaced. THE GAP: not the open response law.
#[test]
fn response_length_depends_on_the_serialized_body_octet_count() {
    check_rows(|env| {
        let response = format!(
            "MkResponse {} {} {} {}",
            nat(200),
            wire(b""),
            fields(&[
                (b"x-name", b"x"),
                (b"content-length", b"3"),
                (b"CONTENT-LENGTH", b"01")
            ]),
            wire(b"hello world!")
        );
        env.elaborate_file(&format!("const sample : Response = {response}\ntheorem sample_ok : response_ok sample = (Proved, (Proved, (Proved, Proved)))"))
            .expect("admitted response with untrusted input length");
        let expected = b"HTTP/1.1 200 \r\nx-name: x\r\nContent-Length: 12\r\n\r\nhello world!";
        row(
            env,
            "exact_response",
            "List Octet",
            "render_response sample sample_ok",
            &wire(expected),
        );
        row(
            env,
            "actual_length",
            "LengthDecl",
            "declared_response_length (render_response sample sample_ok)",
            &format!("LengthIs {}", nat(12)),
        );
        row(
            env,
            "zero_response_length",
            "LengthDecl",
            &format!(
                "declared_response_length {}",
                wire(b"HTTP/1.1 599 Reason\r\nContent-Length: 0\r\n\r\nignored suffix")
            ),
            "LengthIs Zero",
        );
        row(
            env,
            "duplicate_response_length",
            "LengthDecl",
            &format!(
                "declared_response_length {}",
                wire(b"HTTP/1.1 200 \r\nContent-Length: 1\r\nContent-Length: 1\r\n\r\nx")
            ),
            "LengthBad",
        );
    });
}

/// SOURCE: spec 75 §1.4, "Shared status replies" and "Status-reply
/// completion law"; APP-SERVICE-HTTP1-STATUS-REPLY.
/// PROMISE CLASS: the reply bytes are a normative compatibility vector (the
/// spec's own exact replies); the roster and refusal tables are the closed
/// sets spec 75 states, so a roster edit must update these rows.
/// MEASURED: each roster status and each refusal, with no fields and no
/// body, renders exactly `HTTP/1.1 <code> \r\nContent-Length: 0\r\n\r\n`;
/// the spec's two-field example and a reply with `json_fields` render
/// exactly; `(Proved, Proved)` is
/// refused as field evidence for the transfer-coding, bad-name and
/// leading-space variants of that same field list. `client_status_reply`
/// (in COMPLETION_CLIENTS) checks the defining equation for open terms.
/// CLAIMED: `status_code`, `refusal_status` and `status_reply` follow the
/// spec tables, and `reply_fields_ok` is exactly the field part of
/// `response_ok`.
/// THE GAP: the negative evidence rows show refusal, not which conjunct
/// refuses; the spec names the conjunct and the positive control differs
/// from each negative only in the one field.
#[test]
fn status_replies_follow_the_roster_and_refusal_tables() {
    check_rows(|env| {
        env.elaborate_file("theorem no_fields_ok : reply_fields_ok (Nil Field) = (Proved, Proved)")
            .expect("empty field list evidence");
        let empty = |code: u16| format!("HTTP/1.1 {code} \r\nContent-Length: 0\r\n\r\n");
        for (status, code) in [
            ("StatusOk", 200),
            ("StatusBadRequest", 400),
            ("StatusNotFound", 404),
            ("StatusConflict", 409),
            ("StatusContentTooLarge", 413),
            ("StatusHeaderFieldsTooLarge", 431),
            ("StatusInternalError", 500),
        ] {
            row(
                env,
                &format!("roster_{code}"),
                "List Octet",
                &format!("status_reply {status} (Nil Field) no_fields_ok (Nil Octet)"),
                &wire(empty(code).as_bytes()),
            );
        }
        for (refusal, code) in [
            ("RefusedMalformed", 400),
            ("RefusedHeadTooLarge", 431),
            ("RefusedBodyTooLarge", 413),
        ] {
            row(
                env,
                &format!("refusal_{code}"),
                "List Octet",
                &format!(
                    "status_reply (refusal_status {refusal}) (Nil Field) no_fields_ok (Nil Octet)"
                ),
                &wire(empty(code).as_bytes()),
            );
        }
        let evidence = |name: &str, first: (&[u8], &[u8]), second: &[u8]| {
            format!(
                "const {name}_fields : List Field = {}\n\
                 theorem {name}_ok : reply_fields_ok {name}_fields = (Proved, Proved)",
                fields(&[first, (second, b"99")])
            )
        };
        env.elaborate_file(&evidence("tagged", (b"X-Tag", b"v"), b"content-length"))
            .expect("the spec's admitted field list");
        row(
            env,
            "tagged_reply",
            "List Octet",
            &format!(
                "status_reply StatusOk tagged_fields tagged_ok {}",
                wire(b"{}")
            ),
            &wire(b"HTTP/1.1 200 \r\nX-Tag: v\r\nContent-Length: 2\r\n\r\n{}"),
        );
        row(
            env,
            "json_reply",
            "List Octet",
            &format!(
                "status_reply StatusOk json_fields json_fields_ok {}",
                wire(b"{}")
            ),
            &wire(
                b"HTTP/1.1 200 \r\nContent-Type: application/json\r\nContent-Length: 2\r\n\r\n{}",
            ),
        );
        for (name, first, second) in [
            (
                "transfer",
                (&b"X-Tag"[..], &b"v"[..]),
                &b"tRaNsFeR-EnCoDiNg"[..],
            ),
            ("bad_name", (b"X(Tag", b"v"), b"content-length"),
            ("leading_space", (b"X-Tag", b" v"), b"content-length"),
        ] {
            assert!(
                env.elaborate_file(&evidence(name, first, second)).is_err(),
                "{name}: (Proved, Proved) must not prove reply_fields_ok"
            );
        }
    });
}
