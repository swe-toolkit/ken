//! One checked declaration, saved with everything that it depends on, and read
//! back for the kernel to check again (`KERNEL-RECHECK-SAVED-EXPORT`).
//!
//! The reader is not trusted. It hands every declaration to the kernel as the
//! elaborator does, and takes nothing on the word of the octets that the kernel
//! would believe unseen:
//!
//! - the prelude, with its registrations, is the reader's own; the file only
//!   says which prelude declarations it was written against;
//! - a literal may only have a type and value that the elaborator makes, because
//!   the kernel, which does not report literals, checks the type and not which
//!   value belongs to it;
//! - what is assumed is reported with its statement, not only with its name.
//!
//! The file, in the encoding of `46-checked-core-package.md`: kind, version,
//! root, prelude section, literal section, groups in dependency order. The first
//! component of a name is `prelude` or `source`, so a name does not depend on
//! the program that was being built.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use ken_kernel::check::declare_checked_string_literal;
use ken_kernel::{
    admit_pending, admit_pending_with_companions, declare_inductive_try, declare_postulate,
    declare_primitive, raw_well_formed, stage_placeholders, AllSupportSort, Context, CtorSpec,
    Decl, GlobalEnv, GlobalId, InductiveDecl, InductiveSpec, KernelError, Level, LevelVar,
    PendingAdmission, PrimReduction, Term,
};
use num_bigint::BigInt;
use sha2::{Digest, Sha256};

use crate::checked_core::{
    canonical_decl_bytes, canonical_term_bytes, decode_stable_symbol, CanonicalCursor,
    CanonicalSink, LiteralPayload, StableSymbol, StableSymbolTable, SymbolNamespace,
};
use crate::compiler_driver::{stable_symbols_for_env, CompilerDriverError};
use crate::numbers::NumericEnv;
use crate::{ElabEnv, NfcString, NumericLitVal};

pub const SAVED_EXPORT_KIND: &str = "KenSavedExport";
pub const SAVED_EXPORT_VERSION: u64 = 0;

/// The deepest nesting of a term, or of a level, that a file may hold. An
/// overflow of the stack ends the process, so the limit must stand before the
/// kernel gets the term. In a debug build, on the stack of 256 MiB that
/// [`read_saved_export`] asks for, the kernel admits a depth of 2,048 for each of
/// `pi`, `lam`, `app`, `let`, `pair`, `elim` and `level_suc`. No overflow was met
/// there: at 4,096 a `pi` or `lam` takes more than 4 GB of memory first.
pub const MAX_SAVED_DEPTH: usize = 512;

const PRELUDE: &str = "prelude";
const SOURCE: &str = "source";
const LIBRARY: &str = "library:";

/// Why an export is not written, or a file is not accepted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SavedExportError {
    /// The octets are not a saved export.
    Kind { found: String },
    /// A version that this reader does not know.
    Version { found: u64 },
    /// The octets are not the ones the caller asked for.
    Digest { found: [u8; 32] },
    /// The octets do not have the form of a saved export.
    Structure(String),
    /// The environment given to the reader is not a bare prelude.
    NotAPrelude { symbol: String },
    /// The reader's prelude does not have this declaration as it was saved.
    Prelude { symbol: StableSymbol },
    /// No literal of this type has this value.
    Literal {
        symbol: StableSymbol,
        reason: String,
    },
    /// A declaration uses a name that stands nowhere before it.
    UnknownName {
        owner: StableSymbol,
        name: StableSymbol,
    },
    /// A term uses a variable that is not bound.
    Scope {
        symbol: StableSymbol,
        error: KernelError,
    },
    /// The kernel does not admit the declaration.
    Kernel {
        symbol: StableSymbol,
        error: KernelError,
    },
    /// The admitted declaration is not the one that the octets describe.
    Compare { symbol: StableSymbol },
    /// The declaration of a file module or of a library is not the one that `holder` has.
    Differs {
        symbol: StableSymbol,
        holder: String,
    },
    /// The file has a declaration of a library that the companion does not list.
    Unlisted { symbol: StableSymbol },
    /// The file lists something that the root does not use, or lacks something
    /// that it does use.
    Reach { symbol: StableSymbol, listed: bool },
    /// The environment gives no name to a declaration.
    Names(String),
    /// The writer cannot save this declaration.
    Unsupported {
        symbol: StableSymbol,
        reason: String,
    },
}

impl fmt::Display for SavedExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Kind { found } => write!(f, "not a saved export: its kind is {found:?}"),
            Self::Version { found } => write!(f, "saved export of the unknown version {found}"),
            Self::Digest { .. } => write!(f, "the saved export is not the expected one"),
            Self::Structure(reason) => write!(f, "malformed saved export: {reason}"),
            Self::NotAPrelude { symbol } => {
                write!(f, "the reader's environment already has {symbol}")
            }
            Self::Prelude { symbol } => {
                write!(f, "this prelude does not have {symbol} as it was saved")
            }
            Self::Literal { symbol, reason } => write!(f, "refused literal {symbol}: {reason}"),
            Self::UnknownName { owner, name } => {
                write!(
                    f,
                    "{owner} uses {name}, which the saved export does not give"
                )
            }
            Self::Scope { symbol, error } => write!(f, "{symbol} is not closed: {error}"),
            Self::Kernel { symbol, error } => write!(f, "the kernel refuses {symbol}: {error}"),
            Self::Compare { symbol } => {
                write!(f, "{symbol} is not the declaration that was admitted")
            }
            Self::Differs { symbol, holder } => {
                let own = 1 + usize::from(library_of(symbol).is_some());
                let name = symbol.components.get(own..).unwrap_or_default().join(".");
                write!(
                    f,
                    "the library was built with another {name} than {holder} has"
                )
            }
            Self::Unlisted { symbol } => {
                let library = library_of(symbol).unwrap_or_default();
                let name = symbol.components.get(2..).unwrap_or_default().join(".");
                write!(
                    f,
                    "it holds {name} of the library {library}, with which the companion does not \
                     say that it was built"
                )
            }
            Self::Reach { symbol, listed } => {
                let what = if *listed {
                    "but does not use"
                } else {
                    "without"
                };
                write!(f, "the saved export has its root {what} {symbol}")
            }
            Self::Names(reason) => write!(f, "no names for this environment: {reason}"),
            Self::Unsupported { symbol, reason } => write!(f, "cannot save {symbol}: {reason}"),
        }
    }
}

impl std::error::Error for SavedExportError {}

/// Something that is taken for true without a proof, with what it states.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Assumption {
    pub symbol: StableSymbol,
    pub kind: AssumptionKind,
    pub ty: Term,
    /// The statement in canonical octets: names in it do not depend on the
    /// environment, as the identities in `ty` do.
    pub statement: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AssumptionKind {
    /// `label` is what `trusted_base()` readers print; it is not checked.
    Postulate {
        label: String,
    },
    PrimitiveType,
    PrimitiveOperation {
        operation: String,
    },
}

/// A saved export after the kernel admitted all of it.
#[derive(Debug)]
pub struct ReadExport {
    /// A copy of the reader's prelude with the declarations of the file.
    pub env: GlobalEnv,
    pub root: GlobalId,
    /// Every name that the file gives, constructors included.
    pub names: BTreeMap<StableSymbol, GlobalId>,
    /// The values of the literals. The kernel knows only those of `String`.
    pub literals: BTreeMap<GlobalId, NumericLitVal>,
    /// Everything assumed that the root reaches, sorted by name.
    pub assumptions: Vec<Assumption>,
    named: Named,
}

impl ReadExport {
    /// The export written again from what was admitted.
    pub fn write(&self) -> Result<Vec<u8>, SavedExportError> {
        write(&self.env, &self.named, self.root)
    }

    /// The octets of one admitted declaration.
    pub fn declaration_octets(&self, symbol: &StableSymbol) -> Option<Vec<u8>> {
        let decl = self.env.lookup(*self.names.get(symbol)?)?;
        canonical_decl_bytes(decl, &self.named.table).ok()
    }
}

/// The digest that [`read_saved_export`] expects: SHA-256 of all octets.
pub fn saved_export_digest(octets: &[u8]) -> [u8; 32] {
    Sha256::digest(octets).into()
}

/// Save `root` with everything that it depends on.
pub fn write_saved_export(env: &ElabEnv, root: GlobalId) -> Result<Vec<u8>, SavedExportError> {
    write(&env.env, &Named::of(env)?, root)
}

/// What `root` assumes in the environment it was checked in, as
/// [`ReadExport::assumptions`] gives it after reading.
pub fn assumptions_reached(
    env: &ElabEnv,
    root: GlobalId,
) -> Result<Vec<Assumption>, SavedExportError> {
    let named = Named::of(env)?;
    let reached = Reached::from(&env.env, &named, [root])?;
    assumptions(&env.env, &named, &reached)
}

// --- names and literals -----------------------------------------------------

/// The names of an environment and the values of its literals.
#[derive(Clone, Debug, Default)]
struct Named {
    symbols: BTreeMap<GlobalId, StableSymbol>,
    table: StableSymbolTable,
    literals: BTreeMap<GlobalId, LiteralEntry>,
}

/// A literal as a file holds it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct LiteralEntry {
    ty: StableSymbol,
    value: LiteralPayload,
}

