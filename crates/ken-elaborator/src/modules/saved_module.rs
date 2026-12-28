//! A checked module, written as octets and loaded again
//! (`LANG-SAVED-MODULE-IN-MEMORY`).
//!
//! Loading a module gives the environment that elaborating it gives, down to the
//! number of each declaration, which messages print. So the file keeps the order
//! in which the declarations were numbered and every number that has none.
//!
//! The kernel admits each declaration again. It cannot check the tables beside
//! them: a file with a false name, effect row or body of the same type changes
//! what a program means. So a file is only for the executable and the user that
//! wrote it. It is not the compiled interface of `63-supply-chain.md` §2, which
//! comes from someone else.
//!
//! A run can leave out the declarations that its program does not need. They
//! keep their numbers and their entries in the tables, and the kernel notes when
//! it is asked about one (`GlobalEnv::leave_out`).

mod needed;
mod sources;

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use ken_kernel::check::{admit_bodies, declare_checked_string_literal};
use ken_kernel::{
    declare_inductive_try, declare_postulate, declare_primitive, env_mark, rollback_to_mark,
    stage_placeholders, Context, CtorSpec, Decl, GlobalId, InductiveSpec, LevelVar, PrimReduction,
    Term,
};

use super::octets::{octets_enum, octets_struct, In, Numbers, Octets, Out};
use super::{
    register_obligation_holes, scc_dependency_order, scc_membership, ExportProvenance,
    MintedSpelling, ProviderExportIds,
};
use crate::ast::{DefKeyword, Fixity};
use crate::classes::{ClassInfo, ClassKind, InstanceHeadKey, InstanceInfo, InstanceResolution};
use crate::effects::RowType;
use crate::elab::ElabResult;
use crate::error::Span;
use crate::resolve::RType;
use crate::saved_export::{closed_in, collect_heads, literal_octets, telescopes_closed, uses};
use crate::{ElabEnv, NumericLitVal};

pub(super) use needed::Needed;
pub use sources::{check_with_saved_modules, ModuleKey, Program, SavedRun, Sources, Way};

/// The saved modules of one run, kept in memory by their dotted path.
#[derive(Clone, Default)]
pub struct SavedModules {
    pub files: BTreeMap<String, Vec<u8>>,
    /// The sources that the files belong to. A run without them reads its modules
    /// itself.
    pub(super) sources: Option<Arc<Sources>>,
    /// What to admit of the files. Without it, all of them.
    pub(super) needed: Option<Needed>,
    /// How many declarations and literals were left out.
    pub left_out: usize,
    /// The modules that were loaded from a file, in order.
    pub loaded: Vec<String>,
    /// The module whose file was refused, with the reason. The run ends there,
    /// and `check_with_saved_modules` repeats it from source.
    pub refused: Vec<(String, String)>,
    /// The modules that have no saved form, with the reason.
    pub unsaved: Vec<(String, String)>,
}

impl SavedModules {
    /// The modules that this run checked from source, in their saved form.
    pub fn made_now(&self) -> impl Iterator<Item = (&String, &Vec<u8>)> {
        let files = self.files.iter();
        files.filter(|(module, _)| !self.loaded.contains(module))
    }
}

/// What the tables that are keyed by a name got from the module that is being
/// elaborated. The tables alone do not say it: another module may have written
/// the same entry before.
#[derive(Clone, Debug, Default)]
pub(super) struct RowJournal {
    pub(super) effects: HashSet<String>,
    pub(super) carried: HashSet<String>,
    pub(super) charged: HashMap<String, Option<Vec<bool>>>,
}

/// Where a module started: what it adds comes after this.
pub(super) struct Start {
    number: u32,
    uses: usize,
}

impl Start {
    pub(super) fn of(elab: &ElabEnv) -> Self {
        Self {
            number: elab.env.next_global_id().0,
            uses: elab.resolution_provenance.len(),
        }
    }

    pub(super) fn numbers(&self, elab: &ElabEnv) -> (u32, u32) {
        (self.number, elab.env.next_global_id().0)
    }
}

/// What the loader of a file unit goes on with, from source or from a file.
pub(super) struct Unit {
    pub(super) results: Vec<ElabResult>,
    /// The inline modules that the unit declares.
    pub(super) paths: HashSet<String>,
    /// The public names of the unit and of its inline modules.
    pub(super) tables: HashMap<String, HashMap<String, String>>,
    pub(super) member_ids: ProviderExportIds,
}

/// One act of the kernel, in the order of the numbers it gives.
enum Step {
    /// Numbers without a declaration.
    Skip(u32),
    /// A data type, and how many numbers the kernel gives to it.
    Data {
        spec: InductiveSpec,
        numbers: u32,
    },
    Postulate {
        label: String,
        level_params: Vec<LevelVar>,
        ty: Term,
    },
    Literal {
        ty: Term,
        value: NumericLitVal,
    },
    /// A definition gets its number before its body is checked, because the
    /// literals of the body come after it.
    Stage {
        level_params: Vec<LevelVar>,
        ty: Term,
    },
    Bodies(Vec<(GlobalId, Term)>),
}

