//! Numeric tower registration and obligation infrastructure (`35 §2`, `35 §3`).
//!
//! Registers all numeric types and ops in the kernel global env, emits
//! no-overflow obligations for fixed-width arithmetic, and provides the
//! type-directed dispatch table used by the elaborator.
//!
//! Types: `Int` (arbitrary-precision), `Int8`…`Int64`, `UInt8`…`UInt64`, the
//! nominal ABI scalars `USize`/`ISize`/`CInt`, `Float`, `Float32`, `Bool`.
//! All are primitive opaque types (`PrimReduction::OpaqueType`).
//!
//! `Decimal`/`Char` are **derived** (`18a §5.6`/`§5.9`, Phase-2 tranche #2
//! DEMOTE) — registered by `crate::decimal_char::register_decimal_char`
//! after this module, reusing `Prod`/`Int` rather than a primitive type.
//! `NumericEnv::decimal_id`/`char_id` are filled in by the caller once that
//! registration runs (see `lib.rs`).
//!
//! Ops: registered as `PrimReduction::Op { symbol }` with matching entries
//! in `ken-interp`'s `prim_reduce`. The symbol names are the stable interface.

use std::collections::{HashMap, HashSet};

use ken_kernel::{
    declare_deceq_certificate, declare_def, declare_postulate, declare_primitive, GlobalEnv,
    GlobalId, Level, Term,
};
use ken_kernel::env::PrimReduction;
use num_bigint::BigInt;

use crate::error::ElabError;
use crate::strings::NfcString;

// ── numeric literal value (for side-table; independent of ken-interp) ─────────

/// The concrete value of a numeric literal (`35 §4.1`).
///
/// Stored in `ElabEnv.num_values` keyed by the opaque-postulate `GlobalId`
/// that represents the literal in the kernel. Tests convert to `EvalVal`
/// via the bridge in `ken-interp/tests/`.
#[derive(Clone, Debug)]
pub enum NumericLitVal {
    Int(BigInt),
    Float(f64),
    Float32(f32),
    Decimal { coeff: BigInt, exp: i32 },
    /// NFC-normalized UTF-8 string literal (`37 §2.1`, VAL1-surface).
    Str(NfcString),
    /// Byte-string literal (`31 §3`, LANG-SURFACE-LITERAL-ESCAPES). `Char`
    /// literals do NOT get their own variant here -- `Char` is `{c : Int |
    /// isScalar c}` (`decimal_char.rs`), so a Char literal's value is its
    /// codepoint stored as an ordinary `Int`, reusing every existing
    /// Int-consuming bridge unchanged.
    Bytes(Vec<u8>),
}

// ── dispatch entries ────────────────────────────────────────────────────────

/// Dispatch record for a type-directed `+` / `*` operation.
#[derive(Clone, Debug)]
pub struct AddEntry {
    /// GlobalId of the obligation-generating (bare `+`) op.
    pub op_id: GlobalId,
    /// GlobalId of the explicit wrapping op (`+%`); `None` for total ops.
    pub wrapping_id: Option<GlobalId>,
    /// GlobalId of the no-overflow proposition; `None` for total ops.
    pub no_ovf_id: Option<GlobalId>,
    /// GlobalId of the result type.
    pub result_id: GlobalId,
}

/// Dispatch record for a type-directed `==` operation.
#[derive(Clone, Debug)]
pub struct EqEntry {
    /// GlobalId of the equality op.
    pub op_id: GlobalId,
}

/// Dispatch record for a type-directed `-` / `*` operation (VAL2 #11) — a
/// total op, no overflow obligation (for `Int`, `Float`, and the derived
/// `Decimal`; fixed-width `-`/`*` obligation-generation is out of scope here).
#[derive(Clone, Debug)]
pub struct BinOpEntry {
    /// GlobalId of the op.
    pub op_id: GlobalId,
    /// GlobalId of the result type.
    pub result_id: GlobalId,
}

/// Int-only dispatch for the two partial division operations.
#[derive(Clone, Debug)]
pub struct DivEntry {
    pub div_id: GlobalId,
    pub mod_id: GlobalId,
    pub result_id: GlobalId,
    /// Transparent `NonZeroDivisor : Int → Ω₀`, not a trusted postulate.
    pub nonzero_id: GlobalId,
}

// ── NumericEnv ─────────────────────────────────────────────────────────────

