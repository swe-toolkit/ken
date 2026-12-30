//! Compiler-private checked oriented-subcontinuation plan transport.

use std::collections::{BTreeMap, BTreeSet};

use crate::{fnv1a_64, CheckedComputationalIHSlotTarget};

pub const ORIENTED_SUBCONTINUATION_PLAN_V1_HEADER: &[u8] = b"OrientedSubcontinuationPlanV1\0";
pub const CHECKED_ANSWER_INTERFACE_V1_HEADER: &[u8] = b"CheckedAnswerInterfaceV1\0";

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct CheckedAnswerInterfaceV1 {
    /// Canonical checked bytes are the authority. A fingerprint alone is not.
    pub canonical: Vec<u8>,
}

impl CheckedAnswerInterfaceV1 {
    pub fn new(canonical: Vec<u8>) -> Result<Self, &'static str> {
        if !canonical.starts_with(CHECKED_ANSWER_INTERFACE_V1_HEADER) {
            return Err("checked answer interface has no canonical header");
        }
        Ok(Self { canonical })
    }

    pub fn fingerprint(&self) -> u64 {
        fnv1a_64(&self.canonical)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OrientedControlWitnessV1 {
    DistinguishedRoot,
    ParentFrame(u64),
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct CheckedRuntimeMarkerLocationV1 {
    pub declaration: String,
    pub runtime_path: Vec<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrientedSubcontinuationFramePlanV1 {
    pub frame_id: u64,
    pub segment_site_id: u64,
    pub declaration: String,
    pub checked_occurrence_path: Vec<u64>,
    pub semantic_position: u64,
    pub host_match_ordinal: Option<u64>,
    pub input_interface: CheckedAnswerInterfaceV1,
    pub output_interface: CheckedAnswerInterfaceV1,
    pub runtime_frame_fingerprint: u64,
    pub occurrence_binding_fingerprint: u64,
    pub control_witness: OrientedControlWitnessV1,
}

/// One root segment a recursive callee can open: its segment site and the
/// checked frames of that segment.
///
/// `LANG-RECURSIVE-CALLEE-MULTI-ROOT-SEGMENT` (Architect AC-0). A callee whose
/// root oriented matches sit in different case branches of one checked
/// `match` opens a different segment on each path. The caller's marker is
/// consumed, and its invocation identity minted, before the callee picks a
/// branch, so the call row lists every root segment as a checked
/// alternative and each dynamic invocation instantiates exactly one of them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckedCalleeSegmentV1 {
    pub segment_site_id: u64,
    pub frame_templates: Vec<u64>,
}

/// One reusable checked edge at a complete same-SCC application occurrence.
/// The template is static; native lowering mints a fresh affine invocation
/// identity each time it consumes the matching Runtime marker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckedRecursiveInvocationTemplateV1 {
    pub call_template_id: u64,
    pub declaration: String,
    pub checked_occurrence_path: Vec<u64>,
    pub callee: String,
    pub level_instantiation: Vec<Vec<u8>>,
    pub recursion_group: String,
    pub scc_index: u64,
    pub admission: u8,
    pub arity: u64,
    pub local_telescope: Vec<CheckedAnswerInterfaceV1>,
    pub result_interface: CheckedAnswerInterfaceV1,
    /// Every root segment of the callee, in ascending order of the
    /// `semantic_position` of each alternative's root frame. Within an
    /// alternative, frames ascend by `semantic_position`, so the root is last.
    pub callee_segments: Vec<CheckedCalleeSegmentV1>,
    pub caller_interface: CheckedAnswerInterfaceV1,
    pub runtime_marker_locations: Vec<CheckedRuntimeMarkerLocationV1>,
    pub occurrence_binding_fingerprint: u64,
}

/// One checked recursive-hypothesis binder introduced by an exact
/// computational eliminator branch.  This is a reusable static template, not
/// a dynamic invocation identity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckedComputationalIHSlotTemplateV1 {
    pub slot_template_id: u64,
    pub declaration: String,
    pub checked_match_ordinal: u64,
    pub checked_occurrence_path: Vec<u64>,
    pub frame_template_id: u64,
    pub constructor: String,
    pub recursive_position: u64,
    pub method_binder_ordinal: u64,
    pub target: CheckedComputationalIHSlotTarget,
    pub local_telescope: Vec<CheckedAnswerInterfaceV1>,
    pub ih_interface: CheckedAnswerInterfaceV1,
    pub segment_site_id: u64,
    pub frame_templates: Vec<u64>,
    pub input_interface: CheckedAnswerInterfaceV1,
    pub output_interface: CheckedAnswerInterfaceV1,
    pub runtime_marker_locations: Vec<CheckedRuntimeMarkerLocationV1>,
    pub occurrence_binding_fingerprint: u64,
}

/// One exact complete application occurrence of a checked computational IH.
/// Native lowering mints a fresh affine dynamic identity only while consuming
/// the matching Runtime marker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckedComputationalIHCallTemplateV1 {
    pub call_template_id: u64,
    pub declaration: String,
    pub checked_occurrence_path: Vec<u64>,
    pub slot_template_id: u64,
    pub arity: u64,
    pub local_telescope: Vec<CheckedAnswerInterfaceV1>,
    pub result_interface: CheckedAnswerInterfaceV1,
    pub callee_segment_site_id: u64,
    pub callee_frame_templates: Vec<u64>,
    /// **`RT-LEXICAL-R3-FUSION-EMITTER` `DP` — composition-time membership, and
    /// it is a SEPARATE sequence because one call template serves segments of
    /// two different shapes in one compile.**
    ///
    /// The frames that join this invocation's segment **only when that segment
    /// is created by composition at a fusion splice**, in the order they occur.
    /// `callee_frame_templates` describes the ordinary segment and is untouched;
    /// this describes the composed one. Both are qualified by the **same single
    /// invocation source and affine instance** — composition does not mint a
    /// second source.
    ///
    /// **Why it cannot be folded into `callee_frame_templates`.** MEASURED on
    /// the `D2j` `Exact` twin with the emitter armed: one call template is
    /// entered **twice in a single compile** — instance `1` from
    /// `lower_fused_producer_through_suffix` with a two-layer composed segment,
    /// and instance `2` from `define_unit_bodies` with a one-layer ordinary
    /// one. Widening the shared base sequence covers the first and refuses the
    /// second with *"does not carry its exact checked frame sequence:
    /// expected={0, 1} instantiated={0}"*. That is the same refusal `89ee005b`
    /// produced for `ReHomed`, reached by a second, independent route.
    ///
    /// **This is planner-authored and Runtime only validates it.** Membership is
    /// never derived from the Runtime segment's shape, from a frame's
    /// `ParentFrame` witness (static nesting is a different relation), from a
    /// shared `segment_site_id`, or from the presence of a fusion. An empty
    /// sequence means the checked source establishes no composition-time
    /// membership, and a composed segment that then presents an extra layer is
    /// **refused**, never accepted.
    pub composed_frame_templates: Vec<u64>,
    pub parent_frame_template_id: Option<u64>,
    pub parent_segment_site_id: Option<u64>,
    pub caller_interface: CheckedAnswerInterfaceV1,
    pub runtime_marker_locations: Vec<CheckedRuntimeMarkerLocationV1>,
    pub occurrence_binding_fingerprint: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrientedSubcontinuationPlanV1 {
    pub representation_rule_version: u32,
    pub frames: Vec<OrientedSubcontinuationFramePlanV1>,
    pub recursive_calls: Vec<CheckedRecursiveInvocationTemplateV1>,
    pub computational_ih_slots: Vec<CheckedComputationalIHSlotTemplateV1>,
    pub computational_ih_calls: Vec<CheckedComputationalIHCallTemplateV1>,
}

fn validate_marker_locations(
    declaration: &str,
    locations: &[CheckedRuntimeMarkerLocationV1],
) -> Result<(), &'static str> {
    if locations.is_empty() {
        return Err("checked Runtime marker template has no structural occurrence");
    }
    let mut seen = BTreeSet::new();
    for location in locations {
        if location.declaration != declaration {
            return Err("checked Runtime marker occurrence crosses declarations");
        }
        if !seen.insert(location) {
            return Err("checked Runtime marker repeats one structural occurrence");
        }
    }
    Ok(())
}

impl OrientedSubcontinuationPlanV1 {
    /// Bumped to `5` by `RT-LEXICAL-R3-FUSION-EMITTER` `DP`, which added the
    /// composition-time frame sequence to the computational-IH call encoding.
    /// A `4`-encoded plan does not carry that length prefix, so decoding one
    /// under these rules would read the following field as a count. The version
    /// is what turns that into a refusal instead of a misparse.
    ///
    /// Bumped to `7` by `LANG-RECURSIVE-CALLEE-MULTI-ROOT-SEGMENT`, which
    /// replaced the recursive call's single callee segment with a counted list
    /// of checked alternatives.
    pub const REPRESENTATION_RULE_VERSION: u32 = 7;

