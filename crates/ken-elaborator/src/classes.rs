//! Typeclass environment — registry for class/instance declarations (`33 §5`).
//!
//! This module is a **pure data layer**: no kernel calls, no elaboration.
//! All elaboration logic lives in `elab.rs` which has access to the private
//! `ElabCtx` type. This module exports only the data structures that `elab.rs`
//! populates and `ElabEnv` carries.

use crate::ast::DefKeyword;
use crate::effects::RowType;
use crate::error::Span;
use crate::resolve::RType;
use ken_kernel::{GlobalId, Term};
use std::collections::{HashMap, HashSet};

/// Whether a class is a property class (Ω-sorted Σ-chain, coherence-free via
/// Ω-PI) or a structure class (Type-sorted, canonical-one-per-head rule).
/// Determined at declaration time by the kernel's `sort_sigma` (`check.rs:192`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClassKind {
    /// All fields are Ω-sorted — the class is a proposition.
    /// Multiple instances for the same head-type are fine (Ω-PI: all are
    /// definitionally equal), so the overlap check is skipped.
    Property,
    /// At least one field is Type-sorted — the class carries computational
    /// content. Exactly one canonical instance per `(class, head-type)` key is
    /// enforced by the overlap check.
    Structure,
}

/// What a read of a class field releases (`33 §5.2`), whatever the keyword of the field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FieldRelease {
    /// The effect row that the type of the field writes.
    Row(RowType),
    /// A label of its own, which no `visits` covers: the type writes a row variable, or the
    /// field is a `proc` and its type writes no row.
    OwnLabel,
}

/// Per-class metadata registered at declaration time.
#[derive(Debug)]
pub struct ClassInfo {
    /// The optional single type-parameter name (e.g. `A` in `class Eq A`).
    pub param: Option<String>,
    /// Elaborated class-parameter kind. Absent means the class is nullary.
    pub param_kind: Option<Term>,
    /// Field names in declaration order.
    pub field_names: Vec<String>,
    /// Field types in declaration order — a real Σ-telescope (`33 §5.2`):
    /// `field_types[i]` is a kernel `Term` valid in context
    /// `[a?, field_types[0], …, field_types[i-1]]` (the class param, if
    /// any, then every EARLIER field's type, outermost/highest-index
    /// first). Used to compute each instance field's properly-substituted
    /// expected type (`ken_kernel::subst::subst_tel`) and to drive `.field`
    /// projection (`elab.rs`'s `RExpr::RProj`).
    pub field_types: Vec<Term>,
    /// Optional SURF-2 purity marker per field. This metadata is erased before
    /// kernel admission; it must stay parallel to `field_names`/`field_types`.
    pub field_purities: Vec<Option<DefKeyword>>,
    /// What a read of each field releases (`33 §5.2`).
    pub field_releases: Vec<FieldRelease>,
    /// Kernel `GlobalId` of the class's Σ-record type (`C : Type → sort`).
    pub type_id: GlobalId,
    /// Whether this is a property or structure class (`33 §5.1`).
    pub kind: ClassKind,
    /// Module where this class was declared (for orphan check, `33 §5.3`).
    pub module_id: u32,
}

#[derive(Clone, Copy)]
pub struct ProjectionView<'a> {
    pub owner_name: &'a str,
    pub type_id: GlobalId,
    pub head_param: Option<&'a str>,
    pub field_names: &'a [String],
    pub field_types: &'a [Term],
}

#[derive(Clone, Copy)]
pub struct ClassView<'a> {
    pub projection: ProjectionView<'a>,
    pub param_kind: Option<&'a Term>,
    pub field_purities: &'a [Option<DefKeyword>],
    pub field_releases: &'a [FieldRelease],
    pub kind: &'a ClassKind,
    pub module_id: u32,
}

impl ClassView<'_> {
    /// What a read of field `i` releases, as a row.
    pub fn released_row(&self, i: usize) -> RowType {
        match &self.field_releases[i] {
            FieldRelease::Row(row) => row.clone(),
            FieldRelease::OwnLabel => {
                let mark = match self.field_purities[i] {
                    Some(DefKeyword::Proc) => "proc class field",
                    Some(DefKeyword::Const | DefKeyword::Fn) | None => "class field",
                };
                let (class, field) = (self.projection.owner_name, &self.projection.field_names[i]);
                RowType::singleton(format!("projected {mark} `{class}.{field}`"))
            }
        }
    }
}