/// All GlobalIds and dispatch tables for the numeric tower (`35 §2`).
pub struct NumericEnv {
    // --- type ids (for infer/check dispatch) ---
    pub int_id:     GlobalId,
    pub int8_id:    GlobalId,
    pub int16_id:   GlobalId,
    pub int32_id:   GlobalId,
    pub int64_id:   GlobalId,
    pub uint8_id:   GlobalId,
    pub uint16_id:  GlobalId,
    pub uint32_id:  GlobalId,
    pub uint64_id:  GlobalId,
    pub usize_id:   GlobalId,
    pub isize_id:   GlobalId,
    pub cint_id:    GlobalId,
    /// Derived (`18a §5.6`) — filled in by `decimal_char::register_decimal_char`
    /// after `register_numeric_env` returns; not a primitive registration here.
    /// `Term::Const`-shaped (the transparent `Decimal := DecimalPair` alias).
    pub decimal_id: GlobalId,
    /// The alias's underlying inductive (`DecimalPair`) — `whnf` unfolds the
    /// `Decimal` alias all the way through, so any WHNF'd-type dispatch
    /// (`classify_add`/`classify_eq`) sees `Term::IndFormer{id:
    /// decimalpair_id}`, never `Term::Const{id: decimal_id}`. Also filled in
    /// by `decimal_char::register_decimal_char`.
    pub decimalpair_id: GlobalId,
    pub float_id:   GlobalId,
    pub float32_id: GlobalId,
    pub bool_id:    GlobalId,
    /// Preregistered identities used by surface conditional elaboration.
    pub bool_true_id: GlobalId,
    pub bool_false_id: GlobalId,
    /// Derived (`18a §5.9`) — filled in by `decimal_char::register_decimal_char`.
    pub char_id:    GlobalId,
    /// `uint8_int_retract`, SUB-1b's single conversion-layer postulate.
    /// Filled by `conversions::register_conversions` after the two existing
    /// `UInt8`/`Int` primitive operations have been registered.
    pub uint8_int_retract_id: GlobalId,
    /// The actual `trusted_base()` delta observed while installing SUB-1b.
    /// Tests assert that this is exactly `{uint8_int_retract_id}`.
    pub uint8_retract_trusted_delta: Vec<GlobalId>,
    /// The exact trusted-base delta from PX3's three nominal opaque ABI
    /// scalar types. The conversion postulates are accounted separately.
    pub abi_scalar_type_trusted_delta: Vec<GlobalId>,
    /// PX3's three named conversion-retraction postulates.
    pub abi_scalar_retract_ids: Vec<GlobalId>,
    /// The exact trusted-base delta observed while installing the six native
    /// conversion floors and three retract postulates.
    pub abi_scalar_conversion_trusted_delta: Vec<GlobalId>,
    /// `string_to_float : String → Option Float`, the realization of the
    /// registry's `String.toFloat` (`18a §5.7.1`). Filled by
    /// `register_binary64_text_conversions` once `Option` exists.
    pub string_to_float_id: GlobalId,
    /// `float_to_string : Float → Option String`, the realization of the
    /// registry's `Float.toString` (`18a §5.7.1`).
    pub float_to_string_id: GlobalId,
    /// The exact trusted-base delta observed while installing the pair.
    /// Registration refuses any delta other than exactly the two ids.
    pub binary64_text_trusted_delta: Vec<GlobalId>,

    fixed_int_literal_descriptors: Vec<FixedIntLiteralDescriptor>,
    /// Non-numeric literal roles captured from their pre-source registrars.
    literal_plan_ids: Option<LiteralPlanIds>,
    /// Checked ITree, Ret and bind identities, installed together after bind
    /// registration; absent while the prelude itself is still being built.
    effect_sequencing_ids: Option<(GlobalId, GlobalId, GlobalId)>,
    /// Checked AllRet and all_ret_bind identities (36 §4.3), installed once
    /// after bind; absent while the prelude itself is still being built.
    all_ret_ids: Option<(GlobalId, GlobalId)>,
    /// Closed effect-signature table, captured before source may shadow names.
    effect_tree_ids: Option<EffectTreeIds>,
    /// Bytes registrar's two carrier IDs, available before prelude source is
    /// elaborated (which itself contains string literal values).
    literal_carriers: Option<(GlobalId, GlobalId)>,

    // --- `+` dispatch table (keyed by the type's GlobalId) ---
    add_table: HashMap<GlobalId, AddEntry>,

    // --- `==` dispatch table (keyed by the type's GlobalId) ---
    eq_table: HashMap<GlobalId, EqEntry>,

    // --- `-` dispatch table (keyed by the type's GlobalId, VAL2 #11) ---
    sub_table: HashMap<GlobalId, BinOpEntry>,

    // --- `*` dispatch table (keyed by the type's GlobalId, VAL2 #11) ---
    mul_table: HashMap<GlobalId, BinOpEntry>,

    // --- `/` and `%` dispatch (Int only; partial obligation at the site) ---
    div_table: HashMap<GlobalId, DivEntry>,
}

struct FixedIntLiteralDescriptor {
    type_id: GlobalId,
    type_name: &'static str,
    min: BigInt,
    max: BigInt,
    /// Filled from the conversion registrar's returned primitive identity.
    widen_view_id: Option<GlobalId>,
}

/// IDs supplied by the Bytes and prelude registrars for literal planning.
/// Captured once after registration, before any user source can rebind a name.
#[derive(Clone, Copy)]
pub(crate) struct LiteralPlanIds {
    pub string_to_list_char_id: GlobalId,
    pub bytes_to_list_id: GlobalId,
    pub list_id: GlobalId,
    pub nil_id: GlobalId,
    pub cons_id: GlobalId,
}

/// Checked prelude identities used to form and inject the closed ambient
/// effect signatures. Never reconstruct these from the mutable name map.
#[derive(Clone, Copy)]
pub(crate) struct EffectTreeIds {
    pub cap: GlobalId,
    pub console_op: GlobalId,
    pub console_resp: GlobalId,
    pub clock_op: GlobalId,
    pub clock_resp: GlobalId,
    pub entropy_op: GlobalId,
    pub entropy_resp: GlobalId,
    pub ambient_op: GlobalId,
    pub ambient_resp: GlobalId,
    pub fs_op: GlobalId,
    pub fs_resp: GlobalId,
    pub coproduct: GlobalId,
    pub resp_coproduct: GlobalId,
    pub ambient_console: GlobalId,
    pub ambient_clock: GlobalId,
    pub ambient_entropy: GlobalId,
    pub host_console: GlobalId,
    pub host_clock: GlobalId,
    pub host_entropy: GlobalId,
    pub host_fs: GlobalId,
}

