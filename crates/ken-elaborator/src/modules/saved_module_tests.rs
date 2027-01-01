//! SOURCE: `docs/program/issues/LANG-CHECK-LOADS-SAVED-MODULES.md`, part 1 as
//! ruled in `evt_5grgxa0m0t45a`; `spec/30-surface/33-declarations.md` §5.5.1 for
//! the use of instances.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Debug;
use std::path::{Path, PathBuf};

use ken_kernel::{declare_def, GlobalId, Level, Term};

use super::*;
use crate::modules::{ModuleState, Scope};

/// Every kind of declaration that a file unit can hold.
const BASE: &str = r#"pub data Color = Red | Green | Blue
pub data Tree a = Leaf | Node (Tree a) a (Tree a)
pub class Mark a { tag : Bool ; size : Int }
pub class Lawful a { same : (x : a) → Equal a x x }
instance Mark Int { tag = True ; size = 1 }
pub prop Seen (n : Nat) : Omega where { seen : Seen n }
pub fn seen_zero_is_true (n : Nat) : Bool = True
pub fn mix (x : Int) (y : Int) : Int = add_int x (add_int y y)
pub record Packet { field : Nat, on : Bool }
"#;
const RARE: &str = r#"import Base (Color, Tree, Mark, Lawful, mix)
import Base as B
module Inner {
  module Deep { pub fn three (x : Int) : Int = x }
  import Deep (three)
  pub fn two (x : Int) : Int = three x
  pub prop Inside (n : Nat) : Omega where { inside : Inside n }
}
import Inner (two)
export Base (Color, mix as blend)
infixr 5 <+>
pub fn <+> (x : Int) (y : Int) : Int = mix x y
pub const eight : Int = 1 <+> 2 <+> 3
pub const text : String = "a text"
pub const octets : Bytes = b"\x00a"
pub const half : Float = 0.5
pub const tenth : Decimal = 0.1d
pub const letter : Char = 'k'
pub const small : UInt16 = 7
pub fn uses_mark (x : Int) : Int where Mark Int = x
pub data Shade = Dark | Pale
pub data Box a = MkBox a
pub data Rose a = MkRose a (List (Rose a))
pub data Act = MkAct (Int →[Console] Int)
pub record Slot { inner : Color, count : Int }
pub class Sized a { bytes : a → Int }
class Hidden a { hint : Bool }
instance Mark Shade { tag = False ; size = 2 }
instance Mark (Box a) where Mark a { tag = True ; size = 3 }
class Plain a { }
derive Plain for Shade
instance Lawful Shade { same = \x. Refl }
instance Sized Color { bytes = \c. 1 }
prove wanted : Equal Nat Zero Zero
law Kept (Color) { keep : Top }
pub foreign outside : Color → Int = "outside" "fixture" pure
pub foreign inside : Int → Int = "inside" "fixture" [FS]
temporal response { not eventually (always wanted_event) }
pub fn even (n : Nat) : Bool = match n { Zero ↦ True ; Suc m ↦ odd m }
pub fn odd (n : Nat) : Bool = match n { Zero ↦ False ; Suc m ↦ even m }
pub fn needs (n : Nat) : Nat requires Equal Nat n n = n
pub fn calls (n : Nat) : Nat = needs n
pub theorem refl_nat (n : Nat) : Equal Nat n n = Refl
axiom taken : Equal Nat Zero Zero
pub proc says (x : Int) : Unit visits [Console] = MkUnit
def AnyNat = { x : Nat | Top }
fn copy (n : AnyNat) : { y : Nat | Equal Nat y n } = match n { Zero ↦ Zero ; Suc m ↦ Suc (copy m) }
proof again for even (n : Nat) : Equal Bool (even n) (even n) = Refl
"#;
const USER: &str = r#"
import Rare (Shade, Mark_instance_Shade, eight, even, needs, says)
import Rare as R
import Base (Color, Mark)
pub data Own = MkOwn Shade Color
instance Mark Own { tag = True ; size = 4 }
pub fn own (x : Int) : Int = add_int x eight
pub theorem even_again (n : Nat) : Equal Bool (even n) (even n) = Refl
pub fn calls_needs (n : Nat) : Nat = needs n
pub proc says_twice (x : Int) : Unit visits [Console] = says (own x)
"#;

struct Root(tempfile::TempDir);

impl Root {
    fn new(modules: &[(&str, &str)]) -> Self {
        let root = tempfile::tempdir().expect("a folder");
        for (module, text) in modules {
            std::fs::write(root.path().join(format!("{module}.ken")), text).expect("a module");
        }
        Self(root)
    }

    fn check(&self, program: &str, files: Option<SavedModules>) -> Result<ElabEnv, String> {
        check(self.0.path(), program, files)
    }
}

/// Check a program that imports modules, as `ken check` does.
fn check(root: &Path, program: &str, files: Option<SavedModules>) -> Result<ElabEnv, String> {
    let mut elab = ElabEnv::new().expect("the prelude");
    elab.module_state.saved_modules = files;
    match elab.elaborate_isolated_file_strict_v1(&[root.to_path_buf()], program) {
        Ok(_) => Ok(elab),
        Err(error) => Err(format!("{error:?}")),
    }
}

/// Check a program as `ken check` does when its folder holds `files`.
fn check_saved(root: &Path, program: &str, files: &Files) -> SavedRun {
    let roots = [root.to_path_buf()];
    let sources = Sources::read(
        &roots,
        Program::Isolated {
            text: program,
            literate: false,
        },
    );
    check_with_saved_modules(sources, files.clone(), |elab| {
        elab.elaborate_isolated_file_strict_v1(&roots, program)
    })
    .expect("the prelude")
}

type Files = BTreeMap<String, Vec<u8>>;

fn saved(elab: &ElabEnv) -> &SavedModules {
    elab.module_state
        .saved_modules
        .as_ref()
        .expect("saved modules")
}

/// The files of one run, as the next one gets them.
fn files(elab: &ElabEnv) -> Option<SavedModules> {
    assert!(saved(elab).unsaved.is_empty(), "{:?}", saved(elab).unsaved);
    Some(SavedModules {
        files: saved(elab).files.clone(),
        ..SavedModules::default()
    })
}

fn row<K: Debug, V: Debug>(entry: (K, V)) -> String {
    format!("{:?} -> {:?}", entry.0, entry.1)
}

fn sorted(rows: impl Iterator<Item = String>) -> Vec<String> {
    let mut rows: Vec<String> = rows.collect();
    rows.sort();
    rows
}

