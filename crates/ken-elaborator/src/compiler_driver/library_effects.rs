//! The declaration table: what a program learns of a library's declarations beside their
//! checked types (`spec/40-runtime/49-library-artifact-contract.md` sections 2.2 and 6).
//!
//! The kernel's types have no effects. A `let` performs an action only if the
//! function that gives it has a row, so without the rows a program would not only
//! accept what it must refuse: it would leave actions out. The companion therefore
//! states them, and both sides hold what it states against the checked bodies.
//!
//! The bodies do not show an effect that stands only in a written function type, such
//! as the field `Int →[Console] HostIO a Int` of a data type. There the companion is
//! believed, as for fixity.
//!
//! A premise of a `requires` clause is a proof argument in the checked type. Only the
//! table says that a call does not write it: the compiler takes the proof from the scope
//! or leaves an open obligation. Without that entry a call must give the proof.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use ken_kernel::{whnf, Context, Decl, GlobalId, InductiveDecl, Term};

use super::collect_term_constants;
use super::library_modules::{LibraryTable, ModuleTable};
use super::library_types::reached_from_types;
use super::native_library::library_key;
use crate::checked_core::{canonical_symbol_bytes, CanonicalCursor, CanonicalSink, StableSymbol};
use crate::effects::{EffectRow, RowType};
use crate::omega_erasure::is_omega_classified;
use crate::saved_export::{is_of_prelude, is_own, DeclaredNames, SavedExportError};
use crate::ElabEnv;

/// The kinds of an entry in the declaration table.
const EFFECTS: &str = "effects";
const LIBRARY: &str = "library";
const MODULE: &str = "module";
const REQUIRES: &str = "requires";

/// Labels in ascending order.
type Labels = BTreeSet<String>;

/// A declaration of the library and what is wrong with its entry.
pub(super) type Refused = (StableSymbol, String);

/// By the octets of the symbol.
pub(super) type Described = BTreeMap<Vec<u8>, (StableSymbol, GlobalId)>;

/// The content of an entry of the kind `effects`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeclaredEffects {
    /// What a use of the declaration may perform.
    pub own: Labels,
    /// What the functions in the type that it is may perform.
    pub carried: Labels,
    /// For each parameter and index of a family, whether the effects in an argument
    /// count. `None` counts them all.
    pub charged: Option<Vec<bool>>,
}

/// The content of an entry of the kind `requires`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Premises {
    /// How many arguments a call writes.
    pub parameters: usize,
    /// How many proofs follow them. Never 0.
    pub premises: usize,
}

/// An entry of the declaration table, by its kind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeclaredFact {
    Effects(DeclaredEffects),
    /// The `companion_hash` of a library with which this one was built. The entry is that
    /// of the library and not of a declaration.
    Library([u8; 32]),
    /// The path of the file module that declares it.
    Module(String),
    Requires(Premises),
}

/// The declaration table, by the octets of the symbols and then by the kinds.
pub(super) type DeclarationTable = Vec<(StableSymbol, DeclaredFact)>;

fn labels(row: Option<&RowType>) -> Result<Labels, String> {
    let Some(row) = row else {
        return Ok(Labels::new());
    };
    if !row.row_vars().is_empty() {
        return Err("it has the effects of an argument".to_string());
    }
    Ok(row.concrete_effects().effects().cloned().collect())
}

fn row(labels: &Labels) -> RowType {
    RowType::concrete(EffectRow::from_effects(labels.iter().cloned()))
}

impl DeclaredEffects {
    /// As the source of `id` states them.
    pub(super) fn of(env: &ElabEnv, id: GlobalId) -> Result<Self, String> {
        Ok(Self {
            own: labels(env.effect_rows_by_id.get(&id))?,
            carried: labels(env.type_carried_rows_by_id.get(&id))?,
            charged: env.type_charged_args_by_id.get(&id).cloned(),
        })
    }

    pub(crate) fn own_row(&self) -> RowType {
        row(&self.own)
    }

    pub(crate) fn carried_row(&self) -> RowType {
        row(&self.carried)
    }

    /// Against the declaration `id`, whose body reaches the effects `reached`.
    fn check(&self, env: &ElabEnv, id: GlobalId, reached: &Labels) -> Result<(), String> {
        if let Some(charged) = &self.charged {
            let family = env.env.inductive(id);
            let family = family.ok_or("it is no data type and has parameters")?;
            let needed = charged_positions(family);
            if charged.len() != needed.len() {
                return Err("it has another number of parameters and indices".to_string());
            }
            let mut positions = needed.iter().zip(charged);
            if positions.any(|(needed, stated)| *needed && !*stated) {
                return Err("a parameter that its fields name is said not to count".to_string());
            }
        }
        match reached.difference(&self.own).next() {
            Some(effect) => Err(format!(
                "its body reaches the effect {effect}, which its row does not state"
            )),
            None => Ok(()),
        }
    }

