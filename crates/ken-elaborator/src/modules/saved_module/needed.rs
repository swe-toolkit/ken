//! What a program needs of its saved modules
//! (`LANG-CHECK-LOADS-SAVED-MODULES`).
//!
//! Admitting all of a program's imports takes longer than checking the program,
//! and most of them have no part in it. So the kernel is given what these
//! reach, through types and bodies:
//!
//! - every declaration whose name stands in a text that this run checks, outside
//!   comments,
//! - every class, record and instance, and the standard operators,
//! - every assumption, so that the kernel's own list of them is complete,
//! - the hole of every recorded obligation, so that a report can ask whether it is
//!   proved.
//!
//! The names are only compared as they are spelled. This need not be exact: the
//! environment notes a question about a declaration that was left out, and then
//! the run is repeated with all of them.

use std::collections::{BTreeMap, HashMap, HashSet};

use ken_kernel::GlobalId;

use super::sources::Sources;
use super::{File, Step, Steps};
use crate::lexer::{Lexer, Token};
use crate::modules::octets::{In, Numbers, Octets};
use crate::standard_operators::{is_standard_operator_home, StandardOperatorRole};

/// The declarations to admit: for each loaded module, how far the first number
/// of each is from the first number of the module.
pub(in crate::modules) type Needed = BTreeMap<String, HashSet<u32>>;

/// Before anything is loaded, no module has its numbers yet. Here each one gets
/// a range of this size, after one for the prelude.
const RANGE: u32 = 1 << 20;

/// The identifiers and the texts of what is checked from source.
struct Spelled<'t> {
    words: HashSet<String>,
    texts: Vec<&'t str>,
}

impl<'t> Spelled<'t> {
    fn of(texts: Vec<&'t str>) -> Self {
        let mut words = HashSet::new();
        for text in &texts {
            // A text without tokens is refused later.
            for (token, _) in Lexer::lex(text).unwrap_or_default() {
                if let Token::Ident(word) | Token::ConId(word) = token {
                    words.insert(word);
                }
            }
        }
        Self { words, texts }
    }

    /// Whether `name` can be meant somewhere in the texts: its last component
    /// stands there, as `C` of `M.T.C` does. A proof is only ever written after
    /// its subject, so both parts of `M.subject::proof` have to stand there.
    fn has(&self, name: &str) -> bool {
        match name.rsplit_once("::") {
            Some((subject, proof)) => self.has(subject) && self.has_last(proof),
            None => self.has_last(name),
        }
    }

    /// An operator can hold a point itself, so each rest after one is tried.
    fn has_last(&self, name: &str) -> bool {
        let points = name.char_indices().filter(|(_, c)| *c == '.');
        let rests = points.map(|(at, _)| &name[at + 1..]);
        std::iter::once(name).chain(rests).any(|rest| {
            if rest.chars().all(in_word) {
                self.words.contains(rest)
            } else if rest.starts_with(in_word) {
                false // The path of a module before the name.
            } else {
                self.texts.iter().any(|text| text.contains(rest))
            }
        })
    }
}

fn in_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '\''
}

/// A declaration of a file: its numbers, and the numbers in its type and body.
struct Node {
    first: u32,
    end: u32,
    uses: Vec<GlobalId>,
}

/// The declarations of a file, in the order of their numbers, and which of them
/// are assumptions.
fn nodes(steps: &mut Steps, own: (u32, u32)) -> Result<(Vec<Node>, Vec<GlobalId>), String> {
    let mut nodes: Vec<Node> = Vec::new();
    let mut assumptions = Vec::new();
    let mut next = own.0;
    for (step, uses) in steps.steps.iter().zip(&mut steps.mentioned) {
        let numbers = match step {
            Step::Skip(count) => {
                next = next.saturating_add(*count);
                continue;
            }
            Step::Bodies(group) => {
                // The members of a group need each other.
                for (id, _) in group {
                    let node = node(&mut nodes, *id).ok_or("a body without its type")?;
                    node.uses.extend_from_slice(uses);
                }
                continue;
            }
            Step::Data { numbers, .. } => *numbers,
            Step::Postulate { .. } => {
                assumptions.push(GlobalId(next));
                1
            }
            Step::Literal { .. } | Step::Stage { .. } => 1,
        };
        let end = next.saturating_add(numbers);
        nodes.push(Node {
            first: next,
            end,
            uses: std::mem::take(uses),
        });
        next = end;
    }
    if next != own.1 {
        return Err("the declarations do not use the numbers that the file states".into());
    }
    Ok((nodes, assumptions))
}

