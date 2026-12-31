//! The one reading of an operand and the one walk to the entry that it names
//! (ADR 0017 §4 step 4; spec 38 §1.12 and §1.12.1). The native lane, both
//! interpreter opens and the interpreter's in-memory host run this loop, so a path
//! cannot mean two things.
//!
//! The walk never opens the entry itself. It returns the directory that holds
//! the entry and the entry's name, and the caller opens that one name with
//! `O_NOFOLLOW`. A link that appears there after the walk is refused, not
//! followed.

use std::collections::VecDeque;

use crate::{
    CapabilityDeniedV1, FileErrorCauseV1, FsHandle, FsNames, IoErrorIdentityV1, OpenRequest,
    PathComponent, RootedHandle, SymlinkPolicy,
};

/// The most links one path may lead through, as on Linux.
pub const MAX_LINKS_V1: usize = 40;

/// How many of the directories it last entered a walk that follows links keeps
/// open. A `..` that goes back further opens the way down from the root again.
const OPEN_DIRECTORIES: usize = 16;

/// Linux's `ELOOP`, which `IOError` does not name.
const ELOOP: i32 = 40;

/// How a path ends after its last named component.
///
/// Both endings ask for a directory (`x/`, `x/.`). A final `.`, with or without
/// slashes after it (`x/.`, `x/./`), is also a component of its own: the kernel
/// looks it up in `x`, which needs the right to search `x`. It names the own
/// entry of `x`, not the entry in the parent, so the operations that create,
/// remove or move an entry refuse it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LeafSuffixV1 {
    #[default]
    None,
    Slash,
    Dot,
}

/// One step of a path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StepV1 {
    Name(Vec<u8>),
    /// A `..`.
    Up,
}

/// Where the walk of an operand begins, and what bounds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WalkFromV1<D> {
    /// At the grant's root, which the walk does not leave.
    Root(D),
    /// At `start`, with the names of the whole system. An absolute text of a
    /// link leads to `root`.
    System { root: D, start: D },
}

/// The folder in which an operand's first step is looked up.
#[derive(Clone, Debug, PartialEq, Eq)]
enum BeginV1 {
    /// The grant's root, which the operand cannot leave.
    Root,
    /// `/`, by an absolute operand under `FsNames::WholeSystem`.
    SystemRoot,
    /// The folder of the start, or why it could not be held. Only the walk
    /// needs it, so what the spelling alone refuses comes first.
    StartFolder(Result<FsHandle, IoErrorIdentityV1>),
}

/// An operand of a path operation, split into its steps.
///
/// An empty or `.` component names no entry and is no step, but how the operand
/// ends is kept in `suffix`, so nothing reads the spelling a second time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OperandV1 {
    begin: BeginV1,
    pub steps: Vec<StepV1>,
    pub suffix: LeafSuffixV1,
}

impl OperandV1 {
    /// Read `path` as `names` says. A name that only the whole system has, and a
    /// zero byte, are refused here.
    pub fn split(names: &FsNames, path: &[u8]) -> Result<Self, FileErrorCauseV1> {
        let escape = || FileErrorCauseV1::Capability(CapabilityDeniedV1::ScopeEscape);
        let absolute = path.starts_with(b"/");
        let begin = match names {
            _ if path.contains(&0) => return Err(escape()),
            FsNames::FromRoot if absolute => return Err(escape()),
            FsNames::FromRoot => BeginV1::Root,
            FsNames::WholeSystem { .. } if absolute => BeginV1::SystemRoot,
            FsNames::WholeSystem { start } => BeginV1::StartFolder(start.clone()),
        };
        let mut steps = Vec::new();
        let mut suffix = LeafSuffixV1::None;
        for component in path.split(|byte| *byte == b'/') {
            match component {
                b"" if suffix == LeafSuffixV1::None => suffix = LeafSuffixV1::Slash,
                b"" => {}
                b"." => suffix = LeafSuffixV1::Dot,
                b".." if begin == BeginV1::Root => return Err(escape()),
                b".." => {
                    suffix = LeafSuffixV1::None;
                    steps.push(StepV1::Up);
                }
                name => {
                    suffix = LeafSuffixV1::None;
                    steps.push(StepV1::Name(name.to_vec()));
                }
            }
        }
        // The empty operand is `.`.
        if path.is_empty() {
            suffix = LeafSuffixV1::Dot;
        }
        Ok(Self { begin, steps, suffix })
    }

    /// Whether the spelling asks for a directory.
    pub fn directory_leaf(&self) -> bool {
        self.suffix != LeafSuffixV1::None
    }

    /// Whether no entry's name ends the path, as in `/`, `.` and `x/..`. Such a
    /// path has nothing in a directory to make, remove, rename or link.
    pub fn names_no_entry(&self) -> bool {
        !matches!(self.steps.last(), Some(StepV1::Name(_)))
    }

    /// Where the walk begins in a grant with `root`. `held` gives a handle in the
    /// terms of the tree that is walked, or `None` for one of another tree.
    pub fn walk_from<D>(
        &self,
        root: &FsHandle,
        held: impl Fn(&FsHandle) -> Option<D>,
    ) -> Result<WalkFromV1<D>, FileErrorCauseV1> {
        let held = |handle: &FsHandle| {
            held(handle).ok_or(FileErrorCauseV1::Capability(CapabilityDeniedV1::ScopeEscape))
        };
        let root_folder = held(root)?;
        let start = match &self.begin {
            BeginV1::Root => return Ok(WalkFromV1::Root(root_folder)),
            BeginV1::SystemRoot => root,
            BeginV1::StartFolder(Ok(start)) => start,
            BeginV1::StartFolder(Err(error)) => return Err(FileErrorCauseV1::Io(*error)),
        };
        Ok(WalkFromV1::System {
            root: root_folder,
            start: held(start)?,
        })
    }
}

/// What an operation does when the last component it names is a link. The
/// policy alone decides every earlier component.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LastLinkV1 {
    /// The operation acts on the entry in its directory: create-new,
    /// create-directory, the two that make a link, remove and rename. It never
    /// follows.
    Entry,
    /// `change_entry_mode`, `set_entry_times` and `change_entry_owner`: they hold
    /// the entry itself and never follow.
    HoldEntry,
    /// The operation describes the entry: `file_metadata` and `read_link`. It
    /// follows only when the path asks for a directory (`x/`, `x/.`).
    Describe,
    /// An open for metadata. Under `NoFollow` it holds the link itself.
    OpenDescribe,
    /// The operation opens what the path names.
    Open,
}

impl LastLinkV1 {
    /// Whether a link in the last place is put to the policy, rather than
    /// being the entry the operation wants.
    fn asks_policy(self, directory: bool, policy: SymlinkPolicy) -> bool {
        match self {
            Self::Entry | Self::HoldEntry => false,
            Self::Describe => directory,
            Self::OpenDescribe => directory || policy == SymlinkPolicy::FollowWithinScope,
            Self::Open => true,
        }
    }

    /// The rule of a change to an entry: `change_entry_mode`, `set_entry_times` and
    /// `change_entry_owner` if `entry` is set, and otherwise `change_mode`,
    /// `set_times` and `change_owner`.
    pub fn of_change(entry: bool) -> Self {
        if entry {
            Self::HoldEntry
        } else {
            Self::Open
        }
    }

    /// What an operation answers for a link that it holds and does not take.
    /// `HoldEntry` is a mode change here and gives the kernel's own answer, since
    /// Linux keeps no mode for a link.
    pub fn held_link_refusal(self) -> FileErrorCauseV1 {
        match self {
            Self::HoldEntry => FileErrorCauseV1::Io(IoErrorIdentityV1::Unsupported),
            Self::Entry | Self::Describe | Self::OpenDescribe | Self::Open => {
                FileErrorCauseV1::Capability(CapabilityDeniedV1::SymlinkDenied)
            }
        }
    }