octets_enum!(Step {
    0 Skip(a),
    1 Data { spec, numbers },
    2 Postulate { label, level_params, ty },
    3 Literal { ty, value },
    4 Stage { level_params, ty },
    5 Bodies(a),
});

/// The steps of a module in order. A reader also gets the declarations that each
/// step mentions, so that nothing has to go through the terms for them.
#[derive(Default)]
struct Steps {
    steps: Vec<Step>,
    mentioned: Vec<Vec<GlobalId>>,
}

impl Octets for Steps {
    fn put(&self, out: &mut Out<'_>) {
        self.steps.put(out);
    }
    fn get(from: &mut In<'_>) -> Result<Self, String> {
        let mut read = Self::default();
        for _ in 0..from.count()? {
            from.read.clear();
            read.steps.push(Step::get(from)?);
            read.mentioned.push(std::mem::take(&mut from.read));
        }
        Ok(read)
    }
}

octets_enum!(MintedSpelling {
    0 Dictionary { class, head },
    1 LawField { law, field },
    2 SpaceOperation { space, operation },
});

/// A class, or a record if it has no purities. The field types, the parameter's
/// kind and the kind of class are read off the admitted declaration.
struct NamedFields {
    type_id: GlobalId,
    name: String,
    param: Option<String>,
    field_names: Vec<String>,
    purities: Option<Vec<Option<DefKeyword>>>,
}

octets_struct!(NamedFields {
    type_id,
    name,
    param,
    field_names,
    purities
});

octets_struct!(ExportProvenance {
    inline_paths,
    file_root,
    member_ids
});

struct File {
    steps: Steps,
    uses: Vec<InstanceResolution>,
    results: Vec<ElabResult>,

    names: HashMap<String, GlobalId>,
    source_names: HashMap<GlobalId, String>,
    descriptions: HashMap<GlobalId, String>,
    minted: HashMap<GlobalId, MintedSpelling>,
    /// The owner of a declaration, and its place among those that the module
    /// adds to this owner.
    owners: HashMap<GlobalId, (String, u32)>,

    preconditions: HashMap<GlobalId, (usize, usize)>,
    fixities: HashMap<GlobalId, Fixity>,
    fixity_spans: HashMap<GlobalId, Span>,
    constructor_spans: HashMap<String, Span>,
    constructors: HashMap<GlobalId, HashMap<String, GlobalId>>,
    prop_intros: HashMap<String, Vec<String>>,

    effects: HashMap<String, RowType>,
    effects_by_id: HashMap<GlobalId, RowType>,
    carried: HashMap<String, RowType>,
    carried_by_id: HashMap<GlobalId, RowType>,
    charged: HashMap<String, Option<Vec<bool>>>,
    charged_by_id: HashMap<GlobalId, Vec<bool>>,

    named_fields: Vec<NamedFields>,
    instances: Vec<InstanceInfo>,
    instance_keys: HashMap<(GlobalId, InstanceHeadKey), GlobalId>,
    instance_names: HashMap<(String, String), GlobalId>,
    provides_instances: bool,
    class_module: HashSet<GlobalId>,

    paths: HashSet<String>,
    tables: HashMap<String, HashMap<String, String>>,
    member_ids: ProviderExportIds,
    children: HashMap<String, HashSet<String>>,
    provenance: HashMap<String, ExportProvenance>,
}

octets_struct!(File {
    steps,
    uses,
    results,
    names,
    source_names,
    descriptions,
    minted,
    owners,
    preconditions,
    fixities,
    fixity_spans,
    constructor_spans,
    constructors,
    prop_intros,
    effects,
    effects_by_id,
    carried,
    carried_by_id,
    charged,
    charged_by_id,
    named_fields,
    instances,
    instance_keys,
    instance_names,
    provides_instances,
    class_module,
    paths,
    tables,
    member_ids,
    children,
    provenance,
});

/// The numbers of every module that `imports` reach, in the order of their
/// paths. The importer's own text gives the imports, never the file.
fn reached_modules(elab: &ElabEnv, imports: &[String]) -> Result<Vec<(u32, u32)>, String> {
    let state = &elab.module_state;
    let mut reached = BTreeSet::new();
    let mut pending: Vec<&String> = imports.iter().collect();
    while let Some(module) = pending.pop() {
        if reached.insert(module) {
            pending.extend(
                state
                    .loaded_unit_dependencies
                    .get(module)
                    .into_iter()
                    .flatten(),
            );
        }
    }
    reached
        .into_iter()
        .map(|module| {
            let numbers = state.unit_numbers.get(module).copied();
            numbers.ok_or_else(|| format!("{module} has no numbers"))
        })
        .collect()
}

// --- writer -----------------------------------------------------------------

