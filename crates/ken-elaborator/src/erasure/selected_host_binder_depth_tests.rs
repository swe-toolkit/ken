use super::*;

// Synthetic route input, not a checked-source/native-emission witness. The
// production eraser builds the Match/Let spine. The oracle does not consult
// leaf_dispatch's depth arguments: it follows the evaluator's case_env =
// args ++ env and body_env = [value] ++ env rules.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Resolved {
    Word(String),
    Int(RuntimeIntV1),
    Constructor(String, Vec<Self>),
}

fn resolve(expr: &RuntimeExpr, env: &[Resolved]) -> Resolved {
    match expr {
        RuntimeExpr::Var(index) => env[*index as usize].clone(),
        RuntimeExpr::Value(RuntimeValue::String(word)) => Resolved::Word(word.clone()),
        RuntimeExpr::Value(RuntimeValue::Int(value)) => Resolved::Int(value.clone()),
        RuntimeExpr::Construct { constructor, args } => Resolved::Constructor(
            constructor.clone(),
            args.iter().map(|arg| resolve(arg, env)).collect(),
        ),
        RuntimeExpr::Match {
            scrutinee, cases, ..
        } => {
            let Resolved::Constructor(constructor, mut args) = resolve(scrutinee, env) else {
                panic!("the selected host operation must be a constructor");
            };
            let case = cases
                .iter()
                .find(|case| case.constructor == constructor)
                .expect("the selected host constructor has a case");
            assert_eq!(args.len(), case.binders);
            args.extend_from_slice(env);
            resolve(&case.body, &args)
        }
        RuntimeExpr::Let { value, body } => {
            assert!(matches!(&**value, RuntimeExpr::Effect { .. }));
            let mut body_env = vec![Resolved::Word("host-response".into())];
            body_env.extend_from_slice(env);
            resolve(body, &body_env)
        }
        other => panic!("unexpected selected-host expression: {other:?}"),
    }
}

fn chosen_operation(constructors: &[String], arguments: Vec<RuntimeExpr>) -> RuntimeExpr {
    let mut constructors = constructors.iter().rev();
    let mut body = RuntimeExpr::Construct {
        constructor: constructors.next().expect("one operation").clone(),
        args: arguments,
    };
    for constructor in constructors {
        body = RuntimeExpr::Construct {
            constructor: constructor.clone(),
            args: vec![body],
        };
    }
    body
}

struct SelectedHostFixture {
    semantic: checked_core::CheckedCoreSemanticInputs,
    spine: CheckedHostSpineV1,
    in_l: StableSymbol,
    in_r: StableSymbol,
    fs_op: StableSymbol,
    console_op: StableSymbol,
    clock_op: StableSymbol,
    entropy_op: StableSymbol,
}