    /// Whether a last `/.` is looked up. An operation that makes, removes or
    /// moves an entry has its own rule for such a path.
    fn looks_up_dot(self) -> bool {
        self != Self::Entry
    }
}

/// A symbolic link as the walk sees it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkV1 {
    /// Its text, or why that could not be read, which is the answer of a walk that
    /// needs it.
    pub text: Result<Vec<u8>, FileErrorCauseV1>,
    /// `may_follow_link_v1` for this link where it stands.
    pub may_follow: bool,
}

/// What the walk asks of a file system.
pub trait LinkTreeV1 {
    type Dir: Clone;

    /// The link at `name`, or `None` if there is no entry or it is no link.
    /// Every failure to find out is an error, and it ends the walk with that
    /// answer, because no later step would report it as such.
    ///
    /// The open that follows never follows a link, so `None` opens nothing
    /// outside the root. But an open for metadata can hold a link, and it must
    /// refuse one where the policy asks for the target: `refuse_held_link_v1`.
    fn link(&self, directory: &Self::Dir, name: &[u8]) -> Result<Option<LinkV1>, FileErrorCauseV1>;

    /// Hold the directory at `name`, which is not a link.
    fn enter(&self, directory: &Self::Dir, name: &[u8]) -> Result<Self::Dir, FileErrorCauseV1>;

    /// Look up `.` in `directory`, as the kernel does for a last `/.`. It
    /// follows nothing and needs the right to search the directory, as a `..`
    /// that is looked up there does.
    fn own_entry(&self, directory: &Self::Dir) -> Result<Self::Dir, FileErrorCauseV1>;

    /// Look up `..` in `directory`, as the kernel does: `/` is its own parent. Only
    /// a walk with the names of the whole system asks.
    fn parent(&self, directory: &Self::Dir) -> Result<Self::Dir, FileErrorCauseV1>;

    /// Whether `directory` is on the proc file system, where the text of a link
    /// does not say where the link leads: a pipe's is `pipe:[1234]`. Only a walk
    /// with the names of the whole system asks.
    fn on_proc(&self, directory: &Self::Dir) -> Result<bool, FileErrorCauseV1>;

    /// Hold what the link `name` in `directory` leads to, by having the kernel
    /// follow it. It has to be a directory if `directory_leaf` is set.
    fn follow(
        &self,
        directory: &Self::Dir,
        name: &[u8],
        directory_leaf: bool,
    ) -> Result<Self::Dir, FileErrorCauseV1>;
}

/// Where a path ends.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResolvedV1<D> {
    /// The entry `name` in `parent`, which may not exist. `directory` says
    /// that the path, or the text of its last link, asks for a directory.
    Named {
        parent: D,
        name: Vec<u8>,
        directory: bool,
    },
    /// The path ended at a directory that the walk holds: one that a followed
    /// link led back to, or `x` for a path that ends in `x/.`. The root
    /// answers as the operand `.` does. With the names of the whole system, `/` is
    /// a directory like every other, and `is_root` is never set.
    Held { directory: D, is_root: bool },
    /// The entry that a last link on the proc file system led to, held. It may be
    /// of any kind and may have no name.
    Reached(D),
}

/// The directories entered from the root down to where the walk stands: the
/// name of each, and the last few of them open.
struct EnteredV1<D> {
    root: D,
    names: Vec<Vec<u8>>,
    /// The directories at the end of `names`, at most `most_open` of them.
    open: VecDeque<D>,
    most_open: usize,
}

impl<D: Clone> EnteredV1<D> {
    fn push(&mut self, name: Vec<u8>, directory: D) {
        self.names.push(name);
        self.open.push_back(directory);
        if self.open.len() > self.most_open {
            self.open.pop_front();
        }
    }

    /// Go back for one `..`. At the root there is no way back, and the answer
    /// is `false`.
    ///
    /// The kernel looks `..` up in the directory that is left, so that one must
    /// be searchable. Only the directory entered last can refuse: in every
    /// other the walk has looked up a name. So one that is no longer open is
    /// not asked again, and a run of `..` costs one way down at most.
    fn up<T: LinkTreeV1<Dir = D>>(&mut self, tree: &T) -> Result<bool, FileErrorCauseV1> {
        if let Some(left) = self.open.pop_back() {
            tree.own_entry(&left)?;
        }
        Ok(self.names.pop().is_some())
    }

    /// The directory where the walk stands. If it is no longer open, every
    /// name is entered again from the root, and `enter` never follows a link.
    /// So the walk stays below the root whatever was moved in between: a name
    /// that is gone or is now a link is an error, and a directory that took
    /// the name is used as a walk that starts now would use it.
    fn here<T: LinkTreeV1<Dir = D>>(&mut self, tree: &T) -> Result<D, FileErrorCauseV1> {
        if self.open.is_empty() {
            for name in std::mem::take(&mut self.names) {
                let parent = self.open.back().unwrap_or(&self.root);
                let directory = tree.enter(parent, &name)?;
                self.push(name, directory);
            }
        }
        Ok(self.open.back().unwrap_or(&self.root).clone())
    }
}

/// Where the walk stands.
enum PlaceV1<D> {
    /// Below the grant's root.
    Scoped(EnteredV1<D>),
    /// Anywhere in the system. The way there is not kept, because the kernel is
    /// asked for the way back.
    System { root: D, here: D },
}

impl<D: Clone> PlaceV1<D> {
    fn new(from: WalkFromV1<D>, policy: SymlinkPolicy) -> Self {
        match from {
            WalkFromV1::System { root, start } => Self::System { root, here: start },
            WalkFromV1::Root(root) => Self::Scoped(EnteredV1 {
                root,
                names: Vec::new(),
                open: VecDeque::new(),
                // Only a link's text can hold a `..`.
                most_open: match policy {
                    SymlinkPolicy::NoFollow => 1,
                    SymlinkPolicy::FollowWithinScope => OPEN_DIRECTORIES,
                },
            }),
        }
    }

    fn here<T: LinkTreeV1<Dir = D>>(&mut self, tree: &T) -> Result<D, FileErrorCauseV1> {
        match self {
            Self::Scoped(entered) => entered.here(tree),
            Self::System { here, .. } => Ok(here.clone()),
        }
    }

    fn enter(&mut self, name: Vec<u8>, directory: D) {
        match self {
            Self::Scoped(entered) => entered.push(name, directory),
            Self::System { here, .. } => *here = directory,
        }
    }

    fn up<T: LinkTreeV1<Dir = D>>(&mut self, tree: &T) -> Result<(), FileErrorCauseV1> {
        match self {
            Self::Scoped(entered) => {
                if !entered.up(tree)? {
                    return Err(FileErrorCauseV1::Capability(CapabilityDeniedV1::ScopeEscape));
                }
            }
            Self::System { here, .. } => *here = tree.parent(here)?,
        }
        Ok(())
    }

    /// Go to `/`, for an absolute text of a link.
    fn to_root(&mut self) -> Result<(), FileErrorCauseV1> {
        match self {
            Self::Scoped(_) => Err(FileErrorCauseV1::Capability(CapabilityDeniedV1::ScopeEscape)),
            Self::System { root, here } => {
                *here = root.clone();
                Ok(())
            }
        }
    }

    /// Whether the kernel follows a link in `parent`, instead of the walk.
    fn kernel_follows<T: LinkTreeV1<Dir = D>>(
        &self,
        tree: &T,
        parent: &D,
    ) -> Result<bool, FileErrorCauseV1> {
        match self {
            Self::Scoped(_) => Ok(false),
            Self::System { .. } => tree.on_proc(parent),
        }
    }

