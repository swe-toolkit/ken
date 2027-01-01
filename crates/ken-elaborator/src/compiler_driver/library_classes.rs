//! Classes and their instances in the declaration table
//! (`spec/40-runtime/49-library-artifact-contract.md` sections 2.2, 2.3 and 6).
//!
//! For the kernel a class is a record and an instance is a pair. The table says which
//! declarations are which, how the fields are called and marked, and what each field of an
//! instance may perform. Everything else is read off the checked declarations.
//!
//! For one class and one type there is one instance in a program (`33 §5.5`). A library's
//! body names the instance that it was checked with, so that one has to be the program's.

use std::collections::{BTreeMap, BTreeSet};

use ken_kernel::subst::weaken;
use ken_kernel::{Context, GlobalId, Term};

use super::library_effects::{
    labels, mentions, put_labels, read_labels, row, DeclarationTable, DeclaredFact, Labels, Refused,
};
use crate::ast::DefKeyword;
use crate::checked_core::{CanonicalCursor, CanonicalSink, StableSymbol};
use crate::classes::{
    ClassInfo, ClassKind, FieldRelease, InstanceConstraintInfo, InstanceHeadKey, InstanceInfo,
};
use crate::elab::{instance_head_key, named_field_telescope, rtype_head_name};
use crate::error::Span;
use crate::resolve::RType;
use crate::saved_export::{is_own, DeclaredNames};
use crate::ElabEnv;

/// Everything of the library that its saved exports hold, by the saved symbols.
pub(super) type Contained = BTreeMap<StableSymbol, GlobalId>;

/// The content of an entry of the kind `class`: the fields in their order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeclaredClass {
    pub fields: Vec<DeclaredField>,
}

/// A field with the mark that the source gives it and what a read of it releases
/// (`33 §5.2`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeclaredField {
    pub name: String,
    pub mark: Option<DefKeyword>,
    /// None if it is a label of its own, which the program forms from the names.
    pub releases: Option<Labels>,
}

/// The content of an entry of the kind `instance`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeclaredInstance {
    /// How many arguments of its type are parameters of its head. The premises follow.
    pub parameters: usize,
    pub head: InstanceHead,
    /// What each field may perform, in the order of the class.
    pub rows: Vec<Labels>,
}

/// The name by which a program imports the instance with this symbol, which is of one of
/// `classes`. The symbol has the full name of the class and that of the type, or the type
/// itself if it is no declaration; the source names an instance after the last part of each
/// (`33 §5.3`). Both can hold `_instance_` themselves, so the first one need not end the
/// class: the longest name among `classes` that fits does.
pub(super) fn instance_name<'c>(
    symbol: &StableSymbol,
    classes: impl IntoIterator<Item = &'c str>,
) -> Option<String> {
    let last = |name: &str| name.rsplit('.').next().unwrap_or(name).to_string();
    let path = symbol.components.get(1..)?.join(".");
    let split = classes.into_iter().filter_map(|class| {
        let head = path.strip_prefix(class)?.strip_prefix("_instance_")?;
        Some((class, head))
    });
    let (class, head) = split.max_by_key(|(class, _)| class.len())?;
    let head = match head.starts_with('(') {
        true => head.to_string(),
        false => last(head),
    };
    Some(format!("{}_instance_{head}", last(class)))
}

/// For which type an instance is, as far as its checked type does not say it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InstanceHead {
    /// The checked type says it.
    Stated,
    /// For every one. The search for an instance compares the name of the parameter.
    Parameter(String),
    /// The class has no parameter, so the checked type is the same for each.
    Unstated,
}

impl DeclaredClass {
    /// As the source states it, or None for a declaration that is no class.
    pub(super) fn of(env: &ElabEnv, id: GlobalId) -> Result<Option<Self>, String> {
        let Some(class) = env.class_env.class_by_id(id) else {
            return Ok(None);
        };
        let field = |(i, name): (usize, &String)| {
            Ok(DeclaredField {
                name: name.clone(),
                mark: class.field_purities[i],
                releases: match &class.field_releases[i] {
                    FieldRelease::Row(row) => Some(labels(Some(row))?),
                    FieldRelease::OwnLabel => None,
                },
            })
        };
        let names = class.projection.field_names.iter().enumerate();
        let fields = names.map(field).collect::<Result<_, String>>()?;
        Ok(Some(Self { fields }))
    }

