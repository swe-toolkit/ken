//! Spec 36 §2.5: every label in a declared tree result's concrete row
//! injects into the checked tree signature. Promise class: durable invariant.
//! MEASURED: each mismatched label is refused by name and a matched sibling
//! is admitted, across ambient, host, alias, arrow-final and local signatures.
//! CLAIMED: row labels cannot promise effects absent from the declared tree.
//! THE GAP: the independently enumerated HostOpV1 family relation uses the
//! canonical operation spelling; the producer's spelling contract is pinned
//! separately. The prelude pin covers declarations before ids are captured.

use ken_elaborator::{ElabEnv, ElabError};

fn accepts(case: &str, source: &str) {
    let mut env = ElabEnv::new().expect("checked prelude");
    if source
        .lines()
        .any(|line| line.trim_start().starts_with("import "))
    {
        env.set_catalog_roots_v1(&[
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")
        ])
        .expect("checked catalog root");
    }
    env.elaborate_file(source)
        .unwrap_or_else(|error| panic!("{case}: expected accepted declaration: {error:?}"));
}

fn refuses_label(case: &str, source: &str, label: &str) {
    let mut env = ElabEnv::new().expect("checked prelude");
    if source
        .lines()
        .any(|line| line.trim_start().starts_with("import "))
    {
        env.set_catalog_roots_v1(&[
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")
        ])
        .expect("checked catalog root");
    }
    let error = match env.elaborate_file(source) {
        Ok(_) => panic!("{case}: label `{label}` was accepted"),
        Err(error) => error,
    };
    assert!(
        matches!(&error, ElabError::TypeMismatch { reason, .. }
            if reason.contains(&format!("row label `{label}` has no summand"))
                && reason.contains("36 §2.5")),
        "{case}: expected declared-tree injection refusal for `{label}`, got {error:?}"
    );
}

/// 36 §2.5: distinct written Cap indices matter only if this declaration
/// chooses an FS signature for a non-tree final result. These four controls
/// are independently named so a premature comparison cannot hide behind a
/// prior failure. MEASURED: each checks against the same checked prelude.
/// CLAIMED: unused Caps cannot restrict ambient or declared-tree results.
/// THE GAP: P5 in lang_proc_fs_row_and_arrow guards the non-tree FS refusal.
#[test]
fn auth_index_a_two_caps_ambient_console_is_accepted() {
    accepts(
        "A ambient Console",
        "proc p (src : Cap ReadOnly) (dst : Cap FullAccess) : Nat visits [Console] = Suc Zero",
    );
}

#[test]
fn auth_index_b_two_caps_declared_host_tree_is_accepted() {
    accepts(
        "B declared HostIO",
        "import Capability.Process.Exit (host_pure)\n\
         proc copy (src : Cap FullAccess) (dst : Cap ReadOnly) : HostIO FullAccess Unit \
         visits [FS, Console] = host_pure FullAccess Unit MkUnit",
    );
}

#[test]
fn auth_index_c_two_caps_declared_fs_tree_is_accepted() {
    accepts(
        "C declared FS",
        "import Capability.Filesystem.Authority (FS)\n\
         proc copy (src : Cap FullAccess) (dst : Cap ReadOnly) (t : FS FullAccess Unit) \
         : FS FullAccess Unit visits [FS] = t",
    );
}

#[test]
fn auth_index_d_two_caps_ambient_clock_is_accepted() {
    accepts(
        "D ambient Clock",
        "proc p (src : Cap ReadOnly) (dst : Cap FullAccess) : Nat visits [Clock] = Suc Zero",
    );
}

#[test]
fn r1_clock_cannot_inject_into_console_tree() {
    accepts(
        "R1 Console",
        "import Capability.Console.Text (IO, print_line)\n\
         proc p : IO Unit visits [Console] = print_line \"x\"",
    );
    refuses_label(
        "R1 Clock",
        "import Capability.Console.Text (IO, print_line)\n\
         proc q : IO Unit visits [Console, Clock] = print_line \"x\"",
        "Clock",
    );
}

const HOST_RET: &str = "host_pure ReadOnly Unit MkUnit";

#[test]
fn r2_host_operation_labels_inject_only_into_their_family() {
    for (case, row) in [("R2 host family", "FS, FsOpen"), ("R2 FS", "FS")] {
        accepts(
            case,
            &format!("import Capability.Process.Exit (host_pure)\nproc h : HostIO ReadOnly Unit visits [{row}] = {HOST_RET}"),
        );
    }
    refuses_label(
        "R2 FsOpen in IO",
        "import Capability.Console.Text (IO, print_line)\n\
         proc i : IO Unit visits [Console, FsOpen] = print_line \"x\"",
        "FsOpen",
    );
}