impl LiteralEntry {
    /// Equal type and value give one name, and so one declaration.
    fn symbol(&self) -> StableSymbol {
        let value = self.value.octets.iter().map(|octet| format!("{octet:02x}"));
        StableSymbol::new(
            SymbolNamespace::Primitive,
            ["literal".into(), self.ty.to_string(), value.collect()],
        )
    }
}

fn first_component(symbol: &StableSymbol) -> Option<&str> {
    symbol.components.first().map(String::as_str)
}

fn is_literal(env: &GlobalEnv, id: GlobalId) -> bool {
    matches!(
        env.lookup(id),
        Some(Decl::Primitive {
            reduction: PrimReduction::Literal,
            ..
        })
    )
}

/// The saved name of every declaration and constructor: its package is `prelude` or
/// `source`, and one of an imported library names that too. A literal has another one,
/// which only [`Named`] gives it.
pub(crate) fn saved_symbols(
    env: &ElabEnv,
) -> Result<BTreeMap<GlobalId, StableSymbol>, CompilerDriverError> {
    let (mut symbols, _) = stable_symbols_for_env(SOURCE, env, false)?;
    for (id, symbol) in &mut symbols {
        if env.prelude_env.pre_source_names.contains_key(id) {
            symbol.components[0] = PRELUDE.into();
        } else if let Some(name) = env.module_state.library_names.get(id) {
            symbol.clone_from(name);
        }
    }
    Ok(symbols)
}

/// The name that a declaration or constructor of the library `module` has in the saved
/// exports of others. `symbol` is the one that the library's own have. No source can
/// write such a name.
pub(crate) fn of_library(module: &str, symbol: &StableSymbol) -> StableSymbol {
    let mut symbol = symbol.clone();
    symbol.components.insert(1, format!("{LIBRARY}{module}"));
    symbol
}

/// The library whose declaration has this saved name in the exports of another one.
pub(crate) fn library_of(symbol: &StableSymbol) -> Option<&str> {
    symbol.components.get(1)?.strip_prefix(LIBRARY)
}

/// Whether the package that `symbol` belongs to is neither the prelude nor another
/// library.
pub(crate) fn is_own(symbol: &StableSymbol) -> bool {
    !is_of_prelude(symbol) && library_of(symbol).is_none()
}

/// Whether a saved name is one of the prelude's.
pub(crate) fn is_of_prelude(symbol: &StableSymbol) -> bool {
    first_component(symbol) == Some(PRELUDE)
}

impl Named {
    fn name(&mut self, id: GlobalId, symbol: StableSymbol) {
        self.table.insert_global(id, symbol.clone());
        self.symbols.insert(id, symbol);
    }

    fn name_literal(&mut self, id: GlobalId, entry: LiteralEntry) {
        self.name(id, entry.symbol());
        self.table.insert_literal(id, entry.value.clone());
        self.literals.insert(id, entry);
    }

    fn symbol(&self, id: GlobalId) -> Result<&StableSymbol, SavedExportError> {
        self.symbols
            .get(&id)
            .ok_or_else(|| SavedExportError::Names(format!("{id} has no name")))
    }

    fn of(env: &ElabEnv) -> Result<Self, SavedExportError> {
        Self::of_those(env, |_| true)
    }

    fn of_prelude(env: &ElabEnv) -> Result<Self, SavedExportError> {
        let pre_source = &env.prelude_env.pre_source_names;
        Self::of_those(env, |id| pre_source.contains_key(&id))
    }

    fn of_those(
        env: &ElabEnv,
        keep: impl Fn(GlobalId) -> bool,
    ) -> Result<Self, SavedExportError> {
        let symbols =
            saved_symbols(env).map_err(|error| SavedExportError::Names(error.to_string()))?;
        let mut named = Self::default();
        for (id, symbol) in symbols.into_iter().filter(|(id, _)| keep(*id)) {
            named.name(id, symbol);
        }
        for decl in env.env.decls().filter(|decl| keep(decl.id())) {
            // A literal without a value keeps its ordinary name; the writer
            // refuses it if the root reaches it.
            if let Some((ty, value)) = literal_payload(env, decl) {
                let ty = named.symbol(ty)?.clone();
                named.name_literal(decl.id(), LiteralEntry { ty, value });
            }
        }
        Ok(named)
    }
}

/// The names of one package's declarations and of the prelude's, as its saved exports
/// spell them.
#[derive(Clone, Debug)]
pub(crate) struct DeclaredNames(Named);

impl DeclaredNames {
    pub(crate) fn of(env: &ElabEnv) -> Result<Self, SavedExportError> {
        Named::of(env).map(Self)
    }

    pub(crate) fn symbol(&self, id: GlobalId) -> Result<&StableSymbol, SavedExportError> {
        self.0.symbol(id)
    }

    pub(crate) fn symbols(&self) -> impl Iterator<Item = (GlobalId, &StableSymbol)> {
        self.0.symbols.iter().map(|(id, symbol)| (*id, symbol))
    }

    pub(crate) fn is_literal(&self, id: GlobalId) -> bool {
        self.0.literals.contains_key(&id)
    }

    /// The declarations and constructors of the prelude, by their saved names.
    pub(crate) fn of_prelude(&self) -> BTreeMap<&StableSymbol, GlobalId> {
        let prelude = self.symbols().filter(|(_, symbol)| is_of_prelude(symbol));
        prelude.map(|(id, symbol)| (symbol, id)).collect()
    }

    /// What `roots` assume that is not the prelude's: what a program would refuse, unless it
    /// assumes the same itself.
    pub(crate) fn assumed(
        &self,
        env: &GlobalEnv,
        roots: impl IntoIterator<Item = GlobalId>,
    ) -> Result<BTreeSet<StableSymbol>, SavedExportError> {
        let reached = Reached::from(env, &self.0, roots)?;
        let all = assumptions(env, &self.0, &reached)?.into_iter();
        let symbols = all.map(|assumption| assumption.symbol);
        Ok(symbols.filter(|symbol| !is_of_prelude(symbol)).collect())
    }

    /// Every declaration that `roots` reach through types and bodies, support families
    /// included and literals not, with the octets of its payload.
    pub(crate) fn reached(
        &self,
        env: &GlobalEnv,
        roots: impl IntoIterator<Item = GlobalId>,
    ) -> Result<BTreeMap<StableSymbol, (GlobalId, Vec<u8>)>, SavedExportError> {
        let mut reached = BTreeMap::new();
        for head in Reached::from(env, &self.0, roots)?.heads.into_values() {
            let supports = env.all_supports_for(head).iter().copied();
            for id in std::iter::once(head).chain(supports) {
                let payload = declaration_octets(env, &self.0, id)?;
                reached.insert(self.symbol(id)?.clone(), (id, payload));
            }
        }
        Ok(reached)
    }
}

/// The declarations of file modules, or of one library, that an environment has already.
/// A library that was built from the same modules, or with that library, brings no second
/// copy of them (`49-library-artifact-contract.md` section 6).
#[derive(Clone, Debug, Default)]
pub(crate) struct ModuleDeclarations {
    /// Of the declarations, their constructors and the literals.
    named: Named,
    found: BTreeMap<StableSymbol, ModuleDeclaration>,
}

#[derive(Clone, Debug)]
pub(crate) struct ModuleDeclaration {
    pub(crate) id: GlobalId,
    /// The file module that declares it, or the library in a library's own table.
    pub(crate) module: String,
    /// The library that brought it, or `None` for one that the program loaded.
    pub(crate) library: Option<String>,
}

impl ModuleDeclaration {
    fn holder(&self) -> String {
        match &self.library {
            Some(library) => format!("the library {library}"),
            None => "this program".to_string(),
        }
    }

    /// The refusal of a library that was built with another declaration.
    pub(crate) fn differs(&self, symbol: &StableSymbol) -> SavedExportError {
        SavedExportError::Differs {
            symbol: symbol.clone(),
            holder: self.holder(),
        }
    }
}

impl ModuleDeclarations {
    pub(crate) fn get(&self, symbol: &StableSymbol) -> Option<&ModuleDeclaration> {
        self.found.get(symbol)
    }

    /// All that the files of the library `module` name, with the `names` that they give,
    /// under those that the files of others have for it. Neither the prelude's is among it
    /// nor another library's, which has a table of its own.
    pub(crate) fn of_library(env: &GlobalEnv, names: &DeclaredNames, module: &str) -> Self {
        let mut named = Named::default();
        for (id, symbol) in names.symbols() {
            match names.0.literals.get(&id) {
                Some(literal) => named.name_literal(id, literal.clone()),
                None if is_own(symbol) => named.name(id, of_library(module, symbol)),
                None => {}
            }
        }
        let mut table = Self::default();
        let of_module =
            |_: GlobalId, symbol: &StableSymbol| library_of(symbol).map(|_| module.to_string());
        table.add(env, &DeclaredNames(named), Some(module), of_module);
        table
    }

    /// What `names` has of the file modules that `module_of` gives.
    pub(crate) fn add(
        &mut self,
        env: &GlobalEnv,
        names: &DeclaredNames,
        library: Option<&str>,
        module_of: impl Fn(GlobalId, &StableSymbol) -> Option<String>,
    ) {
        for (id, literal) in &names.0.literals {
            self.named.name_literal(*id, literal.clone());
        }
        for (id, symbol) in names.symbols() {
            if is_of_prelude(symbol) || env.lookup(id).is_none() || is_literal(env, id) {
                continue;
            }
            let Some(module) = module_of(id, symbol) else {
                continue;
            };
            self.named.name(id, symbol.clone());
            for constructor in env.inductive(id).iter().flat_map(|f| &f.constructors) {
                if let Some(symbol) = names.0.symbols.get(&constructor.id) {
                    self.named.name(constructor.id, symbol.clone());
                }
            }
            let library = library.map(str::to_string);
            let declaration = ModuleDeclaration {
                id,
                module,
                library,
            };
            self.found.entry(symbol.clone()).or_insert(declaration);
        }
    }
}

