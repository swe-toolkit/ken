//! RT-NATIVE-PER-ITERATION-NODE-RELEASE: a generated loop releases the nodes
//! its finished iterations made (Architect evt_5x9en5df2hn2s; `OQ-gc`).
//!
//! Generated code allocates by raising a region's counts, and nothing lowered
//! them before the activation ended. Now the head of every loop that lowering
//! makes from tail calls runs [`ken_activation_v1_loop_head`], before the
//! iteration reads an input.
//!
//! **What may still be reached.** The inputs of the next iteration are the only
//! words that can name a node made since the loop began. The last iteration's
//! frame is gone. The frames and control-stack records outside the loop were
//! filled before it began. A node's fields are stored only while it is built, so
//! an older node never names a newer one.
//!
//! **What a release does.** It marks the nodes the inputs reach, but only those
//! made since the loop began. It slides them down over the others in the order
//! they were made, renames every reference to them, and clears what is left:
//! the allocator relies on fresh cells being zero. Nothing moves until the whole
//! graph has been read and found well formed.
//!
//! **When.** Not at every turn: only once one table has grown by as many octets
//! as the last release kept in all of them, or by half of what it left free. A
//! release walks all that the loop keeps, whichever table made it due, so the
//! work stays in proportion to what the loop allocates. The second bound is what
//! remains: if the limit of a table is small beside what the loop keeps, that
//! table starts the releases sooner, and the time grows with the square of the
//! turns again. A loop that keeps much and drops octets needs a data limit of at
//! least twice what it keeps in all tables. Generated code compares the counts
//! with the state's triggers itself, and calls only when one is reached, so a
//! turn that allocates nothing costs a few loads.
//!
//! **The replies of the host** (RT-NATIVE-ANSWERS-KEPT-UNTIL-EXIT, Architect
//! evt_13chwxa4esgxy; ADR 0018 section 3). Generated code reads a reply's octets
//! in place only in the activation that made the call, and copies them into every
//! node, result or record. So a head releases the replies made since the loop
//! began by their age alone, and looks at no node for it: every activation that
//! received one is over. A reply made before the loop began stays, because a
//! frame outside the loop can still read it. The replies have a trigger of their
//! own, since a turn that drops its reply makes no node.
//!
//! **Condition: the persistent region.** It belongs to the store, and several
//! activations of one store may exist. Generated code of one store never runs
//! interleaved, which the allocator already relies on: it raises these counts
//! without a lock. So the nodes above a loop's entry counts are that loop's own.
//!
//! **Stress.** The feature `loop-release-stress` releases at every turn, moves
//! the survivors above everything made so far, and fills what they leave with
//! words no reader accepts. A reference that some other place still held then
//! fails when it is read. The replies are filled in the same way and stay. No
//! normal build enables it.
//!
//! Under stress nothing is reused, so a long run can also fill a table, and that
//! ends with the same message as a bad word. To tell them apart, raise the limits
//! and find the turn that fails again: if it moves in proportion, the table was
//! full; if it stays, some place still held a reference.

use crate::activation_abi::{ControlStackV1, KEN_ACTIVATION_ERR_NULL};
use crate::activation_services::GeneratedActivationServicesV1;
use crate::boundary_value::{
    BoundaryClass, BoundaryReferentOwner, BoundaryTag, NodeField, RegionHeaderField,
    BOUNDARY_ERR_BOUNDS, BOUNDARY_ERR_ESCAPE, BOUNDARY_ERR_RETIRED_LANE, BOUNDARY_ERR_SEALED,
    BOUNDARY_ERR_TAG, BOUNDARY_INT_REGION_LIMBS, BOUNDARY_OK, BOUNDARY_TAG_BITS,
    BOUNDARY_TAG_MASK,
};
#[cfg(feature = "loop-release-stress")]
use crate::boundary_value::BOUNDARY_ERR_CAPACITY;
use ken_host::ReplyArenaV1;

const NODE_WORDS: usize = NodeField::ALL.len();

/// The least a count grows before a release is worth its fixed cost.
const LEAST_GROWTH: u64 = 256;

/// How much more the replies count for before a release is worth its call.
const REPLY_GROWTH: u64 = 1 << 20;

/// A region's four tables, in the order of [`Counts`].
const NODES: usize = 0;
const WORDS: usize = 1;
const DATA: usize = 2;
const LIMBS: usize = 3;