fn table<K: Debug, V: Debug>(table: &HashMap<K, V>) -> Vec<String> {
    sorted(table.iter().map(row))
}

/// A table whose values are tables.
fn nested<K: Debug, L: Debug, V: Debug>(outer: &HashMap<K, HashMap<L, V>>) -> Vec<String> {
    sorted(outer.iter().map(|(key, inner)| row((key, table(inner)))))
}

fn set<K: Debug>(set: &HashSet<K>) -> Vec<String> {
    sorted(set.iter().map(|key| format!("{key:?}")))
}

/// Every table of the environment, by name. The fields are listed one by one, so
/// a new one does not compile until it is compared here or left out with a
/// reason.
fn tables(elab: &ElabEnv) -> BTreeMap<&'static str, Vec<String>> {
    let ElabEnv {
        env: _, // compared by the kernel's own equality
        globals,
        obligation_holes,
        decl_owner,
        owner_ordinals,
        preconditions,
        num_values,
        fixities,
        fixity_spans,
        ctor_decl_spans,
        // No declaration of a package writes these three: elaboration gets them
        // as shared references.
        numeric_env: _,
        bytes_env: _,
        prelude_env: _,
        standard_operators,
        foreign_env,
        effect_rows,
        effect_rows_by_id,
        type_carried_rows,
        type_carried_rows_by_id,
        type_charged_args,
        type_charged_args_by_id,
        space_metadata,
        class_env,
        resolution_provenance,
        module_state,
        refinement_facts: _, // it holds nothing
    } = elab;
    let ModuleState {
        declaration_descriptions,
        source_names_by_id,
        minted_spellings,
        boundary_header,
        package_definitions,
        exports,
        prop_intros,
        inline_children,
        file_inline_paths,
        file_export_tables,
        file_export_ids,
        export_provenance,
        catalog_roots,
        module_path_owners,
        next_in_memory_unit,
        pre_source_open,
        loaded_units,
        loaded_unit_results,
        loaded_unit_dependencies,
        loaded_literate_units,
        active_imports,
        prelude_names,
        prelude_floor_ids,
        prelude_binding_names,
        constructor_members,
        private_ids,
        scoped_constructor_types,
        strict_builtin_names,
        catalog_roots_selected,
        package_home_ids,
        prelude_numbers,
        unit_numbers,
        instances_ahead,
        library_providers,
        library_names,
        root_export_ids,
        root_scope,
        // Only the fences of an entry read these, and an entry is never loaded
        // from a file.
        loaded_unit_scopes: _,
        saved_modules: _,
        row_journal: _,
    } = module_state;
    let Scope {
        bindings,
        binding_ids,
        qualified_ids,
        constructor_members: scope_constructors,
        ..
    } = root_scope;
    let provenance = export_provenance.iter().map(|(path, provenance)| {
        let ExportProvenance {
            inline_paths,
            file_root,
            member_ids,
        } = provenance;
        row((path, (set(inline_paths), file_root, nested(member_ids))))
    });
    let mut all = BTreeMap::from([
        ("names", table(globals)),
        ("obligation holes", vec![format!("{obligation_holes:?}")]),
        ("owners", sorted(decl_owner.iter().map(row))),
        ("owner ordinals", table(owner_ordinals)),
        ("preconditions", table(preconditions)),
        ("literal values", table(num_values)),
        ("fixities", table(fixities)),
        ("fixity spans", table(fixity_spans)),
        ("constructor spans", table(ctor_decl_spans)),
        ("standard operators", table(standard_operators)),
        ("foreign bindings", table(&foreign_env.bindings)),
        ("foreign rows", table(&foreign_env.io_effect_rows)),
        ("effect rows", table(effect_rows)),
        ("effect rows by number", table(effect_rows_by_id)),
        ("carried rows", table(type_carried_rows)),
        ("carried rows by number", table(type_carried_rows_by_id)),
        ("charged arguments", table(type_charged_args)),
        (
            "charged arguments by number",
            table(type_charged_args_by_id),
        ),
        ("spaces", table(&space_metadata.initial_states)),
        (
            "instance uses",
            resolution_provenance
                .iter()
                .map(|u| format!("{u:?}"))
                .collect(),
        ),
        ("descriptions", table(declaration_descriptions)),
        ("source names", table(source_names_by_id)),
        ("minted names", table(minted_spellings)),
        ("boundary", vec![format!("{boundary_header:?}")]),
        ("package definitions", set(package_definitions)),
        ("public names", nested(exports)),
        ("prop introductions", table(prop_intros)),
        (
            "inline children",
            sorted(inline_children.iter().map(|(p, c)| row((p, set(c))))),
        ),
        (
            "inline paths",
            sorted(file_inline_paths.iter().map(|(p, c)| row((p, set(c))))),
        ),
        (
            "public names of files",
            sorted(file_export_tables.iter().map(|(p, t)| row((p, nested(t))))),
        ),
        (
            "public numbers of files",
            sorted(file_export_ids.iter().map(|(p, t)| row((p, nested(t))))),
        ),
        ("provenance of names", sorted(provenance)),
        ("path owners", table(module_path_owners)),
        ("units", table(loaded_units)),
        ("results", table(loaded_unit_results)),
        ("imports", table(loaded_unit_dependencies)),
        ("literate sources", table(loaded_literate_units)),
        ("constructors", nested(constructor_members)),
        ("package homes", table(package_home_ids)),
        ("numbers of units", table(unit_numbers)),
        ("instances ahead", set(instances_ahead)),
        ("library providers", table(library_providers)),
        ("names of libraries", table(library_names)),
        (
            "public numbers of the program",
            sorted(root_export_ids.iter().map(|(unit, ids)| row((unit, table(ids))))),
        ),
        ("names of the program", table(bindings)),
        ("numbers of the program", table(binding_ids)),
        ("qualified numbers of the program", table(qualified_ids)),
        ("constructors of the program", nested(scope_constructors)),
        (
            "prelude",
            [
                set(prelude_names),
                table(prelude_floor_ids),
                set(prelude_binding_names),
                set(private_ids),
                set(scoped_constructor_types),
                set(strict_builtin_names),
            ]
            .concat(),
        ),
        (
            "state of the run",
            vec![format!(
                "{catalog_roots:?} {next_in_memory_unit} {pre_source_open} {active_imports:?} \
             {catalog_roots_selected} {prelude_numbers}"
            )],
        ),
    ]);
    all.extend(crate::classes::tables(class_env));
    all
}