    /// The end of a path whose last step was no name.
    fn held<T: LinkTreeV1<Dir = D>>(
        mut self,
        tree: &T,
        suffix: LeafSuffixV1,
    ) -> Result<ResolvedV1<D>, FileErrorCauseV1> {
        let directory = self.here(tree)?;
        Ok(match self {
            // A folder below the root was searched on the way, and the root itself
            // is held: a last `/.` finds nothing new.
            Self::Scoped(entered) => ResolvedV1::Held {
                directory,
                is_root: entered.names.is_empty(),
            },
            Self::System { .. } => ResolvedV1::Held {
                directory: match suffix {
                    LeafSuffixV1::Dot => tree.own_entry(&directory)?,
                    LeafSuffixV1::None | LeafSuffixV1::Slash => directory,
                },
                is_root: false,
            },
        })
    }
}

/// Walk `steps` as `from` says. `suffix` says how the operand ended.
pub fn walk_scoped_v1<T: LinkTreeV1>(
    tree: &T,
    from: WalkFromV1<T::Dir>,
    steps: &[StepV1],
    mut suffix: LeafSuffixV1,
    last: LastLinkV1,
    policy: SymlinkPolicy,
) -> Result<ResolvedV1<T::Dir>, FileErrorCauseV1> {
    let denied = |denial| Err(FileErrorCauseV1::Capability(denial));
    let mut place = PlaceV1::new(from, policy);
    let mut steps: VecDeque<StepV1> = steps.iter().cloned().collect();
    let mut links = 0;
    while let Some(step) = steps.pop_front() {
        let StepV1::Name(name) = step else {
            place.up(tree)?;
            continue;
        };
        let parent = place.here(tree)?;
        let is_last = steps.is_empty();
        let link = if is_last && !last.asks_policy(suffix != LeafSuffixV1::None, policy) {
            None
        } else {
            tree.link(&parent, &name)?
        };
        let Some(link) = link else {
            if is_last {
                if suffix == LeafSuffixV1::Dot && last.looks_up_dot() {
                    let directory = tree.enter(&parent, &name)?;
                    return Ok(ResolvedV1::Held {
                        directory: tree.own_entry(&directory)?,
                        is_root: false,
                    });
                }
                return Ok(ResolvedV1::Named {
                    parent,
                    name,
                    directory: suffix != LeafSuffixV1::None,
                });
            }
            let directory = tree.enter(&parent, &name)?;
            place.enter(name, directory);
            continue;
        };
        let kernel_follows = place.kernel_follows(tree, &parent)?;
        let text = match link.text {
            _ if kernel_follows => Vec::new(),
            text => text?,
        };
        if policy == SymlinkPolicy::NoFollow {
            return denied(CapabilityDeniedV1::SymlinkDenied);
        }
        links += 1;
        if links > MAX_LINKS_V1 {
            return Err(FileErrorCauseV1::Io(IoErrorIdentityV1::Other(ELOOP)));
        }
        if !link.may_follow {
            return Err(FileErrorCauseV1::Io(IoErrorIdentityV1::PermissionDenied));
        }
        if kernel_follows {
            let directory_leaf = !is_last || suffix != LeafSuffixV1::None;
            let reached = tree.follow(&parent, &name, directory_leaf)?;
            if !directory_leaf {
                return Ok(ResolvedV1::Reached(reached));
            }
            place.enter(name, reached);
            continue;
        }
        if text.starts_with(b"/") {
            place.to_root()?;
        }
        if is_last {
            // The text of a last link ends the path, so its `/.` counts too.
            let named = text.rsplit(|byte| *byte == b'/').find(|part| !part.is_empty());
            if named == Some(b".") {
                suffix = LeafSuffixV1::Dot;
            } else if text.ends_with(b"/") && suffix == LeafSuffixV1::None {
                suffix = LeafSuffixV1::Slash;
            }
        }
        for part in text.rsplit(|byte| *byte == b'/') {
            match part {
                b"" | b"." => {}
                b".." => steps.push_front(StepV1::Up),
                name => steps.push_front(StepV1::Name(name.to_vec())),
            }
        }
    }
    place.held(tree, suffix)
}

/// The kernel's `fs.protected_symlinks` rule, which `O_NOFOLLOW` and
/// `readlinkat` go around. In a sticky directory that anyone may write to,
/// such as `/tmp`, another user could plant a link to redirect a write, so
/// only the effective user's links and the directory owner's are followed.
/// It holds here whatever the kernel's setting is.
pub fn may_follow_link_v1(
    directory_mode: u32,
    directory_owner: u32,
    link_owner: u32,
    effective_user: u32,
) -> bool {
    const STICKY_AND_WORLD_WRITABLE: u32 = 0o1002;
    directory_mode & STICKY_AND_WORLD_WRITABLE != STICKY_AND_WORLD_WRITABLE
        || link_owner == effective_user
        || link_owner == directory_owner
}

/// The real file system, reached only through held directories.
#[derive(Clone, Copy, Debug)]
pub struct HeldTreeV1;

impl LinkTreeV1 for HeldTreeV1 {
    type Dir = RootedHandle;

    fn link(
        &self,
        directory: &RootedHandle,
        name: &[u8],
    ) -> Result<Option<LinkV1>, FileErrorCauseV1> {
        let name = PathComponent::new(name).map_err(host_cause)?;
        let Some(found) = crate::held_link_at(directory, &name).map_err(host_cause)? else {
            return Ok(None);
        };
        // Only a link's answer depends on the user.
        let user = crate::observe_effective_uid_v1()
            .map_err(|()| FileErrorCauseV1::Io(IoErrorIdentityV1::Unsupported))?;
        Ok(Some(LinkV1 {
            may_follow: may_follow_link_v1(
                found.directory_mode,
                found.directory_owner,
                found.link_owner,
                user.raw(),
            ),
            text: found
                .text
                .map_err(|error| FileErrorCauseV1::Io(crate::io_error_identity_v1(&error))),
        }))
    }

    fn enter(&self, directory: &RootedHandle, name: &[u8]) -> Result<RootedHandle, FileErrorCauseV1> {
        PathComponent::new(name)
            .and_then(|name| crate::open_at(directory, &name, OpenRequest::MetadataDirectory))
            .map_err(host_cause)
    }

    fn own_entry(&self, directory: &RootedHandle) -> Result<RootedHandle, FileErrorCauseV1> {
        crate::hold_own_entry_v1(directory).map_err(host_cause)
    }

    fn parent(&self, directory: &RootedHandle) -> Result<RootedHandle, FileErrorCauseV1> {
        crate::hold_parent(directory).map_err(host_cause)
    }

    fn on_proc(&self, directory: &RootedHandle) -> Result<bool, FileErrorCauseV1> {
        crate::is_on_proc(directory).map_err(host_cause)
    }

    fn follow(
        &self,
        directory: &RootedHandle,
        name: &[u8],
        directory_leaf: bool,
    ) -> Result<RootedHandle, FileErrorCauseV1> {
        PathComponent::new(name)
            .and_then(|name| crate::hold_through_link(directory, &name, directory_leaf))
            .map_err(host_cause)
    }
}