/// The expected family is an exhaustive, test-owned relation over HostOpV1,
/// independent of the elaborator's row_label_summand match. A new host op
/// must receive a family here before this test builds. Promise class:
/// durable invariant under additions that classify their label correctly.
/// MEASURED: each operation label admits its own family's declared tree and
/// refuses another family's declared tree with the exact offending label.
/// CLAIMED: the entire host-operation alphabet injects only into its family.
/// THE GAP: the label comes from the canonical host spelling producer; its
/// ABI spelling is independently pinned by the host/export tests.
#[derive(Clone, Copy)]
enum HostTree {
    Console,
    Clock,
    Entropy,
    Fs,
}

fn expected_host_trees(op: ken_host::HostOpV1) -> (HostTree, HostTree) {
    use ken_host::HostOpV1::*;
    match op {
        ConsoleRead | ConsoleWrite | ConsoleFlush | ConsoleIsTerminal => {
            (HostTree::Console, HostTree::Clock)
        }
        ClockWallNow | ClockMonotonicNow | ClockSleepUntil => (HostTree::Clock, HostTree::Console),
        EntropyRandomBytes => (HostTree::Entropy, HostTree::Console),
        FsReadFile | FsWriteFile | FsAppendFile | FsMetadata | FsOpenDirectory | FsReadDirectoryBatch
        | FsCreateDirectory | FsRemoveFile | FsRemoveDirectory | FsRename | FsChangeMode | FsReadLink
        | FsCreateSymbolicLink | FsCreateHardLink | FsSetTimes | FsChangeOwner | FsEnterDirectory
        | FsOpen | FsOpenStandardStream | FsHandleMetadata | FsReadAt | FsWriteAt | FsReadNext
        | FsWriteNext | FsSetLength | FsSync
        | ResourceRelease | BufferAllocate | BufferFreeze | MappingAllocate | MappingReadView | MappingWriteView
        | MappingAcquireFile | ResourceStreamRead | ResourceStreamWrite | ProcessPlanOpen
        | ProcessPlanPush | ProcessSpawn | ProcessTakePipe | ProcessWait | ProcessSignal
        | ProcessChangeNiceness
        | NetListen | NetAccept | NetConnect | NetReceive | NetSend | NetShutdown
        | NetLocalAddress | NetDatagramBind | NetDatagramSendTo | NetDatagramReceiveFrom
        | NetDatagramLocalAddress | NetListenReusable | NetStreamOptionSet
        | NetStreamOptionGet | ResolveName | ReadinessOpen | ReadinessRegister | ReadinessDeregister | ReadinessWait | ReadinessRearm
        | EventCounterOpen | EventCounterAdd | EventCounterTake
        | MonotonicTimerOpen | MonotonicTimerArm | MonotonicTimerDisarm | MonotonicTimerTake
        | SignalClaimOpen | SignalClaimTake | BufferThaw
        | SystemNames | SystemProcessors | SystemIdentity
        | SystemUser | SystemGroup | SystemUserGroups | SystemNiceness
        | NetAcceptNonblocking | NetReceiveNonblocking | NetSendNonblocking | NetDatagramSendToNonblocking | NetDatagramReceiveFromNonblocking => (HostTree::Fs, HostTree::Console),
    }
}

fn host_tree_source(tree: HostTree, label: &str) -> String {
    let (import, signature) = match tree {
        HostTree::Console => ("", "ITree ConsoleOp console_resp"),
        HostTree::Clock => ("import Capability.Time.WallClock (ClockIO)\n", "ClockIO"),
        // No public EntropyIO exists. HostIO is the narrowest public tree
        // signature containing EntropyOp through its AmbientOp summand.
        HostTree::Entropy => ("", "HostIO ReadOnly"),
        HostTree::Fs => (
            "import Capability.Filesystem.Authority (FS)\n",
            "FS ReadOnly",
        ),
    };
    format!("{import}proc p (t : {signature} Unit) : {signature} Unit visits [{label}] = t")
}

#[test]
fn r2_all_host_operation_labels_inject_into_their_own_family() {
    for operation in ken_host::HostOpV1::ALL {
        let label = ken_elaborator::canonical_host_perform_signature_v1(operation);
        let (correct, _) = expected_host_trees(operation);
        accepts(
            &format!("R2 {operation:?} correct family"),
            &host_tree_source(correct, label),
        );
    }
}

#[test]
fn r2_all_host_operation_labels_refuse_a_different_family() {
    for operation in ken_host::HostOpV1::ALL {
        let label = ken_elaborator::canonical_host_perform_signature_v1(operation);
        let (_, wrong) = expected_host_trees(operation);
        refuses_label(
            &format!("R2 {operation:?} wrong family"),
            &host_tree_source(wrong, label),
            label,
        );
    }
}

