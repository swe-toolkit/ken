//! Shared compound-value storage whose drop, equality and debug walks use
//! the heap, not the native stack.
//!
//! A long list is a right-nested chain of `Ctor` values. With plain `Rc`
//! fields, dropping, comparing or printing one recursed once per cell. The
//! two newtypes here own constructor fields and pair components, and their
//! `Drop` and `PartialEq` walk the nested `Ctor`/`Pair` spine with an
//! explicit worklist. `EvalVal`'s `Debug` does the same. `EvalVal` itself
//! has no `Drop`, so its variants can still be moved out of by pattern.

use std::fmt::{self, Write as _};
use std::ops::Deref;
use std::rc::Rc;

use super::{same_branches, EvalVal};

/// The applied arguments of a saturated constructor (params, then the
/// constructor-specific fields).
#[derive(Clone)]
pub struct Fields(Rc<Vec<EvalVal>>);

impl Fields {
    pub fn new(values: Vec<EvalVal>) -> Self {
        Fields(Rc::new(values))
    }

    /// The shared allocation's address, as `Rc::as_ptr` gives it: two
    /// `Fields` with the same address are the same constructor cell.
    pub fn as_ptr(this: &Self) -> *const Vec<EvalVal> {
        Rc::as_ptr(&this.0)
    }
}

impl Default for Fields {
    fn default() -> Self {
        Fields::new(Vec::new())
    }
}

impl AsRef<Vec<EvalVal>> for Fields {
    fn as_ref(&self) -> &Vec<EvalVal> {
        &self.0
    }
}

impl From<Vec<EvalVal>> for Fields {
    fn from(values: Vec<EvalVal>) -> Self {
        Fields::new(values)
    }
}

impl Deref for Fields {
    type Target = Vec<EvalVal>;

    fn deref(&self) -> &Vec<EvalVal> {
        &self.0
    }
}

impl Drop for Fields {
    fn drop(&mut self) {
        if let Some(values) = Rc::get_mut(&mut self.0) {
            if values.iter().any(owns_spine) {
                release(std::mem::take(values));
            }
        }
    }
}

impl PartialEq for Fields {
    fn eq(&self, other: &Self) -> bool {
        self.len() == other.len() && all_equal(self.iter().zip(other.iter()).rev().collect())
    }
}

impl fmt::Debug for Fields {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&**self.0, f)
    }
}

/// One component of a dependent pair.
#[derive(Clone)]
pub struct PairPart(Rc<EvalVal>);

impl PairPart {
    pub fn new(value: EvalVal) -> Self {
        PairPart(Rc::new(value))
    }
}

impl AsRef<EvalVal> for PairPart {
    fn as_ref(&self) -> &EvalVal {
        &self.0
    }
}

impl From<EvalVal> for PairPart {
    fn from(value: EvalVal) -> Self {
        PairPart::new(value)
    }
}

impl Deref for PairPart {
    type Target = EvalVal;

    fn deref(&self) -> &EvalVal {
        &self.0
    }
}

impl Drop for PairPart {
    fn drop(&mut self) {
        if let Some(value) = Rc::get_mut(&mut self.0) {
            if owns_spine(value) {
                release(vec![std::mem::replace(value, EvalVal::Neutral)]);
            }
        }
    }
}

impl PartialEq for PairPart {
    fn eq(&self, other: &Self) -> bool {
        all_equal(vec![(&*self.0, &*other.0)])
    }
}

impl fmt::Debug for PairPart {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&*self.0, f)
    }
}

fn owns_spine(value: &EvalVal) -> bool {
    matches!(
        value,
        EvalVal::Ctor { .. }
            | EvalVal::Pair { .. }
            | EvalVal::StuckPrim { .. }
            | EvalVal::StuckMatch { .. }
            | EvalVal::Deferred(_)
    )
}

/// [`owns_spine`], and nothing else holds what it owns.
pub(super) fn holds_unshared_spine(value: &EvalVal) -> bool {
    match value {
        EvalVal::Ctor { args, .. }
        | EvalVal::StuckPrim { args, .. }
        | EvalVal::StuckMatch { parts: args, .. } => Rc::strong_count(&args.0) == 1,
        EvalVal::Pair { fst, snd } => [fst, snd]
            .iter()
            .any(|part| Rc::strong_count(&part.0) == 1),
        EvalVal::Deferred(deferred) => deferred.is_unshared(),
        _ => false,
    }
}

