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
//!
//! What the table says of classes is in `library_classes`.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use ken_kernel::{infer, whnf, Context, Decl, GlobalEnv, GlobalId, InductiveDecl, Term};

use super::library_classes::{
    library_classes, stated_instances, Contained, DeclaredClass, DeclaredInstance,
};
use super::library_modules::{LibraryTable, ModuleTable};
use super::library_types::reached_from_types;
use super::native_library::library_key;
use crate::checked_core::{canonical_symbol_bytes, CanonicalCursor, CanonicalSink, StableSymbol};
use crate::effects::{EffectRow, RowType};
use crate::omega_erasure::is_omega_classified;
use crate::saved_export::{is_of_prelude, is_own, DeclaredNames, SavedExportError};
use crate::ElabEnv;

/// The kinds of an entry in the declaration table.
const CLASS: &str = "class";
const EFFECTS: &str = "effects";
const INSTANCE: &str = "instance";
const LIBRARY: &str = "library";
const MODULE: &str = "module";
const REQUIRES: &str = "requires";

/// Labels in ascending order.
pub(super) type Labels = BTreeSet<String>;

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
    /// It is a class and no record.
    Class(DeclaredClass),
    Effects(DeclaredEffects),
    /// It is the instance of a class.
    Instance(DeclaredInstance),
    /// The `companion_hash` of a library with which this one was built. The entry is that
    /// of the library and not of a declaration.
    Library([u8; 32]),
    /// The path of the file module that declares it.
    Module(String),
    Requires(Premises),
}

/// The declaration table, by the octets of the symbols and then by the kinds.
pub(super) type DeclarationTable = Vec<(StableSymbol, DeclaredFact)>;

pub(super) fn labels(row: Option<&RowType>) -> Result<Labels, String> {
    let Some(row) = row else {
        return Ok(Labels::new());
    };
    if !row.row_vars().is_empty() {
        return Err("it has the effects of an argument".to_string());
    }
    Ok(row.concrete_effects().effects().cloned().collect())
}

pub(super) fn row(labels: &Labels) -> RowType {
    RowType::concrete(EffectRow::from_effects(labels.iter().cloned()))
}

pub(super) fn put_labels(out: &mut CanonicalSink, labels: &Labels) {
    out.seq_len(labels.len());
    labels.iter().for_each(|label| out.str(label));
}

pub(super) fn read_labels(cursor: &mut CanonicalCursor<'_>) -> Result<Labels, String> {
    let mut labels = Labels::new();
    for _ in 0..cursor.read_count()? {
        let label = cursor.read_str()?;
        if labels.last().is_some_and(|last| *last >= label) {
            return Err("the effects are not in ascending order".to_string());
        }
        labels.insert(label);
    }
    Ok(labels)
}

fn read_flag(cursor: &mut CanonicalCursor<'_>) -> Result<bool, String> {
    match cursor.read_u64()? {
        0 => Ok(false),
        1 => Ok(true),
        other => Err(format!("{other} is neither 0 nor 1")),
    }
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
        states_all("its body", reached, &self.own)
    }

    fn encode(&self) -> Vec<u8> {
        let mut out = CanonicalSink::new();
        put_labels(&mut out, &self.own);
        put_labels(&mut out, &self.carried);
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
        let effects = Self {
            own: read_labels(cursor)?,
            carried: read_labels(cursor)?,
            charged: if read_flag(cursor)? {
                let count = cursor.read_count()?;
                Some(
                    (0..count)
                        .map(|_| read_flag(cursor))
                        .collect::<Result<_, _>>()?,
                )
            } else {
                None
            },
        };
        nothing_left(cursor)?;
        Ok(effects)
    }
}

