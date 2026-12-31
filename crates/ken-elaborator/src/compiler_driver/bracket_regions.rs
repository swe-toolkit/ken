//! Compiler-owned bracket roles on the normalized checked Term, before erasure.
//! No source occurrence, host operation, or Runtime expression selects a region.

use std::collections::BTreeMap;

use ken_kernel::{GlobalId, Term};

use crate::checked_core::StableSymbol;
use crate::prelude::PreludeEnv;

use super::{term_application_spine_exact, CompilerDriverError};

/// Paths address children in one normalized declaration, not runtime values.
/// The Ok resource binder is the region key. The current linear bind places
/// one static finalizer per binder even if several dynamic Ret leaves reach
/// it; a future normalizer may copy that continuation. This is compiler-only
/// preparation, not a host or runtime ABI.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NormalizedBracketRegion {
    pub owner: StableSymbol,
    pub acquire_vis_path: Vec<usize>,
    pub acquire_response_binder_path: Vec<usize>,
    pub ok_resource_binder_path: Vec<usize>,
    /// The checked selected-operation constructor under the acquire Vis's InL.
    pub acquire_constructor: StableSymbol,
    pub acquire_constructor_node_id: u32,
    pub finalizer_paths: Vec<Vec<usize>>,
    /// Preorder ids of the constructor heads, not the enclosing App spines.
    /// Numbered by the same traversal as the checked Ω-erasure plan.
    pub finalizer_constructor_node_ids: Vec<u32>,
}

struct Binder<'a> {
    path: Vec<usize>,
    ty: &'a Term,
}

struct Acquire<'a> {
    vis_path: Vec<usize>,
    response_binder_path: Vec<usize>,
    response_ty: &'a Term,
    constructor_id: GlobalId,
}

struct OkArm {
    resource_binder_path: Vec<usize>,
    acquire_vis_path: Vec<usize>,
    acquire_response_binder_path: Vec<usize>,
    acquire_constructor_id: GlobalId,
}

struct PendingOutcome<'a> {
    binder: Binder<'a>,
    acquire_index: usize,
}

enum DeliveringArm<'a> {
    Resource(OkArm),
    Outcome(PendingOutcome<'a>),
}

struct Collector<'a> {
    owner: &'a StableSymbol,
    prelude: &'a PreludeEnv,
    symbols: &'a BTreeMap<GlobalId, StableSymbol>,
    resource_id: GlobalId,
    ok_method: usize,
    nonblocking_id: Option<GlobalId>,
    directory_grant_id: Option<GlobalId>,
    regions: BTreeMap<Vec<usize>, NormalizedBracketRegion>,
}

fn constructor_head(term: &Term) -> Option<(GlobalId, Vec<&Term>)> {
    let (head, args) = term_application_spine_exact(term);
    match head {
        Term::Constructor { id, .. } => Some((*id, args)),
        _ => None,
    }
}

impl<'a> Collector<'a> {
    fn invalid(&self, path: &[usize], reason: &'static str) -> CompilerDriverError {
        CompilerDriverError::InvalidBracketRegion {
            symbol: self.owner.clone(),
            path: path.to_vec(),
            reason,
        }
    }

    fn is_resource_type(&self, term: &Term) -> bool {
        let (head, args) = term_application_spine_exact(term);
        matches!(head, Term::Const { id, .. } if *id == self.resource_id) && args.len() == 1
    }

