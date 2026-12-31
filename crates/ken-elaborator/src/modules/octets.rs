//! How a saved module is written as octets.
//!
//! Only the executable that wrote a file reads it, so the form has no version
//! and no names in it: a type is its fields in order, a variant is one octet, a
//! number is written in groups of seven bits. The macros name every field and
//! every variant, so an addition to a saved type does not compile until it is
//! listed here.

use std::collections::{HashMap, HashSet};
use std::hash::Hash;

use ken_kernel::{CtorSpec, GlobalId, InductiveSpec, Level, LevelVar, Term};
use num_bigint::BigInt;

use crate::ast::{DefKeyword, EffectRowSyntax, Fixity, FixityAssoc};
use crate::classes::{
    FieldRelease, InstanceConstraintInfo, InstanceHeadKey, InstanceInfo, InstanceResolution,
};
use crate::effects::{EffectRow, RowType, RowVar};
use crate::elab::{ElabResult, Obligation, ObligationKind};
use crate::error::Span;
use crate::foreign::{FfiRuntimeCheck, ForeignBinding};
use crate::resolve::{RExpr, RType};
use crate::temporal::{Pred, Temporal, TemporalObligation, Var};
use crate::{NfcString, NumericLitVal};

/// Whose declaration a number is. A file never holds a number itself, except
/// one of the prelude, which every run gives the same numbers.
#[derive(Clone, Debug)]
pub(super) struct Numbers {
    /// The first number after the prelude.
    pub(super) prelude: u32,
    /// The first number of the module and the first one after it. A reader takes
    /// the end from the file.
    pub(super) own: (u32, u32),
    /// The same for each module that this one imports, directly or not, in the
    /// order of their paths.
    pub(super) imports: Vec<(u32, u32)>,
}

pub(super) struct Out<'n> {
    octets: Vec<u8>,
    numbers: &'n Numbers,
    depth: usize,
    refused: Option<String>,
}

impl<'n> Out<'n> {
    pub(super) fn new(numbers: &'n Numbers) -> Self {
        Self {
            octets: Vec::new(),
            numbers,
            depth: 0,
            refused: None,
        }
    }

    pub(super) fn finish(self) -> Result<Vec<u8>, String> {
        match self.refused {
            None => Ok(self.octets),
            Some(reason) => Err(reason),
        }
    }

    /// This value cannot be saved. The first reason is kept.
    fn refuse(&mut self, reason: impl FnOnce() -> String) {
        if self.refused.is_none() {
            self.refused = Some(reason());
        }
    }

    pub(super) fn octet(&mut self, octet: u8) {
        self.octets.push(octet);
    }

    fn number(&mut self, mut value: u64) {
        while value >= 0x80 {
            self.octets.push(value as u8 | 0x80);
            value >>= 7;
        }
        self.octets.push(value as u8);
    }

    pub(super) fn nested(&mut self, write: impl FnOnce(&mut Self)) {
        self.depth += 1;
        if self.depth > crate::saved_export::MAX_SAVED_DEPTH {
            self.refuse(|| "a term is nested too deeply".into());
        } else {
            write(self);
        }
        self.depth -= 1;
    }
}

pub(super) struct In<'a> {
    octets: &'a [u8],
    numbers: &'a Numbers,
    depth: usize,
    /// The declaration numbers that were read, until someone takes them.
    pub(super) read: Vec<GlobalId>,
}

type Read<T> = Result<T, String>;

impl<'a> In<'a> {
    pub(super) fn new(octets: &'a [u8], numbers: &'a Numbers) -> Self {
        Self {
            octets,
            numbers,
            depth: 0,
            read: Vec::new(),
        }
    }

    pub(super) fn end(&self) -> Read<()> {
        match self.octets.len() {
            0 => Ok(()),
            left => Err(format!("{left} octets are left over")),
        }
    }

    pub(super) fn octet(&mut self) -> Read<u8> {
        let (first, rest) = self.octets.split_first().ok_or("the file ends early")?;
        self.octets = rest;
        Ok(*first)
    }

    fn number(&mut self) -> Read<u64> {
        let mut value = 0;
        for shift in (0..64).step_by(7) {
            let octet = self.octet()?;
            value |= u64::from(octet & 0x7f) << shift;
            if octet < 0x80 {
                return Ok(value);
            }
        }
        Err("a number is too long".into())
    }