fn states_all(what: &str, reached: &Labels, stated: &Labels) -> Result<(), String> {
    match reached.difference(stated).next() {
        Some(effect) => Err(format!(
            "{what} reaches the effect {effect}, which its row does not state"
        )),
        None => Ok(()),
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
    /// The effects and the premises that the source of `id` states and its checked type
    /// does not say, in the order of the kinds.
    pub(super) fn of_source(env: &ElabEnv, id: GlobalId) -> Result<Vec<Self>, String> {
        let effects = DeclaredEffects::of(env, id).map(Self::Effects)?;
        let premises = Premises::of(env, id).map(Self::Requires);
        Ok([Some(effects), premises].into_iter().flatten().collect())
    }

    fn kind(&self) -> &'static str {
        match self {
            Self::Class(_) => CLASS,
            Self::Effects(_) => EFFECTS,
            Self::Instance(_) => INSTANCE,
            Self::Library(_) => LIBRARY,
            Self::Module(_) => MODULE,
            Self::Requires(_) => REQUIRES,
        }
    }

    fn content(&self) -> Vec<u8> {
        match self {
            Self::Class(class) => class.encode(),
            Self::Effects(effects) => effects.encode(),
            Self::Instance(instance) => instance.encode(),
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
            CLASS => {
                let cursor = &mut CanonicalCursor::new(content);
                let class = DeclaredClass::read(cursor)?;
                nothing_left(cursor)?;
                Ok(Self::Class(class))
            }
            EFFECTS => DeclaredEffects::read(content).map(Self::Effects),
            INSTANCE => {
                let cursor = &mut CanonicalCursor::new(content);
                let instance = DeclaredInstance::read(cursor)?;
                nothing_left(cursor)?;
                Ok(Self::Instance(instance))
            }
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
/// what is `described`, and `libraries` those with which it was built. `contained` is all
/// that its files hold of its own.
pub(super) fn library_declarations(
    env: &ElabEnv,
    names: &DeclaredNames,
    exports: &[GlobalId],
    described: &Described,
    contained: &Contained,
    modules: &ModuleTable,
    libraries: &LibraryTable,
) -> Result<DeclarationTable, Refused> {
    let mut table = library_classes(env, contained)?;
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
    checked_declarations(env, names, exports, described, contained, &table)?;
    Ok(table)
}

/// Step 4 of section 6: `table` states the effects of each declaration that it must
/// describe, and nothing of any other, and says no less than the checked declarations
/// show. The same for classes and instances, of which it can lack an entry unseen. The
/// effects and premises by identity: `check_modules` holds the modules, step 2 did the
/// libraries, and the rest is registered as it is.
pub(super) fn checked_declarations(
    env: &ElabEnv,
    names: &DeclaredNames,
    exports: &[GlobalId],
    described: &Described,
    contained: &Contained,
    table: &DeclarationTable,
) -> Result<Vec<(GlobalId, DeclaredFact)>, Refused> {
    let mut bodies = Bodies::new(env, names, stated_instances(contained, table));
    let mut with_effects = BTreeSet::new();
    let mut checked = Vec::with_capacity(table.len());
    for (symbol, fact) in table {
        let refused = |reason: String| (symbol.clone(), reason);
        let stated = || {
            let entry = described.get(&canonical_symbol_bytes(symbol));
            let id = entry.map(|(_, id)| *id);
            id.ok_or_else(|| refused("no export is it or has it in its type".to_string()))
        };
        let held = || {
            let id = contained.get(symbol).copied();
            id.ok_or_else(|| refused("no export of the library holds it".to_string()))
        };
        match fact {
            DeclaredFact::Class(class) => {
                class.info(env, held()?).map_err(refused)?;
            }
            DeclaredFact::Instance(instance) => {
                let id = held()?;
                instance.check(env, id).map_err(refused)?;
                for (field, row) in instance.rows.iter().enumerate() {
                    let what = format!("its field {}", field + 1);
                    states_all(&what, &bodies.reached_by_field(id, field), row).map_err(refused)?;
                }
            }
            DeclaredFact::Effects(effects) => {
                let id = stated()?;
                with_effects.insert(id);
                // The rows of an instance are those of its fields.
                let runs = exports.contains(&id) && !bodies.instances.contains(&id);
                let reached = runs.then(|| bodies.reached(id));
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

/// Whether `term` has the variable `index`.
pub(super) fn mentions(term: &Term, index: usize) -> bool {
    match term {
        Term::Var(var) => *var == index,
        Term::Pi(a, b) | Term::Lam(a, b) | Term::Sigma(a, b) => {
            mentions(a, index) || mentions(b, index + 1)
        }
        Term::Let { ty, val, body } => {
            mentions(ty, index) || mentions(val, index) || mentions(body, index + 1)
        }
        _ => term
            .children()
            .into_iter()
            .any(|term| mentions(term, index)),
    }
}

/// The parameters that a field or an index of a constructor names, and all indices. What
/// the source counts may be more.
fn charged_positions(family: &InductiveDecl) -> Vec<bool> {
    let count = family.params.len();
    let parameter = |place: usize| {
        let index = count - 1 - place;
        family.constructors.iter().any(|constructor| {
            let fields = &constructor.args;
            let mut under = fields.iter().enumerate();
            under.any(|(before, field)| mentions(field, index + before))
                || constructor
                    .target_indices
                    .iter()
                    .any(|target| mentions(target, index + fields.len()))
        })
    };
    let indices = std::iter::repeat_n(true, family.indices.len());
    (0..count).map(parameter).chain(indices).collect()
}

/// What of the prelude's effects the checked bodies reach.
///
/// An instance is a pair of its fields, and a function that is given one can run any of
/// them. A body that has an instance performs what the fields do that somebody reads. So
/// a field counts if a body reads it from that very instance, or if the instance is
/// passed on and somewhere on the way something is read that can be this field.
struct Bodies<'a> {
    env: &'a ElabEnv,
    names: &'a DeclaredNames,
    instances: BTreeSet<GlobalId>,
    met: HashMap<Part, Uses>,
}

/// Something that a walk goes through at once.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Part {
    /// The body of a declaration that is no instance.
    Whole(GlobalId),
    /// The field of an instance with this number, from 0.
    Field(GlobalId, usize),
}

/// What a term has of effects, declarations and pairs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Uses {
    effects: Labels,
    parts: BTreeSet<Part>,
    /// The instances that are passed on, each without so many of its first fields.
    passed: BTreeSet<(GlobalId, usize)>,
    /// What is read of a value that is not known to be an instance.
    reads: BTreeSet<Read>,
    /// Whether a pair that is not known to be an instance is passed on without its first
    /// field. The places of what is read of it then mean others.
    has_rest: bool,
}

/// The place, from 0, that is read of a chain of pairs. An instance can stand behind other
/// values in that chain, and its fields then have later places.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Read {
    place: usize,
    /// The length of the chain, if its type says that it ends as a record does. Values of
    /// one type have one length, so this says where in it an instance stands.
    length: Option<usize>,
}

impl Read {
    /// Whether this can read, of an instance with `left` fields left, the one that has
    /// `before` of these before it.
    fn can_be(self, left: usize, before: usize) -> bool {
        match self.length {
            Some(length) => {
                let in_front = length.checked_sub(left);
                in_front.is_some_and(|in_front| self.place == in_front + before)
            }
            None => before <= self.place,
        }
    }
}

impl Uses {
    fn add(&mut self, other: &Self) {
        self.effects.extend(other.effects.iter().cloned());
        self.parts.extend(&other.parts);
        self.passed.extend(&other.passed);
        self.reads.extend(&other.reads);
        self.has_rest |= other.has_rest;
    }

    /// The fields of the passed instances that count. `fields` is how many each has.
    fn fields_of_passed(&self, fields: impl Fn(GlobalId) -> usize) -> Vec<Part> {
        let passed = self.passed.iter().flat_map(|(id, from)| {
            let count = fields(*id);
            let counts = move |field: &usize| {
                let mut reads = self.reads.iter();
                self.has_rest || reads.any(|read| read.can_be(count - from, field - from))
            };
            (*from..count)
                .filter(counts)
                .map(|field| Part::Field(*id, field))
        });
        passed.collect()
    }

    /// What `term` computes. A type in it is not run.
    fn of(&mut self, term: &Term, here: &mut Here<'_>) {
        match term {
            Term::Const { id, .. } if here.instances.contains(id) => {
                self.passed.insert((*id, 0));
            }
            Term::Const { id, .. } => {
                self.parts.insert(Part::Whole(*id));
            }
            Term::Proj1(_) | Term::Proj2(_) => self.of_projections(term, here),
            Term::Var(_)
            | Term::Type(_)
            | Term::Omega(_)
            | Term::IntLit(_)
            | Term::Pi(_, _)
            | Term::Sigma(_, _)
            | Term::Eq(_, _, _)
            | Term::Refl(_)
            | Term::Quot(_, _, _)
            | Term::QuotClass(_)
            | Term::IndFormer { .. }
            | Term::Constructor { .. } => {}
            Term::Lam(domain, body) => here.under(domain, None, |here| self.of(body, here)),
            Term::Let { ty, val, body } => {
                self.of(val, here);
                here.under(ty, Some(val), |here| self.of(body, here));
            }
            Term::Trunc(value)
            | Term::TruncProj(value)
            | Term::Ascript(value, _)
            | Term::Cast(_, _, _, value)
            | Term::Absurd(_, value) => self.of(value, here),
            Term::Pair(one, other)
            | Term::App(one, other)
            | Term::J(_, one, other)
            | Term::QuotElim {
                method: one,
                scrut: other,
                ..
            } => {
                self.of(one, here);
                self.of(other, here);
            }
            Term::Elim { methods, scrut, .. } => {
                methods.iter().for_each(|method| self.of(method, here));
                self.of(scrut, here);
            }
        }
    }

    /// A longest chain of projections: the field with a number, or what is left after so
    /// many fields.
    fn of_projections(&mut self, chain: &Term, here: &mut Here<'_>) {
        let (is_field, mut root) = match chain {
            Term::Proj1(pair) => (true, &**pair),
            other => (false, other),
        };
        let mut place = 0;
        // An ascription changes no value, so it does not end the chain.
        while let Term::Proj2(pair) = without_ascriptions(root) {
            (root, place) = (pair, place + 1);
        }
        let mut head = root;
        loop {
            head = match head {
                Term::Ascript(term, _) => term,
                Term::App(callee, argument) => {
                    self.of(argument, here);
                    callee
                }
                _ => break,
            };
        }
        match head {
            Term::Const { id, .. } if here.instances.contains(id) => {
                if is_field {
                    self.parts.insert(Part::Field(*id, place));
                } else {
                    self.passed.insert((*id, place));
                }
            }
            head => {
                if is_field {
                    let length = here.length_of(root).filter(|length| *length > place);
                    self.reads.insert(Read { place, length });
                } else {
                    self.has_rest = true;
                }
                self.of(head, here);
            }
        }
    }
}

fn without_ascriptions(mut term: &Term) -> &Term {
    while let Term::Ascript(inner, _) = term {
        term = inner;
    }
    term
}

/// Where the walk through a body stands.
struct Here<'a> {
    env: &'a GlobalEnv,
    /// The prelude's `RecordNil`. The type of every class and every record ends in it.
    end: GlobalId,
    instances: &'a BTreeSet<GlobalId>,
    context: Context,
}

impl Here<'_> {
    /// Goes on under a binder. Without an instance nobody asks for a type.
    fn under(&mut self, ty: &Term, value: Option<&Term>, go_on: impl FnOnce(&mut Self)) {
        let has_types = !self.instances.is_empty();
        if has_types {
            let defined = value.is_some_and(|value| {
                let defined = self.context.define(self.env, ty.clone(), value.clone());
                defined.is_ok()
            });
            // Without its value the variable is only less known.
            if !defined {
                self.context.push(ty.clone());
            }
        }
        go_on(self);
        if has_types {
            self.context.pop();
        }
    }

    /// How many parts the type of `value` has before the end of a record, if it has that end.
    fn length_of(&mut self, value: &Term) -> Option<usize> {
        if self.instances.is_empty() {
            return None;
        }
        let mut ty = infer(self.env, &self.context, value).ok()?;
        let mut length = 0;
        let ends = loop {
            match whnf(self.env, &self.context, &ty) {
                Term::Sigma(part, rest) => {
                    self.context.push(*part);
                    (ty, length) = (*rest, length + 1);
                }
                Term::Const { id, .. } => break id == self.end,
                _ => break false,
            }
        };
        for _ in 0..length {
            self.context.pop();
        }
        ends.then_some(length)
    }
}

/// The fields of an instance's body, `λ a. … (f, (g, … end))`, where `end` is that of every
/// record. None for another body, of which it is not known what a field is.
fn instance_fields(mut body: &Term, end: GlobalId) -> Option<Vec<&Term>> {
    while let Term::Lam(_, inner) = body {
        body = inner;
    }
    let mut fields = Vec::new();
    while let Term::Pair(field, rest) = body {
        fields.push(&**field);
        body = rest;
    }
    matches!(body, Term::Const { id, .. } if *id == end).then_some(fields)
}

impl<'a> Bodies<'a> {
    fn new(env: &'a ElabEnv, names: &'a DeclaredNames, instances: BTreeSet<GlobalId>) -> Self {
        // Another body counts as a whole.
        let end = env.class_env.record_nil_val_id;
        let is_chain = |id: &GlobalId| match env.env.lookup(*id) {
            Some(Decl::Transparent { ty, body, .. }) => {
                instance_fields(body, end).is_some() || is_proof(env, ty)
            }
            _ => false,
        };
        Self {
            env,
            names,
            instances: instances.into_iter().filter(is_chain).collect(),
            met: HashMap::new(),
        }
    }

    /// Every effect of a prelude's declaration that `export` leads to. An operation that
    /// a body builds itself has none in the source either (36 section 2.5).
    fn reached(&mut self, export: GlobalId) -> Labels {
        self.reached_from(Part::Whole(export))
    }

    fn reached_by_field(&mut self, instance: GlobalId, field: usize) -> Labels {
        self.reached_from(match self.instances.contains(&instance) {
            true => Part::Field(instance, field),
            false => Part::Whole(instance),
        })
    }

    fn reached_from(&mut self, start: Part) -> Labels {
        let env = self.env;
        let end = env.class_env.record_nil_val_id;
        let count = |id| match env.env.lookup(id) {
            Some(Decl::Transparent { body, .. }) => {
                instance_fields(body, end).map_or(0, |fields| fields.len())
            }
            _ => 0,
        };
        let mut all = Uses::default();
        let mut seen = BTreeSet::from([start]);
        let mut open = vec![start];
        while !open.is_empty() {
            while let Some(part) = open.pop() {
                let uses = self.uses(part);
                all.add(uses);
                open.extend(uses.parts.iter().copied().filter(|part| seen.insert(*part)));
            }
            let passed = all.fields_of_passed(count).into_iter();
            open.extend(passed.filter(|part| seen.insert(*part)));
        }
        all.effects
    }

    fn uses(&mut self, part: Part) -> &Uses {
        let (env, names, instances) = (self.env, self.names, &self.instances);
        self.met
            .entry(part)
            .or_insert_with(|| uses_of(env, names, instances, part))
    }
}

fn is_proof(env: &ElabEnv, ty: &Term) -> bool {
    is_omega_classified(&env.env, &Context::new(), ty).unwrap_or(false)
}

/// The effects of a declaration of the prelude if it has any, or what the body has. A
/// proof is never run.
fn uses_of(
    env: &ElabEnv,
    names: &DeclaredNames,
    instances: &BTreeSet<GlobalId>,
    part: Part,
) -> Uses {
    let (Part::Whole(id) | Part::Field(id, _)) = part;
    let mut uses = Uses::default();
    if names.symbol(id).is_ok_and(is_of_prelude) {
        let row = env.effect_rows_by_id.get(&id);
        let row = row.map(RowType::concrete_effects);
        uses.effects = row.iter().flat_map(|row| row.effects().cloned()).collect();
        if !uses.effects.is_empty() {
            return uses;
        }
    }
    if let Some(Decl::Transparent { ty, body, .. }) = env.env.lookup(id) {
        if !is_proof(env, ty) {
            let mut here = Here {
                env: &env.env,
                end: env.class_env.record_nil_id,
                instances,
                context: Context::new(),
            };
            match part {
                Part::Whole(_) => uses.of(body, &mut here),
                Part::Field(_, field) => {
                    let fields = instance_fields(body, env.class_env.record_nil_val_id);
                    if let Some(field) = fields.and_then(|fields| fields.get(field).copied()) {
                        // The premises of an instance stand around its fields.
                        let mut under = body;
                        while let Term::Lam(domain, inner) = under {
                            here.context.push((**domain).clone());
                            under = inner;
                        }
                        uses.of(field, &mut here);
                    }
                }
            }
        }
    }
    uses
}

#[cfg(test)]
mod tests;
