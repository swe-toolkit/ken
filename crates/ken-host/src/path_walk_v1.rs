//! The one walk from a grant's root to the entry a path names (ADR 0017 §4
//! step 4). The native lane, both interpreter opens and the interpreter's
//! in-memory host run this loop, so a path cannot mean two things.
//!
//! The walk never opens the entry itself. It returns the directory that holds
//! the entry and the entry's name, and the caller opens that one name with
//! `O_NOFOLLOW`. A link that appears there after the walk is refused, not
//! followed.

use std::collections::VecDeque;

use crate::{
    CapabilityDeniedV1, FileErrorCauseV1, IoErrorIdentityV1, OpenRequest, PathComponent,
    RootedHandle, SymlinkPolicy,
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
    pub text: Vec<u8>,
    /// `may_follow_link_v1` for this link where it stands.
    pub may_follow: bool,
}

/// The three things the walk asks of a file system.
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
    /// answers as the operand `.` does.
    Held { directory: D, is_root: bool },
}

enum Step {
    Name(Vec<u8>),
    /// A `..` in a link's text. One in the operand never reaches the walk.
    Up,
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

/// Walk `components` from `root`. The caller has split the operand: no
/// component is empty, `.` or `..`, and `suffix` says how the operand ended.
pub fn walk_scoped_v1<T: LinkTreeV1>(
    tree: &T,
    root: T::Dir,
    components: &[impl AsRef<[u8]>],
    mut suffix: LeafSuffixV1,
    last: LastLinkV1,
    policy: SymlinkPolicy,
) -> Result<ResolvedV1<T::Dir>, FileErrorCauseV1> {
    let denied = |denial| Err(FileErrorCauseV1::Capability(denial));
    let mut entered = EnteredV1 {
        root,
        names: Vec::new(),
        open: VecDeque::new(),
        // Only a link's text can hold a `..`.
        most_open: match policy {
            SymlinkPolicy::NoFollow => 1,
            SymlinkPolicy::FollowWithinScope => OPEN_DIRECTORIES,
        },
    };
    let mut steps: VecDeque<Step> = components
        .iter()
        .map(|component| Step::Name(component.as_ref().to_vec()))
        .collect();
    let mut links = 0;
    while let Some(step) = steps.pop_front() {
        let Step::Name(name) = step else {
            if !entered.up(tree)? {
                return denied(CapabilityDeniedV1::ScopeEscape);
            }
            continue;
        };
        let parent = entered.here(tree)?;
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
            entered.push(name, directory);
            continue;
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
        if link.text.starts_with(b"/") {
            return denied(CapabilityDeniedV1::ScopeEscape);
        }
        if is_last {
            // The text of a last link ends the path, so its `/.` counts too.
            let named = link.text.rsplit(|byte| *byte == b'/').find(|part| !part.is_empty());
            if named == Some(b".") {
                suffix = LeafSuffixV1::Dot;
            } else if link.text.ends_with(b"/") && suffix == LeafSuffixV1::None {
                suffix = LeafSuffixV1::Slash;
            }
        }
        for part in link.text.rsplit(|byte| *byte == b'/') {
            match part {
                b"" | b"." => {}
                b".." => steps.push_front(Step::Up),
                name => steps.push_front(Step::Name(name.to_vec())),
            }
        }
    }
    Ok(ResolvedV1::Held {
        directory: entered.here(tree)?,
        is_root: entered.names.is_empty(),
    })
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
            text: found.text,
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
    }

    fn walk(
        path: &str,
        suffix: LeafSuffixV1,
        last: LastLinkV1,
        policy: SymlinkPolicy,
    ) -> Result<ResolvedV1<String>, FileErrorCauseV1> {
        let link = |text: &str, may_follow| LinkV1 {
            text: text.as_bytes().to_vec(),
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
        let components: Vec<_> = path.split('/').collect();
        walk_scoped_v1(&tree, String::new(), &components, suffix, last, policy)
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
                text: text.as_bytes().to_vec(),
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
        let components: Vec<_> = std::iter::repeat_n("a", 40).chain(["at"]).collect();
        walk_scoped_v1(
            &tree,
            String::new(),
            &components,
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
                text: b"gone".to_vec(),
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

        for look in [Look::Hold, Look::Kind, Look::Text, Look::Owner, Look::Directory] {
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
            io(IoErrorIdentityV1::NotFound)
        );
        for look in [Look::Hold, Look::Text] {
            for last in [LastLinkV1::Open, LastLinkV1::Entry, LastLinkV1::OpenDescribe] {
                for policy in [SymlinkPolicy::NoFollow, SymlinkPolicy::FollowWithinScope] {
                    let found = with_failing_look(look, EIO, || {
                        walk_scoped_v1(&HeldTreeV1, root.clone(), &["ld", "x"], LeafSuffixV1::None, last, policy)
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
}