    fn take(&mut self, len: usize) -> Read<&'a [u8]> {
        if len > self.octets.len() {
            return Err("the file ends early".into());
        }
        let (taken, rest) = self.octets.split_at(len);
        self.octets = rest;
        Ok(taken)
    }

    /// The length of a list. Every entry takes at least one octet.
    pub(super) fn count(&mut self) -> Read<usize> {
        let count = usize::get(self)?;
        if count > self.octets.len() {
            return Err("a list is longer than the file".into());
        }
        Ok(count)
    }

    pub(super) fn nested<T>(&mut self, read: impl FnOnce(&mut Self) -> Read<T>) -> Read<T> {
        self.depth += 1;
        if self.depth > crate::saved_export::MAX_SAVED_DEPTH {
            return Err("a term is nested too deeply".into());
        }
        let read = read(self);
        self.depth -= 1;
        read
    }
}

pub(super) trait Octets: Sized {
    fn put(&self, out: &mut Out<'_>);
    fn get(from: &mut In<'_>) -> Read<Self>;
}

impl Octets for GlobalId {
    fn put(&self, out: &mut Out<'_>) {
        let Numbers {
            prelude,
            own,
            imports,
        } = out.numbers;
        let within = |(first, end): &(u32, u32)| (*first..*end).contains(&self.0);
        if self.0 < *prelude {
            out.number(u64::from(self.0) << 2);
        } else if within(own) {
            out.number(u64::from(self.0 - own.0) << 2 | 1);
        } else if let Some(index) = imports.iter().position(within) {
            let offset = self.0 - imports[index].0;
            out.number(u64::from(offset) << 2 | 2);
            out.number(index as u64);
        } else {
            out.refuse(|| format!("{self:?} belongs to no imported module"));
        }
    }

    fn get(from: &mut In<'_>) -> Read<Self> {
        let value = from.number()?;
        let offset = u32::try_from(value >> 2).map_err(|_| "a declaration number is too large")?;
        let (first, end) = match value & 3 {
            0 => (0, from.numbers.prelude),
            1 => from.numbers.own,
            2 => {
                let index = from.number()? as usize;
                *from
                    .numbers
                    .imports
                    .get(index)
                    .ok_or("a module is not imported")?
            }
            _ => return Err("an unknown kind of declaration number".into()),
        };
        match first.checked_add(offset) {
            Some(id) if id < end => {
                from.read.push(GlobalId(id));
                Ok(GlobalId(id))
            }
            _ => Err("a declaration number is outside its module".into()),
        }
    }
}

macro_rules! numbers {
    ($($t:ty),*) => {$(
        impl Octets for $t {
            fn put(&self, out: &mut Out<'_>) {
                out.number(*self as u64);
            }
            fn get(from: &mut In<'_>) -> Read<Self> {
                from.number()?.try_into().map_err(|_| "a number is too large".into())
            }
        }
    )*};
}
numbers!(u8, u32, usize);

impl Octets for bool {
    fn put(&self, out: &mut Out<'_>) {
        out.octets.push(u8::from(*self));
    }
    fn get(from: &mut In<'_>) -> Read<Self> {
        match from.octet()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err("neither true nor false".into()),
        }
    }
}

/// Raw octets, which a `Vec<u8>` would write as numbers.
struct Blob<'a>(&'a [u8]);

impl Blob<'_> {
    fn put(&self, out: &mut Out<'_>) {
        self.0.len().put(out);
        out.octets.extend_from_slice(self.0);
    }
}

fn blob<'a>(from: &mut In<'a>) -> Read<&'a [u8]> {
    let len = usize::get(from)?;
    from.take(len)
}

impl Octets for String {
    fn put(&self, out: &mut Out<'_>) {
        Blob(self.as_bytes()).put(out);
    }
    fn get(from: &mut In<'_>) -> Read<Self> {
        let text = std::str::from_utf8(blob(from)?).map_err(|_| "a text is not UTF-8")?;
        Ok(text.into())
    }
}

impl Octets for BigInt {
    fn put(&self, out: &mut Out<'_>) {
        Blob(&self.to_signed_bytes_be()).put(out);
    }
    fn get(from: &mut In<'_>) -> Read<Self> {
        blob(from).map(BigInt::from_signed_bytes_be)
    }
}

impl<T: Octets> Octets for Box<T> {
    fn put(&self, out: &mut Out<'_>) {
        (**self).put(out);
    }
    fn get(from: &mut In<'_>) -> Read<Self> {
        T::get(from).map(Box::new)
    }
}