    pub(super) fn encode(&self) -> Vec<u8> {
        let mut out = CanonicalSink::new();
        out.seq_len(self.fields.len());
        for DeclaredField {
            name,
            mark,
            releases,
        } in &self.fields
        {
            out.str(name);
            out.u64(match mark {
                None => 0,
                Some(DefKeyword::Const) => 1,
                Some(DefKeyword::Fn) => 2,
                Some(DefKeyword::Proc) => 3,
            });
            match releases {
                Some(labels) => {
                    out.u64(0);
                    put_labels(&mut out, labels);
                }
                None => out.u64(1),
            }
        }
        out.finish()
    }

    pub(super) fn read(cursor: &mut CanonicalCursor<'_>) -> Result<Self, String> {
        let field = |cursor: &mut CanonicalCursor<'_>| {
            let name = cursor.read_str()?;
            let mark = match cursor.read_u64()? {
                0 => None,
                1 => Some(DefKeyword::Const),
                2 => Some(DefKeyword::Fn),
                3 => Some(DefKeyword::Proc),
                other => return Err(format!("{other} is no mark of a field")),
            };
            let releases = match cursor.read_u64()? {
                0 => Some(read_labels(cursor)?),
                1 => None,
                other => return Err(format!("{other} is no release of a field")),
            };
            Ok(DeclaredField {
                name,
                mark,
                releases,
            })
        };
        let fields = (0..cursor.read_count()?).map(|_| field(cursor));
        let fields = fields.collect::<Result<Vec<_>, String>>()?;
        let names = fields.iter().map(|field| &field.name);
        if names.collect::<BTreeSet<_>>().len() != fields.len() {
            return Err("two fields have one name".to_string());
        }
        Ok(Self { fields })
    }

    /// The class that `id` is with these fields.
    pub(super) fn info(&self, env: &ElabEnv, id: GlobalId) -> Result<ClassInfo, String> {
        let telescope = named_field_telescope(&env.env, id, env.class_env.record_nil_id);
        let (param_kind, sort, field_types) = telescope.ok_or("it is no class")?;
        if field_types.len() != self.fields.len() {
            return Err("it has another number of fields".to_string());
        }
        let release = |field: &DeclaredField| match &field.releases {
            Some(labels) => FieldRelease::Row(row(labels)),
            None => FieldRelease::OwnLabel,
        };
        Ok(ClassInfo {
            // Every reader asks only whether there is one.
            param: param_kind.is_some().then(|| "a".to_string()),
            param_kind,
            field_names: self.fields.iter().map(|f| f.name.clone()).collect(),
            field_types,
            field_purities: self.fields.iter().map(|f| f.mark).collect(),
            field_releases: self.fields.iter().map(release).collect(),
            type_id: id,
            kind: if matches!(sort, Term::Omega(_)) {
                ClassKind::Property
            } else {
                ClassKind::Structure
            },
            module_id: env.class_env.current_module,
        })
    }
}

/// The class that a type is, and what it is applied to.
fn class_of<'t>(env: &ElabEnv, ty: &'t Term) -> Option<(GlobalId, Option<&'t Term>)> {
    let (head, argument) = match ty {
        Term::App(head, argument) => (&**head, Some(&**argument)),
        head => (head, None),
    };
    let Term::Const { id, .. } = head else {
        return None;
    };
    let class = env.class_env.class_by_id(*id)?;
    (class.projection.head_param.is_some() == argument.is_some()).then_some((*id, argument))
}

/// `term`, which stands under `binders` that it does not mention, without them.
fn lowered(term: &Term, binders: usize) -> Option<Term> {
    let free = (0..binders).all(|binder| !mentions(term, binder));
    free.then(|| weaken(term, -(binders as i64)))
}

