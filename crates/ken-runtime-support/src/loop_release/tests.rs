use super::*;
use crate::boundary_value::{
    BOUNDARY_NODE_STRIDE, BOUNDARY_REGION_HEADER_BYTES, BOUNDARY_TAG_BITS,
};

const HEADER_WORDS: usize = BOUNDARY_REGION_HEADER_BYTES as usize / 8;

fn word(tag: BoundaryTag, index: u64) -> u64 {
    (index << BOUNDARY_TAG_BITS) | tag as u64
}

/// One region's own tables behind a published header.
struct Tables {
    header: Vec<u64>,
    nodes: Vec<u64>,
    words: Vec<u64>,
    names: Vec<u64>,
    data: Vec<u8>,
    limbs: Vec<u64>,
}

impl Tables {
    fn new([nodes, words, data, limbs]: Counts) -> Self {
        let mut tables = Self {
            header: vec![0; HEADER_WORDS],
            nodes: vec![0; nodes as usize * NODE_WORDS],
            words: vec![0; words as usize],
            names: vec![0; words as usize],
            data: vec![0; data as usize],
            limbs: vec![0; limbs as usize],
        };
        for (field, value) in [
            (RegionHeaderField::Nodes, tables.nodes.as_mut_ptr() as u64),
            (RegionHeaderField::Words, tables.words.as_mut_ptr() as u64),
            (RegionHeaderField::Names, tables.names.as_mut_ptr() as u64),
            (RegionHeaderField::Data, tables.data.as_mut_ptr() as u64),
            (RegionHeaderField::Limbs, tables.limbs.as_mut_ptr() as u64),
            (RegionHeaderField::NodeCapacity, nodes),
            (RegionHeaderField::WordCapacity, words),
            (RegionHeaderField::DataCapacity, data),
            (RegionHeaderField::LimbCapacity, limbs),
        ] {
            tables.header[field as usize] = value;
        }
        tables
    }

    fn region(&mut self) -> Region {
        Region {
            header: self.header.as_mut_ptr(),
        }
    }

    /// Raise a count as the emitted allocator does, and return where it was.
    fn claim(&mut self, table: usize, amount: u64) -> u64 {
        let region = self.region();
        let mut counts = region.counts();
        let at = counts[table];
        counts[table] += amount;
        assert!(counts[table] <= region.capacities()[table], "table {table} is full");
        region.set_counts(counts);
        at
    }

    /// Every cell at or above the counts, in all five tables.
    fn is_clear_above_its_counts(&mut self) -> bool {
        let [nodes, words, data, limbs] = self.region().counts().map(|count| count as usize);
        self.nodes[nodes * NODE_WORDS..].iter().all(|cell| *cell == 0)
            && self.words[words..].iter().all(|cell| *cell == 0)
            && self.names[words..].iter().all(|cell| *cell == 0)
            && self.data[data..].iter().all(|cell| *cell == 0)
            && self.limbs[limbs..].iter().all(|cell| *cell == 0)
    }
}

/// What a word denotes, read back through the tables.
#[derive(Clone, Debug, Eq, PartialEq)]
enum Value {
    Immediate(u64),
    Bytes(u8, Vec<u8>),
    Int(u8, Vec<u64>),
    /// Tag byte, tag id, and each field with its name.
    Node(u8, u64, Vec<(u64, Value)>),
}

/// An activation with one loop running in it.
struct Loop {
    invocation: Tables,
    persistent: Tables,
    stack: ControlStackV1,
    owner: LoopReleaseV1,
    replies: ReplyArenaV1,
    state: LoopStateV1,
}

impl Loop {
    fn new(capacity: Counts) -> Self {
        let mut invocation = Tables::new(capacity);
        let persistent = Tables::new(capacity);
        invocation.header[RegionHeaderField::Persistent as usize] =
            persistent.header.as_ptr() as u64;
        Self {
            invocation,
            persistent,
            stack: ControlStackV1::default(),
            owner: LoopReleaseV1::default(),
            replies: ReplyArenaV1::default(),
            state: LoopStateV1::default(),
        }
    }