fn assert_same(loaded: &ElabEnv, source: &ElabEnv) {
    let (loaded_tables, source_tables) = (tables(loaded), tables(source));
    for (name, expected) in &source_tables {
        let found = &loaded_tables[name];
        let missing: Vec<_> = expected
            .iter()
            .filter(|r| !found.contains(r))
            .take(3)
            .collect();
        let added: Vec<_> = found
            .iter()
            .filter(|r| !expected.contains(r))
            .take(3)
            .collect();
        assert!(
            found == expected,
            "{name}: missing {missing:#?}, added {added:#?}"
        );
    }
    for (found, expected) in loaded.env.decls().zip(source.env.decls()) {
        assert_eq!(found, expected);
    }
    // The declarations, and what the kernel derives from them.
    assert!(loaded.env == source.env, "the kernel's environments differ");
}

/// MEASURED: a program is checked from source and then from the files of that
/// run. Every imported module comes from its file, and the two environments are
/// equal: the kernel's by its own equality, the tables entry by entry.
/// CLAIMED: whatever reads the environment later gets the same from a loaded
/// module, declaration numbers included.
/// THE GAP: the scopes of loaded modules are not restored; only the fences of an
/// entry read them. Promise class: durable invariant.
fn assert_loads_as_source(root: &Path, program: &str) -> (ElabEnv, ElabEnv) {
    let source = check(root, program, Some(SavedModules::default())).expect("from source");
    let loaded = check(root, program, files(&source)).expect("from the files");
    assert!(
        saved(&loaded).refused.is_empty(),
        "{:?}",
        saved(&loaded).refused
    );
    let mut from_file = saved(&loaded).loaded.clone();
    from_file.sort();
    assert_eq!(
        from_file,
        saved(&source).files.keys().cloned().collect::<Vec<_>>()
    );
    assert_eq!(from_file.len(), source.module_state.loaded_units.len());
    assert_same(&loaded, &source);
    (source, loaded)
}

const PROGRAM: &str = "import User (own)\nimport User as U\nfn a (x : Int) : Int = own x\n";

fn rare_root() -> Root {
    Root::new(&[("Base", BASE), ("Rare", RARE), ("User", USER)])
}

#[test]
fn every_kind_of_declaration_loads_as_from_source() {
    let root = rare_root();
    let (source, _) = assert_loads_as_source(root.0.path(), PROGRAM);
    // The catalog leaves many tables empty, and an empty table is always equal.
    // This program must fill each table that a file holds.
    let prelude = tables(&ElabEnv::new().expect("the prelude"));
    let same: Vec<_> = tables(&source)
        .into_iter()
        .filter(|(name, rows)| prelude[name] == *rows)
        .map(|(name, _)| name)
        .collect();
    assert_eq!(
        same,
        [
            "boundary",
            // A module that imports a library is not saved.
            "constructors of libraries",
            // Only a build with a library loads a module ahead of its import.
            "instances ahead",
            "library providers",
            "literate sources",
            "names of libraries",
            "package homes",
            "prelude",
            "spaces",
            "standard operators",
            "state of the registry",
        ],
    );
}

/// What saving is for must not change what is checked: a run that writes files
/// gives the environment of a run that does not.
#[test]
fn writing_the_files_changes_nothing() {
    let root = rare_root();
    let plain = root.check(PROGRAM, None).expect("without files");
    let writing = root
        .check(PROGRAM, Some(SavedModules::default()))
        .expect("with files");
    assert_same(&writing, &plain);
}

/// MEASURED: a module is saved alone and after another one; its file has the same
/// octets. CLAIMED: a file can be used by a program that loads other modules,
/// which is what a key over the module and its imports takes for granted. THE
/// GAP: the modules here are small; `cat_programs` has those of two programs.
/// Promise class: durable invariant.
#[test]
fn a_file_does_not_depend_on_what_else_was_loaded() {
    // Each of the two gives `Base`'s class an instance, and with it an entry in
    // the same row of the charged arguments.
    let other = "import Base (Mark)\npub data Else = MkElse\ninstance Mark Else { tag = True ; size = 9 }\n";
    let own = "import Base (Mark, mix)\npub data Own = MkOwn\ninstance Mark Own { tag = True ; size = mix 1 2 }\n";
    let root = Root::new(&[("Base", BASE), ("Own", own), ("Other", other)]);
    let alone = root
        .check("import Own\n", Some(SavedModules::default()))
        .expect("alone");
    let after = root.check("import Other\nimport Own\n", Some(SavedModules::default()));
    let after = after.expect("after the other module");
    assert_ne!(
        alone.module_state.unit_numbers["Own"],
        after.module_state.unit_numbers["Own"],
    );
    assert_eq!(saved(&alone).files["Own"], saved(&after).files["Own"]);
}

/// `33 §5.5.1`: a file unit without a boundary may use the instances of a sole
/// provider. Whether there is one depends on the program, so the file lists the
/// uses and the loader asks the rule again.
#[test]
fn an_instance_is_used_where_the_rule_admits_it_from_source() {
    let root = Root::new(&[
        ("P", "pub class Mark a { tag : Bool }\ninstance Mark Int { tag = True }\n"),
        ("Q", "pub class Sign a { sig : Bool }\ninstance Sign Int { sig = True }\npub fn two (x : Int) : Int = x\n"),
        ("M", "import P (Mark)\npub fn used (x : Int) : Int where Mark Int = x\n"),
        // The instance of its own comes after the use, so the use is admitted.
        ("N", "import P (Mark)\npub fn used (x : Int) : Int where Mark Int = x\npub data Own = MkOwn\ninstance Mark Own { tag = True }\n"),
    ]);
    for user in ["M", "N"] {
        let accepted = format!("import {user} (used)\nimport Q (two)\n");
        let refused = format!("import Q (two)\nimport {user} (used)\n");
        let source = root
            .check(&accepted, Some(SavedModules::default()))
            .expect("the sole provider so far");
        assert_eq!(
            source.resolution_provenance.len(),
            1,
            "one use of an instance"
        );

        let loaded = root
            .check(&accepted, files(&source))
            .expect("from the files");
        assert!(
            saved(&loaded).refused.is_empty(),
            "{:?}",
            saved(&loaded).refused
        );
        assert_same(&loaded, &source);

        let from_source = root.check(&refused, None).err().expect("a second provider");
        assert!(
            from_source.starts_with("UnadmittedInstance"),
            "{from_source}"
        );
        // The file is not used, and the answer is the one from source.
        let run = check_saved(root.0.path(), &refused, &saved(&source).files);
        assert_eq!(run.ways, [Way::Needed, Way::Source]);
        assert_eq!(format!("{:?}", run.results.err().expect("it")), from_source);
    }
}