impl ClassInfo {
    fn into_named_field(self, owner_name: String) -> NamedFieldInfo {
        NamedFieldInfo {
            owner_name,
            projection: ProjectionInfo {
                type_id: self.type_id,
                head_param: self.param,
                field_names: self.field_names,
                field_types: self.field_types,
            },
            kind: NamedFieldKind::Class(ClassOnlyInfo {
                param_kind: self.param_kind,
                field_purities: self.field_purities,
                field_releases: self.field_releases,
                kind: self.kind,
                module_id: self.module_id,
            }),
        }
    }
}

/// Projection metadata shared by every named-field owner.
#[derive(Clone, Debug)]
struct ProjectionInfo {
    type_id: GlobalId,
    head_param: Option<String>,
    field_names: Vec<String>,
    field_types: Vec<Term>,
}

impl ProjectionInfo {
    fn view<'a>(&'a self, owner_name: &'a str) -> ProjectionView<'a> {
        ProjectionView {
            owner_name,
            type_id: self.type_id,
            head_param: self.head_param.as_deref(),
            field_names: &self.field_names,
            field_types: &self.field_types,
        }
    }
}

/// Metadata meaningful only for class owners and instance resolution.
#[derive(Clone, Debug)]
struct ClassOnlyInfo {
    param_kind: Option<Term>,
    field_purities: Vec<Option<DefKeyword>>,
    field_releases: Vec<FieldRelease>,
    kind: ClassKind,
    module_id: u32,
}

impl ClassOnlyInfo {
    fn view<'a>(&'a self, projection: ProjectionView<'a>) -> ClassView<'a> {
        ClassView {
            projection,
            param_kind: self.param_kind.as_ref(),
            field_purities: &self.field_purities,
            field_releases: &self.field_releases,
            kind: &self.kind,
            module_id: self.module_id,
        }
    }
}

/// The closed owner classification stored atomically with projection facts.
#[derive(Clone, Debug)]
enum NamedFieldKind {
    Class(ClassOnlyInfo),
    Record,
}

/// The sole private registry entry for every named-field owner.
#[derive(Clone, Debug)]
struct NamedFieldInfo {
    owner_name: String,
    projection: ProjectionInfo,
    kind: NamedFieldKind,
}

/// A constructor-headed instance is keyed on the actual checked head. Other
/// shapes never borrow an invented `GlobalId` from a spelling.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum InstanceHeadKey {
    Global(GlobalId),
    Parameter(String),
    Structural(Term),
}

/// Per-instance metadata.
#[derive(Clone, Debug)]
pub(crate) struct InstanceInfo {
    /// Kernel `GlobalId` of the instance's Σ-record value.
    pub instance_id: GlobalId,
    /// Class this instance inhabits. Used only by surface projection purity.
    pub class_name: String,
    /// The checked class declaration selected when the instance was admitted.
    pub class_id: GlobalId,
    /// Inferred effect row for each instance field, in class-field order.
    pub field_effect_rows: Vec<RowType>,
    /// Module where this instance was declared (for orphan check).
    pub module_id: u32,
    /// Type parameters abstracted by the instance head, in source order.
    pub head_param_count: usize,
    /// The resolved instance-head pattern.  It selects which concrete type
    /// arguments are applied at a use site (e.g. `Pair a Bool` abstracts only
    /// `a`, not the fixed `Bool` slot).
    pub head_type: Option<RType>,
    /// Prerequisite dictionaries, retained so use-site resolution can build
    /// their recursive applications rather than merely returning the head id.
    pub constraints: Vec<InstanceConstraintInfo>,
    /// Dotted source-package path that defined this instance (N4 provenance).
    /// Direct, non-loader elaboration uses the stable `<local>` sentinel.
    pub defining_package: String,
    /// Original declaration span, retained so overlap reports both sites.
    pub declaration_span: Span,
}

/// Structured provenance emitted by a successful implicit resolution.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstanceResolution {
    pub instance_id: GlobalId,
    pub class_name: String,
    pub head_type: String,
    pub defining_package: String,
    /// Whether the package that uses the instance had already registered one of
    /// its own. Then the implicit single provider is no longer single.
    pub after_own_instance: bool,
}

