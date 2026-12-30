//! Which types cross the boundary of a library, and what stands for them in its
//! companion (`spec/40-runtime/49-library-artifact-contract.md` sections 3.1 and 4.1).
//!
//! The library and the program that calls it both derive this from the checked
//! declarations. The type's string binds the order of a family's constructors, their
//! names and the types of their fields, because it covers the payload of every
//! declaration that the family reaches.

use std::collections::{BTreeMap, BTreeSet};

use ken_kernel::inductive::{iota_reduct_in, peel_app};
use ken_kernel::subst::{subst0, subst_levels};
use ken_kernel::{whnf, Context, Decl, GlobalId, Term};
use ken_runtime::{LibraryCarrier, LibraryExportShape, LibraryType};
use sha2::{Digest, Sha256};

use super::native_library::hex;
use crate::checked_core::{CanonicalSink, StableSymbol};
use crate::omega_erasure::{has_free_var, is_omega_classified};
use crate::saved_export::{collect_heads, uses, DeclaredNames, SavedExportError};
use crate::ElabEnv;

const SHAPE_KIND: &str = "KenLibraryTypeShape";
const SHAPE_VERSION: u64 = 0;

/// The function that an admitted export is.
#[derive(Clone, Debug)]
pub(super) struct ExportType {
    pub(super) shape: LibraryExportShape,
    /// The checked type of each argument, under the arguments before it.
    pub(super) arguments: Vec<Term>,
    /// Under all arguments.
    pub(super) result: Term,
}

impl ExportType {
    /// `λx1 .. xn. body`, which stands under the arguments.
    pub(super) fn function(&self, body: Term) -> Term {
        let arguments = self.arguments.iter().rev();
        arguments.fold(body, |body, ty| Term::lam(ty.clone(), body))
    }

    pub(super) fn function_type(&self) -> Term {
        let arguments = self.arguments.iter().rev();
        arguments.fold(self.result.clone(), |result, ty| Term::pi(ty.clone(), result))
    }
}

/// The admitted shape of a checked type, or why there is none. A type is known by its
/// identity, so an alias of `Int` is `Int` and another type of that spelling is not.
pub(super) fn export_type(
    env: &ElabEnv,
    names: &DeclaredNames,
    ty: &Term,
) -> Result<ExportType, String> {
    let mut admission = Admission::new(env, names);
    let mut context = Context::new();
    let (mut arguments, mut shapes) = (Vec::new(), Vec::new());
    // A result stays as it is written: unfolded, a class looks like a pair.
    let mut ty = ty.clone();
    while let Term::Pi(domain, codomain) = whnf(&env.env, &context, &ty) {
        let position = arguments.len() + 1;
        let kind = whnf(&env.env, &context, &domain);
        if matches!(kind, Term::Type(_) | Term::Omega(_)) {
            return Err(format!("it is polymorphic: argument {position} is a type"));
        }
        let shape = admission.part(&context, 0, &domain);
        shapes.push(shape.map_err(|reason| format!("argument {position} {reason}"))?);
        context.push((*domain).clone());
        arguments.push(*domain);
        ty = *codomain;
    }
    if arguments.is_empty() {
        return Err("it takes no argument".to_string());
    }
    let result = admission.part(&context, 0, &ty);
    let result = result.map_err(|reason| format!("its result {reason}"))?;
    let crossing = |shape: &Shape| shape.crossing(env, names).map_err(|e| e.to_string());
    let shape = LibraryExportShape {
        arguments: shapes.iter().map(crossing).collect::<Result<_, _>>()?,
        result: crossing(&result)?,
    };
    Ok(ExportType {
        shape,
        arguments,
        result: ty,
    })
}