impl NumericEnv {
    pub(crate) fn scrub_global_ids(&mut self, removed: &HashSet<GlobalId>) {
        self.fixed_int_literal_descriptors.retain(|descriptor| {
            !removed.contains(&descriptor.type_id)
                && !descriptor.widen_view_id.is_some_and(|id| removed.contains(&id))
        });
        self.add_table.retain(|id, _| !removed.contains(id));
        self.eq_table.retain(|id, _| !removed.contains(id));
        self.sub_table.retain(|id, _| !removed.contains(id));
        self.mul_table.retain(|id, _| !removed.contains(id));
        self.div_table.retain(|id, _| !removed.contains(id));
    }

    pub(crate) fn fixed_int_literal_descriptor(
        &self,
        ty_id: GlobalId,
    ) -> Option<(&'static str, &BigInt, &BigInt)> {
        self.fixed_int_literal_descriptors
            .iter()
            .find(|descriptor| descriptor.type_id == ty_id)
            .map(|descriptor| {
                (
                    descriptor.type_name,
                    &descriptor.min,
                    &descriptor.max,
                )
            })
    }

    /// Record the conversion primitive returned by the owner of this carrier.
    pub(crate) fn record_fixed_widen_view(&mut self, carrier: GlobalId, view: GlobalId) {
        let descriptor = self
            .fixed_int_literal_descriptors
            .iter_mut()
            .find(|descriptor| descriptor.type_id == carrier)
            .expect("conversion carrier must have a registered literal descriptor");
        descriptor.widen_view_id = Some(view);
    }

    pub(crate) fn fixed_widen_view(&self, carrier: GlobalId) -> Option<GlobalId> {
        self.fixed_int_literal_descriptors
            .iter()
            .find(|descriptor| descriptor.type_id == carrier)
            .and_then(|descriptor| descriptor.widen_view_id)
    }

    pub(crate) fn install_literal_carriers(&mut self, string: GlobalId, bytes: GlobalId) {
        assert!(
            self.literal_carriers.replace((string, bytes)).is_none(),
            "literal carriers are captured once"
        );
    }

    pub(crate) fn literal_carriers(&self) -> Option<(GlobalId, GlobalId)> {
        self.literal_carriers
    }

    pub(crate) fn install_literal_plan_ids(&mut self, ids: LiteralPlanIds) {
        assert!(
            self.literal_plan_ids.replace(ids).is_none(),
            "literal IDs are captured once"
        );
    }

    pub(crate) fn literal_plan_ids(&self) -> Option<LiteralPlanIds> {
        self.literal_plan_ids
    }

    pub(crate) fn install_effect_sequencing_ids(
        &mut self,
        itree: GlobalId,
        ret: GlobalId,
        bind: GlobalId,
    ) {
        assert!(
            self.effect_sequencing_ids.replace((itree, ret, bind)).is_none(),
            "effect sequencing IDs are captured once"
        );
    }

    pub(crate) fn effect_sequencing_ids(&self) -> Option<(GlobalId, GlobalId, GlobalId)> {
        self.effect_sequencing_ids
    }

    pub(crate) fn install_all_ret_ids(&mut self, all_ret: GlobalId, all_ret_bind: GlobalId) {
        assert!(
            self.all_ret_ids.replace((all_ret, all_ret_bind)).is_none(),
            "AllRet IDs are captured once"
        );
    }

    pub(crate) fn all_ret_ids(&self) -> Option<(GlobalId, GlobalId)> {
        self.all_ret_ids
    }

    pub(crate) fn install_effect_tree_ids(&mut self, ids: EffectTreeIds) {
        assert!(self.effect_tree_ids.replace(ids).is_none(), "effect tree IDs are captured once");
    }

    pub(crate) fn effect_tree_ids(&self) -> Option<EffectTreeIds> {
        self.effect_tree_ids
    }

    /// Register (or replace) the `+` dispatch entry for `ty_id` — used by
    /// `decimal_char::register_decimal_char` to wire `Decimal` to the derived
    /// `decimal_add`, since `add_table` itself is private to this module.
    pub(crate) fn set_add_entry(&mut self, ty_id: GlobalId, entry: AddEntry) {
        self.add_table.insert(ty_id, entry);
    }

    /// Register (or replace) the `==` dispatch entry for `ty_id`.
    pub(crate) fn set_eq_entry(&mut self, ty_id: GlobalId, entry: EqEntry) {
        self.eq_table.insert(ty_id, entry);
    }

    /// Register the derived Decimal subtraction at its representation head.
    pub(crate) fn set_sub_entry(&mut self, ty_id: GlobalId, entry: BinOpEntry) {
        self.sub_table.insert(ty_id, entry);
    }

    /// Register the derived Decimal multiplication at its representation head.
    pub(crate) fn set_mul_entry(&mut self, ty_id: GlobalId, entry: BinOpEntry) {
        self.mul_table.insert(ty_id, entry);
    }