type Counts = [u64; 4];

/// What a cell of each table takes, in octets. A word has its name beside it.
const CELL_BYTES: Counts = [8 * NODE_WORDS as u64, 16, 1, 8];

const COUNT_FIELDS: [RegionHeaderField; 4] = [
    RegionHeaderField::NodeCount,
    RegionHeaderField::WordCount,
    RegionHeaderField::DataCount,
    RegionHeaderField::LimbCount,
];

const CAPACITY_FIELDS: [RegionHeaderField; 4] = [
    RegionHeaderField::NodeCapacity,
    RegionHeaderField::WordCapacity,
    RegionHeaderField::DataCapacity,
    RegionHeaderField::LimbCapacity,
];

/// The two regions, by the index every array here uses.
const INVOCATION: usize = 0;
const PERSISTENT: usize = 1;

/// One activation of a loop, in a stack slot of the Function that holds the
/// loop. Generated code clears it when the loop begins, so every trigger is
/// reached at the first head, and `entered` tells that call from the others.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct LoopStateV1 {
    entered: u64,
    /// Control-stack records open when the loop began.
    depth: u64,
    /// What was there when the loop began, and stays.
    entry: [Counts; 2],
    /// The counts at which the next release runs.
    trigger: [Counts; 2],
    /// The replies that were there when the loop began, and stay.
    replies: u64,
    /// What the replies count for when the next head releases them.
    reply_trigger: u64,
}

/// Bytes of the stack slot a loop reserves and clears.
pub const LOOP_STATE_BYTES: i32 = std::mem::size_of::<LoopStateV1>() as i32;

/// The record that holds a count generated code compares with a trigger.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LoopCountOwner {
    /// The invocation region's published header.
    Invocation,
    /// The persistent region's published header.
    Persistent,
    /// The replies of the host, `ken_host::ReplyArenaV1`.
    Replies,
}

/// Each count generated code reads: its owner, its offset there, and the offset
/// in the state of the trigger it compares it with.
pub const LOOP_TRIGGERS: [(LoopCountOwner, i32, i32); 9] = {
    let replies = std::mem::offset_of!(LoopStateV1, reply_trigger) as i32;
    let mut rows = [(LoopCountOwner::Replies, ReplyArenaV1::HELD, replies); 9];
    let first = std::mem::offset_of!(LoopStateV1, trigger) as i32;
    let mut row = 0;
    while row < 8 {
        rows[row] = (
            if row / 4 == PERSISTENT {
                LoopCountOwner::Persistent
            } else {
                LoopCountOwner::Invocation
            },
            COUNT_FIELDS[row % 4].offset(),
            first + 8 * row as i32,
        );
        row += 1;
    }
    rows
};

/// The activation's own part: what has been released, and the side tables.
#[derive(Default)]
pub(crate) struct LoopReleaseV1 {
    /// Allocated but no longer counted by the region headers. Wrapping: under
    /// stress a release raises the counts.
    released: [Counts; 2],
    /// Per region, for each node made since the loop began: 0 when no input
    /// reaches it, and otherwise its new index plus one.
    moved: [Vec<u64>; 2],
    /// Nodes whose fields are still to be read.
    pending: Vec<(usize, u64)>,
    /// Data and limb spans of the survivors, per region.
    spans: [[Vec<Span>; 2]; 2],
    #[cfg(test)]
    releases: usize,
    #[cfg(test)]
    skips: usize,
    /// Nodes whose fields the releases have read.
    #[cfg(test)]
    walked: u64,
}

impl LoopReleaseV1 {
    /// What `region` has allocated beyond what its header still counts.
    pub(crate) fn released(&self, persistent: bool) -> Counts {
        self.released[usize::from(persistent)]
    }
}

/// Part of a data or limb table, and the survivor that owns it.
#[derive(Clone, Copy, Debug)]
struct Span {
    start: u64,
    length: u64,
    /// The owner's new index.
    owner: u64,
}

/// Why a head released nothing.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Refusal {
    /// The loop goes on with what it has.
    Skip,
    /// The graph is malformed.
    Status(i64),
}

const MALFORMED: Refusal = Refusal::Status(BOUNDARY_ERR_BOUNDS);

/// One region through its published header, the copy generated code uses.
#[derive(Clone, Copy)]
struct Region {
    header: *mut u64,
}