/// Save `module`, which was just elaborated from source.
pub(super) fn write(
    elab: &ElabEnv,
    module: &str,
    imports: &[String],
    start: &Start,
    journal: &RowJournal,
) -> Result<Vec<u8>, String> {
    let numbers = Numbers {
        prelude: elab.module_state.prelude_numbers,
        own: start.numbers(elab),
        imports: reached_modules(elab, imports)?,
    };
    let file = File::of(elab, module, start, journal, numbers.own)?;
    let mut out = Out::new(&numbers);
    (numbers.own.1 - numbers.own.0).put(&mut out);
    file.put(&mut out);
    out.finish()
}

/// How many numbers the kernel gives to a data type: the family, its
/// constructors, and the same for each support family it generates.
fn numbers_of_data(elab: &ElabEnv, id: GlobalId) -> u32 {
    let supports = elab.env.all_supports_for(id).iter();
    std::iter::once(&id)
        .chain(supports)
        .filter_map(|family| elab.env.inductive(*family))
        .map(|family| 1 + family.constructors.len() as u32)
        .sum()
}

/// The bodies, in groups that the kernel admits together, by the number after
/// which it can.
///
/// A body needs the declarations that it uses, and their bodies. Declarations
/// can also need each other through a type: the obligation of a function is
/// stated about the function, and the function uses the obligation. Then the
/// elaborator has the caller admitted first, while the rest is still opaque, and
/// so does this.
fn bodies(
    elab: &ElabEnv,
    declared: &[&Decl],
    is_own: impl Fn(&GlobalId) -> bool,
) -> BTreeMap<u32, Vec<Vec<GlobalId>>> {
    let ids: Vec<GlobalId> = declared.iter().map(|decl| decl.id()).collect();
    let index: HashMap<GlobalId, usize> = ids.iter().copied().zip(0..).collect();
    let graph: Vec<Vec<usize>> = ids
        .iter()
        .map(|id| {
            let used = uses(&elab.env, *id, false).into_iter().filter(&is_own);
            used.filter_map(|id| index.get(&id).copied()).collect()
        })
        .collect();
    let cycles = scc_membership(&graph);
    let mut ready: Vec<u32> = vec![0; ids.len()];
    let mut bodies: BTreeMap<u32, Vec<Vec<GlobalId>>> = BTreeMap::new();
    for first in scc_dependency_order(&graph, &cycles) {
        let cycle = &cycles[first];
        let after = cycle
            .iter()
            .flat_map(|at| {
                let used = graph[*at].iter().map(|used| ready[*used].max(ids[*used].0));
                used.chain([ids[*at].0])
            })
            .max()
            .unwrap_or(0);
        cycle.iter().for_each(|at| ready[*at] = after);

        let defined: Vec<usize> = cycle
            .iter()
            .copied()
            .filter(|at| declared[*at].is_transparent())
            .collect();
        let calls: Vec<Vec<usize>> = defined
            .iter()
            .map(|at| {
                let mut heads = BTreeSet::new();
                if let Decl::Transparent { body, .. } = declared[*at] {
                    collect_heads(&elab.env, body, &mut heads);
                }
                let place = |id| defined.iter().position(|at| ids[*at] == id);
                heads.into_iter().filter_map(place).collect()
            })
            .collect();
        let groups = scc_membership(&calls);
        let callers_first = scc_dependency_order(&calls, &groups).into_iter().rev();
        let groups = callers_first.map(|first| {
            let group = groups[first].iter();
            group.map(|at| ids[defined[*at]]).collect()
        });
        bodies.entry(after).or_default().extend(groups);
    }
    bodies
}

fn steps(elab: &ElabEnv, own: (u32, u32)) -> Result<Vec<Step>, String> {
    let is_own = |id: &GlobalId| (own.0..own.1).contains(&id.0);
    let declared: Vec<&Decl> = elab
        .env
        .decls()
        .filter(|decl| is_own(&decl.id()) && !elab.env.is_terminal_support(decl.id()))
        .collect();

    let bodies = bodies(elab, &declared, is_own);

    let mut steps = Vec::new();
    let mut next = own.0;
    let mut skip_to = |steps: &mut Vec<Step>, to: u32, then: u32| {
        if next < to {
            steps.push(Step::Skip(to - next));
        }
        next = to + then;
    };
    for decl in declared {
        let id = decl.id();
        let (step, numbers) = match decl {
            Decl::Inductive(family) => {
                let constructors = family.constructors.iter().map(|constructor| CtorSpec {
                    args: constructor.args.clone(),
                    target_indices: constructor.target_indices.clone(),
                });
                let spec = InductiveSpec {
                    level_params: family.level_params.clone(),
                    params: family.params.clone(),
                    indices: family.indices.clone(),
                    level: family.level.clone(),
                    constructors: constructors.collect(),
                };
                let numbers = numbers_of_data(elab, id);
                (Step::Data { spec, numbers }, numbers)
            }
            Decl::Opaque {
                name,
                level_params,
                ty,
                ..
            } => {
                let step = Step::Postulate {
                    label: name.clone(),
                    level_params: level_params.clone(),
                    ty: ty.clone(),
                };
                (step, 1)
            }
            Decl::Transparent {
                level_params, ty, ..
            } => {
                let step = Step::Stage {
                    level_params: level_params.clone(),
                    ty: ty.clone(),
                };
                (step, 1)
            }
            Decl::Primitive {
                ty,
                reduction: PrimReduction::Literal,
                ..
            } => {
                let value = elab.num_values.get(&id).cloned();
                let value = value.ok_or_else(|| format!("the literal {id:?} has no value"))?;
                (
                    Step::Literal {
                        ty: ty.clone(),
                        value,
                    },
                    1,
                )
            }
            Decl::Primitive { .. } => return Err(format!("{id:?} is a primitive")),
        };
        skip_to(&mut steps, id.0, numbers);
        steps.push(step);
        for group in bodies.get(&id.0).into_iter().flatten() {
            let bodies = group.iter().map(|id| {
                let (_, body) = elab
                    .env
                    .transparent_body(*id)
                    .ok_or_else(|| format!("{id:?} has no body"))?;
                Ok((*id, body))
            });
            steps.push(Step::Bodies(bodies.collect::<Result<_, String>>()?));
        }
    }
    skip_to(&mut steps, own.1, 0);
    Ok(steps)
}

