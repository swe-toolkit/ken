//! Private prelude identities must not be resurrected by qualified selection.

#[path = "support/catalog_roots.rs"]
mod catalog_roots;

use std::mem::discriminant;

use ken_elaborator::{ElabEnv, ElabError};
use ken_kernel::Term;

#[derive(Clone, Copy, Debug)]
enum Entry {
    Decl,
    File,
}

fn elaborate(entry: Entry, source: &str) -> Result<(), ElabError> {
    let mut env = ElabEnv::new().expect("checked prelude and hidden roster");
    // Select a public handle former before attempting its private leaf. The
    // auxiliary K4 types in the other probes have no client import route.
    let selected = if source.contains("BufferHandle") {
        Some(("Capability.System.Buffer", "BufferHandle"))
    } else if source.contains("MappingHandle") {
        Some(("Capability.System.Mapping", "MappingHandle"))
    } else if source.contains("DirectoryHandle") || source.contains("private_with_directory_after_open") {
        Some(("Capability.Filesystem.Authority", "withDirectory"))
    } else {
        None
    };
    if let Some((home, name)) = selected {
        catalog_roots::load(&mut env, home);
        env.elaborate_file(&format!("import {home} ({name})"))
            .unwrap_or_else(|error| panic!("checked public handle {home}.{name}: {error:?}"));
    }
    match entry {
        Entry::Decl => env.elaborate_decl(source).map(|_| ()),
        Entry::File => env.elaborate_file(source).map(|_| ()),
    }
}

fn assert_missing(entry: Entry, source: &str, missing: &str) -> ElabError {
    let err = elaborate(entry, source).expect_err("a hidden constructor must be absent");
    assert!(
        matches!(&err, ElabError::UnboundName { name, .. } if name == missing),
        "{entry:?} `{source}`: wrong refusal for {missing}: {err:?}"
    );
    err
}

/// Promise class: regression witness. Every arm reached an actual hidden
/// constructor through T.C on the landed base. The no-public-home auxiliary
/// types are not named in the untyped reference probes.
/// MEASURED: both in-memory entry points refuse each expression and pattern
/// specifically at its checked constructor name. CLAIMED: neither resource
/// handles nor their span/count/trace representations can be forged or opened
/// through a qualified prelude family. THE GAP: imported IDs and future source
/// aliases need their own visibility checks; the public constructor suite is
/// run independently.
macro_rules! private_probe {
    ($file:ident, $decl:ident, $source:expr, $name:expr) => {
        #[test]
        fn $file() {
            assert_missing(Entry::File, $source, $name);
        }
        #[test]
        fn $decl() {
            assert_missing(Entry::Decl, $source, $name);
        }
    };
}

private_probe!(
    forge_buffer_file,
    forge_buffer_decl,
    "fn forge_buffer (r : Resource ResourceKind.Buffer) : BufferHandle = BufferHandle.PrivateBufferHandle r (5 : Int)",
    "BufferHandle.PrivateBufferHandle"
);
private_probe!(
    buffer_capacity_file,
    buffer_capacity_decl,
    "fn buffer_capacity (b : BufferHandle) : Int = match b { BufferHandle.PrivateBufferHandle r c |-> c }",
    "BufferHandle.PrivateBufferHandle"
);
private_probe!(
    buffer_resource_file,
    buffer_resource_decl,
    "fn buffer_resource (b : BufferHandle) : Resource ResourceKind.Buffer = match b { BufferHandle.PrivateBufferHandle r c |-> r }",
    "BufferHandle.PrivateBufferHandle"
);
private_probe!(
    forge_mapping_file,
    forge_mapping_decl,
    "let forge_mapping = MappingHandle.PrivateMappingHandle",
    "MappingHandle.PrivateMappingHandle"
);
private_probe!(
    mapping_resource_file,
    mapping_resource_decl,
    "fn mapping_resource (m : MappingHandle) : Resource ResourceKind.Mapping = match m { MappingHandle.PrivateMappingHandle r x |-> r }",
    "MappingHandle.PrivateMappingHandle"
);
private_probe!(
    forge_span_file,
    forge_span_decl,
    "fn forge_span (r : Resource ResourceKind.Buffer) : BufferSpan = BufferSpan.PrivateBufferSpan r (0 : Int) Zero",
    "BufferSpan.PrivateBufferSpan"
);
private_probe!(
    forge_count_file,
    forge_count_decl,
    "const forge_count : TransferCount = TransferCount.PrivateTransferCount Zero Zero",
    "TransferCount.PrivateTransferCount"
);
private_probe!(
    forge_trace_file,
    forge_trace_decl,
    "let forge_trace = ResourceTraceIdentity.PrivateResourceTraceIdentity (1 : Int) (2 : Int)",
    "ResourceTraceIdentity.PrivateResourceTraceIdentity"
);
private_probe!(
    forge_socket_ipv4_file,
    forge_socket_ipv4_decl,
    "const fake : SocketAddress = SocketAddress.PrivateSocketIPv4 (bytes_encode \"x\") (0 : UInt16)",
    "SocketAddress.PrivateSocketIPv4"
);
private_probe!(
    forge_socket_ipv6_file,
    forge_socket_ipv6_decl,
    "const fake : SocketAddress = SocketAddress.PrivateSocketIPv6 (bytes_encode \"x\") (0 : UInt16)",
    "SocketAddress.PrivateSocketIPv6"
);
private_probe!(
    forge_socket_unix_file,
    forge_socket_unix_decl,
    "const fake : SocketAddress = SocketAddress.PrivateSocketUnix (bytes_encode \"/tmp/x\")",
    "SocketAddress.PrivateSocketUnix"
);

