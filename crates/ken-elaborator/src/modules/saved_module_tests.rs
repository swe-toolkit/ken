//! SOURCE: `docs/program/issues/LANG-CHECK-LOADS-SAVED-MODULES.md`, part 1 as
//! ruled in `evt_5grgxa0m0t45a`; `spec/30-surface/33-declarations.md` §5.5.1 for
//! the use of instances.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Debug;
use std::path::{Path, PathBuf};

use ken_kernel::{GlobalId, Level, Term};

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
            "literate sources",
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
        let from_files = root.check(&refused, files(&source)).err();
        assert_eq!(from_files.as_ref(), Some(&from_source));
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
        ("Admits", &format!("program\nadmits P\ncapabilities FS AFull\n{using}")),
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
    assert_eq!(enter("Silent", files(&source)).err(), Some(from_source));
}

/// Change the file of `module` as `forge` says and load the program with it.
/// The file must be refused for `reason`, and the run then gives the environment
/// that the source gives: nothing of the refused file is left.
fn assert_refused(module: &str, reason: &str, forge: impl FnOnce(&mut File, &ElabEnv)) {
    let root = rare_root();
    let source = root
        .check(PROGRAM, Some(SavedModules::default()))
        .expect("from source");
    let state = &source.module_state;
    let numbers = Numbers {
        prelude: state.prelude_numbers,
        own: state.unit_numbers[module],
        imports: reached_modules(&source, &state.loaded_unit_dependencies[module])
            .expect("its imports"),
    };
    let mut from = In::new(&saved(&source).files[module], &numbers);
    let count = u32::get(&mut from).expect("a count");
    let mut file = File::get(&mut from).expect("a file");
    forge(&mut file, &source);
    let mut out = Out::new(&numbers);
    count.put(&mut out);
    file.put(&mut out);
    let mut forged = files(&source).expect("files");
    forged
        .files
        .insert(module.into(), out.finish().expect("a forged file"));
    assert_file_refused(&root, &source, forged, module, reason);
}

fn assert_file_refused(
    root: &Root,
    source: &ElabEnv,
    forged: SavedModules,
    module: &str,
    reason: &str,
) {
    let run = root
        .check(PROGRAM, Some(forged))
        .expect("the source is right");
    let refused = &saved(&run).refused;
    assert_eq!(refused.len(), 1, "{refused:?}");
    assert_eq!(refused[0].0, module);
    assert!(
        refused[0].1.contains(reason),
        "{reason:?} expected, found {:?}",
        refused[0].1
    );
    assert_same(&run, source);
    assert_eq!(
        saved(&run).files,
        saved(source).files,
        "the file is written anew"
    );
}

/// The number of `name` and the place of its body in the steps.
fn body<'f>(file: &'f mut File, name: &str) -> (GlobalId, &'f mut Term) {
    let id = file.names[name];
    let mut bodies = file.steps.iter_mut().flat_map(|step| match step {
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
            .iter()
            .position(|step| matches!(step, Step::Bodies(g) if g[0].0 == id));
        let stage = &mut file.steps[place.expect("its body") - 1];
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
            let literal = file.steps.iter_mut().find_map(|step| match step {
                Step::Literal { ty, .. } => Some(ty),
                _ => None,
            });
            *literal.expect("a literal") = Term::indformer(nat, Vec::new());
        },
    );
    assert_refused("Rare", "a body before it has a type", |file, _| {
        let place = file
            .steps
            .iter()
            .position(|step| matches!(step, Step::Bodies(_)));
        let bodies = file.steps.remove(place.expect("a body"));
        file.steps.insert(0, bodies);
    });
}

/// A definition whose body the file leaves out is an assumption. It must not
/// pass as a definition.
#[test]
fn a_definition_without_its_body_is_refused() {
    assert_refused("Rare", "has a type and no body", |file, _| {
        let id = file.names["Rare.refl_nat"];
        for step in &mut file.steps {
            if let Step::Bodies(group) = step {
                group.retain(|(of, _)| *of != id);
            }
        }
        let empty = |step: &Step| matches!(step, Step::Bodies(group) if group.is_empty());
        file.steps.retain(|step| !empty(step));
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
        file.steps.push(Step::Bodies(vec![(outside, one)]));
    });
}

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
        file.steps.push(Step::Postulate {
            label,
            level_params: Vec::new(),
            ty,
        });
    });
    assert_refused("Rare", "more numbers are left out", |file, _| {
        file.steps.push(Step::Skip(u32::MAX));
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
        for step in &mut file.steps {
            if let Step::Bodies(group) = step {
                for (id, body) in group.iter_mut().filter(|(id, _)| *id == shade) {
                    assert_eq!(*id, shade);
                    *body = value.clone();
                }
            }
        }
        let (_, ty) = source.env.const_type(first.instance_id).expect("its type");
        let old = source.env.const_type(shade).expect("its type").1;
        for step in &mut file.steps {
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
        let mut forged = files(&source).expect("files");
        change(forged.files.get_mut("Rare").expect("a file"));
        assert_file_refused(&root, &source, forged, "Rare", reason);
    };
    refused(|octets| drop(octets.pop()), "the file ends early");
    refused(|octets| octets.push(0), "1 octets are left over");
    refused(Vec::clear, "the file ends early");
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
