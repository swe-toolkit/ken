//! Checked readiness identities on the existing FSOp carrier (spec 38 §1.16).

use crate::{error::ElabError, ElabEnv};

fn checked(elab: &mut ElabEnv, declaration: &str) -> Result<(), ElabError> {
    elab.elaborate_decl(declaration)
        .map_err(|error| ElabError::Internal(format!("prelude readiness failed: {error}")))?;
    Ok(())
}

pub(super) fn register_types(elab: &mut ElabEnv) -> Result<(), ElabError> {
    for declaration in [
        "data ReadinessInterest = ReadableInterest | WritableInterest | PeerClosedInterest | ChildExitedInterest",
        "data ReadinessMode = LevelTriggered | EdgeTriggered | OneShot",
        "data ReadinessEvent = MemberReady UInt16 ReadinessInterest | MemberReleased UInt16",
        "data ReadinessOutcome = ReadinessReady ReadinessEvent (List ReadinessEvent) | ReadinessExpired",
    ] {
        checked(elab, declaration)?;
    }
    Ok(())
}

pub(super) fn register_operations(elab: &mut ElabEnv) -> Result<(), ElabError> {
    checked(
        elab,
        r#"
      proc private_readiness_after_acquire (a : Auth) (e : Type) (r : Type)
        (body : Resource ResourceKind.ReadinessSet -> HostIO a (ResourceBodyResult e r))
        (acquired : Result ResourceError (Resource ResourceKind.ReadinessSet))
        : HostIO a (Result ResourceError (ResourceBracketResult e r)) visits [FS] =
        match acquired {
          Err error |-> Ret (Coproduct (FSOp a) AmbientOp)
            (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp)
            (Result ResourceError (ResourceBracketResult e r))
            (Err ResourceError (ResourceBracketResult e r) error);
          Ok set |-> bind (Coproduct (FSOp a) AmbientOp)
            (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp)
            (ResourceBodyResult e r) (Result ResourceError (ResourceBracketResult e r))
            (body set)
            (\body_result. Vis (Coproduct (FSOp a) AmbientOp)
              (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp)
              (Result ResourceError (ResourceBracketResult e r))
              (InL (FSOp a) AmbientOp
                (PrivateBracketRelease a ResourceKind.ReadinessSet set))
              (\settled. Ret (Coproduct (FSOp a) AmbientOp)
                (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp)
                (Result ResourceError (ResourceBracketResult e r))
                (resource_settle_result_for ResourceError e r body_result settled)))
        }
    "#,
    )?;
    checked(
        elab,
        r#"
      proc with_readiness_set (a : Auth) (e : Type) (r : Type)
        (body : Resource ResourceKind.ReadinessSet -> HostIO a (ResourceBodyResult e r))
        : HostIO a (Result ResourceError (ResourceBracketResult e r)) visits [FS] =
        Vis (Coproduct (FSOp a) AmbientOp)
          (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp)
          (Result ResourceError (ResourceBracketResult e r))
          (InL (FSOp a) AmbientOp (PrivateReadinessOpen a))
          (\acquired. private_readiness_after_acquire a e r body acquired)
    "#,
    )?;
    for (name, kind, member, params, private_op, payload) in [
        ("readiness_register", "ReadinessSet", "set", "(kind : ResourceKind) (member : Resource kind) (interest : ReadinessInterest) (mode : ReadinessMode) (tag : UInt16)",
         "PrivateReadinessRegister a set kind member interest mode tag", "Unit"),
        ("readiness_deregister", "ReadinessSet", "set", "(tag : UInt16)", "PrivateReadinessDeregister a set tag", "Unit"),
        ("readiness_rearm", "ReadinessSet", "set", "(tag : UInt16)", "PrivateReadinessRearm a set tag", "Unit"),
        ("readiness_wait", "ReadinessSet", "set", "(deadline : Deadline)", "PrivateReadinessWait a set deadline", "ReadinessOutcome"),
    ] {
        checked(elab, &format!(r#"
          proc {name} (a : Auth) ({member} : Resource ResourceKind.{kind}) {params}
            : HostIO a (Result ResourceError {payload}) visits [FS] =
            Vis (Coproduct (FSOp a) AmbientOp)
              (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp)
              (Result ResourceError {payload}) (InL (FSOp a) AmbientOp ({private_op}))
              (\outcome. Ret (Coproduct (FSOp a) AmbientOp)
                (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp)
                (Result ResourceError {payload}) outcome)
        "#))?;
    }
    checked(
        elab,
        r#"
      proc private_event_counter_after_acquire (a : Auth) (e : Type) (r : Type)
        (body : Resource ResourceKind.EventCounter -> HostIO a (ResourceBodyResult e r))
        (acquired : Result ResourceError (Resource ResourceKind.EventCounter))
        : HostIO a (Result ResourceError (ResourceBracketResult e r)) visits [FS] =
        match acquired {
          Err error |-> Ret (Coproduct (FSOp a) AmbientOp)
            (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp)
            (Result ResourceError (ResourceBracketResult e r))
            (Err ResourceError (ResourceBracketResult e r) error);
          Ok counter |-> bind (Coproduct (FSOp a) AmbientOp)
            (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp)
            (ResourceBodyResult e r) (Result ResourceError (ResourceBracketResult e r))
            (body counter)
            (\body_result. Vis (Coproduct (FSOp a) AmbientOp)
              (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp)
              (Result ResourceError (ResourceBracketResult e r))
              (InL (FSOp a) AmbientOp
                (PrivateBracketRelease a ResourceKind.EventCounter counter))
              (\settled. Ret (Coproduct (FSOp a) AmbientOp)
                (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp)
                (Result ResourceError (ResourceBracketResult e r))
                (resource_settle_result_for ResourceError e r body_result settled)))
        }
    "#,
    )?;
    checked(
        elab,
        r#"
      proc with_event_counter (a : Auth) (e : Type) (r : Type)
        (body : Resource ResourceKind.EventCounter -> HostIO a (ResourceBodyResult e r))
        : HostIO a (Result ResourceError (ResourceBracketResult e r)) visits [FS] =
        Vis (Coproduct (FSOp a) AmbientOp)
          (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp)
          (Result ResourceError (ResourceBracketResult e r))
          (InL (FSOp a) AmbientOp (PrivateEventCounterOpen a))
          (\acquired. private_event_counter_after_acquire a e r body acquired)
    "#,
    )?;
    checked(
        elab,
        r#"
      proc private_monotonic_timer_after_acquire (a : Auth) (e : Type) (r : Type)
        (body : Resource ResourceKind.MonotonicTimer -> HostIO a (ResourceBodyResult e r))
        (acquired : Result ResourceError (Resource ResourceKind.MonotonicTimer))
        : HostIO a (Result ResourceError (ResourceBracketResult e r)) visits [FS] =
        match acquired {
          Err error |-> Ret (Coproduct (FSOp a) AmbientOp)
            (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp)
            (Result ResourceError (ResourceBracketResult e r))
            (Err ResourceError (ResourceBracketResult e r) error);
          Ok timer |-> bind (Coproduct (FSOp a) AmbientOp)
            (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp)
            (ResourceBodyResult e r) (Result ResourceError (ResourceBracketResult e r))
            (body timer)
            (\body_result. Vis (Coproduct (FSOp a) AmbientOp)
              (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp)
              (Result ResourceError (ResourceBracketResult e r))
              (InL (FSOp a) AmbientOp
                (PrivateBracketRelease a ResourceKind.MonotonicTimer timer))
              (\settled. Ret (Coproduct (FSOp a) AmbientOp)
                (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp)
                (Result ResourceError (ResourceBracketResult e r))
                (resource_settle_result_for ResourceError e r body_result settled)))
        }
    "#,
    )?;
    checked(
        elab,
        r#"
      proc with_monotonic_timer (a : Auth) (e : Type) (r : Type)
        (body : Resource ResourceKind.MonotonicTimer -> HostIO a (ResourceBodyResult e r))
        : HostIO a (Result ResourceError (ResourceBracketResult e r)) visits [FS] =
        Vis (Coproduct (FSOp a) AmbientOp)
          (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp)
          (Result ResourceError (ResourceBracketResult e r))
          (InL (FSOp a) AmbientOp (PrivateMonotonicTimerOpen a))
          (\acquired. private_monotonic_timer_after_acquire a e r body acquired)
    "#,
    )?;
    checked(
        elab,
        r#"
      proc private_signal_claim_after_acquire (a : Auth) (e : Type) (r : Type)
        (body : Resource ResourceKind.SignalClaim -> HostIO a (ResourceBodyResult e r))
        (acquired : Result ResourceError (Resource ResourceKind.SignalClaim))
        : HostIO a (Result ResourceError (ResourceBracketResult e r)) visits [FS] =
        match acquired {
          Err error |-> Ret (Coproduct (FSOp a) AmbientOp)
            (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp)
            (Result ResourceError (ResourceBracketResult e r))
            (Err ResourceError (ResourceBracketResult e r) error);
          Ok claim |-> bind (Coproduct (FSOp a) AmbientOp)
            (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp)
            (ResourceBodyResult e r) (Result ResourceError (ResourceBracketResult e r))
            (body claim)
            (\body_result. Vis (Coproduct (FSOp a) AmbientOp)
              (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp)
              (Result ResourceError (ResourceBracketResult e r))
              (InL (FSOp a) AmbientOp
                (PrivateBracketRelease a ResourceKind.SignalClaim claim))
              (\settled. Ret (Coproduct (FSOp a) AmbientOp)
                (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp)
                (Result ResourceError (ResourceBracketResult e r))
                (resource_settle_result_for ResourceError e r body_result settled)))
        }
    "#,
    )?;
    checked(
        elab,
        r#"
      proc with_signal_claim (a : Auth) (e : Type) (r : Type) (signals : List Signal)
        (body : Resource ResourceKind.SignalClaim -> HostIO a (ResourceBodyResult e r))
        : HostIO a (Result ResourceError (ResourceBracketResult e r)) visits [FS] =
        Vis (Coproduct (FSOp a) AmbientOp)
          (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp)
          (Result ResourceError (ResourceBracketResult e r))
          (InL (FSOp a) AmbientOp (PrivateSignalClaimOpen a signals))
          (\acquired. private_signal_claim_after_acquire a e r body acquired)
    "#,
    )?;
    for (name, kind, member, params, private_op, payload) in [
        ("event_counter_add", "EventCounter", "counter", "(amount : UInt64)",
         "PrivateEventCounterAdd a counter amount", "(Nonblocking Unit)"),
        ("event_counter_take", "EventCounter", "counter", "",
         "PrivateEventCounterTake a counter", "(Nonblocking UInt64)"),
        ("monotonic_timer_arm", "MonotonicTimer", "timer", "(first : Deadline) (period : Option Int)",
         "PrivateMonotonicTimerArm a timer first period", "Unit"),
        ("monotonic_timer_disarm", "MonotonicTimer", "timer", "",
         "PrivateMonotonicTimerDisarm a timer", "Unit"),
        ("monotonic_timer_take", "MonotonicTimer", "timer", "",
         "PrivateMonotonicTimerTake a timer", "(Nonblocking UInt64)"),
        ("signal_claim_take", "SignalClaim", "claim", "",
         "PrivateSignalClaimTake a claim", "(Nonblocking Signal)"),
    ] {
        checked(elab, &format!(r#"
          proc {name} (a : Auth) ({member} : Resource ResourceKind.{kind}) {params}
            : HostIO a (Result ResourceError {payload}) visits [FS] =
            Vis (Coproduct (FSOp a) AmbientOp)
              (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp)
              (Result ResourceError {payload}) (InL (FSOp a) AmbientOp ({private_op}))
              (\outcome. Ret (Coproduct (FSOp a) AmbientOp)
                (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp)
                (Result ResourceError {payload}) outcome)
        "#))?;
    }
    Ok(())
}