    /// The head as generated code runs it: a call only when a trigger is
    /// reached.
    fn head(&mut self, inputs: &mut [u64]) -> i64 {
        let state = std::ptr::from_ref(&self.state).cast::<u8>();
        let due = LOOP_TRIGGERS.iter().any(|(owner, count, trigger)| {
            let owner = match owner {
                LoopCountOwner::Invocation => self.invocation.header.as_ptr().cast::<u8>(),
                LoopCountOwner::Persistent => self.persistent.header.as_ptr().cast(),
                LoopCountOwner::Replies => std::ptr::from_ref(&self.replies).cast(),
            };
            // SAFETY: each offset is a word of its record.
            let [count, trigger] = [
                owner.wrapping_add(*count as usize),
                state.wrapping_add(*trigger as usize),
            ]
            .map(|word| unsafe { *word.cast::<u64>() });
            count >= trigger
        });
        if due {
            self.call(inputs)
        } else {
            BOUNDARY_OK
        }
    }

    fn call(&mut self, inputs: &mut [u64]) -> i64 {
        let mut cell = 0u64;
        let services = GeneratedActivationServicesV1::new(
            &mut cell,
            self.invocation.header.as_mut_ptr(),
            (&mut cell as *mut u64).cast(),
            (&mut self.stack as *mut ControlStackV1).cast(),
            (&mut self.owner as *mut LoopReleaseV1).cast(),
            &mut self.replies,
        );
        // SAFETY: every pointer is a live field of `self` or `inputs`.
        unsafe {
            ken_activation_v1_loop_head(
                &services,
                &mut self.state,
                inputs.as_mut_ptr(),
                inputs.len() as u64,
            )
        }
    }

    /// Run a head at which a release is due, whatever the loop has made.
    fn head_when_due(&mut self, inputs: &mut [u64]) -> i64 {
        self.state.trigger = [[0; 4]; 2];
        self.call(inputs)
    }

    fn tables(&mut self, tag: BoundaryTag) -> &mut Tables {
        match tag.referent_owner() {
            BoundaryReferentOwner::PersistentStore => &mut self.persistent,
            _ => &mut self.invocation,
        }
    }

    /// Allocate a node with `fields` still zero, as lowering does before it
    /// converts the children.
    fn alloc(&mut self, tag: BoundaryTag, class: BoundaryClass, id: u64, fields: u64) -> u64 {
        let tables = self.tables(tag);
        let node = tables.claim(NODES, 1);
        let at = tables.claim(WORDS, fields);
        let region = tables.region();
        // SAFETY: `claim` checked the capacity.
        unsafe {
            region.set_node_field(node, NodeField::Class, class as u64);
            region.set_node_field(node, NodeField::Owner, tag.referent_owner() as u64);
            region.set_node_field(node, NodeField::TagId, id);
            region.set_node_field(node, NodeField::FieldCount, fields);
            region.set_node_field(node, NodeField::FieldsAt, at);
        }
        word(tag, node)
    }

    fn store(&mut self, parent: u64, field: u64, child: u64) {
        let (tables, node) = self.named(parent);
        let at = tables.nodes[node * NODE_WORDS + NodeField::FieldsAt as usize];
        tables.words[(at + field) as usize] = child;
        tables.names[(at + field) as usize] = 700 + field;
    }

    fn named(&mut self, word: u64) -> (&mut Tables, usize) {
        let tag = BoundaryTag::from_bits(word & BOUNDARY_TAG_MASK).expect("a tag");
        (self.tables(tag), (word >> BOUNDARY_TAG_BITS) as usize)
    }

    fn node(&mut self, tag: BoundaryTag, id: u64, children: &[u64]) -> u64 {
        let node = self.alloc(tag, BoundaryClass::Constructor, id, children.len() as u64);
        for (field, child) in children.iter().enumerate() {
            self.store(node, field as u64, *child);
        }
        node
    }

    /// Give an allocated `Bytes` node its contents, which claims its span.
    fn fill_bytes(&mut self, node: u64, bytes: &[u8]) {
        let (tables, node) = self.named(node);
        let at = tables.claim(DATA, bytes.len() as u64);
        tables.data[at as usize..][..bytes.len()].copy_from_slice(bytes);
        tables.nodes[node * NODE_WORDS + NodeField::Extent as usize] = at;
        tables.nodes[node * NODE_WORDS + NodeField::Payload as usize] = bytes.len() as u64;
    }