    fn encode(&self) -> Vec<u8> {
        let mut out = CanonicalSink::new();
        for labels in [&self.own, &self.carried] {
            out.seq_len(labels.len());
            labels.iter().for_each(|label| out.str(label));
        }
        out.u64(self.charged.is_some().into());
        if let Some(charged) = &self.charged {
            out.seq_len(charged.len());
            charged
                .iter()
                .for_each(|charged| out.u64((*charged).into()));
        }
        out.finish()
    }

    pub(super) fn read(content: &[u8]) -> Result<Self, String> {
        let cursor = &mut CanonicalCursor::new(content);
        let flag = |cursor: &mut CanonicalCursor<'_>| match cursor.read_u64()? {
            0 => Ok(false),
            1 => Ok(true),
            other => Err(format!("{other} is neither 0 nor 1")),
        };
        let labels = |cursor: &mut CanonicalCursor<'_>| {
            let mut labels = Labels::new();
            for _ in 0..cursor.read_count()? {
                let label = cursor.read_str()?;
                if labels.last().is_some_and(|last| *last >= label) {
                    return Err("the effects are not in ascending order".to_string());
                }
                labels.insert(label);
            }
            Ok(labels)
        };
        let effects = Self {
            own: labels(cursor)?,
            carried: labels(cursor)?,
            charged: if flag(cursor)? {
                let count = cursor.read_count()?;
                Some((0..count).map(|_| flag(cursor)).collect::<Result<_, _>>()?)
            } else {
                None
            },
        };
        nothing_left(cursor)?;
        Ok(effects)
    }
}

impl Premises {
    fn of(env: &ElabEnv, id: GlobalId) -> Option<Self> {
        let (parameters, premises) = env.preconditions.get(&id).copied()?;
        Some(Self {
            parameters,
            premises,
        })
    }

    /// Whether `ty` takes the arguments of a call and after them as many proofs. The
    /// numbers may come from a file, so nothing is reserved for them or added.
    fn check(self, env: &ElabEnv, ty: &Term) -> Result<(), String> {
        let mut context = Context::new();
        let mut ty = ty.clone();
        let kinds = (0..self.parameters).map(|_| false);
        let kinds = kinds.chain((0..self.premises).map(|_| true));
        for (place, is_premise) in kinds.enumerate() {
            let Term::Pi(domain, codomain) = whnf(&env.env, &context, &ty) else {
                return Err("its type takes fewer arguments than its premises say".to_string());
            };
            let is_proof = is_omega_classified(&env.env, &context, &domain);
            if is_premise && !is_proof.map_err(|error| error.to_string())? {
                return Err(format!("argument {} is not a proof", place + 1));
            }
            context.push(*domain);
            ty = *codomain;
        }
        Ok(())
    }
}

impl DeclaredFact {
    /// What the source of `id` states and its checked type does not say, in the order of
    /// the kinds.
    pub(super) fn of_source(env: &ElabEnv, id: GlobalId) -> Result<Vec<Self>, String> {
        let effects = DeclaredEffects::of(env, id).map(Self::Effects)?;
        let premises = Premises::of(env, id).map(Self::Requires);
        Ok([Some(effects), premises].into_iter().flatten().collect())
    }

    fn kind(&self) -> &'static str {
        match self {
            Self::Effects(_) => EFFECTS,
            Self::Library(_) => LIBRARY,
            Self::Module(_) => MODULE,
            Self::Requires(_) => REQUIRES,
        }
    }

    fn content(&self) -> Vec<u8> {
        match self {
            Self::Effects(effects) => effects.encode(),
            Self::Library(hash) => hash.to_vec(),
            Self::Module(module) => {
                let mut out = CanonicalSink::new();
                out.str(module);
                out.finish()
            }
            Self::Requires(Premises {
                parameters,
                premises,
            }) => {
                let mut out = CanonicalSink::new();
                out.seq_len(*parameters);
                out.seq_len(*premises);
                out.finish()
            }
        }
    }

    fn of_kind(kind: &str, content: &[u8]) -> Result<Self, String> {
        match kind {
            EFFECTS => DeclaredEffects::read(content).map(Self::Effects),
            LIBRARY => {
                let hash = content.try_into();
                Ok(Self::Library(hash.map_err(|_| {
                    "the hash of a library does not have 32 octets"
                })?))
            }
            MODULE => {
                let cursor = &mut CanonicalCursor::new(content);
                let module = cursor.read_str()?;
                nothing_left(cursor)?;
                Ok(Self::Module(module))
            }
            REQUIRES => {
                let cursor = &mut CanonicalCursor::new(content);
                let premises = Premises {
                    parameters: cursor.read_len()?,
                    premises: cursor.read_len()?,
                };
                if premises.premises == 0 {
                    return Err("an entry says that there is no premise".to_string());
                }
                nothing_left(cursor)?;
                Ok(Self::Requires(premises))
            }
            _ => Err(format!("unknown kind {kind:?} in the declaration table")),
        }
    }
}