/// Drop `pending` and everything it uniquely owns through `Ctor`/`Pair`
/// links, one value at a time. A child still shared elsewhere only loses a
/// reference count.
pub(super) fn release(mut pending: Vec<EvalVal>) {
    while let Some(mut value) = pending.pop() {
        match &mut value {
            EvalVal::Ctor { args, .. }
            | EvalVal::StuckPrim { args, .. }
            | EvalVal::StuckMatch { parts: args, .. } => {
                if let Some(values) = Rc::get_mut(&mut args.0) {
                    pending.append(values);
                }
            }
            EvalVal::Pair { fst, snd } => {
                for part in [fst, snd] {
                    if let Some(inner) = Rc::get_mut(&mut part.0) {
                        if owns_spine(inner) {
                            pending.push(std::mem::replace(inner, EvalVal::Neutral));
                        }
                    }
                }
            }
            EvalVal::Deferred(deferred) => deferred.unload(&mut pending),
            _ => {}
        }
        // `value` drops here; its uniquely owned spine was moved out above.
    }
}

/// Structural equality over `work` (pairs still to compare, last first),
/// the same relation the derived `PartialEq` computes. `Ctor`/`Pair` links and
/// the operands of a stuck operation are expanded on the worklist. Every other
/// variant uses its derived comparison, which re-enters here only through a
/// non-spine container.
fn all_equal(mut work: Vec<(&EvalVal, &EvalVal)>) -> bool {
    while let Some((a, b)) = work.pop() {
        match (a, b) {
            (EvalVal::Ctor { id: ia, args: aa }, EvalVal::Ctor { id: ib, args: ab })
            | (EvalVal::StuckPrim { id: ia, args: aa }, EvalVal::StuckPrim { id: ib, args: ab }) => {
                if ia != ib || aa.len() != ab.len() {
                    return false;
                }
                work.extend(aa.iter().zip(ab.iter()).rev());
            }
            (
                EvalVal::StuckMatch {
                    fam: fa,
                    methods: ma,
                    parts: pa,
                },
                EvalVal::StuckMatch {
                    fam: fb,
                    methods: mb,
                    parts: pb,
                },
            ) => {
                if fa != fb || pa.len() != pb.len() || !same_branches(ma, mb) {
                    return false;
                }
                work.extend(pa.iter().zip(pb.iter()).rev());
            }
            (EvalVal::Pair { fst: af, snd: asd }, EvalVal::Pair { fst: bf, snd: bsd }) => {
                work.push((&**asd, &**bsd));
                work.push((&**af, &**bf));
            }
            // The same result, or two that have been read and are equal.
            (EvalVal::Deferred(a), EvalVal::Deferred(b)) => {
                if !a.is(b) {
                    match (a.answer(false), b.answer(false)) {
                        (Some(a), Some(b)) => work.push((a, b)),
                        _ => return false,
                    }
                }
            }
            _ => {
                if a != b {
                    return false;
                }
            }
        }
    }
    true
}

// ── Debug ────────────────────────────────────────────────────────────────

/// What one `Debug` field or list element is.
enum Item<'v> {
    Value(&'v EvalVal),
    List(&'v [EvalVal]),
    Leaf(&'v dyn fmt::Debug),
}

enum Task<'v> {
    Text(&'static str),
    Item(Item<'v>),
    Indent,
    Dedent,
}

/// A writer that indents each new line by four spaces per open level, as
/// `{:#?}`'s pad adapter does.
struct Indented<'w, 'f> {
    out: &'w mut fmt::Formatter<'f>,
    depth: usize,
    on_newline: bool,
}

impl fmt::Write for Indented<'_, '_> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        for piece in s.split_inclusive('\n') {
            if self.on_newline {
                for _ in 0..self.depth {
                    self.out.write_str("    ")?;
                }
            }
            self.on_newline = piece.ends_with('\n');
            self.out.write_str(piece)?;
        }
        Ok(())
    }
}

impl fmt::Debug for EvalVal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let pretty = f.alternate();
        let mut out = Indented {
            out: f,
            depth: 0,
            on_newline: false,
        };
        let mut tasks = vec![Task::Item(Item::Value(self))];
        while let Some(task) = tasks.pop() {
            match task {
                Task::Text(text) => out.write_str(text)?,
                Task::Indent => out.depth += 1,
                Task::Dedent => out.depth -= 1,
                Task::Item(Item::Leaf(leaf)) => {
                    if pretty {
                        write!(out, "{leaf:#?}")?;
                    } else {
                        write!(out, "{leaf:?}")?;
                    }
                }
                Task::Item(Item::List(values)) => {
                    let elements: Vec<Item<'_>> = values.iter().map(Item::Value).collect();
                    push_list(&mut tasks, elements, pretty);
                }
                Task::Item(Item::Value(value)) => push_value(&mut tasks, value, pretty),
            }
        }
        Ok(())
    }
}