    fn bytes(&mut self, bytes: &[u8]) -> u64 {
        let node = self.alloc(BoundaryTag::PersistentGround, BoundaryClass::Bytes, 0, 0);
        self.fill_bytes(node, bytes);
        node
    }

    fn int(&mut self, limbs: &[u64]) -> u64 {
        let node = self.alloc(BoundaryTag::PersistentGround, BoundaryClass::Int, 0, 0);
        let (tables, index) = self.named(node);
        let at = tables.claim(LIMBS, limbs.len() as u64);
        tables.limbs[at as usize..][..limbs.len()].copy_from_slice(limbs);
        let cells = &mut tables.nodes[index * NODE_WORDS..][..NODE_WORDS];
        cells[NodeField::Extent as usize] = BOUNDARY_INT_REGION_LIMBS;
        cells[NodeField::LimbsAt as usize] = at;
        cells[NodeField::LimbCount as usize] = limbs.len() as u64;
        cells[NodeField::IntSealed as usize] = 1;
        node
    }

    fn garbage(&mut self, nodes: usize) {
        for _ in 0..nodes {
            let kept = self.node(BoundaryTag::PersistentGround, 9, &[]);
            self.node(BoundaryTag::InvocationAggregate, 9, &[kept, kept]);
            self.bytes(b"garbage");
            self.int(&[9, 9]);
        }
    }

    fn read(&mut self, word: u64) -> Value {
        let Some((_, node)) = referent(word).expect("a readable word") else {
            return Value::Immediate(word);
        };
        let tag = (word & BOUNDARY_TAG_MASK) as u8;
        let tag_of = BoundaryTag::from_bits(word & BOUNDARY_TAG_MASK).expect("a tag");
        let tables = self.tables(tag_of).region();
        assert!(node < tables.counts()[NODES], "a word past the live nodes");
        // SAFETY: the index was just checked.
        let (span, id, at, count) = unsafe {
            (
                owned_span(tables, node),
                tables.node_field(node, NodeField::TagId),
                tables.node_field(node, NodeField::FieldsAt) as usize,
                tables.node_field(node, NodeField::FieldCount) as usize,
            )
        };
        let tables = self.tables(tag_of);
        if let Some((table, start, length)) = span {
            assert!(start + length <= tables.region().counts()[table], "a span past its table");
            let range = start as usize..(start + length) as usize;
            return if table == DATA {
                Value::Bytes(tag, tables.data[range].to_vec())
            } else {
                Value::Int(tag, tables.limbs[range].to_vec())
            };
        }
        let fields = tables.words[at..at + count]
            .iter()
            .copied()
            .zip(tables.names[at..at + count].iter().copied())
            .collect::<Vec<_>>();
        let fields = fields
            .into_iter()
            .map(|(word, name)| (name, self.read(word)))
            .collect();
        Value::Node(tag, id, fields)
    }

    fn counts(&mut self) -> [Counts; 2] {
        [
            self.invocation.region().counts(),
            self.persistent.region().counts(),
        ]
    }
}

const ROOMY: Counts = [4096, 8192, 65536, 8192];
const IMMEDIATE: u64 = (5 << BOUNDARY_TAG_BITS) | BoundaryTag::ImmediateInt as u64;

#[test]
fn the_state_fits_its_published_size() {
    assert_eq!(LOOP_STATE_BYTES as usize, 20 * 8);
    assert_eq!(BOUNDARY_NODE_STRIDE as usize, NODE_WORDS * 8);
}