impl<T: Octets> Octets for Option<T> {
    fn put(&self, out: &mut Out<'_>) {
        self.is_some().put(out);
        if let Some(value) = self {
            value.put(out);
        }
    }
    fn get(from: &mut In<'_>) -> Read<Self> {
        bool::get(from)?.then(|| T::get(from)).transpose()
    }
}

impl<T: Octets> Octets for Vec<T> {
    fn put(&self, out: &mut Out<'_>) {
        self.len().put(out);
        self.iter().for_each(|value| value.put(out));
    }
    fn get(from: &mut In<'_>) -> Read<Self> {
        let count = from.count()?;
        (0..count).map(|_| T::get(from)).collect()
    }
}

impl<A: Octets, B: Octets> Octets for (A, B) {
    fn put(&self, out: &mut Out<'_>) {
        self.0.put(out);
        self.1.put(out);
    }
    fn get(from: &mut In<'_>) -> Read<Self> {
        Ok((A::get(from)?, B::get(from)?))
    }
}

/// A table has no order of its own, so its entries go in the order of their
/// octets. Otherwise two runs would write different files.
fn put_sorted<'t, K: Octets + 't, V: Octets + 't>(
    entries: impl Iterator<Item = (&'t K, &'t V)>,
    out: &mut Out<'_>,
) {
    let mut written = Vec::new();
    for (key, value) in entries {
        let mut entry = Out::new(out.numbers);
        key.put(&mut entry);
        value.put(&mut entry);
        match entry.finish() {
            Ok(octets) => written.push(octets),
            Err(reason) => out.refuse(|| reason),
        }
    }
    written.sort_unstable();
    written.len().put(out);
    written
        .iter()
        .for_each(|entry| out.octets.extend_from_slice(entry));
}

impl<K: Octets + Eq + Hash, V: Octets> Octets for HashMap<K, V> {
    fn put(&self, out: &mut Out<'_>) {
        put_sorted(self.iter(), out);
    }
    fn get(from: &mut In<'_>) -> Read<Self> {
        Ok(Vec::<(K, V)>::get(from)?.into_iter().collect())
    }
}