fn host_cause(error: crate::HostError) -> FileErrorCauseV1 {
    FileErrorCauseV1::Io(crate::io_error_identity_v1(&error.into_io_error()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    /// Directories are their own paths; only links are listed. Every name
    /// that is not in `links`, `sealed` or `files` is a directory.
    struct Tree {
        links: BTreeMap<&'static str, LinkV1>,
        /// A link that may not be read.
        sealed: &'static str,
        files: &'static [&'static str],
        /// A directory that may not be searched.
        closed: &'static str,
    }

    fn child(directory: &str, name: &[u8]) -> String {
        format!("{directory}/{}", std::str::from_utf8(name).unwrap())
    }

    impl LinkTreeV1 for Tree {
        type Dir = String;

        fn link(
            &self,
            directory: &String,
            name: &[u8],
        ) -> Result<Option<LinkV1>, FileErrorCauseV1> {
            let path = child(directory, name);
            if path == self.sealed {
                return Err(FileErrorCauseV1::Io(IoErrorIdentityV1::PermissionDenied));
            }
            Ok(self.links.get(path.as_str()).cloned())
        }

        fn enter(&self, directory: &String, name: &[u8]) -> Result<String, FileErrorCauseV1> {
            let path = child(directory, name);
            if self.files.contains(&path.as_str()) {
                return Err(FileErrorCauseV1::Io(IoErrorIdentityV1::NotDirectory));
            }
            Ok(path)
        }

        fn own_entry(&self, directory: &String) -> Result<String, FileErrorCauseV1> {
            if directory == self.closed {
                return Err(FileErrorCauseV1::Io(IoErrorIdentityV1::PermissionDenied));
            }
            Ok(directory.clone())
        }

        fn parent(&self, _: &String) -> Result<String, FileErrorCauseV1> {
            panic!("a walk below a root asks the kernel for no way back")
        }

        fn on_proc(&self, _: &String) -> Result<bool, FileErrorCauseV1> {
            panic!("a walk below a root reads every link")
        }

        fn follow(&self, _: &String, _: &[u8], _: bool) -> Result<String, FileErrorCauseV1> {
            panic!("a walk below a root lets the kernel follow nothing")
        }
    }

    fn walk(
        path: &str,
        suffix: LeafSuffixV1,
        last: LastLinkV1,
        policy: SymlinkPolicy,
    ) -> Result<ResolvedV1<String>, FileErrorCauseV1> {
        let link = |text: &str, may_follow| LinkV1 {
            text: Ok(text.as_bytes().to_vec()),
            may_follow,
        };
        let tree = Tree {
            links: BTreeMap::from([
                ("/link", link("d/f", true)),
                ("/slash", link("d/", true)),
                ("/dot", link("d/.", true)),
                ("/self", link(".", true)),
                ("/d/up", link("sub/../g", true)),
                ("/d/sub/above", link("..", true)),
                ("/d/out", link("../../x", true)),
                ("/absolute", link("/d/f", true)),
                ("/loop", link("loop", true)),
                ("/planted", link("d", false)),
                ("/shut", link("closed", true)),
                ("/shut-slash", link("closed/", true)),
                ("/shut-dot", link("closed/.//", true)),
                ("/back", link("closed/../d/f", true)),
                ("/above", link("closed/..", true)),
                ("/leaves", link("closed/../..", true)),
                ("/beside", link("d/../closed", true)),
            ]),
            sealed: "/sealed",
            files: &["/d/f"],
            closed: "/closed",
        };
        walk_scoped_v1(&tree, WalkFromV1::Root(String::new()), &names(path), suffix, last, policy)
    }

    fn names(path: &str) -> Vec<StepV1> {
        path.split('/').map(|name| StepV1::Name(name.into())).collect()
    }

    fn named(parent: &str, name: &str, directory: bool) -> ResolvedV1<String> {
        ResolvedV1::Named {
            parent: parent.to_string(),
            name: name.as_bytes().to_vec(),
            directory,
        }
    }

    /// Every name is a directory but `links`. `changed`, if given, is a
    /// directory that can be entered once and is something else after that.
    struct Deep {
        links: Vec<(String, String)>,
        changed: Option<String>,
        entered: std::cell::RefCell<Vec<String>>,
    }

    impl LinkTreeV1 for Deep {
        type Dir = String;

        fn link(
            &self,
            directory: &String,
            name: &[u8],
        ) -> Result<Option<LinkV1>, FileErrorCauseV1> {
            let path = child(directory, name);
            let found = self.links.iter().find(|(at, _)| *at == path);
            Ok(found.map(|(_, text)| LinkV1 {
                text: Ok(text.as_bytes().to_vec()),
                may_follow: true,
            }))
        }

        fn enter(&self, directory: &String, name: &[u8]) -> Result<String, FileErrorCauseV1> {
            let path = child(directory, name);
            let mut entered = self.entered.borrow_mut();
            if self.changed.as_ref() == Some(&path) && entered.contains(&path) {
                return Err(FileErrorCauseV1::Io(IoErrorIdentityV1::NotDirectory));
            }
            entered.push(path.clone());
            Ok(path)
        }

        fn own_entry(&self, directory: &String) -> Result<String, FileErrorCauseV1> {
            Ok(directory.clone())
        }

        fn parent(&self, _: &String) -> Result<String, FileErrorCauseV1> {
            panic!("a walk below a root asks the kernel for no way back")
        }

        fn on_proc(&self, _: &String) -> Result<bool, FileErrorCauseV1> {
            panic!("a walk below a root reads every link")
        }

        fn follow(&self, _: &String, _: &[u8], _: bool) -> Result<String, FileErrorCauseV1> {
            panic!("a walk below a root lets the kernel follow nothing")
        }
    }

    /// Opens the link `at` 40 directories down, whose text goes up `up` times
    /// and then through `rest`.
    fn from_below(
        up: usize,
        rest: &str,
        changed: Option<usize>,
    ) -> Result<ResolvedV1<String>, FileErrorCauseV1> {
        let tree = Deep {
            links: vec![(format!("{}/at", "/a".repeat(40)), "../".repeat(up) + rest)],
            changed: changed.map(|depth| "/a".repeat(depth)),
            entered: Default::default(),
        };
        walk_scoped_v1(
            &tree,
            WalkFromV1::Root(String::new()),
            &names(&("a/".repeat(40) + "at")),
            LeafSuffixV1::None,
            LastLinkV1::Open,
            SymlinkPolicy::FollowWithinScope,
        )
    }

    /// Promise class: durable invariant (ADR 0017 §4 step 4).
    ///
    /// MEASURED: where a link 40 directories down ends when its text goes up
    /// fewer directories than stay open, exactly as many, one more, 20, and
    /// all 40. CLAIMED: a `..` leads to the directory the walk came through,
    /// open or not, and one more than all of them is an escape. THE GAP: the
    /// entries are scripted, and so is how many stay open; `ken-cli`'s
    /// `rt_fs_follow_within_scope` runs the walk under a descriptor limit.
    #[test]
    fn a_text_that_goes_far_up_ends_where_the_walk_came_through() {
        for up in [1, OPEN_DIRECTORIES - 1, OPEN_DIRECTORIES, OPEN_DIRECTORIES + 1, 20, 40] {
            let above = "/a".repeat(40 - up);
            assert_eq!(
                from_below(up, "b/b/g", None),
                Ok(named(&format!("{above}/b/b"), "g", false)),
                "up {up}, then down"
            );
            assert_eq!(
                from_below(up, "", None),
                Ok(ResolvedV1::Held {
                    directory: above,
                    is_root: up == 40,
                }),
                "up {up}"
            );
        }
        assert_eq!(
            from_below(41, "x", None),
            Err(FileErrorCauseV1::Capability(CapabilityDeniedV1::ScopeEscape))
        );
    }

    /// Promise class: durable invariant (ADR 0017 §4 step 4).
    ///
    /// MEASURED: the walk's answer when a directory on the way is no longer
    /// one, for a text that goes back past the open directories and for one
    /// that does not. CLAIMED: a directory that is entered again gets the same
    /// check as the first time, and its refusal is the walk's. THE GAP: the
    /// change is scripted between two calls; no other process makes it.
    #[test]
    fn a_directory_entered_again_is_checked_again() {
        assert_eq!(
            from_below(20, "g", Some(10)),
            Err(FileErrorCauseV1::Io(IoErrorIdentityV1::NotDirectory))
        );
        assert_eq!(
            from_below(2, "g", Some(10)),
            Ok(named(&"/a".repeat(38), "g", false))
        );
    }

    /// Promise class: durable invariant (ADR 0017 §4 step 4).
    ///
    /// MEASURED: for a link in the last place, each rule under each policy,
    /// with and without a trailing `/`. CLAIMED: the operation decides
    /// whether the last component is put to the policy, and `Entry` and
    /// `HoldEntry` answer the same under both. THE GAP: which operation uses which rule is
    /// pinned where the operations are driven.
    #[test]
    fn the_operation_decides_what_a_final_link_means() {
        use LastLinkV1::{Describe, Entry, HoldEntry, Open, OpenDescribe};
        use SymlinkPolicy::{FollowWithinScope, NoFollow};
        let itself = |directory| Ok(named("", "link", directory));
        let refused = || Err(FileErrorCauseV1::Capability(CapabilityDeniedV1::SymlinkDenied));
        let target = |directory| Ok(named("/d", "f", directory));
        for (last, policy, plain, slash) in [
            (Entry, NoFollow, itself(false), itself(true)),
            (Entry, FollowWithinScope, itself(false), itself(true)),
            (HoldEntry, NoFollow, itself(false), itself(true)),
            (HoldEntry, FollowWithinScope, itself(false), itself(true)),
            (Describe, NoFollow, itself(false), refused()),
            (Describe, FollowWithinScope, itself(false), target(true)),
            (OpenDescribe, NoFollow, itself(false), refused()),
            (OpenDescribe, FollowWithinScope, target(false), target(true)),
            (Open, NoFollow, refused(), refused()),
            (Open, FollowWithinScope, target(false), target(true)),
        ] {
            let ending = |suffix| walk("link", suffix, last, policy);
            assert_eq!(ending(LeafSuffixV1::None), plain, "{last:?} {policy:?}");
            assert_eq!(ending(LeafSuffixV1::Slash), slash, "{last:?} {policy:?} /");
            // An earlier link is the policy's alone, whatever the operation.
            let through = walk("slash/f", LeafSuffixV1::None, last, policy);
            match policy {
                NoFollow => assert_eq!(through, refused(), "{last:?}"),
                FollowWithinScope => assert_eq!(through, target(false), "{last:?}"),
            }
        }
    }

    /// Promise class: durable invariant (ADR 0017 §4 step 4).
    ///
    /// MEASURED: where one followed path ends, or its exact refusal. CLAIMED:
    /// a link's text is resolved in order from the directory that holds it,
    /// never leaves the root, and says when it ends at a held directory. THE
    /// GAP: these entries are scripted; the rows that compare with the kernel
    /// use real ones.
    #[test]
    fn a_followed_text_is_resolved_in_order_and_stays_below_the_root() {
        let open = |path| {
            let (last, policy) = (LastLinkV1::Open, SymlinkPolicy::FollowWithinScope);
            walk(path, LeafSuffixV1::None, last, policy)
        };
        let escape = || Err(FileErrorCauseV1::Capability(CapabilityDeniedV1::ScopeEscape));
        let held = |directory: &str, is_root| {
            Ok(ResolvedV1::Held {
                directory: directory.to_string(),
                is_root,
            })
        };
        for (path, expected) in [
            ("d/up", Ok(named("/d", "g", false))),
            ("slash", Ok(named("", "d", true))),
            ("dot", held("/d", false)),
            ("self", held("", true)),
            ("d/sub/above", held("/d", false)),
            ("d/sub/above/sub/above", held("/d", false)),
            ("d/out", escape()),
            ("absolute", escape()),
            ("absolute/x", escape()),
            (
                "loop",
                Err(FileErrorCauseV1::Io(IoErrorIdentityV1::Other(ELOOP))),
            ),
            (
                "planted",
                Err(FileErrorCauseV1::Io(IoErrorIdentityV1::PermissionDenied)),
            ),
            (
                "planted/f",
                Err(FileErrorCauseV1::Io(IoErrorIdentityV1::PermissionDenied)),
            ),
            (
                "d/f/x",
                Err(FileErrorCauseV1::Io(IoErrorIdentityV1::NotDirectory)),
            ),
        ] {
            assert_eq!(open(path), expected, "{path}");
        }
    }

    /// Promise class: durable invariant (POSIX: a final `.` is looked up in the
    /// directory before it).
    ///
    /// MEASURED: a directory that may be searched, one that may not and a file,
    /// each reached by name and by a link, with each ending of the path and of
    /// the link's text. CLAIMED: only a last `/.` asks for the right to search,
    /// the operation on an entry never does, and `x/` stays the entry `x`. THE
    /// GAP: the refusal is scripted; `rt_fs_change_mode_of_the_entry` in `ken-cli`
    /// has real ones.
    #[test]
    fn only_a_last_dot_looks_into_the_directory() {
        use LastLinkV1::{Describe, Entry, Open, OpenDescribe};
        use LeafSuffixV1::{Dot, None, Slash};
        let held = || {
            Ok(ResolvedV1::Held {
                directory: "/d".to_string(),
                is_root: false,
            })
        };
        let refused = || Err(FileErrorCauseV1::Io(IoErrorIdentityV1::PermissionDenied));
        let no_directory = || Err(FileErrorCauseV1::Io(IoErrorIdentityV1::NotDirectory));
        for last in [Describe, OpenDescribe, Open] {
            let end = |path, suffix| walk(path, suffix, last, SymlinkPolicy::FollowWithinScope);
            assert_eq!(end("d", None), Ok(named("", "d", false)), "{last:?}");
            assert_eq!(end("d", Slash), Ok(named("", "d", true)), "{last:?}");
            assert_eq!(end("d", Dot), held(), "{last:?}");
            assert_eq!(end("slash", Dot), held(), "{last:?}");
            assert_eq!(end("d/f", Dot), no_directory(), "{last:?}");
            assert_eq!(end("closed", None), Ok(named("", "closed", false)), "{last:?}");
            assert_eq!(end("closed", Slash), Ok(named("", "closed", true)), "{last:?}");
            assert_eq!(end("closed", Dot), refused(), "{last:?}");
            for link in ["shut", "shut-slash"] {
                assert_eq!(end(link, Slash), Ok(named("", "closed", true)), "{last:?} {link}");
                assert_eq!(end(link, Dot), refused(), "{last:?} {link}");
            }
            for suffix in [Slash, Dot] {
                assert_eq!(end("shut-dot", suffix), refused(), "{last:?} {suffix:?}");
            }
            assert_eq!(
                walk("closed", Dot, last, SymlinkPolicy::NoFollow),
                refused(),
                "{last:?}"
            );
        }
        for name in ["d", "closed", "shut-dot"] {
            assert_eq!(
                walk(name, Dot, Entry, SymlinkPolicy::FollowWithinScope),
                Ok(named("", name, true))
            );
        }
    }

    /// Promise class: durable invariant (POSIX: a `..` is looked up in the
    /// directory before it).
    ///
    /// MEASURED: for each rule, a text that steps back out of a directory that
    /// may not be searched, with something after it, with nothing, and with one
    /// more `..` than there are directories, and a text that ends at that
    /// directory. CLAIMED: the step is refused before anything after it is
    /// looked at, and to name the directory is no step. THE GAP: the refusal is
    /// scripted; `rt_fs_follow_within_scope` in `ken-cli` has real ones.
    #[test]
    fn a_step_back_looks_into_the_directory_it_leaves() {
        use LastLinkV1::{Describe, Entry, HoldEntry, Open, OpenDescribe};
        let refused = || Err(FileErrorCauseV1::Io(IoErrorIdentityV1::PermissionDenied));
        for last in [Entry, HoldEntry, Describe, OpenDescribe, Open] {
            let end = |path, suffix| walk(path, suffix, last, SymlinkPolicy::FollowWithinScope);
            assert_eq!(end("above/d", LeafSuffixV1::None), refused(), "{last:?}");
            assert_eq!(
                end("beside/x", LeafSuffixV1::None),
                Ok(named("/closed", "x", false)),
                "{last:?}"
            );
            if matches!(last, Entry | HoldEntry) {
                continue;
            }
            for link in ["back", "above", "leaves"] {
                assert_eq!(end(link, LeafSuffixV1::Slash), refused(), "{last:?} {link}");
            }
            assert_eq!(
                end("beside", LeafSuffixV1::Slash),
                Ok(named("", "closed", true)),
                "{last:?}"
            );
        }
    }

    /// Promise class: durable invariant (ADR 0017 §4 step 4).
    ///
    /// MEASURED: each rule under each policy, for a link whose text may not be
    /// read, in the last place and before it. CLAIMED: the refusal is the
    /// walk's answer wherever the walk asks for the text, and an operation on
    /// the link itself does not ask. THE GAP: the refusal is scripted;
    /// `rt_fs_follow_within_scope` has real ones.
    #[test]
    fn a_refused_link_read_is_the_walks_answer() {
        use LastLinkV1::{Describe, Entry, HoldEntry, Open, OpenDescribe};
        use SymlinkPolicy::{FollowWithinScope, NoFollow};
        let refused = || Err(FileErrorCauseV1::Io(IoErrorIdentityV1::PermissionDenied));
        let itself = || Ok(named("", "sealed", false));
        for (last, policy, in_last_place) in [
            (Entry, NoFollow, itself()),
            (Entry, FollowWithinScope, itself()),
            (HoldEntry, NoFollow, itself()),
            (HoldEntry, FollowWithinScope, itself()),
            (Describe, NoFollow, itself()),
            (Describe, FollowWithinScope, itself()),
            (OpenDescribe, NoFollow, itself()),
            (OpenDescribe, FollowWithinScope, refused()),
            (Open, NoFollow, refused()),
            (Open, FollowWithinScope, refused()),
        ] {
            let found =
                ["sealed", "sealed/f"].map(|path| walk(path, LeafSuffixV1::None, last, policy));
            assert_eq!(found, [in_last_place, refused()], "{last:?} {policy:?}");
        }
    }

    /// Promise class: durable invariant (the kernel's documented
    /// `fs.protected_symlinks` rule).
    ///
    /// MEASURED: the rule over the directory's mode and the three users.
    /// CLAIMED: only a sticky, world-writable directory restricts links, and
    /// there only the effective user's and the directory owner's are
    /// followed. THE GAP: the rule comes from the kernel's documentation; the
    /// kernel's own answer needs a second user and is not measured.
    #[test]
    fn a_link_in_a_shared_sticky_directory_needs_a_trusted_owner() {
        const ROOT: u32 = 0;
        const USER: u32 = 1000;
        const OTHER: u32 = 2000;
        for (mode, link_owner, followed) in [
            (0o1777, OTHER, false),
            (0o1777, USER, true),
            (0o1777, ROOT, true),
            (0o1003, OTHER, false),
            (0o0777, OTHER, true),
            (0o1775, OTHER, true),
            (0o1770, OTHER, true),
        ] {
            assert_eq!(
                may_follow_link_v1(mode, ROOT, link_owner, USER),
                followed,
                "directory mode {mode:o}, link owner {link_owner}"
            );
        }
    }

    /// Promise class: durable invariant (ADR 0017 §4 step 4).
    ///
    /// MEASURED: `HeldTreeV1`'s verdict on one real link in `/tmp`, for the
    /// link's owner and for a scripted other user. CLAIMED: the real tree
    /// passes the link's, the directory's and the effective user's identities
    /// to the rule. THE GAP: the other user is scripted, so no second account
    /// is involved.
    #[cfg(target_os = "linux")]
    #[test]
    fn the_real_tree_applies_the_rule_in_tmp() {
        use std::os::unix::fs::MetadataExt;
        struct Planted(std::path::PathBuf);
        impl Drop for Planted {
            fn drop(&mut self) {
                let _ = std::fs::remove_file(&self.0);
            }
        }
        let tmp = std::fs::metadata("/tmp").unwrap();
        let link = Planted(format!("/tmp/ken-planted-link-{}", std::process::id()).into());
        let _ = std::fs::remove_file(&link.0);
        std::os::unix::fs::symlink("gone", &link.0).unwrap();
        let owner = std::fs::symlink_metadata(&link.0).unwrap().uid();
        assert!(
            tmp.mode() & 0o1002 == 0o1002 && tmp.uid() != owner,
            "precondition: /tmp is sticky, world-writable and another user's"
        );
        let root = crate::open_root(&crate::RootPath::new("/tmp").unwrap()).unwrap();
        let name = link.0.file_name().unwrap().as_encoded_bytes();
        for (user, may_follow) in [(owner, true), (owner + 1, false)] {
            let found = crate::abi_v1::with_scripted_effective_uid_v1(user, || {
                HeldTreeV1.link(&root, name)
            });
            let expected = LinkV1 {
                text: Ok(b"gone".to_vec()),
                may_follow,
            };
            assert_eq!(found, Ok(Some(expected)), "effective user {user}");
        }
    }

    /// Promise class: durable invariant (ADR 0017 §4 step 4; spec 38 §1.12).
    ///
    /// MEASURED: `HeldTreeV1`'s verdict on a real link when one look at it
    /// fails, for each look; the walk's answer below that link when the hold or
    /// the text read fails, for a read, an entry operation and an open for
    /// metadata under each policy; and the verdict for entries that are no link.
    /// CLAIMED: only a missing entry and an entry that is no link are "no
    /// link", and what the tree could not find out is the walk's answer. THE
    /// GAP: the failures are scripted; `rt_fs_follow_within_scope` in `ken-cli`
    /// has real ones, in both lanes.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_failed_look_at_a_link_is_never_no_link() {
        use crate::look_v1::{with_failing_look, Look};
        use std::os::unix::fs::PermissionsExt;
        const EIO: i32 = 5;
        const ENOENT: i32 = 2;
        let io = |identity| Err(FileErrorCauseV1::Io(identity));
        struct Scratch(std::path::PathBuf);
        impl Drop for Scratch {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
        let directory = Scratch(
            std::env::temp_dir().join(format!("ken-failed-link-look-{}", std::process::id())),
        );
        let _ = std::fs::remove_dir_all(&directory.0);
        let at = |name: &str| directory.0.join(name);
        std::fs::create_dir_all(at("d")).unwrap();
        std::fs::write(at("d/x"), b"x").unwrap();
        std::fs::write(at("f"), b"f").unwrap();
        std::fs::write(at("sealed"), b"sealed").unwrap();
        std::fs::set_permissions(at("sealed"), std::fs::Permissions::from_mode(0)).unwrap();
        std::os::unix::fs::symlink("d", at("ld")).unwrap();
        let root = crate::open_root(&crate::RootPath::new(&directory.0).unwrap()).unwrap();
        let link = |name: &[u8]| HeldTreeV1.link(&root, name);

        let text_refused = |identity| {
            let text = Err(FileErrorCauseV1::Io(identity));
            Ok(Some(LinkV1 { text, may_follow: true }))
        };
        for look in [Look::Hold, Look::Kind, Look::Owner, Look::Directory] {
            assert_eq!(
                with_failing_look(look, EIO, || link(b"ld")),
                io(IoErrorIdentityV1::Other(EIO)),
                "{look:?}"
            );
        }
        // The one failure that says there is no entry, and the same error from
        // the text of a link that is held.
        assert_eq!(with_failing_look(Look::Hold, ENOENT, || link(b"ld")), Ok(None));
        assert_eq!(
            with_failing_look(Look::Text, ENOENT, || link(b"ld")),
            text_refused(IoErrorIdentityV1::NotFound)
        );
        assert_eq!(
            with_failing_look(Look::Text, EIO, || link(b"ld")),
            text_refused(IoErrorIdentityV1::Other(EIO))
        );
        for look in [Look::Hold, Look::Text] {
            for last in [LastLinkV1::Open, LastLinkV1::Entry, LastLinkV1::OpenDescribe] {
                for policy in [SymlinkPolicy::NoFollow, SymlinkPolicy::FollowWithinScope] {
                    let found = with_failing_look(look, EIO, || {
                        let from = WalkFromV1::Root(root.clone());
                        walk_scoped_v1(&HeldTreeV1, from, &names("ld/x"), LeafSuffixV1::None, last, policy)
                    });
                    assert_eq!(
                        found.map(drop),
                        Err(FileErrorCauseV1::Io(IoErrorIdentityV1::Other(EIO))),
                        "{look:?} {last:?} {policy:?}"
                    );
                }
            }
        }
        crate::abi_v1::with_observed_effective_uid_v1(Err(()), || {
            for name in ["d", "f", "sealed", "gone"] {
                assert_eq!(link(name.as_bytes()), Ok(None), "{name}, user unknown");
            }
            assert_eq!(link(b"ld"), io(IoErrorIdentityV1::Unsupported), "user unknown");
        });
    }

    /// Promise class: durable invariant (spec 38 §1.12).
    ///
    /// MEASURED: the check on a real status that has an owner, and on the same
    /// one marked as without. CLAIMED: an owner that the file system does not
    /// supply is an error and never the user 0 of an empty field. THE GAP: the
    /// mark is scripted.
    #[cfg(target_os = "linux")]
    #[test]
    fn an_owner_that_is_not_supplied_is_an_error() {
        use rustix::fs::{AtFlags, StatxFlags, CWD};
        let mut status =
            rustix::fs::statx(CWD, "/", AtFlags::empty(), StatxFlags::UID).unwrap();
        let checked = |status: &_| crate::linux::require_supplied(status, StatxFlags::UID);
        assert!(checked(&status).is_ok());
        status.stx_mask = 0;
        assert_eq!(
            checked(&status).unwrap_err().kind(),
            std::io::ErrorKind::Unsupported
        );
    }

    /// Promise class: durable invariant (spec 38 §1.12, §1.12.1).
    ///
    /// MEASURED: for each spelling, the steps, the ending and the place to begin,
    /// with the names of the whole system and with those of a root; and the same
    /// for a child of the whole system at `/`. CLAIMED: only a grant with the names
    /// of the whole system takes an absolute name or a `..`, no child has them, and
    /// a path that names no entry says so. THE GAP: no walk is made.
    #[test]
    fn a_name_is_read_as_its_grant_reads_names() {
        use crate::{FsIdentity, FsScope, RightSet};
        let escape = Err(FileErrorCauseV1::Capability(CapabilityDeniedV1::ScopeEscape));
        let (root, start) = (FsHandle::Virtual(1), FsHandle::Virtual(2));
        let mut whole = FsScope::root(
            RightSet::ALL,
            root.clone(),
            FsIdentity::Virtual(1),
            SymlinkPolicy::FollowWithinScope,
        );
        assert_eq!(whole.names, FsNames::FromRoot);
        whole.names = FsNames::WholeSystem { start: Ok(start) };
        let child = whole.child(
            RightSet::ALL,
            root.clone(),
            FsIdentity::Virtual(1),
            SymlinkPolicy::FollowWithinScope,
        );
        let node = |handle: &FsHandle| match handle {
            FsHandle::Virtual(node) => Some(*node),
            FsHandle::Posix(_) => None,
        };
        let split = |names: &FsNames, path: &str| {
            let operand = OperandV1::split(names, path.as_bytes())?;
            let steps: Vec<_> = operand
                .steps
                .iter()
                .map(|step| match step {
                    StepV1::Name(name) => std::str::from_utf8(name).unwrap().to_owned(),
                    StepV1::Up => "UP".to_owned(),
                })
                .collect();
            let begins = match operand.walk_from(&root, node)? {
                WalkFromV1::Root(1) => "root",
                WalkFromV1::System { root: 1, start: 1 } => "/",
                WalkFromV1::System { root: 1, start: 2 } => "start",
                other => panic!("{path}: {other:?}"),
            };
            Ok((begins, steps.join(" "), operand.suffix, operand.names_no_entry()))
        };
        use LeafSuffixV1::{Dot, None as Plain, Slash};
        for (path, begins, steps, suffix, no_entry) in [
            ("a/b", "start", "a b", Plain, false),
            ("./a//b/", "start", "a b", Slash, false),
            ("a/./", "start", "a", Dot, false),
            ("", "start", "", Dot, true),
            (".", "start", "", Dot, true),
            ("..", "start", "UP", Plain, true),
            ("a/../", "start", "a UP", Slash, true),
            ("a/../.", "start", "a UP", Dot, true),
            ("../a", "start", "UP a", Plain, false),
            ("/a", "/", "a", Plain, false),
            ("//a/..", "/", "a UP", Plain, true),
            ("/", "/", "", Slash, true),
            ("/..", "/", "UP", Plain, true),
            ("/.", "/", "", Dot, true),
        ] {
            let read = Ok((begins, steps.to_owned(), suffix, no_entry));
            assert_eq!(split(&whole.names, path), read, "{path}");
            let below = if path.starts_with('/') || path.contains("..") {
                escape.clone()
            } else {
                read.map(|(_, steps, suffix, no_entry)| ("root", steps, suffix, no_entry))
            };
            assert_eq!(split(&FsNames::FromRoot, path), below, "{path} below a root");
            assert_eq!(split(&child.names, path), below, "{path} in a child");
        }
        assert_eq!(split(&whole.names, "a\0b"), escape);

        // What the spelling refuses does not wait for a start folder, and what needs
        // none works without one.
        let refused = IoErrorIdentityV1::PermissionDenied;
        let lost = FsNames::WholeSystem { start: Err(refused) };
        assert!(OperandV1::split(&lost, b".").unwrap().names_no_entry());
        assert_eq!(split(&lost, "a"), Err(FileErrorCauseV1::Io(refused)));
        assert_eq!(split(&lost, "/a").map(|found| found.0), Ok("/"));
    }

    /// A small generator, so that each run asks for the same names.
    struct Dice(u64);

    impl Dice {
        fn below(&mut self, sides: usize) -> usize {
            self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963);
            ((self.0 >> 33) as usize) % sides
        }

        fn of<'a>(&mut self, choices: &[&'a str]) -> &'a str {
            choices[self.below(choices.len())]
        }

        fn path(&mut self, choices: &[&str], most: usize) -> String {
            let parts: Vec<_> = (0..=self.below(most)).map(|_| self.of(choices)).collect();
            parts.join("/")
        }
    }

    /// Promise class: durable invariant (spec 38 §1.12.1).
    ///
    /// MEASURED: for random names on random trees, whether the walk with the names
    /// of the whole system ends at the same object as one `openat` of the whole
    /// name, or with the same error. The trees hold relative and absolute links,
    /// links to links, and directories that may not be searched. The names hold
    /// `..`, repeated and last slashes, last dots, links on proc to a directory, a
    /// pipe and a removed file, and a start folder that may not be searched.
    /// CLAIMED: a program under `/` reaches what every program of the system
    /// reaches by that name. THE GAP: more than 40 links, and the sticky-folder rule
    /// (its own rows), are not among them; a process with every privilege sees no
    /// closed directory.
    #[cfg(target_os = "linux")]
    #[test]
    fn under_the_whole_system_a_name_leads_where_the_kernel_leads() {
        use rustix::fs::{openat, Mode, OFlags};
        use std::io::Write;
        use std::os::fd::AsRawFd;
        use std::os::unix::fs::{symlink, PermissionsExt};

        const TREES: usize = 40;
        const NAMES: usize = 60;
        /// The folder of all trees, and the directories in it that were closed. Only
        /// those are opened again: the trees have links to `/`.
        struct Trees(std::path::PathBuf, Vec<String>);
        impl Drop for Trees {
            fn drop(&mut self) {
                // Those of one tree were closed from the deepest up.
                for closed in self.1.iter().rev() {
                    let open = std::fs::Permissions::from_mode(0o700);
                    let _ = std::fs::set_permissions(closed, open);
                }
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
        // The spelling without a link, so that each link's text says where it leads.
        let temp = std::env::temp_dir().canonicalize().unwrap();
        let trees = temp.join(format!("ken-walk-trees-{}", std::process::id()));
        let mut trees = Trees(trees, Vec::new());
        let _ = std::fs::remove_dir_all(&trees.0);
        std::fs::create_dir(&trees.0).unwrap();
        let base = trees.0.to_str().unwrap().to_owned();

        let (pipe, _write) = std::io::pipe().unwrap();
        let mut removed = std::fs::File::create(trees.0.join("removed")).unwrap();
        removed.write_all(b"still here").unwrap();
        std::fs::remove_file(trees.0.join("removed")).unwrap();
        let pipe = format!("/proc/self/fd/{}", pipe.as_raw_fd());
        let removed = format!("/proc/self/fd/{}", removed.as_raw_fd());
        // Not `/proc/self/cwd`: where the test is started has no part in it.
        std::fs::create_dir_all(trees.0.join("held/a/b")).unwrap();
        let held = std::fs::File::open(trees.0.join("held/a")).unwrap();
        let held = format!("/proc/self/fd/{}", held.as_raw_fd());
        let (above_held, held_itself) = (format!("{held}/.."), format!("{held}/."));

        let hold = |path: &str| crate::open_root(&crate::RootPath::new(path).unwrap()).unwrap();
        let root = FsHandle::Posix(hold("/"));
        let identity = |held: &RootedHandle| crate::metadata(held).map(|found| found.identity);
        let error = |error: std::io::Error| crate::io_error_identity_v1(&error);
        let mut dice = Dice(20_261_230);
        let (mut entries, mut errors, mut reached, mut closed_starts) = (0, 0, 0, 0);

        for tree in 0..TREES {
            let top = format!("{base}/{tree}");
            std::fs::create_dir(&top).unwrap();
            let mut directories = vec![top.clone()];
            for _ in 0..9 {
                let at = &directories[dice.below(directories.len())];
                let path = format!("{at}/{}", dice.of(&["a", "b", "c", "d", "e"]));
                if std::fs::symlink_metadata(&path).is_ok() {
                    continue;
                }
                match dice.below(10) {
                    0..=4 => {
                        std::fs::create_dir(&path).unwrap();
                        directories.push(path);
                    }
                    5 => std::fs::write(&path, b"").unwrap(),
                    _ => {
                        let relative = dice.path(&["..", ".", "a", "b", "c", "d"], 3);
                        let text = match dice.below(9) {
                            0..=2 => relative,
                            3 => format!("{relative}/"),
                            4 => format!("{top}/{relative}"),
                            5 => format!("{top}/{relative}/."),
                            6 => format!("/..{top}/{relative}"),
                            7 => pipe.clone(),
                            _ => dice.of(&["/", held.as_str(), above_held.as_str()]).into(),
                        };
                        symlink(text, &path).unwrap();
                    }
                }
            }
            let start = directories[dice.below(directories.len())].clone();
            let start = hold(&start);
            // The deepest first, while the way to each is still open.
            for directory in directories[1..].iter().rev() {
                if dice.below(8) == 0 {
                    std::fs::set_permissions(directory, std::fs::Permissions::from_mode(0o600))
                        .unwrap();
                    trees.1.push(directory.clone());
                }
            }
            closed_starts += usize::from(crate::hold_own_entry_v1(&start).is_err());
            let names = FsNames::WholeSystem {
                start: Ok(FsHandle::Posix(start.clone())),
            };
            for _ in 0..NAMES {
                let inside = dice.path(&["a", "b", "c", "d", "e", "..", ".", ""], 5);
                let name = match dice.below(12) {
                    0..=4 => inside,
                    5 | 6 => format!("{top}/{inside}"),
                    7 => format!("//..{top}/{inside}"),
                    8 => format!("{}{inside}", "../".repeat(dice.below(9))),
                    9 => format!("{held}/{inside}"),
                    10 => format!("{removed}{}", dice.of(&["", "/", "/."])),
                    _ => {
                        let known: [&str; 7] =
                            [&pipe, "/", "/..", "/.", ".", "./", &held_itself];
                        dice.of(&known).into()
                    }
                };
                // The empty operand is `.` in Ken, and no name for the kernel.
                let spelled = if name.is_empty() { "." } else { &name };
                let kernel = openat(
                    &*start.inner.0,
                    spelled,
                    OFlags::PATH | OFlags::CLOEXEC,
                    Mode::empty(),
                )
                .map(|held| RootedHandle { inner: held.into() })
                .map_err(|errno| error(errno.into()));

                let operand = OperandV1::split(&names, name.as_bytes()).unwrap();
                let from = operand.walk_from(&root, FsHandle::posix).unwrap();
                let last = LastLinkV1::Open;
                let policy = SymlinkPolicy::FollowWithinScope;
                let walked =
                    walk_scoped_v1(&HeldTreeV1, from, &operand.steps, operand.suffix, last, policy);
                let found = walked.and_then(|end| match end {
                    ResolvedV1::Held { directory, is_root } => {
                        assert!(!is_root, "{name}");
                        Ok(directory)
                    }
                    ResolvedV1::Reached(entry) => {
                        reached += 1;
                        Ok(entry)
                    }
                    ResolvedV1::Named { parent, name, directory } => {
                        let request = if directory {
                            OpenRequest::MetadataDirectory
                        } else {
                            OpenRequest::Metadata
                        };
                        PathComponent::new(&name)
                            .and_then(|name| crate::open_at(&parent, &name, request))
                            .map_err(host_cause)
                    }
                });
                match (&kernel, &found) {
                    (Ok(kernel), Ok(found)) => {
                        entries += 1;
                        assert_eq!(identity(found).unwrap(), identity(kernel).unwrap(), "{name}");
                    }
                    (Err(kernel), Err(FileErrorCauseV1::Io(found))) => {
                        errors += 1;
                        assert_eq!(found, kernel, "{name}");
                    }
                    _ => panic!("{name}: the kernel says {kernel:?} and the walk {found:?}"),
                }
            }
        }
        let privileged = crate::observe_effective_uid_v1().unwrap().raw() == 0;
        assert!(entries > 500 && errors > 300 && reached > 50, "{entries} {errors} {reached}");
        assert!(closed_starts > 0 || privileged, "no start folder was closed");
    }
}