impl Region {
    fn field(self, field: RegionHeaderField) -> *mut u64 {
        // SAFETY: `header` is a live published header of every field.
        unsafe { self.header.add(field as usize) }
    }

    fn read(self, field: RegionHeaderField) -> u64 {
        // SAFETY: as in `field`.
        unsafe { *self.field(field) }
    }

    fn counts(self) -> Counts {
        COUNT_FIELDS.map(|field| self.read(field))
    }

    fn capacities(self) -> Counts {
        CAPACITY_FIELDS.map(|field| self.read(field))
    }

    fn set_counts(self, counts: Counts) {
        for (field, count) in COUNT_FIELDS.into_iter().zip(counts) {
            // SAFETY: as in `field`.
            unsafe { *self.field(field) = count };
        }
    }

    fn table<T>(self, field: RegionHeaderField) -> *mut T {
        self.read(field) as usize as *mut T
    }

    fn node(self, index: u64) -> *mut u64 {
        self.table::<u64>(RegionHeaderField::Nodes)
            .wrapping_add(index as usize * NODE_WORDS)
    }

    /// # Safety
    /// `index` is below the region's node capacity.
    unsafe fn node_field(self, index: u64, field: NodeField) -> u64 {
        unsafe { *self.node(index).add(field as usize) }
    }

    /// # Safety
    /// As [`Self::node_field`].
    unsafe fn set_node_field(self, index: u64, field: NodeField, value: u64) {
        unsafe { *self.node(index).add(field as usize) = value };
    }
}

/// The invocation region, and the persistent one when there is one.
#[derive(Clone, Copy)]
struct Regions([Option<Region>; 2]);

impl Regions {
    /// # Safety
    /// `invocation` is a live published boundary-arena header.
    unsafe fn new(invocation: *mut u64) -> Self {
        let invocation = Region { header: invocation };
        let persistent = Region {
            header: invocation.table(RegionHeaderField::Persistent),
        };
        Self([
            Some(invocation),
            (!persistent.header.is_null()).then_some(persistent),
        ])
    }

    fn counts(self) -> [Counts; 2] {
        self.0.map(|region| region.map_or([0; 4], Region::counts))
    }

    fn capacities(self) -> [Counts; 2] {
        self.0.map(|region| region.map_or([0; 4], Region::capacities))
    }
}

/// Resolve a boundary word to the region and index it names, or `None` when it
/// names no node. The tag's whole relation is spelled once, in `BoundaryTag`.
fn referent(word: u64) -> Result<Option<(usize, u64)>, Refusal> {
    let tag = BoundaryTag::from_bits(word & BOUNDARY_TAG_MASK)
        .ok_or(Refusal::Status(BOUNDARY_ERR_TAG))?;
    if tag == BoundaryTag::PersistentClosure {
        return Err(Refusal::Status(BOUNDARY_ERR_RETIRED_LANE));
    }
    let index = word >> BOUNDARY_TAG_BITS;
    Ok(match tag.referent_owner() {
        BoundaryReferentOwner::NoReferent => None,
        BoundaryReferentOwner::InvocationArena => Some((INVOCATION, index)),
        BoundaryReferentOwner::PersistentStore => Some((PERSISTENT, index)),
    })
}

/// The table, start and length of the bytes or limbs a node owns.
///
/// # Safety
/// `node` is a live node of `region`.
unsafe fn owned_span(region: Region, node: u64) -> Option<(usize, u64, u64)> {
    let field = |field| unsafe { region.node_field(node, field) };
    let class = field(NodeField::Class);
    if class == BoundaryClass::Bytes as u64 || class == BoundaryClass::String as u64 {
        Some((DATA, field(NodeField::Extent), field(NodeField::Payload)))
    } else if class == BoundaryClass::Int as u64
        && field(NodeField::Extent) == BOUNDARY_INT_REGION_LIMBS
    {
        Some((LIMBS, field(NodeField::LimbsAt), field(NodeField::LimbCount)))
    } else {
        None
    }
}

/// Whether `start..start + length` lies in `from..to`.
fn within(start: u64, length: u64, from: u64, to: u64) -> bool {
    start >= from && start.checked_add(length).is_some_and(|end| end <= to)
}