/// Push `tasks` so that they run in the given order.
fn push_in_order<'v>(stack: &mut Vec<Task<'v>>, tasks: Vec<Task<'v>>) {
    stack.extend(tasks.into_iter().rev());
}

fn push_list<'v>(stack: &mut Vec<Task<'v>>, elements: Vec<Item<'v>>, pretty: bool) {
    let mut tasks = Vec::with_capacity(elements.len() * 2 + 4);
    if elements.is_empty() {
        tasks.push(Task::Text("[]"));
    } else if pretty {
        tasks.push(Task::Text("[\n"));
        tasks.push(Task::Indent);
        for element in elements {
            tasks.push(Task::Item(element));
            tasks.push(Task::Text(",\n"));
        }
        tasks.push(Task::Dedent);
        tasks.push(Task::Text("]"));
    } else {
        tasks.push(Task::Text("["));
        for (index, element) in elements.into_iter().enumerate() {
            if index > 0 {
                tasks.push(Task::Text(", "));
            }
            tasks.push(Task::Item(element));
        }
        tasks.push(Task::Text("]"));
    }
    push_in_order(stack, tasks);
}

fn push_tuple<'v>(stack: &mut Vec<Task<'v>>, name: &'static str, field: Item<'v>, pretty: bool) {
    let tasks = if pretty {
        vec![
            Task::Text(name),
            Task::Text("(\n"),
            Task::Indent,
            Task::Item(field),
            Task::Text(",\n"),
            Task::Dedent,
            Task::Text(")"),
        ]
    } else {
        vec![
            Task::Text(name),
            Task::Text("("),
            Task::Item(field),
            Task::Text(")"),
        ]
    };
    push_in_order(stack, tasks);
}

fn push_struct<'v>(
    stack: &mut Vec<Task<'v>>,
    name: &'static str,
    fields: Vec<(&'static str, Item<'v>)>,
    pretty: bool,
) {
    let mut tasks = vec![Task::Text(name)];
    if pretty {
        tasks.push(Task::Text(" {\n"));
        tasks.push(Task::Indent);
        for (field, item) in fields {
            tasks.push(Task::Text(field));
            tasks.push(Task::Text(": "));
            tasks.push(Task::Item(item));
            tasks.push(Task::Text(",\n"));
        }
        tasks.push(Task::Dedent);
        tasks.push(Task::Text("}"));
    } else {
        tasks.push(Task::Text(" { "));
        for (index, (field, item)) in fields.into_iter().enumerate() {
            if index > 0 {
                tasks.push(Task::Text(", "));
            }
            tasks.push(Task::Text(field));
            tasks.push(Task::Text(": "));
            tasks.push(Task::Item(item));
        }
        tasks.push(Task::Text(" }"));
    }
    push_in_order(stack, tasks);
}

