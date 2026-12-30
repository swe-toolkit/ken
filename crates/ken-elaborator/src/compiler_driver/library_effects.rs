//! What a program learns of the effects of a library's declarations
//! (`spec/40-runtime/49-library-artifact-contract.md` sections 2.2 and 6).
//!
//! The kernel's types have no effects. A `let` performs an action only if the
//! function that gives it has a row, so without the rows a program would not only
//! accept what it must refuse: it would leave actions out. The companion therefore
//! states them, and both sides hold what it states against the checked bodies.
//!
//! The bodies do not show an effect that stands only in a written function type, such
//! as the field `Int →[Console] HostIO a Int` of a data type. There the companion is
//! believed, as for fixity.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use ken_kernel::{Context, Decl, GlobalId, InductiveDecl, Term};

use super::collect_term_constants;
use super::library_types::reached_from_types;
use crate::checked_core::{canonical_symbol_bytes, CanonicalCursor, CanonicalSink, StableSymbol};
use crate::effects::{EffectRow, RowType};
use crate::omega_erasure::is_omega_classified;
use crate::saved_export::{is_of_prelude, DeclaredNames, SavedExportError};
use crate::ElabEnv;

/// The only kind of an entry in the declaration table.
const EFFECTS: &str = "effects";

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

/// The declaration table, by the octets of the symbols.
pub(super) type EffectTable = Vec<(StableSymbol, DeclaredEffects)>;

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

    fn read(content: &[u8]) -> Result<Self, String> {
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
        match cursor.remaining() {
            0 => Ok(effects),
            left => Err(format!("{left} octets follow the content of an entry")),
        }
    }
}

pub(super) fn encode_effects(table: &EffectTable, out: &mut CanonicalSink) {
    out.seq_len(table.len());
    for (symbol, effects) in table {
        symbol.encode(out);
        out.str(EFFECTS);
        out.bytes(&effects.encode());
    }
}

/// An entry after its symbol.
pub(super) fn read_effects(cursor: &mut CanonicalCursor<'_>) -> Result<DeclaredEffects, String> {
    let kind = cursor.read_str()?;
    if kind != EFFECTS {
        return Err(format!("unknown kind {kind:?} in the declaration table"));
    }
    let length = cursor.read_len()?;
    DeclaredEffects::read(cursor.read_exact(length)?)
}

/// What the declaration table has an entry for: each export, and what of the library the
/// types of the exports reach (section 2.3).
pub(super) fn described(
    env: &ElabEnv,
    names: &DeclaredNames,
    exports: &[GlobalId],
) -> Result<Described, SavedExportError> {
    let mut described = reached_from_types(env, names, exports.iter().copied())?;
    for id in exports {
        described.insert(names.symbol(*id)?.clone(), *id);
    }
    let of_library = described
        .into_iter()
        .filter(|(symbol, _)| !is_of_prelude(symbol));
    Ok(of_library
        .map(|(symbol, id)| (canonical_symbol_bytes(&symbol), (symbol, id)))
        .collect())
}

/// The table of a library, as its source states the effects and with the check that a
/// program makes.
pub(super) fn library_effects(
    env: &ElabEnv,
    names: &DeclaredNames,
    exports: &[GlobalId],
    described: Described,
) -> Result<EffectTable, Refused> {
    let table = described.values().map(|(symbol, id)| {
        let effects = DeclaredEffects::of(env, *id).map_err(|reason| (symbol.clone(), reason))?;
        Ok((symbol.clone(), effects))
    });
    let table = table.collect::<Result<_, _>>()?;
    checked_effects(env, names, exports, described, &table)?;
    Ok(table)
}

/// Step 4 of section 6: `table` has an entry for each declaration that it must describe
/// and no other, and says no less than the checked declarations show. The entries by
/// identity.
pub(super) fn checked_effects(
    env: &ElabEnv,
    names: &DeclaredNames,
    exports: &[GlobalId],
    mut described: Described,
    table: &EffectTable,
) -> Result<Vec<(GlobalId, DeclaredEffects)>, Refused> {
    let mut bodies = Bodies::new(env, names);
    let mut checked = Vec::with_capacity(table.len());
    for (symbol, effects) in table {
        let refused = |reason: &str| Err((symbol.clone(), reason.to_string()));
        let Some((_, id)) = described.remove(&canonical_symbol_bytes(symbol)) else {
            return refused("no export is it or has it in its type");
        };
        if let Some(charged) = &effects.charged {
            let Some(family) = env.env.inductive(id) else {
                return refused("it is no data type and has parameters");
            };
            let needed = charged_positions(family);
            if charged.len() != needed.len() {
                return refused("it has another number of parameters and indices");
            }
            if needed
                .iter()
                .zip(charged)
                .any(|(needed, stated)| *needed && !*stated)
            {
                return refused("a parameter that its fields name is said not to count");
            }
        }
        if exports.contains(&id) {
            if let Some(effect) = bodies.reached(id).difference(&effects.own).next() {
                return refused(&format!(
                    "its body reaches the effect {effect}, which its row does not state"
                ));
            }
        }
        checked.push((id, effects.clone()));
    }
    match described.into_values().next() {
        Some((symbol, _)) => Err((symbol, "it has no entry".to_string())),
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
