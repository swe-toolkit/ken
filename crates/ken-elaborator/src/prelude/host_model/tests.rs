//! The host model where its private names still stand (`99-host-model §3.4`).
//!
//! A source program cannot name the operations, so the claims that do are made
//! here, while the prelude is being registered.

use std::cell::RefCell;
use std::sync::mpsc;

use super::{declare_over_file_operations, elaborate};
use crate::error::ElabError;
use crate::ElabEnv;
use ken_kernel::GlobalId;

type Claim = Box<dyn FnOnce(&mut ElabEnv)>;

thread_local! {
    static CLAIM: RefCell<Option<Claim>> = const { RefCell::new(None) };
    static TRUSTED_BEFORE: RefCell<Vec<GlobalId>> = const { RefCell::new(Vec::new()) };
}

/// Keep `trusted_base()` as it is before the first declaration of the model, for a
/// claim that waits.
pub(super) fn note_trust_before_the_model(elab: &ElabEnv) {
    if CLAIM.with(|claim| claim.borrow().is_some()) {
        TRUSTED_BEFORE.set(elab.env.trusted_base());
    }
}

pub(super) fn run_in_private_scope(elab: &mut ElabEnv) {
    if let Some(claim) = CLAIM.with(|claim| claim.borrow_mut().take()) {
        claim(elab);
    }
}

/// What `claim` answers at the point of the prelude at which the model is complete and
/// its private names are not yet hidden.
fn in_private_scope<T: 'static>(claim: impl FnOnce(&mut ElabEnv) -> T + 'static) -> T {
    let (send, receive) = mpsc::channel();
    CLAIM.with(|slot| {
        *slot.borrow_mut() = Some(Box::new(move |elab| {
            send.send(claim(elab))
                .expect("the test waits for the answer");
        }));
    });
    let _ = ElabEnv::new();
    receive
        .try_recv()
        .expect("the prelude registers the host model")
}

const WITNESS: &str = include_str!("witness.ken");

/// Declare the witness with `change` applied to its text, and answer the first
/// declaration that is refused.
fn witness(change: Option<(&'static str, &'static str)>) -> Result<(), (String, ElabError)> {
    let text = match change {
        Some((from, to)) => {
            assert_eq!(
                WITNESS.matches(from).count(),
                1,
                "the change finds its place: {from}"
            );
            WITNESS.replace(from, to)
        }
        None => WITNESS.to_string(),
    };
    in_private_scope(move |elab| {
        for (index, part) in text.split("-- MATCH ").enumerate() {
            let mut source = part;
            if index > 0 {
                let (line, rest) = part.split_once('\n').expect("a line names the match");
                let (name, prefix) = line.split_once(' ').expect("a name and a prefix");
                declare_over_file_operations(elab, name, prefix)
                    .map_err(|error| (name.to_string(), error))?;
                source = rest;
            }
            elaborate(elab, "witness", source)
                .map_err(|error| ("its source".to_string(), error))?;
        }
        Ok(())
    })
}

/// MEASURED: the kernel checks a host and the proof that it agrees, for every type of
/// worlds and every `says`, over every operation, from handles that carry their
/// numbers. CLAIMED: the premise `HostAgrees` of every theorem can be met, so
/// that no theorem holds because its premise is empty. THE GAP: that such
/// handles exist is a premise of the witness; the real host makes handles of its own.
#[test]
fn a_host_agrees_with_every_model() {
    witness(None).unwrap_or_else(|(place, error)| panic!("{place}: {error:?}"));
}

fn is_mismatch(error: &ElabError) -> bool {
    matches!(error, ElabError::Internal(text) if text.contains("type mismatch"))
}

/// MEASURED: the witness is refused with one change: it gives a handle of another number
/// for an opening, or the whole budget as the count of a read. CLAIMED: a
/// reply says which handle the host gave and how much it read. THE GAP: the
/// other parts of a reply go through the same descriptions, and are not changed
/// one by one.
#[test]
fn a_host_that_answers_otherwise_does_not_agree() {
    for (case, from, to) in [
        (
            "the number of a handle",
            "    (hold ResourceKind.FsHandle)\n    (says world (AskOpen (cap_number cap) path mode))\n\nfn",
            "    (λn. hold ResourceKind.FsHandle (Suc n))\n    (says world (AskOpen (cap_number cap) path mode))\n\nfn",
        ),
        (
            "the count of a read",
            "(TransferCount.PrivateTransferCount predecessor remaining)",
            "(TransferCount.PrivateTransferCount budget remaining)",
        ),
    ] {
        let (place, error) = witness(Some((from, to))).expect_err(case);
        assert!(is_mismatch(&error), "{case}, {place}: {error:?}");
    }
}