/// The derived `Debug` layout of each variant, one level at a time.
fn push_value<'v>(stack: &mut Vec<Task<'v>>, value: &'v EvalVal, pretty: bool) {
    use Item::{Leaf, List, Value};
    match value {
        EvalVal::Int(x) => push_tuple(stack, "Int", Leaf(x), pretty),
        EvalVal::Nat(x) => push_tuple(stack, "Nat", Leaf(x), pretty),
        EvalVal::Bytes(x) => push_tuple(stack, "Bytes", Leaf(x), pretty),
        EvalVal::Str(x) => push_tuple(stack, "Str", Leaf(x), pretty),
        EvalVal::BigInt(x) => push_tuple(stack, "BigInt", Leaf(x), pretty),
        EvalVal::Float(x) => push_tuple(stack, "Float", Leaf(x), pretty),
        EvalVal::Float32(x) => push_tuple(stack, "Float32", Leaf(x), pretty),
        EvalVal::Cap(x) => push_tuple(stack, "Cap", Leaf(x), pretty),
        EvalVal::DirectoryCap(x) => push_tuple(stack, "DirectoryCap", Leaf(x), pretty),
        EvalVal::ResourceToken(x) => push_tuple(stack, "ResourceToken", Leaf(x), pretty),
        EvalVal::Ctor { id, args } => push_struct(
            stack,
            "Ctor",
            vec![("id", Leaf(id)), ("args", List(args))],
            pretty,
        ),
        EvalVal::Pair { fst, snd } => push_struct(
            stack,
            "Pair",
            vec![("fst", Value(fst)), ("snd", Value(snd))],
            pretty,
        ),
        EvalVal::Closure {
            body,
            captured,
            code_id,
        } => push_struct(
            stack,
            "Closure",
            vec![
                ("body", Leaf(body)),
                ("captured", List(captured)),
                ("code_id", Leaf(code_id)),
            ],
            pretty,
        ),
        EvalVal::IhClosure {
            rec_field,
            fam,
            level_args,
            params,
            motive,
            methods,
            ih_env,
            field,
            applied,
        } => push_struct(
            stack,
            "IhClosure",
            vec![
                ("rec_field", Value(rec_field)),
                ("fam", Leaf(fam)),
                ("level_args", Leaf(level_args)),
                ("params", Leaf(params)),
                ("motive", Leaf(motive)),
                ("methods", Leaf(methods)),
                ("ih_env", List(ih_env)),
                ("field", Leaf(field)),
                ("applied", List(applied)),
            ],
            pretty,
        ),
        EvalVal::CtorPending { id, args, need } => push_struct(
            stack,
            "CtorPending",
            vec![("id", Leaf(id)), ("args", List(args)), ("need", Leaf(need))],
            pretty,
        ),
        EvalVal::TypeUniverse(level) => push_tuple(stack, "TypeUniverse", Leaf(level), pretty),
        EvalVal::OmegaUniverse(level) => push_tuple(stack, "OmegaUniverse", Leaf(level), pretty),
        EvalVal::PiTy { dom, cod, env } => push_struct(
            stack,
            "PiTy",
            vec![("dom", Value(dom)), ("cod", Leaf(cod)), ("env", List(env))],
            pretty,
        ),
        EvalVal::SigmaTy { dom, cod, env } => push_struct(
            stack,
            "SigmaTy",
            vec![("dom", Value(dom)), ("cod", Leaf(cod)), ("env", List(env))],
            pretty,
        ),
        EvalVal::QuotTy { carrier, relation } => push_struct(
            stack,
            "QuotTy",
            vec![("carrier", Value(carrier)), ("relation", Value(relation))],
            pretty,
        ),
        EvalVal::IndFormerVal { id } => {
            push_struct(stack, "IndFormerVal", vec![("id", Leaf(id))], pretty)
        }
        EvalVal::OpaquePrimType { id, args } => push_struct(
            stack,
            "OpaquePrimType",
            vec![("id", Leaf(id)), ("args", List(args))],
            pretty,
        ),
        EvalVal::IndTypeApp { id, args } => push_struct(
            stack,
            "IndTypeApp",
            vec![("id", Leaf(id)), ("args", List(args))],
            pretty,
        ),
        EvalVal::ReflVal { ty, val } => push_struct(
            stack,
            "ReflVal",
            vec![("ty", Value(ty)), ("val", Value(val))],
            pretty,
        ),
        // Its answer, if it has been read. Printing computes nothing.
        EvalVal::Deferred(x) => match x.answer(false) {
            Some(answer) => push_value(stack, answer, pretty),
            None => stack.push(Task::Text("<not read>")),
        },
        EvalVal::Unknown => stack.push(Task::Text("Unknown")),
        EvalVal::Neutral => stack.push(Task::Text("Neutral")),
        EvalVal::StuckPrim { id, args } => push_struct(
            stack,
            "StuckPrim",
            vec![("id", Leaf(id)), ("args", List(args))],
            pretty,
        ),
        EvalVal::StuckMatch {
            fam,
            methods,
            parts,
        } => push_struct(
            stack,
            "StuckMatch",
            vec![
                ("fam", Leaf(fam)),
                ("methods", Leaf(methods)),
                ("parts", List(parts)),
            ],
            pretty,
        ),
    }
}