    pub fn canonical_bytes(&self) -> Vec<u8> {
        let mut out = ORIENTED_SUBCONTINUATION_PLAN_V1_HEADER.to_vec();
        put_u32(&mut out, self.representation_rule_version);
        put_u64(&mut out, self.frames.len() as u64);
        for frame in &self.frames {
            put_u64(&mut out, frame.frame_id);
            put_u64(&mut out, frame.segment_site_id);
            put_bytes(&mut out, frame.declaration.as_bytes());
            put_u64(&mut out, frame.checked_occurrence_path.len() as u64);
            for value in &frame.checked_occurrence_path {
                put_u64(&mut out, *value);
            }
            put_u64(&mut out, frame.semantic_position);
            put_host_match_ordinal(&mut out, frame.host_match_ordinal);
            put_bytes(&mut out, &frame.input_interface.canonical);
            put_bytes(&mut out, &frame.output_interface.canonical);
            put_u64(&mut out, frame.runtime_frame_fingerprint);
            put_u64(&mut out, frame.occurrence_binding_fingerprint);
            match frame.control_witness {
                OrientedControlWitnessV1::DistinguishedRoot => out.push(0),
                OrientedControlWitnessV1::ParentFrame(parent) => {
                    out.push(1);
                    put_u64(&mut out, parent);
                }
            }
        }
        put_u64(&mut out, self.recursive_calls.len() as u64);
        for call in &self.recursive_calls {
            put_u64(&mut out, call.call_template_id);
            put_bytes(&mut out, call.declaration.as_bytes());
            put_u64(&mut out, call.checked_occurrence_path.len() as u64);
            for value in &call.checked_occurrence_path {
                put_u64(&mut out, *value);
            }
            put_bytes(&mut out, call.callee.as_bytes());
            put_u64(&mut out, call.level_instantiation.len() as u64);
            for level in &call.level_instantiation {
                put_bytes(&mut out, level);
            }
            put_bytes(&mut out, call.recursion_group.as_bytes());
            put_u64(&mut out, call.scc_index);
            out.push(call.admission);
            put_u64(&mut out, call.arity);
            put_u64(&mut out, call.local_telescope.len() as u64);
            for entry in &call.local_telescope {
                put_bytes(&mut out, &entry.canonical);
            }
            put_bytes(&mut out, &call.result_interface.canonical);
            put_callee_segments(&mut out, &call.callee_segments);
            put_bytes(&mut out, &call.caller_interface.canonical);
            put_marker_locations(&mut out, &call.runtime_marker_locations);
            put_u64(&mut out, call.occurrence_binding_fingerprint);
        }
        put_u64(&mut out, self.computational_ih_slots.len() as u64);
        for slot in &self.computational_ih_slots {
            put_u64(&mut out, slot.slot_template_id);
            put_bytes(&mut out, slot.declaration.as_bytes());
            put_u64(&mut out, slot.checked_match_ordinal);
            put_u64(&mut out, slot.checked_occurrence_path.len() as u64);
            for value in &slot.checked_occurrence_path {
                put_u64(&mut out, *value);
            }
            put_u64(&mut out, slot.frame_template_id);
            put_bytes(&mut out, slot.constructor.as_bytes());
            put_u64(&mut out, slot.recursive_position);
            put_u64(&mut out, slot.method_binder_ordinal);
            put_ih_slot_target(&mut out, &slot.target);
            put_u64(&mut out, slot.local_telescope.len() as u64);
            for entry in &slot.local_telescope {
                put_bytes(&mut out, &entry.canonical);
            }
            put_bytes(&mut out, &slot.ih_interface.canonical);
            put_u64(&mut out, slot.segment_site_id);
            put_u64(&mut out, slot.frame_templates.len() as u64);
            for frame in &slot.frame_templates {
                put_u64(&mut out, *frame);
            }
            put_bytes(&mut out, &slot.input_interface.canonical);
            put_bytes(&mut out, &slot.output_interface.canonical);
            put_marker_locations(&mut out, &slot.runtime_marker_locations);
            put_u64(&mut out, slot.occurrence_binding_fingerprint);
        }
        put_u64(&mut out, self.computational_ih_calls.len() as u64);
        for call in &self.computational_ih_calls {
            put_u64(&mut out, call.call_template_id);
            put_bytes(&mut out, call.declaration.as_bytes());
            put_u64(&mut out, call.checked_occurrence_path.len() as u64);
            for value in &call.checked_occurrence_path {
                put_u64(&mut out, *value);
            }
            put_u64(&mut out, call.slot_template_id);
            put_u64(&mut out, call.arity);
            put_u64(&mut out, call.local_telescope.len() as u64);
            for entry in &call.local_telescope {
                put_bytes(&mut out, &entry.canonical);
            }
            put_bytes(&mut out, &call.result_interface.canonical);
            put_u64(&mut out, call.callee_segment_site_id);
            put_u64(&mut out, call.callee_frame_templates.len() as u64);
            for frame in &call.callee_frame_templates {
                put_u64(&mut out, *frame);
            }
            // `DP` — the composition-time sequence travels with the ordinary
            // one. Length-prefixed like every other sequence here, so an empty
            // one costs a zero and round-trips as `Vec::new()`.
            put_u64(&mut out, call.composed_frame_templates.len() as u64);
            for frame in &call.composed_frame_templates {
                put_u64(&mut out, *frame);
            }
            put_optional_u64(&mut out, call.parent_frame_template_id);
            put_optional_u64(&mut out, call.parent_segment_site_id);
            put_bytes(&mut out, &call.caller_interface.canonical);
            put_marker_locations(&mut out, &call.runtime_marker_locations);
            put_u64(&mut out, call.occurrence_binding_fingerprint);
        }
        out
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, &'static str> {
        let Some(mut bytes) = bytes.strip_prefix(ORIENTED_SUBCONTINUATION_PLAN_V1_HEADER) else {
            return Err("missing OrientedSubcontinuationPlanV1 header");
        };
        let representation_rule_version = take_u32(&mut bytes)?;
        if representation_rule_version != Self::REPRESENTATION_RULE_VERSION {
            return Err("unsupported OrientedSubcontinuationPlanV1 representation rule version");
        }
        let count = usize::try_from(take_u64(&mut bytes)?)
            .map_err(|_| "OrientedSubcontinuationPlanV1 frame count overflows usize")?;
        let mut frames = Vec::with_capacity(count);
        for _ in 0..count {
            let frame_id = take_u64(&mut bytes)?;
            let segment_site_id = take_u64(&mut bytes)?;
            let declaration = String::from_utf8(take_bytes(&mut bytes)?.to_vec())
                .map_err(|_| "oriented subcontinuation declaration is not UTF-8")?;
            let path_len = usize::try_from(take_u64(&mut bytes)?)
                .map_err(|_| "oriented subcontinuation occurrence path overflows usize")?;
            let mut checked_occurrence_path = Vec::with_capacity(path_len);
            for _ in 0..path_len {
                checked_occurrence_path.push(take_u64(&mut bytes)?);
            }
            let semantic_position = take_u64(&mut bytes)?;
            let host_match_ordinal = match take_plan_tag(&mut bytes)? {
                0 => None,
                1 => Some(take_u64(&mut bytes)?),
                _ => return Err("invalid checked host match ordinal tag"),
            };
            let input_interface = CheckedAnswerInterfaceV1::new(take_bytes(&mut bytes)?.to_vec())?;
            let output_interface = CheckedAnswerInterfaceV1::new(take_bytes(&mut bytes)?.to_vec())?;
            let runtime_frame_fingerprint = take_u64(&mut bytes)?;
            let occurrence_binding_fingerprint = take_u64(&mut bytes)?;
            let (tag, tail) = bytes
                .split_first()
                .ok_or("truncated oriented subcontinuation control witness")?;
            bytes = tail;
            let control_witness = match tag {
                0 => OrientedControlWitnessV1::DistinguishedRoot,
                1 => OrientedControlWitnessV1::ParentFrame(take_u64(&mut bytes)?),
                _ => return Err("unknown oriented subcontinuation control witness"),
            };
            frames.push(OrientedSubcontinuationFramePlanV1 {
                frame_id,
                segment_site_id,
                declaration,
                checked_occurrence_path,
                semantic_position,
                host_match_ordinal,
                input_interface,
                output_interface,
                runtime_frame_fingerprint,
                occurrence_binding_fingerprint,
                control_witness,
            });
        }
        let call_count = usize::try_from(take_u64(&mut bytes)?)
            .map_err(|_| "recursive invocation template count overflows usize")?;
        let mut recursive_calls = Vec::with_capacity(call_count);
        for _ in 0..call_count {
            let call_template_id = take_u64(&mut bytes)?;
            let declaration = String::from_utf8(take_bytes(&mut bytes)?.to_vec())
                .map_err(|_| "recursive invocation declaration is not UTF-8")?;
            let path_len = usize::try_from(take_u64(&mut bytes)?)
                .map_err(|_| "recursive invocation occurrence path overflows usize")?;
            let mut checked_occurrence_path = Vec::with_capacity(path_len);
            for _ in 0..path_len {
                checked_occurrence_path.push(take_u64(&mut bytes)?);
            }
            let callee = String::from_utf8(take_bytes(&mut bytes)?.to_vec())
                .map_err(|_| "recursive invocation callee is not UTF-8")?;
            let level_count = usize::try_from(take_u64(&mut bytes)?)
                .map_err(|_| "recursive invocation level count overflows usize")?;
            let mut level_instantiation = Vec::with_capacity(level_count);
            for _ in 0..level_count {
                level_instantiation.push(take_bytes(&mut bytes)?.to_vec());
            }
            let recursion_group = String::from_utf8(take_bytes(&mut bytes)?.to_vec())
                .map_err(|_| "recursive invocation group is not UTF-8")?;
            let scc_index = take_u64(&mut bytes)?;
            let (admission, tail) = bytes
                .split_first()
                .ok_or("truncated recursive invocation admission")?;
            bytes = tail;
            let admission = *admission;
            let arity = take_u64(&mut bytes)?;
            let telescope_len = usize::try_from(take_u64(&mut bytes)?)
                .map_err(|_| "recursive invocation telescope length overflows usize")?;
            let mut local_telescope = Vec::with_capacity(telescope_len);
            for _ in 0..telescope_len {
                local_telescope.push(CheckedAnswerInterfaceV1::new(
                    take_bytes(&mut bytes)?.to_vec(),
                )?);
            }
            let result_interface = CheckedAnswerInterfaceV1::new(take_bytes(&mut bytes)?.to_vec())?;
            let callee_segments = take_callee_segments(&mut bytes)?;
            let caller_interface = CheckedAnswerInterfaceV1::new(take_bytes(&mut bytes)?.to_vec())?;
            let runtime_marker_locations = take_marker_locations(&mut bytes)?;
            let occurrence_binding_fingerprint = take_u64(&mut bytes)?;
            recursive_calls.push(CheckedRecursiveInvocationTemplateV1 {
                call_template_id,
                declaration,
                checked_occurrence_path,
                callee,
                level_instantiation,
                recursion_group,
                scc_index,
                admission,
                arity,
                local_telescope,
                result_interface,
                callee_segments,
                caller_interface,
                runtime_marker_locations,
                occurrence_binding_fingerprint,
            });
        }
        let slot_count = usize::try_from(take_u64(&mut bytes)?)
            .map_err(|_| "computational IH slot count overflows usize")?;
        let mut computational_ih_slots = Vec::with_capacity(slot_count);
        for _ in 0..slot_count {
            let slot_template_id = take_u64(&mut bytes)?;
            let declaration = String::from_utf8(take_bytes(&mut bytes)?.to_vec())
                .map_err(|_| "computational IH slot declaration is not UTF-8")?;
            let checked_match_ordinal = take_u64(&mut bytes)?;
            let path_len = usize::try_from(take_u64(&mut bytes)?)
                .map_err(|_| "computational IH slot occurrence path overflows usize")?;
            let mut checked_occurrence_path = Vec::with_capacity(path_len);
            for _ in 0..path_len {
                checked_occurrence_path.push(take_u64(&mut bytes)?);
            }
            let frame_template_id = take_u64(&mut bytes)?;
            let constructor = String::from_utf8(take_bytes(&mut bytes)?.to_vec())
                .map_err(|_| "computational IH slot constructor is not UTF-8")?;
            let recursive_position = take_u64(&mut bytes)?;
            let method_binder_ordinal = take_u64(&mut bytes)?;
            let target = match take_plan_tag(&mut bytes)? {
                0 => CheckedComputationalIHSlotTarget::SameFrame,
                2 => CheckedComputationalIHSlotTarget::LiftedHost {
                    owner: String::from_utf8(take_bytes(&mut bytes)?.to_vec())
                        .map_err(|_| "checked lifted host owner is not UTF-8")?,
                    host_match_ordinal: take_u64(&mut bytes)?,
                    child: take_u64(&mut bytes)?,
                },
                _ => return Err("invalid checked computational IH slot target tag"),
            };
            let telescope_len = usize::try_from(take_u64(&mut bytes)?)
                .map_err(|_| "computational IH slot telescope length overflows usize")?;
            let mut local_telescope = Vec::with_capacity(telescope_len);
            for _ in 0..telescope_len {
                local_telescope.push(CheckedAnswerInterfaceV1::new(
                    take_bytes(&mut bytes)?.to_vec(),
                )?);
            }
            let ih_interface = CheckedAnswerInterfaceV1::new(take_bytes(&mut bytes)?.to_vec())?;
            let segment_site_id = take_u64(&mut bytes)?;
            let frame_count = usize::try_from(take_u64(&mut bytes)?)
                .map_err(|_| "computational IH slot frame count overflows usize")?;
            let mut frame_templates = Vec::with_capacity(frame_count);
            for _ in 0..frame_count {
                frame_templates.push(take_u64(&mut bytes)?);
            }
            let input_interface = CheckedAnswerInterfaceV1::new(take_bytes(&mut bytes)?.to_vec())?;
            let output_interface = CheckedAnswerInterfaceV1::new(take_bytes(&mut bytes)?.to_vec())?;
            let runtime_marker_locations = take_marker_locations(&mut bytes)?;
            let occurrence_binding_fingerprint = take_u64(&mut bytes)?;
            computational_ih_slots.push(CheckedComputationalIHSlotTemplateV1 {
                slot_template_id,
                declaration,
                checked_match_ordinal,
                checked_occurrence_path,
                frame_template_id,
                constructor,
                recursive_position,
                method_binder_ordinal,
                target,
                local_telescope,
                ih_interface,
                segment_site_id,
                frame_templates,
                input_interface,
                output_interface,
                runtime_marker_locations,
                occurrence_binding_fingerprint,
            });
        }
        let ih_call_count = usize::try_from(take_u64(&mut bytes)?)
            .map_err(|_| "computational IH call count overflows usize")?;
        let mut computational_ih_calls = Vec::with_capacity(ih_call_count);
        for _ in 0..ih_call_count {
            let call_template_id = take_u64(&mut bytes)?;
            let declaration = String::from_utf8(take_bytes(&mut bytes)?.to_vec())
                .map_err(|_| "computational IH call declaration is not UTF-8")?;
            let path_len = usize::try_from(take_u64(&mut bytes)?)
                .map_err(|_| "computational IH call occurrence path overflows usize")?;
            let mut checked_occurrence_path = Vec::with_capacity(path_len);
            for _ in 0..path_len {
                checked_occurrence_path.push(take_u64(&mut bytes)?);
            }
            let slot_template_id = take_u64(&mut bytes)?;
            let arity = take_u64(&mut bytes)?;
            let telescope_len = usize::try_from(take_u64(&mut bytes)?)
                .map_err(|_| "computational IH call telescope length overflows usize")?;
            let mut local_telescope = Vec::with_capacity(telescope_len);
            for _ in 0..telescope_len {
                local_telescope.push(CheckedAnswerInterfaceV1::new(
                    take_bytes(&mut bytes)?.to_vec(),
                )?);
            }
            let result_interface = CheckedAnswerInterfaceV1::new(take_bytes(&mut bytes)?.to_vec())?;
            let callee_segment_site_id = take_u64(&mut bytes)?;
            let frame_count = usize::try_from(take_u64(&mut bytes)?)
                .map_err(|_| "computational IH call frame count overflows usize")?;
            let mut callee_frame_templates = Vec::with_capacity(frame_count);
            for _ in 0..frame_count {
                callee_frame_templates.push(take_u64(&mut bytes)?);
            }
            let composed_count = usize::try_from(take_u64(&mut bytes)?)
                .map_err(|_| "computational IH call composed frame count overflows usize")?;
            let mut composed_frame_templates = Vec::with_capacity(composed_count);
            for _ in 0..composed_count {
                composed_frame_templates.push(take_u64(&mut bytes)?);
            }
            let parent_frame_template_id = take_optional_u64(&mut bytes)?;
            let parent_segment_site_id = take_optional_u64(&mut bytes)?;
            let caller_interface = CheckedAnswerInterfaceV1::new(take_bytes(&mut bytes)?.to_vec())?;
            let runtime_marker_locations = take_marker_locations(&mut bytes)?;
            let occurrence_binding_fingerprint = take_u64(&mut bytes)?;
            computational_ih_calls.push(CheckedComputationalIHCallTemplateV1 {
                call_template_id,
                declaration,
                checked_occurrence_path,
                slot_template_id,
                arity,
                local_telescope,
                result_interface,
                callee_segment_site_id,
                callee_frame_templates,
                composed_frame_templates,
                parent_frame_template_id,
                parent_segment_site_id,
                caller_interface,
                runtime_marker_locations,
                occurrence_binding_fingerprint,
            });
        }
        if !bytes.is_empty() {
            return Err("OrientedSubcontinuationPlanV1 has trailing bytes");
        }
        let plan = Self {
            representation_rule_version,
            frames,
            recursive_calls,
            computational_ih_slots,
            computational_ih_calls,
        };
        plan.validate()?;
        Ok(plan)
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        let mut frame_ids = BTreeSet::new();
        let mut positions = BTreeSet::new();
        for frame in &self.frames {
            if !frame_ids.insert(frame.frame_id) {
                return Err("OrientedSubcontinuationPlanV1 repeats a frame identity");
            }
            if !positions.insert(frame.semantic_position) {
                return Err("OrientedSubcontinuationPlanV1 repeats a semantic position");
            }
            if frame.occurrence_binding_fingerprint
                != compiler_private_oriented_occurrence_binding_fingerprint(frame)
            {
                return Err("oriented subcontinuation occurrence binding is inconsistent");
            }
        }
        let mut call_ids = BTreeSet::new();
        for call in &self.recursive_calls {
            if !call_ids.insert(call.call_template_id) {
                return Err("OrientedSubcontinuationPlanV1 repeats a recursive call template");
            }
            if call.arity == 0 || call.callee_segments.is_empty() {
                return Err("recursive call template is partial or has no callee segment");
            }
            validate_marker_locations(&call.declaration, &call.runtime_marker_locations)?;
            if call.occurrence_binding_fingerprint
                != compiler_private_recursive_call_binding_fingerprint(call)
            {
                return Err("recursive call template occurrence binding is inconsistent");
            }
            // `LANG-RECURSIVE-CALLEE-MULTI-ROOT-SEGMENT` — every alternative is
            // a whole checked segment of the callee, each opens at its own
            // distinguished root, and together they are every callee frame,
            // so an alternative cannot be dropped, merged or invented.
            let mut segment_sites = BTreeSet::new();
            let mut covered = BTreeSet::new();
            for alternative in &call.callee_segments {
                if alternative.frame_templates.is_empty() {
                    return Err("recursive call template has an empty callee segment");
                }
                if !segment_sites.insert(alternative.segment_site_id) {
                    return Err("recursive call template repeats a callee segment");
                }
                let mut callee_frames = Vec::with_capacity(alternative.frame_templates.len());
                for frame_id in &alternative.frame_templates {
                    let frame = self
                        .frames
                        .iter()
                        .find(|frame| frame.frame_id == *frame_id)
                        .ok_or("recursive call template names a stale callee frame")?;
                    if frame.segment_site_id != alternative.segment_site_id
                        || frame.declaration != call.callee
                    {
                        return Err("recursive call template callee binding is inconsistent");
                    }
                    if !covered.insert(*frame_id) {
                        return Err("recursive call template repeats a callee frame");
                    }
                    callee_frames.push(frame);
                }
                callee_frames.sort_by_key(|frame| frame.semantic_position);
                let (root, inner) = callee_frames.split_last().expect("nonempty alternative");
                if root.control_witness != OrientedControlWitnessV1::DistinguishedRoot
                    || inner.iter().any(|frame| {
                        frame.control_witness == OrientedControlWitnessV1::DistinguishedRoot
                    })
                {
                    return Err("recursive call template callee segment has no single root");
                }
                if root.output_interface != call.result_interface
                    || call.result_interface != call.caller_interface
                {
                    return Err("recursive call template checked endpoints do not compose");
                }
            }
            if self
                .frames
                .iter()
                .filter(|frame| frame.declaration == call.callee)
                .any(|frame| !covered.contains(&frame.frame_id))
            {
                return Err("recursive call template omits a callee segment");
            }
        }
        let mut slot_ids = BTreeSet::new();
        for slot in &self.computational_ih_slots {
            if !slot_ids.insert(slot.slot_template_id) {
                return Err("OrientedSubcontinuationPlanV1 repeats a computational IH slot");
            }
            match &slot.target {
                CheckedComputationalIHSlotTarget::SameFrame => {
                    if !slot.frame_templates.contains(&slot.frame_template_id) {
                        return Err("computational IH slot has no exact frame template");
                    }
                }
                CheckedComputationalIHSlotTarget::LiftedHost { owner, host_match_ordinal, .. } => {
                    if slot.declaration != *owner {
                        return Err("lifted-host IH slot names a foreign checked owner");
                    }
                    let host = compiler_private_lifted_host_frame(
                        &self.frames, slot.frame_template_id, owner, *host_match_ordinal,
                    ).ok_or("lifted-host IH slot has no exact lexical host frame")?;
                    if slot.frame_templates != [host.frame_id] {
                        return Err("lifted-host IH slot frame sequence is inconsistent");
                    }
                }
            }
            validate_marker_locations(&slot.declaration, &slot.runtime_marker_locations)?;
            if slot.occurrence_binding_fingerprint
                != compiler_private_computational_ih_slot_binding_fingerprint(slot)
            {
                return Err("computational IH slot occurrence binding is inconsistent");
            }
            for frame_id in &slot.frame_templates {
                let frame = self
                    .frame(*frame_id)
                    .ok_or("computational IH slot names a stale frame template")?;
                if frame.segment_site_id != slot.segment_site_id {
                    return Err("computational IH slot crosses a checked segment");
                }
            }
        }
        let mut ih_call_ids = BTreeSet::new();
        for call in &self.computational_ih_calls {
            if !ih_call_ids.insert(call.call_template_id) {
                return Err("OrientedSubcontinuationPlanV1 repeats a computational IH call");
            }
            let slot = self
                .computational_ih_slot(call.slot_template_id)
                .ok_or("computational IH call names a stale slot template")?;
            validate_marker_locations(&call.declaration, &call.runtime_marker_locations)?;
            if call.callee_frame_templates.is_empty()
                || call.callee_segment_site_id != slot.segment_site_id
                || call.callee_frame_templates != slot.frame_templates
                || call.occurrence_binding_fingerprint
                    != compiler_private_computational_ih_call_binding_fingerprint(call)
            {
                return Err("computational IH call binding is inconsistent");
            }
            if call
                .callee_frame_templates
                .iter()
                .any(|frame| self.frame(*frame).is_none())
            {
                return Err("computational IH call names a stale callee frame");
            }
            // ---- `RT-LEXICAL-R3-FUSION-EMITTER` `DP` — the composition-time
            // ---- sequence, checked to the same standard as the ordinary one.
            //
            // An empty sequence is the ordinary state and says the checked
            // source establishes no composition-time membership here. A
            // non-empty one is an authored claim, and every way it could be
            // vacuous or ambiguous is refused rather than tolerated: a stale
            // frame, a repeat inside itself, an overlap with the ordinary
            // sequence (which would instantiate one identity twice and be
            // caught later as a Runtime error rather than a plan defect), and a
            // frame from a different checked segment.
            //
            // The segment-site equality is a CLOSURE on an authored claim, not
            // the source of it. Sharing a site never makes a frame a member —
            // this only refuses a claim that a frame outside the segment is one.
            let mut composed_seen = BTreeSet::new();
            for frame_id in &call.composed_frame_templates {
                let frame = self
                    .frame(*frame_id)
                    .ok_or("computational IH call names a stale composed frame")?;
                if !composed_seen.insert(*frame_id) {
                    return Err("computational IH call repeats a composed frame");
                }
                if call.callee_frame_templates.contains(frame_id) {
                    return Err("computational IH call composes a frame it already names");
                }
                if frame.segment_site_id != call.callee_segment_site_id {
                    return Err("computational IH call composes a frame from another segment");
                }
            }
            match (call.parent_frame_template_id, call.parent_segment_site_id) {
                (Some(parent_id), Some(parent_segment)) => {
                    let parent = self
                        .frame(parent_id)
                        .ok_or("computational IH call names a stale parent frame")?;
                    if parent.segment_site_id != parent_segment
                        || parent_segment != call.callee_segment_site_id
                        || parent_id != slot.frame_template_id
                    {
                        return Err("computational IH call parent edge is inconsistent");
                    }
                    if call.result_interface != call.caller_interface {
                        return Err("computational IH call checked endpoints do not compose");
                    }
                }
                (None, None) => return Err("computational IH call parent edge is missing"),
                _ => return Err("computational IH call parent edge is incomplete"),
            }
        }
        let by_id = self
            .frames
            .iter()
            .map(|frame| (frame.frame_id, frame))
            .collect::<BTreeMap<_, _>>();
        let mut roots_by_segment = BTreeMap::<u64, usize>::new();
        let mut orientation_by_segment = BTreeMap::<u64, bool>::new();
        for frame in &self.frames {
            if let OrientedControlWitnessV1::ParentFrame(parent) = frame.control_witness {
                if parent == frame.frame_id || !by_id.contains_key(&parent) {
                    return Err("oriented subcontinuation parent witness is stale");
                }
                if by_id[&parent].segment_site_id != frame.segment_site_id {
                    return Err("oriented subcontinuation parent crosses a prompt region");
                }
                let parent_frame = by_id[&parent];
                let child_first = match frame.semantic_position.cmp(&parent_frame.semantic_position)
                {
                    std::cmp::Ordering::Less => true,
                    std::cmp::Ordering::Greater => false,
                    std::cmp::Ordering::Equal => {
                        return Err("oriented subcontinuation parent shares a semantic position");
                    }
                };
                if *orientation_by_segment
                    .entry(frame.segment_site_id)
                    .or_insert(child_first)
                    != child_first
                {
                    return Err(
                        "oriented subcontinuation prompt region mixes semantic orientations",
                    );
                }
                let (earlier, later) = if child_first {
                    (frame, parent_frame)
                } else {
                    (parent_frame, frame)
                };
                if earlier.output_interface != later.input_interface {
                    return Err("oriented subcontinuation checked endpoints do not compose");
                }
                let mut seen = BTreeSet::from([frame.frame_id]);
                let mut cursor = parent;
                loop {
                    if !seen.insert(cursor) {
                        return Err("oriented subcontinuation parent witnesses form a cycle");
                    }
                    match by_id
                        .get(&cursor)
                        .ok_or("oriented subcontinuation parent witness is stale")?
                        .control_witness
                    {
                        OrientedControlWitnessV1::DistinguishedRoot => break,
                        OrientedControlWitnessV1::ParentFrame(next) => cursor = next,
                    }
                }
            } else {
                *roots_by_segment.entry(frame.segment_site_id).or_default() += 1;
            }
        }
        let segments = self
            .frames
            .iter()
            .map(|frame| frame.segment_site_id)
            .collect::<BTreeSet<_>>();
        for segment in &segments {
            if roots_by_segment.get(segment).copied() != Some(1) {
                return Err("oriented subcontinuation prompt region has no unique root");
            }
        }
        Ok(())
    }