/// A prerequisite dictionary required by a polymorphic instance.
#[derive(Clone, Debug)]
pub(crate) struct InstanceConstraintInfo {
    pub class_name: String,
    pub class_id: GlobalId,
    /// Surface-resolved shape, used to select the recursively required head.
    pub head_type: RType,
    /// Kernel type in the instance-head parameter context, used to close the
    /// instance Pi/lambda telescope and to kernel-check applications.
    pub core_type: Term,
    /// The constraint's own unreduced head in the same parameter context.
    pub head_core: Term,
}

/// The typeclass environment: class registry, canonical instance registry,
/// structural postulate IDs, and per-module tracking for the orphan check.
#[derive(Clone)]
pub struct ClassEnv {
    /// Every admitted class and record survives subsequent name occupancy.
    named_field_owners: HashMap<GlobalId, NamedFieldInfo>,
    /// Current spelling view retained for legacy callers and diagnostics.
    /// It is not the selection or overlap index: a later same-spelling owner
    /// can replace this view without removing either admitted checked entry.
    pub(crate) instances: HashMap<(String, String), InstanceInfo>,
    /// Authoritative selection key; the spelling map is an inspection view.
    pub(crate) instances_by_id: HashMap<(GlobalId, InstanceHeadKey), InstanceInfo>,
    /// `RecordNil : Omega 0` — the Σ-chain prop terminator.
    pub record_nil_id: GlobalId,
    /// `record_nil_val : RecordNil` — the unique inhabitant.
    pub record_nil_val_id: GlobalId,
    /// The number of the module whose declarations are being checked.
    pub current_module: u32,
    /// The largest number that a module has.
    last_module: u32,
    /// Whether `current_module` is that of a loaded unit, which is no part of the root.
    in_loaded_unit: bool,
    /// The root's number, from its first declaration on. The prelude has 0.
    root_module: Option<u32>,
    /// Maps each `GlobalId` to the module where it was declared.
    pub global_modules: HashMap<GlobalId, u32>,
    /// Package of the source unit currently elaborating through the N2 loader.
    pub current_package: Option<String>,
    /// Explicit direct-use roots of the active `program`/`package` boundary.
    /// `None` keeps direct, non-loader elaboration backward compatible.
    pub direct_use_packages: Option<std::collections::HashSet<String>>,
    /// Canonical dictionaries granted through an admitted package's
    /// re-exported public class/head surface (`33 §5.5.1`). This is kept
    /// separate from package admission so coherence closure never turns into
    /// general transitive dispatch.
    pub direct_use_instances: std::collections::HashSet<GlobalId>,
    /// Whether a boundary-less source closure may use its sole provider
    /// package without an explicit admission declaration.
    pub implicit_single_provider: bool,
    /// Distinct source packages which registered instances in this closure.
    pub source_instance_packages: std::collections::HashSet<String>,
    /// The names of the constructors of compiled libraries as in a build from source,
    /// for messages alone. By identity and not among the globals: a library and the
    /// program can each have a module of one name.
    pub(crate) library_constructors: HashMap<GlobalId, String>,
}

impl ClassEnv {
    pub(crate) fn scrub_global_ids(&mut self, removed: &HashSet<GlobalId>) {
        self.named_field_owners.retain(|id, info| {
            !removed.contains(id) && !removed.contains(&info.projection.type_id)
        });
        self.instances.retain(|_, info| {
            !removed.contains(&info.instance_id) && !removed.contains(&info.class_id)
        });
        self.instances_by_id.retain(|(class_id, head), info| {
            !removed.contains(class_id)
                && !matches!(head, InstanceHeadKey::Global(id) if removed.contains(id))
                && !removed.contains(&info.instance_id)
                && !removed.contains(&info.class_id)
        });
        self.global_modules.retain(|id, _| !removed.contains(id));
        self.direct_use_instances.retain(|id| !removed.contains(id));
        self.library_constructors
            .retain(|id, _| !removed.contains(id));
    }