/// Durable invariant: a release changes no value the next iteration can read.
/// The graph has what a slide can get wrong: a parent made before its child,
/// which has children of its own and is reached in no other way, a node shared
/// under two tags, fields with names, two byte spans claimed in the
/// other order than their nodes, an empty one, a wide `Int`, a reference to a
/// node older than the loop, and garbage between all of them.
#[test]
fn a_release_keeps_the_values_the_inputs_reach() {
    let mut running = Loop::new(ROOMY);
    let older = running.node(BoundaryTag::InvocationAggregate, 1, &[IMMEDIATE]);
    running.garbage(2);
    let mut inputs = [older];
    assert_eq!(running.head(&mut inputs), BOUNDARY_OK);
    let entry = running.counts();

    running.garbage(3);
    let parent = running.alloc(
        BoundaryTag::InvocationAggregate,
        BoundaryClass::Record,
        2,
        5,
    );
    running.garbage(1);
    let first = running.alloc(BoundaryTag::PersistentGround, BoundaryClass::Bytes, 0, 0);
    let second = running.alloc(BoundaryTag::PersistentGround, BoundaryClass::Bytes, 0, 0);
    running.fill_bytes(second, b"claimed first");
    running.garbage(1);
    running.fill_bytes(first, b"claimed second");
    let empty = running.bytes(b"");
    let shared = running.node(BoundaryTag::InvocationAggregate, 3, &[first, empty]);
    let alias = (shared & !BOUNDARY_TAG_MASK) | BoundaryTag::InvocationBorrowed as u64;
    let wide = running.int(&[1, 2, 3]);
    for (field, child) in [shared, alias, second, wide, older].into_iter().enumerate() {
        running.store(parent, field as u64, child);
    }
    running.garbage(2);

    let mut inputs = [parent, IMMEDIATE, older, parent];
    let before = inputs.map(|word| running.read(word));
    assert_eq!(running.head_when_due(&mut inputs), BOUNDARY_OK);
    assert_eq!(inputs.map(|word| running.read(word)), before);
    assert_eq!((running.owner.releases, running.owner.skips), (1, 0));

    // Only the survivors are left above the entry counts, once each.
    let [invocation, persistent] = running.counts();
    assert_eq!(invocation[NODES] - entry[INVOCATION][NODES], 2);
    assert_eq!(invocation[WORDS] - entry[INVOCATION][WORDS], 5 + 2);
    assert_eq!(persistent[NODES] - entry[PERSISTENT][NODES], 4);
    assert_eq!(persistent[DATA] - entry[PERSISTENT][DATA], 13 + 14);
    assert_eq!(persistent[LIMBS] - entry[PERSISTENT][LIMBS], 3);
    assert!(running.invocation.is_clear_above_its_counts());
    assert!(running.persistent.is_clear_above_its_counts());
}

/// Durable invariant: a node made before the loop stays where it is, whatever
/// the inputs reach, because frames outside the loop may name it.
#[test]
fn nothing_older_than_the_loop_is_touched() {
    let mut running = Loop::new(ROOMY);
    let kept = running.bytes(b"outside");
    let kept = running.node(BoundaryTag::InvocationAggregate, 4, &[kept]);
    let entry = running.counts();
    assert_eq!(running.head(&mut [IMMEDIATE]), BOUNDARY_OK);
    let before = running.read(kept);
    for _ in 0..3 {
        running.garbage(5);
        assert_eq!(running.head_when_due(&mut [IMMEDIATE]), BOUNDARY_OK);
        assert_eq!(running.counts(), entry);
        assert_eq!(running.read(kept), before);
    }
}

/// Durable invariant: a loop whose live data is bounded never runs out, however
/// many iterations it makes, and what it allocated is still reported.
#[test]
fn a_long_loop_stays_within_a_small_region() {
    const TURNS: u64 = 10_000;
    let mut running = Loop::new([600, 1200, 4000, 600]);
    let mut inputs = [IMMEDIATE, IMMEDIATE];
    for turn in 0..TURNS {
        assert_eq!(running.head(&mut inputs), BOUNDARY_OK);
        if turn > 0 {
            let Value::Node(_, id, fields) = running.read(inputs[1]) else {
                panic!("the last iteration's node");
            };
            let bytes = (turn - 1).to_le_bytes().to_vec();
            assert_eq!(id, turn - 1);
            assert_eq!(fields[0].1, Value::Bytes(BoundaryTag::PersistentGround as u8, bytes));
        }
        running.garbage(1);
        let bytes = running.bytes(&turn.to_le_bytes());
        inputs[1] = running.node(BoundaryTag::InvocationAggregate, turn, &[bytes]);
    }
    let live = running.counts();
    let allocated = |region: usize, table: usize| {
        live[region][table] + running.owner.released(region == PERSISTENT)[table]
    };
    assert_eq!(allocated(INVOCATION, NODES), 2 * TURNS);
    assert_eq!(allocated(INVOCATION, WORDS), 3 * TURNS);
    assert_eq!(allocated(PERSISTENT, NODES), 4 * TURNS);
    assert_eq!(allocated(PERSISTENT, DATA), 15 * TURNS);
    assert_eq!(allocated(PERSISTENT, LIMBS), 2 * TURNS);
}