    fn outcome_resource<'t>(&self, ty: &'t Term) -> Option<&'t Term> {
        let (head, args) = term_application_spine_exact(ty);
        match (head, args.as_slice()) {
            (Term::IndFormer { id, .. } | Term::Const { id, .. }, [resource])
                if Some(*id) == self.nonblocking_id && self.is_resource_type(resource) =>
            {
                Some(*resource)
            }
            _ => None,
        }
    }

    fn is_directory_grant(&self, ty: &Term) -> bool {
        let (head, args) = term_application_spine_exact(ty);
        matches!(head, Term::IndFormer { id, .. } | Term::Const { id, .. }
            if Some(*id) == self.directory_grant_id)
            && args.len() == 1
    }

    fn is_fs_handle(&self, ty: &Term) -> bool {
        let (_, args) = term_application_spine_exact(ty);
        self.is_resource_type(ty)
            && matches!(args[0], Term::Constructor { id, .. } if *id == self.prelude.fs_handle_id)
    }

    fn acquire<'t>(
        &self,
        term: &'t Term,
        path: &[usize],
    ) -> Result<Option<Acquire<'t>>, CompilerDriverError> {
        let Some((vis, args)) = constructor_head(term) else {
            return Ok(None);
        };
        if vis != self.prelude.vis_id || args.len() != 5 {
            return Ok(None);
        }
        // The checked InL operand has exactly one FSOp constructor at its
        // head. A nested resemblance in an argument is not an acquisition.
        let Some((in_l, injection)) = constructor_head(args[3]) else {
            return Ok(None);
        };
        if in_l != self.prelude.inl_id || injection.len() != 3 {
            return Ok(None);
        }
        let Some((op, _)) = constructor_head(injection[2]) else {
            return Ok(None);
        };
        if ![
            self.prelude.private_fs_open_id,
            self.prelude.private_fs_open_standard_stream_id,
            self.prelude.private_fs_open_directory_id,
            self.prelude.private_fs_enter_directory_id,
            self.prelude.private_buffer_allocate_id,
            self.prelude.private_mapping_allocate_id,
            self.prelude.private_mapping_acquire_file_id,
            self.prelude.px10_op_ids[2],
            self.prelude.px11_op_ids[0],
            self.prelude.px11_op_ids[1],
            self.prelude.px11_op_ids[2],
            self.prelude.px11_op_ids[7],
            self.prelude.px11_op_ids[11],
            self.prelude.px12_op_ids[0],
            self.prelude.px12_nonblocking_op_ids[0],
            self.prelude.px12_counter_op_ids[0],
            self.prelude.px12_timer_op_ids[0],
            self.prelude.px12_signal_op_ids[0],
        ]
        .contains(&op)
        {
            return Ok(None);
        }
        // A normalized continuation may be directly a Lam or a wrapped
        // application whose final argument is that Lam. Its binder path is
        // computed from the actual Term rather than a guessed static offset.
        let mut response_path = vec![1];
        let mut response = args[4];
        while let Term::App(_, arg) = response {
            response_path.push(1);
            response = arg;
        }
        let Term::Lam(response_ty, _) = response else {
            return Err(self.invalid(path, "acquire Vis has no response continuation binder"));
        };
        let (head, result_args) = term_application_spine_exact(response_ty);
        if !matches!(head, Term::IndFormer { id, .. } if *id == self.prelude.result_id)
            && !matches!(head, Term::Const { id, .. } if *id == self.prelude.result_id)
        {
            return Err(self.invalid(path, "acquire response binder is not Result"));
        }
        let delivers_resource = |ty| {
            if op == self.prelude.px12_nonblocking_op_ids[0] {
                self.outcome_resource(ty).is_some()
            } else if op == self.prelude.private_fs_enter_directory_id {
                self.is_directory_grant(ty)
            } else {
                self.is_resource_type(ty)
            }
        };
        if result_args.len() != 2 || !delivers_resource(result_args[1]) {
            return Err(self.invalid(path, "acquire response is not Result of Resource"));
        }
        let mut response_binder_path = path.to_vec();
        response_binder_path.extend(response_path);
        Ok(Some(Acquire {
            vis_path: path.to_vec(),
            response_binder_path,
            response_ty,
            constructor_id: op,
        }))
    }

    fn ok_arm<'t>(
        &self,
        term: &Term,
        index: usize,
        child: &'t Term,
        path: &[usize],
        binders: &[Binder<'_>],
        acquires: &[Acquire<'_>],
        outcomes: &[PendingOutcome<'_>],
    ) -> Result<Option<DeliveringArm<'t>>, CompilerDriverError> {
        let Term::Elim {
            fam,
            params,
            methods,
            scrut,
            ..
        } = term
        else {
            return Ok(None);
        };
        let result_ok = *fam == self.prelude.result_id
            && index == params.len() + 1 + self.ok_method
            && methods.len() > self.ok_method;
        // The checked Nonblocking family declares Completed before WouldBlock. A
        // directory grant has one constructor. Both hold the resource first.
        let granted = Some(*fam) == self.directory_grant_id && methods.len() == 1;
        let completed = params.len() == 1
            && index == 2
            && (granted || Some(*fam) == self.nonblocking_id && methods.len() == 2);
        if !result_ok && !completed {
            return Ok(None);
        }
        let Term::Var(scrut_index) = scrut.as_ref() else {
            return Ok(None);
        };
        let Some(scrut_binder) = binders.iter().rev().nth(*scrut_index) else {
            return Ok(None);
        };
        let (acquire_index, expected_ty) = if result_ok {
            let Some((acquire_index, acquire)) = acquires.iter().enumerate().rev().find(|(_, acquire)| {
                acquire.response_binder_path == scrut_binder.path
                    && acquire.response_ty == scrut_binder.ty
            }) else {
                return Ok(None);
            };
            let (_, response_args) = term_application_spine_exact(acquire.response_ty);
            (acquire_index, Some(response_args[1]))
        } else {
            let Some(outcome) = outcomes.iter().rev().find(|outcome| {
                outcome.binder.path == scrut_binder.path && outcome.binder.ty == scrut_binder.ty
            }) else {
                return Ok(None);
            };
            // The type of a grant does not name its resource.
            let resource = self.outcome_resource(outcome.binder.ty);
            let is_grant = self.is_directory_grant(outcome.binder.ty);
            if resource.is_some() == granted || granted != is_grant {
                return Err(self.invalid(path, "acquire outcome does not hold a Resource"));
            }
            (outcome.acquire_index, resource)
        };
        let Term::Lam(binder_ty, _) = child else {
            return Err(self.invalid(path, if completed {
                "acquire Completed method has no resource binder"
            } else {
                "acquire Ok method has no resource binder"
            }));
        };
        if expected_ty.map_or(!self.is_fs_handle(binder_ty), |ty| binder_ty.as_ref() != ty) {
            return Err(self.invalid(path, if completed {
                "acquire Completed binder differs from outcome Resource"
            } else {
                "acquire Ok binder differs from response Resource"
            }));
        }
        let mut binder_path = path.to_vec();
        binder_path.push(index);
        if result_ok
            && (self.outcome_resource(binder_ty).is_some() || self.is_directory_grant(binder_ty))
        {
            return Ok(Some(DeliveringArm::Outcome(PendingOutcome {
                binder: Binder { path: binder_path, ty: binder_ty },
                acquire_index,
            })));
        }
        let acquire = &acquires[acquire_index];
        Ok(Some(DeliveringArm::Resource(OkArm {
            resource_binder_path: binder_path,
            acquire_vis_path: acquire.vis_path.clone(),
            acquire_response_binder_path: acquire.response_binder_path.clone(),
            acquire_constructor_id: acquire.constructor_id,
        })))
    }

    fn finalizer(
        &mut self,
        term: &Term,
        path: &[usize],
        binders: &[Binder<'_>],
        ok_arms: &[OkArm],
        extends_parent_application: bool,
    ) -> Result<(), CompilerDriverError> {
        // Visit only the maximal application spine. Walking every App's
        // function child would misread the same complete finalizer as an
        // under-applied prefix with 2, 1, then 0 operands.
        if extends_parent_application {
            return Ok(());
        }
        let Some((head, args)) = constructor_head(term) else {
            return Ok(());
        };
        if head != self.prelude.private_bracket_release_id {
            return Ok(());
        }
        if args.len() != 3 {
            return Err(self.invalid(path, "private bracket finalizer has wrong arity"));
        }
        let Term::Var(index) = args[2] else {
            return Err(self.invalid(path, "finalizer operand is not an Ok resource variable"));
        };
        let Some(binder) = binders.iter().rev().nth(*index) else {
            return Err(self.invalid(path, "finalizer resource variable has no binder"));
        };
        let Some(ok) = ok_arms
            .iter()
            .rev()
            .find(|ok| ok.resource_binder_path == binder.path)
        else {
            return Err(self.invalid(path, "finalizer operand lacks its acquire Ok binder"));
        };
        let (_, kind) = term_application_spine_exact(binder.ty);
        if !self.is_resource_type(binder.ty) || kind[0] != args[1] {
            return Err(self.invalid(path, "finalizer kind differs from Ok resource"));
        }
        // A lexical binder path identifies exactly one Ok arm in this term.
        // It is not a count, constructor identity, enclosing declaration or
        // HostOpV1 key; the key would also group copied finalizer leaves.
        let acquire_constructor = self.symbols.get(&ok.acquire_constructor_id).ok_or_else(|| {
            self.invalid(path, "acquire constructor lacks a checked stable symbol")
        })?;
        let region = self
            .regions
            .entry(ok.resource_binder_path.clone())
            .or_insert_with(|| NormalizedBracketRegion {
                owner: self.owner.clone(),
                acquire_vis_path: ok.acquire_vis_path.clone(),
                acquire_response_binder_path: ok.acquire_response_binder_path.clone(),
                ok_resource_binder_path: ok.resource_binder_path.clone(),
                acquire_constructor: acquire_constructor.clone(),
                acquire_constructor_node_id: 0, // Set by the shared checked preorder traversal.
                finalizer_paths: Vec::new(),
                finalizer_constructor_node_ids: Vec::new(),
            });
        if region.acquire_constructor != *acquire_constructor
            || region.acquire_vis_path != ok.acquire_vis_path
        {
            return Err(self.invalid(path, "one Ok binder names two acquire constructors"));
        }
        region.finalizer_paths.push(path.to_vec());
        Ok(())
    }

    fn visit<'t>(
        &mut self,
        term: &'t Term,
        path: &mut Vec<usize>,
        binders: &mut Vec<Binder<'t>>,
        acquires: &mut Vec<Acquire<'t>>,
        ok_arms: &mut Vec<OkArm>,
        outcomes: &mut Vec<PendingOutcome<'t>>,
        extends_parent_application: bool,
    ) -> Result<(), CompilerDriverError> {
        let acquire = self.acquire(term, path)?;
        let pushed_acquire = acquire.is_some();
        if let Some(acquire) = acquire {
            acquires.push(acquire);
        }
        self.finalizer(term, path, binders, ok_arms, extends_parent_application)?;
        for (index, child) in term.children().into_iter().enumerate() {
            let binder_ty = match term {
                Term::Pi(ty, _) | Term::Lam(ty, _) | Term::Sigma(ty, _) if index == 1 => {
                    Some(ty.as_ref())
                }
                Term::Let { ty, .. } if index == 2 => Some(ty.as_ref()),
                _ => None,
            };
            let arm = self.ok_arm(term, index, child, path, binders, acquires, outcomes)?;
            let pushed_ok = matches!(arm, Some(DeliveringArm::Resource(_)));
            let pushed_outcome = matches!(arm, Some(DeliveringArm::Outcome(_)));
            match arm {
                Some(DeliveringArm::Resource(ok)) => ok_arms.push(ok),
                Some(DeliveringArm::Outcome(outcome)) => outcomes.push(outcome),
                None => {}
            }
            if let Some(ty) = binder_ty {
                binders.push(Binder {
                    path: path.clone(),
                    ty,
                });
            }
            path.push(index);
            self.visit(
                child,
                path,
                binders,
                acquires,
                ok_arms,
                outcomes,
                index == 0 && matches!(term, Term::App(_, _)),
            )?;
            path.pop();
            if binder_ty.is_some() {
                binders.pop();
            }
            if pushed_ok {
                ok_arms.pop();
            }
            if pushed_outcome {
                outcomes.pop();
            }
        }
        if pushed_acquire {
            acquires.pop();
        }
        Ok(())
    }
}