/// A bracket over a file that ends with `closing`, and the law of `withResource`
/// claimed of it with the proof of that law.
fn bracket_that_ends_with(closing: &str) -> Result<(), ElabError> {
    let source = format!(
        r#"
proc bracket_opened (a : Auth) (e : Type) (r : Type)
      (body : Resource ResourceKind.FsHandle → HostIO a (ResourceBodyResult e r))
      (got : Result FileError (Resource ResourceKind.FsHandle))
    : HostIO a (Result FileError (ResourceBracketResult e r)) visits [FS] =
  match got {{
    Err error ↦ Ret (private_op a) (private_resp a) (Result FileError (ResourceBracketResult e r)) (Err FileError (ResourceBracketResult e r) error);
    Ok resource ↦ bind (private_op a) (private_resp a) (ResourceBodyResult e r) (Result FileError (ResourceBracketResult e r)) (body resource) (λended. {closing})
  }}

proc bracket (a : Auth) (e : Type) (r : Type) (cap : Cap a) (path : Bytes) (mode : ResourceOpenMode)
      (body : Resource ResourceKind.FsHandle → HostIO a (ResourceBodyResult e r))
    : HostIO a (Result FileError (ResourceBracketResult e r)) visits [FS] =
  Vis (private_op a) (private_resp a) (Result FileError (ResourceBracketResult e r)) (private_fs_op a (PrivateFsOpen a cap path mode)) (λgot. bracket_opened a e r body got)

theorem bracket_law (a : Auth) (w : Type) (e : Type) (r : Type)
      (number : (k : ResourceKind) → Resource k → Nat) (cap_number : Cap a → Nat)
      (host : HostAnswers a w) (after : w → HostRequest → w)
      (says : w → (q : HostRequest) → HostReply q) (agrees : HostAgrees a w number cap_number host says)
      (cap : Cap a) (path : Bytes) (mode : ResourceOpenMode)
      (body : Resource ResourceKind.FsHandle → HostIO a (ResourceBodyResult e r))
      (world : w) (final : Prod (Result FileError (ResourceBracketResult e r)) w)
      (each : ResourceRun a w e r number cap_number host after says body (after world (AskOpen (cap_number cap) path mode)) final (says world (AskOpen (cap_number cap) path mode)))
    : Equal (Prod (Result FileError (ResourceBracketResult e r)) w)
        (run_host a w (Result FileError (ResourceBracketResult e r)) number cap_number host after world (bracket a e r cap path mode body)) final =
  run_host_with_resource a w e r number cap_number host after says agrees cap path mode body world final each
"#
    );
    in_private_scope(move |elab| elaborate(elab, "a bracket", &source))
}

/// MEASURED: the proof of the law of `withResource` is taken for a bracket written out
/// with the same release, and refused for one that answers as after a
/// release that went well and asks for none. CLAIMED: no law of a bracket holds
/// of one that leaves its handle open. THE GAP: the refusal is that of this
/// proof; that no other proof exists follows from the model that counts requests.
#[test]
fn the_law_of_a_bracket_needs_its_release() {
    bracket_that_ends_with("release_if_live a FileError e r ResourceKind.FsHandle resource ended")
        .expect("the bracket as it is");
    let error = bracket_that_ends_with(
        "Ret (private_op a) (private_resp a) (Result FileError (ResourceBracketResult e r)) (resource_settle_result_for FileError e r ended (Ok ResourceError Unit MkUnit))",
    )
    .expect_err("a bracket without its release");
    assert!(is_mismatch(&error), "{error:?}");
}

/// MEASURED: `trusted_base()` is the same before the first declaration of the model and
/// after the last. CLAIMED: the model adds no trust. THE GAP: none; what the
/// declarations mention was there before them.
#[test]
fn the_model_adds_no_trust() {
    let (before, after) = in_private_scope(|elab| (TRUSTED_BEFORE.take(), elab.env.trusted_base()));
    assert!(!before.is_empty(), "the trust before the model is noted");
    assert_eq!(before, after);
}
