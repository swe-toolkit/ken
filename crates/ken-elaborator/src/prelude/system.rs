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
        "data UserAccount = MkUserAccount Bytes Int Int",
        "data GroupAccount = MkGroupAccount Bytes Int",
    ] {
        checked(elab, declaration)?;
    }
    Ok(())
}

pub(super) fn register_operations(elab: &mut ElabEnv) -> Result<(), ElabError> {
    // An account is asked for by its number or by its name, in one operation for
    // users and one for groups. The operand that is not used is 0 or empty.
    for (name, operand, answer, operation) in [
        ("system_names", "", "SystemNames", "PrivateSystemNames a"),
        ("system_processors", "", "SystemProcessors", "PrivateSystemProcessors a"),
        ("process_identity", "", "ProcessIdentity", "PrivateSystemIdentity a"),
        (
            "user_by_number",
            "(number : Int)",
            "(Option UserAccount)",
            r#"PrivateSystemUser a False number b"""#,
        ),
        (
            "user_by_name",
            "(name : Bytes)",
            "(Option UserAccount)",
            "PrivateSystemUser a True (0 : Int) name",
        ),
        (
            "group_by_number",
            "(number : Int)",
            "(Option GroupAccount)",
            r#"PrivateSystemGroup a False number b"""#,
        ),
        (
            "group_by_name",
            "(name : Bytes)",
            "(Option GroupAccount)",
            "PrivateSystemGroup a True (0 : Int) name",
        ),
        (
            "user_groups",
            "(name : Bytes)",
            "(Option (List Int))",
            "PrivateSystemUserGroups a name",
        ),
        ("niceness", "", "Int", "PrivateSystemNiceness a"),
    ] {
        checked(
            elab,
            &format!(
                r#"
        proc {name} (a : Auth) {operand} : HostIO a (Result IOError {answer}) visits [System] =
          Vis (Coproduct (FSOp a) AmbientOp)
            (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp)
            (Result IOError {answer})
            (InL (FSOp a) AmbientOp ({operation}))
            (\response. Ret (Coproduct (FSOp a) AmbientOp)
              (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp)
              (Result IOError {answer}) response)
    "#
            ),
        )?;
    }
    Ok(())
}