/// The type of the literal `decl` and its value, for its declaration's octets and for
/// saved exports. None for another declaration, and for a literal that has no value or
/// one that [`literal_octets`] does not allow at its type.
pub(crate) fn literal_payload(env: &ElabEnv, decl: &Decl) -> Option<(GlobalId, LiteralPayload)> {
    let Decl::Primitive {
        id,
        ty: Term::Const { id: ty, .. } | Term::IndFormer { id: ty, .. },
        reduction: PrimReduction::Literal,
        ..
    } = decl
    else {
        return None;
    };
    let value = match env.env.checked_literal(*id) {
        Some(text) => NumericLitVal::Str(NfcString::new(text.as_str())),
        None => env.num_values.get(id)?.clone(),
    };
    let (kind, octets) = literal_octets(&env.numeric_env, *ty, &value)?;
    let kind = kind.into();
    Some((*ty, LiteralPayload { kind, octets }))
}

/// The literals that the elaborator makes, by their type in the environment's
/// own prelude, and the octets of the value. `Int`, `Char` and `UInt8` are not
/// here: their values stand in the terms. The writer and the reader both ask
/// this function, and nothing else decides which literal is allowed.
pub(crate) fn literal_octets(
    types: &NumericEnv,
    ty: GlobalId,
    value: &NumericLitVal,
) -> Option<(&'static str, Vec<u8>)> {
    let (string, bytes) = types.literal_carriers()?;
    match value {
        NumericLitVal::Str(text) if ty == string => Some(("string", text.as_str().into())),
        NumericLitVal::Bytes(octets) if ty == bytes => Some(("bytes", octets.clone())),
        NumericLitVal::Float(value) if ty == types.float_id => {
            Some(("float", value.to_bits().to_be_bytes().into()))
        }
        NumericLitVal::Float32(value) if ty == types.float32_id => {
            Some(("float32", value.to_bits().to_be_bytes().into()))
        }
        NumericLitVal::Decimal { coeff, exp }
            if ty == types.decimal_id || ty == types.decimalpair_id =>
        {
            let mut octets = exp.to_be_bytes().to_vec();
            octets.extend(coeff.to_signed_bytes_be());
            Some(("decimal", octets))
        }
        NumericLitVal::Int(value) if ty != types.uint8_id => {
            let (_, min, max) = types.fixed_int_literal_descriptor(ty)?;
            (min <= value && value <= max).then(|| ("integer", value.to_signed_bytes_be()))
        }
        _ => None,
    }
}

/// The value that an entry's octets stand for. [`literal_octets`] then says
/// whether that value is allowed at the type and written with these octets.
fn literal_value(kind: &str, octets: &[u8]) -> Option<NumericLitVal> {
    Some(match kind {
        "string" => NumericLitVal::Str(NfcString::new(std::str::from_utf8(octets).ok()?)),
        "bytes" => NumericLitVal::Bytes(octets.to_vec()),
        "float" => {
            NumericLitVal::Float(f64::from_bits(u64::from_be_bytes(octets.try_into().ok()?)))
        }
        "float32" => {
            NumericLitVal::Float32(f32::from_bits(u32::from_be_bytes(octets.try_into().ok()?)))
        }
        "decimal" => {
            let (exp, coeff) = octets.split_first_chunk::<4>()?;
            NumericLitVal::Decimal {
                coeff: BigInt::from_signed_bytes_be(coeff),
                exp: i32::from_be_bytes(*exp),
            }
        }
        "integer" => NumericLitVal::Int(BigInt::from_signed_bytes_be(octets)),
        _ => return None,
    })
}

// --- what a declaration reaches ---------------------------------------------

/// The declaration that `id` belongs to: the family of a constructor, the host
/// of a support family, or itself.
fn head(env: &GlobalEnv, id: GlobalId) -> GlobalId {
    let id = env.constructor(id).map_or(id, |(family, _)| family.id);
    if env.is_terminal_support(id) {
        env.all_support_origin(id).map_or(id, |(host, _, _)| host)
    } else {
        id
    }
}

pub(crate) fn collect_heads(env: &GlobalEnv, term: &Term, heads: &mut BTreeSet<GlobalId>) {
    let mut pending = vec![term];
    while let Some(term) = pending.pop() {
        match term {
            Term::Const { id, .. }
            | Term::IndFormer { id, .. }
            | Term::Constructor { id, .. }
            | Term::Elim { fam: id, .. } => {
                heads.insert(head(env, *id));
            }
            _ => {}
        }
        pending.extend(term.children());
    }
}

/// The heads used by the declaration `id` and its support families. With
/// `types_only`, a definition's body is left out.
pub(crate) fn uses(env: &GlobalEnv, id: GlobalId, types_only: bool) -> BTreeSet<GlobalId> {
    let mut heads = BTreeSet::new();
    let mut add = |term: &Term| collect_heads(env, term, &mut heads);
    match env.lookup(id) {
        Some(Decl::Transparent { ty, body, .. }) => {
            add(ty);
            if !types_only {
                add(body);
            }
        }
        Some(Decl::Opaque { ty, .. } | Decl::Primitive { ty, .. }) => add(ty),
        Some(Decl::Inductive(host)) => {
            let supports = env.all_supports_for(id).iter();
            for family in std::iter::once(host).chain(supports.filter_map(|s| env.inductive(*s))) {
                add(&family.former_type);
                family.constructors.iter().for_each(|c| add(&c.type_));
            }
        }
        None => {}
    }
    heads
}

/// Everything that a root reaches through types and bodies, by name.
struct Reached {
    /// Declarations that are neither literals nor support families.
    heads: BTreeMap<StableSymbol, GlobalId>,
    literals: BTreeMap<StableSymbol, GlobalId>,
}

impl Reached {
    fn from(
        env: &GlobalEnv,
        named: &Named,
        roots: impl IntoIterator<Item = GlobalId>,
    ) -> Result<Self, SavedExportError> {
        let mut reached = Self {
            heads: BTreeMap::new(),
            literals: BTreeMap::new(),
        };
        let mut seen = BTreeSet::new();
        let mut pending = Vec::from_iter(roots.into_iter().map(|root| head(env, root)));
        while let Some(id) = pending.pop() {
            if !seen.insert(id) {
                continue;
            }
            let into = if is_literal(env, id) {
                &mut reached.literals
            } else {
                &mut reached.heads
            };
            into.entry(named.symbol(id)?.clone()).or_insert(id);
            pending.extend(uses(env, id, false));
        }
        Ok(reached)
    }
}

fn assumptions(
    env: &GlobalEnv,
    named: &Named,
    reached: &Reached,
) -> Result<Vec<Assumption>, SavedExportError> {
    let trusted: BTreeSet<GlobalId> = env.trusted_base().into_iter().collect();
    let mut found = Vec::new();
    for (symbol, id) in &reached.heads {
        if !trusted.contains(id) {
            continue;
        }
        let (kind, ty) = match env.lookup(*id) {
            Some(Decl::Opaque { name, ty, .. }) => (
                AssumptionKind::Postulate {
                    label: name.clone(),
                },
                ty,
            ),
            Some(Decl::Primitive { reduction, ty, .. }) => match reduction {
                PrimReduction::Op { symbol } => {
                    let operation = (*symbol).into();
                    (AssumptionKind::PrimitiveOperation { operation }, ty)
                }
                PrimReduction::OpaqueType | PrimReduction::Literal => {
                    (AssumptionKind::PrimitiveType, ty)
                }
            },
            _ => continue,
        };
        found.push(Assumption {
            symbol: symbol.clone(),
            kind,
            ty: ty.clone(),
            statement: canonical_term_bytes(ty, &named.table)
                .map_err(|error| SavedExportError::Names(error.to_string()))?,
        });
    }
    Ok(found)
}

// --- writer -----------------------------------------------------------------

fn declaration_octets(
    env: &GlobalEnv,
    named: &Named,
    id: GlobalId,
) -> Result<Vec<u8>, SavedExportError> {
    let decl = env
        .lookup(id)
        .ok_or_else(|| SavedExportError::Names(format!("{id} is not a declaration")))?;
    canonical_decl_bytes(decl, &named.table)
        .map_err(|error| SavedExportError::Names(error.to_string()))
}