fn nothing_left(cursor: &CanonicalCursor<'_>) -> Result<(), String> {
    match cursor.remaining() {
        0 => Ok(()),
        left => Err(format!("{left} octets follow the content of an entry")),
    }
}

pub(super) fn encode_declarations(table: &DeclarationTable, out: &mut CanonicalSink) {
    out.seq_len(table.len());
    for (symbol, fact) in table {
        symbol.encode(out);
        out.str(fact.kind());
        out.bytes(&fact.content());
    }
}

/// An entry after its symbol. Its kind is the second part of its place in the order.
pub(super) fn read_fact(
    cursor: &mut CanonicalCursor<'_>,
) -> Result<(&'static str, DeclaredFact), String> {
    let kind = cursor.read_str()?;
    let length = cursor.read_len()?;
    let fact = DeclaredFact::of_kind(&kind, cursor.read_exact(length)?)?;
    Ok((fact.kind(), fact))
}

/// What the declaration table has an entry for: each export, and what of the library the
/// types of the exports reach (section 2.3). What is another library's stands in the
/// companion of that one.
pub(super) fn described(
    env: &ElabEnv,
    names: &DeclaredNames,
    exports: &[GlobalId],
) -> Result<Described, SavedExportError> {
    let mut described = reached_from_types(env, names, exports.iter().copied())?;
    for id in exports {
        described.insert(names.symbol(*id)?.clone(), *id);
    }
    let of_library = described.into_iter().filter(|(symbol, _)| is_own(symbol));
    Ok(of_library
        .map(|(symbol, id)| (canonical_symbol_bytes(&symbol), (symbol, id)))
        .collect())
}

/// The table of a library, as its source states the facts and with the check that a
/// program makes of them. `modules` are what file modules declare, which can be more than
/// what is `described`, and `libraries` those with which it was built.
pub(super) fn library_declarations(
    env: &ElabEnv,
    names: &DeclaredNames,
    exports: &[GlobalId],
    described: &Described,
    modules: &ModuleTable,
    libraries: &LibraryTable,
) -> Result<DeclarationTable, Refused> {
    let mut table = Vec::with_capacity(described.len());
    let modules = modules.iter();
    let modules = modules.map(|(symbol, m)| (symbol.clone(), DeclaredFact::Module(m.clone())));
    let libraries = libraries.iter();
    let libraries = libraries.map(|(path, hash)| (library_key(path), DeclaredFact::Library(*hash)));
    table.extend(modules.chain(libraries));
    for (symbol, id) in described.values() {
        let facts = DeclaredFact::of_source(env, *id);
        let facts = facts.map_err(|reason| (symbol.clone(), reason))?;
        table.extend(facts.into_iter().map(|fact| (symbol.clone(), fact)));
    }
    table.sort_by_cached_key(|(symbol, fact)| (canonical_symbol_bytes(symbol), fact.kind()));
    checked_declarations(env, names, exports, described, &table)?;
    Ok(table)
}