fn selected_host_fixture() -> SelectedHostFixture {
    let id = |name: &str| StableSymbol::declaration("selected-host-depth", &[], name);
    let coproduct = id("Coproduct");
    let in_l = StableSymbol::constructor(&coproduct, "InL");
    let in_r = StableSymbol::constructor(&coproduct, "InR");
    let fs_family = id("FSOp");
    let console_family = id("ConsoleOp");
    let clock_family = id("ClockOp");
    let entropy_family = id("EntropyOp");
    let fs_op = StableSymbol::constructor(&fs_family, "FsReadFile");
    let console_op = StableSymbol::constructor(&console_family, "ConsoleFlush");
    let clock_op = StableSymbol::constructor(&clock_family, "WallNow");
    let entropy_op = StableSymbol::constructor(&entropy_family, "RandomBytes");
    let mut semantic = checked_core::CheckedCoreSemanticInputs::default();
    let mut operations = BTreeMap::new();
    for (family, op, arguments, host_op) in [
        (&fs_family, &fs_op, 2, ken_host::HostOpV1::FsReadFile),
        (
            &console_family,
            &console_op,
            1,
            ken_host::HostOpV1::ConsoleFlush,
        ),
        (
            &clock_family,
            &clock_op,
            0,
            ken_host::HostOpV1::ClockWallNow,
        ),
        (
            &entropy_family,
            &entropy_op,
            1,
            ken_host::HostOpV1::EntropyRandomBytes,
        ),
    ] {
        operations.insert(op.clone(), host_op);
        semantic.data_metadata.insert(
            family.clone(),
            checked_core::DataMetadata {
                parameter_count: 0,
                index_count: 0,
                constructors: vec![checked_core::ConstructorMetadata {
                    symbol: op.clone(),
                    argument_count: arguments,
                    target_index_count: 0,
                    recursive_positions: Vec::new(),
                    lifted_ih_positions: Vec::new(),
                    binder_ih_positions: Vec::new(),
                    support_evidence: Vec::new(),
                    lowerability: checked_core::LowerabilityStatus::Supported,
                }],
                eliminator: checked_core::LowerabilityStatus::Supported,
                lowerability: checked_core::LowerabilityStatus::Supported,
            },
        );
    }
    let unused = id("UnusedRole");
    let spine = CheckedHostSpineV1 {
        host_io: unused.clone(),
        ret: unused.clone(),
        vis: unused.clone(),
        in_l: in_l.clone(),
        in_r: in_r.clone(),
        fs_family,
        console_family,
        clock_family,
        entropy_family,
        capability: unused.clone(),
        result_err: unused.clone(),
        result_ok: unused.clone(),
        option_some: unused.clone(),
        option_none: unused.clone(),
        file_error: unused.clone(),
        file_operation_read: unused.clone(),
        file_operation_write: unused.clone(),
        file_operation_change_mode: unused.clone(),
        io_errors: Vec::new(),
        resource_host_io: unused.clone(),
        resource_closed: unused.clone(),
        resource_malformed: unused.clone(),
        resource_right_not_held: unused.clone(),
        resource_release_failed: unused.clone(),
        resource_kind_mismatch: unused.clone(),
        resource_buffer_limit: unused.clone(),
        resource_allocation_failed: unused.clone(),
        resource_invalid_offset: unused.clone(),
        resource_invalid_bounds: unused.clone(),
        resource_no_progress: unused.clone(),
        resource_trace_identity: unused.clone(),
        nat_zero: unused.clone(),
        nat_suc: unused.clone(),
        private_buffer_span: unused.clone(),
        private_transfer_count: unused.clone(),
        read_some: unused.clone(),
        read_eof: unused.clone(),
        wrote: unused.clone(),
        mk_instant: unused.clone(),
        mk_monotonic_instant: unused.clone(),
        mk_deadline: unused.clone(),
        read_chunk: unused.clone(),
        read_result_eof: unused.clone(),
        unit: unused.clone(),
        bool_false: unused.clone(),
        bool_true: unused.clone(),
        file_operation_append: unused.clone(),
        file_operation_metadata: unused.clone(),
        file_metadata: unused.clone(),
        file_kind_file: unused.clone(),
        file_kind_directory: unused.clone(),
        file_kind_symlink: unused.clone(),
        file_kind_other: unused.clone(),
        file_kind_fifo: unused.clone(),
        file_kind_socket: unused.clone(),
        file_kind_block_device: unused.clone(),
        file_kind_char_device: unused.clone(),
        file_operation_rename: unused.clone(),
        file_operation_read_directory: unused.clone(),
        file_operation_create_directory: unused.clone(),
        file_operation_remove_file: unused.clone(),
        file_operation_remove_directory: unused.clone(),
        dir_entry: unused.clone(),
        directory_entries: unused.clone(),
        directory_end: unused.clone(),
        resource_mapping_limit: unused.clone(),
        px10_exit_symbols: std::array::from_fn(|_| unused.clone()),
        resource_kind_symbols: std::array::from_fn(|_| unused.clone()),
        px11_address_symbols: std::array::from_fn(|_| unused.clone()),
        px11_datagram_symbols: std::array::from_fn(|_| unused.clone()),
        px12_readiness_symbols: std::array::from_fn(|_| unused.clone()),
        px12_nonblocking_symbols: std::array::from_fn(|_| unused.clone()),
        px12_signal_symbols: std::array::from_fn(|_| unused.clone()),
        utf8_invalid: unused.clone(),
        file_operation_read_link: unused.clone(),
        system_names: unused.clone(),
        system_processors: unused.clone(),
        process_identity: unused.clone(),
        file_operation_create_symbolic_link: unused.clone(),
        file_operation_create_hard_link: unused.clone(),
        file_operation_set_times: unused.clone(),
        file_operation_change_owner: unused.clone(),
        user_account: unused.clone(),
        group_account: unused.clone(),
        private_directory_grant: unused.clone(),
        process_take_pipe_write_constructor: unused.clone(),
        bracket_finalizer_constructor: None,
        operations,
    };
    SelectedHostFixture {
        semantic,
        spine,
        in_l,
        in_r,
        fs_op,
        console_op,
        clock_op,
        entropy_op,
    }
}