/// Promise class: opacity, not only refusal. An unavailable constructor and
/// an invented member of the same family have the same error VARIANT in
/// expression, pattern, and qualified type-argument positions. The public
/// type and resource-kind controls keep each source shape meaningful.
#[test]
fn hidden_and_nonexistent_leaves_have_the_same_failure_class() {
    let pairs = [
        (
            "fn forge (r : Resource ResourceKind.Buffer) : BufferHandle = BufferHandle.PrivateBufferHandle r (5 : Int)",
            "fn forge (r : Resource ResourceKind.Buffer) : BufferHandle = BufferHandle.NoSuchLeaf r (5 : Int)",
        ),
        (
            "fn peek (b : BufferHandle) : Int = match b { BufferHandle.PrivateBufferHandle r c |-> c }",
            "fn peek (b : BufferHandle) : Int = match b { BufferHandle.NoSuchLeaf r c |-> c }",
        ),
        (
            "fn index (r : Resource BufferHandle.PrivateBufferHandle) : Nat = Zero",
            "fn index (r : Resource BufferHandle.NoSuchLeaf) : Nat = Zero",
        ),
    ];
    for entry in [Entry::Decl, Entry::File] {
        for (hidden, invented) in pairs {
            let hidden_err = assert_missing(entry, hidden, "BufferHandle.PrivateBufferHandle");
            let invented_err = assert_missing(entry, invented, "BufferHandle.NoSuchLeaf");
            assert_eq!(
                discriminant(&hidden_err),
                discriminant(&invented_err),
                "{entry:?}: revealing diagnostic for `{hidden}`: {hidden_err:?} vs {invented_err:?}"
            );
        }
        assert_missing(
            entry,
            "fn bare (r : Resource ResourceKind.Buffer) : BufferHandle = PrivateBufferHandle r (5 : Int)",
            "PrivateBufferHandle",
        );
    }
}

/// Promise class: durable privacy invariant. Both ordinary source entry points
/// reject a direct and a family-qualified forgery of the confined finalizer.
/// MEASURED: the exact constructor spelling is unavailable for both forms.
/// CLAIMED: source cannot mint a bracket-finalizer release by these routes.
/// THE GAP: new source name-resolution routes require their own coverage;
/// the independent checked prelude bracket remains constructible.
#[test]
fn bracket_finalizer_constructor_not_source_resolvable() {
    for entry in [Entry::Decl, Entry::File] {
        let source = "let forged = PrivateBracketRelease";
        assert_missing(entry, source, "PrivateBracketRelease");
        let qualified = "let forged = FSOp.PrivateBracketRelease";
        let err = elaborate(entry, qualified).expect_err("qualified private name refuses");
        assert!(
            matches!(&err, ElabError::UnboundName { name, .. } if name == "FSOp.PrivateBracketRelease"),
            "unexpected qualified refusal: {err:?}"
        );
    }
}

/// Durable opacity: neither the raw directory acquisition nor the wrapper
/// and its raw handle can be reached through a bare or qualified source name.
#[test]
fn directory_acquisition_and_wrapper_are_not_source_resolvable() {
    for entry in [Entry::Decl, Entry::File] {
        for spelling in [
            "PrivateFsOpenDirectory",
            "FSOp.PrivateFsOpenDirectory",
            "PrivateFsReadDirectoryBatch",
            "FSOp.PrivateFsReadDirectoryBatch",
            "PrivateDirectoryHandle",
            "DirectoryHandle.PrivateDirectoryHandle",
            "private_with_directory_after_open",
            "Capability.Filesystem.Authority.private_with_directory_after_open",
        ] {
            assert_missing(entry, &format!("let exposed = {spelling}"), spelling);
        }
    }
}