impl File {
    fn of(
        elab: &ElabEnv,
        module: &str,
        start: &Start,
        journal: &RowJournal,
        own: (u32, u32),
    ) -> Result<Self, String> {
        let is_own = |id: &GlobalId| (own.0..own.1).contains(&id.0);
        fn of_ids<V: Clone>(
            table: &HashMap<GlobalId, V>,
            is_own: impl Fn(&GlobalId) -> bool,
        ) -> HashMap<GlobalId, V> {
            let own = table.iter().filter(|(id, _)| is_own(id));
            own.map(|(id, value)| (*id, value.clone())).collect()
        }
        fn of_names<V: Clone>(
            table: &HashMap<String, V>,
            names: &HashSet<String>,
        ) -> Result<HashMap<String, V>, String> {
            let entry = |name: &String| {
                let value = table
                    .get(name)
                    .ok_or_else(|| format!("{name} has no row"))?;
                Ok((name.clone(), value.clone()))
            };
            names.iter().map(entry).collect()
        }

        let state = &elab.module_state;
        let classes = &elab.class_env;
        let names: HashMap<String, GlobalId> = elab
            .globals
            .iter()
            .filter(|(_, id)| is_own(id))
            .map(|(name, id)| (name.clone(), *id))
            .collect();

        let mut first_of_owner: HashMap<&String, u32> = HashMap::new();
        for (_, (owner, ordinal)) in elab.decl_owner.iter().filter(|(id, _)| is_own(id)) {
            let first = first_of_owner.entry(owner).or_insert(*ordinal);
            *first = (*first).min(*ordinal);
        }
        let owners = elab.decl_owner.iter().filter(|(id, _)| is_own(id));
        let owners = owners
            .map(|(id, (owner, ordinal))| (*id, (owner.clone(), ordinal - first_of_owner[owner])))
            .collect();

        let named_fields = elab
            .env
            .decls()
            .map(Decl::id)
            .filter(is_own)
            .filter_map(|id| {
                let fields = classes.projection_by_type_id(id)?;
                Some(NamedFields {
                    type_id: id,
                    name: fields.owner_name.into(),
                    param: fields.head_param.map(Into::into),
                    field_names: fields.field_names.to_vec(),
                    purities: classes.class_by_id(id).map(|c| c.field_purities.to_vec()),
                })
            })
            .collect();

        // An instance can stand under its class and head, under its names, or
        // both: another one may have taken either place.
        let mut instances = BTreeMap::new();
        let mut instance_keys = HashMap::new();
        for (key, info) in &classes.instances_by_id {
            if is_own(&info.instance_id) {
                instances.insert(info.instance_id, info);
                instance_keys.insert(key.clone(), info.instance_id);
            }
        }
        let mut instance_names = HashMap::new();
        for (name, info) in &classes.instances {
            if is_own(&info.instance_id) {
                instances.insert(info.instance_id, info);
                instance_names.insert(name.clone(), info.instance_id);
            }
        }
        let instances = instances.into_values().map(|info| InstanceInfo {
            module_id: 0,
            ..info.clone()
        });

        let file_table = |what: &str| format!("{module} has no {what}");
        let paths = state.file_inline_paths.get(module);
        let paths = paths.ok_or_else(|| file_table("inline paths"))?.clone();
        if paths
            .iter()
            .any(|path| crate::standard_operators::is_standard_operator_home(path))
        {
            return Err("an inline module is the home of the standard operators".into());
        }
        if elab.space_metadata.initial_states.values().any(is_own) {
            return Err("a `space` stands only at the root of a program".into());
        }
        let tables = state.file_export_tables.get(module);
        let member_ids = state.file_export_ids.get(module);
        let provenance = paths.iter().filter_map(|path| {
            let provenance = state.export_provenance.get(path)?;
            Some((path.clone(), provenance.clone()))
        });
        let children = paths.iter().map(String::as_str).chain([module]);
        let children = children.filter_map(|path| {
            let children = state.inline_children.get(path)?;
            Some((path.to_string(), children.clone()))
        });

        Ok(Self {
            steps: Steps {
                steps: steps(elab, own)?,
                mentioned: Vec::new(),
            },
            uses: elab.resolution_provenance[start.uses..].to_vec(),
            results: state
                .loaded_unit_results
                .get(module)
                .ok_or_else(|| file_table("results"))?
                .clone(),
            source_names: of_ids(&state.source_names_by_id, is_own),
            descriptions: of_ids(&state.declaration_descriptions, is_own),
            minted: of_ids(&state.minted_spellings, is_own),
            owners,
            preconditions: of_ids(&elab.preconditions, is_own),
            fixities: of_ids(&elab.fixities, is_own),
            fixity_spans: of_ids(&elab.fixity_spans, is_own),
            constructor_spans: names
                .iter()
                .filter(|(_, id)| elab.env.constructor(**id).is_some())
                .filter_map(|(name, _)| {
                    let span = elab.ctor_decl_spans.get(name)?;
                    Some((name.clone(), span.clone()))
                })
                .collect(),
            constructors: of_ids(&state.constructor_members, is_own),
            prop_intros: names
                .keys()
                .filter_map(|name| Some((name.clone(), state.prop_intros.get(name)?.clone())))
                .collect(),
            effects: of_names(&elab.effect_rows, &journal.effects)?,
            effects_by_id: of_ids(&elab.effect_rows_by_id, is_own),
            carried: of_names(&elab.type_carried_rows, &journal.carried)?,
            carried_by_id: of_ids(&elab.type_carried_rows_by_id, is_own),
            charged: journal.charged.clone(),
            charged_by_id: of_ids(&elab.type_charged_args_by_id, is_own),
            named_fields,
            instances: instances.collect(),
            instance_keys,
            instance_names,
            provides_instances: classes.source_instance_packages.contains(module),
            class_module: classes
                .global_modules
                .keys()
                .filter(|id| is_own(id))
                .copied()
                .collect(),
            paths: paths.clone(),
            tables: tables.ok_or_else(|| file_table("public names"))?.clone(),
            member_ids: member_ids
                .ok_or_else(|| file_table("public numbers"))?
                .clone(),
            children: children.collect(),
            provenance: provenance.collect(),
            names,
        })
    }
}