/// The type of an instance: `Π parameters. Π premises. C head`.
struct InstanceType {
    parameters: Context,
    /// Under the parameters: the class of each and what it is applied to.
    premises: Vec<(GlobalId, Option<Term>)>,
    class: GlobalId,
    /// Under the parameters. None if the class has none.
    head: Option<Term>,
}

impl InstanceType {
    /// The first `parameters` arguments can be dictionaries too, so the type alone does
    /// not say where the premises begin.
    fn of(env: &ElabEnv, id: GlobalId, parameters: usize) -> Result<Self, String> {
        let no_instance = || "it is no instance of a class".to_string();
        env.env.transparent_body(id).ok_or_else(no_instance)?;
        let (levels, mut ty) = env.env.const_type(id).ok_or_else(no_instance)?;
        if !levels.is_empty() {
            return Err(no_instance());
        }
        let mut context = Context::new();
        let mut premises = Vec::new();
        while let Term::Pi(domain, rest) = ty {
            if context.len() < parameters {
                context.push(*domain);
            } else {
                let (class, head) = class_of(env, &domain).ok_or_else(no_instance)?;
                let head = head.map(|head| lowered(head, premises.len()).ok_or_else(no_instance));
                premises.push((class, head.transpose()?));
            }
            ty = *rest;
        }
        if context.len() < parameters {
            return Err("its type takes fewer arguments than it has parameters".to_string());
        }
        let (class, head) = class_of(env, &ty).ok_or_else(no_instance)?;
        let head = head.map(|head| {
            let lowered = lowered(head, premises.len());
            lowered.ok_or_else(|| "its head is a premise".to_string())
        });
        Ok(Self {
            parameters: context,
            premises,
            class,
            head: head.transpose()?,
        })
    }
}

impl DeclaredInstance {
    /// As the source states it, or None for a declaration that is no instance.
    pub(super) fn of(env: &ElabEnv, id: GlobalId) -> Result<Option<Self>, String> {
        let Some(info) = env.class_env.instance_by_id(id) else {
            return Ok(None);
        };
        let class = env.class_env.class_by_id(info.class_id);
        let class = class.ok_or("its class is unknown")?.projection;
        // A derived instance has no rows, and its fields are proofs.
        let row = |field| labels(info.field_effect_rows.get(field));
        Ok(Some(Self {
            parameters: info.head_param_count,
            head: match &info.head_type {
                _ if class.head_param.is_none() => InstanceHead::Unstated,
                Some(RType::RVarTy(_, name, _)) => InstanceHead::Parameter(name.clone()),
                _ => InstanceHead::Stated,
            },
            rows: (0..class.field_names.len())
                .map(row)
                .collect::<Result<_, _>>()?,
        }))
    }

    pub(super) fn encode(&self) -> Vec<u8> {
        let mut out = CanonicalSink::new();
        out.seq_len(self.parameters);
        match &self.head {
            InstanceHead::Stated => out.u64(0),
            InstanceHead::Parameter(name) => {
                out.u64(1);
                out.str(name);
            }
            InstanceHead::Unstated => out.u64(2),
        }
        out.seq_len(self.rows.len());
        self.rows.iter().for_each(|row| put_labels(&mut out, row));
        out.finish()
    }

    pub(super) fn read(cursor: &mut CanonicalCursor<'_>) -> Result<Self, String> {
        let parameters = cursor.read_len()?;
        let head = match cursor.read_u64()? {
            0 => InstanceHead::Stated,
            1 => InstanceHead::Parameter(cursor.read_str()?),
            2 => InstanceHead::Unstated,
            other => return Err(format!("{other} is no head of an instance")),
        };
        let rows = (0..cursor.read_count()?).map(|_| read_labels(cursor));
        Ok(Self {
            parameters,
            head,
            rows: rows.collect::<Result<_, _>>()?,
        })
    }

