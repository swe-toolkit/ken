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

/// Linux's `ELOOP`, which `IOError` does not name.
const ELOOP: i32 = 40;

/// What an operation does when the last component it names is a link. The
/// policy alone decides every earlier component.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LastLinkV1 {
    /// The operation acts on the entry in its directory: create-new,
    /// create-directory, remove and rename. It never follows.
    Entry,
    /// The operation describes the entry: `file_metadata`. It follows only
    /// when the path asks for a directory (`x/`, `x/.`).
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
            Self::Entry => false,
            Self::Describe => directory,
            Self::OpenDescribe => directory || policy == SymlinkPolicy::FollowWithinScope,
            Self::Open => true,
        }
    }
}

/// A symbolic link as the walk sees it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkV1 {
    pub text: Vec<u8>,
    /// `may_follow_link_v1` for this link where it stands.
    pub may_follow: bool,
}

/// The two things the walk asks of a file system.
pub trait LinkTreeV1 {
    type Dir: Clone;

    /// The link at `name`, or `None` if it is no link or cannot be examined.
    /// An error ends the walk with that answer. It is for a link that the user
    /// may not read, which no later step would report as such.
    ///
    /// The open that follows never follows a link, so `None` opens nothing
    /// outside the root. But an open for metadata can hold a link, and it must
    /// refuse one where the policy asks for the target: `refuse_held_link_v1`.
    fn link(&self, directory: &Self::Dir, name: &[u8]) -> Result<Option<LinkV1>, FileErrorCauseV1>;

    /// Hold the directory at `name`, which is not a link.
    fn enter(&self, directory: &Self::Dir, name: &[u8]) -> Result<Self::Dir, FileErrorCauseV1>;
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
    /// A followed link ended at a directory that the walk already holds.
    /// The root answers as the operand `.` does.
    Held { directory: D, is_root: bool },
}

enum Step {
    Name(Vec<u8>),
    /// A `..` in a link's text. One in the operand never reaches the walk.
    Up,
}