/// Durable invariant: a release needs no free cell.
#[test]
fn a_full_region_can_still_release() {
    let mut running = Loop::new([8, 8, 8, 8]);
    assert_eq!(running.head(&mut [IMMEDIATE]), BOUNDARY_OK);
    for _ in 0..7 {
        running.node(BoundaryTag::InvocationAggregate, 9, &[IMMEDIATE]);
    }
    let last = running.node(BoundaryTag::InvocationAggregate, 7, &[IMMEDIATE]);
    let mut inputs = [last];
    let before = running.read(last);
    assert_eq!(running.head(&mut inputs), BOUNDARY_OK);
    assert_eq!(inputs[0], word(BoundaryTag::InvocationAggregate, 0));
    assert_eq!(running.read(inputs[0]), before);
    assert_eq!(running.counts()[INVOCATION], [1, 1, 0, 0]);
}

/// RT-NATIVE-LOOP-RELEASE-WALKS-ALL-IT-KEEPS AC-1. Durable invariant: a loop that
/// keeps a list and drops a window of octets each turn does work in proportion to
/// its turns. The windows fill a table of one region and the list tables of the
/// other, so a release that the windows make due walks the whole list and frees
/// none of it.
///
/// MEASURED: nodes that the releases read, for 1,000 and 4,000 turns, and the
/// octets held at each head. CLAIMED: four times the turns take at most five
/// times the work, on any clock, and what is held stays in proportion to the
/// list. THE GAP: one shape of loop, driven here and not by generated code, with
/// a data limit that is large enough.
#[test]
fn a_dropped_window_does_not_make_a_loop_walk_its_list_each_turn() {
    const WINDOW: u64 = 2048;
    let walked = |turns: u64| {
        let mut running = Loop::new([16384, 32768, 1 << 21, 1024]);
        let mut inputs = [IMMEDIATE];
        assert_eq!(running.head(&mut inputs), BOUNDARY_OK);
        for turn in 0..turns {
            running.bytes(&[7; WINDOW as usize]);
            let fields = [IMMEDIATE, inputs[0]];
            inputs[0] = running.node(BoundaryTag::InvocationAggregate, turn, &fields);
            assert_eq!(running.head(&mut inputs), BOUNDARY_OK);
            // A list entry takes 120 octets: a node, and two words with names.
            let held = running.counts()[PERSISTENT][DATA];
            assert!(held <= 120 * (turn + 1) + LEAST_GROWTH + WINDOW, "turn {turn}: {held}");
        }
        assert_eq!(running.counts()[INVOCATION], [turns, 2 * turns, 0, 0]);
        running.owner.walked
    };
    let [few, many] = [1_000, 4_000].map(walked);
    eprintln!("1,000 turns walk {few} nodes, 4,000 turns {many}");
    assert!(few >= 1_000, "{few} nodes");
    assert!(many <= 5 * few, "{few} nodes, then {many}");
}

/// The work stays in proportion: a head releases only when a table has grown by
/// the octets that the last release kept in all of them, 256 cells at least.
#[test]
fn a_head_waits_until_a_release_is_worth_it() {
    let mut running = Loop::new(ROOMY);
    assert_eq!(running.head(&mut []), BOUNDARY_OK);
    let mut live = IMMEDIATE;
    let mut grown = Vec::new();
    let mut since = 0;
    for _ in 0..2000 {
        live = running.node(BoundaryTag::InvocationAggregate, 9, &[live]);
        since += 1;
        let releases = running.owner.releases;
        let mut inputs = [live];
        assert_eq!(running.head(&mut inputs), BOUNDARY_OK);
        live = inputs[0];
        if running.owner.releases > releases {
            grown.push(since);
            since = 0;
        }
    }
    // Everything survives, a node of 88 octets and a word of 16 each turn, so each
    // wait is 104/88 of all that is live.
    assert_eq!(grown, [256, 302, 659]);
}