/// A unit that registers an instance of its own is a second provider for its later
/// uses. They stand on what the entry admits, and the file must not turn them
/// into uses of a sole provider.
#[test]
fn a_use_after_an_instance_of_its_own_needs_an_admitted_package() {
    let using = "import K (used)\nfn a (x : Int) : Int = used x\n";
    let root = Root::new(&[
        ("P", "pub class Mark a { tag : Bool }\ninstance Mark Int { tag = True }\n"),
        ("K", "import P (Mark)\npub data Own = MkOwn\ninstance Mark Own { tag = True }\npub fn used (x : Int) : Int where Mark Int = x\n"),
        ("Admits", &format!("program\nadmits P\ncapabilities FS FullAccess\n{using}")),
        ("Silent", using),
    ]);
    let enter = |entry: &str, files: Option<SavedModules>| {
        let mut elab = ElabEnv::new().expect("the prelude");
        elab.module_state.saved_modules = files;
        let roots = [root.0.path().to_path_buf()];
        match elab.elaborate_module_from_roots_v1(&roots, entry) {
            Ok(_) => Ok(elab),
            Err(error) => Err(format!("{error:?}")),
        }
    };
    let source = enter("Admits", Some(SavedModules::default())).expect("`P` is admitted");
    let loaded = enter("Admits", files(&source)).expect("from the files");
    assert_eq!(
        saved(&loaded).loaded,
        ["P", "K"],
        "the entry comes from source"
    );
    assert_same(&loaded, &source);

    let from_source = enter("Silent", None).err().expect("`P` is not admitted");
    assert!(
        from_source.starts_with("UnadmittedInstance"),
        "{from_source}"
    );
    let refused = enter("Silent", files(&source)).err().expect("the loader");
    assert!(refused.contains("is not admitted here"), "{refused}");
    let roots = [root.0.path().to_path_buf()];
    let run = check_with_saved_modules(
        Sources::read(&roots, Program::Unit("Silent")),
        saved(&source).files.clone(),
        |elab| elab.elaborate_module_from_roots_v1(&roots, "Silent"),
    );
    let run = run.expect("the prelude");
    assert_eq!(run.ways, [Way::Needed, Way::Source]);
    assert_eq!(format!("{:?}", run.results.err().expect("it")), from_source);
}

/// The files of `source`, the one of `module` changed as `forge` says.
fn forged(source: &ElabEnv, module: &str, forge: impl FnOnce(&mut File, &ElabEnv)) -> Files {
    let state = &source.module_state;
    let numbers = Numbers {
        prelude: state.prelude_numbers,
        own: state.unit_numbers[module],
        imports: reached_modules(source, &state.loaded_unit_dependencies[module])
            .expect("its imports"),
    };
    let mut from = In::new(&saved(source).files[module], &numbers);
    let count = u32::get(&mut from).expect("a count");
    let mut file = File::get(&mut from).expect("a file");
    forge(&mut file, source);
    let mut out = Out::new(&numbers);
    count.put(&mut out);
    file.put(&mut out);
    let mut files = saved(source).files.clone();
    files.insert(module.into(), out.finish().expect("a forged file"));
    files
}

/// Change the file of `module` as `forge` says and load the program with it.
/// The file must be refused for `reason`. The program is then checked from
/// source, and nothing of the files is left.
fn assert_refused(module: &str, reason: &str, forge: impl FnOnce(&mut File, &ElabEnv)) {
    let root = rare_root();
    let source = root
        .check(PROGRAM, Some(SavedModules::default()))
        .expect("from source");
    let forged = forged(&source, module, forge);
    assert_file_refused(&root, &source, forged, reason);
}

fn assert_file_refused(root: &Root, source: &ElabEnv, forged: Files, reason: &str) {
    let all = SavedModules {
        files: forged.clone(),
        ..SavedModules::default()
    };
    let refused = root.check(PROGRAM, Some(all)).err().expect("a refusal");
    assert!(
        refused.contains(reason),
        "{reason:?} expected, found {refused:?}"
    );
    let run = check_saved(root.0.path(), PROGRAM, &forged);
    run.results.expect("the source is right");
    if run.ways == [Way::Needed] {
        // The program does not need the changed declaration, so the kernel was
        // not given it. `a_saved_module_cannot_make_the_kernel_admit_what_it_refuses`
        // has programs that do.
        return;
    }
    assert_eq!(run.ways.last(), Some(&Way::Source));
    assert_same(&run.elab, source);
    assert_eq!(
        saved(&run.elab).files,
        saved(source).files,
        "the files are written anew"
    );
}

/// The number of `name` and the place of its body in the steps.
fn body<'f>(file: &'f mut File, name: &str) -> (GlobalId, &'f mut Term) {
    let id = file.names[name];
    let mut bodies = file.steps.steps.iter_mut().flat_map(|step| match step {
        Step::Bodies(group) => group.iter_mut().collect(),
        _ => Vec::new(),
    });
    let (_, body) = bodies.find(|(of, _)| *of == id).expect("a definition");
    (id, body)
}

/// The kernel decides about every declaration, whatever the file says.
#[test]
fn a_false_declaration_is_refused() {
    const KERNEL: &str = "the kernel refuses it";
    assert_refused("Rare", KERNEL, |file, _| {
        // `Refl` at `True` is no proof of a statement about numbers.
        let (_, theorem) = body(file, "Rare.refl_nat");
        *theorem = Term::lam(Term::Type(Level::Zero), Term::var(0));
    });
    assert_refused("Rare", KERNEL, |file, source| {
        // A proof of `Bottom` that only calls itself.
        let (id, body) = body(file, "Rare.eight");
        *body = Term::const_(id, Vec::new());
        let place = file
            .steps
            .steps
            .iter()
            .position(|step| matches!(step, Step::Bodies(g) if g[0].0 == id));
        let stage = &mut file.steps.steps[place.expect("its body") - 1];
        let Step::Stage { ty, .. } = stage else {
            panic!("the type of `eight` stands before its body")
        };
        *ty = Term::const_(source.env.bottom_id(), Vec::new());
    });
    assert_refused("Rare", KERNEL, |file, _| {
        // A variable that is not bound.
        *body(file, "Rare.eight").1 = Term::var(3);
    });
    assert_refused(
        "Rare",
        "a literal of a type that has no such literal",
        |file, source| {
            let nat = source.prelude_env.nat_id;
            let literal = file.steps.steps.iter_mut().find_map(|step| match step {
                Step::Literal { ty, .. } => Some(ty),
                _ => None,
            });
            *literal.expect("a literal") = Term::indformer(nat, Vec::new());
        },
    );
    assert_refused("Rare", "a body before it has a type", |file, _| {
        let place = file
            .steps
            .steps
            .iter()
            .position(|step| matches!(step, Step::Bodies(_)));
        let bodies = file.steps.steps.remove(place.expect("a body"));
        file.steps.steps.insert(0, bodies);
    });
}

