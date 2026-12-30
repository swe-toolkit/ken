//! Erasure projection of checked, indexed support matches. The checked
//! telescope stays intact; only the runtime scrutinee and case layout change.

use super::*;

#[derive(Clone)]
struct Evidence {
    constructor: StableSymbol,
    source: Option<(StableSymbol, usize)>,
    host: Option<Host>,
}

// What a source binder holds for the fold around it.
#[derive(Clone)]
enum Binder {
    Plain,
    Evidence(Evidence),
    /// The results for the children in one field: how each is read from the binder.
    Results { constructor: StableSymbol, ways: Vec<Vec<PairPart>> },
}

// The match whose recursive results the evidence holds, and the type it folds.
#[derive(Clone)]
struct Host {
    match_ordinal: u64,
    family: StableSymbol,
}

impl Evidence {
    fn refusal(&self) -> CheckedComputationalIHClassificationError {
        refusal(&self.constructor)
    }
}

fn refusal(constructor: &StableSymbol) -> CheckedComputationalIHClassificationError {
    CheckedComputationalIHClassificationError::NestedLiftedIHUse {
        constructor: constructor.clone(),
    }
}

fn canonical_variable(bytes: &[u8]) -> Option<usize> {
    let mut cursor = CanonicalCursor::new(bytes);
    cursor.expect_tag("var").ok()?;
    let index = cursor.read_len().ok()?;
    (cursor.pos == bytes.len()).then_some(index)
}

// Read (support family, last index) from the actual binder domain. An
// arbitrary type with a variable argument does not establish an association.
fn support_index(bytes: &[u8], semantic: &CheckedCoreSemanticInputs) -> Option<(StableSymbol, usize)> {
    let mut cursor = CanonicalCursor::new(bytes);
    let mut argc = 0;
    while cursor.read_tag().ok()?.as_str() == "app" {
        argc += 1;
    }
    if argc == 0 {
        return None;
    }
    // The non-app tag at the head was consumed by the loop.
    let head_offset = argc * (8 + "app".len());
    let mut cursor = CanonicalCursor::new(bytes.get(head_offset..)?);
    cursor.expect_tag("ind_former").ok()?;
    let family = decode_stable_symbol(&mut cursor).ok()?;
    let _ = decode_levels(&mut cursor).ok()?;
    let metadata = semantic.data_metadata.get(&family)?;
    if !semantic.all_support_origins.contains_key(&family)
        || metadata.index_count == 0
        || argc != metadata.parameter_count + metadata.index_count
    {
        return None;
    }
    for _ in 1..argc {
        capture_canonical_term(&mut cursor).ok()?;
    }
    let last = capture_canonical_term(&mut cursor).ok()?;
    (cursor.pos == bytes.len() - head_offset).then_some(())?;
    Some((family, canonical_variable(&last)?))
}

pub(crate) fn project_lifted_ih_uses(
    body: &mut CheckedCoreBodyTerm,
    semantic: &CheckedCoreSemanticInputs,
) -> Result<(), CheckedComputationalIHClassificationError> {
    Projection {
        semantic,
        scope: Vec::new(),
        next_match_ordinal: 0,
        requested_hosts: BTreeSet::new(),
    }.visit(body)
}

struct Projection<'a> {
    semantic: &'a CheckedCoreSemanticInputs,
    // Source binder levels: stable as a method or lambda adds binders.
    scope: Vec<Binder>,
    next_match_ordinal: u64,
    requested_hosts: BTreeSet<u64>,
}

type ResultA<T> = Result<T, CheckedComputationalIHClassificationError>;