    /// Whether the unit that is being elaborated may use this instance
    /// (`33 §5.5.1`). `after_own_instance` is as in [`InstanceResolution`].
    pub(crate) fn grants_direct_use(
        &self,
        instance_id: GlobalId,
        defining_package: &str,
        after_own_instance: bool,
    ) -> bool {
        let Some(admitted) = &self.direct_use_packages else {
            return true;
        };
        let current = self.current_package.as_deref();
        let mut others = self
            .source_instance_packages
            .iter()
            .map(String::as_str)
            .filter(|package| Some(*package) != current);
        let sole_implicit_provider = self.implicit_single_provider
            && !after_own_instance
            && others.next() == Some(defining_package)
            && others.next().is_none();
        current == Some(defining_package)
            || sole_implicit_provider
            || admitted.contains(defining_package)
            || self.direct_use_instances.contains(&instance_id)
    }

    /// The registered instance that the declaration `id` is.
    pub(crate) fn instance_by_id(&self, id: GlobalId) -> Option<&InstanceInfo> {
        let mut instances = self.instances_by_id.values().chain(self.instances.values());
        instances.find(|info| info.instance_id == id)
    }

    pub(crate) fn instance_ids(&self) -> std::collections::BTreeSet<GlobalId> {
        let instances = self.instances_by_id.values().chain(self.instances.values());
        instances.map(|info| info.instance_id).collect()
    }

    /// Whether the package that is being elaborated has registered an instance.
    pub(crate) fn has_own_instance(&self) -> bool {
        self.current_package
            .as_ref()
            .is_some_and(|package| self.source_instance_packages.contains(package))
    }

    /// Enumerate every registered class through the storage-independent
    /// borrowed view.
    pub fn class_entries(&self) -> impl Iterator<Item = ClassView<'_>> + '_ {
        self.named_field_owners
            .values()
            .filter_map(|info| match &info.kind {
                NamedFieldKind::Class(class_info) => {
                    Some(class_info.view(info.projection.view(&info.owner_name)))
                }
                NamedFieldKind::Record => None,
            })
    }