/// A definition whose body the file leaves out is an assumption. It must not
/// pass as a definition.
#[test]
fn a_definition_without_its_body_is_refused() {
    assert_refused("Rare", "has a type and no body", |file, _| {
        let id = file.names["Rare.refl_nat"];
        for step in &mut file.steps.steps {
            if let Step::Bodies(group) = step {
                group.retain(|(of, _)| *of != id);
            }
        }
        let empty = |step: &Step| matches!(step, Step::Bodies(group) if group.is_empty());
        file.steps.steps.retain(|step| !empty(step));
    });
}

/// The kernel would take a body for an assumption of another module, and the
/// assumption would be gone from the reports.
#[test]
fn a_body_for_the_assumption_of_another_module_is_refused() {
    assert_refused("User", "a body before it has a type", |file, source| {
        let outside = source.globals["Rare.outside"];
        let color = Term::indformer(source.globals["Base.Color"], Vec::new());
        let one = Term::lam(color, Term::IntLit(1.into()));
        let mut env = source.env.clone();
        admit_bodies(&mut env, &[(outside, one.clone())]).expect("the kernel takes it");
        file.steps.steps.push(Step::Bodies(vec![(outside, one)]));
    });
}

/// The reports take the assumptions of a module from its results, so one that no
/// result names would be missing there.
#[test]
fn an_assumption_that_no_result_names_is_refused() {
    assert_refused("Rare", "belongs to no result", |file, _| {
        let result = file
            .results
            .iter_mut()
            .find(|result| result.name == "Rare.taken");
        let result = result.expect("the axiom");
        result.def_id = file.names["Rare.refl_nat"];
        result.postulate_ids.clear();
    });
}

#[test]
fn numbers_that_do_not_add_up_are_refused() {
    assert_refused("Rare", "do not use the numbers", |file, _| {
        let ty = Term::ty(Level::Zero);
        let label = "one too many".into();
        file.steps.steps.push(Step::Postulate {
            label,
            level_params: Vec::new(),
            ty,
        });
    });
    assert_refused("Rare", "more numbers are left out", |file, _| {
        file.steps.steps.push(Step::Skip(u32::MAX));
    });
}

/// The tables say something about the declarations. Where the kernel has the
/// declaration, the loader compares the two.
#[test]
fn a_table_that_contradicts_the_declarations_is_refused() {
    assert_refused("Base", "not the constructors", |file, _| {
        let (color, tree) = (file.names["Base.Color"], file.names["Base.Tree"]);
        let constructors = file.constructors.remove(&color).expect("the colours");
        file.constructors.insert(tree, constructors);
    });
    assert_refused("Base", "not the type of these fields", |file, _| {
        file.named_fields[0].field_names.push("extra".into());
    });
    assert_refused(
        "Base",
        "not an instance of this class and head",
        |file, _| {
            let lawful = file.names["Base.Lawful"];
            let keys = std::mem::take(&mut file.instance_keys);
            file.instance_keys = keys
                .into_iter()
                .map(|((_, head), id)| ((lawful, head), id))
                .collect();
        },
    );
    assert_refused(
        "Base",
        "not an instance of this class and head",
        |file, source| {
            let nat = InstanceHeadKey::Global(source.prelude_env.nat_id);
            let keys = std::mem::take(&mut file.instance_keys);
            file.instance_keys = keys
                .into_iter()
                .map(|((class, _), id)| ((class, nat.clone()), id))
                .collect();
        },
    );
    assert_refused("Rare", "is not described", |file, _| {
        let eight = file.names["Rare.eight"];
        file.instance_names
            .insert(("Mark".into(), "Other".into()), eight);
    });
    assert_refused("Rare", "is already declared", |file, _| {
        let eight = file.names["Rare.eight"];
        file.names.insert("Base.mix".into(), eight);
    });
    assert_refused("Rare", "is a second instance", |file, source| {
        // The type of the instance and its key both say `Mark Int`, which
        // `Base` already has.
        let class = source.globals["Base.Mark"];
        let int = InstanceHeadKey::Global(source.numeric_env.int_id);
        let (_, first) = source
            .class_env
            .instances_by_id
            .iter()
            .find(|((of, head), _)| *of == class && *head == int)
            .expect("`Mark Int`");
        let (_, value) = source
            .env
            .transparent_body(first.instance_id)
            .expect("its value");
        let shade = file.names[&file.tables["Rare"]["Mark_instance_Shade"]];
        for step in &mut file.steps.steps {
            if let Step::Bodies(group) = step {
                for (id, body) in group.iter_mut().filter(|(id, _)| *id == shade) {
                    assert_eq!(*id, shade);
                    *body = value.clone();
                }
            }
        }
        let (_, ty) = source.env.const_type(first.instance_id).expect("its type");
        let old = source.env.const_type(shade).expect("its type").1;
        for step in &mut file.steps.steps {
            if let Step::Stage { ty: of, .. } = step {
                if *of == old {
                    *of = ty.clone();
                }
            }
        }
        let keys = std::mem::take(&mut file.instance_keys);
        file.instance_keys = keys
            .into_iter()
            .map(|(key, id)| {
                if id == shade {
                    ((class, int.clone()), id)
                } else {
                    (key, id)
                }
            })
            .collect();
    });
}

#[test]
fn octets_that_are_no_file_are_refused() {
    let root = rare_root();
    let source = root
        .check(PROGRAM, Some(SavedModules::default()))
        .expect("from source");
    let refused = |change: fn(&mut Vec<u8>), reason: &str| {
        let mut forged = saved(&source).files.clone();
        change(forged.get_mut("Rare").expect("a file"));
        assert_file_refused(&root, &source, forged, reason);
    };
    refused(|octets| drop(octets.pop()), "the file ends early");
    refused(|octets| octets.push(0), "1 octets are left over");
    refused(Vec::clear, "the file ends early");
}