/// The groups of `nodes`, each after the ones it uses (Tarjan). Nodes and their
/// uses are visited by name, so the order does not depend on identities.
fn groups(
    env: &GlobalEnv,
    named: &Named,
    nodes: &BTreeMap<StableSymbol, GlobalId>,
) -> Result<Vec<Vec<GlobalId>>, SavedExportError> {
    struct Visit {
        node: GlobalId,
        uses: Vec<GlobalId>,
        next: usize,
    }
    let visit = |node: GlobalId| -> Result<Visit, SavedExportError> {
        let mut by_name = BTreeMap::new();
        for used in uses(env, node, false) {
            let symbol = named.symbol(used)?;
            if nodes.contains_key(symbol) {
                by_name.insert(symbol, used);
            }
        }
        Ok(Visit {
            node,
            uses: by_name.into_values().collect(),
            next: 0,
        })
    };
    let mut found = Vec::new();
    let mut index = BTreeMap::new();
    let mut low = BTreeMap::new();
    let mut open: Vec<GlobalId> = Vec::new();
    for start in nodes.values() {
        if index.contains_key(start) {
            continue;
        }
        let mut path = vec![visit(*start)?];
        while let Some(top) = path.last_mut() {
            let node = top.node;
            if top.next == 0 && !index.contains_key(&node) {
                let number = index.len();
                index.insert(node, number);
                low.insert(node, number);
                open.push(node);
            }
            if let Some(used) = top.uses.get(top.next).copied() {
                top.next += 1;
                if !index.contains_key(&used) {
                    path.push(visit(used)?);
                } else if open.contains(&used) {
                    let least = low[&node].min(index[&used]);
                    low.insert(node, least);
                }
                continue;
            }
            path.pop();
            if let Some(parent) = path.last() {
                let least = low[&parent.node].min(low[&node]);
                low.insert(parent.node, least);
            }
            if low[&node] == index[&node] {
                let from = open.iter().position(|id| *id == node).unwrap_or(0);
                found.push(open.split_off(from));
            }
        }
    }
    Ok(found)
}

fn write_list(out: &mut CanonicalSink, mut entries: Vec<(StableSymbol, Vec<u8>)>) {
    entries.sort();
    out.seq_len(entries.len());
    for (_, octets) in entries {
        out.bytes(&octets);
    }
}

fn write(env: &GlobalEnv, named: &Named, root: GlobalId) -> Result<Vec<u8>, SavedExportError> {
    let reached = Reached::from(env, named, [root])?;
    let (prelude, source): (BTreeMap<_, _>, BTreeMap<_, _>) = reached
        .heads
        .into_iter()
        .partition(|(symbol, _)| is_of_prelude(symbol));

    let mut out = CanonicalSink::new();
    out.str(SAVED_EXPORT_KIND);
    out.u64(SAVED_EXPORT_VERSION);
    named.symbol(root)?.encode(&mut out);

    out.tag("prelude");
    let mut listed = BTreeMap::new();
    for id in prelude.values() {
        for id in std::iter::once(id).chain(env.all_supports_for(*id)) {
            listed.insert(named.symbol(*id)?, *id);
        }
    }
    out.seq_len(listed.len());
    for (symbol, id) in listed {
        symbol.encode(&mut out);
        out.bytes(&saved_export_digest(&declaration_octets(env, named, id)?));
    }

    out.tag("literals");
    out.seq_len(reached.literals.len());
    for (symbol, id) in &reached.literals {
        let entry = named
            .literals
            .get(id)
            .ok_or_else(|| SavedExportError::Unsupported {
                symbol: symbol.clone(),
                reason: "a literal of this type or value has no saved form".into(),
            })?;
        entry.ty.encode(&mut out);
        out.str(&entry.value.kind);
        out.bytes(&entry.value.octets);
    }

    out.tag("groups");
    let groups = groups(env, named, &source)?;
    out.seq_len(groups.len());
    for group in groups {
        write_group(env, named, &group, &mut out)?;
    }
    let octets = out.finish();
    // What the reader would refuse is not written.
    File::parse(&octets)?;
    Ok(octets)
}

fn write_group(
    env: &GlobalEnv,
    named: &Named,
    group: &[GlobalId],
    out: &mut CanonicalSink,
) -> Result<(), SavedExportError> {
    let first = group[0];
    let unsupported = |reason: &str| {
        Err(SavedExportError::Unsupported {
            symbol: named.symbol(first)?.clone(),
            reason: reason.into(),
        })
    };
    let definitions = group
        .iter()
        .all(|id| matches!(env.lookup(*id), Some(Decl::Transparent { .. })));
    match env.lookup(first) {
        Some(Decl::Inductive(_)) if group.len() == 1 => {
            out.tag("data");
            out.bytes(&declaration_octets(env, named, first)?);
            let supports = env.all_supports_for(first);
            out.seq_len(supports.len());
            for support in supports {
                let Some((_, parameter, sort)) = env.all_support_origin(*support) else {
                    return unsupported("a support family has no origin");
                };
                out.u64(parameter as u64);
                out.tag(match sort {
                    AllSupportSort::Type => "type",
                    AllSupportSort::Omega => "omega",
                });
                out.bytes(&declaration_octets(env, named, *support)?);
            }
            Ok(())
        }
        Some(Decl::Opaque { .. }) if group.len() == 1 => {
            out.tag("postulate");
            out.bytes(&declaration_octets(env, named, first)?);
            Ok(())
        }
        Some(Decl::Transparent { .. }) if definitions => {
            // A member whose type names another one can only be staged after it.
            let ids: BTreeSet<GlobalId> = group.iter().copied().collect();
            let (mut companions, mut members) = (Vec::new(), Vec::new());
            for id in group {
                let entry = (
                    named.symbol(*id)?.clone(),
                    declaration_octets(env, named, *id)?,
                );
                if uses(env, *id, true).is_disjoint(&ids) {
                    companions.push(entry);
                } else {
                    members.push(entry);
                }
            }
            if members.is_empty() {
                std::mem::swap(&mut companions, &mut members);
            }
            out.tag("definitions");
            write_list(out, companions);
            write_list(out, members);
            Ok(())
        }
        Some(Decl::Primitive { .. }) => unsupported("only the prelude has primitives"),
        _ => unsupported("declarations of different kinds depend on each other"),
    }
}

// --- the form of a file -----------------------------------------------------

/// A file whose form is known to be right. Nothing is known yet about what the
/// declarations mean, or whether the names in their terms exist.
struct File<'a> {
    root: StableSymbol,
    prelude: Vec<(StableSymbol, &'a [u8])>,
    literals: Vec<LiteralEntry>,
    groups: Vec<Group<'a>>,
}

enum Group<'a> {
    Data {
        host: Saved<'a>,
        supports: Vec<(usize, AllSupportSort, Saved<'a>)>,
    },
    Postulate(Saved<'a>),
    Definitions {
        companions: Vec<Saved<'a>>,
        members: Vec<Saved<'a>>,
    },
}

/// The octets of one declaration, with the names that it introduces.
struct Saved<'a> {
    symbol: StableSymbol,
    constructors: Vec<StableSymbol>,
    octets: &'a [u8],
}

type Parsed<T> = Result<T, String>;

/// A count, refused if so many entries cannot stand in the octets that remain.
fn count(cursor: &mut CanonicalCursor<'_>) -> Parsed<usize> {
    cursor.read_count()
}

fn octets<'a>(cursor: &mut CanonicalCursor<'a>) -> Parsed<&'a [u8]> {
    let len = cursor.read_len()?;
    cursor.read_exact(len)
}

fn at_end(cursor: &CanonicalCursor<'_>) -> Parsed<()> {
    match cursor.remaining() {
        0 => Ok(()),
        left => Err(format!("{left} octets are left over")),
    }
}

impl<'a> File<'a> {
    /// The kind and version come first, then the digest, then all else.
    fn expected(octets: &'a [u8], expected: [u8; 32]) -> Result<Self, SavedExportError> {
        Self::header(&mut CanonicalCursor::new(octets))?;
        let found = saved_export_digest(octets);
        if found != expected {
            return Err(SavedExportError::Digest { found });
        }
        Self::parse(octets)
    }

    /// The first step of reading, alone, so that an unknown version is named as
    /// such whatever follows it.
    fn header(cursor: &mut CanonicalCursor<'a>) -> Result<(), SavedExportError> {
        let kind = cursor.read_str().map_err(SavedExportError::Structure)?;
        if kind != SAVED_EXPORT_KIND {
            return Err(SavedExportError::Kind { found: kind });
        }
        let found = cursor.read_u64().map_err(SavedExportError::Structure)?;
        if found != SAVED_EXPORT_VERSION {
            return Err(SavedExportError::Version { found });
        }
        Ok(())
    }

    fn parse(octets: &'a [u8]) -> Result<Self, SavedExportError> {
        let mut cursor = CanonicalCursor::new(octets);
        Self::header(&mut cursor)?;
        Self::body(&mut cursor).map_err(SavedExportError::Structure)
    }

    fn body(cursor: &mut CanonicalCursor<'a>) -> Parsed<Self> {
        let root = decode_stable_symbol(cursor)?;
        let mut names = BTreeSet::new();

        cursor.expect_tag("prelude")?;
        let mut prelude: Vec<(StableSymbol, &[u8])> = Vec::new();
        for _ in 0..count(cursor)? {
            let symbol = declared(decode_stable_symbol(cursor)?, PRELUDE)?;
            if prelude.last().is_some_and(|(last, _)| *last >= symbol) {
                return Err(format!("{symbol} is out of order in the prelude section"));
            }
            let digest = self::octets(cursor)?;
            if digest.len() != 32 {
                return Err(format!("the digest of {symbol} does not have 32 octets"));
            }
            names.insert(symbol.clone());
            prelude.push((symbol, digest));
        }

        cursor.expect_tag("literals")?;
        let mut literals: Vec<LiteralEntry> = Vec::new();
        for _ in 0..count(cursor)? {
            let entry = LiteralEntry {
                ty: decode_stable_symbol(cursor)?,
                value: LiteralPayload {
                    kind: cursor.read_str()?,
                    octets: self::octets(cursor)?.to_vec(),
                },
            };
            let symbol = entry.symbol();
            if literals.last().is_some_and(|last| last.symbol() >= symbol) {
                return Err(format!("{symbol} is out of order in the literal section"));
            }
            literals.push(entry);
        }

        cursor.expect_tag("groups")?;
        let mut groups = Vec::new();
        for _ in 0..count(cursor)? {
            groups.push(Group::parse(cursor)?);
        }
        at_end(cursor)?;
        for saved in groups.iter().flat_map(Group::declarations) {
            for symbol in std::iter::once(&saved.symbol).chain(&saved.constructors) {
                if !names.insert(symbol.clone()) {
                    return Err(format!("{symbol} is declared twice"));
                }
            }
        }
        Ok(Self {
            root,
            prelude,
            literals,
            groups,
        })
    }
}