#[test]
fn selected_host_leaf_free_var_resolves_through_actual_match_and_let_environments() {
    let SelectedHostFixture {
        semantic,
        spine,
        in_l,
        in_r,
        fs_op,
        console_op,
        clock_op,
        entropy_op,
    } = selected_host_fixture();
    let id = |name: &str| StableSymbol::declaration("selected-host-depth", &[], name);
    let word = |text: &str| RuntimeExpr::Value(RuntimeValue::String(text.into()));
    let outer = Resolved::Word("outer-variable".into());
    let neighbour = Resolved::Word("neighbour-variable".into());
    let root_env = [outer.clone(), neighbour];
    let mut wrong_tail_reads = Vec::new();
    for (leaf, path, args) in [
        (
            "fs",
            vec![in_l.to_string(), fs_op.to_string()],
            vec![word("fs-cap"), word("fs-path")],
        ),
        (
            "console",
            vec![in_r.to_string(), in_l.to_string(), console_op.to_string()],
            vec![word("console-stream")],
        ),
        (
            "clock",
            vec![
                in_r.to_string(),
                in_r.to_string(),
                in_l.to_string(),
                clock_op.to_string(),
            ],
            vec![],
        ),
        (
            "entropy",
            vec![
                in_r.to_string(),
                in_r.to_string(),
                in_r.to_string(),
                entropy_op.to_string(),
            ],
            vec![word("entropy-count")],
        ),
    ] {
        let ir = lower_runtime_selected_host_operation(
            chosen_operation(&path, args),
            RuntimeExpr::Var(1),
            &semantic,
            &spine,
            &id("main"),
            &HostOperationEntry::HostIo,
        )
        .expect("production selected-host erasure builds the runtime Match spine");
        let actual = resolve(&ir, &root_env);
        if leaf == "fs" || leaf == "console" {
            assert_eq!(actual, outer, "the {leaf} positive control must resolve");
        } else if actual != outer {
            wrong_tail_reads.push((leaf, actual));
        }
    }
    assert!(
        wrong_tail_reads.is_empty(),
        "each tail leaf must resolve its outer Var instead of an intervening binder: {wrong_tail_reads:?}"
    );
}

// Follow the selected constructor's actual Match binders before observing the
// emitted Effect. Reading the raw Var indices alone would not establish that
// the runtime-selected child operand survives those binders.
fn selected_effect(expr: &RuntimeExpr, env: &[Resolved]) -> (ken_host::HostOpV1, Vec<Resolved>) {
    match expr {
        RuntimeExpr::Match {
            scrutinee, cases, ..
        } => {
            let Resolved::Constructor(constructor, mut args) = resolve(scrutinee, env) else {
                panic!("selected operation must resolve to a constructor")
            };
            let case = cases
                .iter()
                .find(|case| case.constructor == constructor)
                .expect("selected constructor must have a checked case");
            assert_eq!(args.len(), case.binders);
            args.extend_from_slice(env);
            selected_effect(&case.body, &args)
        }
        RuntimeExpr::Let { value, .. } => {
            let RuntimeExpr::Effect {
                operation, args, ..
            } = value.as_ref()
            else {
                panic!("selected host case must produce an Effect")
            };
            (
                *operation,
                args.iter().map(|arg| resolve(arg, env)).collect(),
            )
        }
        other => panic!("selected operation did not reach its Effect: {other:?}"),
    }
}