    pub fn class_by_id(&self, id: GlobalId) -> Option<ClassView<'_>> {
        let info = self.named_field_owners.get(&id)?;
        match &info.kind {
            NamedFieldKind::Class(class_info) => {
                Some(class_info.view(info.projection.view(&info.owner_name)))
            }
            NamedFieldKind::Record => None,
        }
    }

    /// The classes that have a field whose read releases something.
    pub(crate) fn classes_that_release(&self) -> Vec<GlobalId> {
        let releases = |info: &&NamedFieldInfo| match &info.kind {
            NamedFieldKind::Class(class) => {
                let nothing = FieldRelease::Row(RowType::empty());
                class
                    .field_releases
                    .iter()
                    .any(|release| *release != nothing)
            }
            NamedFieldKind::Record => false,
        };
        let acting = self.named_field_owners.values().filter(releases);
        acting.map(|info| info.projection.type_id).collect()
    }

    pub fn projection_by_type_id(&self, id: GlobalId) -> Option<ProjectionView<'_>> {
        let info = self.named_field_owners.get(&id)?;
        Some(info.projection.view(&info.owner_name))
    }

    pub fn register_class(&mut self, name: String, info: ClassInfo) {
        let id = info.type_id;
        self.named_field_owners
            .insert(id, info.into_named_field(name.clone()));
    }

    pub(crate) fn register_record(
        &mut self,
        name: String,
        type_id: GlobalId,
        field_names: Vec<String>,
        field_types: Vec<Term>,
    ) {
        self.named_field_owners.insert(
            type_id,
            NamedFieldInfo {
                owner_name: name,
                projection: ProjectionInfo {
                    type_id,
                    head_param: None,
                    field_names,
                    field_types,
                },
                kind: NamedFieldKind::Record,
            },
        );
    }
    pub fn initialized(record_nil_id: GlobalId, record_nil_val_id: GlobalId) -> Self {
        Self {
            named_field_owners: HashMap::new(),
            instances: HashMap::new(),
            instances_by_id: HashMap::new(),
            record_nil_id,
            record_nil_val_id,
            current_module: 0,
            last_module: 0,
            in_loaded_unit: false,
            root_module: None,
            global_modules: HashMap::new(),
            current_package: None,
            direct_use_packages: None,
            direct_use_instances: std::collections::HashSet::new(),
            implicit_single_provider: false,
            source_instance_packages: std::collections::HashSet::new(),
            library_constructors: HashMap::new(),
        }
    }
    /// Create a sentinel `ClassEnv` for non-class elaboration paths. Its
    /// `GlobalId(0)` aliases a real declaration, so `elaborate_rdecl` rejects
    /// every class-dependent form before this environment is constructed. The
    /// real `ClassEnv` is created by `elab::init_class_env`, which pre-declares
    /// the structural postulates in the kernel.
    pub fn sentinel() -> Self {
        ClassEnv {
            named_field_owners: HashMap::new(),
            instances: HashMap::new(),
            instances_by_id: HashMap::new(),
            record_nil_id: GlobalId(0),
            record_nil_val_id: GlobalId(0),
            current_module: 0,
            last_module: 0,
            in_loaded_unit: false,
            root_module: None,
            global_modules: HashMap::new(),
            current_package: None,
            direct_use_packages: None,
            direct_use_instances: std::collections::HashSet::new(),
            implicit_single_provider: false,
            source_instance_packages: std::collections::HashSet::new(),
            library_constructors: HashMap::new(),
        }
    }

    /// Advance the module counter (call at module boundaries for orphan check).
    pub fn next_module(&mut self) {
        self.last_module += 1;
        self.current_module = self.last_module;
        self.in_loaded_unit = false;
    }

    /// The declarations that follow are those of a loaded unit.
    pub(crate) fn enter_loaded_unit(&mut self) {
        self.next_module();
        self.in_loaded_unit = true;
    }

    /// The declarations that follow are the root's. It owns neither what the prelude nor
    /// what a loaded unit declares (`33 §5.3`), whichever was loaded last. Several calls
    /// can add to one root, so it keeps its number.
    pub(crate) fn enter_root(&mut self) {
        if self.current_module != 0 && !self.in_loaded_unit {
            return;
        }
        match self.root_module {
            Some(root) => self.current_module = root,
            None => {
                self.next_module();
                self.root_module = Some(self.current_module);
            }
        }
        self.in_loaded_unit = false;
    }

    /// Legacy spelling inspection. Imported selection uses `instances_by_id`.
    pub fn instance_search(&self, class_name: &str, head_name: &str) -> Option<GlobalId> {
        self.instances
            .get(&(class_name.to_string(), head_name.to_string()))
            .map(|i| i.instance_id)
    }
}

/// The registry by table, for the comparison of two environments.
#[cfg(test)]
pub(crate) fn tables(classes: &ClassEnv) -> Vec<(&'static str, Vec<String>)> {
    let ClassEnv {
        named_field_owners,
        instances,
        instances_by_id,
        record_nil_id,
        record_nil_val_id,
        current_module,
        last_module,
        in_loaded_unit,
        root_module,
        global_modules,
        current_package,
        direct_use_packages,
        direct_use_instances,
        implicit_single_provider,
        source_instance_packages,
        library_constructors,
    } = classes;
    fn sorted(rows: impl Iterator<Item = String>) -> Vec<String> {
        let mut rows: Vec<String> = rows.collect();
        rows.sort();
        rows
    }
    vec![
        (
            "classes and records",
            sorted(named_field_owners.iter().map(|e| format!("{e:?}"))),
        ),
        (
            "instances by name",
            sorted(instances.iter().map(|e| format!("{e:?}"))),
        ),
        (
            "instances",
            sorted(instances_by_id.iter().map(|e| format!("{e:?}"))),
        ),
        (
            "module numbers",
            sorted(global_modules.iter().map(|e| format!("{e:?}"))),
        ),
        (
            "packages with instances",
            sorted(source_instance_packages.iter().cloned()),
        ),
        (
            "constructors of libraries",
            sorted(library_constructors.iter().map(|e| format!("{e:?}"))),
        ),
        (
            "current module",
            vec![format!(
                "{current_module} {last_module} {in_loaded_unit} {root_module:?}"
            )],
        ),
        (
            "state of the registry",
            vec![format!(
                "{record_nil_id:?} {record_nil_val_id:?} {current_package:?} \
                 {direct_use_packages:?} {direct_use_instances:?} {implicit_single_provider}"
            )],
        ),
    ]
}