impl LoopReleaseV1 {
    /// Release what `inputs` do not reach of the nodes above `entry`.
    ///
    /// The survivors are placed from `base` up: from `entry` itself, or under
    /// stress from the counts of now.
    ///
    /// # Safety
    /// `regions` are the live regions `inputs` name, and nothing else reads or
    /// writes them during the call.
    unsafe fn release(
        &mut self,
        regions: Regions,
        entry: [Counts; 2],
        base: [Counts; 2],
        inputs: &mut [u64],
    ) -> Result<[Counts; 2], Refusal> {
        let now = regions.counts();
        for region in [INVOCATION, PERSISTENT] {
            if (0..4).any(|table| now[region][table] < entry[region][table]) {
                return Err(MALFORMED);
            }
            if regions.0[region].is_some_and(|region| region.read(RegionHeaderField::Sealed) != 0) {
                return Err(Refusal::Status(BOUNDARY_ERR_SEALED));
            }
        }
        // SAFETY: the caller's.
        let kept = unsafe {
            self.mark(regions, entry, now, inputs)?;
            let kept = self.place(regions, entry, now, base)?;
            self.move_survivors(regions, entry, base);
            kept
        };
        for word in inputs {
            *word = self.renamed(*word, entry);
        }
        Ok(kept)
    }

    /// Mark every node above `entry` that `inputs` reach.
    unsafe fn mark(
        &mut self,
        regions: Regions,
        entry: [Counts; 2],
        now: [Counts; 2],
        inputs: &[u64],
    ) -> Result<(), Refusal> {
        self.pending.clear();
        let mut made = 0;
        for region in [INVOCATION, PERSISTENT] {
            let count = (now[region][NODES] - entry[region][NODES]) as usize;
            let moved = &mut self.moved[region];
            moved.clear();
            moved.try_reserve_exact(count).map_err(|_| Refusal::Skip)?;
            moved.resize(count, 0);
            made += count;
        }
        // A node waits here at most once, so this never grows below.
        self.pending
            .try_reserve_exact(made)
            .map_err(|_| Refusal::Skip)?;
        for word in inputs {
            self.reach(*word, entry, now)?;
        }
        while let Some((owner, node)) = self.pending.pop() {
            #[cfg(test)]
            {
                self.walked += 1;
            }
            let region = regions.0[owner].ok_or(MALFORMED)?;
            // SAFETY: `reach` admitted only nodes below the live count.
            let (at, count) = unsafe {
                (
                    region.node_field(node, NodeField::FieldsAt),
                    region.node_field(node, NodeField::FieldCount),
                )
            };
            if !within(at, count, entry[owner][WORDS], now[owner][WORDS]) {
                return Err(MALFORMED);
            }
            let words = region.table::<u64>(RegionHeaderField::Words);
            for field in at..at + count {
                // SAFETY: the span lies below the live word count.
                let word = unsafe { *words.add(field as usize) };
                if owner == PERSISTENT && matches!(referent(word)?, Some((INVOCATION, _))) {
                    return Err(Refusal::Status(BOUNDARY_ERR_ESCAPE));
                }
                self.reach(word, entry, now)?;
            }
        }
        Ok(())
    }

    fn reach(
        &mut self,
        word: u64,
        entry: [Counts; 2],
        now: [Counts; 2],
    ) -> Result<(), Refusal> {
        let Some((region, index)) = referent(word)? else {
            return Ok(());
        };
        if index >= now[region][NODES] {
            return Err(MALFORMED);
        }
        let Some(made) = index.checked_sub(entry[region][NODES]) else {
            return Ok(());
        };
        let mark = &mut self.moved[region][made as usize];
        if *mark == 0 {
            *mark = 1;
            self.pending.push((region, index));
        }
        Ok(())
    }