/// Where a class stands in the type of an export, for a message. A program that imports a
/// library has neither its classes nor their instances.
pub(super) fn class_in_type(env: &ElabEnv, ty: &Term) -> Option<String> {
    let mut context = Context::new();
    let mut ty = ty.clone();
    while let Term::Pi(domain, codomain) = whnf(&env.env, &context, &ty) {
        if holds_class(env, &domain) {
            let position = context.len() + 1;
            return Some(format!("argument {position} is or holds a class"));
        }
        context.push(*domain);
        ty = *codomain;
    }
    holds_class(env, &ty).then(|| "its result is or holds a class".to_string())
}

/// Why the type `id` is no export, if it is or holds a class.
pub(super) fn class_in_exported_type(env: &ElabEnv, id: GlobalId) -> Option<&'static str> {
    if env.class_env.class_by_id(id).is_some() {
        Some("it is a class")
    } else {
        reaches_class(env, BTreeSet::from([id])).then_some("it holds a class")
    }
}

fn holds_class(env: &ElabEnv, ty: &Term) -> bool {
    let mut open = BTreeSet::new();
    collect_heads(&env.env, ty, &mut open);
    reaches_class(env, open)
}

/// Whether a class is in `open` or in a type that one of them reaches. A function that a
/// type mentions, in an index or in a proposition, may use a class in its body.
fn reaches_class(env: &ElabEnv, mut open: BTreeSet<GlobalId>) -> bool {
    let mut seen = BTreeSet::new();
    while let Some(id) = open.pop_first() {
        if !seen.insert(id) {
            continue;
        }
        if env.class_env.class_by_id(id).is_some() {
            return true;
        }
        if is_type(env, id) {
            open.extend(uses(&env.env, id, false));
        }
    }
    false
}

/// The declarations that the types of `exports` reach (section 2.3), by their saved
/// symbols. It starts from each type as its declaration has it, so a name for the whole
/// type of a function is among them. An export that is a type itself is reached.
pub(super) fn reached_from_types(
    env: &ElabEnv,
    names: &DeclaredNames,
    exports: impl IntoIterator<Item = GlobalId>,
) -> Result<BTreeMap<StableSymbol, GlobalId>, SavedExportError> {
    let mut heads = BTreeSet::new();
    for export in exports {
        if is_type(env, export) {
            heads.insert(export);
            continue;
        }
        let ty = env.env.const_type(export).map(|(_, ty)| ty);
        let ty = ty.expect("an export is a declaration");
        collect_heads(&env.env, &ty, &mut heads);
    }
    let reached = names.reached(&env.env, heads)?.into_iter();
    Ok(reached.map(|(symbol, (id, _))| (symbol, id)).collect())
}

/// What of a type its string says.
enum Shape {
    Named(&'static str),
    /// A pair whose second part is no proof. The first part is `None` if it is one.
    Pair(Option<Box<Shape>>, Box<Shape>),
    /// A data family and its parameters, `None` for a parameter that is a value.
    Data(GlobalId, Vec<Option<Shape>>),
    /// A type parameter of the family whose field is being checked.
    Parameter,
}

impl Shape {
    fn crossing(
        &self,
        env: &ElabEnv,
        names: &DeclaredNames,
    ) -> Result<LibraryType, SavedExportError> {
        let (name, carrier) = match self {
            Self::Named("Bool") => ("Bool".to_string(), LibraryCarrier::Bool),
            Self::Named(name @ ("String" | "Bytes")) => (name.to_string(), LibraryCarrier::Word),
            Self::Named(name) => (name.to_string(), LibraryCarrier::Int),
            _ => (self.digest(env, names)?, LibraryCarrier::Word),
        };
        Ok(LibraryType { name, carrier })
    }

    fn digest(&self, env: &ElabEnv, names: &DeclaredNames) -> Result<String, SavedExportError> {
        let mut out = CanonicalSink::new();
        out.str(SHAPE_KIND);
        out.u64(SHAPE_VERSION);
        self.encode(names, &mut out)?;
        let mut families = BTreeSet::new();
        self.families(&mut families);
        let reached = names.reached(&env.env, families)?;
        out.seq_len(reached.len());
        for (symbol, (_, payload)) in &reached {
            symbol.encode(&mut out);
            out.raw(&Sha256::digest(payload));
        }
        Ok(format!("data:{}", hex(&Sha256::digest(out.finish()))))
    }