// --- loader -----------------------------------------------------------------

/// Which declarations of a file the kernel is given.
#[derive(Clone, Copy)]
struct Admitted<'n> {
    first: u32,
    /// By the distance from `first`. Without it, all of them.
    needed: Option<&'n HashSet<u32>>,
}

impl Admitted<'_> {
    fn has(&self, id: GlobalId) -> bool {
        self.needed
            .is_none_or(|needed| needed.contains(&id.0.wrapping_sub(self.first)))
    }
}

/// Load `module` from `octets`. A refusal leaves the declarations as they were.
pub(super) fn load(
    elab: &mut ElabEnv,
    module: &str,
    imports: &[String],
    octets: &[u8],
    needed: Option<&HashSet<u32>>,
) -> Result<(Unit, usize), String> {
    let first = elab.env.next_global_id().0;
    let mut numbers = Numbers {
        prelude: elab.module_state.prelude_numbers,
        own: (first, first),
        imports: reached_modules(elab, imports)?,
    };
    let count = u32::get(&mut In::new(octets, &numbers))?;
    numbers.own.1 = first.checked_add(count).ok_or("too many declarations")?;
    let mut from = In::new(octets, &numbers);
    u32::get(&mut from)?;
    let file = File::get(&mut from)?;
    from.end()?;
    if !file.tables.contains_key(module) {
        return Err("it has no public names of the module".into());
    }

    for used in &file.uses {
        let own = numbers.own.0 <= used.instance_id.0;
        let admitted = own
            || elab.class_env.grants_direct_use(
                used.instance_id,
                &used.defining_package,
                used.after_own_instance,
            );
        if !admitted {
            return Err(format!("{:?} is not admitted here", used.instance_id));
        }
    }

    let mark = env_mark(&elab.env);
    let mut literals = HashMap::new();
    let admitted = Admitted { first, needed };
    let checked = admit(
        elab,
        &file.steps.steps,
        numbers.own.1,
        admitted,
        &mut literals,
    )
    .and_then(|left_out| Ok((Checked::of(elab, &file, numbers.own, admitted)?, left_out)));
    match checked {
        Ok((checked, left_out)) => Ok((file.install(elab, literals, checked), left_out)),
        Err(reason) => match rollback_to_mark(&mut elab.env, mark) {
            Ok(_) => Err(reason),
            Err(error) => unreachable!("the mark was made above: {error}"),
        },
    }
}