    /// Give every survivor its new index, collect its spans, and check that no
    /// move can overwrite what a later one still has to read. Returns how much
    /// survives in each table.
    unsafe fn place(
        &mut self,
        regions: Regions,
        entry: [Counts; 2],
        now: [Counts; 2],
        base: [Counts; 2],
    ) -> Result<[Counts; 2], Refusal> {
        let mut kept = [[0; 4]; 2];
        for owner in [INVOCATION, PERSISTENT] {
            for spans in &mut self.spans[owner] {
                spans.clear();
            }
            let Some(region) = regions.0[owner] else {
                continue;
            };
            let mut words_end = entry[owner][WORDS];
            for (made, mark) in self.moved[owner].iter_mut().enumerate() {
                if *mark == 0 {
                    continue;
                }
                let node = entry[owner][NODES] + made as u64;
                let new = base[owner][NODES] + kept[owner][NODES];
                *mark = new + 1;
                kept[owner][NODES] += 1;
                // SAFETY: `node` is live.
                let (at, count, span) = unsafe {
                    (
                        region.node_field(node, NodeField::FieldsAt),
                        region.node_field(node, NodeField::FieldCount),
                        owned_span(region, node),
                    )
                };
                // Words are claimed with their node, so they lie in its order.
                if at < words_end {
                    return Err(MALFORMED);
                }
                words_end = at + count;
                kept[owner][WORDS] += count;
                let Some((table, start, length)) = span.filter(|(_, _, length)| *length != 0)
                else {
                    continue;
                };
                if !within(start, length, entry[owner][table], now[owner][table]) {
                    return Err(MALFORMED);
                }
                kept[owner][table] += length;
                let spans = &mut self.spans[owner][table - DATA];
                spans.try_reserve(1).map_err(|_| Refusal::Skip)?;
                spans.push(Span {
                    start,
                    length,
                    owner: new,
                });
            }
            // A span is claimed after its node, so node order is not its order.
            for spans in &mut self.spans[owner] {
                spans.sort_unstable_by_key(|span| span.start);
                if spans
                    .windows(2)
                    .any(|pair| pair[0].start + pair[0].length > pair[1].start)
                {
                    return Err(MALFORMED);
                }
            }
        }
        Ok(kept)
    }

    /// Move the survivors to their places. Nothing here can fail.
    ///
    /// Each table is moved in the order of its source, and every place is at or
    /// below its source, or above every source. So no move overwrites a source
    /// that is still to be read.
    unsafe fn move_survivors(&self, regions: Regions, entry: [Counts; 2], base: [Counts; 2]) {
        for owner in [INVOCATION, PERSISTENT] {
            let Some(region) = regions.0[owner] else {
                continue;
            };
            let words = region.table::<u64>(RegionHeaderField::Words);
            let names = region.table::<u64>(RegionHeaderField::Names);
            let mut to = base[owner][WORDS];
            for (made, mark) in self.moved[owner].iter().enumerate() {
                let Some(new) = mark.checked_sub(1) else {
                    continue;
                };
                let node = entry[owner][NODES] + made as u64;
                // SAFETY: `place` checked every span, and `base` plus what is
                // kept is within the capacity of each table.
                unsafe {
                    std::ptr::copy(region.node(node), region.node(new), NODE_WORDS);
                    let at = region.node_field(new, NodeField::FieldsAt);
                    let count = region.node_field(new, NodeField::FieldCount);
                    for field in 0..count {
                        let (from, into) = ((at + field) as usize, (to + field) as usize);
                        *words.add(into) = self.renamed(*words.add(from), entry);
                        *names.add(into) = *names.add(from);
                    }
                    region.set_node_field(new, NodeField::FieldsAt, to);
                    to += count;
                    // An empty span owns nothing, and must not point past the
                    // table's new count.
                    if let Some((table, _, 0)) = owned_span(region, new) {
                        region.set_node_field(new, span_field(table), base[owner][table]);
                    }
                }
            }
            for table in [DATA, LIMBS] {
                let mut to = base[owner][table];
                for span in &self.spans[owner][table - DATA] {
                    let length = span.length as usize;
                    // SAFETY: as above.
                    unsafe {
                        if table == DATA {
                            let bytes = region.table::<u8>(RegionHeaderField::Data);
                            let from = bytes.add(span.start as usize);
                            std::ptr::copy(from, bytes.add(to as usize), length);
                        } else {
                            let limbs = region.table::<u64>(RegionHeaderField::Limbs);
                            let from = limbs.add(span.start as usize);
                            std::ptr::copy(from, limbs.add(to as usize), length);
                        }
                        region.set_node_field(span.owner, span_field(table), to);
                    }
                    to += span.length;
                }
            }
        }
    }

    /// `word` with the new index of the node it names. The tag byte stays: two
    /// references to one node may carry different tags.
    fn renamed(&self, word: u64, entry: [Counts; 2]) -> u64 {
        let Ok(Some((region, index))) = referent(word) else {
            return word;
        };
        match index.checked_sub(entry[region][NODES]) {
            None => word,
            Some(made) => {
                ((self.moved[region][made as usize] - 1) << BOUNDARY_TAG_BITS)
                    | (word & BOUNDARY_TAG_MASK)
            }
        }
    }
}