    pub fn transport_hash(&self) -> u64 {
        fnv1a_64(&self.canonical_bytes())
    }

    pub fn frame(&self, frame_id: u64) -> Option<&OrientedSubcontinuationFramePlanV1> {
        self.frames.iter().find(|frame| frame.frame_id == frame_id)
    }

    pub fn recursive_call(
        &self,
        call_template_id: u64,
    ) -> Option<&CheckedRecursiveInvocationTemplateV1> {
        self.recursive_calls
            .iter()
            .find(|call| call.call_template_id == call_template_id)
    }

    pub fn computational_ih_slot(
        &self,
        slot_template_id: u64,
    ) -> Option<&CheckedComputationalIHSlotTemplateV1> {
        self.computational_ih_slots
            .iter()
            .find(|slot| slot.slot_template_id == slot_template_id)
    }

    pub fn computational_ih_call(
        &self,
        call_template_id: u64,
    ) -> Option<&CheckedComputationalIHCallTemplateV1> {
        self.computational_ih_calls
            .iter()
            .find(|call| call.call_template_id == call_template_id)
    }
}

/// Resolve the checked owner-local identity along the emitting frame's
/// checked control path. An identical occurrence in a different inlining is
/// not an ancestor and must not supply a target.
#[doc(hidden)]
pub fn compiler_private_lifted_host_frame<'a>(
    frames: &'a [OrientedSubcontinuationFramePlanV1],
    emitting_frame_id: u64,
    owner: &str,
    host_match_ordinal: u64,
) -> Option<&'a OrientedSubcontinuationFramePlanV1> {
    let emitting = frames.iter().find(|frame| frame.frame_id == emitting_frame_id)?;
    let mut witness = &emitting.control_witness;
    let mut target = None;
    let mut seen = BTreeSet::from([emitting_frame_id]);
    while let OrientedControlWitnessV1::ParentFrame(id) = witness {
        if !seen.insert(*id) {
            return None;
        }
        let ancestor = frames.iter().find(|frame| frame.frame_id == *id)?;
        if ancestor.declaration == owner && ancestor.host_match_ordinal == Some(host_match_ordinal) {
            let suffix = emitting.checked_occurrence_path.strip_prefix(ancestor.checked_occurrence_path.as_slice())?;
            if target.is_some() || !matches!(suffix, [20 | 1, _, ..]) {
                return None;
            }
            target = Some(ancestor);
        }
        witness = &ancestor.control_witness;
    }
    target
}