    /// Look up the dispatch entry for a type-directed `+` on the given type.
    ///
    /// Checks `Term::IndFormer` as well as `Term::Const`: `whnf` fully
    /// unfolds a transparent alias like `Decimal := DecimalPair` (`18a
    /// §5.6.1`), so a WHNF'd `Decimal`-typed term arrives here as
    /// `IndFormer{id: decimalpair_id}`, never `Const{id: decimal_id}`.
    pub fn classify_add(&self, ty: &Term) -> Option<&AddEntry> {
        match ty {
            Term::Const { id, .. } => self.add_table.get(id),
            Term::IndFormer { id, .. } => self.add_table.get(id),
            _ => None,
        }
    }

    /// Look up the dispatch entry for a type-directed `==` on the given type
    /// (see `classify_add`'s doc comment on the `IndFormer` case).
    pub fn classify_eq(&self, ty: &Term) -> Option<&EqEntry> {
        match ty {
            Term::Const { id, .. } => self.eq_table.get(id),
            Term::IndFormer { id, .. } => self.eq_table.get(id),
            _ => None,
        }
    }

    /// Look up the dispatch entry for a type-directed `-` on the given type
    /// (VAL2 #11; see `classify_add`'s doc comment on the `IndFormer` case).
    pub fn classify_sub(&self, ty: &Term) -> Option<&BinOpEntry> {
        match ty {
            Term::Const { id, .. } => self.sub_table.get(id),
            Term::IndFormer { id, .. } => self.sub_table.get(id),
            _ => None,
        }
    }

    /// Look up the dispatch entry for a type-directed `*` on the given type
    /// (VAL2 #11; see `classify_add`'s doc comment on the `IndFormer` case).
    pub fn classify_mul(&self, ty: &Term) -> Option<&BinOpEntry> {
        match ty {
            Term::Const { id, .. } => self.mul_table.get(id),
            Term::IndFormer { id, .. } => self.mul_table.get(id),
            _ => None,
        }
    }

    /// Int is the only type with raw division/remainder operations.
    pub fn classify_div(&self, ty: &Term) -> Option<&DivEntry> {
        match ty {
            Term::Const { id, .. } => self.div_table.get(id),
            Term::IndFormer { id, .. } => self.div_table.get(id),
            _ => None,
        }
    }

    /// Return the kernel `Term::Const` for a type by name.
    pub fn ty_const(&self, name: &str) -> Option<Term> {
        let id = self.id_for(name)?;
        Some(Term::const_(id, vec![]))
    }

    /// Numeric type GlobalId by surface name.
    pub fn id_for(&self, name: &str) -> Option<GlobalId> {
        match name {
            "Int"     => Some(self.int_id),
            "Int8"    => Some(self.int8_id),
            "Int16"   => Some(self.int16_id),
            "Int32"   => Some(self.int32_id),
            "Int64"   => Some(self.int64_id),
            "UInt8"   => Some(self.uint8_id),
            "UInt16"  => Some(self.uint16_id),
            "UInt32"  => Some(self.uint32_id),
            "UInt64"  => Some(self.uint64_id),
            "USize"   => Some(self.usize_id),
            "ISize"   => Some(self.isize_id),
            "CInt"    => Some(self.cint_id),
            "Decimal" => Some(self.decimal_id),
            "Float"   => Some(self.float_id),
            "Float32" => Some(self.float32_id),
            "Bool"    => Some(self.bool_id),
            "Char"    => Some(self.char_id),
            _         => None,
        }
    }
}

// ── registration ───────────────────────────────────────────────────────────