/// The kernel admits each declaration that is not left out. It must be given
/// well-formed terms (`18-judgments.md` §4.2). A literal may only have a type at
/// which the elaborator makes literals. The answer is how many were left out.
fn admit(
    elab: &mut ElabEnv,
    steps: &[Step],
    end: u32,
    admitted: Admitted<'_>,
    literals: &mut HashMap<GlobalId, NumericLitVal>,
) -> Result<usize, String> {
    let refused = |error: ken_kernel::KernelError| format!("the kernel refuses it: {error}");
    let closed = |term: &Term| closed_in(&Context::new(), term).map_err(refused);
    // The definitions of this module that have a type and no body yet.
    let mut open: BTreeSet<GlobalId> = BTreeSet::new();
    let mut left_out = 0;
    for step in steps {
        let next = elab.env.next_global_id();
        if !admitted.has(next) {
            let numbers = match step {
                Step::Data { numbers, .. } => *numbers,
                Step::Postulate { .. } | Step::Stage { .. } => 1,
                Step::Literal { value, .. } => {
                    // The table of the literals has them all, like every table.
                    literals.insert(next, value.clone());
                    1
                }
                Step::Skip(_) | Step::Bodies(_) => 0,
            };
            if numbers > end.saturating_sub(next.0) {
                return Err("a data type has more numbers than there are".into());
            }
            if numbers > 0 {
                elab.env.leave_out(numbers);
                left_out += 1;
                continue;
            }
        }
        match step {
            Step::Skip(count) => {
                if *count > end.saturating_sub(next.0) {
                    return Err("more numbers are left out than there are".into());
                }
                for _ in 0..*count {
                    elab.env.fresh_id();
                }
            }
            Step::Data { spec, numbers } => {
                let constructors = spec.constructors.iter();
                let constructors = constructors.map(|c| (&c.args[..], &c.target_indices[..]));
                telescopes_closed(&spec.params, &spec.indices, constructors).map_err(refused)?;
                declare_inductive_try(&mut elab.env, |_| Ok::<_, String>(spec.clone()))
                    .map_err(refused)??;
                if elab.env.next_global_id().0 != next.0.saturating_add(*numbers) {
                    return Err(format!("{next:?} has another count of numbers"));
                }
            }
            Step::Postulate {
                label,
                level_params,
                ty,
            } => {
                closed(ty)?;
                declare_postulate(
                    &mut elab.env,
                    label.clone(),
                    level_params.clone(),
                    ty.clone(),
                )
                .map_err(refused)?;
            }
            Step::Literal { ty, value } => {
                let (Term::Const { id: carrier, .. } | Term::IndFormer { id: carrier, .. }) = ty
                else {
                    return Err("a literal has no type of its own".into());
                };
                if literal_octets(&elab.numeric_env, *carrier, value).is_none() {
                    return Err("a literal of a type that has no such literal".into());
                }
                let id = match value {
                    NumericLitVal::Str(text) => {
                        declare_checked_string_literal(&mut elab.env, text.as_str())
                    }
                    _ => declare_primitive(
                        &mut elab.env,
                        Vec::new(),
                        ty.clone(),
                        PrimReduction::Literal,
                    ),
                };
                literals.insert(id.map_err(refused)?, value.clone());
            }
            Step::Stage { level_params, ty } => {
                closed(ty)?;
                let staged = ("saved definition".into(), level_params.clone(), ty.clone());
                let staged = stage_placeholders(&mut elab.env, vec![staged]).map_err(refused)?;
                open.extend(staged.ids().iter().copied());
            }
            Step::Bodies(group) => {
                let kept = |id: &GlobalId| *id >= next || admitted.has(*id);
                let left_out = group.iter().any(|(id, _)| !kept(id));
                let group: Cow<'_, [_]> = match left_out {
                    true => group.iter().filter(|(id, _)| kept(id)).cloned().collect(),
                    false => group.into(),
                };
                for (id, body) in &*group {
                    if !open.remove(id) {
                        return Err(format!("{id:?} has a body before it has a type"));
                    }
                    closed(body)?;
                }
                if !group.is_empty() {
                    admit_bodies(&mut elab.env, &group).map_err(refused)?;
                }
            }
        }
    }
    if elab.env.next_global_id().0 != end {
        return Err("the declarations do not use the numbers that the file states".into());
    }
    if let Some(id) = open.first() {
        return Err(format!("{id:?} has a type and no body"));
    }
    Ok(left_out)
}

/// What the loader reads off the admitted declarations and not off the file.
struct Checked {
    classes: Vec<ClassInfo>,
    /// The field types of the records.
    records: HashMap<GlobalId, Vec<Term>>,
}