impl Octets for () {
    fn put(&self, _: &mut Out<'_>) {}
    fn get(_: &mut In<'_>) -> Read<Self> {
        Ok(())
    }
}

impl<K: Octets + Eq + Hash> Octets for HashSet<K> {
    fn put(&self, out: &mut Out<'_>) {
        put_sorted(self.iter().map(|key| (key, &())), out);
    }
    fn get(from: &mut In<'_>) -> Read<Self> {
        Ok(Vec::<K>::get(from)?.into_iter().collect())
    }
}

/// `octets_struct!(Type { field, … })`: the fields, in this order.
macro_rules! octets_struct {
    ($t:ty { $($field:ident),* $(,)? }) => {
        impl $crate::modules::octets::Octets for $t {
            fn put(&self, out: &mut $crate::modules::octets::Out<'_>) {
                let Self { $($field),* } = self;
                $($crate::modules::octets::Octets::put($field, out);)*
            }
            fn get(from: &mut $crate::modules::octets::In<'_>) -> Result<Self, String> {
                $(let $field = $crate::modules::octets::Octets::get(from)?;)*
                Ok(Self { $($field),* })
            }
        }
    };
}
pub(super) use octets_struct;

/// `octets_enum!(Type { 0 Unit, 1 Tuple(a, b), 2 Struct { c } })`: the octet of
/// the variant, then its fields.
macro_rules! octets_enum {
    ($t:ty { $($tag:literal $variant:ident
        $(($($item:ident),*))? $({ $($field:ident),* })?),* $(,)? }) => {
        impl $crate::modules::octets::Octets for $t {
            fn put(&self, out: &mut $crate::modules::octets::Out<'_>) {
                out.nested(|out| match self {$(
                    Self::$variant $(($($item),*))? $({ $($field),* })? => {
                        out.octet($tag);
                        $($($crate::modules::octets::Octets::put($item, out);)*)?
                        $($($crate::modules::octets::Octets::put($field, out);)*)?
                    }
                )*});
            }
            fn get(from: &mut $crate::modules::octets::In<'_>) -> Result<Self, String> {
                from.nested(|from| match from.octet()? {
                    $($tag => {
                        $($(let $item = $crate::modules::octets::Octets::get(from)?;)*)?
                        $($(let $field = $crate::modules::octets::Octets::get(from)?;)*)?
                        Ok(Self::$variant $(($($item),*))? $({ $($field),* })?)
                    })*
                    tag => Err(format!("unknown variant {tag} of {}", stringify!($t))),
                })
            }
        }
    };
}
pub(super) use octets_enum;

impl Octets for LevelVar {
    fn put(&self, out: &mut Out<'_>) {
        self.0.put(out);
    }
    fn get(from: &mut In<'_>) -> Read<Self> {
        u32::get(from).map(LevelVar)
    }
}

octets_enum!(Level { 0 Zero, 1 Suc(a), 2 Max(a, b), 3 Var(a) });

octets_enum!(Term {
    0 Type(a),
    1 Omega(a),
    2 Var(a),
    3 Const { id, level_args },
    4 IntLit(a),
    5 IndFormer { id, level_args },
    6 Constructor { id, level_args },
    7 Elim { fam, level_args, params, motive, methods, indices, scrut },
    8 Pi(a, b),
    9 Lam(a, b),
    10 App(a, b),
    11 Sigma(a, b),
    12 Pair(a, b),
    13 Proj1(a),
    14 Proj2(a),
    15 Let { ty, val, body },
    16 Ascript(a, b),
    17 Eq(a, b, c),
    18 Refl(a),
    19 Cast(a, b, c, d),
    20 J(a, b, c),
    21 Quot(a, b, c),
    22 QuotClass(a),
    23 QuotElim { motive, method, respect, scrut },
    24 Trunc(a),
    25 TruncProj(a),
    26 Absurd(a, b),
});

octets_struct!(CtorSpec {
    args,
    target_indices
});
octets_struct!(InductiveSpec {
    level_params,
    params,
    indices,
    level,
    constructors
});

octets_struct!(Span { start, end });
octets_enum!(DefKeyword { 0 Const, 1 Fn, 2 Proc });
octets_enum!(FixityAssoc { 0 Left, 1 Right, 2 NonAssociative });
octets_struct!(Fixity {
    associativity,
    precedence
});
octets_struct!(EffectRowSyntax { heads, tail, span });

impl Octets for EffectRow {
    fn put(&self, out: &mut Out<'_>) {
        self.effects().cloned().collect::<Vec<_>>().put(out);
    }
    fn get(from: &mut In<'_>) -> Read<Self> {
        Vec::get(from).map(EffectRow::from_effects)
    }
}

impl Octets for RowVar {
    fn put(&self, out: &mut Out<'_>) {
        self.0.put(out);
    }
    fn get(from: &mut In<'_>) -> Read<Self> {
        u32::get(from).map(RowVar)
    }
}

octets_enum!(RowType { 0 Concrete(a), 1 Var(a), 2 Join(a, b) });

octets_enum!(RType {
    0 RPi(a, b, c, d),
    1 RSigma(a, b, c, d),
    2 RArr(a, b, c),
    3 REffectArr(a, b, c, d),
    4 RUniv(a, b),
    5 RCon(a, b),
    6 RCheckedGlobal { name, id, span },
    7 RVarTy(a, b, c),
    8 RPatternAliasTy(a, b, c),
    9 RRefine(a, b, c, d),
    10 RApp(a, b, c),
    11 RTrunc(a, b),
    12 RProj(a, b, c),
});

/// Only the head of an instance can lead here, and only one that is refined by
/// a predicate or projects a field. A module with one is checked from source.
impl Octets for RExpr {
    fn put(&self, out: &mut Out<'_>) {
        out.refuse(|| "the head of an instance holds an expression".into());
    }
    fn get(_: &mut In<'_>) -> Read<Self> {
        Err("an expression has no saved form".into())
    }
}

octets_enum!(FieldRelease { 0 Row(a), 1 OwnLabel });
octets_enum!(InstanceHeadKey { 0 Global(a), 1 Parameter(a), 2 Structural(a) });
octets_struct!(InstanceConstraintInfo {
    class_name,
    class_id,
    head_type,
    core_type,
    head_core
});
octets_struct!(InstanceInfo {
    instance_id,
    class_name,
    class_id,
    field_effect_rows,
    module_id,
    head_param_count,
    head_type,
    constraints,
    defining_package,
    declaration_span,
});
octets_struct!(InstanceResolution {
    instance_id,
    class_name,
    head_type,
    defining_package,
    after_own_instance,
});

impl Octets for NumericLitVal {
    fn put(&self, out: &mut Out<'_>) {
        match self {
            Self::Int(value) => {
                out.octets.push(0);
                value.put(out);
            }
            Self::Float(value) => {
                out.octets.push(1);
                out.octets.extend(value.to_bits().to_be_bytes());
            }
            Self::Float32(value) => {
                out.octets.push(2);
                out.octets.extend(value.to_bits().to_be_bytes());
            }
            Self::Decimal { coeff, exp } => {
                out.octets.push(3);
                coeff.put(out);
                out.octets.extend(exp.to_be_bytes());
            }
            Self::Str(text) => {
                out.octets.push(4);
                Blob(text.as_str().as_bytes()).put(out);
            }
            Self::Bytes(octets) => {
                out.octets.push(5);
                Blob(octets).put(out);
            }
        }
    }