    /// Whether `id` can be this instance. Its rows are held against its body elsewhere.
    pub(super) fn check(&self, env: &ElabEnv, id: GlobalId) -> Result<(), String> {
        let ty = InstanceType::of(env, id, self.parameters)?;
        let fits = match (&self.head, &ty.head) {
            (InstanceHead::Stated, Some(head)) => !matches!(head, Term::Var(_)),
            (InstanceHead::Parameter(_), Some(head)) => matches!(head, Term::Var(_)),
            (InstanceHead::Unstated, head) => head.is_none(),
            (InstanceHead::Stated | InstanceHead::Parameter(_), None) => false,
        };
        if !fits {
            return Err("its type has a head of another kind".to_string());
        }
        let class = env.class_env.class_by_id(ty.class);
        let class = class.expect("the type of an instance names a class");
        if self.rows.len() != class.projection.field_names.len() {
            return Err("it has effects for another number of fields".to_string());
        }
        Ok(())
    }

    /// The instance `id` of `package`, and where the search looks for it. None if no
    /// search can find it: an instance of a class without a parameter, or with such a
    /// premise, has a head that its checked type does not show.
    fn info(
        &self,
        env: &ElabEnv,
        names: &DeclaredNames,
        id: GlobalId,
        package: &str,
    ) -> Option<((GlobalId, InstanceHeadKey), InstanceInfo)> {
        let ty = InstanceType::of(env, id, self.parameters).ok()?;
        let head = ty.head?;
        let pattern = |term: &Term| self.pattern(names, term);
        let class_name = |class: GlobalId| {
            let class = env.class_env.class_by_id(class);
            class.map_or(String::new(), |class| class.projection.owner_name.into())
        };
        let premise = |(class, head): (GlobalId, Option<Term>)| {
            let head = head?;
            Some(InstanceConstraintInfo {
                class_name: class_name(class),
                class_id: class,
                head_type: pattern(&head),
                core_type: Term::app(Term::const_(class, Vec::new()), head.clone()),
                head_core: head,
            })
        };
        let head_type = pattern(&head);
        let key = instance_head_key(&env.env, &ty.parameters, &head_type, &head);
        let info = InstanceInfo {
            instance_id: id,
            class_name: class_name(ty.class),
            class_id: ty.class,
            field_effect_rows: self.rows.iter().map(row).collect(),
            module_id: env.class_env.current_module,
            head_param_count: ty.parameters.len(),
            head_type: Some(head_type),
            constraints: ty
                .premises
                .into_iter()
                .map(premise)
                .collect::<Option<_>>()?,
            defining_package: package.to_string(),
            declaration_span: Span::zero(),
        };
        Some(((ty.class, key), info))
    }

    /// The head as the search compares it. It goes through applications, names and
    /// parameters, and fits nothing at any other type.
    fn pattern(&self, names: &DeclaredNames, term: &Term) -> RType {
        let span = Span::zero();
        match term {
            Term::Var(index) => {
                let name = match &self.head {
                    InstanceHead::Parameter(name) => name.clone(),
                    InstanceHead::Stated | InstanceHead::Unstated => format!("a{index}"),
                };
                RType::RVarTy(*index, name, span)
            }
            Term::Const { id, .. } | Term::IndFormer { id, .. } => {
                let symbol = names.symbol(*id).ok();
                let name = symbol.and_then(|symbol| symbol.components.last());
                RType::RCheckedGlobal {
                    name: name.cloned().unwrap_or_default(),
                    id: *id,
                    span,
                }
            }
            Term::App(callee, argument) => {
                let [callee, argument] = [callee, argument].map(|t| self.pattern(names, t));
                RType::RApp(Box::new(callee), Box::new(argument), span)
            }
            Term::Type(_)
            | Term::Omega(_)
            | Term::IntLit(_)
            | Term::Constructor { .. }
            | Term::Pi(..)
            | Term::Lam(..)
            | Term::Let { .. }
            | Term::Sigma(..)
            | Term::Pair(..)
            | Term::Proj1(_)
            | Term::Proj2(_)
            | Term::Ascript(..)
            | Term::Absurd(..)
            | Term::Eq(..)
            | Term::Refl(_)
            | Term::J(..)
            | Term::Cast(..)
            | Term::Quot(..)
            | Term::QuotClass(_)
            | Term::QuotElim { .. }
            | Term::Trunc(_)
            | Term::TruncProj(_)
            | Term::Elim { .. } => RType::RUniv(None, span),
        }
    }
}