/// Register the full numeric tower in `env` and `globals` (`35 §2`, `14 §5`).
///
/// Returns the `NumericEnv` with all type and op GlobalIds populated.
/// On error returns `ElabError::Internal`.
pub fn register_numeric_env(
    env: &mut GlobalEnv,
    globals: &mut HashMap<String, GlobalId>,
) -> Result<NumericEnv, ElabError> {
    let type0 = Term::ty(Level::Zero);
    let omega0 = Term::omega(Level::Zero);

    // ── register an opaque primitive type : Type 0 ─────────────────────────
    macro_rules! reg_ty {
        ($name:expr) => {{
            // Reuse the GlobalId if already registered (e.g. Bool from ElabEnv::new).
            if let Some(&existing_id) = globals.get($name) {
                existing_id
            } else {
                let id = declare_primitive(env, vec![], type0.clone(), PrimReduction::OpaqueType)
                    .map_err(|e| ElabError::Internal(format!("prim {} failed: {}", $name, e)))?;
                globals.insert($name.to_string(), id);
                id
            }
        }};
    }

    // ── register a binary op `A → A → A` ───────────────────────────────────
    macro_rules! reg_binop {
        ($name:expr, $ty_id:expr) => {{
            let ty_const = Term::const_($ty_id, vec![]);
            let op_ty = Term::pi(
                ty_const.clone(),
                Term::pi(ty_const.clone(), ty_const.clone()),
            );
            let id = declare_primitive(env, vec![], op_ty, PrimReduction::Op { symbol: $name })
                .map_err(|e| ElabError::Internal(format!("prim {} failed: {}", $name, e)))?;
            globals.insert($name.to_string(), id);
            id
        }};
    }

    // ── register a binary op `A → A → Bool` ────────────────────────────────
    macro_rules! reg_cmpop {
        ($name:expr, $ty_id:expr, $bool_id:expr) => {{
            let ty_const = Term::const_($ty_id, vec![]);
            let bool_const = Term::indformer($bool_id, vec![]);
            let op_ty = Term::pi(
                ty_const.clone(),
                Term::pi(ty_const.clone(), bool_const.clone()),
            );
            let id = declare_primitive(env, vec![], op_ty, PrimReduction::Op { symbol: $name })
                .map_err(|e| ElabError::Internal(format!("prim {} failed: {}", $name, e)))?;
            globals.insert($name.to_string(), id);
            id
        }};
    }

    // ── register a no-overflow proposition `A → A → Ω₀` ───────────────────
    macro_rules! reg_novf {
        ($name:expr, $ty_id:expr) => {{
            let ty_const = Term::const_($ty_id, vec![]);
            let novf_ty = Term::pi(
                ty_const.clone(),
                Term::pi(ty_const.clone(), omega0.clone()),
            );
            // Opaque proposition — the prover (V3) discharges it statically.
            let id = declare_postulate(env, $name.to_string(), vec![], novf_ty)
                .map_err(|e| ElabError::Internal(format!("no-ovf {} failed: {}", $name, e)))?;
            globals.insert($name.to_string(), id);
            id
        }};
    }

    // ---- types ----
    let int_id     = reg_ty!("Int");
    let int8_id    = reg_ty!("Int8");
    let int16_id   = reg_ty!("Int16");
    let int32_id   = reg_ty!("Int32");
    let int64_id   = reg_ty!("Int64");
    let uint8_id   = reg_ty!("UInt8");
    let uint16_id  = reg_ty!("UInt16");
    let uint32_id  = reg_ty!("UInt32");
    let uint64_id  = reg_ty!("UInt64");
    let abi_trusted_before: std::collections::BTreeSet<_> =
        env.trusted_base().into_iter().collect();
    let usize_id   = reg_ty!("USize");
    let isize_id   = reg_ty!("ISize");
    let cint_id    = reg_ty!("CInt");
    let abi_trusted_after: std::collections::BTreeSet<_> =
        env.trusted_base().into_iter().collect();
    let abi_scalar_type_trusted_delta: Vec<_> = abi_trusted_after
        .difference(&abi_trusted_before)
        .copied()
        .collect();
    let actual_abi_type_delta: std::collections::BTreeSet<_> =
        abi_scalar_type_trusted_delta.iter().copied().collect();
    let expected_abi_type_delta =
        std::collections::BTreeSet::from([usize_id, isize_id, cint_id]);
    if actual_abi_type_delta != expected_abi_type_delta {
        return Err(ElabError::Internal(format!(
            "PX3 ABI scalar trusted-base delta must be exactly USize/ISize/CInt: expected {expected_abi_type_delta:?}, got {actual_abi_type_delta:?}"
        )));
    }
    let float_id   = reg_ty!("Float");
    let float32_id = reg_ty!("Float32");
    let bool_id    = reg_ty!("Bool");
    // `decimal_id`/`decimalpair_id`/`char_id` are derived (`18a §5.6`/`§5.9`)
    // — placeholder zeroed here, filled in by
    // `decimal_char::register_decimal_char` once it runs (needs
    // `Int`/`Bool`/`leq_int`/etc. from this function first).
    let decimal_id = GlobalId(0);
    let decimalpair_id = GlobalId(0);
    let char_id    = GlobalId(0);

    // ---- Total Int ops ----
    let add_int_id = reg_binop!("add_int", int_id);
    let sub_int_id = reg_binop!("sub_int", int_id);
    let mul_int_id = reg_binop!("mul_int", int_id);
    let eq_int_id  = reg_cmpop!("eq_int", int_id, bool_id);

    // Partial Int ops: the kernel admits their types but never computes them.
    // Their runtime reductions fault on zero; surface use owes an obligation.
    let div_int_id = reg_binop!("div_int", int_id);
    let mod_int_id = reg_binop!("mod_int", int_id);

    // Register `Int`'s decidable-equality certificate
    // (`docs/adr/0013-int-decidable-equality-kernel-posture.md` Layer 1):
    // the kernel trusts `eq_int` to decide `Int` equality, both directions.
    // General opt-in mechanism; `Int` is its first registrant. `True` is
    // `Bool`'s constructor 0 (`data Bool = True | False`, `ElabEnv::empty`).
    let bool_true_id = env
        .inductive(bool_id)
        .ok_or_else(|| ElabError::Internal("Bool not registered as inductive".into()))?
        .constructors[0]
        .id;
    let bool_false_id = env
        .inductive(bool_id)
        .expect("Bool preregistered as an inductive")
        .constructors[1]
        .id;
    let int_eq_cert = declare_deceq_certificate(env, int_id, eq_int_id, bool_id, bool_true_id)
        .map_err(|e| ElabError::Internal(format!("Int deceq certificate failed: {}", e)))?;
    globals.insert("int_eq_sound".to_string(), int_eq_cert.sound);
    globals.insert("int_eq_complete".to_string(), int_eq_cert.complete);

    // Register `Int` as the home type of kernel-native `Term::IntLit`
    // values (`docs/adr/0013-int-decidable-equality-kernel-posture.md`
    // Layer 2). Harmless to land ahead of literal emission: no surface
    // `Int` literal constructs an `IntLit` yet (that wiring is a separate,
    // committed follow-up), so this registration is inert until then —
    // `infer`/`eq_reduce`'s new `IntLit` arms simply have nothing to see.
    ken_kernel::check::register_checked_int_lit_carrier(env, int_id)
        .map_err(|e| ElabError::Internal(format!("Int literal carrier failed: {e}")))?;

    // Internal, transparent NonZeroDivisor b := Eq Int b 0 → Bottom.
    // Keep it out of the global surface-name table: only `/` and `%` gain
    // surface spellings, and this definition adds nothing to trusted_base().
    let int = Term::const_(int_id, vec![]);
    let nonzero_ty = Term::pi(int.clone(), omega0.clone());
    let nonzero_body = Term::lam(
        int.clone(),
        Term::pi(
            Term::Eq(
                Box::new(int),
                Box::new(Term::var(0)),
                Box::new(Term::IntLit(BigInt::from(0u8))),
            ),
            Term::const_(env.bottom_id(), vec![]),
        ),
    );
    let nonzero_id = declare_def(env, vec![], nonzero_ty, nonzero_body)
        .map_err(|e| ElabError::Internal(format!("NonZeroDivisor definition failed: {e}")))?;

    // `Int`'s ordering comparison (`30-taxonomy.md §4`'s "comparison
    // primitives `Int → Int → Bool`" — plural, already assumed to justify
    // `Bool`'s prelude membership — but only `eq_int` had actually been
    // wired; `leq_int` completes it). ES4-classes needs it to wrap `Ord
    // Int`'s `leq` operation field (`51-lawful-classes.md §6`).
    let leq_int_id = reg_cmpop!("leq_int", int_id, bool_id);

    // Closed Int literal computation (`16 §2.2`, ADR 0013 Layer 2): the
    // kernel computes each of these on two `IntLit` operands, keyed by the
    // registered identity. `div_int`/`mod_int` stay neutral at a zero
    // divisor. Bool results are the registered constructors, which agree
    // with the Int certificate's `bool_true` above.
    {
        use ken_kernel::LiteralOperation as L;
        let (true_id, false_id) = (bool_true_id, bool_false_id);
        for (id, op) in [
            (add_int_id, L::AddInt),
            (sub_int_id, L::SubInt),
            (mul_int_id, L::MulInt),
            (div_int_id, L::DivInt),
            (mod_int_id, L::ModInt),
            (eq_int_id, L::EqInt { true_id, false_id }),
            (leq_int_id, L::LeqInt { true_id, false_id }),
        ] {
            ken_kernel::register_literal_operation(env, id, op).map_err(|e| {
                ElabError::Internal(format!("Int literal operation {op:?} failed: {e}"))
            })?;
        }
    }

    // ---- Int8 ops ----
    let add_int8_id = reg_binop!("add_int8", int8_id);
    let wrap_add_int8_id = reg_binop!("wrapping_add_int8", int8_id);
    let novf_add_int8_id = reg_novf!("NoOvfAddInt8", int8_id);

    // ---- Int16 ops ----
    let add_int16_id = reg_binop!("add_int16", int16_id);
    let wrap_add_int16_id = reg_binop!("wrapping_add_int16", int16_id);
    let novf_add_int16_id = reg_novf!("NoOvfAddInt16", int16_id);

    // ---- Int32 ops ----
    let add_int32_id = reg_binop!("add_int32", int32_id);
    let wrap_add_int32_id = reg_binop!("wrapping_add_int32", int32_id);
    let novf_add_int32_id = reg_novf!("NoOvfAddInt32", int32_id);

    // ---- Int64 ops ----
    let add_int64_id = reg_binop!("add_int64", int64_id);
    let wrap_add_int64_id = reg_binop!("wrapping_add_int64", int64_id);
    let novf_add_int64_id = reg_novf!("NoOvfAddInt64", int64_id);

    // ---- UInt8 ops ----
    let add_uint8_id = reg_binop!("add_uint8", uint8_id);
    let wrap_add_uint8_id = reg_binop!("wrapping_add_uint8", uint8_id);
    let novf_add_uint8_id = reg_novf!("NoOvfAddUInt8", uint8_id);

    // ---- UInt16 ops ----
    let add_uint16_id = reg_binop!("add_uint16", uint16_id);
    let wrap_add_uint16_id = reg_binop!("wrapping_add_uint16", uint16_id);
    let novf_add_uint16_id = reg_novf!("NoOvfAddUInt16", uint16_id);

    // ---- UInt32 ops ----
    let add_uint32_id = reg_binop!("add_uint32", uint32_id);
    let wrap_add_uint32_id = reg_binop!("wrapping_add_uint32", uint32_id);
    let novf_add_uint32_id = reg_novf!("NoOvfAddUInt32", uint32_id);

    // ---- UInt64 ops ----
    let add_uint64_id = reg_binop!("add_uint64", uint64_id);
    let wrap_add_uint64_id = reg_binop!("wrapping_add_uint64", uint64_id);
    let novf_add_uint64_id = reg_novf!("NoOvfAddUInt64", uint64_id);

    // ---- Decimal ops: DEMOTE→derived (`18a §5.6.1`) — no reg_binop!/reg_cmpop!
    // here; `decimal_char::register_decimal_char` wires `add_table`/`eq_table`
    // entries directly to the derived `decimal_add`/`decimal_eq` GlobalIds.

    // ---- Float ops (IEEE 754 f64) ----
    let add_float_id = reg_binop!("add_float", float_id);
    let sub_float_id = reg_binop!("sub_float", float_id);
    let mul_float_id = reg_binop!("mul_float", float_id);
    let _ = reg_binop!("div_float", float_id); // `div` out of scope (VAL2 #11)
    let eq_float_id = reg_cmpop!("eq_float", float_id, bool_id);

    // ---- Float32 ops (IEEE 754 f32) ----
    let add_float32_id = reg_binop!("add_float32", float32_id);
    let eq_float32_id = reg_cmpop!("eq_float32", float32_id, bool_id);

    // ---- Bool ops ----
    {
        let bool_ty = Term::indformer(bool_id, vec![]);
        let not_ty  = Term::pi(bool_ty.clone(), bool_ty.clone());
        let _not_id = declare_primitive(env, vec![], not_ty, PrimReduction::Op { symbol: "not_bool" })
            .map_err(|e| ElabError::Internal(format!("prim not_bool failed: {}", e)))?;
        globals.insert("not_bool".to_string(), _not_id);
        let and_ty = Term::pi(bool_ty.clone(), Term::pi(bool_ty.clone(), bool_ty.clone()));
        let _and_id = declare_primitive(env, vec![], and_ty.clone(), PrimReduction::Op { symbol: "and_bool" })
            .map_err(|e| ElabError::Internal(format!("prim and_bool failed: {}", e)))?;
        globals.insert("and_bool".to_string(), _and_id);
        let _or_id = declare_primitive(env, vec![], and_ty, PrimReduction::Op { symbol: "or_bool" })
            .map_err(|e| ElabError::Internal(format!("prim or_bool failed: {}", e)))?;
        globals.insert("or_bool".to_string(), _or_id);
    }

    // ── build dispatch tables ───────────────────────────────────────────────

    let mut add_table = HashMap::new();
    let mut eq_table  = HashMap::new();

    // Int: total
    add_table.insert(int_id, AddEntry {
        op_id: add_int_id,
        wrapping_id: None,
        no_ovf_id: None,
        result_id: int_id,
    });

    // Fixed-width signed: obligation-generating
    for (ty_id, op_id, wrap_id, novf_id) in &[
        (int8_id,  add_int8_id,  wrap_add_int8_id,  novf_add_int8_id),
        (int16_id, add_int16_id, wrap_add_int16_id, novf_add_int16_id),
        (int32_id, add_int32_id, wrap_add_int32_id, novf_add_int32_id),
        (int64_id, add_int64_id, wrap_add_int64_id, novf_add_int64_id),
    ] {
        add_table.insert(*ty_id, AddEntry {
            op_id: *op_id,
            wrapping_id: Some(*wrap_id),
            no_ovf_id: Some(*novf_id),
            result_id: *ty_id,
        });
    }

    // Fixed-width unsigned: obligation-generating
    for (ty_id, op_id, wrap_id, novf_id) in &[
        (uint8_id,  add_uint8_id,  wrap_add_uint8_id,  novf_add_uint8_id),
        (uint16_id, add_uint16_id, wrap_add_uint16_id, novf_add_uint16_id),
        (uint32_id, add_uint32_id, wrap_add_uint32_id, novf_add_uint32_id),
        (uint64_id, add_uint64_id, wrap_add_uint64_id, novf_add_uint64_id),
    ] {
        add_table.insert(*ty_id, AddEntry {
            op_id: *op_id,
            wrapping_id: Some(*wrap_id),
            no_ovf_id: Some(*novf_id),
            result_id: *ty_id,
        });
    }

    // Decimal: DEMOTE→derived — `decimal_char::register_decimal_char` inserts
    // the `add_table`/`eq_table` entries once `decimal_id` is a real id.

    // Float: total (IEEE, may lose precision)
    add_table.insert(float_id, AddEntry {
        op_id: add_float_id,
        wrapping_id: None,
        no_ovf_id: None,
        result_id: float_id,
    });

    // Float32: total
    add_table.insert(float32_id, AddEntry {
        op_id: add_float32_id,
        wrapping_id: None,
        no_ovf_id: None,
        result_id: float32_id,
    });

    // == dispatch (Decimal's entry is inserted by `register_decimal_char`)
    eq_table.insert(int_id,     EqEntry { op_id: eq_int_id });
    eq_table.insert(float_id,   EqEntry { op_id: eq_float_id });
    eq_table.insert(float32_id, EqEntry { op_id: eq_float32_id });

    // -/* dispatch (VAL2 #11) — Int/Float primitives and the later derived
    // Decimal definitions. Fixed-width obligation generation remains out of scope.
    let mut sub_table = HashMap::new();
    let mut mul_table = HashMap::new();
    sub_table.insert(int_id,   BinOpEntry { op_id: sub_int_id,   result_id: int_id });
    mul_table.insert(int_id,   BinOpEntry { op_id: mul_int_id,   result_id: int_id });
    sub_table.insert(float_id, BinOpEntry { op_id: sub_float_id, result_id: float_id });
    mul_table.insert(float_id, BinOpEntry { op_id: mul_float_id, result_id: float_id });

    let mut div_table = HashMap::new();
    div_table.insert(int_id, DivEntry {
        div_id: div_int_id,
        mod_id: mod_int_id,
        result_id: int_id,
        nonzero_id,
    });

    let signed_descriptor = |type_id: GlobalId, type_name: &'static str, bits: usize| {
        let boundary = BigInt::from(1u8) << (bits - 1);
        FixedIntLiteralDescriptor {
            type_id,
            type_name,
            min: -boundary.clone(),
            max: boundary - 1,
            widen_view_id: None,
        }
    };
    let unsigned_descriptor =
        |type_id: GlobalId, type_name: &'static str, bits: usize| {
            FixedIntLiteralDescriptor {
                type_id,
                type_name,
                min: BigInt::from(0u8),
                max: (BigInt::from(1u8) << bits) - 1,
                widen_view_id: None,
            }
        };
    let fixed_int_literal_descriptors = vec![
        signed_descriptor(int8_id, "Int8", 8),
        signed_descriptor(int16_id, "Int16", 16),
        signed_descriptor(int32_id, "Int32", 32),
        signed_descriptor(int64_id, "Int64", 64),
        unsigned_descriptor(uint8_id, "UInt8", 8),
        unsigned_descriptor(uint16_id, "UInt16", 16),
        unsigned_descriptor(uint32_id, "UInt32", 32),
        unsigned_descriptor(uint64_id, "UInt64", 64),
    ];

    Ok(NumericEnv {
        int_id, int8_id, int16_id, int32_id, int64_id,
        uint8_id, uint16_id, uint32_id, uint64_id, usize_id, isize_id, cint_id,
        decimal_id, decimalpair_id, float_id, float32_id, bool_id,
        bool_true_id, bool_false_id, char_id,
        uint8_int_retract_id: GlobalId(0),
        uint8_retract_trusted_delta: Vec::new(),
        abi_scalar_type_trusted_delta,
        abi_scalar_retract_ids: Vec::new(),
        abi_scalar_conversion_trusted_delta: Vec::new(),
        string_to_float_id: GlobalId(0),
        float_to_string_id: GlobalId(0),
        binary64_text_trusted_delta: Vec::new(),
        fixed_int_literal_descriptors,
        literal_plan_ids: None,
        effect_sequencing_ids: None,
        all_ret_ids: None,
        effect_tree_ids: None,
        literal_carriers: None,
        add_table,
        eq_table,
        sub_table,
        mul_table,
        div_table,
    })
}