    fn encode(
        &self,
        names: &DeclaredNames,
        out: &mut CanonicalSink,
    ) -> Result<(), SavedExportError> {
        match self {
            Self::Named(name) => {
                out.str("prim");
                out.str(name);
            }
            Self::Pair(first, second) => {
                out.str("pair");
                match first {
                    Some(first) => {
                        out.str("value");
                        first.encode(names, out)?;
                    }
                    None => out.str("proof"),
                }
                out.str("value");
                second.encode(names, out)?;
            }
            Self::Data(family, parameters) => {
                out.str("data");
                names.symbol(*family)?.encode(out);
                out.seq_len(parameters.len());
                for parameter in parameters {
                    match parameter {
                        Some(shape) => {
                            out.str("type");
                            shape.encode(names, out)?;
                        }
                        None => out.str("value"),
                    }
                }
            }
            Self::Parameter => unreachable!("an export has no type parameter"),
        }
        Ok(())
    }

    fn families(&self, found: &mut BTreeSet<GlobalId>) {
        match self {
            Self::Named(_) | Self::Parameter => {}
            Self::Pair(first, second) => {
                first.iter().for_each(|first| first.families(found));
                second.families(found);
            }
            Self::Data(family, parameters) => {
                found.insert(*family);
                let parameters = parameters.iter().flatten();
                parameters.for_each(|parameter| parameter.families(found));
            }
        }
    }
}

/// A type is admitted, or it is refused with what follows the subject of a sentence.
type Admitted<T = Shape> = Result<T, String>;

struct Admission<'e> {
    env: &'e ElabEnv,
    names: &'e DeclaredNames,
    /// The families that were checked, or are being checked further out.
    checked: BTreeSet<GlobalId>,
}

impl<'e> Admission<'e> {
    fn new(env: &'e ElabEnv, names: &'e DeclaredNames) -> Self {
        Self {
            env,
            names,
            checked: BTreeSet::new(),
        }
    }

    fn is_proof(&self, context: &Context, ty: &Term) -> Admitted<bool> {
        is_omega_classified(&self.env.env, context, ty)
            .map_err(|error| format!("has a type that the kernel cannot classify: {error}"))
    }

    /// A type that may be that of a proof, which alone has no form.
    fn part(&mut self, context: &Context, parameters: usize, ty: &Term) -> Admitted {
        if self.is_proof(context, ty)? {
            return Err("is a proof".to_string());
        }
        self.shape(context, parameters, ty)
    }