/// The declarations that the run has are the ones that the source gives, with the
/// same numbers. Every table has the entries of all of them, also of those that
/// were left out. The answer is how many those are.
fn assert_agrees(run: &SavedRun, source: &ElabEnv) -> usize {
    assert_eq!(tables(&run.elab), tables(source));
    let mut declared = 0;
    for decl in run.elab.env.decls() {
        assert_eq!(Some(decl), source.env.lookup(decl.id()));
        declared += 1;
    }
    assert_eq!(run.elab.env.next_global_id(), source.env.next_global_id());
    // Nothing that is assumed is left out.
    assert_eq!(run.elab.env.trusted_base(), source.env.trusted_base());
    source.env.decls().count() - declared
}

/// MEASURED: programs that use every kind of declaration, once from source and
/// once with what they need of the files. The results are equal, and so is every
/// declaration that the second run has, the program's own among them. CLAIMED:
/// `ken check` gives the answer that it gives from source. THE GAP: other
/// programs; `cat_programs` has four of the examples. Promise class: durable
/// invariant.
#[test]
fn a_program_with_what_it_needs_gets_the_answer_from_source() {
    let root = rare_root();
    let path = root.0.path();
    for program in [
        PROGRAM,
        r#"import Rare (refl_nat, eight)
import Rare as R
fn a (x : Int) : Int = add_int x R.eight
pub theorem b (n : Nat) : Equal Nat n n = refl_nat n
"#,
        // The name under which `Rare` exports a function of `Base`.
        "import Rare (blend)\nfn a (x : Int) : Int = blend x x\n",
        r#"import Rare (blend, <+>)
import Rare as R
fn a (x : Int) : Int = blend x (x <+> R.eight) <+> R.blend 1 2
"#,
        r#"import Base (Mark, Color)
import Rare (Shade, calls)
pub data Own = MkOwn Shade
instance Mark Own { tag = True ; size = 1 }
fn a (c : Color) (n : Nat) : Nat = calls n
"#,
        r#"import Rare as R
import Base as B
fn a (x : R.Rose Int) : R.Rose Int = x
fn b (x : B.Packet) : Nat = x.field
fn c (x : Int) : Int = R.uses_mark x
"#,
    ] {
        let source = check_saved(path, program, &Files::new());
        let found = check_saved(path, program, &saved(&source.elab).files);
        assert!(source.results.is_ok(), "{program}: {:?}", source.results);
        assert_eq!(
            format!("{:?}", found.results),
            format!("{:?}", source.results),
            "{program}"
        );
        assert_eq!(found.ways, [Way::Needed], "{program}");
        assert!(assert_agrees(&found, &source.elab) > 0, "{program}");
    }
    // A program without imports has nothing to load.
    let run = check_saved(path, "fn a (x : Int) : Int = x\n", &Files::new());
    assert!(run.results.is_ok() && run.ways == [Way::Source]);
}

/// A run in which something was left out does not have the last word when it
/// refuses the program, or when it asked about what was left out.
#[test]
fn a_run_that_could_miss_something_is_repeated_with_everything() {
    let root = rare_root();
    let path = root.0.path();
    let wrong = format!("{PROGRAM}fn wrong (x : Int) : Bool = own x\n");
    let files = saved(&check_saved(path, PROGRAM, &Files::new()).elab)
        .files
        .clone();
    let source = check_saved(path, &wrong, &Files::new());
    let run = check_saved(path, &wrong, &files);
    assert_eq!(run.ways, [Way::Needed, Way::Whole]);
    let error = run.results.err().map(|error| format!("{error:?}"));
    assert!(error.is_some());
    assert_eq!(
        error,
        source.results.err().map(|error| format!("{error:?}"))
    );
    // The modules are right, and the next run finds their files.
    assert_eq!(saved(&source.elab).files, files);

    let ask = |name: &str| {
        let roots = [path.to_path_buf()];
        let program = Program::Isolated {
            text: PROGRAM,
            literate: false,
        };
        let sources = Sources::read(&roots, program);
        let run = check_with_saved_modules(sources, files.clone(), |elab| {
            let results = elab.elaborate_isolated_file_strict_v1(&roots, PROGRAM);
            // A place that takes a missing declaration for an ordinary "no".
            let _ = elab.env.transparent_body(elab.globals[name]);
            results
        });
        let run = run.expect("the prelude");
        assert!(run.results.is_ok());
        run.ways
    };
    assert_eq!(ask("Rare.eight"), [Way::Needed], "`own` needs it");
    assert_eq!(ask("Rare.refl_nat"), [Way::Needed, Way::Whole]);
}

/// SOURCE: the ruling `evt_5hpgt44c0jr19`, point 2; `33 §3.2.2`. MEASURED: the open
/// claims that a run with saved modules names, and the ones of a run from source.
/// The program needs neither `settled`, whose claim the kernel has a proof of, nor
/// `unsettled`, whose claim is open, so the second run leaves both out. CLAIMED: a
/// report is the same with saved modules, without a run that loads everything. THE
/// GAP: claims about one number each. Promise class: durable invariant.
#[test]
fn a_run_with_saved_modules_names_the_same_open_claims() {
    let claims = "pub fn used (x : Int) : Int = x
pub fn settled (x : Int) : Char = (32 : Int)
pub fn unsettled (x : Int) : Char = (55296 : Int)
";
    let root = Root::new(&[("Claims", claims)]);
    let program = "import Claims (used)\nfn own (x : Int) : Int = used x\n";
    let named = |run: &SavedRun| {
        let results = run.results.as_ref().expect("it is accepted");
        crate::render_open_obligations_of_run(&run.elab, results)
    };
    let source = check_saved(root.0.path(), program, &Files::new());
    let expected = named(&source);
    assert_eq!(expected.len(), 1, "{expected:?}");
    assert!(expected[0].starts_with("unknown Claims.unsettled.refinement."));

    let run = check_saved(root.0.path(), program, &saved(&source.elab).files);
    assert_eq!(named(&run), expected);
    assert!(!run.elab.env.asked_for_left_out(), "also not by the report");
    assert_eq!(run.ways, [Way::Needed]);
    assert!(assert_agrees(&run, &source.elab) >= 2, "both functions");
}