    fn get(from: &mut In<'_>) -> Read<Self> {
        fn fixed<const N: usize>(from: &mut In<'_>) -> Read<[u8; N]> {
            let octets = from.take(N)?;
            octets
                .try_into()
                .map_err(|_| "the file ends early".to_string())
        }
        Ok(match from.octet()? {
            0 => Self::Int(BigInt::get(from)?),
            1 => Self::Float(f64::from_bits(u64::from_be_bytes(fixed(from)?))),
            2 => Self::Float32(f32::from_bits(u32::from_be_bytes(fixed(from)?))),
            3 => Self::Decimal {
                coeff: BigInt::get(from)?,
                exp: i32::from_be_bytes(fixed(from)?),
            },
            4 => Self::Str(NfcString::new(String::get(from)?)),
            5 => Self::Bytes(blob(from)?.to_vec()),
            tag => return Err(format!("unknown kind {tag} of a literal")),
        })
    }
}

octets_enum!(ObligationKind {
    0 Ensures,
    1 Prove,
    2 LawField(a),
    3 PartialPrim,
    4 Requires,
    5 RefinementIntroduction,
    6 FfiRuntimeCheck,
});
octets_struct!(Obligation {
    id,
    hole_id,
    goal_closed,
    span,
    kind
});

impl Octets for Var {
    fn put(&self, out: &mut Out<'_>) {
        self.0.put(out);
    }
    fn get(from: &mut In<'_>) -> Read<Self> {
        String::get(from).map(Var)
    }
}

octets_enum!(Pred { 0 Top, 1 Event(a) });
octets_enum!(Temporal {
    0 Atom(a),
    1 Not(a),
    2 And(a, b),
    3 Or(a, b),
    4 Next(a),
    5 Until(a, b),
    6 Mu { var, body },
    7 Nu { var, body },
    8 Var(a),
});
octets_struct!(TemporalObligation {
    id,
    formula,
    source
});

impl Octets for FfiRuntimeCheck {
    fn put(&self, out: &mut Out<'_>) {
        let Self {
            hole_id,
            clause_kind,
            clause_str,
        } = self;
        if *clause_kind != "ensures" {
            out.refuse(|| format!("a runtime check of the kind {clause_kind}"));
        }
        hole_id.put(out);
        clause_str.put(out);
    }
    fn get(from: &mut In<'_>) -> Read<Self> {
        Ok(Self {
            hole_id: Octets::get(from)?,
            clause_kind: "ensures",
            clause_str: Octets::get(from)?,
        })
    }
}

/// The marshalling signature spells declaration numbers. It is not written: the
/// loader computes it again from the declared type.
impl Octets for ForeignBinding {
    fn put(&self, out: &mut Out<'_>) {
        let Self {
            postulate_id,
            symbol,
            library,
            is_pure,
            effect_row,
            marshal_sig: _,
            runtime_checks,
        } = self;
        postulate_id.put(out);
        symbol.put(out);
        library.put(out);
        is_pure.put(out);
        effect_row.put(out);
        runtime_checks.put(out);
    }
    fn get(from: &mut In<'_>) -> Read<Self> {
        Ok(Self {
            postulate_id: Octets::get(from)?,
            symbol: Octets::get(from)?,
            library: Octets::get(from)?,
            is_pure: Octets::get(from)?,
            effect_row: Octets::get(from)?,
            marshal_sig: None,
            runtime_checks: Octets::get(from)?,
        })
    }
}

octets_struct!(ElabResult {
    name,
    def_id,
    auxiliary_ids,
    postulate_ids,
    obligations,
    foreign_binding,
    temporal_obligations,
    effect_row_type,
});