#[doc(hidden)]
pub fn compiler_private_computational_ih_slot_binding_fingerprint(
    slot: &CheckedComputationalIHSlotTemplateV1,
) -> u64 {
    let mut bytes = b"CheckedComputationalIHSlotOccurrenceV1\0".to_vec();
    put_u64(&mut bytes, slot.slot_template_id);
    put_bytes(&mut bytes, slot.declaration.as_bytes());
    put_u64(&mut bytes, slot.checked_match_ordinal);
    for value in &slot.checked_occurrence_path {
        put_u64(&mut bytes, *value);
    }
    put_u64(&mut bytes, slot.frame_template_id);
    put_bytes(&mut bytes, slot.constructor.as_bytes());
    put_u64(&mut bytes, slot.recursive_position);
    put_u64(&mut bytes, slot.method_binder_ordinal);
    put_ih_slot_target(&mut bytes, &slot.target);
    for entry in &slot.local_telescope {
        put_bytes(&mut bytes, &entry.canonical);
    }
    put_bytes(&mut bytes, &slot.ih_interface.canonical);
    put_u64(&mut bytes, slot.segment_site_id);
    for frame in &slot.frame_templates {
        put_u64(&mut bytes, *frame);
    }
    put_bytes(&mut bytes, &slot.input_interface.canonical);
    put_bytes(&mut bytes, &slot.output_interface.canonical);
    put_marker_locations(&mut bytes, &slot.runtime_marker_locations);
    fnv1a_64(&bytes)
}