/// SOURCE: the ruling `evt_5grgxa0m0t45a`, section 3. The files here have the
/// right key and digest, as only the user's own compiler can write them. The
/// program names both declarations, so the kernel sees them. It would not see one
/// that nothing needs: that is left out, and the last lines show it.
#[test]
fn a_saved_module_cannot_make_the_kernel_admit_what_it_refuses() {
    let root = rare_root();
    let path = root.0.path();
    let using = "import Rare (refl_nat, eight)\nimport Rare as R\nfn a (x : Int) : Int = add_int x eight\npub theorem b (n : Nat) : Equal Nat n n = refl_nat n\n";
    let source = root
        .check(PROGRAM, Some(SavedModules::default()))
        .expect("from source");
    let answer = check_saved(path, using, &Files::new());
    let false_proof = forged(&source, "Rare", |file, _| {
        let (_, theorem) = body(file, "Rare.refl_nat");
        *theorem = Term::lam(Term::Type(Level::Zero), Term::var(0));
    });
    let endless = forged(&source, "Rare", |file, source| {
        let (id, body) = body(file, "Rare.eight");
        *body = Term::const_(id, Vec::new());
        let place = file.steps.steps.iter().position(
            |step| matches!(step, Step::Bodies(group) if group.iter().any(|(of, _)| *of == id)),
        );
        let stage = &mut file.steps.steps[place.expect("its body") - 1];
        let Step::Stage { ty, .. } = stage else {
            panic!("the type of `eight` stands before its body")
        };
        *ty = Term::const_(source.env.bottom_id(), Vec::new());
    });
    for files in [&false_proof, &endless] {
        let run = check_saved(path, using, files);
        assert_eq!(run.ways, [Way::Needed, Way::Source]);
        assert_agrees(&run, &answer.elab);
    }
    let unaware = check_saved(
        path,
        "import Rare (blend)\nfn a (x : Int) : Int = blend x x\n",
        &false_proof,
    );
    assert!(unaware.results.is_ok());
    assert_eq!(unaware.ways, [Way::Needed]);
}