impl Checked {
    /// Compare the tables with the declarations as far as these say something.
    /// Nothing is written before all of it holds.
    fn of(
        elab: &ElabEnv,
        file: &File,
        own: (u32, u32),
        admitted: Admitted<'_>,
    ) -> Result<Self, String> {
        for name in file.names.keys() {
            if elab.globals.contains_key(name) {
                return Err(format!("{name} is already declared"));
            }
        }
        // An assumption that no result names would be missing from the reports.
        let named: HashSet<GlobalId> = file
            .results
            .iter()
            .flat_map(|result| result.postulate_ids.iter().chain([&result.def_id]))
            .copied()
            .collect();
        for decl in elab.env.decls() {
            let id = decl.id();
            if own.0 <= id.0 && matches!(decl, Decl::Opaque { .. }) && !named.contains(&id) {
                return Err(format!("the assumption {id:?} belongs to no result"));
            }
        }
        // There is nothing to compare for a type that was left out.
        let constructors = file.constructors.iter();
        for (family, members) in constructors.filter(|(family, _)| admitted.has(**family)) {
            let made = elab.env.inductive(*family);
            let made: HashSet<GlobalId> = made
                .into_iter()
                .flat_map(|family| family.constructors.iter().map(|c| c.id))
                .collect();
            let given: HashSet<GlobalId> = members.values().copied().collect();
            if made != given || given.len() != members.len() {
                return Err(format!("these are not the constructors of {family:?}"));
            }
        }

        let mut checked = Self {
            classes: Vec::new(),
            records: HashMap::new(),
        };
        for fields in &file.named_fields {
            checked.named_fields(elab, fields)?;
        }
        for (key, id) in &file.instance_keys {
            checked.instance(elab, file, key, *id)?;
        }
        for id in file.instance_names.values() {
            if !file.instances.iter().any(|info| info.instance_id == *id) {
                return Err(format!("the instance {id:?} is not described"));
            }
        }
        Ok(checked)
    }

    /// `class C a { f : A; … }` is `λ a. (f : A) × … × RecordNil`, and a record
    /// is the same without the parameter.
    fn named_fields(&mut self, elab: &ElabEnv, fields: &NamedFields) -> Result<(), String> {
        let other = || format!("{:?} is not the type of these fields", fields.type_id);
        let (Some((_, mut ty)), Some((_, mut body))) = (
            elab.env.const_type(fields.type_id),
            elab.env.transparent_body(fields.type_id),
        ) else {
            return Err(other());
        };
        let mut param_kind = None;
        if fields.param.is_some() {
            let (Term::Pi(_, sort), Term::Lam(kind, chain)) = (ty, body) else {
                return Err(other());
            };
            (ty, body) = (*sort, *chain);
            param_kind = Some(*kind);
        }
        let mut field_types = Vec::new();
        while let Term::Sigma(field, rest) = body {
            field_types.push(*field);
            body = *rest;
        }
        let nil = Term::const_(elab.class_env.record_nil_id, Vec::new());
        if body != nil || field_types.len() != fields.field_names.len() {
            return Err(other());
        }
        match &fields.purities {
            None => {
                self.records.insert(fields.type_id, field_types);
            }
            Some(purities) => {
                if purities.len() != field_types.len() {
                    return Err(other());
                }
                self.classes.push(ClassInfo {
                    param: fields.param.clone(),
                    param_kind,
                    field_names: fields.field_names.clone(),
                    field_types,
                    field_purities: purities.clone(),
                    type_id: fields.type_id,
                    kind: match ty {
                        Term::Omega(_) => ClassKind::Property,
                        _ => ClassKind::Structure,
                    },
                    module_id: elab.class_env.current_module,
                });
            }
        }
        Ok(())
    }

    /// The type of an instance says for which class and head it is one.
    fn instance(
        &self,
        elab: &ElabEnv,
        file: &File,
        key: &(GlobalId, InstanceHeadKey),
        id: GlobalId,
    ) -> Result<(), String> {
        let other = || format!("{id:?} is not an instance of this class and head");
        let info = file.instances.iter().find(|info| info.instance_id == id);
        let info = info.ok_or_else(other)?;
        let (_, mut ty) = elab.env.const_type(id).ok_or_else(other)?;
        let mut context = Context::new();
        while let Term::Pi(domain, rest) = ty {
            context.push(*domain);
            ty = *rest;
        }
        let (class, head) = match ty {
            Term::App(class, head) => (*class, Some(*head)),
            class => (class, None),
        };
        if class != Term::const_(key.0, Vec::new()) || info.class_id != key.0 {
            return Err(other());
        }
        if let Some(head) = head {
            // A derived instance has a named head and no pattern.
            let named = RType::RUniv(None, Span::zero());
            let pattern = info.head_type.as_ref().unwrap_or(&named);
            let made = crate::elab::instance_head_key(&elab.env, &context, pattern, &head);
            let same = match (&made, &key.1) {
                // The premises of the instance stand in the context here, so the
                // variables of the head have other indices.
                (InstanceHeadKey::Structural(_), InstanceHeadKey::Structural(_)) => true,
                (made, given) => made == given,
            };
            if !same {
                return Err(other());
            }
        }
        let new = self.classes.iter().find(|class| class.type_id == key.0);
        let kind = match new {
            Some(class) => Some(&class.kind),
            None => elab.class_env.class_by_id(key.0).map(|class| class.kind),
        };
        match kind.ok_or_else(other)? {
            ClassKind::Structure if elab.class_env.instances_by_id.contains_key(key) => {
                Err(format!("{id:?} is a second instance"))
            }
            _ => Ok(()),
        }
    }
}