#[doc(hidden)]
pub fn compiler_private_computational_ih_call_binding_fingerprint(
    call: &CheckedComputationalIHCallTemplateV1,
) -> u64 {
    let mut bytes = b"CheckedComputationalIHCallOccurrenceV1\0".to_vec();
    put_u64(&mut bytes, call.call_template_id);
    put_bytes(&mut bytes, call.declaration.as_bytes());
    for value in &call.checked_occurrence_path {
        put_u64(&mut bytes, *value);
    }
    put_u64(&mut bytes, call.slot_template_id);
    put_u64(&mut bytes, call.arity);
    for entry in &call.local_telescope {
        put_bytes(&mut bytes, &entry.canonical);
    }
    put_bytes(&mut bytes, &call.result_interface.canonical);
    put_u64(&mut bytes, call.callee_segment_site_id);
    for frame in &call.callee_frame_templates {
        put_u64(&mut bytes, *frame);
    }
    // `DP` — length-prefixed, unlike the sequence above it. Two sequences run
    // back to back here, so concatenating them unprefixed would let
    // `([0], [1])` and `([0, 1], [])` hash identically and a composition-time
    // member would be indistinguishable from an ordinary one to the binding
    // fingerprint. The ordinary sequence keeps its historical unprefixed
    // encoding; only the new neighbour needs the separator.
    put_u64(&mut bytes, call.composed_frame_templates.len() as u64);
    for frame in &call.composed_frame_templates {
        put_u64(&mut bytes, *frame);
    }
    put_optional_u64(&mut bytes, call.parent_frame_template_id);
    put_optional_u64(&mut bytes, call.parent_segment_site_id);
    put_bytes(&mut bytes, &call.caller_interface.canonical);
    put_marker_locations(&mut bytes, &call.runtime_marker_locations);
    fnv1a_64(&bytes)
}

#[doc(hidden)]
pub fn compiler_private_recursive_call_binding_fingerprint(
    call: &CheckedRecursiveInvocationTemplateV1,
) -> u64 {
    let mut bytes = b"CheckedRecursiveInvocationOccurrenceV1\0".to_vec();
    put_u64(&mut bytes, call.call_template_id);
    put_bytes(&mut bytes, call.declaration.as_bytes());
    put_u64(&mut bytes, call.checked_occurrence_path.len() as u64);
    for value in &call.checked_occurrence_path {
        put_u64(&mut bytes, *value);
    }
    put_bytes(&mut bytes, call.callee.as_bytes());
    for level in &call.level_instantiation {
        put_bytes(&mut bytes, level);
    }
    put_bytes(&mut bytes, call.recursion_group.as_bytes());
    put_u64(&mut bytes, call.scc_index);
    bytes.push(call.admission);
    put_u64(&mut bytes, call.arity);
    for entry in &call.local_telescope {
        put_bytes(&mut bytes, &entry.canonical);
    }
    put_bytes(&mut bytes, &call.result_interface.canonical);
    put_callee_segments(&mut bytes, &call.callee_segments);
    put_bytes(&mut bytes, &call.caller_interface.canonical);
    put_marker_locations(&mut bytes, &call.runtime_marker_locations);
    fnv1a_64(&bytes)
}

#[doc(hidden)]
pub fn compiler_private_oriented_occurrence_binding_fingerprint(
    frame: &OrientedSubcontinuationFramePlanV1,
) -> u64 {
    let mut bytes = b"OrientedSubcontinuationOccurrenceV1\0".to_vec();
    put_u64(&mut bytes, frame.frame_id);
    put_u64(&mut bytes, frame.segment_site_id);
    put_bytes(&mut bytes, frame.declaration.as_bytes());
    put_u64(&mut bytes, frame.checked_occurrence_path.len() as u64);
    for value in &frame.checked_occurrence_path {
        put_u64(&mut bytes, *value);
    }
    put_u64(&mut bytes, frame.semantic_position);
    put_host_match_ordinal(&mut bytes, frame.host_match_ordinal);
    put_bytes(&mut bytes, &frame.input_interface.canonical);
    put_bytes(&mut bytes, &frame.output_interface.canonical);
    put_u64(&mut bytes, frame.runtime_frame_fingerprint);
    match frame.control_witness {
        OrientedControlWitnessV1::DistinguishedRoot => bytes.push(0),
        OrientedControlWitnessV1::ParentFrame(parent) => {
            bytes.push(1);
            put_u64(&mut bytes, parent);
        }
    }
    fnv1a_64(&bytes)
}

fn put_u32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_be_bytes());
}

fn take_plan_tag(bytes: &mut &[u8]) -> Result<u8, &'static str> {
    let (tag, rest) = bytes.split_first().ok_or("truncated checked plan tag")?;
    *bytes = rest;
    Ok(*tag)
}

fn put_host_match_ordinal(bytes: &mut Vec<u8>, ordinal: Option<u64>) {
    match ordinal {
        None => bytes.push(0),
        Some(ordinal) => {
            bytes.push(1);
            put_u64(bytes, ordinal);
        }
    }
}

fn put_ih_slot_target(bytes: &mut Vec<u8>, target: &CheckedComputationalIHSlotTarget) {
    match target {
        CheckedComputationalIHSlotTarget::SameFrame => bytes.push(0),
        CheckedComputationalIHSlotTarget::LiftedHost { owner, host_match_ordinal, child } => {
            // Tag `1` was this form without its child; decoding refuses it.
            bytes.push(2);
            put_bytes(bytes, owner.as_bytes());
            put_u64(bytes, *host_match_ordinal);
            put_u64(bytes, *child);
        }
    }
}

fn put_u64(out: &mut Vec<u8>, value: u64) {
    out.extend_from_slice(&value.to_be_bytes());
}

fn put_optional_u64(out: &mut Vec<u8>, value: Option<u64>) {
    match value {
        None => out.push(0),
        Some(value) => {
            out.push(1);
            put_u64(out, value);
        }
    }
}

fn put_bytes(out: &mut Vec<u8>, bytes: &[u8]) {
    put_u64(out, bytes.len() as u64);
    out.extend_from_slice(bytes);
}

fn put_marker_locations(out: &mut Vec<u8>, locations: &[CheckedRuntimeMarkerLocationV1]) {
    put_u64(out, locations.len() as u64);
    for location in locations {
        put_bytes(out, location.declaration.as_bytes());
        put_u64(out, location.runtime_path.len() as u64);
        for edge in &location.runtime_path {
            put_u64(out, *edge);
        }
    }
}

/// `count`, then per alternative `segment_site_id, len, frames...`.
fn put_callee_segments(out: &mut Vec<u8>, segments: &[CheckedCalleeSegmentV1]) {
    put_u64(out, segments.len() as u64);
    for segment in segments {
        put_u64(out, segment.segment_site_id);
        put_u64(out, segment.frame_templates.len() as u64);
        for frame in &segment.frame_templates {
            put_u64(out, *frame);
        }
    }
}

fn take_callee_segments(bytes: &mut &[u8]) -> Result<Vec<CheckedCalleeSegmentV1>, &'static str> {
    let count = usize::try_from(take_u64(bytes)?)
        .map_err(|_| "recursive invocation callee segment count overflows usize")?;
    let mut segments = Vec::with_capacity(count);
    for _ in 0..count {
        let segment_site_id = take_u64(bytes)?;
        let frame_count = usize::try_from(take_u64(bytes)?)
            .map_err(|_| "recursive invocation frame count overflows usize")?;
        let mut frame_templates = Vec::with_capacity(frame_count);
        for _ in 0..frame_count {
            frame_templates.push(take_u64(bytes)?);
        }
        segments.push(CheckedCalleeSegmentV1 {
            segment_site_id,
            frame_templates,
        });
    }
    Ok(segments)
}

fn take_marker_locations(
    bytes: &mut &[u8],
) -> Result<Vec<CheckedRuntimeMarkerLocationV1>, &'static str> {
    let count = usize::try_from(take_u64(bytes)?)
        .map_err(|_| "checked Runtime marker location count overflows usize")?;
    let mut locations = Vec::with_capacity(count);
    for _ in 0..count {
        let declaration = String::from_utf8(take_bytes(bytes)?.to_vec())
            .map_err(|_| "checked Runtime marker declaration is not UTF-8")?;
        let path_len = usize::try_from(take_u64(bytes)?)
            .map_err(|_| "checked Runtime marker path length overflows usize")?;
        let mut runtime_path = Vec::with_capacity(path_len);
        for _ in 0..path_len {
            runtime_path.push(take_u64(bytes)?);
        }
        locations.push(CheckedRuntimeMarkerLocationV1 {
            declaration,
            runtime_path,
        });
    }
    Ok(locations)
}

fn take_u32(bytes: &mut &[u8]) -> Result<u32, &'static str> {
    let (head, tail) = bytes
        .split_at_checked(4)
        .ok_or("truncated oriented subcontinuation u32")?;
    *bytes = tail;
    Ok(u32::from_be_bytes(head.try_into().expect("exact width")))
}

fn take_optional_u64(bytes: &mut &[u8]) -> Result<Option<u64>, &'static str> {
    let (tag, tail) = bytes
        .split_first()
        .ok_or("truncated oriented subcontinuation optional u64")?;
    *bytes = tail;
    match tag {
        0 => Ok(None),
        1 => Ok(Some(take_u64(bytes)?)),
        _ => Err("invalid oriented subcontinuation optional u64 tag"),
    }
}

fn take_u64(bytes: &mut &[u8]) -> Result<u64, &'static str> {
    let (head, tail) = bytes
        .split_at_checked(8)
        .ok_or("truncated oriented subcontinuation u64")?;
    *bytes = tail;
    Ok(u64::from_be_bytes(head.try_into().expect("exact width")))
}

