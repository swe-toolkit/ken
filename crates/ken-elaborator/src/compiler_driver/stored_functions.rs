//! The last way for a program that is refused in every form: its stored functions become
//! data ([`crate::omega_erasure::with_stored_functions`]). What comes out is another
//! program, so it is admitted for itself, and goes through the same tries.
//!
//! What the user reads comes from the program as it was written. Only if the other one is
//! built does it take the place of the first. Otherwise the refusal stays the one of the
//! first.

use super::*;
use crate::omega_erasure::{stores_functions, with_stored_functions, Storing, WithStoredFunctions};

/// A program that stores functions, with what it takes to admit another form of it.
pub(super) struct StoringProgram(ElaboratedNativeProgramV1<()>);

/// What the compiler knows about the program's declarations.
fn storing<T>(
    env: &ElabEnv,
    libraries: &ImportedLibraries,
    main: GlobalId,
    ask: impl FnOnce(Storing<'_>) -> T,
) -> T {
    let of_libraries: BTreeSet<_> = libraries.ids().collect();
    // Those of the prelude that data can stand for have no function in a field.
    let of_prelude = &env.prelude_env.pre_source_names;
    ask(Storing {
        env: &env.env,
        main,
        of_library: &|id| libraries.gives(id) || of_libraries.contains(&id),
        of_compiler: &|id| of_prelude.contains_key(&id),
    })
}

impl StoringProgram {
    /// `None` for a program that stores no function.
    pub(super) fn of<E: std::borrow::Borrow<ElabEnv>>(
        program: &ElaboratedNativeProgramV1<E>,
    ) -> Option<Self> {
        let env: &ElabEnv = program.env.borrow();
        let main = match &program.selection {
            NativeMainSelection::Isolated => env.globals.get("main").copied(),
            NativeMainSelection::LoadedUnit(entry) => {
                let results = env.module_state.root_results_for_report(entry)?;
                let name = format!("{entry}.main");
                let main = results.iter().find(|result| result.name == name);
                main.map(|result| result.def_id)
            }
        }?;
        storing(env, &program.libraries, main, stores_functions).then(|| {
            Self(ElaboratedNativeProgramV1 {
                env: (),
                sources: program.sources.clone(),
                declarations: program.declarations.clone(),
                examples: program.examples.clone(),
                example_ids: program.example_ids.clone(),
                selection: program.selection.clone(),
                libraries: program.libraries.clone(),
            })
        })
    }

    /// The native build of `admitted` with its stored functions as data. `None` if there is
    /// no such form, or if it is refused too.
    pub(super) fn build<E: std::borrow::Borrow<ElabEnv>>(
        self,
        admitted: &AdmittedNativeProgram<E>,
    ) -> Option<BuildOutcome> {
        let env: &ElabEnv = admitted.env.borrow();
        let main = admitted.checked.main;
        let written = storing(env, &admitted.libraries, main, with_stored_functions)?;
        let body = written.main.clone();
        let program = self.0.within(with_declarations(env, written));
        let again = admit_native_program(&admitted.package_name, program, false, Some(body));
        let mut again = again.ok()?;
        again
            .open_obligation_reports
            .clone_from(&admitted.open_obligation_reports);
        again
            .resolution_report
            .clone_from(&admitted.resolution_report);
        with_way_back(|one| {
            let preparation = prepare_admitted_program(&again, one)?;
            let object = emit_native_program_object(&preparation)?;
            Ok(BuildOutcome::Object(preparation, Box::new(object)))
        })
        .ok()
    }
}

/// `env` with the declarations of `written`, and a name for each. No name in a source holds
/// a space.
fn with_declarations(env: &ElabEnv, written: WithStoredFunctions) -> ElabEnv {
    let mut all = env.clone();
    let names = crate::names_by_id(&env.globals);
    let mut named = BTreeSet::new();
    let mut name = |all: &mut ElabEnv, id: GlobalId, name: String| {
        named.insert(id);
        all.globals.insert(name, id);
    };
    for (new, old) in &written.forms {
        let old_name = names.get(old).cloned().unwrap_or_else(|| old.to_string());
        name(&mut all, *new, format!("{old_name} with stored functions"));
    }
    for (at, id) in written.functions.iter().enumerate() {
        name(&mut all, *id, format!("stored function {at}"));
    }
    let known = env.env.declarations().len();
    for (at, decl) in written.env.declarations()[known..].iter().enumerate() {
        if !named.contains(&decl.id()) {
            let owner = ("stored functions".to_string(), at as u32);
            all.decl_owner.insert(decl.id(), owner);
        }
    }
    all.env = written.env;
    all
}