/// Promise class: durable invariant. MEASURED: the production runtime-selected
/// host dispatcher matches the checked stdin constructor, preserves the child
/// through its case binders, and appends fd 0; the sibling read constructor
/// preserves its independently supplied nonzero index instead of being zeroed.
/// CLAIMED: both constructors sharing ProcessTakePipe use their canonical
/// two-operand host request shape. THE GAP: this is a synthetic selected-host
/// operation; the checked-source native fixture separately covers static take.
#[test]
fn runtime_selected_take_stdin_preserves_child_and_adds_fd_zero() {
    let SelectedHostFixture {
        mut semantic,
        mut spine,
        ..
    } = selected_host_fixture();
    let write = StableSymbol::constructor(&spine.fs_family, "PrivateProcessTakePipeWrite");
    let read = StableSymbol::constructor(&spine.fs_family, "PrivateProcessTakePipeRead");
    spine.process_take_pipe_write_constructor = write.clone();
    let fs_metadata = semantic
        .data_metadata
        .get_mut(&spine.fs_family)
        .expect("the checked FS family is in the selected-host fixture");
    for (constructor, argument_count) in [(&write, 1), (&read, 2)] {
        spine
            .operations
            .insert(constructor.clone(), ken_host::HostOpV1::ProcessTakePipe);
        fs_metadata
            .constructors
            .push(checked_core::ConstructorMetadata {
                symbol: constructor.clone(),
                argument_count,
                target_index_count: 0,
                recursive_positions: Vec::new(),
                lifted_ih_positions: Vec::new(),
                binder_ih_positions: Vec::new(),
                support_evidence: Vec::new(),
                lowerability: checked_core::LowerabilityStatus::Supported,
            });
    }
    let word = |text: &str| RuntimeExpr::Value(RuntimeValue::String(text.into()));
    let select = |constructor: &StableSymbol, arguments| {
        let selected = lower_runtime_selected_host_operation(
            chosen_operation(
                &[spine.in_l.to_string(), constructor.to_string()],
                arguments,
            ),
            RuntimeExpr::Value(RuntimeValue::String("continuation".into())),
            &semantic,
            &spine,
            &StableSymbol::declaration("selected-host-depth", &[], "main"),
            &HostOperationEntry::HostIo,
        )
        .expect("runtime-selected host producer must build both checked cases");
        selected_effect(&selected, &[])
    };
    let (write_op, write_args) = select(&write, vec![word("stdin-child")]);
    assert_eq!(write_op, ken_host::HostOpV1::ProcessTakePipe);
    assert_eq!(
        write_args,
        [
            Resolved::Word("stdin-child".into()),
            Resolved::Int(0.into())
        ]
    );

    let (read_op, read_args) = select(
        &read,
        vec![
            word("stdout-child"),
            RuntimeExpr::Value(RuntimeValue::Int(2.into())),
        ],
    );
    assert_eq!(read_op, ken_host::HostOpV1::ProcessTakePipe);
    assert_eq!(
        read_args,
        [
            Resolved::Word("stdout-child".into()),
            Resolved::Int(2.into())
        ]
    );
}

fn leaf_constructor_view(
    symbol: &StableSymbol,
    family: &StableSymbol,
    argument_count: usize,
) -> checked_core::CheckedCoreConstructorView {
    checked_core::CheckedCoreConstructorView {
        checked_node_id: None,
        symbol: symbol.clone(),
        family_symbol: family.clone(),
        level_args: Vec::new(),
        family_parameter_count: 0,
        family_index_count: 0,
        argument_count,
        target_index_count: 0,
        recursive_positions: Vec::new(),
        lifted_ih_positions: Vec::new(),
        support_evidence: Vec::new(),
        constructor_lowerability: checked_core::LowerabilityStatus::Supported,
        family_lowerability: checked_core::LowerabilityStatus::Supported,
    }
}

fn leaf_application(
    constructor: checked_core::CheckedCoreConstructorView,
    args: Vec<CheckedCoreBodyTerm>,
) -> CheckedCoreBodyTerm {
    args.into_iter().fold(
        CheckedCoreBodyTerm::ConstructorReference(constructor),
        |function, argument| CheckedCoreBodyTerm::Application {
            function: Box::new(function),
            argument: Box::new(argument),
        },
    )
}