fn take_bytes<'a>(bytes: &mut &'a [u8]) -> Result<&'a [u8], &'static str> {
    let len = usize::try_from(take_u64(bytes)?)
        .map_err(|_| "oriented subcontinuation byte length overflows usize")?;
    let (head, tail) = bytes
        .split_at_checked(len)
        .ok_or("truncated oriented subcontinuation bytes")?;
    *bytes = tail;
    Ok(head)
}

/// `RT-NATIVE-IH-CONTINUATION-CLOSED-TEMPLATES`: the static identity of one
/// checked recursive-hypothesis binder of one computational eliminator branch.
/// It names code, so it is never a specialization, a function, or a Runtime
/// value.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ClosedIhContinuationKeyV1 {
    pub declaration: String,
    pub checked_match_ordinal: u64,
    pub constructor: String,
    pub method_binder_ordinal: u64,
    /// Which child of a pair, among those whose results share the binder.
    pub child: u64,
}

/// One member of the closed set: a checked IH slot of a host-spine `Vis`
/// method from which at least one zero-operand IH call escapes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClosedIhContinuationTemplateV1 {
    pub key: ClosedIhContinuationKeyV1,
    pub slot_template_id: u64,
    pub recursive_position: u64,
    /// The zero-operand call templates on this slot, ascending.
    pub escaping_calls: Vec<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClosedIhContinuationRefusalV1 {
    /// Two checked slots claim one key.
    KeyRepeats,
    /// The continuation names no checked computational-IH call template.
    NoCheckedCall,
    /// The IH call applies operands, so its value is not the escaping IH.
    NotEscaping,
    /// The IH's slot is not a method of the program's host-spine `Vis`.
    NotHostVisMethod,
}

impl ClosedIhContinuationRefusalV1 {
    pub fn reason(self) -> &'static str {
        match self {
            Self::KeyRepeats => "closed IH continuation key repeats across checked slots",
            Self::NoCheckedCall => {
                "IH continuation outside the closed template set: no checked IH call template"
            }
            Self::NotEscaping => {
                "IH continuation outside the closed template set: the IH call applies operands"
            }
            Self::NotHostVisMethod => {
                "IH continuation outside the closed template set: not a host-spine Vis method"
            }
        }
    }
}

/// The closed K-identity authority. Membership is enumerated once from the
/// planner-authored slot and call templates. Every call template gets a
/// verdict here; there is no fallback arm.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClosedIhContinuationSetV1 {
    templates: BTreeMap<ClosedIhContinuationKeyV1, ClosedIhContinuationTemplateV1>,
    verdicts: BTreeMap<u64, Result<ClosedIhContinuationKeyV1, ClosedIhContinuationRefusalV1>>,
}

fn child_of_slot(slot: &CheckedComputationalIHSlotTemplateV1) -> u64 {
    match slot.target {
        CheckedComputationalIHSlotTarget::SameFrame => 0,
        CheckedComputationalIHSlotTarget::LiftedHost { child, .. } => child,
    }
}

impl ClosedIhContinuationSetV1 {
    pub fn enumerate(
        plan: &OrientedSubcontinuationPlanV1,
        host_vis: &str,
    ) -> Result<Self, ClosedIhContinuationRefusalV1> {
        let mut keys = BTreeMap::new();
        for slot in &plan.computational_ih_slots {
            let key = ClosedIhContinuationKeyV1 {
                declaration: slot.declaration.clone(),
                checked_match_ordinal: slot.checked_match_ordinal,
                constructor: slot.constructor.clone(),
                method_binder_ordinal: slot.method_binder_ordinal,
                child: child_of_slot(slot),
            };
            if keys.insert(key, slot.slot_template_id).is_some() {
                return Err(ClosedIhContinuationRefusalV1::KeyRepeats);
            }
        }
        let mut templates = BTreeMap::new();
        let mut verdicts = BTreeMap::new();
        for call in &plan.computational_ih_calls {
            let verdict = match plan.computational_ih_slot(call.slot_template_id) {
                None => Err(ClosedIhContinuationRefusalV1::NoCheckedCall),
                Some(_) if call.arity != 0 => Err(ClosedIhContinuationRefusalV1::NotEscaping),
                Some(slot) if slot.constructor != host_vis => {
                    Err(ClosedIhContinuationRefusalV1::NotHostVisMethod)
                }
                Some(slot) => {
                    let key = ClosedIhContinuationKeyV1 {
                        declaration: slot.declaration.clone(),
                        checked_match_ordinal: slot.checked_match_ordinal,
                        constructor: slot.constructor.clone(),
                        method_binder_ordinal: slot.method_binder_ordinal,
                        child: child_of_slot(slot),
                    };
                    templates
                        .entry(key.clone())
                        .or_insert_with(|| ClosedIhContinuationTemplateV1 {
                            key: key.clone(),
                            slot_template_id: slot.slot_template_id,
                            recursive_position: slot.recursive_position,
                            escaping_calls: Vec::new(),
                        })
                        .escaping_calls
                        .push(call.call_template_id);
                    Ok(key)
                }
            };
            verdicts.insert(call.call_template_id, verdict);
        }
        for template in templates.values_mut() {
            template.escaping_calls.sort_unstable();
        }
        Ok(Self {
            templates,
            verdicts,
        })
    }

    pub fn templates(&self) -> impl Iterator<Item = &ClosedIhContinuationTemplateV1> {
        self.templates.values()
    }