/// SOURCE: AC-2 of the issue and section 4 of the ruling. A module's key changes
/// with its source, its path, and any module that it reaches.
#[test]
fn a_key_covers_the_source_and_every_import() {
    let keys = |root: &Root, program: &str| {
        let program = Program::Isolated {
            text: program,
            literate: false,
        };
        Sources::read(&[root.0.path().into()], program).keys()
    };
    let root = rare_root();
    let before = keys(&root, PROGRAM);
    assert_eq!(before.len(), 3);
    assert_eq!(
        before,
        keys(&rare_root(), PROGRAM),
        "it is not the folder's"
    );

    let changed = |module: &str, text: &str| {
        let text = format!("{text}-- a remark\n");
        std::fs::write(root.0.path().join(format!("{module}.ken")), text).expect("a module");
        let now = keys(&root, PROGRAM);
        std::fs::write(root.0.path().join(format!("{module}.ken")), {
            match module {
                "Base" => BASE,
                "Rare" => RARE,
                _ => USER,
            }
        })
        .expect("a module");
        let changed = now.iter().filter(|(module, key)| before[*module] != **key);
        changed
            .map(|(module, _)| module.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(changed("User", USER), ["User"]);
    assert_eq!(changed("Rare", RARE), ["Rare", "User"]);
    // `User` does not have to import it for that.
    assert_eq!(changed("Base", BASE), ["Base", "Rare", "User"]);

    // The same text under another name.
    let two = |text: &str| {
        let root = Root::new(&[
            ("A", "pub fn a (x : Int) : Int = x\n"),
            ("B", "pub fn b (x : Int) : Int = x\n"),
            ("C", text),
            ("D", text),
        ]);
        keys(&root, "import C\nimport D\n")
    };
    let both = two("import A\nimport B\n");
    assert_ne!(both["C"], both["D"]);

    // The same text as a literate file: without a fence it declares nothing.
    let root = Root::new(&[("A", "pub fn a (x : Int) : Int = x\n"), ("B", "import A\n")]);
    let plain = keys(&root, "import B\n");
    let file = |ending: &str| root.0.path().join(format!("A.{ending}"));
    std::fs::rename(file("ken"), file("ken.md")).expect("another ending");
    let literate = keys(&root, "import B\n");
    assert_ne!(plain["A"], literate["A"]);
    assert_ne!(plain["B"], literate["B"]);

    // What cannot be read or parsed has no key, and neither has its importer.
    let root = Root::new(&[
        ("A", "pub fn ("),
        ("B", "import A\n"),
        ("C", "import No\n"),
        ("D", "import E\n"),
        ("E", "import D\n"),
        ("F", ""),
    ]);
    let found = keys(&root, "import B\nimport C\nimport D\nimport F\n");
    assert_eq!(found.keys().collect::<Vec<_>>(), ["F"]);
}

/// SOURCE: AC-2 of the issue. A file is only the module of its own key, and only
/// as it was written.
#[test]
fn a_damaged_file_and_the_file_of_another_key_are_not_opened() {
    let root = rare_root();
    let program = Program::Isolated {
        text: PROGRAM,
        literate: false,
    };
    let keys = Sources::read(&[root.0.path().into()], program).keys();
    let (key, other) = (keys["Base"], keys["Rare"]);
    let octets = b"a module".to_vec();
    let file = key.seal(&octets);
    assert_eq!(key.open(&file), Some(octets));
    assert_eq!(other.open(&file), None);
    for at in 0..file.len() {
        let mut damaged = file.clone();
        damaged[at] ^= 1;
        assert_eq!(key.open(&damaged), None, "octet {at}");
        assert_eq!(key.open(&file[..at]), None, "cut at {at}");
    }
    // The key alone does not make a file: its digest covers the key too.
    let renamed = [&other.seal(b"")[..32], &file[32..]].concat();
    assert_eq!(other.open(&renamed), None);
}

/// SOURCE: `spec/40-runtime/49-library-artifact-contract.md` §6 for the library,
/// which stands in the place of a module. MEASURED: a program is checked twice
/// with the files of the run before; the module that imports the library is not
/// among them, and both answers are equal. CLAIMED: no file says something about
/// a library, which no key names. THE GAP: the library here is one definition,
/// installed as `import_libraries` does it, and the loader is not told of it, as a
/// native build does (`Sources::with_libraries`). Promise class: durable invariant.
#[test]
fn a_module_that_imports_a_library_is_not_saved() {
    let user = "import Library (step)\npub fn twice (x : Int) : Int = step (step x)\n";
    let other = "pub fn other (x : Int) : Int = add_int x 1\n";
    let program =
        "import Other (other)\nimport User (twice)\nfn a (x : Int) : Int = twice (other x)\n";
    let with_library = |root: &Root, files: &Files| {
        let roots = [root.0.path().to_path_buf()];
        let sources = Sources::read(
            &roots,
            Program::Isolated {
                text: program,
                literate: false,
            },
        );
        let run = check_with_saved_modules(sources, files.clone(), |elab| {
            let int = Term::const_(elab.numeric_env.int_id, Vec::new());
            let ty = Term::pi(int.clone(), int.clone());
            let step = declare_def(&mut elab.env, Vec::new(), ty, Term::lam(int, Term::var(0)));
            let step = step.expect("the identity");
            let unit = crate::modules::LibraryUnit {
                exports: vec![("step".to_string(), step, crate::ast::Fixity::DEFAULT)],
                ..Default::default()
            };
            crate::modules::install_library_unit(elab, "Library", unit)?;
            elab.elaborate_isolated_file_strict_v1(&roots, program)
        });
        run.expect("the prelude")
    };
    let answer = |run: &SavedRun| {
        assert!(run.results.is_ok(), "{:?}", run.results);
        format!("{:?}", run.results)
    };

    let root = Root::new(&[("User", user), ("Other", other)]);
    let first = with_library(&root, &Files::new());
    let files = saved(&first.elab).files.clone();
    assert_eq!(files.keys().collect::<Vec<_>>(), ["Other"]);
    let second = with_library(&root, &files);
    assert_eq!(second.ways, [Way::Needed]);
    assert_eq!(saved(&second.elab).loaded, ["Other"]);
    assert_eq!(answer(&second), answer(&first));
    assert_agrees(&second, &first.elab);

    // A source of the same name gives `User` a key and a file. The file is about
    // that source, and the loader does not take it for the library.
    let source = "pub fn step (x : Int) : Int = add_int x 1\n";
    let root = Root::new(&[("Library", source), ("User", user), ("Other", other)]);
    let of_source = check_saved(root.0.path(), program, &Files::new());
    let files = saved(&of_source.elab).files.clone();
    assert_eq!(files.len(), 3);
    let run = with_library(&root, &files);
    assert_eq!(run.ways, [Way::Needed, Way::Source]);
    assert_eq!(answer(&run), answer(&first));
    assert_same(&run.elab, &with_library(&root, &Files::new()).elab);
    assert!(!saved(&run.elab).files.contains_key("User"));
}

/// These read the catalog. The name of the module sends them to the CI lane that
/// has all of it.
mod cat_programs {
    use super::*;

    fn repository() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    /// `import M` for each module that one of the examples imports.
    fn imports_of(examples: &[&str]) -> Vec<String> {
        let mut imports = Vec::new();
        for example in examples {
            let path = repository().join(format!("examples/{example}/{example}.ken.md"));
            let text = std::fs::read_to_string(path).expect("an example");
            let extracted = crate::literate::extract_ken_md(&text).expect("its Ken text");
            let decls = crate::parser::parse_decls(&extracted.source).expect("its declarations");
            let mut found = Vec::new();
            crate::modules::imported_module_paths(&decls, "", &mut found);
            for (module, _, _) in found {
                let line = format!("import {module}\n");
                if !imports.contains(&line) {
                    imports.push(line);
                }
            }
        }
        imports
    }

    /// SOURCE: AC-1 of the issue. `text` is a literate program.
    fn assert_example(example: &str, wrong: Option<&str>) {
        let root = repository().join("catalog/packages");
        let path = repository().join(format!("examples/{example}/{example}.ken.md"));
        let text = std::fs::read_to_string(path).expect("an example");
        let run = |text: &str, files: &Files| {
            let roots = [root.clone()];
            let program = Program::Isolated {
                text,
                literate: true,
            };
            check_with_saved_modules(Sources::read(&roots, program), files.clone(), |elab| {
                elab.elaborate_isolated_ken_md_file_strict_v1(&roots, text)
            })
            .expect("the prelude")
        };
        let source = run(&text, &Files::new());
        let files = saved(&source.elab).files.clone();
        assert!(!files.is_empty() && source.results.is_ok());
        let found = run(&text, &files);
        assert_eq!(found.ways, [Way::Needed]);
        assert!(assert_agrees(&found, &source.elab) > files.len());
        assert_eq!(
            format!("{:?}", found.results),
            format!("{:?}", source.results)
        );
        if let Some(wrong) = wrong {
            let text = format!("{text}\n```ken\n{wrong}\n```\n");
            let source = run(&text, &Files::new());
            let found = run(&text, &files);
            assert_eq!(found.ways, [Way::Needed, Way::Whole]);
            assert!(source.results.is_err());
            assert_eq!(
                format!("{:?}", found.results),
                format!("{:?}", source.results)
            );
        }
    }

    /// The elaborator looks the standard operators up when it loads their home,
    /// whether the program has one of them or not.
    #[test]
    fn a_program_without_an_operator_can_load_the_standard_ones() {
        let root = repository().join("catalog/packages");
        let program = "import Core.Operators.Standard as S\nfn a (x : Int) : Int = x\n";
        let source = check_saved(&root, program, &Files::new());
        let found = check_saved(&root, program, &saved(&source.elab).files);
        assert!(source.results.is_ok() && found.results.is_ok());
        assert_eq!(found.ways, [Way::Needed]);
        assert!(!found.elab.standard_operators.is_empty());
        assert!(assert_agrees(&found, &source.elab) > 0);
    }

    #[test]
    fn wc_gets_the_answer_from_source() {
        assert_example("wc", Some("fn wrong (x : Int) : Bool = x"));
    }

    #[test]
    fn cp_gets_the_answer_from_source() {
        assert_example("cp", None);
    }

    #[test]
    fn pr_gets_the_answer_from_source() {
        assert_example("pr", None);
    }

    #[test]
    fn date_gets_the_answer_from_source() {
        assert_example("date", None);
    }

    #[test]
    fn the_imports_of_four_programs_load_as_from_source() {
        let program = imports_of(&["wc", "cp", "pr", "date"]).concat();
        assert_loads_as_source(&repository().join("catalog/packages"), &program);
    }

    /// MEASURED: the imports of two programs are saved in one order and in the
    /// opposite one; each file has the same octets. CLAIMED and promise class as for
    /// `a_file_does_not_depend_on_what_else_was_loaded`. THE GAP: a module of the
    /// catalog that is not imported here.
    #[test]
    fn their_files_do_not_depend_on_the_order_of_the_imports() {
        let catalog = repository().join("catalog/packages");
        let mut imports = imports_of(&["wc", "cp"]);
        let first =
            check(&catalog, &imports.concat(), Some(SavedModules::default())).expect("in order");
        imports.reverse();
        let last =
            check(&catalog, &imports.concat(), Some(SavedModules::default())).expect("reversed");
        assert_ne!(
            first.module_state.unit_numbers, last.module_state.unit_numbers,
            "the order must change the numbers",
        );
        assert_eq!(
            files(&first).map(|f| f.files),
            files(&last).map(|f| f.files)
        );
    }
}