/// A declaration's name in the section where it stands.
fn declared(symbol: StableSymbol, section: &str) -> Parsed<StableSymbol> {
    if symbol.namespace == SymbolNamespace::Declaration
        && symbol.components.len() > 1
        && first_component(&symbol) == Some(section)
    {
        Ok(symbol)
    } else {
        Err(format!("{symbol} does not belong in the {section} section"))
    }
}

impl<'a> Group<'a> {
    fn parse(cursor: &mut CanonicalCursor<'a>) -> Parsed<Self> {
        let list = |cursor: &mut CanonicalCursor<'a>| -> Parsed<Vec<Saved<'a>>> {
            let mut list: Vec<Saved<'a>> = Vec::new();
            for _ in 0..count(cursor)? {
                let saved = Saved::parse(octets(cursor)?, "transparent")?;
                if list.last().is_some_and(|last| last.symbol >= saved.symbol) {
                    return Err(format!("{} is out of order in its group", saved.symbol));
                }
                list.push(saved);
            }
            Ok(list)
        };
        match cursor.read_str()?.as_str() {
            "data" => {
                let host = Saved::parse(octets(cursor)?, "inductive")?;
                let mut supports = Vec::new();
                for _ in 0..count(cursor)? {
                    let parameter = cursor.read_len()?;
                    let sort = match cursor.read_str()?.as_str() {
                        "type" => AllSupportSort::Type,
                        "omega" => AllSupportSort::Omega,
                        other => return Err(format!("unknown sort {other:?} of a support family")),
                    };
                    supports.push((parameter, sort, Saved::parse(octets(cursor)?, "inductive")?));
                }
                Ok(Self::Data { host, supports })
            }
            "postulate" => Ok(Self::Postulate(Saved::parse(octets(cursor)?, "opaque")?)),
            "definitions" => {
                let companions = list(cursor)?;
                let members = list(cursor)?;
                if members.is_empty() {
                    return Err("a group of definitions has no member".into());
                }
                Ok(Self::Definitions {
                    companions,
                    members,
                })
            }
            other => Err(format!("unknown kind of group {other:?}")),
        }
    }

    fn declarations(&self) -> Vec<&Saved<'a>> {
        match self {
            Self::Data { host, supports } => std::iter::once(host)
                .chain(supports.iter().map(|(_, _, support)| support))
                .collect(),
            Self::Postulate(postulate) => vec![postulate],
            Self::Definitions {
                companions,
                members,
            } => companions.iter().chain(members).collect(),
        }
    }
}

impl<'a> Saved<'a> {
    /// Read the whole declaration once without an environment. Every later read
    /// of the same octets can fail only on a name.
    fn parse(octets: &'a [u8], kind: &str) -> Parsed<Self> {
        let mut terms = Terms::new(octets, &|_, _| Some(GlobalId(0)));
        let head = terms.head(kind)?;
        let mut constructors = Vec::new();
        match kind {
            "transparent" => {
                terms.term()?;
                terms.term()?;
            }
            "opaque" => {
                terms.term()?;
            }
            _ => {
                for constructor in terms.data()?.constructors {
                    let (_, parent) = constructor
                        .symbol
                        .components
                        .split_last()
                        .ok_or("no name")?;
                    if constructor.symbol.namespace != SymbolNamespace::Constructor
                        || parent != head.symbol.components
                    {
                        return Err(format!(
                            "{} is no constructor of {}",
                            constructor.symbol, head.symbol
                        ));
                    }
                    constructors.push(constructor.symbol);
                }
            }
        }
        at_end(&terms.cursor)?;
        Ok(Self {
            symbol: declared(head.symbol, SOURCE)?,
            constructors,
            octets,
        })
    }
}

/// What kind of declaration a reference is allowed to name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Use {
    Value,
    Data,
    Constructor,
}

/// The reader of a declaration's octets. `resolve` gives the identity behind a
/// name; the first name without one is kept in `unknown`.
struct Terms<'a, 'r> {
    cursor: CanonicalCursor<'a>,
    resolve: &'r dyn Fn(&StableSymbol, Use) -> Option<GlobalId>,
    unknown: Option<StableSymbol>,
    depth: usize,
}

struct Head {
    symbol: StableSymbol,
    /// The label of a postulate.
    label: String,
    level_params: Vec<LevelVar>,
}

struct SavedConstructor {
    symbol: StableSymbol,
    args: Vec<Term>,
    target_indices: Vec<Term>,
}

struct SavedData {
    params: Vec<Term>,
    indices: Vec<Term>,
    level: Level,
    constructors: Vec<SavedConstructor>,
}

impl<'a, 'r> Terms<'a, 'r> {
    fn new(octets: &'a [u8], resolve: &'r dyn Fn(&StableSymbol, Use) -> Option<GlobalId>) -> Self {
        Self {
            cursor: CanonicalCursor::new(octets),
            resolve,
            unknown: None,
            depth: 0,
        }
    }

    fn head(&mut self, kind: &str) -> Parsed<Head> {
        let found = self.cursor.read_str()?;
        if found != kind {
            return Err(format!("expected a declaration {kind:?}, found {found:?}"));
        }
        let symbol = decode_stable_symbol(&mut self.cursor)?;
        let label = if kind == "opaque" {
            self.cursor.read_str()?
        } else {
            String::new()
        };
        self.cursor.expect_tag("level_params")?;
        let mut level_params = Vec::new();
        for _ in 0..count(&mut self.cursor)? {
            level_params.push(self.level_variable()?);
        }
        Ok(Head {
            symbol,
            label,
            level_params,
        })
    }

    fn data(&mut self) -> Parsed<SavedData> {
        let params = self.terms()?;
        let indices = self.terms()?;
        let level = self.level()?;
        self.term()?; // the former's type: the kernel builds it again
        self.cursor.expect_tag("constructors")?;
        let mut constructors = Vec::new();
        for _ in 0..count(&mut self.cursor)? {
            self.cursor.expect_tag("constructor")?;
            let symbol = decode_stable_symbol(&mut self.cursor)?;
            let args = self.terms()?;
            let target_indices = self.terms()?;
            self.term()?; // the constructor's type, built again too
            self.cursor.expect_tag("recursive_positions")?;
            for _ in 0..count(&mut self.cursor)? {
                self.cursor.read_u64()?;
            }
            constructors.push(SavedConstructor {
                symbol,
                args,
                target_indices,
            });
        }
        Ok(SavedData {
            params,
            indices,
            level,
            constructors,
        })
    }

    fn nested<T>(&mut self, read: impl FnOnce(&mut Self) -> Parsed<T>) -> Parsed<T> {
        self.depth += 1;
        if self.depth > MAX_SAVED_DEPTH {
            return Err(format!("nested deeper than {MAX_SAVED_DEPTH}"));
        }
        let read = read(self);
        self.depth -= 1;
        read
    }

    fn level_variable(&mut self) -> Parsed<LevelVar> {
        let number = self.cursor.read_u64()?;
        u32::try_from(number)
            .map(LevelVar)
            .map_err(|_| format!("level variable {number} is too large"))
    }

    /// The nesting of a level counts from the level, not from the term.
    fn level(&mut self) -> Parsed<Level> {
        let outer = std::mem::take(&mut self.depth);
        let level = self.inner_level();
        self.depth = outer;
        level
    }

    fn inner_level(&mut self) -> Parsed<Level> {
        self.nested(|this| match this.cursor.read_tag_ref()? {
            "level_zero" => Ok(Level::Zero),
            "level_suc" => Ok(this.inner_level()?.suc()),
            "level_max" => {
                let left = this.inner_level()?;
                Ok(left.max(this.inner_level()?))
            }
            "level_var" => Ok(Level::Var(this.level_variable()?)),
            other => Err(format!("unknown level {other:?}")),
        })
    }

    fn reference(&mut self, usage: Use) -> Parsed<(GlobalId, Vec<Level>)> {
        let symbol = decode_stable_symbol(&mut self.cursor)?;
        let id = match (self.resolve)(&symbol, usage) {
            Some(id) => id,
            None => {
                self.unknown = Some(symbol);
                return Err("unknown name".into());
            }
        };
        let mut levels = Vec::new();
        for _ in 0..count(&mut self.cursor)? {
            levels.push(self.level()?);
        }
        Ok((id, levels))
    }

    fn terms(&mut self) -> Parsed<Vec<Term>> {
        let mut terms = Vec::new();
        for _ in 0..count(&mut self.cursor)? {
            terms.push(self.term()?);
        }
        Ok(terms)
    }

    fn boxed(&mut self) -> Parsed<Box<Term>> {
        self.term().map(Box::new)
    }