/// The node field that says where a data or limb span starts.
fn span_field(table: usize) -> NodeField {
    if table == DATA {
        NodeField::Extent
    } else {
        NodeField::LimbsAt
    }
}

/// Fill `from..to` of each of the region's tables with one byte.
///
/// # Safety
/// `to` is within each table's capacity, and no reference to the range is left.
unsafe fn fill(region: Region, from: Counts, to: Counts, byte: u8) {
    let cells = |table: usize| (from[table] as usize, (to[table] - from[table]) as usize);
    // SAFETY: the caller's.
    unsafe {
        let (at, count) = cells(NODES);
        std::ptr::write_bytes(region.node(at as u64), byte, count * NODE_WORDS);
        let (at, count) = cells(WORDS);
        for table in [RegionHeaderField::Words, RegionHeaderField::Names] {
            std::ptr::write_bytes(region.table::<u64>(table).add(at), byte, count);
        }
        let (at, count) = cells(DATA);
        let data = region.table::<u8>(RegionHeaderField::Data);
        std::ptr::write_bytes(data.add(at), byte, count);
        let (at, count) = cells(LIMBS);
        let limbs = region.table::<u64>(RegionHeaderField::Limbs);
        std::ptr::write_bytes(limbs.add(at), byte, count);
    }
}

/// The counts at which the next release is worth running: one table has grown by
/// as many octets as the last release kept in all of them. Under stress every
/// turn releases.
fn next_trigger(now: [Counts; 2], kept: [Counts; 2], capacity: [Counts; 2]) -> [Counts; 2] {
    if cfg!(feature = "loop-release-stress") {
        return [[0; 4]; 2];
    }
    let work: u64 = kept
        .iter()
        .flatten()
        .zip(CELL_BYTES.iter().cycle())
        .map(|(count, bytes)| count * bytes)
        .sum();
    std::array::from_fn(|region| {
        std::array::from_fn(|table| {
            let now = now[region][table];
            let free = capacity[region][table].saturating_sub(now);
            let worth = work / CELL_BYTES[table];
            let growth = worth.max(LEAST_GROWTH).min(free / 2).max(1);
            now.saturating_add(growth)
        })
    })
}

/// What the replies count for when the next release of them is worth its call.
/// Under stress every turn releases.
fn next_reply_trigger(replies: &ReplyArenaV1) -> u64 {
    if cfg!(feature = "loop-release-stress") {
        0
    } else {
        replies.held().saturating_add(REPLY_GROWTH)
    }
}

/// Release the replies that the loop's finished turns received.
fn release_replies(state: &mut LoopStateV1, replies: &mut ReplyArenaV1) {
    #[cfg(not(feature = "loop-release-stress"))]
    replies.release_above(state.replies);
    #[cfg(feature = "loop-release-stress")]
    {
        replies.poison_above(state.replies);
        // Each is filled once.
        state.replies = replies.count();
    }
}

fn add(left: [Counts; 2], right: [Counts; 2]) -> [Counts; 2] {
    std::array::from_fn(|region| {
        std::array::from_fn(|table| left[region][table] + right[region][table])
    })
}