/// Canonical checked bytes of a type headed by `family`, applied `apps` times,
/// in the encoding `checked_type_rigid_family_head` reads.
fn family_type_bytes(family: &StableSymbol, apps: usize) -> Vec<u8> {
    let tag = |out: &mut Vec<u8>, tag: &str| {
        out.extend_from_slice(&(tag.len() as u64).to_be_bytes());
        out.extend_from_slice(tag.as_bytes());
    };
    let mut out = Vec::new();
    for _ in 0..apps {
        tag(&mut out, "app");
    }
    tag(&mut out, "ind_former");
    out.extend_from_slice(&checked_core::canonical_symbol_bytes(family));
    out.extend_from_slice(&0u64.to_be_bytes());
    out
}

/// Complete canonical checked bytes of `term`, encoded by the checked-core
/// encoder with `GlobalId(i)` naming `symbols[i]`.
pub(super) fn checked_type_bytes(term: &ken_kernel::Term, symbols: &[&StableSymbol]) -> Vec<u8> {
    let mut table = checked_core::StableSymbolTable::new();
    for (index, symbol) in symbols.iter().enumerate() {
        table.insert_global(ken_kernel::GlobalId(index as u32), (*symbol).clone());
    }
    checked_core::canonical_term_bytes(term, &table).expect("the checked type encodes")
}

/// The inductive former `GlobalId(index)`, with no level arguments.
pub(super) fn ind_former(index: u32) -> ken_kernel::Term {
    ken_kernel::Term::indformer(ken_kernel::GlobalId(index), Vec::new())
}

/// The checked type of a bare leaf family `family`.
pub(super) fn leaf_family_type_bytes(family: &StableSymbol) -> Vec<u8> {
    checked_type_bytes(&ind_former(0), &[family])
}

fn lowering_lane(error: ErasureError) -> String {
    match error {
        ErasureError::ExpressionLowering { lane, .. } => lane.to_string(),
        other => panic!("expected an expression-lowering refusal, got {other:?}"),
    }
}

/// A checked Console write with the checked bytes and operation identity the
/// leaf-entry decode reads, added to the selected-host fixture.
fn leaf_console_fixture() -> (SelectedHostFixture, StableSymbol) {
    let mut fixture = selected_host_fixture();
    let write = StableSymbol::constructor(&fixture.spine.console_family, "Write");
    fixture
        .spine
        .operations
        .insert(write.clone(), ken_host::HostOpV1::ConsoleWrite);
    fixture
        .semantic
        .data_metadata
        .get_mut(&fixture.spine.console_family)
        .expect("the checked Console family is in the selected-host fixture")
        .constructors
        .push(checked_core::ConstructorMetadata {
            symbol: write.clone(),
            argument_count: 2,
            target_index_count: 0,
            recursive_positions: Vec::new(),
            lifted_ih_positions: Vec::new(),
            binder_ih_positions: Vec::new(),
            support_evidence: Vec::new(),
            lowerability: checked_core::LowerabilityStatus::Supported,
        });
    (fixture, write)
}