    fn term(&mut self) -> Parsed<Term> {
        self.nested(|this| match this.cursor.read_tag_ref()? {
            "type" => Ok(Term::Type(this.level()?)),
            "omega" => Ok(Term::Omega(this.level()?)),
            "var" => Ok(Term::Var(this.cursor.read_len()?)),
            "int_lit" => Ok(Term::IntLit(BigInt::from_signed_bytes_be(octets(
                &mut this.cursor,
            )?))),
            "const" => {
                let (id, level_args) = this.reference(Use::Value)?;
                Ok(Term::Const { id, level_args })
            }
            "ind_former" => {
                let (id, level_args) = this.reference(Use::Data)?;
                Ok(Term::IndFormer { id, level_args })
            }
            "constructor_ref" => {
                let (id, level_args) = this.reference(Use::Constructor)?;
                Ok(Term::Constructor { id, level_args })
            }
            "elim" => this.eliminator(),
            "pi" => this.two(Term::Pi),
            "lam" => this.two(Term::Lam),
            "app" => this.two(Term::App),
            "sigma" => this.two(Term::Sigma),
            "pair" => this.two(Term::Pair),
            "ascript" => this.two(Term::Ascript),
            "absurd" => this.two(Term::Absurd),
            "proj1" => Ok(Term::Proj1(this.boxed()?)),
            "proj2" => Ok(Term::Proj2(this.boxed()?)),
            "refl" => Ok(Term::Refl(this.boxed()?)),
            "quot_class" => Ok(Term::QuotClass(this.boxed()?)),
            "trunc" => Ok(Term::Trunc(this.boxed()?)),
            "trunc_proj" => Ok(Term::TruncProj(this.boxed()?)),
            "let" => this.three(|ty, val, body| Term::Let { ty, val, body }),
            "eq" => this.three(Term::Eq),
            "j" => this.three(Term::J),
            "quot" => this.three(Term::Quot),
            "cast" => this.four(Term::Cast),
            "quot_elim" => this.four(|motive, method, respect, scrut| Term::QuotElim {
                motive,
                method,
                respect,
                scrut,
            }),
            other => Err(format!("unknown term {other:?}")),
        })
    }

    #[inline(never)]
    fn eliminator(&mut self) -> Parsed<Term> {
        let (fam, level_args) = self.reference(Use::Data)?;
        Ok(Term::Elim {
            fam,
            level_args,
            params: self.terms()?,
            motive: self.boxed()?,
            methods: self.terms()?,
            indices: self.terms()?,
            scrut: self.boxed()?,
        })
    }

    #[inline(never)]
    fn two(&mut self, build: fn(Box<Term>, Box<Term>) -> Term) -> Parsed<Term> {
        let first = self.boxed()?;
        Ok(build(first, self.boxed()?))
    }

    #[inline(never)]
    fn three(&mut self, build: fn(Box<Term>, Box<Term>, Box<Term>) -> Term) -> Parsed<Term> {
        let first = self.boxed()?;
        let second = self.boxed()?;
        Ok(build(first, second, self.boxed()?))
    }

    #[inline(never)]
    fn four(
        &mut self,
        build: fn(Box<Term>, Box<Term>, Box<Term>, Box<Term>) -> Term,
    ) -> Parsed<Term> {
        let first = self.boxed()?;
        let second = self.boxed()?;
        let third = self.boxed()?;
        Ok(build(first, second, third, self.boxed()?))
    }
}

// --- reader -----------------------------------------------------------------

/// Read `octets` into a copy of `prelude`, a fresh [`ElabEnv`], and let the
/// kernel admit every declaration again. `expected` is the digest of the export
/// that the caller wants ([`saved_export_digest`]); it must come from elsewhere
/// than the file. A refusal changes nothing.
///
/// What is admitted is checked, but only the digest ties it to the name it has:
/// another valid theorem under the same name would be admitted as well. And
/// [`ReadExport::assumptions`] is part of the answer, since a file may assume
/// anything.
///
/// Run it on a stack of 256 MiB, as the `ken` tool does for elaboration. With a
/// smaller one, a term within [`MAX_SAVED_DEPTH`] can end the process.
pub fn read_saved_export(
    prelude: &ElabEnv,
    octets: &[u8],
    expected: [u8; 32],
) -> Result<ReadExport, SavedExportError> {
    let file = File::expected(octets, expected)?;
    let own = Named::of(prelude)?;
    for decl in prelude.env.decls() {
        if !prelude
            .prelude_env
            .pre_source_names
            .contains_key(&decl.id())
        {
            return Err(SavedExportError::NotAPrelude {
                symbol: own.symbol(decl.id())?.to_string(),
            });
        }
    }
    let mut reader = Reader::new(prelude, own);
    let (root, assumptions) = reader.read(&file)?;
    let names = reader.known.0.into_iter();
    Ok(ReadExport {
        root,
        assumptions,
        env: reader.env,
        names: names.map(|(name, (id, _))| (name, id)).collect(),
        literals: reader.literals,
        named: reader.named,
    })
}

/// The exports of one library, read into the environment of the program that calls
/// them. The checks are those of [`read_saved_export`], but for the bare prelude:
/// other libraries may stand in the environment already. A file names what is theirs
/// under [`of_library`] alone, and only [`Reader::take_of`] gives such a name a meaning:
/// that of a library which the companion lists.
///
/// The files of one library share their names. What an earlier file declared is
/// compared and used again.
///
/// A declaration of a file module that the environment has already is not admitted a
/// second time. The library's one must be the same, and the present one stands for it.
pub(crate) struct LibraryReader<'p>(Reader<'p>);

/// What the files of a library give an environment.
pub(crate) struct ReadLibrary {
    pub(crate) env: GlobalEnv,
    pub(crate) literals: BTreeMap<GlobalId, NumericLitVal>,
    /// The names that the files gave.
    pub(crate) names: DeclaredNames,
    /// The declarations that were not admitted, because they were there.
    pub(crate) taken: BTreeSet<StableSymbol>,
}

impl<'p> LibraryReader<'p> {
    pub(crate) fn new(env: &'p ElabEnv, shared: Shared<'p>) -> Result<Self, SavedExportError> {
        let mut reader = Reader::new(env, Named::of_prelude(env)?);
        reader.shared = Some(shared);
        Ok(Self(reader))
    }

    /// The export's identity and everything assumed that it reaches. After an error
    /// the reader is of no use.
    pub(crate) fn read(
        &mut self,
        octets: &[u8],
        expected: [u8; 32],
    ) -> Result<(StableSymbol, GlobalId, Vec<Assumption>), SavedExportError> {
        let file = File::expected(octets, expected)?;
        let (root, assumptions) = self.0.read(&file)?;
        Ok((file.root.clone(), root, assumptions))
    }

    /// The declaration that a name of the files stands for.
    pub(crate) fn id(&self, symbol: &StableSymbol) -> Option<GlobalId> {
        self.0.known.id(symbol)
    }

    /// What `assumption` states, with the names of the file in place of numbers.
    pub(crate) fn statement(&self, assumption: &Assumption) -> String {
        let mut text = format!("{:?}", assumption.ty);
        let mut heads = BTreeSet::new();
        collect_heads(&self.0.env, &assumption.ty, &mut heads);
        // The larger numbers first: `g12` is a part of `g123`.
        for id in heads.iter().rev() {
            if let Some(symbol) = self.0.named.symbols.get(id) {
                text = text.replace(&id.to_string(), &symbol.to_string());
            }
        }
        text
    }

    pub(crate) fn finish(self) -> ReadLibrary {
        ReadLibrary {
            env: self.0.env,
            literals: self.0.literals,
            names: DeclaredNames(self.0.named),
            taken: self.0.taken,
        }
    }
}

/// The names given so far, and what each stands for. A term may use no other,
/// and none for something else than it is.
#[derive(Default)]
struct Known(BTreeMap<StableSymbol, (GlobalId, Use)>);

impl Known {
    fn id(&self, symbol: &StableSymbol) -> Option<GlobalId> {
        self.0.get(symbol).map(|(id, _)| *id)
    }

    /// Read a declaration's octets. `family` is the identity of the data type
    /// that the octets declare, which is not known otherwise.
    fn read<T>(
        &self,
        saved: &Saved<'_>,
        kind: &str,
        family: Option<GlobalId>,
        read: impl FnOnce(&mut Terms<'_, '_>) -> Parsed<T>,
    ) -> Result<(Head, T), SavedExportError> {
        let resolve = |symbol: &StableSymbol, usage: Use| {
            let (id, is) = match family {
                Some(family) if *symbol == saved.symbol => (family, Use::Data),
                _ => *self.0.get(symbol)?,
            };
            (is == usage).then_some(id)
        };
        let mut terms = Terms::new(saved.octets, &resolve);
        let parsed = match terms.head(kind) {
            Ok(head) => read(&mut terms).map(|read| (head, read)),
            Err(reason) => Err(reason),
        };
        parsed.map_err(|reason| match terms.unknown.take() {
            Some(name) => SavedExportError::UnknownName {
                owner: saved.symbol.clone(),
                name,
            },
            None => SavedExportError::Structure(reason),
        })
    }
}

/// What the files of a library may share with the environment that they are read into.
#[derive(Clone, Copy)]
pub(crate) struct Shared<'p> {
    /// The declarations of the library that a file module declares, with the module's
    /// path.
    pub(crate) modules: &'p BTreeMap<StableSymbol, String>,
    /// Those that stand in the environment.
    pub(crate) present: &'p ModuleDeclarations,
    /// The libraries with which it was built, each with what its files name.
    pub(crate) libraries: &'p BTreeMap<&'p str, &'p ModuleDeclarations>,
}