impl File {
    /// Give the environment what the module adds. Nothing here can fail.
    fn install(
        self,
        elab: &mut ElabEnv,
        literals: HashMap<GlobalId, NumericLitVal>,
        checked: Checked,
    ) -> Unit {
        let Self {
            steps: _,
            uses,
            mut results,
            names,
            source_names,
            descriptions,
            minted,
            owners,
            preconditions,
            fixities,
            fixity_spans,
            constructor_spans,
            constructors,
            prop_intros,
            effects,
            effects_by_id,
            carried,
            carried_by_id,
            charged,
            charged_by_id,
            named_fields,
            instances,
            instance_keys,
            instance_names,
            provides_instances,
            class_module,
            paths,
            tables,
            member_ids,
            children,
            provenance,
        } = self;

        elab.num_values.extend(literals);
        elab.resolution_provenance.extend(uses);
        elab.globals.extend(names);
        let mut added: HashMap<String, u32> = HashMap::new();
        for (id, (owner, place)) in owners {
            let before = elab.owner_ordinals.get(&owner).copied().unwrap_or(0);
            let count = added.entry(owner.clone()).or_insert(0);
            *count = (*count).max(place + 1);
            elab.decl_owner.insert(id, (owner, before + place));
        }
        for (owner, count) in added {
            *elab.owner_ordinals.entry(owner).or_insert(0) += count;
        }

        elab.preconditions.extend(preconditions);
        elab.fixities.extend(fixities);
        elab.fixity_spans.extend(fixity_spans);
        elab.ctor_decl_spans.extend(constructor_spans);
        elab.effect_rows.extend(effects);
        elab.effect_rows_by_id.extend(effects_by_id);
        elab.type_carried_rows.extend(carried);
        elab.type_carried_rows_by_id.extend(carried_by_id);
        elab.type_charged_args_by_id.extend(charged_by_id);
        for (name, mask) in charged {
            let prior = elab.type_charged_args.get(&name);
            let joined = super::join_charged_name_mask(prior, mask);
            elab.type_charged_args.insert(name, joined);
        }

        let module_number = elab.class_env.current_module;
        let mut classes: HashMap<GlobalId, ClassInfo> = checked
            .classes
            .into_iter()
            .map(|class| (class.type_id, class))
            .collect();
        let mut records = checked.records;
        for fields in named_fields {
            if let Some(class) = classes.remove(&fields.type_id) {
                elab.class_env.register_class(fields.name, class);
            } else if let Some(types) = records.remove(&fields.type_id) {
                elab.class_env.register_record(
                    fields.name,
                    fields.type_id,
                    fields.field_names,
                    types,
                );
            }
        }
        let instances: HashMap<GlobalId, InstanceInfo> = instances
            .into_iter()
            .map(|info| {
                let module_id = module_number;
                (info.instance_id, InstanceInfo { module_id, ..info })
            })
            .collect();
        for (key, id) in instance_keys {
            elab.class_env
                .instances_by_id
                .insert(key, instances[&id].clone());
        }
        for (name, id) in instance_names {
            elab.class_env
                .instances
                .insert(name, instances[&id].clone());
        }
        if provides_instances {
            let package = elab.class_env.current_package.clone();
            elab.class_env.source_instance_packages.extend(package);
        }
        let class_module = class_module.into_iter().map(|id| (id, module_number));
        elab.class_env.global_modules.extend(class_module);

        for result in &mut results {
            if let Some(binding) = &mut result.foreign_binding {
                let ty = elab.env.const_type(binding.postulate_id);
                let bytes = elab.bytes_env.bytes_id;
                binding.marshal_sig =
                    ty.and_then(|(_, ty)| crate::foreign::compute_marshal_sig(&ty, bytes));
                elab.foreign_env
                    .register(result.name.clone(), binding.clone());
            }
            register_obligation_holes(elab, result);
        }

        let state = &mut elab.module_state;
        state.source_names_by_id.extend(source_names);
        state.declaration_descriptions.extend(descriptions);
        state.minted_spellings.extend(minted);
        state.constructor_members.extend(constructors);
        state.prop_intros.extend(prop_intros);
        for (parent, inline) in children {
            state
                .inline_children
                .entry(parent)
                .or_default()
                .extend(inline);
        }
        state.export_provenance.extend(provenance);
        for path in &paths {
            if let Some(names) = tables.get(path) {
                state.exports.insert(path.clone(), names.clone());
            }
        }
        Unit {
            results,
            paths,
            tables,
            member_ids,
        }
    }
}

#[cfg(test)]
#[path = "saved_module_tests.rs"]
mod tests;
