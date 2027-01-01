//! What a program asks the host and what it is answered, in public words
//! (`99-host-model §3`).
//!
//! Everything here is an ordinary checked definition or theorem, and adds no
//! trusted entry. The Ken part stands in `host_model/*.ken`. Three pieces are
//! built as kernel terms: the recursion over the tree, the type that holds
//! the description of an operation, and the match over the file operations.

use crate::effects::run_tree::{declare_run_tree, declare_run_tree_bind, declare_told, TreeIds};
use crate::effects::state::{apply_all, ascribed, lam_chain, pi_chain, v};
use crate::error::ElabError;
use crate::ElabEnv;
use ken_kernel::subst::shift;
use ken_kernel::{declare_def, Term};

#[cfg(test)]
mod tests;

/// Declare the model after the operations and their wrappers, and answer the
/// names that the caller hides from source.
pub(super) fn register(elab: &mut ElabEnv) -> Result<Vec<String>, ElabError> {
    #[cfg(test)]
    tests::note_trust_before_the_model(elab);
    let before: std::collections::HashSet<String> = elab.globals.keys().cloned().collect();
    declare_tree_run(elab)?;
    elaborate(elab, "tree", include_str!("host_model/tree.ken"))?;
    elaborate(elab, "words", include_str!("host_model/words.ken"))?;
    let (ask, reply) = (elab.globals["HostRequest"], elab.globals["HostReply"]);
    let (told, constructor) =
        declare_told(&mut elab.env, ask, reply).map_err(ElabError::Internal)?;
    elab.globals.insert("PrivateTold".to_string(), told);
    elab.globals
        .insert("PrivateMkTold".to_string(), constructor);
    elaborate(
        elab,
        "operations",
        include_str!("host_model/operations.ken"),
    )?;
    declare_over_file_operations(elab, "private_fs_told", "private_told")?;
    elaborate(elab, "laws", include_str!("host_model/laws.ken"))?;
    #[cfg(test)]
    tests::run_in_private_scope(elab);
    let private = |name: &String| name.starts_with("private_") || name.starts_with("Private");
    Ok(elab
        .globals
        .keys()
        .filter(|name| !before.contains(*name) && private(name))
        .cloned()
        .collect())
}

fn elaborate(elab: &mut ElabEnv, part: &str, source: &str) -> Result<(), ElabError> {
    elab.elaborate_file(source)
        .map(drop)
        .map_err(|error| ElabError::Internal(format!("prelude host model, {part}: {error}")))
}

/// The run of a tree, and its law for `bind`.
fn declare_tree_run(elab: &mut ElabEnv) -> Result<(), ElabError> {
    let ids = TreeIds {
        itree: elab.globals["ITree"],
        prod: elab.globals["Prod"],
        mkprod: elab.globals["MkProd"],
    };
    let run_tree = declare_run_tree(&mut elab.env, ids).map_err(ElabError::Internal)?;
    elab.globals
        .insert("private_run_tree".to_string(), run_tree);
    elaborate(
        elab,
        "the rest of a run",
        "fn private_run_rest (e : Type) (resp : e → Type) (a : Type) (b : Type) (w : Type)
               (host : w → (op : e) → resp op) (after : w → e → w)
               (next : a → ITree e resp b) (ended : Prod a w) : Prod b w =
           match ended { MkProd value world ↦ private_run_tree e resp b w host after world (next value) }",
    )?;
    let run_rest = elab.globals["private_run_rest"];
    let bind = elab.globals["bind"];
    let law = declare_run_tree_bind(&mut elab.env, ids, bind, run_tree, run_rest)
        .map_err(ElabError::Internal)?;
    elab.globals
        .insert("private_run_tree_bind".to_string(), law);
    Ok(())
}

/// The file operations that the model describes. Every other one is `AskOther`.
const DESCRIBED: [&str; 6] = [
    "PrivateFsOpen",
    "PrivateBufferAllocate",
    "PrivateFsReadNext",
    "PrivateBufferFreeze",
    "PrivateFsHandleMetadata",
    "PrivateBracketRelease",
];