/// Promise class: durable invariant (spec 38 §1.14.3, 62 §3.3).
///
/// MEASURED: through both source entries, no bare or qualified name reaches the
/// operation that opens a directory for a capability, the pair that it answers with,
/// that pair's constructor, or the procedure that takes the pair apart. CLAIMED: a
/// program gets the inner capability from the two brackets alone, and never the
/// resource beside it. THE GAP: that no other operation answers with a capability is
/// the kernel's own list of `FSOp`, not looked at here.
#[test]
fn the_directory_grant_and_its_operation_are_not_source_resolvable() {
    for entry in [Entry::Decl, Entry::File] {
        for spelling in [
            "PrivateFsEnterDirectory",
            "FSOp.PrivateFsEnterDirectory",
            "DirectoryGrant",
            "PrivateDirectoryGrant",
            "DirectoryGrant.PrivateDirectoryGrant",
            "private_with_capability_after_open",
            "Capability.Filesystem.Authority.PrivateDirectoryGrant",
            "Capability.Filesystem.Authority.private_with_capability_after_open",
        ] {
            assert_missing(entry, &format!("let exposed = {spelling}"), spelling);
        }
    }
}

/// Promise class: durable invariant (spec 33 §3.3).
/// The same untyped-reference form as the six private-constructor probes
/// accepts a reachable constructor through both source entries. If this form
/// itself refused, a private-name refusal would be a vacuous privacy pin.
#[test]
fn reachable_untyped_constructor_reference_works_in_both_entries() {
    for entry in [Entry::Decl, Entry::File] {
        for source in [
            "let cat_reachable_probe = Bool.True",
            "let cat_reachable_probe = True",
        ] {
            elaborate(entry, source)
                .unwrap_or_else(|error| panic!("{entry:?} {source}: {error:?}"));
        }
    }
}

/// Promise class: non-regression. The public qualified resource kind is still
/// an atomic type argument and the public Bool constructor still resolves.
#[test]
fn public_qualified_constructors_preserve_checked_identity() {
    let mut env = ElabEnv::new().expect("checked private prelude definitions");
    let trust = env.env.trusted_base();
    env.elaborate_file(
        "fn keep (r : Resource ResourceKind.Buffer) : Resource ResourceKind.Buffer = r\n\
         const yes : Bool = Bool.True",
    )
    .expect("public qualified constructors survive private-name hiding");
    let (_, checked) = env
        .env
        .const_type(env.globals["keep"])
        .expect("checked Resource binder");
    let resource = Term::app(
        Term::const_(env.globals["Resource"], vec![]),
        Term::constructor(env.prelude_env.runtime_roles.resource_kind_buffer, vec![]),
    );
    assert_eq!(checked, Term::pi(resource.clone(), resource));
    assert!(matches!(
        env.env.transparent_body(env.globals["yes"]),
        Some((_, Term::Constructor { id, .. })) if id == env.globals["True"]
    ));
    assert_eq!(env.env.trusted_base(), trust);
}

/// Promise class: identity rather than the five demonstrated spellings. The
/// prelude's manual FSOp constructor IDs and all five data constructor IDs
/// survive in the kernel but no spelling in the ambient map retains them.
#[test]
fn hidden_roster_sweeps_all_kernel_constructor_identities() {
    let env = ElabEnv::new().expect("checked prelude");
    let p = &env.prelude_env;
    let mapping = env
        .env
        .inductive(env.globals["MappingHandle"])
        .expect("checked MappingHandle");
    assert_eq!(mapping.constructors.len(), 1);
    let private = [
        p.private_fs_open_id,
        p.private_fs_open_directory_id,
        p.private_fs_read_directory_batch_id,
        p.private_fs_set_length_id,
        p.private_fs_sync_id,
        p.private_fs_open_standard_stream_id,
        p.private_fs_handle_metadata_id,
        p.private_resource_release_id,
        p.private_bracket_release_id,
        p.private_buffer_allocate_id,
        p.private_fs_read_at_id,
        p.private_fs_write_at_id,
        p.private_fs_read_next_id,
        p.private_fs_write_next_id,
        p.private_buffer_freeze_id,
        p.private_buffer_thaw_id,
        p.private_mapping_allocate_id,
        p.private_mapping_read_view_id,
        p.private_mapping_write_view_id,
        p.private_mapping_acquire_file_id,
        p.private_buffer_handle_id,
        p.private_buffer_span_id,
        mapping.constructors[0].id,
        p.private_transfer_count_id,
        p.private_resource_trace_identity_id,
    ];
    for id in private {
        assert!(
            env.env.constructor(id).is_some(),
            "driver ID {id:?} was not a real constructor"
        );
        assert!(
            !env.globals.values().any(|visible| *visible == id),
            "private driver constructor {id:?} leaked under a globals spelling"
        );
    }
}