fn node(nodes: &mut [Node], id: GlobalId) -> Option<&mut Node> {
    let after = nodes.partition_point(|node| node.first <= id.0);
    let node = nodes.get_mut(after.checked_sub(1)?)?;
    (id.0 < node.end).then_some(node)
}

/// What the program needs of `files`. An error is a file that the loader would
/// refuse too.
pub(in crate::modules) fn needed(
    prelude: u32,
    sources: &Sources,
    files: &BTreeMap<String, Vec<u8>>,
) -> Result<Needed, String> {
    let modules: Vec<&str> = sources.modules().collect();
    let first = |index: usize| {
        let index = u32::try_from(index + 1).ok()?;
        index.checked_mul(RANGE)
    };
    if prelude > RANGE || first(modules.len()).is_none() {
        return Err("too many declarations".into());
    }
    let first = |index: usize| (index as u32 + 1) * RANGE;
    let index_of = |module: &str| {
        let index = modules.binary_search(&module).ok();
        index.ok_or_else(|| format!("{module} has no source"))
    };

    let mut ranges: Vec<(u32, u32)> = (0..modules.len())
        .map(|index| (first(index), first(index) + RANGE))
        .collect();
    for (module, octets) in files {
        let index = index_of(module)?;
        let numbers = Numbers {
            prelude,
            own: (0, 0),
            imports: Vec::new(),
        };
        let count = u32::get(&mut In::new(octets, &numbers))?;
        if count > RANGE {
            return Err("too many declarations".into());
        }
        ranges[index].1 = first(index) + count;
    }

    let mut pending = Vec::new();
    let mut read: BTreeMap<usize, (File, Vec<Node>)> = BTreeMap::new();
    for (module, octets) in files {
        let index = index_of(module)?;
        let imports = sources.reached(module);
        let imports = imports
            .into_iter()
            .map(|import| Ok(ranges[index_of(import)?]));
        let numbers = Numbers {
            prelude,
            own: ranges[index],
            imports: imports.collect::<Result<_, String>>()?,
        };
        let mut from = In::new(octets, &numbers);
        u32::get(&mut from)?;
        let mut file = File::get(&mut from)?;
        from.end()?;
        let (nodes, mut assumptions) = nodes(&mut file.steps, numbers.own)?;
        pending.append(&mut assumptions);
        read.insert(index, (file, nodes));
    }

    let spelled = Spelled::of(sources.texts_without(files));
    let named: HashMap<&str, GlobalId> = read
        .values()
        .flat_map(|(file, _)| file.names.iter().map(|(name, id)| (name.as_str(), *id)))
        .collect();
    for (file, _) in read.values() {
        for (name, id) in &file.names {
            if spelled.has(name) {
                pending.push(*id);
            }
        }
        for (module, public) in &file.tables {
            // A public name can be another one than that of the declaration.
            let home = is_standard_operator_home(module);
            let operator = |name: &str| {
                home && (StandardOperatorRole::BINDING_BACKED.iter()).any(|r| r.glyph() == name)
            };
            for (name, canonical) in public {
                if spelled.has(name) || operator(name) {
                    pending.extend(named.get(canonical.as_str()));
                }
            }
        }
        let obligations = file.results.iter().flat_map(|result| &result.obligations);
        pending.extend(obligations.map(|obligation| obligation.hole_id));
        pending.extend(file.named_fields.iter().map(|fields| fields.type_id));
        pending.extend(file.instances.iter().map(|info| info.instance_id));
    }

    let mut needed: Needed = files
        .keys()
        .map(|module| (module.clone(), HashSet::new()))
        .collect();
    while let Some(id) = pending.pop() {
        let Some(index) = (id.0 / RANGE).checked_sub(1) else {
            continue;
        };
        let index = index as usize;
        // A module that is checked from source has all its declarations.
        let Some((_, nodes)) = read.get_mut(&index) else {
            continue;
        };
        let node = node(nodes, id).ok_or("a number without a declaration is used")?;
        let set = needed.get_mut(modules[index]).ok_or("no such module")?;
        if set.insert(node.first - first(index)) {
            pending.append(&mut node.uses);
        }
    }
    Ok(needed)
}