impl<'p> Shared<'p> {
    /// The present declarations of the same modules, if each member of `group` has one.
    fn same_module(&self, group: &Group<'_>) -> Option<Vec<&'p ModuleDeclaration>> {
        let present = |saved: &Saved<'_>| {
            let module = self.modules.get(&saved.symbol)?;
            let present = self.present.found.get(&saved.symbol)?;
            (present.module == *module).then_some(present)
        };
        group.declarations().into_iter().map(present).collect()
    }
}

struct Reader<'p> {
    env: GlobalEnv,
    prelude: &'p ElabEnv,
    known: Known,
    literals: BTreeMap<GlobalId, NumericLitVal>,
    named: Named,
    shared: Option<Shared<'p>>,
    taken: BTreeSet<StableSymbol>,
}

impl<'p> Reader<'p> {
    /// `named` holds the names of the prelude.
    fn new(prelude: &'p ElabEnv, named: Named) -> Self {
        Self {
            env: prelude.env.clone(),
            prelude,
            known: Known::default(),
            literals: BTreeMap::new(),
            named,
            shared: None,
            taken: BTreeSet::new(),
        }
    }

    /// The root and what it assumes, after every check.
    fn read(&mut self, file: &File<'_>) -> Result<(GlobalId, Vec<Assumption>), SavedExportError> {
        self.prelude(&file.prelude)?;
        self.literals(&file.literals)?;
        for group in &file.groups {
            // An earlier file of the same library may hold the whole group. The
            // comparison below then shows that it is the same one. A part of it
            // cannot stand alone.
            let mut earlier = group.declarations().into_iter();
            let known = |saved: &&Saved<'_>| self.known.0.contains_key(&saved.symbol);
            match earlier.clone().find(known) {
                None => match (self.shared, library_of(&group.declarations()[0].symbol)) {
                    (Some(shared), Some(library)) => self.take_of(shared, library, group)?,
                    _ => match self.present(group) {
                        Some((present, names)) => {
                            self.take(group, &present, names)?;
                            let taken = group.declarations().into_iter();
                            self.taken.extend(taken.map(|saved| saved.symbol.clone()));
                        }
                        None => self.admit(group)?,
                    },
                },
                Some(part) if !earlier.all(|saved| known(&saved)) => {
                    return Err(SavedExportError::Compare {
                        symbol: part.symbol.clone(),
                    });
                }
                Some(_) => {}
            }
        }
        for saved in file.groups.iter().flat_map(Group::declarations) {
            self.compare(saved)?;
        }
        self.reached(file)
    }

    fn give(&mut self, symbol: &StableSymbol, id: GlobalId, is: Use) {
        self.known.0.insert(symbol.clone(), (id, is));
        self.named.name(id, symbol.clone());
    }

    /// The declarations that stand for `group`, if it is one that the environment has.
    ///
    /// A present declaration can use one that the file has, but not as that of a module.
    /// Then the library's table is wrong, which the check of the table says: here it
    /// would look like a difference between the two declarations.
    fn present(&self, group: &Group<'_>) -> Option<(Vec<&'p ModuleDeclaration>, &'p Named)> {
        let shared = self.shared?;
        let present = shared.same_module(group)?;
        let used = present
            .iter()
            .flat_map(|present| uses(&self.env, present.id, false));
        let mut used = used.filter(|id| !is_literal(&self.env, *id));
        let is_other = |id: GlobalId| {
            let symbol = shared.present.named.symbols.get(&id);
            let known = symbol.and_then(|symbol| self.known.id(symbol));
            known.is_some_and(|known| known != id)
        };
        (!used.any(is_other)).then_some((present, &shared.present.named))
    }

    /// Let the declarations of `library` stand for `group`, which names them. They are
    /// never admitted here: the library brought them.
    fn take_of(
        &mut self,
        shared: Shared<'p>,
        library: &str,
        group: &Group<'_>,
    ) -> Result<(), SavedExportError> {
        let mut present = Vec::new();
        for saved in group.declarations() {
            let symbol = saved.symbol.clone();
            let Some(table) = shared.libraries.get(library) else {
                return Err(SavedExportError::Unlisted { symbol });
            };
            let holder = format!("the library {library}");
            let found = table.found.get(&symbol);
            present.push(found.ok_or(SavedExportError::Differs { symbol, holder })?);
        }
        self.take(group, &present, &shared.libraries[library].named)
    }