/// Walk `components` from `root`. The caller has split the operand: no
/// component is empty, `.` or `..`, and `directory` says whether the operand
/// ended in `/` or `/.`.
pub fn walk_scoped_v1<T: LinkTreeV1>(
    tree: &T,
    root: T::Dir,
    components: &[impl AsRef<[u8]>],
    mut directory: bool,
    last: LastLinkV1,
    policy: SymlinkPolicy,
) -> Result<ResolvedV1<T::Dir>, FileErrorCauseV1> {
    let denied = |denial| Err(FileErrorCauseV1::Capability(denial));
    // The directories entered from the root down. `..` drops the last one, so
    // it needs no lookup and cannot pass the root.
    let mut held = vec![root];
    let mut steps: VecDeque<Step> = components
        .iter()
        .map(|component| Step::Name(component.as_ref().to_vec()))
        .collect();
    let mut links = 0;
    while let Some(step) = steps.pop_front() {
        let Step::Name(name) = step else {
            if held.len() == 1 {
                return denied(CapabilityDeniedV1::ScopeEscape);
            }
            held.pop();
            continue;
        };
        let parent = held.last().expect("the root stays held").clone();
        let is_last = steps.is_empty();
        let link = if is_last && !last.asks_policy(directory, policy) {
            None
        } else {
            tree.link(&parent, &name)?
        };
        let Some(link) = link else {
            if is_last {
                return Ok(ResolvedV1::Named {
                    parent,
                    name,
                    directory,
                });
            }
            held.push(tree.enter(&parent, &name)?);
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
        let ending = link.text.rsplit(|byte| *byte == b'/').next();
        if is_last && matches!(ending, Some(b"" | b".")) {
            directory = true;
        }
        for part in link.text.rsplit(|byte| *byte == b'/') {
            match part {
                b"" | b"." => {}
                b".." => steps.push_front(Step::Up),
                name => steps.push_front(Step::Name(name.to_vec())),
            }
        }
    }
    let is_root = held.len() == 1;
    Ok(ResolvedV1::Held {
        directory: held.pop().expect("the root stays held"),
        is_root,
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
        let (Ok(name), Ok(user)) = (PathComponent::new(name), crate::observe_effective_uid_v1())
        else {
            return Ok(None);
        };
        let found = crate::held_link_at(directory, &name).map_err(host_cause)?;
        Ok(found.map(|found| LinkV1 {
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
    }

    fn walk(
        path: &str,
        directory: bool,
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
            ]),
            sealed: "/sealed",
            files: &["/d/f"],
        };
        let components: Vec<_> = path.split('/').collect();
        walk_scoped_v1(&tree, String::new(), &components, directory, last, policy)
    }

    fn named(parent: &str, name: &str, directory: bool) -> ResolvedV1<String> {
        ResolvedV1::Named {
            parent: parent.to_string(),
            name: name.as_bytes().to_vec(),
            directory,
        }
    }

    /// Promise class: durable invariant (ADR 0017 §4 step 4).
    ///
    /// MEASURED: for a link in the last place, each rule under each policy,
    /// with and without a trailing `/`. CLAIMED: the operation decides
    /// whether the last component is put to the policy, and `Entry` answers
    /// the same under both. THE GAP: which operation uses which rule is
    /// pinned where the operations are driven.
    #[test]
    fn the_operation_decides_what_a_final_link_means() {
        use LastLinkV1::{Describe, Entry, Open, OpenDescribe};
        use SymlinkPolicy::{FollowWithinScope, NoFollow};
        let itself = |directory| Ok(named("", "link", directory));
        let refused = || Err(FileErrorCauseV1::Capability(CapabilityDeniedV1::SymlinkDenied));
        let target = |directory| Ok(named("/d", "f", directory));
        for (last, policy, plain, slash) in [
            (Entry, NoFollow, itself(false), itself(true)),
            (Entry, FollowWithinScope, itself(false), itself(true)),
            (Describe, NoFollow, itself(false), refused()),
            (Describe, FollowWithinScope, itself(false), target(true)),
            (OpenDescribe, NoFollow, itself(false), refused()),
            (OpenDescribe, FollowWithinScope, target(false), target(true)),
            (Open, NoFollow, refused(), refused()),
            (Open, FollowWithinScope, target(false), target(true)),
        ] {
            assert_eq!(walk("link", false, last, policy), plain, "{last:?} {policy:?}");
            assert_eq!(walk("link", true, last, policy), slash, "{last:?} {policy:?} /");
            // An earlier link is the policy's alone, whatever the operation.
            let through = walk("slash/f", false, last, policy);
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
        let open = |path| walk(path, false, LastLinkV1::Open, SymlinkPolicy::FollowWithinScope);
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
            ("dot", Ok(named("", "d", true))),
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

    /// Promise class: durable invariant (ADR 0017 §4 step 4).
    ///
    /// MEASURED: each rule under each policy, for a link whose text may not be
    /// read, in the last place and before it. CLAIMED: the refusal is the
    /// walk's answer wherever the walk asks for the text, and an operation on
    /// the link itself does not ask. THE GAP: the refusal is scripted;
    /// `rt_fs_follow_within_scope` has real ones.
    #[test]
    fn a_refused_link_read_is_the_walks_answer() {
        use LastLinkV1::{Describe, Entry, Open, OpenDescribe};
        use SymlinkPolicy::{FollowWithinScope, NoFollow};
        let refused = || Err(FileErrorCauseV1::Io(IoErrorIdentityV1::PermissionDenied));
        let itself = || Ok(named("", "sealed", false));
        for (last, policy, in_last_place) in [
            (Entry, NoFollow, itself()),
            (Entry, FollowWithinScope, itself()),
            (Describe, NoFollow, itself()),
            (Describe, FollowWithinScope, itself()),
            (OpenDescribe, NoFollow, itself()),
            (OpenDescribe, FollowWithinScope, refused()),
            (Open, NoFollow, refused()),
            (Open, FollowWithinScope, refused()),
        ] {
            let found = ["sealed", "sealed/f"].map(|path| walk(path, false, last, policy));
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
}