    /// The arm resume reads, selected by the escaping IH's checked call
    /// template. Every other continuation refuses with its named reason.
    pub fn arm(
        &self,
        call_template_id: u64,
    ) -> Result<&ClosedIhContinuationTemplateV1, ClosedIhContinuationRefusalV1> {
        match self.verdicts.get(&call_template_id) {
            None => Err(ClosedIhContinuationRefusalV1::NoCheckedCall),
            Some(Err(refusal)) => Err(*refusal),
            Some(Ok(key)) => Ok(&self.templates[key]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn interface(name: &[u8]) -> CheckedAnswerInterfaceV1 {
        let mut canonical = CHECKED_ANSWER_INTERFACE_V1_HEADER.to_vec();
        canonical.extend_from_slice(name);
        CheckedAnswerInterfaceV1::new(canonical).unwrap()
    }

    fn frame(id: u64, parent: Option<u64>) -> OrientedSubcontinuationFramePlanV1 {
        let mut frame = OrientedSubcontinuationFramePlanV1 {
            frame_id: id,
            segment_site_id: 10,
            declaration: "pkg::main".to_string(),
            checked_occurrence_path: vec![id],
            semantic_position: id,
            host_match_ordinal: None,
            input_interface: interface(&[id as u8]),
            output_interface: interface(&[id as u8 + 1]),
            runtime_frame_fingerprint: id + 20,
            occurrence_binding_fingerprint: 0,
            control_witness: parent.map_or(
                OrientedControlWitnessV1::DistinguishedRoot,
                OrientedControlWitnessV1::ParentFrame,
            ),
        };
        frame.occurrence_binding_fingerprint =
            compiler_private_oriented_occurrence_binding_fingerprint(&frame);
        frame
    }

    fn computational_ih_plan() -> OrientedSubcontinuationPlanV1 {
        let frames = vec![frame(0, None), frame(1, Some(0))];
        let mut slots = Vec::new();
        let mut calls = Vec::new();
        for frame_id in 0..=1 {
            let slot_template_id = 20 + frame_id;
            let mut slot = CheckedComputationalIHSlotTemplateV1 {
                slot_template_id,
                declaration: "pkg::main".to_string(),
                checked_match_ordinal: frame_id,
                checked_occurrence_path: vec![2, frame_id],
                frame_template_id: frame_id,
                constructor: format!("Ctor{frame_id}"),
                recursive_position: 0,
                method_binder_ordinal: 0,
                target: CheckedComputationalIHSlotTarget::SameFrame,
                local_telescope: Vec::new(),
                ih_interface: interface(&[frame_id as u8]),
                segment_site_id: 10,
                frame_templates: vec![frame_id],
                input_interface: interface(&[frame_id as u8]),
                output_interface: interface(&[frame_id as u8 + 1]),
                runtime_marker_locations: vec![CheckedRuntimeMarkerLocationV1 {
                    declaration: "pkg::main".to_string(),
                    runtime_path: vec![0, frame_id],
                }],
                occurrence_binding_fingerprint: 0,
            };
            slot.occurrence_binding_fingerprint =
                compiler_private_computational_ih_slot_binding_fingerprint(&slot);
            slots.push(slot);

            let mut call = CheckedComputationalIHCallTemplateV1 {
                call_template_id: 30 + frame_id,
                declaration: "pkg::main".to_string(),
                checked_occurrence_path: vec![3, frame_id],
                slot_template_id,
                arity: 1,
                local_telescope: Vec::new(),
                result_interface: interface(&[frame_id as u8 + 1]),
                callee_segment_site_id: 10,
                callee_frame_templates: vec![frame_id],
                composed_frame_templates: Vec::new(),
                parent_frame_template_id: Some(frame_id),
                parent_segment_site_id: Some(10),
                caller_interface: interface(&[frame_id as u8 + 1]),
                runtime_marker_locations: vec![CheckedRuntimeMarkerLocationV1 {
                    declaration: "pkg::main".to_string(),
                    runtime_path: vec![1, frame_id],
                }],
                occurrence_binding_fingerprint: 0,
            };
            call.occurrence_binding_fingerprint =
                compiler_private_computational_ih_call_binding_fingerprint(&call);
            calls.push(call);
        }
        OrientedSubcontinuationPlanV1 {
            representation_rule_version: OrientedSubcontinuationPlanV1::REPRESENTATION_RULE_VERSION,
            frames,
            recursive_calls: Vec::new(),
            computational_ih_slots: slots,
            computational_ih_calls: calls,
        }
    }

    #[test]
    fn canonical_roundtrip_keeps_full_checked_interfaces() {
        let plan = OrientedSubcontinuationPlanV1 {
            representation_rule_version: OrientedSubcontinuationPlanV1::REPRESENTATION_RULE_VERSION,
            frames: vec![frame(0, None), frame(1, Some(0))],
            recursive_calls: Vec::new(),
            computational_ih_slots: Vec::new(),
            computational_ih_calls: Vec::new(),
        };
        assert_eq!(
            OrientedSubcontinuationPlanV1::decode(&plan.canonical_bytes()).unwrap(),
            plan
        );
    }

    #[test]
    fn endpoint_or_occurrence_corruption_rejects() {
        let mut frame = frame(0, None);
        frame.output_interface.canonical.push(9);
        let plan = OrientedSubcontinuationPlanV1 {
            representation_rule_version: OrientedSubcontinuationPlanV1::REPRESENTATION_RULE_VERSION,
            frames: vec![frame],
            recursive_calls: Vec::new(),
            computational_ih_slots: Vec::new(),
            computational_ih_calls: Vec::new(),
        };
        assert_eq!(
            OrientedSubcontinuationPlanV1::decode(&plan.canonical_bytes()),
            Err("oriented subcontinuation occurrence binding is inconsistent")
        );
    }

    fn parent_edge_test_plan(
        mut frames: Vec<OrientedSubcontinuationFramePlanV1>,
    ) -> OrientedSubcontinuationPlanV1 {
        for frame in &mut frames {
            frame.occurrence_binding_fingerprint =
                compiler_private_oriented_occurrence_binding_fingerprint(frame);
        }
        OrientedSubcontinuationPlanV1 {
            representation_rule_version: OrientedSubcontinuationPlanV1::REPRESENTATION_RULE_VERSION,
            frames,
            recursive_calls: Vec::new(),
            computational_ih_slots: Vec::new(),
            computational_ih_calls: Vec::new(),
        }
    }

    fn sibling_edge_frames() -> Vec<OrientedSubcontinuationFramePlanV1> {
        let mut first = frame(0, Some(2));
        let second = frame(1, Some(2));
        let root = frame(2, None);
        first.output_interface = root.input_interface.clone();
        vec![first, second, root]
    }

    #[test]
    fn sibling_frames_compose_with_their_parent_not_each_other() {
        let frames = sibling_edge_frames();
        assert_ne!(frames[0].input_interface, frames[1].input_interface);
        assert_ne!(frames[0].output_interface, frames[1].input_interface);
        assert_eq!(parent_edge_test_plan(frames).validate(), Ok(()));
    }

    #[test]
    fn sibling_frames_reject_bad_parent_endpoint() {
        let mut frames = sibling_edge_frames();
        frames[1].output_interface = interface(b"wrong parent endpoint");
        assert_eq!(
            parent_edge_test_plan(frames).validate(),
            Err("oriented subcontinuation checked endpoints do not compose")
        );
    }

    #[test]
    fn parent_edges_reject_mixed_segment_orientation() {
        let mut root = frame(0, None);
        let mut middle = frame(1, Some(0));
        let mut leaf = frame(2, Some(1));
        root.semantic_position = 0;
        middle.semantic_position = 2;
        leaf.semantic_position = 1;
        leaf.output_interface = middle.input_interface.clone();
        assert_eq!(
            parent_edge_test_plan(vec![root, middle, leaf]).validate(),
            Err("oriented subcontinuation prompt region mixes semantic orientations")
        );
    }

    #[test]
    fn occurrence_exact_but_semantic_order_reversed_rejects() {
        let mut outer = frame(0, None);
        let mut inner = frame(1, Some(0));
        outer.semantic_position = 1;
        inner.semantic_position = 0;
        outer.occurrence_binding_fingerprint =
            compiler_private_oriented_occurrence_binding_fingerprint(&outer);
        inner.occurrence_binding_fingerprint =
            compiler_private_oriented_occurrence_binding_fingerprint(&inner);
        let plan = OrientedSubcontinuationPlanV1 {
            representation_rule_version: OrientedSubcontinuationPlanV1::REPRESENTATION_RULE_VERSION,
            frames: vec![outer, inner],
            recursive_calls: Vec::new(),
            computational_ih_slots: Vec::new(),
            computational_ih_calls: Vec::new(),
        };
        assert_eq!(
            plan.validate(),
            Err("oriented subcontinuation checked endpoints do not compose")
        );
    }

    #[test]
    fn control_parent_cannot_cross_prompt_regions() {
        let root = frame(0, None);
        let mut child = frame(1, Some(0));
        child.segment_site_id = 99;
        child.occurrence_binding_fingerprint =
            compiler_private_oriented_occurrence_binding_fingerprint(&child);
        let plan = OrientedSubcontinuationPlanV1 {
            representation_rule_version: OrientedSubcontinuationPlanV1::REPRESENTATION_RULE_VERSION,
            frames: vec![root, child],
            recursive_calls: Vec::new(),
            computational_ih_slots: Vec::new(),
            computational_ih_calls: Vec::new(),
        };
        assert_eq!(
            plan.validate(),
            Err("oriented subcontinuation parent crosses a prompt region")
        );
    }

    /// Promise class: durable invariant. An IH application with an operand
    /// does not name an escaping continuation, even on the host Vis method.
    /// MEASURED: the arity-1 plan call reaches the closed-set verdict.
    /// CLAIMED: only zero-operand IH calls can name K. THE GAP: this fixture
    /// exercises the authority, not a future consumer's use of its arm.
    #[test]
    fn closed_ih_arity_one_call_refuses_not_escaping() {
        let set = ClosedIhContinuationSetV1::enumerate(&computational_ih_plan(), "Ctor0")
            .expect("the checked slots have distinct keys");
        assert_eq!(set.templates().count(), 0);
        assert_eq!(set.arm(30), Err(ClosedIhContinuationRefusalV1::NotEscaping));
    }

    /// Promise class: durable invariant. A zero-operand IH call from a
    /// different constructor is not a host-spine Vis continuation.
    #[test]
    fn closed_ih_other_constructor_refuses_not_host_vis_method() {
        let mut plan = computational_ih_plan();
        plan.computational_ih_calls[0].arity = 0;
        let set = ClosedIhContinuationSetV1::enumerate(&plan, "OtherVis")
            .expect("the checked slots have distinct keys");
        assert_eq!(set.templates().count(), 0);
        assert_eq!(
            set.arm(30),
            Err(ClosedIhContinuationRefusalV1::NotHostVisMethod)
        );
    }

    /// Promise class: durable invariant. An unknown call ID must refuse even
    /// when an unrelated member exists to tempt a fallback.
    /// MEASURED: a missing call-key refuses in a nonempty closed set.
    /// CLAIMED: a carried K cannot select an arbitrary member. THE GAP:
    /// consumers must call arm() on their checked call-template ID.
    #[test]
    fn closed_ih_unknown_call_refuses_without_member_fallback() {
        let mut plan = computational_ih_plan();
        plan.computational_ih_calls[0].arity = 0;
        let set = ClosedIhContinuationSetV1::enumerate(&plan, "Ctor0")
            .expect("the checked slots have distinct keys");
        assert_eq!(
            set.templates().count(),
            1,
            "fallback must have a real member"
        );
        assert_eq!(
            set.arm(999),
            Err(ClosedIhContinuationRefusalV1::NoCheckedCall)
        );
    }

    /// Promise class: durable invariant. One method key cannot name two
    /// checked IH slots, even if they carry different numeric slot IDs.
    #[test]
    fn closed_ih_repeated_method_key_refuses_before_lowering() {
        let mut plan = computational_ih_plan();
        let mut duplicate = plan.computational_ih_slots[0].clone();
        duplicate.slot_template_id = 99;
        plan.computational_ih_slots.push(duplicate);
        assert_eq!(
            ClosedIhContinuationSetV1::enumerate(&plan, "Ctor0"),
            Err(ClosedIhContinuationRefusalV1::KeyRepeats),
        );
    }

    /// Promise class: durable invariant. The checked zero-operand IH call
    /// identifies its unique host Vis method and not a specialization.
    #[test]
    fn closed_ih_host_vis_call_returns_its_checked_template() {
        let mut plan = computational_ih_plan();
        plan.computational_ih_calls[0].arity = 0;
        let set = ClosedIhContinuationSetV1::enumerate(&plan, "Ctor0")
            .expect("the checked slots have distinct keys");
        let template = set.arm(30).expect("zero-operand call selects host Vis");
        assert_eq!(template.key.declaration, "pkg::main");
        assert_eq!(template.key.checked_match_ordinal, 0);
        assert_eq!(template.key.constructor, "Ctor0");
        assert_eq!(template.key.method_binder_ordinal, 0);
        assert_eq!(template.slot_template_id, 20);
        assert_eq!(template.recursive_position, 0);
        assert_eq!(template.escaping_calls, [30]);
        assert_eq!(set.templates().count(), 1);
    }

    /// Promise class: durable invariant. The results for the children of one pair
    /// share a method binder. MEASURED: such slots with different children have
    /// different keys, and with one child one key; a plan keeps the child in its
    /// bytes, and bytes of a lifted slot without one are refused. CLAIMED: a key
    /// names one result. THE GAP: the plan is built by hand.
    #[test]
    fn a_key_and_the_bytes_of_a_plan_name_the_child_of_a_pair() {
        let plan_of = |children: [u64; 2]| {
            let mut plan = computational_ih_plan();
            let first = plan.computational_ih_slots[0].clone();
            plan.computational_ih_slots = children
                .into_iter()
                .zip(20..)
                .map(|(child, slot_template_id)| {
                    let mut slot = first.clone();
                    slot.slot_template_id = slot_template_id;
                    slot.checked_occurrence_path.push(slot_template_id);
                    slot.target = CheckedComputationalIHSlotTarget::LiftedHost {
                        owner: "pkg::main".to_string(),
                        host_match_ordinal: 0,
                        child,
                    };
                    slot
                })
                .collect();
            plan
        };
        let keys = |plan: &OrientedSubcontinuationPlanV1| {
            ClosedIhContinuationSetV1::enumerate(plan, "Ctor0").map(|_| ())
        };
        assert_eq!(keys(&plan_of([0, 1])), Ok(()));
        assert_eq!(keys(&plan_of([1, 1])), Err(ClosedIhContinuationRefusalV1::KeyRepeats));

        let mut target = Vec::new();
        put_ih_slot_target(&mut target, &plan_of([0, 1]).computational_ih_slots[1].target);
        assert_eq!(target[0], 2);
        assert_eq!(target[target.len() - 8..], 1u64.to_be_bytes());
        let bytes = plan_of([0, 1]).canonical_bytes();
        let at = bytes.windows(target.len()).position(|part| part == target).unwrap();
        let mut old = bytes.clone();
        old[at] = 1;
        assert_eq!(
            OrientedSubcontinuationPlanV1::decode(&old),
            Err("invalid checked computational IH slot target tag"),
        );
    }

    #[test]
    fn computational_ih_parent_edges_roundtrip_and_bind_exact_occurrences() {
        let plan = computational_ih_plan();
        plan.validate().unwrap();
        assert_eq!(
            OrientedSubcontinuationPlanV1::decode(&plan.canonical_bytes()).unwrap(),
            plan
        );
    }

    #[test]
    fn computational_ih_parent_edge_deletion_corruption_and_swap_reject() {
        let exact = computational_ih_plan();

        let mut deleted = exact.clone();
        deleted.computational_ih_calls[0].parent_frame_template_id = None;
        deleted.computational_ih_calls[0].parent_segment_site_id = None;
        deleted.computational_ih_calls[0].occurrence_binding_fingerprint =
            compiler_private_computational_ih_call_binding_fingerprint(
                &deleted.computational_ih_calls[0],
            );
        assert_eq!(
            deleted.validate(),
            Err("computational IH call parent edge is missing")
        );

        let mut incomplete = exact.clone();
        incomplete.computational_ih_calls[0].parent_segment_site_id = None;
        incomplete.computational_ih_calls[0].occurrence_binding_fingerprint =
            compiler_private_computational_ih_call_binding_fingerprint(
                &incomplete.computational_ih_calls[0],
            );
        assert_eq!(
            incomplete.validate(),
            Err("computational IH call parent edge is incomplete")
        );

        let mut transplanted = exact.clone();
        transplanted.computational_ih_calls[0].parent_segment_site_id = Some(99);
        transplanted.computational_ih_calls[0].occurrence_binding_fingerprint =
            compiler_private_computational_ih_call_binding_fingerprint(
                &transplanted.computational_ih_calls[0],
            );
        assert_eq!(
            transplanted.validate(),
            Err("computational IH call parent edge is inconsistent")
        );

        let mut swapped = exact;
        swapped.computational_ih_calls[0].parent_frame_template_id = Some(1);
        swapped.computational_ih_calls[1].parent_frame_template_id = Some(0);
        for call in &mut swapped.computational_ih_calls {
            call.occurrence_binding_fingerprint =
                compiler_private_computational_ih_call_binding_fingerprint(call);
        }
        assert_eq!(
            swapped.validate(),
            Err("computational IH call parent edge is inconsistent")
        );
    }
    // ---- `LANG-RECURSIVE-CALLEE-MULTI-ROOT-SEGMENT` — the recursive call row's
    // ---- checked callee alternatives.

    /// A callee `pkg::rec` with two root segments: frame 0 (segment 0), and
    /// frames 1 under 2 (segment 2). Alternative order is by root position.
    fn multi_root_plan() -> OrientedSubcontinuationPlanV1 {
        let mut frames = vec![frame(0, None), frame(1, Some(2)), frame(2, None)];
        for frame in &mut frames {
            frame.declaration = "pkg::rec".to_string();
            frame.segment_site_id = if frame.frame_id == 0 { 0 } else { 2 };
            if frame.control_witness == OrientedControlWitnessV1::DistinguishedRoot {
                frame.output_interface = interface(b"answer");
            }
            frame.occurrence_binding_fingerprint =
                compiler_private_oriented_occurrence_binding_fingerprint(frame);
        }
        let mut call = CheckedRecursiveInvocationTemplateV1 {
            call_template_id: 40,
            declaration: "pkg::rec".to_string(),
            checked_occurrence_path: vec![1, 0, 1, 1],
            callee: "pkg::rec".to_string(),
            level_instantiation: Vec::new(),
            recursion_group: "scc:pkg::rec".to_string(),
            scc_index: 0,
            admission: 1,
            arity: 1,
            local_telescope: Vec::new(),
            result_interface: interface(b"answer"),
            callee_segments: vec![
                CheckedCalleeSegmentV1 {
                    segment_site_id: 0,
                    frame_templates: vec![0],
                },
                CheckedCalleeSegmentV1 {
                    segment_site_id: 2,
                    frame_templates: vec![1, 2],
                },
            ],
            caller_interface: interface(b"answer"),
            runtime_marker_locations: vec![CheckedRuntimeMarkerLocationV1 {
                declaration: "pkg::rec".to_string(),
                runtime_path: vec![4],
            }],
            occurrence_binding_fingerprint: 0,
        };
        call.occurrence_binding_fingerprint =
            compiler_private_recursive_call_binding_fingerprint(&call);
        OrientedSubcontinuationPlanV1 {
            representation_rule_version: OrientedSubcontinuationPlanV1::REPRESENTATION_RULE_VERSION,
            frames,
            recursive_calls: vec![call],
            computational_ih_slots: Vec::new(),
            computational_ih_calls: Vec::new(),
        }
    }

    fn edit_call(
        edit: impl FnOnce(&mut CheckedRecursiveInvocationTemplateV1),
    ) -> Result<(), &'static str> {
        let mut plan = multi_root_plan();
        let call = &mut plan.recursive_calls[0];
        edit(call);
        call.occurrence_binding_fingerprint =
            compiler_private_recursive_call_binding_fingerprint(call);
        plan.validate()
    }

    /// Promise class: durable invariant. The canonical bytes carry
    /// representation rule 7, and a recursive call carries its alternatives,
    /// between its result and caller interfaces, as a counted list in order:
    /// segment site, frame count, then the frames.
    #[test]
    fn multi_root_recursive_call_wire_layout() {
        let plan = multi_root_plan();
        let bytes = plan.canonical_bytes();
        let header = ORIENTED_SUBCONTINUATION_PLAN_V1_HEADER;
        assert_eq!(&bytes[..header.len()], header);
        assert_eq!(&bytes[header.len()..header.len() + 4], &7u32.to_be_bytes()[..]);
        let call = &plan.recursive_calls[0];
        let field = |canonical: &[u8]| {
            let mut out = (canonical.len() as u64).to_be_bytes().to_vec();
            out.extend_from_slice(canonical);
            out
        };
        let mut expected = field(&call.result_interface.canonical);
        for word in [2u64, 0, 1, 0, 2, 2, 1, 2] {
            expected.extend_from_slice(&word.to_be_bytes());
        }
        expected.extend(field(&call.caller_interface.canonical));
        assert_eq!(
            bytes
                .windows(expected.len())
                .filter(|window| *window == expected.as_slice())
                .count(),
            1
        );
    }

    /// Promise class: durable invariant. Every alternative, in order, survives
    /// canonical transport and validates.
    #[test]
    fn multi_root_recursive_call_round_trips() {
        let plan = multi_root_plan();
        plan.validate().expect("the two-alternative row validates");
        assert_eq!(
            OrientedSubcontinuationPlanV1::decode(&plan.canonical_bytes()).unwrap(),
            plan
        );
    }

    /// Promise class: durable invariant. The occurrence binding covers every
    /// alternative and their order: reordering them, or moving a frame between
    /// them, changes the fingerprint.
    #[test]
    fn multi_root_binding_covers_every_alternative_in_order() {
        let plan = multi_root_plan();
        let call = &plan.recursive_calls[0];
        let mut reordered = call.clone();
        reordered.callee_segments.reverse();
        let mut dropped = call.clone();
        dropped.callee_segments.truncate(1);
        let original = compiler_private_recursive_call_binding_fingerprint(call);
        assert_ne!(
            original,
            compiler_private_recursive_call_binding_fingerprint(&reordered)
        );
        assert_ne!(
            original,
            compiler_private_recursive_call_binding_fingerprint(&dropped)
        );
    }

    /// Promise class: durable invariant. Each way an alternative list could
    /// drop, merge, repeat or invent a segment is refused by `validate`.
    #[test]
    fn multi_root_row_refuses_every_inconsistent_alternative_list() {
        assert_eq!(
            edit_call(|call| call.callee_segments.truncate(1)),
            Err("recursive call template omits a callee segment"),
            "dropping an alternative"
        );
        assert_eq!(
            edit_call(|call| call.callee_segments.clear()),
            Err("recursive call template is partial or has no callee segment"),
            "no alternative"
        );
        assert_eq!(
            edit_call(|call| call.callee_segments[0].frame_templates.clear()),
            Err("recursive call template has an empty callee segment"),
            "an empty alternative"
        );
        assert_eq!(
            edit_call(|call| {
                let first = call.callee_segments[0].clone();
                call.callee_segments.push(first);
            }),
            Err("recursive call template repeats a callee segment"),
            "a repeated alternative"
        );
        assert_eq!(
            edit_call(|call| {
                call.callee_segments = vec![CheckedCalleeSegmentV1 {
                    segment_site_id: 2,
                    frame_templates: vec![0, 1, 2],
                }];
            }),
            Err("recursive call template callee binding is inconsistent"),
            "merging two segments under one site"
        );
        assert_eq!(
            edit_call(|call| call.callee_segments[1].frame_templates = vec![1]),
            Err("recursive call template callee segment has no single root"),
            "an alternative without its root"
        );
        assert_eq!(
            edit_call(|call| call.callee_segments[1].frame_templates.push(1)),
            Err("recursive call template repeats a callee frame"),
            "a frame listed twice"
        );
    }

    /// Promise class: durable invariant. Each alternative's root must end at the
    /// call's result interface, not only the last one.
    #[test]
    fn multi_root_row_checks_every_root_endpoint() {
        let mut plan = multi_root_plan();
        let root = plan
            .frames
            .iter_mut()
            .find(|frame| frame.frame_id == 0)
            .unwrap();
        root.output_interface = interface(b"other");
        root.occurrence_binding_fingerprint =
            compiler_private_oriented_occurrence_binding_fingerprint(root);
        assert_eq!(
            plan.validate(),
            Err("recursive call template checked endpoints do not compose")
        );
    }
}