// Locate the already-authenticated selected operation in Term::children order.
// The target is a borrowed node of this same normalized body, not a matching
// constructor elsewhere in the declaration.
fn path_to_descendant(term: &Term, target: &Term, path: &mut Vec<usize>) -> bool {
    if std::ptr::eq(term, target) {
        return true;
    }
    for (index, child) in term.children().into_iter().enumerate() {
        path.push(index);
        if path_to_descendant(child, target, path) {
            return true;
        }
        path.pop();
    }
    false
}

pub(super) fn collect_normalized_bracket_regions(
    owner: &StableSymbol,
    term: &Term,
    prelude: &PreludeEnv,
    symbols: &BTreeMap<GlobalId, StableSymbol>,
    resource_id: GlobalId,
    ok_method: usize,
    nonblocking_id: Option<GlobalId>,
    directory_grant_id: Option<GlobalId>,
) -> Result<Vec<NormalizedBracketRegion>, CompilerDriverError> {
    let mut collector = Collector {
        owner,
        prelude,
        symbols,
        resource_id,
        ok_method,
        nonblocking_id,
        directory_grant_id,
        regions: BTreeMap::new(),
    };
    collector.visit(
        term,
        &mut Vec::new(),
        &mut Vec::new(),
        &mut Vec::new(),
        &mut Vec::new(),
        &mut Vec::new(),
        false,
    )?;
    for region in collector.regions.values_mut() {
        let mut acquire_vis = term;
        for &step in &region.acquire_vis_path {
            acquire_vis = acquire_vis.children().get(step).copied().ok_or_else(|| {
                CompilerDriverError::InvalidBracketRegion {
                    symbol: owner.clone(),
                    path: region.acquire_vis_path.clone(),
                    reason: "acquire Vis path no longer names a checked term",
                }
            })?;
        }
        let (_, vis_args) = term_application_spine_exact(acquire_vis);
        let (_, injection) = term_application_spine_exact(vis_args[3]);
        let (head, _) = term_application_spine_exact(injection[2]);
        let mut acquire_path = region.acquire_vis_path.clone();
        if !path_to_descendant(acquire_vis, head, &mut acquire_path)
            || !matches!(
                head,
                Term::Constructor { id, .. } if symbols.get(id) == Some(&region.acquire_constructor)
            )
        {
            return Err(CompilerDriverError::InvalidBracketRegion {
                symbol: owner.clone(),
                path: acquire_path,
                reason: "acquire selected operation does not name its checked constructor",
            });
        }
        region.acquire_constructor_node_id =
            crate::omega_erasure::checked_body_preorder_id_at_path(term, &acquire_path)
                .ok()
                .flatten()
                .ok_or_else(|| CompilerDriverError::InvalidBracketRegion {
                    symbol: owner.clone(),
                    path: acquire_path,
                    reason: "acquire constructor has no checked preorder id",
                })?;
        for finalizer_path in &region.finalizer_paths {
            let mut constructor_path = finalizer_path.clone();
            let mut node = term;
            for &step in finalizer_path {
                node = node.children().get(step).copied().ok_or_else(|| {
                    CompilerDriverError::InvalidBracketRegion {
                        symbol: owner.clone(),
                        path: finalizer_path.clone(),
                        reason: "finalizer path no longer names a checked term",
                    }
                })?;
            }
            while let Term::App(function, _) = node {
                constructor_path.push(0);
                node = function;
            }
            if !matches!(node, Term::Constructor { id, .. } if *id == prelude.private_bracket_release_id)
            {
                return Err(CompilerDriverError::InvalidBracketRegion {
                    symbol: owner.clone(),
                    path: finalizer_path.clone(),
                    reason: "finalizer spine does not end at the private constructor",
                });
            }
            let node_id =
                crate::omega_erasure::checked_body_preorder_id_at_path(term, &constructor_path)
                    .ok()
                    .flatten()
                    .ok_or_else(|| CompilerDriverError::InvalidBracketRegion {
                        symbol: owner.clone(),
                        path: constructor_path,
                        reason: "finalizer constructor has no checked preorder id",
                    })?;
            region.finalizer_constructor_node_ids.push(node_id);
        }
    }
    Ok(collector.regions.into_values().collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prelude::empty_prelude_env;

    fn app(head: Term, arguments: impl IntoIterator<Item = Term>) -> Term {
        arguments.into_iter().fold(head, Term::app)
    }

    /// Promise class: collector's structural grouping rule, not a claim that
    /// this hand-built Term is reachable by a source program. Its two release
    /// applications share one Ok binder. With the identity omitted from the
    /// selector, both applications cease to create a region.
    #[test]
    fn identical_ok_binder_groups_two_leaves_only_with_confined_identity() {
        let mut prelude = empty_prelude_env();
        prelude.result_id = GlobalId(101);
        prelude.ok_id = GlobalId(102);
        prelude.vis_id = GlobalId(103);
        prelude.inl_id = GlobalId(104);
        prelude.private_fs_open_id = GlobalId(105);
        prelude.private_bracket_release_id = GlobalId(106);
        prelude.resource_id = GlobalId(107);
        let resource = app(
            Term::const_(prelude.resource_id, vec![]),
            [Term::constructor(GlobalId(108), vec![])],
        );
        let response = app(
            Term::indformer(prelude.result_id, vec![]),
            [Term::const_(GlobalId(109), vec![]), resource.clone()],
        );
        let release = app(
            Term::constructor(prelude.private_bracket_release_id, vec![]),
            [
                Term::const_(GlobalId(110), vec![]),
                Term::constructor(GlobalId(108), vec![]),
                Term::var(0),
            ],
        );
        let selected = Term::Elim {
            fam: prelude.result_id,
            level_args: vec![],
            params: vec![Term::const_(GlobalId(109), vec![]), resource.clone()],
            motive: Box::new(Term::ty(ken_kernel::Level::Zero)),
            methods: vec![
                Term::var(0),
                Term::lam(resource.clone(), Term::pair(release.clone(), release)),
            ],
            indices: vec![],
            scrut: Box::new(Term::var(0)),
        };
        let operation = app(
            Term::constructor(prelude.inl_id, vec![]),
            [
                Term::ty(ken_kernel::Level::Zero),
                Term::ty(ken_kernel::Level::Zero),
                app(
                    Term::constructor(prelude.private_fs_open_id, vec![]),
                    [Term::const_(GlobalId(110), vec![])],
                ),
            ],
        );
        let tree = app(
            Term::constructor(prelude.vis_id, vec![]),
            [
                Term::ty(ken_kernel::Level::Zero),
                Term::ty(ken_kernel::Level::Zero),
                Term::ty(ken_kernel::Level::Zero),
                operation,
                Term::lam(response, selected),
            ],
        );
        let owner = StableSymbol::new(
            crate::checked_core::SymbolNamespace::Declaration,
            vec!["synthetic-collector".to_string()],
        );
        let symbols = BTreeMap::from([(
            prelude.private_fs_open_id,
            StableSymbol::constructor(
                &StableSymbol::declaration("synthetic-collector", &[], "FSOp"),
                "PrivateFsOpen",
            ),
        )]);
        let grouped = collect_normalized_bracket_regions(
            &owner,
            &tree,
            &prelude,
            &symbols,
            prelude.resource_id,
            1,
            None,
            None,
        )
        .expect("both leaves have one Ok binder");
        assert_eq!(grouped.len(), 1);
        assert_eq!(grouped[0].finalizer_paths.len(), 2);
        prelude.private_bracket_release_id = GlobalId(111);
        let absent = collect_normalized_bracket_regions(
            &owner,
            &tree,
            &prelude,
            &symbols,
            prelude.resource_id,
            1,
            None,
            None,
        )
        .expect("omitting the constructor yields no region");
        assert!(absent.is_empty());
    }

    /// Promise class: durable collector binder authority, tested on a
    /// hand-built normalized Term rather than source reachability.
    /// The two same-typed outcome binders differ only in lexical provenance.
    /// A release in WouldBlock instead reads the outer resource, which must
    /// not inherit the sibling Completed arm's bracket authority.
    #[test]
    fn nonblocking_delivery_requires_acquired_outcome_and_completed_arm() {
        let mut prelude = empty_prelude_env();
        prelude.result_id = GlobalId(101);
        prelude.vis_id = GlobalId(103);
        prelude.inl_id = GlobalId(104);
        prelude.px12_nonblocking_op_ids[0] = GlobalId(105);
        prelude.private_bracket_release_id = GlobalId(106);
        prelude.resource_id = GlobalId(107);
        let nonblocking = GlobalId(108);
        let kind = Term::constructor(GlobalId(109), vec![]);
        let resource = app(Term::const_(prelude.resource_id, vec![]), [kind.clone()]);
        let outcome = app(Term::indformer(nonblocking, vec![]), [resource.clone()]);
        let err = Term::const_(GlobalId(110), vec![]);
        let result = app(
            Term::indformer(prelude.result_id, vec![]),
            [err.clone(), outcome.clone()],
        );
        let ty = Term::ty(ken_kernel::Level::Zero);
        let release = |index| {
            app(
                Term::constructor(prelude.private_bracket_release_id, vec![]),
                [ty.clone(), kind.clone(), Term::var(index)],
            )
        };
        let elim = |fam, params, methods, scrut| Term::Elim {
            fam,
            level_args: vec![],
            params,
            motive: Box::new(ty.clone()),
            methods,
            indices: vec![],
            scrut: Box::new(Term::var(scrut)),
        };
        let op = prelude.px12_nonblocking_op_ids[0];
        let operation = app(
            Term::constructor(prelude.inl_id, vec![]),
            [ty.clone(), ty.clone(), Term::constructor(op, vec![])],
        );
        let owner = StableSymbol::declaration("synthetic-nonblocking-collector", &[], "main");
        let symbols = BTreeMap::from([(
            op,
            StableSymbol::constructor(&owner, "PrivateNetAcceptNonblocking"),
        )]);
        let collect = |scrut, would_block| {
            let inner = elim(
                nonblocking,
                vec![resource.clone()],
                vec![Term::lam(resource.clone(), release(0)), would_block],
                scrut,
            );
            let outer = elim(
                prelude.result_id,
                vec![err.clone(), outcome.clone()],
                vec![ty.clone(), Term::lam(outcome.clone(), inner)],
                0,
            );
            let tree = Term::lam(
                resource.clone(),
                Term::lam(
                    outcome.clone(),
                    app(
                        Term::constructor(prelude.vis_id, vec![]),
                        [ty.clone(), ty.clone(), ty.clone(), operation.clone(), Term::lam(result.clone(), outer)],
                    ),
                ),
            );
            collect_normalized_bracket_regions(
                &owner, &tree, &prelude, &symbols, prelude.resource_id, 1, Some(nonblocking), None,
            )
        };
        let rows = collect(0, ty.clone()).expect("acquired Completed resource pairs");
        assert_eq!(rows.len(), 1);
        assert!(rows[0].ok_resource_binder_path.ends_with(&[4, 1, 2]));
        assert_eq!(rows[0].finalizer_paths.len(), 1);
        for (scrut, would_block) in [(0, release(3)), (2, ty.clone())] {
            let error = collect(scrut, would_block).expect_err("not an acquired resource binder");
            assert!(matches!(
                error,
                CompilerDriverError::InvalidBracketRegion {
                    reason: "finalizer operand lacks its acquire Ok binder",
                    ..
                }
            ));
        }
    }

    /// Promise class: durable arity guard on the maximal private application
    /// spine. Previously a two-argument private finalizer was silently skipped
    /// as zero regions; now it refuses on the checked normalized plane.
    #[test]
    fn underapplied_private_finalizer_refuses_instead_of_becoming_no_region() {
        let mut prelude = empty_prelude_env();
        prelude.private_bracket_release_id = GlobalId(106);
        let owner = StableSymbol::declaration("synthetic-bracket-arity", &[], "main");
        let two_args = app(
            Term::constructor(prelude.private_bracket_release_id, vec![]),
            [
                Term::ty(ken_kernel::Level::Zero),
                Term::ty(ken_kernel::Level::Zero),
            ],
        );
        let error = collect_normalized_bracket_regions(
            &owner,
            &two_args,
            &prelude,
            &BTreeMap::new(),
            prelude.resource_id,
            1,
            None,
            None,
        )
        .expect_err("private finalizer with two operands is not a valid region");
        assert_eq!(error.code(), ken_diagnostic::Code::new("E0084"));
        assert!(matches!(
            error,
            CompilerDriverError::InvalidBracketRegion {
                reason: "private bracket finalizer has wrong arity",
                ..
            }
        ));
    }
}