/// Durable invariant: a cycle does not keep the head from ending. Generated code
/// builds none; a test fixture does.
#[test]
fn a_cycle_is_kept_once() {
    let mut running = Loop::new(ROOMY);
    assert_eq!(running.head(&mut []), BOUNDARY_OK);
    running.garbage(1);
    let first = running.node(BoundaryTag::InvocationAggregate, 5, &[IMMEDIATE]);
    let second = running.node(BoundaryTag::InvocationAggregate, 6, &[first]);
    running.store(first, 0, second);
    let mut inputs = [second];
    assert_eq!(running.head_when_due(&mut inputs), BOUNDARY_OK);
    assert_eq!(inputs[0], word(BoundaryTag::InvocationAggregate, 1));
    assert_eq!(running.counts()[INVOCATION][NODES], 2);
    let [first, second] = [0, 1].map(|index| running.invocation.words[index]);
    assert_eq!(first, word(BoundaryTag::InvocationAggregate, 1));
    assert_eq!(second, word(BoundaryTag::InvocationAggregate, 0));
}

/// Durable invariant: a graph no reader would accept is reported by the status
/// the boundary readers use, and is left as it was.
#[test]
fn a_malformed_graph_is_reported_and_left_alone() {
    type Damage = fn(&mut Loop, u64) -> u64;
    let rows: [(&str, i64, Damage); 8] = [
        ("an unknown tag", BOUNDARY_ERR_TAG, |_, node| node | 0xff),
        ("the retired tag", BOUNDARY_ERR_RETIRED_LANE, |_, _| {
            word(BoundaryTag::PersistentClosure, 0)
        }),
        ("a node past the count", BOUNDARY_ERR_BOUNDS, |_, _| {
            word(BoundaryTag::InvocationAggregate, 999)
        }),
        ("an unknown tag in a field", BOUNDARY_ERR_TAG, |running, node| {
            running.store(node, 0, 0xff);
            node
        }),
        ("fields past the count", BOUNDARY_ERR_BOUNDS, |running, node| {
            let (tables, node) = running.named(node);
            tables.nodes[node * NODE_WORDS + NodeField::FieldCount as usize] = u64::MAX;
            word(BoundaryTag::InvocationAggregate, node as u64)
        }),
        ("bytes past the count", BOUNDARY_ERR_BOUNDS, |running, _| {
            let bytes = running.bytes(b"abc");
            let (tables, node) = running.named(bytes);
            tables.nodes[node * NODE_WORDS + NodeField::Payload as usize] = 4;
            bytes
        }),
        ("a persistent parent", BOUNDARY_ERR_ESCAPE, |running, node| {
            running.node(BoundaryTag::PersistentGround, 8, &[node])
        }),
        ("a sealed region", BOUNDARY_ERR_SEALED, |running, node| {
            running.persistent.header[RegionHeaderField::Sealed as usize] = 1;
            node
        }),
    ];
    for (name, status, damage) in rows {
        let mut running = Loop::new(ROOMY);
        assert_eq!(running.head(&mut []), BOUNDARY_OK);
        running.garbage(1);
        let node = running.node(BoundaryTag::InvocationAggregate, 6, &[IMMEDIATE]);
        let mut inputs = [node, damage(&mut running, node)];
        let given = inputs;
        let before = (running.counts(), running.invocation.words.clone());
        assert_eq!(running.head_when_due(&mut inputs), status, "{name}");
        assert_eq!(inputs, given, "{name}");
        let after = (running.counts(), running.invocation.words.clone());
        assert_eq!(after, before, "{name}");
        assert_eq!(running.owner.releases, 0, "{name}");
    }
}