impl Projection<'_> {
    fn binder(&self, index: usize) -> Option<&Binder> {
        self.scope.get(self.scope.len().checked_sub(index + 1)?)
    }

    fn evidence(&self, index: usize) -> Option<&Evidence> {
        match self.binder(index)? {
            Binder::Evidence(evidence) => Some(evidence),
            Binder::Plain | Binder::Results { .. } => None,
        }
    }

    /// Put the result for one child in place of the projections that read it from the
    /// evidence for its pair. Whether `term` was such a read.
    fn visit_child_result(&self, term: &mut CheckedCoreBodyTerm) -> ResultA<bool> {
        let mut path = Vec::new();
        let mut base = &*term;
        let (de_bruijn_index, checked_node_id) = loop {
            let (pair, part) = match base {
                CheckedCoreBodyTerm::StructuralFirstProjection(pair) => (pair, PairPart::First),
                CheckedCoreBodyTerm::StructuralSecondProjection(pair) => (pair, PairPart::Second),
                CheckedCoreBodyTerm::Variable { de_bruijn_index, checked_node_id } => {
                    break (*de_bruijn_index, *checked_node_id);
                }
                _ => return Ok(false),
            };
            path.insert(0, part);
            base = pair;
        };
        let Some(Binder::Results { constructor, ways }) = self.binder(de_bruijn_index) else {
            return Ok(false);
        };
        // The binder is the result itself.
        if matches!(ways.as_slice(), [way] if way.is_empty()) {
            return Ok(false);
        }
        if let Some(child) = ways.iter().position(|way| *way == path) {
            *term = CheckedCoreBodyTerm::ChildResult { de_bruijn_index, child, checked_node_id };
            return Ok(true);
        }
        // The rest of the projections reads from the child's own result.
        if ways.iter().any(|way| path.starts_with(way)) {
            return Ok(false);
        }
        Err(refusal(constructor))
    }

    fn visit_match(&mut self, view: &mut CheckedCoreMatchView) -> ResultA<()> {
        let match_ordinal = self.next_match_ordinal;
        self.next_match_ordinal += 1;
        let evidence = match view.scrutinee.as_ref() {
            CheckedCoreBodyTerm::Variable { de_bruijn_index, .. } => self.evidence(*de_bruijn_index).cloned(),
            _ => None,
        };
        let support_host = if let Some(evidence) = evidence.as_ref() {
            let (family, level) = evidence.source.as_ref().ok_or_else(|| evidence.refusal())?;
            let index = self.scope.len().checked_sub(level + 1).ok_or_else(|| evidence.refusal())?;
            let host = self.semantic.all_support_origins.get(family).ok_or_else(|| evidence.refusal())?;
            let data = self.semantic.data_metadata.get(host).ok_or_else(|| evidence.refusal())?;
            if view.family_symbol != *family
                || view.indices.last().and_then(|i| canonical_variable(i)) != Some(index)
                || view.branches.len() != data.constructors.len()
                || view.convoy_erased_proof_binder
            {
                return Err(evidence.refusal());
            }
            view.scrutinee = Box::new(CheckedCoreBodyTerm::Variable {
                de_bruijn_index: index,
                checked_node_id: None,
            });
            Some((host, data))
        } else {
            self.visit(&mut view.scrutinee)?;
            None
        };
        let mut projected = Vec::with_capacity(view.branches.len());
        let mut lifted_host_positions = Vec::with_capacity(view.branches.len());
        for (ordinal, branch) in view.branches.iter_mut().enumerate() {
            let original = &branch.constructor;
            let host_ctor = support_host.map(|(_, data)| &data.constructors[ordinal]);
            if host_ctor.is_none() && original.lifted_ih_positions.is_empty() {
                self.visit(&mut branch.method)?;
                continue;
            }
            let anchor = evidence.as_ref().map_or(&original.symbol, |ev| &ev.constructor);
            let source_fields = host_ctor.map_or(original.argument_count, |ctor| ctor.argument_count);
            if source_fields > original.argument_count
                || host_ctor.is_some() && !original.lifted_ih_positions.is_empty()
            {
                return Err(refusal(anchor));
            }
            let start = self.scope.len();
            let mut method = &mut branch.method;
            let positions = original.ih_positions();
            let mut rec = Vec::new();
            let mut leaves = Vec::new();
            let mut missing_evidence = Vec::new();
            let mut field_types = Vec::new();
            let total_binders = original.argument_count + positions.len();
            for ordinal in 0..total_binders {
                let CheckedCoreBodyTerm::Lambda { parameter_type, body, .. } = method else {
                    return Err(refusal(anchor));
                };
                if host_ctor.is_some() && ordinal < source_fields {
                    field_types.push(parameter_type.clone());
                }
                let is_support_evidence = host_ctor.is_some() && (source_fields..original.argument_count).contains(&ordinal);
                let lifted_field = ordinal.checked_sub(original.argument_count)
                    .and_then(|index| positions.get(index))
                    .copied()
                    .filter(|position| original.lifted_ih_positions.contains(position));
                // The instantiated domain of a leaf is just the host's
                // result type. Use the checked constructor projection, not
                // the absence (or presence) of a support head in this domain.
                let support_entry = is_support_evidence.then(|| {
                    original.support_evidence.get(ordinal - source_fields)
                }).flatten();
                if let Some(entry) = support_entry {
                    if original.argument_count.checked_sub(original.support_evidence.len()) != Some(source_fields)
                        || entry.source_position >= source_fields
                    {
                        return Err(refusal(anchor));
                    }
                    // A field that is a container again has that container's
                    // evidence here, not a result. The match on it is projected
                    // like this one, for the same host.
                    let nested = support_index(parameter_type, self.semantic)
                        .filter(|(_, index)| ordinal.checked_sub(index + 1) == Some(entry.source_position));
                    if let (true, Some((family, _))) = (entry.direct_leaf, nested) {
                        self.scope.push(Binder::Evidence(Evidence {
                            constructor: anchor.clone(),
                            source: Some((family, start + entry.source_position)),
                            host: evidence.as_ref().and_then(|ev| ev.host.clone()),
                        }));
                        method = body;
                        continue;
                    }
                    if entry.direct_leaf {
                        let host = evidence.as_ref()
                            .and_then(|ev| ev.host.as_ref())
                            .ok_or_else(|| refusal(anchor))?;
                        // Only a child has a result that the fold can compute, the
                        // field itself or one part of it. Other evidence may stand
                        // here as long as nothing uses it.
                        let ways = ways_to_children(
                            self.semantic, &field_types[entry.source_position], &host.family,
                        ).ok().flatten().unwrap_or_default();
                        if ways.is_empty() {
                            missing_evidence.push(ordinal);
                            self.scope.push(Binder::Plain);
                            method = body;
                            continue;
                        }
                        if original.recursive_positions.contains(&ordinal)
                            || !view.computational_recursive_hypotheses
                        {
                            return Err(refusal(anchor));
                        }
                        leaves.extend(ways.iter().enumerate().map(|(child, way)| CheckedLiftedHostPosition {
                            evidence_binder: ordinal,
                            child,
                            source_position: entry.source_position,
                            result_path: way.result.clone(),
                            child_path: way.child.clone(),
                            host_match_ordinal: host.match_ordinal,
                        }));
                        let results = Binder::Results {
                            constructor: anchor.clone(),
                            ways: ways.into_iter().map(|way| way.result).collect(),
                        };
                        self.scope.push(results);
                        method = body;
                        continue;
                    }
                } else if is_support_evidence {
                    missing_evidence.push(ordinal);
                }
                let binding = if is_support_evidence || lifted_field.is_some() {
                    let source = support_index(parameter_type, self.semantic)
                        .and_then(|(family, index)| ordinal.checked_sub(index + 1).map(|position| (family, position)))
                        .filter(|(_, position)| *position < source_fields && lifted_field.is_none_or(|field| field == *position));
                    if let Some(ctor) = host_ctor {
                        if original.recursive_positions.contains(&ordinal) {
                            let Some((family, position)) = source.as_ref() else {
                                return Err(refusal(anchor));
                            };
                            if *family != view.family_symbol || !ctor.recursive_positions.contains(position) || rec.contains(position) {
                                return Err(refusal(anchor));
                            }
                            rec.push(*position);
                        }
                    }
                    Binder::Evidence(Evidence {
                        constructor: anchor.clone(),
                        source: source.map(|(family, position)| (family, start + position)),
                        host: if lifted_field.is_some() {
                            Some(Host { match_ordinal, family: view.family_symbol.clone() })
                        } else {
                            evidence.as_ref().and_then(|ev| ev.host.clone())
                        },
                    })
                } else {
                    Binder::Plain
                };
                self.scope.push(binding);
                method = body;
            }
            let used = |ordinal: usize| {
                let index = total_binders - ordinal - 1;
                runtime_body_references_outer_binder_range(method, index, index + 1, 0)
            };
            if missing_evidence.into_iter().any(used) {
                return Err(refusal(anchor));
            }
            leaves.retain(|leaf| used(leaf.evidence_binder));
            self.visit(method)?;
            self.scope.truncate(start);
            if let Some((host, data)) = support_host {
                let mut ctor = checked_constructor_view_from_metadata(host, data, &data.constructors[ordinal], view.level_args[..view.level_args.len().checked_sub(1).ok_or_else(|| refusal(anchor))?].to_vec()).map_err(|_| refusal(anchor))?;
                if rec.len() != original.recursive_positions.len() {
                    return Err(refusal(anchor));
                }
                ctor.recursive_positions = rec;
                let mut binders = BTreeMap::new();
                for leaf in &leaves {
                    if ctor.recursive_positions.contains(&leaf.source_position)
                        || *binders.entry(leaf.source_position).or_insert(leaf.evidence_binder) != leaf.evidence_binder
                    {
                        return Err(refusal(anchor));
                    }
                    self.requested_hosts.insert(leaf.host_match_ordinal);
                }
                projected.push(ctor);
                lifted_host_positions.push(leaves);
            }
        }
        if let Some((host, _)) = support_host {
            view.support_elimination = Some(CheckedSupportElimination {
                family: host.clone(),
                constructors: projected,
                lifted_host_positions,
            });
        }
        if self.requested_hosts.remove(&match_ordinal) {
            if !view.computational_recursive_hypotheses || view.convoy_erased_proof_binder {
                return Err(refusal(&view.family_symbol));
            }
            view.lifted_host_match_ordinal = Some(match_ordinal);
        }
        Ok(())
    }

    fn visit(&mut self, term: &mut CheckedCoreBodyTerm) -> ResultA<()> {
        if self.visit_child_result(term)? {
            return Ok(());
        }
        match term {
            CheckedCoreBodyTerm::Variable { de_bruijn_index, .. } => {
                if let Some(evidence) = self.evidence(*de_bruijn_index) {
                    return Err(evidence.refusal());
                }
            }
            CheckedCoreBodyTerm::ChildResult { .. } => {}
            CheckedCoreBodyTerm::IntegerLiteral { .. }
            | CheckedCoreBodyTerm::DirectDeclarationCall { .. }
            | CheckedCoreBodyTerm::RecursiveDeclarationCall(_)
            | CheckedCoreBodyTerm::ImportedDeclarationCall(_)
            | CheckedCoreBodyTerm::PrimitiveLiteral(_)
            | CheckedCoreBodyTerm::ConstructorReference(_)
            | CheckedCoreBodyTerm::ErasedConstructorArgument { .. }
            | CheckedCoreBodyTerm::CarriedTypeArgument { .. }
            | CheckedCoreBodyTerm::ErasedOmegaSubterm
            | CheckedCoreBodyTerm::Unreachable => {}
            CheckedCoreBodyTerm::PrimitiveApplication(view) => {
                for child in &mut view.arguments { self.visit(child)?; }
            }
            CheckedCoreBodyTerm::Application { function, argument } => {
                self.visit(function)?;
                self.visit(argument)?;
            }
            CheckedCoreBodyTerm::Let { value, body, .. } => {
                self.visit(value)?;
                self.scope.push(Binder::Plain);
                self.visit(body)?;
                self.scope.pop();
            }
            CheckedCoreBodyTerm::Lambda { body, .. } => {
                self.scope.push(Binder::Plain);
                self.visit(body)?;
                self.scope.pop();
            }
            CheckedCoreBodyTerm::Match(view) => self.visit_match(view)?,
            CheckedCoreBodyTerm::StructuralPair { first, second } => {
                self.visit(first)?;
                self.visit(second)?;
            }
            CheckedCoreBodyTerm::StructuralFirstProjection(pair)
            | CheckedCoreBodyTerm::StructuralSecondProjection(pair) => self.visit(pair)?,
            CheckedCoreBodyTerm::RecordSigmaConstruction(view) => {
                for field in &mut view.fields {
                    if let CheckedCoreRecordSigmaFieldValue::Runtime { value, .. } = field { self.visit(value)?; }
                }
            }
            CheckedCoreBodyTerm::RecordSigmaProjection(view) => self.visit(&mut view.base)?,
            CheckedCoreBodyTerm::DictionaryConstruction(view) => {
                for field in &mut view.fields {
                    if let CheckedCoreDictionaryFieldValue::Runtime { value, .. } = field { self.visit(value)?; }
                }
            }
        }
        Ok(())
    }
}