#[test]
fn r3_transparent_tree_head_is_classified_by_checked_identity() {
    accepts(
        "R3 alias Console",
        "import Capability.Console.Text (IO, print_line)\ndef ConsoleTree = IO Unit\nproc p : ConsoleTree visits [Console] = print_line \"x\"",
    );
    refuses_label(
        "R3 alias Clock",
        "import Capability.Console.Text (IO, print_line)\ndef ConsoleTree = IO Unit\nproc p : ConsoleTree visits [Console, Clock] = print_line \"x\"",
        "Clock",
    );
}

#[test]
fn r4_fs_tree_does_not_admit_an_ambient_label() {
    accepts(
        "R4 FS and FsOpen",
        "import Capability.Filesystem.Authority (FS, read_bytes)\n\
         proc r (c : Cap FullAccess) : FS FullAccess (Result FileError Bytes) \
         visits [FS, FsOpen] = read_bytes FullAccess c (bytes_encode \"x\")",
    );
    refuses_label(
        "R4 Console in FS",
        "import Capability.Filesystem.Authority (FS, read_bytes)\n\
         proc r (c : Cap FullAccess) : FS FullAccess (Result FileError Bytes) \
         visits [FS, Console] = read_bytes FullAccess c (bytes_encode \"x\")",
        "Console",
    );
}

#[test]
fn r5_tree_final_arrow_checks_the_signature_at_the_leaf() {
    accepts(
        "R5 arrow Console",
        "import Capability.Console.Text (IO, print_line)\n\
         proc tf : Unit -> IO Unit visits [Console] = \\_. print_line \"x\"",
    );
    refuses_label(
        "R5 arrow Clock",
        "import Capability.Console.Text (IO, print_line)\n\
         proc tf : Unit -> IO Unit visits [Console, Clock] = \\_. print_line \"x\"",
        "Clock",
    );
}

const LOCAL_PING: &str = r#"
data LocalOp = Ping | Pong

fn local_resp (_op : LocalOp) : Type = Unit

proc target (_value : Unit)
  : ITree LocalOp local_resp Unit visits [Local] =
  ITree.Vis LocalOp local_resp Unit Ping
    (\_response. ITree.Ret LocalOp local_resp Unit MkUnit)
"#;

#[test]
fn r6a_family_label_injects_into_its_own_tree() {
    // Identical to the b1 Ping source: the row is required by L5 export.
    accepts("R6 own family", LOCAL_PING);
}

#[test]
fn r6b_unrelated_label_cannot_inject_into_user_tree() {
    let wrong_label = LOCAL_PING.replacen("visits [Local]", "visits [Other]", 1);
    assert_ne!(wrong_label, LOCAL_PING, "R6 must move the row label");
    refuses_label("R6 other family", &wrong_label, "Other");
}

/// R6's identity discriminator: OtherOp has the right spelling to propose
/// the Other label but is only an alias of LocalOp. Its presence in globals
/// must not grant the alias a distinct checked operation-family identity.
/// Promise class: durable invariant. MEASURED: [Local] accepts and [Other]
/// refuses on the same declared LocalOp tree, with OtherOp also in scope.
/// CLAIMED: only the checked family identity, not a name's presence, injects.
/// THE GAP: this covers the alias form; the producer's L5 Op-stripping rule
/// is separately pinned by b1/b2/b3 agreement tests.
#[test]
fn r6d_alias_name_cannot_impersonate_checked_tree_family() {
    let with_alias =
        LOCAL_PING.replacen("fn local_resp", "def OtherOp = LocalOp\n\nfn local_resp", 1);
    assert_ne!(with_alias, LOCAL_PING, "R6d must add an alias");
    accepts("R6d original Local label with alias in scope", &with_alias);
    let wrong_label = with_alias.replacen("visits [Local]", "visits [Other]", 1);
    assert_ne!(wrong_label, with_alias, "R6d must move the row label");
    refuses_label("R6d alias is not the family", &wrong_label, "Other");
}

#[test]
fn r6c_local_label_cannot_inject_into_host_tree() {
    refuses_label(
        "R6 user label in HostIO",
        "import Capability.Console.Text (flush)\n\
         import Capability.Process.Exit (host_console)\n\
         proc target (_value : Unit) : HostIO FullAccess (Result IOError Unit) \
         visits [Console, Local] = host_console FullAccess (Result IOError Unit) \
         (flush ConsoleStream.Stdout)",
        "Local",
    );
}