/// Durable invariant: with a control-stack record of the loop's own still open,
/// the head releases nothing, because the record's words are not its roots.
#[test]
fn a_record_opened_in_the_loop_prevents_a_release() {
    let mut running = Loop::new(ROOMY);
    assert_eq!(running.head(&mut []), BOUNDARY_OK);
    running.garbage(1);
    let made = running.counts();
    running.stack = ControlStackV1::with_open_record();
    assert_eq!(running.head_when_due(&mut []), BOUNDARY_OK);
    assert_eq!(running.counts(), made);
    assert_eq!((running.owner.releases, running.owner.skips), (0, 1));
    running.stack = ControlStackV1::default();
    assert_eq!(running.head_when_due(&mut []), BOUNDARY_OK);
    assert_eq!(running.counts(), [[0; 4]; 2]);
}

/// Durable invariant: the replies that a loop's turns received go when they count
/// for enough, and those from before the loop stay. No node is read for it: only
/// the trigger of the replies is reached, so no region is released.
#[test]
fn a_loop_releases_the_replies_that_its_turns_received() {
    let mut running = Loop::new(ROOMY);
    let older = running.replies.push(b"older".to_vec()).as_ptr();
    let held = running.replies.held();
    let live = running.node(BoundaryTag::InvocationAggregate, 9, &[IMMEDIATE]);
    for turn in 0..100 {
        assert_eq!(running.head(&mut [live]), BOUNDARY_OK);
        assert!(running.replies.held() < held + REPLY_GROWTH, "turn {turn}");
        running.replies.push(vec![turn; REPLY_GROWTH as usize / 4]);
    }
    running.replies.push(vec![0; REPLY_GROWTH as usize]);
    assert_eq!(running.head(&mut [live]), BOUNDARY_OK);
    assert_eq!((running.replies.held(), running.replies.count()), (held, 1));
    assert_eq!(running.replies.push(Vec::new()).len(), 0);
    // SAFETY: the oldest reply was not released, so it did not move.
    assert_eq!(unsafe { std::slice::from_raw_parts(older, 5) }, b"older");
    assert_eq!((running.owner.releases, running.owner.skips), (0, 0));
}

/// Durable invariant: a loop that starts inside another one releases only what
/// its own turns received.
#[test]
fn an_inner_loop_leaves_the_replies_of_the_turn_around_it() {
    let mut running = Loop::new(ROOMY);
    assert_eq!(running.head(&mut []), BOUNDARY_OK);
    running.replies.push(vec![1; 2 * REPLY_GROWTH as usize]);
    let outer = std::mem::take(&mut running.state);
    assert_eq!(running.head(&mut []), BOUNDARY_OK);
    running.replies.push(vec![2; 2 * REPLY_GROWTH as usize]);
    assert_eq!(running.head(&mut []), BOUNDARY_OK);
    assert_eq!(running.replies.count(), 1);
    running.state = outer;
    assert_eq!(running.head(&mut []), BOUNDARY_OK);
    assert_eq!(running.replies.count(), 0);
}

/// Durable invariant: a control-stack record of the loop's own keeps every reply,
/// and the first head after it is closed releases them.
#[test]
fn a_record_opened_in_the_loop_keeps_the_replies() {
    let mut running = Loop::new(ROOMY);
    assert_eq!(running.head(&mut []), BOUNDARY_OK);
    running.stack = ControlStackV1::with_open_record();
    for held in 1..=2 {
        running.replies.push(vec![0; REPLY_GROWTH as usize]);
        assert_eq!(running.head(&mut []), BOUNDARY_OK);
        assert_eq!(running.replies.count(), held);
    }
    running.stack = ControlStackV1::default();
    running.replies.push(vec![0; REPLY_GROWTH as usize]);
    assert_eq!(running.head(&mut []), BOUNDARY_OK);
    assert_eq!(running.replies.count(), 0);
}

#[test]
fn an_unbound_activation_is_refused() {
    let mut state = LoopStateV1::default();
    let services = GeneratedActivationServicesV1::default();
    // SAFETY: a null service is refused before it is read.
    let status = |services: *const _, state: *mut _| unsafe {
        ken_activation_v1_loop_head(services, state, std::ptr::null_mut(), 0)
    };
    assert_eq!(status(&services, &mut state), KEN_ACTIVATION_ERR_NULL);
    assert_eq!(status(std::ptr::null(), &mut state), KEN_ACTIVATION_ERR_NULL);
    assert_eq!(status(&services, std::ptr::null_mut()), KEN_ACTIVATION_ERR_NULL);
}