    fn named(&self, head: &Term) -> Option<&'static str> {
        let numbers = &self.env.numeric_env;
        let (Term::Const { id, .. } | Term::IndFormer { id, .. }) = head else {
            return None;
        };
        [
            ("Int", numbers.int_id),
            ("Bool", numbers.bool_id),
            ("String", self.env.bytes_env.string_id),
            ("Bytes", self.env.bytes_env.bytes_id),
            ("UInt8", numbers.uint8_id),
            ("UInt16", numbers.uint16_id),
            ("UInt32", numbers.uint32_id),
            ("UInt64", numbers.uint64_id),
        ]
        .into_iter()
        .find_map(|(name, named)| (named == *id).then_some(name))
    }

    /// The first line of the table in section 4.1 that fits, before each step of
    /// unfolding: a class is a pair one step later, but it is stored under names of
    /// its own. The outermost `parameters` variables are those of the family whose
    /// field has this type.
    fn shape(&mut self, context: &Context, parameters: usize, ty: &Term) -> Admitted {
        let mut ty = ty.clone();
        // Whether only bare names were unfolded. The native build finds a pair behind
        // no other name: an applied one may be a class.
        let mut bare = true;
        loop {
            let (head, arguments) = peel_app(&ty);
            if let Some(name) = self.named(&head) {
                return Ok(Shape::Named(name));
            }
            match &head {
                Term::Const { id, .. } if self.env.class_env.class_by_id(*id).is_some() => {
                    return Err("is a class".to_string());
                }
                Term::IndFormer { id, .. } if *id == self.env.prelude_env.runtime_roles.exit_code_type => {
                    return Err("is the exit code of a program".to_string());
                }
                Term::IndFormer { id, .. } => {
                    return self.data(context, parameters, *id, &arguments);
                }
                Term::Sigma(first, second) => {
                    let mut inner = context.clone();
                    inner.push((**first).clone());
                    if self.is_proof(&inner, second)? {
                        return self.part(context, parameters, first);
                    }
                    if !bare {
                        return Err("is a pair behind a name with arguments".to_string());
                    }
                    let first = if self.is_proof(context, first)? {
                        None
                    } else {
                        Some(Box::new(self.shape(context, parameters, first)?))
                    };
                    let second = self.shape(&inner, parameters, second)?;
                    return Ok(Shape::Pair(first, Box::new(second)));
                }
                Term::Var(index)
                    if arguments.is_empty() && context.len() - 1 - index < parameters =>
                {
                    return Ok(Shape::Parameter);
                }
                Term::Pi(..) => return Err("is a function".to_string()),
                Term::Type(_) | Term::Omega(_) => return Err("is a type".to_string()),
                _ => {}
            }
            bare &= matches!(head, Term::Const { .. }) && arguments.is_empty();
            match self.step(context, &ty) {
                Some(next) => ty = next,
                None => return Err(self.no_form(parameters, &ty)),
            }
        }
    }

    fn no_form(&self, parameters: usize, ty: &Term) -> String {
        match peel_app(ty).0 {
            Term::Const { id, .. } => match self.names.symbol(id) {
                Ok(symbol) => format!(
                    "is of type {}, which does not cross the boundary of a library",
                    symbol.components.last().map_or("", String::as_str)
                ),
                Err(_) => "has a type that does not cross the boundary of a library".to_string(),
            },
            _ if parameters == 0 && has_free_var(ty, 0) => {
                "has a type that depends on an earlier argument".to_string()
            }
            _ => "has a type that does not cross the boundary of a library".to_string(),
        }
    }

    /// One step at the head of a type, or `None` if it takes none. A step that this
    /// does not know could pass a class, so it takes none either.
    fn step(&self, context: &Context, ty: &Term) -> Option<Term> {
        let env = &self.env.env;
        let (head, mut arguments) = peel_app(ty);
        let reduct = match head {
            Term::Ascript(term, _) => *term,
            Term::Let { val, body, .. } => subst0(&body, &val),
            Term::Lam(_, body) if !arguments.is_empty() => subst0(&body, &arguments.remove(0)),
            Term::Const { id, level_args } => {
                let (parameters, body) = env.transparent_body(id)?;
                subst_levels(&body, &parameters, &level_args)
            }
            Term::Proj1(pair) => match whnf(env, context, &pair) {
                Term::Pair(first, _) => *first,
                _ => return None,
            },
            Term::Proj2(pair) => match whnf(env, context, &pair) {
                Term::Pair(_, second) => *second,
                _ => return None,
            },
            Term::Elim {
                fam,
                level_args,
                params,
                motive,
                methods,
                scrut,
                ..
            } => {
                let (constructor, fields) = peel_app(&whnf(env, context, &scrut));
                let Term::Constructor { id, .. } = constructor else {
                    return None;
                };
                let family = env.inductive(fam)?;
                let place = family.constructors.iter().position(|c| c.id == id)?;
                iota_reduct_in(
                    env,
                    context,
                    family,
                    place,
                    &level_args,
                    &params,
                    &motive,
                    &methods,
                    &fields,
                )
                .ok()?
            }
            _ => return None,
        };
        Some(arguments.into_iter().fold(reduct, Term::app))
    }

    fn data(
        &mut self,
        context: &Context,
        parameters: usize,
        id: GlobalId,
        arguments: &[Term],
    ) -> Admitted {
        let env = self.env;
        let family = env.env.inductive(id).ok_or("is of no declared family")?;
        if arguments.len() != family.params.len() + family.indices.len() {
            return Err("is a type former without all its arguments".to_string());
        }
        let kinds = self.family(id)?;
        let mut shapes = Vec::with_capacity(kinds.len());
        for (is_type, argument) in kinds.into_iter().zip(arguments) {
            let shape = is_type.then(|| self.shape(context, parameters, argument));
            let shape = shape.transpose();
            shapes.push(shape.map_err(|reason| {
                format!("is of {}, a parameter of which {reason}", self.name(id))
            })?);
        }
        Ok(Shape::Data(id, shapes))
    }

    fn name(&self, id: GlobalId) -> String {
        let symbol = self.names.symbol(id).ok();
        let name = symbol.and_then(|symbol| symbol.components.last().cloned());
        name.unwrap_or_else(|| id.to_string())
    }

    /// Whether each parameter of a family is a type, if every field of its
    /// constructors is admitted or a proof.
    fn family(&mut self, id: GlobalId) -> Admitted<Vec<bool>> {
        let env = self.env;
        let family = env.env.inductive(id).ok_or("is of no declared family")?;
        let mut outer = Context::new();
        let mut kinds = Vec::with_capacity(family.params.len());
        for parameter in &family.params {
            let kind = whnf(&env.env, &outer, parameter);
            kinds.push(matches!(kind, Term::Type(_)));
            if !matches!(kind, Term::Type(_)) && ends_in_sort(env, &outer, &kind) {
                let name = self.name(id);
                return Err(format!("is of {name}, a parameter of which is no plain type"));
            }
            outer.push(parameter.clone());
        }
        if !self.checked.insert(id) {
            return Ok(kinds);
        }
        for constructor in &family.constructors {
            let mut context = outer.clone();
            for (place, field) in constructor.args.iter().enumerate() {
                if !self.is_proof(&context, field)? {
                    let shape = self.shape(&context, family.params.len(), field);
                    shape.map_err(|reason| {
                        format!(
                            "is of {}, whose {} has a field {} that {reason}",
                            self.name(id),
                            self.name(constructor.id),
                            place + 1
                        )
                    })?;
                }
                context.push(field.clone());
            }
        }
        Ok(kinds)
    }
}

fn ends_in_sort(env: &ElabEnv, context: &Context, kind: &Term) -> bool {
    let mut context = context.clone();
    let mut kind = kind.clone();
    loop {
        match kind {
            Term::Type(_) | Term::Omega(_) => return true,
            Term::Pi(domain, codomain) => {
                context.push(*domain);
                kind = whnf(&env.env, &context, &codomain);
            }
            _ => return false,
        }
    }
}

/// Whether `id` is a type, or gives one for its parameters. It may be a class.
pub(super) fn is_type(env: &ElabEnv, id: GlobalId) -> bool {
    let empty = Context::new();
    let kind = env.env.const_type(id).map(|(_, kind)| kind);
    let is_kind = |kind: Term| ends_in_sort(env, &empty, &whnf(&env.env, &empty, &kind));
    env.env.inductive(id).is_some() || kind.is_some_and(is_kind)
}

/// A type that a definition with a body gives, such as a record.
pub(super) fn is_type_definition(env: &ElabEnv, id: GlobalId) -> bool {
    matches!(env.env.lookup(id), Some(Decl::Transparent { .. })) && is_type(env, id)
}