    /// Let the present declarations stand for `group`, if they are the same.
    ///
    /// Their constructors keep the `names` that they have. By the names of the file and
    /// the places alone, `A | B` and `B | A` would be equal.
    fn take(
        &mut self,
        group: &Group<'_>,
        present: &[&'p ModuleDeclaration],
        names: &'p Named,
    ) -> Result<(), SavedExportError> {
        let declarations = group.declarations();
        for (saved, present) in declarations.iter().zip(present) {
            let is = match self.env.inductive(present.id) {
                Some(_) => Use::Data,
                None => Use::Value,
            };
            self.give(&saved.symbol, present.id, is);
            let family = self.prelude.env.inductive(present.id);
            for constructor in family.iter().flat_map(|family| &family.constructors) {
                self.give(
                    names.symbol(constructor.id)?,
                    constructor.id,
                    Use::Constructor,
                );
            }
            for id in uses(&self.env, present.id, false) {
                if let Some(literal) = names.literals.get(&id) {
                    self.named.name_literal(id, literal.clone());
                }
            }
        }
        for (saved, present) in declarations.iter().zip(present) {
            if !self.is_same(saved, present.id) {
                return Err(present.differs(&saved.symbol));
            }
        }
        if let Group::Data { host, supports } = group {
            let id = present[0].id;
            let same = supports.len() == self.env.all_supports_for(id).len()
                && supports
                    .iter()
                    .zip(&present[1..])
                    .all(|(support, present)| {
                        self.env.all_support(id, support.0, support.1) == Some(present.id)
                    });
            if !same {
                return Err(present[0].differs(&host.symbol));
            }
        }
        Ok(())
    }

    /// Whether the present declaration `id` has the octets of `saved`, and uses what the
    /// names in them stand for. A name that no file gave is a difference. Of a literal the
    /// value counts, which is its name: each occurrence in a source has its own number.
    fn is_same(&self, saved: &Saved<'_>, id: GlobalId) -> bool {
        let is_known = |used: GlobalId| {
            let symbol = self.named.symbols.get(&used);
            let known = symbol.and_then(|symbol| self.known.id(symbol));
            known.is_some_and(|known| known == used || is_literal(&self.env, used))
        };
        uses(&self.env, id, false).into_iter().all(is_known)
            && declaration_octets(&self.env, &self.named, id)
                .is_ok_and(|octets| octets == saved.octets)
    }

    /// Each prelude declaration that the file was written against is the one of
    /// this prelude.
    fn prelude(&mut self, listed: &[(StableSymbol, &[u8])]) -> Result<(), SavedExportError> {
        let mut own: BTreeMap<StableSymbol, GlobalId> = BTreeMap::new();
        let pre_source = &self.prelude.prelude_env.pre_source_names;
        for decl in self.prelude.env.decls() {
            if pre_source.contains_key(&decl.id()) {
                own.insert(self.named.symbol(decl.id())?.clone(), decl.id());
            }
        }
        for (symbol, digest) in listed {
            let refused = || SavedExportError::Prelude {
                symbol: symbol.clone(),
            };
            let id = *own.get(symbol).ok_or_else(refused)?;
            let octets = declaration_octets(&self.env, &self.named, id)?;
            if saved_export_digest(&octets) != **digest {
                return Err(refused());
            }
            match self.prelude.env.inductive(id) {
                None => self.give(symbol, id, Use::Value),
                Some(family) => {
                    self.give(symbol, id, Use::Data);
                    for constructor in &family.constructors {
                        let symbol = self.named.symbol(constructor.id)?.clone();
                        self.give(&symbol, constructor.id, Use::Constructor);
                    }
                }
            }
        }
        Ok(())
    }

    /// Admit the literals. The kernel does not know which value belongs to which
    /// type, so [`literal_octets`] decides that, never the file.
    fn literals(&mut self, entries: &[LiteralEntry]) -> Result<(), SavedExportError> {
        for entry in entries {
            let symbol = entry.symbol();
            let refused = |reason: &str| SavedExportError::Literal {
                symbol: symbol.clone(),
                reason: reason.into(),
            };
            let ty = self
                .known
                .id(&entry.ty)
                .ok_or_else(|| refused("its type is not in the prelude section"))?;
            let LiteralPayload { kind, octets } = &entry.value;
            let value = literal_value(kind, octets)
                .ok_or_else(|| refused("its octets are no value of its kind"))?;
            match literal_octets(&self.prelude.numeric_env, ty, &value) {
                Some(form) if form == (kind.as_str(), octets.clone()) => {}
                Some(_) => return Err(refused("its value is not written in its one form")),
                None => return Err(refused("its type has no such literal")),
            }
            // A definition of the prelude may already hold this literal; the
            // kernel compares literals by identity.
            let own = self.named.literals.iter();
            let own = own
                .filter(|(_, literal)| *literal == entry)
                .map(|(id, _)| *id);
            // What an earlier file of the library gave stays the same one. Those of the
            // present declarations are named beside it.
            let given = self.known.id(&symbol);
            let id = match given.or_else(|| own.min()) {
                Some(id) => id,
                None => {
                    let admitted = match &value {
                        NumericLitVal::Str(text) => {
                            declare_checked_string_literal(&mut self.env, text.as_str())
                        }
                        _ => {
                            let ty = if self.env.inductive(ty).is_some() {
                                Term::indformer(ty, Vec::new())
                            } else {
                                Term::const_(ty, Vec::new())
                            };
                            declare_primitive(&mut self.env, Vec::new(), ty, PrimReduction::Literal)
                        }
                    };
                    admitted.map_err(|error| SavedExportError::Kernel {
                        symbol: symbol.clone(),
                        error,
                    })?
                }
            };
            self.known.0.insert(symbol, (id, Use::Value));
            self.named.name_literal(id, entry.clone());
            self.literals.insert(id, value);
        }
        Ok(())
    }

    fn admit(&mut self, group: &Group<'_>) -> Result<(), SavedExportError> {
        match group {
            Group::Data { host, supports } => self.admit_data(host, supports),
            Group::Postulate(saved) => {
                let (head, ty) = self
                    .known
                    .read(saved, "opaque", None, |terms| terms.term())?;
                closed(&saved.symbol, &ty)?;
                let id = declare_postulate(&mut self.env, head.label, head.level_params, ty)
                    .map_err(|error| refused_by_kernel(&saved.symbol, error))?;
                self.give(&saved.symbol, id, Use::Value);
                Ok(())
            }
            Group::Definitions {
                companions,
                members,
            } => self.admit_definitions(companions, members),
        }
    }

    fn admit_data(
        &mut self,
        host: &Saved<'_>,
        supports: &[(usize, AllSupportSort, Saved<'_>)],
    ) -> Result<(), SavedExportError> {
        let known = &self.known;
        let built = declare_inductive_try(&mut self.env, |family| {
            let (head, data) = known.read(host, "inductive", Some(family), |terms| terms.data())?;
            closed_data(&host.symbol, &data)?;
            Ok(InductiveSpec {
                level_params: head.level_params,
                params: data.params,
                indices: data.indices,
                level: data.level,
                constructors: data
                    .constructors
                    .into_iter()
                    .map(|constructor| CtorSpec {
                        args: constructor.args,
                        target_indices: constructor.target_indices,
                    })
                    .collect(),
            })
        });
        let family = match built {
            Ok(built) => built?,
            Err(error) => return Err(refused_by_kernel(&host.symbol, error)),
        };
        self.give_family(host, family)?;
        if supports.len() != self.env.all_supports_for(family).len() {
            return Err(SavedExportError::Compare {
                symbol: host.symbol.clone(),
            });
        }
        for (parameter, sort, support) in supports {
            let id = self.env.all_support(family, *parameter, *sort);
            let id = id.ok_or_else(|| SavedExportError::Compare {
                symbol: support.symbol.clone(),
            })?;
            self.give_family(support, id)?;
        }
        Ok(())
    }

    fn give_family(&mut self, saved: &Saved<'_>, id: GlobalId) -> Result<(), SavedExportError> {
        let family: Option<&InductiveDecl> = self.env.inductive(id);
        let constructors: Vec<GlobalId> = family
            .into_iter()
            .flat_map(|family| family.constructors.iter().map(|c| c.id))
            .collect();
        if constructors.len() != saved.constructors.len() {
            return Err(SavedExportError::Compare {
                symbol: saved.symbol.clone(),
            });
        }
        self.give(&saved.symbol, id, Use::Data);
        for (symbol, id) in saved.constructors.iter().zip(constructors) {
            self.give(symbol, id, Use::Constructor);
        }
        Ok(())
    }

    fn admit_definitions(
        &mut self,
        companions: &[Saved<'_>],
        members: &[Saved<'_>],
    ) -> Result<(), SavedExportError> {
        let first = if companions.is_empty() {
            None
        } else {
            Some(self.stage(companions)?)
        };
        let staged = self.stage(members)?;
        let bodies = self.bodies(members)?;
        let symbol = &members[0].symbol;
        match first {
            None => admit_pending(&mut self.env, staged, bodies)
                .map(|_| ())
                .map_err(|(error, _)| refused_by_kernel(symbol, error)),
            Some(first) => {
                let companions = self.bodies(companions)?;
                admit_pending_with_companions(&mut self.env, staged, bodies, first, companions)
                    .map(|_| ())
                    .map_err(|refusal| refused_by_kernel(symbol, refusal.error))
            }
        }
    }

    fn stage(&mut self, group: &[Saved<'_>]) -> Result<PendingAdmission, SavedExportError> {
        let mut specs = Vec::new();
        for saved in group {
            let (head, ty) = self
                .known
                .read(saved, "transparent", None, |terms| terms.term())?;
            closed(&saved.symbol, &ty)?;
            specs.push((saved.symbol.to_string(), head.level_params, ty));
        }
        let staged = stage_placeholders(&mut self.env, specs)
            .map_err(|error| refused_by_kernel(&group[0].symbol, error))?;
        let ids = staged.ids().to_vec();
        for (saved, id) in group.iter().zip(ids) {
            self.give(&saved.symbol, id, Use::Value);
        }
        Ok(staged)
    }

    fn bodies(&self, group: &[Saved<'_>]) -> Result<Vec<Term>, SavedExportError> {
        let mut bodies = Vec::new();
        for saved in group {
            let (_, body) = self.known.read(saved, "transparent", None, |terms| {
                terms.term()?;
                terms.term()
            })?;
            closed(&saved.symbol, &body)?;
            bodies.push(body);
        }
        Ok(bodies)
    }

    /// The parts that the kernel derives (support families, the types of
    /// constructors, recursive positions, levels in normal form) are compared,
    /// not read.
    fn compare(&self, saved: &Saved<'_>) -> Result<(), SavedExportError> {
        let same = match self.known.id(&saved.symbol) {
            Some(id) => declaration_octets(&self.env, &self.named, id)? == saved.octets,
            None => false,
        };
        if same {
            Ok(())
        } else {
            Err(SavedExportError::Compare {
                symbol: saved.symbol.clone(),
            })
        }
    }

    /// The root reaches exactly what the file lists.
    fn reached(&self, file: &File<'_>) -> Result<(GlobalId, Vec<Assumption>), SavedExportError> {
        let root = self
            .known
            .id(&file.root)
            .ok_or_else(|| SavedExportError::UnknownName {
                owner: file.root.clone(),
                name: file.root.clone(),
            })?;
        let reached = Reached::from(&self.env, &self.named, [root])?;
        let mut used: BTreeSet<StableSymbol> = reached.literals.keys().cloned().collect();
        for (symbol, id) in &reached.heads {
            used.insert(symbol.clone());
            for support in self.env.all_supports_for(*id) {
                used.insert(self.named.symbol(*support)?.clone());
            }
        }
        let mut listed: BTreeSet<StableSymbol> = file
            .prelude
            .iter()
            .map(|(symbol, _)| symbol.clone())
            .collect();
        listed.extend(file.literals.iter().map(LiteralEntry::symbol));
        let declarations = file.groups.iter().flat_map(Group::declarations);
        listed.extend(declarations.map(|saved| saved.symbol.clone()));
        if let Some(symbol) = used.symmetric_difference(&listed).next() {
            return Err(SavedExportError::Reach {
                symbol: symbol.clone(),
                listed: listed.contains(symbol),
            });
        }
        Ok((root, assumptions(&self.env, &self.named, &reached)?))
    }
}

fn refused_by_kernel(symbol: &StableSymbol, error: KernelError) -> SavedExportError {
    SavedExportError::Kernel {
        symbol: symbol.clone(),
        error,
    }
}

/// `18-judgments.md` §4.2: whoever calls `declare_*` gives well-formed terms.
fn closed(symbol: &StableSymbol, term: &Term) -> Result<(), SavedExportError> {
    closed_in(&Context::new(), term).map_err(|error| scope(symbol, error))
}

fn scope(symbol: &StableSymbol, error: KernelError) -> SavedExportError {
    SavedExportError::Scope {
        symbol: symbol.clone(),
        error,
    }
}

pub(crate) fn closed_in(context: &Context, term: &Term) -> Result<(), KernelError> {
    raw_well_formed(context, term).map(|_| ())
}

/// Each term of a data type in its own telescope. The kernel shifts the indices
/// of these terms before it checks them.
fn closed_data(symbol: &StableSymbol, data: &SavedData) -> Result<(), SavedExportError> {
    let constructors = data.constructors.iter();
    let constructors = constructors.map(|c| (&c.args[..], &c.target_indices[..]));
    telescopes_closed(&data.params, &data.indices, constructors)
        .map_err(|error| scope(symbol, error))
}

/// Each constructor is its arguments and the indices of its target.
pub(crate) fn telescopes_closed<'t>(
    params: &[Term],
    indices: &[Term],
    constructors: impl Iterator<Item = (&'t [Term], &'t [Term])>,
) -> Result<(), KernelError> {
    let telescope = |context: &mut Context, terms: &[Term]| {
        for term in terms {
            closed_in(context, term)?;
            context.push(term.clone());
        }
        Ok(())
    };
    let mut outer = Context::new();
    telescope(&mut outer, params)?;
    telescope(&mut outer.clone(), indices)?;
    for (args, target_indices) in constructors {
        let mut context = outer.clone();
        telescope(&mut context, args)?;
        for index in target_indices {
            closed_in(&context, index)?;
        }
    }
    Ok(())
}
