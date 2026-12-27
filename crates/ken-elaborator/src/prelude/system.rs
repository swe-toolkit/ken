//! What the system says about itself and about this process (spec 38 §1.17).
//! The operations are on the existing FSOp carrier under their own effect-row
//! label, `System`. They take no capability and answer with an `IOError`.

use crate::{error::ElabError, ElabEnv};

fn checked(elab: &mut ElabEnv, declaration: &str) -> Result<(), ElabError> {
    elab.elaborate_decl(declaration)
        .map_err(|error| ElabError::Internal(format!("prelude system failed: {error}")))?;
    Ok(())
}

pub(super) fn register_types(elab: &mut ElabEnv) -> Result<(), ElabError> {
    for declaration in [
        "data SystemNames = MkSystemNames Bytes Bytes Bytes Bytes Bytes",
        "data SystemProcessors = MkSystemProcessors Int Int",
        "data ProcessIdentity = MkProcessIdentity Int Int Int Int (List Int)",
    ] {
        checked(elab, declaration)?;
    }
    Ok(())
}

pub(super) fn register_operations(elab: &mut ElabEnv) -> Result<(), ElabError> {
    for (name, answer, operation) in [
        ("system_names", "SystemNames", "PrivateSystemNames"),
        ("system_processors", "SystemProcessors", "PrivateSystemProcessors"),
        ("process_identity", "ProcessIdentity", "PrivateSystemIdentity"),
    ] {
        checked(
            elab,
            &format!(
                r#"
        proc {name} (a : Auth) : HostIO a (Result IOError {answer}) visits [System] =
          Vis (Coproduct (FSOp a) AmbientOp)
            (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp)
            (Result IOError {answer})
            (InL (FSOp a) AmbientOp ({operation} a))
            (\response. Ret (Coproduct (FSOp a) AmbientOp)
              (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp)
              (Result IOError {answer}) response)
    "#
            ),
        )?;
    }
    Ok(())
}