// ── binary64 text conversions (`18a §5.7.1`) ────────────────────────────────

/// Register the ambient primitives `string_to_float` and `float_to_string`,
/// which realize the registry design names `String.toFloat` and
/// `Float.toString` (`SPEC-JSON-FLOAT-NUMBERS` increment A; Architect
/// spelling ruling: a dotted name has no 33 §3.3 resolution arm, and a
/// primitive has no explicit-import home, so it is compiler vocabulary like
/// `bytes_to_list`). Both are total into the prelude's `Option` (face (c)), so
/// this runs after `Option` exists; it must still run before the pre-source
/// trusted-base capture in `ElabEnv::empty`.
///
/// The operator ruling authorizes exactly these two trusted entries. No
/// round-trip fact, conversion rule or float-equality principle is declared
/// here, and the registration refuses any `trusted_base()` delta other than
/// exactly the two primitive identities.
pub fn register_binary64_text_conversions(
    env: &mut GlobalEnv,
    globals: &mut HashMap<String, GlobalId>,
    numeric_env: &mut NumericEnv,
    string_id: GlobalId,
    option_id: GlobalId,
) -> Result<(), ElabError> {
    let trusted_before: std::collections::BTreeSet<_> = env.trusted_base().into_iter().collect();
    let string_t = Term::const_(string_id, vec![]);
    let float_t = Term::const_(numeric_env.float_id, vec![]);
    let option = Term::indformer(option_id, vec![]);

    // The source spelling and the registry symbol coincide, as for every
    // sibling ambient primitive.
    let mut register = |symbol: &'static str, ty: Term| {
        let id = declare_primitive(env, vec![], ty, PrimReduction::Op { symbol })
            .map_err(|e| ElabError::Internal(format!("prim {symbol} failed: {e}")))?;
        if globals.insert(symbol.to_string(), id).is_some() {
            return Err(ElabError::Internal(format!("prim {symbol} spelling already bound")));
        }
        Ok::<_, ElabError>(id)
    };
    let string_to_float_id = register(
        "string_to_float",
        Term::pi(string_t.clone(), Term::app(option.clone(), float_t.clone())),
    )?;
    let float_to_string_id = register(
        "float_to_string",
        Term::pi(float_t, Term::app(option, string_t)),
    )?;

    let trusted_after: std::collections::BTreeSet<_> = env.trusted_base().into_iter().collect();
    let delta: Vec<_> = trusted_after.difference(&trusted_before).copied().collect();
    let removed = trusted_before.difference(&trusted_after).next().is_some();
    let expected = std::collections::BTreeSet::from([string_to_float_id, float_to_string_id]);
    if removed || delta.iter().copied().collect::<std::collections::BTreeSet<_>>() != expected {
        return Err(ElabError::Internal(format!(
            "binary64 text trusted-base delta must be exactly the two conversions: \
             expected {expected:?}, got {delta:?} (removed: {removed})"
        )));
    }
    numeric_env.string_to_float_id = string_to_float_id;
    numeric_env.float_to_string_id = float_to_string_id;
    numeric_env.binary64_text_trusted_delta = delta;
    Ok(())
}

// ── literal value construction ─────────────────────────────────────────────

/// Preserve an elaborated integer literal in the evaluator side table.
pub fn int_lit_val(n: &BigInt) -> NumericLitVal {
    NumericLitVal::Int(n.clone())
}
