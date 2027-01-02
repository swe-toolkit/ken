//! Module namespacing, import resolution, and visibility (`33 §3-4`,
//! ES3-build) — a pure surface/elaboration-time layer.
//!
//! `module`/`import`/`pub` add **no kernel feature**: a `module M { … }`
//! block is an environment fragment whose declarations are renamed to their
//! fully-qualified surface names (`M.foo`) and elaborated through the exact
//! same `resolve::resolve_decl` → `elab::elaborate_rdecl_v1` pipeline as a
//! flat, unqualified program. The kernel `GlobalEnv`/`Σ` never sees a name —
//! only `GlobalId`s — so qualification is bookkeeping entirely local to the
//! `globals: HashMap<String, GlobalId>` surface layer plus the bookkeeping
//! in `ModuleState` below. Abstract export (`§4.2`) requires zero additional
//! mechanism: a `pub data T = MkT` registers `T` in the module's export
//! table but never `MkT` (constructors are never auto-exported), which IS
//! the existing opaque-constant discipline at the surface layer — a client
//! that never gets `MkT` into scope can't build or match it, exactly as if
//! `T` had been declared as a hand-written opaque constant.
//!
//! Pipeline per compilation unit (one `elaborate_*` call's `Vec<Decl>`):
//! rename (qualify decl-level names) → `resolve_decl` (lexical resolution plus
//! unit-local collision admission) → rewrite (qualify free `RCon`/pattern-ctor
//! references via the active import scope) → `elaborate_rdecl_v1` (unchanged).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::ast::{
    BoundaryHeader, CtorDecl, Decl, ExplicitDataCtor, ExportForm, Fixity, ImportItem, ImportKind,
    Type,
};
use crate::elab::ClassReads;
use crate::error::{ElabError, Span};
use crate::resolve::{
    self, RCtorDecl, RDecl, RDeclKind, RExplicitCtorDecl, RExpr, RInfixOperator,
    RPatKind, RPattern, RPropIntro, RTelescopeEntry, RType,
};
use crate::ElabEnv;

mod before_libraries;
mod octets;
mod saved_module;

pub(crate) use before_libraries::ModulesOfProgram;
pub use saved_module::{
    check_with_saved_modules, ModuleKey, Program, SavedModules, SavedRun, Sources, Way,
};

/// Persistent cross-call module bookkeeping (lives on `ElabEnv`).
#[derive(Default, Clone)]
pub struct ModuleState {
    /// Checked source-declaration descriptions by ID, retained for an
    /// order-independent diagnostic when another declaration takes the same
    /// canonical globals key. Unlike a spelling lookup this survives rebinds.
    declaration_descriptions: HashMap<ken_kernel::GlobalId, String>,
    /// Original source key captured when its checked identity is committed.
    /// Unlike `globals`, this cannot be rebound by a later source declaration.
    source_names_by_id: HashMap<ken_kernel::GlobalId, String>,
    /// Provenance of each elaborator-minted symbol, keyed by the checked
    /// declaration rather than the replaceable entry in `globals`.
    minted_spellings: HashMap<ken_kernel::GlobalId, MintedSpelling>,
    /// The anonymous boundary parsed from the active root source unit. This is
    /// the shared reader seam: admission consumes `admits`; the runner may
    /// independently consume `capabilities` after elaboration.
    boundary_header: Option<BoundaryHeader>,
    /// The root (unqualified, file-level) scope: accumulates selective-import
    /// bindings and top-level local names seen across separate
    /// `elaborate_decl`/`elaborate_file` calls, so a later call's bare
    /// references still see earlier imports/locals (a "file" is an implicit
    /// module, `33 §3.1`).
    root_scope: Scope,
    /// Successfully elaborated root declarations across units of this package.
    /// Seed the next unit's resolver duplicate check from this set, not from
    /// the mutable flat globals table. A failing unit never commits its names.
    pub(crate) package_definitions: HashSet<String>,
    /// Qualified module path (`"M"`, `"M.N"`) → {bare `pub` name → canonical
    /// qualified name}. Populated whenever a `module { … }` block elaborates.
    /// Only `pub` names are recorded here — the export table IS the
    /// enforcement point for private-by-default (`§4.1`) and abstract
    /// export (`§4.2`): a name simply isn't here if it wasn't exported.
    exports: HashMap<String, HashMap<String, String>>,
    /// Canonical `prop` family → names of its actually elaborated intro helpers.
    /// Kept separate from exports so a private family can be explicitly
    /// re-exported without accidentally exposing data constructors or modules.
    prop_intros: HashMap<String, Vec<String>>,
    /// Direct parent → child edges recorded only when expanding an inline
    /// `module` declaration. Loaded file units have no such edge even when
    /// their dotted path shares a prefix with another loaded unit.
    inline_children: HashMap<String, HashSet<String>>,
    /// Completed file unit → its own expanded inline declaration paths.
    /// A global parent→child edge alone cannot prove which unit declared it.
    file_inline_paths: HashMap<String, HashSet<String>>,
    /// File unit → immutable public export tables of its root and the inline
    /// descendants it declared. A later in-memory owner may replace the
    /// global tables at these canonical spellings without changing this file.
    file_export_tables: FileExportTables,
    /// Checked IDs from exactly those file tables, captured before another
    /// unit can overwrite the same canonical spelling in `globals`.
    file_export_ids: HashMap<String, ProviderExportIds>,
    /// Current export table → its own paths and origin, replaced at the same
    /// site as `exports` (file-backed or in-memory, without a fixed priority).
    export_provenance: HashMap<String, ExportProvenance>,
    /// Plural resolver input for this run. N2 accepts exactly one populated
    /// root; retaining the list here makes later roots a data change.
    catalog_roots: Vec<PathBuf>,
    /// Exact module path → successful owning compilation unit (`33 §3.1`).
    /// A global declaration spelling cannot confer ownership of a path.
    module_path_owners: HashMap<String, ModuleUnitOwner>,
    /// The next distinct in-memory unit identity, committed only on success.
    next_in_memory_unit: u64,
    /// Only compiler pre-source registration may admit all compiler spellings.
    /// This closes before any package source can elaborate.
    pub(crate) pre_source_open: bool,
    /// Successfully elaborated file units, keyed by dotted module path.
    loaded_units: HashMap<String, Vec<ken_kernel::GlobalId>>,
    /// V1 results owned by each loaded file unit, retained for cached roots
    /// calls without duplicating every transitive dependency at each ancestor.
    loaded_unit_results: HashMap<String, Vec<crate::elab::ElabResult>>,
    /// File-unit import edges, in source traversal order, for reconstructing a
    /// cached root's dependency-first result list.
    loaded_unit_dependencies: HashMap<String, Vec<String>>,
    /// Raw source and the one authoritative extraction for loaded literate
    /// units. Loading does not execute checked fences; an entry front end may
    /// request that separate document-check step after the module graph loads.
    loaded_literate_units: HashMap<String, (String, crate::literate::KenMdExtraction)>,
    /// Completed per-unit scopes. The loader does not install these as the
    /// ambient isolated-file scope; an entry document check installs only its
    /// selected unit so checked fences see the declarations they follow.
    loaded_unit_scopes: HashMap<String, Scope>,
    /// Units currently being discovered/elaborated, in entry-rooted edge order.
    active_imports: Vec<String>,
    /// Parent names in the closed prelude floor (`30-taxonomy §4`).
    prelude_names: HashSet<String>,
    /// Exact pre-source IDs for those parents, independently of the mutable
    /// source-visible globals map. Strict entry validates this roster before
    /// loading or reusing a unit.
    prelude_floor_ids: HashMap<String, ken_kernel::GlobalId>,
    /// Unshadowable bindings derived from the exact floor parents: those
    /// parent names plus only their kernel-recorded constructor names.
    prelude_binding_names: HashSet<String>,
    /// Source leaf → checked constructor identity, keyed by the exact parent
    /// inductive ID. A flat `globals` spelling is never constructor authority.
    constructor_members: HashMap<ken_kernel::GlobalId, HashMap<String, ken_kernel::GlobalId>>,
    /// Checked identities intentionally withheld by the prelude. A spelling
    /// sweep alone is insufficient: qualified constructor resolution selects
    /// members from the checked family record rather than from `globals`.
    private_ids: HashSet<ken_kernel::GlobalId>,
    /// Whole families with qualified-only constructor bindings, selected by
    /// checked parent identity rather than individual constructor spellings.
    scoped_constructor_types: HashSet<ken_kernel::GlobalId>,
    /// Compiler vocabulary captured before package source can add aliases.
    /// Includes native trusted names and constructors of the closed floor.
    strict_builtin_names: HashSet<String>,
    /// Whether the catalog-root selection has been made, including empty
    /// roots selected by the isolated-source route.
    catalog_roots_selected: bool,
    /// In-memory unit → the public names of its root. Nothing imports them; a library
    /// that is built from such a source lists its types from them.
    root_export_ids: BTreeMap<u64, HashMap<String, ken_kernel::GlobalId>>,
    /// The first declaration number after the prelude.
    pub(crate) prelude_numbers: u32,
    /// File unit → its first declaration number and the first one after it. The
    /// units that it imports have theirs before.
    unit_numbers: HashMap<String, (u32, u32)>,
    /// Packages with instances whose module was loaded before a library, until the
    /// ordinary load comes to an import of it. Which instance a module may use without
    /// a word depends on the packages before it.
    instances_ahead: HashSet<String>,
    /// Compiled library → the modules whose instances it brings, and the libraries of which
    /// its saved exports hold a declaration. An import of its source leads to all of them. A
    /// module among them need not be loaded.
    library_providers: HashMap<String, BTreeSet<String>>,
    /// The names that the declarations and constructors of imported libraries have in the
    /// saved exports of others (46 section 1.3). What is made of a library's source here
    /// has another name, which depends on the order of the imports.
    pub(crate) library_names: HashMap<ken_kernel::GlobalId, crate::checked_core::StableSymbol>,
    /// The saved modules of this run. Without them every module is checked from
    /// source, and nothing is written.
    pub saved_modules: Option<SavedModules>,
    /// Present while a unit that is to be saved is being elaborated.
    row_journal: Option<saved_module::RowJournal>,
    /// Home module -> checked pre-source package identities bound in that
    /// module's scope, never in unrelated clients or the strict ambient set.
    package_home_ids: HashMap<String, Vec<(String, ken_kernel::GlobalId)>>,
}

type FileExportTables = HashMap<String, HashMap<String, HashMap<String, String>>>;
type ProviderExportIds = HashMap<String, HashMap<String, ken_kernel::GlobalId>>;

#[derive(Clone, Debug, PartialEq, Eq)]
enum ModuleUnitOwner {
    File(String),
    InMemory(u64),
}

impl ModuleUnitOwner {
    fn description(&self) -> String {
        match self {
            Self::File(path) => format!("file {path}"),
            Self::InMemory(id) => format!("in-memory unit {id}"),
        }
    }
}

#[derive(Clone, Debug)]
struct ExportProvenance {
    inline_paths: HashSet<String>,
    file_root: Option<String>,
    /// Per-canonical-module public name → checked declaration identity,
    /// including owned inline descendants and selected facade identities.
    member_ids: ProviderExportIds,
}

impl ModuleState {
    /// Note that the unit being elaborated charges `mask` to the type `name`.
    pub(crate) fn note_charged(&mut self, name: &str, mask: &Option<Vec<bool>>) {
        if let Some(journal) = &mut self.row_journal {
            let joined = join_charged_name_mask(journal.charged.get(name), mask.clone());
            journal.charged.insert(name.to_string(), joined);
        }
    }

    fn note_effect_row(&mut self, name: &str) {
        if let Some(journal) = &mut self.row_journal {
            journal.effects.insert(name.to_string());
        }
    }

    fn note_carried_row(&mut self, name: &str) {
        if let Some(journal) = &mut self.row_journal {
            journal.carried.insert(name.to_string());
        }
    }

    /// The introductions of the proposition with this canonical name.
    pub(crate) fn introductions_of(&self, canonical: &str) -> &[String] {
        self.prop_intros.get(canonical).map_or(&[], Vec::as_slice)
    }

    fn require_module_path_available(
        &self,
        path: &str,
        claimant: &ModuleUnitOwner,
        span: &Span,
    ) -> Result<(), ElabError> {
        if let Some(owner) = self.module_path_owners.get(path) {
            if owner != claimant {
                return Err(ElabError::ModuleOwnerClash {
                    path: path.to_string(),
                    owner: owner.description(),
                    claimant: claimant.description(),
                    span: span.clone(),
                });
            }
        }
        Ok(())
    }

    fn record_module_paths(
        &mut self,
        paths: impl IntoIterator<Item = String>,
        owner: &ModuleUnitOwner,
    ) {
        for path in paths {
            self.module_path_owners.insert(path, owner.clone());
        }
    }

    /// The root scope every source entry starts from (spec 33 §3.3): the
    /// compiler vocabulary captured at the pre-source boundary, and none of
    /// the prelude registration's own locals.
    fn fresh_root_scope(&self) -> Scope {
        let mut scope = Scope::with_kernel_names(self.strict_builtin_names.clone());
        scope.private_ids.clone_from(&self.private_ids);
        scope
    }

    pub(crate) fn finish_prelude_source_registration(&mut self) {
        self.pre_source_open = false;
        self.root_scope = self.fresh_root_scope();
    }

    pub(crate) fn forget_root_exports(&mut self) {
        self.root_export_ids.clear();
    }

    /// The public names of a loaded file unit, or of the first source since the prelude.
    pub(crate) fn public_ids(
        &self,
        module: Option<&str>,
    ) -> impl Iterator<Item = (&String, &ken_kernel::GlobalId)> {
        let ids = match module {
            Some(module) => self.file_export_ids.get(module).and_then(|m| m.get(module)),
            None => self.root_export_ids.values().next(),
        };
        ids.into_iter().flatten()
    }

    /// The file module that declares `id`, if this run loaded it from its source.
    pub(crate) fn declaring_module(&self, id: ken_kernel::GlobalId) -> Option<&str> {
        let own = |(_, (first, after)): &(&String, &(u32, u32))| (*first..*after).contains(&id.0);
        let mut units = self.unit_numbers.iter();
        units.find(own).map(|(module, _)| module.as_str())
    }

    /// Whether this run loaded the file module from its source.
    pub(crate) fn has_loaded(&self, module: &str) -> bool {
        self.unit_numbers.contains_key(module)
    }

    /// Whether the prelude keeps `id` from every source.
    pub(crate) fn is_withheld(&self, id: ken_kernel::GlobalId) -> bool {
        self.private_ids.contains(&id)
    }

    pub(crate) fn source_name_for_report(&self, id: ken_kernel::GlobalId) -> Option<&str> {
        self.source_names_by_id.get(&id).map(String::as_str)
    }

    pub(crate) fn loaded_results_for_report(
        &self,
    ) -> &HashMap<String, Vec<crate::elab::ElabResult>> {
        &self.loaded_unit_results
    }

    /// Exact owning results, excluding imports and checked document fences.
    pub fn root_results_for_report(&self, module: &str) -> Option<&[crate::elab::ElabResult]> {
        self.loaded_unit_results.get(module).map(Vec::as_slice)
    }

    pub(crate) fn scrub_global_ids(&mut self, removed: &HashSet<ken_kernel::GlobalId>) {
        self.declaration_descriptions
            .retain(|id, _| !removed.contains(id));
        self.source_names_by_id
            .retain(|id, _| !removed.contains(id));
        self.minted_spellings.retain(|id, _| !removed.contains(id));
        self.root_scope.scrub_global_ids(removed);
        for scope in self.loaded_unit_scopes.values_mut() {
            scope.scrub_global_ids(removed);
        }
        for ids in self.loaded_units.values_mut() {
            ids.retain(|id| !removed.contains(id));
        }
        self.file_export_ids.retain(|_, modules| {
            modules.retain(|_, ids| {
                ids.retain(|_, id| !removed.contains(id));
                !ids.is_empty()
            });
            !modules.is_empty()
        });
        for ids in self.root_export_ids.values_mut() {
            ids.retain(|_, id| !removed.contains(id));
        }
        for provenance in self.export_provenance.values_mut() {
            provenance.member_ids.retain(|_, ids| {
                ids.retain(|_, id| !removed.contains(id));
                !ids.is_empty()
            });
        }
        self.constructor_members.retain(|parent, members| {
            members.retain(|_, id| !removed.contains(id));
            !removed.contains(parent)
        });
        self.private_ids.retain(|id| !removed.contains(id));
        self.library_names.retain(|id, _| !removed.contains(id));
        self.scoped_constructor_types
            .retain(|id| !removed.contains(id));
        self.prelude_floor_ids.retain(|_, id| !removed.contains(id));
    }
}

/// The complete Ken-defined always-present identity floor (`30-taxonomy §4`).
///
/// Strict resolution consults [`is_prelude_floor_name`] so the configured
/// identity inventory has one source of truth. Its signature arm is independently
/// derived from every primitive declaration type by the realization controls;
/// Internally provisioned members have separate exact-ID witnesses.
pub const PRELUDE_FLOOR_NAMES: [&str; 64] = [
    "Auth",
    "Bool",
    "Bottom",
    "BufferSpan",
    "Decimal",
    "Deadline",
    "Char",
    "ChildExit",
    "ConsoleOp",
    "ConsoleStream",
    "Coproduct",
    "CreatePolicy",
    "DirEntry",
    "DirectoryHandle",
    "DirectoryProgress",
    "Equal",
    "ExitCode",
    "FileError",
    "FileKind",
    "FileMetadata",
    "FileOperation",
    "FileTime",
    "GroupAccount",
    "HostIO",
    "IOError",
    "ITree",
    "Instant",
    "List",
    "MappingProt",
    "MonotonicInstant",
    "Nat",
    "Option",
    "Pair",
    "ProcessIdentity",
    "ProcessInput",
    "Prod",
    "ProgramCaps",
    "Prop",
    "Proved",
    "ReadProgress",
    "Nonblocking",
    "ReadResult",
    "ResourceError",
    "ResourceKind",
    "ResourceOpenMode",
    "Result",
    "SocketAddress",
    "StateOp",
    "SystemNames",
    "SystemProcessors",
    "Top",
    "TransferCount",
    "Unit",
    "UserAccount",
    "Utf8Error",
    "WriteProgress",
    "eqChar",
    "console_resp",
    "itree_bind",
    "resp_coproduct",
    "resp_state",
    "run_state",
    "state_get",
    "state_put",
];

/// Each checked package identity has exactly one explicit-import home. The
/// pre-source ID is bound only in that home's scope, then published by its
/// ordinary `export`; it does not become an ambient floor binding.
pub const PRELUDE_PACKAGE_HOMES: [(&str, &str); 313] = [
    ("Capability.Console.Text", "IO"),
    ("Capability.Console.Text", "write"),
    ("Capability.Console.Text", "read"),
    ("Capability.Console.Text", "print_line"),
    ("Capability.Console.Text", "flush"),
    ("Capability.Console.Text", "is_terminal"),
    ("Core.Classes.LawfulClasses", "charToInt"),
    ("Core.Classes.LawfulClasses", "leqChar"),
    ("Core.Classes.LawfulClasses", "intToChar"),
    ("Core.Classes.LawfulClasses", "isScalar"),
    ("Core.Classes.LawfulClasses", "inRangeBool"),
    ("Core.Effect.Coproduct", "inject_l"),
    ("Core.Effect.Coproduct", "inject_r"),
    ("Data.Numeric.FixedWidth", "intToInt8"),
    ("Data.Numeric.FixedWidth", "intToInt16"),
    ("Data.Numeric.FixedWidth", "intToInt32"),
    ("Data.Numeric.FixedWidth", "intToInt64"),
    ("Data.Numeric.FixedWidth", "intToUInt8"),
    ("Data.Numeric.FixedWidth", "intToUInt16"),
    ("Data.Numeric.FixedWidth", "intToUInt32"),
    ("Data.Numeric.FixedWidth", "intToUInt64"),
    ("Data.Numeric.FixedWidth", "checkedAddInt8"),
    ("Data.Numeric.FixedWidth", "saturatingAddInt8"),
    ("Data.Numeric.FixedWidth", "checkedSubInt8"),
    ("Data.Numeric.FixedWidth", "saturatingSubInt8"),
    ("Data.Numeric.FixedWidth", "checkedMulInt8"),
    ("Data.Numeric.FixedWidth", "saturatingMulInt8"),
    ("Data.Numeric.FixedWidth", "checkedAddInt16"),
    ("Data.Numeric.FixedWidth", "saturatingAddInt16"),
    ("Data.Numeric.FixedWidth", "checkedSubInt16"),
    ("Data.Numeric.FixedWidth", "saturatingSubInt16"),
    ("Data.Numeric.FixedWidth", "checkedMulInt16"),
    ("Data.Numeric.FixedWidth", "saturatingMulInt16"),
    ("Data.Numeric.FixedWidth", "checkedAddInt32"),
    ("Data.Numeric.FixedWidth", "saturatingAddInt32"),
    ("Data.Numeric.FixedWidth", "checkedSubInt32"),
    ("Data.Numeric.FixedWidth", "saturatingSubInt32"),
    ("Data.Numeric.FixedWidth", "checkedMulInt32"),
    ("Data.Numeric.FixedWidth", "saturatingMulInt32"),
    ("Data.Numeric.FixedWidth", "checkedAddInt64"),
    ("Data.Numeric.FixedWidth", "saturatingAddInt64"),
    ("Data.Numeric.FixedWidth", "checkedSubInt64"),
    ("Data.Numeric.FixedWidth", "saturatingSubInt64"),
    ("Data.Numeric.FixedWidth", "checkedMulInt64"),
    ("Data.Numeric.FixedWidth", "saturatingMulInt64"),
    ("Data.Numeric.FixedWidth", "checkedAddUInt8"),
    ("Data.Numeric.FixedWidth", "saturatingAddUInt8"),
    ("Data.Numeric.FixedWidth", "checkedSubUInt8"),
    ("Data.Numeric.FixedWidth", "saturatingSubUInt8"),
    ("Data.Numeric.FixedWidth", "checkedMulUInt8"),
    ("Data.Numeric.FixedWidth", "saturatingMulUInt8"),
    ("Data.Numeric.FixedWidth", "checkedAddUInt16"),
    ("Data.Numeric.FixedWidth", "saturatingAddUInt16"),
    ("Data.Numeric.FixedWidth", "checkedSubUInt16"),
    ("Data.Numeric.FixedWidth", "saturatingSubUInt16"),
    ("Data.Numeric.FixedWidth", "checkedMulUInt16"),
    ("Data.Numeric.FixedWidth", "saturatingMulUInt16"),
    ("Data.Numeric.FixedWidth", "checkedAddUInt32"),
    ("Data.Numeric.FixedWidth", "saturatingAddUInt32"),
    ("Data.Numeric.FixedWidth", "checkedSubUInt32"),
    ("Data.Numeric.FixedWidth", "saturatingSubUInt32"),
    ("Data.Numeric.FixedWidth", "checkedMulUInt32"),
    ("Data.Numeric.FixedWidth", "saturatingMulUInt32"),
    ("Data.Numeric.FixedWidth", "checkedAddUInt64"),
    ("Data.Numeric.FixedWidth", "saturatingAddUInt64"),
    ("Data.Numeric.FixedWidth", "checkedSubUInt64"),
    ("Data.Numeric.FixedWidth", "saturatingSubUInt64"),
    ("Data.Numeric.FixedWidth", "checkedMulUInt64"),
    ("Data.Numeric.FixedWidth", "saturatingMulUInt64"),
    ("Data.Numeric.FixedWidth", "RangeError"),
    ("Data.Numeric.FixedWidth", "MkRangeError"),
    ("Data.Numeric.FixedWidth", "intToUSize"),
    ("Data.Numeric.FixedWidth", "intToISize"),
    ("Data.Numeric.FixedWidth", "intToCInt"),
    ("Capability.Filesystem.Authority", "FS"),
    ("Capability.Filesystem.Authority", "read_bytes"),
    ("Capability.Filesystem.Authority", "write_file"),
    ("Capability.Filesystem.Authority", "append_file"),
    ("Capability.Filesystem.Authority", "change_mode"),
    ("Capability.Filesystem.Authority", "change_entry_mode"),
    ("Capability.Filesystem.Authority", "create_directory"),
    ("Capability.Filesystem.Authority", "create_private_directory"),
    ("Capability.Filesystem.Authority", "withDirectory"),
    ("Capability.Filesystem.Authority", "withCapabilityAt"),
    ("Capability.Filesystem.Authority", "withEntryCapabilityAt"),
    ("Capability.Filesystem.Authority", "remove_directory"),
    ("Capability.Filesystem.Authority", "remove_file"),
    ("Capability.Filesystem.Authority", "rename_file"),
    ("Capability.Filesystem.Authority", "file_metadata"),
    ("Capability.Filesystem.Authority", "read_link"),
    ("Capability.Filesystem.Authority", "create_symbolic_link"),
    ("Capability.Filesystem.Authority", "create_hard_link"),
    ("Capability.Filesystem.Authority", "set_entry_times"),
    ("Capability.Filesystem.Authority", "set_times"),
    ("Capability.Filesystem.Authority", "change_entry_owner"),
    ("Capability.Filesystem.Authority", "change_owner"),
    ("Capability.System.Buffer", "freeze"),
    ("Capability.System.Buffer", "thaw"),
    ("Capability.System.Buffer", "BufferWindow"),
    ("Capability.System.Buffer", "MkBufferWindow"),
    ("Capability.System.Buffer", "buffer_span_length"),
    ("Capability.System.Buffer", "buffer_span_budget"),
    ("Capability.System.Buffer", "transfer_count_int"),
    ("Capability.System.Buffer", "transfer_count_nat"),
    ("Capability.System.Buffer", "transfer_count_remaining"),
    ("Capability.System.Buffer", "transfer_count_positive"),
    ("Capability.System.Buffer", "transfer_count_positive_prop"),
    ("Capability.System.Buffer", "transfer_count_predecessor"),
    ("Capability.System.Buffer", "transfer_count_nat_succ"),
    ("Capability.System.IO", "writeAt"),
    ("Capability.System.IO", "readNext"),
    ("Capability.System.IO", "writeNext"),
    ("Capability.System.IO", "setLength"),
    ("Capability.System.IO", "sync"),
    ("Capability.System.IO", "writeAll"),
    ("Capability.System.IO", "write_all_exact_prefix_prop"),
    ("Capability.System.IO", "write_all_exact_prefix_prop::exact_prefix"),
    ("Capability.System.IO", "write_all_advance_start_prop"),
    ("Capability.System.IO", "write_all_advance_start"),
    ("Capability.System.Resource", "resourceMetadata"),
    ("Capability.System.Resource", "ResourceBodyResult"),
    ("Capability.System.Resource", "ResourceBodyOk"),
    ("Capability.System.Resource", "ResourceBodyErr"),
    ("Capability.System.Resource", "ResourceBracketResult"),
    ("Capability.System.Resource", "ResourceBracketOk"),
    ("Capability.System.Resource", "ResourceBracketBodyError"),
    ("Capability.System.Resource", "ResourceBracketReleaseError"),
    ("Capability.System.Resource", "ResourceBracketBodyAndReleaseError"),
    ("Capability.Process.Exit", "host_program"),
    ("Capability.Process.Exit", "host_program_then"),
    ("Capability.Process.Exit", "host_console"),
    ("Capability.System.Resource", "withResource"),
    ("Capability.System.Resource", "withStandardStream"),
    ("Capability.System.Resource", "withBuffer"),
    ("Capability.System.Resource", "withMapping"),
    ("Capability.System.Resource", "release"),
    ("Capability.System.IO", "readAt"),
    ("Capability.System.IO", "readDirectoryBatch"),
    ("Capability.System.IO", "spanBytes"),
    ("Capability.Filesystem.Authority", "readFile"),
    ("Capability.Filesystem.Authority", "writeFile"),
    ("Capability.System.Buffer", "BufferHandle"),
    ("Capability.Process.Exit", "host_fs"),
    ("Capability.Process.Exit", "host_pure"),
    ("Capability.Process.Exit", "host_bind"),
    ("Capability.Process.Exit", "host_clock"),
    ("Capability.Process.Exit", "host_entropy"),
    ("Capability.Time.WallClock", "ClockIO"),
    ("Capability.Time.WallClock", "wall_now"),
    ("Capability.Time.Monotonic", "monotonic_now"),
    ("Capability.Time.Monotonic", "sleep_until"),
    ("Capability.System.Entropy", "EntropyIO"),
    ("Capability.System.Entropy", "random_bytes"),
    ("Capability.System.Mapping", "MappingHandle"),
    ("Capability.System.Mapping", "MappingWindow"),
    ("Capability.System.Mapping", "MkMappingWindow"),
    ("Capability.System.Mapping", "MappingSource"),
    ("Capability.System.Mapping", "Anonymous"),
    ("Capability.System.Mapping", "FileBacked"),
    ("Capability.System.Mapping", "mapBytes"),
    ("Capability.System.Mapping", "mapWrite"),
    ("Capability.Process.Child", "ChildStdio"),
    ("Capability.Process.Child", "ChildPipe"),
    ("Capability.Process.Child", "ChildNull"),
    ("Capability.Process.Child", "ChildInherit"),
    ("Capability.Process.Child", "spawn_plan"),
    ("Capability.Process.Child", "with_environment"),
    ("Capability.Process.Child", "with_stdin"),
    ("Capability.Process.Child", "with_stdout"),
    ("Capability.Process.Child", "withChild"),
    ("Capability.Process.Child", "wait_child"),
    ("Capability.Process.Child", "take_stdout"),
    ("Capability.Process.Child", "read_pipe"),
    ("Capability.Process.Child", "write_pipe"),
    ("Capability.Process.Child", "close_pipe_write"),
    ("Capability.Process.Child", "close_pipe_read"),
    ("Capability.Process.Child", "SpawnPlan"),
    ("Capability.Process.Child", "with_stderr"),
    ("Capability.Process.Child", "take_stdin"),
    ("Capability.Process.Child", "take_stderr"),
    ("Capability.Process.Child", "ChildSignal"),
    ("Capability.Process.Child", "SignalHangup"),
    ("Capability.Process.Child", "SignalInterrupt"),
    ("Capability.Process.Child", "SignalQuit"),
    ("Capability.Process.Child", "SignalKill"),
    ("Capability.Process.Child", "SignalUser1"),
    ("Capability.Process.Child", "SignalUser2"),
    ("Capability.Process.Child", "SignalTerminate"),
    ("Capability.Process.Child", "SignalContinue"),
    ("Capability.Process.Child", "signal_child"),
    ("Capability.Process.Child", "change_niceness"),
    ("Capability.Net.Stream", "with_socket_accept_nonblocking"),
    ("Capability.Net.Stream", "receive_socket_nonblocking"),
    ("Capability.Net.Stream", "send_socket_nonblocking"),
    ("Capability.Net.Stream", "SocketShutdown"),
    ("Capability.Net.Stream", "ShutdownRead"),
    ("Capability.Net.Stream", "ShutdownWrite"),
    ("Capability.Net.Stream", "ShutdownBoth"),
    ("Capability.Net.Stream", "SocketTarget"),
    ("Capability.Net.Stream", "ListeningSocket"),
    ("Capability.Net.Stream", "ConnectedSocket"),
    ("Capability.Net.Stream", "socket_unix_path"),
    ("Capability.Net.Stream", "private_socket_ipv4_octets"),
    ("Capability.Net.Stream", "private_socket_ipv6_octets"),
    ("Capability.Net.Stream", "with_socket_listener"),
    ("Capability.Net.Stream", "with_socket_accept"),
    ("Capability.Net.Stream", "with_socket_connection"),
    ("Capability.Net.Stream", "receive_socket"),
    ("Capability.Net.Stream", "send_socket"),
    ("Capability.Net.Stream", "shutdown_socket"),
    ("Capability.Net.Stream", "close_socket"),
    ("Capability.Net.Stream", "socket_local_address"),
    ("Capability.Net.Datagram", "receive_datagram_nonblocking"),
    ("Capability.Net.Datagram", "send_datagram_nonblocking"),
    ("Capability.Net.Datagram", "DatagramFit"),
    ("Capability.Net.Datagram", "WholeDatagram"),
    ("Capability.Net.Datagram", "TruncatedDatagram"),
    ("Capability.Net.Datagram", "DatagramReceipt"),
    ("Capability.Net.Datagram", "EmptyDatagram"),
    ("Capability.Net.Datagram", "ReceivedDatagram"),
    ("Capability.Net.Datagram", "with_datagram_socket"),
    ("Capability.Net.Datagram", "send_datagram"),
    ("Capability.Net.Datagram", "receive_datagram"),
    ("Capability.Net.Datagram", "datagram_local_address"),
    ("Capability.Net.Option", "StreamOption"),
    ("Capability.Net.Option", "NoDelay"),
    ("Capability.Net.Option", "KeepAlive"),
    ("Capability.Net.Option", "with_reusable_socket_listener"),
    ("Capability.Net.Option", "set_stream_option"),
    ("Capability.Net.Option", "stream_option"),
    ("Capability.Net.Resolve", "resolve_name"),
    ("Capability.System.Readiness", "ReadinessInterest"),
    ("Capability.System.Readiness", "ReadinessMode"),
    ("Capability.System.Readiness", "ReadinessEvent"),
    ("Capability.System.Readiness", "ReadinessOutcome"),
    ("Capability.System.Readiness", "ReadableInterest"),
    ("Capability.System.Readiness", "WritableInterest"),
    ("Capability.System.Readiness", "PeerClosedInterest"),
    ("Capability.System.Readiness", "ChildExitedInterest"),
    ("Capability.System.Readiness", "LevelTriggered"),
    ("Capability.System.Readiness", "EdgeTriggered"),
    ("Capability.System.Readiness", "OneShot"),
    ("Capability.System.Readiness", "MemberReady"),
    ("Capability.System.Readiness", "MemberReleased"),
    ("Capability.System.Readiness", "ReadinessReady"),
    ("Capability.System.Readiness", "ReadinessExpired"),
    ("Capability.System.Readiness", "with_readiness_set"),
    ("Capability.System.Readiness", "readiness_register"),
    ("Capability.System.Readiness", "readiness_deregister"),
    ("Capability.System.Readiness", "readiness_wait"),
    ("Capability.System.Readiness", "with_event_counter"),
    ("Capability.System.Readiness", "event_counter_add"),
    ("Capability.System.Readiness", "event_counter_take"),
    ("Capability.System.Readiness", "readiness_rearm"),
    ("Capability.System.Readiness", "with_monotonic_timer"),
    ("Capability.System.Readiness", "monotonic_timer_arm"),
    ("Capability.System.Readiness", "monotonic_timer_disarm"),
    ("Capability.System.Readiness", "monotonic_timer_take"),
    ("Capability.System.Readiness", "Signal"),
    ("Capability.System.Readiness", "Hangup"),
    ("Capability.System.Readiness", "Interrupt"),
    ("Capability.System.Readiness", "User1"),
    ("Capability.System.Readiness", "User2"),
    ("Capability.System.Readiness", "Terminate"),
    ("Capability.System.Readiness", "with_signal_claim"),
    ("Capability.System.Readiness", "signal_claim_take"),
    ("Capability.System.Host", "system_names"),
    ("Capability.System.Host", "system_processors"),
    ("Capability.System.Host", "process_identity"),
    ("Capability.System.Host", "user_by_number"),
    ("Capability.System.Host", "user_by_name"),
    ("Capability.System.Host", "group_by_number"),
    ("Capability.System.Host", "group_by_name"),
    ("Capability.System.Host", "user_groups"),
    ("Capability.System.Host", "niceness"),
    ("Capability.System.HostModel", "SpanTold"),
    ("Capability.System.HostModel", "MkSpanTold"),
    ("Capability.System.HostModel", "ReadTold"),
    ("Capability.System.HostModel", "ReadToldSome"),
    ("Capability.System.HostModel", "ReadToldEof"),
    ("Capability.System.HostModel", "HostRequest"),
    ("Capability.System.HostModel", "AskOpen"),
    ("Capability.System.HostModel", "AskBuffer"),
    ("Capability.System.HostModel", "AskReadNext"),
    ("Capability.System.HostModel", "AskFreeze"),
    ("Capability.System.HostModel", "AskMetadata"),
    ("Capability.System.HostModel", "AskClose"),
    ("Capability.System.HostModel", "AskConsole"),
    ("Capability.System.HostModel", "AskOther"),
    ("Capability.System.HostModel", "HostReply"),
    ("Capability.System.HostModel", "answer_told"),
    ("Capability.System.HostModel", "span_told"),
    ("Capability.System.HostModel", "told_length"),
    ("Capability.System.HostModel", "buffer_told"),
    ("Capability.System.HostModel", "read_told"),
    ("Capability.System.HostModel", "HostAnswers"),
    ("Capability.System.HostModel", "HostAgrees"),
    ("Capability.System.HostModel", "run_host"),
    ("Capability.System.HostModel", "run_result"),
    ("Capability.System.HostModel", "run_world"),
    ("Capability.System.HostModel", "run_host_next"),
    ("Capability.System.HostModel", "run_host_pure"),
    ("Capability.System.HostModel", "run_host_bind"),
    ("Capability.System.HostModel", "FirstAnswerAgrees"),
    ("Capability.System.HostModel", "first_answer_agrees"),
    ("Capability.System.HostModel", "settled"),
    ("Capability.System.HostModel", "ResourceRun"),
    ("Capability.System.HostModel", "run_host_with_resource"),
    ("Capability.System.HostModel", "BufferRun"),
    ("Capability.System.HostModel", "run_host_with_buffer"),
    ("Capability.System.HostModel", "read_window"),
    ("Capability.System.HostModel", "ReadNextRun"),
    ("Capability.System.HostModel", "run_host_read_next"),
];

/// Checked bindings admitted with the exact compiler-bootstrap `Pair` type.
/// These are not type-floor members and do not increase its type count.
pub const PRELUDE_COMPANION_BINDING_NAMES: [&str; 3] = ["mk_pair", "pair_fst", "pair_snd"];

pub fn is_prelude_floor_name(name: &str) -> bool {
    PRELUDE_FLOOR_NAMES.contains(&name)
}

fn term_mentions_global(term: &ken_kernel::Term, target: ken_kernel::GlobalId) -> bool {
    match term {
        ken_kernel::Term::Const { id, .. }
        | ken_kernel::Term::IndFormer { id, .. }
        | ken_kernel::Term::Constructor { id, .. }
            if *id == target =>
        {
            true
        }
        ken_kernel::Term::Elim { fam, .. } if *fam == target => true,
        _ => term
            .children()
            .into_iter()
            .any(|child| term_mentions_global(child, target)),
    }
}

impl ModuleState {
    pub(crate) fn loaded_unit_count(&self) -> usize {
        self.loaded_units.len()
    }

    pub(crate) fn boundary_header(&self) -> Option<&BoundaryHeader> {
        self.boundary_header.as_ref()
    }

    pub(crate) fn restore_boundary_header(&mut self, header: Option<BoundaryHeader>) {
        self.boundary_header = header;
    }

    /// Hide the complete closed prelude roster by checked identity, including
    /// aliases installed under a different spelling. Resolve the whole roster
    /// before changing either namespace so a missing entry cannot silently
    /// leave some private members accessible.
    pub(crate) fn hide_prelude_names(
        &mut self,
        globals: &mut HashMap<String, ken_kernel::GlobalId>,
        names: &[&str],
    ) -> Result<(), ElabError> {
        let ids = names
            .iter()
            .map(|name| {
                globals.get(*name).copied().ok_or_else(|| {
                    ElabError::Internal(format!("prelude private name `{name}` is missing"))
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        self.private_ids.extend(ids);
        // The root scope is persistent across calls. File and inline scopes
        // copy this immutable post-prelude roster when they are created.
        self.root_scope.private_ids.clone_from(&self.private_ids);
        globals.retain(|_, id| !self.private_ids.contains(id));
        if globals.values().any(|id| self.private_ids.contains(id)) {
            return Err(ElabError::Internal(
                "prelude private identity remains visible after hiding".into(),
            ));
        }
        Ok(())
    }

    pub(crate) fn install_prelude_floor(&mut self) {
        // `30-taxonomy §4` derives this exact closed set from the built-in
        // primitive signatures. Other definitions constructed in prelude.rs
        // are package-level conveniences, not unshadowable prelude members.
        self.prelude_names = PRELUDE_FLOOR_NAMES
            .into_iter()
            .map(str::to_string)
            .collect();
    }

    /// Rename only the surface binding of an already checked prelude type.
    /// The pre-source names and artifact symbols were captured before this
    /// move; the kernel family and all constructor IDs remain unchanged.
    pub(crate) fn rename_prelude_source_type(
        &mut self,
        env: &ken_kernel::GlobalEnv,
        globals: &mut HashMap<String, ken_kernel::GlobalId>,
        from: &str,
        to: &str,
    ) -> Result<ken_kernel::GlobalId, ElabError> {
        let id = globals.get(from).copied().ok_or_else(|| {
            ElabError::Internal(format!("prelude source type `{from}` is missing"))
        })?;
        if env.inductive(id).is_none() || globals.contains_key(to) {
            return Err(ElabError::Internal(format!(
                "prelude source type `{from}` cannot move to `{to}`"
            )));
        }
        let root = &mut self.root_scope;
        if root.bindings.get(from).map(String::as_str) != Some(from)
            || root.checked_local_ids.get(from) != Some(&id)
            || root.bindings.contains_key(to)
        {
            return Err(ElabError::Internal(format!(
                "prelude source type `{from}` has inconsistent root binding"
            )));
        }
        root.bindings.remove(from);
        root.locals.remove(from);
        root.current_local_names.remove(from);
        root.checked_local_ids.remove(from);
        root.binding_ids.remove(from);
        root.bindings.insert(to.to_string(), to.to_string());
        root.locals.insert(to.to_string());
        root.checked_local_ids.insert(to.to_string(), id);
        globals.remove(from);
        globals.insert(to.to_string(), id);
        Ok(id)
    }

    /// Move one entire checked family's constructor bindings to `T.C`.
    /// Membership is keyed on the parent ID recorded at declaration time;
    /// a later same-spelling source constructor cannot be moved or selected.
    pub(crate) fn scope_constructor_family(
        &mut self,
        env: &ken_kernel::GlobalEnv,
        globals: &mut HashMap<String, ken_kernel::GlobalId>,
        parent_id: ken_kernel::GlobalId,
        parent_name: &str,
    ) -> Result<(), ElabError> {
        let family = env.inductive(parent_id).ok_or_else(|| {
            ElabError::Internal(format!("scoped family `{parent_name}` is not inductive"))
        })?;
        let checked: HashSet<_> = family.constructors.iter().map(|c| c.id).collect();
        // Surface `data` populates constructor_members and root locals; a
        // kernel-registered family such as ProgramCaps has neither. Discover
        // its checked constructor IDs from the complete kernel family, never
        // from a spelling alone, before moving its visible bindings.
        let has_root_locals = self.constructor_members.contains_key(&parent_id);
        let members = self
            .constructor_members
            .get(&parent_id)
            .cloned()
            .unwrap_or_else(|| {
                globals
                    .iter()
                    .filter(|(_, id)| checked.contains(id))
                    .map(|(name, id)| (name.clone(), *id))
                    .collect()
            });
        if members.len() != checked.len()
            || members.values().copied().collect::<HashSet<_>>() != checked
            || globals.get(parent_name) != Some(&parent_id)
        {
            return Err(ElabError::Internal(format!(
                "scoped family `{parent_name}` is not its complete checked constructor family"
            )));
        }
        for (leaf, id) in &members {
            if globals.get(leaf) != Some(id)
                || globals.contains_key(&format!("{parent_name}.{leaf}"))
                || (has_root_locals
                    && (self.root_scope.bindings.get(leaf).map(String::as_str) != Some(leaf)
                        || self.root_scope.checked_local_ids.get(leaf) != Some(id)))
                || (!has_root_locals
                    && (self.root_scope.bindings.contains_key(leaf)
                        || self.root_scope.checked_local_ids.contains_key(leaf)))
            {
                return Err(ElabError::Internal(format!(
                    "scoped family `{parent_name}` member `{leaf}` has an inconsistent binding"
                )));
            }
        }
        for (leaf, id) in &members {
            globals.remove(leaf);
            globals.insert(format!("{parent_name}.{leaf}"), *id);
            // The prelude's initial `data` admission also installed each
            // constructor as a root-scope local. Its removal is necessary:
            // otherwise a later selective import of bare `Buffer` would
            // collide with a phantom prelude local despite no bare B entry.
            self.root_scope.bindings.remove(leaf);
            self.root_scope.checked_local_ids.remove(leaf);
            self.root_scope.current_local_names.remove(leaf);
            self.root_scope.locals.remove(leaf);
            // The bare name is free again, also for a later declaration of the prelude.
            self.package_definitions.remove(leaf);
        }
        self.constructor_members.insert(parent_id, members);
        self.scoped_constructor_types.insert(parent_id);
        Ok(())
    }

    /// The bare leaf of each constructor of a scoped family, keyed by its
    /// checked id. Scoping changes only source bindings (`34 §1.1`), so
    /// artifact symbols are formed from these leaves, not from `T.C`.
    pub(crate) fn scoped_constructor_leaves(
        &self,
        parent_id: ken_kernel::GlobalId,
    ) -> Option<BTreeMap<ken_kernel::GlobalId, String>> {
        if !self.scoped_constructor_types.contains(&parent_id) {
            return None;
        }
        self.constructor_members.get(&parent_id).map(|members| {
            members
                .iter()
                .map(|(leaf, id)| (*id, leaf.clone()))
                .collect()
        })
    }

    /// Checked pre-source package identities granted in `module`'s own
    /// scope; empty for every other module.
    pub(crate) fn package_home_ids(&self, module: &str) -> &[(String, ken_kernel::GlobalId)] {
        self.package_home_ids.get(module).map_or(&[], Vec::as_slice)
    }

    /// A raw declaration is a checked local of the continuing root scope.
    /// Reject a collision before allocating its ID: an earlier selective
    /// import or local must never be replaced by an unrelated raw postulate.
    pub(crate) fn check_raw_root_binding(&self, name: &str) -> Result<(), ElabError> {
        if let Some(existing) = self.root_scope.bindings.get(name) {
            return Err(ElabError::AmbiguousReference {
                name: name.to_string(),
                sources: vec![existing.clone(), format!("{name} (raw postulate)")],
                span: Span::zero(),
            });
        }
        Ok(())
    }

    pub(crate) fn bind_raw_root(&mut self, name: &str, id: ken_kernel::GlobalId) {
        self.root_scope
            .bindings
            .insert(name.to_string(), name.to_string());
        self.root_scope.binding_ids.insert(name.to_string(), id);
        self.root_scope.raw_root_ids.insert(name.to_string(), id);
        self.root_scope.locals.insert(name.to_string());
    }

    /// Checked identities `package` publishes in this run, including selected
    /// facade identities; empty for a package the run has not loaded.
    pub(crate) fn package_export_ids(&self, package: &str) -> HashSet<ken_kernel::GlobalId> {
        self.file_export_ids
            .get(package)
            .or_else(|| self.export_provenance.get(package).map(|p| &p.member_ids))
            .into_iter()
            .flat_map(|tables| tables.values().flat_map(|members| members.values().copied()))
            .collect()
    }

    pub(crate) fn capture_strict_builtin_names(
        &mut self,
        env: &ken_kernel::GlobalEnv,
        globals: &HashMap<String, ken_kernel::GlobalId>,
        native_trusted_base: &std::collections::BTreeSet<ken_kernel::GlobalId>,
        state_bindings: [(ken_kernel::GlobalId, &str); 3],
    ) -> Result<(), ElabError> {
        let floor_ids: HashMap<_, _> = PRELUDE_FLOOR_NAMES
            .iter()
            .map(|name| {
                globals
                    .get(*name)
                    .copied()
                    .map(|id| (name.to_string(), id))
                    .ok_or_else(|| {
                        ElabError::Internal(format!(
                            "prelude type-floor member `{name}` has no pre-source identity"
                        ))
                    })
            })
            .collect::<Result<_, _>>()?;
        let floor_formers: HashSet<_> = floor_ids.values().copied().collect();
        let pair_id = globals.get("Pair").copied().ok_or_else(|| {
            ElabError::Internal(
                "prelude type-floor member `Pair` has no pre-source identity".to_string(),
            )
        })?;

        let companion_bindings = PRELUDE_COMPANION_BINDING_NAMES
            .iter()
            .map(|name| {
                let id = globals.get(*name).copied().ok_or_else(|| {
                    ElabError::Internal(format!(
                        "prelude Pair companion `{name}` has no pre-source identity"
                    ))
                })?;
                if !matches!(env.lookup(id), Some(ken_kernel::Decl::Transparent { .. })) {
                    return Err(ElabError::Internal(format!(
                        "prelude Pair companion `{name}` is not checked-transparent"
                    )));
                }
                let (_, ty) = env.const_type(id).ok_or_else(|| {
                    ElabError::Internal(format!(
                        "prelude Pair companion `{name}` is not a checked constant"
                    ))
                })?;
                if !term_mentions_global(&ty, pair_id) {
                    return Err(ElabError::Internal(format!(
                        "prelude Pair companion `{name}` is not keyed to the exact Pair identity"
                    )));
                }
                Ok((name.to_string(), id))
            })
            .collect::<Result<Vec<_>, _>>()?;

        // A fixed proof constant is neither a type-floor member nor a
        // postulate. Validate its kernel identity before reserving its name.
        require_fixed_proved_identity(env, globals)?;

        self.prelude_floor_ids = floor_ids;
        self.prelude_binding_names = self.prelude_names.clone();
        self.strict_builtin_names = globals
            .iter()
            .filter_map(|(name, id)| {
                let floor_parent = env
                    .constructor(*id)
                    .map(|(parent, _)| parent.id)
                    .filter(|parent| floor_formers.contains(parent));
                if let Some(parent) = floor_parent {
                    if self.scoped_constructor_types.contains(&parent) {
                        let family_name = self
                            .prelude_floor_ids
                            .iter()
                            .find_map(|(name, id)| (*id == parent).then_some(name.as_str()))?;
                        let leaf = name.strip_prefix(&format!("{family_name}."))?;
                        self.constructor_members
                            .entry(parent)
                            .or_default()
                            .insert(leaf.to_string(), *id);
                    } else {
                        self.constructor_members
                            .entry(parent)
                            .or_default()
                            .insert(name.clone(), *id);
                        self.prelude_binding_names.insert(name.clone());
                    }
                }
                (native_trusted_base.contains(id) || floor_parent.is_some()).then_some(name.clone())
            })
            .collect();
        for (name, parent) in &self.prelude_floor_ids {
            if let Some(ind) = env.inductive(*parent) {
                let actual: HashSet<_> = ind.constructors.iter().map(|c| c.id).collect();
                let selected: HashSet<_> = self
                    .constructor_members
                    .get(parent)
                    .into_iter()
                    .flat_map(|members| members.values().copied())
                    .collect();
                if actual != selected {
                    return Err(ElabError::Internal(format!(
                        "floor family `{name}` has incomplete checked constructor bindings"
                    )));
                }
            }
        }
        for (name, _) in companion_bindings {
            self.prelude_binding_names.insert(name.clone());
            self.strict_builtin_names.insert(name);
        }
        self.prelude_binding_names.insert("Proved".to_string());
        self.strict_builtin_names.insert("Proved".to_string());
        for (id, name) in state_bindings {
            if globals.get(name) != Some(&id)
                || !matches!(env.lookup(id), Some(ken_kernel::Decl::Transparent { .. }))
            {
                return Err(ElabError::Internal(format!(
                    "pre-source State binding `{name}` has no checked identity"
                )));
            }
            self.prelude_binding_names.insert(name.to_string());
            self.strict_builtin_names.insert(name.to_string());
        }

        let package_home_ids = package_home_table(
            env,
            globals,
            &self.strict_builtin_names,
            &self.private_ids,
            &PRELUDE_PACKAGE_HOMES,
        )?;
        self.package_home_ids = package_home_ids;
        Ok(())
    }
}

/// Validate the explicit-import homes and key each row on its pre-source ID.
/// A row is a checked-transparent definition, an attached proof of a subject
/// homed in the same unit, or a checked inductive family homed together with
/// exactly its complete constructor set (the same identity test the floor
/// families pass). Every identity has at most one home.
fn package_home_table(
    env: &ken_kernel::GlobalEnv,
    globals: &HashMap<String, ken_kernel::GlobalId>,
    strict_builtin_names: &HashSet<String>,
    private_ids: &HashSet<ken_kernel::GlobalId>,
    homes: &[(&str, &str)],
) -> Result<HashMap<String, Vec<(String, ken_kernel::GlobalId)>>, ElabError> {
    let mut table: HashMap<String, Vec<(String, ken_kernel::GlobalId)>> = HashMap::new();
    let mut owner: HashMap<ken_kernel::GlobalId, &str> = HashMap::new();
    for (home, name) in homes {
        let id = globals.get(*name).copied().ok_or_else(|| {
            ElabError::Internal(format!(
                "package identity `{name}` for `{home}` has no pre-source identity"
            ))
        })?;
        let transparent = matches!(env.lookup(id), Some(ken_kernel::Decl::Transparent { .. }));
        if !transparent && env.inductive(id).is_none() && env.constructor(id).is_none() {
            return Err(ElabError::Internal(format!(
                "package identity `{name}` for `{home}` is not checked-transparent or inductive"
            )));
        }
        if is_prelude_floor_name(name) || strict_builtin_names.contains(*name) {
            return Err(ElabError::Internal(format!(
                "package identity `{name}` for `{home}` is also strict ambient"
            )));
        }
        if let Some(previous) = owner.insert(id, home) {
            return Err(ElabError::Internal(format!(
                "package identity `{name}` has two homes, `{previous}` and `{home}`"
            )));
        }
        table
            .entry(home.to_string())
            .or_default()
            .push((name.to_string(), id));
    }
    for (home, members) in &table {
        let homed: HashSet<ken_kernel::GlobalId> = members.iter().map(|(_, id)| *id).collect();
        for (name, id) in members {
            if let Some(family) = env.inductive(*id) {
                let actual: HashSet<_> = family.constructors.iter().map(|c| c.id).collect();
                let selected: HashSet<_> = homed
                    .iter()
                    .copied()
                    .filter(|m| env.constructor(*m).is_some_and(|(parent, _)| parent.id == *id))
                    .collect();
                // An abstract family is homed as its type alone when every
                // constructor is an exact, withheld prelude identity.
                let abstract_family = selected.is_empty()
                    && !actual.is_empty()
                    && actual.iter().all(|ctor| private_ids.contains(ctor));
                if actual != selected && !abstract_family {
                    return Err(ElabError::Internal(format!(
                        "package family `{name}` for `{home}` has incomplete checked constructor set"
                    )));
                }
            } else if let Some((parent, _)) = env.constructor(*id) {
                if !homed.contains(&parent.id) {
                    return Err(ElabError::Internal(format!(
                        "package constructor `{name}` for `{home}` is homed without its family"
                    )));
                }
            } else if let Some((subject, _)) = name.split_once("::") {
                let subject_homed = members.iter().any(|(other, _)| other == subject);
                if !subject_homed {
                    return Err(ElabError::Internal(format!(
                        "package attached proof `{name}` for `{home}` is homed without its subject"
                    )));
                }
            }
        }
    }
    Ok(table)
}

fn require_pre_source_floor_identities(
    state: &ModuleState,
    globals: &HashMap<String, ken_kernel::GlobalId>,
) -> Result<(), ElabError> {
    for name in PRELUDE_FLOOR_NAMES {
        let expected = state.prelude_floor_ids.get(name).ok_or_else(|| {
            ElabError::Internal(format!(
                "pre-source floor identity `{name}` was not captured"
            ))
        })?;
        if globals.get(name) != Some(expected) {
            return Err(ElabError::Internal(format!(
                "prelude floor identity mismatch for `{name}`: expected {expected:?}, found {:?}",
                globals.get(name)
            )));
        }
    }
    Ok(())
}

fn require_fixed_proved_identity(
    env: &ken_kernel::GlobalEnv,
    globals: &HashMap<String, ken_kernel::GlobalId>,
) -> Result<(), ElabError> {
    let expected = env.tt_id();
    match globals.get("Proved").copied() {
        Some(actual) if actual == expected => Ok(()),
        actual => Err(ElabError::Internal(format!(
            "Proved identity mismatch: expected fixed kernel tt {expected:?}, found {actual:?}"
        ))),
    }
}

/// Per-scope bare-name resolution: selective-import bindings plus this scope's
/// own local declarations. A top-level
/// local/import collision is fail-closed regardless of source order (`33
/// §3.3`); narrower lexical binders remain innermost-wins.
/// One enclosing module's own declarations at the child's textual position.
/// Imports are never granted and export aliases are absent. The checked
/// identity is captured before a later unit can replace its canonical
/// globals key.
struct EnclosingLocal {
    canonical: String,
    checked_id: Option<ken_kernel::GlobalId>,
    current: bool,
    pending_class: bool,
}

/// A spelling one enclosing scope binds. An import grants a descendant
/// nothing (`32 §1`), but within that scope's text it shadows every farther
/// local of its spelling (`33 §3.3`), so the walk stops at it.
enum EnclosingName {
    Local(EnclosingLocal),
    Shadow,
}

struct EnclosingAttached {
    canonical: String,
    checked_id: Option<ken_kernel::GlobalId>,
}

struct EnclosingLayer {
    names: HashMap<String, EnclosingName>,
    attached_proofs: HashMap<(ken_kernel::GlobalId, String), EnclosingAttached>,
    parent: Option<Arc<EnclosingLayer>>,
}

impl EnclosingLayer {
    fn find(&self, bare: &str) -> Option<&EnclosingLocal> {
        let mut layer = Some(self);
        while let Some(enclosing) = layer {
            match enclosing.names.get(bare) {
                Some(EnclosingName::Local(local)) => return Some(local),
                Some(EnclosingName::Shadow) => return None,
                None => {}
            }
            layer = enclosing.parent.as_deref();
        }
        None
    }

    fn find_attached(
        &self,
        subject_id: ken_kernel::GlobalId,
        proof: &str,
    ) -> Option<&EnclosingAttached> {
        let mut layer = Some(self);
        while let Some(enclosing) = layer {
            if let Some(attached) = enclosing
                .attached_proofs
                .get(&(subject_id, proof.to_string()))
            {
                return Some(attached);
            }
            layer = enclosing.parent.as_deref();
        }
        None
    }
}

#[derive(Default, Clone)]
struct Scope {
    /// Compiler-installed vocabulary captured before package source can speak.
    /// This excludes later ambient postulates while preserving primitive names.
    kernel_names: HashSet<String>,
    bindings: HashMap<String, String>,
    /// Bare names bound by a top-level LOCAL declaration in this scope.
    locals: std::collections::HashSet<String>,
    /// Qualified imports, aliases, and inline descendants of a locally
    /// declared or imported owner. Every canonical target is backed by an
    /// actual inline-declaration edge; loaded exports alone grant no prefix.
    prefixes: HashMap<String, String>,
    /// The exact export table selected by a file-backed import at each surface
    /// prefix. A later memory owner may replace `exports[canonical]` without
    /// changing a previously imported file's public interface.
    file_prefix_exports: HashMap<String, HashMap<String, String>>,
    /// Fully spelled imported member → identity selected by that provider.
    /// Bare selective aliases are separate: their spelling has no prefix.
    qualified_ids: HashMap<String, ken_kernel::GlobalId>,
    binding_ids: HashMap<String, ken_kernel::GlobalId>,
    /// Raw checked postulates are root locals whose checked identity cannot
    /// be silently taken over by a later source declaration of the same name.
    raw_root_ids: HashMap<String, ken_kernel::GlobalId>,
    /// Export-name ID overrides for facade/in-scope republishing. A canonical
    /// spelling alone can no longer recover the imported provider's ID.
    exported_ids: HashMap<String, ken_kernel::GlobalId>,
    /// Locals declared by the current expansion, even if a previous unit
    /// already minted this canonical spelling. Cleared after the ordered pass.
    current_local_names: HashSet<String>,
    /// Local identities proven checked by an ordered expansion. New locals
    /// remove a former occupant during prebinding; a stale ambient
    /// `globals[canonical]` must never stand in for the current local.
    checked_local_ids: HashMap<String, ken_kernel::GlobalId>,
    /// Canonical spellings of this expansion's classes whose ordered barrier
    /// has not run. A reference to one has no checked identity yet, and
    /// `globals[canonical]` may still hold another unit's class.
    pending_local_classes: HashSet<String>,
    /// Immutable, innermost-first lexical ancestors. Their imported bindings
    /// never enter the child, and no local is reselected by global spelling.
    enclosing: Option<Arc<EnclosingLayer>>,
    /// Immutable pre-source floor type IDs; a later flat globals entry cannot
    /// substitute another family's constructor when resolving `T.C`.
    floor_type_ids: HashMap<String, ken_kernel::GlobalId>,
    /// The parent-keyed checked constructor registry in this scope. Loaded
    /// providers still need an authorized public constructor export below.
    constructor_members: HashMap<ken_kernel::GlobalId, HashMap<String, ken_kernel::GlobalId>>,
    /// Checked prop introductions keyed by their owning family identity. A
    /// later module export may replace the same spelling in flat globals.
    prop_intro_members: HashMap<ken_kernel::GlobalId, HashMap<String, ken_kernel::GlobalId>>,
    /// Snapshot of the prelude's immutable private-ID roster. Every checked
    /// reference in this scope must pass the same identity gate.
    private_ids: HashSet<ken_kernel::GlobalId>,
    /// An `export Local` may precede Local's checked declaration. Delay its
    /// ID until that declaration finishes, then check any competing facade.
    pending_local_exports: HashMap<String, (String, Span)>,
    /// A proof declared in THIS scope may be attached to an imported subject.
    /// Its own declaration, not the subject's provider, grants the local
    /// `proof p for subject` selector (including same-unit SCC references).
    local_attached_proofs: HashSet<String>,
    /// Own attached proofs admitted by the checker, keyed by the subject's
    /// checked identity and selector rather than a mutable global spelling.
    checked_attached_proofs:
        HashMap<(ken_kernel::GlobalId, String), (String, ken_kernel::GlobalId)>,
    /// Names mentioned by a facade export remain deliberately unavailable to
    /// the body unless a separate import/local binding supplies them. Keeping
    /// this negative fact makes the normative facade-vs-binding failure an
    /// attributed surface `UnboundName` rather than a later global miss.
    facade_only: HashSet<String>,
    /// Bare spellings this scope's selective imports bind, collected before
    /// its ordered pass. Imports still apply in textual order, but the shadow
    /// they cast on farther enclosing locals holds throughout the scope
    /// (`33 §3.3`), so it cannot wait for the import line to be reached.
    import_shadows: HashSet<String>,
}

impl Scope {
    fn scrub_global_ids(&mut self, removed: &HashSet<ken_kernel::GlobalId>) {
        self.qualified_ids.retain(|_, id| !removed.contains(id));
        self.binding_ids.retain(|_, id| !removed.contains(id));
        self.raw_root_ids.retain(|_, id| !removed.contains(id));
        self.exported_ids.retain(|_, id| !removed.contains(id));
        self.checked_local_ids.retain(|_, id| !removed.contains(id));
        self.checked_attached_proofs
            .retain(|(subject_id, _), (_, proof_id)| {
                !removed.contains(subject_id) && !removed.contains(proof_id)
            });
        self.floor_type_ids.retain(|_, id| !removed.contains(id));
        self.constructor_members.retain(|parent, members| {
            members.retain(|_, id| !removed.contains(id));
            !removed.contains(parent)
        });
        self.prop_intro_members.retain(|parent, members| {
            members.retain(|_, id| !removed.contains(id));
            !removed.contains(parent)
        });
        self.private_ids.retain(|id| !removed.contains(id));
    }

    fn with_kernel_names(kernel_names: HashSet<String>) -> Self {
        Self {
            kernel_names,
            ..Self::default()
        }
    }

    fn snapshot_enclosing(
        &self,
        exports: &HashMap<String, HashMap<String, String>>,
    ) -> Result<Arc<EnclosingLayer>, ElabError> {
        let mut names = self
            .locals
            .iter()
            .map(|bare| {
                let canonical = self.bindings.get(bare).ok_or_else(|| {
                    ElabError::Internal(format!("enclosing local `{bare}` has no binding"))
                })?;
                Ok((
                    bare.clone(),
                    EnclosingName::Local(EnclosingLocal {
                        canonical: canonical.clone(),
                        checked_id: self.checked_local_ids.get(bare).copied(),
                        current: self.current_local_names.contains(bare),
                        pending_class: self.pending_local_classes.contains(canonical),
                    }),
                ))
            })
            .collect::<Result<HashMap<_, _>, ElabError>>()?;
        // Every non-local binding (an import or a file-root package home)
        // stops the walk. `checked_enclosing` shadows on the same keys;
        // file roots have no farther enclosing layer to block.
        for bare in self.bindings.keys().chain(&self.import_shadows) {
            names.entry(bare.clone()).or_insert(EnclosingName::Shadow);
        }
        let mut attached_proofs = self
            .checked_attached_proofs
            .iter()
            .map(|((subject_id, proof), (canonical, id))| {
                (
                    (*subject_id, proof.clone()),
                    EnclosingAttached {
                        canonical: canonical.clone(),
                        checked_id: Some(*id),
                    },
                )
            })
            .collect::<HashMap<_, _>>();
        for selector in &self.local_attached_proofs {
            let Some((subject, proof)) = selector.split_once("::") else {
                return Err(ElabError::Internal(format!(
                    "attached proof selector `{selector}` has no subject"
                )));
            };
            // A subject still awaiting admission refuses in the child's
            // ordinary subject lookup; it cannot grant a proof by spelling.
            let selected = match resolve_checked_ref(self, exports, subject, &Span::zero()) {
                Ok((canonical, selected)) => Some((
                    canonical,
                    selected.or_else(|| self.checked_local_ids.get(subject).copied()),
                )),
                Err(ElabError::UnboundName { .. } | ElabError::UnresolvedCon { .. }) => None,
                Err(error) => return Err(error),
            };
            let Some((canonical, Some(subject_id))) = selected else {
                continue;
            };
            attached_proofs
                .entry((subject_id, proof.to_string()))
                .or_insert_with(|| EnclosingAttached {
                    canonical: format!("{canonical}::{proof}"),
                    checked_id: None,
                });
        }
        Ok(Arc::new(EnclosingLayer {
            names,
            attached_proofs,
            parent: self.enclosing.clone(),
        }))
    }

    /// Only the current scope can shadow a lexical ancestor. An ancestor
    /// bound but not yet checked at this textual position refuses here, before
    /// any elaborator can consult a stale `globals[canonical]` entry.
    fn checked_enclosing(
        &self,
        bare: &str,
        span: &Span,
    ) -> Result<Option<(&str, ken_kernel::GlobalId)>, ElabError> {
        if bare.contains('.')
            || bare.contains("::")
            || self.bindings.contains_key(bare)
            || self.import_shadows.contains(bare)
            || is_prelude_floor_name(bare)
            || self.kernel_names.contains(bare)
            || is_unshadowable_kernel_name(bare)
        {
            return Ok(None);
        }
        let Some(local) = self.enclosing.as_ref().and_then(|layer| layer.find(bare)) else {
            return Ok(None);
        };
        match local.checked_id {
            Some(id) if !local.pending_class => Ok(Some((&local.canonical, id))),
            Some(_) => Err(ElabError::Internal(format!(
                "enclosing class `{}` is pending despite a checked identity",
                local.canonical
            ))),
            None if local.current || local.pending_class => Err(ElabError::UnresolvedCon {
                name: local.canonical.clone(),
                span: span.clone(),
            }),
            None => Err(ElabError::Internal(format!(
                "enclosing local `{}` lacks a checked identity",
                local.canonical
            ))),
        }
    }

    fn bind_import(
        &mut self,
        globals: &HashMap<String, ken_kernel::GlobalId>,
        bare: &str,
        qualified: &str,
        selected_id: ken_kernel::GlobalId,
        span: &Span,
    ) -> Result<(), ElabError> {
        if self.locals.contains(bare) {
            let local_binding = self.bindings.get(bare).cloned();
            // Only this expansion's checked-local ledger can establish the
            // identity of a current local. Before admission, `globals` can
            // still hold another unit's declaration at the same spelling.
            let local_id = match self.checked_local_ids.get(bare).copied() {
                Some(id) => Some(id),
                None if self.current_local_names.contains(bare) => None,
                None => local_binding
                    .as_deref()
                    .and_then(|local| globals.get(local))
                    .or_else(|| globals.get(bare))
                    .copied(),
            };
            if local_id == Some(selected_id) {
                // A pre-source local and its exporting home can be the same
                // checked declaration. Keep that ID in the root binding;
                // the flat globals spelling may be rebound.
                self.binding_ids.insert(bare.to_string(), selected_id);
                return Ok(());
            }
            let local_source = local_binding
                .or_else(|| local_id.map(|id| format!("{id:?}")))
                .ok_or_else(|| {
                    ElabError::Internal(format!(
                        "local import collision for `{bare}` has neither a canonical \
                         binding nor a resolved identity"
                    ))
                })?;
            let sources = if local_source == qualified {
                vec![
                    match local_id {
                        Some(id) => format!("{local_source} (local {id:?})"),
                        None => format!("{local_source} (pending local)"),
                    },
                    format!("{qualified} (import {selected_id:?})"),
                ]
            } else {
                vec![local_source, qualified.to_string()]
            };
            return Err(ElabError::AmbiguousReference {
                name: bare.to_string(),
                sources,
                span: span.clone(),
            });
        }
        match self.bindings.get(bare) {
            None => {
                self.bindings
                    .insert(bare.to_string(), qualified.to_string());
            }
            Some(existing) if existing == qualified => {
                if let Some(old) = self.binding_ids.get(bare) {
                    if *old != selected_id {
                        return Err(ElabError::AmbiguousReference {
                            name: bare.to_string(),
                            sources: vec![format!("{existing} {old:?}"), format!("{qualified} {selected_id:?}")],
                            span: span.clone(),
                        });
                    }
                }
            }
            Some(existing) => {
                return Err(ElabError::AmbiguousReference {
                    name: bare.to_string(),
                    sources: vec![existing.clone(), qualified.to_string()],
                    span: span.clone(),
                });
            }
        }
        self.binding_ids.insert(bare.to_string(), selected_id);
        Ok(())
    }

    /// Bind a top-level local, rejecting any import installed by an earlier
    /// elaboration call. Same-file locals are pre-collected before imports, so
    /// `bind_import` supplies the symmetric arm.
    fn bind_local(&mut self, bare: &str, qualified: &str, span: &Span) -> Result<(), ElabError> {
        if let Some(id) = self.raw_root_ids.get(bare) {
            return Err(ElabError::AmbiguousReference {
                name: bare.to_string(),
                sources: vec![format!("{bare} (raw {id:?})"), qualified.to_string()],
                span: span.clone(),
            });
        }
        if let Some(binding) = self.bindings.get(bare) {
            if binding != qualified {
                let mut sources = vec![binding.clone()];
                sources.push(qualified.to_string());
                return Err(ElabError::AmbiguousReference {
                    name: bare.to_string(),
                    sources,
                    span: span.clone(),
                });
            }
        }
        self.locals.insert(bare.to_string());
        self.bindings
            .insert(bare.to_string(), qualified.to_string());
        Ok(())
    }
}

fn record_checked_local(scope: &mut Scope, bare: &str, canonical: &str, id: ken_kernel::GlobalId) {
    if scope.current_local_names.contains(bare)
        && scope
            .bindings
            .get(bare)
            .is_some_and(|binding| binding == canonical)
    {
        scope.checked_local_ids.insert(bare.to_string(), id);
    }
}

fn record_checked_attached_proof(
    scope: &mut Scope,
    exports: &HashMap<String, HashMap<String, String>>,
    decl: &Decl,
    canonical: &str,
    proof_id: ken_kernel::GlobalId,
) -> Result<(), ElabError> {
    if let Decl::AttachedProofDecl {
        subject,
        proof_name,
        span,
        ..
    } = decl
    {
        let Some(subject_id) = resolve_checked_ref(scope, exports, subject, span)?
            .1
            .or_else(|| scope.checked_local_ids.get(subject).copied())
        else {
            // A subject with no checked identity here has none in any
            // descendant either, so no child lookup could select this entry.
            return Ok(());
        };
        scope.checked_attached_proofs.insert(
            (subject_id, proof_name.clone()),
            (canonical.to_string(), proof_id),
        );
    }
    Ok(())
}

fn select_enclosing_attached(
    scope: &Scope,
    subject_id: ken_kernel::GlobalId,
    proof_name: &str,
    span: &Span,
) -> Result<Option<(String, ken_kernel::GlobalId)>, ElabError> {
    match scope
        .enclosing
        .as_ref()
        .and_then(|layer| layer.find_attached(subject_id, proof_name))
    {
        Some(EnclosingAttached {
            canonical,
            checked_id: Some(id),
        }) => Ok(Some((canonical.clone(), *id))),
        Some(EnclosingAttached {
            canonical,
            checked_id: None,
        }) => Err(ElabError::UnresolvedCon {
            name: canonical.clone(),
            span: span.clone(),
        }),
        None => Ok(None),
    }
}

fn qualify(prefix: &str, name: &str) -> String {
    if prefix.is_empty() {
        name.to_string()
    } else {
        format!("{}.{}", prefix, name)
    }
}

/// Resolve a (possibly dotted) surface name reference to its canonical
/// qualified form, using the active `scope` for bare names and `exports`
/// for qualified (`M.foo`) references. Bare names refuse unless scope-bound,
/// compiler vocabulary, or a member of the closed prelude floor.
fn is_unshadowable_kernel_name(name: &str) -> bool {
    matches!(
        name,
        "Omega" | crate::resolve::SUGAR_REFL | crate::resolve::SUGAR_AXIOM
    )
}

fn resolve_ref(
    scope: &Scope,
    exports: &HashMap<String, HashMap<String, String>>,
    name: &str,
    span: &Span,
) -> Result<String, ElabError> {
    if let Some((subject, proof)) = name.split_once("::") {
        if !subject.contains('.') {
            if scope.qualified_ids.contains_key(name)
                || scope.local_attached_proofs.contains(name)
            {
                if let Some(canonical) = scope.bindings.get(subject) {
                    return Ok(format!("{canonical}::{proof}"));
                }
            }
            if scope.bindings.contains_key(subject) {
                return Err(ElabError::UnboundName {
                    name: name.to_string(),
                    span: span.clone(),
                });
            }
        }
    }
    if let Some(dot) = name.rfind('.') {
        let (prefix_part, leaf) = (&name[..dot], &name[dot + 1..]);
        if let Some(q) = scope.bindings.get(prefix_part) {
            // Selective imports of a family grant only checked public
            // selectors. A canonical spelling formed by appending an
            // arbitrary leaf could otherwise borrow an ambient provider's
            // private member after that provider overwrote `globals`.
            if scope.locals.contains(prefix_part) || scope.qualified_ids.contains_key(name) {
                return Ok(format!("{q}.{leaf}"));
            }
            return Err(ElabError::UnboundName {
                name: name.to_string(),
                span: span.clone(),
            });
        }
        if let Some((canonical, type_id)) = scope.checked_enclosing(prefix_part, span)? {
            let member = scope
                .constructor_members
                .get(&type_id)
                .and_then(|family| family.get(leaf))
                .or_else(|| {
                    scope
                        .prop_intro_members
                        .get(&type_id)
                        .and_then(|family| family.get(leaf))
                });
            if member.is_some_and(|id| !scope.private_ids.contains(id)) {
                return Ok(format!("{canonical}.{leaf}"));
            }
            return Err(ElabError::UnboundName {
                name: name.to_string(),
                span: span.clone(),
            });
        }
        if let Some(canonical_module) = scope.prefixes.get(prefix_part) {
            return scope
                .file_prefix_exports
                .get(prefix_part)
                .or_else(|| exports.get(canonical_module))
                .and_then(|pubmap| pubmap.get(leaf))
                .cloned()
                .ok_or_else(|| ElabError::UnboundName {
                    name: name.to_string(),
                    span: span.clone(),
                });
        }
        // A `prop` intro is a selector on an exported family, not an inline
        // module child. Its exact entry is minted only from an elaborated
        // PropDecl (including re-exports), under the authorized module prefix.
        // Never infer a child module from a shorter imported prefix: its
        // private leaves still need that child's own public export map.
        if let Some((module_part, family)) = prefix_part.rsplit_once('.') {
            if let Some(canonical_module) = scope.prefixes.get(module_part) {
                if let Some(pubmap) = scope
                    .file_prefix_exports
                    .get(module_part)
                    .or_else(|| exports.get(canonical_module))
                {
                    if let (Some(canonical_family), Some(canonical_intro)) =
                        (pubmap.get(family), pubmap.get(&format!("{family}.{leaf}")))
                    {
                        if canonical_intro == &format!("{canonical_family}.{leaf}") {
                            return Ok(canonical_intro.clone());
                        }
                    }
                }
            }
        }
        Err(ElabError::UnboundName {
            name: name.to_string(),
            span: span.clone(),
        })
    } else {
        if let Some(q) = scope.bindings.get(name) {
            return Ok(q.clone());
        }
        if let Some((canonical, _)) = scope.checked_enclosing(name, span)? {
            return Ok(canonical.to_string());
        }
        if scope.facade_only.contains(name)
            || (!is_prelude_floor_name(name)
                && !scope.kernel_names.contains(name)
                && !is_unshadowable_kernel_name(name))
        {
            return Err(ElabError::UnboundName {
                name: name.to_string(),
                span: span.clone(),
            });
        }
        Ok(name.to_string())
    }
}

/// Select `T.C` by the exact checked type identity and its recorded
/// constructor family. A mutable `globals["C"]` (or `globals["T.C"]`)
/// cannot establish parentage or visibility. Imported types also require a
/// public constructor selected from that same provider, whereas the owner
/// and the captured prelude floor may use their own complete checked family.
fn resolve_constructor_path(
    scope: &Scope,
    exports: &HashMap<String, HashMap<String, String>>,
    name: &str,
    span: &Span,
) -> Result<Option<ken_kernel::GlobalId>, ElabError> {
    let Some((type_path, leaf)) = name.rsplit_once('.') else {
        return Ok(None);
    };
    let inherited_type = scope.checked_enclosing(type_path, span)?;
    let type_id = scope
        .checked_local_ids
        .get(type_path)
        .or_else(|| scope.binding_ids.get(type_path))
        .or_else(|| scope.qualified_ids.get(type_path))
        .or_else(|| scope.floor_type_ids.get(type_path))
        .copied()
        .or_else(|| inherited_type.map(|(_, id)| id));
    let Some(type_id) = type_id else {
        return Ok(None);
    };
    let intro_member = scope
        .prop_intro_members
        .get(&type_id)
        .and_then(|family| family.get(leaf));
    let Some(member) = scope
        .constructor_members
        .get(&type_id)
        .and_then(|family| family.get(leaf))
        .or(intro_member)
    else {
        return Ok(None);
    };
    let owner_member = scope.checked_local_ids.get(type_path) == Some(&type_id)
        || scope.floor_type_ids.get(type_path) == Some(&type_id)
        || inherited_type.is_some_and(|(_, id)| id == type_id);
    let selected_member = scope.qualified_ids.get(name) == Some(member)
        // A checked public family grants its own introductions even when a
        // same-spelling inline module export overwrote the flat selector.
        || (intro_member.is_some() && scope.qualified_ids.get(type_path) == Some(&type_id))
        || type_path.rsplit_once('.').is_some_and(|(module, _)| {
            scope.prefixes.contains_key(module)
                && scope.qualified_ids.get(&format!("{module}.{leaf}")) == Some(member)
        });
    if !owner_member && !selected_member {
        return Ok(None);
    }
    if scope.private_ids.contains(member) {
        // Do not reveal whether a missing leaf was an intentionally hidden
        // constructor: use the ordinary spelling-resolution failure path.
        return Ok(None);
    }
    // An authorized module export and an authorized type member are two
    // meanings even when both eventually denote the same GlobalId.
    // Preserve the written module path for data and imported types. Only an
    // owner-local prop family inside a nested module also has a shorter bare
    // spelling; its actual inline module export lives at the canonical path.
    let local_prop_module =
        intro_member.is_some() && owner_member && !scope.prefixes.contains_key(type_path);
    let module_path = if local_prop_module {
        scope
            .bindings
            .get(type_path)
            .map(String::as_str)
            .or_else(|| inherited_type.map(|(canonical, _)| canonical))
            .unwrap_or(type_path)
    } else {
        type_path
    };
    let module_member = scope.prefixes.get(module_path).is_some_and(|module| {
        scope
            .file_prefix_exports
            .get(module_path)
            .or_else(|| exports.get(module))
            .is_some_and(|pubmap| pubmap.contains_key(leaf))
    });
    if module_member {
        return Err(ElabError::AmbiguousReference {
            name: name.to_string(),
            sources: vec![format!("module {name}"), format!("type {name}")],
            span: span.clone(),
        });
    }
    Ok(Some(*member))
}

/// Resolve a class-environment reference through the unit's class namespace.
/// Class-bearing declarations do not carry an RCon, so this is their single
/// strict choke, parallel to [`resolve_ref`] for globals-routed forms.
/// Return the selected provider's checked identity with its display name.
/// Locals and unresolved SCC members have no ID yet and keep the existing
/// string route until they are checked; imported members never re-lookup one.
fn resolve_checked_ref(
    scope: &Scope,
    exports: &HashMap<String, HashMap<String, String>>,
    name: &str,
    span: &Span,
) -> Result<(String, Option<ken_kernel::GlobalId>), ElabError> {
    if let Some(id) = resolve_constructor_path(scope, exports, name, span)? {
        return Ok((name.to_string(), Some(id)));
    }
    if let Some((subject, proof)) = name.split_once("::") {
        if !subject.contains('.')
            && !scope.qualified_ids.contains_key(name)
            && !scope.local_attached_proofs.contains(name)
            && !scope.locals.contains(subject)
        {
            let (_, subject_id) = resolve_checked_ref(scope, exports, subject, span)?;
            if let Some(subject_id) = subject_id {
                if let Some(selected) = select_enclosing_attached(scope, subject_id, proof, span)? {
                    return Ok((selected.0, Some(selected.1)));
                }
            }
        }
    }
    let canonical = resolve_ref(scope, exports, name, span)?;
    let inherited = scope.checked_enclosing(name, span)?;
    let selected = scope
        .qualified_ids
        .get(name)
        .or_else(|| scope.binding_ids.get(name))
        .copied()
        .or_else(|| inherited.map(|(_, id)| id));
    let imported_bare = scope.bindings.contains_key(name) && !scope.locals.contains(name);
    let imported_qualified = name.rsplit_once('.')
        .is_some_and(|(prefix, _)| scope.prefixes.contains_key(prefix));
    if selected.is_none() && scope.pending_local_classes.contains(&canonical) {
        return Err(ElabError::UnresolvedCon {
            name: canonical,
            span: span.clone(),
        });
    }
    if selected.is_some_and(|id| scope.private_ids.contains(&id))
        || (selected.is_none() && (imported_bare || imported_qualified))
    {
        return Err(ElabError::UnboundName { name: name.to_string(), span: span.clone() });
    }
    Ok((canonical, selected))
}

fn resolve_class_ref(
    scope: &Scope,
    exports: &HashMap<String, HashMap<String, String>>,
    name: &str,
    span: &Span,
) -> Result<String, ElabError> {
    resolve_ref(scope, exports, name, span)
}

fn resolve_attached_ref(
    scope: &Scope,
    exports: &HashMap<String, HashMap<String, String>>,
    subject: &str,
    proof_name: &str,
    span: &Span,
) -> Result<(String, Option<ken_kernel::GlobalId>), ElabError> {
    let canonical_subject = resolve_ref(scope, exports, subject, span)?;
    let selected = format!("{subject}::{proof_name}");
    if let Some(id) = scope.qualified_ids.get(&selected) {
        // Only an actually exported attached proof is entered under this
        // subject selector. Its ID is selected by the subject's provider,
        // never by the process-global canonical spelling.
        let canonical = if selected.contains('.') {
            resolve_ref(scope, exports, &selected, span)?
        } else {
            format!("{canonical_subject}::{proof_name}")
        };
        return Ok((canonical, Some(*id)));
    }
    // Own-scope selection is this scope's declared proofs only (spec 33
    // §8.2): a local subject does not grant an inline child's private proof.
    if scope.local_attached_proofs.contains(&selected) {
        return Ok((format!("{canonical_subject}::{proof_name}"), None));
    }
    if let Some(subject_id) = resolve_checked_ref(scope, exports, subject, span)?.1 {
        if let Some(selected) = select_enclosing_attached(scope, subject_id, proof_name, span)? {
            return Ok((selected.0, Some(selected.1)));
        }
    }
    Err(ElabError::UnboundName {
        name: format!("{canonical_subject}::{proof_name}"),
        span: span.clone(),
    })
}

/// A bare import in a unit is either its own declared child (already
/// expanded or still unavailable) or an absolute module name. Global export
/// tables and edges owned by another unit do not classify the import.
enum InlineImport {
    Available(String),
    Unavailable,
    Absolute,
}

fn lexical_inline_import(
    prefix: &str,
    file_root: Option<&str>,
    unit_inline_modules: &HashSet<String>,
    ordered_inline_modules: &HashSet<String>,
    module: &str,
    inline_children: &HashMap<String, HashSet<String>>,
) -> InlineImport {
    if let Some(canonical) = declared_inline_import(prefix, file_root, module, unit_inline_modules)
    {
        // An in-memory unit's empty-prefix root has no parent→child edge in
        // inline_children. Its own ordered expansion is the provenance for
        // that root child; nested children still need their recorded edge.
        let own_edge = match canonical.rsplit_once('.') {
            Some((parent, _)) => inline_children
                .get(parent)
                .is_some_and(|children| children.contains(&canonical)),
            None => file_root.is_none(),
        };
        if ordered_inline_modules.contains(&canonical) && own_edge {
            InlineImport::Available(canonical)
        } else {
            InlineImport::Unavailable
        }
    } else {
        InlineImport::Absolute
    }
}

/// Grant only descendants whose edges were produced by actual inline module
/// declarations. `surface` may be an alias or a sibling-relative import;
/// `canonical` is the exact path used by the child's export table.
fn authorize_inline_descendants(
    scope: &mut Scope,
    inline_children: &HashMap<String, HashSet<String>>,
    owned_paths: &HashSet<String>,
    file_tables: Option<&HashMap<String, HashMap<String, String>>>,
    member_ids: Option<&ProviderExportIds>,
    canonical: &str,
    surface: &str,
) {
    let mut pending = vec![(canonical.to_string(), surface.to_string())];
    while let Some((parent, alias)) = pending.pop() {
        if let Some(children) = inline_children.get(&parent) {
            for child in children {
                // The shared graph only says an edge was declared somewhere.
                // Every traversed edge must belong to this particular owner
                // unit, not just have the same canonical spelling.
                if !owned_paths.contains(child) {
                    continue;
                }
                let leaf = child
                    .strip_prefix(&parent)
                    .and_then(|rest| rest.strip_prefix('.'))
                    .expect("inline declaration edge must name a direct child");
                let surface_child = qualify(&alias, leaf);
                scope.prefixes.insert(surface_child.clone(), child.clone());
                if let Some(ids) = member_ids {
                    bind_provider_members(scope, &surface_child, child, ids);
                }
                if let Some(tables) = file_tables {
                    let pubmap = tables
                        .get(child)
                        .expect("a file-owned inline descendant has an export snapshot");
                    scope
                        .file_prefix_exports
                        .insert(surface_child.clone(), pubmap.clone());
                }
                pending.push((child.clone(), surface_child));
            }
        }
    }
}

/// The selected interface and checked IDs are one provider, not two
/// independently looked-up same-spelling tables. Import and facade export
/// must make the same lexical inline versus absolute choice.
struct ModuleProvider<'a> {
    canonical: String,
    pubmap: &'a HashMap<String, String>,
    member_ids: &'a ProviderExportIds,
    members: &'a HashMap<String, ken_kernel::GlobalId>,
    file_tables: Option<&'a HashMap<String, HashMap<String, String>>>,
    authorized_paths: Option<std::borrow::Cow<'a, HashSet<String>>>,
}

fn select_module_provider<'a>(
    exports: &'a HashMap<String, HashMap<String, String>>,
    inline_children: &HashMap<String, HashSet<String>>,
    file_inline_paths: &'a HashMap<String, HashSet<String>>,
    file_export_tables: &'a FileExportTables,
    file_export_ids: &'a HashMap<String, ProviderExportIds>,
    export_provenance: &'a HashMap<String, ExportProvenance>,
    owner: &str,
    file_root: Option<&str>,
    unit_inline_modules: &HashSet<String>,
    ordered_inline_modules: &HashSet<String>,
    module: &str,
    span: &Span,
) -> Result<ModuleProvider<'a>, ElabError> {
    let (canonical, authorized_paths, provider_file) = match lexical_inline_import(
        owner,
        file_root,
        unit_inline_modules,
        ordered_inline_modules,
        module,
        inline_children,
    ) {
        InlineImport::Available(path) => {
            let paths = unit_inline_modules
                .intersection(ordered_inline_modules)
                .cloned()
                .collect();
            (path, Some(std::borrow::Cow::Owned(paths)), None)
        }
        InlineImport::Unavailable => {
            return Err(ElabError::UnboundName {
                name: module.to_string(),
                span: span.clone(),
            });
        }
        InlineImport::Absolute => {
            // A file unit selects its catalog-root file, while an in-memory
            // unit selects the current export table and its paired origin.
            if file_root.is_some() {
                (
                    module.to_string(),
                    file_inline_paths
                        .get(module)
                        .map(std::borrow::Cow::Borrowed),
                    Some(module),
                )
            } else {
                let provenance = export_provenance.get(module);
                (
                    module.to_string(),
                    provenance.map(|owner| std::borrow::Cow::Borrowed(&owner.inline_paths)),
                    provenance.and_then(|owner| owner.file_root.as_deref()),
                )
            }
        }
    };
    let file_tables = provider_file.and_then(|root| file_export_tables.get(root));
    let pubmap = match provider_file {
        Some(_) => file_tables.and_then(|tables| tables.get(&canonical)),
        None => exports.get(&canonical),
    }
    .ok_or_else(|| ElabError::UnboundName {
        name: module.to_string(),
        span: span.clone(),
    })?;
    let member_ids = match provider_file {
        Some(file) => file_export_ids.get(file),
        None => export_provenance
            .get(&canonical)
            .map(|owner| &owner.member_ids),
    }
    .ok_or_else(|| {
        ElabError::Internal(format!(
            "selected provider '{canonical}' has no checked export identities"
        ))
    })?;
    let members = member_ids.get(&canonical).ok_or_else(|| {
        ElabError::Internal(format!(
            "selected provider '{canonical}' has no checked member IDs"
        ))
    })?;
    for leaf in pubmap.keys() {
        if !members.contains_key(leaf) {
            return Err(ElabError::Internal(format!(
                "public member '{canonical}.{leaf}' has no checked ID in its selected provider"
            )));
        }
    }
    Ok(ModuleProvider {
        canonical,
        pubmap,
        member_ids,
        members,
        file_tables,
        authorized_paths,
    })
}

fn apply_import(
    scope: &mut Scope,
    exports: &HashMap<String, HashMap<String, String>>,
    inline_children: &HashMap<String, HashSet<String>>,
    file_inline_paths: &HashMap<String, HashSet<String>>,
    file_export_tables: &FileExportTables,
    file_export_ids: &HashMap<String, ProviderExportIds>,
    export_provenance: &HashMap<String, ExportProvenance>,
    globals: &HashMap<String, ken_kernel::GlobalId>,
    prelude_binding_names: &HashSet<String>,
    owner: &str,
    file_root: Option<&str>,
    unit_inline_modules: &HashSet<String>,
    ordered_inline_modules: &HashSet<String>,
    module: &str,
    kind: &ImportKind,
    span: &Span,
) -> Result<(), ElabError> {
    let provider = select_module_provider(
        exports,
        inline_children,
        file_inline_paths,
        file_export_tables,
        file_export_ids,
        export_provenance,
        owner,
        file_root,
        unit_inline_modules,
        ordered_inline_modules,
        module,
        span,
    )?;
    let ModuleProvider {
        canonical,
        pubmap,
        member_ids: selected_ids,
        members: provider_members,
        file_tables,
        authorized_paths,
    } = provider;
    match kind {
        ImportKind::Qualified | ImportKind::Aliased(_) => {
            let surface = match kind {
                ImportKind::Qualified => module,
                ImportKind::Aliased(alias) => alias,
                ImportKind::Selective(_) => unreachable!(),
            };
            // Re-importing the same surface name replaces its authority.
            // Root scopes survive across in-memory source calls, so stale
            // descendant aliases from a prior provider must be withdrawn.
            let descendant_prefix = format!("{surface}.");
            scope
                .prefixes
                .retain(|alias, _| alias != surface && !alias.starts_with(&descendant_prefix));
            scope
                .file_prefix_exports
                .retain(|alias, _| alias != surface && !alias.starts_with(&descendant_prefix));
            scope
                .qualified_ids
                .retain(|name, _| !name.starts_with(&descendant_prefix));
            scope
                .prefixes
                .insert(surface.to_string(), canonical.clone());
            bind_provider_members(scope, surface, &canonical, selected_ids);
            if let Some(tables) = file_tables {
                scope
                    .file_prefix_exports
                    .insert(surface.to_string(), pubmap.clone());
                if let Some(paths) = authorized_paths.as_deref() {
                    authorize_inline_descendants(
                        scope,
                        inline_children,
                        paths,
                        Some(tables),
                        Some(selected_ids),
                        &canonical,
                        surface,
                    );
                }
            } else if let Some(paths) = authorized_paths.as_deref() {
                authorize_inline_descendants(
                    scope,
                    inline_children,
                    paths,
                    None,
                    Some(selected_ids),
                    &canonical,
                    surface,
                );
            }
        }
        ImportKind::Selective(names) => {
            for item in names {
                let q = pubmap
                    .get(&item.name)
                    .ok_or_else(|| ElabError::UnboundName {
                        name: format!("{}.{}", module, item.name),
                        span: span.clone(),
                    })?;
                let bare = item.rename.as_deref().unwrap_or(&item.name);
                let selected_id = provider_members[&item.name];
                if prelude_binding_names.contains(bare) {
                    let same_canonical_identity = globals
                        .get(bare)
                        .is_some_and(|installed| *installed == selected_id);
                    if !same_canonical_identity {
                        return Err(ElabError::AmbiguousReference {
                            name: bare.to_string(),
                            sources: vec![format!("<prelude>.{bare}"), q.clone()],
                            span: span.clone(),
                        });
                    }
                }
                scope.bind_import(globals, bare, q, selected_id, span)?;
                // Importing a public type grants its qualified public
                // constructors, but not their bare spellings. The provider's
                // export must select the exact member of this checked type.
                if let Some(constructors) = scope.constructor_members.get(&selected_id) {
                    for (leaf, id) in constructors {
                        if pubmap.contains_key(leaf) && provider_members.get(leaf) == Some(id) {
                            scope.qualified_ids.insert(format!("{bare}.{leaf}"), *id);
                        }
                    }
                }
                let selector_prefix = format!("{}.", item.name);
                let proof_prefix = format!("{}::", item.name);
                for (member, id) in provider_members {
                    if pubmap.contains_key(member) {
                        if let Some(selector) = member.strip_prefix(&selector_prefix) {
                            scope.qualified_ids.insert(format!("{bare}.{selector}"), *id);
                        }
                        if let Some(proof) = member.strip_prefix(&proof_prefix) {
                            scope.qualified_ids.insert(format!("{bare}::{proof}"), *id);
                        }
                    }
                }
            }
        }
    }
    Ok(())
}

/// Layer 3 — certify the standard-operator home the moment its own export
/// table is complete (`33 §6.1`, `39 §6.9`).
///
/// **Called from BOTH module-elaboration paths on purpose.** A module reaches
/// its export table by two routes — a loaded source unit and an inline
/// `module M { … }` — and they insert into `module_state.exports` at two
/// different sites. Hooking only the first is the defect this function exists
/// to prevent: an inline home would elaborate entirely uncertified, and every
/// negative case would pass while proving nothing. That is not hypothetical;
/// it is what the AC-9 cases caught on the first run.
fn certify_standard_operator_home(
    elab: &mut ElabEnv,
    module: &str,
    at: Option<&Span>,
) -> Result<(), ElabError> {
    if !crate::standard_operators::is_standard_operator_home(module) {
        return Ok(());
    }
    // An inline `module M { … }` knows its own span; a loaded source unit is
    // the whole file and has none to offer. Carry the real one where it
    // exists rather than synthesising a coordinate that points nowhere.
    let span = at.cloned().unwrap_or_else(|| Span::new(0, 0));
    let bool_id = elab.numeric_env.bool_id;
    let certified = crate::standard_operators::certify_roles(
        &elab.env,
        &elab.module_state.exports,
        &elab.globals,
        crate::standard_operators::STANDARD_OPERATOR_HOME,
        bool_id,
        &span,
    )?;

    // `33 §6.1`'s standard fixities, installed onto the identities just
    // certified rather than declared in surface source.
    //
    // This is the only mechanism available, and the measurement is in the WP
    // thread: a fixity target must be DEFINED in the declaring module
    // (`scope.locals`), and a fixity target must be a SYMBOLIC operator, so
    // `infix 4 ord_leq_at` at the defining module is unsayable and
    // `infix 4 ≤` at the facade is refused as not-local. The only expressible
    // declaration is one that also DEFINES the glyph -- which mints a second
    // `GlobalId` and is exactly what `§6.9` forbids.
    //
    // Keying on the identity is what `§6` already requires: fixity is "a
    // property of the operator's canonical identity, not of any surface path
    // or alias that reaches it", so it travels with import and re-export for
    // free. `fixities` is `GlobalId`-keyed, so nothing further is needed to
    // make that travel happen.
    for (role, id) in &certified {
        elab.fixities.insert(*id, role.fixity());
    }
    elab.standard_operators = certified;
    Ok(())
}

fn checked_export_ids(
    scope: &mut Scope,
    exports: &HashMap<String, String>,
    globals: &HashMap<String, ken_kernel::GlobalId>,
) -> Result<HashMap<String, ken_kernel::GlobalId>, ElabError> {
    for (surface, (canonical, span)) in std::mem::take(&mut scope.pending_local_exports) {
        let id = globals.get(&canonical).copied().ok_or_else(|| ElabError::UnboundName {
            name: canonical.clone(),
            span: span.clone(),
        })?;
        if let Some(existing_id) = scope.exported_ids.get(&surface) {
            if *existing_id != id {
                return Err(ElabError::ReExportCollision {
                    surface_name: surface.clone(),
                    existing: exports[&surface].clone(),
                    incoming: canonical,
                    span,
                });
            }
        }
        scope.exported_ids.insert(surface, id);
    }
    exports
        .iter()
        .map(|(surface, canonical)| {
            scope
                .exported_ids
                .get(surface)
                .copied()
                .or_else(|| globals.get(canonical).copied())
                .map(|id| (surface.clone(), id))
                .ok_or_else(|| ElabError::Internal(format!(
                    "published member '{surface}' at '{canonical}' has no checked ID"
                )))
        })
        .collect()
}

fn bind_provider_members(
    scope: &mut Scope,
    surface: &str,
    canonical: &str,
    member_ids: &ProviderExportIds,
) {
    if let Some(members) = member_ids.get(canonical) {
        for (leaf, id) in members {
            scope.qualified_ids.insert(qualify(surface, leaf), *id);
        }
    }
}

fn publish_identity(
    exports_here: &mut HashMap<String, String>,
    surface_name: &str,
    canonical: &str,
    span: &Span,
) -> Result<(), ElabError> {
    match exports_here.get(surface_name) {
        None => {
            exports_here.insert(surface_name.to_string(), canonical.to_string());
            Ok(())
        }
        Some(existing) if existing == canonical => Ok(()),
        Some(existing) => Err(ElabError::ReExportCollision {
            surface_name: surface_name.to_string(),
            existing: existing.clone(),
            incoming: canonical.to_string(),
            span: span.clone(),
        }),
    }
}

/// Publish only checked helpers belonging to the exact exported `prop` family.
/// A rename changes the visible family path, never the helper's canonical ID.
fn publish_checked_identity(
    scope: &mut Scope,
    exports_here: &mut HashMap<String, String>,
    surface: &str,
    canonical: &str,
    id: ken_kernel::GlobalId,
    span: &Span,
) -> Result<(), ElabError> {
    if let Some(existing_id) = scope.exported_ids.get(surface) {
        if *existing_id != id {
            return Err(ElabError::ReExportCollision {
                surface_name: surface.to_string(),
                existing: exports_here[surface].clone(),
                incoming: canonical.to_string(),
                span: span.clone(),
            });
        }
    }
    publish_identity(exports_here, surface, canonical, span)?;
    scope.exported_ids.insert(surface.to_string(), id);
    Ok(())
}

fn publish_family_intros(
    scope: &mut Scope,
    exports_here: &mut HashMap<String, String>,
    prop_intros: &HashMap<String, Vec<String>>,
    surface_family: &str,
    canonical_family: &str,
    source_family: &str,
    source_members: Option<&HashMap<String, ken_kernel::GlobalId>>,
    globals: &HashMap<String, ken_kernel::GlobalId>,
    span: &Span,
) -> Result<(), ElabError> {
    if let Some(intros) = prop_intros.get(canonical_family) {
        for intro in intros {
            let surface = format!("{surface_family}.{intro}");
            let canonical = format!("{canonical_family}.{intro}");
            let id = match source_members {
                Some(members) => members.get(&format!("{source_family}.{intro}")).copied(),
                None => globals.get(&canonical).copied(),
            }
            .ok_or_else(|| ElabError::UnboundName {
                name: surface.clone(),
                span: span.clone(),
            })?;
            publish_checked_identity(scope, exports_here, &surface, &canonical, id, span)?;
        }
    }
    Ok(())
}

fn published_name(item: &ImportItem) -> &str {
    item.rename.as_deref().unwrap_or(&item.name)
}

/// Select an in-scope export without publishing it. A current local may be
/// checked later in this segment; every other selected identity must exist
/// already. Preflight and publication share this exact readiness check.
fn select_in_scope_export(
    scope: &Scope,
    exports: &HashMap<String, HashMap<String, String>>,
    globals: &HashMap<String, ken_kernel::GlobalId>,
    item: &ImportItem,
    span: &Span,
) -> Result<(String, Option<ken_kernel::GlobalId>), ElabError> {
    // A written export item takes the same dual-meaning verdict as a term
    // reference. Preserve the exact checked family member ID as well: an
    // inherited `T.C` must not fall back to a mutable globals spelling.
    let constructor_id = if item.name.contains('.') {
        resolve_constructor_path(scope, exports, &item.name, span)?
    } else {
        None
    };
    let inherited = scope.checked_enclosing(&item.name, span)?;
    let had_scope_binding = scope.bindings.contains_key(&item.name) || inherited.is_some();
    let canonical = resolve_ref(scope, exports, &item.name, span)?;
    if !had_scope_binding && constructor_id.is_none() && !globals.contains_key(&canonical) {
        return Err(ElabError::UnboundName {
            name: item.name.clone(),
            span: span.clone(),
        });
    }
    if scope.current_local_names.contains(&item.name) {
        return Ok((canonical, None));
    }
    let selected_id = scope
        .qualified_ids
        .get(&item.name)
        .or_else(|| scope.binding_ids.get(&item.name))
        .copied()
        .or(constructor_id)
        .or_else(|| inherited.map(|(_, id)| id))
        .or_else(|| {
            // Only this scope's checked locals may use the ordinary globals
            // route; an inherited local above selected its exact checked ID.
            // An imported binding must already have its selected ID.
            (scope.locals.contains(&item.name) || (!had_scope_binding && !item.name.contains('.')))
                .then(|| globals.get(&canonical).copied())
                .flatten()
        })
        .ok_or_else(|| ElabError::UnboundName {
            name: item.name.clone(),
            span: span.clone(),
        })?;
    Ok((canonical, Some(selected_id)))
}

fn apply_export(
    scope: &mut Scope,
    exports: &HashMap<String, HashMap<String, String>>,
    inline_children: &HashMap<String, HashSet<String>>,
    file_inline_paths: &HashMap<String, HashSet<String>>,
    file_export_tables: &FileExportTables,
    file_export_ids: &HashMap<String, ProviderExportIds>,
    export_provenance: &HashMap<String, ExportProvenance>,
    owner: &str,
    file_root: Option<&str>,
    unit_inline_modules: &HashSet<String>,
    ordered_inline_modules: &HashSet<String>,
    prop_intros: &HashMap<String, Vec<String>>,
    globals: &HashMap<String, ken_kernel::GlobalId>,
    exports_here: &mut HashMap<String, String>,
    form: &ExportForm,
    span: &Span,
) -> Result<(), ElabError> {
    match form {
        ExportForm::Facade { module, items } => {
            let provider = select_module_provider(
                exports,
                inline_children,
                file_inline_paths,
                file_export_tables,
                file_export_ids,
                export_provenance,
                owner,
                file_root,
                unit_inline_modules,
                ordered_inline_modules,
                module,
                span,
            )?;
            let pubmap = provider.pubmap;
            let source_members = provider.members;
            for item in items {
                let canonical = pubmap
                    .get(&item.name)
                    .ok_or_else(|| ElabError::UnboundName {
                        name: format!("{module}.{}", item.name),
                        span: span.clone(),
                    })?;
                let surface = published_name(item);
                let selected_id = source_members.get(&item.name).copied().ok_or_else(|| {
                    ElabError::Internal(format!(
                        "facade member '{module}.{}' has no checked provider ID",
                        item.name
                    ))
                })?;
                publish_checked_identity(scope, exports_here, surface, canonical, selected_id, span)?;
                publish_family_intros(
                    scope, exports_here, prop_intros, surface, canonical,
                    &item.name, Some(source_members), globals, span,
                )?;
                for name in [item.name.as_str(), surface] {
                    if !scope.bindings.contains_key(name) && !globals.contains_key(name) {
                        scope.facade_only.insert(name.to_string());
                    }
                }
            }
        }
        ExportForm::InScope { items } => {
            for item in items {
                let (canonical, selected_id) =
                    select_in_scope_export(scope, exports, globals, item, span)?;
                let surface = published_name(item);
                let Some(selected_id) = selected_id else {
                    // A forward local owns its checked ID, not an ambient
                    // same-spelled declaration from another unit.
                    publish_identity(exports_here, surface, &canonical, span)?;
                    scope.pending_local_exports.insert(
                        surface.to_string(), (canonical, span.clone()),
                    );
                    continue;
                };
                publish_checked_identity(
                    scope, exports_here, surface, &canonical, selected_id, span,
                )?;
                let selected_members = (scope.qualified_ids.contains_key(&item.name)
                    || scope.binding_ids.contains_key(&item.name))
                    .then(|| scope.qualified_ids.clone());
                let source_members = selected_members.as_ref();
                publish_family_intros(
                    scope, exports_here, prop_intros, surface, &canonical,
                    &item.name, source_members, globals, span,
                )?;
            }
        }
    }
    Ok(())
}

// Check the whole claiming unit before it can mutate checked declarations or
// interface tables. The inline claim-site check below additionally covers
// claims introduced by a dependency loaded after this preflight.
fn precheck_module_paths(
    state: &ModuleState,
    decls: &[Decl],
    prefix: &str,
    claimant: &ModuleUnitOwner,
) -> Result<(), ElabError> {
    for decl in decls {
        if let Decl::ModuleDecl {
            name,
            decls: inner,
            span,
        } = decl.unwrap_pub()
        {
            let path = qualify(prefix, name);
            state.require_module_path_available(&path, claimant, span)?;
            precheck_module_paths(state, inner, &path, claimant)?;
        }
    }
    Ok(())
}

fn declared_module_paths(decls: &[Decl], prefix: &str, out: &mut HashSet<String>) {
    for decl in decls {
        if let Decl::ModuleDecl {
            name, decls: inner, ..
        } = decl.unwrap_pub()
        {
            let path = qualify(prefix, name);
            out.insert(path.clone());
            declared_module_paths(inner, &path, out);
        }
    }
}

fn imported_module_paths(decls: &[Decl], owner: &str, out: &mut Vec<(String, String, Span)>) {
    for decl in decls {
        match decl.unwrap_pub() {
            Decl::ImportDecl { module, span, .. } => {
                out.push((module.clone(), owner.to_string(), span.clone()));
            }
            Decl::ExportDecl {
                form: ExportForm::Facade { module, .. },
                span,
            } => out.push((module.clone(), owner.to_string(), span.clone())),
            Decl::ModuleDecl {
                name, decls: inner, ..
            } => imported_module_paths(inner, &qualify(owner, name), out),
            _ => {}
        }
    }
}

fn declared_inline_import(
    owner: &str,
    file_root: Option<&str>,
    module: &str,
    declared: &HashSet<String>,
) -> Option<String> {
    if module.contains('.') {
        return None;
    }
    let mut current = owner;
    loop {
        // The empty prefix is the lexical root of a direct in-memory unit,
        // but never an ancestor of a loaded file unit's dotted path.
        if current.is_empty() && file_root.is_some() {
            break;
        }
        let canonical = qualify(current, module);
        if declared.contains(&canonical) {
            return Some(canonical);
        }
        if current.is_empty() || file_root == Some(current) {
            break;
        }
        current = current.rsplit_once('.').map_or("", |(parent, _)| parent);
    }
    None
}

fn admission_boundary(decls: &[Decl]) -> Result<Option<(BoundaryHeader, Span)>, ElabError> {
    let mut found = None;
    for (index, decl) in decls.iter().enumerate() {
        if let Decl::BoundaryDecl {
            kind,
            admits,
            capabilities,
            allow_root_execution,
            span,
        } = decl.unwrap_pub()
        {
            if decl.is_pub() || index != 0 || found.is_some() {
                return Err(ElabError::ParseError {
                    msg:
                        "an anonymous program/package boundary must be the single first file header"
                            .to_string(),
                    span: span.clone(),
                });
            }
            found = Some((
                BoundaryHeader {
                    kind: *kind,
                    admits: admits.clone(),
                    capabilities: capabilities.clone(),
                    allow_root_execution: *allow_root_execution,
                },
                span.clone(),
            ));
        }
    }
    Ok(found)
}

fn valid_module_component(component: &str) -> bool {
    let mut chars = component.chars();
    chars.next().is_some_and(|first| first.is_ascii_uppercase())
        && chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '\'')
}

/// The single catalog root and dotted module entry named by a source path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogModulePath {
    pub root: PathBuf,
    pub entry: String,
}

/// Discovery result for the file actually read, not its CLI spelling.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SourcePathKind {
    CatalogUnit(CatalogModulePath),
    Isolated(Option<PathBuf>),
}

/// One canonical source path shared by reading, catalog mapping, and root
/// discovery. A failed canonicalization is a source-read error at each CLI
/// route, never a reason to fall back to lexical discovery.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiscoveredSourcePath {
    pub canonical: PathBuf,
    pub kind: SourcePathKind,
}

pub fn discover_source_path(path: &Path) -> std::io::Result<DiscoveredSourcePath> {
    let canonical = std::fs::canonicalize(path)?;
    let kind = match catalog_module_from_path(&canonical) {
        Some(unit) => SourcePathKind::CatalogUnit(unit),
        None => SourcePathKind::Isolated(
            canonical.parent().and_then(catalog_root_at_or_above),
        ),
    };
    Ok(DiscoveredSourcePath { canonical, kind })
}

/// The nearest catalog root at or above an already-canonical directory.
/// Every discovery entry shares this one ancestor rule.
fn catalog_root_at_or_above(canonical_dir: &Path) -> Option<PathBuf> {
    canonical_dir
        .ancestors()
        .map(|dir| dir.join("catalog").join("packages"))
        .find(|root| root.is_dir())
}

/// Catalog-root discovery for pathless callers such as the REPL. The
/// directory is canonicalized first; a failure is returned, never replaced
/// by lexical or rootless discovery.
pub fn discover_directory_root(dir: &Path) -> std::io::Result<Option<PathBuf>> {
    let canonical = std::fs::canonicalize(dir)?;
    Ok(catalog_root_at_or_above(&canonical))
}

/// Invert the catalog-root path mapping used by [`source_path`].
///
/// The nearest `catalog/packages` ancestor is the root. Paths outside such a
/// root, paths without a source extension, and paths containing an invalid
/// module component are not catalog module paths and return `None` so callers
/// can retain their isolated-file behavior.
pub fn catalog_module_from_path(path: &Path) -> Option<CatalogModulePath> {
    let parent = path.parent()?;
    let root = parent.ancestors().find(|ancestor| {
        ancestor.file_name().is_some_and(|name| name == "packages")
            && ancestor
                .parent()
                .and_then(Path::file_name)
                .is_some_and(|name| name == "catalog")
    })?;
    let relative = path.strip_prefix(root).ok()?;
    let mut components = relative.iter().collect::<Vec<_>>();
    let leaf = components.pop()?.to_str()?;
    let leaf = leaf
        .strip_suffix(".ken.md")
        .or_else(|| leaf.strip_suffix(".ken"))?;

    let mut module = components
        .into_iter()
        .map(|component| component.to_str())
        .collect::<Option<Vec<_>>>()?;
    module.push(leaf);
    if module.is_empty() || !module.iter().copied().all(valid_module_component) {
        return None;
    }
    Some(CatalogModulePath {
        root: root.to_path_buf(),
        entry: module.join("."),
    })
}

fn source_path(root: &Path, module: &str, span: &Span) -> Result<PathBuf, ElabError> {
    if module.is_empty() || !module.split('.').all(valid_module_component) {
        return Err(ElabError::ParseError {
            msg: format!("invalid dotted module path '{module}'"),
            span: span.clone(),
        });
    }
    let mut stem = root.to_path_buf();
    for component in module.split('.') {
        stem.push(component);
    }

    // The strict bijection makes a path position a leaf or a directory, never
    // both. It also permits exactly one source spelling for the leaf.
    let ken = stem.with_extension("ken");
    let ken_md = stem.with_extension("ken.md");
    let existing: Vec<PathBuf> = [ken, ken_md]
        .into_iter()
        .filter(|path| path.is_file())
        .collect();
    if stem.is_dir() && !existing.is_empty() {
        return Err(ElabError::ParseError {
            msg: format!("module path '{module}' is both a source leaf and a directory"),
            span: span.clone(),
        });
    }
    match existing.as_slice() {
        [path] => Ok(path.clone()),
        [] => Err(ElabError::UnboundName {
            name: module.to_string(),
            span: span.clone(),
        }),
        _ => Err(ElabError::ParseError {
            msg: format!("module path '{module}' has both .ken and .ken.md source leaves"),
            span: span.clone(),
        }),
    }
}

/// The imports of a unit that are files, in the order of its text. A same-unit
/// child is never a file, even if it is declared later.
fn file_imports(
    decls: &[Decl],
    file_root: Option<&str>,
    local_modules: &HashSet<String>,
) -> Vec<(String, Span)> {
    let mut imports = Vec::new();
    imported_module_paths(decls, file_root.unwrap_or(""), &mut imports);
    imports
        .into_iter()
        .filter(|(module, owner, _)| {
            declared_inline_import(owner, file_root, module, local_modules).is_none()
        })
        .map(|(module, _, span)| (module, span))
        .collect()
}

/// The file modules that a unit imports, in the order of its text.
fn unit_imports(parsed: &ParsedUnit, module: Option<&str>) -> Vec<(String, Span)> {
    let mut local_modules = HashSet::new();
    declared_module_paths(&parsed.decls, module.unwrap_or(""), &mut local_modules);
    file_imports(&parsed.decls, module, &local_modules)
}

struct ParsedUnit {
    decls: Vec<Decl>,
    literate: Option<(String, crate::literate::KenMdExtraction)>,
}

fn read_unit_text(path: &Path, span: &Span) -> Result<String, ElabError> {
    std::fs::read_to_string(path).map_err(|error| ElabError::ParseError {
        msg: format!("failed to read module source '{}': {error}", path.display()),
        span: span.clone(),
    })
}

fn parse_unit_text(source: String, literate: bool) -> Result<ParsedUnit, ElabError> {
    if literate {
        let extracted = crate::literate::extract_ken_md(&source)?;
        crate::literate::validate_ken_md_fences(&extracted)?;
        let decls = crate::parser::parse_decls(&extracted.source)?;
        Ok(ParsedUnit {
            decls,
            literate: Some((source, extracted)),
        })
    } else {
        Ok(ParsedUnit {
            decls: crate::parser::parse_decls(&source)?,
            literate: None,
        })
    }
}

fn refresh_carried_instance_admission(elab: &mut ElabEnv) {
    let Some(admitted) = elab.class_env.direct_use_packages.as_ref() else {
        return;
    };
    let public_ids: HashSet<ken_kernel::GlobalId> = admitted
        .iter()
        .flat_map(|package| elab.module_state.package_export_ids(package))
        .collect();
    let carried: Vec<ken_kernel::GlobalId> = elab
        .class_env
        .instances_by_id
        .iter()
        .filter_map(|((class_id, head), info)| {
            (public_ids.contains(class_id)
                || matches!(head, crate::classes::InstanceHeadKey::Global(id) if public_ids.contains(id)))
            .then_some(info.instance_id)
        })
        .collect();
    elab.class_env.direct_use_instances.extend(carried);
}

/// Rebuild a cached unit's dependency-first V1 result closure, deduplicated by
/// definition id, from the per-unit results and import edges retained at load.
fn loaded_results_for_unit(
    elab: &ElabEnv,
    module: &str,
) -> Result<Vec<crate::elab::ElabResult>, ElabError> {
    fn collect(
        elab: &ElabEnv,
        module: &str,
        visited_modules: &mut HashSet<String>,
        visited_ids: &mut HashSet<ken_kernel::GlobalId>,
        results: &mut Vec<crate::elab::ElabResult>,
    ) -> Result<(), ElabError> {
        if !visited_modules.insert(module.to_string()) {
            return Ok(());
        }
        let dependencies = elab
            .module_state
            .loaded_unit_dependencies
            .get(module)
            .ok_or_else(|| {
                ElabError::Internal(format!(
                    "loaded module '{module}' has no retained dependency edges"
                ))
            })?;
        for dependency in dependencies {
            collect(elab, dependency, visited_modules, visited_ids, results)?;
        }
        let own_results = elab
            .module_state
            .loaded_unit_results
            .get(module)
            .ok_or_else(|| {
                ElabError::Internal(format!(
                    "loaded module '{module}' has no retained V1 results"
                ))
            })?;
        for result in own_results {
            if visited_ids.insert(result.def_id) {
                results.push(result.clone());
            }
        }
        Ok(())
    }

    let mut results = Vec::new();
    collect(
        elab,
        module,
        &mut HashSet::new(),
        &mut HashSet::new(),
        &mut results,
    )?;
    Ok(results)
}

/// Load a file unit from its saved form, if the run has one.
fn load_saved_unit(
    elab: &mut ElabEnv,
    module: &str,
    dependencies: &[String],
) -> Result<Option<saved_module::Unit>, ElabError> {
    let Some(mut saved) = elab.module_state.saved_modules.take() else {
        return Ok(None);
    };
    let loaded = saved.files.get(module).map(|octets| {
        let nothing = HashSet::new();
        let needed = saved.needed.as_ref();
        let needed = needed.map(|needed| needed.get(module).unwrap_or(&nothing));
        saved_module::load(elab, module, dependencies, octets, needed)
    });
    let loaded = match loaded {
        None => Ok(None),
        Some(Ok((unit, left_out))) => {
            saved.loaded.push(module.to_string());
            saved.left_out += left_out;
            Ok(Some(unit))
        }
        Some(Err(reason)) => {
            let error = format!("the saved form of {module} is refused: {reason}");
            saved.refused.push((module.to_string(), reason));
            Err(ElabError::Internal(error))
        }
    };
    elab.module_state.saved_modules = Some(saved);
    loaded
}

/// Elaborate the declarations of a file unit whose dependencies are loaded.
fn elaborate_unit(
    elab: &mut ElabEnv,
    module: &str,
    decls: &[Decl],
    owner: &ModuleUnitOwner,
    local_modules: &HashSet<String>,
) -> Result<saved_module::Unit, ElabError> {
    elab.module_state.row_journal = elab
        .module_state
        .saved_modules
        .is_some()
        .then(Default::default);
    let mut scope = elab.module_state.fresh_root_scope();
    // Only the approved file unit owns these pre-source IDs. An ordinary
    // export publishes them through its provider table; other units must
    // import that provider, never resolve the live process-global spelling.
    for (name, id) in elab.module_state.package_home_ids(module) {
        if name.contains("::") {
            // An attached proof is selected under its subject, never bare.
            scope.qualified_ids.insert(name.clone(), *id);
        } else {
            scope.bindings.insert(name.clone(), name.clone());
            scope.binding_ids.insert(name.clone(), *id);
        }
    }
    let mut unit_definitions = HashSet::new();
    let mut ordered_inline_modules = HashSet::new();
    let (results, exports) = expand_scope(
        elab,
        decls,
        module,
        owner,
        local_modules,
        &mut ordered_inline_modules,
        &mut scope,
        &mut unit_definitions,
        true,
    )?;
    // A file's descendants are those it declared AND expanded, not
    // similarly spelled edges retained from another source unit.
    let paths: HashSet<String> = local_modules
        .intersection(&ordered_inline_modules)
        .cloned()
        .collect();
    let mut tables: HashMap<String, HashMap<String, String>> = paths
        .iter()
        .filter_map(|path| {
            elab.module_state
                .exports
                .get(path)
                .map(|pubmap| (path.clone(), pubmap.clone()))
        })
        .collect();
    let mut member_ids: ProviderExportIds = paths
        .iter()
        .filter_map(|path| {
            elab.module_state
                .export_provenance
                .get(path)
                .and_then(|owner| owner.member_ids.get(path))
                .map(|ids| (path.clone(), ids.clone()))
        })
        .collect();
    member_ids.insert(
        module.to_string(),
        checked_export_ids(&mut scope, &exports, &elab.globals)?,
    );
    tables.insert(module.to_string(), exports);
    elab.module_state
        .loaded_unit_scopes
        .insert(module.to_string(), scope);
    Ok(saved_module::Unit {
        results,
        paths,
        tables,
        member_ids,
    })
}

/// A type or a constructor that a library makes public, or what it passes on from the
/// prelude.
pub(crate) struct PublicType {
    pub(crate) name: String,
    pub(crate) id: ken_kernel::GlobalId,
    /// The name that it has in the program already. It gets no second one, which could
    /// become the name in its symbol.
    pub(crate) global: Option<String>,
    /// For a data type or a constructor, the data type and all its constructors by the
    /// names that its source gives them. Which of them a program may name is decided by
    /// the unit's public names.
    pub(crate) family: Option<(ken_kernel::GlobalId, HashMap<String, ken_kernel::GlobalId>)>,
}

/// A record of a library, public or not. A program that has a value of it reads its
/// fields by their names.
pub(crate) struct LibraryRecord {
    /// As in a build from source.
    pub(crate) name: String,
    pub(crate) id: ken_kernel::GlobalId,
    pub(crate) field_names: Vec<String>,
    pub(crate) field_types: Vec<ken_kernel::Term>,
}

/// What a separately compiled library brings into the environment of a program.
#[derive(Default)]
pub(crate) struct LibraryUnit {
    /// Checked declarations with the fixities that an import from source brings along
    /// (`33 §6`).
    pub(crate) exports: Vec<(String, ken_kernel::GlobalId, crate::ast::Fixity)>,
    /// What else an import can name.
    pub(crate) types: Vec<PublicType>,
    pub(crate) records: Vec<LibraryRecord>,
    /// What the checked types do not say of the exports and of everything that they reach.
    pub(crate) declarations: Vec<(ken_kernel::GlobalId, crate::compiler_driver::DeclaredFact)>,
    /// The names of all constructors as in a build from source, for messages.
    pub(crate) constructor_names: Vec<(ken_kernel::GlobalId, String)>,
    /// The modules whose instances it brings, itself among them if it has one, and the
    /// libraries that its exports use.
    pub(crate) providers: BTreeSet<String>,
    /// All declarations of the library, by which a report knows whose they are.
    pub(crate) results: Vec<crate::elab::ElabResult>,
}

/// Put a separately compiled library in the place of the file unit `module`. Its
/// exports are the unit's public names; an import finds a loaded unit and looks for
/// no source.
pub(crate) fn install_library_unit(
    elab: &mut ElabEnv,
    module: &str,
    unit: LibraryUnit,
) -> Result<(), ElabError> {
    let LibraryUnit {
        exports,
        types,
        records,
        declarations,
        constructor_names,
        providers,
        results,
    } = unit;
    let owner = ModuleUnitOwner::File(module.to_string());
    let span = Span::zero();
    if elab.module_state.loaded_units.contains_key(module) {
        return Err(ElabError::ModuleOwnerClash {
            path: module.to_string(),
            owner: owner.description(),
            claimant: "another library".to_string(),
            span,
        });
    }
    elab.module_state
        .require_module_path_available(module, &owner, &span)?;
    let mut table = HashMap::new();
    let mut ids = HashMap::new();
    for (name, id, fixity) in &exports {
        let canonical = format!("{module}.{name}");
        elab.globals.insert(canonical.clone(), *id);
        elab.fixities.insert(*id, *fixity);
        table.insert(name.clone(), canonical);
        ids.insert(name.clone(), *id);
    }
    let mut named_before = HashSet::new();
    for PublicType {
        name,
        id,
        global,
        family,
    } in types
    {
        let canonical = match global {
            Some(global) => {
                named_before.insert(id);
                global
            }
            None => {
                let canonical = format!("{module}.{name}");
                elab.globals.insert(canonical.clone(), id);
                canonical
            }
        };
        if let Some((family, constructors)) = family {
            let members = &mut elab.module_state.constructor_members;
            members.entry(family).or_insert(constructors);
        }
        table.insert(name.clone(), canonical);
        ids.insert(name, id);
    }
    // An import from source fills the same tables, by the name and by the identity.
    for (id, fact) in declarations {
        if named_before.contains(&id) {
            continue;
        }
        let effects = match fact {
            crate::compiler_driver::DeclaredFact::Effects(effects) => effects,
            // The import of the library has read them.
            crate::compiler_driver::DeclaredFact::Class(_)
            | crate::compiler_driver::DeclaredFact::Instance(_)
            | crate::compiler_driver::DeclaredFact::Library(_)
            | crate::compiler_driver::DeclaredFact::Module(_) => continue,
            crate::compiler_driver::DeclaredFact::Requires(premises) => {
                let counts = (premises.parameters, premises.premises);
                elab.preconditions.insert(id, counts);
                continue;
            }
        };
        for name in ids.iter().filter(|(_, named)| **named == id).map(|(name, _)| name) {
            let canonical = format!("{module}.{name}");
            elab.effect_rows.insert(canonical.clone(), effects.own_row());
            elab.type_carried_rows.insert(canonical.clone(), effects.carried_row());
            elab.type_charged_args.insert(canonical, effects.charged.clone());
        }
        elab.effect_rows_by_id.insert(id, effects.own_row());
        elab.type_carried_rows_by_id.insert(id, effects.carried_row());
        if let Some(charged) = effects.charged {
            elab.type_charged_args_by_id.insert(id, charged);
        }
    }
    for record in records {
        elab.class_env.register_record(
            record.name,
            record.id,
            record.field_names,
            record.field_types,
        );
    }
    elab.class_env.library_constructors.extend(constructor_names);
    let member_ids: ProviderExportIds = HashMap::from([(module.to_string(), ids)]);
    let scope = elab.module_state.fresh_root_scope();
    let state = &mut elab.module_state;
    let module = module.to_string();
    state.file_export_tables.insert(
        module.clone(),
        HashMap::from([(module.clone(), table.clone())]),
    );
    state
        .file_export_ids
        .insert(module.clone(), member_ids.clone());
    state.file_inline_paths.insert(module.clone(), HashSet::new());
    state.export_provenance.insert(
        module.clone(),
        ExportProvenance {
            inline_paths: HashSet::new(),
            file_root: Some(module.clone()),
            member_ids,
        },
    );
    state.exports.insert(module.clone(), table);
    state.loaded_unit_scopes.insert(module.clone(), scope);
    let ids = exports.iter().map(|(_, id, _)| *id).collect();
    state.loaded_units.insert(module.clone(), ids);
    state.loaded_unit_results.insert(module.clone(), results);
    state
        .loaded_unit_dependencies
        .insert(module.clone(), Vec::new());
    // They count where an import comes to the library, as those of a module do.
    state.instances_ahead.extend(providers.iter().cloned());
    state.library_providers.insert(module.clone(), providers);
    state.record_module_paths([module], &owner);
    Ok(())
}

/// Which instances the importer of a unit may use, put aside while the unit is loaded.
struct InstanceAdmission {
    package: Option<String>,
    direct_use: Option<HashSet<String>>,
    direct_instances: HashSet<ken_kernel::GlobalId>,
    implicit_single_provider: bool,
}

impl InstanceAdmission {
    /// Whether no unit imports the one that was entered.
    fn is_root(&self) -> bool {
        self.package.is_none() && self.direct_use.is_none()
    }

    fn enter(elab: &mut ElabEnv, module: &str, boundary: Option<&BoundaryHeader>) -> Self {
        let classes = &mut elab.class_env;
        let previous = Self {
            package: classes.current_package.clone(),
            direct_use: classes.direct_use_packages.clone(),
            direct_instances: classes.direct_use_instances.clone(),
            implicit_single_provider: classes.implicit_single_provider,
        };
        classes.current_package = Some(module.to_string());
        if let Some(header) = boundary {
            let admits = header.admits.iter().flatten().cloned();
            classes.direct_use_packages = Some(admits.collect());
            classes.implicit_single_provider = false;
        } else if previous.is_root() {
            classes.direct_use_packages = Some(HashSet::new());
            classes.implicit_single_provider = true;
        }
        if boundary.is_some() || previous.is_root() {
            classes.direct_use_instances.clear();
        }
        previous
    }

    fn leave(self, elab: &mut ElabEnv) {
        let classes = &mut elab.class_env;
        classes.current_package = self.package;
        classes.direct_use_packages = self.direct_use;
        classes.direct_use_instances = self.direct_instances;
        classes.implicit_single_provider = self.implicit_single_provider;
    }
}

/// Load one file unit through the active-stack gate. Import edges are
/// discovered before `expand_scope`, so a cyclic unit is rejected before any
/// of that unit's declarations are admitted to the flat kernel environment.
///
/// The entry of a run is always checked from source: its document fences need
/// the scope that only elaboration makes.
fn load_unit(
    elab: &mut ElabEnv,
    module: &str,
    span: &Span,
    is_entry: bool,
) -> Result<(Vec<ken_kernel::GlobalId>, Vec<crate::elab::ElabResult>), ElabError> {
    if let Some(start) = elab
        .module_state
        .active_imports
        .iter()
        .position(|active| active == module)
    {
        let mut cycle = elab.module_state.active_imports[start..].to_vec();
        cycle.push(module.to_string());
        return Err(ElabError::ImportCycle {
            cycle,
            span: span.clone(),
        });
    }
    if elab.module_state.loaded_units.contains_key(module) {
        before_libraries::reach(elab, module);
        let results = loaded_results_for_unit(elab, module)?;
        let ids = elab.module_state.loaded_units[module].clone();
        return Ok((ids, results));
    }

    let root = elab
        .module_state
        .catalog_roots
        .first()
        .expect("N2 root count is checked at the public entry point")
        .clone();
    // A missing file is not a unit and claims no path; it refuses at its
    // import (`33 §3.2`). Only a located file unit can clash (`33 §3.1`).
    let path = source_path(&root, module, span)?;
    let owner = ModuleUnitOwner::File(module.to_string());
    elab.module_state
        .require_module_path_available(module, &owner, span)?;
    // The text that gave the module its key is the one that is checked.
    let saved = elab.module_state.saved_modules.as_ref();
    let sources = saved.and_then(|saved| saved.sources.clone());
    let read = sources.as_ref().and_then(|sources| sources.get(module));
    let read = read.filter(|unit| unit.path == path);
    let as_read = read.is_some() || sources.is_none();
    let parsed = match read {
        Some(unit) => unit.parsed.clone(),
        None => {
            let literate = path.to_string_lossy().ends_with(".ken.md");
            Arc::new(parse_unit_text(read_unit_text(&path, span)?, literate)?)
        }
    };
    let decls = &parsed.decls[..];
    precheck_module_paths(&elab.module_state, decls, module, &owner)?;

    let boundary = admission_boundary(decls)?;
    let previous = InstanceAdmission::enter(elab, module, boundary.as_ref().map(|(h, _)| h));
    let root_unit = previous.is_root();

    let mut local_modules = HashSet::new();
    declared_module_paths(decls, module, &mut local_modules);
    elab.module_state.active_imports.push(module.to_string());
    let mut dependency_results = Vec::new();
    let mut loaded_dependencies = Vec::new();
    let result = (|| {
        // A same-unit child is not among them: the ordered pass will reject its
        // premature use at the import. An unrelated global export is not a file
        // load.
        for (dependency, import_span) in file_imports(decls, Some(module), &local_modules) {
            let (_, results) = load_unit(elab, &dependency, &import_span, false)?;
            loaded_dependencies.push(dependency);
            dependency_results.extend(results);
        }
        refresh_carried_instance_admission(elab);
        // A dependency can claim a previously unowned path during this load.
        // Recheck before this unit writes any of its own declarations.
        elab.module_state
            .require_module_path_available(module, &owner, span)?;
        precheck_module_paths(&elab.module_state, decls, module, &owner)?;

        // Every loaded source unit is an ordinary orphan-check module. Assign
        // its id only after dependencies return so their current-module ids do
        // not leak into this unit's declarations.
        elab.class_env.enter_loaded_unit();

        let start = saved_module::Start::of(elab);
        let loaded = if is_entry || !as_read {
            None
        } else {
            load_saved_unit(elab, module, &loaded_dependencies)?
        };
        let from_source = loaded.is_none() && as_read;
        let unit = match loaded {
            Some(unit) => unit,
            None => elaborate_unit(elab, module, decls, &owner, &local_modules)?,
        };
        let ids: Vec<ken_kernel::GlobalId> =
            unit.results.iter().map(|result| result.def_id).collect();
        // Keep the current import provenance paired with this export-table
        // write; the file-specific path remains cached for explicit roots
        // imports.
        let exports = unit.tables[module].clone();
        let state = &mut elab.module_state;
        state
            .file_export_tables
            .insert(module.to_string(), unit.tables);
        state
            .file_export_ids
            .insert(module.to_string(), unit.member_ids.clone());
        state
            .file_inline_paths
            .insert(module.to_string(), unit.paths.clone());
        state.export_provenance.insert(
            module.to_string(),
            ExportProvenance {
                inline_paths: unit.paths,
                file_root: Some(module.to_string()),
                member_ids: unit.member_ids,
            },
        );
        state.exports.insert(module.to_string(), exports);

        certify_standard_operator_home(elab, module, None)?;
        elab.module_state
            .unit_numbers
            .insert(module.to_string(), start.numbers(elab));
        Ok((ids, unit.results, from_source.then_some(start)))
    })();
    let journal = elab.module_state.row_journal.take();
    let popped = elab.module_state.active_imports.pop();
    debug_assert_eq!(popped.as_deref(), Some(module));
    previous.leave(elab);

    let (ids, own_results, from_source) = result?;
    elab.module_state.record_module_paths(
        local_modules
            .into_iter()
            .chain(std::iter::once(module.to_string())),
        &owner,
    );
    let mut closure_results = Vec::new();
    let mut seen_ids = HashSet::new();
    for result in dependency_results.into_iter().chain(own_results.iter().cloned()) {
        if seen_ids.insert(result.def_id) {
            closure_results.push(result);
        }
    }
    if root_unit {
        elab.module_state.boundary_header = boundary.map(|(header, _)| header);
    }
    elab.module_state
        .loaded_units
        .insert(module.to_string(), ids.clone());
    elab.module_state
        .loaded_unit_results
        .insert(module.to_string(), own_results);
    if let (Some(start), Some(journal)) = (from_source, journal) {
        let written = saved_module::write(elab, module, &loaded_dependencies, &start, &journal);
        if let Some(saved) = &mut elab.module_state.saved_modules {
            match written {
                Ok(octets) => {
                    saved.files.insert(module.to_string(), octets);
                }
                Err(reason) => saved.unsaved.push((module.to_string(), reason)),
            }
        }
    }
    elab.module_state
        .loaded_unit_dependencies
        .insert(module.to_string(), loaded_dependencies);
    if let Some(literate) = parsed.literate.clone() {
        elab.module_state
            .loaded_literate_units
            .insert(module.to_string(), literate);
    }
    Ok((ids, closure_results))
}

/// Execute the document-check obligations for one already-loaded entry unit.
///
/// Dependency loading never calls this function. A front end calls it only for
/// the dotted module selected as its entry, preserving the isolated `.ken.md`
/// contract without turning checked fences into part of a module's interface.
pub(crate) fn execute_loaded_entry_checked_fences_v1(
    elab: &mut ElabEnv,
    entry: &str,
    rejections: Option<&mut Vec<(std::ops::Range<usize>, ElabError)>>,
) -> Result<Vec<crate::elab::ElabResult>, ElabError> {
    if !elab.module_state.loaded_units.contains_key(entry) {
        return Err(ElabError::Internal(format!(
            "cannot check fences for unloaded module entry '{entry}'"
        )));
    }
    let Some((source, extracted)) = elab.module_state.loaded_literate_units.get(entry).cloned()
    else {
        return Ok(Vec::new());
    };
    let scope = elab
        .module_state
        .loaded_unit_scopes
        .get(entry)
        .cloned()
        .ok_or_else(|| {
            ElabError::Internal(format!(
                "loaded module entry '{entry}' has no completed scope"
            ))
        })?;
    let previous = std::mem::replace(&mut elab.module_state.root_scope, scope);
    let result = elab.execute_ken_md_checked_fences_reporting(&source, &extracted, rejections);
    elab.module_state.root_scope = previous;
    result
}

/// Plural-root entry point for the N2 in-repo loader (`33 §3.2`).
pub fn elaborate_module_from_roots(
    elab: &mut ElabEnv,
    roots: &[PathBuf],
    entry: &str,
) -> Result<Vec<ken_kernel::GlobalId>, ElabError> {
    elaborate_module_from_roots_v1_inner(elab, roots, entry).map(|(ids, _)| ids)
}

/// Elaborate a roots-loaded unit and return the V1 results of its whole
/// dependency closure, whether loaded by this call or cached from an earlier
/// one, dependency-first and deduplicated by definition id.
pub fn elaborate_module_from_roots_v1(
    elab: &mut ElabEnv,
    roots: &[PathBuf],
    entry: &str,
) -> Result<Vec<crate::elab::ElabResult>, ElabError> {
    elaborate_module_from_roots_v1_inner(elab, roots, entry).map(|(_, results)| results)
}

/// Select the one N2 catalog root for this run. Only the isolated-source
/// route may select none; a roots entry and set_catalog_roots_v1 need
/// exactly one. A changed selection cannot reinterpret checked imports.
fn select_catalog_roots_v1(
    elab: &mut ElabEnv,
    roots: &[PathBuf],
    allow_empty: bool,
) -> Result<(), ElabError> {
    require_fixed_proved_identity(&elab.env, &elab.globals)?;
    require_pre_source_floor_identities(&elab.module_state, &elab.globals)?;
    if roots.len() != 1 && !(allow_empty && roots.is_empty()) {
        return Err(ElabError::ParseError {
            msg: format!(
                "N2 requires exactly one populated catalog root, found {}",
                roots.len()
            ),
            span: Span::zero(),
        });
    }
    if !elab.module_state.catalog_roots_selected {
        elab.module_state.catalog_roots = roots.to_vec();
        elab.module_state.catalog_roots_selected = true;
    } else if elab.module_state.catalog_roots != roots {
        return Err(ElabError::ParseError {
            msg: "catalog roots cannot change during one elaboration run".to_string(),
            span: Span::zero(),
        });
    }
    Ok(())
}

/// Set catalog roots for ordinary `elaborate_file_v1` and
/// `elaborate_decl_v1` calls without selecting the isolated-source route.
/// An empty selection is rejected; an env with no selected roots keeps its
/// existing import refusal.
pub fn set_catalog_roots_v1(elab: &mut ElabEnv, roots: &[PathBuf]) -> Result<(), ElabError> {
    select_catalog_roots_v1(elab, roots, false)
}

fn elaborate_module_from_roots_v1_inner(
    elab: &mut ElabEnv,
    roots: &[PathBuf],
    entry: &str,
) -> Result<(Vec<ken_kernel::GlobalId>, Vec<crate::elab::ElabResult>), ElabError> {
    select_catalog_roots_v1(elab, roots, false)?;
    load_unit(elab, entry, &Span::zero(), true)
}

/// Prepare one in-memory root and its explicit catalog imports for Strict.
/// Production file, runner and native preparation share this env-taking seam;
/// native preparation retains separate declaration/example identity sets.
pub(crate) fn prepare_isolated_strict_scope_v1(
    elab: &mut ElabEnv,
    src: &str,
    literate: bool,
    roots: &[PathBuf],
) -> Result<(), ElabError> {
    require_fixed_proved_identity(&elab.env, &elab.globals)?;
    require_pre_source_floor_identities(&elab.module_state, &elab.globals)?;
    if roots.len() > 1 {
        return Err(ElabError::ParseError {
            msg: format!(
                "N2 requires exactly one populated catalog root, found {}",
                roots.len()
            ),
            span: Span::zero(),
        });
    }
    if elab.module_state.catalog_roots_selected
        && elab.module_state.catalog_roots != roots
    {
        return Err(ElabError::ParseError {
            msg: "catalog roots cannot change during one elaboration run".to_string(),
            span: Span::zero(),
        });
    }
    let decls = if literate {
        let extracted = crate::literate::extract_ken_md(src)?;
        crate::parser::parse_decls(&extracted.source)?
    } else {
        crate::parser::parse_decls(src)?
    };
    let mut local_modules = HashSet::new();
    declared_module_paths(&decls, "", &mut local_modules);
    let mut imports = Vec::new();
    imported_module_paths(&decls, "", &mut imports);
    for (dependency, owner, span) in &imports {
        if declared_inline_import(owner, None, dependency, &local_modules).is_none()
            && roots.is_empty()
            && !elab.module_state.loaded_units.contains_key(dependency)
        {
            return Err(ElabError::UnboundName {
                name: dependency.clone(),
                span: span.clone(),
            });
        }
    }
    select_catalog_roots_v1(elab, roots, true)?;
    for (dependency, owner, span) in imports {
        if declared_inline_import(&owner, None, &dependency, &local_modules).is_none() {
            load_unit(elab, &dependency, &span, false)?;
        }
    }
    // Each isolated source is its own unit (33 §3.3): it starts from a fresh
    // scope and never inherits another source's imports or locals.
    elab.module_state.root_scope = elab.module_state.fresh_root_scope();
    Ok(())
}

/// Strict entry for an isolated source. Unlike the file-unit entry, the
/// source itself is an in-memory root; only explicit imports load catalog
/// units. All entries use the same source-resolution rule.
pub fn elaborate_isolated_strict_v1(
    elab: &mut ElabEnv,
    src: &str,
    literate: bool,
    roots: &[PathBuf],
) -> Result<Vec<crate::elab::ElabResult>, ElabError> {
    prepare_isolated_strict_scope_v1(elab, src, literate, roots)?;
    if literate {
        elab.elaborate_ken_md_file_v1(src)
    } else {
        elab.elaborate_file_v1(src)
    }
}

/// Rename the declared name(s) of a raw surface `Decl` to their fully
/// qualified form (`prefix.name`), leaving every reference *inside* the
/// decl's body/type/etc untouched (those are qualified later, post-resolve,
/// by `rewrite_rdecl`). Only decl kinds with a single ordinary declared
/// name participate in module qualification. Class declarations are
/// qualified like data, while remaining ordered barriers for class-registry
/// side effects. Records, laws, foreign declarations, temporal obligations and
/// prove obligations also qualify on their ordered barrier paths. Instances
/// retain a separate elaboration path.
fn qualify_decl_name(decl: &Decl, prefix: &str) -> Decl {
    match decl {
        Decl::ViewDecl {
            keyword,
            name,
            params,
            ret_ty,
            requires,
            ensures,
            constraints,
            visits,
            body,
            is_space_op,
            span,
        } => Decl::ViewDecl {
            keyword: *keyword,
            name: qualify(prefix, name),
            params: params.clone(),
            ret_ty: ret_ty.clone(),
            requires: requires.clone(),
            ensures: ensures.clone(),
            constraints: constraints.clone(),
            visits: visits.clone(),
            body: body.clone(),
            is_space_op: *is_space_op,
            span: span.clone(),
        },
        Decl::SpaceDecl {
            name,
            cells,
            operations,
            span,
        } => Decl::SpaceDecl {
            name: qualify(prefix, name),
            cells: cells.clone(),
            operations: operations.clone(),
            span: span.clone(),
        },
        Decl::LetDecl {
            name,
            ty,
            val,
            span,
        } => Decl::LetDecl {
            name: qualify(prefix, name),
            ty: ty.clone(),
            val: val.clone(),
            span: span.clone(),
        },
        Decl::DataDecl {
            name,
            type_params,
            ctors,
            span,
        } => Decl::DataDecl {
            name: qualify(prefix, name),
            type_params: type_params.clone(),
            ctors: ctors
                .iter()
                .map(|c| CtorDecl {
                    name: qualify(prefix, &c.name),
                    args: c.args.clone(),
                    field_labels: c.field_labels.clone(),
                    span: c.span.clone(),
                })
                .collect(),
            span: span.clone(),
        },
        Decl::ExplicitDataDecl {
            name,
            params,
            family,
            ctors,
            span,
        } => Decl::ExplicitDataDecl {
            name: qualify(prefix, name),
            params: params.clone(),
            family: family.clone(),
            ctors: ctors
                .iter()
                .map(|c| match c {
                    ExplicitDataCtor::Simple(c) => ExplicitDataCtor::Simple(CtorDecl {
                        name: qualify(prefix, &c.name),
                        args: c.args.clone(),
                        field_labels: c.field_labels.clone(),
                        span: c.span.clone(),
                    }),
                    ExplicitDataCtor::Signature {
                        name,
                        signature,
                        span,
                    } => ExplicitDataCtor::Signature {
                        name: qualify(prefix, name),
                        signature: signature.clone(),
                        span: span.clone(),
                    },
                })
                .collect(),
            span: span.clone(),
        },
        Decl::TypeAlias { name, ty, span } => Decl::TypeAlias {
            name: qualify(prefix, name),
            ty: ty.clone(),
            span: span.clone(),
        },
        Decl::ClassDecl {
            name,
            param,
            param_kind,
            fields,
            span,
        } => Decl::ClassDecl {
            name: qualify(prefix, name),
            param: param.clone(),
            param_kind: param_kind.clone(),
            fields: fields.clone(),
            span: span.clone(),
        },
        Decl::RecordDecl { name, fields, span } => Decl::RecordDecl {
            name: qualify(prefix, name),
            fields: fields.clone(),
            span: span.clone(),
        },
        Decl::LawDecl {
            name,
            param,
            fields,
            span,
        } => Decl::LawDecl {
            name: qualify(prefix, name),
            param: param.clone(),
            fields: fields.clone(),
            span: span.clone(),
        },
        Decl::ForeignDecl {
            name,
            ty,
            symbol,
            library,
            is_pure,
            visits,
            span,
        } => Decl::ForeignDecl {
            name: qualify(prefix, name),
            ty: ty.clone(),
            symbol: symbol.clone(),
            library: library.clone(),
            is_pure: *is_pure,
            visits: visits.clone(),
            span: span.clone(),
        },
        Decl::TemporalDecl {
            name,
            formula,
            source,
            span,
        } => Decl::TemporalDecl {
            name: qualify(prefix, name),
            formula: formula.clone(),
            source: source.clone(),
            span: span.clone(),
        },
        Decl::ProveDecl { name, prop, span } => Decl::ProveDecl {
            name: qualify(prefix, name),
            prop: prop.clone(),
            span: span.clone(),
        },
        Decl::PropDecl {
            name,
            params,
            ret_ty,
            intros,
            span,
        } => Decl::PropDecl {
            name: qualify(prefix, name),
            params: params.clone(),
            ret_ty: ret_ty.clone(),
            intros: intros.clone(),
            span: span.clone(),
        },
        Decl::TheoremDecl {
            name,
            params,
            theorem,
            body,
            span,
        } => Decl::TheoremDecl {
            name: qualify(prefix, name),
            params: params.clone(),
            theorem: theorem.clone(),
            body: body.clone(),
            span: span.clone(),
        },
        Decl::AxiomDecl {
            name,
            theorem,
            span,
        } => Decl::AxiomDecl {
            name: qualify(prefix, name),
            theorem: theorem.clone(),
            span: span.clone(),
        },
        Decl::AttachedProofDecl {
            proof_name,
            subject,
            params,
            theorem,
            body,
            span,
        } => Decl::AttachedProofDecl {
            proof_name: proof_name.clone(),
            subject: subject.clone(),
            params: params.clone(),
            theorem: theorem.clone(),
            body: body.clone(),
            span: span.clone(),
        },
        other => other.clone(),
    }
}

fn rtype_kernel_head(ty: &RType) -> Option<&'static str> {
    let mut cursor = ty;
    let mut arity = 0;
    while let RType::RApp(function, _, _) = cursor {
        arity += 1;
        cursor = function;
    }
    matches!(cursor, RType::RCon(name, _) if name == crate::resolve::SUGAR_EQ && arity == 3)
        .then_some(crate::resolve::SUGAR_EQ)
}

fn rewrite_rtype(
    scope: &Scope,
    exports: &HashMap<String, HashMap<String, String>>,
    ty: RType,
) -> Result<RType, ElabError> {
    let kernel_head = rtype_kernel_head(&ty);
    rewrite_rtype_inner(scope, exports, ty, kernel_head)
}

fn rewrite_rtype_inner(
    scope: &Scope,
    exports: &HashMap<String, HashMap<String, String>>,
    mut ty: RType,
    kernel_head: Option<&'static str>,
) -> Result<RType, ElabError> {
    match &mut ty {
        RType::RCon(name, _) if kernel_head == Some(name.as_str()) => {}
        RType::RCon(name, span) => {
            let (name, selected) = resolve_checked_ref(scope, exports, name, span)?;
            let span = std::mem::take(span);
            ty = match selected {
                Some(id) => RType::RCheckedGlobal { name, id, span },
                None => RType::RCon(name, span),
            };
        }
        RType::RCheckedGlobal { .. }
        | RType::RVarTy(..)
        | RType::RPatternAliasTy(..)
        | RType::RUniv(..) => {}
        RType::RPi(_, a, b, _)
        | RType::RSigma(_, a, b, _)
        | RType::RArr(a, b, _)
        | RType::REffectArr(a, _, b, _) => {
            **a = rewrite_rtype(scope, exports, a.take())?;
            **b = rewrite_rtype(scope, exports, b.take())?;
        }
        RType::RRefine(_, a, phi, _) => {
            **a = rewrite_rtype(scope, exports, a.take())?;
            **phi = rewrite_rexpr(scope, exports, phi.take())?;
        }
        RType::RApp(f, a, _) => {
            **f = rewrite_rtype_inner(scope, exports, f.take(), kernel_head)?;
            **a = rewrite_rtype(scope, exports, a.take())?;
        }
        RType::RTrunc(a, _) => **a = rewrite_rtype(scope, exports, a.take())?,
        // Rewrite the base through the EXPRESSION rewriter, as `RRefine` does
        // with its predicate: the projected object can name an imported
        // binding, so skipping it would leave an unrewritten reference that
        // fails to resolve only in a module context.
        RType::RProj(base, _, _) => **base = rewrite_rexpr(scope, exports, base.take())?,
    }
    Ok(ty)
}

fn rexpr_kernel_head(expr: &RExpr) -> Option<&'static str> {
    let mut cursor = expr;
    let mut arity = 0;
    while let RExpr::RApp(function, _, _) = cursor {
        arity += 1;
        cursor = function;
    }
    let RExpr::RCon(name, _) = cursor else {
        return None;
    };
    match (name.as_str(), arity) {
        (crate::resolve::SUGAR_ABSURD, n) if n >= 1 => Some(crate::resolve::SUGAR_ABSURD),
        (crate::resolve::SUGAR_TRUNC_INTRO, n) if n >= 1 => Some(crate::resolve::SUGAR_TRUNC_INTRO),
        (crate::resolve::SUGAR_J, n) if n >= 3 => Some(crate::resolve::SUGAR_J),
        (crate::resolve::SUGAR_EQ, n) if n >= 3 => Some(crate::resolve::SUGAR_EQ),
        (crate::resolve::SUGAR_ELIM_TRUNC, n) if n >= 3 => Some(crate::resolve::SUGAR_ELIM_TRUNC),
        _ => None,
    }
}

pub(crate) fn qualify_standalone_rexpr(
    state: &ModuleState,
    rexpr: RExpr,
) -> Result<RExpr, ElabError> {
    // A standalone expression resolves as a root declaration body does:
    // with the floor families and constructor members installed by expand_scope.
    let mut scope = state.root_scope.clone();
    scope.floor_type_ids.clone_from(&state.prelude_floor_ids);
    scope.constructor_members.extend(state.constructor_members.clone());
    rewrite_rexpr(&scope, &state.exports, rexpr)
}

fn rewrite_rexpr(
    scope: &Scope,
    exports: &HashMap<String, HashMap<String, String>>,
    e: RExpr,
) -> Result<RExpr, ElabError> {
    let kernel_head = rexpr_kernel_head(&e);
    rewrite_rexpr_inner(scope, exports, e, kernel_head)
}

/// Keep per-variant temporaries out of the recursive dispatcher's stack frame.
/// Each closure monomorphizes to its own non-inlined call, so adding a large
/// `RExpr` arm no longer taxes every level of every unrelated descent.
#[inline(never)]
fn rewrite_rexpr_arm(
    rewrite: impl FnOnce() -> Result<RExpr, ElabError>,
) -> Result<RExpr, ElabError> {
    rewrite()
}

fn rewrite_rexpr_inner(
    scope: &Scope,
    exports: &HashMap<String, HashMap<String, String>>,
    e: RExpr,
    kernel_head: Option<&'static str>,
) -> Result<RExpr, ElabError> {
    match e {
        arm @ RExpr::RCon(..) => rewrite_rexpr_inner_rcon(scope, exports, arm, kernel_head),
        leaf @ RExpr::RCheckedGlobal { .. } => rewrite_rexpr_leaf(leaf),
        leaf @ RExpr::RVar(..) => rewrite_rexpr_leaf(leaf),
        leaf @ RExpr::RSlotLocal { .. } => rewrite_rexpr_leaf(leaf),
        leaf @ RExpr::RPatternAlias(..) => rewrite_rexpr_leaf(leaf),
        leaf @ RExpr::RRecursiveResult { .. } => rewrite_rexpr_leaf(leaf),
        leaf @ RExpr::RUniv(..) => rewrite_rexpr_leaf(leaf),
        arm @ RExpr::RApp(..) => rewrite_rexpr_inner_rapp(scope, exports, arm, kernel_head),
        arm @ RExpr::RLam(..) => rewrite_rexpr_inner_rlam(scope, exports, arm, kernel_head),
        arm @ RExpr::RLet(..) => rewrite_rexpr_inner_rlet(scope, exports, arm, kernel_head),
        arm @ RExpr::RAsc(..) => rewrite_rexpr_inner_rasc(scope, exports, arm, kernel_head),
        arm @ RExpr::ROld(..) => rewrite_rexpr_inner_rold(scope, exports, arm, kernel_head),
        leaf @ RExpr::RCell(..) => rewrite_rexpr_leaf(leaf),
        arm @ RExpr::RBecomes(..) => {
            rewrite_rexpr_inner_rbecomes(scope, exports, arm, kernel_head)
        }
        leaf @ RExpr::RNumLit(..) => rewrite_rexpr_leaf(leaf),
        leaf @ RExpr::RStr(..) => rewrite_rexpr_leaf(leaf),
        leaf @ RExpr::RCharLit(..) => rewrite_rexpr_leaf(leaf),
        leaf @ RExpr::RByteStr(..) => rewrite_rexpr_leaf(leaf),
        arm @ RExpr::RBinOp(..) => rewrite_rexpr_inner_rbinop(scope, exports, arm, kernel_head),
        // THE CROSS-MODULE REMAP, and omitting it would have been INVISIBLE
        // rather than a compile error (Architect, `evt_2y0a3j5yjznn2`). This
        // function is a REWRITE over every node: a variant left out does not
        // fail to compile, it silently stops having its operands remapped, and
        // an operator crossing an import would then complete differently from
        // the same operator in its home module -- which no single-module
        // fixture can see.
        //
        // The IDENTITY is deliberately not remapped. A `GlobalId` is already
        // canonical -- `33 §4.3` says an export republishes the existing one
        // and never mints another -- so there is nothing here for a module
        // boundary to rewrite. That is the whole reason this node carries the
        // identity rather than the glyph: the glyph WOULD have needed
        // remapping, and forgetting it is the invisible failure above.
        arm @ RExpr::RStandardOp { .. } => {
            rewrite_rexpr_inner_rstandardop(scope, exports, arm, kernel_head)
        }
        arm @ RExpr::RInfixSpine { .. } => {
            rewrite_rexpr_inner_rinfixspine(scope, exports, arm, kernel_head)
        }
        arm @ RExpr::RMatch { .. } => rewrite_rexpr_inner_rmatch(scope, exports, arm, kernel_head),
        arm @ RExpr::RIf { .. } => rewrite_rexpr_inner_rif(scope, exports, arm, kernel_head),
        arm @ RExpr::RPair(..) => rewrite_rexpr_inner_rpair(scope, exports, arm, kernel_head),
        arm @ RExpr::RRecord { .. } => {
            rewrite_rexpr_inner_rrecord(scope, exports, arm, kernel_head)
        }
        arm @ RExpr::RPosProj(..) => rewrite_rexpr_inner_rposproj(scope, exports, arm, kernel_head),
        arm @ RExpr::RProj(..) => rewrite_rexpr_inner_rproj(scope, exports, arm, kernel_head),
        arm @ RExpr::RPi(..) => rewrite_rexpr_inner_rpi(scope, exports, arm, kernel_head),
        arm @ RExpr::RSigma(..) => rewrite_rexpr_inner_rsigma(scope, exports, arm, kernel_head),
        arm @ RExpr::RArrow(..) => rewrite_rexpr_inner_rarrow(scope, exports, arm, kernel_head),
        arm @ RExpr::RAttachedProofRef { .. } => {
            rewrite_rexpr_inner_rattachedproofref(scope, exports, arm, kernel_head)
        }
        arm @ RExpr::RTrunc(..) => rewrite_rexpr_inner_rtrunc(scope, exports, arm, kernel_head),
    }
}

#[inline(never)]
fn rewrite_rexpr_leaf(expr: RExpr) -> Result<RExpr, ElabError> {
    Ok(expr)
}

#[inline(never)]
fn rewrite_rexpr_inner_rcon(
    scope: &Scope,
    exports: &HashMap<String, HashMap<String, String>>,
    mut e: RExpr,
    kernel_head: Option<&'static str>,
) -> Result<RExpr, ElabError> {
    let RExpr::RCon(name, span) = &mut e else {
        unreachable!("rewrite_rexpr_inner_rcon dispatch")
    };
    if kernel_head == Some(name.as_str()) {
        return Ok(e);
    }
    let (name, selected) = resolve_checked_ref(scope, exports, name, span)?;
    let span = std::mem::take(span);
    Ok(match selected {
        Some(id) => RExpr::RCheckedGlobal { name, id, span },
        None => RExpr::RCon(name, span),
    })
}

#[inline(never)]
fn rewrite_rexpr_inner_rapp(
    scope: &Scope,
    exports: &HashMap<String, HashMap<String, String>>,
    mut e: RExpr,
    kernel_head: Option<&'static str>,
) -> Result<RExpr, ElabError> {
    rewrite_rexpr_arm(move || {
        let RExpr::RApp(f, a, _) = &mut e else {
            unreachable!("rewrite_rexpr_inner_rapp dispatch")
        };
        **f = rewrite_rexpr_inner(scope, exports, f.take(), kernel_head)?;
        **a = rewrite_rexpr(scope, exports, a.take())?;
        Ok(e)
    })
}

#[inline(never)]
fn rewrite_rexpr_inner_rlam(
    scope: &Scope,
    exports: &HashMap<String, HashMap<String, String>>,
    mut e: RExpr,
    kernel_head: Option<&'static str>,
) -> Result<RExpr, ElabError> {
    let _ = &kernel_head;
    rewrite_rexpr_arm(move || {
        let RExpr::RLam(_, b, _) = &mut e else {
            unreachable!("rewrite_rexpr_inner_rlam dispatch")
        };
        **b = rewrite_rexpr(scope, exports, b.take())?;
        Ok(e)
    })
}

/// Rewrite a `let` and every `let` that is directly its body, outermost
/// first, with one heap entry per binding: a long group must not cost native
/// stack here that the checker behind this pass no longer spends.
#[inline(never)]
fn rewrite_rexpr_inner_rlet(
    scope: &Scope,
    exports: &HashMap<String, HashMap<String, String>>,
    e: RExpr,
    _kernel_head: Option<&'static str>,
) -> Result<RExpr, ElabError> {
    rewrite_rexpr_arm(move || {
        // `RExpr` has a drop of its own, so each level is rewritten in place
        // through `take` and kept with a placeholder body until the chain's
        // last body is done.
        let mut levels = Vec::new();
        let mut body = e;
        while let RExpr::RLet(_, ty, rhs, inner, _) = &mut body {
            if let Some(ty) = ty {
                *ty = rewrite_rtype(scope, exports, ty.take())?;
            }
            **rhs = rewrite_rexpr(scope, exports, rhs.take())?;
            let next = inner.take();
            levels.push(body);
            body = next;
        }
        let mut result = rewrite_rexpr(scope, exports, body)?;
        while let Some(mut level) = levels.pop() {
            let RExpr::RLet(_, _, _, inner, _) = &mut level else {
                unreachable!("rewrite_rexpr_inner_rlet keeps only lets")
            };
            **inner = result;
            result = level;
        }
        Ok(result)
    })
}

#[inline(never)]
fn rewrite_rexpr_inner_rasc(
    scope: &Scope,
    exports: &HashMap<String, HashMap<String, String>>,
    mut e: RExpr,
    kernel_head: Option<&'static str>,
) -> Result<RExpr, ElabError> {
    let _ = &kernel_head;
    rewrite_rexpr_arm(move || {
        let RExpr::RAsc(inner, t, _) = &mut e else {
            unreachable!("rewrite_rexpr_inner_rasc dispatch")
        };
        **inner = rewrite_rexpr(scope, exports, inner.take())?;
        **t = rewrite_rtype(scope, exports, t.take())?;
        Ok(e)
    })
}

#[inline(never)]
fn rewrite_rexpr_inner_rold(
    scope: &Scope,
    exports: &HashMap<String, HashMap<String, String>>,
    mut e: RExpr,
    kernel_head: Option<&'static str>,
) -> Result<RExpr, ElabError> {
    let _ = &kernel_head;
    rewrite_rexpr_arm(move || {
        let RExpr::ROld(inner, _) = &mut e else {
            unreachable!("rewrite_rexpr_inner_rold dispatch")
        };
        **inner = rewrite_rexpr(scope, exports, inner.take())?;
        Ok(e)
    })
}

#[inline(never)]
fn rewrite_rexpr_inner_rbecomes(
    scope: &Scope,
    exports: &HashMap<String, HashMap<String, String>>,
    mut e: RExpr,
    kernel_head: Option<&'static str>,
) -> Result<RExpr, ElabError> {
    let _ = &kernel_head;
    rewrite_rexpr_arm(move || {
        let RExpr::RBecomes(_, _, value, _) = &mut e else {
            unreachable!("rewrite_rexpr_inner_rbecomes dispatch")
        };
        **value = rewrite_rexpr(scope, exports, value.take())?;
        Ok(e)
    })
}

#[inline(never)]
fn rewrite_rexpr_inner_rbinop(
    scope: &Scope,
    exports: &HashMap<String, HashMap<String, String>>,
    mut e: RExpr,
    kernel_head: Option<&'static str>,
) -> Result<RExpr, ElabError> {
    let _ = &kernel_head;
    rewrite_rexpr_arm(move || {
        let RExpr::RBinOp(_, l, r, _) = &mut e else {
            unreachable!("rewrite_rexpr_inner_rbinop dispatch")
        };
        **l = rewrite_rexpr(scope, exports, l.take())?;
        **r = rewrite_rexpr(scope, exports, r.take())?;
        Ok(e)
    })
}

#[inline(never)]
fn rewrite_rexpr_inner_rstandardop(
    scope: &Scope,
    exports: &HashMap<String, HashMap<String, String>>,
    mut e: RExpr,
    kernel_head: Option<&'static str>,
) -> Result<RExpr, ElabError> {
    let _ = &kernel_head;
    rewrite_rexpr_arm(move || {
        let RExpr::RStandardOp { lhs, rhs, .. } = &mut e else {
            unreachable!("rewrite_rexpr_inner_rstandardop dispatch")
        };
        **lhs = rewrite_rexpr(scope, exports, lhs.take())?;
        **rhs = rewrite_rexpr(scope, exports, rhs.take())?;
        Ok(e)
    })
}

#[inline(never)]
fn rewrite_rexpr_inner_rinfixspine(
    scope: &Scope,
    exports: &HashMap<String, HashMap<String, String>>,
    mut e: RExpr,
    kernel_head: Option<&'static str>,
) -> Result<RExpr, ElabError> {
    let _ = &kernel_head;
    rewrite_rexpr_arm(move || {
        let RExpr::RInfixSpine {
            operands,
            operators,
            span: _,
        } = &mut e else {
            unreachable!("rewrite_rexpr_inner_rinfixspine dispatch")
        };
        for operand in operands.iter_mut() {
            *operand = rewrite_rexpr(scope, exports, operand.take())?;
        }
        for operator in operators.iter_mut() {
            if let RInfixOperator::User(name, span) = operator {
                let (name, selected) = resolve_checked_ref(scope, exports, name, span)?;
                let span = std::mem::take(span);
                *operator = match selected {
                    Some(id) => RInfixOperator::CheckedUser(name, id, span),
                    None => RInfixOperator::User(name, span),
                };
            }
        }
        Ok(e)
    })
}

#[inline(never)]
fn rewrite_rexpr_inner_rmatch(
    scope: &Scope,
    exports: &HashMap<String, HashMap<String, String>>,
    mut e: RExpr,
    kernel_head: Option<&'static str>,
) -> Result<RExpr, ElabError> {
    let _ = &kernel_head;
    rewrite_rexpr_arm(move || {
        let RExpr::RMatch { scrut, arms, .. } = &mut e else {
            unreachable!("rewrite_rexpr_inner_rmatch dispatch")
        };
        **scrut = rewrite_rexpr(scope, exports, scrut.take())?;
        // Keep recursive match descent free of per-arm iterator frames. The
        // iterator/Result collection adds a chain of adapter frames
        // for every nested source match; a finite checked program must not
        // become unresolvable merely because the prelude gained declarations.
        for arm in arms.iter_mut() {
            arm.pat = rewrite_rpattern(scope, exports, arm.pat.take())?;
            if let Some(guard) = &mut arm.guard {
                *guard = rewrite_rexpr(scope, exports, guard.take())?;
            }
            arm.body = rewrite_rexpr(scope, exports, arm.body.take())?;
        }
        Ok(e)
    })
}

#[inline(never)]
fn rewrite_rexpr_inner_rif(
    scope: &Scope,
    exports: &HashMap<String, HashMap<String, String>>,
    mut e: RExpr,
    kernel_head: Option<&'static str>,
) -> Result<RExpr, ElabError> {
    let _ = &kernel_head;
    rewrite_rexpr_arm(move || {
        let RExpr::RIf {
            condition,
            then_branch,
            else_branch,
            span: _,
        } = &mut e else {
            unreachable!("rewrite_rexpr_inner_rif dispatch")
        };
        **condition = rewrite_rexpr(scope, exports, condition.take())?;
        **then_branch = rewrite_rexpr(scope, exports, then_branch.take())?;
        **else_branch = rewrite_rexpr(scope, exports, else_branch.take())?;
        Ok(e)
    })
}

#[inline(never)]
fn rewrite_rexpr_inner_rpair(
    scope: &Scope,
    exports: &HashMap<String, HashMap<String, String>>,
    mut e: RExpr,
    kernel_head: Option<&'static str>,
) -> Result<RExpr, ElabError> {
    let _ = &kernel_head;
    rewrite_rexpr_arm(move || {
        let RExpr::RPair(components, _) = &mut e else {
            unreachable!("rewrite_rexpr_inner_rpair dispatch")
        };
        for component in components.iter_mut() {
            *component = rewrite_rexpr(scope, exports, component.take())?;
        }
        Ok(e)
    })
}

#[inline(never)]
fn rewrite_rexpr_inner_rrecord(
    scope: &Scope,
    exports: &HashMap<String, HashMap<String, String>>,
    mut e: RExpr,
    kernel_head: Option<&'static str>,
) -> Result<RExpr, ElabError> {
    let _ = &kernel_head;
    rewrite_rexpr_arm(move || {
        let RExpr::RRecord { base, fields, .. } = &mut e else {
            unreachable!("rewrite_rexpr_inner_rrecord dispatch")
        };
        if let Some(base) = base {
            **base = rewrite_rexpr(scope, exports, base.take())?;
        }
        for (_, value, _) in fields.iter_mut() {
            *value = rewrite_rexpr(scope, exports, value.take())?;
        }
        Ok(e)
    })
}

#[inline(never)]
fn rewrite_rexpr_inner_rposproj(
    scope: &Scope,
    exports: &HashMap<String, HashMap<String, String>>,
    mut e: RExpr,
    kernel_head: Option<&'static str>,
) -> Result<RExpr, ElabError> {
    let _ = &kernel_head;
    rewrite_rexpr_arm(move || {
        let RExpr::RPosProj(inner, _, _) = &mut e else {
            unreachable!("rewrite_rexpr_inner_rposproj dispatch")
        };
        **inner = rewrite_rexpr(scope, exports, inner.take())?;
        Ok(e)
    })
}

#[inline(never)]
fn rewrite_rexpr_inner_rproj(
    scope: &Scope,
    exports: &HashMap<String, HashMap<String, String>>,
    mut e: RExpr,
    kernel_head: Option<&'static str>,
) -> Result<RExpr, ElabError> {
    let _ = &kernel_head;
    rewrite_rexpr_arm(move || {
        let RExpr::RProj(inner, _, _) = &mut e else {
            unreachable!("rewrite_rexpr_inner_rproj dispatch")
        };
        **inner = rewrite_rexpr(scope, exports, inner.take())?;
        Ok(e)
    })
}

#[inline(never)]
fn rewrite_rexpr_inner_rpi(
    scope: &Scope,
    exports: &HashMap<String, HashMap<String, String>>,
    mut e: RExpr,
    kernel_head: Option<&'static str>,
) -> Result<RExpr, ElabError> {
    let _ = &kernel_head;
    rewrite_rexpr_arm(move || {
        let RExpr::RPi(_, a, b, _) = &mut e else {
            unreachable!("rewrite_rexpr_inner_rpi dispatch")
        };
        **a = rewrite_rtype(scope, exports, a.take())?;
        **b = rewrite_rexpr(scope, exports, b.take())?;
        Ok(e)
    })
}

#[inline(never)]
fn rewrite_rexpr_inner_rsigma(
    scope: &Scope,
    exports: &HashMap<String, HashMap<String, String>>,
    mut e: RExpr,
    kernel_head: Option<&'static str>,
) -> Result<RExpr, ElabError> {
    let _ = &kernel_head;
    rewrite_rexpr_arm(move || {
        let RExpr::RSigma(_, a, b, _) = &mut e else {
            unreachable!("rewrite_rexpr_inner_rsigma dispatch")
        };
        **a = rewrite_rtype(scope, exports, a.take())?;
        **b = rewrite_rexpr(scope, exports, b.take())?;
        Ok(e)
    })
}

#[inline(never)]
fn rewrite_rexpr_inner_rarrow(
    scope: &Scope,
    exports: &HashMap<String, HashMap<String, String>>,
    mut e: RExpr,
    kernel_head: Option<&'static str>,
) -> Result<RExpr, ElabError> {
    let _ = &kernel_head;
    rewrite_rexpr_arm(move || {
        let RExpr::RArrow(a, b, _) = &mut e else {
            unreachable!("rewrite_rexpr_inner_rarrow dispatch")
        };
        **a = rewrite_rexpr(scope, exports, a.take())?;
        **b = rewrite_rexpr(scope, exports, b.take())?;
        Ok(e)
    })
}

#[inline(never)]
fn rewrite_rexpr_inner_rattachedproofref(
    scope: &Scope,
    exports: &HashMap<String, HashMap<String, String>>,
    e: RExpr,
    kernel_head: Option<&'static str>,
) -> Result<RExpr, ElabError> {
    let RExpr::RAttachedProofRef {
        subject,
        proof_name,
        span,
    } = &e
    else {
        unreachable!("rewrite_rexpr_inner_rattachedproofref dispatch")
    };
    let _ = &kernel_head;
    rewrite_rexpr_arm(|| {
        let (name, selected) = resolve_attached_ref(scope, exports, subject, proof_name, span)?;
        let span = span.clone();
        Ok(match selected {
            Some(id) => RExpr::RCheckedGlobal { name, id, span },
            None => RExpr::RCon(name, span),
        })
    })
}

#[inline(never)]
fn rewrite_rexpr_inner_rtrunc(
    scope: &Scope,
    exports: &HashMap<String, HashMap<String, String>>,
    mut e: RExpr,
    kernel_head: Option<&'static str>,
) -> Result<RExpr, ElabError> {
    let _ = &kernel_head;
    rewrite_rexpr_arm(move || {
        let RExpr::RTrunc(inner, _) = &mut e else {
            unreachable!("rewrite_rexpr_inner_rtrunc dispatch")
        };
        **inner = rewrite_rexpr(scope, exports, inner.take())?;
        Ok(e)
    })
}

fn rewrite_rpattern(
    scope: &Scope,
    exports: &HashMap<String, HashMap<String, String>>,
    mut p: RPattern,
) -> Result<RPattern, ElabError> {
    match &mut p.kind {
        RPatKind::Wild | RPatKind::Var(..) | RPatKind::CheckedCtor(..) | RPatKind::Literal(..) => {}
        RPatKind::Ctor(name, subs) => {
            let (name, selected) = resolve_checked_ref(scope, exports, name, &p.span)?;
            let mut subs = std::mem::take(subs);
            for sub in &mut subs {
                *sub = rewrite_rpattern(scope, exports, sub.take())?;
            }
            p.kind = match selected {
                Some(id) => RPatKind::CheckedCtor(name, id, subs),
                None => RPatKind::Ctor(name, subs),
            };
        }
        RPatKind::Tuple(children) | RPatKind::Or(children) => {
            for child in children {
                *child = rewrite_rpattern(scope, exports, child.take())?;
            }
        }
        RPatKind::Record(fields) => {
            for field in fields {
                field.pattern = rewrite_rpattern(scope, exports, field.pattern.take())?;
            }
        }
        RPatKind::As(inner, _, _) => **inner = rewrite_rpattern(scope, exports, inner.take())?,
    }
    Ok(p)
}

fn rewrite_rdecl(
    scope: &Scope,
    exports: &HashMap<String, HashMap<String, String>>,
    rdecl: RDecl,
    source_decl: &Decl,
) -> Result<RDecl, ElabError> {
    // Instance and derive declarations carry their class reference in the
    // declaration-name slot rather than an RCon. Route that direct class
    // family through the same scope/floor decision as every other bare name.
    let direct_class_name = if matches!(
        &rdecl.kind,
        RDeclKind::InstanceDecl { .. } | RDeclKind::DeriveDecl { .. }
    ) {
        Some(resolve_checked_ref(
            scope,
            exports,
            &rdecl.name,
            class_reference_span(source_decl, &rdecl.span),
        )?)
    } else {
        None
    };
    // A `where` dictionary is a declaration-local binder. It shadows the
    // module scope, including an imported spelling, but is not a new global.
    let local_scope = if let RDeclKind::View { constraints, .. } = &rdecl.kind {
        if constraints.is_empty() { None } else {
            let mut local = scope.clone();
            for constraint in constraints {
                local.bindings.insert(constraint.binder.clone(), constraint.binder.clone());
                local.locals.insert(constraint.binder.clone());
                local.binding_ids.remove(&constraint.binder);
            }
            if constraints.len() == 1 {
                local.bindings.insert("d".to_string(), "d".to_string());
                local.locals.insert("d".to_string());
                local.binding_ids.remove("d");
            }
            Some(local)
        }
    } else { None };
    let expr_scope = local_scope.as_ref().unwrap_or(scope);
    let ty = rdecl
        .ty
        .map(|t| rewrite_rtype(expr_scope, exports, t))
        .transpose()?;
    let body = rewrite_rexpr(expr_scope, exports, rdecl.body)?;
    let requires = rdecl
        .requires
        .into_iter()
        .map(|e| rewrite_rexpr(expr_scope, exports, e))
        .collect::<Result<Vec<_>, ElabError>>()?;
    let ensures = rdecl
        .ensures
        .into_iter()
        .map(|e| rewrite_rexpr(expr_scope, exports, e))
        .collect::<Result<Vec<_>, ElabError>>()?;
    let kind = match rdecl.kind {
        RDeclKind::View {
            keyword,
            is_space_op,
            param_count,
            constraints,
            visits,
        } => RDeclKind::View {
            keyword,
            is_space_op,
            param_count,
            constraints: constraints
                .into_iter()
                .map(|constraint| {
                    let (class_name, class_id) = resolve_checked_ref(
                        scope, exports, &constraint.class_name, &rdecl.span,
                    )?;
                    Ok(crate::resolve::RInstanceConstraint {
                        class_name,
                        class_id,
                        head_type: rewrite_rtype(scope, exports, constraint.head_type)?,
                        binder: constraint.binder,
                    })
                })
                .collect::<Result<Vec<_>, ElabError>>()?,
            visits,
        },
        RDeclKind::Let => RDeclKind::Let,
        RDeclKind::Prove => RDeclKind::Prove,
        RDeclKind::Prop { intros } => RDeclKind::Prop {
            intros: intros
                .into_iter()
                .map(|intro| {
                    Ok(RPropIntro {
                        name: intro.name,
                        ty: rewrite_rtype(scope, exports, intro.ty)?,
                        span: intro.span,
                    })
                })
                .collect::<Result<Vec<_>, ElabError>>()?,
        },
        RDeclKind::Theorem => RDeclKind::Theorem,
        RDeclKind::AttachedProof {
            subject,
            proof_name,
        } => RDeclKind::AttachedProof {
            subject: resolve_ref(scope, exports, &subject, &rdecl.span)?,
            proof_name,
        },
        RDeclKind::Law { param, fields } => RDeclKind::Law {
            param,
            fields: fields
                .into_iter()
                .map(|(n, e)| Ok((n, rewrite_rexpr(scope, exports, e)?)))
                .collect::<Result<Vec<_>, ElabError>>()?,
        },
        RDeclKind::DataDecl { type_params, ctors } => RDeclKind::DataDecl {
            type_params,
            ctors: ctors
                .into_iter()
                .map(|c| {
                    Ok(RCtorDecl {
                        name: c.name,
                        args: c
                            .args
                            .into_iter()
                            .map(|t| rewrite_rtype(scope, exports, t))
                            .collect::<Result<Vec<_>, ElabError>>()?,
                        field_labels: c.field_labels,
                        span: c.span,
                    })
                })
                .collect::<Result<Vec<_>, ElabError>>()?,
        },
        RDeclKind::ExplicitDataDecl {
            params,
            indices,
            level,
            ctors,
        } => {
            let rewrite_entry = |entry: RTelescopeEntry| -> Result<RTelescopeEntry, ElabError> {
                Ok(RTelescopeEntry {
                    name: entry.name,
                    ty: rewrite_rtype(scope, exports, entry.ty)?,
                    span: entry.span,
                })
            };
            RDeclKind::ExplicitDataDecl {
                params: params
                    .into_iter()
                    .map(rewrite_entry)
                    .collect::<Result<Vec<_>, ElabError>>()?,
                indices: indices
                    .into_iter()
                    .map(rewrite_entry)
                    .collect::<Result<Vec<_>, ElabError>>()?,
                level,
                ctors: ctors
                    .into_iter()
                    .map(|c| {
                        Ok(RExplicitCtorDecl {
                            name: c.name,
                            args: c
                                .args
                                .into_iter()
                                .map(rewrite_entry)
                                .collect::<Result<Vec<_>, ElabError>>()?,
                            result: c
                                .result
                                .map(|t| rewrite_rtype(scope, exports, t))
                                .transpose()?,
                            span: c.span,
                        })
                    })
                    .collect::<Result<Vec<_>, ElabError>>()?,
            }
        }
        RDeclKind::TypeAlias { ty } => RDeclKind::TypeAlias {
            ty: rewrite_rtype(scope, exports, ty)?,
        },
        RDeclKind::Foreign {
            symbol,
            library,
            is_pure,
            visits,
        } => RDeclKind::Foreign {
            symbol,
            library,
            is_pure,
            visits,
        },
        RDeclKind::Temporal { formula, source } => RDeclKind::Temporal { formula, source },
        RDeclKind::RecordDecl { fields } => RDeclKind::RecordDecl {
            fields: fields
                .into_iter()
                .map(|field| {
                    Ok(crate::resolve::RRecordField {
                        name: field.name,
                        ty: rewrite_rtype(scope, exports, field.ty)?,
                    })
                })
                .collect::<Result<Vec<_>, ElabError>>()?,
        },
        RDeclKind::ClassDecl {
            param,
            param_kind,
            fields,
        } => RDeclKind::ClassDecl {
            param,
            param_kind: param_kind
                .map(|t| rewrite_rtype(scope, exports, t))
                .transpose()?,
            fields: fields
                .into_iter()
                .map(|f| {
                    Ok(crate::resolve::RClassField {
                        purity: f.purity,
                        name: f.name,
                        ty: rewrite_rtype(scope, exports, f.ty)?,
                    })
                })
                .collect::<Result<Vec<_>, ElabError>>()?,
        },
        RDeclKind::InstanceDecl {
            head_params,
            head_type,
            constraints,
            fields,
            ..
        } => RDeclKind::InstanceDecl {
            class_id: direct_class_name.as_ref().and_then(|(_, id)| *id),
            head_params,
            head_type: rewrite_rtype(scope, exports, head_type)?,
            constraints: constraints
                .into_iter()
                .map(|constraint| {
                    let (class_name, class_id) = resolve_checked_ref(
                        scope, exports, &constraint.class_name, &rdecl.span,
                    )?;
                    Ok(crate::resolve::RInstanceConstraint {
                        class_name,
                        class_id,
                        head_type: rewrite_rtype(scope, exports, constraint.head_type)?,
                        binder: constraint.binder,
                    })
                })
                .collect::<Result<Vec<_>, ElabError>>()?,
            fields: fields
                .into_iter()
                .map(|(n, e)| Ok((n, rewrite_rexpr(scope, exports, e)?)))
                .collect::<Result<Vec<_>, ElabError>>()?,
        },
        RDeclKind::DeriveDecl { data_name, .. } => {
            let (data_name, data_id) = resolve_checked_ref(scope, exports, &data_name, &rdecl.span)?;
            RDeclKind::DeriveDecl {
                class_id: direct_class_name.as_ref().and_then(|(_, id)| *id),
                data_name,
                data_id,
            }
        },
    };
    let name = match &kind {
        RDeclKind::AttachedProof {
            subject,
            proof_name,
        } => format!("{subject}::{proof_name}"),
        RDeclKind::InstanceDecl { .. } | RDeclKind::DeriveDecl { .. } => {
            direct_class_name.expect("direct class declaration name is resolved above").0
        }
        _ => rdecl.name,
    };
    Ok(RDecl {
        name,
        ty,
        body,
        requires,
        ensures,
        span: rdecl.span,
        contains_infix_spine: rdecl.contains_infix_spine,
        kind,
    })
}

/// Does this (unwrapped) decl kind participate in module-local-name
/// shadowing / qualification? A class is qualified like a data type,
/// though its registry update remains in the ordered barrier path.
fn is_qualifiable(decl: &Decl) -> bool {
    matches!(
        decl,
        Decl::ViewDecl { .. }
            | Decl::SpaceDecl { .. }
            | Decl::LetDecl { .. }
            | Decl::PropDecl { .. }
            | Decl::TheoremDecl { .. }
            | Decl::AxiomDecl { .. }
            | Decl::AttachedProofDecl { .. }
            | Decl::DataDecl { .. }
            | Decl::ExplicitDataDecl { .. }
            | Decl::TypeAlias { .. }
            | Decl::RecordDecl { .. }
            | Decl::ClassDecl { .. }
            | Decl::LawDecl { .. }
            | Decl::ForeignDecl { .. }
            | Decl::TemporalDecl { .. }
            | Decl::ProveDecl { .. }
    )
}

fn is_recursive_candidate(decl: &Decl) -> bool {
    matches!(
        decl,
        Decl::ViewDecl { .. }
            | Decl::LetDecl { .. }
            | Decl::TheoremDecl { .. }
            | Decl::AxiomDecl { .. }
            | Decl::AttachedProofDecl { .. }
    )
}
/// A segment contains declarations that do not change resolution state or
/// side-table ownership. Fixities are collected for the whole scope already;
/// exports are applied after all segment nodes are checked.
fn is_segment_member(decl: &Decl) -> bool {
    is_recursive_candidate(decl)
        || matches!(
            decl,
            Decl::DataDecl { .. }
                | Decl::ExplicitDataDecl { .. }
                | Decl::TypeAlias { .. }
                | Decl::PropDecl { .. }
                | Decl::ExportDecl { .. }
                | Decl::FixityDecl { .. }
        )
}

fn is_type_node(kind: &RDeclKind) -> bool {
    matches!(
        kind,
        RDeclKind::DataDecl { .. }
            | RDeclKind::ExplicitDataDecl { .. }
            | RDeclKind::TypeAlias { .. }
            | RDeclKind::Prop { .. }
    )
}

/// `33 §8.4` edge: A's body or type mentions B. The declaration-kind match
/// is exhaustive, so extending a graph node cannot silently omit its types.
fn rdecl_mentions_name(rdecl: &crate::resolve::RDecl, name: &str) -> bool {
    use crate::elab::{rexpr_dependency_mentions_name, rtype_dependency_mentions_name};
    rexpr_dependency_mentions_name(&rdecl.body, name)
        || rdecl
            .ty
            .as_ref()
            .is_some_and(|ty| rtype_dependency_mentions_name(ty, name))
        || rdecl
            .requires
            .iter()
            .chain(&rdecl.ensures)
            .any(|expr| rexpr_dependency_mentions_name(expr, name))
        || match &rdecl.kind {
            RDeclKind::View { constraints, .. } => constraints
                .iter()
                .any(|constraint| rtype_dependency_mentions_name(&constraint.head_type, name)),
            RDeclKind::DataDecl { ctors, .. } => ctors
                .iter()
                .any(|ctor| ctor.args.iter().any(|ty| rtype_dependency_mentions_name(ty, name))),
            RDeclKind::ExplicitDataDecl {
                params,
                indices,
                ctors,
                ..
            } => {
                params
                    .iter()
                    .chain(indices)
                    .any(|entry| rtype_dependency_mentions_name(&entry.ty, name))
                    || ctors.iter().any(|ctor| {
                        ctor.args
                            .iter()
                            .any(|entry| rtype_dependency_mentions_name(&entry.ty, name))
                            || ctor
                                .result
                                .as_ref()
                                .is_some_and(|ty| rtype_dependency_mentions_name(ty, name))
                    })
            }
            RDeclKind::TypeAlias { ty } => rtype_dependency_mentions_name(ty, name),
            RDeclKind::Prop { intros } => intros
                .iter()
                .any(|intro| rtype_dependency_mentions_name(&intro.ty, name)),
            RDeclKind::Let | RDeclKind::Theorem | RDeclKind::AttachedProof { .. } => false,
            RDeclKind::Prove
            | RDeclKind::Law { .. }
            | RDeclKind::Foreign { .. }
            | RDeclKind::Temporal { .. }
            | RDeclKind::RecordDecl { .. }
            | RDeclKind::ClassDecl { .. }
            | RDeclKind::InstanceDecl { .. }
            | RDeclKind::DeriveDecl { .. } => {
                unreachable!("barrier kind reached the segment graph: {:?}", rdecl.kind)
            }
        }
}

/// Keep data/prop registration on the existing checked declaration path even
/// when dependency ordering moves the declaration ahead of its source index.
fn register_checked_type_node(
    elab: &mut ElabEnv,
    scope: &mut Scope,
    inner: &Decl,
    prefix: &str,
    result: &crate::elab::ElabResult,
) -> Result<(), ElabError> {
    let bare = inner.name();
    record_checked_local(scope, bare, &result.name, result.def_id);
    let constructor_names: Option<Vec<&str>> = match inner {
        Decl::DataDecl { ctors, .. } => Some(ctors.iter().map(|ctor| ctor.name.as_str()).collect()),
        Decl::ExplicitDataDecl { ctors, .. } => Some(
            ctors
                .iter()
                .map(|ctor| match ctor {
                    ExplicitDataCtor::Simple(ctor) => ctor.name.as_str(),
                    ExplicitDataCtor::Signature { name, .. } => name.as_str(),
                })
                .collect(),
        ),
        _ => None,
    };
    if let Some(names) = constructor_names {
        let mut members = HashMap::new();
        for name in names {
            let canonical = qualify(prefix, name);
            let id = *elab.globals.get(&canonical).ok_or_else(|| {
                ElabError::Internal(format!("checked constructor `{canonical}` has no binding"))
            })?;
            if elab
                .env
                .constructor(id)
                .is_none_or(|(parent, _)| parent.id != result.def_id)
            {
                return Err(ElabError::Internal(format!(
                    "checked constructor `{canonical}` has a foreign parent"
                )));
            }
            members.insert(name.to_string(), id);
            record_checked_local(scope, name, &canonical, id);
        }
        if elab
            .env
            .inductive(result.def_id)
            .is_none_or(|family| family.constructors.len() != members.len())
        {
            return Err(ElabError::Internal(format!(
                "checked family `{bare}` has incomplete constructor names"
            )));
        }
        scope
            .constructor_members
            .insert(result.def_id, members.clone());
        elab.module_state
            .constructor_members
            .insert(result.def_id, members);
    }
    if let Decl::PropDecl { intros, .. } = inner {
        let mut checked_intros = Vec::with_capacity(intros.len());
        let mut members = HashMap::new();
        for intro in intros {
            let canonical_intro = format!("{}.{}", result.name, intro.name);
            let id = *elab.globals.get(&canonical_intro).ok_or_else(|| {
                ElabError::Internal(format!("prop intro '{canonical_intro}' did not elaborate"))
            })?;
            members.insert(intro.name.clone(), id);
            checked_intros.push(intro.name.clone());
        }
        scope.prop_intro_members.insert(result.def_id, members);
        elab.module_state
            .prop_intros
            .insert(result.name.clone(), checked_intros);
    }
    Ok(())
}


fn register_obligation_holes(elab: &mut ElabEnv, result: &crate::elab::ElabResult) {
    for obligation in &result.obligations {
        elab.obligation_holes.record(obligation.hole_id);
    }
    if let Some(binding) = &result.foreign_binding {
        for check in &binding.runtime_checks {
            elab.obligation_holes.record(check.hole_id);
        }
    }
}

// A spelling can refer to more than one checked declaration. Absence is a
// new name; an existing None is a permanent charge-all collision witness.
pub(crate) fn join_charged_name_mask(
    prior: Option<&Option<Vec<bool>>>,
    next: Option<Vec<bool>>,
) -> Option<Vec<bool>> {
    match (prior, next) {
        (None, next) => next,
        (Some(Some(old)), Some(next)) if old.len() == next.len() => {
            Some(old.iter().zip(next).map(|(a, b)| *a || b).collect())
        }
        _ => None,
    }
}

fn register_effect_row(
    elab: &mut ElabEnv,
    rdecl: &RDecl,
    result: &crate::elab::ElabResult,
) {
    let carried = crate::elab::declared_type_carried_row(
        rdecl,
        &crate::elab::CheckedEffectRows::new(
            &elab.effect_rows, &elab.effect_rows_by_id,
            &elab.type_carried_rows, &elab.type_carried_rows_by_id,
            &elab.type_charged_args, &elab.type_charged_args_by_id,
        ),
    );
    // Only a checked inductive former supplies a trustworthy argument
    // telescope. Any mismatch charges all positions rather than guessing.
    let mask = crate::elab::family_charged_positions(rdecl).filter(|mask| {
        let Some(ken_kernel::Decl::Inductive(family)) = elab.env.lookup(result.def_id) else {
            return false;
        };
        let mut pi_count = 0;
        let mut former = &family.former_type;
        while let ken_kernel::Term::Pi(_, body) = former {
            pi_count += 1;
            former = body;
        }
        pi_count == mask.len()
    });
    if let Some(mask) = &mask {
        elab.type_charged_args_by_id.insert(result.def_id, mask.clone());
    }
    elab.module_state.note_charged(&result.name, &mask);
    let joined = join_charged_name_mask(elab.type_charged_args.get(&result.name), mask);
    elab.type_charged_args.insert(result.name.clone(), joined);
    if carried != crate::effects::RowType::empty() {
        elab.module_state.note_carried_row(&result.name);
        elab.type_carried_rows.insert(result.name.clone(), carried.clone());
        elab.type_carried_rows_by_id.insert(result.def_id, carried);
    }
    if let Some(row) = &result.effect_row_type {
        elab.module_state.note_effect_row(&result.name);
        elab.effect_rows.insert(result.name.clone(), row.clone());
        elab.effect_rows_by_id.insert(result.def_id, row.clone());
    }
    if let Some(fb) = &result.foreign_binding {
        elab.foreign_env.register(result.name.clone(), fb.clone());
        if !fb.effect_row.is_empty() {
            let row = crate::effects::RowType::Concrete(fb.effect_row.clone());
            elab.module_state.note_effect_row(&result.name);
            elab.effect_rows.insert(result.name.clone(), row.clone());
            elab.effect_rows_by_id.insert(result.def_id, row);
        }
    }
}

/// Footprinted members of a mutual group can name each other, and each was
/// registered before the later ones. Each takes the group's join, which
/// over-approximates its footprint.
fn join_mutual_carried_rows(elab: &mut ElabEnv, members: &[(String, ken_kernel::GlobalId)]) {
    let group = members
        .iter()
        .filter_map(|(_, id)| elab.type_carried_rows_by_id.get(id).cloned())
        .fold(
            crate::effects::RowType::empty(),
            crate::effects::RowType::join,
        );
    if group == crate::effects::RowType::empty() {
        return;
    }
    for (name, id) in members {
        elab.module_state.note_carried_row(name);
        elab.type_carried_rows.insert(name.clone(), group.clone());
        elab.type_carried_rows_by_id.insert(*id, group.clone());
    }
}

fn elaborate_checked(
    elab: &mut ElabEnv,
    rdecl: &crate::resolve::RDecl,
    declared_fixity: Option<&PendingFixity>,
) -> Result<crate::elab::ElabResult, ElabError> {
    elaborate_checked_as(elab, rdecl, rdecl.name.clone(), None, declared_fixity)
}

fn describe_instance_head(ty: &RType) -> String {
    match ty {
        RType::RCon(name, _)
        | RType::RCheckedGlobal { name, .. }
        | RType::RVarTy(_, name, _)
        | RType::RPatternAliasTy(_, name, _) => name.clone(),
        RType::RApp(function, argument, _) => format!(
            "({} {})",
            describe_instance_head(function),
            describe_instance_head(argument)
        ),
        RType::RArr(a, b, _) | RType::REffectArr(a, _, b, _) => format!(
            "({} -> {})",
            describe_instance_head(a),
            describe_instance_head(b)
        ),
        RType::RPi(binder, a, b, _) => format!(
            "({binder} : {}) -> {}",
            describe_instance_head(a),
            describe_instance_head(b)
        ),
        RType::RSigma(binder, a, b, _) => format!(
            "({binder} : {}) × {}",
            describe_instance_head(a),
            describe_instance_head(b)
        ),
        RType::RUniv(None, _) => "Type".to_string(),
        RType::RUniv(Some(level), _) => format!("Type {level}"),
        RType::RTrunc(inner, _) => format!("‖{}‖", describe_instance_head(inner)),
        RType::RRefine(_, carrier, _, _) => describe_instance_head(carrier),
        RType::RProj(_, field, _) => format!("projection .{field}"),
    }
}

fn describe_checked_declaration(rdecl: &RDecl) -> String {
    match &rdecl.kind {
        RDeclKind::InstanceDecl { head_type, .. } => {
            format!(
                "instance {} {}",
                rdecl.name,
                describe_instance_head(head_type)
            )
        }
        RDeclKind::DeriveDecl { data_name, .. } => {
            format!("derive {} for {data_name}", rdecl.name)
        }
        RDeclKind::View { keyword, .. } => {
            let kind = match keyword {
                crate::ast::DefKeyword::Const => "const",
                crate::ast::DefKeyword::Fn => "fn",
                crate::ast::DefKeyword::Proc => "proc",
            };
            format!("{kind} {}", rdecl.name)
        }
        RDeclKind::ClassDecl { .. } => format!("class {}", rdecl.name),
        RDeclKind::DataDecl { .. } | RDeclKind::ExplicitDataDecl { .. } => {
            format!("data {}", rdecl.name)
        }
        RDeclKind::TypeAlias { .. } => format!("def {}", rdecl.name),
        _ => format!("declaration {}", rdecl.name),
    }
}

fn declared_identities(
    rdecl: &RDecl,
    owner: &str,
    minted: Option<MintedSpelling>,
) -> Vec<DeclaredIdentity> {
    let source = || DeclaredIdentity {
        key: rdecl.name.clone(),
        provenance: IdentityProvenance::Source,
        description: describe_checked_declaration(rdecl),
    };
    match &rdecl.kind {
        RDeclKind::View { .. }
        | RDeclKind::Let
        | RDeclKind::Prove
        | RDeclKind::Theorem
        | RDeclKind::AttachedProof { .. }
        | RDeclKind::TypeAlias { .. }
        | RDeclKind::Foreign { .. }
        | RDeclKind::Temporal { .. }
        | RDeclKind::RecordDecl { .. }
        | RDeclKind::ClassDecl { .. } => vec![source()],
        RDeclKind::Prop { intros } => std::iter::once(source())
            .chain(intros.iter().map(|intro| DeclaredIdentity {
                key: format!("{}.{}", rdecl.name, intro.name),
                provenance: IdentityProvenance::Source,
                description: format!("introduction {} of prop {}", intro.name, rdecl.name),
            }))
            .collect(),
        RDeclKind::DataDecl { ctors, .. } => std::iter::once(source())
            .chain(ctors.iter().map(|ctor| DeclaredIdentity {
                key: ctor.name.clone(),
                provenance: IdentityProvenance::Source,
                description: format!("constructor {} of data {}", ctor.name, rdecl.name),
            }))
            .collect(),
        RDeclKind::ExplicitDataDecl { ctors, .. } => std::iter::once(source())
            .chain(ctors.iter().map(|ctor| DeclaredIdentity {
                key: ctor.name.clone(),
                provenance: IdentityProvenance::Source,
                description: format!("constructor {} of data {}", ctor.name, rdecl.name),
            }))
            .collect(),
        RDeclKind::Law { fields, .. } => std::iter::once(source())
            .chain(fields.iter().map(|(field, _)| DeclaredIdentity {
                key: format!("{}_{}", rdecl.name, field),
                provenance: IdentityProvenance::Minted(MintedSpelling::LawField {
                    law: rdecl.name.clone(),
                    field: field.clone(),
                }),
                description: format!("law field {}.{}", rdecl.name, field),
            }))
            .collect(),
        RDeclKind::InstanceDecl { .. } | RDeclKind::DeriveDecl { .. } => {
            vec![DeclaredIdentity {
                key: owner.to_string(),
                provenance: minted.map_or(IdentityProvenance::Source, IdentityProvenance::Minted),
                description: describe_checked_declaration(rdecl),
            }]
        }
    }
}

fn displacement_lawful(prior: &IdentityProvenance, new: &IdentityProvenance) -> bool {
    match (prior, new) {
        (IdentityProvenance::Source, IdentityProvenance::Source) => true,
        (IdentityProvenance::Minted(a), IdentityProvenance::Minted(b)) => a == b,
        (IdentityProvenance::Source, IdentityProvenance::Minted(_))
        | (IdentityProvenance::Minted(_), IdentityProvenance::Source) => false,
    }
}

fn same_instance_key(
    elab: &ElabEnv,
    provenance: &IdentityProvenance,
    previous: &PreviousIdentity,
    current: ken_kernel::GlobalId,
) -> bool {
    matches!(provenance, IdentityProvenance::Minted(MintedSpelling::Dictionary { .. }))
        && previous.instance_key.as_ref().is_some_and(|key| {
            elab.class_env
                .instances_by_id
                .get(key)
                .is_some_and(|info| info.instance_id == current)
        })
}

fn check_declared_identities(
    elab: &mut ElabEnv,
    first_new: ken_kernel::GlobalId,
    span: &Span,
    previous: &[PreviousIdentity],
) -> Result<(), ElabError> {
    let mut undeclared = elab
        .globals
        .iter()
        .filter(|(key, id)| {
            id.0 >= first_new.0 && !previous.iter().any(|entry| &entry.declared.key == *key)
        })
        .map(|(key, _)| key.clone())
        .collect::<Vec<_>>();
    if !undeclared.is_empty() {
        undeclared.sort();
        return Err(ElabError::Internal(format!(
            "declaration bound undeclared identity keys {undeclared:?}"
        )));
    }
    for entry in previous {
        let identity = &entry.declared;
        match (entry.id, elab.globals.get(&identity.key).copied()) {
            (_, None) => {
                return Err(ElabError::Internal(format!(
                    "declared identity `{}` was not bound", identity.key
                )));
            }
            (None, Some(_)) => {}
            (Some(prior), Some(current)) if prior == current => {}
            (Some(prior), Some(current)) => {
                let prior_provenance = match elab.module_state.minted_spellings.get(&prior) {
                    Some(spelling) => IdentityProvenance::Minted(spelling.clone()),
                    None => IdentityProvenance::Source,
                };
                if !displacement_lawful(&prior_provenance, &identity.provenance)
                    && !same_instance_key(elab, &identity.provenance, entry, current)
                {
                    let mut declarations = [
                        elab.module_state.declaration_descriptions.get(&prior).cloned()
                            .unwrap_or_else(|| format!("declaration {}", identity.key)),
                        identity.description.clone(),
                    ];
                    declarations.sort();
                    return Err(ElabError::DeclarationIdentityCollision {
                        identity: identity.key.clone(),
                        first: declarations[0].clone(),
                        second: declarations[1].clone(),
                        span: span.clone(),
                    });
                }
            }
        }
    }
    for entry in previous {
        let identity = &entry.declared;
        let id = elab.globals[&identity.key];
        elab.module_state
            .declaration_descriptions
            .insert(id, identity.description.clone());
        elab.module_state
            .source_names_by_id
            .insert(id, identity.key.clone());
        if let IdentityProvenance::Minted(spelling) = &identity.provenance {
            elab.module_state.minted_spellings.insert(id, spelling.clone());
        }
    }
    Ok(())
}

/// One declaration window checks the complete set of keys its operation bound.
/// Failed elaboration restores any earlier checked provider displaced at a
/// declared key, including failures that occur before identity checking.
fn with_declaration_identities<T>(
    elab: &mut ElabEnv,
    owner: String,
    span: Span,
    declared: Vec<DeclaredIdentity>,
    operation: impl FnOnce(&mut ElabEnv) -> Result<T, ElabError>,
) -> Result<T, ElabError> {
    let first_new = elab.env.next_global_id();
    let previous = declared
        .into_iter()
        .map(|identity| {
            let id = elab.globals.get(&identity.key).copied();
            let instance_key = id.and_then(|id| {
                elab.class_env.instances_by_id.iter().find_map(|(key, info)| {
                    (info.instance_id == id).then(|| key.clone())
                })
            });
            PreviousIdentity { declared: identity, id, instance_key }
        })
        .collect::<Vec<_>>();
    let result = elab.with_owner(owner, |elab| {
        elab.with_env_mark_rollback(|elab| {
            let value = operation(elab)?;
            check_declared_identities(elab, first_new, &span, &previous)?;
            Ok(value)
        })
    });
    if result.is_err() {
        // Rollback removes freshly checked IDs, but cannot recreate an old
        // overwritten key or scrub a fresh ID never committed to the kernel.
        for entry in &previous {
            let current = elab.globals.get(&entry.declared.key).copied();
            if current.is_none_or(|id| id.0 >= first_new.0) {
                match entry.id {
                    Some(prior) => { elab.globals.insert(entry.declared.key.clone(), prior); }
                    None => { elab.globals.remove(&entry.declared.key); }
                }
            }
        }
    }
    result
}

fn elaborate_checked_as(
    elab: &mut ElabEnv,
    rdecl: &RDecl,
    owner: String,
    minted: Option<MintedSpelling>,
    declared_fixity: Option<&PendingFixity>,
) -> Result<crate::elab::ElabResult, ElabError> {
    let declared = declared_identities(rdecl, &owner, minted);
    with_declaration_identities(elab, owner, rdecl.span.clone(), declared, |elab| {
        if declared_fixity.is_none() && !rdecl.contains_infix_spine {
            elaborate_checked_spine_free(elab, rdecl)
        } else {
            elaborate_checked_with_fixity(elab, rdecl, declared_fixity)
        }
    })
}

fn check_purity(
    elab: &ElabEnv,
    effect_rows: &HashMap<String, crate::effects::RowType>,
    rdecl: &RDecl,
    class_reads: &ClassReads,
) -> Result<(), ElabError> {
    crate::elab::check_surface_purity(
        rdecl,
        effect_rows,
        &elab.effect_rows_by_id,
        &elab.type_carried_rows,
        &elab.type_carried_rows_by_id,
        &elab.type_charged_args,
        &elab.type_charged_args_by_id,
        &elab.env,
        &elab.refinement_facts,
        &elab.globals,
        &elab.class_env,
        class_reads,
    )
}

/// The same check with what the elaboration of `rdecl` noted. Without a note it would say
/// the same again.
fn check_noted_purity(
    elab: &ElabEnv,
    effect_rows: &HashMap<String, crate::effects::RowType>,
    rdecl: &RDecl,
    class_reads: &ClassReads,
) -> Result<(), ElabError> {
    if class_reads.is_empty() {
        return Ok(());
    }
    check_purity(elab, effect_rows, rdecl, class_reads)
}

#[inline(never)]
fn elaborate_checked_spine_free(
    elab: &mut ElabEnv,
    rdecl: &crate::resolve::RDecl,
) -> Result<crate::elab::ElabResult, ElabError> {
    let class_reads = ClassReads::default();
    check_purity(elab, &elab.effect_rows, rdecl, &class_reads)?;
    let standard_operators_here = elab.standard_operators.clone();
    let result = crate::elab::elaborate_rdecl_v1_with_effect_rows(
        &mut elab.env,
        &mut elab.globals,
        &mut elab.preconditions,
        &mut elab.num_values,
        &elab.numeric_env,
        &mut elab.class_env,
        &mut elab.resolution_provenance,
        &standard_operators_here,
        &crate::elab::CheckedEffectRows::new(&elab.effect_rows, &elab.effect_rows_by_id, &elab.type_carried_rows, &elab.type_carried_rows_by_id, &elab.type_charged_args, &elab.type_charged_args_by_id)
            .noting(&class_reads),
        &mut elab.fixities,
        &mut elab.fixity_spans,
        &mut elab.ctor_decl_spans,
        &mut elab.refinement_facts,
        None,
        rdecl,
    )?;
    check_noted_purity(elab, &elab.effect_rows, rdecl, &class_reads)?;
    register_obligation_holes(elab, &result);
    register_effect_row(elab, rdecl, &result);
    Ok(result)
}

#[inline(never)]
fn elaborate_checked_with_fixity(
    elab: &mut ElabEnv,
    rdecl: &crate::resolve::RDecl,
    declared_fixity: Option<&PendingFixity>,
) -> Result<crate::elab::ElabResult, ElabError> {
    let class_reads = ClassReads::default();
    check_purity(elab, &elab.effect_rows, rdecl, &class_reads)?;
    let standard_operators_here = elab.standard_operators.clone();
    let result = crate::elab::elaborate_rdecl_v1_with_effect_rows(
        &mut elab.env,
        &mut elab.globals,
        &mut elab.preconditions,
        &mut elab.num_values,
        &elab.numeric_env,
        &mut elab.class_env,
        &mut elab.resolution_provenance,
        &standard_operators_here,
        &crate::elab::CheckedEffectRows::new(&elab.effect_rows, &elab.effect_rows_by_id, &elab.type_carried_rows, &elab.type_carried_rows_by_id, &elab.type_charged_args, &elab.type_charged_args_by_id)
            .noting(&class_reads),
        &mut elab.fixities,
        &mut elab.fixity_spans,
        &mut elab.ctor_decl_spans,
        &mut elab.refinement_facts,
        declared_fixity.map(|pending| (pending.fixity, pending.declaration_span.clone())),
        rdecl,
    )?;
    check_noted_purity(elab, &elab.effect_rows, rdecl, &class_reads)?;
    if let Some(pending) = declared_fixity {
        install_declared_fixity(elab, &result.name, result.def_id, pending)?;
    }
    register_obligation_holes(elab, &result);
    register_effect_row(elab, rdecl, &result);
    Ok(result)
}

fn resolve_scoped_decl(
    decl: &Decl,
    scope: &Scope,
    exports: &HashMap<String, HashMap<String, String>>,
    unit_definitions: &mut HashSet<String>,
    binder_names: &HashSet<String>,
) -> Result<RDecl, ElabError> {
    let rdecl = resolve_raw_scoped_decl(decl, scope, exports, unit_definitions, binder_names)?;
    rewrite_rdecl(scope, exports, rdecl, decl)
}

fn resolve_raw_scoped_decl(
    decl: &Decl,
    scope: &Scope,
    exports: &HashMap<String, HashMap<String, String>>,
    unit_definitions: &mut HashSet<String>,
    binder_names: &HashSet<String>,
) -> Result<RDecl, ElabError> {
    let attached_name = if let Decl::AttachedProofDecl {
        subject,
        proof_name,
        span,
        ..
    } = decl
    {
        Some(format!(
            "{}::{proof_name}",
            resolve_ref(scope, exports, subject, span)?
        ))
    } else {
        None
    };
    resolve::resolve_decl_in_unit(
        decl,
        unit_definitions,
        attached_name.as_deref(),
        Some(std::rc::Rc::new(binder_names.clone())),
    )
}

fn reject_prelude_binding(
    bare: &str,
    qualified: &str,
    span: &Span,
    prelude_binding_names: &HashSet<String>,
) -> Result<(), ElabError> {
    if prelude_binding_names.contains(bare) {
        return Err(ElabError::AmbiguousReference {
            name: bare.to_string(),
            sources: vec![format!("<prelude>.{bare}"), qualified.to_string()],
            span: span.clone(),
        });
    }
    Ok(())
}

/// Namespace effects of a parsed declaration, independent of whether its
/// spelling is module-qualifiable. This match is intentionally exhaustive and
/// has no wildcard: adding a declaration form forces an explicit collision-
/// population decision.
enum DeclNamespaceEffect<'a> {
    TopLevelName {
        name: &'a str,
        span: &'a Span,
    },
    ConstructorNames {
        parent: &'a str,
        parent_span: &'a Span,
        constructors: ConstructorNameSource<'a>,
    },
    LawDerivedNames {
        law: &'a str,
        fields: &'a [(String, crate::ast::Expr)],
        span: &'a Span,
    },
    QualifiedIdentity {
        subject: &'a str,
        proof_name: &'a str,
        span: &'a Span,
    },
    ReferenceWithSynthesizedDictionary {
        class_name: &'a str,
        head_name: &'a str,
        span: &'a Span,
    },
    ReferenceOnly,
    NoBinding,
}

enum ConstructorNameSource<'a> {
    Simple(&'a [CtorDecl]),
    Explicit(&'a [ExplicitDataCtor]),
}

fn named_type_head(ty: &Type) -> Option<&str> {
    match ty {
        Type::TCon(name, _) | Type::TVar(name, _) => Some(name),
        Type::TApp(function, _, _) | Type::TRefine(_, function, _, _) => named_type_head(function),
        Type::TUniv(_, _)
        | Type::TArr(_, _, _)
        | Type::TEffectArr(_, _, _, _)
        | Type::TPi(_, _, _, _)
        | Type::TSigma(_, _, _, _)
        | Type::TTrunc(_, _)
        // A projection names no type head -- see `head_type_name`.
        | Type::TProj(_, _, _) => None,
    }
}

/// Use the resolver's instance-head binder rule, not a second spelling rule:
/// only a `TVar` that the instance resolver binds may bypass module lookup.
fn instance_head_is_type_binder(decl: &Decl) -> bool {
    let Decl::InstanceDecl { head_type, .. } = decl else {
        return false;
    };
    let mut head = head_type;
    loop {
        match head {
            Type::TApp(function, _, _) | Type::TRefine(_, function, _, _) => {
                head = function;
            }
            Type::TVar(name, _) => return crate::resolve::is_instance_head_param(name),
            _ => return false,
        }
    }
}

fn canonical_leaf(name: &str) -> &str {
    name.rsplit('.').next().unwrap_or(name)
}

/// Provenance of a name constructed by elaboration rather than spelled by a
/// source declaration. Only equal constructors with equal fields may rebind.
#[derive(Clone, Debug, PartialEq, Eq)]
enum MintedSpelling {
    Dictionary { class: String, head: String },
    LawField { law: String, field: String },
    SpaceOperation { space: String, operation: String },
}

/// Minted: a consumer resolves the key by flat spelling. Source: every
/// consumer reaches it through an owner's interface (spec 33 §3.1).
#[derive(Clone, Debug, PartialEq, Eq)]
enum IdentityProvenance {
    Source,
    Minted(MintedSpelling),
}

/// One identity key a source declaration promises to bind in its window.
struct DeclaredIdentity {
    key: String,
    provenance: IdentityProvenance,
    description: String,
}

/// The instance key must be captured before elaboration replaces its registry
/// entry; afterwards a property-class duplicate may point only to the new ID.
struct PreviousIdentity {
    declared: DeclaredIdentity,
    id: Option<ken_kernel::GlobalId>,
    instance_key: Option<(ken_kernel::GlobalId, crate::classes::InstanceHeadKey)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct SynthesizedDictionaryName {
    surface: String,
    canonical: String,
    class_canonical: String,
    head_canonical: String,
}

/// Only an instance carries a dedicated class-reference span. Derive keeps
/// its existing declaration-span diagnostic until it has its own source span.
fn class_reference_span<'a>(decl: &'a Decl, fallback: &'a Span) -> &'a Span {
    match decl.unwrap_pub() {
        Decl::InstanceDecl {
            class_name_span, ..
        } => class_name_span,
        _ => fallback,
    }
}

fn synthesized_dictionary_name(
    scope: &Scope,
    exports: &HashMap<String, HashMap<String, String>>,
    class_name: &str,
    head_name: &str,
    head_is_binder: bool,
    class_span: &Span,
    span: &Span,
) -> Result<SynthesizedDictionaryName, ElabError> {
    let resolved_class = resolve_class_ref(scope, exports, class_name, class_span)?;
    // A generic instance head's type variable is bound by the declaration,
    // not by the module scope. Resolving it as a global spelling would discard
    // the planned identity during prebind and again at ordered admission.
    let resolved_head = if head_is_binder {
        head_name.to_string()
    } else {
        resolve_ref(scope, exports, head_name, span)?
    };
    Ok(SynthesizedDictionaryName {
        // The unit-local alias follows its selected source spelling; the
        // global key below follows the canonical checked class identity.
        // Two aliased imports of same-spelled classes can therefore coexist.
        surface: format!(
            "{}_instance_{}",
            canonical_leaf(class_name),
            canonical_leaf(&resolved_head)
        ),
        canonical: format!("{resolved_class}_instance_{resolved_head}"),
        class_canonical: resolved_class,
        head_canonical: resolved_head,
    })
}

fn synthesized_dictionary_class_is_imported(
    scope: &Scope,
    source_class: &str,
    resolved_class: &str,
) -> bool {
    source_class.contains('.')
        || (!scope.locals.contains(source_class)
            && scope
                .bindings
                .get(source_class)
                .is_some_and(|canonical| canonical == resolved_class))
}

fn synthesized_dictionary_class_is_exported(
    decls: &[Decl],
    scope: &Scope,
    exports: &HashMap<String, HashMap<String, String>>,
    resolved_class: &str,
) -> bool {
    decls.iter().any(|decl| match decl {
        Decl::Pub(inner) if matches!(inner.as_ref(), Decl::ClassDecl { .. }) => {
            resolve_class_ref(scope, exports, inner.name(), inner.span())
                .is_ok_and(|canonical| canonical == resolved_class)
        }
        Decl::ExportDecl {
            form: ExportForm::InScope { items },
            span,
        } => items.iter().any(|item| {
            resolve_ref(scope, exports, &item.name, span)
                .is_ok_and(|canonical| canonical == resolved_class)
        }),
        _ => false,
    })
}

fn decl_namespace_effect(decl: &Decl) -> DeclNamespaceEffect<'_> {
    match decl {
        Decl::Pub(inner) => decl_namespace_effect(inner),
        Decl::ViewDecl { name, span, .. }
        | Decl::SpaceDecl { name, span, .. }
        | Decl::LetDecl { name, span, .. }
        | Decl::ProveDecl { name, span, .. }
        | Decl::PropDecl { name, span, .. }
        | Decl::TheoremDecl { name, span, .. }
        | Decl::AxiomDecl { name, span, .. }
        | Decl::TypeAlias { name, span, .. }
        | Decl::ForeignDecl { name, span, .. }
        | Decl::TemporalDecl { name, span, .. }
        | Decl::RecordDecl { name, span, .. }
        | Decl::ClassDecl { name, span, .. } => DeclNamespaceEffect::TopLevelName { name, span },
        Decl::LawDecl {
            name, fields, span, ..
        } => DeclNamespaceEffect::LawDerivedNames {
            law: name,
            fields,
            span,
        },
        Decl::DataDecl {
            name, ctors, span, ..
        } => DeclNamespaceEffect::ConstructorNames {
            parent: name,
            parent_span: span,
            constructors: ConstructorNameSource::Simple(ctors),
        },
        Decl::ExplicitDataDecl {
            name, ctors, span, ..
        } => DeclNamespaceEffect::ConstructorNames {
            parent: name,
            parent_span: span,
            constructors: ConstructorNameSource::Explicit(ctors),
        },
        Decl::AttachedProofDecl {
            proof_name,
            subject,
            span,
            ..
        } => DeclNamespaceEffect::QualifiedIdentity {
            subject,
            proof_name,
            span,
        },
        Decl::InstanceDecl {
            class_name,
            head_type,
            span,
            ..
        } => match named_type_head(head_type) {
            Some(head_name) => DeclNamespaceEffect::ReferenceWithSynthesizedDictionary {
                class_name,
                head_name,
                span,
            },
            None => DeclNamespaceEffect::ReferenceOnly,
        },
        Decl::DeriveDecl {
            class_name,
            data_name,
            span,
        } => DeclNamespaceEffect::ReferenceWithSynthesizedDictionary {
            class_name,
            head_name: data_name,
            span,
        },
        Decl::ImportDecl { .. } | Decl::ExportDecl { .. } => DeclNamespaceEffect::ReferenceOnly,
        Decl::BoundaryDecl { .. } | Decl::FixityDecl { .. } | Decl::ModuleDecl { .. } => {
            DeclNamespaceEffect::NoBinding
        }
    }
}

fn reject_decl_prelude_bindings(
    decl: &Decl,
    prefix: &str,
    prelude_binding_names: &HashSet<String>,
) -> Result<(), ElabError> {
    let reject = |bare: &str, span: &Span| {
        reject_prelude_binding(bare, &qualify(prefix, bare), span, prelude_binding_names)
    };
    match decl_namespace_effect(decl) {
        DeclNamespaceEffect::TopLevelName { name, span } => reject(name, span),
        DeclNamespaceEffect::LawDerivedNames { law, fields, span } => {
            reject(law, span)?;
            for (field, _) in fields {
                reject(&format!("{law}_{field}"), span)?;
            }
            Ok(())
        }
        DeclNamespaceEffect::ConstructorNames {
            parent,
            parent_span,
            constructors,
        } => {
            reject(parent, parent_span)?;
            match constructors {
                ConstructorNameSource::Simple(constructors) => {
                    for constructor in constructors {
                        reject(&constructor.name, &constructor.span)?;
                    }
                }
                ConstructorNameSource::Explicit(constructors) => {
                    for constructor in constructors {
                        let (name, span) = match constructor {
                            ExplicitDataCtor::Simple(constructor) => {
                                (&constructor.name, &constructor.span)
                            }
                            ExplicitDataCtor::Signature { name, span, .. } => (name, span),
                        };
                        reject(name, span)?;
                    }
                }
            }
            Ok(())
        }
        DeclNamespaceEffect::QualifiedIdentity {
            subject,
            proof_name,
            span,
        } => {
            let identity = format!("{subject}::{proof_name}");
            reject_prelude_binding(
                &identity,
                &qualify(prefix, &identity),
                span,
                prelude_binding_names,
            )
        }
        DeclNamespaceEffect::ReferenceWithSynthesizedDictionary {
            class_name,
            head_name,
            span,
        } => {
            let surface = format!(
                "{}_instance_{}",
                canonical_leaf(class_name),
                canonical_leaf(head_name)
            );
            reject_prelude_binding(
                &surface,
                &qualify(prefix, &surface),
                span,
                prelude_binding_names,
            )
        }
        DeclNamespaceEffect::ReferenceOnly | DeclNamespaceEffect::NoBinding => Ok(()),
    }
}

fn prebind_scope_declarations(
    scope: &mut Scope,
    decls: &[Decl],
    prefix: &str,
    file_root: Option<&str>,
    unit_inline_modules: &HashSet<String>,
    ordered_inline_modules: &HashSet<String>,
    exports: &HashMap<String, HashMap<String, String>>,
    globals: &HashMap<String, ken_kernel::GlobalId>,
    prelude_binding_names: &HashSet<String>,
    inline_children: &HashMap<String, HashSet<String>>,
    file_inline_paths: &HashMap<String, HashSet<String>>,
    file_export_tables: &FileExportTables,
    file_export_ids: &HashMap<String, ProviderExportIds>,
    export_provenance: &HashMap<String, ExportProvenance>,
    exports_here: &mut HashMap<String, String>,
) -> Result<(), ElabError> {
    // Collision population follows declaration namespace effects, not the
    // separate qualification taxonomy. Reject the whole scope before binding
    // or elaborating any declaration so refusal cannot allocate or replace a
    // canonical global.
    for decl in decls {
        reject_decl_prelude_bindings(decl, prefix, prelude_binding_names)?;
    }

    // Collect locals before imports so collisions are source-order independent.
    // This persistent module scope is separate from `expand_scope`'s recursive
    // application-spine frames, so local constructor/class binding is identical
    // in legacy and strict resolution without spending the legacy stack budget.
    for decl in decls {
        let inner = decl.unwrap_pub();
        if !is_qualifiable(inner) {
            continue;
        }
        if let Decl::AttachedProofDecl { subject, proof_name, .. } = inner {
            scope.local_attached_proofs.insert(format!("{subject}::{proof_name}"));
            continue;
        }
        let bare = inner.name().to_string();
        scope.current_local_names.insert(bare.clone());
        scope.checked_local_ids.remove(&bare);
        let qualified = qualify(prefix, &bare);
        scope.bind_local(&bare, &qualified, inner.span())?;
        if matches!(inner, Decl::ClassDecl { .. }) {
            scope.pending_local_classes.insert(qualified.clone());
        }
        match inner {
            Decl::DataDecl { ctors, .. } => {
                for ctor in ctors {
                    scope.current_local_names.insert(ctor.name.clone());
                    scope.checked_local_ids.remove(&ctor.name);
                    let qualified = qualify(prefix, &ctor.name);
                    scope.bind_local(&ctor.name, &qualified, &ctor.span)?;
                }
            }
            Decl::LawDecl {
                name, fields, span, ..
            } => {
                for (field, _) in fields {
                    let bare = format!("{name}_{field}");
                    scope.current_local_names.insert(bare.clone());
                    scope.checked_local_ids.remove(&bare);
                    let qualified = format!("{}_{field}", qualify(prefix, name));
                    scope.bind_local(&bare, &qualified, span)?;
                }
            }
            Decl::ExplicitDataDecl { ctors, .. } => {
                for ctor in ctors {
                    let (name, span) = match ctor {
                        ExplicitDataCtor::Simple(ctor) => (&ctor.name, &ctor.span),
                        ExplicitDataCtor::Signature { name, span, .. } => (name, span),
                    };
                    scope.current_local_names.insert(name.clone());
                    scope.checked_local_ids.remove(name);
                    let qualified = qualify(prefix, name);
                    scope.bind_local(name, &qualified, span)?;
                }
            }
            _ => {}
        }
    }

    prebind_synthesized_dictionaries(
        scope,
        decls,
        prefix,
        file_root,
        unit_inline_modules,
        ordered_inline_modules,
        exports,
        globals,
        prelude_binding_names,
        inline_children,
        file_inline_paths,
        file_export_tables,
        file_export_ids,
        export_provenance,
        exports_here,
    )
}

fn prebind_synthesized_dictionaries(
    scope: &mut Scope,
    decls: &[Decl],
    prefix: &str,
    file_root: Option<&str>,
    unit_inline_modules: &HashSet<String>,
    ordered_inline_modules: &HashSet<String>,
    exports: &HashMap<String, HashMap<String, String>>,
    globals: &HashMap<String, ken_kernel::GlobalId>,
    prelude_binding_names: &HashSet<String>,
    inline_children: &HashMap<String, HashSet<String>>,
    file_inline_paths: &HashMap<String, HashSet<String>>,
    file_export_tables: &FileExportTables,
    file_export_ids: &HashMap<String, ProviderExportIds>,
    export_provenance: &HashMap<String, ExportProvenance>,
    exports_here: &mut HashMap<String, String>,
) -> Result<(), ElabError> {
    // Instance and derive declarations reference a class, but also produce one
    // ordinary global dictionary. A scope with no producer needs no import
    // replay, whether before or after its same-file children expand.
    let has_synthesized_dictionary = decls.iter().any(|decl| {
        matches!(
            decl_namespace_effect(decl.unwrap_pub()),
            DeclNamespaceEffect::ReferenceWithSynthesizedDictionary { .. }
        )
    });
    if !has_synthesized_dictionary {
        return Ok(());
    }

    // Replay only the textual import effects in a throwaway scope so that the
    // dictionary alias is planned from the same resolved class/head names that
    // synthesis will use, without changing the real ordered import pass below.
    let mut synthesis_scope = scope.clone();
    for decl in decls {
        let inner = decl.unwrap_pub();
        match inner {
            Decl::ImportDecl { module, kind, span } => {
                if let Err(error) = apply_import(
                    &mut synthesis_scope,
                    exports,
                    inline_children,
                    file_inline_paths,
                    file_export_tables,
                    file_export_ids,
                    export_provenance,
                    globals,
                    prelude_binding_names,
                    prefix,
                    file_root,
                    unit_inline_modules,
                    ordered_inline_modules,
                    module,
                    kind,
                    span,
                ) {
                    match error {
                        // A same-file module is expanded only by the real
                        // ordered pass. Leave unavailable-import diagnostics to
                        // that authoritative pass rather than fabricating a
                        // synthesis identity from unresolved names.
                        ElabError::UnboundName { .. } => {}
                        other => return Err(other),
                    }
                }
            }
            _ => {
                let DeclNamespaceEffect::ReferenceWithSynthesizedDictionary {
                    class_name,
                    head_name,
                    span,
                } = decl_namespace_effect(inner)
                else {
                    continue;
                };
                let name = match synthesized_dictionary_name(
                    &synthesis_scope,
                    exports,
                    class_name,
                    head_name,
                    instance_head_is_type_binder(inner),
                    class_reference_span(inner, span),
                    span,
                ) {
                    Ok(name) => name,
                    // The real ordered pass owns unresolved-name diagnostics;
                    // it may first make a same-file module export available.
                    Err(ElabError::UnboundName { .. }) => continue,
                    Err(other) => return Err(other),
                };
                reject_prelude_binding(
                    &name.surface,
                    &name.canonical,
                    span,
                    prelude_binding_names,
                )?;
                // A synthesized dictionary is a local producer too. Its
                // future ID cannot be inferred from a stale global with this
                // canonical spelling during either replay or ordered imports.
                if scope.current_local_names.insert(name.surface.clone()) {
                    scope.checked_local_ids.remove(&name.surface);
                }
                if synthesis_scope.current_local_names.insert(name.surface.clone()) {
                    synthesis_scope.checked_local_ids.remove(&name.surface);
                }
                scope.bind_local(&name.surface, &name.canonical, span)?;
                synthesis_scope.bind_local(&name.surface, &name.canonical, span)?;
                let class_is_imported = synthesized_dictionary_class_is_imported(
                    &synthesis_scope,
                    class_name,
                    &name.class_canonical,
                );
                let class_is_exported = synthesized_dictionary_class_is_exported(
                    decls,
                    &synthesis_scope,
                    exports,
                    &name.class_canonical,
                );
                if class_is_imported || class_is_exported {
                    // Visibility is a property of the complete parsed owner
                    // interface, so it can be planned beside local prebinding
                    // without extending `expand_scope`'s legacy stack frame.
                    publish_identity(exports_here, &name.surface, &name.canonical, span)?;
                }
            }
        }
    }
    Ok(())
}

#[derive(Clone)]
struct PendingFixity {
    /// Pre-admission coordinate produced by ordinary module resolution. It is
    /// never consulted for associativity; once the declaration has an id, the
    /// program `GlobalId -> Fixity` table is the sole carrier.
    canonical_name: String,
    source_operator: String,
    fixity: Fixity,
    declaration_span: Span,
}

fn pending_fixity_for<'a>(
    pending: &'a [PendingFixity],
    canonical_name: &str,
) -> Option<&'a PendingFixity> {
    pending
        .iter()
        .find(|candidate| candidate.canonical_name == canonical_name)
}

fn conflicting_fixity(
    operator: &str,
    first: Fixity,
    first_span: &Span,
    second: Fixity,
    second_span: &Span,
) -> ElabError {
    ElabError::ConflictingFixity {
        operator: operator.to_string(),
        first,
        second,
        first_span: first_span.clone(),
        second_span: second_span.clone(),
    }
}

fn install_declared_fixity(
    elab: &mut ElabEnv,
    operator: &str,
    id: ken_kernel::GlobalId,
    pending: &PendingFixity,
) -> Result<(), ElabError> {
    match elab.fixities.get(&id).copied() {
        None => {
            elab.fixities.insert(id, pending.fixity);
            elab.fixity_spans
                .insert(id, pending.declaration_span.clone());
            Ok(())
        }
        Some(existing) if existing == pending.fixity => Ok(()),
        Some(existing) => Err(conflicting_fixity(
            operator,
            existing,
            elab.fixity_spans
                .get(&id)
                .unwrap_or(&pending.declaration_span),
            pending.fixity,
            &pending.declaration_span,
        )),
    }
}

/// Collect this complete module's declarations before any body is associated.
/// Canonical names are only pre-identity staging coordinates: every fixity
/// consultation uses the `GlobalId` table after the target is admitted.
fn collect_scope_fixities(
    elab: &mut ElabEnv,
    decls: &[Decl],
    scope: &Scope,
) -> Result<Vec<PendingFixity>, ElabError> {
    let mut pending: Vec<PendingFixity> = Vec::new();
    for decl in decls {
        let Decl::FixityDecl {
            fixity,
            operator,
            operator_span,
            span,
        } = decl.unwrap_pub()
        else {
            continue;
        };
        if !scope.locals.contains(operator) {
            return Err(ElabError::FixityTargetNotLocal {
                operator: operator.clone(),
                span: operator_span.clone(),
            });
        }
        let canonical = scope
            .bindings
            .get(operator)
            .expect("a local binding has one canonical spelling")
            .clone();
        let candidate = PendingFixity {
            canonical_name: canonical.clone(),
            source_operator: operator.clone(),
            fixity: *fixity,
            declaration_span: span.clone(),
        };
        if let Some(first) = pending_fixity_for(&pending, &canonical) {
            if first.fixity != candidate.fixity {
                return Err(conflicting_fixity(
                    operator,
                    first.fixity,
                    &first.declaration_span,
                    candidate.fixity,
                    &candidate.declaration_span,
                ));
            }
            continue;
        }
        pending.push(candidate);
    }

    // A local operator declared by THIS unit has not received its ID yet.
    // Another already-loaded unit can have the same canonical spelling:
    // installing this unit's fixity onto that ambient ID would both mutate
    // the unrelated provider and turn a legal collision into a conflict.
    let new_operators: HashSet<&str> = decls
        .iter()
        .filter_map(|decl| match decl.unwrap_pub() {
            Decl::ViewDecl { name, .. } => Some(name.as_str()),
            _ => None,
        })
        .collect();
    // Validate already-admitted local targets (a fixity-only later source
    // call) before mutating the program table. New targets wait for admission.
    for candidate in &pending {
        if new_operators.contains(candidate.source_operator.as_str()) {
            continue;
        }
        let Some(id) = elab.globals.get(&candidate.canonical_name).copied() else {
            continue;
        };
        if let Some(existing) = elab.fixities.get(&id).copied() {
            if existing != candidate.fixity {
                return Err(conflicting_fixity(
                    &candidate.source_operator,
                    existing,
                    elab.fixity_spans
                        .get(&id)
                        .unwrap_or(&candidate.declaration_span),
                    candidate.fixity,
                    &candidate.declaration_span,
                ));
            }
        }
    }
    for candidate in &pending {
        if new_operators.contains(candidate.source_operator.as_str()) {
            continue;
        }
        if let Some(id) = elab.globals.get(&candidate.canonical_name).copied() {
            install_declared_fixity(elab, &candidate.source_operator, id, candidate)?;
        }
    }
    Ok(pending)
}

#[inline(never)]
fn elaborate_resolved_space(
    elab: &mut ElabEnv,
    resolved: &crate::resolve::RSpaceDecl,
) -> Result<Vec<crate::elab::ElabResult>, ElabError> {
    // Cloned rather than borrowed, following the same shape as the two
    // `standard_operators_here` sites above: `elab` is `&mut` here and the
    // reassociation pass needs an immutable view of the certified map.
    let standard_operators_here = elab.standard_operators.clone();
    let associated = crate::elab::reassociate_space_decl(
        resolved,
        &elab.globals,
        &elab.fixities,
        Some(&standard_operators_here),
    )?;
    crate::elab::elaborate_space_decl(elab, associated.as_deref().unwrap_or(resolved))
}

#[inline(never)]
fn elaborate_mutual_group_with_fixities(
    elab: &mut ElabEnv,
    members: &[crate::resolve::RDecl],
    declared_fixities: &[PendingFixity],
    class_reads: &ClassReads,
) -> Result<Vec<crate::elab::ElabResult>, ElabError> {
    let member_fixities = members
        .iter()
        .map(|member| {
            pending_fixity_for(declared_fixities, &member.name)
                .map(|pending| (pending.fixity, pending.declaration_span.clone()))
        })
        .collect::<Vec<_>>();
    // Snapshot: the call borrows `elab.env`/`elab.globals` mutably, so the
    // certified map cannot be handed over as a live field borrow.
    let standard_operators_for_group = elab.standard_operators.clone();
    let mut record_member = |env: &ken_kernel::GlobalEnv, before, name: &str| {
        crate::record_decl_owners(
            env,
            before,
            name,
            &mut elab.decl_owner,
            &mut elab.owner_ordinals,
        );
    };
    crate::elab::elaborate_mutual_group(
        &mut elab.env,
        &mut elab.globals,
        &mut elab.preconditions,
        &mut elab.num_values,
        &elab.numeric_env,
        &elab.class_env,
        &mut elab.resolution_provenance,
        &standard_operators_for_group,
        &crate::elab::CheckedEffectRows::new(&elab.effect_rows, &elab.effect_rows_by_id, &elab.type_carried_rows, &elab.type_carried_rows_by_id, &elab.type_charged_args, &elab.type_charged_args_by_id)
            .noting(class_reads),
        &mut elab.fixities,
        &mut elab.fixity_spans,
        &mut elab.refinement_facts,
        &member_fixities,
        members,
        &mut record_member,
    )
}

/// Expand and elaborate a compilation unit's raw decls (one `elaborate_*`
/// call's `Vec<Decl>`) at nesting `prefix` ("" at the file root), threading
/// `scope` (built fresh for a `module { … }` block; the persisted root
/// scope at the top level) and returning every produced `GlobalId` in
/// order, plus this scope's own `pub` export table.
///
/// A `module { … }` block nests to any depth. Each scope being expanded is a
/// [`ScopeFrame`] on one stack, so expanding a block does not keep a native
/// frame per enclosing block: the walk enters a child by pushing its frame
/// and resumes the parent once the child's frame is finished.
#[allow(clippy::too_many_arguments)]
fn expand_scope(
    elab: &mut ElabEnv,
    decls: &[Decl],
    prefix: &str,
    unit_owner: &ModuleUnitOwner,
    unit_inline_modules: &HashSet<String>,
    ordered_inline_modules: &mut HashSet<String>,
    scope: &mut Scope,
    unit_definitions: &mut HashSet<String>,
    allow_boundary: bool,
) -> Result<(Vec<crate::elab::ElabResult>, HashMap<String, String>), ElabError> {
    let root = open_scope_frame(
        elab,
        decls,
        prefix.to_string(),
        FrameScope::Caller(scope),
        allow_boundary,
        unit_inline_modules,
        ordered_inline_modules,
    )?;
    let mut frames = vec![root];
    loop {
        let frame = frames.last_mut().expect("a scope is being expanded");
        match expand_scope_frame(
            elab,
            frame,
            unit_owner,
            unit_inline_modules,
            ordered_inline_modules,
            unit_definitions,
        )? {
            ScopeStep::Enter {
                decls: inner,
                prefix: child_prefix,
                scope: child_scope,
            } => {
                let child = open_scope_frame(
                    elab,
                    inner,
                    child_prefix,
                    FrameScope::Child(child_scope),
                    false,
                    unit_inline_modules,
                    ordered_inline_modules,
                )?;
                frames.push(child);
            }
            ScopeStep::Done => {
                let finished = frames.pop().expect("the finished scope");
                let ScopeFrame {
                    scope,
                    ids,
                    exports_here,
                    prefix: child_prefix,
                    ..
                } = finished;
                let Some(parent) = frames.last_mut() else {
                    return Ok((ids, exports_here));
                };
                let FrameScope::Child(child_scope) = scope else {
                    return Err(ElabError::Internal(
                        "a nested module's scope is not owned by its frame".to_string(),
                    ));
                };
                close_module_child(
                    elab,
                    parent,
                    *child_scope,
                    child_prefix,
                    ids,
                    exports_here,
                    unit_inline_modules,
                    ordered_inline_modules,
                )?;
            }
        }
    }
}

/// The scope a [`ScopeFrame`] expands: the caller's own scope at the root of
/// the walk, and a fresh scope for each `module { … }` block within it.
enum FrameScope<'s> {
    Caller(&'s mut Scope),
    Child(Box<Scope>),
}

impl std::ops::Deref for FrameScope<'_> {
    type Target = Scope;
    fn deref(&self) -> &Scope {
        match self {
            FrameScope::Caller(scope) => scope,
            FrameScope::Child(scope) => scope,
        }
    }
}

impl std::ops::DerefMut for FrameScope<'_> {
    fn deref_mut(&mut self) -> &mut Scope {
        match self {
            FrameScope::Caller(scope) => scope,
            FrameScope::Child(scope) => scope,
        }
    }
}

/// One scope that [`expand_scope`] has opened and not yet finished: the
/// decls of its block, the position of the next one, and what the decls
/// before it produced.
struct ScopeFrame<'d, 's> {
    decls: &'d [Decl],
    prefix: String,
    scope: FrameScope<'s>,
    allow_boundary: bool,
    declared_fixities: Vec<PendingFixity>,
    exports_here: HashMap<String, String>,
    ids: Vec<crate::elab::ElabResult>,
    next: usize,
}

/// Where [`expand_scope_frame`] stopped.
enum ScopeStep<'d> {
    /// The decl at the frame's `next` is a `module` block. Expand its decls
    /// in `scope`, then close it into the frame with [`close_module_child`].
    Enter {
        decls: &'d [Decl],
        prefix: String,
        scope: Box<Scope>,
    },
    /// Every decl of the frame is expanded and its forward exports are
    /// published.
    Done,
}

/// Open a scope for `decls`: check its placements, bind its declarations
/// ahead of their bodies and collect its fixities.
fn open_scope_frame<'d, 's>(
    elab: &mut ElabEnv,
    decls: &'d [Decl],
    frame_prefix: String,
    mut frame_scope: FrameScope<'s>,
    allow_boundary: bool,
    unit_inline_modules: &HashSet<String>,
    ordered_inline_modules: &mut HashSet<String>,
) -> Result<ScopeFrame<'d, 's>, ElabError> {
    let prefix = frame_prefix.as_str();
    let scope: &mut Scope = &mut frame_scope;
    // P1 defines only private block spaces at the true file root. Reject the
    // syntactically accepted wider placements before qualification/resolution
    // can turn the unsupported surface into an internal error.
    for decl in decls {
        if !matches!(decl.unwrap_pub(), Decl::SpaceDecl { .. }) {
            continue;
        }
        let placement = if decl.is_pub() {
            Some("public")
        } else if !prefix.is_empty() {
            Some("nested")
        } else {
            None
        };
        if let Some(placement) = placement {
            return Err(ElabError::UnsupportedSpacePlacement {
                placement: placement.to_string(),
                span: decl.span().clone(),
            });
        }
    }

    let mut exports_here: HashMap<String, String> = HashMap::new();
    scope.exported_ids.clear();
    scope.floor_type_ids = elab.module_state.prelude_floor_ids.clone();
    scope
        .constructor_members
        .extend(elab.module_state.constructor_members.clone());
    prebind_scope_declarations(
        scope,
        decls,
        prefix,
        elab.module_state.active_imports.last().map(String::as_str),
        unit_inline_modules,
        ordered_inline_modules,
        &elab.module_state.exports,
        &elab.globals,
        &elab.module_state.prelude_binding_names,
        &elab.module_state.inline_children,
        &elab.module_state.file_inline_paths,
        &elab.module_state.file_export_tables,
        &elab.module_state.file_export_ids,
        &elab.module_state.export_provenance,
        &mut exports_here,
    )?;
    let declared_fixities = collect_scope_fixities(elab, decls, scope)?;
    scope.import_shadows = decls
        .iter()
        .filter_map(|decl| match decl {
            Decl::ImportDecl {
                kind: ImportKind::Selective(items),
                ..
            } => Some(items),
            _ => None,
        })
        .flatten()
        .map(|item| item.rename.clone().unwrap_or_else(|| item.name.clone()))
        .collect();

    Ok(ScopeFrame {
        decls,
        prefix: frame_prefix,
        scope: frame_scope,
        allow_boundary,
        declared_fixities,
        exports_here,
        ids: Vec::new(),
        next: 0,
    })
}

/// Expand `frame`'s decls from its `next`, up to the next `module` block or
/// the end of the block.
fn expand_scope_frame<'d>(
    elab: &mut ElabEnv,
    frame: &mut ScopeFrame<'d, '_>,
    unit_owner: &ModuleUnitOwner,
    unit_inline_modules: &HashSet<String>,
    ordered_inline_modules: &mut HashSet<String>,
    unit_definitions: &mut HashSet<String>,
) -> Result<ScopeStep<'d>, ElabError> {
    let decls = frame.decls;
    let prefix = frame.prefix.as_str();
    let allow_boundary = frame.allow_boundary;
    let scope: &mut Scope = &mut frame.scope;
    let declared_fixities = std::mem::take(&mut frame.declared_fixities);
    let mut exports_here = std::mem::take(&mut frame.exports_here);
    let mut ids = std::mem::take(&mut frame.ids);
    let mut i = frame.next;
    while i < decls.len() {
        let decl = &decls[i];
        match decl {
            Decl::FixityDecl { .. } => {
                // Metadata was collected for this complete scope before any
                // body was reassociated. It emits no elaboration result.
                i += 1;
            }
            Decl::BoundaryDecl { span, .. } => {
                if !allow_boundary || i != 0 {
                    return Err(ElabError::ParseError {
                        msg: "program/package boundary is only valid as the first file header"
                            .to_string(),
                        span: span.clone(),
                    });
                }
                i += 1;
            }
            // Imports are applied HERE, in textual order, so `import M`
            // sees `M`'s export table only once `module M { … }` has
            // actually been expanded — which happens earlier in this same
            // ordered pass if `M` is a sibling defined above (the normal
            // case; a module must be declared before it's imported).
            Decl::ImportDecl { module, kind, span } => {
                apply_import(
                    scope,
                    &elab.module_state.exports,
                    &elab.module_state.inline_children,
                    &elab.module_state.file_inline_paths,
                    &elab.module_state.file_export_tables,
                    &elab.module_state.file_export_ids,
                    &elab.module_state.export_provenance,
                    &elab.globals,
                    &elab.module_state.prelude_binding_names,
                    prefix,
                    elab.module_state.active_imports.last().map(String::as_str),
                    unit_inline_modules,
                    ordered_inline_modules,
                    module,
                    kind,
                    span,
                )?;
                i += 1;
            }
            Decl::ModuleDecl {
                name,
                decls: inner,
                span,
            } => {
                let child_prefix = qualify(prefix, name);
                elab.module_state
                    .require_module_path_available(&child_prefix, unit_owner, span)?;
                let mut child_scope = Scope::with_kernel_names(scope.kernel_names.clone());
                child_scope.private_ids.clone_from(&scope.private_ids);
                child_scope.enclosing =
                    Some(scope.snapshot_enclosing(&elab.module_state.exports)?);
                child_scope
                    .prop_intro_members
                    .clone_from(&scope.prop_intro_members);
                frame.declared_fixities = declared_fixities;
                frame.exports_here = exports_here;
                frame.ids = ids;
                frame.next = i;
                return Ok(ScopeStep::Enter {
                    decls: inner,
                    prefix: child_prefix,
                    scope: Box::new(child_scope),
                });
            }
            Decl::SpaceDecl {
                name,
                cells,
                operations,
                span,
            } => {
                if crate::export::is_host_effect_label(name) {
                    return Err(ElabError::SpaceNameIsEffectLabel {
                        name: name.clone(),
                        span: span.clone(),
                    });
                }
                let qualified_name = qualify(prefix, name);
                resolve::check_no_definition_collision(
                    name,
                    &qualified_name,
                    span,
                    Some(unit_definitions),
                )?;
                for operation in operations {
                    let operation_name = format!("{qualified_name}.{}", operation.name);
                    resolve::check_no_definition_collision(
                        &operation.name,
                        &operation_name,
                        &operation.span,
                        Some(unit_definitions),
                    )?;
                }
                let resolved = resolve::resolve_space_decl(
                    &qualified_name,
                    cells,
                    operations,
                    span,
                    Some(std::rc::Rc::new(elab.module_state.prelude_binding_names.clone())),
                )?;
                let mut declared = vec![DeclaredIdentity {
                    key: resolved.name.clone(),
                    provenance: IdentityProvenance::Source,
                    description: format!("space {}", resolved.name),
                }];
                declared.extend(resolved.operations.iter().map(|operation| DeclaredIdentity {
                    key: format!("{}.{}", resolved.name, operation.name),
                    provenance: IdentityProvenance::Minted(MintedSpelling::SpaceOperation {
                        space: resolved.name.clone(),
                        operation: operation.name.clone(),
                    }),
                    description: format!("space operation {}.{}", resolved.name, operation.name),
                }));
                let space_results = with_declaration_identities(
                    elab, qualified_name, resolved.span.clone(), declared,
                    |elab| elaborate_resolved_space(elab, &resolved),
                )?;
                for result in &space_results {
                    register_obligation_holes(elab, result);
                }
                ids.extend(space_results);
                i += 1;
            }
            // Only declarations that change resolution state or own side
            // tables end a segment. Data, aliases and prop are nodes, while
            // exports are deferred until its dependency-ordered nodes finish.
            _ if is_segment_member(decl.unwrap_pub()) => {
                let mut segment_end = i;
                while segment_end < decls.len()
                    && is_segment_member(decls[segment_end].unwrap_pub())
                {
                    segment_end += 1;
                }
                let segment = &decls[i..segment_end];
                // Dry-run publication in textual order before any node is
                // checked. A current local takes the pending path both here
                // and at publication, and node checking changes no input
                // apply_export reads for it, so the dry run refuses exactly
                // where publication would. On refusal, elaborate only the
                // textual prefix before the refused export.
                let mut export_error = None;
                if segment
                    .iter()
                    .any(|d| matches!(d.unwrap_pub(), Decl::ExportDecl { .. }))
                {
                    let mut dry_scope = scope.clone();
                    let mut dry_exports_here = exports_here.clone();
                    for (offset, d) in segment.iter().enumerate() {
                        let Decl::ExportDecl { form, span } = d.unwrap_pub() else {
                            continue;
                        };
                        if let Err(error) = apply_export(
                            &mut dry_scope,
                            &elab.module_state.exports,
                            &elab.module_state.inline_children,
                            &elab.module_state.file_inline_paths,
                            &elab.module_state.file_export_tables,
                            &elab.module_state.file_export_ids,
                            &elab.module_state.export_provenance,
                            prefix,
                            elab.module_state.active_imports.last().map(String::as_str),
                            unit_inline_modules,
                            ordered_inline_modules,
                            &elab.module_state.prop_intros,
                            &elab.globals,
                            &mut dry_exports_here,
                            form,
                            span,
                        ) {
                            segment_end = i + offset;
                            export_error = Some(error);
                            break;
                        }
                        if let ExportForm::Facade { items, .. } = form {
                            for item in items {
                                for name in [item.name.as_str(), published_name(item)] {
                                    if !scope.bindings.contains_key(name)
                                        && !elab.globals.contains_key(name)
                                    {
                                        scope.facade_only.insert(name.to_string());
                                    }
                                }
                            }
                        }
                    }
                }
                let segment = &decls[i..segment_end];
                let node_decls: Vec<&Decl> = segment
                    .iter()
                    .filter(|d| {
                        !matches!(
                            d.unwrap_pub(),
                            Decl::ExportDecl { .. } | Decl::FixityDecl { .. }
                        )
                    })
                    .collect();
                // Name binding is stable throughout a segment (prebind bound
                // every local name and constructor), but `rewrite_rdecl`
                // selects a local `T.C` only after `T` is checked. The
                // pre-pass rewrite feeds the dependency graph only; each node
                // is rewritten again at its dependency-ordered check.
                let mut raw_rdecls = Vec::with_capacity(node_decls.len());
                let mut rdecls = Vec::with_capacity(node_decls.len());
                let mut node_names = HashMap::new();
                for (index, d) in node_decls.iter().enumerate() {
                    let inner = d.unwrap_pub();
                    let renamed = qualify_decl_name(inner, prefix);
                    let raw = resolve_raw_scoped_decl(
                        &renamed,
                        scope,
                        &elab.module_state.exports,
                        unit_definitions,
                        &elab.module_state.prelude_binding_names,
                    )?;
                    let rdecl =
                        rewrite_rdecl(scope, &elab.module_state.exports, raw.clone(), inner)?;
                    node_names.insert(rdecl.name.clone(), index);
                    let ctor_names: Vec<&str> = match inner {
                        Decl::DataDecl { ctors, .. } => {
                            ctors.iter().map(|ctor| ctor.name.as_str()).collect()
                        }
                        Decl::ExplicitDataDecl { ctors, .. } => ctors
                            .iter()
                            .map(|ctor| match ctor {
                                ExplicitDataCtor::Simple(ctor) => ctor.name.as_str(),
                                ExplicitDataCtor::Signature { name, .. } => name.as_str(),
                            })
                            .collect(),
                        _ => Vec::new(),
                    };
                    // A local `T.C` selector resolves (unchecked) to the
                    // family binding plus the leaf; key that spelling too.
                    let family = scope.bindings.get(inner.name()).cloned();
                    for ctor in ctor_names {
                        node_names.insert(qualify(prefix, ctor), index);
                        if let Some(family) = &family {
                            node_names.insert(format!("{family}.{ctor}"), index);
                        }
                    }
                    // Prop intros are not prebound as bare names. Their only
                    // selectable graph spelling is the checked family selector.
                    if let Decl::PropDecl { intros, .. } = inner {
                        let family = family.as_ref().ok_or_else(|| {
                            ElabError::Internal(format!(
                                "prop '{}' has no prebound family binding",
                                inner.name()
                            ))
                        })?;
                        for intro in intros {
                            let key = format!("{family}.{}", intro.name);
                            // A segment node cannot claim another family's selector:
                            // its source name is one token, or an attached proof's
                            // qualified subject followed by `::proof`. A data family
                            // cannot share the prop's name in the same scope.
                            if let Some(previous) = node_names.insert(key.clone(), index) {
                                if previous != index {
                                    return Err(ElabError::Internal(format!(
                                        "prop intro graph key '{key}' collides with another declaration node"
                                    )));
                                }
                            }
                        }
                    }
                    raw_rdecls.push(raw);
                    rdecls.push(rdecl);
                }

                // Dependency edges include mentions in declaration types,
                // contracts, and data/prop constructor telescopes. A mention
                // of a constructor targets the data node that registers it.
                let n = rdecls.len();
                let mut adj = vec![Vec::new(); n];
                for (a, rdecl) in rdecls.iter().enumerate() {
                    for (name, &b) in &node_names {
                        if rdecl_mentions_name(rdecl, name) && !adj[a].contains(&b) {
                            adj[a].push(b);
                        }
                    }
                    adj[a].sort_unstable();
                }
                let sccs = scc_membership(&adj);

                // Process the SCC condensation dependency-first: a caller's
                // body is checked only after every acyclic callee body is
                // available for delta reduction.  The signature pre-pass in
                // a recursive SCC still admits every member before any body.
                let mut consumed = vec![false; n];
                for k in scc_dependency_order(&adj, &sccs) {
                    if consumed[k] {
                        continue;
                    }
                    let scc = &sccs[k];
                    for &m in scc {
                        consumed[m] = true;
                    }
                    if scc.len() > 1 && scc.iter().any(|&m| is_type_node(&rdecls[m].kind)) {
                        return Err(ElabError::TypeMismatch {
                            span: rdecls[k].span.clone(),
                            reason: "a type declaration cannot share a dependency cycle with another declaration".to_string(),
                        });
                    }
                    // Existing singleton view/let recursion has its own
                    // spec-aware elaboration path.  Self edges are newly
                    // routed through the group/SCT seam only for proof
                    // declarations; multi-member SCCs remain shared.
                    let recursive = scc.len() > 1
                        || (adj[k].contains(&k)
                            && matches!(
                                rdecls[k].kind,
                                RDeclKind::Theorem | RDeclKind::AttachedProof { .. }
                            ));
                    if !recursive {
                        let rdecl = &rewrite_rdecl(
                            scope,
                            &elab.module_state.exports,
                            raw_rdecls[k].clone(),
                            node_decls[k].unwrap_pub(),
                        )?;
                        // The proof helper checks that its canonical name is
                        // free. If the prior occupant is this scope's public
                        // inline-module export, both meanings must survive
                        // until reference resolution can reject a written tie.
                        // Other duplicate proof names still take that guard.
                        let shadowed = if let RDeclKind::Prop { intros } = &rdecl.kind {
                            intros
                                .iter()
                                .filter_map(|intro| {
                                    let path = format!("{}.{}", rdecl.name, intro.name);
                                    let module = scope.prefixes.get(&rdecl.name)?;
                                    let pubmap = elab.module_state.exports.get(module)?;
                                    let prior = elab.globals.get(&path).copied()?;
                                    (pubmap.contains_key(&intro.name)
                                        && scope.qualified_ids.get(&path) == Some(&prior))
                                        .then_some((path, prior))
                                })
                                .collect::<Vec<_>>()
                        } else {
                            Vec::new()
                        };
                        for (path, _) in &shadowed {
                            elab.globals.remove(path);
                        }
                        let result = elaborate_checked(
                            elab,
                            rdecl,
                            pending_fixity_for(&declared_fixities, &rdecl.name),
                        );
                        if result.is_err() {
                            for (path, prior) in shadowed {
                                elab.globals.insert(path, prior);
                            }
                        }
                        let result = result?;
                        if is_type_node(&rdecl.kind) {
                            register_checked_type_node(
                                elab,
                                scope,
                                node_decls[k].unwrap_pub(),
                                prefix,
                                &result,
                            )?;
                        } else {
                            record_checked_local(
                                scope,
                                canonical_leaf(&rdecl.name),
                                &rdecl.name,
                                result.def_id,
                            );
                            record_checked_attached_proof(
                                scope,
                                &elab.module_state.exports,
                                node_decls[k].unwrap_pub(),
                                &rdecl.name,
                                result.def_id,
                            )?;
                        }
                        ids.push(result);
                    } else {
                        let members = scc
                            .iter()
                            .map(|&m| {
                                rewrite_rdecl(
                                    scope,
                                    &elab.module_state.exports,
                                    raw_rdecls[m].clone(),
                                    node_decls[m].unwrap_pub(),
                                )
                            })
                            .collect::<Result<Vec<crate::resolve::RDecl>, ElabError>>()?;
                        let has_proof = members.iter().any(|rdecl| {
                            matches!(
                                rdecl.kind,
                                RDeclKind::Theorem | RDeclKind::AttachedProof { .. }
                            )
                        });
                        let has_computational = members.iter().any(|rdecl| {
                            matches!(rdecl.kind, RDeclKind::Let | RDeclKind::View { .. })
                        });
                        if has_proof && has_computational {
                            return Err(ElabError::TypeMismatch {
                                span: members[0].span.clone(),
                                reason: "mixed fn/const and proof recursive cycle is not supported"
                                    .to_string(),
                            });
                        }
                        let mut group_effect_rows = elab.effect_rows.clone();
                        let class_reads = ClassReads::default();
                        for rdecl in &members {
                            if let Some(row) = crate::elab::surface_declared_row_type(rdecl)? {
                                group_effect_rows.insert(rdecl.name.clone(), row);
                            }
                        }
                        // Eligibility guard: the new group path only covers
                        // the plain V0 view/let shape (matches the existing
                        // singleton recursive-const rule) — a mutual member
                        // needing requires/ensures/where/refinement-return
                        // is out of this WP's scope; fail clearly rather
                        // than silently dropping its obligation.
                        for rdecl in &members {
                            let simple_kind = matches!(
                                &rdecl.kind,
                                RDeclKind::Let
                                    | RDeclKind::Theorem
                                    | RDeclKind::AttachedProof { .. }
                            ) || matches!(
                                &rdecl.kind,
                                RDeclKind::View { constraints, is_space_op, .. }
                                    if constraints.is_empty() && !is_space_op
                            );
                            let has_refine_return = rdecl
                                .ty
                                .as_ref()
                                .and_then(|ty| crate::elab::innermost_refine_pred(ty))
                                .is_some();
                            if !simple_kind
                                || !rdecl.requires.is_empty()
                                || !rdecl.ensures.is_empty()
                                || has_refine_return
                            {
                                return Err(ElabError::Internal(format!(
                                    "mutual recursion is only supported for plain recursive \
                                     definitions (no requires/ensures/where-constraints/\
                                     refinement-return); '{}' does not qualify",
                                    rdecl.name
                                )));
                            }
                            check_purity(elab, &group_effect_rows, rdecl, &class_reads)?;
                        }
                        let mut group_names = members
                            .iter()
                            .map(|member| member.name.clone())
                            .collect::<Vec<_>>();
                        group_names.sort();
                        // The outer scope covers only shared, named SCC staging.
                        // Per-member signature/body allocations are attributed
                        // to each member's qualified name inside the group.
                        let group_owner = format!("mutual::{}", group_names.join("+"));
                        let declared = members.iter()
                            .flat_map(|member| declared_identities(member, &member.name, None))
                            .collect();
                        let results = with_declaration_identities(
                            elab, group_owner, members[0].span.clone(), declared,
                            |elab| {
                                let results = elaborate_mutual_group_with_fixities(
                                    elab, &members, &declared_fixities, &class_reads,
                                )?;
                                for rdecl in &members {
                                    let rows = &group_effect_rows;
                                    check_noted_purity(elab, rows, rdecl, &class_reads)?;
                                }
                                Ok(results)
                            },
                        )?;
                        let mut footprinted = Vec::new();
                        for ((&index, rdecl), mut result) in
                            scc.iter().zip(members.iter()).zip(results)
                        {
                            // An importer asks for the row by the identity.
                            result.effect_row_type = crate::elab::surface_declared_row_type(rdecl)?;
                            register_obligation_holes(elab, &result);
                            register_effect_row(elab, rdecl, &result);
                            if crate::elab::registers_body_footprint(rdecl) {
                                footprinted.push((result.name.clone(), result.def_id));
                            }
                            record_checked_local(
                                scope,
                                canonical_leaf(&rdecl.name),
                                &rdecl.name,
                                result.def_id,
                            );
                            record_checked_attached_proof(
                                scope,
                                &elab.module_state.exports,
                                node_decls[index].unwrap_pub(),
                                &rdecl.name,
                                result.def_id,
                            )?;
                            ids.push(result);
                        }
                        join_mutual_carried_rows(elab, &footprinted);
                    }
                }
                // Export in textual order after every segment node has a
                // checked identity; before the pub loop so attached proofs
                // see the entire segment's public subjects.
                for d in segment {
                    if let Decl::ExportDecl { form, span } = d.unwrap_pub() {
                        apply_export(
                            scope,
                            &elab.module_state.exports,
                            &elab.module_state.inline_children,
                            &elab.module_state.file_inline_paths,
                            &elab.module_state.file_export_tables,
                            &elab.module_state.file_export_ids,
                            &elab.module_state.export_provenance,
                            prefix,
                            elab.module_state.active_imports.last().map(String::as_str),
                            unit_inline_modules,
                            ordered_inline_modules,
                            &elab.module_state.prop_intros,
                            &elab.globals,
                            &mut exports_here,
                            form,
                            span,
                        )?;
                    }
                }
                for (d, rdecl) in node_decls.iter().zip(&rdecls) {
                    if !d.is_pub() {
                        continue;
                    }
                    let inner = d.unwrap_pub();
                    if let Decl::AttachedProofDecl {
                        subject,
                        proof_name,
                        ..
                    } = inner
                    {
                        let subject_is_public = exports_here.contains_key(subject)
                            || node_decls.iter().any(|candidate| {
                                candidate.is_pub() && candidate.unwrap_pub().name() == subject
                            });
                        if !subject_is_public {
                            return Err(ElabError::UnboundName {
                                name: subject.clone(),
                                span: inner.span().clone(),
                            });
                        }
                        let checked_id =
                            elab.globals.get(&rdecl.name).copied().ok_or_else(|| {
                                ElabError::Internal(format!(
                                    "recursive public proof '{}' has no checked ID",
                                    rdecl.name
                                ))
                            })?;
                        publish_checked_identity(
                            scope,
                            &mut exports_here,
                            &format!("{subject}::{proof_name}"),
                            &rdecl.name,
                            checked_id,
                            inner.span(),
                        )?;
                    } else {
                        let checked_id =
                            elab.globals.get(&rdecl.name).copied().ok_or_else(|| {
                                ElabError::Internal(format!(
                                    "recursive public declaration '{}' has no checked ID",
                                    rdecl.name
                                ))
                            })?;
                        publish_checked_identity(
                            scope,
                            &mut exports_here,
                            inner.name(),
                            &rdecl.name,
                            checked_id,
                            inner.span(),
                        )?;
                        publish_family_intros(
                            scope,
                            &mut exports_here,
                            &elab.module_state.prop_intros,
                            inner.name(),
                            &rdecl.name,
                            inner.name(),
                            None,
                            &elab.globals,
                            inner.span(),
                        )?;
                    }
                }
                if let Some(error) = export_error {
                    return Err(error);
                }
                i = segment_end;
            }
            other => {
                let is_pub = other.is_pub();
                let inner = other.unwrap_pub();
                // Class, record, law, foreign, temporal and prove declarations
                // are qualifiable but remain ordered barriers; other kinds are nodes.
                if is_qualifiable(inner)
                    && !matches!(
                        inner,
                        Decl::ClassDecl { .. }
                            | Decl::RecordDecl { .. }
                            | Decl::LawDecl { .. }
                            | Decl::ForeignDecl { .. }
                            | Decl::TemporalDecl { .. }
                            | Decl::ProveDecl { .. }
                    )
                {
                    return Err(ElabError::Internal(format!(
                        "qualifiable declaration {:?} reached the barrier path",
                        inner.name()
                    )));
                }
                {
                    // Class/instance/law/foreign/temporal/prove barriers.
                    // An instance or derived dictionary owns its allocations
                    // and obligation IDs under its own canonical dictionary
                    // identity, never the class name all its instances share.
                    // Resolve the instance class through that same path before
                    // rewriting the raw declaration: an absent class must keep
                    // the parsed class-reference span in its diagnostic.
                    let dictionary = match decl_namespace_effect(inner) {
                        DeclNamespaceEffect::ReferenceWithSynthesizedDictionary {
                            class_name,
                            head_name,
                            span,
                        } => match synthesized_dictionary_name(
                            scope,
                            &elab.module_state.exports,
                            class_name,
                            head_name,
                            instance_head_is_type_binder(inner),
                            class_reference_span(inner, span),
                            span,
                        ) {
                            Err(ElabError::UnboundName {
                                name,
                                span: error_span,
                            }) if matches!(inner, Decl::InstanceDecl { class_name, .. } if name == *class_name) =>
                            {
                                return Err(ElabError::UnboundName {
                                    name,
                                    span: error_span,
                                });
                            }
                            other => other.ok(),
                        },
                        _ => None,
                    };
                    let renamed = qualify_decl_name(inner, prefix);
                    let rdecl = resolve_scoped_decl(
                        &renamed,
                        scope,
                        &elab.module_state.exports,
                        unit_definitions,
                        &elab.module_state.prelude_binding_names,
                    )?;
                    let structural = match (&dictionary, &rdecl.kind) {
                        (None, RDeclKind::InstanceDecl { head_type, .. }) => {
                            crate::elab::structural_instance_symbol(&rdecl.name, head_type)
                        }
                        _ => None,
                    };
                    let owner = dictionary.as_ref().map_or_else(
                        || structural.clone().unwrap_or_else(|| rdecl.name.clone()),
                        |name| name.canonical.clone(),
                    );
                    let minted = match (&dictionary, &structural) {
                        (Some(name), _) => Some(MintedSpelling::Dictionary {
                            class: name.class_canonical.clone(),
                            head: name.head_canonical.clone(),
                        }),
                        (None, Some(symbol)) => Some(MintedSpelling::Dictionary {
                            class: rdecl.name.clone(),
                            head: symbol.clone(),
                        }),
                        (None, None) => None,
                    };
                    let mut result = elaborate_checked_as(
                        elab,
                        &rdecl,
                        owner,
                        minted,
                        pending_fixity_for(&declared_fixities, &rdecl.name),
                    )?;
                    if let Some(name) = &structural {
                        result.name = name.clone();
                    }
                    if let Some(name) = &dictionary {
                        result.name = name.canonical.clone();
                        record_checked_local(
                            scope, &name.surface, &name.canonical, result.def_id,
                        );
                    }
                    if matches!(inner, Decl::ClassDecl { .. }) {
                        scope
                            .pending_local_classes
                            .remove(&qualify(prefix, inner.name()));
                        record_checked_local(scope, inner.name(), &result.name, result.def_id);
                        // Class-bearing references lack RCon. Once this local
                        // declaration is checked, pin later constraints and
                        // instances in THIS scope to its ID, including private
                        // classes that never enter an export table.
                        scope
                            .binding_ids
                            .insert(inner.name().to_string(), result.def_id);
                    }
                    if matches!(
                        inner,
                        Decl::RecordDecl { .. }
                            | Decl::LawDecl { .. }
                            | Decl::ForeignDecl { .. }
                            | Decl::TemporalDecl { .. }
                            | Decl::ProveDecl { .. }
                    ) {
                        record_checked_local(scope, inner.name(), &result.name, result.def_id);
                    }
                    if let Decl::LawDecl { name, fields, .. } = inner {
                        for (field, _) in fields {
                            let bare = format!("{name}_{field}");
                            if let Some(id) = elab
                                .globals
                                .get(&format!("{}_{field}", result.name))
                                .copied()
                            {
                                let canonical = format!("{}_{field}", result.name);
                                record_checked_local(scope, &bare, &canonical, id);
                            }
                        }
                    }
                    if is_pub
                        && matches!(
                            inner,
                            Decl::ClassDecl { .. }
                                | Decl::RecordDecl { .. }
                                | Decl::ForeignDecl { .. }
                        )
                    {
                        publish_checked_identity(
                            scope,
                            &mut exports_here,
                            inner.name(),
                            &result.name,
                            result.def_id,
                            inner.span(),
                        )?;
                    }
                    ids.push(result);
                }
                i += 1;
            }
        }
    }

    // Forward in-scope exports are emitted only after their local family is
    // checked, so prop selectors cannot be lost merely because `export P`
    // preceded the declaration of `P` in this source unit.
    let forward_exports = scope.pending_local_exports.clone();
    for (surface, (canonical, span)) in forward_exports {
        publish_family_intros(
            scope,
            &mut exports_here,
            &elab.module_state.prop_intros,
            &surface,
            &canonical,
            &surface,
            None,
            &elab.globals,
            &span,
        )?;
    }
    scope.current_local_names.clear();
    scope.pending_local_classes.clear();
    scope.import_shadows.clear();
    frame.exports_here = exports_here;
    frame.ids = ids;
    Ok(ScopeStep::Done)
}

/// Close the `module` block at `parent`'s `next` once its own frame is
/// finished: record its exports and provenance in `parent`'s scope, then
/// move `parent` past it.
#[allow(clippy::too_many_arguments)]
fn close_module_child(
    elab: &mut ElabEnv,
    parent: &mut ScopeFrame<'_, '_>,
    mut child_scope: Scope,
    child_prefix: String,
    child_ids: Vec<crate::elab::ElabResult>,
    child_exports: HashMap<String, String>,
    unit_inline_modules: &HashSet<String>,
    ordered_inline_modules: &mut HashSet<String>,
) -> Result<(), ElabError> {
    let decls = parent.decls;
    let decl = &decls[parent.next];
    let prefix = parent.prefix.as_str();
    let scope: &mut Scope = &mut parent.scope;
    parent.ids.extend(child_ids);
    // The child may have declared a new checked family. Its
    // constructor registry is keyed by parent ID and must be
    // available to this scope's later explicit imports.
    scope
        .constructor_members
        .extend(elab.module_state.constructor_members.clone());
    scope
        .prop_intro_members
        .extend(child_scope.prop_intro_members.clone());
    // `certify_standard_operator_home` no-ops for every module but
    // one, so test the name here and materialise the span from
    // `decl` only on the path that consumes it.
    let is_standard_operator_home =
        crate::standard_operators::is_standard_operator_home(&child_prefix);
    if !prefix.is_empty() {
        elab.module_state
            .inline_children
            .entry(prefix.to_string())
            .or_default()
            .insert(child_prefix.clone());
    }
    // Record availability only after this unit has completed the
    // child's ordered expansion, never from another unit's edge.
    ordered_inline_modules.insert(child_prefix.clone());
    // Intersect this source unit's declarations with what its
    // ordered pass actually expanded. The global edge map can
    // still contain same-spelling children from another unit.
    let owned_paths: HashSet<String> = unit_inline_modules
        .intersection(ordered_inline_modules)
        .cloned()
        .collect();
    // Install provider provenance at the same site as its export
    // table, for file-backed and in-memory inline owners alike.
    let mut member_ids: ProviderExportIds = owned_paths
        .iter()
        .filter_map(|path| {
            elab.module_state
                .export_provenance
                .get(path)
                .and_then(|owner| owner.member_ids.get(path))
                .map(|ids| (path.clone(), ids.clone()))
        })
        .collect();
    member_ids.insert(
        child_prefix.clone(),
        checked_export_ids(&mut child_scope, &child_exports, &elab.globals)?,
    );
    elab.module_state.export_provenance.insert(
        child_prefix.clone(),
        ExportProvenance {
            inline_paths: owned_paths.clone(),
            file_root: elab.module_state.active_imports.last().cloned(),
            member_ids,
        },
    );
    elab.module_state
        .exports
        .insert(child_prefix.clone(), child_exports);
    // The defining scope owns its declared child without an
    // import. Every grandchild needs this unit's own edge.
    scope
        .prefixes
        .insert(child_prefix.clone(), child_prefix.clone());
    let selected_ids = &elab.module_state.export_provenance[&child_prefix].member_ids;
    bind_provider_members(scope, &child_prefix, &child_prefix, selected_ids);
    authorize_inline_descendants(
        scope,
        &elab.module_state.inline_children,
        &owned_paths,
        None,
        Some(selected_ids),
        &child_prefix,
        &child_prefix,
    );
    // The initial prebind ran before any same-unit child could
    // expand. Replay dictionary aliases now that this earlier
    // child has a real export table and an ordered owner edge.
    // Later children remain absent from ordered_inline_modules,
    // so this cannot borrow a caller's identically named export.
    prebind_synthesized_dictionaries(
        scope,
        decls,
        prefix,
        elab.module_state.active_imports.last().map(String::as_str),
        unit_inline_modules,
        ordered_inline_modules,
        &elab.module_state.exports,
        &elab.globals,
        &elab.module_state.prelude_binding_names,
        &elab.module_state.inline_children,
        &elab.module_state.file_inline_paths,
        &elab.module_state.file_export_tables,
        &elab.module_state.file_export_ids,
        &elab.module_state.export_provenance,
        &mut parent.exports_here,
    )?;
    if is_standard_operator_home {
        certify_standard_operator_home(
            elab,
            crate::standard_operators::STANDARD_OPERATOR_HOME,
            Some(decl.span()),
        )?;
    }
    parent.next += 1;
    Ok(())
}

/// Strongly-connected-component membership for a small directed call graph
/// (`adj[i]` = out-edges from `i`, i.e. "`i`'s body mentions `j`"). Returns,
/// per node, the sorted list of node indices in its SCC (always includes the
/// node itself). O(n^3) — fine for a same-scope call graph (one source
/// file's mutually-recursive group), not sized for a whole-program graph.
fn scc_membership(adj: &[Vec<usize>]) -> Vec<Vec<usize>> {
    let n = adj.len();
    let mut reach: Vec<Vec<bool>> = vec![vec![false; n]; n];
    for (i, reach_i) in reach.iter_mut().enumerate() {
        let mut stack = adj[i].clone();
        let mut seen = vec![false; n];
        while let Some(j) = stack.pop() {
            if seen[j] {
                continue;
            }
            seen[j] = true;
            reach_i[j] = true;
            for &k in &adj[j] {
                if !seen[k] {
                    stack.push(k);
                }
            }
        }
    }
    (0..n)
        .map(|i| {
            let mut members: Vec<usize> = (0..n)
                .filter(|&j| j == i || (reach[i][j] && reach[j][i]))
                .collect();
            members.sort_unstable();
            members
        })
        .collect()
}

/// Return one representative per SCC in dependency-first order.  An edge
/// `a -> b` means that `a`'s body uses `b`, so `b` must be elaborated first.
/// Members of an SCC are still elaborated together by the SCT path.
fn scc_dependency_order(adj: &[Vec<usize>], sccs: &[Vec<usize>]) -> Vec<usize> {
    let mut representatives = Vec::new();
    for (node, scc) in sccs.iter().enumerate() {
        if scc[0] == node {
            representatives.push(node);
        }
    }
    let mut order = Vec::new();
    let mut seen = vec![false; adj.len()];
    fn visit(
        node: usize,
        adj: &[Vec<usize>],
        sccs: &[Vec<usize>],
        seen: &mut [bool],
        order: &mut Vec<usize>,
    ) {
        let rep = sccs[node][0];
        if seen[rep] {
            return;
        }
        seen[rep] = true;
        // Condensation edges are the union of every member's edges. Looking
        // only at the representative skips a dependency named by a later
        // member of a mutual SCC.
        for &member in &sccs[rep] {
            for &dep in &adj[member] {
                visit(dep, adj, sccs, seen, order);
            }
        }
        order.push(rep);
    }
    for node in representatives {
        visit(node, adj, sccs, &mut seen, &mut order);
    }
    order
}

/// Entry point: expand + elaborate one `elaborate_*` call's raw decls
/// against the persisted root scope (the file-level implicit module,
/// `33 §3.1`), returning every produced `ElabResult` in order.
pub fn expand_and_elaborate(
    elab: &mut ElabEnv,
    decls: &[Decl],
) -> Result<Vec<crate::elab::ElabResult>, ElabError> {
    let boundary = admission_boundary(decls)?;
    // Compiler pre-source registration is the I row of spec 30 §4: its
    // sources name compiler-declared identities, all of which exist before
    // any package source can add a spelling. Admit exactly those.
    if elab.module_state.pre_source_open {
        elab.module_state.root_scope.kernel_names = elab.globals.keys().cloned().collect();
    }
    let mut local_modules = HashSet::new();
    declared_module_paths(decls, "", &mut local_modules);
    let owner = match elab.module_state.active_imports.last() {
        Some(file) => ModuleUnitOwner::File(file.clone()),
        None => ModuleUnitOwner::InMemory(elab.module_state.next_in_memory_unit),
    };
    precheck_module_paths(&elab.module_state, decls, "", &owner)?;
    // Ordinary roots use the same file-unit dependency loader as the catalog
    // entry and isolated-source routes. A declared inline sibling stays on
    // the ordered pass (including its
    // premature-import refusal). A path already owned by an earlier in-memory
    // unit of this env resolves through the ordered pass, as with no roots;
    // it is never reloaded from a file. With no roots the existing
    // absent-provider refusal is unchanged.
    if !elab.module_state.catalog_roots.is_empty() && elab.module_state.active_imports.is_empty() {
        let mut imports = Vec::new();
        imported_module_paths(decls, "", &mut imports);
        for (dependency, import_owner, span) in imports {
            if declared_inline_import(&import_owner, None, &dependency, &local_modules).is_some() {
                continue;
            }
            if matches!(
                elab.module_state.module_path_owners.get(&dependency),
                Some(ModuleUnitOwner::InMemory(_))
            ) {
                continue;
            }
            load_unit(elab, &dependency, &span, false)?;
        }
    }
    // What the compiler registers before any source keeps the prelude's number.
    if !elab.module_state.pre_source_open && elab.module_state.active_imports.is_empty() {
        elab.class_env.enter_root();
    }
    let direct_call = boundary.is_some() && elab.class_env.current_package.is_none();
    let previous_package = elab.class_env.current_package.clone();
    let previous_direct_use = elab.class_env.direct_use_packages.clone();
    let previous_direct_instances = elab.class_env.direct_use_instances.clone();
    let previous_implicit_single_provider = elab.class_env.implicit_single_provider;
    if direct_call {
        let admitted = boundary
            .as_ref()
            .and_then(|(header, _)| header.admits.clone())
            .unwrap_or_default()
            .into_iter()
            .collect();
        elab.class_env.current_package = Some("<root>".to_string());
        elab.class_env.direct_use_packages = Some(admitted);
        elab.class_env.direct_use_instances.clear();
        elab.class_env.implicit_single_provider = false;
    }
    let mut scope = elab.module_state.root_scope.clone();
    let mut unit_definitions = elab.module_state.package_definitions.clone();
    let mut ordered_inline_modules = HashSet::new();
    let expanded = expand_scope(
        elab,
        decls,
        "",
        &owner,
        &local_modules,
        &mut ordered_inline_modules,
        &mut scope,
        &mut unit_definitions,
        true,
    );
    if direct_call {
        elab.class_env.current_package = previous_package;
        elab.class_env.direct_use_packages = previous_direct_use;
        elab.class_env.direct_use_instances = previous_direct_instances;
        elab.class_env.implicit_single_provider = previous_implicit_single_provider;
    }
    let (results, root_exports) = expanded?;
    // In-memory root exports are not a named module interface, but any
    // forward local selected for export still owes checked-ID reconciliation
    // before this persistent scope is reused by the next source call.
    let root_export_ids = checked_export_ids(&mut scope, &root_exports, &elab.globals)?;
    // Root exports are not a named public interface. Keep imported scope
    // bindings across calls, but not this call's export-ID collision ledger.
    scope.exported_ids.clear();
    if direct_call {
        if let Some((header, header_span)) = &boundary {
            let main_span = decls
                .iter()
                .find(|decl| decl.name() == "main")
                .map(|decl| decl.span().clone());
            let main_uses_fs = main_span.is_some()
                && elab
                    .effect_rows
                    .get("main")
                    .is_some_and(|row| row.concrete_effects().contains("FS"));
            let declares_fs = header
                .capabilities
                .as_ref()
                .is_some_and(|caps| caps.iter().any(|cap| cap.family == "FS"));
            if header.kind == crate::ast::BoundaryKind::Program && main_uses_fs && !declares_fs {
                return Err(ElabError::MissingCapability {
                    effect: "FS".to_string(),
                    span: main_span.unwrap_or_else(|| header_span.clone()),
                });
            }
        }
    }
    if direct_call {
        elab.module_state.boundary_header = boundary.map(|(header, _)| header);
    }
    elab.module_state.root_scope = scope;
    elab.module_state.package_definitions = unit_definitions;
    elab.module_state.record_module_paths(local_modules, &owner);
    if let ModuleUnitOwner::InMemory(unit) = owner {
        elab.module_state.next_in_memory_unit += 1;
        elab.module_state.root_export_ids.insert(unit, root_export_ids);
    }
    Ok(results)
}

#[cfg(test)]
mod inline_enclosing_identity_tests {
    use std::collections::{HashMap, HashSet};

    use super::{resolve_checked_ref, select_in_scope_export, Scope};
    use crate::ast::ImportItem;
    use crate::error::Span;
    use crate::ElabEnv;

    /// Promise class: durable invariant. MEASURED: a checked class local
    /// resolves and exports at its enclosing ID even when a distinct checked
    /// class occupies its flat global spelling. CLAIMED: neither lookup can take
    /// an ancestor identity from globals. THE GAP: the integration tests
    /// separately exercise both operations in actual inline source.
    #[test]
    fn enclosing_class_selection_ignores_same_spelled_flat_global_decoy() {
        let mut env = ElabEnv::new().expect("checked prelude");
        env.elaborate_isolated_file_strict_v1(&[],
            "class Ord a { leq : a -> a -> Bool }\n\
             class Decoy a { leq : a -> a -> Bool }\n")
            .expect("two distinct checked local classes");
        let ord = env.globals["Ord"];
        let decoy = env.globals["Decoy"];
        assert_ne!(ord, decoy);
        let mut child = Scope::with_kernel_names(HashSet::new());
        child.enclosing = Some(
            env.module_state
                .root_scope
                .snapshot_enclosing(&env.module_state.exports)
                .expect("real checked parent snapshot"),
        );
        env.globals.insert("Ord".to_string(), decoy);
        assert_eq!(env.globals["Ord"], decoy, "the decoy must really occupy globals");
        let (canonical, selected) = resolve_checked_ref(
            &child, &HashMap::new(), "Ord", &Span::zero(),
        ).expect("the enclosing class is checked");
        assert_eq!(canonical, "Ord");
        assert_eq!(selected, Some(ord), "child lookup must retain the parent identity");
        let item = ImportItem { name: "Ord".to_string(), rename: None };
        let (_, exported) = select_in_scope_export(
            &child, &HashMap::new(), &env.globals, &item, &Span::zero(),
        ).expect("ancestor export must select its checked identity");
        assert_eq!(exported, Some(ord), "reexport must not select the flat decoy");
    }
}

#[cfg(test)]
mod prop_intro_identity_tests {
    use crate::ElabEnv;

    /// Promise class: durable invariant. MEASURED: the checked Prop intro
    /// helper is bound at its generated key with checked source provenance.
    /// CLAIMED: the declaration window counts every helper as an identity,
    /// not just its Prop parent. THE GAP: namespace and package gates exercise
    /// reexport, duplicate-proof refusal, and other source-owner paths.
    #[test]
    fn prop_intro_helper_has_checked_minted_identity() {
        let mut elab = ElabEnv::new().expect("prelude");
        let family = elab
            .elaborate_decl_v1("prop HasProof (a : Type) : Omega where { intro : HasProof a }")
            .expect("Prop and intro are checked");
        let helper = elab.globals["HasProof.intro"];
        assert_ne!(family.def_id, helper);
        assert!(elab.env.lookup(helper).is_some());
        assert!(
            !elab.module_state.minted_spellings.contains_key(&helper),
            "a source helper resolves through its owner's interface",
        );
        assert_eq!(
            elab.module_state.declaration_descriptions.get(&helper).map(String::as_str),
            Some("introduction intro of prop HasProof"),
        );
    }
}

#[cfg(test)]
mod namespace_effect_tests {
    use std::collections::{BTreeSet, HashMap};
    use std::fs;
    use std::path::PathBuf;

    use super::{
        decl_namespace_effect, resolve_checked_ref, ConstructorNameSource, DeclNamespaceEffect,
        ModuleState, Scope,
    };
    use crate::ast::{Decl, ExplicitDataCtor};
    use crate::error::{ElabError, Span};
    use crate::parser::parse_decls;
    use crate::ElabEnv;
    use ken_kernel::GlobalId;

    /// Promise class: durable invariant (33 §5.3, 39 §6).
    /// MEASURED: a generic instance's type-variable head mints its planned
    /// checked dictionary ID at the root and through same-file child replay.
    /// CLAIMED: S3 prebind and S5 ordered admission agree on that checked
    /// identity, without global-resolving a binder.
    /// THE GAP: the direct-declaration missing-class refusal is checked by
    /// `generic_instance_missing_class_refuses_in_declaration_entry`.
    #[test]
    fn generic_instance_head_binder_has_checked_identity_after_child_replay() {
        let mut root = ElabEnv::new().expect("prelude");
        root.elaborate_decl_v1("class Flag A { tag : Bool }").unwrap();
        let instance = root
            .elaborate_decl_v1("instance Flag a { tag = True }")
            .expect("generic head binder has a checked dictionary");
        assert_eq!(root.globals["Flag_instance_a"], instance.def_id);
        assert_eq!(
            root.module_state.root_scope.checked_local_ids["Flag_instance_a"],
            instance.def_id
        );

        let mut child = ElabEnv::new().expect("prelude");
        let child_results = child
            .elaborate_file_v1(
                "module Child { class Flag A { tag : Bool } instance Flag a { tag = True } }",
            )
            .expect("same-file child replay carries its checked dictionary");
        let child_id = child_results
            .iter()
            .find(|result| result.name == "Child.Flag_instance_a")
            .expect("same-file child returned the checked dictionary")
            .def_id;
        assert_eq!(child.globals["Child.Flag_instance_a"], child_id);
        assert!(child
            .class_env
            .instances_by_id
            .values()
            .any(|info| info.instance_id == child_id));
    }

    /// Promise class: durable invariant (33 §5.3, 39 §6).
    /// MEASURED: an absent generic instance class refuses as UnboundName
    /// naming the class at the source class token, rather than at the whole
    /// declaration. CLAIMED: direct-declaration resolution localizes the
    /// refusal to the class reference without an ambient fallback.
    #[test]
    fn generic_instance_missing_class_refuses_in_declaration_entry() {
        const SOURCE: &str = "instance MissingFlag a { tag = True }";
        let mut env = ElabEnv::new().expect("checked prelude");
        match env.elaborate_decl_v1(SOURCE) {
            Err(ElabError::UnboundName { name, span }) => {
                assert_eq!(name, "MissingFlag");
                assert_eq!((span.start, span.end), (9, 20));
            }
            other => panic!("missing class must refuse as UnboundName: {other:?}"),
        }
    }

    /// Promise class: durable invariant (33 §3.1, §5.3).
    /// MEASURED: an absent instance class in a module-file entry reports the
    /// class token's file offset. CLAIMED: module replay preserves the parsed
    /// class-reference span instead of replacing it with a declaration span.
    /// THE GAP: the direct-declaration entry is checked separately above.
    #[test]
    fn generic_instance_missing_class_refuses_at_module_token() {
        const SOURCE: &str = "module Inner { instance MissingFlag a { tag = True } }";
        let token_start = SOURCE.find("MissingFlag").expect("class token in fixture");
        let mut env = ElabEnv::new().expect("checked prelude");
        match env.elaborate_file_v1(SOURCE) {
            Err(ElabError::UnboundName { name, span }) => {
                assert_eq!(name, "MissingFlag");
                assert_eq!(
                    (span.start, span.end),
                    (token_start, token_start + "MissingFlag".len())
                );
            }
            other => panic!("missing module class must refuse at its token: {other:?}"),
        }
    }

    /// Promise class: durable invariant (33 §3.3, §5.3).
    /// MEASURED: a dotted class reference's span includes both path tokens
    /// and the separating source text. CLAIMED: the parser carries the actual
    /// source extent rather than deriving it from the resolved path spelling.
    /// THE GAP: the single-token module and direct entries are pinned above.
    #[test]
    fn generic_instance_missing_qualified_class_spans_source_path() {
        const SOURCE: &str = "instance Missing . Flag a { tag = True }";
        let mut env = ElabEnv::new().expect("checked prelude");
        match env.elaborate_decl_v1(SOURCE) {
            Err(ElabError::UnboundName { name, span }) => {
                assert_eq!(name, "Missing.Flag");
                assert_eq!((span.start, span.end), (9, 23));
            }
            other => panic!("missing qualified class must refuse at its path: {other:?}"),
        }
    }

    /// Promise class: transition sentinel (Steward AC-3 amendment).
    /// MEASURED: a missing `where` class still refuses as UnboundName at the
    /// full declaration span measured on base 69458aa89 (0..51).
    /// CLAIMED: moving the instance head-class span does not alter the
    /// separate constraint rewrite. THE GAP: InstanceConstraint has no
    /// class-name span; token localization there needs a separate change.
    #[test]
    fn generic_instance_missing_where_class_keeps_declaration_span() {
        const SOURCE: &str = "instance Flag a where MissingClass a { tag = True }";
        let mut env = ElabEnv::new().expect("checked prelude");
        env.elaborate_decl_v1("class Flag A { tag : Bool }")
            .expect("existing head class");
        match env.elaborate_decl_v1(SOURCE) {
            Err(ElabError::UnboundName { name, span }) => {
                assert_eq!(name, "MissingClass");
                assert_eq!((span.start, span.end), (0, SOURCE.len()));
            }
            other => panic!("missing where class must refuse as UnboundName: {other:?}"),
        }
    }

    /// Promise class: durable owner-scope isolation invariant (33 §3.3/§4).
    /// MEASURED: an entry whose `ken example` fails returns Err and restores
    /// its previous root bindings, hidden-ID roster and locals exactly; the
    /// entry's completed scope differs from those prior bindings.
    /// CLAIMED: the Err path restores the measured `root_scope` bindings,
    /// hidden-ID roster and locals after a failed owner fence.
    /// THE GAP: `bindings` maps names to spellings. Equal root-scope maps do
    /// not establish restoration of flat `env.globals` or full name-resolution
    /// isolation; changes to `class_env` instances are also unmeasured. The
    /// Ok-path root-scope discriminator is the separate LC fenced-env test.
    #[test]
    fn failed_entry_example_restores_previous_root_scope() {
        const ENTRY: &str = "Core.Classes.LawfulClasses";
        let mut env = ElabEnv::new().expect("base environment");
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
        env.elaborate_module_from_roots(&[root], ENTRY)
            .expect("LawfulClasses owner must roots-load");
        let before_bindings = env.module_state.root_scope.bindings.clone();
        let before_private_ids = env.module_state.root_scope.private_ids.clone();
        let before_locals = env.module_state.root_scope.locals.clone();
        let owner = env
            .module_state
            .loaded_unit_scopes
            .get(ENTRY)
            .expect("owner scope");
        assert_ne!(
            owner.bindings, before_bindings,
            "the entry scope must actually differ from the prior root"
        );

        let bad_source = "```ken example\nconst item2a_bad : Nat = missing_item2a\n```\n";
        let bad_extraction = crate::literate::extract_ken_md(bad_source)
            .expect("the deliberately bad example must still be a valid fence");
        env.module_state
            .loaded_literate_units
            .insert(ENTRY.to_string(), (bad_source.to_string(), bad_extraction));
        let err = env
            .execute_loaded_entry_checked_fences(ENTRY)
            .expect_err("unresolved name must reject the checked entry example");
        assert!(
            matches!(err, ElabError::ParseError { ref msg, .. }
                if msg.contains("a 'ken example' block failed to elaborate")),
            "the fence, not loading, must cause the Err: {err:?}"
        );
        assert_eq!(env.module_state.root_scope.bindings, before_bindings);
        assert_eq!(env.module_state.root_scope.private_ids, before_private_ids);
        assert_eq!(env.module_state.root_scope.locals, before_locals);
    }

    /// Promise class: fail-closed identity admission. A missing roster entry
    /// must leave both namespaces untouched, and a present ID must remove
    /// ALL aliases while preserving the checked kernel constructor.
    #[test]
    fn private_roster_requires_every_name_and_sweeps_identity_aliases() {
        let env = ElabEnv::new().expect("checked environment");
        let id = env.globals["True"];
        let mut globals = env.globals.clone();
        globals.insert("OtherTrue".into(), id);
        let mut state = ModuleState::default();
        let err = state
            .hide_prelude_names(&mut globals, &["True", "MissingRosterName"])
            .expect_err("an incomplete private roster must be refused before changing state");
        assert!(matches!(err, ElabError::Internal(ref msg) if msg.contains("MissingRosterName")));
        assert!(state.private_ids.is_empty());
        assert_eq!(globals.get("True"), Some(&id));
        assert_eq!(globals.get("OtherTrue"), Some(&id));

        state
            .hide_prelude_names(&mut globals, &["True"])
            .expect("complete roster admitted");
        assert!(state.private_ids.contains(&id));
        assert!(state.root_scope.private_ids.contains(&id));
        assert!(!globals.values().any(|visible| *visible == id));
        assert!(env.env.constructor(id).is_some(), "hiding never changes the kernel family");
    }

    /// Promise class: identity gate. A checked selection carried by a scope
    /// cannot borrow a hidden ID even if the spelling has a live binding;
    /// changing only the ID to a public constructor must succeed.
    #[test]
    fn selected_private_identity_is_unbound_even_with_a_spelling_binding() {
        let env = ElabEnv::new().expect("checked environment");
        let mut scope = Scope::default();
        let hidden = env.prelude_env.private_fs_open_id;
        let visible = env.globals["True"];
        assert_ne!(hidden, visible);
        scope.private_ids.insert(hidden);
        scope.bindings.insert("alias".into(), "alias".into());
        scope.binding_ids.insert("alias".into(), hidden);
        let err = resolve_checked_ref(&scope, &HashMap::new(), "alias", &Span::zero())
            .expect_err("private checked identity must not be selected");
        assert!(matches!(err, ElabError::UnboundName { name, .. } if name == "alias"));
        scope.binding_ids.insert("alias".into(), visible);
        assert_eq!(
            resolve_checked_ref(&scope, &HashMap::new(), "alias", &Span::zero())
                .expect("the public constructor still resolves"),
            ("alias".into(), Some(visible))
        );
    }

    /// Promise class: durable invariant (spec 16 §1.4; 33 §3.3).
    ///
    /// MEASURED: the default Proved name denotes the kernel's fixed tt_id,
    /// which is absent from the assumption ledger; replacing that spelling
    /// with a distinct checked ID makes the strict roster refuse it.
    /// CLAIMED: only this fixed introduction may gain strict compiler-name
    /// admission, not arbitrary global names. THE GAP: the facade/import
    /// control in the Pair suite separately checks the selected identity.
    #[test]
    fn strict_proved_name_requires_exact_kernel_intro_identity() {
        let mut env = ElabEnv::new().expect("base environment");
        let proved = env.globals["Proved"];
        assert_eq!(proved, env.env.tt_id());
        let native: BTreeSet<_> = env.env.trusted_base().into_iter().collect();
        assert!(
            !native.contains(&proved),
            "fixed prelude tt adds no assumption"
        );
        assert!(env.module_state.strict_builtin_names.contains("Proved"));

        let other = env.globals["True"];
        assert_ne!(proved, other, "the control must move the identity");
        env.globals.insert("Proved".to_string(), other);
        match env
            .module_state
            .capture_strict_builtin_names(
                &env.env,
                &env.globals,
                &native,
                [
                    (env.prelude_env.get_fn_id, "state_get"),
                    (env.prelude_env.put_fn_id, "state_put"),
                    (env.prelude_env.run_state_id, "run_state"),
                ],
            )
        {
            Err(ElabError::Internal(message)) => {
                assert!(message.contains("Proved"), "wrong guard: {message}");
                assert!(message.contains("tt"), "must name fixed intro: {message}");
            }
            other => panic!("forged Proved identity must be refused: {other:?}"),
        }
    }

    /// Promise class: durable invariant (spec 16 §1.4; 33 §3.3).
    ///
    /// MEASURED: bare Proved declarations at roots, under public inline
    /// modules, and as data constructors collide with the installed binding
    /// before the kernel allocates an id, through file and roots entries.
    /// CLAIMED: source declarations cannot replace the fixed tt introduction.
    /// THE GAP: public-map mutation bypasses source prebinding and is checked
    /// independently by the strict-entry control below.
    #[test]
    fn proved_source_redeclarations_fail_at_prebind_without_global_allocation() {
        let mut baseline = ElabEnv::new().expect("base environment");
        let expected_next = baseline.env.fresh_id();
        for (label, source, strict) in [
            ("bare-file", "const Proved : Nat = Zero", false),
            (
                "nested-public-file",
                "module M { pub const Proved : Nat = Zero }",
                false,
            ),
            ("constructor-file", "data Token = Proved", false),
            ("bare-strict", "const Proved : Nat = Zero", true),
            (
                "nested-public-strict",
                "module M { pub const Proved : Nat = Zero }",
                true,
            ),
            ("constructor-strict", "data Token = Proved", true),
        ] {
            let mut env = ElabEnv::new().expect("base environment");
            let tt = env.env.tt_id();
            let result = if strict {
                let root = tempfile::tempdir().expect("temporary strict module root");
                fs::write(root.path().join("Entry.ken"), source).expect("write prebind-clash unit");
                env.elaborate_module_from_roots(&[root.path().to_path_buf()], "Entry")
            } else {
                env.elaborate_file(source)
            };
            match result {
                Err(ElabError::AmbiguousReference { name, sources, .. }) => {
                    assert_eq!(name, "Proved", "{label}");
                    assert!(sources.contains(&"<prelude>.Proved".to_string()), "{label}");
                    assert_eq!(sources.len(), 2, "{label}");
                }
                Err(other) => panic!("{label}: expected prebind clash, got {other:?}"),
                Ok(_) => panic!("{label}: source redefined fixed Proved"),
            }
            assert_eq!(env.globals["Proved"], tt, "{label}");
            assert_eq!(env.env.fresh_id(), expected_next, "{label}: allocated id");
        }

    }

    /// Promise class: durable invariant (spec 33, Strict built-in binders).
    /// A lexical Proved binder refuses at its parameter span, while a
    /// non-floor rename remains lawful.
    #[test]
    fn strict_local_proved_refuses_and_localproved_renames_lawfully() {
        let source = "fn keep (Proved : Nat) : Nat = Zero";
        let ast = crate::parser::parse_decls(source).expect("source parses");
        let binder_span = match &ast[0] {
            Decl::ViewDecl { params, .. } => params[0].span.clone(),
            other => panic!("expected function, got {other:?}"),
        };
        let root = tempfile::tempdir().expect("Strict source root");
        fs::write(root.path().join("Entry.ken"), source).expect("write Strict source");
        let mut strict = ElabEnv::new().expect("base environment");
        let error = strict
            .elaborate_module_from_roots(&[root.path().to_path_buf()], "Entry")
            .expect_err("Strict Proved binder must refuse");
        assert!(matches!(error,
            ElabError::BuiltinNameBinding { name, span }
            if name == "Proved" && span == binder_span));

        fs::write(
            root.path().join("Entry.ken"),
            "fn keep (LocalProved : Nat) : Nat = Zero",
        )
        .expect("write non-B renamed twin");
        ElabEnv::new()
            .unwrap()
            .elaborate_module_from_roots(&[root.path().to_path_buf()], "Entry")
            .expect("Strict non-B renamed twin must check");
    }

    /// Promise class: durable invariant (spec 16 §1.4; 33 §§3.2–3.3).
    ///
    /// MEASURED: a distinct checked, same-Top proof substituted into the
    /// public globals map is refused at every strict roots entry, both cold
    /// and with both units cached. No loader state changes on refusal.
    /// CLAIMED: neither a file facade nor a cache can launder a postcapture
    /// non-tt Proved into strict source. THE GAP: source declarations are
    /// blocked separately by the prebind-reservation test above.
    #[test]
    fn strict_roots_refuses_checked_same_top_proved_forgery_before_load_or_reuse() {
        let root = tempfile::tempdir().expect("temporary strict module root");
        fs::write(root.path().join("ProofTerms.ken"), "export Proved")
            .expect("write real proof facade");
        fs::write(
            root.path().join("Entry.ken"),
            "import ProofTerms (Proved)\n\
             theorem selected_intro : Eq Bool True True = Proved",
        )
        .expect("write strict consumer");
        let roots = [root.path().to_path_buf()];
        for reuse in [false, true] {
            let mut env = ElabEnv::new().expect("base environment");
            let trusted_before = env.env.trusted_base();
            env.elaborate_file("theorem alternate_intro : Top = Proved")
                .expect("distinct Top proof is checked, not postulated");
            assert_eq!(env.env.trusted_base(), trusted_before);
            let alternate = env.globals["alternate_intro"];
            let tt = env.env.tt_id();
            assert_ne!(alternate, tt);
            let (_, alternate_ty) = env.env.const_type(alternate).expect("checked proof type");
            assert_eq!(
                alternate_ty,
                ken_kernel::Term::const_(env.env.top_id(), vec![])
            );
            if reuse {
                env.elaborate_module_from_roots(&roots, "Entry")
                    .expect("unmodified real facade and consumer elaborate");
                assert_eq!(env.module_state.exports["ProofTerms"]["Proved"], "Proved");
                let (_, body) = env
                    .env
                    .transparent_body(env.globals["Entry.selected_intro"])
                    .expect("selected proof has a checked body");
                match body {
                    ken_kernel::Term::Const { id, .. } => assert_eq!(id, tt),
                    other => panic!("facade selected a non-tt body: {other:?}"),
                }
            }
            let loaded_before = env.module_state.loaded_units.clone();
            let roots_before = env.module_state.catalog_roots.clone();
            assert_eq!(
                env.globals.insert("Proved".to_string(), alternate),
                Some(tt)
            );
            match env.elaborate_module_from_roots(&roots, "Entry") {
                Err(ElabError::Internal(message)) => {
                    assert!(message.contains("Proved identity mismatch"), "{message}");
                    assert!(message.contains(&format!("{tt:?}")), "{message}");
                    assert!(message.contains(&format!("{alternate:?}")), "{message}");
                }
                Err(other) => panic!("reuse={reuse}: wrong refusal: {other:?}"),
                Ok(_) => panic!("reuse={reuse}: strict roots laundered non-tt Proved"),
            }
            assert_eq!(env.globals["Proved"], alternate, "must not heal caller map");
            assert_eq!(env.module_state.loaded_units, loaded_before);
            assert_eq!(env.module_state.catalog_roots, roots_before);
        }

        let mut missing = ElabEnv::new().expect("base environment");
        missing.globals.remove("Proved");
        match missing.elaborate_module_from_roots(&roots, "Entry") {
            Err(ElabError::Internal(message)) => {
                assert!(message.contains("Proved identity mismatch"), "{message}");
                assert!(message.contains("None"), "missing identity: {message}");
            }
            Err(other) => panic!("missing Proved must fail at identity gate: {other:?}"),
            Ok(_) => panic!("missing Proved passed strict roots entry"),
        }
        assert!(missing.module_state.catalog_roots.is_empty());
        assert!(missing.module_state.loaded_units.is_empty());
    }

    #[derive(Debug, PartialEq, Eq)]
    enum OwnedNamespaceEffect {
        TopLevelName {
            name: String,
            span: Span,
        },
        ConstructorNames {
            parent: String,
            parent_span: Span,
            constructors: Vec<(String, Span)>,
        },
        LawDerivedNames {
            law: String,
            fields: Vec<String>,
            span: Span,
        },
        QualifiedIdentity {
            subject: String,
            proof_name: String,
            span: Span,
        },
        ReferenceWithSynthesizedDictionary {
            class_name: String,
            head_name: String,
            span: Span,
        },
        ReferenceOnly,
        NoBinding,
    }

    fn owned_namespace_effect(decl: &Decl) -> OwnedNamespaceEffect {
        match decl_namespace_effect(decl) {
            DeclNamespaceEffect::TopLevelName { name, span } => {
                OwnedNamespaceEffect::TopLevelName {
                    name: name.to_string(),
                    span: span.clone(),
                }
            }
            DeclNamespaceEffect::ConstructorNames {
                parent,
                parent_span,
                constructors,
            } => {
                let constructors = match constructors {
                    ConstructorNameSource::Simple(constructors) => constructors
                        .iter()
                        .map(|constructor| (constructor.name.clone(), constructor.span.clone()))
                        .collect(),
                    ConstructorNameSource::Explicit(constructors) => constructors
                        .iter()
                        .map(|constructor| match constructor {
                            ExplicitDataCtor::Simple(constructor) => {
                                (constructor.name.clone(), constructor.span.clone())
                            }
                            ExplicitDataCtor::Signature { name, span, .. } => {
                                (name.clone(), span.clone())
                            }
                        })
                        .collect(),
                };
                OwnedNamespaceEffect::ConstructorNames {
                    parent: parent.to_string(),
                    parent_span: parent_span.clone(),
                    constructors,
                }
            }
            DeclNamespaceEffect::LawDerivedNames { law, fields, span } => {
                OwnedNamespaceEffect::LawDerivedNames {
                    law: law.to_string(),
                    fields: fields.iter().map(|(name, _)| name.clone()).collect(),
                    span: span.clone(),
                }
            }
            DeclNamespaceEffect::QualifiedIdentity {
                subject,
                proof_name,
                span,
            } => OwnedNamespaceEffect::QualifiedIdentity {
                subject: subject.to_string(),
                proof_name: proof_name.to_string(),
                span: span.clone(),
            },
            DeclNamespaceEffect::ReferenceWithSynthesizedDictionary {
                class_name,
                head_name,
                span,
            } => OwnedNamespaceEffect::ReferenceWithSynthesizedDictionary {
                class_name: class_name.to_string(),
                head_name: head_name.to_string(),
                span: span.clone(),
            },
            DeclNamespaceEffect::ReferenceOnly => OwnedNamespaceEffect::ReferenceOnly,
            DeclNamespaceEffect::NoBinding => OwnedNamespaceEffect::NoBinding,
        }
    }

    /// Promise class: durable invariant.
    ///
    /// MEASURED: an ambient local and a qualified import that resolve to one
    /// `GlobalId` leave the private binding table byte-for-byte unchanged.
    /// CLAIMED: importing a second route to one declaration is a no-op. THE
    /// GAP: the distinct-identity control below proves this is identity
    /// equality rather than an unconditional local-name escape.
    #[test]
    fn ambient_local_import_of_same_identity_is_a_binding_noop() {
        let shared = GlobalId(90_001);
        let globals = HashMap::from([
            ("Owner.item".to_string(), shared),
            ("Provider.item".to_string(), shared),
        ]);
        let mut scope = Scope::default();
        scope
            .bind_local("item", "Owner.item", &Span::new(0, 4))
            .expect("the local producer installs both local and canonical binding state");
        let before = scope.bindings.clone();
        assert_eq!(before.get("item").map(String::as_str), Some("Owner.item"));

        scope
            .bind_import(&globals, "item", "Provider.item", shared, &Span::new(10, 20))
            .expect("two routes to one resolved identity must be idempotent");

        assert_eq!(
            scope.bindings, before,
            "the identity escape must not install or replace the canonical local binding"
        );
    }

    /// Promise class: durable invariant.
    ///
    /// MEASURED: the same ambient-local shape with two distinct `GlobalId`s
    /// returns the exact ambiguity variant and reports the canonical local
    /// source beside the qualified source. CLAIMED: the escape cannot admit a real
    /// collision. THE GAP: both ids are asserted distinct before the refusal.
    #[test]
    fn ambient_local_import_of_distinct_identity_refuses_with_honest_sources() {
        let local_id = GlobalId(90_001);
        let imported_id = GlobalId(90_002);
        assert_ne!(
            local_id, imported_id,
            "the refusal fixture must be non-degenerate"
        );
        let globals = HashMap::from([
            ("Owner.item".to_string(), local_id),
            ("Provider.item".to_string(), imported_id),
        ]);
        let mut scope = Scope::default();
        scope
            .bind_local("item", "Owner.item", &Span::new(0, 4))
            .expect("the local producer installs both local and canonical binding state");

        match scope.bind_import(&globals, "item", "Provider.item", imported_id, &Span::new(10, 20)) {
            Err(ElabError::AmbiguousReference { name, sources, .. }) => {
                assert_eq!(name, "item");
                assert_eq!(
                    sources,
                    vec!["Owner.item".to_string(), "Provider.item".to_string()],
                    "the canonical local source must replace the old bare-name fallback"
                );
            }
            other => panic!("distinct identities must remain ambiguous, got {other:?}"),
        }
    }

    /// Promise class: durable invariant (spec 33 §3.3).
    ///
    /// MEASURED: the file import and a newly declared inline local use the
    /// same canonical spelling but different checked identities. Their
    /// collision refuses in both textual orders, including when `x` is not
    /// used. Isolated local and import controls both resolve to the intended
    /// checked ID. CLAIMED: a distinct-path local B.x cannot coalesce with
    /// imported A.x, even if globals["B.x"] holds the checked A.x decoy.
    /// THE GAP: the same-ID control keeps true repeated routes idempotent.
    #[test]
    fn current_local_refuses_stale_same_spelling_import_in_either_order() {
        let prepared = || {
            let root = inline_owner_root("pub const x : Nat = Zero\n");
            fs::write(root.path().join("P.ken"), "export A (x)\n")
                .expect("write file facade");
            let mut env = ElabEnv::new().expect("base environment");
            env.elaborate_module_from_roots(&[root.path().to_path_buf()], "P")
                .expect("load checked file provider and facade");
            let file_id = env.module_state.file_export_ids["A"]["A"]["x"];
            assert_eq!(env.globals["A.x"], file_id);
            (env, root, file_id)
        };

        let (mut local, _root, file_id) = prepared();
        local
            .elaborate_file("module B { const x : Nat = Suc Zero const y : Nat = x }")
            .expect("distinct-path local-only source checks");
        let local_id = local.globals["B.x"];
        assert_ne!(
            file_id, local_id,
            "distinct-path local mints another identity"
        );
        match local.env.lookup(local.globals["B.y"]) {
            Some(ken_kernel::Decl::Transparent { body, .. }) => {
                assert!(matches!(body, ken_kernel::Term::Const { id, .. } if *id == local_id));
            }
            other => panic!("local-only y must select its local x: {other:?}"),
        }

        let (mut imported, _root, imported_id) = prepared();
        imported
            .elaborate_file("module B { import P (x) const y : Nat = x }")
            .expect("import-only distinct-path source checks");
        match imported.env.lookup(imported.globals["B.y"]) {
            Some(ken_kernel::Decl::Transparent { body, .. }) => {
                assert!(matches!(body, ken_kernel::Term::Const { id, .. } if *id == imported_id));
            }
            other => panic!("import-only y must select the file x: {other:?}"),
        }

        for source in [
            "module B { import P (x) const x : Nat = Suc Zero const y : Nat = Zero }",
            "module B { const x : Nat = Suc Zero import P (x) const y : Nat = Zero }",
        ] {
            let (mut env, _root, selected_id) = prepared();
            assert_eq!(env.globals["A.x"], selected_id);
            assert_eq!(env.globals.insert("B.x".into(), selected_id), None);
            match env.elaborate_file(source) {
                Err(ElabError::AmbiguousReference { name, sources, .. }) => {
                    assert_eq!(name, "x");
                    assert_eq!(sources.len(), 2);
                    assert!(
                        sources.iter().any(|source| source.contains("B.x")),
                        "local identity must be attributed to B: {sources:?}"
                    );
                    assert!(
                        sources.iter().any(|source| source.contains("A.x")),
                        "file identity must be attributed to A: {sources:?}"
                    );
                    assert_eq!(selected_id, file_id, "file provider stays stable");
                }
                other => panic!("a current local cannot coalesce with stale file ID: {other:?}"),
            }
        }
    }

    /// Promise class: durable invariant (spec 33 §3.3).
    ///
    /// MEASURED: after a current local is checked, an earlier inline child
    /// re-exporting that exact ID may be imported back under the same bare
    /// name. A canonical-spelling comparison alone is not the positive; the
    /// checked export ID, local ID, and use in `y` must all coincide.
    #[test]
    fn checked_current_local_and_its_inline_reexport_are_one_identity() {
        let mut env = ElabEnv::new().expect("base environment");
        env.elaborate_file(
            "const x : Nat = Zero module Provider { export x } import Provider (x) const y : Nat = x",
        ).expect("re-importing the local's exact checked ID is idempotent");
        let local_id = env.globals["x"];
        assert_eq!(env.module_state.export_provenance["Provider"].member_ids["Provider"]["x"], local_id);
        match env.env.lookup(env.globals["y"]) {
            Some(ken_kernel::Decl::Transparent { body, .. }) => {
                assert!(matches!(body, ken_kernel::Term::Const { id, .. } if *id == local_id));
            }
            other => panic!("re-imported y must select the same checked x: {other:?}"),
        }
    }

    /// Promise class: durable invariant (spec 33 §3.3, 39 §6.1).
    ///
    /// MEASURED: Owner's imported dictionary and B's local generated
    /// dictionary bind the same bare name, while globals at B's pending key
    /// holds Owner's checked ID. Both orders refuse ambiguous imports.
    /// CLAIMED: a pending synthesized producer cannot borrow ambient identity.
    /// THE GAP: the derive test below covers the other synthesis producer.
    #[test]
    fn generated_instance_import_refuses_stale_provider_in_either_order() {
        let prepared = || {
            let root = tempfile::tempdir().expect("temporary root");
            fs::write(root.path().join("Owner.ken"),
                "pub class C a { marker : Bool }\ninstance C Nat { marker = True }\n",
            ).expect("write file instance");
            fs::write(root.path().join("P.ken"),
                "export Owner (C, C_instance_Nat)\n",
            ).expect("write file facade");
            let mut env = ElabEnv::new().expect("base environment");
            env.elaborate_module_from_roots(&[root.path().to_path_buf()], "P")
                .expect("file provider and facade check");
            let id = env.globals["Owner.C_instance_Nat"];
            (env, root, id)
        };
        let (mut imported, _root, file_id) = prepared();
        imported
            .elaborate_file(
                "module B { import P (C, C_instance_Nat) const chosen : C Nat = C_instance_Nat }",
            )
            .expect("file dictionary is an independently usable import");
        assert!(matches!(imported.env.lookup(imported.globals["B.chosen"]),
            Some(ken_kernel::Decl::Transparent { body: ken_kernel::Term::Const { id, .. }, .. })
                if *id == file_id));

        let (mut local, _root, old_id) = prepared();
        local.elaborate_file(
            "module B { class C a { marker : Nat } instance C Nat { marker = Zero } const chosen : C Nat = C_instance_Nat }",
        ).expect("distinct-path class and instance check without import");
        let local_id = local.globals["B.C_instance_Nat"];
        assert_ne!(old_id, local_id);
        assert!(matches!(local.env.lookup(local.globals["B.chosen"]),
            Some(ken_kernel::Decl::Transparent { body: ken_kernel::Term::Const { id, .. }, .. })
                if *id == local_id));

        for source in [
            "module B { import P (C_instance_Nat) class C a { marker : Nat } instance C Nat { marker = Zero } }",
            "module B { class C a { marker : Nat } instance C Nat { marker = Zero } import P (C_instance_Nat) }",
        ] {
            let (mut env, _root, selected_id) = prepared();
            assert_eq!(
                env.globals.insert("B.C_instance_Nat".into(), selected_id),
                None
            );
            let result = env.elaborate_file(source);
            assert!(matches!(result, Err(ElabError::AmbiguousReference { ref name, .. })
                if name == "C_instance_Nat"),
                "distinct file and pending local dictionaries must conflict: {result:?}");
            assert_eq!(selected_id, old_id, "file provider must be stable across fixtures");
        }
    }

    /// Promise class: durable invariant (spec 33 §3.3, 5.6).
    ///
    /// MEASURED: B's derived prebind cannot coalesce with Owner's file
    /// dictionary despite a checked Owner ID planted at B's pending key.
    /// Both orders reject; isolated local and imported derivations work.
    #[test]
    fn generated_derive_import_refuses_stale_provider_in_either_order() {
        let prepared = || {
            let root = tempfile::tempdir().expect("temporary root");
            fs::write(root.path().join("Owner.ken"),
                "pub class Marker a { }\npub data Head = MkHead\nderive Marker for Head\n",
            ).expect("write file derive");
            fs::write(root.path().join("P.ken"),
                "export Owner (Marker, Head, Marker_instance_Head)\n",
            ).expect("write derived facade");
            let mut env = ElabEnv::new().expect("base environment");
            env.elaborate_module_from_roots(&[root.path().to_path_buf()], "P")
                .expect("file derived provider and facade check");
            let id = env.globals["Owner.Marker_instance_Owner.Head"];
            (env, root, id)
        };
        let (mut imported, _root, file_id) = prepared();
        imported.elaborate_file(
            "module B { import P (Marker, Head, Marker_instance_Head) theorem chosen : Marker Head = Marker_instance_Head }",
        ).expect("file derive is an independently usable import");
        assert!(matches!(imported.env.lookup(imported.globals["B.chosen"]),
            Some(ken_kernel::Decl::Transparent { body: ken_kernel::Term::Const { id, .. }, .. })
                if *id == file_id));

        let (mut local, _root, old_id) = prepared();
        local.elaborate_file(
            "module B { class Marker a { } data Head = MkLocalHead derive Marker for Head theorem chosen : Marker Head = Marker_instance_Head }",
        ).expect("local-only derived dictionary checks");
        let local_id = local.globals["B.Marker_instance_B.Head"];
        assert_ne!(old_id, local_id);
        assert!(matches!(local.env.lookup(local.globals["B.chosen"]),
            Some(ken_kernel::Decl::Transparent { body: ken_kernel::Term::Const { id, .. }, .. })
                if *id == local_id));

        for source in [
            "module B { import P (Marker_instance_Head) class Marker a { } data Head = MkLocalHead derive Marker for Head }",
            "module B { class Marker a { } data Head = MkLocalHead derive Marker for Head import P (Marker_instance_Head) }",
        ] {
            let (mut env, _root, selected_id) = prepared();
            assert_eq!(
                env.globals
                    .insert("B.Marker_instance_B.Head".into(), selected_id),
                None
            );
            let result = env.elaborate_file(source);
            assert!(matches!(result, Err(ElabError::AmbiguousReference { ref name, .. })
                if name == "Marker_instance_Head"),
                "distinct derived owners must conflict: {result:?}");
            assert_eq!(selected_id, old_id);
        }
    }

    /// Promise class: durable invariant (spec 33 §3.3).
    ///
    /// MEASURED: a generated instance checked earlier in this unit can be
    /// exported through an inline facade and re-imported by that same ID.
    /// This checks the synthesis producer installs, not only invalidates,
    /// its local ID before a later import.
    #[test]
    fn generated_instance_same_checked_identity_reimport_is_idempotent() {
        let mut env = ElabEnv::new().expect("base environment");
        env.elaborate_file(
            "class C a { } instance C Nat { } module Provider { export C_instance_Nat } import Provider (C_instance_Nat)",
        ).expect("same checked synthesized dictionary has two lawful routes");
        let id = env.globals["C_instance_Nat"];
        assert_eq!(env.module_state.export_provenance["Provider"].member_ids["Provider"]["C_instance_Nat"], id);
    }

    fn env_with_ambient_item_and_facade() -> (ElabEnv, GlobalId) {
        let mut env = ElabEnv::new().expect("base environment");
        env.elaborate_file(
            "const item : Nat = Zero \
             module Provider { export item }",
        )
        .expect("establish an ambient local and a facade route to its identity");
        let item = env.globals["item"];
        assert_eq!(
            env.module_state
                .root_scope
                .bindings
                .get("item")
                .map(String::as_str),
            Some("item")
        );
        assert_eq!(
            env.module_state.exports["Provider"]
                .get("item")
                .map(String::as_str),
            Some("item")
        );
        (env, item)
    }

    /// Promise class: durable invariant.
    ///
    /// MEASURED: an actual `.ken` selective import reaches `apply_import`,
    /// accepts a facade route to the ambient local's existing `GlobalId`, and
    /// preserves the complete root binding table. CLAIMED: the identity escape
    /// is reachable through its production caller. THE GAP: the replay and
    /// source-order variants below drive the two other ordered-pass shapes.
    #[test]
    fn apply_import_accepts_an_ambient_local_at_the_same_identity() {
        let (mut env, item) = env_with_ambient_item_and_facade();
        let before = env.module_state.root_scope.bindings.clone();

        env.elaborate_file("import Provider (item)")
            .expect("the second route to the ambient identity must elaborate");

        assert_eq!(env.globals["item"], item);
        assert_eq!(
            env.module_state.root_scope.bindings, before,
            "apply_import must leave the ambient binding table unchanged"
        );
    }

    /// Promise class: durable invariant.
    ///
    /// MEASURED: adding an instance makes the prebinding synthesis replay run,
    /// and the same-identity import still elaborates before the dictionary is
    /// produced. CLAIMED: replay reaches the identity escape without turning a
    /// no-op import into an ambiguity. THE GAP: the dictionary-presence check
    /// proves the fixture did not return before instance elaboration.
    #[test]
    fn apply_import_accepts_the_same_identity_during_instance_replay() {
        let (mut env, item) = env_with_ambient_item_and_facade();
        let before_item_binding = env.module_state.root_scope.bindings["item"].clone();

        env.elaborate_file(
            "class Marker a {} \
             import Provider (item) \
             instance Marker Nat {}",
        )
        .expect("synthesis replay and ordered import both accept the same identity");

        assert_eq!(env.globals["item"], item);
        assert_eq!(
            env.module_state.root_scope.bindings["item"],
            before_item_binding
        );
        assert!(
            env.globals.contains_key("Marker_instance_Nat"),
            "the instance must elaborate after the replayed import"
        );
    }

    /// Promise class: durable invariant (spec 33 §3.3).
    ///
    /// MEASURED: an ambient facade and the prior local have one checked ID,
    /// but the newly prebound local has none until admission. Importing the
    /// old identity above that new local is ambiguous before any new ID is
    /// minted. CLAIMED: a previously lawful ambient route cannot certify a
    /// future declaration by equality with stale globals. THE GAP: the
    /// import-only and checked-local same-ID controls above remain positive.
    #[test]
    fn apply_import_rejects_stale_ambient_identity_above_current_local() {
        let (mut env, item_before) = env_with_ambient_item_and_facade();

        let result = env.elaborate_file(
            "import Provider (item) \
             const item : Nat = Zero",
        );
        assert!(matches!(result, Err(ElabError::AmbiguousReference { ref name, .. })
            if name == "item"), "new local must not coalesce with ambient provider: {result:?}");
        assert_eq!(env.globals["item"], item_before,
            "import-before-local must reject without minting the local");
    }

    /// Promise class: normative compatibility vector.
    ///
    /// MEASURED: the actual private resolver export table after roots-loading
    /// the catalog package. CLAIMED: PriorityQueue has exactly its specified
    /// six-name public API, including every direct export and re-export. THE
    /// GAP: integration tests separately prove those identities are usable and
    /// the selected private names refuse at the client boundary.
    #[cfg(all(test, feature = "catalog-unit-tests"))]
    #[test]
    fn priority_queue_actual_export_table_is_exactly_the_six_name_api() {
        let mut env = ElabEnv::new().expect("base environment");
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
        env.elaborate_module_from_roots(&[root], "Data.Collections.PriorityQueue")
            .expect("PriorityQueue must elaborate from its catalog roots");
        let exports = env
            .module_state
            .exports
            .get("Data.Collections.PriorityQueue")
            .expect("loaded module must have its actual resolver export table");
        let observed = exports.keys().map(String::as_str).collect::<BTreeSet<_>>();
        assert_eq!(
            observed,
            BTreeSet::from([
                "PriorityQueue",
                "empty",
                "find_min",
                "insert",
                "merge",
                "pop_min",
            ])
        );
    }

    /// Promise class: durable invariant.
    ///
    /// MEASURED: a real facade module's private export table records a renamed
    /// re-export under its public alias. CLAIMED: the owner-local closure seam
    /// observes renamed re-exports rather than only direct declarations or
    /// original spellings. THE GAP: the catalog assertion above applies that
    /// seam to PriorityQueue's authoritative package.
    #[test]
    fn actual_export_table_includes_renamed_reexports() {
        let root = tempfile::tempdir().expect("temporary module root");
        fs::write(
            root.path().join("ExportSource.ken"),
            "pub const original : Nat = Zero\n",
        )
        .expect("write export source");
        fs::write(
            root.path().join("RenamedFacade.ken"),
            "export ExportSource (original as renamed)\n",
        )
        .expect("write renamed facade");

        let mut env = ElabEnv::new().expect("base environment");
        env.elaborate_module_from_roots(&[root.path().to_path_buf()], "RenamedFacade")
            .expect("renamed facade must elaborate");
        let exports = env
            .module_state
            .exports
            .get("RenamedFacade")
            .expect("loaded facade must have its actual resolver export table");
        assert_eq!(
            exports.keys().map(String::as_str).collect::<BTreeSet<_>>(),
            BTreeSet::from(["renamed"])
        );
    }

    fn inline_owner_root(source: &str) -> tempfile::TempDir {
        let root = tempfile::tempdir().expect("temporary module root");
        fs::write(root.path().join("A.ken"), source).expect("write inline owner unit");
        root
    }

    // A foreign claim must refuse before the rejected unit publishes any
    // checked declaration or interface, not just produce the right error.
    fn assert_owner_clash_without_writes<T>(
        env: &mut ElabEnv,
        path: &str,
        attempt: impl FnOnce(&mut ElabEnv) -> Result<T, ElabError>,
    ) {
        let before_env = env.env.clone();
        let before_globals = env.globals.clone();
        let before_exports = env.module_state.exports.clone();
        let before_owners = env.module_state.module_path_owners.clone();
        let before_provenance = env
            .module_state
            .export_provenance
            .iter()
            .map(|(path, value)| (path.clone(), value.member_ids.clone()))
            .collect::<HashMap<_, _>>();
        let before_loaded = env.loaded_module_count();
        let error = match attempt(env) {
            Ok(_) => panic!("foreign unit wrongly claimed module {path}"),
            Err(error) => error,
        };
        match error {
            ElabError::ModuleOwnerClash {
                path: refused,
                owner,
                claimant,
                ..
            } => {
                assert_eq!(refused, path);
                assert_ne!(owner, claimant);
            }
            other => panic!("wrong refusal for foreign module {path}: {other:?}"),
        }
        assert_eq!(
            env.env, before_env,
            "rejected unit changed checked declarations"
        );
        assert_eq!(env.globals, before_globals, "rejected unit changed globals");
        assert_eq!(
            env.module_state.exports, before_exports,
            "rejected unit changed exports"
        );
        assert_eq!(env.module_state.module_path_owners, before_owners);
        assert_eq!(
            env.module_state
                .export_provenance
                .iter()
                .map(|(path, value)| (path.clone(), value.member_ids.clone()))
                .collect::<HashMap<_, _>>(),
            before_provenance,
            "rejected unit changed export provenance"
        );
        assert_eq!(env.loaded_module_count(), before_loaded);
    }

    /// Promise class: durable invariant (33 §3.1, D6).
    /// MEASURED: independent units cannot claim P in either order, despite
    /// disjoint members, and the second unit installs no checked declarations,
    /// globals, exports or provenance. Distinct R and strict child P.Q accept.
    /// CLAIMED: module ownership is exact-path and success-only, not a member
    /// collision or a mutable global spelling. THE GAP: the session test
    /// separately pins per-call identity; the space-operation test pins a
    /// failed file that must never reserve its path.
    #[test]
    fn foreign_inline_path_owner_clashes_in_both_orders_without_writes() {
        let root = tempfile::tempdir().expect("temporary module root");
        fs::write(
            root.path().join("P.ken"),
            "pub const file_only : Nat = Zero\n",
        )
        .expect("write file unit");
        let roots = [root.path().to_path_buf()];
        for file_first in [true, false] {
            let mut env = ElabEnv::new().expect("base environment");
            let inline = "module P { pub const inline_only : Nat = Suc Zero }";
            if file_first {
                env.elaborate_module_from_roots(&roots, "P")
                    .expect("first file owner");
            } else {
                env.elaborate_file(inline).expect("first in-memory owner");
            }
            let before_env = env.env.clone();
            let before_globals = env.globals.clone();
            let before_exports = env.module_state.exports.clone();
            let before_owners = env.module_state.module_path_owners.clone();
            let before_provenance = env
                .module_state
                .export_provenance
                .iter()
                .map(|(path, value)| (path.clone(), value.member_ids.clone()))
                .collect::<HashMap<_, _>>();
            let before_loaded = env.loaded_module_count();
            let err = if file_first {
                env.elaborate_file(inline)
                    .expect_err("foreign inline claim")
            } else {
                env.elaborate_module_from_roots(&roots, "P")
                    .expect_err("foreign file claim")
            };
            assert!(
                matches!(
                    err,
                    ElabError::ModuleOwnerClash { ref path, ref owner, ref claimant, .. }
                        if path == "P"
                            && if file_first {
                                owner == "file P" && claimant.starts_with("in-memory unit ")
                            } else {
                                owner.starts_with("in-memory unit ") && claimant == "file P"
                            }
                ),
                "wrong owner-clash boundary: {err:?}"
            );
            assert_eq!(
                env.env, before_env,
                "no checked declaration from rejected unit"
            );
            assert_eq!(env.globals, before_globals, "no foreign global binding");
            assert_eq!(
                env.module_state.exports, before_exports,
                "no foreign interface"
            );
            assert_eq!(env.module_state.module_path_owners, before_owners);
            assert_eq!(
                env.module_state
                    .export_provenance
                    .iter()
                    .map(|(path, value)| (path.clone(), value.member_ids.clone()))
                    .collect::<HashMap<_, _>>(),
                before_provenance,
                "no foreign interface provenance"
            );
            assert_eq!(env.loaded_module_count(), before_loaded);
        }

        let mut control = ElabEnv::new().expect("base environment");
        control
            .elaborate_module_from_roots(&roots, "P")
            .expect("file P");
        let file_id = control.globals["P.file_only"];
        control
            .elaborate_file("module R { pub const other : Nat = Suc Zero }")
            .expect("distinct path R");
        control
            .elaborate_file("module P.Q { pub const child : Nat = Suc Zero }")
            .expect("strict child P.Q");
        assert_eq!(control.globals["P.file_only"], file_id);
        assert!(control.globals.contains_key("R.other"));
        assert!(control.globals.contains_key("P.Q.child"));
    }

    /// Promise class: durable invariant (33 §3.1, AC-0 §6).
    /// MEASURED: two separate session calls claiming P refuse on the second
    /// call, while P then R accepts. CLAIMED: a session entry is a unit even
    /// though flat declarations retain their REPL redefinition policy.
    /// THE GAP: the two calls must use the real session route, not direct file
    /// elaboration or a hand-constructed unit-ownership table.
    #[test]
    fn session_entries_claim_distinct_inline_module_owners() {
        let mut env = ElabEnv::new().expect("base environment");
        env.elaborate_session_decl_results_v1("module P { pub const first : Nat = Zero }")
            .expect("first session owner P");
        let before = env.env.clone();
        let err = env
            .elaborate_session_decl_results_v1("module P { pub const second : Nat = Suc Zero }")
            .expect_err("second session entry cannot claim P");
        assert!(
            matches!(err, ElabError::ModuleOwnerClash { ref path, ref owner, ref claimant, .. }
            if path == "P" && owner.starts_with("in-memory unit ")
                && claimant.starts_with("in-memory unit ") && owner != claimant),
            "wrong session owner-clash boundary: {err:?}"
        );
        assert_eq!(env.env, before);
        assert!(!env.globals.contains_key("P.second"));

        let mut control = ElabEnv::new().expect("base environment");
        control
            .elaborate_session_decl_results_v1("module P { pub const first : Nat = Zero }")
            .expect("session P");
        control
            .elaborate_session_decl_results_v1("module R { pub const second : Nat = Suc Zero }")
            .expect("independent session R");
        assert!(control.globals.contains_key("R.second"));
    }

    const INLINE_OWNER: &str = "module N {\n\
         pub const x : Nat = Zero\n\
         const s : Nat = Suc Zero\n\
         const inside : Nat = s\n\
         }\n\
         pub const top : Nat = Zero\n";

    /// Promise class: durable invariant (spec 33 §§3.1–3.3).
    ///
    /// MEASURED: the roots loader admits A's own `A.N.x` and the inline
    /// sibling P's `import N` / `N.x`, without loading a decoy `N.ken`.
    /// CLAIMED: declaration provenance, not a discoverable file or ambient
    /// exports, grants the public child name. THE GAP: the B-unit negatives
    /// below exclude the alternative of simply opening all loaded children.
    #[test]
    fn inline_child_owner_and_sibling_import_use_declaration_provenance() {
        let root = inline_owner_root(
            "module N { pub const x : Nat = Zero\n\
             const s : Nat = Suc Zero\n\
             const inside : Nat = s }\n\
             const own : Nat = A.N.x\n\
             module P { import N\npub const sibling : Nat = N.x }\n\
             pub const top : Nat = Zero\n",
        );
        fs::write(root.path().join("N.ken"), "pub const x : Nat = Suc Zero\n")
            .expect("write a distinct file-backed decoy N");
        let mut env = ElabEnv::new().expect("base environment");
        let trust_before = env.env.trusted_base();
        env.elaborate_module_from_roots(&[root.path().to_path_buf()], "A")
            .expect("owner and inline sibling must use A.N.x");
        for name in ["A.N.x", "A.N.inside", "A.own", "A.P.sibling"] {
            assert!(env.globals.contains_key(name), "missing checked {name}");
        }
        assert!(
            !env.module_state.loaded_units.contains_key("N"),
            "inline N must not load the distinct N.ken"
        );
        assert_eq!(env.env.trusted_base(), trust_before);
    }

    /// Promise class: durable invariant (spec 33 §§3.1–3.2).
    ///
    /// MEASURED: a `Data.Foo` file unit's bare `import N` resolves the actual
    /// file `N.ken` even after a separate inline `Data.N` has been elaborated;
    /// both cold and preloaded N cases retain N.x's exact GlobalId in the body.
    /// CLAIMED: a loaded unit's lexical ancestor walk stops at that unit root,
    /// never capturing a similarly spelled child of the `Data` namespace.
    /// THE GAP: the existing inline-owner/sibling controls show that clipping
    /// the file walk does not forbid genuine same-unit inline children.
    #[test]
    fn file_unit_import_cannot_capture_external_inline_ancestor() {
        let root = tempfile::tempdir().expect("temporary module root");
        fs::create_dir_all(root.path().join("Data")).expect("create file-unit directory");
        fs::write(root.path().join("N.ken"), "pub const x : Nat = Suc Zero\n")
            .expect("write file-backed N");
        fs::write(
            root.path().join("Data/Foo.ken"),
            "import N\npub const observed : Nat = N.x\n",
        )
        .expect("write Data.Foo file unit");
        fs::write(
            root.path().join("Data/Owned.ken"),
            "module N { pub const x : Nat = Zero }\n\
             module P { import N\npub const selected : Nat = N.x }\n",
        )
        .expect("write actual same-unit inline sibling");
        let roots = [root.path().to_path_buf()];
        for preload_n in [false, true] {
            let mut env = ElabEnv::new().expect("base environment");
            env.elaborate_file("module Data { module N { pub const x : Nat = Zero } }")
                .expect("separate inline Data.N");
            if preload_n {
                env.elaborate_module_from_roots(&roots, "N")
                    .expect("preload the distinct file-backed N");
            }
            env.elaborate_module_from_roots(&roots, "Data.Foo")
                .expect("Data.Foo must import the file-backed N");
            assert!(env.module_state.loaded_units.contains_key("N"));
            assert_ne!(env.globals["N.x"], env.globals["Data.N.x"]);
            let (_, body) = env
                .env
                .transparent_body(env.globals["Data.Foo.observed"])
                .expect("observed is transparent");
            match body {
                ken_kernel::Term::Const { id, .. } => assert_eq!(id, env.globals["N.x"]),
                other => panic!("observed must reference N.x, got {other:?}"),
            }
            env.elaborate_module_from_roots(&roots, "Data.Owned")
                .expect("same-unit sibling import must remain relative");
            let (_, sibling_body) = env
                .env
                .transparent_body(env.globals["Data.Owned.P.selected"])
                .expect("sibling selector is transparent");
            assert_ne!(env.globals["Data.Owned.N.x"], env.globals["N.x"]);
            match sibling_body {
                ken_kernel::Term::Const { id, .. } => {
                    assert_eq!(id, env.globals["Data.Owned.N.x"])
                }
                other => panic!("same-unit sibling must reference its own N.x, got {other:?}"),
            }
        }
    }

    /// Promise class: durable invariant (spec 33 §§3.1–3.2).
    ///
    /// MEASURED: a previously elaborated inline `Data.Foo.N` cannot satisfy
    /// the later loaded `Data/Foo.ken` unit's bare `import N` at its own root;
    /// cold and preloaded N orders both select the file-backed N.x identity.
    /// CLAIMED: even a same-spelling root edge belongs to its declaring unit,
    /// not a later file with the same qualified name. THE GAP: the positive
    /// file-owned N case below establishes that a legitimate root child works.
    #[test]
    fn file_unit_root_import_requires_its_own_inline_declaration() {
        let root = tempfile::tempdir().expect("temporary module root");
        fs::create_dir_all(root.path().join("Data")).expect("create file-unit directory");
        fs::write(root.path().join("N.ken"), "pub const x : Nat = Suc Zero\n")
            .expect("write file-backed N");
        fs::write(
            root.path().join("Data/Foo.ken"),
            "import N\npub const observed : Nat = N.x\n",
        )
        .expect("write loaded Data.Foo unit");
        let roots = [root.path().to_path_buf()];
        for preload_n in [false, true] {
            let mut env = ElabEnv::new().expect("base environment");
            env.elaborate_file("module Data.Foo.N { pub const x : Nat = Zero }")
                .expect("separately declared strict child Data.Foo.N");
            if preload_n {
                env.elaborate_module_from_roots(&roots, "N")
                    .expect("preload actual file-backed N");
            }
            env.elaborate_module_from_roots(&roots, "Data.Foo")
                .expect("load the real Data/Foo.ken despite earlier inline name");
            assert!(env.module_state.loaded_units.contains_key("N"));
            assert_ne!(env.globals["Data.Foo.N.x"], env.globals["N.x"]);
            let (_, body) = env
                .env
                .transparent_body(env.globals["Data.Foo.observed"])
                .expect("observed is transparent");
            match body {
                ken_kernel::Term::Const { id, .. } => assert_eq!(id, env.globals["N.x"]),
                other => panic!("observed must reference file-backed N.x, got {other:?}"),
            }
        }
    }

    /// Promise class: durable invariant (spec 33 §§3.1–3.2).
    ///
    /// MEASURED: the same file unit explicitly declares N before its import,
    /// and its own N.x is selected instead of a separately loaded file N.x.
    /// CLAIMED: the file-unit floor does not forbid genuinely declared inline
    /// children. THE GAP: the negative case above supplies the distinct
    /// provider against which declaration ownership must discriminate.
    #[test]
    fn file_unit_root_import_keeps_its_declared_inline_child() {
        let root = tempfile::tempdir().expect("temporary module root");
        fs::create_dir_all(root.path().join("Data")).expect("create file-unit directory");
        fs::write(root.path().join("N.ken"), "pub const x : Nat = Suc Zero\n")
            .expect("write file-backed decoy N");
        fs::write(
            root.path().join("Data/Foo.ken"),
            "module N { pub const x : Nat = Zero }\n\
             import N\npub const observed : Nat = N.x\n",
        )
        .expect("write file unit with own inline N");
        let mut env = ElabEnv::new().expect("base environment");
        env.elaborate_module_from_roots(&[root.path().to_path_buf()], "Data.Foo")
            .expect("real same-unit inline child must be importable");
        assert!(!env.module_state.loaded_units.contains_key("N"));
        let (_, body) = env
            .env
            .transparent_body(env.globals["Data.Foo.observed"])
            .expect("observed is transparent");
        match body {
            ken_kernel::Term::Const { id, .. } => assert_eq!(id, env.globals["Data.Foo.N.x"]),
            other => panic!("observed must reference locally declared N.x, got {other:?}"),
        }
    }

    /// Promise class: durable invariant (spec 33 §§3.1–3.3).
    ///
    /// MEASURED: distinct B file units accept `A.N.x` after `import A` and
    /// `K.N.x` after `import A as K`; alias-only `A.N.x` rejects by name.
    /// CLAIMED: only the bound surface prefix reaches the actual inline child.
    /// THE GAP: selective and no-import controls below rule out ambient access.
    #[test]
    fn imported_owner_grants_only_its_bound_inline_child_path() {
        let root = inline_owner_root(INLINE_OWNER);
        let roots = [root.path().to_path_buf()];
        for source in [
            "import A\nconst observed : Nat = A.N.x\n",
            "import A as K\nconst observed : Nat = K.N.x\n",
        ] {
            fs::write(root.path().join("B.ken"), source).expect("write B client");
            let mut env = ElabEnv::new().expect("base environment");
            env.elaborate_module_from_roots(&roots, "B")
                .unwrap_or_else(|error| panic!("B should access the child: {error:?}"));
            assert!(env.globals.contains_key("B.observed"));
            assert!(env.globals.contains_key("A.N.x"));
        }
        fs::write(
            root.path().join("B.ken"),
            "import A as K\nconst denied : Nat = A.N.x\n",
        )
        .expect("write B with the unbound original prefix");
        let mut env = ElabEnv::new().expect("base environment");
        match env.elaborate_module_from_roots(&roots, "B") {
            Err(ElabError::UnboundName { name, .. }) => assert_eq!(name, "A.N.x"),
            other => panic!("alias-only import must not grant A.N.x: {other:?}"),
        }
        assert!(env.globals.contains_key("A.N.x"));
    }

    /// Promise class: durable invariant (spec 33 §§3.3, 4.1).
    ///
    /// MEASURED: owner, sibling and B consumer refuse private s at the
    /// exact child path after x was registered as a public child export.
    /// CLAIMED: qualified authority never bypasses the child export table.
    /// THE GAP: the independent positive owner/sibling/B tests above prove
    /// that the same paths reach public x; a refused SCC need not commit it.
    #[test]
    fn inline_child_private_leaf_refuses_in_owner_sibling_and_importer() {
        let root = inline_owner_root(&format!(
            "{INLINE_OWNER}const public_control : Nat = A.N.x\n\
             const denied : Nat = A.N.s\n"
        ));
        let roots = [root.path().to_path_buf()];
        let mut env = ElabEnv::new().expect("base environment");
        match env.elaborate_module_from_roots(&roots, "A") {
            Err(ElabError::UnboundName { name, .. }) => assert_eq!(name, "A.N.s"),
            other => panic!("A must not name private child leaf: {other:?}"),
        }
        assert!(env.globals.contains_key("A.N.x"));

        fs::write(
            root.path().join("A.ken"),
            format!(
                "{INLINE_OWNER}module P {{ import N\n\
                 pub const public_control : Nat = N.x\n\
                 const denied : Nat = N.s }}\n"
            ),
        )
        .expect("write private sibling fixture");
        let mut env = ElabEnv::new().expect("base environment");
        match env.elaborate_module_from_roots(&roots, "A") {
            Err(ElabError::UnboundName { name, .. }) => assert_eq!(name, "N.s"),
            other => panic!("P must not name private child leaf: {other:?}"),
        }
        assert!(env.globals.contains_key("A.N.x"));

        fs::write(root.path().join("A.ken"), INLINE_OWNER).expect("restore public A");
        for (source, private_name) in [
            (
                "import A\nconst public_control : Nat = A.N.x\n\
                 const denied : Nat = A.N.s\n",
                "A.N.s",
            ),
            (
                "import A as K\nconst public_control : Nat = K.N.x\n\
                 const denied : Nat = K.N.s\n",
                "K.N.s",
            ),
        ] {
            fs::write(root.path().join("B.ken"), source).expect("write B privacy client");
            let mut env = ElabEnv::new().expect("base environment");
            match env.elaborate_module_from_roots(&roots, "B") {
                Err(ElabError::UnboundName { name, .. }) => assert_eq!(name, private_name),
                other => panic!("B must not name private child leaf: {other:?}"),
            }
            assert!(env.globals.contains_key("A.N.x"));
        }
    }

    /// Promise class: durable invariant (spec 33 §§3.2–3.3).
    ///
    /// MEASURED: selective A(top) admits the bare top, but not A.N.x;
    /// previously loaded A also grants no import-free A.N.x in B. CLAIMED:
    /// no imported-owner prefix means no nested module authority. THE GAP:
    /// the qualified and aliased variants above establish that x exists.
    #[test]
    fn selective_or_loaded_owner_does_not_grant_inline_child_access() {
        let root = inline_owner_root(INLINE_OWNER);
        let roots = [root.path().to_path_buf()];
        fs::write(
            root.path().join("B.ken"),
            "import A (top)\nconst public_control : Nat = top\n",
        )
        .expect("write successful selective B client");
        let mut env = ElabEnv::new().expect("base environment");
        env.elaborate_module_from_roots(&roots, "B")
            .expect("selective public top must resolve without nested access");
        assert!(env.globals.contains_key("B.public_control"));

        fs::write(
            root.path().join("B.ken"),
            "import A (top)\nconst public_control : Nat = top\n\
             const denied : Nat = A.N.x\n",
        )
        .expect("write selective B client");
        let mut env = ElabEnv::new().expect("base environment");
        match env.elaborate_module_from_roots(&roots, "B") {
            Err(ElabError::UnboundName { name, .. }) => assert_eq!(name, "A.N.x"),
            other => panic!("selection must not grant nested access: {other:?}"),
        }
        assert!(env.globals.contains_key("A.N.x"));

        fs::write(root.path().join("B.ken"), "const denied : Nat = A.N.x\n")
            .expect("write unimported B client");
        let mut env = ElabEnv::new().expect("base environment");
        env.elaborate_module_from_roots(&roots, "A")
            .expect("A must finish before checking the B cache boundary");
        match env.elaborate_module_from_roots(&roots, "B") {
            Err(ElabError::UnboundName { name, .. }) => assert_eq!(name, "A.N.x"),
            other => panic!("loaded A must not grant nested access: {other:?}"),
        }
    }

    /// Promise class: durable invariant (spec 33 §3.2 declaration order).
    ///
    /// MEASURED: P's `import N` before A declares inline N rejects at N.
    /// CLAIMED: loader knowledge of a later child does not make the import
    /// available early. THE GAP: the succeeding ordered P fixture above
    /// proves that refusal is caused by order, not by missing N altogether.
    #[test]
    fn inline_sibling_import_requires_prior_declaration() {
        let root = inline_owner_root(
            "module P { import N\nconst premature : Nat = N.x }\n\
             module N { pub const x : Nat = Zero }\n",
        );
        let mut env = ElabEnv::new().expect("base environment");
        match env.elaborate_module_from_roots(&[root.path().to_path_buf()], "A") {
            Err(ElabError::UnboundName { name, .. }) => assert_eq!(name, "N"),
            other => panic!("import of a later inline sibling must reject: {other:?}"),
        }
    }

    /// Promise class: durable invariant (spec 33 §§3.2–3.3).
    ///
    /// MEASURED: a later A.N never becomes available at P's import, whether
    /// C loaded file N first, A was the entry, or C loads N after A. CLAIMED:
    /// dependency pre-scan, textual resolution and caller order agree at the
    /// exact import site. THE GAP: the distinct bodies and IDs below rule out
    /// a passing error caused by a missing or interchangeable N provider.
    #[test]
    fn later_same_unit_sibling_rejects_regardless_of_file_import_order() {
        const A: &str = "module P { import N\npub const premature : Nat = N.x }\n\
                         module N { pub const x : Nat = Zero }\n";
        let root = inline_owner_root(A);
        fs::write(
            root.path().join("N.ken"),
            "pub const x : Nat = Suc (Suc Zero)\n",
        )
        .expect("write distinct file-backed N");
        fs::write(
            root.path().join("C1.ken"),
            "import N\nimport A\npub const ready : Nat = Zero\n",
        )
        .expect("write file-first caller");
        fs::write(
            root.path().join("C2.ken"),
            "import A\nimport N\npub const ready : Nat = Zero\n",
        )
        .expect("write file-last caller");
        let roots = [root.path().to_path_buf()];
        let mut results = Vec::new();
        for entry in ["C1", "A", "C2"] {
            let mut env = ElabEnv::new().expect("base environment");
            let result = env.elaborate_module_from_roots(&roots, entry);
            let file_id = env.globals.get("N.x").copied();
            let inline_id = env.globals.get("A.N.x").copied();
            let body_id = env.globals.get("A.P.premature").and_then(|id| {
                let (_, body) = env.env.transparent_body(*id)?;
                match body {
                    ken_kernel::Term::Const { id, .. } => Some(id),
                    other => panic!("premature body must reference N.x: {other:?}"),
                }
            });
            eprintln!(
                "load-order probe: entry={entry} result={result:?} \
                 file={file_id:?} inline={inline_id:?} body={body_id:?}"
            );
            results.push((entry, result, file_id, inline_id, body_id));
        }
        for (entry, result, file_id, inline_id, body_id) in results {
            if entry == "C1" && result.is_ok() {
                assert_eq!(body_id, file_id, "C1 must use file N, not inline A.N");
                assert_ne!(file_id, inline_id, "distinct provider identities");
            }
            match result {
                Err(ElabError::UnboundName { name, span }) => {
                    assert_eq!(name, "N", "entry {entry} must reject at import N");
                    let import_start = A.find("import N").unwrap();
                    assert_eq!(span.start, import_start);
                    assert_eq!(span.end, import_start + "import N".len());
                }
                other => panic!("entry {entry} must reject later A.N at import: {other:?}"),
            }
        }
    }

    /// Promise class: durable invariant (spec 33 §3.3 per-unit closure).
    ///
    /// MEASURED: a cold A.ken refuses P's premature import of later N in
    /// both class replay modes. An ordered file-owned A.N and a foreign
    /// preloaded A.N cannot coexist, regardless of their disjoint members.
    /// CLAIMED: ordered same-unit authority cannot be borrowed from a
    /// separately owned module path. THE GAP: earlier N is a positive control.
    #[test]
    fn external_inline_edge_cannot_predeclare_later_same_unit_sibling() {
        const A: &str = "module P { import N\npub const bound : Nat = N.decoy }\n\
                         module N { pub const x : Nat = Zero }\n";
        const A_WITH_REPLAY: &str = "module P { class Marker a {}\n\
                         import N\ninstance Marker Nat {}\n\
                         pub const bound : Nat = N.decoy }\n\
                         module N { pub const x : Nat = Zero }\n";
        const ORDERED: &str = "module N { pub const x : Nat = Zero }\n\
                               module P { import N\npub const bound : Nat = N.x }\n";
        const ORDERED_WITH_REPLAY: &str = "module N { pub const x : Nat = Zero }\n\
                                           module P { class Marker a {}\nimport N\n\
                                           instance Marker Nat {}\n\
                                           pub const bound : Nat = N.x }\n";
        let root = inline_owner_root(A);
        let roots = [root.path().to_path_buf()];
        let inline = "module A.N { pub const decoy : Nat = Suc Zero }";
        for (preload_inline, with_replay) in
            [(false, false), (true, false), (false, true), (true, true)]
        {
            let source = match (preload_inline, with_replay) {
                (false, false) => A,
                (false, true) => A_WITH_REPLAY,
                (true, false) => ORDERED,
                (true, true) => ORDERED_WITH_REPLAY,
            };
            fs::write(root.path().join("A.ken"), source).expect("write A unit for replay arm");
            let mut env = ElabEnv::new().expect("base environment");
            if preload_inline {
                env.elaborate_file(inline).expect("first in-memory A.N");
                assert_owner_clash_without_writes(&mut env, "A.N", |env| {
                    env.elaborate_module_from_roots(&roots, "A")
                });
            } else {
                let error = env
                    .elaborate_module_from_roots(&roots, "A")
                    .expect_err("later N cannot authorize premature import");
                match error {
                    ElabError::UnboundName { name, span } => {
                        assert_eq!(name, "N");
                        let at = source.find("import N").unwrap();
                        assert_eq!((span.start, span.end), (at, at + "import N".len()));
                    }
                    other => panic!("replay={with_replay}: wrong cold refusal: {other:?}"),
                }
            }
        }
        // A completed file owner is also protected from a later foreign A.N.
        fs::write(
            root.path().join("A.ken"),
            "module N { pub const x : Nat = Zero }\n",
        )
        .expect("write successful same-unit A.N");
        let mut env = ElabEnv::new().expect("base environment");
        env.elaborate_module_from_roots(&roots, "A")
            .expect("first file owner A.N");
        assert_owner_clash_without_writes(&mut env, "A.N", |env| env.elaborate_file(inline));
    }

    /// Promise class: durable invariant (spec 33 §§3.1–3.3).
    ///
    /// MEASURED: at the empty-prefix in-memory root, `import N` before its
    /// own `module N` rejects at the import while cold; after another unit
    /// owns N, the foreign claim refuses before any import. CLAIMED: a later
    /// local root child is not an absolute import of ambient N, and a second
    /// unit cannot claim N. THE GAP: the cold error is pinned at its import;
    /// the warm refusal leaves both `own` and `borrowed` absent. The ordered-
    /// root positive below proves the same syntax can work.
    #[test]
    fn in_memory_root_import_refuses_later_child_even_when_external_n_is_loaded() {
        const SOURCE: &str = "import N\nconst borrowed : Nat = N.external\n\
                              module N { pub const own : Nat = Zero }\n";
        for preload_external in [false, true] {
            let mut env = ElabEnv::new().expect("base environment");
            if preload_external {
                env.elaborate_file("module N { pub const external : Nat = Suc Zero }")
                    .expect("independent earlier in-memory unit");
            }
            let external_id = env.globals.get("N.external").copied();
            let result = env.elaborate_file(SOURCE);
            let own_id = env.globals.get("N.own").copied();
            let borrowed_id = env.globals.get("borrowed").and_then(|id| {
                let (_, body) = env.env.transparent_body(*id)?;
                match body {
                    ken_kernel::Term::Const { id, .. } => Some(id),
                    other => panic!("borrowed must be a global selector: {other:?}"),
                }
            });
            eprintln!(
                "in-memory root probe: preload={preload_external} result={result:?} \
                 external={external_id:?} own={own_id:?} borrowed={borrowed_id:?}"
            );
            if result.is_ok() {
                assert_eq!(
                    borrowed_id, external_id,
                    "wrong provider is the earlier unit"
                );
                assert_ne!(
                    own_id, external_id,
                    "own declaration is a distinct identity"
                );
            }
            match result {
                Err(ElabError::UnboundName { name, span }) if !preload_external => {
                    assert_eq!(name, "N");
                    assert_eq!((span.start, span.end), (0, "import N".len()));
                }
                // The earlier unit owns N, so this unit's own `module N` is a
                // foreign claim; the whole unit refuses before any import.
                Err(ElabError::ModuleOwnerClash {
                    path,
                    owner,
                    claimant,
                    ..
                }) if preload_external => {
                    assert_eq!(path, "N");
                    assert!(owner.starts_with("in-memory unit "), "{owner}");
                    assert!(claimant.starts_with("in-memory unit "), "{claimant}");
                    assert_ne!(owner, claimant);
                    assert_eq!(own_id, None, "the refused unit declares nothing");
                    assert_eq!(borrowed_id, None, "the refused unit borrows nothing");
                }
                other => panic!(
                    "later root child must reject regardless of preload {preload_external}: {other:?}"
                ),
            }
        }
    }

    /// Promise class: durable invariant (spec 33 §§3.1–3.3).
    ///
    /// MEASURED: a root or sibling import selects its own earlier N.own
    /// without an external owner. A different in-memory N cannot coexist in
    /// either call order and contributes no checked state when refused.
    /// CLAIMED: earlier local selection is valid; foreign exact-path reuse
    /// is not. THE GAP: the paired later-child case covers ordered refusal.
    #[test]
    fn in_memory_root_import_keeps_earlier_declared_child() {
        const ROOT: &str = "module N { pub const own : Nat = Zero }\n\
                            import N\nconst selected : Nat = N.own\n";
        const SIBLING: &str = "module N { pub const own : Nat = Zero }\n\
                               module P { import N\npub const selected : Nat = N.own }\n";
        for (source, selected_name) in [(ROOT, "selected"), (SIBLING, "P.selected")] {
            let external = "module N { pub const external : Nat = Suc Zero }";
            for external_first in [false, true] {
                let mut env = ElabEnv::new().expect("base environment");
                if external_first {
                    env.elaborate_file(external).expect("first owner N");
                    assert_owner_clash_without_writes(&mut env, "N", |env| {
                        env.elaborate_file(source)
                    });
                } else {
                    env.elaborate_file(source)
                        .expect("earlier same-unit child remains importable");
                    let own_id = env.globals["N.own"];
                    let (_, body) = env
                        .env
                        .transparent_body(env.globals[selected_name])
                        .expect("selected is transparent");
                    assert!(matches!(body, ken_kernel::Term::Const { id, .. } if id == own_id));
                    assert_owner_clash_without_writes(&mut env, "N", |env| {
                        env.elaborate_file(external)
                    });
                }
            }
        }
    }

    /// Promise class: durable invariant (spec 33 §§3.1–3.3).
    ///
    /// MEASURED: an earlier A.N's ordered edge is selected over an actual
    /// N.ken, regardless of whether the file was preloaded; the transparent
    /// body contains the exact checked inline GlobalId. CLAIMED: rejecting
    /// later children does not disable legitimate prior sibling imports.
    /// THE GAP: the two failing-order fixtures above supply the opposite arm.
    #[test]
    fn earlier_same_unit_sibling_wins_over_file_import_in_both_orders() {
        let root = inline_owner_root(
            "module N { pub const x : Nat = Zero }\n\
             module P { import N\npub const selected : Nat = N.x }\n",
        );
        fs::write(
            root.path().join("N.ken"),
            "pub const x : Nat = Suc (Suc Zero)\n",
        )
        .expect("write file-backed decoy N");
        let roots = [root.path().to_path_buf()];
        for preload_file_n in [false, true] {
            let mut env = ElabEnv::new().expect("base environment");
            if preload_file_n {
                env.elaborate_module_from_roots(&roots, "N")
                    .expect("preload independent N.ken");
            }
            env.elaborate_module_from_roots(&roots, "A")
                .expect("prior same-unit inline A.N is available");
            let inline_id = env.globals["A.N.x"];
            if preload_file_n {
                assert_ne!(inline_id, env.globals["N.x"]);
            } else {
                assert!(!env.module_state.loaded_units.contains_key("N"));
            }
            let (_, body) = env
                .env
                .transparent_body(env.globals["A.P.selected"])
                .expect("selected is transparent");
            match body {
                ken_kernel::Term::Const { id, .. } => assert_eq!(id, inline_id),
                other => panic!("selected must use inline A.N.x: {other:?}"),
            }
        }
    }

    /// Promise class: durable invariant (spec 33 §§3.2–3.3).
    ///
    /// MEASURED: a successful file N and a foreign inline N cannot coexist
    /// in either order, although the leaf names are disjoint. The rejected
    /// unit contributes no declarations or interface. CLAIMED: exact-path
    /// ownership precedes file-import resolution. THE GAP: the uncontested
    /// file-import control below still checks the selected file identity.
    #[test]
    fn file_import_uses_catalog_source_despite_unrelated_inline_name() {
        let root = inline_owner_root("import N\npub const selected : Nat = N.x\n");
        fs::write(root.path().join("N.ken"), "pub const x : Nat = Suc Zero\n")
            .expect("write catalog source for N");
        let roots = [root.path().to_path_buf()];
        for file_first in [false, true] {
            let mut env = ElabEnv::new().expect("base environment");
            if file_first {
                env.elaborate_module_from_roots(&roots, "A")
                    .expect("uncontested A imports catalog N.ken");
                let (_, body) = env
                    .env
                    .transparent_body(env.globals["A.selected"])
                    .expect("checked file selection");
                assert!(matches!(body, ken_kernel::Term::Const { id, .. }
                    if id == env.globals["N.x"]));
                assert_owner_clash_without_writes(&mut env, "N", |env| {
                    env.elaborate_file("module N { pub const decoy : Nat = Zero }")
                });
            } else {
                env.elaborate_file("module N { pub const decoy : Nat = Zero }")
                    .expect("first inline N");
                assert_owner_clash_without_writes(&mut env, "N", |env| {
                    env.elaborate_module_from_roots(&roots, "A")
                });
            }
        }
    }

    /// Promise class: durable invariant (spec 33 §3.3 per-unit closure).
    ///
    /// MEASURED: two unimported spellings in inline sibling P reject even
    /// though A already declared N. CLAIMED: only A's own scope inherits its
    /// declaration authority; P must import N. THE GAP: the positive sibling
    /// import test above keeps this refusal from being a missing-child test.
    #[test]
    fn inline_sibling_does_not_inherit_owner_declaration_access() {
        for reference in ["N.x", "A.N.x"] {
            let root = inline_owner_root(&format!(
                "{INLINE_OWNER}module P {{ const denied : Nat = {reference} }}\n"
            ));
            let mut env = ElabEnv::new().expect("base environment");
            match env.elaborate_module_from_roots(&[root.path().to_path_buf()], "A") {
                Err(ElabError::UnboundName { name, .. }) => assert_eq!(name, reference),
                other => panic!("P must import N to name {reference}: {other:?}"),
            }
            assert!(env.globals.contains_key("A.N.x"));
        }
    }

    /// Promise class: durable invariant (spec 33 §§3.1–3.3).
    ///
    /// MEASURED: a file A's own N is importable by P, but P cannot name
    /// N.Q.leak unless this file also declared Q, cold or after an unrelated
    /// in-memory A.N.Q.leak has been checked. The refusal is at the reference
    /// and the existing external id cannot become the checked borrowed body.
    /// CLAIMED: every descendant edge needs this file unit's provenance.
    /// THE GAP: the paired own-Q positive and file-import-owner negative below
    /// distinguish a real edge from an ambient same-spelling edge.
    #[test]
    fn file_unit_refuses_external_inline_grandchild_cold_and_preloaded() {
        let root = inline_owner_root(
            "module N { pub const own : Nat = Zero }\n\
             module P { import N\n\
             pub const borrowed : Nat = N.Q.leak }\n",
        );
        let source = fs::read_to_string(root.path().join("A.ken")).expect("read fixture source");
        for preload in [false, true] {
            let mut env = ElabEnv::new().expect("base environment");
            let external = if preload {
                env.elaborate_file("module A.N.Q { pub const leak : Nat = Suc Zero }")
                    .expect("unrelated strict child A.N.Q");
                Some(env.globals["A.N.Q.leak"])
            } else {
                None
            };
            let error = env
                .elaborate_module_from_roots(&[root.path().to_path_buf()], "A")
                .expect_err("another unit's grandchild is not this file's declaration");
            let at = source
                .find("N.Q.leak")
                .expect("one attempted grandchild reference");
            match error {
                ElabError::UnboundName { name, span } => {
                    assert_eq!(name, "N.Q.leak", "preload={preload}");
                    assert_eq!((span.start, span.end), (at, at + "N.Q.leak".len()));
                }
                other => panic!("preload={preload}: wrong refusal: {other:?}"),
            }
            assert!(env.globals.contains_key("A.N.own"));
            assert_eq!(env.globals.get("A.N.Q.leak").copied(), external);
            assert!(!env.globals.contains_key("A.P.borrowed"));
        }
    }

    /// Promise class: durable invariant (spec 33 §§3.1–3.3).
    ///
    /// MEASURED: file A's earlier N.Q authorizes P's import and binds its
    /// checked leaf. A foreign inline A cannot also own N.Q in either order;
    /// a refused second unit changes no declarations or interface.
    /// CLAIMED: same-unit authority survives the exact-path owner gate.
    /// THE GAP: the missing-Q negative above checks absent provenance.
    #[test]
    fn file_unit_own_inline_grandchild_selects_its_checked_identity() {
        let root = inline_owner_root(
            "module N { pub const own : Nat = Zero\n\
             module Q { pub const leak : Nat = Zero } }\n\
             module P { import N\n\
             pub const borrowed : Nat = N.Q.leak }\n",
        );
        for preload in [false, true] {
            let mut env = ElabEnv::new().expect("base environment");
            let memory = "module A { module N { module Q { pub const leak : Nat = Suc Zero } } }";
            if preload {
                env.elaborate_file(memory)
                    .expect("first inline A.N.Q owner");
                assert_owner_clash_without_writes(&mut env, "A", |env| {
                    env.elaborate_module_from_roots(&[root.path().to_path_buf()], "A")
                });
                continue;
            }
            env.elaborate_module_from_roots(&[root.path().to_path_buf()], "A")
                .expect("file-owned N.Q accessible through imported N");
            let own = env.globals["A.N.Q.leak"];
            let (_, borrowed) = env
                .env
                .transparent_body(env.globals["A.P.borrowed"])
                .expect("P's public body is checked");
            match borrowed {
                ken_kernel::Term::Const { id, .. } => assert_eq!(id, own),
                other => panic!("own grandchild body did not select Q.leak: {other:?}"),
            }
            assert_owner_clash_without_writes(&mut env, "A", |env| env.elaborate_file(memory));
        }
    }

    /// Promise class: durable invariant (spec 33 §§3.1–3.3).
    ///
    /// MEASURED: a separate in-memory import of a completed owner can still
    /// reach the owner's genuinely declared grandchild under an alias.
    /// CLAIMED: the provenance net covers the in-memory module boundary too,
    /// rather than excluding all descendants once the source call returns.
    /// THE GAP: the file-unit negatives above exclude unrelated provenance.
    #[test]
    fn in_memory_import_preserves_its_own_inline_grandchild() {
        let mut env = ElabEnv::new().expect("base environment");
        let trust_before = env.env.trusted_base();
        env.elaborate_file("module A { module N { module Q { pub const x : Nat = Zero } } }")
            .expect("first in-memory unit declares A.N.Q");
        let own = env.globals["A.N.Q.x"];
        env.elaborate_file("import A as K\nconst observed : Nat = K.N.Q.x")
            .expect("later in-memory import retains A's declared grandchild");
        let (_, body) = env
            .env
            .transparent_body(env.globals["observed"])
            .expect("imported grandchild has a checked body");
        match body {
            ken_kernel::Term::Const { id, .. } => assert_eq!(id, own),
            other => panic!("owner import lost its exact grandchild: {other:?}"),
        }
        assert_eq!(env.env.trusted_base(), trust_before);
    }

    /// Promise class: durable invariant (spec 33 §§3.1–3.3).
    ///
    /// MEASURED: file A owns N.Q, while inline A would own N.memory. The
    /// later claimant is refused in either order without altering the first
    /// owner's declarations or interface. CLAIMED: imported provenance may
    /// not be replaced by a foreign same-path module. THE GAP: uncontested
    /// in-memory and file-import controls check each accepted owner's scope.
    #[test]
    fn in_memory_import_uses_current_owner_not_stale_file_provenance() {
        let root = inline_owner_root("module N { module Q { pub const leak : Nat = Zero } }\n");
        fs::write(
            root.path().join("B.ken"),
            "import A as K\nconst file_selected : Nat = K.N.Q.leak\n",
        )
        .expect("write separate strict file-import client");
        let roots = [root.path().to_path_buf()];
        let memory_source = "module A { module N { pub const memory : Nat = Suc Zero } }";
        for file_first in [false, true] {
            let mut env = ElabEnv::new().expect("base environment");
            let trust_before = env.env.trusted_base();
            if !file_first {
                env.elaborate_file(memory_source).expect("first inline A");
                let memory = env.globals["A.N.memory"];
                env.elaborate_file("import A as K\nconst memory_selected : Nat = K.N.memory")
                    .expect("memory owner's leaf is importable");
                let (_, body) = env
                    .env
                    .transparent_body(env.globals["memory_selected"])
                    .expect("checked memory selection");
                assert!(matches!(body, ken_kernel::Term::Const { id, .. } if id == memory));
                assert_owner_clash_without_writes(&mut env, "A", |env| {
                    env.elaborate_module_from_roots(&roots, "A")
                });
                assert_eq!(env.env.trusted_base(), trust_before);
                continue;
            }
            env.elaborate_module_from_roots(&roots, "A")
                .expect("first file A and checked Q leaf");
            let old_file = env.globals["A.N.Q.leak"];
            env.elaborate_file("import A as K\nconst earlier_file : Nat = K.N.Q.leak")
                .expect("first import actually named the file-owned descendant");
            let (_, earlier) = env
                .env
                .transparent_body(env.globals["earlier_file"])
                .expect("first import has a checked body");
            match earlier {
                ken_kernel::Term::Const { id, .. } => assert_eq!(id, old_file),
                other => panic!("first import did not select file Q: {other:?}"),
            }
            assert_owner_clash_without_writes(&mut env, "A", |env| {
                env.elaborate_file(memory_source)
            });
            assert_eq!(env.globals["A.N.Q.leak"], old_file);
            env.elaborate_module_from_roots(&[root.path().to_path_buf()], "B")
                .expect("file B imports the actual file A, not the in-memory A");
            let (_, selected) = env
                .env
                .transparent_body(env.globals["B.file_selected"])
                .expect("B's checked body");
            match selected {
                ken_kernel::Term::Const { id, .. } => assert_eq!(id, old_file),
                other => panic!("file-root import lost the file-owned Q: {other:?}"),
            }
            assert_eq!(env.env.trusted_base(), trust_before);
        }
    }

    /// Promise class: durable invariant (spec 33 §§3.1–3.3).
    ///
    /// MEASURED: file A exports file_only while inline A exports memory_only;
    /// either first owner blocks the foreign second owner without writes.
    /// CLAIMED: file root interfaces cannot be replaced by an inline owner.
    /// THE GAP: file-only positive and denied imports still check the file
    /// interface without depending on an illegal shared module path.
    #[test]
    fn file_root_import_uses_its_own_exports_after_memory_shadow() {
        let root = inline_owner_root("pub const file_only : Nat = Zero\n");
        fs::write(
            root.path().join("B.ken"),
            "import A as K\nconst selected : Nat = K.file_only\n",
        )
        .expect("write positive file importer");
        let c_source = "import A as K\nconst denied : Nat = K.memory_only\n";
        fs::write(root.path().join("C.ken"), c_source).expect("write negative file importer");
        fs::write(
            root.path().join("D.ken"),
            "import A (file_only)\nconst selected : Nat = file_only\n",
        )
        .expect("write selective file importer");
        fs::write(
            root.path().join("E.ken"),
            "import A (memory_only)\nconst denied : Nat = memory_only\n",
        )
        .expect("write forbidden selective importer");
        let roots = [root.path().to_path_buf()];
        let memory = "module A { pub const memory_only : Nat = Suc Zero }";
        for file_first in [false, true] {
            let mut env = ElabEnv::new().expect("base environment");
            if !file_first {
                env.elaborate_file(memory).expect("first inline A");
                assert_owner_clash_without_writes(&mut env, "A", |env| {
                    env.elaborate_module_from_roots(&roots, "A")
                });
                continue;
            }
            env.elaborate_module_from_roots(&roots, "A")
                .expect("first file A");
            let file = env.globals["A.file_only"];
            env.elaborate_module_from_roots(&roots, "B")
                .expect("file B imports A's public root leaf");
        let (_, selected) = env
            .env
            .transparent_body(env.globals["B.selected"])
            .expect("file selection has a checked body");
        match selected {
            ken_kernel::Term::Const { id, .. } => assert_eq!(id, file),
            other => panic!("file import lost its own leaf: {other:?}"),
        }
        let error = env
            .elaborate_module_from_roots(&[root.path().to_path_buf()], "C")
            .expect_err("C must not borrow A's memory-only root leaf");
        let at = c_source
            .find("K.memory_only")
            .expect("one denied reference");
        match error {
            ElabError::UnboundName { name, span } => {
                assert_eq!(name, "K.memory_only");
                assert_eq!((span.start, span.end), (at, at + "K.memory_only".len()));
            }
            other => panic!("wrong refusal for memory-only root leaf: {other:?}"),
        }
        assert!(!env.globals.contains_key("C.denied"));
        env.elaborate_module_from_roots(&[root.path().to_path_buf()], "D")
            .expect("selective import selects A.ken's original public leaf");
        let (_, selected) = env
            .env
            .transparent_body(env.globals["D.selected"])
            .expect("selective file import has a checked body");
        match selected {
            ken_kernel::Term::Const { id, .. } => assert_eq!(id, file),
            other => panic!("selective file import lost its own leaf: {other:?}"),
        }
        match env.elaborate_module_from_roots(&[root.path().to_path_buf()], "E") {
            Err(ElabError::UnboundName { name, .. }) => assert_eq!(name, "A.memory_only"),
            other => panic!("selective file import borrowed memory owner: {other:?}"),
        }
            assert!(!env.globals.contains_key("E.denied"));
            assert_owner_clash_without_writes(&mut env, "A", |env| env.elaborate_file(memory));
        }
    }

    /// Promise class: durable invariant (spec 33 §§3.1–3.3).
    ///
    /// MEASURED: file and inline owners cannot redeclare the exact A.N.Q
    /// path with disjoint public leaves, in either order, without an owner
    /// clash; a file-only descendant client still selects the file identity.
    /// CLAIMED: the owner gate protects descendant public tables too.
    /// THE GAP: an uncontested client and denied leaf still check file scope.
    #[test]
    fn file_import_keeps_descendant_exports_from_selected_file_provider() {
        let root =
            inline_owner_root("module N { module Q { pub const file_only : Nat = Zero } }\n");
        fs::write(
            root.path().join("B.ken"),
            "import A as K\nconst selected : Nat = K.N.Q.file_only\n",
        )
        .expect("write file descendant client");
        let c_source = "import A as K\nconst denied : Nat = K.N.Q.memory_only\n";
        fs::write(root.path().join("C.ken"), c_source).expect("write denied client");
        let roots = [root.path().to_path_buf()];
        let memory =
            "module A { module N { module Q { pub const memory_only : Nat = Suc Zero } } }";
        for file_first in [false, true] {
            let mut env = ElabEnv::new().expect("base environment");
            if !file_first {
                env.elaborate_file(memory).expect("first inline A");
                assert_owner_clash_without_writes(&mut env, "A", |env| {
                    env.elaborate_module_from_roots(&roots, "A")
                });
                continue;
            }
            env.elaborate_module_from_roots(&roots, "A")
                .expect("first file A");
            let file = env.globals["A.N.Q.file_only"];
            env.elaborate_module_from_roots(&roots, "B")
                .expect("file B imports A's Q export");
        let (_, selected) = env
            .env
            .transparent_body(env.globals["B.selected"])
            .expect("file selected body");
        match selected {
            ken_kernel::Term::Const { id, .. } => assert_eq!(id, file),
            other => panic!("file descendant export was not selected: {other:?}"),
        }
        let error = env
            .elaborate_module_from_roots(&[root.path().to_path_buf()], "C")
            .expect_err("file import cannot select memory Q's public leaf");
        let at = c_source
            .find("K.N.Q.memory_only")
            .expect("one denied reference");
        match error {
            ElabError::UnboundName { name, span } => {
                assert_eq!(name, "K.N.Q.memory_only");
                assert_eq!((span.start, span.end), (at, at + "K.N.Q.memory_only".len()));
            }
            other => panic!("wrong descendant export refusal: {other:?}"),
        }
            assert!(!env.globals.contains_key("C.denied"));
            assert_owner_clash_without_writes(&mut env, "A", |env| env.elaborate_file(memory));
        }
    }

    /// Promise class: durable invariant (spec 33 §3.2).
    ///
    /// MEASURED: file A and inline A cannot replace one another's interface
    /// in either order, while uncontested facade B republishes A.file_only
    /// and rejects a missing A.memory_only. CLAIMED: facade dependencies
    /// cannot borrow an interface from a foreign same-path owner.
    /// THE GAP: direct-import controls check the non-facade path.
    #[test]
    fn file_facade_uses_source_file_exports_not_memory_shadow() {
        let root = inline_owner_root("pub const file_only : Nat = Zero\n");
        fs::write(root.path().join("B.ken"), "export A (file_only)\n").expect("write file facade");
        fs::write(
            root.path().join("Good.ken"),
            "import B as K\nconst selected : Nat = K.file_only\n",
        )
        .expect("write facade consumer");
        fs::write(root.path().join("C.ken"), "export A (memory_only)\n")
            .expect("write forbidden facade");
        let roots = [root.path().to_path_buf()];
        let memory = "module A { pub const memory_only : Nat = Suc Zero }";
        for file_first in [false, true] {
            let mut env = ElabEnv::new().expect("base environment");
            if !file_first {
                env.elaborate_file(memory).expect("first inline A");
                assert_owner_clash_without_writes(&mut env, "A", |env| {
                    env.elaborate_module_from_roots(&roots, "A")
                });
                continue;
            }
            env.elaborate_module_from_roots(&roots, "A")
                .expect("first file A");
            let file = env.globals["A.file_only"];
            env.elaborate_module_from_roots(&roots, "Good")
                .expect("facade B republishes file A's leaf");
        let (_, selected) = env
            .env
            .transparent_body(env.globals["Good.selected"])
            .expect("facade consumer has a checked body");
        match selected {
            ken_kernel::Term::Const { id, .. } => assert_eq!(id, file),
            other => panic!("facade did not select file A: {other:?}"),
        }
        match env.elaborate_module_from_roots(&[root.path().to_path_buf()], "C") {
            Err(ElabError::UnboundName { name, .. }) => assert_eq!(name, "A.memory_only"),
            other => panic!("file facade cannot republish memory owner: {other:?}"),
        }
            assert_owner_clash_without_writes(&mut env, "A", |env| env.elaborate_file(memory));
        }
    }

    /// Promise class: durable invariant (spec 33 §§3.1–3.3).
    ///
    /// MEASURED: file A's checked Q cannot be replaced by a foreign inline
    /// A in either order, even when both Q leaves have different definitions.
    /// CLAIMED: exact-path owner identity precedes provider selection.
    /// THE GAP: the uncontested file import still pins Q's checked body.
    #[test]
    fn in_memory_q_after_file_selects_its_own_checked_identity() {
        let root = inline_owner_root("module N { module Q { pub const leak : Nat = Zero } }\n");
        let roots = [root.path().to_path_buf()];
        let memory = "module A { module N { module Q { pub const leak : Nat = Suc Zero } } }";
        for file_first in [false, true] {
            let mut env = ElabEnv::new().expect("base environment");
            if file_first {
                env.elaborate_module_from_roots(&roots, "A")
                    .expect("first file A");
                let file = env.globals["A.N.Q.leak"];
                env.elaborate_file("import A as K\nconst selected : Nat = K.N.Q.leak")
                    .expect("file import checks against its selected provider");
                let (_, selected) = env
                    .env
                    .transparent_body(env.globals["selected"])
                    .expect("checked selection");
                assert!(matches!(selected, ken_kernel::Term::Const { id, .. } if id == file));
                assert_owner_clash_without_writes(&mut env, "A", |env| env.elaborate_file(memory));
            } else {
                env.elaborate_file(memory).expect("first inline A");
                assert_owner_clash_without_writes(&mut env, "A", |env| {
                    env.elaborate_module_from_roots(&roots, "A")
                });
            }
        }
    }

    /// Promise class: durable invariant (spec 33 §§3.1–3.3).
    ///
    /// MEASURED: an inline A with N.memory and a file A with N.Q refuse
    /// a second claim in both orders without modifying the checked owner.
    /// CLAIMED: a module path cannot change provider through source order.
    /// THE GAP: uncontested file and memory imports are selected separately.
    #[test]
    fn file_q_after_memory_owner_selects_file_provenance() {
        let root = inline_owner_root("module N { module Q { pub const leak : Nat = Zero } }\n");
        let roots = [root.path().to_path_buf()];
        let memory = "module A { module N { pub const memory : Nat = Suc Zero } }";
        for file_first in [false, true] {
            let mut env = ElabEnv::new().expect("base environment");
            if file_first {
                env.elaborate_module_from_roots(&roots, "A")
                    .expect("first file A");
                let file = env.globals["A.N.Q.leak"];
                env.elaborate_file("import A as K\nconst selected : Nat = K.N.Q.leak")
                    .expect("file import");
                let (_, body) = env
                    .env
                    .transparent_body(env.globals["selected"])
                    .expect("checked selected body");
                assert!(matches!(body, ken_kernel::Term::Const { id, .. } if id == file));
                assert_owner_clash_without_writes(&mut env, "A", |env| env.elaborate_file(memory));
            } else {
                env.elaborate_file(memory).expect("first inline A");
                assert_owner_clash_without_writes(&mut env, "A", |env| {
                    env.elaborate_module_from_roots(&roots, "A")
                });
            }
        }
    }

    /// Promise class: durable invariant (spec 33 §§3.2–3.3).
    ///
    /// MEASURED: a file A and foreign inline A cannot coexist, in either
    /// order, even when their public leaf names differ. The rejected second
    /// unit publishes nothing. CLAIMED: a self-facade that depended on
    /// foreign same-path identity is source-unreachable after owner gating.
    /// THE GAP: same-unit facade refusal remains guarded separately.
    #[test]
    fn facade_inside_self_module_cannot_borrow_ambient_file_id() {
        let root = inline_owner_root("pub const leak : Nat = Zero\n");
        let roots = [root.path().to_path_buf()];
        let inline = "module A { pub const other : Nat = Suc Zero }";
        for file_first in [false, true] {
            let mut env = ElabEnv::new().expect("base environment");
            if file_first {
                env.elaborate_module_from_roots(&roots, "A")
                    .expect("first file A");
                assert_owner_clash_without_writes(&mut env, "A", |env| env.elaborate_file(inline));
            } else {
                env.elaborate_file(inline).expect("first inline A");
                assert_owner_clash_without_writes(&mut env, "A", |env| {
                    env.elaborate_module_from_roots(&roots, "A")
                });
            }
        }
    }

    /// Promise class: durable invariant (spec 33 §4.3).
    ///
    /// MEASURED: facade F loads file A, and a foreign inline A cannot
    /// also own path A, in either load order, with no second-unit writes.
    /// CLAIMED: same-canonical distinct-checked-ID export collision needs
    /// two units owning A and is now source-unreachable. THE GAP: L4 keeps
    /// reachable re-export collision coverage; the checked-ID guard remains.
    #[test]
    fn facade_selected_equal_canonical_distinct_ids_collide_at_export() {
        let root = inline_owner_root("pub const leak : Nat = Zero\n");
        fs::write(root.path().join("F.ken"), "export A (leak)\n")
            .expect("write file facade F");
        let roots = [root.path().to_path_buf()];
        let inline = "module A { pub const other : Nat = Suc Zero }";
        for file_first in [false, true] {
            let mut env = ElabEnv::new().expect("base environment");
            if file_first {
                env.elaborate_module_from_roots(&roots, "F")
                    .expect("facade F republishes file A.leak");
                let file_id = env.globals["A.leak"];
                assert_eq!(env.module_state.file_export_ids["F"]["F"]["leak"], file_id);
                assert_owner_clash_without_writes(&mut env, "A", |env| env.elaborate_file(inline));
            } else {
                env.elaborate_file(inline).expect("first inline A");
                assert_owner_clash_without_writes(&mut env, "A", |env| {
                    env.elaborate_module_from_roots(&roots, "F")
                });
            }
        }
    }

    /// Promise class: durable invariant (spec 33 §§3.1–3.3).
    ///
    /// MEASURED: a file A and a foreign inline A cannot both own A.leak in
    /// either order; a legal B forward export still selects its checked local.
    /// CLAIMED: the original same-canonical two-owner collision is unreachable.
    /// THE GAP: a forged globals["B.leak"] decoy does not redden eager lookup
    /// because export is applied after B.leak is checked. The forward export
    /// success remains a control, not an AC-2 identity-mutation claim.
    #[test]
    fn forward_local_export_waits_for_its_checked_id() {
        let root = inline_owner_root("pub const leak : Nat = Zero\n");
        let mut env = ElabEnv::new().expect("base environment");
        env.elaborate_module_from_roots(&[root.path().to_path_buf()], "A")
            .expect("file provider checked");
        let old = env.globals["A.leak"];
        let inline = "module A { export leak\nconst leak : Nat = Suc Zero }";
        assert_owner_clash_without_writes(&mut env, "A", |env| env.elaborate_file(inline));
        let mut memory_first = ElabEnv::new().expect("base environment");
        memory_first
            .elaborate_file(inline)
            .expect("first inline owner A");
        assert_owner_clash_without_writes(&mut memory_first, "A", |env| {
            env.elaborate_module_from_roots(&[root.path().to_path_buf()], "A")
        });
        env.elaborate_file("module Decoy { pub const leak : Nat = Zero }")
            .expect("independent checked decoy");
        let decoy = env.globals["Decoy.leak"];
        assert_eq!(env.globals.insert("B.leak".into(), decoy), None);
        env.elaborate_file("module B { export leak\nconst leak : Nat = Suc Zero }")
            .expect("forward export resolves after local check");
        let local = env.globals["B.leak"];
        assert_ne!(old, local);
        assert_ne!(decoy, local);
        assert_eq!(
            env.module_state.export_provenance["B"].member_ids["B"]["leak"],
            local
        );
        env.elaborate_file("import B as M\nconst selected : Nat = M.leak")
            .expect("client selects the forward-published local");
        let (_, body) = env.env.transparent_body(env.globals["selected"])
            .expect("selected local has a checked body");
        match body {
            ken_kernel::Term::Const { id, .. } => assert_eq!(id, local),
            other => panic!("forward export selected non-local body: {other:?}"),
        }
    }

    /// Promise class: durable invariant (spec 33 §§3.1–3.3).
    ///
    /// MEASURED: exporting a prop family before its declaration still
    /// publishes exactly its checked intro selector to a later strict file
    /// import. CLAIMED: delayed ID reconciliation carries intros as well as
    /// the family. THE GAP: an intro omitted by the early table would fail
    /// at the import site, before the checked proof can be constructed.
    #[test]
    fn forward_prop_export_publishes_its_checked_intro() {
        let root = inline_owner_root(
            "export HasProof\nprop HasProof (a : Type) : Omega where { intro : HasProof a }\n",
        );
        fs::write(
            root.path().join("B.ken"),
            "import A as K\ntheorem selected (a : Type) : K.HasProof a = K.HasProof.intro a\n",
        )
        .expect("write forward-prop client");
        let mut env = ElabEnv::new().expect("base environment");
        env.elaborate_module_from_roots(&[root.path().to_path_buf()], "B")
            .expect("forward family export carries the checked intro");
        let file_intro = env.globals["A.HasProof.intro"];
        let (_, body) = env.env.transparent_body(env.globals["B.selected"])
            .expect("checked intro proof has a body");
        let ken_kernel::Term::Lam(_, body) = body else {
            panic!("selected is not a parameterized proof: {body:?}");
        };
        let ken_kernel::Term::App(head, _) = *body else {
            panic!("selected did not apply its intro: {body:?}");
        };
        assert!(matches!(head.as_ref(),
            ken_kernel::Term::Const { id, .. }
            | ken_kernel::Term::Constructor { id, .. } if *id == file_intro));
    }

    /// Promise class: durable invariant (spec 33 §§3.1–3.3).
    ///
    /// MEASURED: a checked file A and a foreign inline A with a forward
    /// export cannot coexist in either order; the second leaves no checked
    /// state. CLAIMED: the same-canonical self-facade collision is now
    /// unreachable from source after path ownership. THE GAP: the separate
    /// forward-local pin checks legal forward ID reconciliation.
    #[test]
    fn forward_local_export_cannot_authorize_unavailable_self_facade() {
        let root = inline_owner_root("pub const leak : Nat = Zero\n");
        let roots = [root.path().to_path_buf()];
        let inline = "module A { export leak\nconst leak : Nat = Suc Zero }";
        for file_first in [false, true] {
            let mut env = ElabEnv::new().expect("base environment");
            if file_first {
                env.elaborate_module_from_roots(&roots, "A")
                    .expect("first file A");
                assert_owner_clash_without_writes(&mut env, "A", |env| env.elaborate_file(inline));
            } else {
                env.elaborate_file(inline)
                    .expect("first inline forward export A");
                assert_owner_clash_without_writes(&mut env, "A", |env| {
                    env.elaborate_module_from_roots(&roots, "A")
                });
            }
        }
    }

    /// Promise class: durable invariant (spec 33 §§3.1–3.3).
    /// MEASURED: a checked provider A is present, B.before survives an invalid
    /// facade leaf, and B.after is absent after that refusal. CLAIMED: export
    /// failure preserves the textual prefix but admits no later local. THE
    /// GAP: this row covers a missing selected member; the self-facade row
    /// separately guards unavailable provider selection.
    #[test]
    fn unavailable_facade_member_does_not_admit_later_local() {
        let root = inline_owner_root("pub const leak : Nat = Zero\n");
        let mut env = ElabEnv::new().expect("base environment");
        env.elaborate_module_from_roots(&[root.path().to_path_buf()], "A")
            .expect("file provider checked");
        let provider_id = env.globals["A.leak"];
        let source = "module B { pub const before : Nat = Zero export A (missing) pub const after : Nat = Suc Zero }";
        match env.elaborate_file(source) {
            Err(ElabError::UnboundName { name, span }) => {
                assert_eq!(name, "A.missing");
                assert_eq!(span.start, source.find("export A (missing)").unwrap());
            }
            other => panic!("unavailable facade member must refuse: {other:?}"),
        }
        assert_eq!(provider_id, env.globals["A.leak"]);
        assert!(env.globals.contains_key("B.before"));
        assert!(!env.globals.contains_key("B.after"));
    }

    /// Promise class: durable invariant (spec 33 §§3.1–3.3).
    /// MEASURED: an unknown in-scope export refuses at its own span; an
    /// earlier local is checked and a later local is absent. CLAIMED: the
    /// first unavailable export ends admission at its textual position.
    /// THE GAP: this row does not cover checked-ID collisions or effects of
    /// a valid export; the corresponding facade and forward-export rows do.
    #[test]
    fn unavailable_in_scope_export_does_not_admit_later_local() {
        let mut env = ElabEnv::new().expect("base environment");
        let source = "module A { const before : Nat = Zero export missing const leak : Nat = Zero }";
        match env.elaborate_file(source) {
            Err(ElabError::UnboundName { name, span }) => {
                assert_eq!(name, "missing");
                assert_eq!(span.start, source.find("export missing").unwrap());
            }
            other => panic!("unavailable in-scope export must refuse: {other:?}"),
        }
        assert!(env.globals.contains_key("A.before"));
        assert!(!env.globals.contains_key("A.leak"));
    }

    /// Promise class: durable invariant (spec 33 §§3.1–3.3, §4.3).
    /// MEASURED: independent B.p and B.q exported under one surface refuse
    /// at the second export; B.p survives while file A.leak stays unchanged.
    /// CLAIMED: a collision does not admit a later local. THE GAP: facade
    /// versus in-scope checked-ID collisions have their own sibling below.
    #[test]
    fn in_scope_export_collision_does_not_admit_later_local() {
        let root = inline_owner_root("pub const leak : Nat = Zero\n");
        let mut env = ElabEnv::new().expect("base environment");
        env.elaborate_module_from_roots(&[root.path().to_path_buf()], "A")
            .expect("file provider checked");
        let provider_id = env.globals["A.leak"];
        let source = "module B { const p : Nat = Zero const q : Nat = Suc Zero export p as y export q as y const leak : Nat = Zero }";
        match env.elaborate_file(source) {
            Err(ElabError::ReExportCollision { surface_name, span, .. }) => {
                assert_eq!(surface_name, "y");
                assert_eq!(span.start, source.find("export q as y").unwrap());
            }
            other => panic!("two exports under y must collide: {other:?}"),
        }
        assert_eq!(env.globals["A.leak"], provider_id);
        assert!(env.globals.contains_key("B.p"));
    }

    /// Promise class: durable invariant (spec 33 §§3.1–3.3, §4.3).
    /// MEASURED: a facade selects A.leak, then B exports its p under leak;
    /// the second export collides while B.p survives and B.leak stays absent.
    /// CLAIMED: collision cannot admit the later same-named local. THE GAP:
    /// unavailable providers/members use the two separate refusal rows.
    #[test]
    fn facade_in_scope_collision_does_not_admit_later_local() {
        let root = inline_owner_root("pub const leak : Nat = Zero\n");
        let mut env = ElabEnv::new().expect("base environment");
        env.elaborate_module_from_roots(&[root.path().to_path_buf()], "A")
            .expect("file provider checked");
        let source = "module B { const p : Nat = Zero export A (leak) export p as leak const leak : Nat = Zero }";
        match env.elaborate_file(source) {
            Err(ElabError::ReExportCollision { surface_name, span, .. }) => {
                assert_eq!(surface_name, "leak");
                assert_eq!(span.start, source.find("export p as leak").unwrap());
            }
            other => panic!("facade and in-scope export must collide: {other:?}"),
        }
        assert!(env.globals.contains_key("B.p"));
        assert!(!env.globals.contains_key("B.leak"));
    }

    /// Promise class: durable invariant (spec 33 §§3.1–3.3).
    ///
    /// MEASURED: file A and inline A cannot claim the same exact path in
    /// either order, despite a legal file-import identity control. CLAIMED:
    /// the owner gate prevents same-canonical foreign provider replacement.
    /// THE GAP: distinct-path provider checks cover resolver-ID selection.
    #[test]
    fn file_import_retains_checked_leaf_identity_across_same_name_memory_owner() {
        let root = inline_owner_root(
            "module N { module Q { pub const leak : Nat = Zero } }\n",
        );
        fs::write(
            root.path().join("B.ken"),
            "import A as K\nconst selected : Nat = K.N.Q.leak\n",
        )
        .expect("write file-backed client");
        let roots = [root.path().to_path_buf()];
        let memory = "module A { module N { module Q { pub const leak : Nat = Suc Zero } } }";
        for file_first in [false, true] {
            let mut env = ElabEnv::new().expect("base environment");
            if file_first {
                env.elaborate_module_from_roots(&roots, "B")
                    .expect("file B imports file A's checked leaf");
                let file_id = env.globals["A.N.Q.leak"];
                let (_, body) = env
                    .env
                    .transparent_body(env.globals["B.selected"])
                    .expect("checked B selection");
                assert!(matches!(body, ken_kernel::Term::Const { id, .. } if id == file_id));
                assert_owner_clash_without_writes(&mut env, "A", |env| env.elaborate_file(memory));
            } else {
                env.elaborate_file(memory).expect("first in-memory A");
                assert_owner_clash_without_writes(&mut env, "A", |env| {
                    env.elaborate_module_from_roots(&roots, "A")
                });
            }
        }
    }

    /// Promise class: durable invariant (spec 33 §§3.2–3.3, 5.2–5.5).
    ///
    /// MEASURED: file A.C and independent inline M.C retain their distinct
    /// field telescopes and checked dictionary class heads. File and memory
    /// imports each select their own provider, in either load order. CLAIMED:
    /// class and instance consumers use checked IDs, not a bare C spelling.
    /// THE GAP: this does not exercise
    /// parameterized-head instance search or constraint recursion.
    #[test]
    fn imported_classes_and_instances_keep_provider_id_after_same_name_shadow() {
        let root = inline_owner_root("pub class C a { marker : Bool }\n");
        fs::write(
            root.path().join("B.ken"),
            "import A (C)\ndata Local = MkLocal\ninstance C Local { marker = True }\n",
        )
        .expect("write selective file client");
        fs::write(
            root.path().join("BQ.ken"),
            "import A as K\ndata Local = MkLocal\ninstance K.C Local { marker = True }\n",
        )
        .expect("write qualified file client");
        for memory_first in [false, true] {
            for (file_client, memory_client) in [
                (
                    "B",
                    "import M (C)\ndata MemoryLocal = MkMemoryLocal\ninstance C MemoryLocal { marker = Zero }",
                ),
                (
                    "BQ",
                    "import M as K\ndata MemoryLocal = MkMemoryLocal\ninstance K.C MemoryLocal { marker = Zero }",
                ),
            ] {
                let mut env = ElabEnv::new().expect("base environment");
                let roots = [root.path().to_path_buf()];
                let memory_source = "module M { pub class C a { marker : Nat } }";
                let memory_id = if memory_first {
                    env.elaborate_file(memory_source).expect("check memory class");
                    let id = env.globals["M.C"];
                    env.elaborate_file(memory_client)
                        .expect("memory client selects Nat class");
                    Some(id)
                } else {
                    None
                };
                env.elaborate_module_from_roots(&roots, "A")
                    .expect("check file class");
                let file_id = env.module_state.file_export_ids["A"]["A"]["C"];
                let memory_id = memory_id.unwrap_or_else(|| {
                    env.elaborate_file(memory_source)
                        .expect("check later memory class");
                    env.globals["M.C"]
                });
                assert_ne!(file_id, memory_id);
                assert_eq!(env.globals.insert("A.C".into(), memory_id), Some(file_id));
                env.elaborate_module_from_roots(&roots, file_client)
                    .expect("file class's Bool marker accepts True");
                if !memory_first {
                    env.elaborate_file(memory_client)
                        .expect("independent memory client selects Nat class");
                }
                let file_head = env.globals[&format!("{file_client}.Local")];
                let memory_head = env.globals["MemoryLocal"];
                for (class_id, head_id) in [(file_id, file_head), (memory_id, memory_head)] {
                    let info = env.class_env.instances_by_id.get(&(
                        class_id,
                        crate::classes::InstanceHeadKey::Global(head_id),
                    )).expect("instance keyed by selected class and head identities");
                    let (_, ty) = env.env.const_type(info.instance_id)
                        .expect("admitted dictionary has a checked type");
                    match ty {
                        ken_kernel::Term::App(class, head) => {
                            assert!(matches!(class.as_ref(), ken_kernel::Term::Const { id, .. } if *id == class_id));
                            assert!(matches!(head.as_ref(), ken_kernel::Term::IndFormer { id, .. } if *id == head_id));
                        }
                        other => panic!("wrong dictionary class type: {other:?}"),
                    }
                }
                assert_eq!(
                    env.class_env.class_by_id(file_id).unwrap().projection.field_types.len(),
                    1
                );
                assert_eq!(
                    env.class_env.class_by_id(memory_id).unwrap().projection.field_types.len(),
                    1
                );
            }
        }
    }

    /// Promise class: durable invariant (spec 33 §§3.2–3.3, 5.2–5.5).
    ///
    /// MEASURED: after independent A.C and M.C providers load, a
    /// wrong-provider field is rejected by the selected class's checked
    /// telescope, not by imports or orphan checking. Both directions reach
    /// a locally owned head and their particular kernel mismatch.
    #[test]
    fn class_field_cannot_borrow_the_other_same_name_provider() {
        let root = inline_owner_root("pub class C a { marker : Bool }\n");
        fs::write(root.path().join("Wrong.ken"),
            "import A (C)\ndata Local = MkLocal\ninstance C Local { marker = Zero }\n",
        ).expect("write mismatched file client");
        let mut env = ElabEnv::new().expect("base environment");
        let roots = [root.path().to_path_buf()];
        env.elaborate_module_from_roots(&roots, "A")
            .expect("file class has Bool field");
        let file_id = env.module_state.file_export_ids["A"]["A"]["C"];
        env.elaborate_file("module M { pub class C a { marker : Nat } }")
            .expect("distinct-path class has Nat field");
        let memory_id = env.globals["M.C"];
        assert_ne!(file_id, memory_id);
        assert_eq!(env.globals.insert("A.C".into(), memory_id), Some(file_id));
        assert!(matches!(
            env.elaborate_module_from_roots(&roots, "Wrong"),
            Err(ElabError::KernelRejected {
                error: ken_kernel::KernelError::TypeMismatch { .. }, ..
            })
        ), "file-selected Bool telescope must refuse memory-only Zero");
        assert!(matches!(
            env.elaborate_file("import M (C)\ndata MemoryLocal = MkMemoryLocal\ninstance C MemoryLocal { marker = True }"),
            Err(ElabError::KernelRejected {
                error: ken_kernel::KernelError::TypeMismatch { .. }, ..
            })
        ), "memory-selected Nat telescope must refuse file-only True");
    }

    /// Promise class: durable invariant (spec 33 §§3.3, 5.3–5.5, 39 §6).
    /// MEASURED: file A.Foo and independent M.Foo keep their checked-head
    /// registry keys and dictionaries; a use of the new head selects M's
    /// dictionary. CLAIMED: a later bare Foo with a distinct checked ID
    /// does not erase the earlier provider's identity. THE GAP: a later
    /// user declaration replacing a dictionary is a separate successor WP.
    #[test]
    fn rebound_head_instances_keep_both_checked_providers() {
        let root = inline_owner_root(
            "pub class Pick carrier { selected : Bool }\npub data Foo = MkOldFoo\ninstance Pick Foo { selected = True }\n",
        );
        fs::write(
            root.path().join("P.ken"),
            "export A (Pick, Foo, Pick_instance_Foo)\n",
        ).expect("write provider facade");
        let mut env = ElabEnv::new().expect("prelude");
        env.elaborate_module_from_roots(&[root.path().to_path_buf()], "P")
            .expect("file provider and its dictionary export");
        let class_id = env.globals["A.Pick"];
        let old_head = env.globals["A.Foo"];
        let old_dictionary = env.globals["A.Pick_instance_A.Foo"];
        assert_eq!(
            env.module_state.file_export_ids["P"]["P"]["Pick_instance_Foo"],
            old_dictionary,
            "provider's checked export must retain the old dictionary ID"
        );
        env.resolution_provenance.clear();
        let results = env.elaborate_file_v1(
            "module M { import P (Pick) pub data Foo = MkNewFoo instance Pick Foo { selected = False } const selected : Bool where Pick Foo = d.selected }",
        ).expect("new distinct-path head, dictionary and use in one scope");
        let new_head = env.globals["M.Foo"];
        let new_dictionary = env.class_env.instances_by_id
            [&(class_id, crate::classes::InstanceHeadKey::Global(new_head))]
            .instance_id;
        assert_ne!(old_head, new_head);
        assert_ne!(old_dictionary, new_dictionary);
        assert!(results.iter().any(|result| result.def_id == new_head));
        assert!(results.iter().any(|result| result.def_id == new_dictionary));
        assert_eq!(
            env.module_state.file_export_ids["P"]["P"]["Pick_instance_Foo"],
            old_dictionary,
            "the file provider keeps its immutable checked export"
        );
        use crate::classes::InstanceHeadKey;
        assert_eq!(
            env.class_env.instances_by_id[&(class_id, InstanceHeadKey::Global(old_head))].instance_id,
            old_dictionary
        );
        assert_eq!(
            env.class_env.instances_by_id[&(class_id, InstanceHeadKey::Global(new_head))].instance_id,
            new_dictionary
        );
        assert_eq!(
            env.resolution_provenance.last().map(|entry| entry.instance_id),
            Some(new_dictionary),
            "where Pick Foo on the new Foo selects the rebound dictionary"
        );
    }

    /// Promise class: durable invariant (spec 33 §§5.3–5.5, 39 §6).
    ///
    /// MEASURED: A.C and M.C instances on the SAME Nat head coexist because
    /// their class IDs differ. File and memory `where` lookups select their
    /// own admitted dictionary rather than a bare class spelling.
    /// THE GAP: the parameterized-head matcher is checked separately.
    #[test]
    fn same_head_class_instances_search_by_selected_provider_identity() {
        let root = inline_owner_root(
            "pub class C a { marker : Bool }\ninstance C Nat { marker = True }\n",
        );
        fs::write(root.path().join("B.ken"),
            "import A (C)\nconst file_selected : Bool where C Nat = d.marker\n",
        ).expect("write file dictionary search");
        let mut env = ElabEnv::new().expect("base environment");
        let roots = [root.path().to_path_buf()];
        env.elaborate_module_from_roots(&roots, "A")
            .expect("file class and dictionary checked");
        let file_id = env.module_state.file_export_ids["A"]["A"]["C"];
        let nat_id = env.globals["Nat"];
        let file_dictionary = env.class_env.instances_by_id
            [&(file_id, crate::classes::InstanceHeadKey::Global(nat_id))]
            .instance_id;
        env.elaborate_file(
            "module M { pub class C a { marker : Nat } instance C Nat { marker = Zero } }",
        )
        .expect("distinct-path class and dictionary checked");
        let memory_id = env.globals["M.C"];
        assert_ne!(file_id, memory_id);
        assert_eq!(env.globals.insert("A.C".into(), memory_id), Some(file_id));
        let memory_dictionary = env.class_env.instances_by_id[&(
            memory_id, crate::classes::InstanceHeadKey::Global(nat_id)
        )].instance_id;
        assert_ne!(file_dictionary, memory_dictionary);
        env.elaborate_module_from_roots(&roots, "B")
            .expect("file class search selects Bool dictionary");
        assert_eq!(env.resolution_provenance.last().map(|p| p.instance_id), Some(file_dictionary));
        env.elaborate_file("import M (C)\nconst memory_selected : Nat where C Nat = d.marker")
            .expect("memory class search selects Nat dictionary");
        assert_eq!(env.resolution_provenance.last().map(|p| p.instance_id), Some(memory_dictionary));
        for (name, ty) in [("B.file_selected", "Bool"), ("memory_selected", "Nat")] {
            let (_, checked_ty) = env.env.const_type(env.globals[name]).expect("checked result");
            assert_eq!(checked_ty, ken_kernel::Term::indformer(env.globals[ty], vec![]));
        }
    }

    /// Promise class: durable invariant (spec 33 §§5.3–5.5, 39 §6).
    ///
    /// MEASURED: one class's Pair-head builder retains the checked A.Foo
    /// constructor in its pattern. The distinct-path M.Foo does not match
    /// the old builder despite the same bare spelling and Pair head.
    #[test]
    fn fixed_instance_pattern_rejects_same_spelling_other_head_identity() {
        let root = inline_owner_root(
            "pub class C a { marker : Bool }\npub data Foo = MkFoo\ninstance C (Pair Foo a) { marker = True }\n",
        );
        let mut env = ElabEnv::new().expect("base environment");
        let roots = [root.path().to_path_buf()];
        env.elaborate_module_from_roots(&roots, "A")
            .expect("old fixed-head builder checks");
        env.elaborate_file("import A (C,Foo)\nconst selected_old : Bool where C (Pair Foo Nat) = d.marker")
            .expect("old Foo matches its checked builder");
        let old_foo = env.module_state.file_export_ids["A"]["A"]["Foo"];
        env.elaborate_file("module M { pub data Foo = MkNewFoo }")
            .expect("second Foo has a distinct lawful module path");
        let new_foo = env.globals["M.Foo"];
        assert_ne!(old_foo, new_foo);
        let result = env.elaborate_file(
            "import M (Foo as NewFoo)\nconst wrong : Bool where C (Pair NewFoo Nat) = d.marker",
        );
        assert!(matches!(result, Err(ElabError::NoInstance { ref class, ref ty, .. })
            if class == "A.C" && ty == "Pair"),
            "wrong fixed constructor must fail during candidate match: {result:?}");
    }

    /// Promise class: durable invariant (spec 33 §§3.2–3.3, 5.2; 36 §1.6).
    ///
    /// MEASURED: an imported bound dictionary uses checked file A.C's proc
    /// marker with a distinct-path pure M.C in scope. An inverse import of M
    /// remains pure; a bare class spelling cannot select a different owner.
    #[test]
    fn bound_dictionary_purity_uses_selected_class_id() {
        let root = inline_owner_root("pub class C a { proc step : a ->[FS] a }\n");
        fs::write(root.path().join("B.ken"),
            "import A (C)\nfn rejected (d : C Int) (x : Int) : Int = d.step x\n",
        ).expect("write pure caller of proc field");
        let mut env = ElabEnv::new().expect("base environment");
        let roots = [root.path().to_path_buf()];
        env.elaborate_module_from_roots(&roots, "A")
            .expect("file class declares proc field");
        let file_id = env.module_state.file_export_ids["A"]["A"]["C"];
        env.elaborate_file("module M { pub class C a { step : a -> a } }")
            .expect("independent memory class declares ordinary field");
        let memory_id = env.globals["M.C"];
        assert_ne!(file_id, memory_id);
        assert_eq!(env.globals.insert("A.C".into(), memory_id), Some(file_id));
        let refused = env.elaborate_module_from_roots(&roots, "B");
        assert!(matches!(refused, Err(ElabError::TypeMismatch { ref reason, .. })
            if reason.contains("false purity or effect escape") || reason.contains("EffectEscapes")),
            "file proc classification cannot be borrowed as pure from memory: {refused:?}");
        env.elaborate_file("import M (C)\nfn allowed (d : C Int) (x : Int) : Int = d.step x")
            .expect("memory class's unmarked pure projection remains available");
    }

    /// Promise class: durable invariant (spec 33 §§5.2–5.4, 36 §1.6).
    ///
    /// MEASURED: an instance prerequisite binder uses file A.C's proc
    /// metadata despite a distinct-path pure M.C; the inverse M-selected
    /// class permits the same shape. This reaches the
    /// instance-field purity gate rather than only a top-level bound caller.
    #[test]
    fn constrained_instance_field_purity_tracks_imported_class_id() {
        let root = inline_owner_root("pub class C a { proc step : a ->[FS] a }\n");
        fs::write(root.path().join("B.ken"),
            "import A (C)\nclass Sink a { fn step : Int -> Int }\ndata Local = MkLocal\ninstance Sink Local where (chosen : C Int) { step = chosen.step }\n",
        ).expect("write rejected constrained file instance");
        fs::write(root.path().join("BP.ken"),
            "import A (C)\nclass SinkP a { proc step : Int ->[FS] Int }\ndata LocalP = MkLocalP\ninstance SinkP LocalP where (chosen : C Int) { step = chosen.step }\n",
        ).expect("write accepted constrained file instance");
        let mut env = ElabEnv::new().expect("base environment");
        let roots = [root.path().to_path_buf()];
        env.elaborate_module_from_roots(&roots, "A")
            .expect("file class proc field checked");
        let file_id = env.module_state.file_export_ids["A"]["A"]["C"];
        env.elaborate_file("module M { pub class C a { step : a -> a } }")
            .expect("distinct-path pure class checked");
        let decoy_id = env.globals["M.C"];
        assert_ne!(file_id, decoy_id);
        assert_eq!(env.globals.insert("A.C".into(), decoy_id), Some(file_id));
        let refused = env.elaborate_module_from_roots(&roots, "B");
        assert!(matches!(refused, Err(ElabError::TypeMismatch { ref reason, .. })
            if reason.contains("Sink.step") && reason.contains("effectful")),
            "file-selected proc prerequisite cannot inhabit a marked fn field: {refused:?}");
        env.elaborate_module_from_roots(&roots, "BP")
            .expect("file proc prerequisite builds a proc instance field");
        let file_sink = env
            .globals
            .get("BP.SinkP")
            .and_then(|id| env.class_env.class_by_id(*id))
            .expect("file SinkP checked")
            .projection
            .type_id;
        let local_head = env.globals["BP.LocalP"];
        let info = &env.class_env.instances_by_id[&(
            file_sink, crate::classes::InstanceHeadKey::Global(local_head)
        )];
        assert_eq!(info.constraints.len(), 1);
        assert_eq!(info.constraints[0].class_id, file_id);
        assert!(matches!(&info.constraints[0].core_type, ken_kernel::Term::App(class, _)
            if matches!(class.as_ref(), ken_kernel::Term::Const { id, .. } if *id == file_id)));
        env.elaborate_file(
            "import M (C)\nclass MemorySink a { fn step : Int -> Int }\ndata MemoryLocal = MkMemoryLocal\ninstance MemorySink MemoryLocal where (chosen : C Int) { step = chosen.step }",
        ).expect("memory-selected pure prerequisite permits marked fn implementation");
    }

    /// Promise class: durable invariant (spec 33 §5.2, 39 §6.2).
    ///
    /// MEASURED: a later class or record in another root unit cannot take an
    /// admitted record's spelling; its checked projection and globals binding
    /// remain attached to the original GlobalId. CLAIMED: a refused package
    /// duplicate cannot replace the record owner. THE GAP: identity behavior
    /// for distinct qualified owners is exercised by the sibling tests.
    #[test]
    fn checked_record_owner_survives_refused_same_spelling_occupancy() {
        let mut env = ElabEnv::new().expect("base environment");
        env.elaborate_decl("record Shared { x : Bool }")
            .expect("first record owner");
        let record_id = env.globals["Shared"];
        for later in [
            "class Shared a { marker : Bool }",
            "record Shared { y : Int }",
        ] {
            let error = env.elaborate_decl(later).expect_err("package duplicate must refuse");
            assert!(matches!(error, ElabError::DuplicateDefinition { name, .. } if name == "Shared"));
            assert_eq!(env.globals["Shared"], record_id);
            assert!(env
                .globals
                .get("Shared")
                .and_then(|id| env.class_env.class_by_id(*id))
                .is_none());
            assert!(env.class_env.class_by_id(record_id).is_none());
            assert_eq!(
                env.class_env.projection_by_type_id(record_id).unwrap().field_names,
                ["x"]
            );
        }
    }

    /// Promise class: durable invariant (spec 33 §§3.2–3.3, 5.6).
    ///
    /// MEASURED: `derive` carries selected class and head IDs from file A
    /// and independent inline M, whose bare class/type spellings overlap.
    /// The checked generated dictionaries have distinct exact kernel types.
    #[test]
    fn derive_keeps_selected_class_and_data_ids_after_shadow() {
        let root = inline_owner_root("pub class Marker a { }\npub data Target = MkTarget\n");
        fs::write(root.path().join("B.ken"),
            "import A (Marker, Target)\nderive Marker for Target\n",
        ).expect("write file derive client");
        let mut env = ElabEnv::new().expect("base environment");
        let roots = [root.path().to_path_buf()];
        env.elaborate_module_from_roots(&roots, "A")
            .expect("file providers checked");
        let ids = &env.module_state.file_export_ids["A"]["A"];
        let file_class = ids["Marker"];
        let file_head = ids["Target"];
        env.elaborate_file("module M { pub class Marker a { } pub data Target = MkMemoryTarget }")
            .expect("distinct-path memory providers checked");
        let memory_class = env.globals["M.Marker"];
        let memory_head = env.globals["M.Target"];
        assert_ne!((file_class, file_head), (memory_class, memory_head));
        assert_eq!(
            env.globals.insert("A.Marker".into(), memory_class),
            Some(file_class)
        );
        assert_eq!(
            env.globals.insert("A.Target".into(), memory_head),
            Some(file_head)
        );
        env.elaborate_module_from_roots(&roots, "B")
            .expect("file derive uses file providers");
        env.elaborate_file("import M (Marker,Target)\nderive Marker for Target")
            .expect("memory derive uses independent memory providers");
        for (class_id, head_id) in [(file_class, file_head), (memory_class, memory_head)] {
            let info = env.class_env.instances_by_id.get(&(
                class_id, crate::classes::InstanceHeadKey::Global(head_id)
            )).expect("derived instance keyed by both checked identities");
            let (_, checked_ty) = env.env.const_type(info.instance_id).expect("checked derive");
            assert!(matches!(checked_ty, ken_kernel::Term::App(class, head)
                if matches!(class.as_ref(), ken_kernel::Term::Const { id, .. } if *id == class_id)
                && matches!(head.as_ref(), ken_kernel::Term::IndFormer { id, .. } if *id == head_id)));
        }
    }

    /// Promise class: durable invariant (spec 33 §§3.1–3.3).
    ///
    /// MEASURED: a file-owned inductive former and checked independent
    /// decoy differ in ID even when globals["A.T"] points at the decoy. A
    /// strict imported annotation in both type positions retains file A.T.
    /// CLAIMED: type elaboration consumes the same provider identity as term
    /// elaboration. THE GAP: asserting both Pi branches prevents a body-only
    /// repair from being mistaken for a type-position repair.
    #[test]
    fn file_import_retains_checked_type_identity_across_same_name_memory_owner() {
        let root = inline_owner_root("pub data T = MkT\n");
        fs::write(
            root.path().join("B.ken"),
            "import A as K\nfn selected (x : K.T) : K.T = x\n",
        )
        .expect("write file-backed type-position client");
        let mut env = ElabEnv::new().expect("base environment");
        env.elaborate_module_from_roots(&[root.path().to_path_buf()], "A")
            .expect("file A declares an inductive former");
        let file = env.globals["A.T"];
        env.elaborate_file("module Decoy { pub data T = Other }")
            .expect("independent checked decoy former");
        let memory = env.globals["Decoy.T"];
        assert_ne!(file, memory);
        assert_eq!(env.globals.insert("A.T".into(), memory), Some(file));
        env.elaborate_module_from_roots(&[root.path().to_path_buf()], "B")
            .expect("checked type positions select file A");
        let (_, checked_type) = env.env.const_type(env.globals["B.selected"])
            .expect("selected declaration has a checked type");
        match checked_type {
            ken_kernel::Term::Pi(domain, codomain) => {
                assert_eq!(*domain, ken_kernel::Term::IndFormer { id: file, level_args: vec![] });
                assert_eq!(*codomain, ken_kernel::Term::IndFormer { id: file, level_args: vec![] });
            }
            other => panic!("expected selected file Pi, got {other:?}"),
        }
    }

    /// Promise class: durable invariant (spec 33 §§3.1–3.3).
    ///
    /// MEASURED: file A's exported constructor stays distinct from a checked
    /// non-constructor decoy placed in globals["A.MkT"] by the test.
    /// CLAIMED: an imported constructor pattern uses its selected checked ID.
    /// THE GAP: the matching term and type both select the same file family.
    #[test]
    fn file_import_constructor_pattern_keeps_provider_checked_identity() {
        let root = inline_owner_root("pub data T = MkT\nexport MkT\n");
        fs::write(
            root.path().join("B.ken"),
            "import A as K\nfn matched (x : K.T) : Nat = match x { K.MkT ↦ Zero }\n",
        )
        .expect("write constructor-pattern client");
        let mut env = ElabEnv::new().expect("base environment");
        env.elaborate_module_from_roots(&[root.path().to_path_buf()], "A")
            .expect("file A explicitly exports its constructor");
        let file_ctor = env.globals["A.MkT"];
        let file_former = env.globals["A.T"];
        env.elaborate_file("module Decoy { pub const MkT : Nat = Zero }")
            .expect("independent non-constructor decoy");
        let decoy = env.globals["Decoy.MkT"];
        assert_ne!(file_ctor, decoy);
        assert_eq!(env.globals.insert("A.MkT".into(), decoy), Some(file_ctor));
        env.elaborate_module_from_roots(&[root.path().to_path_buf()], "B")
            .expect("imported file pattern selects the checked constructor");
        assert!(env.env.constructor(file_ctor).is_some());
        let (_, checked_type) = env.env.const_type(env.globals["B.matched"])
            .expect("matched has a checked function type");
        match checked_type {
            ken_kernel::Term::Pi(domain, _) => {
                assert_eq!(*domain, ken_kernel::Term::IndFormer { id: file_former, level_args: vec![] });
            }
            other => panic!("matched was not a function: {other:?}"),
        }
    }

    /// Promise class: durable invariant (spec 33 §§3.1–3.3).
    ///
    /// MEASURED: a repeated file A.leak selective binding is idempotent;
    /// a foreign inline A cannot claim the same canonical path in either
    /// order without an owner clash and no writes. CLAIMED: two selected
    /// IDs under one canonical provider path are source-unreachable after
    /// owner gating. THE GAP: distinct-path imports check bare-name clashes.
    #[test]
    fn selective_import_distinguishes_same_spelling_providers_and_same_idempotence() {
        let root = inline_owner_root("pub const leak : Nat = Zero\n");
        let mut env = ElabEnv::new().expect("base environment");
        let roots = [root.path().to_path_buf()];
        env.elaborate_module_from_roots(&roots, "A")
            .expect("first file provider checked");
        let file_id = env.globals["A.leak"];
        env.elaborate_file("import A (leak)\nconst same : Nat = leak")
            .expect("selective file binding checked");
        env.elaborate_file("import A (leak)\nconst again : Nat = leak")
            .expect("repeat of one checked ID is idempotent");
        for name in ["same", "again"] {
            let (_, body) = env.env.transparent_body(env.globals[name]).expect("checked body");
            match body {
                ken_kernel::Term::Const { id, .. } => assert_eq!(id, file_id),
                other => panic!("{name} did not select file ID: {other:?}"),
            }
        }
        let inline = "module A { pub const leak : Nat = Suc Zero }";
        assert_owner_clash_without_writes(&mut env, "A", |env| env.elaborate_file(inline));
        assert_eq!(env.globals["A.leak"], file_id);
        let mut memory_first = ElabEnv::new().expect("base environment");
        memory_first
            .elaborate_file(inline)
            .expect("first in-memory owner A");
        assert_owner_clash_without_writes(&mut memory_first, "A", |env| {
            env.elaborate_module_from_roots(&roots, "A")
        });
    }

    /// Promise class: durable invariant (spec 33 §§3.1–3.3).
    ///
    /// MEASURED: facade and in-scope re-exports of file A.leak retain its
    /// checked ID while globals["A.leak"] holds an independent checked decoy.
    /// CLAIMED: a second module interface republishes provider identity,
    /// not its canonical spelling's current mutable lookup. THE GAP: both
    /// facade and in-scope paths are independently read in checked bodies.
    #[test]
    fn file_reexports_preserve_provider_id_through_facade_and_in_scope() {
        let root = inline_owner_root("pub const leak : Nat = Zero\n");
        for (name, source) in [
            ("P.ken", "export A (leak as facade)\n"),
            ("Q.ken", "import A (leak)\nexport leak as facade\n"),
            ("B.ken", "import P as PF\nimport Q as QS\nconst from_facade : Nat = PF.facade\nconst from_in_scope : Nat = QS.facade\n"),
        ] {
            fs::write(root.path().join(name), source).expect("write provider-ID relay");
        }
        let mut env = ElabEnv::new().expect("base environment");
        env.elaborate_module_from_roots(&[root.path().to_path_buf()], "A")
            .expect("file A checked");
        let file_id = env.globals["A.leak"];
        env.elaborate_file("module Decoy { pub const leak : Nat = Suc Zero }")
            .expect("independent decoy checked");
        let decoy_id = env.globals["Decoy.leak"];
        assert_ne!(file_id, decoy_id);
        assert_eq!(env.globals.insert("A.leak".into(), decoy_id), Some(file_id));
        env.elaborate_module_from_roots(&[root.path().to_path_buf()], "B")
            .expect("file re-exports carry the original checked provider");
        for name in ["B.from_facade", "B.from_in_scope"] {
            let (_, body) = env.env.transparent_body(env.globals[name]).expect("checked body");
            match body {
                ken_kernel::Term::Const { id, .. } => assert_eq!(id, file_id, "{name}"),
                other => panic!("{name} did not select file leaf: {other:?}"),
            }
        }
    }

    /// Promise class: durable invariant (spec 33 §§3.1–3.3).
    ///
    /// MEASURED: file prop intros remain selected through aliases, facade
    /// and in-scope paths after globals["A.HasProof.intro"] is overwritten
    /// with a checked independent decoy. CLAIMED: selectors carry
    /// their owning file family's checked helper ID. THE GAP: both checked
    /// body and type must originate from the file, not the memory impostor.
    #[test]
    fn file_prop_intro_reexports_retain_checked_helper_identity() {
        let root = inline_owner_root(
            "pub prop HasProof (a : Type) : Omega where { intro : HasProof a }\n",
        );
        for (name, source) in [
            ("P.ken", "export A (HasProof as Proof)\n"),
            ("Q.ken", "import A (HasProof)\nexport HasProof as Claim\n"),
            ("B.ken", "import A as K\nimport P as F\nimport Q as I\ntheorem direct (a : Type) : K.HasProof a = K.HasProof.intro a\ntheorem facade (a : Type) : F.Proof a = F.Proof.intro a\ntheorem in_scope (a : Type) : I.Claim a = I.Claim.intro a\n"),
        ] {
            fs::write(root.path().join(name), source).expect("write prop selector relay");
        }
        let mut env = ElabEnv::new().expect("base environment");
        env.elaborate_module_from_roots(&[root.path().to_path_buf()], "A")
            .expect("file prop family checked");
        let file_intro = env.globals["A.HasProof.intro"];
        env.elaborate_file("module Decoy.HasProof { pub const intro : Nat = Zero }")
            .expect("independent checked decoy intro");
        let decoy_id = env.globals["Decoy.HasProof.intro"];
        assert_ne!(file_intro, decoy_id);
        assert_eq!(
            env.globals.insert("A.HasProof.intro".into(), decoy_id),
            Some(file_intro)
        );
        env.elaborate_module_from_roots(&[root.path().to_path_buf()], "B")
            .expect("file family selectors keep their owning intro");
        for name in ["B.direct", "B.facade", "B.in_scope"] {
            let (_, body) = env.env.transparent_body(env.globals[name]).expect("checked proof");
            match body {
                ken_kernel::Term::Lam(_, body) => match *body {
                    ken_kernel::Term::App(head, _) => match *head {
                        ken_kernel::Term::Const { id, .. }
                        | ken_kernel::Term::Constructor { id, .. } => assert_eq!(id, file_intro, "{name}"),
                        other => panic!("{name}: wrong prop intro head {other:?}"),
                    },
                    other => panic!("{name}: wrong prop intro body {other:?}"),
                },
                other => panic!("{name}: expected one-parameter proof, got {other:?}"),
            }
        }
    }

    /// Promise class: durable invariant (spec 33 §§3.1–3.3).
    ///
    /// MEASURED: file A's effectful checked proc and a distinct-path pure
    /// const differ in declared row, even when globals["A.f"] points at the
    /// pure decoy. The pure strict importer refuses; FS-qualified accepts.
    /// CLAIMED: imported checked identity selects both the body and its row.
    /// THE GAP: memory A's ambient spelling is pure, so name-keyed row lookup
    /// would admit the wrong source; the positive rules out blanket rejection.
    #[test]
    fn file_import_uses_checked_provider_effect_row_under_name_collision() {
        let root = inline_owner_root("pub proc f : Nat visits [FS] = Zero\n");
        for (name, source) in [
            ("Bad.ken", "import A as K\nconst bad : Nat = K.f\n"),
            ("Good.ken", "import A as K\nproc good : Nat visits [FS] = K.f\n"),
        ] {
            fs::write(root.path().join(name), source).expect("write effect-row client");
        }
        let mut env = ElabEnv::new().expect("base environment");
        env.elaborate_module_from_roots(&[root.path().to_path_buf()], "A")
            .expect("effectful file provider checked");
        let file_id = env.globals["A.f"];
        env.elaborate_file("module Decoy { pub const f : Nat = Zero }")
            .expect("pure independent decoy checked");
        let decoy_id = env.globals["Decoy.f"];
        assert_ne!(file_id, decoy_id);
        assert_eq!(env.globals.insert("A.f".into(), decoy_id), Some(file_id));
        match env.elaborate_module_from_roots(&[root.path().to_path_buf()], "Bad") {
            Err(ElabError::TypeMismatch { reason, .. }) => {
                assert!(reason.contains("false purity"), "wrong refusal: {reason}");
            }
            other => panic!("pure file client must reject file FS row: {other:?}"),
        }
        env.elaborate_module_from_roots(&[root.path().to_path_buf()], "Good")
            .expect("declaring file FS row permits the same selected binding");
        let (_, body) = env.env.transparent_body(env.globals["Good.good"])
            .expect("effect-compatible client has checked body");
        match body {
            ken_kernel::Term::Const { id, .. } => assert_eq!(id, file_id),
            other => panic!("effectful client selected the wrong body: {other:?}"),
        }
    }

    /// Promise class: durable invariant (spec 33 §§3.1–3.3).
    ///
    /// MEASURED: selective import of a real exported prop family does not
    /// grant an arbitrary same-spelling private selector from another unit;
    /// the authorized `.intro` positive is exercised by the preceding test.
    /// CLAIMED: a family selector is checked against its provider's public
    /// member table. THE GAP: the error and span prove this is name refusal,
    /// not a later type mismatch or failed import.
    #[test]
    fn selective_file_family_refuses_an_external_private_selector() {
        let root = inline_owner_root(
            "pub prop HasProof (a : Type) : Omega where { intro : HasProof a }\n",
        );
        let bad = "import A (HasProof)\nconst denied : Nat = HasProof.private\n";
        fs::write(root.path().join("B.ken"), bad).expect("write private selector client");
        let mut env = ElabEnv::new().expect("base environment");
        env.elaborate_module_from_roots(&[root.path().to_path_buf()], "A")
            .expect("file family and intro checked");
        env.elaborate_file("module Decoy.HasProof { pub const private : Nat = Zero }")
            .expect("independent private-leaf decoy checked");
        let decoy = env.globals["Decoy.HasProof.private"];
        assert_eq!(env.globals.insert("A.HasProof.private".into(), decoy), None);
        let at = bad.find("HasProof.private").expect("single private selector");
        match env.elaborate_module_from_roots(&[root.path().to_path_buf()], "B") {
            Err(ElabError::UnboundName { name, span }) => {
                assert_eq!(name, "HasProof.private");
                assert_eq!((span.start, span.end), (at, at + "HasProof.private".len()));
            }
            other => panic!("private family selector must not resolve: {other:?}"),
        }
        assert!(!env.globals.contains_key("B.denied"));
    }

    /// Promise class: durable invariant (spec 33 §§3.1–3.3, §8.2).
    ///
    /// MEASURED: `proof same for K.id` selects the file owner's checked
    /// attached proof even when the mutable global-name map is pointed to an
    /// independently checked proof ID at that canonical spelling. A second
    /// source proof of the SAME subject and proof name is refused as a duplicate,
    /// so this map perturbation exercises the downstream consumer seam directly.
    /// CLAIMED: attached selectors carry a checked provider ID. THE GAP:
    /// memory's extra proof is checked, not an invented/unknown ID.
    #[test]
    fn file_attached_proof_selector_retains_checked_provider_id() {
        let root = inline_owner_root(
            "pub fn id (x : Nat) : Nat = x\n\
             pub proof same for id (x : Nat) : Eq Nat (id x) x = Refl\n",
        );
        fs::write(
            root.path().join("B.ken"),
            "import A as K\ntheorem selected (x : Nat) : Eq Nat (K.id x) x = (proof same for K.id) x\n",
        )
        .expect("write file-backed attached-proof client");
        let mut env = ElabEnv::new().expect("base environment");
        env.elaborate_module_from_roots(&[root.path().to_path_buf()], "A")
            .expect("file attached proof checked");
        let file_proof = env.globals["A.id::same"];
        env.elaborate_file(
            "module Decoy { pub fn id (x : Nat) : Nat = x\n\
             pub proof extra for id (x : Nat) : Eq Nat (id x) x = Refl }",
        )
        .expect("distinct-path owner checks a different attached proof");
        let memory_proof = env.globals["Decoy.id::extra"];
        assert_ne!(file_proof, memory_proof);
        assert_eq!(env.globals.insert("A.id::same".to_string(), memory_proof), Some(file_proof));
        env.elaborate_module_from_roots(&[root.path().to_path_buf()], "B")
            .expect("file attached proof selector uses file's checked ID");
        let (_, body) = env.env.transparent_body(env.globals["B.selected"])
            .expect("proof client has checked body");
        let ken_kernel::Term::Lam(_, body) = body else {
            panic!("selected should bind one argument: {body:?}");
        };
        let ken_kernel::Term::App(head, _) = *body else {
            panic!("selected should apply file proof: {body:?}");
        };
        assert!(matches!(head.as_ref(), ken_kernel::Term::Const { id, .. } if *id == file_proof));

        fs::write(
            root.path().join("Selective.ken"),
            "import A (id)\ntheorem selected (x : Nat) : Eq Nat (id x) x = id::same x\n",
        )
        .expect("write selective attached-proof client");
        env.elaborate_module_from_roots(&[root.path().to_path_buf()], "Selective")
            .expect("selective subject retains the checked attached-proof ID");
        let (_, body) = env.env.transparent_body(env.globals["Selective.selected"])
            .expect("selective proof client has a checked body");
        let ken_kernel::Term::Lam(_, body) = body else {
            panic!("selective proof should bind one argument: {body:?}");
        };
        let ken_kernel::Term::App(head, _) = *body else {
            panic!("selective proof should apply checked helper: {body:?}");
        };
        assert!(matches!(head.as_ref(), ken_kernel::Term::Const { id, .. } if *id == file_proof));

        fs::write(
            root.path().join("Bad.ken"),
            "import A as K\ntheorem denied (x : Nat) : Eq Nat (K.id x) x = (proof extra for K.id) x\n",
        )
        .expect("write memory-only attached-proof negative");
        match env.elaborate_module_from_roots(&[root.path().to_path_buf()], "Bad") {
            Err(ElabError::UnboundName { name, .. }) => assert_eq!(name, "A.id::extra"),
            other => panic!("file import cannot borrow memory-only proof: {other:?}"),
        }
        fs::write(
            root.path().join("BadDirect.ken"),
            "import A (id)\ntheorem denied (x : Nat) : Eq Nat (id x) x = id::extra x\n",
        )
        .expect("write memory-only selective selector negative");
        match env.elaborate_module_from_roots(&[root.path().to_path_buf()], "BadDirect") {
            Err(ElabError::UnboundName { name, .. }) => assert_eq!(name, "A.id::extra"),
            other => panic!("selective file subject cannot borrow memory proof: {other:?}"),
        }
        env.elaborate_file(
            "import Decoy as M\ntheorem memory_selected (x : Nat) : Eq Nat (M.id x) x = (proof extra for M.id) x",
        )
        .expect("independent memory importer selects its own attached proof");
        let (_, body) = env.env.transparent_body(env.globals["memory_selected"])
            .expect("memory proof has a checked body");
        let ken_kernel::Term::Lam(_, body) = body else {
            panic!("memory proof should bind one argument: {body:?}");
        };
        let ken_kernel::Term::App(head, _) = *body else {
            panic!("memory proof should apply selected helper: {body:?}");
        };
        assert!(matches!(head.as_ref(), ken_kernel::Term::Const { id, .. } if *id == memory_proof));
    }

    /// Promise class: durable invariant (spec 33 §§3.1–3.3, §6).
    ///
    /// MEASURED: file A.<+> keeps its checked ID and right fixity when a
    /// distinct-path left-fixity operator occupies globals["A.<+>"].
    /// CLAIMED: both reassociation
    /// and operator elaboration consume the selected ID. THE GAP: the exact
    /// right-nested checked term distinguishes either wrong fixity or ID.
    #[test]
    fn file_operator_import_retains_checked_id_and_fixity() {
        let root = inline_owner_root(
            "pub fn <+> (a : Nat) (b : Nat) : Nat = a\ninfixr 5 <+>\n",
        );
        fs::write(
            root.path().join("B.ken"),
            "import A (<+>)\nfn selected (a : Nat) (b : Nat) (c : Nat) : Nat = a <+> b <+> c\n",
        )
        .expect("write operator client");
        let mut env = ElabEnv::new().expect("base environment");
        env.elaborate_module_from_roots(&[root.path().to_path_buf()], "A")
            .expect("file operator and fixity checked");
        let file_op = env.globals["A.<+>"];
        env.elaborate_file(
            "module Decoy { pub fn <+> (a : Nat) (b : Nat) : Nat = b\ninfixl 5 <+> }",
        )
        .expect("independent operator with left fixity checked");
        let memory_op = env.globals["Decoy.<+>"];
        assert_ne!(file_op, memory_op);
        assert_eq!(env.globals.insert("A.<+>".into(), memory_op), Some(file_op));
        assert_eq!(env.fixities[&file_op].associativity, crate::ast::FixityAssoc::Right);
        assert_eq!(env.fixities[&memory_op].associativity, crate::ast::FixityAssoc::Left);
        env.elaborate_module_from_roots(&[root.path().to_path_buf()], "B")
            .expect("file operator wins over the unrelated memory identity");
        let (_, body) = env.env.transparent_body(env.globals["B.selected"])
            .expect("operator client has checked body");
        let mut expr = &body;
        for _ in 0..3 {
            let ken_kernel::Term::Lam(_, next) = expr else {
                panic!("expected three parameters, got {expr:?}");
            };
            expr = next;
        }
        fn applied(term: &ken_kernel::Term, file_op: GlobalId) -> (&ken_kernel::Term, &ken_kernel::Term) {
            let ken_kernel::Term::App(first, rhs) = term else {
                panic!("expected saturated infix application: {term:?}");
            };
            let ken_kernel::Term::App(op, lhs) = first.as_ref() else {
                panic!("expected operator application: {first:?}");
            };
            assert!(matches!(op.as_ref(), ken_kernel::Term::Const { id, .. } if *id == file_op));
            (lhs.as_ref(), rhs.as_ref())
        }
        let (a, rest) = applied(expr, file_op);
        assert_eq!(*a, ken_kernel::Term::Var(2));
        let (b, c) = applied(rest, file_op);
        assert_eq!(*b, ken_kernel::Term::Var(1));
        assert_eq!(*c, ken_kernel::Term::Var(0));
    }

    /// Promise class: durable invariant (spec 33 §§3.1–3.3).
    ///
    /// MEASURED: B imports file A as K and reaches A's real N.own, but not
    /// the independently checked in-memory A.N.Q.leak, cold or preloaded.
    /// CLAIMED: imported file owners carry their own inline edge provenance,
    /// not process-global edges. THE GAP: the own-Q positive above ensures
    /// imported modules are not simply denied all descendants.
    #[test]
    fn imported_file_owner_refuses_an_external_same_spelling_grandchild() {
        let root = inline_owner_root("module N { pub const own : Nat = Zero }\n");
        fs::write(
            root.path().join("Good.ken"),
            "import A as K\nconst selected : Nat = K.N.own\n",
        )
        .expect("write positive imported-owner client");
        let b_source = "import A as K\nconst denied : Nat = K.N.Q.leak\n";
        fs::write(root.path().join("B.ken"), b_source)
            .expect("write negative imported-owner client");
        for preload in [false, true] {
            let mut env = ElabEnv::new().expect("base environment");
            let external = if preload {
                env.elaborate_file("module A.N.Q { pub const leak : Nat = Suc Zero }")
                    .expect("unrelated strict child A.N.Q");
                Some(env.globals["A.N.Q.leak"])
            } else {
                None
            };
            env.elaborate_module_from_roots(&[root.path().to_path_buf()], "Good")
                .expect("file A's own N is reachable through a separate strict file import");
            let (_, selected) = env
                .env
                .transparent_body(env.globals["Good.selected"])
                .expect("positive import has a checked body");
            match selected {
                ken_kernel::Term::Const { id, .. } => assert_eq!(id, env.globals["A.N.own"]),
                other => panic!("file A's child body was not selected: {other:?}"),
            }
            let error = env
                .elaborate_module_from_roots(&[root.path().to_path_buf()], "B")
                .expect_err("file A must not re-export an external inline grandchild");
            let at = b_source
                .find("K.N.Q.leak")
                .expect("one denied grandchild reference");
            match error {
                ElabError::UnboundName { name, span } => {
                    assert_eq!(name, "K.N.Q.leak", "preload={preload}");
                    assert_eq!((span.start, span.end), (at, at + "K.N.Q.leak".len()));
                }
                other => panic!("preload={preload}: wrong refusal: {other:?}"),
            }
            assert_eq!(env.globals.get("A.N.Q.leak").copied(), external);
            assert!(!env.globals.contains_key("B.denied"));
        }
    }

    /// Promise class: durable invariant (spec 33 §§3.1–3.3, 4.1).
    ///
    /// MEASURED: A and P name a grandchild through declaration / import,
    /// alias K reaches it from B, and its private leaf refuses at K.N.Q.s.
    /// CLAIMED: authorization follows every inline declaration edge and
    /// checks the terminal child's own public export map. THE GAP: the
    /// disjoint file-backed control below excludes dotted-spelling inference.
    #[test]
    fn inline_grandchild_preserves_transitive_authority_and_privacy() {
        let root = inline_owner_root(
            "module N { module Q { pub const x : Nat = Zero\n\
             const s : Nat = Suc Zero } }\n\
             const own : Nat = A.N.Q.x\n\
             module P { import N\nconst sibling : Nat = N.Q.x }\n\
             pub const top : Nat = Zero\n",
        );
        let roots = [root.path().to_path_buf()];
        fs::write(
            root.path().join("B.ken"),
            "import A as K\nconst observed : Nat = K.N.Q.x\n",
        )
        .expect("write aliased grandchild client");
        let mut env = ElabEnv::new().expect("base environment");
        env.elaborate_module_from_roots(&roots, "B")
            .expect("every declared inline edge must be available through K");
        for name in ["A.N.Q.x", "A.own", "A.P.sibling", "B.observed"] {
            assert!(env.globals.contains_key(name), "missing {name}");
        }
        fs::write(
            root.path().join("B.ken"),
            "import A as K\nconst denied : Nat = K.N.Q.s\n",
        )
        .expect("write private grandchild client");
        let mut env = ElabEnv::new().expect("base environment");
        match env.elaborate_module_from_roots(&roots, "B") {
            Err(ElabError::UnboundName { name, .. }) => assert_eq!(name, "K.N.Q.s"),
            other => panic!("private grandchild must not escape: {other:?}"),
        }
    }

    /// Promise class: durable invariant (spec 33 §§3.1–3.3).
    ///
    /// MEASURED: an in-memory import of inline A can reach A.top, but not
    /// the independently file-loaded A.N.x. CLAIMED: a file-backed child
    /// never becomes an inline descendant through shared dotted spelling.
    /// THE GAP: the positive A.top import proves A's owner path works.
    #[test]
    fn file_backed_child_never_counts_as_inline_descendant_of_imported_owner() {
        let root = tempfile::tempdir().expect("temporary module root");
        fs::create_dir(root.path().join("A")).expect("write A directory");
        fs::write(root.path().join("A/N.ken"), "pub const x : Nat = Zero\n")
            .expect("write independent file-backed A.N");
        let roots = [root.path().to_path_buf()];
        let mut env = ElabEnv::new().expect("base environment");
        env.elaborate_file("module A { pub const top : Nat = Zero }")
            .expect("create unrelated inline owner");
        env.elaborate_module_from_roots(&roots, "A.N")
            .expect("load the real file-backed child");
        env.elaborate_file("import A\nconst public_control : Nat = A.top\n")
            .expect("A.top is accessible through the imported owner");
        match env.elaborate_file("const denied : Nat = A.N.x\n") {
            Err(ElabError::UnboundName { name, .. }) => assert_eq!(name, "A.N.x"),
            other => panic!("a file-backed A.N must not become inline: {other:?}"),
        }
        assert!(env.globals.contains_key("A.top"));
        assert!(env.globals.contains_key("public_control"));
        assert!(env.globals.contains_key("A.N.x"));
    }

    /// Promise class: durable invariant (spec 33 §3.2, §3.3).
    ///
    /// MEASURED: the roots loader returns exact `UnboundName` for both exported
    /// `M.foo` and `M.bar` when A imports only `M (foo)`. CLAIMED: selective
    /// imports must not grant qualified access. THE GAP: the positive
    /// qualified-import controls below show this is not a missing export.
    #[test]
    fn selective_import_does_not_grant_qualified_access() {
        let root = tempfile::tempdir().expect("temporary module root");
        fs::write(
            root.path().join("M.ken"),
            "pub const foo : Nat = Zero\npub const bar : Nat = Zero\n",
        )
        .expect("write exported provider");
        for qualified in ["M.bar", "M.foo"] {
            fs::write(
                root.path().join("A.ken"),
                format!("import M (foo)\nconst probe : Nat = {qualified}\n"),
            )
            .expect("write selective consumer");
            let mut env = ElabEnv::new().expect("base environment");
            match env.elaborate_module_from_roots(&[root.path().to_path_buf()], "A") {
                Err(ElabError::UnboundName { name, .. }) => assert_eq!(name, qualified),
                other => panic!("selective import must not grant {qualified}: {other:?}"),
            }
        }
    }

    /// Promise class: durable invariant (spec 33 §3.3 per-unit closure).
    ///
    /// MEASURED: a sibling imports and loads M before A refers to `M.bar`.
    /// CLAIMED: the loader cache is not ambient import authority for A. THE
    /// GAP: the sibling must successfully elaborate before A is checked.
    #[test]
    fn sibling_loaded_module_does_not_grant_qualified_access() {
        let root = tempfile::tempdir().expect("temporary module root");
        fs::write(root.path().join("M.ken"), "pub const bar : Nat = Zero\n")
            .expect("write exported provider");
        fs::write(
            root.path().join("Sibling.ken"),
            "import M\nconst seen : Nat = M.bar\n",
        )
        .expect("write sibling importer");
        fs::write(root.path().join("A.ken"), "const probe : Nat = M.bar\n")
            .expect("write unimported consumer");
        let mut env = ElabEnv::new().expect("base environment");
        let roots = [root.path().to_path_buf()];
        env.elaborate_module_from_roots(&roots, "Sibling")
            .expect("sibling must load M and use its qualified export");
        match env.elaborate_module_from_roots(&roots, "A") {
            Err(ElabError::UnboundName { name, .. }) => assert_eq!(name, "M.bar"),
            other => panic!("sibling-loaded M must not grant A access: {other:?}"),
        }
    }

    /// Promise class: durable invariant (spec 33 §3.2).
    ///
    /// MEASURED: the same exported foo is usable via each authorized import
    /// shape at the roots-loader boundary. CLAIMED: only qualified and aliased
    /// imports grant dotted access, while selection binds the bare name. THE
    /// GAP: AC-1's identical-path negative fixtures discriminate the grant.
    #[test]
    fn qualified_alias_and_selective_imports_bind_their_distinct_access_paths() {
        let root = tempfile::tempdir().expect("temporary module root");
        fs::write(root.path().join("M.ken"), "pub const foo : Nat = Zero\n")
            .expect("write exported provider");
        for (module, source) in [
            ("Qualified", "import M\nconst probe : Nat = M.foo\n"),
            ("Aliased", "import M as N\nconst probe : Nat = N.foo\n"),
            ("Selective", "import M (foo)\nconst probe : Nat = foo\n"),
        ] {
            fs::write(root.path().join(format!("{module}.ken")), source).expect("write consumer");
            let mut env = ElabEnv::new().expect("base environment");
            env.elaborate_module_from_roots(&[root.path().to_path_buf()], module)
                .unwrap_or_else(|error| panic!("{module} should elaborate: {error:?}"));
        }
        fs::write(
            root.path().join("AliasOriginal.ken"),
            "import M as N\nconst probe : Nat = M.foo\n",
        )
        .expect("write alias-only consumer using the unbound original prefix");
        let mut env = ElabEnv::new().expect("base environment");
        match env.elaborate_module_from_roots(&[root.path().to_path_buf()], "AliasOriginal") {
            Err(ElabError::UnboundName { name, .. }) => assert_eq!(name, "M.foo"),
            other => panic!("alias must not grant the original prefix: {other:?}"),
        }
    }

    /// `Pub` is a transparent namespace-effect wrapper for the complete
    /// one-level constructible-leaf population. This table intentionally
    /// includes parser-ineligible public forms because the law is about the
    /// constructible AST, not only today's `pub_eligibility` subset.
    ///
    /// The table is manually maintained: the production classifier is
    /// compile-time exhaustive, but adding a non-`Pub` `Decl` leaf also
    /// requires adding its representative here.
    #[test]
    fn pub_wrapper_preserves_complete_owned_leaf_effects() {
        let leaf_sources = [
            ("boundary", "program"),
            ("view", "const local_view : Bool = True"),
            ("space", "space LocalSpace { mut cell : Int = 0 }"),
            ("let", "let local_let : Bool = True"),
            ("prove", "prove local_prove : Bool"),
            ("prop", "prop LocalProp : Omega where { intro : LocalProp }"),
            ("theorem", "theorem local_theorem : Bool = True"),
            ("axiom", "axiom local_axiom : Bool"),
            (
                "attached-proof",
                "proof local_proof for local_subject : Bool = True",
            ),
            ("law", "law LocalLaw (x) { field : Bool }"),
            ("data", "data LocalData = LocalCtor"),
            (
                "explicit-data",
                "data ExplicitData : Type where { ExplicitCtor : ExplicitData }",
            ),
            ("type-alias", "def LocalAlias = Bool"),
            (
                "foreign",
                "foreign local_foreign : Int = \"probe\" \"libc.so\" pure",
            ),
            ("temporal", "temporal local_temporal { always True }"),
            ("record", "record LocalRecord { field : Bool }"),
            ("class", "class LocalClass { field : Bool }"),
            ("instance", "instance LocalClass Bool { field = True }"),
            ("derive", "derive LocalClass for LocalData"),
            ("module", "module LocalModule {}"),
            ("import", "import LocalModule"),
            ("export", "export local_view"),
        ];

        for (label, source) in leaf_sources {
            let mut declarations = parse_decls(source)
                .unwrap_or_else(|error| panic!("{label} leaf must parse: {error}"));
            assert_eq!(
                declarations.len(),
                1,
                "{label} fixture must construct exactly one leaf"
            );
            let leaf = declarations.pop().expect("one checked declaration");
            assert!(
                !matches!(leaf, Decl::Pub(_)),
                "{label} fixture must be a non-Pub leaf"
            );
            let expected = owned_namespace_effect(&leaf);
            let wrapped = Decl::Pub(Box::new(leaf));
            let actual = owned_namespace_effect(&wrapped);
            assert_eq!(actual, expected, "Pub changed the complete {label} effect");
        }
    }
}

#[cfg(test)]
#[path = "modules_reused_env_tests.rs"]
mod reused_env_identity_scrub_tests;
#[cfg(test)]
#[path = "modules_rlet_chain_tests.rs"]
mod rlet_chain_depth_tests;
#[cfg(test)]
mod strict_catalog_home_tests {
    use super::*;


    /// Promise class: durable invariant. MEASURED: each malformed candidate
    /// reaches its own identity, family, owner, or subject gate. CLAIMED: a
    /// malformed home cannot confer an unrelated checked identity. THE GAP:
    /// the pre-source environment has no non-transparent non-family witness;
    /// that error arm has no live bootstrap example on this base.
    /// Promise class: normative compatibility vector. MEASURED: the new
    /// specific floor spelling and pre-source bare spelling share the immutable
    /// bind ID, while the pre-source stable-name snapshot still says `bind`
    /// and the trusted-base set equals its captured pre-source set. CLAIMED:
    /// the alias changes source availability, not kernel identity or trust.
    /// THE GAP: the emitter must continue to use that pre-source snapshot;
    /// its native-symbol tests are independent of this binding check.
    #[test]
    fn itree_bind_alias_keeps_the_pre_source_symbol_and_trust() {
        let env = ElabEnv::new().expect("checked pre-source environment");
        let id = env.prelude_env.bind_id;
        assert_eq!(env.globals["bind"], id, "pre-source original spelling");
        assert_eq!(env.globals["itree_bind"], id, "specific floor alias");
        assert_eq!(env.prelude_env.pre_source_names.get(&id).and_then(|name| name.as_deref()), Some("bind"));
        let trust: std::collections::BTreeSet<_> = env.env.trusted_base().into_iter().collect();
        assert_eq!(trust, env.prelude_env.native_trusted_base);
    }

    #[test]
    fn incomplete_and_cross_home_families_refuse_at_the_checked_gate() {
        let elab = ElabEnv::new().expect("pre-source environment");
        let table = |rows: &[(&str, &str)]| {
            package_home_table(
                &elab.env,
                &elab.globals,
                &elab.module_state.strict_builtin_names,
                &elab.module_state.private_ids,
                rows,
            )
            .expect_err("invalid home must refuse")
            .to_string()
        };
        for (rows, expected) in [
            (
                vec![("A", "BufferWindow")],
                "incomplete checked constructor set",
            ),
            (vec![("A", "MkBufferWindow")], "homed without its family"),
            (
                vec![("A", "BufferWindow"), ("A", "FileOperation.OpReadFile")],
                "also strict ambient",
            ),
            (vec![("A", "OpReadFile")], "no pre-source identity"),
            (
                vec![
                    ("A", "BufferWindow"),
                    ("A", "MkBufferWindow"),
                    ("B", "BufferWindow"),
                ],
                "two homes",
            ),
            (
                vec![("A", "write_all_exact_prefix_prop::exact_prefix")],
                "homed without its subject",
            ),
            (vec![("A", "Nat")], "also strict ambient"),
            (vec![("A", "NoSuchHomeIdentity")], "no pre-source identity"),
        ] {
            let refusal = table(&rows);
            assert!(refusal.contains(expected), "{rows:?}: {refusal}");
        }
        let split = table(&[("A", "BufferWindow"), ("B", "MkBufferWindow")]);
        assert!(
            split.contains("incomplete checked constructor set")
                || split.contains("homed without its family"),
            "split family must refuse on either checked parent/child arm: {split}"
        );
        package_home_table(
            &elab.env,
            &elab.globals,
            &elab.module_state.strict_builtin_names,
            &elab.module_state.private_ids,
            &[("A", "BufferWindow"), ("A", "MkBufferWindow")],
        )
        .expect("complete family is a legal home");

        let abstract_home = [("A", "BufferHandle")];
        let handle = elab.globals["BufferHandle"];
        let constructor = elab.env.inductive(handle).unwrap().constructors[0].id;
        assert!(elab.module_state.private_ids.contains(&constructor));
        package_home_table(
            &elab.env,
            &elab.globals,
            &elab.module_state.strict_builtin_names,
            &elab.module_state.private_ids,
            &abstract_home,
        )
        .expect("entire checked constructor family is private");
        let mut unprivate = elab.module_state.private_ids.clone();
        unprivate.remove(&constructor);
        let refused = package_home_table(
            &elab.env,
            &elab.globals,
            &elab.module_state.strict_builtin_names,
            &unprivate,
            &abstract_home,
        )
        .expect_err("a publicly constructible family needs all members");
        assert!(refused
            .to_string()
            .contains("incomplete checked constructor set"));
    }

    /// Promise class: durable invariant. MEASURED: every bare home spelling
    /// keeps its pre-source checked ID in globals, and the fresh root scope
    /// refuses it unless the captured compiler vocabulary admits it.
    /// CLAIMED: a home grants its identity only through an import. THE GAP:
    /// real_homes_publish_their_pre_source_identities is the import positive.
    #[test]
    fn bare_home_names_keep_pre_source_ids_and_refuse_without_import() {
        let env = ElabEnv::new().expect("pre-source environment");
        let scope = env.module_state.fresh_root_scope();
        let mut refused = 0;
        for &(home, name) in &PRELUDE_PACKAGE_HOMES {
            let id = env
                .module_state
                .package_home_ids(home)
                .iter()
                .find(|(spelling, _)| spelling == name)
                .map(|(_, id)| *id)
                .expect("captured home ID");
            assert_eq!(env.globals.get(name), Some(&id), "{home}.{name}");
            if name.contains("::") {
                continue;
            }
            match resolve_ref(&scope, &HashMap::new(), name, &Span::zero()) {
                Err(ElabError::UnboundName { name: rejected, .. }) => {
                    assert_eq!(rejected, name, "{home}.{name}");
                    refused += 1;
                }
                Ok(resolved) => assert!(
                    resolved == name
                        && (is_prelude_floor_name(name)
                            || scope.kernel_names.contains(name)
                            || is_unshadowable_kernel_name(name)),
                    "{home}.{name} resolved without import: {resolved}"
                ),
                Err(other) => panic!("{home}.{name}: {other:?}"),
            }
        }
        assert!(refused > 0, "the refusal arm must be exercised");
    }

    /// Promise class: durable invariant. MEASURED: capture's exact checked
    /// identities agree with each home's public export IDs after strict load;
    /// System.Error has no home IDs and exports its own Transience, but no
    /// FileOperation floor ID (spec 33 §3.3). CLAIMED: a home grants only its
    /// pre-source IDs, while Error no longer grants the former family.
    /// THE GAP: a separate client tests import visibility and refusal; the
    /// full floor case set is read from the checked inductive, not spellings.
    #[test]
    fn real_homes_publish_their_pre_source_identities() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
        for home in [
            "Capability.Filesystem.Authority",
            "Capability.System.Buffer",
            "Capability.System.IO",
            "Capability.System.Resource",
        ] {
            let mut env = ElabEnv::new().expect("pre-source environment");
            let expected = env.module_state.package_home_ids(home).to_vec();
            assert!(!expected.is_empty(), "{home} must own checked identities");
            for (name, id) in &expected {
                assert_eq!(env.globals.get(name), Some(id));
            }
            env.elaborate_module_from_roots(&[root.clone()], home)
                .unwrap_or_else(|error| panic!("{home} strict load: {error:?}"));
            let published = env.module_state.package_export_ids(home);
            for (name, id) in &expected {
                if !name.contains("::") {
                    assert!(
                        published.contains(id),
                        "{home} did not publish {name} as {id:?}"
                    );
                }
            }
        }

        const ERROR: &str = "Capability.System.Error";
        let mut env = ElabEnv::new().expect("pre-source environment");
        assert!(env.module_state.package_home_ids(ERROR).is_empty());
        let file_operation = env.globals["FileOperation"];
        let family = env
            .env
            .inductive(file_operation)
            .expect("checked FileOperation floor inductive");
        let floor_ids: HashSet<_> = std::iter::once(file_operation)
            .chain(family.constructors.iter().map(|case| case.id))
            .collect();
        env.elaborate_module_from_roots(&[root], ERROR)
            .unwrap_or_else(|error| panic!("{ERROR} strict load: {error:?}"));
        let published = env.module_state.package_export_ids(ERROR);
        assert!(
            published.is_disjoint(&floor_ids),
            "{ERROR} must not re-export the floor FileOperation family"
        );
        let transience = env.globals["Capability.System.Error.Transience"];
        assert!(
            published.contains(&transience) && !floor_ids.contains(&transience),
            "{ERROR} still publishes its own checked Transience"
        );
    }
}

#[cfg(all(test, feature = "catalog-unit-tests"))]
mod cat_numeric_interval_public_export_tests {
    use std::collections::BTreeSet;
    use std::path::PathBuf;

    use crate::ElabEnv;

    const INTERVAL: &str = "Algorithm.Numeric.RationalInterval";

    /// SOURCE: spec/50-stdlib/68-numerical.md; public interval API.
    /// PROMISE CLASS: transition sentinel; a future numerical API extension
    /// must update this roster with the deliberate new public law or operation.
    /// MEASURED: the actual root file export table from a roots-loaded package
    /// has exactly the listed public names, including aliases and reexports.
    /// CLAIMED: no extra interval law or operation is silently published.
    /// THE GAP: the table is the provider table used by the real importer;
    /// the separate client checks importability, owned checked bodies and
    /// generic law signatures. Private declarations are excluded by the
    /// module's visibility mechanism, not by a source-text filter.
    #[test]
    fn rational_interval_public_export_population_requires_review() {
        let mut env = ElabEnv::new().expect("compiler base");
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
        env.elaborate_module_from_roots(&[root], INTERVAL)
            .expect("checked interval package roots-loads");
        let tables = env
            .module_state
            .file_export_tables
            .get(INTERVAL)
            .expect("owning file's public export tables must be captured");
        assert_eq!(
            tables.keys().map(String::as_str).collect::<BTreeSet<_>>(),
            BTreeSet::from([INTERVAL]),
            "a new public inline module also changes the interval surface"
        );
        let exports = tables
            .get(INTERVAL)
            .expect("owning root's public export table must be captured");
        let actual = exports.keys().map(String::as_str).collect::<BTreeSet<_>>();
        let expected = BTreeSet::from([
            "Interval",
            "MkInterval",
            "interval_contains",
            "interval_add",
            "interval_mul",
            "interval_point",
            "interval_width",
            "interval_hull",
            "interval_intersect",
            "interval_inside",
            "interval_add_encloses",
            "interval_mul_encloses",
            "interval_point_contains",
            "interval_point_sound",
            "interval_contains_respects_equiv",
            "interval_inverted_empty",
            "interval_ordered_contains_lo",
            "interval_ordered_contains_hi",
            "interval_add_point",
            "interval_mul_point",
            "interval_add_point_exact",
            "interval_mul_point_exact",
            "interval_width_point",
            "interval_width_add",
            "interval_width_add_point",
            "interval_width_mul",
            "interval_width_mul_point",
            "interval_width_bounds_sub",
            "interval_width_zero_equiv",
            "interval_width_inverted",
            "interval_split_covers",
            "interval_split_width",
            "interval_width_hull",
            "interval_split_hull_inside",
            "interval_inside_split_hull",
            "interval_hull_contains_left",
            "interval_hull_contains_right",
            "interval_intersect_sound",
            "interval_intersect_complete",
            "interval_inside_sound",
            "interval_inside_refl",
            "interval_inside_trans",
            "interval_inside_antisym_lo",
            "interval_inside_antisym_hi",
            "interval_width_inside",
            "interval_add_inside",
            "interval_mul_inside",
            "interval_inside_hull_left",
            "interval_inside_hull_right",
            "interval_intersect_inside_left",
            "interval_intersect_inside_right",
            "interval_inside_complete",
            "interval_distrib_l_inside",
            "interval_factor_l_inside",
            "interval_distrib_r_inside",
            "interval_factor_r_inside",
            "interval_add_comm_inside",
            "interval_mul_comm_inside",
            "interval_hull_comm_inside",
            "interval_intersect_comm_inside",
            "interval_add_assoc_inside",
            "interval_add_assoc_rev_inside",
            "interval_mul_assoc_inside",
            "interval_mul_assoc_rev_inside",
            "interval_hull_least",
            "interval_intersect_greatest",
            "interval_inside_intersect_hull_left",
            "interval_hull_intersect_inside_left",
            "interval_hull_assoc_inside",
            "interval_hull_assoc_rev_inside",
            "interval_intersect_assoc_inside",
            "interval_intersect_assoc_rev_inside",
            "interval_hull_idempotent",
            "interval_intersect_idempotent",
            "interval_add_zero_l_inside",
            "interval_add_zero_l_rev_inside",
            "interval_mul_one_l_inside",
            "interval_mul_one_l_rev_inside",
            "interval_mul_zero_l_inside",
            "interval_mul_zero_l_rev_inside",
        ]);
        assert_eq!(
            actual, expected,
            "the entire public interval surface needs review"
        );
    }
}

#[cfg(all(test, feature = "catalog-unit-tests"))]
mod cat_protocol_encoding_public_export_tests {
    use std::collections::BTreeSet;
    use std::path::PathBuf;

    use crate::ElabEnv;

    const VARINT: &str = "Protocol.Encoding.Varint";
    const FRAME: &str = "Protocol.Encoding.Frame";
    const CRC32: &str = "Protocol.Encoding.Crc32";
    const RECORD_LOG: &str = "Protocol.Encoding.RecordLog";

    /// The owning file's captured public tables and the resolver's export
    /// table for `module` both list exactly `expected`, and the file declares
    /// no other public module.
    pub(super) fn assert_export_tables(env: &ElabEnv, module: &str, expected: &[&str]) {
        let expected = expected.iter().copied().collect::<BTreeSet<_>>();
        let tables = env
            .module_state
            .file_export_tables
            .get(module)
            .expect("owning file's public export tables must be captured");
        assert_eq!(
            tables.keys().map(String::as_str).collect::<BTreeSet<_>>(),
            BTreeSet::from([module]),
            "a new public inline module also changes the {module} surface"
        );
        let file_table = tables
            .get(module)
            .expect("owning root's public export table must be captured");
        assert_eq!(
            file_table.keys().map(String::as_str).collect::<BTreeSet<_>>(),
            expected,
            "the entire public {module} surface needs review"
        );
        let resolver = env
            .module_state
            .exports
            .get(module)
            .expect("loaded module must have its actual resolver export table");
        assert_eq!(
            resolver.keys().map(String::as_str).collect::<BTreeSet<_>>(),
            expected,
            "the {module} resolver table must match its file table"
        );
    }

    /// SOURCE: spec/50-stdlib/73-protocol-encoding.md §§1.1, 1.3, 1.5, 2.1 and 2.4;
    /// SPEC-ENCODING-BOUNDED-DECODE Foundation QA evt_3gx6wqx9dpsqa (an export
    /// alias mints a public name no globals census contains).
    /// PROMISE CLASS: transition sentinel; a future protocol-encoding API
    /// extension must update these rosters with the deliberate new names.
    /// MEASURED: after roots-loading Frame (and so Varint), each package's
    /// owning-file public table and resolver export table list exactly the
    /// specified names, and neither file declares another public module.
    /// CLAIMED: no helper, constructor, re-export or export alias is silently
    /// published by Varint or Frame.
    /// THE GAP: the tables are the ones the real importer reads; the
    /// cat_protocol_encoding_varint and cat_protocol_encoding_frame integration
    /// tests separately check importability at the client boundary, owned
    /// checked bodies and the laws.
    #[test]
    fn protocol_encoding_export_tables_are_exactly_the_public_api() {
        let mut env = ElabEnv::new().expect("compiler base");
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
        env.elaborate_module_from_roots(&[root], FRAME)
            .expect("Frame and its Varint provider roots-load");
        assert_export_tables(
            &env,
            VARINT,
            &[
                "Octet",
                "MkOctet",
                "VarintResult",
                "VarintValue",
                "VarintIncomplete",
                "VarintMalformed",
                "VarintBounded",
                "VarintWithin",
                "VarintOverCap",
                "octet_value",
                "from_host",
                "to_host",
                "octet_of_code",
                "octet_eq",
                "encode",
                "decode",
                "decode_within",
                "decode_encode",
                "encode_decode",
                "incomplete_prefix",
                "octet_eq_self",
                "octet_eq_sound",
                "octets_eq_self",
                "octets_eq_sound",
                "decode_within_agrees",
                "decode_within_refuses",
                "decode_within_fits",
                "Ord_instance_Octet",
                "octets_order",
                "octets_order_agrees",
            ],
        );
        assert_export_tables(
            &env,
            FRAME,
            &[
                "FrameResult",
                "FrameValue",
                "FrameIncomplete",
                "FrameMalformed",
                "FrameBounded",
                "FrameWithin",
                "FrameOverCap",
                "frame",
                "unframe",
                "unframe_within",
                "unframe_frame",
                "frame_canonical",
                "frame_incomplete_prefix",
                "unframe_within_agrees",
                "unframe_within_refuses",
            ],
        );
    }

    /// SOURCE: spec/50-stdlib/73-protocol-encoding.md §3 (the public names
    /// and `export MkCrc32`; the bit and octet steps are private).
    /// PROMISE CLASS: transition sentinel; a future CRC-32 API extension must
    /// update this roster with the deliberate new names.
    /// MEASURED: after roots-loading Crc32, its owning-file public table and
    /// resolver export table list exactly the §3 names, and the file declares
    /// no other public module.
    /// CLAIMED: no private step, Boolean or integer helper, re-export or
    /// export alias is published by Crc32.
    /// THE GAP: the cat_protocol_encoding_crc32 integration test separately
    /// checks importability at the client boundary, the owned checked laws and
    /// the seed rows.
    #[test]
    fn crc32_export_table_is_exactly_the_public_api() {
        let mut env = ElabEnv::new().expect("compiler base");
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
        env.elaborate_module_from_roots(&[root], CRC32)
            .expect("Crc32 and its providers roots-load");
        assert_export_tables(
            &env,
            CRC32,
            &[
                "Crc32",
                "MkCrc32",
                "crc32_init",
                "crc32_update",
                "crc32_final",
                "crc32",
                "crc32_octets",
                "crc32_value",
                "crc32_update_append",
                "crc32_append",
            ],
        );
    }

    /// SOURCE: spec/50-stdlib/73-protocol-encoding.md §4.1 and §4.3 (the
    /// public names and `export Recovered`; the reader, the checksum
    /// comparison and the fuel lemmas are private).
    /// PROMISE CLASS: transition sentinel; a future record-log API extension
    /// must update this roster with the deliberate new names.
    /// MEASURED: after roots-loading RecordLog, its owning-file public table
    /// and resolver export table list exactly the §4 names, and the file
    /// declares no other public module.
    /// CLAIMED: no private reader step, equality helper, fuel lemma,
    /// re-export or export alias is published by RecordLog.
    /// THE GAP: the cat_protocol_encoding_record_log integration test
    /// separately checks importability at the client boundary, the owned
    /// checked laws and the seed rows.
    #[test]
    fn record_log_export_table_is_exactly_the_public_api() {
        let mut env = ElabEnv::new().expect("compiler base");
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
        env.elaborate_module_from_roots(&[root], RECORD_LOG)
            .expect("RecordLog and its providers roots-load");
        assert_export_tables(
            &env,
            RECORD_LOG,
            &[
                "Recovery",
                "Recovered",
                "encode_record",
                "encode_log",
                "append_record",
                "recover",
                "recover_encode_log",
                "recover_torn_tail",
            ],
        );
    }
}

#[cfg(all(test, feature = "catalog-unit-tests"))]
mod cat_protocol_http1_route_public_export_tests {
    use std::path::PathBuf;

    use super::cat_protocol_encoding_public_export_tests::assert_export_tables;
    use crate::ElabEnv;

    const ROUTE: &str = "Protocol.Http1.Route";

    /// SOURCE: spec/50-stdlib/75-http1-message-framing.md §2.1 and §2.2 (the
    /// public types, operations, law propositions and laws; the walk, the
    /// prefix stripper and every proof step are private); Architect AC-1 law
    /// vocabulary ruling evt_6z0aymj7pgm7r.
    /// PROMISE CLASS: transition sentinel; a future routing API extension
    /// must update this roster with the deliberate new names.
    /// MEASURED: after roots-loading Route, its owning-file public table and
    /// resolver export table list exactly the §2 names, and the file declares
    /// no other public module.
    /// CLAIMED: no private walk step, octet helper, proof lemma, re-export of
    /// an imported provider name, or export alias is published by Route.
    /// THE GAP: the cat_protocol_http1_route integration test separately
    /// checks the client imports, the owned checked laws and the probes.
    #[test]
    fn route_export_table_is_exactly_the_public_api() {
        let mut env = ElabEnv::new().expect("compiler base");
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
        env.elaborate_module_from_roots(&[root], ROUTE)
            .expect("Route and its providers roots-load");
        assert_export_tables(
            &env,
            ROUTE,
            &[
                "Route",
                "MkRoute",
                "Lookup",
                "Matched",
                "NotAllowed",
                "NoRoute",
                "lookup",
                "lookup_at",
                "allowed_methods",
                "route_miss",
                "prefix_miss",
                "first_route",
                "all_miss",
                "path_first",
                "lookup_matched",
                "matched_lookup",
                "lookup_not_allowed",
                "not_allowed_lookup",
            ],
        );
    }
}

#[cfg(all(test, feature = "catalog-unit-tests"))]
mod cat_serialization_public_export_tests {
    use std::path::PathBuf;

    use super::cat_protocol_encoding_public_export_tests::assert_export_tables;
    use crate::ElabEnv;

    const JSON_TEXT: &str = "Data.Serialization.JsonText";
    const JSON_NUMBER_TEXT: &str = "Data.Serialization.JsonNumberText";
    const JSON_MEMBERS: &str = "Data.Serialization.JsonMembers";

    fn load(module: &str) -> ElabEnv {
        let mut env = ElabEnv::new().expect("compiler base");
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
        env.elaborate_module_from_roots(&[root], module)
            .unwrap_or_else(|error| panic!("{module} and its providers roots-load: {error:?}"));
        env
    }

    /// SOURCE: spec/50-stdlib/71-serialization.md §2.1, §2.3 and §2.4 (the
    /// public names; `TextFraction`, `TextExponent` and the three
    /// `read_refuses_*` theorems retire under SPEC-JSON-TEXT-FLOAT-BRIDGE),
    /// and §4.3 (`json_blank` is stated over `JsonText.is_white`).
    /// PROMISE CLASS: transition sentinel; a future JsonText API change must
    /// update this roster with the deliberate new names.
    /// MEASURED: after roots-loading JsonText, its owning-file public table
    /// and resolver export table list exactly the §2 names, and the file
    /// declares no other public module.
    /// CLAIMED: no retired refusal, phase table, scanner step, proof helper,
    /// re-export or export alias is published by JsonText.
    /// THE GAP: the cat_serialization_json_text integration test separately
    /// checks the client imports, the owned checked laws and the seed rows.
    #[test]
    fn json_text_export_table_is_exactly_the_public_api() {
        let env = load(JSON_TEXT);
        assert_export_tables(
            &env,
            JSON_TEXT,
            &[
                "JsonText",
                "TextNull",
                "TextBool",
                "TextNumber",
                "TextString",
                "TextArray",
                "TextObject",
                "TextError",
                "TextIncomplete",
                "TextUnexpected",
                "read",
                "render",
                "text_well_formed",
                "text_is_composite",
                "text_suffix_ok",
                "number_has_marker",
                "ensure_fraction",
                "is_white",
                "read_render",
                "read_render_incomplete_prefix",
                "ensure_fraction_marked",
            ],
        );
    }

    /// SOURCE: spec/50-stdlib/71-serialization.md §4.1 and §4.3 (the public
    /// types, `export` lists, `decode_body`, the law vocabulary and the two
    /// completion laws; `Member` is not an export, and the decoder, private
    /// predicates, proof steps and witnesses are private) and §4.5 (the
    /// encoder, its three predicates, the natural spelling and the three
    /// completion laws; the spelling carrier and its steps are private).
    /// PROMISE CLASS: transition sentinel; a future member-decoding API
    /// extension must update this roster with the deliberate new names.
    /// MEASURED: after roots-loading JsonMembers, its owning-file public
    /// table and resolver export table list exactly the §4 names, and the
    /// file declares no other public module.
    /// CLAIMED: no decoder or encoder step, occurrence, private predicate,
    /// spelling carrier, proof lemma, witness, octet constant, re-export of
    /// an imported provider name or export alias is published by JsonMembers.
    /// THE GAP: the cat_serialization_json_members integration test
    /// separately checks the client imports, the owned checked laws and the
    /// §4.4 rows.
    #[test]
    fn json_members_export_table_is_exactly_the_public_api() {
        let env = load(JSON_MEMBERS);
        assert_export_tables(
            &env,
            JSON_MEMBERS,
            &[
                "MemberPresence",
                "MemberRequired",
                "MemberOptional",
                "MemberShape",
                "ShapeAny",
                "ShapeNatural",
                "ShapeNumber",
                "ShapeString",
                "ShapeBool",
                "ShapeArray",
                "ShapeObject",
                "MemberSpec",
                "MkMemberSpec",
                "Decoded",
                "Present",
                "Absent",
                "BodyRefusal",
                "BodyMalformed",
                "BodyTrailing",
                "BodyNotObject",
                "MemberUndeclared",
                "MemberDuplicate",
                "MemberMissing",
                "MemberWrongShape",
                "Decoding",
                "decode_body",
                "json_blank",
                "all_declared",
                "agree",
                "body_law",
                "decode_body_sound",
                "decode_body_complete",
                "encode_body",
                "value_fits",
                "fits",
                "distinct_names",
                "natural_digits",
                "natural_value",
                "digits_value",
                "encode_body_round_trip",
                "natural_fits",
                "natural_digits_value",
            ],
        );
    }

    /// SOURCE: spec/50-stdlib/71-serialization.md §3.1 and §3.2 (the public
    /// names and `export NumberMalformed, NumberNotFinite`; the gate, the
    /// character views and the result tags are private).
    /// PROMISE CLASS: transition sentinel; a future number-bridge API
    /// extension must update this roster with the deliberate new names.
    /// MEASURED: after roots-loading JsonNumberText, its owning-file public
    /// table and resolver export table list exactly the §3 names, and the
    /// file declares no other public module.
    /// CLAIMED: no private view, gate, tag, proof lemma, re-export or export
    /// alias is published by JsonNumberText.
    /// THE GAP: the cat_serialization_json_number_text integration test
    /// separately checks the client imports, the owned checked laws and the
    /// §3.3 rows.
    #[test]
    fn json_number_text_export_table_is_exactly_the_public_api() {
        let env = load(JSON_NUMBER_TEXT);
        assert_export_tables(
            &env,
            JSON_NUMBER_TEXT,
            &[
                "NumberError",
                "NumberMalformed",
                "NumberNotFinite",
                "text_number_to_json",
                "json_float_to_text",
                "text_number_to_json_malformed",
                "text_number_to_json_marked",
                "text_number_to_json_unmarked",
                "json_float_to_text_spelling",
            ],
        );
    }
}