/// Run at the head of a generated loop, before the iteration reads an input,
/// when a count has reached its trigger.
///
/// `inputs` are the `count` input words of the next iteration, which this may
/// rename. Returns 0, or the status of what made the graph unreadable; then
/// neither region was changed.
///
/// # Safety
/// `services` comes from a live, exclusively used activation. `state` is a
/// writable [`LoopStateV1`] that was zero when the loop began, and only this
/// function writes it. `inputs` addresses `count` writable words, each
/// a boundary word of this activation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ken_activation_v1_loop_head(
    services: *const GeneratedActivationServicesV1,
    state: *mut LoopStateV1,
    inputs: *mut u64,
    count: u64,
) -> i64 {
    // SAFETY: the caller's; null is refused.
    let (Some(service), Some(state)) = (unsafe { (services.as_ref(), state.as_mut()) }) else {
        return KEN_ACTIVATION_ERR_NULL;
    };
    if service.boundary_arena.is_null()
        || service.control_stack.is_null()
        || service.loop_release.is_null()
        || service.replies.is_null()
        || (inputs.is_null() && count != 0)
    {
        return KEN_ACTIVATION_ERR_NULL;
    }
    // SAFETY: a published services record names a published arena, and its
    // owners are exclusively used here.
    let (regions, depth, replies) = unsafe {
        (
            Regions::new(service.boundary_arena),
            (*service.control_stack.cast::<ControlStackV1>()).depth(),
            &mut *service.replies,
        )
    };
    let now = regions.counts();
    if state.entered == 0 {
        *state = LoopStateV1 {
            entered: 1,
            depth,
            entry: now,
            trigger: next_trigger(now, [[0; 4]; 2], regions.capacities()),
            replies: replies.count(),
            reply_trigger: next_reply_trigger(replies),
        };
        return BOUNDARY_OK;
    }
    if depth == state.depth {
        release_replies(state, replies);
    }
    state.reply_trigger = next_reply_trigger(replies);
    // A release walks all that the inputs reach. A head called for the replies
    // alone must not, or a loop with a long list would walk it again and again.
    let due =
        |region: usize| (0..4).any(|table| now[region][table] >= state.trigger[region][table]);
    if !due(INVOCATION) && !due(PERSISTENT) {
        return BOUNDARY_OK;
    }
    // SAFETY: as above, and `inputs` is the caller's.
    unsafe {
        let owner = &mut *service.loop_release.cast::<LoopReleaseV1>();
        let inputs = if count == 0 {
            &mut []
        } else {
            std::slice::from_raw_parts_mut(inputs, count as usize)
        };
        release_at_head(regions, state, depth, inputs, owner)
    }
}

/// The release itself.
///
/// # Safety
/// As [`LoopReleaseV1::release`].
unsafe fn release_at_head(
    regions: Regions,
    state: &mut LoopStateV1,
    depth: u64,
    inputs: &mut [u64],
    owner: &mut LoopReleaseV1,
) -> i64 {
    let now = regions.counts();
    let entry = state.entry;
    let base = if cfg!(feature = "loop-release-stress") {
        now
    } else {
        entry
    };
    // A record opened in the loop could hold a word of this iteration. Lowering
    // keeps such a call as a call, so the depths agree.
    let outcome = if depth == state.depth {
        #[cfg(feature = "loop-release-stress")]
        if !room_above(regions, entry, now) {
            return BOUNDARY_ERR_CAPACITY;
        }
        // SAFETY: the caller's.
        unsafe { owner.release(regions, entry, base, inputs) }
    } else {
        Err(Refusal::Skip)
    };
    let kept = match outcome {
        Ok(kept) => kept,
        Err(Refusal::Status(status)) => return status,
        Err(Refusal::Skip) => {
            #[cfg(test)]
            {
                owner.skips += 1;
            }
            // Under stress a skip is a finding, not a fallback.
            return if cfg!(feature = "loop-release-stress") {
                BOUNDARY_ERR_BOUNDS
            } else {
                BOUNDARY_OK
            };
        }
    };
    #[cfg(test)]
    {
        owner.releases += 1;
    }
    let new = add(base, kept);
    for region in [INVOCATION, PERSISTENT] {
        if let Some(live) = regions.0[region] {
            // SAFETY: every reference into the range was renamed.
            unsafe {
                if cfg!(feature = "loop-release-stress") {
                    fill(live, entry[region], now[region], 0xff);
                } else {
                    fill(live, new[region], now[region], 0);
                }
            }
            live.set_counts(new[region]);
        }
        for table in 0..4 {
            let released = now[region][table].wrapping_sub(new[region][table]);
            owner.released[region][table] = owner.released[region][table].wrapping_add(released);
        }
    }
    state.entry = base;
    state.trigger = next_trigger(new, kept, regions.capacities());
    BOUNDARY_OK
}

/// Whether everything made in the loop would fit once more above `now`.
#[cfg(feature = "loop-release-stress")]
fn room_above(regions: Regions, entry: [Counts; 2], now: [Counts; 2]) -> bool {
    let capacity = regions.capacities();
    (0..2).all(|region| {
        (0..4).all(|table| {
            let made = now[region][table].saturating_sub(entry[region][table]);
            capacity[region][table] - now[region][table] >= made
        })
    })
}

#[cfg(all(test, not(feature = "loop-release-stress")))]
mod tests;