/// Step 4 of section 6: `table` states the effects of each declaration that it must
/// describe, and nothing of any other, and says no less than the checked declarations
/// show. The entries by identity, without the modules, which `check_modules` holds, and the
/// libraries, which step 2 did.
pub(super) fn checked_declarations(
    env: &ElabEnv,
    names: &DeclaredNames,
    exports: &[GlobalId],
    described: &Described,
    table: &DeclarationTable,
) -> Result<Vec<(GlobalId, DeclaredFact)>, Refused> {
    let mut bodies = Bodies::new(env, names);
    let mut with_effects = BTreeSet::new();
    let mut checked = Vec::with_capacity(table.len());
    for (symbol, fact) in table {
        let refused = |reason: String| (symbol.clone(), reason);
        let stated = || {
            let entry = described.get(&canonical_symbol_bytes(symbol));
            let id = entry.map(|(_, id)| *id);
            id.ok_or_else(|| refused("no export is it or has it in its type".to_string()))
        };
        match fact {
            DeclaredFact::Effects(effects) => {
                let id = stated()?;
                with_effects.insert(id);
                let reached = exports.contains(&id).then(|| bodies.reached(id));
                effects
                    .check(env, id, &reached.unwrap_or_default())
                    .map_err(refused)?;
                checked.push((id, fact.clone()));
            }
            DeclaredFact::Library(_) | DeclaredFact::Module(_) => {}
            DeclaredFact::Requires(premises) => {
                let id = stated()?;
                // A data type takes no premise.
                let ty = env.env.const_type(id).map(|(_, ty)| ty);
                let is_right = ty.map(|ty| premises.check(env, &ty));
                is_right
                    .unwrap_or_else(|| Err("it is a data type and has premises".to_string()))
                    .map_err(refused)?;
                checked.push((id, fact.clone()));
            }
        }
    }
    let mut described = described.values();
    match described.find(|(_, id)| !with_effects.contains(id)) {
        Some((symbol, _)) => Err((symbol.clone(), "it has no entry".to_string())),
        None => Ok(checked),
    }
}

/// The parameters that a field or an index of a constructor names, and all indices. What
/// the source counts may be more.
fn charged_positions(family: &InductiveDecl) -> Vec<bool> {
    fn names(term: &Term, index: usize) -> bool {
        match term {
            Term::Var(var) => *var == index,
            Term::Pi(a, b) | Term::Lam(a, b) | Term::Sigma(a, b) => {
                names(a, index) || names(b, index + 1)
            }
            Term::Let { ty, val, body } => {
                names(ty, index) || names(val, index) || names(body, index + 1)
            }
            _ => term.children().into_iter().any(|term| names(term, index)),
        }
    }
    let count = family.params.len();
    let parameter = |place: usize| {
        let index = count - 1 - place;
        family.constructors.iter().any(|constructor| {
            let fields = &constructor.args;
            let mut under = fields.iter().enumerate();
            under.any(|(before, field)| names(field, index + before))
                || constructor
                    .target_indices
                    .iter()
                    .any(|target| names(target, index + fields.len()))
        })
    };
    let indices = std::iter::repeat_n(true, family.indices.len());
    (0..count).map(parameter).chain(indices).collect()
}

/// What of the prelude's effects the checked bodies reach.
struct Bodies<'a> {
    env: &'a ElabEnv,
    names: &'a DeclaredNames,
    /// Of each declaration that was met, its effects and what its body names.
    met: HashMap<GlobalId, (Labels, BTreeSet<GlobalId>)>,
}

impl<'a> Bodies<'a> {
    fn new(env: &'a ElabEnv, names: &'a DeclaredNames) -> Self {
        Self {
            env,
            names,
            met: HashMap::new(),
        }
    }

    /// Every effect of a prelude's declaration that `export` leads to. An operation that
    /// a body builds itself has none in the source either (36 section 2.5).
    fn reached(&mut self, export: GlobalId) -> Labels {
        let mut reached = Labels::new();
        let mut seen = BTreeSet::from([export]);
        let mut open = vec![export];
        while let Some(id) = open.pop() {
            let (env, names) = (self.env, self.names);
            let (effects, named) = self.met.entry(id).or_insert_with(|| step(env, names, id));
            reached.extend(effects.iter().cloned());
            open.extend(named.iter().copied().filter(|id| seen.insert(*id)));
        }
        reached
    }
}

/// The effects of `id` if it is the prelude's and has any, or what its body names. A
/// proof is never run.
fn step(env: &ElabEnv, names: &DeclaredNames, id: GlobalId) -> (Labels, BTreeSet<GlobalId>) {
    if names.symbol(id).is_ok_and(is_of_prelude) {
        let row = env
            .effect_rows_by_id
            .get(&id)
            .map(RowType::concrete_effects);
        let effects = row.iter().flat_map(|row| row.effects().cloned());
        let effects = effects.collect::<Labels>();
        if !effects.is_empty() {
            return (effects, BTreeSet::new());
        }
    }
    let mut named = BTreeSet::new();
    if let Some(Decl::Transparent { ty, body, .. }) = env.env.lookup(id) {
        if !is_omega_classified(&env.env, &Context::new(), ty).unwrap_or(false) {
            collect_term_constants(body, &mut named);
        }
    }
    (Labels::new(), named)
}