/// The entries of the kinds `class` and `instance`: one for each class and each instance
/// that `contained` holds, whatever is public.
pub(super) fn library_classes(
    env: &ElabEnv,
    contained: &Contained,
) -> Result<DeclarationTable, Refused> {
    let mut table = Vec::new();
    for (symbol, id) in contained {
        let refused = |reason| (symbol.clone(), reason);
        if let Some(class) = DeclaredClass::of(env, *id).map_err(refused)? {
            table.push((symbol.clone(), DeclaredFact::Class(class)));
        }
        let instance = DeclaredInstance::of(env, *id);
        if let Some(instance) = instance.map_err(refused)? {
            table.push((symbol.clone(), DeclaredFact::Instance(instance)));
        }
    }
    Ok(table)
}

/// The instances of `table` by identity.
pub(super) fn stated_instances(
    contained: &Contained,
    table: &DeclarationTable,
) -> BTreeSet<GlobalId> {
    let instances = table
        .iter()
        .filter(|(_, fact)| matches!(fact, DeclaredFact::Instance(_)));
    let ids = instances.filter_map(|(symbol, _)| contained.get(symbol));
    ids.copied().collect()
}

/// Give a program the classes of a library that it does not have. It comes before every
/// other check of step 4: a type is looked at as a class or not in many of them. `name`
/// is the class's one in a build from source.
pub(super) fn register_classes(
    env: &mut ElabEnv,
    contained: &Contained,
    records: &[(StableSymbol, Vec<String>)],
    table: &DeclarationTable,
    name: impl Fn(&StableSymbol) -> String,
) -> Result<(), Refused> {
    for (symbol, fact) in table {
        let DeclaredFact::Class(class) = fact else {
            continue;
        };
        let refused = |reason: String| (symbol.clone(), reason);
        if records.iter().any(|(record, _)| record == symbol) {
            return Err(refused(
                "it is a class and stands in the field table".to_string(),
            ));
        }
        let id = contained.get(symbol).filter(|_| is_own(symbol));
        let id = *id.ok_or_else(|| refused("no export of the library holds it".to_string()))?;
        let info = class.info(env, id).map_err(refused)?;
        // One that was there is compared with the others that were.
        if env.class_env.projection_by_type_id(id).is_none() {
            env.class_env.register_class(name(symbol), info);
        }
    }
    Ok(())
}

/// Two instances of one class for one type: that of the library, and the present one.
pub(super) struct Overlap {
    pub(super) class: String,
    pub(super) head: String,
    pub(super) symbol: StableSymbol,
    pub(super) present: GlobalId,
}

/// Give a program the instances of a library that it does not have. `package` is the path
/// of the module that declares each. If the class is a proposition, the present instance
/// stays: all are equal.
pub(super) fn register_instances(
    env: &mut ElabEnv,
    names: &DeclaredNames,
    contained: &Contained,
    table: &DeclarationTable,
    package: impl Fn(&StableSymbol) -> String,
) -> Result<(), Overlap> {
    for (symbol, fact) in table {
        let DeclaredFact::Instance(instance) = fact else {
            continue;
        };
        let id = contained[symbol];
        if env.class_env.instance_by_id(id).is_some() {
            continue;
        }
        let package = package(symbol);
        let Some((key, info)) = instance.info(env, names, id, &package) else {
            continue;
        };
        let class = env.class_env.class_by_id(key.0);
        let class = class.expect("the type of an instance names a class");
        let head = info
            .head_type
            .as_ref()
            .map_or(String::new(), rtype_head_name);
        if let Some(present) = env.class_env.instances_by_id.get(&key) {
            if *class.kind == ClassKind::Structure {
                return Err(Overlap {
                    class: info.class_name,
                    head,
                    symbol: symbol.clone(),
                    present: present.instance_id,
                });
            }
            continue;
        }
        let classes = &mut env.class_env;
        let by_name = classes.instances.entry((info.class_name.clone(), head));
        by_name.or_insert_with(|| info.clone());
        classes.instances_by_id.insert(key, info);
    }
    Ok(())
}