/// Promise class: durable invariant (36 §2.4, 42 §3). MEASURED: a Vis whose
/// checked operation family E is one leaf host family enters decode at that
/// leaf: its bare constructor decodes statically, a constructor of another
/// family or an injected one refuses, and a neutral operation dispatches the
/// leaf's constructors directly with no coproduct case. A Vis whose E is not a
/// positively identified leaf keeps the HostIO entry. CLAIMED: the entry is
/// read from E's checked rigid head, never from the operation's spelling.
/// THE GAP: synthetic checked terms; the s23 CLI row is the source witness.
#[test]
fn leaf_vis_family_enters_host_decode_at_its_own_family() {
    let (fixture, write) = leaf_console_fixture();
    let SelectedHostFixture {
        semantic, spine, in_l, ..
    } = &fixture;
    let root = StableSymbol::declaration("selected-host-depth", &[], "cntn");
    let console = HostOperationEntry::Leaf(spine.console_family.clone());
    let var = |index| CheckedCoreBodyTerm::Variable { de_bruijn_index: index, checked_node_id: None };
    let bare_write = leaf_application(
        leaf_constructor_view(&write, &spine.console_family, 2),
        vec![var(0), var(1)],
    );

    // (a) A bare Console write under a Console entry decodes statically.
    match select_checked_host_operation(&bare_write, &console, spine, &root, true) {
        Ok(CheckedHostOperationSelection::Static(decoded)) => {
            assert_eq!(decoded.operation, ken_host::HostOpV1::ConsoleWrite)
        }
        other => panic!("bare Console write must decode statically, got {:?}", other.err()),
    }

    // (b) An FS constructor under a Console entry is not in the Vis family.
    let fs_read = StableSymbol::constructor(&spine.fs_family, "FsReadFile");
    let bare_read = leaf_application(
        leaf_constructor_view(&fs_read, &spine.fs_family, 2),
        vec![var(0), var(1)],
    );
    assert_eq!(
        lowering_lane(
            select_checked_host_operation(&bare_read, &console, spine, &root, true)
                .err()
                .expect("an FS read is not in the checked Console Vis family"),
        ),
        "host_operation_family_identity"
    );

    // (c) A neutral operation under a Console entry is runtime-selected and
    // dispatches Console constructors directly, with no coproduct case.
    assert!(matches!(
        select_checked_host_operation(&var(2), &console, spine, &root, true),
        Ok(CheckedHostOperationSelection::RuntimeSelected)
    ));
    let ir = lower_runtime_selected_host_operation(
        RuntimeExpr::Var(2),
        RuntimeExpr::Var(1),
        semantic,
        spine,
        &root,
        &console,
    )
    .expect("a leaf-entry runtime-selected operation lowers");
    let RuntimeExpr::Match {
        scrutinee, cases, ..
    } = &ir
    else {
        panic!("leaf dispatch must be one Match over the leaf family, got {ir:?}")
    };
    assert!(matches!(scrutinee.as_ref(), RuntimeExpr::Var(2)));
    let console_constructors = semantic.data_metadata[&spine.console_family]
        .constructors
        .iter()
        .map(|constructor| constructor.symbol.to_string())
        .collect::<Vec<_>>();
    assert_eq!(
        cases.iter().map(|case| case.constructor.to_string()).collect::<Vec<_>>(),
        console_constructors,
        "the single Match lists exactly the Console constructors"
    );
    let rendered = format!("{ir:?}");
    assert!(
        !rendered.contains(&in_l.to_string()) && !rendered.contains(&fixture.in_r.to_string()),
        "a leaf-entry dispatch must not contain a coproduct case: {rendered}"
    );

    // (d) An injected write under a Console entry is not a Console constructor.
    let injected = leaf_application(
        checked_core::CheckedCoreConstructorView {
            family_parameter_count: 2,
            ..leaf_constructor_view(in_l, &StableSymbol::declaration("selected-host-depth", &[], "Coproduct"), 1)
        },
        vec![
            CheckedCoreBodyTerm::ErasedConstructorArgument { term: Vec::new() },
            CheckedCoreBodyTerm::ErasedConstructorArgument { term: Vec::new() },
            bare_write.clone(),
        ],
    );
    assert_eq!(
        lowering_lane(
            select_checked_host_operation(&injected, &console, spine, &root, true)
                .err()
                .expect("an InL-wrapped write is not a bare Console constructor"),
        ),
        "unknown_host_operation_identity"
    );

    // (e) The entry is read from E's checked rigid head.
    let erased = |term: Vec<u8>| CheckedCoreBodyTerm::ErasedConstructorArgument { term };
    let console_e = erased(family_type_bytes(&spine.console_family, 0));
    assert_eq!(
        host_operation_entry(&[&console_e], spine, &root).unwrap(),
        console,
        "a bare Console E enters at the Console leaf"
    );
    assert_eq!(
        host_operation_entry(&[&var(0)], spine, &root).unwrap(),
        HostOperationEntry::HostIo,
        "a first argument that is not checked erased bytes keeps the HostIO entry"
    );
    let coproduct = StableSymbol::declaration("selected-host-depth", &[], "Coproduct");
    let coproduct_e = erased(family_type_bytes(&coproduct, 2));
    assert_eq!(
        host_operation_entry(&[&coproduct_e], spine, &root).unwrap(),
        HostOperationEntry::HostIo,
        "a HostIO coproduct E keeps the HostIO entry"
    );
    assert_eq!(
        host_operation_entry(&[], spine, &root).unwrap(),
        HostOperationEntry::HostIo
    );
}