/// Declare `name` by one eliminator over the file operations.
///
/// `<prefix>_at parameters op` is its type at an operation. `<prefix>_other
/// parameters op` is its value at one that [`DESCRIBED`] does not list, and
/// `<prefix>_<operation> parameters arguments` at one that it lists. The first
/// parameter is the authority.
/// So no operation can be left out, and a new one is `AskOther` until somebody
/// describes it. The match is built here because its arms written in Ken cost more time
/// in every program than the rest of the model.
fn declare_over_file_operations(
    elab: &mut ElabEnv,
    name: &str,
    prefix: &str,
) -> Result<(), ElabError> {
    let internal = |message: String| ElabError::Internal(format!("prelude {name}: {message}"));
    let fs_op = elab.globals["FSOp"];
    let helper = |operation: &str| elab.globals[&format!("{prefix}_{operation}")];
    let (goal, other) = (helper("at"), helper("other"));
    let described = DESCRIBED.map(|operation| (elab.globals[operation], helper(operation)));

    // `goal : Π parameters (op : FSOp a). sort`.
    let mut domains = Vec::new();
    let mut sort = elab
        .env
        .const_type(goal)
        .ok_or_else(|| internal("the result has no type".into()))?
        .1;
    while !domains.last().is_some_and(|domain| {
        matches!(domain, Term::App(head, _)
            if matches!(head.as_ref(), Term::IndFormer { id, .. } if *id == fs_op))
    }) {
        let Term::Pi(domain, codomain) = sort else {
            return Err(internal("the result takes no operation".into()));
        };
        domains.push(*domain);
        sort = *codomain;
    }

    // The parameters, then the operation at the last position.
    let len = domains.len();
    let count = len - 1;
    let operation = Term::app(Term::indformer(fs_op, vec![]), v(len, 0));
    let at = |id, len: usize, arguments: &[Term]| {
        let parameters: Vec<Term> = (0..count).map(|index| v(len, index)).collect();
        apply_all(apply_all(Term::const_(id, vec![]), &parameters), arguments)
    };
    let constructors = elab
        .env
        .inductive(fs_op)
        .ok_or_else(|| internal("FSOp is no family".into()))?
        .constructors
        .clone();
    let methods = constructors
        .iter()
        .map(|constructor| {
            let len = len + constructor.args.len();
            // An argument's type knows the authority and the arguments before it.
            let fields: Vec<Term> = constructor
                .args
                .iter()
                .enumerate()
                .map(|(before, ty)| shift(ty, count as i64, before))
                .collect();
            let arguments: Vec<Term> = (count + 1..len).map(|index| v(len, index)).collect();
            let value = match described.iter().find(|(id, _)| *id == constructor.id) {
                Some((_, helper)) => at(*helper, len, &arguments),
                None => {
                    let head = Term::constructor(constructor.id, vec![]);
                    let op = apply_all(Term::app(head, v(len, 0)), &arguments);
                    at(other, len, &[op])
                }
            };
            lam_chain(&fields, value)
        })
        .collect();
    let motive = ascribed(
        Term::lam(operation.clone(), at(goal, len + 1, &[v(len + 1, len)])),
        Term::pi(operation, sort),
    );
    let elim = Term::Elim {
        fam: fs_op,
        level_args: vec![],
        params: vec![v(len, 0)],
        motive: Box::new(motive),
        methods,
        indices: vec![],
        scrut: Box::new(v(len, count)),
    };
    let ty = pi_chain(&domains, at(goal, len, &[v(len, count)]));
    let id = declare_def(&mut elab.env, vec![], ty, lam_chain(&domains, elim))
        .map_err(|error| internal(format!("{error:?}")))?;
    elab.globals.insert(name.to_string(), id);
    Ok(())
}