/// Promise class: durable invariant (36 §2.4, 42 §3). MEASURED: for every one
/// of the four leaf host families F in the checked spine, a Vis whose checked
/// operation family E is bare F enters at `Leaf(F)`; F's own constructor
/// decodes statically to its host operation there; each other leaf family's
/// constructor refuses on Vis family identity; and a neutral operation lowers
/// to one Match over exactly F's constructors. CLAIMED: the leaf entry holds
/// for the whole four-family population the classifier names, not only for
/// Console. THE GAP: synthetic checked terms over a one-constructor fixture
/// per family; the s23 CLI row is the Console source witness.
#[test]
fn every_leaf_host_family_enters_decode_at_its_own_leaf() {
    let fixture = selected_host_fixture();
    let SelectedHostFixture { semantic, spine, .. } = &fixture;
    let root = StableSymbol::declaration("selected-host-depth", &[], "leaf");
    let var = |index| CheckedCoreBodyTerm::Variable { de_bruijn_index: index, checked_node_id: None };
    let leaves = [
        (&spine.fs_family, &fixture.fs_op),
        (&spine.console_family, &fixture.console_op),
        (&spine.clock_family, &fixture.clock_op),
        (&spine.entropy_family, &fixture.entropy_op),
    ];
    let bare = |family: &StableSymbol, op: &StableSymbol| {
        let arguments = semantic.data_metadata[family].constructors[0].argument_count;
        leaf_application(
            leaf_constructor_view(op, family, arguments),
            (0..arguments).map(var).collect(),
        )
    };
    for (family, op) in leaves {
        let entry = HostOperationEntry::Leaf(family.clone());
        let e = CheckedCoreBodyTerm::ErasedConstructorArgument {
            term: leaf_family_type_bytes(family),
        };
        assert_eq!(
            host_operation_entry(&[&e], spine, &root).unwrap(),
            entry,
            "a bare {family} E enters at the {family} leaf"
        );

        match select_checked_host_operation(&bare(family, op), &entry, spine, &root, true) {
            Ok(CheckedHostOperationSelection::Static(decoded)) => {
                assert_eq!(decoded.operation, spine.operations[op], "{op} under Leaf({family})")
            }
            other => panic!("bare {op} must decode statically under Leaf({family}), got {:?}", other.err()),
        }

        for (other_family, other_op) in leaves {
            if other_family == family {
                continue;
            }
            assert_eq!(
                lowering_lane(
                    select_checked_host_operation(&bare(other_family, other_op), &entry, spine, &root, true)
                        .err()
                        .unwrap_or_else(|| panic!("{other_op} is not in the checked {family} Vis family")),
                ),
                "host_operation_family_identity",
                "{other_op} under Leaf({family})"
            );
        }

        assert!(matches!(
            select_checked_host_operation(&var(2), &entry, spine, &root, true),
            Ok(CheckedHostOperationSelection::RuntimeSelected)
        ));
        let ir = lower_runtime_selected_host_operation(
            RuntimeExpr::Var(2),
            RuntimeExpr::Var(1),
            semantic,
            spine,
            &root,
            &entry,
        )
        .unwrap_or_else(|error| panic!("Leaf({family}) runtime-selected lowering: {error:?}"));
        let RuntimeExpr::Match { scrutinee, cases, .. } = &ir else {
            panic!("Leaf({family}) dispatch must be one Match, got {ir:?}")
        };
        assert!(matches!(scrutinee.as_ref(), RuntimeExpr::Var(2)));
        assert_eq!(
            cases.iter().map(|case| case.constructor.to_string()).collect::<Vec<_>>(),
            semantic.data_metadata[family]
                .constructors
                .iter()
                .map(|constructor| constructor.symbol.to_string())
                .collect::<Vec<_>>(),
            "Leaf({family}) dispatches exactly its own constructors"
        );
    }
}
