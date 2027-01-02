//! L3 prelude: collection inductives + Ω connectives/predicates (`37`).
//!
//! Registered at `ElabEnv::empty()` so the L3 combinator / `unfoldUpTo` / `sort`
//! views (declared in conformance tests, driving the recursive-view-through-SCT
//! wiring in `elab.rs`) can reference them globally. All are ordinary kernel
//! declarations — **no new kernel rule** (`14 §5` / `34 §1`): the inductives
//! ride the landed `data` machinery; the Ω constants are postulates with Pi
//! types, used in **applied form** (the surface parser has no `≡` / `∧` tokens,
//! so propositions name these constants by application).
//!
//! `Nat` is the Peano inductive `data Nat = Zero | Suc Nat` (replacing the
//! earlier placeholder postulate) so the fuel-bounded `unfoldUpTo` can
//! pattern-match on its fuel (`37 §5`). This is the L1-numerics precedent
//! applied to Nat: the inductive former is `Term::IndFormer`, so call sites
//! that built `Term::Const(nat_id)` for the placeholder postulate use
//! `Term::indformer(nat_id)` for the inductive.
//!
//! **L-classes staging boundary (`37 §6`, crossed by L3b).** `DecEq` / `Ord`
//! are *named* here (postulated predicates) so the refinement shapes elaborate.
//! L3b wires **user-type instancing + constraint resolution** (`where Ord a`,
//! `where DecEq K`) through `resolve_instance_dictionary`: the `where` clause
//! on a `view` declaration is resolved before the body elaborates, emitting
//! `NoInstance` on failure. `Map`/`Set` are abstract postulates declared here;
//! the `DecEq` gate is enforced at elaboration time (`37 §6`).

use ken_kernel::{
    declare_def, declare_inductive, declare_primitive, env::PrimReduction, subst::weaken, CtorSpec,
    GlobalId, InductiveSpec, Level, Term,
};

use crate::error::ElabError;
use crate::ElabEnv;

mod host_model;
mod process;
mod net;
mod readiness;
mod system;

/// Finish checked address builders only after the safe Bytes structural views
/// exist, and hide the raw representation before any package source can speak.
pub(crate) fn register_postbytes_net(elab: &mut ElabEnv) -> Result<(), ElabError> {
    net::register_postbytes_socket_address(elab)?;
    let address_id = elab.globals["SocketAddress"];
    elab.module_state.scope_constructor_family(
        &elab.env, &mut elab.globals, address_id, "SocketAddress",
    )?;
    elab.module_state.hide_prelude_names(
        &mut elab.globals,
        &["SocketAddress.PrivateSocketIPv4", "SocketAddress.PrivateSocketIPv6",
            "SocketAddress.PrivateSocketUnix", "private_socket_has_nul"],
    )?;
    Ok(())
}

/// Export the checked producer after bytes_length and bytes_to_list exist.
pub(crate) fn register_postbytes_buffer(elab: &mut ElabEnv) -> Result<(), ElabError> {
    elab.elaborate_decl(
        "proc thaw (a : Auth) (buffer : BufferHandle) (start : Int) (bytes : Bytes) \
           : HostIO a (Result ResourceError BufferSpan) visits [FS] = \
         private_thaw_admitted a buffer start (bytes_length bytes) bytes",
    )
    .map_err(|e| ElabError::Internal(format!("prelude thaw failed: {e}")))?;
    elab.module_state.hide_prelude_names(
        &mut elab.globals,
        &["private_thaw_admitted"],
    )?;
    Ok(())
}

/// Declares [`CanonicalRuntimeRoles`] and its registration-time capture from a
/// single list, so the field set and the captured set cannot drift apart.
///
/// Each entry pairs the **role** (the field, which is the identity Runtime
/// reasons about) with the **prelude source spelling** that declares it. The
/// spelling is consumed exactly once, here, during `register_prelude` — before
/// any package source has been elaborated and therefore before any package
/// declaration could shadow it. What survives is a `GlobalId`, which no later
/// declaration can redirect.
macro_rules! canonical_runtime_roles {
    ($( $(#[$meta:meta])* $field:ident => $spelling:literal ),* $(,)?) => {
        /// The immutable canonical `GlobalId` for every constructor, family and
        /// operation role to which Runtime assigns special meaning.
        ///
        /// `RT-DYNAMIC-ARM-SCALAR-MERGE` `D1b-role-a`. This is the authority the
        /// checked-runtime record is built from. It exists because the two
        /// producers in `compiler_driver.rs` previously selected these roles with
        /// `env.globals.get(name)` **after** package source elaboration, which is
        /// mutable source spelling: a package declaring its own `Nil`/`Cons`
        /// would have redirected Runtime's list roles onto user constructors.
        ///
        /// Captured once at prelude registration; read thereafter by field.
        /// ⛔ Neither producer may consult `ElabEnv::globals` by role spelling.
        #[derive(Debug, Clone)]
        pub struct CanonicalRuntimeRoles {
            $( $(#[$meta])* pub $field: GlobalId, )*
        }

        impl CanonicalRuntimeRoles {
            /// The placeholder used before `register_prelude` runs; never read.
            fn zeroed() -> Self {
                Self { $( $field: GlobalId(0), )* }
            }

            /// Resolve every role against the prelude's own global scope.
            ///
            /// Called at the end of `register_prelude`, so `globals` holds the
            /// prelude's declarations and nothing else.
            fn capture(
                globals: &std::collections::HashMap<String, GlobalId>,
            ) -> Result<Self, ElabError> {
                Ok(Self {
                    $( $field: globals.get($spelling).copied().ok_or_else(|| {
                        ElabError::Internal(format!(
                            "prelude: canonical runtime role '{}' ({}) not registered",
                            stringify!($field),
                            $spelling,
                        ))
                    })?, )*
                })
            }

            /// Every role paired with its **field** name, for exhaustive checks.
            ///
            /// The strings are role identities for diagnostics and tests — they
            /// are never a lookup key, which would reintroduce the very
            /// string-keyed authority this type replaces.
            pub fn all(&self) -> Vec<(&'static str, GlobalId)> {
                vec![ $( (stringify!($field), self.$field), )* ]
            }

            /// The prelude source spelling each role was declared under.
            ///
            /// Test-facing only: a substitution-resistance fixture needs to know
            /// which spellings to shadow. Production never resolves by these.
            pub fn spellings() -> &'static [(&'static str, &'static str)] {
                &[ $( (stringify!($field), $spelling), )* ]
            }
        }
    };
}

canonical_runtime_roles! {
    // ITree spine and the effect-op coproduct.
    ret => "Ret",
    vis => "Vis",
    in_l => "InL",
    in_r => "InR",
    // Effect families and the authority capability.
    fs_family => "FSOp",
    console_family => "ConsoleOp",
    clock_family => "ClockOp",
    entropy_family => "EntropyOp",
    capability => "Cap",
    // Result / Option.
    result_err => "Err",
    result_ok => "Ok",
    option_some => "Some",
    // File errors and the file-operation discriminants.
    file_error => "MkFileError",
    file_operation_read => "OpReadFile",
    file_operation_write => "OpWriteFile",
    file_operation_change_mode => "OpChangeMode",
    file_operation_append => "OpAppendFile",
    // ABI-A2 Metadata roles append after every established positional role.
    file_operation_metadata => "OpMetadata",
    file_metadata => "MkFileMetadata",
    file_kind_file => "KFile",
    file_kind_directory => "KDirectory",
    file_kind_symlink => "KSymlink",
    file_kind_other => "KOther",
    file_operation_rename => "OpRename",
    // ABI-A3 appends directory reply/error roles without moving prior fields.
    file_operation_read_directory => "OpReadDirectory",
    file_operation_create_directory => "OpCreateDirectory",
    file_operation_remove_file => "OpRemoveFile",
    file_operation_remove_directory => "OpRemoveDirectory",
    dir_entry => "MkDirEntry",
    directory_entries => "DirectoryEntries",
    directory_end => "DirectoryEnd",
    // The thirteen IO errors, in the exact order the spine's vector carries them.
    // That order is the contract; the record's bytes depend on it.
    io_error_not_found => "NotFound",
    io_error_permission_denied => "PermissionDenied",
    io_error_capability_denied => "CapabilityDenied",
    io_error_broken_pipe => "BrokenPipe",
    io_error_interrupted => "Interrupted",
    io_error_already_exists => "AlreadyExists",
    io_error_invalid_input => "InvalidInput",
    io_error_is_directory => "IsDirectory",
    io_error_not_directory => "NotDirectory",
    io_error_not_empty => "NotEmpty",
    io_error_unsupported => "Unsupported",
    io_error_revoked => "Revoked",
    io_error_other => "Other",
    // Resource errors and resource kinds.
    resource_kind_mismatch => "ResourceKindMismatch",
    resource_buffer_limit => "BufferLimit",
    resource_allocation_failed => "AllocationFailed",
    resource_invalid_offset => "InvalidOffset",
    resource_invalid_bounds => "InvalidBounds",
    resource_no_progress => "NoProgress",
    resource_kind_buffer => "ResourceKind.Buffer",
    // Progress constructors.
    read_some => "ReadSome",
    read_eof => "ReadEof",
    wrote => "Wrote",
    // Clock and ConsoleRead responses, Unit, and Bool.
    mk_instant => "MkInstant",
    read_chunk => "Chunk",
    read_result_eof => "Eof",
    unit => "MkUnit",
    bool_false => "False",
    bool_true => "True",
    // The public host operations.
    op_console_read => "Read",
    op_console_write => "Write",
    op_console_flush => "Flush",
    op_console_is_terminal => "IsTerminal",
    op_clock_wall_now => "WallNow",
    op_clock_monotonic_now => "MonotonicNow",
    op_clock_sleep_until => "SleepUntil",
    op_entropy_random_bytes => "RandomBytes",
    op_fs_read_file => "ReadFile",
    op_fs_write_file => "WriteFile",
    op_fs_append_file => "AppendFile",
    op_fs_metadata => "Metadata",
    op_fs_create_directory => "CreateDirectory",
    op_fs_remove_file => "RemoveFile",
    op_fs_remove_directory => "RemoveDirectory",
    op_fs_rename => "Rename",
    op_fs_change_mode => "ChangeMode",
    // The process/list/product/exit roles the checked-runtime record adds.
    process_input => "MkProcessInput",
    list_nil => "Nil",
    list_cons => "Cons",
    prod => "MkProd",
    exit_success => "Success",
    exit_failure => "Failure",
    // ABI-S6 D4 appends the mapping-governor refusal without moving roles.
    resource_mapping_limit => "MappingLimit",
    // ABI-S6 D5a appends the now-native resource-kind reification role.
    resource_kind_mapping => "ResourceKind.Mapping",
    // Entry ABI roles not already held by PreludeEnv or the runtime roster.
    // Append only: established role positions are part of the runtime record.
    process_input_type => "ProcessInput",
    program_caps_type => "ProgramCaps",
    program_caps_constructor => "MkProgramCaps",
    authority_no_access => "NoAccess",
    authority_read_only => "ReadOnly",
    authority_full_access => "FullAccess",
    host_io_type => "HostIO",
    host_exit => "host_exit",
    exit_code_type => "ExitCode",
    monotonic_instant_constructor => "MkMonotonicInstant",
    deadline_constructor => "MkDeadline",
    resource_open_read => "ResourceRead",
    resource_open_metadata => "ResourceMetadata",
    resource_open_write_create => "ResourceWriteCreate",
    resource_open_write_existing => "ResourceWriteExisting",
    mapping_read_only => "MappingProt.ReadOnly",
    mapping_read_write => "MappingProt.ReadWrite",
    create_new => "CreateNew",
    create_or_truncate => "CreateOrTruncate",
    create_or_keep => "CreateOrKeep",
    option_none => "None",
    // The rest of the Linux file kinds.
    file_kind_fifo => "KFifo",
    file_kind_socket => "KSocket",
    file_kind_block_device => "KBlockDevice",
    file_kind_char_device => "KCharDevice",
    utf8_invalid => "InvalidUtf8",
    file_operation_read_link => "OpReadLink",
    op_fs_read_link => "ReadLink",
    // Spec 38 §1.17: the answers of the `System` operations.
    system_names => "MkSystemNames",
    system_processors => "MkSystemProcessors",
    process_identity => "MkProcessIdentity",
    file_operation_create_symbolic_link => "OpCreateSymbolicLink",
    file_operation_create_hard_link => "OpCreateHardLink",
    op_fs_create_symbolic_link => "CreateSymbolicLink",
    op_fs_create_hard_link => "CreateHardLink",
    create_new_private => "CreateNewPrivate",
    file_operation_set_times => "OpSetTimes",
    op_fs_set_times => "SetTimes",
    file_time_unchanged => "Unchanged",
    file_time_now => "Now",
    file_time_at => "At",
    user_account => "MkUserAccount",
    group_account => "MkGroupAccount",
    file_operation_change_owner => "OpChangeOwner",
    op_fs_change_owner => "ChangeOwner",
}

/// A zeroed placeholder `PreludeEnv` for `ElabEnv` construction. `GlobalId(0)`
/// is a real declaration, so `register_prelude` overwrites every placeholder
/// before `ElabEnv::empty()` returns the environment to a caller.
pub fn empty_prelude_env() -> PreludeEnv {
    let z = GlobalId(0);
    PreludeEnv {
        runtime_roles: Box::new(CanonicalRuntimeRoles::zeroed()),
        native_trusted_base: std::collections::BTreeSet::new(),
        pre_source_names: std::collections::BTreeMap::new(),
        pre_source_display_names: std::collections::BTreeMap::new(),
        nat_id: z,
        zero_id: z,
        suc_id: z,
        list_id: z,
        nil_id: z,
        cons_id: z,
        option_id: z,
        none_id: z,
        some_id: z,
        result_id: z,
        err_id: z,
        ok_id: z,
        prod_id: z,
        mkprod_id: z,
        equal_id: z,
        empty_id: z,
        and_id: z,
        issorted_id: z,
        perm_id: z,
        byte_length_id: z,
        char_length_id: z,
        string_to_list_char_id: z,
        list_char_to_string_id: z,
        // VAL1-surface Console/IO declarations (`36 §2.1`, VAL1-surface).
        unit_id: z,
        mkunit_id: z,
        bool_id: z,
        true_id: z,
        false_id: z,
        stream_id: z,
        stdin_id: z,
        stdout_id: z,
        stderr_id: z,
        console_op_id: z,
        read_id: z,
        write_id: z,
        flush_id: z,
        is_terminal_id: z,
        instant_id: z,
        mkinstant_id: z,
        clock_op_id: z,
        wall_now_id: z,
        read_result_id: z,
        chunk_id: z,
        eof_id: z,
        itree_id: z,
        ret_id: z,
        vis_id: z,
        io_id: z,
        print_line_id: z,
        mkdecimalpair_id: z,
        state_op_id: z,
        get_id: z,
        put_id: z,
        coproduct_id: z,
        inl_id: z,
        inr_id: z,
        resp_state_id: z,
        resp_coproduct_id: z,
        bind_id: z,
        run_state_id: z,
        get_fn_id: z,
        put_fn_id: z,
        inject_l_id: z,
        inject_r_id: z,
        private_fs_open_id: z,
        private_fs_open_directory_id: z,
        private_fs_read_directory_batch_id: z,
        private_fs_set_length_id: z,
        private_fs_sync_id: z,
        private_fs_open_standard_stream_id: z,
        private_fs_enter_directory_id: z,
        private_directory_grant_id: z,
        private_fs_handle_metadata_id: z,
        private_buffer_allocate_id: z,
        private_fs_read_at_id: z,
        private_fs_write_at_id: z,
        private_fs_read_next_id: z,
        private_fs_write_next_id: z,
        private_buffer_freeze_id: z,
        private_buffer_thaw_id: z,
        private_mapping_allocate_id: z,
        private_mapping_read_view_id: z,
        private_mapping_write_view_id: z,
        private_mapping_acquire_file_id: z,
        px10_op_ids: [z; 10],
        px11_op_ids: [z; 14],
        resolve_op_id: z,
        system_op_ids: [z; 7],
        px12_op_ids: [z; 5],
        px12_counter_op_ids: [z; 3],
        px12_timer_op_ids: [z; 4],
        px12_signal_op_ids: [z; 2],
        px12_signal_ids: [z; 5],
        px12_signal_type_id: z,
        px12_nonblocking_op_ids: [z; 5],
        px12_nonblocking_ids: [z; 2],
        px12_kind_ids: [z; 4],
        px12_interest_ids: [z; 4],
        px12_mode_ids: [z; 3],
        px12_event_ids: [z; 2],
        px12_outcome_ids: [z; 2],
        px10_kind_ids: [z; 4],
        px11_kind_ids: [z; 3],
        px11_address_ids: [z; 3],
        px11_target_ids: [z; 2],
        px11_how_ids: [z; 3],
        px11_datagram_ids: [z; 4],
        px11_option_ids: [z; 2],
        px10_exit_ids: [z; 2],
        private_buffer_handle_id: z,
        buffer_handle_resource_id: z,
        buffer_handle_capacity_id: z,
        private_buffer_span_id: z,
        private_transfer_count_id: z,
        private_resource_release_id: z,
        private_bracket_release_id: z,
        private_resource_trace_identity_id: z,
        fs_handle_id: z,
        resource_id: z,
        resource_host_io_id: z,
        closed_id: z,
        malformed_resource_id: z,
        right_not_held_id: z,
        release_failed_id: z,
    }
}

/// GlobalIds for the L3 prelude types + Ω constants.
#[derive(Debug, Clone)]
pub struct PreludeEnv {
    /// The immutable canonical roster every Runtime constructor role is derived
    /// from (`RT-DYNAMIC-ARM-SCALAR-MERGE` `D1b-role-a`). Captured at
    /// registration, before package source elaboration can shadow a spelling.
    // Prelude registration elaborates deeply nested definitions before the
    // roster is captured. Keep the growing roster off the registration stack;
    // its checked identities are still captured exactly once, before source.
    pub runtime_roles: Box<CanonicalRuntimeRoles>,
    /// The immutable **pre-source trusted base** — the exact set of postulates
    /// and real primitives `Σ` held when the prelude finished registering and
    /// **before one line of package source was elaborated**
    /// (`RT-DYNAMIC-ARM-SCALAR-MERGE` `D1b-role-c1`).
    ///
    /// ⛔ This is the whole provenance mechanism. Native admission compares a
    /// package's trust tuples against *this* roster, so a user postulate
    /// introduced by package source is **not** in it and cannot be admitted —
    /// no matter what identity the source gives it, because the roster was
    /// closed before that source existed.
    ///
    /// It is captured, never reconstructed. Rebuilding it later from
    /// `globals`, a fresh prelude, source names, package prefixes, or a name
    /// whitelist would re-admit exactly what it exists to refuse.
    pub native_trusted_base: std::collections::BTreeSet<GlobalId>,
    /// Names of every compiler-declared identity at the end of `ElabEnv::empty`,
    /// before package source can rebind `globals`. A present `None` is an
    /// admitted unnamed declaration, not a request to consult the live map.
    pub(crate) pre_source_names: std::collections::BTreeMap<GlobalId, Option<String>>,
    /// Source-visible names for pre-source identities whose surface binding
    /// moved after capture. Display only: membership and stable symbols stay
    /// keyed on `pre_source_names`.
    pub(crate) pre_source_display_names: std::collections::BTreeMap<GlobalId, String>,
    // `Nat` (Peano) — the `unfoldUpTo` fuel.
    pub nat_id: GlobalId,
    pub zero_id: GlobalId,
    pub suc_id: GlobalId,
    // `List a` — the transparent inductive (`34 §1`).
    pub list_id: GlobalId,
    pub nil_id: GlobalId,
    pub cons_id: GlobalId,
    // `Option a`, `Result e a` — L2 sums, pre-registered so views reference them.
    pub option_id: GlobalId,
    pub none_id: GlobalId,
    pub some_id: GlobalId,
    pub result_id: GlobalId,
    pub err_id: GlobalId,
    pub ok_id: GlobalId,
    // `Prod a b` — the `a × s` product (the `unfoldUpTo` step payload).
    pub prod_id: GlobalId,
    pub mkprod_id: GlobalId,
    // Ω connectives / predicates (postulates, applied form).
    /// `Equal : Π(A:Type). A → A → Ω` — propositional equality (the `≡`).
    pub equal_id: GlobalId,
    /// The compiler-internal empty family installed before source elaboration.
    /// Space desugaring uses this exact identity even when source declares a
    /// different `Empty` or removes its initial spelling from `globals`.
    pub empty_id: GlobalId,
    /// `And : Ω → Ω → Ω` — conjunction (the `∧`).
    pub and_id: GlobalId,
    /// `is_sorted : Π(A:Type). List A → Ω`.
    pub issorted_id: GlobalId,
    /// `Perm : Π(A:Type). List A → List A → Ω`.
    pub perm_id: GlobalId,
    // L3a String surface ops (`37 §2`). `byte_length` / `char_length` return
    // `Int` (the `bytes_length` L6 precedent + numeric-literal default; the
    // spec's `Nat` is the concept, `Int` the buildable-now spelling).
    pub byte_length_id: GlobalId,
    pub char_length_id: GlobalId,
    /// `string_to_list_char : String → List Char` (total, `37 §2.3`).
    pub string_to_list_char_id: GlobalId,
    /// `list_char_to_string : List Char → String` (total, `37 §2.3`).
    pub list_char_to_string_id: GlobalId,
    // VAL1-surface: Console/IO declarations (`36 §2.1`, VAL1-surface).
    /// `Unit` — the one-element type (`data Unit = MkUnit`).
    pub unit_id: GlobalId,
    pub mkunit_id: GlobalId,
    pub bool_id: GlobalId,
    pub true_id: GlobalId,
    pub false_id: GlobalId,
    /// `Stream` — the process's three ambient console streams.
    pub stream_id: GlobalId,
    pub stdin_id: GlobalId,
    pub stdout_id: GlobalId,
    pub stderr_id: GlobalId,
    /// `ConsoleOp` — the stream-indexed Console effect algebra.
    pub console_op_id: GlobalId,
    pub read_id: GlobalId,
    pub write_id: GlobalId,
    pub flush_id: GlobalId,
    pub is_terminal_id: GlobalId,
    /// `Instant` — a structural wall-clock timestamp in nanoseconds.
    pub instant_id: GlobalId,
    pub mkinstant_id: GlobalId,
    /// `ClockOp` — the ambient wall-clock effect algebra.
    pub clock_op_id: GlobalId,
    pub wall_now_id: GlobalId,
    /// Total response carrier for Console reads.
    pub read_result_id: GlobalId,
    pub chunk_id: GlobalId,
    pub eof_id: GlobalId,
    /// `ITree R` — the simplified W-style interaction tree (`36 §2.1`, K1.5).
    /// `Ret : R → ITree R ; Vis : (Nat → ITree R) → ITree R`.
    pub itree_id: GlobalId,
    pub ret_id: GlobalId,
    pub vis_id: GlobalId,
    /// `IO : Type → Type` — ordinary Console-effect ITree specialization.
    pub io_id: GlobalId,
    /// `print_line : String → IO Unit` — ordinary surface compatibility helper.
    pub print_line_id: GlobalId,
    /// `MkDecimalPair` — the derived `Decimal`'s constructor (`18a §5.6.1`),
    /// surfaced so literal-conversion call sites outside this crate can
    /// build a `Decimal` `EvalVal` from a `(coeff, exp)` pair.
    pub mkdecimalpair_id: GlobalId,
    // `[State s]` direct effect surface (VAL2 #10 / OQ-C·C2, `36 §4.5`) —
    // built directly via `effects::state` (see that module's doc comment).
    /// `StateOp s = Get | Put s` (`36 §2.1`).
    pub state_op_id: GlobalId,
    pub get_id: GlobalId,
    pub put_id: GlobalId,
    /// `Coproduct a b = InL a | InR b` — the effect-op container coproduct (`⊕`).
    pub coproduct_id: GlobalId,
    pub inl_id: GlobalId,
    pub inr_id: GlobalId,
    /// `resp_state : (s:Type) -> StateOp s -> Type`.
    pub resp_state_id: GlobalId,
    /// `resp_coproduct : (s f:Type) -> (RespF:f->Type) -> Coproduct (StateOp s) f -> Type`.
    pub resp_coproduct_id: GlobalId,
    /// `bind` over the lifted `ITree`.
    pub bind_id: GlobalId,
    /// `run_state` — the `§4.2` `elim_ITree` fold at `F` (`36 §4.5.3`).
    pub run_state_id: GlobalId,
    /// `get : Unit -> ITree (Coproduct (StateOp s) f) (resp_coproduct s f RespF) s`.
    pub get_fn_id: GlobalId,
    /// `put : s -> ITree (Coproduct (StateOp s) f) (resp_coproduct s f RespF) Unit`.
    pub put_fn_id: GlobalId,
    /// `inject_l : (g h:Type)(rg:g->Type)(rh:h->Type)(a:Type) -> ITree g rg a
    ///   -> ITree (Coproduct g h) (resp_coproduct g h rg rh) a` (`effect-composition` D2).
    pub inject_l_id: GlobalId,
    /// `inject_r` — the mirror inclusion, `h ↪ Coproduct g h`.
    pub inject_r_id: GlobalId,
    /// Private PX7-F operation identities. Their source spellings are removed
    /// from `globals` after the checked public bracket is installed; drivers
    /// resolve them through this immutable prelude record.
    pub private_fs_open_id: GlobalId,
    pub private_fs_open_directory_id: GlobalId,
    pub private_fs_read_directory_batch_id: GlobalId,
    pub private_fs_set_length_id: GlobalId,
    pub private_fs_sync_id: GlobalId,
    pub private_fs_open_standard_stream_id: GlobalId,
    pub private_fs_enter_directory_id: GlobalId,
    /// The answer of the operation above: a resource, and the capability that is
    /// live as long as the resource is.
    pub private_directory_grant_id: GlobalId,
    pub private_fs_handle_metadata_id: GlobalId,
    pub private_buffer_allocate_id: GlobalId,
    pub private_fs_read_at_id: GlobalId,
    pub private_fs_write_at_id: GlobalId,
    pub private_fs_read_next_id: GlobalId,
    pub private_fs_write_next_id: GlobalId,
    pub private_buffer_freeze_id: GlobalId,
    pub private_buffer_thaw_id: GlobalId,
    pub private_mapping_allocate_id: GlobalId,
    pub private_mapping_read_view_id: GlobalId,
    pub private_mapping_write_view_id: GlobalId,
    pub private_mapping_acquire_file_id: GlobalId,
    pub px10_op_ids: [GlobalId; 10],
    pub px11_op_ids: [GlobalId; 14],
    /// `PrivateResolveName` (spec 38 §1.13.3). Kept apart from
    /// `px11_op_ids`, which stays the fourteen Net constructors in code order.
    pub resolve_op_id: GlobalId,
    /// Spec 38 §1.17, in code order: names, processors, identity, a user, a group,
    /// the groups of a user.
    pub system_op_ids: [GlobalId; 7],
    pub px12_op_ids: [GlobalId; 5],
    pub px12_counter_op_ids: [GlobalId; 3],
    pub px12_timer_op_ids: [GlobalId; 4],
    pub px12_signal_op_ids: [GlobalId; 2],
    pub px12_signal_ids: [GlobalId; 5],
    pub px12_signal_type_id: GlobalId,
    pub px12_nonblocking_op_ids: [GlobalId; 5],
    pub px12_nonblocking_ids: [GlobalId; 2],
    pub px12_kind_ids: [GlobalId; 4],
    pub px12_interest_ids: [GlobalId; 4],
    pub px12_mode_ids: [GlobalId; 3],
    pub px12_event_ids: [GlobalId; 2],
    pub px12_outcome_ids: [GlobalId; 2],
    pub px10_kind_ids: [GlobalId; 4],
    pub px11_kind_ids: [GlobalId; 3],
    pub px11_address_ids: [GlobalId; 3],
    pub px11_target_ids: [GlobalId; 2],
    pub px11_how_ids: [GlobalId; 3],
    /// `WholeDatagram`, `TruncatedDatagram`, `EmptyDatagram`, `ReceivedDatagram`.
    pub px11_datagram_ids: [GlobalId; 4],
    /// `NoDelay`, `KeepAlive`, in option-code order 0 and 1.
    pub px11_option_ids: [GlobalId; 2],
    pub px10_exit_ids: [GlobalId; 2],
    pub private_buffer_handle_id: GlobalId,
    pub buffer_handle_resource_id: GlobalId,
    pub buffer_handle_capacity_id: GlobalId,
    pub private_buffer_span_id: GlobalId,
    pub private_transfer_count_id: GlobalId,
    pub private_resource_release_id: GlobalId,
    pub private_bracket_release_id: GlobalId,
    /// Module-private two-limb constructor for the opaque trace identity.
    pub private_resource_trace_identity_id: GlobalId,
    pub fs_handle_id: GlobalId,
    pub resource_id: GlobalId,
    pub resource_host_io_id: GlobalId,
    pub closed_id: GlobalId,
    pub malformed_resource_id: GlobalId,
    pub right_not_held_id: GlobalId,
    pub release_failed_id: GlobalId,
}

/// Keep checked Resource, Buffer, and Mapping law registration off the large
/// `register_prelude` frame, which sits beneath the decimal-char recursion.
/// The call site preserves definition order before private names are hidden.
#[inline(never)]
fn register_resource_bracket_laws(elab: &mut ElabEnv) -> Result<(), ElabError> {
    elab.elaborate_decl(
        r#"theorem resource_settle_body_ok_clean (o : Type) (e : Type) (r : Type) (value : r)
          : And
            (Equal (Result o (ResourceBracketResult e r))
              (resource_settle_result_for o e r (ResourceBodyOk e r value)
                (Ok ResourceError Unit MkUnit))
              (Ok o (ResourceBracketResult e r) (ResourceBracketOk e r value)))
            (Equal (Result o (ResourceBracketResult e r))
              (resource_settle_result_for o e r (ResourceBodyOk e r value)
                (Err ResourceError Unit Closed))
              (Ok o (ResourceBracketResult e r) (ResourceBracketOk e r value))) =
          and_intro
            (Equal (Result o (ResourceBracketResult e r))
              (resource_settle_result_for o e r (ResourceBodyOk e r value)
                (Ok ResourceError Unit MkUnit))
              (Ok o (ResourceBracketResult e r) (ResourceBracketOk e r value)))
            (Equal (Result o (ResourceBracketResult e r))
              (resource_settle_result_for o e r (ResourceBodyOk e r value)
                (Err ResourceError Unit Closed))
              (Ok o (ResourceBracketResult e r) (ResourceBracketOk e r value)))
            Refl Refl"#,
    )
    .map_err(|e| {
        ElabError::Internal(format!("prelude resource_settle_body_ok_clean failed: {e}"))
    })?;
    elab.elaborate_decl(
        r#"theorem resource_settle_body_error_clean (o : Type) (e : Type) (r : Type)
          (body_error : e)
          : And
            (Equal (Result o (ResourceBracketResult e r))
              (resource_settle_result_for o e r (ResourceBodyErr e r body_error)
                (Ok ResourceError Unit MkUnit))
              (Ok o (ResourceBracketResult e r)
                (ResourceBracketBodyError e r body_error)))
            (Equal (Result o (ResourceBracketResult e r))
              (resource_settle_result_for o e r (ResourceBodyErr e r body_error)
                (Err ResourceError Unit Closed))
              (Ok o (ResourceBracketResult e r)
                (ResourceBracketBodyError e r body_error))) =
          and_intro
            (Equal (Result o (ResourceBracketResult e r))
              (resource_settle_result_for o e r (ResourceBodyErr e r body_error)
                (Ok ResourceError Unit MkUnit))
              (Ok o (ResourceBracketResult e r)
                (ResourceBracketBodyError e r body_error)))
            (Equal (Result o (ResourceBracketResult e r))
              (resource_settle_result_for o e r (ResourceBodyErr e r body_error)
                (Err ResourceError Unit Closed))
              (Ok o (ResourceBracketResult e r)
                (ResourceBracketBodyError e r body_error)))
            Refl Refl"#,
    )
    .map_err(|e| {
        ElabError::Internal(format!(
            "prelude resource_settle_body_error_clean failed: {e}"
        ))
    })?;
    elab.elaborate_decl(
        r#"theorem resource_settle_body_ok_release_error
          (o : Type) (e : Type) (r : Type) (value : r)
          (release_error : ResourceError)
          : Not (Equal ResourceError release_error Closed)
            → Equal (Result o (ResourceBracketResult e r))
              (resource_settle_result_for o e r (ResourceBodyOk e r value)
                (Err ResourceError Unit release_error))
              (Ok o (ResourceBracketResult e r)
                (ResourceBracketReleaseError e r release_error)) =
          match release_error {
            ResourceHostIO io ↦ λnot_closed. Refl;
            Closed ↦ λnot_closed. absurd (not_closed Proved);
            MalformedResource ↦ λnot_closed. Proved;
            RightNotHeld required held ↦ λnot_closed. Refl;
            ReleaseFailed kind identity io ↦ λnot_closed. Refl;
            ResourceKindMismatch expected actual ↦ λnot_closed. Refl;
            BufferLimit ↦ λnot_closed. Proved;
            AllocationFailed ↦ λnot_closed. Proved;
            InvalidOffset ↦ λnot_closed. Proved;
            InvalidBounds ↦ λnot_closed. Proved;
            NoProgress ↦ λnot_closed. Proved;
            MappingLimit ↦ λnot_closed. Proved
          }"#,
    )
    .map_err(|e| {
        ElabError::Internal(format!(
            "prelude resource_settle_body_ok_release_error failed: {e}"
        ))
    })?;
    elab.elaborate_decl(
        r#"theorem resource_settle_body_error_release_error
          (o : Type) (e : Type) (r : Type) (body_error : e)
          (release_error : ResourceError)
          : Not (Equal ResourceError release_error Closed)
            → Equal (Result o (ResourceBracketResult e r))
              (resource_settle_result_for o e r (ResourceBodyErr e r body_error)
                (Err ResourceError Unit release_error))
              (Ok o (ResourceBracketResult e r)
                (ResourceBracketBodyAndReleaseError e r body_error release_error)) =
          match release_error {
            ResourceHostIO io ↦ λnot_closed. Refl;
            Closed ↦ λnot_closed. absurd (not_closed Proved);
            MalformedResource ↦ λnot_closed. Refl;
            RightNotHeld required held ↦ λnot_closed. Refl;
            ReleaseFailed kind identity io ↦ λnot_closed. Refl;
            ResourceKindMismatch expected actual ↦ λnot_closed. Refl;
            BufferLimit ↦ λnot_closed. Refl;
            AllocationFailed ↦ λnot_closed. Refl;
            InvalidOffset ↦ λnot_closed. Refl;
            InvalidBounds ↦ λnot_closed. Refl;
            NoProgress ↦ λnot_closed. Refl;
            MappingLimit ↦ λnot_closed. Refl
          }"#,
    )
    .map_err(|e| {
        ElabError::Internal(format!(
            "prelude resource_settle_body_error_release_error failed: {e}"
        ))
    })?;
    elab.elaborate_decl(
        "theorem resource_after_open_error (a : Auth) (e : Type) (r : Type) \
           (body : Resource ResourceKind.FsHandle -> HostIO a (ResourceBodyResult e r)) \
           (open_error : FileError) \
           : Equal (HostIO a (Result FileError (ResourceBracketResult e r))) \
             (private_with_resource_after_open a e r body \
               (Err FileError (Resource ResourceKind.FsHandle) open_error)) \
             (Ret (Coproduct (FSOp a) AmbientOp) \
               (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
               (Result FileError (ResourceBracketResult e r)) \
               (Err FileError (ResourceBracketResult e r) open_error)) = Refl",
    )
    .map_err(|e| ElabError::Internal(format!("prelude resource_after_open_error failed: {e}")))?;
    elab.elaborate_decl("theorem resource_refl (t : Type) (x : t) : Equal t x x = Refl")
        .map_err(|e| ElabError::Internal(format!("prelude resource_refl failed: {e}")))?;
    elab.elaborate_decl(
        r#"theorem resource_with_acquire
          (a : Auth) (e : Type) (r : Type) (cap : Cap a)
          (path : Bytes) (mode : ResourceOpenMode)
          (body : Resource ResourceKind.FsHandle -> HostIO a (ResourceBodyResult e r))
          : Equal (HostIO a (Result FileError (ResourceBracketResult e r)))
            (withResource a e r cap path mode body)
            (Vis (Coproduct (FSOp a) AmbientOp)
              (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp)
              (Result FileError (ResourceBracketResult e r))
              (InL (FSOp a) AmbientOp (PrivateFsOpen a cap path mode))
              (private_with_resource_after_open a e r body)) =
          resource_refl (HostIO a (Result FileError (ResourceBracketResult e r)))
            (withResource a e r cap path mode body)"#,
    )
    .map_err(|e| ElabError::Internal(format!("prelude resource_with_acquire failed: {e}")))?;
    elab.elaborate_decl(
        r#"theorem resource_after_open_success
          (a : Auth) (e : Type) (r : Type)
          (body : Resource ResourceKind.FsHandle -> HostIO a (ResourceBodyResult e r))
          (resource : Resource ResourceKind.FsHandle)
          : Equal (HostIO a (Result FileError (ResourceBracketResult e r)))
            (private_with_resource_after_open a e r body
              (Ok FileError (Resource ResourceKind.FsHandle) resource))
            (bind (Coproduct (FSOp a) AmbientOp)
              (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp)
              (ResourceBodyResult e r) (Result FileError (ResourceBracketResult e r))
              (body resource)
              (release_if_live a FileError e r ResourceKind.FsHandle resource)) = Refl"#,
    )
    .map_err(|e| ElabError::Internal(format!("prelude resource_after_open_success failed: {e}")))?;
    elab.elaborate_decl(
        r#"theorem buffer_with_acquire
          (a : Auth) (e : Type) (r : Type) (capacity : Int)
          (body : BufferHandle -> HostIO a (ResourceBodyResult e r))
          : Equal (HostIO a (Result ResourceError (ResourceBracketResult e r)))
            (withBuffer a e r capacity body)
            (Vis (Coproduct (FSOp a) AmbientOp)
              (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp)
              (Result ResourceError (ResourceBracketResult e r))
              (InL (FSOp a) AmbientOp (PrivateBufferAllocate a capacity))
              (private_with_buffer_after_allocate a e r capacity body)) =
          resource_refl (HostIO a (Result ResourceError (ResourceBracketResult e r)))
            (withBuffer a e r capacity body)"#,
    )
    .map_err(|e| ElabError::Internal(format!("prelude buffer_with_acquire failed: {e}")))?;
    elab.elaborate_decl(
        r#"theorem buffer_after_allocate_error
          (a : Auth) (e : Type) (r : Type) (capacity : Int)
          (body : BufferHandle -> HostIO a (ResourceBodyResult e r))
          (allocate_error : ResourceError)
          : Equal (HostIO a (Result ResourceError (ResourceBracketResult e r)))
            (private_with_buffer_after_allocate a e r capacity body
              (Err ResourceError (Resource ResourceKind.Buffer) allocate_error))
            (Ret (Coproduct (FSOp a) AmbientOp)
              (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp)
              (Result ResourceError (ResourceBracketResult e r))
              (Err ResourceError (ResourceBracketResult e r) allocate_error)) = Refl"#,
    )
    .map_err(|e| ElabError::Internal(format!("prelude buffer_after_allocate_error failed: {e}")))?;
    elab.elaborate_decl(
        r#"theorem buffer_after_allocate_success
          (a : Auth) (e : Type) (r : Type) (capacity : Int)
          (body : BufferHandle -> HostIO a (ResourceBodyResult e r))
          (resource : Resource ResourceKind.Buffer)
          : Equal (HostIO a (Result ResourceError (ResourceBracketResult e r)))
            (private_with_buffer_after_allocate a e r capacity body
              (Ok ResourceError (Resource ResourceKind.Buffer) resource))
            (bind (Coproduct (FSOp a) AmbientOp)
              (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp)
              (ResourceBodyResult e r) (Result ResourceError (ResourceBracketResult e r))
              (body (PrivateBufferHandle resource capacity))
              (release_if_live a ResourceError e r ResourceKind.Buffer resource)) = Refl"#,
    )
    .map_err(|e| {
        ElabError::Internal(format!("prelude buffer_after_allocate_success failed: {e}"))
    })?;
    elab.elaborate_decl(
        r#"theorem mapping_with_anonymous_acquire
          (a : Auth) (e : Type) (r : Type)
          (length : Int) (protection : MappingProt)
          (body : MappingHandle -> HostIO a (ResourceBodyResult e r))
          : Equal (HostIO a (Result ResourceError (ResourceBracketResult e r)))
            (withMapping a e r (Anonymous length) protection body)
            (Vis (Coproduct (FSOp a) AmbientOp)
              (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp)
              (Result ResourceError (ResourceBracketResult e r))
              (InL (FSOp a) AmbientOp
                (PrivateMappingAllocate a length protection))
              (private_with_mapping_after_allocate a e r length body)) =
          resource_refl (HostIO a (Result ResourceError (ResourceBracketResult e r)))
            (withMapping a e r (Anonymous length) protection body)"#,
    )
    .map_err(|e| {
        ElabError::Internal(format!(
            "prelude mapping_with_anonymous_acquire failed: {e}"
        ))
    })?;
    elab.elaborate_decl(
        r#"theorem mapping_with_file_acquire
          (a : Auth) (e : Type) (r : Type)
          (file : Resource ResourceKind.FsHandle) (length : Int)
          (protection : MappingProt)
          (body : MappingHandle -> HostIO a (ResourceBodyResult e r))
          : Equal (HostIO a (Result ResourceError (ResourceBracketResult e r)))
            (withMapping a e r (FileBacked file length) protection body)
            (Vis (Coproduct (FSOp a) AmbientOp)
              (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp)
              (Result ResourceError (ResourceBracketResult e r))
              (InL (FSOp a) AmbientOp
                (PrivateMappingAcquireFile a file length protection))
              (private_with_mapping_after_allocate a e r length body)) =
          resource_refl (HostIO a (Result ResourceError (ResourceBracketResult e r)))
            (withMapping a e r (FileBacked file length) protection body)"#,
    )
    .map_err(|e| ElabError::Internal(format!("prelude mapping_with_file_acquire failed: {e}")))?;
    elab.elaborate_decl(
        r#"theorem mapping_after_allocate_error
          (a : Auth) (e : Type) (r : Type) (length : Int)
          (body : MappingHandle -> HostIO a (ResourceBodyResult e r))
          (allocate_error : ResourceError)
          : Equal (HostIO a (Result ResourceError (ResourceBracketResult e r)))
            (private_with_mapping_after_allocate a e r length body
              (Err ResourceError (Resource ResourceKind.Mapping) allocate_error))
            (Ret (Coproduct (FSOp a) AmbientOp)
              (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp)
              (Result ResourceError (ResourceBracketResult e r))
              (Err ResourceError (ResourceBracketResult e r) allocate_error)) = Refl"#,
    )
    .map_err(|e| {
        ElabError::Internal(format!("prelude mapping_after_allocate_error failed: {e}"))
    })?;
    elab.elaborate_decl(
        r#"theorem mapping_after_allocate_success
          (a : Auth) (e : Type) (r : Type) (length : Int)
          (body : MappingHandle -> HostIO a (ResourceBodyResult e r))
          (resource : Resource ResourceKind.Mapping)
          : Equal (HostIO a (Result ResourceError (ResourceBracketResult e r)))
            (private_with_mapping_after_allocate a e r length body
              (Ok ResourceError (Resource ResourceKind.Mapping) resource))
            (bind (Coproduct (FSOp a) AmbientOp)
              (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp)
              (ResourceBodyResult e r) (Result ResourceError (ResourceBracketResult e r))
              (body (PrivateMappingHandle resource (MkMappingExtent length)))
              (release_if_live a ResourceError e r ResourceKind.Mapping resource)) = Refl"#,
    )
    .map_err(|e| {
        ElabError::Internal(format!(
            "prelude mapping_after_allocate_success failed: {e}"
        ))
    })?;
    elab.elaborate_decl(
        r#"fn private_resource_release_result
          (a : Auth) (o : Type) (e : Type) (r : Type)
          (body_result : ResourceBodyResult e r)
          (settled : Result ResourceError Unit)
          : HostIO a (Result o (ResourceBracketResult e r)) =
          Ret (Coproduct (FSOp a) AmbientOp)
            (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp)
            (Result o (ResourceBracketResult e r))
            (resource_settle_result_for o e r body_result settled)"#,
    )
    .map_err(|e| {
        ElabError::Internal(format!(
            "prelude private_resource_release_result failed: {e}"
        ))
    })?;
    elab.elaborate_decl(
        r#"theorem resource_release_settles
          (a : Auth) (o : Type) (e : Type) (r : Type)
          (kind : ResourceKind) (resource : Resource kind)
          (body_result : ResourceBodyResult e r)
          : Equal (HostIO a (Result o (ResourceBracketResult e r)))
            (release_if_live a o e r kind resource body_result)
            (Vis (Coproduct (FSOp a) AmbientOp)
              (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp)
              (Result o (ResourceBracketResult e r))
              (InL (FSOp a) AmbientOp (PrivateBracketRelease a kind resource))
              (private_resource_release_result a o e r body_result)) =
          resource_refl (HostIO a (Result o (ResourceBracketResult e r)))
            (release_if_live a o e r kind resource body_result)"#,
    )
    .map_err(|e| ElabError::Internal(format!("prelude resource_release_settles failed: {e}")))?;
    Ok(())
}

// Registration stages hand checked identities to the final driver record.
// Identities hidden from the public name map cannot be recovered afterward.
struct PreludeResourceSeed {
    auth_t: Term,
    bytes_t: Term,
    create_policy_t: Term,
    bool_t: Term,
    int_t: Term,
    cap_id: GlobalId,
    resource_kind_id: GlobalId,
    fs_handle_id: GlobalId,
    resource_id: GlobalId,
    px10_kind_ids: [GlobalId; 4],
    px10_exit_ids: [GlobalId; 2],
    px11_kind_ids: [GlobalId; 3],
    private_resource_trace_identity_id: GlobalId,
    resource_host_io_id: GlobalId,
    closed_id: GlobalId,
    malformed_resource_id: GlobalId,
    right_not_held_id: GlobalId,
    release_failed_id: GlobalId,
}

struct PreludeBufferIds {
    private_buffer_span_id: GlobalId,
    private_transfer_count_id: GlobalId,
    private_buffer_handle_id: GlobalId,
    buffer_handle_resource_id: GlobalId,
    buffer_handle_capacity_id: GlobalId,
}

struct PreludeOperationIds {
    private_fs_open_id: GlobalId,
    private_fs_open_directory_id: GlobalId,
    private_fs_read_directory_batch_id: GlobalId,
    private_fs_set_length_id: GlobalId,
    private_fs_sync_id: GlobalId,
    private_fs_open_standard_stream_id: GlobalId,
    private_fs_enter_directory_id: GlobalId,
    private_directory_grant_id: GlobalId,
    private_fs_handle_metadata_id: GlobalId,
    private_resource_release_id: GlobalId,
    private_bracket_release_id: GlobalId,
    private_buffer_allocate_id: GlobalId,
    private_fs_read_at_id: GlobalId,
    private_fs_write_at_id: GlobalId,
    private_fs_read_next_id: GlobalId,
    private_fs_write_next_id: GlobalId,
    private_buffer_freeze_id: GlobalId,
    private_buffer_thaw_id: GlobalId,
    private_mapping_allocate_id: GlobalId,
    private_mapping_read_view_id: GlobalId,
    private_mapping_write_view_id: GlobalId,
    private_mapping_acquire_file_id: GlobalId,
    px10_op_ids: [GlobalId; 10],
    px11_op_ids: [GlobalId; 14],
    resolve_op_id: GlobalId,
    system_op_ids: [GlobalId; 7],
    px12_op_ids: [GlobalId; 5],
    px12_counter_op_ids: [GlobalId; 3],
    px12_timer_op_ids: [GlobalId; 4],
    px12_signal_op_ids: [GlobalId; 2],
    px12_nonblocking_op_ids: [GlobalId; 5],
}

struct PreludeResourceIds {
    auth_t: Term,
    cap_id: GlobalId,
    private_fs_open_id: GlobalId,
    private_fs_open_directory_id: GlobalId,
    private_fs_read_directory_batch_id: GlobalId,
    private_fs_set_length_id: GlobalId,
    private_fs_sync_id: GlobalId,
    private_fs_open_standard_stream_id: GlobalId,
    private_fs_enter_directory_id: GlobalId,
    private_directory_grant_id: GlobalId,
    private_fs_handle_metadata_id: GlobalId,
    private_buffer_allocate_id: GlobalId,
    private_fs_read_at_id: GlobalId,
    private_fs_write_at_id: GlobalId,
    private_fs_read_next_id: GlobalId,
    private_fs_write_next_id: GlobalId,
    private_buffer_freeze_id: GlobalId,
    private_buffer_thaw_id: GlobalId,
    private_mapping_allocate_id: GlobalId,
    private_mapping_read_view_id: GlobalId,
    private_mapping_write_view_id: GlobalId,
    private_mapping_acquire_file_id: GlobalId,
    px10_op_ids: [GlobalId; 10],
    px11_op_ids: [GlobalId; 14],
    resolve_op_id: GlobalId,
    system_op_ids: [GlobalId; 7],
    px12_kind_ids: [GlobalId; 4],
    px12_signal_ids: [GlobalId; 5],
    px12_signal_type_id: GlobalId,
    px12_interest_ids: [GlobalId; 4],
    px12_mode_ids: [GlobalId; 3],
    px12_event_ids: [GlobalId; 2],
    px12_outcome_ids: [GlobalId; 2],
    px12_nonblocking_ids: [GlobalId; 2],
    px12_op_ids: [GlobalId; 5],
    px12_counter_op_ids: [GlobalId; 3],
    px12_timer_op_ids: [GlobalId; 4],
    px12_signal_op_ids: [GlobalId; 2],
    px12_nonblocking_op_ids: [GlobalId; 5],
    px10_kind_ids: [GlobalId; 4],
    px10_exit_ids: [GlobalId; 2],
    px11_kind_ids: [GlobalId; 3],
    px11_address_ids: [GlobalId; 3],
    px11_target_ids: [GlobalId; 2],
    px11_how_ids: [GlobalId; 3],
    px11_datagram_ids: [GlobalId; 4],
    px11_option_ids: [GlobalId; 2],
    private_buffer_handle_id: GlobalId,
    buffer_handle_resource_id: GlobalId,
    buffer_handle_capacity_id: GlobalId,
    private_buffer_span_id: GlobalId,
    private_transfer_count_id: GlobalId,
    private_resource_release_id: GlobalId,
    private_bracket_release_id: GlobalId,
    private_resource_trace_identity_id: GlobalId,
    fs_handle_id: GlobalId,
    resource_id: GlobalId,
    resource_host_io_id: GlobalId,
    closed_id: GlobalId,
    malformed_resource_id: GlobalId,
    right_not_held_id: GlobalId,
    release_failed_id: GlobalId,
}

#[inline(never)]
fn prelude_registered_id(elab: &ElabEnv, name: &str) -> Result<GlobalId, ElabError> {
    elab.globals
        .get(name)
        .copied()
        .ok_or_else(|| ElabError::Internal(format!("prelude: '{}' not registered", name)))
}

#[inline(never)]
fn register_prelude_inductives(elab: &mut ElabEnv) -> Result<(), ElabError> {
    // ── Inductives (landed `data` machinery, `34 §1`) ──────────────────────
    // `Nat` is the Peano inductive (replaces the placeholder postulate Nat).
    elab.elaborate_decl("data Nat = Zero | Suc Nat")
        .map_err(|e| ElabError::Internal(format!("prelude Nat failed: {}", e)))?;
    elab.elaborate_decl("data List a = Nil | Cons a (List a)")
        .map_err(|e| ElabError::Internal(format!("prelude List failed: {}", e)))?;
    elab.elaborate_decl("data Option a = None | Some a")
        .map_err(|e| ElabError::Internal(format!("prelude Option failed: {}", e)))?;
    elab.elaborate_decl("data Result e a = Err e | Ok a")
        .map_err(|e| ElabError::Internal(format!("prelude Result failed: {}", e)))?;
    elab.elaborate_decl("data Utf8Error = InvalidUtf8")
        .map_err(|e| ElabError::Internal(format!("prelude Utf8Error failed: {}", e)))?;
    elab.elaborate_decl("data Prod a b = MkProd a b")
        .map_err(|e| ElabError::Internal(format!("prelude Prod failed: {}", e)))?;

    // `List` combinators (`37 §9`, WS-L). The `zip` declaration elaborates
    // against a real `ElabEnv`. `sort` and `unfoldUpTo` stay test-local:
    // `sort`'s `is_sorted ∧ Perm` obligation would add an undischarged
    // postulate, and `unfoldUpTo` is the no-coinduction infinitude idiom.
    //
    // LANG-PRELUDE-COMBINATOR-BLOCK-DELTA D2: bracket the declarations
    // between here and the matching `combinator_trusted_after` snapshot
    // below with the `conversions.rs:303/364` before/after delta idiom.
    // Unlike an env-level differential (impossible: `ElabEnv::new()` has no
    // "before" env), this is a block-level bracket, which does have one.
    // The expected delta is stated independently -- everything bracketed
    // here contributes nothing to the trusted base -- not read back from
    // `trusted_base()` itself.
    //
    // LANG-REFINED-FALLBACK-COLDNESS-CLAIM D6: the bracket's population is
    // POSITIONAL, not nominal -- it covers whatever `elaborate_decl` calls
    // lie between this snapshot and the matching one below, today only zip.
    // Inserting a declaration between the two snapshots silently enrols it
    // in the delta check; moving one outside drops it.
    let combinator_trusted_before: std::collections::BTreeSet<GlobalId> =
        elab.env.trusted_base().into_iter().collect();
    elab.elaborate_decl(
        "fn zip (a b : Type) (xs : List a) (ys : List b) : List (Prod a b) = \
         match xs { Nil |-> Nil (Prod a b) ; Cons h t |-> match ys { Nil |-> Nil (Prod a b) ; Cons k u |-> Cons (Prod a b) (MkProd a b h k) (zip a b t u) } }",
    )
    .map_err(|e| ElabError::Internal(format!("prelude zip failed: {}", e)))?;
    let combinator_trusted_after: std::collections::BTreeSet<GlobalId> =
        elab.env.trusted_base().into_iter().collect();
    let combinator_actual_delta: std::collections::BTreeSet<GlobalId> = combinator_trusted_after
        .difference(&combinator_trusted_before)
        .copied()
        .collect();
    let combinator_expected_delta: std::collections::BTreeSet<GlobalId> =
        std::collections::BTreeSet::new();
    if combinator_actual_delta != combinator_expected_delta {
        // LANG-STACK-ARC-EVIDENCE-USABILITY D1: name the offending
        // declaration(s) rather than reporting a bare, unnamed `GlobalId`.
        // `elab.globals` maps name -> id, so recovering a name for a given id
        // is an INVERSE scan, not an index -- cheap at this size (this guard
        // fires at most once per `ElabEnv::new()`, over a map with a few
        // hundred entries). If no name resolves (the growing declaration
        // never went through `elab.globals.insert`), say `<unnamed>` and
        // still print the bare id -- a diagnostic that can fail to render is
        // worse than the bare id it replaces.
        let names = crate::names_by_id(&elab.globals);
        let offenders: Vec<String> = combinator_actual_delta
            .iter()
            .map(|id| match names.get(id) {
                Some(name) => format!("{name} ({id:?})"),
                None => format!("<unnamed> ({id:?})"),
            })
            .collect();
        return Err(ElabError::Internal(format!(
            "prelude declarations bracketed between combinator_trusted_before \
             and combinator_trusted_after (LANG-PRELUDE-COMBINATOR-BLOCK-DELTA \
             D2) must contribute nothing to the trusted base: expected \
             {combinator_expected_delta:?}, got {offenders:?}"
        )));
    }

    // VAL1-surface inductives — declared before `lookup` closure to avoid
    // conflicting borrows (elaborate_decl needs &mut elab).
    elab.elaborate_decl("data Unit = MkUnit")
        .map_err(|e| ElabError::Internal(format!("prelude Unit failed: {}", e)))?;
    elab.elaborate_decl("data Stream = Stdin | Stdout | Stderr")
        .map_err(|e| ElabError::Internal(format!("prelude Stream failed: {}", e)))?;
    elab.elaborate_decl(
        "data ConsoleOp = Read Stream Int | Write Stream Bytes | Flush Stream | IsTerminal Stream",
    )
    .map_err(|e| ElabError::Internal(format!("prelude ConsoleOp failed: {}", e)))?;
    elab.elaborate_decl("data Instant = MkInstant Int")
        .map_err(|e| ElabError::Internal(format!("prelude Instant failed: {}", e)))?;
    elab.elaborate_decl("data MonotonicInstant = MkMonotonicInstant Int")
        .map_err(|e| ElabError::Internal(format!("prelude MonotonicInstant failed: {}", e)))?;
    elab.elaborate_decl("data Deadline = MkDeadline MonotonicInstant")
        .map_err(|e| ElabError::Internal(format!("prelude Deadline failed: {}", e)))?;
    elab.elaborate_decl("data ClockOp = WallNow | MonotonicNow | SleepUntil Deadline")
        .map_err(|e| ElabError::Internal(format!("prelude ClockOp failed: {}", e)))?;
    elab.elaborate_decl("data EntropyOp = RandomBytes Int")
        .map_err(|e| ElabError::Internal(format!("prelude EntropyOp failed: {}", e)))?;
    elab.elaborate_decl("data ReadResult = Chunk Bytes | Eof")
        .map_err(|e| ElabError::Internal(format!("prelude ReadResult failed: {}", e)))?;
    elab.elaborate_decl(
        "data IOError = NotFound | PermissionDenied | CapabilityDenied | BrokenPipe | Interrupted | AlreadyExists | InvalidInput | IsDirectory | NotDirectory | NotEmpty | Unsupported | Revoked | Other Int",
    )
    .map_err(|e| ElabError::Internal(format!("prelude IOError failed: {}", e)))?;
    elab.elaborate_decl(
        "data FileOperation = OpReadFile | OpWriteFile | OpAppendFile | OpMetadata | OpReadDirectory | OpCreateDirectory | OpRemoveFile | OpRemoveDirectory | OpRename | OpChangeMode | OpReadLink | OpCreateSymbolicLink | OpCreateHardLink | OpSetTimes | OpChangeOwner",
    )
    .map_err(|e| ElabError::Internal(format!("prelude FileOperation failed: {}", e)))?;
    elab.elaborate_decl("data FileError = MkFileError FileOperation (Option Bytes) IOError")
        .map_err(|e| ElabError::Internal(format!("prelude FileError failed: {}", e)))?;
    elab.elaborate_decl("data FileKind = KFile | KDirectory | KSymlink | KOther | KFifo | KSocket | KBlockDevice | KCharDevice")
        .map_err(|e| ElabError::Internal(format!("prelude FileKind failed: {}", e)))?;
    elab.elaborate_decl("data FileMetadata = MkFileMetadata Int FileKind (Option Int) (Option Int) Int Int (Option Int) (Option Instant) (Option Instant) (Option Instant) (Option Instant) (Option Int) (Option Int) (Option Int) Int (Option Int) (Option Int)")
        .map_err(|e| ElabError::Internal(format!("prelude FileMetadata failed: {}", e)))?;
    elab.elaborate_decl("data DirEntry = MkDirEntry Bytes FileKind")
        .map_err(|e| ElabError::Internal(format!("prelude DirEntry failed: {}", e)))?;
    elab.elaborate_decl("data CreatePolicy = CreateNew | CreateOrTruncate | CreateOrKeep | CreateNewPrivate")
        .map_err(|e| ElabError::Internal(format!("prelude CreatePolicy failed: {}", e)))?;
    elab.elaborate_decl("data FileTime = Unchanged | Now | At Instant")
        .map_err(|e| ElabError::Internal(format!("prelude FileTime failed: {}", e)))?;

    // `ITree (E:Type) (Resp:E->Type) (R:Type)` — the LIFTED, effect-generic
    // interaction tree (State-effect-build, VAL2 #10 / OQ-C·C2, `36 §4.5.6`).
    // Dependent-response `Vis` (`Resp op`, non-`Unit` for `State.Get`) can't be
    // expressed by the surface `data` parser (no ctor arg may depend on an
    // earlier arg's VALUE) — built directly via `declare_inductive`
    // (`effects::state::declare_itree`), a real kernel inductive re-checked
    // exactly like any surface `data` (AC1: `ken-kernel` untouched, no new
    // `Term`/`Decl` variant — `crate::effects::state`'s module doc explains
    // why hand-building here is SAFER than reopening `compile_match_matrix`).
    // Replaces the earlier Console-hardwired 1-param `ITree r = Ret r | Vis
    // ConsoleOp (Unit -> ITree r)` — Console now uses the general encoding
    // below, and the host driver handles the resulting algebra directly.
    let (itree_id, ret_id, vis_id) =
        crate::effects::state::declare_itree(&mut elab.env).map_err(ElabError::Internal)?;
    elab.globals.insert("ITree".to_string(), itree_id);
    elab.globals.insert("Ret".to_string(), ret_id);
    elab.globals.insert("Vis".to_string(), vis_id);
    Ok(())
}

#[inline(never)]
fn register_prelude_state(elab: &mut ElabEnv, unit_id: GlobalId, mkunit_id: GlobalId, itree_id: GlobalId, ret_id: GlobalId, vis_id: GlobalId) -> Result<(GlobalId, GlobalId, GlobalId, GlobalId, GlobalId, GlobalId, GlobalId, GlobalId, GlobalId, GlobalId, GlobalId, GlobalId, GlobalId, GlobalId), ElabError> {
    // ── `[State s]` direct effect surface (VAL2 #10 / OQ-C·C2, `36 §4.5`) ──
    // Every definition below is a real kernel `Decl::Inductive`/`Decl::Def`
    // (`declare_inductive`/`declare_def`, kernel-rechecked) — never a
    // `declare_primitive`/`declare_postulate` — hand-built in
    // `effects::state` for the same reason `ITree` itself is (dependent
    // ctor-arg/motive shapes the surface `data`/`match` machinery can't
    // express yet). See that module's doc comment for the full rationale.
    use crate::effects::state as state_eff;
    let (state_op_id, get_id, put_id) =
        state_eff::declare_state_op(&mut elab.env).map_err(ElabError::Internal)?;
    elab.globals.insert("StateOp".to_string(), state_op_id);
    elab.globals.insert("Get".to_string(), get_id);
    elab.globals.insert("Put".to_string(), put_id);

    let (coproduct_id, inl_id, inr_id) =
        state_eff::declare_coproduct(&mut elab.env).map_err(ElabError::Internal)?;
    elab.globals.insert("Coproduct".to_string(), coproduct_id);
    elab.globals.insert("InL".to_string(), inl_id);
    elab.globals.insert("InR".to_string(), inr_id);

    let resp_state_id = state_eff::declare_resp_state(&mut elab.env, state_op_id, unit_id)
        .map_err(ElabError::Internal)?;
    elab.globals.insert("resp_state".to_string(), resp_state_id);

    let resp_coproduct_id = state_eff::declare_resp_coproduct(&mut elab.env, coproduct_id)
        .map_err(ElabError::Internal)?;
    elab.globals
        .insert("resp_coproduct".to_string(), resp_coproduct_id);

    let bind_id =
        state_eff::declare_bind(&mut elab.env, itree_id, vis_id).map_err(ElabError::Internal)?;
    elab.numeric_env.install_effect_sequencing_ids(itree_id, ret_id, bind_id);
    elab.globals.insert("bind".to_string(), bind_id);

    // 36 §4.3: the fold and its cut rule, internal identities with no source name.
    let all_ret_id =
        state_eff::declare_all_ret(&mut elab.env, itree_id).map_err(ElabError::Internal)?;
    let all_ret_bind_id = state_eff::declare_all_ret_bind(
        &mut elab.env, itree_id, ret_id, vis_id, bind_id, all_ret_id,
    )
    .map_err(ElabError::Internal)?;
    elab.numeric_env.install_all_ret_ids(all_ret_id, all_ret_bind_id);

    let run_state_id = state_eff::declare_run_state(
        &mut elab.env,
        itree_id,
        ret_id,
        vis_id,
        state_op_id,
        get_id,
        put_id,
        coproduct_id,
        inl_id,
        inr_id,
        resp_state_id,
        resp_coproduct_id,
        unit_id,
        mkunit_id,
    )
    .map_err(ElabError::Internal)?;
    elab.globals.insert("run_state".to_string(), run_state_id);

    let get_fn_id = state_eff::declare_get(
        &mut elab.env,
        itree_id,
        ret_id,
        vis_id,
        state_op_id,
        get_id,
        coproduct_id,
        inl_id,
        resp_coproduct_id,
        resp_state_id,
        unit_id,
    )
    .map_err(ElabError::Internal)?;
    elab.globals.insert("state_get".to_string(), get_fn_id);

    let put_fn_id = state_eff::declare_put(
        &mut elab.env,
        itree_id,
        ret_id,
        vis_id,
        state_op_id,
        put_id,
        coproduct_id,
        inl_id,
        resp_coproduct_id,
        resp_state_id,
        unit_id,
        mkunit_id,
    )
    .map_err(ElabError::Internal)?;
    elab.globals.insert("state_put".to_string(), put_fn_id);

    // `inject_l`/`inject_r` — the general coproduct injection morphism
    // (`effect-composition` D2, doc §D2.1): the un-specialized form of
    // `get`/`put`'s hand-baked `InL` (`state.rs::declare_get`/`declare_put`
    // stay unchanged — State's tagging is *subsumed*, not forked, §D2.5).
    let inject_l_id = state_eff::declare_inject_l(
        &mut elab.env,
        itree_id,
        ret_id,
        vis_id,
        coproduct_id,
        resp_coproduct_id,
        inl_id,
    )
    .map_err(ElabError::Internal)?;
    elab.globals.insert("inject_l".to_string(), inject_l_id);

    let inject_r_id = state_eff::declare_inject_r(
        &mut elab.env,
        itree_id,
        ret_id,
        vis_id,
        coproduct_id,
        resp_coproduct_id,
        inr_id,
    )
    .map_err(ElabError::Internal)?;
    elab.globals.insert("inject_r".to_string(), inject_r_id);
    Ok((state_op_id, get_id, put_id, coproduct_id, inl_id, inr_id, resp_state_id, resp_coproduct_id, bind_id, run_state_id, get_fn_id, put_fn_id, inject_l_id, inject_r_id))
}

#[inline(never)]
fn register_prelude_pairs(elab: &mut ElabEnv, type0: &Term) -> Result<(), ElabError> {
    // `Pair : Type -> Type -> Type` — the non-dependent Sigma pair,
    // `k × v` (`52-map.md §4`, `13 §3`): "the Σ-pair... distinct from the
    // inductive `Prod`". Built exactly like `And`'s `Σ(_:A).B` above — the
    // kernel Sigma/Pair/Proj1/Proj2 formers are already landed
    // (`ken-kernel/src/term.rs`); only the concrete `×` INFIX surface
    // spelling is missing, which `52-map.md §4`'s own hedge tags `(oracle)`
    // ("any still-open surface-syntax token is tagged `(oracle)`") — the
    // mechanism (Sigma) is landed, so this is a named-application spelling
    // of it, not a new kernel feature or a workaround. `mk_pair`/`pair_fst`/
    // `pair_snd` are the corresponding intro/elim helpers (no surface `.1`/
    // `.2` projection exists for a bare Sigma — that syntax is reserved for
    // class-dictionary records only, `elab.rs::infer_proj`).
    let pair_ty_ty = Term::pi(type0.clone(), Term::pi(type0.clone(), type0.clone()));
    let pair_ty_body = Term::lam(
        type0.clone(),
        Term::lam(
            type0.clone(),
            Term::sigma(Term::var(1), weaken(&Term::var(0), 1)),
        ),
    );
    let pair_ty_id = declare_def(&mut elab.env, vec![], pair_ty_ty, pair_ty_body)
        .map_err(|e| ElabError::Internal(format!("prelude Pair failed: {}", e)))?;
    elab.globals.insert("Pair".to_string(), pair_ty_id);

    // `mk_pair : (a:Type) -> (b:Type) -> a -> b -> Pair a b`.
    let pair_app_at_len2 = Term::app(
        Term::app(Term::const_(pair_ty_id, vec![]), Term::var(1)),
        Term::var(0),
    );
    let pair_app_at_len4 = Term::app(
        Term::app(Term::const_(pair_ty_id, vec![]), Term::var(3)),
        Term::var(2),
    );
    let mkpair_ty = Term::pi(
        type0.clone(),
        Term::pi(
            type0.clone(),
            Term::pi(Term::var(1), Term::pi(Term::var(1), pair_app_at_len4)),
        ),
    );
    let mkpair_body = Term::lam(
        type0.clone(),
        Term::lam(
            type0.clone(),
            Term::lam(
                Term::var(1),
                Term::lam(Term::var(1), Term::pair(Term::var(1), Term::var(0))),
            ),
        ),
    );
    let mkpair_id = declare_def(&mut elab.env, vec![], mkpair_ty, mkpair_body)
        .map_err(|e| ElabError::Internal(format!("prelude mk_pair failed: {}", e)))?;
    elab.globals.insert("mk_pair".to_string(), mkpair_id);

    // `pair_fst : (a:Type) -> (b:Type) -> Pair a b -> a`.
    let fst_ty = Term::pi(
        type0.clone(),
        Term::pi(
            type0.clone(),
            Term::pi(pair_app_at_len2.clone(), Term::var(2)),
        ),
    );
    let fst_body = Term::lam(
        type0.clone(),
        Term::lam(
            type0.clone(),
            Term::lam(pair_app_at_len2.clone(), Term::proj1(Term::var(0))),
        ),
    );
    let fst_id = declare_def(&mut elab.env, vec![], fst_ty, fst_body)
        .map_err(|e| ElabError::Internal(format!("prelude pair_fst failed: {}", e)))?;
    elab.globals.insert("pair_fst".to_string(), fst_id);

    // `pair_snd : (a:Type) -> (b:Type) -> Pair a b -> b`.
    let snd_ty = Term::pi(
        type0.clone(),
        Term::pi(
            type0.clone(),
            Term::pi(pair_app_at_len2.clone(), Term::var(1)),
        ),
    );
    let snd_body = Term::lam(
        type0.clone(),
        Term::lam(
            type0.clone(),
            Term::lam(pair_app_at_len2, Term::proj2(Term::var(0))),
        ),
    );
    let snd_id = declare_def(&mut elab.env, vec![], snd_ty, snd_body)
        .map_err(|e| ElabError::Internal(format!("prelude pair_snd failed: {}", e)))?;
    elab.globals.insert("pair_snd".to_string(), snd_id);
    Ok(())
}

#[inline(never)]
fn register_prelude_propositions(elab: &mut ElabEnv, omega0: &Term, type0: &Term) -> Result<(GlobalId, GlobalId), ElabError> {
    // ── Ω constants (ES2: real definitions, demoted out of `trusted_base()`) ─
    // `Equal : Π(A:Type). Π(x:A). Π(y:A). Ω`  (the `≡`).
    // de Bruijn: Pi(Type, Pi(Var 0, Pi(Var 1, Ω₀)))  — A=Var0, x=Var0, y=Var1
    // under their binders.
    //
    // ES2: DELETE the postulate — reference the kernel's native computing
    // `Eq A t u : Ω` (`16 §2`, `term.rs::Term::Eq`) instead of assuming an
    // opaque axiom. `Equal` becomes a transparent alias
    // `λA.λx.λy. Eq A x y`, re-checked and out of `trusted_base()`, so it
    // keeps `Eq`'s computation (`refl`/`J`) rather than forfeiting it.
    let equal_ty = Term::pi(
        type0.clone(),
        Term::pi(Term::var(0), Term::pi(Term::var(1), omega0.clone())),
    );
    let equal_body = Term::lam(
        type0.clone(),
        Term::lam(
            Term::var(0),
            Term::lam(
                Term::var(1),
                Term::Eq(
                    Box::new(Term::var(2)),
                    Box::new(Term::var(1)),
                    Box::new(Term::var(0)),
                ),
            ),
        ),
    );
    let equal_id = declare_def(&mut elab.env, vec![], equal_ty, equal_body)
        .map_err(|e| ElabError::Internal(format!("prelude Equal failed: {}", e)))?;
    elab.globals.insert("Equal".to_string(), equal_id);

    // `And : Ω → Ω → Ω`  (the `∧`).
    //
    // ES2: derived Ω-connective (`16 §1.3`) — `And A B := Σ(_:A).B`, which
    // `sort_sigma` (`check.rs`) classifies at `Ω` precisely because BOTH
    // components are `Ω` (the both-Ω-keyed conjunction case; a relevant
    // first component would stay in `Type`, per the same rule).
    let and_ty = Term::pi(omega0.clone(), Term::pi(omega0.clone(), omega0.clone()));
    let and_body = Term::lam(
        omega0.clone(),
        Term::lam(
            omega0.clone(),
            Term::sigma(Term::var(1), weaken(&Term::var(0), 1)),
        ),
    );
    let and_id = declare_def(&mut elab.env, vec![], and_ty, and_body)
        .map_err(|e| ElabError::Internal(format!("prelude And failed: {}", e)))?;
    elab.globals.insert("And".to_string(), and_id);

    // `and_intro`/`and_fst`/`and_snd` -- the Sigma intro/elim helpers for `And`,
    // built EXACTLY like `Pair`/`mk_pair`/`pair_fst`/`pair_snd` below (Map-
    // build), but Omega-sorted (`omega0`, not `type0`) since `And`'s two
    // arguments are themselves PROPOSITIONS, not types. `And A B := Sigma
    // (_:A).B` is a Sigma at Omega (`sort_sigma` classifies it there because
    // both components are Omega, `16 SS1.3`) -- the surface has no pair-
    // literal/`.1`/`.2` syntax for a bare Sigma (that's reserved for class-
    // dictionary records, `elab.rs::infer_proj`), so a multi-conjunct `And`
    // proof (e.g. `map-verified-laws`' `Ordered`-preservation goal, a nested
    // `And` of `allKeys` bounds) needs a named intro/elim, not a re-
    // application of `And` itself as if it were its own constructor. Zero
    // trusted_base delta: both reduce through the already-trusted
    // `Term::Pair`/`Term::Proj1`/`Term::Proj2` (Sigma is already in
    // `trusted_base()` via `And`/`Pair` themselves).
    let and_app_at_len2 = Term::app(
        Term::app(Term::const_(and_id, vec![]), Term::var(1)),
        Term::var(0),
    );
    let and_app_at_len4 = Term::app(
        Term::app(Term::const_(and_id, vec![]), Term::var(3)),
        Term::var(2),
    );

    // `and_intro : (a:Prop) -> (b:Prop) -> a -> b -> And a b`.
    let and_intro_ty = Term::pi(
        omega0.clone(),
        Term::pi(
            omega0.clone(),
            Term::pi(Term::var(1), Term::pi(Term::var(1), and_app_at_len4)),
        ),
    );
    let and_intro_body = Term::lam(
        omega0.clone(),
        Term::lam(
            omega0.clone(),
            Term::lam(
                Term::var(1),
                Term::lam(Term::var(1), Term::pair(Term::var(1), Term::var(0))),
            ),
        ),
    );
    let and_intro_id = declare_def(&mut elab.env, vec![], and_intro_ty, and_intro_body)
        .map_err(|e| ElabError::Internal(format!("prelude and_intro failed: {}", e)))?;
    elab.globals.insert("and_intro".to_string(), and_intro_id);

    // `and_fst : (a:Prop) -> (b:Prop) -> And a b -> a`.
    let and_fst_ty = Term::pi(
        omega0.clone(),
        Term::pi(
            omega0.clone(),
            Term::pi(and_app_at_len2.clone(), Term::var(2)),
        ),
    );
    let and_fst_body = Term::lam(
        omega0.clone(),
        Term::lam(
            omega0.clone(),
            Term::lam(and_app_at_len2.clone(), Term::proj1(Term::var(0))),
        ),
    );
    let and_fst_id = declare_def(&mut elab.env, vec![], and_fst_ty, and_fst_body)
        .map_err(|e| ElabError::Internal(format!("prelude and_fst failed: {}", e)))?;
    elab.globals.insert("and_fst".to_string(), and_fst_id);

    // `and_snd : (a:Prop) -> (b:Prop) -> And a b -> b`.
    let and_snd_ty = Term::pi(
        omega0.clone(),
        Term::pi(
            omega0.clone(),
            Term::pi(and_app_at_len2.clone(), Term::var(1)),
        ),
    );
    let and_snd_body = Term::lam(
        omega0.clone(),
        Term::lam(
            omega0.clone(),
            Term::lam(and_app_at_len2, Term::proj2(Term::var(0))),
        ),
    );
    let and_snd_id = declare_def(&mut elab.env, vec![], and_snd_ty, and_snd_body)
        .map_err(|e| ElabError::Internal(format!("prelude and_snd failed: {}", e)))?;
    elab.globals.insert("and_snd".to_string(), and_snd_id);

    // `Prop` — a surface-nameable alias for `Ω₀`, so a recursive `view` can
    // carry an explicit return-type ANNOTATION landing on `Ω` (required: a
    // self-recursive declaration needs a type annotation, `declare_def`
    // can't infer one — but the surface parser has no `Ω` TOKEN at all).
    // `Prop`'s own kernel type is `Type (suc 0)` (the `Ω-Form` rule,
    // `Omega(l) : Type (suc l)`); its BODY is `Term::Omega(Zero)` literally,
    // so kernel `check`/`convert` sees `Prop ≡ Ω₀` by ordinary δ-unfolding —
    // used only as a type-position spelling, never as a value.
    let prop_id = declare_def(
        &mut elab.env,
        vec![],
        Term::ty(Level::Zero.suc()),
        omega0.clone(),
    )
    .map_err(|e| ElabError::Internal(format!("prelude Prop failed: {}", e)))?;
    elab.globals.insert("Prop".to_string(), prop_id);

    // `Proved : Top` — the kernel's prelude `Top`-introduction constant (K5,
    // `16 §1.3`), already unconditionally declared by `GlobalEnv::new()`.
    // Surfaced here so a structure-class law proof can close a goal that
    // whnf's to `Top` (K7: an operation-wrapped `IsTrue`/`Equal` goal, the
    // same slot `Refl` occupied before the operand-whnf completeness fix,
    // `51 §6`). Ordinary global reference — `Proved` infers to `Top`, so it
    // needs no dedicated check-mode arm; the `check()` fallback (infer,
    // then unify against `expected`) handles it like any other constant.
    elab.globals.insert("Proved".to_string(), elab.env.tt_id());

    // `Bottom : Ω₀` — the kernel's prelude falsity proposition (K5, `16
    // §1.3`), already unconditionally declared by `GlobalEnv::new()`, same
    // status as `Proved`/`Top` above. Surfaced here (not previously nameable —
    // only the checked-mode `absurd h` sugar could reach it) so a law's TYPE
    // ANNOTATION can spell an order-distinctness negation `P -> Bottom`
    // directly (`map-verified-laws`' `distinct key key' := And (...) (...)
    // -> Bottom`, `52-map.md §5.2` locality law) — `absurd` alone lets you
    // *eliminate* a `Bottom`-typed hypothesis but never lets a `view`
    // signature *name* the type. Zero trusted_base delta: same existing
    // prelude constant, no new declaration.
    elab.globals
        .insert("Bottom".to_string(), elab.env.bottom_id());

    // `Top : Ω₀` — surface the kernel's existing truth proposition alongside
    // `Bottom`. Its sole inhabitant is the surface spelling `Proved` above.
    elab.globals.insert("Top".to_string(), elab.env.top_id());

    // `Not : Ω → Ω` (`¬A := A → Bottom`) — the surface has no EXPRESSION-
    // position `->` (only a `view`'s TYPE-annotation position parses the
    // Pi-sugar; `parse_expr` lacks it entirely, confirmed empirically), so
    // a Prop-returning `view` BODY cannot spell `A -> Bottom` directly as a
    // VALUE (e.g. `NoDup`'s per-entry negation predicate passed to
    // `allInList`, `map-verified-laws` law 5, `54 §4`). Built exactly like
    // `And`'s `Σ(_:A).B` above, using the already-trusted `Term::Pi` and
    // the existing `Bottom` constant. Zero `trusted_base` delta: ordinary
    // Pi-formation + the pre-existing `Bottom`, no new kernel primitive.
    let bottom_const = Term::const_(elab.env.bottom_id(), vec![]);
    let not_ty = Term::pi(omega0.clone(), omega0.clone());
    let not_body = Term::lam(
        omega0.clone(),
        Term::pi(Term::var(0), weaken(&bottom_const, 1)),
    );
    let not_id = declare_def(&mut elab.env, vec![], not_ty, not_body)
        .map_err(|e| ElabError::Internal(format!("prelude Not failed: {}", e)))?;
    elab.globals.insert("Not".to_string(), not_id);

    register_prelude_pairs(elab, type0)?;

    Ok((equal_id, and_id))
}

#[inline(never)]
fn register_prelude_decisions(elab: &mut ElabEnv, omega0: &Term, type0: &Term, unit_id: GlobalId, list_id: GlobalId, cons_id: GlobalId) -> Result<(crate::decimal_char::DecimalCharEnv, GlobalId, GlobalId, GlobalId), ElabError> {
    // `Decimal`/`Char` DEMOTE→derived (`18a §5.6`/`§5.9`, Phase-2 tranche #2).
    // Must run here: after `Equal`/`And`/`Prop`/`Proved` (needed by `IsTrue`),
    // before the L3a String-ops registration below (needs `Char` in
    // `elab.globals`).
    let decimal_char_env = crate::decimal_char::register_decimal_char(elab)
        .map_err(|e| ElabError::Internal(format!("Decimal/Char demote failed: {}", e)))?;
    ken_kernel::check::register_checked_char_carrier(&mut elab.env, decimal_char_env.char_id)
        .map_err(|e| ElabError::Internal(format!("literal Char carrier failed: {e}")))?;
    ken_kernel::check::register_unit_type(&mut elab.env, unit_id)
        .map_err(|e| ElabError::Internal(format!("prelude Unit registration failed: {e:?}")))?;

    // `IntN<->Int` conversion floor + `checked_*`/`saturating_*` DEMOTE
    // (`18a §5.7`, Phase-2 tranche #4). Needs the 8 `IntN`/`UIntN` type ids
    // (from `register_numeric_env`, already run) and `Option`/`Some`/`None`
    // (declared above, before this function's `lookup` closure).
    crate::conversions::register_conversions(elab)
        .map_err(|e| ElabError::Internal(format!("IntN<->Int conversions failed: {}", e)))?;

    // `is_sorted : Π(a:Type). (a → a → Bool) → List a → Ω` (ES2-remainder,
    // `37 §6`: the explicit-comparator form, `Ord`-class deferred).
    //
    // `is_sorted leq Nil = ⊤`, `is_sorted leq (x::Nil) = ⊤`,
    // `is_sorted leq (x::y::r) = IsTrue (leq x y) ∧ is_sorted leq (y::r)`, with
    // `IsTrue (leq x y) := Eq Bool (leq x y) True` (the `Equal`/kernel-`Eq`
    // alias already landed by ES2) and `∧` the already-demoted `And`. `⊤` is
    // spelled `Top`, surfaced above from the kernel's existing truth constant.
    let list_a = |a: Term| Term::app(Term::indformer(list_id, vec![]), a);
    let _ = &list_a; // still used below for Perm's raw-term construction
    elab.elaborate_decl(
        "fn is_sorted (a : Type) (leq : a -> a -> Bool) (xs : List a) : Prop = \
         match xs { \
           Nil |-> Top ; \
           Cons x xs2 |-> match xs2 { \
             Nil |-> Top ; \
             Cons y r |-> And (Equal Bool (leq x y) True) (is_sorted a leq xs2) \
           } \
         }",
    )
    .map_err(|e| ElabError::Internal(format!("prelude is_sorted failed: {}", e)))?;
    let issorted_id = elab
        .globals
        .get("is_sorted")
        .copied()
        .ok_or_else(|| ElabError::Internal("prelude: 'is_sorted' not registered".into()))?;

    // `Perm : Π(A:Type). List A → List A → Ω`  (comparator-free, `37 §6`
    // ES2-remainder ruling `evt_3cn9v6em54yej`, closing ES1's "spec picks
    // one" fork in favor of truncation over count-equality — count-equality
    // needs `DecEq a` to `count`, which this ruling explicitly defers).
    //
    // `Perm xs ys := ‖Perm_rel xs ys‖` — `Perm_rel` (`refl`/`swap`/`trans`/
    // `cons`) is proof-RELEVANT (a proof records *which* permutation), so it
    // lands in `Type`, not `Ω` directly (`16 §1.3` forbids a proof-relevant
    // `Type → Ω`, the relevance leak that would admit `Bool` and collapse
    // `true ≡ false`); propositional truncation (`Term::Trunc`) is the
    // `Ω`-safe bridge. `Perm_rel` is a genuinely INDEXED family — the
    // surface `data` declaration machinery (`data.rs::elab_data_decl`)
    // always builds NON-indexed families (indices/target_indices hardcoded
    // to `vec![]`, the AC5-deferred limitation noted in `l2_acceptance.rs`)
    // — so `Perm_rel` is built directly against the kernel's own
    // `declare_inductive`/`InductiveSpec` (which DOES support indices; only
    // the elaborator's surface convenience wrapper doesn't expose them),
    // exactly the technique `data.rs` itself uses internally, one level
    // lower. `Perm_rel`'s constructors are pure internal plumbing (never
    // pattern-matched by user code in this WP's scope) so they are not
    // registered in `elab.globals`.
    let perm_ty = Term::pi(
        type0.clone(),
        Term::pi(
            list_a(Term::var(0)),
            Term::pi(list_a(Term::var(1)), omega0.clone()),
        ),
    );
    let cons_app = |a: Term, h: Term, t: Term| -> Term {
        Term::app(
            Term::app(
                Term::app(
                    Term::Constructor {
                        id: cons_id,
                        level_args: vec![],
                    },
                    a,
                ),
                h,
            ),
            t,
        )
    };
    let perm_rel_id = ken_kernel::declare_inductive(&mut elab.env, |perm_rel_id| {
        let perm_rel_at = |a: Term, xs: Term, ys: Term| -> Term {
            Term::app(
                Term::app(Term::app(Term::indformer(perm_rel_id, vec![]), a), xs),
                ys,
            )
        };
        ken_kernel::InductiveSpec {
            level_params: vec![],
            // `Δ_p = [a : Type 0]`.
            params: vec![type0.clone()],
            // `Δ_i = [List a, List a]` — indices telescope like args: the
            // first is in context `[a]` (`a` = Var(0)); the second is in
            // context `[a, idx0]`, so `a` has shifted to Var(1).
            indices: vec![list_a(Term::var(0)), list_a(Term::var(1))],
            level: Level::Zero,
            constructors: vec![
                // `perm_refl : (xs:List a) -> Perm_rel a xs xs`.
                ken_kernel::CtorSpec {
                    args: vec![list_a(Term::var(0))],
                    // ctx [a, xs]: xs = Var(0).
                    target_indices: vec![Term::var(0), Term::var(0)],
                },
                // `perm_swap : (x y:a)(r:List a) ->
                //    Perm_rel a (x::y::r) (y::x::r)`.
                ken_kernel::CtorSpec {
                    args: vec![
                        Term::var(0),         // x:a,        ctx [a]
                        Term::var(1),         // y:a,        ctx [a,x]      (a=Var1)
                        list_a(Term::var(2)), // r:List a,   ctx [a,x,y]    (a=Var2)
                    ],
                    // ctx [a,x,y,r]: a=Var3, x=Var2, y=Var1, r=Var0.
                    target_indices: vec![
                        cons_app(
                            Term::var(3),
                            Term::var(2),
                            cons_app(Term::var(3), Term::var(1), Term::var(0)),
                        ),
                        cons_app(
                            Term::var(3),
                            Term::var(1),
                            cons_app(Term::var(3), Term::var(2), Term::var(0)),
                        ),
                    ],
                },
                // `perm_trans : (xs ys zs:List a) ->
                //    Perm_rel a xs ys -> Perm_rel a ys zs -> Perm_rel a xs zs`.
                ken_kernel::CtorSpec {
                    args: vec![
                        list_a(Term::var(0)), // xs, ctx [a]
                        list_a(Term::var(1)), // ys, ctx [a,xs]        (a=Var1)
                        list_a(Term::var(2)), // zs, ctx [a,xs,ys]     (a=Var2)
                        // p1 : Perm_rel a xs ys, ctx [a,xs,ys,zs]: a=Var3,xs=Var2,ys=Var1.
                        perm_rel_at(Term::var(3), Term::var(2), Term::var(1)),
                        // p2 : Perm_rel a ys zs, ctx [a,xs,ys,zs,p1]: a=Var4,ys=Var2,zs=Var1.
                        perm_rel_at(Term::var(4), Term::var(2), Term::var(1)),
                    ],
                    // ctx [a,xs,ys,zs,p1,p2]: a=Var5,xs=Var4,ys=Var3,zs=Var2.
                    target_indices: vec![Term::var(4), Term::var(2)],
                },
                // `perm_cons : (x:a)(xs ys:List a) ->
                //    Perm_rel a xs ys -> Perm_rel a (x::xs) (x::ys)`.
                ken_kernel::CtorSpec {
                    args: vec![
                        Term::var(0),         // x:a, ctx [a]
                        list_a(Term::var(1)), // xs, ctx [a,x]        (a=Var1)
                        list_a(Term::var(2)), // ys, ctx [a,x,xs]     (a=Var2)
                        // p : Perm_rel a xs ys, ctx [a,x,xs,ys]: a=Var3,xs=Var1,ys=Var0.
                        perm_rel_at(Term::var(3), Term::var(1), Term::var(0)),
                    ],
                    // ctx [a,x,xs,ys,p]: a=Var4,x=Var3,xs=Var2,ys=Var1.
                    target_indices: vec![
                        cons_app(Term::var(4), Term::var(3), Term::var(2)),
                        cons_app(Term::var(4), Term::var(3), Term::var(1)),
                    ],
                },
            ],
        }
    })
    .map_err(|e| ElabError::Internal(format!("prelude Perm_rel failed: {}", e)))?;

    // `Empty : Type0` — the computational false (DS-1, `docs/program/wp/
    // catalog-ds-1-empty-dec.md` Fork 1), zero params/zero constructors.
    // Bootstrapped here — same as every other prelude `data` above
    // (`Nat`/`List`/`Option`/…) — because `Dec`'s `No` constructor (next)
    // needs `Empty`'s `GlobalId` at kernel-declare time, before any catalog
    // `.ken.md` file is elaborated.
    //
    // **Build-time finding (empirically confirmed, not a design fork):**
    // Fork 1's `data Empty : Type0 =` does NOT parse as *written* — the
    // legacy `data D = …` arm doesn't take a `:`-ascribed family type
    // (the explicit-family `data Empty : Type0 where { }` spelling now
    // does, `docs/program/wp/ds-1-findings-remediation.md` FR-1, landed:
    // `parse_data_decl`/`parse_explicit_data_decl` both admit a zero-
    // constructor case now). This bootstrap still bypasses the parser
    // regardless of that fix — `Dec`'s `No` constructor needs `Empty`'s
    // `GlobalId` before any catalog `.ken.md` file (hence any surface
    // `data`) can elaborate at all, an ordering constraint FR-1 doesn't
    // touch — via the SAME technique `ElabEnv::empty()` already uses to
    // bootstrap `Bool` before the full `ElabEnv` exists: call
    // `data::elab_data_decl` (the real surface-data ELABORATION function,
    // `data.rs`) directly with an empty ctor list — zero new trust
    // category, same mechanism as every other prelude `data`.
    let empty_id = crate::data::elab_data_decl(
        &mut elab.env,
        &mut elab.globals,
        &mut elab.ctor_decl_spans,
        "Empty",
        &[],
        &[],
        &crate::error::Span::zero(),
    )
    .map_err(|e| ElabError::Internal(format!("prelude Empty failed: {}", e)))?;

    // `Dec (P : Omega) : Type0 = Yes P | No (P -> Empty)` (DS-1 Fork 2) —
    // Lean's `Decidable` shape, kernel-direct (`declare_inductive`) because it
    // is part of the bootstrapped prelude rather than a catalog package. Zero
    // new trusted-base category: an ordinary `declare_inductive` admission,
    // kernel-rechecked, identical trust category to surface `data`. Confirmed to admit and
    // to large-eliminate into a `Type0` motive by the DS-1 build-step-1
    // smoke test (`crates/ken-elaborator/tests/ds1_smoke_test.rs`).
    let dec_id = ken_kernel::declare_inductive(&mut elab.env, |_dec_id| {
        ken_kernel::InductiveSpec {
            level_params: vec![],
            // `Δ_p = [P : Ω₀]` — ctor-arg context has `P` at `Var(0)`.
            params: vec![omega0.clone()],
            indices: vec![],
            level: Level::Zero,
            constructors: vec![
                // `Yes : P -> Dec P`.
                ken_kernel::CtorSpec {
                    args: vec![Term::var(0)],
                    target_indices: vec![],
                },
                // `No : (P -> Empty) -> Dec P`.
                ken_kernel::CtorSpec {
                    args: vec![Term::pi(Term::var(0), Term::indformer(empty_id, vec![]))],
                    target_indices: vec![],
                },
            ],
        }
    })
    .map_err(|e| ElabError::Internal(format!("prelude Dec failed: {}", e)))?;
    elab.globals.insert("Dec".to_string(), dec_id);
    let dec_ind = elab
        .env
        .inductive(dec_id)
        .ok_or_else(|| {
            ElabError::Internal("prelude: 'Dec' inductive not found after declare".into())
        })?
        .clone();
    elab.globals
        .insert("Yes".to_string(), dec_ind.constructors[0].id);
    elab.globals
        .insert("No".to_string(), dec_ind.constructors[1].id);

    // `decide : (P:Omega) -> Dec P -> Bool` — the kernel-direct accessor
    // (DS-1 deliverable 1). `Dec`/`Yes`/`No` are already real `globals`
    // entries, so this is ordinary surface `match` dispatch (the same
    // constructor-name-in-globals resolution `boolDichotomy` uses to match
    // on the kernel-direct `Or`/`Inl`/`Inr` immediately above) — no raw
    // `Term::Elim` construction needed.
    elab.elaborate_decl(
        "fn decide (P : Omega) (d : Dec P) : Bool = match d { Yes p ↦ True ; No f ↦ False }",
    )
    .map_err(|e| ElabError::Internal(format!("prelude decide failed: {}", e)))?;

    let perm_body = Term::lam(
        type0.clone(),
        Term::lam(
            list_a(Term::var(0)),
            Term::lam(
                list_a(Term::var(1)),
                Term::Trunc(Box::new(Term::app(
                    Term::app(
                        Term::app(Term::indformer(perm_rel_id, vec![]), Term::var(2)),
                        Term::var(1),
                    ),
                    Term::var(0),
                ))),
            ),
        ),
    );
    let perm_id = declare_def(&mut elab.env, vec![], perm_ty, perm_body)
        .map_err(|e| ElabError::Internal(format!("prelude Perm failed: {}", e)))?;
    elab.globals.insert("Perm".to_string(), perm_id);

    // `Map`/`Set` (`37 §6`) were RETIRED here (ES2's audited
    // `declare_primitive` OpaqueType re-class) — Map-build (`52-map.md`,
    // VAL2 #8 / OQ-A) supersedes that placeholder with a **proved, pure**
    // ordered BST (`catalog/packages/Data/Collections/Map.ken`'s `Tree k v` + `insert`/
    // `lookup`/`member`/`toList`/`fromList`/`fold`/`Set*`), a transparent
    // inductive admitted via `declare_inductive`/`declare_def` — kernel-
    // rechecked, not audited-opaque. Net-negative `trusted_base()` delta
    // (`52 §1.1`/`§9` AC1): the two entries below are GONE, nothing new is
    // added here (the map's carrier/ops/laws are package Ken, not prelude
    // primitives). `Map`/`Set` are no longer prelude-global names; a
    // program spells the carrier `Tree k v` (`52 §3`), matching the spec's
    // own naming — there are not two `Map`s (`52 §1.1`).
    Ok((decimal_char_env, empty_id, issorted_id, perm_id))
}

#[inline(never)]
fn register_prelude_text_and_ambient(elab: &mut ElabEnv, list_id: GlobalId, nil_id: GlobalId, cons_id: GlobalId) -> Result<(GlobalId, GlobalId, GlobalId, GlobalId, GlobalId, GlobalId), ElabError> {
    // ── L3a String surface ops (`37 §2`) ───────────────────────────────────
    // `String` (bytes layer) + `Int` (numeric tower) + `Char` (numeric) +
    // `List` (prelude) are all in globals now.
    let string_id = elab
        .globals
        .get("String")
        .copied()
        .ok_or_else(|| ElabError::Internal("prelude: String not registered".into()))?;
    let int_id = elab
        .globals
        .get("Int")
        .copied()
        .ok_or_else(|| ElabError::Internal("prelude: Int not registered".into()))?;
    let char_id = elab
        .globals
        .get("Char")
        .copied()
        .ok_or_else(|| ElabError::Internal("prelude: Char not registered".into()))?;

    let string_t = Term::const_(string_id, vec![]);
    let int_t = Term::const_(int_id, vec![]);
    let char_t = Term::const_(char_id, vec![]);
    let list_char_t = Term::app(Term::indformer(list_id, vec![]), char_t);

    // `declare_primitive` helper: register a prim op + bind it in globals.
    let mut reg_prim =
        |name: &'static str, ty: Term, symbol: &'static str| -> Result<GlobalId, ElabError> {
            let id = declare_primitive(&mut elab.env, vec![], ty, PrimReduction::Op { symbol })
                .map_err(|e| ElabError::Internal(format!("prim {} failed: {}", name, e)))?;
            elab.globals.insert(name.to_string(), id);
            Ok(id)
        };

    // `byte_length : String → Int` — the stored NFC UTF-8 byte count (`37 §2.2`).
    let byte_length_id = reg_prim(
        "byte_length",
        Term::pi(string_t.clone(), int_t.clone()),
        "byte_length",
    )?;
    // `char_length : String → Int` — the Unicode scalar-value count (`37 §2.2`).
    let char_length_id = reg_prim(
        "char_length",
        Term::pi(string_t.clone(), int_t.clone()),
        "char_length",
    )?;
    // `string_to_list_char : String → List Char` (total, `37 §2.3`).
    let string_to_list_char_id = reg_prim(
        "string_to_list_char",
        Term::pi(string_t.clone(), list_char_t.clone()),
        "string_to_list_char",
    )?;
    // `list_char_to_string : List Char → String` (total, `37 §2.3`).
    let list_char_to_string_id = reg_prim(
        "list_char_to_string",
        Term::pi(list_char_t.clone(), string_t.clone()),
        "list_char_to_string",
    )?;

    // Drop reg_prim before borrowing elab for IO/print_line declarations.
    // NLL cannot end the reg_prim borrow while print_line = reg_prim(...) appears
    // after the IO declaration; an explicit drop lets IO borrow elab cleanly.
    drop(reg_prim);

    // The two K3 literal conversions are enabled only after the kernel
    // checks the exact carrier, operation, and List-constructor identities.
    ken_kernel::check::register_literal_char_view(
        &mut elab.env,
        string_id,
        char_id,
        string_to_list_char_id,
        list_id,
        nil_id,
        cons_id,
    )
    .map_err(|e| ElabError::Internal(format!("literal Char view registration failed: {e}")))?;

    // Console's response family is a genuine non-constant large elimination,
    // kernel-checked as ordinary Ken. Host failures remain total values.
    elab.elaborate_decl(
        "fn console_resp (op : ConsoleOp) : Type = match op { \
           Read stream limit |-> Result IOError ReadResult; \
           Write stream bytes |-> Result IOError Unit; \
           Flush stream |-> Result IOError Unit; \
           IsTerminal stream |-> Bool \
         }",
    )
    .map_err(|e| ElabError::Internal(format!("prelude console_resp failed: {}", e)))?;

    // `IO` is the existing `ITree` specialized to the one Console algebra.
    elab.elaborate_decl("const IO (a : Type) : Type = ITree ConsoleOp console_resp a")
        .map_err(|e| ElabError::Internal(format!("prelude IO failed: {}", e)))?;
    let io_id = elab
        .globals
        .get("IO")
        .copied()
        .ok_or_else(|| ElabError::Internal("prelude: 'IO' not registered".into()))?;

    // Clock is an ambient host effect, parallel to Console rather than an FS
    // capability. Its structural Instant response adds no primitive or trust.
    elab.elaborate_decl(
        "fn clock_resp (op : ClockOp) : Type = match op { \
           WallNow |-> Instant; \
           MonotonicNow |-> MonotonicInstant; \
           SleepUntil deadline |-> Unit \
         }",
    )
    .map_err(|e| ElabError::Internal(format!("prelude clock_resp failed: {}", e)))?;
    elab.elaborate_decl("const ClockIO (a : Type) : Type = ITree ClockOp clock_resp a")
        .map_err(|e| ElabError::Internal(format!("prelude ClockIO failed: {}", e)))?;
    elab.elaborate_decl(
        "proc wall_now : ClockIO Instant visits [Clock] = \
         Vis ClockOp clock_resp Instant WallNow \
           (\\r. Ret ClockOp clock_resp Instant r)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude wall_now failed: {}", e)))?;
    elab.elaborate_decl(
        "proc monotonic_now : ClockIO MonotonicInstant visits [Clock] = \
         Vis ClockOp clock_resp MonotonicInstant MonotonicNow \
           (\\r. Ret ClockOp clock_resp MonotonicInstant r)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude monotonic_now failed: {}", e)))?;
    elab.elaborate_decl(
        "proc sleep_until (deadline : Deadline) : ClockIO Unit visits [Clock] = \
         Vis ClockOp clock_resp Unit (SleepUntil deadline) \
           (\\r. Ret ClockOp clock_resp Unit r)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude sleep_until failed: {}", e)))?;

    // Entropy is ambient at the host-dispatch layer (no capability token --
    // the kernel CSPRNG exposes no scoped object to attenuate) but remains an
    // EXPLICIT operation in the program type and trace: code without the
    // Entropy effect cannot perform it.
    elab.elaborate_decl(
        "fn entropy_resp (op : EntropyOp) : Type = match op { \
           RandomBytes count |-> Result IOError Bytes \
         }",
    )
    .map_err(|e| ElabError::Internal(format!("prelude entropy_resp failed: {}", e)))?;
    elab.elaborate_decl("const EntropyIO (a : Type) : Type = ITree EntropyOp entropy_resp a")
        .map_err(|e| ElabError::Internal(format!("prelude EntropyIO failed: {}", e)))?;
    elab.elaborate_decl(
        "proc random_bytes (count : Int) : EntropyIO (Result IOError Bytes) visits [Entropy] = \
         Vis EntropyOp entropy_resp (Result IOError Bytes) (RandomBytes count) \
           (\\r. Ret EntropyOp entropy_resp (Result IOError Bytes) r)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude random_bytes failed: {}", e)))?;

    elab.elaborate_decl(
        "proc read (stream : Stream) (limit : Int) : IO (Result IOError ReadResult) visits [Console] = \
         Vis ConsoleOp console_resp (Result IOError ReadResult) (Read stream limit) \
           (\\r. Ret ConsoleOp console_resp (Result IOError ReadResult) r)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude read failed: {}", e)))?;
    elab.elaborate_decl(
        "proc write (stream : Stream) (bytes : Bytes) : IO (Result IOError Unit) visits [Console] = \
         Vis ConsoleOp console_resp (Result IOError Unit) (Write stream bytes) \
           (\\r. Ret ConsoleOp console_resp (Result IOError Unit) r)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude write failed: {}", e)))?;
    elab.elaborate_decl(
        "proc flush (stream : Stream) : IO (Result IOError Unit) visits [Console] = \
         Vis ConsoleOp console_resp (Result IOError Unit) (Flush stream) \
           (\\r. Ret ConsoleOp console_resp (Result IOError Unit) r)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude flush failed: {}", e)))?;
    elab.elaborate_decl(
        "proc is_terminal (stream : Stream) : IO Bool visits [Console] = \
         Vis ConsoleOp console_resp Bool (IsTerminal stream) \
           (\\r. Ret ConsoleOp console_resp Bool r)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude is_terminal failed: {}", e)))?;

    // Compatibility helper retained for existing examples. It is still an
    // ordinary definition and now emits exact UTF-8 bytes plus one newline.
    elab.elaborate_decl(
        "proc print_line (s : String) : IO Unit visits [Console] = \
         Vis ConsoleOp console_resp Unit \
           (Write Stdout (bytes_concat (bytes_encode s) \
             (bytes_encode (list_char_to_string (Cons Char (10 : Int) (Nil Char)))))) \
           (\\_. Ret ConsoleOp console_resp Unit MkUnit)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude print_line failed: {}", e)))?;
    let print_line_id = elab
        .globals
        .get("print_line")
        .copied()
        .ok_or_else(|| ElabError::Internal("prelude: 'print_line' not registered".into()))?;
    Ok((byte_length_id, char_length_id, string_to_list_char_id, list_char_to_string_id, io_id, print_line_id))
}

#[inline(never)]
fn register_prelude_resource_seed(elab: &mut ElabEnv, type0: &Term) -> Result<PreludeResourceSeed, ElabError> {
    // ── `[FS]` real file I/O (VAL2 #9 / OQ-B, FS-driver-build D1) ──────────
    //
    // Mirrors `print_line`'s own real-`view` pattern above (`ITree`/`Vis`/
    // `Ret` applied at their 3 explicit type params) — a genuine kernel-
    // rechecked reduction with no `apply()` interception: `print_line`
    // reduces by ordinary delta/iota through its real body, and `read_bytes`
    // does too.
    //
    // `MappingProt` stands before `Auth` and is scoped at once, as `ResourceKind` is. Both
    // families have a leaf with the same name, and the bare one is that of `Auth`.
    elab.elaborate_decl("data MappingProt = ReadOnly | ReadWrite")
        .map_err(|e| ElabError::Internal(format!("prelude MappingProt failed: {e}")))?;
    let mapping_prot_id = elab.globals["MappingProt"];
    elab.module_state.scope_constructor_family(
        &elab.env,
        &mut elab.globals,
        mapping_prot_id,
        "MappingProt",
    )?;

    // `Auth = NoAccess | ReadOnly | FullAccess` — the authority-level lattice
    // (fs-read-file-lines-flip D2, operator-locked "type IS the manifest"
    // ruling). An ordinary checked inductive — data, not a proposition; the
    // ordering `NoAccess ⊑ ReadOnly ⊑ FullAccess` lives in Rust at the CLI + driver
    // (`capabilities.rs`), never as a type-level order proof.
    elab.elaborate_decl("data Auth = NoAccess | ReadOnly | FullAccess")
        .map_err(|e| ElabError::Internal(format!("prelude Auth failed: {}", e)))?;
    let auth_id = elab
        .globals
        .get("Auth")
        .copied()
        .ok_or_else(|| ElabError::Internal("prelude: 'Auth' not registered".into()))?;
    // `Auth` is an INDUCTIVE family (declared via the `data` machinery), so
    // referencing it as a type is `Term::IndFormer`, never `Term::Const`
    // (the kernel treats the two as non-convertible, `elab.rs:351-352`).
    let auth_t = Term::indformer(auth_id, vec![]);

    // `Cap : Auth -> Type0` — authority-indexed opaque former (D2, operator +
    // Architect ruling `evt_fgkd29xbf35q`). Registers via the SAME
    // `declare_primitive(…, OpaqueType)` path the former bare `Cap : Type0`
    // placeholder used — `classify` accepts a Π former type and `OpaqueType`
    // imposes no kind restriction (Architect's AC1 closure: zero kernel
    // delta, no new `Term`/`Decl`). `Cap` stays one opaque postulate; opaque
    // formers never δ-unfold (`conv.rs` never references `OpaqueType`), so
    // `Cap ReadOnly`/`Cap NoAccess` are genuinely distinct stuck-neutral types.
    let cap_ty = Term::pi(auth_t.clone(), type0.clone());
    let cap_id = declare_primitive(&mut elab.env, vec![], cap_ty, PrimReduction::OpaqueType)
        .map_err(|e| ElabError::Internal(format!("prelude Cap failed: {}", e)))?;
    elab.globals.insert("Cap".to_string(), cap_id);

    let bytes_t = elab
        .globals
        .get("Bytes")
        .copied()
        .map(|id| Term::const_(id, vec![]))
        .ok_or_else(|| ElabError::Internal("prelude: 'Bytes' not registered".into()))?;

    // `FSOp : Auth -> Type0`; every operation carries its authority token and
    // raw-byte path in the node. The surface `data` parser cannot express the
    // value-kind `Auth` parameter, so this remains an ordinary hand-built
    // kernel inductive.
    // — a genuinely Auth-PARAMETERIZED family (a uniform parameter, not a
    // varying GADT index: the sole constructor always targets `FSOp` at its
    // OWN parameter, exactly like `List a`). Hand-built via
    // `declare_inductive` (not surface `data`) because the surface `data`
    // parser hard-codes every parameter's kind to `Type 0`
    // (`data.rs::elab_data_decl`'s `params: (0..m).map(|_| Term::ty(...))`)
    // — it cannot express a parameter of kind `Auth`. Same technique
    // `effects::state` already uses for `ITree` (dependent shapes the
    // surface parser can't express), applied to the smallest case needing
    // it here. The capability is carried IN the op node (`ReadFile cap
    // path`) per D3's capability-carrying (not ambient authority) design —
    // the driver's FS arm reads both fields off the `Vis` node before any
    // syscall.
    let create_policy_t = elab
        .globals
        .get("CreatePolicy")
        .copied()
        .map(|id| Term::indformer(id, vec![]))
        .ok_or_else(|| ElabError::Internal("prelude: CreatePolicy missing".into()))?;
    let bool_t = elab
        .globals
        .get("Bool")
        .copied()
        .map(|id| Term::indformer(id, vec![]))
        .ok_or_else(|| ElabError::Internal("prelude: Bool missing".into()))?;
    let int_t = elab
        .globals
        .get("Int")
        .copied()
        .map(|id| Term::const_(id, vec![]))
        .ok_or_else(|| ElabError::Internal("prelude: Int missing".into()))?;

    // PX7-F's checked public surface. `Resource k` is an opaque, copyable
    // ordinary value type: the host driver is its sole producer and the
    // generation-checked resource table is its sole interpreter. The trace
    // identity has one private two-u32-limb constructor so the native reply
    // can preserve all 64 bits without narrowing through signed Ken `Int`.
    elab.elaborate_decl("data ResourceKind = FsHandle | Buffer | Mapping | SpawnPlan | ChildProcess | PipeRead | PipeWrite | SocketListener | SocketStream | SocketDatagram | ReadinessSet | EventCounter | MonotonicTimer | SignalClaim")
        .map_err(|e| ElabError::Internal(format!("prelude ResourceKind failed: {e}")))?;
    let resource_kind_id = *elab
        .globals
        .get("ResourceKind")
        .ok_or_else(|| ElabError::Internal("prelude: ResourceKind missing".into()))?;
    elab.module_state.scope_constructor_family(
        &elab.env,
        &mut elab.globals,
        resource_kind_id,
        "ResourceKind",
    )?;
    let fs_handle_id = elab
        .globals
        .get("ResourceKind.FsHandle")
        .copied()
        .ok_or_else(|| ElabError::Internal("prelude: ResourceKind.FsHandle missing".into()))?;
    // The public plan is a pure immutable value. The positional constructor
    // is unavailable to source after the checked builders are installed.
    elab.elaborate_decl("data ChildStdio = ChildPipe | ChildNull | ChildInherit Stream")
        .map_err(|e| ElabError::Internal(format!("prelude ChildStdio failed: {e}")))?;
    elab.elaborate_decl("data ChildExit = Exited UInt8 | Signaled UInt8")
        .map_err(|e| ElabError::Internal(format!("prelude ChildExit failed: {e}")))?;
    elab.elaborate_decl("data ChildSignal = SignalHangup | SignalInterrupt | SignalQuit | SignalKill | SignalUser1 | SignalUser2 | SignalTerminate | SignalContinue")
        .map_err(|e| ElabError::Internal(format!("prelude ChildSignal failed: {e}")))?;
    // `ResourceKind.SpawnPlan` and the type `SpawnPlan` legitimately share
    // their terminal spelling. Surface `data` preflight rejects that overlap
    // before constructor scoping; install the same ordinary checked inductive
    // through the kernel API, as FSOp/ProgramCaps already do.
    let list = Term::indformer(elab.globals["List"], vec![]);
    let prod = Term::indformer(elab.globals["Prod"], vec![]);
    let bytes = Term::const_(elab.globals["Bytes"], vec![]);
    let child_stdio = Term::indformer(elab.globals["ChildStdio"], vec![]);
    let arguments = Term::app(list.clone(), bytes.clone());
    let entry = Term::app(Term::app(prod, bytes.clone()), bytes.clone());
    let environment = Term::app(list, entry);
    let spawn_plan_id = declare_inductive(&mut elab.env, |_| InductiveSpec {
        level_params: vec![], params: vec![], indices: vec![], level: Level::Zero,
        constructors: vec![CtorSpec {
            args: vec![bytes, arguments, environment,
                       child_stdio.clone(), child_stdio.clone(), child_stdio],
            target_indices: vec![],
        }],
    }).map_err(|e| ElabError::Internal(format!("prelude SpawnPlan failed: {e}")))?;
    elab.globals.insert("SpawnPlan".into(), spawn_plan_id);
    let private_spawn_plan_id = elab.env.inductive(spawn_plan_id)
        .and_then(|ind| ind.constructors.first()).map(|ctor| ctor.id)
        .ok_or_else(|| ElabError::Internal("prelude PrivateSpawnPlan missing".into()))?;
    elab.globals.insert("PrivateSpawnPlan".into(), private_spawn_plan_id);
    elab.elaborate_decl(
        "fn spawn_plan (executable : Bytes) (arguments : List Bytes) : SpawnPlan = \
         PrivateSpawnPlan executable arguments (Nil (Prod Bytes Bytes)) ChildNull ChildNull ChildNull",
    ).map_err(|e| ElabError::Internal(format!("prelude spawn_plan failed: {e}")))?;
    elab.elaborate_decl(
        "fn with_environment (plan : SpawnPlan) (env : List (Prod Bytes Bytes)) : SpawnPlan = \
         match plan { PrivateSpawnPlan executable arguments old_env stdin stdout stderr |-> \
           PrivateSpawnPlan executable arguments env stdin stdout stderr }",
    ).map_err(|e| ElabError::Internal(format!("prelude with_environment failed: {e}")))?;
    elab.elaborate_decl(
        "fn with_stdin (plan : SpawnPlan) (target : ChildStdio) : SpawnPlan = \
         match plan { PrivateSpawnPlan executable arguments env stdin stdout stderr |-> \
           PrivateSpawnPlan executable arguments env target stdout stderr }",
    ).map_err(|e| ElabError::Internal(format!("prelude with_stdin failed: {e}")))?;
    elab.elaborate_decl(
        "fn with_stdout (plan : SpawnPlan) (target : ChildStdio) : SpawnPlan = \
         match plan { PrivateSpawnPlan executable arguments env stdin stdout stderr |-> \
           PrivateSpawnPlan executable arguments env stdin target stderr }",
    ).map_err(|e| ElabError::Internal(format!("prelude with_stdout failed: {e}")))?;
    elab.elaborate_decl(
        "fn with_stderr (plan : SpawnPlan) (target : ChildStdio) : SpawnPlan = \
         match plan { PrivateSpawnPlan executable arguments env stdin stdout stderr |-> \
           PrivateSpawnPlan executable arguments env stdin stdout target }",
    ).map_err(|e| ElabError::Internal(format!("prelude with_stderr failed: {e}")))?;
    elab.elaborate_decl("data ResourceTraceIdentity = PrivateResourceTraceIdentity Int Int")
        .map_err(|e| ElabError::Internal(format!("prelude ResourceTraceIdentity failed: {e}")))?;
    let px10_kind_ids = [
        "ResourceKind.SpawnPlan", "ResourceKind.ChildProcess",
        "ResourceKind.PipeRead", "ResourceKind.PipeWrite",
    ].map(|name| elab.globals[name]);
    let px11_kind_ids = [
        elab.globals["ResourceKind.SocketListener"],
        elab.globals["ResourceKind.SocketStream"],
        elab.globals["ResourceKind.SocketDatagram"],
    ];
    let px10_exit_ids = [elab.globals["Exited"], elab.globals["Signaled"]];
    let private_resource_trace_identity_id = elab
        .globals
        .get("PrivateResourceTraceIdentity")
        .copied()
        .ok_or_else(|| {
            ElabError::Internal("prelude: PrivateResourceTraceIdentity missing".into())
        })?;
    let resource_id = declare_primitive(
        &mut elab.env,
        vec![],
        Term::pi(Term::indformer(resource_kind_id, vec![]), type0.clone()),
        PrimReduction::OpaqueType,
    )
    .map_err(|e| ElabError::Internal(format!("prelude Resource failed: {e}")))?;
    elab.globals.insert("Resource".to_string(), resource_id);
    // Socket addresses are closed typed alternatives. The raw constructors are
    // hidden after the checked builders and IO wrappers are registered.
    elab.elaborate_decl("data SocketAddress = PrivateSocketIPv4 Bytes UInt16 | PrivateSocketIPv6 Bytes UInt16 | PrivateSocketUnix Bytes")
        .map_err(|e| ElabError::Internal(format!("prelude SocketAddress failed: {e}")))?;
    elab.elaborate_decl("data SocketShutdown = ShutdownRead | ShutdownWrite | ShutdownBoth")
        .map_err(|e| ElabError::Internal(format!("prelude SocketShutdown failed: {e}")))?;
    // PX11-SOCKET-OPTION-FAMILIES: the closed settable family over
    // SocketStream. Address reuse is an acquisition, not a member.
    elab.elaborate_decl("data StreamOption = NoDelay | KeepAlive")
        .map_err(|e| ElabError::Internal(format!("prelude StreamOption failed: {e}")))?;
    elab.elaborate_decl("data SocketTarget = ListeningSocket (Resource ResourceKind.SocketListener) | ConnectedSocket (Resource ResourceKind.SocketStream)")
        .map_err(|e| ElabError::Internal(format!("prelude SocketTarget failed: {e}")))?;
    elab.elaborate_decl(
        "data ResourceOpenMode = ResourceRead | ResourceMetadata | ResourceWriteCreate CreatePolicy | ResourceWriteExisting",
    )
        .map_err(|e| ElabError::Internal(format!("prelude ResourceOpenMode failed: {e}")))?;
    if elab.globals.contains_key("ResourceHostIO") {
        return Err(ElabError::Internal(
            "prelude: ResourceHostIO must be absent before ResourceError registration".into(),
        ));
    }
    elab.elaborate_decl(
        "data ResourceError = ResourceHostIO IOError | Closed | MalformedResource | RightNotHeld Int Int | ReleaseFailed ResourceKind ResourceTraceIdentity IOError | ResourceKindMismatch ResourceKind ResourceKind | BufferLimit | AllocationFailed | InvalidOffset | InvalidBounds | NoProgress | MappingLimit",
    )
    .map_err(|e| ElabError::Internal(format!("prelude ResourceError failed: {e}")))?;
    let resource_host_io_id = elab
        .globals
        .get("ResourceHostIO")
        .copied()
        .ok_or_else(|| ElabError::Internal("prelude: ResourceHostIO missing".into()))?;
    let closed_id = elab
        .globals
        .get("Closed")
        .copied()
        .ok_or_else(|| ElabError::Internal("prelude: Closed missing".into()))?;
    let malformed_resource_id = elab
        .globals
        .get("MalformedResource")
        .copied()
        .ok_or_else(|| ElabError::Internal("prelude: MalformedResource missing".into()))?;
    let right_not_held_id = elab
        .globals
        .get("RightNotHeld")
        .copied()
        .ok_or_else(|| ElabError::Internal("prelude: RightNotHeld missing".into()))?;
    let release_failed_id = elab
        .globals
        .get("ReleaseFailed")
        .copied()
        .ok_or_else(|| ElabError::Internal("prelude: ReleaseFailed missing".into()))?;
    Ok(PreludeResourceSeed { auth_t, bytes_t, create_policy_t, bool_t, int_t, cap_id, resource_kind_id, fs_handle_id, resource_id, px10_kind_ids, px11_kind_ids, px10_exit_ids, private_resource_trace_identity_id, resource_host_io_id, closed_id, malformed_resource_id, right_not_held_id, release_failed_id })
}

#[inline(never)]
fn register_prelude_buffer_views(elab: &mut ElabEnv) -> Result<PreludeBufferIds, ElabError> {
    // PX8-F checked buffer views. The proof-carrying constructors and the
    // acquisition-bound handle constructor are removed from the public name map
    // after the checked wrappers are installed.
    // A span's `Nat` is both its byte length and the structural attempt budget.
    // A transfer count stores a positive predecessor and the unwritten
    // remainder, making positivity and request-boundedness constructor facts.
    elab.elaborate_decl("data BufferWindow = MkBufferWindow Int Int")
        .map_err(|e| ElabError::Internal(format!("prelude BufferWindow failed: {e}")))?;
    elab.elaborate_decl(
        "data BufferHandle = PrivateBufferHandle (Resource ResourceKind.Buffer) Int",
    )
    .map_err(|e| ElabError::Internal(format!("prelude BufferHandle failed: {e}")))?;
    elab.elaborate_decl(
        "data BufferSpan = PrivateBufferSpan (Resource ResourceKind.Buffer) Int Nat",
    )
    .map_err(|e| ElabError::Internal(format!("prelude BufferSpan failed: {e}")))?;
    elab.elaborate_decl(
        "data MappingSource = Anonymous Int | FileBacked (Resource ResourceKind.FsHandle) Int",
    )
    .map_err(|e| ElabError::Internal(format!("prelude MappingSource failed: {e}")))?;
    elab.elaborate_decl("data MappingExtent = MkMappingExtent Int")
        .map_err(|e| ElabError::Internal(format!("prelude MappingExtent failed: {e}")))?;
    elab.elaborate_decl("data MappingWindow = MkMappingWindow Int Int")
        .map_err(|e| ElabError::Internal(format!("prelude MappingWindow failed: {e}")))?;
    elab.elaborate_decl(
        "data MappingHandle = PrivateMappingHandle (Resource ResourceKind.Mapping) MappingExtent",
    )
    .map_err(|e| ElabError::Internal(format!("prelude MappingHandle failed: {e}")))?;
    elab.elaborate_decl("data TransferCount = PrivateTransferCount Nat Nat")
        .map_err(|e| ElabError::Internal(format!("prelude TransferCount failed: {e}")))?;
    elab.elaborate_decl("data DirectoryProgress = DirectoryEntries (List DirEntry) | DirectoryEnd")
        .map_err(|e| ElabError::Internal(format!("prelude DirectoryProgress failed: {e}")))?;
    elab.elaborate_decl("data DirectoryHandle = PrivateDirectoryHandle (Resource ResourceKind.FsHandle)")
        .map_err(|e| ElabError::Internal(format!("prelude DirectoryHandle failed: {e}")))?;
    elab.elaborate_decl("fn directory_handle_resource (dir : DirectoryHandle) : Resource ResourceKind.FsHandle = match dir { PrivateDirectoryHandle resource |-> resource }")
        .map_err(|e| ElabError::Internal(format!("prelude directory_handle_resource failed: {e}")))?;
    elab.elaborate_decl("data ReadProgress = ReadSome BufferSpan TransferCount | ReadEof")
        .map_err(|e| ElabError::Internal(format!("prelude ReadProgress failed: {e}")))?;
    elab.elaborate_decl("data Nonblocking a = Completed a | WouldBlock")
        .map_err(|e| ElabError::Internal(format!("prelude Nonblocking failed: {e}")))?;
    elab.elaborate_decl("data Signal = Hangup | Interrupt | User1 | User2 | Terminate")
        .map_err(|e| ElabError::Internal(format!("prelude Signal failed: {e}")))?;
    elab.elaborate_decl("data WriteProgress = Wrote TransferCount")
        .map_err(|e| ElabError::Internal(format!("prelude WriteProgress failed: {e}")))?;
    // PX11-DATAGRAM-SOCKETS: truncation is a typed field of a successful
    // receipt, because the datagram was consumed and its prefix delivered.
    elab.elaborate_decl("data DatagramFit = WholeDatagram | TruncatedDatagram")
        .map_err(|e| ElabError::Internal(format!("prelude DatagramFit failed: {e}")))?;
    elab.elaborate_decl("data DatagramReceipt = EmptyDatagram (Option SocketAddress) | ReceivedDatagram BufferSpan TransferCount DatagramFit (Option SocketAddress)")
        .map_err(|e| ElabError::Internal(format!("prelude DatagramReceipt failed: {e}")))?;
    let private_buffer_span_id = elab.globals["PrivateBufferSpan"];
    let private_transfer_count_id = elab.globals["PrivateTransferCount"];
    elab.elaborate_decl(
        "fn buffer_handle_resource (buffer : BufferHandle) : Resource ResourceKind.Buffer = match buffer { PrivateBufferHandle resource capacity |-> resource }",
    )
    .map_err(|e| ElabError::Internal(format!("prelude buffer_handle_resource failed: {e}")))?;
    elab.elaborate_decl(
        "fn buffer_handle_capacity (buffer : BufferHandle) : Int = match buffer { PrivateBufferHandle resource capacity |-> capacity }",
    )
    .map_err(|e| ElabError::Internal(format!("prelude buffer_handle_capacity failed: {e}")))?;
    let private_buffer_handle_id = elab.globals["PrivateBufferHandle"];
    let buffer_handle_resource_id = elab.globals["buffer_handle_resource"];
    let buffer_handle_capacity_id = elab.globals["buffer_handle_capacity"];
    elab.elaborate_decl(
        "fn mapping_extent_length (extent : MappingExtent) : Int = match extent { MkMappingExtent length |-> length }",
    )
    .map_err(|e| ElabError::Internal(format!("prelude mapping_extent_length failed: {e}")))?;
    elab.elaborate_decl(
        "fn mapping_handle_resource (mapping : MappingHandle) : Resource ResourceKind.Mapping = match mapping { PrivateMappingHandle resource extent |-> resource }",
    )
    .map_err(|e| ElabError::Internal(format!("prelude mapping_handle_resource failed: {e}")))?;
    elab.elaborate_decl(
        "fn mapping_handle_length (mapping : MappingHandle) : Int = match mapping { PrivateMappingHandle resource extent |-> mapping_extent_length extent }",
    )
    .map_err(|e| ElabError::Internal(format!("prelude mapping_handle_length failed: {e}")))?;
    elab.elaborate_decl(
        "fn mapping_window_start (window : MappingWindow) : Int = match window { MkMappingWindow start length |-> start }",
    )
    .map_err(|e| ElabError::Internal(format!("prelude mapping_window_start failed: {e}")))?;
    elab.elaborate_decl(
        "fn mapping_window_length (window : MappingWindow) : Int = match window { MkMappingWindow start length |-> length }",
    )
    .map_err(|e| ElabError::Internal(format!("prelude mapping_window_length failed: {e}")))?;
    elab.elaborate_decl(
        "fn buffer_nat_add (x : Nat) (y : Nat) : Nat = match y { Zero |-> x; Suc rest |-> Suc (buffer_nat_add x rest) }",
    )
    .map_err(|e| ElabError::Internal(format!("prelude buffer_nat_add failed: {e}")))?;
    // By a tail call: a span can be 1 MiB long, and a native program has the
    // thread's stack only.
    elab.elaborate_decl(
        "fn buffer_nat_to_int (n : Nat) (seen : Int) : Int = match n { Zero |-> seen; Suc rest |-> buffer_nat_to_int rest (add_int seen (1 : Int)) }",
    )
    .map_err(|e| ElabError::Internal(format!("prelude buffer_nat_to_int failed: {e}")))?;
    elab.elaborate_decl(
        "fn buffer_window_start (window : BufferWindow) : Int = match window { MkBufferWindow start length |-> start }",
    )
    .map_err(|e| ElabError::Internal(format!("prelude buffer_window_start failed: {e}")))?;
    elab.elaborate_decl(
        "fn buffer_window_length (window : BufferWindow) : Int = match window { MkBufferWindow start length |-> length }",
    )
    .map_err(|e| ElabError::Internal(format!("prelude buffer_window_length failed: {e}")))?;
    elab.elaborate_decl(
        "fn buffer_span_start (span : BufferSpan) : Int = match span { PrivateBufferSpan origin start budget |-> start }",
    )
    .map_err(|e| ElabError::Internal(format!("prelude buffer_span_start failed: {e}")))?;
    elab.elaborate_decl(
        "fn buffer_span_budget (span : BufferSpan) : Nat = match span { PrivateBufferSpan origin start budget |-> budget }",
    )
    .map_err(|e| ElabError::Internal(format!("prelude buffer_span_budget failed: {e}")))?;
    elab.elaborate_decl(
        "fn buffer_span_length (span : BufferSpan) : Int = buffer_nat_to_int (buffer_span_budget span) (0 : Int)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude buffer_span_length failed: {e}")))?;
    // PX8-SPAN-PROV: constructor-private projection of the originating buffer
    // acquisition. Used only by the private `spanBytes`/`writeAt`/
    // `write_all_advance_span` internals below and removed from the public name
    // map, so a span's origin is never publicly projectable (AC-5).
    elab.elaborate_decl(
        "fn buffer_span_origin (span : BufferSpan) : Resource ResourceKind.Buffer = match span { PrivateBufferSpan origin start budget |-> origin }",
    )
    .map_err(|e| ElabError::Internal(format!("prelude buffer_span_origin failed: {e}")))?;
    elab.elaborate_decl(
        "fn transfer_count_nat (count : TransferCount) : Nat = match count { PrivateTransferCount predecessor remaining |-> Suc predecessor }",
    )
    .map_err(|e| ElabError::Internal(format!("prelude transfer_count_nat failed: {e}")))?;
    elab.elaborate_decl(
        "fn transfer_count_int (count : TransferCount) : Int = buffer_nat_to_int (transfer_count_nat count) (0 : Int)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude transfer_count_int failed: {e}")))?;
    elab.elaborate_decl(
        "fn transfer_count_remaining (count : TransferCount) : Nat = match count { PrivateTransferCount predecessor remaining |-> remaining }",
    )
    .map_err(|e| ElabError::Internal(format!("prelude transfer_count_remaining failed: {e}")))?;
    elab.elaborate_decl(
        "fn transfer_count_request_budget (count : TransferCount) : Nat = buffer_nat_add (transfer_count_nat count) (transfer_count_remaining count)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude transfer_count_request_budget failed: {e}")))?;
    elab.elaborate_decl(
        "fn transfer_count_positive_prop (count : TransferCount) : Prop = match count { PrivateTransferCount predecessor remaining |-> Equal Nat (transfer_count_nat count) (Suc predecessor) }",
    )
    .map_err(|e| ElabError::Internal(format!("prelude transfer_count_positive_prop failed: {e}")))?;
    elab.elaborate_decl(
        "theorem transfer_count_positive (count : TransferCount) : transfer_count_positive_prop count = match count { PrivateTransferCount predecessor remaining |-> Refl }",
    )
    .map_err(|e| ElabError::Internal(format!("prelude transfer_count_nat::positive failed: {e}")))?;
    // The checked predecessor projection exposes the count's structural
    // successor witness without exposing the constructor or another count.
    elab.elaborate_decl(
        "fn transfer_count_predecessor (count : TransferCount) : Nat = \
         match count { PrivateTransferCount predecessor remaining |-> predecessor }",
    )
    .map_err(|e| ElabError::Internal(format!("prelude transfer_count_predecessor failed: {e}")))?;
    elab.elaborate_decl(
        "theorem transfer_count_nat_succ (count : TransferCount) \
           : Equal Nat (transfer_count_nat count) (Suc (transfer_count_predecessor count)) = \
         match count { PrivateTransferCount predecessor remaining |-> Refl }",
    )
    .map_err(|e| ElabError::Internal(format!("prelude transfer_count_nat_succ failed: {e}")))?;
    elab.elaborate_decl(
        "proof bounded for transfer_count_request_budget (count : TransferCount) : Equal Nat (transfer_count_request_budget count) (buffer_nat_add (transfer_count_nat count) (transfer_count_remaining count)) = Refl",
    )
    .map_err(|e| ElabError::Internal(format!("prelude transfer_count_request_budget::bounded failed: {e}")))?;
    elab.elaborate_decl("data ResourceBodyResult e a = ResourceBodyOk a | ResourceBodyErr e")
        .map_err(|e| ElabError::Internal(format!("prelude ResourceBodyResult failed: {e}")))?;
    elab.elaborate_decl(
        "data ResourceBracketResult e a = ResourceBracketOk a | ResourceBracketBodyError e | ResourceBracketReleaseError ResourceError | ResourceBracketBodyAndReleaseError e ResourceError",
    )
    .map_err(|e| ElabError::Internal(format!("prelude ResourceBracketResult failed: {e}")))?;
    Ok(PreludeBufferIds { private_buffer_span_id, private_transfer_count_id, private_buffer_handle_id, buffer_handle_resource_id, buffer_handle_capacity_id })
}

#[inline(never)]
fn register_prelude_fs_operation_carrier(elab: &mut ElabEnv, seed: &PreludeResourceSeed) -> Result<PreludeOperationIds, ElabError> {
    let auth_t = &seed.auth_t;
    let cap_id = seed.cap_id;
    let resource_kind_id = seed.resource_kind_id;
    let fs_handle_id = seed.fs_handle_id;
    let resource_id = seed.resource_id;
    let bytes_t = seed.bytes_t.clone();
    let create_policy_t = seed.create_policy_t.clone();
    let bool_t = seed.bool_t.clone();
    let int_t = seed.int_t.clone();
    let resource_fs_handle_t = Term::app(
        Term::const_(resource_id, vec![]),
        Term::constructor(fs_handle_id, vec![]),
    );
    let buffer_id = elab
        .globals
        .get("ResourceKind.Buffer")
        .copied()
        .ok_or_else(|| ElabError::Internal("prelude: ResourceKind.Buffer missing".into()))?;
    let resource_buffer_t = Term::app(
        Term::const_(resource_id, vec![]),
        Term::constructor(buffer_id, vec![]),
    );
    let mapping_id = elab
        .globals
        .get("ResourceKind.Mapping")
        .copied()
        .ok_or_else(|| ElabError::Internal("prelude: ResourceKind.Mapping missing".into()))?;
    let resource_mapping_t = Term::app(
        Term::const_(resource_id, vec![]),
        Term::constructor(mapping_id, vec![]),
    );
    // Spec 38 §1.14.3: an open directory, and the capability at it. As `ProgramCaps`
    // below, its field `Cap a` needs the kernel's own form of a declaration.
    let directory_grant_id = declare_inductive(&mut elab.env, |_id| InductiveSpec {
        level_params: vec![],
        params: vec![auth_t.clone()],
        indices: vec![],
        level: Level::Zero,
        constructors: vec![CtorSpec {
            args: vec![
                resource_fs_handle_t.clone(),
                Term::app(Term::const_(cap_id, vec![]), Term::var(1)),
            ],
            target_indices: vec![],
        }],
    })
    .map_err(|e| ElabError::Internal(format!("prelude DirectoryGrant failed: {e}")))?;
    let private_directory_grant_id = elab
        .env
        .inductive(directory_grant_id)
        .and_then(|family| family.constructors.first())
        .map(|constructor| constructor.id)
        .ok_or_else(|| ElabError::Internal("prelude: PrivateDirectoryGrant missing".into()))?;
    elab.globals
        .insert("DirectoryGrant".into(), directory_grant_id);
    elab.globals
        .insert("PrivateDirectoryGrant".into(), private_directory_grant_id);
    let resource_of_kind = |name: &str| -> Result<Term, ElabError> {
        let id = elab.globals.get(name).copied().ok_or_else(||
            ElabError::Internal(format!("prelude: {name} missing")))?;
        Ok(Term::app(Term::const_(resource_id, vec![]), Term::constructor(id, vec![])))
    };
    let resource_plan_t = resource_of_kind("ResourceKind.SpawnPlan")?;
    let resource_child_t = resource_of_kind("ResourceKind.ChildProcess")?;
    let resource_pipe_read_t = resource_of_kind("ResourceKind.PipeRead")?;
    let resource_pipe_write_t = resource_of_kind("ResourceKind.PipeWrite")?;
    let resource_socket_listener_t = resource_of_kind("ResourceKind.SocketListener")?;
    let resource_socket_stream_t = resource_of_kind("ResourceKind.SocketStream")?;
    let resource_socket_datagram_t = resource_of_kind("ResourceKind.SocketDatagram")?;
    let event_counter_t = resource_of_kind("ResourceKind.EventCounter")?;
    let signal_claim_t = resource_of_kind("ResourceKind.SignalClaim")?;
    let signals_t = Term::app(Term::indformer(elab.globals["List"], vec![]),
        Term::indformer(elab.globals["Signal"], vec![]));
    let monotonic_timer_t = resource_of_kind("ResourceKind.MonotonicTimer")?;
    let uint64_t = Term::const_(elab.globals["UInt64"], vec![]);
    let readiness_set_t = resource_of_kind("ResourceKind.ReadinessSet")?;
    let socket_address_t = Term::indformer(elab.globals["SocketAddress"], vec![]);
    let socket_shutdown_t = Term::indformer(elab.globals["SocketShutdown"], vec![]);
    let stream_option_t = Term::indformer(elab.globals["StreamOption"], vec![]);
    let uint16_t = Term::const_(elab.globals["UInt16"], vec![]);
    let file_time_t = Term::indformer(elab.globals["FileTime"], vec![]);
    let optional_int_t =
        Term::app(Term::indformer(elab.globals["Option"], vec![]), int_t.clone());
    let socket_target_t = Term::indformer(elab.globals["SocketTarget"], vec![]);
    let mapping_prot_t = elab
        .globals
        .get("MappingProt")
        .copied()
        .map(|id| Term::indformer(id, vec![]))
        .ok_or_else(|| ElabError::Internal("prelude: MappingProt missing".into()))?;
    let resource_kind_t = Term::indformer(resource_kind_id, vec![]);
    let resource_of_latest_kind_t = Term::app(Term::const_(resource_id, vec![]), Term::var(0));
    let resource_open_mode_t = elab
        .globals
        .get("ResourceOpenMode")
        .copied()
        .map(|id| Term::indformer(id, vec![]))
        .ok_or_else(|| ElabError::Internal("prelude: ResourceOpenMode missing".into()))?;
    let fsop_id = declare_inductive(&mut elab.env, |_fsop_id| InductiveSpec {
        level_params: vec![],
        params: vec![auth_t.clone()],
        indices: vec![],
        level: Level::Zero,
        constructors: {
            let cap_a = || Term::app(Term::const_(cap_id, vec![]), Term::var(0));
            let named = |args| CtorSpec {
                args,
                target_indices: vec![],
            };
            vec![
                named(vec![cap_a(), bytes_t.clone()]),
                named(vec![
                    cap_a(),
                    bytes_t.clone(),
                    create_policy_t,
                    bytes_t.clone(),
                ]),
                named(vec![cap_a(), bytes_t.clone(), bytes_t.clone()]),
                named(vec![cap_a(), bytes_t.clone()]),
                // `CreateDirectory`: the last argument says that it is private.
                named(vec![cap_a(), bytes_t.clone(), bool_t.clone()]),
                named(vec![cap_a(), bytes_t.clone()]),
                named(vec![cap_a(), bool_t.clone(), bytes_t.clone()]),
                named(vec![cap_a(), bytes_t.clone(), bytes_t.clone()]),
                // `ChangeMode`: the last argument says that a final link is not
                // followed.
                named(vec![cap_a(), bytes_t.clone(), int_t.clone(), bool_t.clone()]),
                named(vec![cap_a(), bytes_t.clone(), resource_open_mode_t]),
                named(vec![cap_a(), bytes_t.clone()]),
                named(vec![resource_fs_handle_t.clone()]),
                named(vec![resource_fs_handle_t.clone()]),
                named(vec![resource_kind_t.clone(), resource_of_latest_kind_t.clone()]),
                named(vec![resource_kind_t.clone(), resource_of_latest_kind_t.clone()]),
                named(vec![int_t.clone()]),
                named(vec![
                    resource_fs_handle_t.clone(),
                    int_t.clone(),
                    resource_buffer_t.clone(),
                    int_t.clone(),
                    int_t.clone(),
                ]),
                named(vec![
                    resource_fs_handle_t.clone(),
                    int_t.clone(),
                    resource_buffer_t.clone(),
                    int_t.clone(),
                    int_t.clone(),
                    // PX8-SPAN-PROV: trailing `span_origin` acquisition token.
                    resource_buffer_t.clone(),
                ]),
                named(vec![
                    resource_buffer_t.clone(),
                    int_t.clone(),
                    int_t.clone(),
                    // PX8-SPAN-PROV: trailing `span_origin` acquisition token.
                    resource_buffer_t.clone(),
                ]),
                named(vec![int_t.clone(), mapping_prot_t.clone()]),
                named(vec![
                    resource_mapping_t.clone(),
                    int_t.clone(),
                    int_t.clone(),
                    resource_mapping_t.clone(),
                ]),
                named(vec![
                    resource_mapping_t.clone(),
                    int_t.clone(),
                    bytes_t.clone(),
                    resource_mapping_t,
                ]),
                named(vec![resource_fs_handle_t.clone(), int_t.clone(), mapping_prot_t]),
                named(vec![cap_a(), bytes_t.clone()]),
                named(vec![resource_plan_t.clone(), int_t.clone(), bytes_t.clone(), bytes_t.clone(), int_t.clone()]),
                named(vec![resource_plan_t]),
                named(vec![resource_child_t.clone()]),
                named(vec![resource_child_t.clone(), int_t.clone()]),
                named(vec![resource_child_t.clone()]),
                named(vec![resource_pipe_read_t, resource_buffer_t.clone(), int_t.clone(), int_t.clone()]),
                named(vec![resource_pipe_write_t, resource_buffer_t.clone(), int_t.clone(), int_t.clone(), resource_buffer_t.clone()]),
                named(vec![resource_child_t, int_t.clone()]),
                named(vec![cap_a(), socket_address_t.clone()]),
                named(vec![resource_socket_listener_t.clone()]),
                named(vec![cap_a(), socket_address_t.clone()]),
                named(vec![resource_socket_stream_t.clone(), resource_buffer_t.clone(), int_t.clone(), int_t.clone()]),
                named(vec![resource_socket_stream_t.clone(), resource_buffer_t.clone(), int_t.clone(), int_t.clone(), resource_buffer_t.clone()]),
                named(vec![resource_socket_stream_t.clone(), socket_shutdown_t]),
                named(vec![socket_target_t]),
                named(vec![resource_fs_handle_t.clone(), int_t.clone()]),
                named(vec![resource_fs_handle_t.clone()]),
                // PX11-DATAGRAM-SOCKETS, after the seven stream constructors
                // and the two later descriptor operations.
                named(vec![cap_a(), socket_address_t.clone()]),
                named(vec![
                    resource_socket_datagram_t.clone(),
                    resource_buffer_t.clone(),
                    int_t.clone(),
                    int_t.clone(),
                    resource_buffer_t.clone(),
                    socket_address_t.clone(),
                ]),
                named(vec![
                    resource_socket_datagram_t.clone(),
                    resource_buffer_t.clone(),
                    int_t.clone(),
                    int_t.clone(),
                ]),
                named(vec![resource_socket_datagram_t.clone()]),
                // PX11-SOCKET-OPTION-FAMILIES, after the datagram four.
                named(vec![cap_a(), socket_address_t.clone()]),
                named(vec![
                    resource_socket_stream_t.clone(),
                    stream_option_t.clone(),
                    bool_t.clone(),
                ]),
                named(vec![resource_socket_stream_t.clone(), stream_option_t]),
                // PX11-INJECTED-RESOLVER: the capability, the name, and the
                // port as SocketAddress carries it (UInt16).
                named(vec![cap_a(), bytes_t.clone(), uint16_t.clone()]),
                named(vec![]),
                named(vec![readiness_set_t.clone(), resource_kind_t, resource_of_latest_kind_t,
                    Term::indformer(elab.globals["ReadinessInterest"], vec![]),
                    Term::indformer(elab.globals["ReadinessMode"], vec![]), uint16_t.clone()]),
                named(vec![readiness_set_t.clone(), uint16_t.clone()]),
                named(vec![readiness_set_t.clone(), Term::indformer(elab.globals["Deadline"], vec![])]),
                named(vec![resource_socket_listener_t]),
                named(vec![resource_socket_stream_t.clone(), resource_buffer_t.clone(), int_t.clone(), int_t.clone()]),
                named(vec![resource_socket_stream_t, resource_buffer_t.clone(), int_t.clone(), int_t.clone(), resource_buffer_t.clone()]),
                named(vec![resource_socket_datagram_t.clone(), resource_buffer_t.clone(), int_t.clone(), int_t.clone(), resource_buffer_t.clone(), socket_address_t]),
                named(vec![resource_socket_datagram_t, resource_buffer_t.clone(), int_t.clone(), int_t.clone()]),
                named(vec![readiness_set_t, uint16_t]),
                named(vec![]),
                named(vec![event_counter_t.clone(), uint64_t]),
                named(vec![event_counter_t]),
                named(vec![]),
                named(vec![monotonic_timer_t.clone(), Term::indformer(elab.globals["Deadline"], vec![]),
                    optional_int_t.clone()]),
                named(vec![monotonic_timer_t.clone()]),
                named(vec![monotonic_timer_t]),
                named(vec![signals_t]),
                named(vec![signal_claim_t]),
                named(vec![
                    resource_buffer_t.clone(),
                    int_t.clone(),
                    bytes_t.clone(),
                ]),
                // `ReadLink`: the capability and the path.
                named(vec![cap_a(), bytes_t.clone()]),
                // Spec 38 §1.17: the three facts have no operand.
                named(vec![]),
                named(vec![]),
                named(vec![]),
                // The standard stream to hold. It takes no capability.
                named(vec![Term::indformer(elab.globals["Stream"], vec![])]),
                // `CreateSymbolicLink`: the capability, the text and the path.
                named(vec![cap_a(), bytes_t.clone(), bytes_t.clone()]),
                // `CreateHardLink`: the capability and the two paths.
                named(vec![cap_a(), bytes_t.clone(), bytes_t.clone()]),
                // `SetTimes`: the path, the access and the modification time, and
                // whether a final link is itself the entry.
                named(vec![
                    cap_a(),
                    bytes_t.clone(),
                    file_time_t.clone(),
                    file_time_t,
                    bool_t.clone(),
                ]),
                // The user and the group: whether the name is asked for, the number
                // and the name.
                named(vec![bool_t.clone(), int_t.clone(), bytes_t.clone()]),
                named(vec![bool_t.clone(), int_t.clone(), bytes_t.clone()]),
                // The groups of the user with this name.
                named(vec![bytes_t.clone()]),
                // `ChangeOwner`: the path, the owner and the group, and whether a
                // final link is itself the entry.
                named(vec![
                    cap_a(),
                    bytes_t.clone(),
                    optional_int_t.clone(),
                    optional_int_t,
                    bool_t.clone(),
                ]),
                // Spec 38 §1.17: the niceness has no operand.
                named(vec![]),
                // Spec 38 §1.11.5: the capability, whether the niceness goes down, and
                // by how much it changes.
                named(vec![cap_a(), bool_t.clone(), int_t.clone()]),
                // Spec 38 §1.14.3: the path of a directory, and whether a final link is
                // itself the entry.
                named(vec![cap_a(), bytes_t.clone(), bool_t]),
                // Spec 38 §1.7.1: a transfer at the file's own position. The write
                // carries the acquisition that its span came from.
                named(vec![
                    resource_fs_handle_t.clone(),
                    resource_buffer_t.clone(),
                    int_t.clone(),
                    int_t.clone(),
                ]),
                named(vec![
                    resource_fs_handle_t,
                    resource_buffer_t.clone(),
                    int_t.clone(),
                    int_t.clone(),
                    resource_buffer_t,
                ]),
            ]
        },
    })
    .map_err(|e| ElabError::Internal(format!("prelude FSOp failed: {}", e)))?;
    elab.globals.insert("FSOp".to_string(), fsop_id);
    let fs_ctor_ids: Vec<_> = elab
        .env
        .inductive(fsop_id)
        .expect("FSOp present after declaration")
        .constructors
        .iter()
        .map(|ctor| ctor.id)
        .collect();
    for (name, id) in [
        "ReadFile",
        "WriteFile",
        "AppendFile",
        "Metadata",
        "CreateDirectory",
        "RemoveFile",
        "RemoveDirectory",
        "Rename",
        "ChangeMode",
        "PrivateFsOpen",
        "PrivateFsOpenDirectory",
        "PrivateFsReadDirectoryBatch",
        "PrivateFsHandleMetadata",
        "PrivateResourceRelease",
        "PrivateBracketRelease",
        "PrivateBufferAllocate",
        "PrivateFsReadAt",
        "PrivateFsWriteAt",
        "PrivateBufferFreeze",
        "PrivateMappingAllocate",
        "PrivateMappingReadView",
        "PrivateMappingWriteView",
        "PrivateMappingAcquireFile",
        "PrivateProcessPlanOpen",
        "PrivateProcessPlanPush",
        "PrivateProcessSpawn",
        "PrivateProcessTakePipeWrite",
        "PrivateProcessTakePipeRead",
        "PrivateProcessWait",
        "PrivateResourceStreamRead",
        "PrivateResourceStreamWrite",
        "PrivateProcessSignal",
        "PrivateNetListen",
        "PrivateNetAccept",
        "PrivateNetConnect",
        "PrivateNetReceive",
        "PrivateNetSend",
        "PrivateNetShutdown",
        "PrivateNetLocalAddress",
        "PrivateFsSetLength",
        "PrivateFsSync",
        "PrivateNetDatagramBind",
        "PrivateNetDatagramSendTo",
        "PrivateNetDatagramReceiveFrom",
        "PrivateNetDatagramLocalAddress",
        "PrivateNetListenReusable",
        "PrivateNetStreamOptionSet",
        "PrivateNetStreamOptionGet",
        "PrivateResolveName",
        "PrivateReadinessOpen",
        "PrivateReadinessRegister",
        "PrivateReadinessDeregister",
        "PrivateReadinessWait",
        "PrivateNetAcceptNonblocking",
        "PrivateNetReceiveNonblocking",
        "PrivateNetSendNonblocking",
        "PrivateNetDatagramSendToNonblocking",
        "PrivateNetDatagramReceiveFromNonblocking",
        "PrivateReadinessRearm",
        "PrivateEventCounterOpen",
        "PrivateEventCounterAdd",
        "PrivateEventCounterTake",
        "PrivateMonotonicTimerOpen",
        "PrivateMonotonicTimerArm",
        "PrivateMonotonicTimerDisarm",
        "PrivateMonotonicTimerTake",
        "PrivateSignalClaimOpen",
        "PrivateSignalClaimTake",
        "PrivateBufferThaw",
        "ReadLink",
        "PrivateSystemNames",
        "PrivateSystemProcessors",
        "PrivateSystemIdentity",
        "PrivateFsOpenStandardStream",
        "CreateSymbolicLink",
        "CreateHardLink",
        "SetTimes",
        "PrivateSystemUser",
        "PrivateSystemGroup",
        "PrivateSystemUserGroups",
        "ChangeOwner",
        "PrivateSystemNiceness",
        "PrivateProcessChangeNiceness",
        "PrivateFsEnterDirectory",
        "PrivateFsReadNext",
        "PrivateFsWriteNext",
    ]
    .into_iter()
    .zip(fs_ctor_ids)
    {
        elab.globals.insert(name.to_string(), id);
    }
    let private_fs_open_id = elab.globals["PrivateFsOpen"];
    let private_fs_open_directory_id = elab.globals["PrivateFsOpenDirectory"];
    let private_fs_read_directory_batch_id = elab.globals["PrivateFsReadDirectoryBatch"];
    let private_fs_set_length_id = elab.globals["PrivateFsSetLength"];
    let private_fs_sync_id = elab.globals["PrivateFsSync"];
    let private_fs_open_standard_stream_id = elab.globals["PrivateFsOpenStandardStream"];
    let private_fs_enter_directory_id = elab.globals["PrivateFsEnterDirectory"];
    let private_directory_grant_id = elab.globals["PrivateDirectoryGrant"];
    let private_fs_handle_metadata_id = elab.globals["PrivateFsHandleMetadata"];
    let private_resource_release_id = elab.globals["PrivateResourceRelease"];
    let private_bracket_release_id = elab.globals["PrivateBracketRelease"];
    let private_buffer_allocate_id = elab.globals["PrivateBufferAllocate"];
    let private_fs_read_at_id = elab.globals["PrivateFsReadAt"];
    let private_fs_write_at_id = elab.globals["PrivateFsWriteAt"];
    let private_fs_read_next_id = elab.globals["PrivateFsReadNext"];
    let private_fs_write_next_id = elab.globals["PrivateFsWriteNext"];
    let private_buffer_freeze_id = elab.globals["PrivateBufferFreeze"];
    let private_buffer_thaw_id = elab.globals["PrivateBufferThaw"];
    let private_mapping_allocate_id = elab.globals["PrivateMappingAllocate"];
    let private_mapping_read_view_id = elab.globals["PrivateMappingReadView"];
    let private_mapping_write_view_id = elab.globals["PrivateMappingWriteView"];
    let private_mapping_acquire_file_id = elab.globals["PrivateMappingAcquireFile"];
    let px10_op_ids = [
        "PrivateProcessPlanOpen", "PrivateProcessPlanPush", "PrivateProcessSpawn",
        "PrivateProcessTakePipeWrite", "PrivateProcessTakePipeRead",
        "PrivateProcessWait", "PrivateResourceStreamRead", "PrivateResourceStreamWrite",
        "PrivateProcessSignal", "PrivateProcessChangeNiceness",
    ].map(|name| elab.globals[name]);
    let px11_op_ids = [
        "PrivateNetListen", "PrivateNetAccept", "PrivateNetConnect", "PrivateNetReceive",
        "PrivateNetSend", "PrivateNetShutdown", "PrivateNetLocalAddress",
        "PrivateNetDatagramBind", "PrivateNetDatagramSendTo", "PrivateNetDatagramReceiveFrom",
        "PrivateNetDatagramLocalAddress", "PrivateNetListenReusable", "PrivateNetStreamOptionSet",
        "PrivateNetStreamOptionGet",
    ].map(|name| elab.globals[name]);
    let resolve_op_id = elab.globals["PrivateResolveName"];
    let system_op_ids = [
        "PrivateSystemNames",
        "PrivateSystemProcessors",
        "PrivateSystemIdentity",
        "PrivateSystemUser",
        "PrivateSystemGroup",
        "PrivateSystemUserGroups",
        "PrivateSystemNiceness",
    ]
    .map(|name| elab.globals[name]);
    let px12_nonblocking_op_ids = [
        "PrivateNetAcceptNonblocking",
        "PrivateNetReceiveNonblocking",
        "PrivateNetSendNonblocking",
        "PrivateNetDatagramSendToNonblocking",
        "PrivateNetDatagramReceiveFromNonblocking",
    ].map(|name| elab.globals[name]);
    let px12_counter_op_ids = ["PrivateEventCounterOpen", "PrivateEventCounterAdd", "PrivateEventCounterTake"].map(|name| elab.globals[name]);
    let px12_timer_op_ids = ["PrivateMonotonicTimerOpen", "PrivateMonotonicTimerArm", "PrivateMonotonicTimerDisarm", "PrivateMonotonicTimerTake"].map(|name| elab.globals[name]);
    let px12_signal_op_ids = ["PrivateSignalClaimOpen", "PrivateSignalClaimTake"].map(|name| elab.globals[name]);
    let px12_op_ids = ["PrivateReadinessOpen", "PrivateReadinessRegister", "PrivateReadinessDeregister", "PrivateReadinessWait", "PrivateReadinessRearm"].map(|name| elab.globals[name]);
    Ok(PreludeOperationIds {
        private_fs_open_id,
        private_fs_open_directory_id,
        private_fs_read_directory_batch_id,
        private_fs_set_length_id,
        private_fs_sync_id,
        private_fs_open_standard_stream_id,
        private_fs_enter_directory_id,
        private_directory_grant_id,
        private_fs_handle_metadata_id,
        private_resource_release_id,
        private_bracket_release_id,
        private_buffer_allocate_id,
        private_fs_read_at_id,
        private_fs_write_at_id,
        private_fs_read_next_id,
        private_fs_write_next_id,
        private_buffer_freeze_id,
        private_buffer_thaw_id,
        private_mapping_allocate_id,
        private_mapping_read_view_id,
        private_mapping_write_view_id,
        private_mapping_acquire_file_id,
        px10_op_ids,
        px11_op_ids,
        resolve_op_id,
        system_op_ids,
        px12_op_ids,
        px12_counter_op_ids,
        px12_timer_op_ids,
        px12_signal_op_ids,
        px12_nonblocking_op_ids,
    })
}

#[inline(never)]
fn register_prelude_resource_shapes(elab: &mut ElabEnv, type0: &Term) -> Result<PreludeResourceIds, ElabError> {
    let seed = register_prelude_resource_seed(elab, type0)?;

    let buffer = register_prelude_buffer_views(elab)?;
    readiness::register_types(elab)?;
    system::register_types(elab)?;

    let op = register_prelude_fs_operation_carrier(elab, &seed)?;

    Ok(PreludeResourceIds {
        auth_t: seed.auth_t,
        cap_id: seed.cap_id,
        private_fs_open_id: op.private_fs_open_id,
        private_fs_open_directory_id: op.private_fs_open_directory_id,
        private_fs_read_directory_batch_id: op.private_fs_read_directory_batch_id,
        private_fs_set_length_id: op.private_fs_set_length_id,
        private_fs_sync_id: op.private_fs_sync_id,
        private_fs_open_standard_stream_id: op.private_fs_open_standard_stream_id,
        private_fs_enter_directory_id: op.private_fs_enter_directory_id,
        private_directory_grant_id: op.private_directory_grant_id,
        private_fs_handle_metadata_id: op.private_fs_handle_metadata_id,
        private_buffer_allocate_id: op.private_buffer_allocate_id,
        private_fs_read_at_id: op.private_fs_read_at_id,
        private_fs_write_at_id: op.private_fs_write_at_id,
        private_fs_read_next_id: op.private_fs_read_next_id,
        private_fs_write_next_id: op.private_fs_write_next_id,
        private_buffer_freeze_id: op.private_buffer_freeze_id,
        private_buffer_thaw_id: op.private_buffer_thaw_id,
        private_mapping_allocate_id: op.private_mapping_allocate_id,
        private_mapping_read_view_id: op.private_mapping_read_view_id,
        private_mapping_write_view_id: op.private_mapping_write_view_id,
        private_mapping_acquire_file_id: op.private_mapping_acquire_file_id,
        px10_op_ids: op.px10_op_ids,
        px11_op_ids: op.px11_op_ids,
        resolve_op_id: op.resolve_op_id,
        system_op_ids: op.system_op_ids,
        px12_op_ids: op.px12_op_ids,
        px12_counter_op_ids: op.px12_counter_op_ids,
        px12_timer_op_ids: op.px12_timer_op_ids,
        px12_signal_op_ids: op.px12_signal_op_ids,
        px12_nonblocking_op_ids: op.px12_nonblocking_op_ids,
        px12_nonblocking_ids: ["Completed", "WouldBlock"].map(|name| elab.globals[name]),
        px12_kind_ids: ["ResourceKind.ReadinessSet", "ResourceKind.EventCounter", "ResourceKind.MonotonicTimer", "ResourceKind.SignalClaim"].map(|name| elab.globals[name]),
        px12_signal_ids: elab.env.inductive(elab.globals["Signal"])
            .and_then(|family| {
                let [hangup, interrupt, user1, user2, terminate] = family.constructors.as_slice() else { return None; };
                Some([hangup.id, interrupt.id, user1.id, user2.id, terminate.id])
            })
            .ok_or_else(|| ElabError::Internal("prelude: Signal must have five checked constructors".into()))?,
        px12_signal_type_id: elab.globals["Signal"],
        px12_interest_ids: ["ReadableInterest", "WritableInterest", "PeerClosedInterest", "ChildExitedInterest"].map(|name| elab.globals[name]),
        px12_mode_ids: ["LevelTriggered", "EdgeTriggered", "OneShot"].map(|name| elab.globals[name]),
        px12_event_ids: ["MemberReady", "MemberReleased"].map(|name| elab.globals[name]),
        px12_outcome_ids: ["ReadinessReady", "ReadinessExpired"].map(|name| elab.globals[name]),
        px10_kind_ids: seed.px10_kind_ids,
        px11_kind_ids: seed.px11_kind_ids,
        px11_address_ids: ["PrivateSocketIPv4", "PrivateSocketIPv6", "PrivateSocketUnix"]
            .map(|name| elab.globals[name]),
        px11_target_ids: ["ListeningSocket", "ConnectedSocket"]
            .map(|name| elab.globals[name]),
        px11_how_ids: ["ShutdownRead", "ShutdownWrite", "ShutdownBoth"]
            .map(|name| elab.globals[name]),
        px11_datagram_ids: ["WholeDatagram", "TruncatedDatagram", "EmptyDatagram", "ReceivedDatagram"]
            .map(|name| elab.globals[name]),
        px11_option_ids: ["NoDelay", "KeepAlive"].map(|name| elab.globals[name]),
        px10_exit_ids: seed.px10_exit_ids,
        private_buffer_handle_id: buffer.private_buffer_handle_id,
        buffer_handle_resource_id: buffer.buffer_handle_resource_id,
        buffer_handle_capacity_id: buffer.buffer_handle_capacity_id,
        private_buffer_span_id: buffer.private_buffer_span_id,
        private_transfer_count_id: buffer.private_transfer_count_id,
        private_resource_release_id: op.private_resource_release_id,
        private_bracket_release_id: op.private_bracket_release_id,
        private_resource_trace_identity_id: seed.private_resource_trace_identity_id,
        fs_handle_id: seed.fs_handle_id,
        resource_id: seed.resource_id,
        resource_host_io_id: seed.resource_host_io_id,
        closed_id: seed.closed_id,
        malformed_resource_id: seed.malformed_resource_id,
        right_not_held_id: seed.right_not_held_id,
        release_failed_id: seed.release_failed_id,
    })
}

#[inline(never)]
fn register_prelude_fs_operations(elab: &mut ElabEnv) -> Result<(), ElabError> {
    // `fs_resp : (a : Auth) -> FSOp a -> Type` is a genuine non-constant
    // large elimination. Every arm returns a total `Result FileError _`, with
    // the success payload selected by the operation constructor.
    elab.elaborate_decl(
        "fn fs_resp (a : Auth) (op : FSOp a) : Type = match op { \
           ReadFile cap path |-> Result FileError Bytes; \
           WriteFile cap path policy contents |-> Result FileError Unit; \
           AppendFile cap path contents |-> Result FileError Unit; \
           Metadata cap path |-> Result FileError FileMetadata; \
           CreateDirectory cap path private |-> Result FileError Unit; \
           RemoveFile cap path |-> Result FileError Unit; \
           RemoveDirectory cap recursive path |-> Result FileError Unit; \
           Rename cap from to |-> Result FileError Unit; \
           ChangeMode cap path mode entry |-> Result FileError Unit; \
           PrivateFsOpen cap path mode |-> Result FileError (Resource ResourceKind.FsHandle); \
           PrivateFsOpenDirectory cap path |-> Result FileError (Resource ResourceKind.FsHandle); \
           PrivateFsReadDirectoryBatch file |-> Result ResourceError DirectoryProgress; \
           PrivateFsHandleMetadata resource |-> Result ResourceError FileMetadata; \
           PrivateResourceRelease kind resource |-> Result ResourceError Unit; \
           PrivateBracketRelease kind resource |-> Result ResourceError Unit; \
           PrivateBufferAllocate capacity |-> Result ResourceError (Resource ResourceKind.Buffer); \
           PrivateFsReadAt file file_offset buffer buffer_start length |-> Result ResourceError ReadProgress; \
           PrivateFsWriteAt file file_offset buffer buffer_start length span_origin |-> Result ResourceError WriteProgress; \
           PrivateBufferFreeze buffer start length span_origin |-> Result ResourceError Bytes; \
           PrivateMappingAllocate length protection |-> Result ResourceError (Resource ResourceKind.Mapping); \
           PrivateMappingReadView mapping start length span_origin |-> Result ResourceError Bytes; \
           PrivateMappingWriteView mapping start bytes span_origin |-> Result ResourceError Unit; \
           PrivateMappingAcquireFile file length protection |-> Result ResourceError (Resource ResourceKind.Mapping); \
           PrivateProcessPlanOpen cap executable |-> Result ResourceError (Resource ResourceKind.SpawnPlan); \
           PrivateProcessPlanPush plan field first second scalar |-> Result ResourceError Unit; \
           PrivateProcessSpawn plan |-> Result ResourceError (Resource ResourceKind.ChildProcess); \
           PrivateProcessTakePipeWrite child |-> Result ResourceError (Resource ResourceKind.PipeWrite); \
           PrivateProcessTakePipeRead child fd |-> Result ResourceError (Resource ResourceKind.PipeRead); \
           PrivateProcessWait child |-> Result ResourceError ChildExit; \
           PrivateResourceStreamRead stream buffer start length |-> Result ResourceError ReadProgress; \
           PrivateResourceStreamWrite stream buffer start length origin |-> Result ResourceError WriteProgress; \
           PrivateProcessSignal child signo |-> Result ResourceError Unit; \
           PrivateNetListen cap address |-> Result ResourceError (Resource ResourceKind.SocketListener); \
           PrivateNetAccept listener |-> Result ResourceError (Resource ResourceKind.SocketStream); \
           PrivateNetConnect cap address |-> Result ResourceError (Resource ResourceKind.SocketStream); \
           PrivateNetReceive stream buffer start length |-> Result ResourceError ReadProgress; \
           PrivateNetSend stream buffer start length origin |-> Result ResourceError WriteProgress; \
           PrivateNetShutdown stream how |-> Result ResourceError Unit; \
           PrivateNetLocalAddress target |-> Result ResourceError SocketAddress; \
           PrivateFsSetLength file length |-> Result ResourceError Unit; \
           PrivateFsSync file |-> Result ResourceError Unit; \
           PrivateNetDatagramBind cap address |-> Result ResourceError (Resource ResourceKind.SocketDatagram); \
           PrivateNetDatagramSendTo socket buffer start length origin peer |-> Result ResourceError Unit; \
           PrivateNetDatagramReceiveFrom socket buffer start length |-> Result ResourceError DatagramReceipt; \
           PrivateNetDatagramLocalAddress socket |-> Result ResourceError SocketAddress; \
           PrivateNetListenReusable cap address |-> Result ResourceError (Resource ResourceKind.SocketListener); \
           PrivateNetStreamOptionSet stream option enabled |-> Result ResourceError Unit; \
           PrivateNetStreamOptionGet stream option |-> Result ResourceError Bool; \
           PrivateResolveName cap name port |-> Result ResourceError (List SocketAddress); \
           PrivateReadinessOpen |-> Result ResourceError (Resource ResourceKind.ReadinessSet); \
           PrivateReadinessRegister set kind member interest mode tag |-> Result ResourceError Unit; \
           PrivateReadinessDeregister set tag |-> Result ResourceError Unit; \
           PrivateReadinessWait set deadline |-> Result ResourceError ReadinessOutcome; \
           PrivateNetAcceptNonblocking listener |-> Result ResourceError (Nonblocking (Resource ResourceKind.SocketStream)); \
           PrivateNetReceiveNonblocking stream buffer start length |-> Result ResourceError (Nonblocking ReadProgress); \
           PrivateNetSendNonblocking stream buffer start length origin |-> Result ResourceError (Nonblocking WriteProgress); \
           PrivateNetDatagramSendToNonblocking socket buffer start length origin peer |-> Result ResourceError (Nonblocking Unit); \
           PrivateNetDatagramReceiveFromNonblocking socket buffer start length |-> Result ResourceError (Nonblocking DatagramReceipt); \
           PrivateReadinessRearm set tag |-> Result ResourceError Unit; \
           PrivateEventCounterOpen |-> Result ResourceError (Resource ResourceKind.EventCounter); \
           PrivateEventCounterAdd counter amount |-> Result ResourceError (Nonblocking Unit); \
           PrivateEventCounterTake counter |-> Result ResourceError (Nonblocking UInt64); \
           PrivateMonotonicTimerOpen |-> Result ResourceError (Resource ResourceKind.MonotonicTimer); \
           PrivateMonotonicTimerArm timer first period |-> Result ResourceError Unit; \
           PrivateMonotonicTimerDisarm timer |-> Result ResourceError Unit; \
           PrivateMonotonicTimerTake timer |-> Result ResourceError (Nonblocking UInt64); \
           PrivateSignalClaimOpen signals |-> Result ResourceError (Resource ResourceKind.SignalClaim); \
           PrivateSignalClaimTake claim |-> Result ResourceError (Nonblocking Signal); \
           PrivateBufferThaw buffer start bytes |-> Result ResourceError BufferSpan; \
           ReadLink cap path |-> Result FileError Bytes; \
           PrivateSystemNames |-> Result IOError SystemNames; \
           PrivateSystemProcessors |-> Result IOError SystemProcessors; \
           PrivateSystemIdentity |-> Result IOError ProcessIdentity; \
           PrivateFsOpenStandardStream stream |-> Result IOError (Resource ResourceKind.FsHandle); \
           CreateSymbolicLink cap text path |-> Result FileError Unit; \
           CreateHardLink cap existing path |-> Result FileError Unit; \
           SetTimes cap path accessed modified entry |-> Result FileError Unit; \
           PrivateSystemUser by_name number name |-> Result IOError (Option UserAccount); \
           PrivateSystemGroup by_name number name |-> Result IOError (Option GroupAccount); \
           PrivateSystemUserGroups name |-> Result IOError (Option (List Int)); \
           ChangeOwner cap path owner group entry |-> Result FileError Unit; \
           PrivateSystemNiceness |-> Result IOError Int; \
           PrivateProcessChangeNiceness cap lowers amount |-> Result ResourceError Unit; \
           PrivateFsEnterDirectory cap path entry |-> Result FileError (DirectoryGrant a); \
           PrivateFsReadNext file buffer buffer_start length |-> Result ResourceError ReadProgress; \
           PrivateFsWriteNext file buffer buffer_start length span_origin |-> Result ResourceError WriteProgress \
         }"
    )
    .map_err(|e| ElabError::Internal(format!("prelude fs_resp failed: {}", e)))?;

    // `FS : Auth -> Type -> Type = \a r. ITree (FSOp a) (fs_resp a) r` — the
    // file-I/O analog of `IO`, reusing the lifted, effect-generic `ITree` (no
    // second effect system). Auth-parameterized (build-level mechanical
    // consequence of D2's `Cap`/`FSOp` enrichment: `FSOp`/`fs_resp` are no
    // longer flat, already-applied `Type`s once Auth-indexed, so `ITree`'s
    // `E`/`Resp` type arguments need a concrete `a` supplied — threaded from
    // `read_bytes`'s own bound `a`). This does not reopen any locked
    // decision: `read_bytes` stays authority-polymorphic (α) with sufficiency
    // enforced only at the runtime `authorizes` gate; `FS`'s extra Auth
    // parameter is purely outer-ring plumbing, invisible to the driver
    // (fully erased at the `EvalVal` layer) and to every AC/BV.
    elab.elaborate_decl("fn FS (a : Auth) (r : Type) : Type = ITree (FSOp a) (fs_resp a) r")
        .map_err(|e| ElabError::Internal(format!("prelude FS failed: {}", e)))?;

    // `read_bytes : (a : Auth) -> Cap a -> Bytes -> FS a (Result FileError Bytes)`
    //   = \a cap path. Vis (FSOp a) (fs_resp a) (Result FileError Bytes) (ReadFile cap path)
    //                    (\r. Ret (FSOp a) (fs_resp a) (Result FileError Bytes) r)
    //
    // α (fs-read-file-lines-flip D2, forced by locked AC4 + SEAM-A, settled
    // by citation): `read_bytes` is authority-POLYMORPHIC — no static
    // sufficiency check. Sufficiency (`a ⊒ ReadOnly`) is enforced ONLY at
    // the runtime driver `authorizes` gate (`ken-interp/src/eval.rs`).
    //
    // A **pure, total** constructor-application definition (D5/AC5): reduces
    // in the pure core to a `Vis (ReadFile cap path) (λr. Ret r)` `ITree`
    // value — no syscall, no partiality. Declaration elaboration records its
    // `[FS]` row in the final `ElabEnv.effect_rows`; L6's escape oracle reads
    // that declaration-backed entry directly.
    elab.elaborate_decl(
        "proc read_bytes (a : Auth) (cap : Cap a) (path : Bytes) : FS a (Result FileError Bytes) visits [FS] = \
         Vis (FSOp a) (fs_resp a) (Result FileError Bytes) (ReadFile a cap path) \
           (\\r. Ret (FSOp a) (fs_resp a) (Result FileError Bytes) r)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude read_bytes failed: {}", e)))?;
    elab.elaborate_decl(
        "proc write_file (a : Auth) (cap : Cap a) (path : Bytes) (policy : CreatePolicy) (contents : Bytes) : FS a (Result FileError Unit) visits [FS] = \
         Vis (FSOp a) (fs_resp a) (Result FileError Unit) (WriteFile a cap path policy contents) \
           (\\r. Ret (FSOp a) (fs_resp a) (Result FileError Unit) r)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude write_file failed: {}", e)))?;
    elab.elaborate_decl(
        "proc append_file (a : Auth) (cap : Cap a) (path : Bytes) (contents : Bytes) : FS a (Result FileError Unit) visits [FS] = \
         Vis (FSOp a) (fs_resp a) (Result FileError Unit) (AppendFile a cap path contents) \
           (\\r. Ret (FSOp a) (fs_resp a) (Result FileError Unit) r)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude append_file failed: {}", e)))?;
    elab.elaborate_decl(
        "proc file_metadata (a : Auth) (cap : Cap a) (path : Bytes) : FS a (Result FileError FileMetadata) visits [FS] = \
         Vis (FSOp a) (fs_resp a) (Result FileError FileMetadata) (Metadata a cap path) \
           (\\r. Ret (FSOp a) (fs_resp a) (Result FileError FileMetadata) r)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude file_metadata failed: {}", e)))?;
    elab.elaborate_decl(
        "proc read_link (a : Auth) (cap : Cap a) (path : Bytes) : FS a (Result FileError Bytes) visits [FS] = \
         Vis (FSOp a) (fs_resp a) (Result FileError Bytes) (ReadLink a cap path) \
           (\\r. Ret (FSOp a) (fs_resp a) (Result FileError Bytes) r)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude read_link failed: {}", e)))?;
    elab.elaborate_decl(
        "proc create_directory (a : Auth) (cap : Cap a) (path : Bytes) : FS a (Result FileError Unit) visits [FS] = \
         Vis (FSOp a) (fs_resp a) (Result FileError Unit) (CreateDirectory a cap path False) \
           (\\r. Ret (FSOp a) (fs_resp a) (Result FileError Unit) r)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude create_directory failed: {}", e)))?;
    // `create_directory` with the mode 0700 less the umask.
    elab.elaborate_decl(
        "proc create_private_directory (a : Auth) (cap : Cap a) (path : Bytes) : FS a (Result FileError Unit) visits [FS] = \
         Vis (FSOp a) (fs_resp a) (Result FileError Unit) (CreateDirectory a cap path True) \
           (\\r. Ret (FSOp a) (fs_resp a) (Result FileError Unit) r)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude create_private_directory failed: {}", e)))?;
    elab.elaborate_decl(
        "proc remove_file (a : Auth) (cap : Cap a) (path : Bytes) : FS a (Result FileError Unit) visits [FS] = \
         Vis (FSOp a) (fs_resp a) (Result FileError Unit) (RemoveFile a cap path) \
           (\\r. Ret (FSOp a) (fs_resp a) (Result FileError Unit) r)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude remove_file failed: {}", e)))?;
    elab.elaborate_decl(
        "proc remove_directory (a : Auth) (cap : Cap a) (recursive : Bool) (path : Bytes) : FS a (Result FileError Unit) visits [FS] = \
         Vis (FSOp a) (fs_resp a) (Result FileError Unit) (RemoveDirectory a cap recursive path) \
           (\\r. Ret (FSOp a) (fs_resp a) (Result FileError Unit) r)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude remove_directory failed: {}", e)))?;
    elab.elaborate_decl(
        "proc rename_file (a : Auth) (cap : Cap a) (from : Bytes) (to : Bytes) : FS a (Result FileError Unit) visits [FS] = \
         Vis (FSOp a) (fs_resp a) (Result FileError Unit) (Rename a cap from to) \
           (\\r. Ret (FSOp a) (fs_resp a) (Result FileError Unit) r)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude rename_file failed: {}", e)))?;
    elab.elaborate_decl(
        "proc create_symbolic_link (a : Auth) (cap : Cap a) (text : Bytes) (path : Bytes) : FS a (Result FileError Unit) visits [FS] = \
         Vis (FSOp a) (fs_resp a) (Result FileError Unit) (CreateSymbolicLink a cap text path) \
           (\\r. Ret (FSOp a) (fs_resp a) (Result FileError Unit) r)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude create_symbolic_link failed: {}", e)))?;
    elab.elaborate_decl(
        "proc create_hard_link (a : Auth) (cap : Cap a) (existing : Bytes) (path : Bytes) : FS a (Result FileError Unit) visits [FS] = \
         Vis (FSOp a) (fs_resp a) (Result FileError Unit) (CreateHardLink a cap existing path) \
           (\\r. Ret (FSOp a) (fs_resp a) (Result FileError Unit) r)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude create_hard_link failed: {}", e)))?;
    elab.elaborate_decl(
        "proc change_mode (a : Auth) (cap : Cap a) (path : Bytes) (mode : Int) : FS a (Result FileError Unit) visits [FS] = \
         Vis (FSOp a) (fs_resp a) (Result FileError Unit) (ChangeMode a cap path mode False) \
           (\\r. Ret (FSOp a) (fs_resp a) (Result FileError Unit) r)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude change_mode failed: {}", e)))?;
    elab.elaborate_decl(
        "proc set_times (a : Auth) (cap : Cap a) (path : Bytes) (accessed : FileTime) (modified : FileTime) : FS a (Result FileError Unit) visits [FS] = \
         Vis (FSOp a) (fs_resp a) (Result FileError Unit) (SetTimes a cap path accessed modified False) \
           (\\r. Ret (FSOp a) (fs_resp a) (Result FileError Unit) r)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude set_times failed: {}", e)))?;
    // `set_times` for the entry itself: a final link gets the times.
    elab.elaborate_decl(
        "proc set_entry_times (a : Auth) (cap : Cap a) (path : Bytes) (accessed : FileTime) (modified : FileTime) : FS a (Result FileError Unit) visits [FS] = \
         Vis (FSOp a) (fs_resp a) (Result FileError Unit) (SetTimes a cap path accessed modified True) \
           (\\r. Ret (FSOp a) (fs_resp a) (Result FileError Unit) r)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude set_entry_times failed: {}", e)))?;
    elab.elaborate_decl(
        "proc change_owner (a : Auth) (cap : Cap a) (path : Bytes) (owner : Option Int) (group : Option Int) : FS a (Result FileError Unit) visits [FS] = \
         Vis (FSOp a) (fs_resp a) (Result FileError Unit) (ChangeOwner a cap path owner group False) \
           (\\r. Ret (FSOp a) (fs_resp a) (Result FileError Unit) r)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude change_owner failed: {}", e)))?;
    // `change_owner` for the entry itself: a final link gets the numbers.
    elab.elaborate_decl(
        "proc change_entry_owner (a : Auth) (cap : Cap a) (path : Bytes) (owner : Option Int) (group : Option Int) : FS a (Result FileError Unit) visits [FS] = \
         Vis (FSOp a) (fs_resp a) (Result FileError Unit) (ChangeOwner a cap path owner group True) \
           (\\r. Ret (FSOp a) (fs_resp a) (Result FileError Unit) r)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude change_entry_owner failed: {}", e)))?;
    // `change_mode` for the entry itself: a final link is refused, not followed.
    elab.elaborate_decl(
        "proc change_entry_mode (a : Auth) (cap : Cap a) (path : Bytes) (mode : Int) : FS a (Result FileError Unit) visits [FS] = \
         Vis (FSOp a) (fs_resp a) (Result FileError Unit) (ChangeMode a cap path mode True) \
           (\\r. Ret (FSOp a) (fs_resp a) (Result FileError Unit) r)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude change_entry_mode failed: {}", e)))?;

    // The resource bracket is a HostIO surface rather than a nested FS tree:
    // the delayed body may compose ambient effects while the private resource
    // operations remain ordinary FS-family nodes in the existing coproduct.
    // The ambient algebra is the ONE closed three-way sum Console + Clock +
    // Entropy, represented as a nested binary coproduct. The nesting is a
    // representation detail: production callers reach it only through the
    // named ambient_console / ambient_clock / ambient_entropy injections
    // below, so no caller spells raw InL/InR topology.
    elab.elaborate_decl("const AmbientTailOp : Type = Coproduct ClockOp EntropyOp")
        .map_err(|e| ElabError::Internal(format!("prelude AmbientTailOp failed: {}", e)))?;
    elab.elaborate_decl(
        "fn ambient_tail_resp (op : AmbientTailOp) : Type = \
         resp_coproduct ClockOp EntropyOp clock_resp entropy_resp op",
    )
    .map_err(|e| ElabError::Internal(format!("prelude ambient_tail_resp failed: {}", e)))?;
    elab.elaborate_decl("const AmbientOp : Type = Coproduct ConsoleOp AmbientTailOp")
        .map_err(|e| ElabError::Internal(format!("prelude AmbientOp failed: {}", e)))?;
    elab.elaborate_decl(
        "fn ambient_resp (op : AmbientOp) : Type = \
         resp_coproduct ConsoleOp AmbientTailOp console_resp ambient_tail_resp op",
    )
    .map_err(|e| ElabError::Internal(format!("prelude ambient_resp failed: {}", e)))?;
    elab.elaborate_decl(
        "proc ambient_console (r : Type) (action : IO r) \
         : ITree AmbientOp ambient_resp r visits [Console] = \
         inject_l ConsoleOp AmbientTailOp console_resp ambient_tail_resp r action",
    )
    .map_err(|e| ElabError::Internal(format!("prelude ambient_console failed: {e}")))?;
    elab.elaborate_decl(
        "proc ambient_clock (r : Type) (action : ClockIO r) \
         : ITree AmbientOp ambient_resp r visits [Clock] = \
         inject_r ConsoleOp AmbientTailOp console_resp ambient_tail_resp r \
           (inject_l ClockOp EntropyOp clock_resp entropy_resp r action)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude ambient_clock failed: {e}")))?;
    elab.elaborate_decl(
        "proc ambient_entropy (r : Type) (action : EntropyIO r) \
         : ITree AmbientOp ambient_resp r visits [Entropy] = \
         inject_r ConsoleOp AmbientTailOp console_resp ambient_tail_resp r \
           (inject_r ClockOp EntropyOp clock_resp entropy_resp r action)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude ambient_entropy failed: {e}")))?;
    elab.elaborate_decl(
        "fn HostIO (a : Auth) (r : Type) : Type = \
         ITree (Coproduct (FSOp a) AmbientOp) \
           (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) r",
    )
    .map_err(|e| ElabError::Internal(format!("prelude HostIO failed: {}", e)))?;
    elab.elaborate_decl(
        "proc host_fs (a : Auth) (r : Type) (action : FS a r) \
         : HostIO a r visits [FS] = \
         inject_l (FSOp a) AmbientOp (fs_resp a) ambient_resp r action",
    )
    .map_err(|e| ElabError::Internal(format!("prelude host_fs failed: {e}")))?;
    Ok(())
}

#[inline(never)]
fn register_prelude_brackets(elab: &mut ElabEnv) -> Result<(), ElabError> {
    // Private resource protocol nodes. Only the checked brackets below name
    // acquisition producers; all private constructor spellings and raw
    // acquisition helpers are removed from the public global-name map afterward.
    elab.elaborate_decl(
        "proc private_resource_acquire (a : Auth) (cap : Cap a) (path : Bytes) (mode : ResourceOpenMode) : HostIO a (Result FileError (Resource ResourceKind.FsHandle)) visits [FS] = \
         Vis (Coproduct (FSOp a) AmbientOp) \
           (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
           (Result FileError (Resource ResourceKind.FsHandle)) \
           (InL (FSOp a) AmbientOp (PrivateFsOpen a cap path mode)) \
           (\\r. Ret (Coproduct (FSOp a) AmbientOp) \
             (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
             (Result FileError (Resource ResourceKind.FsHandle)) r)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude resource acquire failed: {e}")))?;
    elab.elaborate_decl(
        "proc resourceMetadata (a : Auth) (resource : Resource ResourceKind.FsHandle) : HostIO a (Result ResourceError FileMetadata) visits [FS] = \
         Vis (Coproduct (FSOp a) AmbientOp) \
           (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
           (Result ResourceError FileMetadata) \
           (InL (FSOp a) AmbientOp (PrivateFsHandleMetadata a resource)) \
           (\\r. Ret (Coproduct (FSOp a) AmbientOp) \
             (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
             (Result ResourceError FileMetadata) r)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude resourceMetadata failed: {e}")))?;
    elab.elaborate_decl(
        "proc release (a : Auth) (resource : Resource ResourceKind.FsHandle) : HostIO a (Result ResourceError Unit) visits [FS] = \
         Vis (Coproduct (FSOp a) AmbientOp) \
           (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
           (Result ResourceError Unit) \
           (InL (FSOp a) AmbientOp (PrivateResourceRelease a ResourceKind.FsHandle resource)) \
           (\\r. Ret (Coproduct (FSOp a) AmbientOp) \
             (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
             (Result ResourceError Unit) r)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude release failed: {e}")))?;
    elab.elaborate_decl(
        "fn resource_settle_ok_error_for (o : Type) (e : Type) (r : Type) (value : r) \
           (release_error : ResourceError) \
           : Result o (ResourceBracketResult e r) = \
         match release_error { \
           ResourceHostIO io |-> Ok o (ResourceBracketResult e r) (ResourceBracketReleaseError e r (ResourceHostIO io)); \
           Closed |-> Ok o (ResourceBracketResult e r) (ResourceBracketOk e r value); \
           MalformedResource |-> Ok o (ResourceBracketResult e r) (ResourceBracketReleaseError e r MalformedResource); \
           RightNotHeld required held |-> Ok o (ResourceBracketResult e r) (ResourceBracketReleaseError e r (RightNotHeld required held)); \
           ReleaseFailed kind identity io |-> Ok o (ResourceBracketResult e r) (ResourceBracketReleaseError e r (ReleaseFailed kind identity io)); \
           ResourceKindMismatch expected actual |-> Ok o (ResourceBracketResult e r) (ResourceBracketReleaseError e r (ResourceKindMismatch expected actual)); \
           BufferLimit |-> Ok o (ResourceBracketResult e r) (ResourceBracketReleaseError e r BufferLimit); \
           AllocationFailed |-> Ok o (ResourceBracketResult e r) (ResourceBracketReleaseError e r AllocationFailed); \
           InvalidOffset |-> Ok o (ResourceBracketResult e r) (ResourceBracketReleaseError e r InvalidOffset); \
           InvalidBounds |-> Ok o (ResourceBracketResult e r) (ResourceBracketReleaseError e r InvalidBounds); \
           NoProgress |-> Ok o (ResourceBracketResult e r) (ResourceBracketReleaseError e r NoProgress); \
           MappingLimit |-> Ok o (ResourceBracketResult e r) (ResourceBracketReleaseError e r MappingLimit) \
         }",
    )
    .map_err(|e| {
        ElabError::Internal(format!("prelude resource_settle_ok_error_for failed: {e}"))
    })?;
    elab.elaborate_decl(
        "fn resource_settle_body_error_for (o : Type) (e : Type) (r : Type) (body_error : e) \
           (release_error : ResourceError) \
           : Result o (ResourceBracketResult e r) = \
         match release_error { \
           ResourceHostIO io |-> Ok o (ResourceBracketResult e r) (ResourceBracketBodyAndReleaseError e r body_error (ResourceHostIO io)); \
           Closed |-> Ok o (ResourceBracketResult e r) (ResourceBracketBodyError e r body_error); \
           MalformedResource |-> Ok o (ResourceBracketResult e r) (ResourceBracketBodyAndReleaseError e r body_error MalformedResource); \
           RightNotHeld required held |-> Ok o (ResourceBracketResult e r) (ResourceBracketBodyAndReleaseError e r body_error (RightNotHeld required held)); \
           ReleaseFailed kind identity io |-> Ok o (ResourceBracketResult e r) (ResourceBracketBodyAndReleaseError e r body_error (ReleaseFailed kind identity io)); \
           ResourceKindMismatch expected actual |-> Ok o (ResourceBracketResult e r) (ResourceBracketBodyAndReleaseError e r body_error (ResourceKindMismatch expected actual)); \
           BufferLimit |-> Ok o (ResourceBracketResult e r) (ResourceBracketBodyAndReleaseError e r body_error BufferLimit); \
           AllocationFailed |-> Ok o (ResourceBracketResult e r) (ResourceBracketBodyAndReleaseError e r body_error AllocationFailed); \
           InvalidOffset |-> Ok o (ResourceBracketResult e r) (ResourceBracketBodyAndReleaseError e r body_error InvalidOffset); \
           InvalidBounds |-> Ok o (ResourceBracketResult e r) (ResourceBracketBodyAndReleaseError e r body_error InvalidBounds); \
           NoProgress |-> Ok o (ResourceBracketResult e r) (ResourceBracketBodyAndReleaseError e r body_error NoProgress); \
           MappingLimit |-> Ok o (ResourceBracketResult e r) (ResourceBracketBodyAndReleaseError e r body_error MappingLimit) \
         }",
    )
    .map_err(|e| {
        ElabError::Internal(format!("prelude resource_settle_body_error_for failed: {e}"))
    })?;
    elab.elaborate_decl(
        "fn resource_settle_ok_for (o : Type) (e : Type) (r : Type) (value : r) \
           (settled : Result ResourceError Unit) \
           : Result o (ResourceBracketResult e r) = \
         match settled { \
           Ok unit |-> Ok o (ResourceBracketResult e r) (ResourceBracketOk e r value); \
           Err release_error |-> resource_settle_ok_error_for o e r value release_error \
         }",
    )
    .map_err(|e| ElabError::Internal(format!("prelude resource_settle_ok_for failed: {e}")))?;
    elab.elaborate_decl(
        "fn resource_settle_err_for (o : Type) (e : Type) (r : Type) (body_error : e) \
           (settled : Result ResourceError Unit) \
           : Result o (ResourceBracketResult e r) = \
         match settled { \
           Ok unit |-> Ok o (ResourceBracketResult e r) (ResourceBracketBodyError e r body_error); \
           Err release_error |-> resource_settle_body_error_for o e r body_error release_error \
         }",
    )
    .map_err(|e| ElabError::Internal(format!("prelude resource_settle_err_for failed: {e}")))?;
    elab.elaborate_decl(
        "fn resource_settle_result_for (o : Type) (e : Type) (r : Type) \
           (body_result : ResourceBodyResult e r) \
           (settled : Result ResourceError Unit) \
           : Result o (ResourceBracketResult e r) = \
         match body_result { \
           ResourceBodyOk value |-> resource_settle_ok_for o e r value settled; \
           ResourceBodyErr body_error |-> resource_settle_err_for o e r body_error settled \
         }",
    )
    .map_err(|e| ElabError::Internal(format!("prelude resource_settle_result_for failed: {e}")))?;
    elab.elaborate_decl(
        "fn resource_settle_ok_error (e : Type) (r : Type) (value : r) \
           (release_error : ResourceError) \
           : Result FileError (ResourceBracketResult e r) = \
         resource_settle_ok_error_for FileError e r value release_error",
    )
    .map_err(|e| ElabError::Internal(format!("prelude resource_settle_ok_error failed: {e}")))?;
    elab.elaborate_decl(
        "fn resource_settle_body_error (e : Type) (r : Type) (body_error : e) \
           (release_error : ResourceError) \
           : Result FileError (ResourceBracketResult e r) = \
         resource_settle_body_error_for FileError e r body_error release_error",
    )
    .map_err(|e| ElabError::Internal(format!("prelude resource_settle_body_error failed: {e}")))?;
    elab.elaborate_decl(
        "fn resource_settle_ok (e : Type) (r : Type) (value : r) \
           (settled : Result ResourceError Unit) \
           : Result FileError (ResourceBracketResult e r) = \
         resource_settle_ok_for FileError e r value settled",
    )
    .map_err(|e| ElabError::Internal(format!("prelude resource_settle_ok failed: {e}")))?;
    elab.elaborate_decl(
        "fn resource_settle_err (e : Type) (r : Type) (body_error : e) \
           (settled : Result ResourceError Unit) \
           : Result FileError (ResourceBracketResult e r) = \
         resource_settle_err_for FileError e r body_error settled",
    )
    .map_err(|e| ElabError::Internal(format!("prelude resource_settle_err failed: {e}")))?;
    elab.elaborate_decl(
        "fn resource_settle_result (e : Type) (r : Type) \
           (body_result : ResourceBodyResult e r) \
           (settled : Result ResourceError Unit) \
           : Result FileError (ResourceBracketResult e r) = \
         resource_settle_result_for FileError e r body_result settled",
    )
    .map_err(|e| ElabError::Internal(format!("prelude resource_settle_result failed: {e}")))?;
    elab.elaborate_decl(
        "proc release_if_live (a : Auth) (o : Type) (e : Type) (r : Type) \
           (kind : ResourceKind) (resource : Resource kind) \
           (body_result : ResourceBodyResult e r) \
           : HostIO a (Result o (ResourceBracketResult e r)) visits [FS] = \
         Vis (Coproduct (FSOp a) AmbientOp) \
           (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
           (Result o (ResourceBracketResult e r)) \
           (InL (FSOp a) AmbientOp (PrivateBracketRelease a kind resource)) \
           (\\settled. Ret (Coproduct (FSOp a) AmbientOp) \
             (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
             (Result o (ResourceBracketResult e r)) \
             (resource_settle_result_for o e r body_result settled))",
    )
    .map_err(|e| ElabError::Internal(format!("prelude release_if_live failed: {e}")))?;
    elab.elaborate_decl(
        "proc private_with_resource_after_open (a : Auth) (e : Type) (r : Type) \
           (body : Resource ResourceKind.FsHandle -> HostIO a (ResourceBodyResult e r)) \
           (acquired : Result FileError (Resource ResourceKind.FsHandle)) \
           : HostIO a (Result FileError (ResourceBracketResult e r)) visits [FS] = \
         match acquired { \
           Err open_error |-> Ret (Coproduct (FSOp a) AmbientOp) \
             (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
             (Result FileError (ResourceBracketResult e r)) \
             (Err FileError (ResourceBracketResult e r) open_error); \
           Ok resource |-> bind (Coproduct (FSOp a) AmbientOp) \
             (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
             (ResourceBodyResult e r) \
             (Result FileError (ResourceBracketResult e r)) \
             (body resource) \
             (\\body_result. release_if_live a FileError e r ResourceKind.FsHandle resource body_result) \
         }",
    )
    .map_err(|e| {
        ElabError::Internal(format!(
            "prelude private_with_resource_after_open failed: {e}"
        ))
    })?;
    elab.elaborate_decl(
        "proc withResource (a : Auth) (e : Type) (r : Type) \
           (cap : Cap a) (path : Bytes) (mode : ResourceOpenMode) \
           (body : Resource ResourceKind.FsHandle -> HostIO a (ResourceBodyResult e r)) \
           : HostIO a (Result FileError (ResourceBracketResult e r)) visits [FS] = \
         Vis (Coproduct (FSOp a) AmbientOp) \
           (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
           (Result FileError (ResourceBracketResult e r)) \
           (InL (FSOp a) AmbientOp (PrivateFsOpen a cap path mode)) \
           (\\acquired. private_with_resource_after_open a e r body acquired)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude withResource failed: {e}")))?;
    // A standard stream, held as the open file that it stands for. The row names
    // `Console`, since the operation's own label, `FS`, does not say that the
    // program looks at a stream.
    elab.elaborate_decl(
        "proc private_with_standard_stream_after_open (a : Auth) (e : Type) (r : Type) \
           (body : Resource ResourceKind.FsHandle -> HostIO a (ResourceBodyResult e r)) \
           (acquired : Result IOError (Resource ResourceKind.FsHandle)) \
           : HostIO a (Result IOError (ResourceBracketResult e r)) visits [FS] = \
         match acquired { \
           Err open_error |-> Ret (Coproduct (FSOp a) AmbientOp) \
             (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
             (Result IOError (ResourceBracketResult e r)) \
             (Err IOError (ResourceBracketResult e r) open_error); \
           Ok resource |-> bind (Coproduct (FSOp a) AmbientOp) \
             (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
             (ResourceBodyResult e r) \
             (Result IOError (ResourceBracketResult e r)) \
             (body resource) \
             (\\body_result. release_if_live a IOError e r ResourceKind.FsHandle resource body_result) \
         }",
    )
    .map_err(|e| {
        ElabError::Internal(format!(
            "prelude private_with_standard_stream_after_open failed: {e}"
        ))
    })?;
    elab.elaborate_decl(
        "proc withStandardStream (a : Auth) (e : Type) (r : Type) (stream : Stream) \
           (body : Resource ResourceKind.FsHandle -> HostIO a (ResourceBodyResult e r)) \
           : HostIO a (Result IOError (ResourceBracketResult e r)) visits [Console, FS] = \
         Vis (Coproduct (FSOp a) AmbientOp) \
           (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
           (Result IOError (ResourceBracketResult e r)) \
           (InL (FSOp a) AmbientOp (PrivateFsOpenStandardStream a stream)) \
           (\\acquired. private_with_standard_stream_after_open a e r body acquired)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude withStandardStream failed: {e}")))?;
    elab.elaborate_decl(
        "proc private_with_directory_after_open (a : Auth) (e : Type) (r : Type) \
           (body : DirectoryHandle -> HostIO a (ResourceBodyResult e r)) \
           (acquired : Result FileError (Resource ResourceKind.FsHandle)) \
           : HostIO a (Result FileError (ResourceBracketResult e r)) visits [FS] = \
         match acquired { \
           Err open_error |-> Ret (Coproduct (FSOp a) AmbientOp) \
             (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
             (Result FileError (ResourceBracketResult e r)) \
             (Err FileError (ResourceBracketResult e r) open_error); \
           Ok resource |-> bind (Coproduct (FSOp a) AmbientOp) \
             (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
             (ResourceBodyResult e r) \
             (Result FileError (ResourceBracketResult e r)) \
             (body (PrivateDirectoryHandle resource)) \
             (\\body_result. release_if_live a FileError e r ResourceKind.FsHandle resource body_result) \
         }",
    )
    .map_err(|e| {
        ElabError::Internal(format!(
            "prelude private_with_directory_after_open failed: {e}"
        ))
    })?;
    elab.elaborate_decl(
        "proc withDirectory (a : Auth) (e : Type) (r : Type) \
           (cap : Cap a) (path : Bytes) \
           (body : DirectoryHandle -> HostIO a (ResourceBodyResult e r)) \
           : HostIO a (Result FileError (ResourceBracketResult e r)) visits [FS] = \
         Vis (Coproduct (FSOp a) AmbientOp) \
           (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
           (Result FileError (ResourceBracketResult e r)) \
           (InL (FSOp a) AmbientOp (PrivateFsOpenDirectory a cap path)) \
           (\\acquired. private_with_directory_after_open a e r body acquired)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude withDirectory failed: {e}")))?;
    // Spec 38 §1.14.3. The body gets a capability, and the end of the bracket
    // releases the directory behind it, which ends the capability as well.
    elab.elaborate_decl(
        "proc private_with_capability_after_open (a : Auth) (e : Type) (r : Type) \
           (body : Cap a -> HostIO a (ResourceBodyResult e r)) \
           (acquired : Result FileError (DirectoryGrant a)) \
           : HostIO a (Result FileError (ResourceBracketResult e r)) visits [FS] = \
         match acquired { \
           Err open_error |-> Ret (Coproduct (FSOp a) AmbientOp) \
             (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
             (Result FileError (ResourceBracketResult e r)) \
             (Err FileError (ResourceBracketResult e r) open_error); \
           Ok grant |-> match grant { \
             PrivateDirectoryGrant resource inner |-> bind (Coproduct (FSOp a) AmbientOp) \
               (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
               (ResourceBodyResult e r) \
               (Result FileError (ResourceBracketResult e r)) \
               (body inner) \
               (\\body_result. release_if_live a FileError e r ResourceKind.FsHandle resource body_result) \
           } \
         }",
    )
    .map_err(|e| {
        ElabError::Internal(format!(
            "prelude private_with_capability_after_open failed: {e}"
        ))
    })?;
    for (name, entry) in [("withCapabilityAt", "False"), ("withEntryCapabilityAt", "True")] {
        elab.elaborate_decl(&format!(
            "proc {name} (a : Auth) (e : Type) (r : Type) \
               (cap : Cap a) (path : Bytes) \
               (body : Cap a -> HostIO a (ResourceBodyResult e r)) \
               : HostIO a (Result FileError (ResourceBracketResult e r)) visits [FS] = \
             Vis (Coproduct (FSOp a) AmbientOp) \
               (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
               (Result FileError (ResourceBracketResult e r)) \
               (InL (FSOp a) AmbientOp (PrivateFsEnterDirectory a cap path {entry})) \
               (\\acquired. private_with_capability_after_open a e r body acquired)"
        ))
        .map_err(|e| ElabError::Internal(format!("prelude {name} failed: {e}")))?;
    }
    elab.elaborate_decl(
        "proc private_with_buffer_after_allocate (a : Auth) (e : Type) (r : Type) \
           (capacity : Int) \
           (body : BufferHandle -> HostIO a (ResourceBodyResult e r)) \
           (acquired : Result ResourceError (Resource ResourceKind.Buffer)) \
           : HostIO a (Result ResourceError (ResourceBracketResult e r)) visits [FS] = \
         match acquired { \
           Err allocate_error |-> Ret (Coproduct (FSOp a) AmbientOp) \
             (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
             (Result ResourceError (ResourceBracketResult e r)) \
             (Err ResourceError (ResourceBracketResult e r) allocate_error); \
           Ok resource |-> bind (Coproduct (FSOp a) AmbientOp) \
             (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
             (ResourceBodyResult e r) \
             (Result ResourceError (ResourceBracketResult e r)) \
             (body (PrivateBufferHandle resource capacity)) \
             (\\body_result. release_if_live a ResourceError e r ResourceKind.Buffer resource body_result) \
         }",
    )
    .map_err(|e| {
        ElabError::Internal(format!(
            "prelude private_with_buffer_after_allocate failed: {e}"
        ))
    })?;
    elab.elaborate_decl(
        "proc withBuffer (a : Auth) (e : Type) (r : Type) (capacity : Int) \
           (body : BufferHandle -> HostIO a (ResourceBodyResult e r)) \
           : HostIO a (Result ResourceError (ResourceBracketResult e r)) visits [FS] = \
         Vis (Coproduct (FSOp a) AmbientOp) \
           (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
           (Result ResourceError (ResourceBracketResult e r)) \
           (InL (FSOp a) AmbientOp (PrivateBufferAllocate a capacity)) \
           (\\acquired. private_with_buffer_after_allocate a e r capacity body acquired)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude withBuffer failed: {e}")))?;
    Ok(())
}

#[inline(never)]
fn register_prelude_program(elab: &mut ElabEnv, auth_t: &Term, cap_id: GlobalId) -> Result<(), ElabError> {
    // ABI-S6 ResourceKind.Mapping uses the same checked bracket and opaque-resource lifetime
    // as ResourceKind.Buffer while keeping its mapping token private. Each access passes its
    // immutable window directly to the frozen read/write operation.
    elab.elaborate_decl(
        "proc private_with_mapping_after_allocate (a : Auth) (e : Type) (r : Type) \
           (length : Int) (body : MappingHandle -> HostIO a (ResourceBodyResult e r)) \
           (acquired : Result ResourceError (Resource ResourceKind.Mapping)) \
           : HostIO a (Result ResourceError (ResourceBracketResult e r)) visits [FS] = \
         match acquired { \
           Err allocate_error |-> Ret (Coproduct (FSOp a) AmbientOp) \
             (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
             (Result ResourceError (ResourceBracketResult e r)) \
             (Err ResourceError (ResourceBracketResult e r) allocate_error); \
           Ok resource |-> bind (Coproduct (FSOp a) AmbientOp) \
             (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
             (ResourceBodyResult e r) (Result ResourceError (ResourceBracketResult e r)) \
             (body (PrivateMappingHandle resource (MkMappingExtent length))) \
             (\\body_result. release_if_live a ResourceError e r ResourceKind.Mapping resource body_result) \
         }",
    )
    .map_err(|e| {
        ElabError::Internal(format!(
            "prelude private_with_mapping_after_allocate failed: {e}"
        ))
    })?;
    elab.elaborate_decl(
        "proc withMapping (a : Auth) (e : Type) (r : Type) \
           (source : MappingSource) (protection : MappingProt) \
           (body : MappingHandle -> HostIO a (ResourceBodyResult e r)) \
           : HostIO a (Result ResourceError (ResourceBracketResult e r)) visits [FS] = \
         match source { \
           Anonymous length |-> Vis (Coproduct (FSOp a) AmbientOp) \
             (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
             (Result ResourceError (ResourceBracketResult e r)) \
             (InL (FSOp a) AmbientOp (PrivateMappingAllocate a length protection)) \
             (\\acquired. private_with_mapping_after_allocate a e r length body acquired); \
           FileBacked file length |-> Vis (Coproduct (FSOp a) AmbientOp) \
             (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
             (Result ResourceError (ResourceBracketResult e r)) \
             (InL (FSOp a) AmbientOp \
               (PrivateMappingAcquireFile a file length protection)) \
             (\\acquired. private_with_mapping_after_allocate a e r length body acquired) \
         }",
    )
    .map_err(|e| ElabError::Internal(format!("prelude withMapping failed: {e}")))?;
    register_resource_bracket_laws(elab)?;
    register_post_bracket_io(elab)?;
    process::register_prelude_process(elab)?;
    net::register_prelude_net(elab)?;
    readiness::register_operations(elab)?;
    system::register_operations(elab)?;

    // Scope both private families only after the checked buffer helpers have
    // used their original bare bindings, but before their IDs are hidden.
    // The hide step below must select their qualified bindings so even a
    // qualified source path cannot construct or project these private values.
    for name in ["BufferSpan", "TransferCount", "DirectoryHandle", "DirectoryGrant"] {
        let parent_id = elab.globals[name];
        elab.module_state.scope_constructor_family(
            &elab.env,
            &mut elab.globals,
            parent_id,
            name,
        )?;
    }

    let plan_id = elab.globals["SpawnPlan"];
    elab.module_state.scope_constructor_family(
        &elab.env, &mut elab.globals, plan_id, "SpawnPlan",
    )?;

    // No raw acquire or representation constructor is a public Ken identity.
    // Their GlobalIds remain reachable only through the checked definitions
    // above and the immutable `PreludeEnv` driver record.
    let private_names = [
        "PrivateFsOpen",
        "PrivateFsOpenDirectory",
        "PrivateFsEnterDirectory",
        "PrivateFsReadDirectoryBatch",
        "PrivateFsHandleMetadata",
        "PrivateBufferAllocate",
        "PrivateFsReadAt",
        "PrivateFsWriteAt",
        "PrivateFsReadNext",
        "PrivateFsWriteNext",
        "PrivateBufferFreeze",
        "PrivateMappingAllocate",
        "PrivateMappingReadView",
        "PrivateMappingWriteView",
        "PrivateMappingAcquireFile",
        "PrivateProcessPlanOpen",
        "PrivateProcessPlanPush",
        "PrivateProcessSpawn",
        "PrivateProcessTakePipeWrite",
        "PrivateProcessTakePipeRead",
        "PrivateProcessWait",
        "PrivateResourceStreamRead",
        "PrivateResourceStreamWrite",
        "PrivateProcessSignal",
        "PrivateProcessChangeNiceness",
        "PrivateNetListen",
        "PrivateNetAccept",
        "PrivateNetConnect",
        "PrivateNetReceive",
        "PrivateNetSend",
        "PrivateNetShutdown",
        "PrivateNetLocalAddress",
        "PrivateFsSetLength",
        "PrivateFsSync",
        "PrivateNetDatagramBind",
        "PrivateNetDatagramSendTo",
        "PrivateNetDatagramReceiveFrom",
        "PrivateNetDatagramLocalAddress",
        "PrivateNetListenReusable",
        "PrivateNetStreamOptionSet",
        "PrivateNetStreamOptionGet",
        "PrivateResolveName",
        "PrivateReadinessOpen",
        "PrivateReadinessRegister",
        "PrivateReadinessDeregister",
        "PrivateReadinessWait",
        "PrivateNetAcceptNonblocking",
        "PrivateNetReceiveNonblocking",
        "PrivateNetSendNonblocking",
        "PrivateNetDatagramSendToNonblocking",
        "PrivateNetDatagramReceiveFromNonblocking",
        "PrivateReadinessRearm",
        "PrivateEventCounterOpen",
        "PrivateEventCounterAdd",
        "PrivateEventCounterTake",
        "PrivateMonotonicTimerOpen",
        "PrivateMonotonicTimerArm",
        "PrivateMonotonicTimerDisarm",
        "PrivateMonotonicTimerTake",
        "PrivateSignalClaimOpen",
        "PrivateSignalClaimTake",
        "PrivateBufferThaw",
        "PrivateSystemNames",
        "PrivateSystemProcessors",
        "PrivateSystemIdentity",
        "PrivateSystemUser",
        "PrivateSystemGroup",
        "PrivateSystemUserGroups",
        "PrivateSystemNiceness",
        "PrivateFsOpenStandardStream",
        "private_with_standard_stream_after_open",
        "private_thaw_refused",
        "private_net_error",
        "private_net_after_acquire",
        "private_readiness_after_acquire",
        "private_event_counter_after_acquire",
        "private_monotonic_timer_after_acquire",
        "private_signal_claim_after_acquire",
        "SpawnPlan.PrivateSpawnPlan",
        "private_process_error",
        "private_process_read_result",
        "process_stdio_scalar",
        "process_signal_scalar",
        "private_niceness_lowers",
        "private_niceness_amount",
        "private_process_then",
        "private_process_push_arguments",
        "private_process_push_environment",
        "private_process_push_stdio",
        "private_process_after_push",
        "private_process_after_open",
        "private_process_release_child",
        "PrivateMappingHandle",
        "mapping_handle_resource",
        "mapping_handle_length",
        "mapping_window_start",
        "mapping_window_length",
        "PrivateBufferHandle",
        "DirectoryHandle.PrivateDirectoryHandle",
        "directory_handle_resource",
        "private_with_directory_after_open",
        "DirectoryGrant",
        "DirectoryGrant.PrivateDirectoryGrant",
        "private_with_capability_after_open",
        "BufferSpan.PrivateBufferSpan",
        "TransferCount.PrivateTransferCount",
        "buffer_handle_resource",
        "buffer_handle_capacity",
        "buffer_span_origin",
        "write_all_advance_span",
        "PrivateResourceRelease",
        "PrivateBracketRelease",
        "PrivateResourceTraceIdentity",
        "private_resource_acquire",
        "private_with_resource_after_open",
        "private_with_buffer_after_allocate",
        "private_with_mapping_after_allocate",
        "private_resource_release_result",
        "private_read_at_result",
        "private_read_at_admit_window",
        "private_read_at_positive",
        "buffer_min_int",
        "private_write_all_fuel",
        "private_write_all_after_wrote",
        "private_write_all_step",
        "private_write_all_next",
        "write_all_refl",
        "resource_refl",
        "resource_settle_ok_error_for",
        "resource_settle_body_error_for",
        "resource_settle_ok_for",
        "resource_settle_err_for",
        "resource_settle_result_for",
        "release_if_live",
    ];

    // Program-I I-1 entrypoint ABI. These are ordinary, kernel-checked Ken
    // declarations: the host runner knows their fixed shape, but no kernel
    // rule or trusted primitive is added for them.
    elab.elaborate_decl("data ExitCode = Success | Failure UInt8")
        .map_err(|e| ElabError::Internal(format!("prelude ExitCode failed: {}", e)))?;
    elab.elaborate_decl(
        "data ProcessInput = MkProcessInput (List Bytes) (List (Prod Bytes Bytes)) Bytes",
    )
    .map_err(|e| ElabError::Internal(format!("prelude ProcessInput failed: {}", e)))?;

    // The surface `data` helper cannot currently express this constructor
    // field because `Cap` is indexed by the value-level `Auth` family. Use
    // the ordinary kernel inductive API, exactly as `FSOp` above does; this is
    // still a checked inductive and adds no primitive or trusted rule.
    let program_caps_id = declare_inductive(&mut elab.env, |_id| InductiveSpec {
        level_params: vec![],
        params: vec![auth_t.clone()],
        indices: vec![],
        level: Level::Zero,
        constructors: vec![CtorSpec {
            args: vec![Term::app(Term::const_(cap_id, vec![]), Term::var(0))],
            target_indices: vec![],
        }],
    })
    .map_err(|e| ElabError::Internal(format!("prelude ProgramCaps failed: {e}")))?;
    elab.globals.insert("ProgramCaps".into(), program_caps_id);
    let program_caps_ctor = elab
        .env
        .inductive(program_caps_id)
        .and_then(|ind| ind.constructors.first())
        .map(|ctor| ctor.id)
        .ok_or_else(|| ElabError::Internal("prelude: MkProgramCaps missing".into()))?;
    elab.globals
        .insert("MkProgramCaps".into(), program_caps_ctor);

    elab.elaborate_decl(
        "fn host_exit (a : Auth) (code : ExitCode) : HostIO a ExitCode = \
         Ret (Coproduct (FSOp a) AmbientOp) \
           (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
           ExitCode code",
    )
    .map_err(|e| ElabError::Internal(format!("prelude host_exit failed: {}", e)))?;
    elab.elaborate_decl(
        "proc host_console (a : Auth) (r : Type) (action : IO r) \
         : HostIO a r visits [Console] = \
         inject_r (FSOp a) AmbientOp (fs_resp a) ambient_resp r \
           (ambient_console r action)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude host_console failed: {}", e)))?;
    elab.elaborate_decl(
        "proc host_clock (a : Auth) (r : Type) (action : ClockIO r) \
         : HostIO a r visits [Clock] = \
         inject_r (FSOp a) AmbientOp (fs_resp a) ambient_resp r \
           (ambient_clock r action)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude host_clock failed: {}", e)))?;
    elab.elaborate_decl(
        "proc host_entropy (a : Auth) (r : Type) (action : EntropyIO r) \
         : HostIO a r visits [Entropy] = \
         inject_r (FSOp a) AmbientOp (fs_resp a) ambient_resp r \
           (ambient_entropy r action)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude host_entropy failed: {}", e)))?;
    elab.elaborate_decl(
        "proc host_program_then (a : Auth) (action : IO Unit) (code : ExitCode) \
         : HostIO a ExitCode visits [Console] = \
         bind (Coproduct (FSOp a) AmbientOp) \
           (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
           Unit ExitCode \
           (host_console a Unit action) \
           (\\_. host_exit a code)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude host_program_then failed: {}", e)))?;
    elab.elaborate_decl(
        "proc host_program (a : Auth) (action : IO Unit) : HostIO a ExitCode visits [Console] = \
         host_program_then a action Success",
    )
    .map_err(|e| ElabError::Internal(format!("prelude host_program failed: {}", e)))?;
    elab.elaborate_decl(
        "fn host_pure (a : Auth) (r : Type) (x : r) : HostIO a r = \
         Ret (Coproduct (FSOp a) AmbientOp) \
           (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) r x",
    )
    .map_err(|e| ElabError::Internal(format!("prelude host_pure failed: {e}")))?;
    elab.elaborate_decl(
        "fn host_bind (a : Auth) (x : Type) (y : Type) (m : HostIO a x) \
           (k : x → HostIO a y) : HostIO a y = \
         bind (Coproduct (FSOp a) AmbientOp) \
           (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) x y m k",
    )
    .map_err(|e| ElabError::Internal(format!("prelude host_bind failed: {e}")))?;

    // I-4 Option-(ii) program-facing wrappers. These are ordinary checked Ken
    // definitions over the unchanged authority-polymorphic I-3 producers.
    // Both only consume opaque capabilities. readFile remains polymorphic;
    // writeFile's FullAccess argument is the security-critical static write gate.
    // Only the directory brackets above give out a capability (spec 62 §3.3).
    elab.elaborate_decl(
        "proc readFile (a : Auth) (cap : Cap a) (path : Bytes) \
         : FS a (Result FileError Bytes) visits [FS] = \
         read_bytes a cap path",
    )
    .map_err(|e| ElabError::Internal(format!("prelude readFile failed: {e}")))?;
    elab.elaborate_decl(
        "proc writeFile (cap : Cap FullAccess) (path : Bytes) \
         (policy : CreatePolicy) (contents : Bytes) \
         : FS FullAccess (Result FileError Unit) visits [FS] = \
         write_file FullAccess cap path policy contents",
    )
    .map_err(|e| ElabError::Internal(format!("prelude writeFile failed: {e}")))?;

    // The host model speaks about the private operations and about the wrappers
    // above, so the private names are hidden after it.
    let model_names = host_model::register(elab)?;
    let private_names: Vec<&str> = private_names
        .into_iter()
        .chain(model_names.iter().map(String::as_str))
        .collect();
    elab.module_state
        .hide_prelude_names(&mut elab.globals, &private_names)?;
    Ok(())
}

#[inline(never)]
fn register_prelude_resource_protocol(elab: &mut ElabEnv, auth_t: &Term, cap_id: GlobalId) -> Result<(), ElabError> {
    register_prelude_fs_operations(elab)?;

    register_prelude_brackets(elab)?;

    register_prelude_program(elab, auth_t, cap_id)?;

    Ok(())
}

struct PreludeCoreIds {
    nat_id: GlobalId,
    zero_id: GlobalId,
    suc_id: GlobalId,
    list_id: GlobalId,
    nil_id: GlobalId,
    cons_id: GlobalId,
    option_id: GlobalId,
    none_id: GlobalId,
    some_id: GlobalId,
    result_id: GlobalId,
    err_id: GlobalId,
    ok_id: GlobalId,
    prod_id: GlobalId,
    mkprod_id: GlobalId,
    equal_id: GlobalId,
    empty_id: GlobalId,
    and_id: GlobalId,
    issorted_id: GlobalId,
    perm_id: GlobalId,
    byte_length_id: GlobalId,
    char_length_id: GlobalId,
    string_to_list_char_id: GlobalId,
    list_char_to_string_id: GlobalId,
    unit_id: GlobalId,
    mkunit_id: GlobalId,
    bool_id: GlobalId,
    true_id: GlobalId,
    false_id: GlobalId,
    stream_id: GlobalId,
    stdin_id: GlobalId,
    stdout_id: GlobalId,
    stderr_id: GlobalId,
    console_op_id: GlobalId,
    read_id: GlobalId,
    write_id: GlobalId,
    flush_id: GlobalId,
    is_terminal_id: GlobalId,
    instant_id: GlobalId,
    mkinstant_id: GlobalId,
    clock_op_id: GlobalId,
    wall_now_id: GlobalId,
    read_result_id: GlobalId,
    chunk_id: GlobalId,
    eof_id: GlobalId,
    itree_id: GlobalId,
    ret_id: GlobalId,
    vis_id: GlobalId,
    io_id: GlobalId,
    print_line_id: GlobalId,
    mkdecimalpair_id: GlobalId,
    state_op_id: GlobalId,
    get_id: GlobalId,
    put_id: GlobalId,
    coproduct_id: GlobalId,
    inl_id: GlobalId,
    inr_id: GlobalId,
    resp_state_id: GlobalId,
    resp_coproduct_id: GlobalId,
    bind_id: GlobalId,
    run_state_id: GlobalId,
    get_fn_id: GlobalId,
    put_fn_id: GlobalId,
    inject_l_id: GlobalId,
    inject_r_id: GlobalId,
}

#[inline(never)]
fn register_prelude_core(elab: &mut ElabEnv) -> Result<PreludeCoreIds, ElabError> {
    let omega0 = Term::omega(Level::Zero);
    let type0 = Term::ty(Level::Zero);

    register_prelude_inductives(elab)?;

    let lookup = |name: &str| prelude_registered_id(elab, name);

    let nat_id = lookup("Nat")?;
    let zero_id = lookup("Zero")?;
    let suc_id = lookup("Suc")?;
    let list_id = lookup("List")?;
    let nil_id = lookup("Nil")?;
    let cons_id = lookup("Cons")?;
    let option_id = lookup("Option")?;
    let none_id = lookup("None")?;
    let some_id = lookup("Some")?;
    let result_id = lookup("Result")?;
    let err_id = lookup("Err")?;
    let ok_id = lookup("Ok")?;
    let prod_id = lookup("Prod")?;
    let mkprod_id = lookup("MkProd")?;
    // VAL1-surface inductives (declared before lookup closure above).
    let unit_id = lookup("Unit")?;
    let mkunit_id = lookup("MkUnit")?;
    let bool_id = lookup("Bool")?;
    let true_id = lookup("True")?;
    let false_id = lookup("False")?;
    let stream_id = lookup("Stream")?;
    let stdin_id = lookup("Stdin")?;
    let stdout_id = lookup("Stdout")?;
    let stderr_id = lookup("Stderr")?;
    let console_op_id = lookup("ConsoleOp")?;
    let read_id = lookup("Read")?;
    let write_id = lookup("Write")?;
    let flush_id = lookup("Flush")?;
    let is_terminal_id = lookup("IsTerminal")?;
    let instant_id = lookup("Instant")?;
    let mkinstant_id = lookup("MkInstant")?;
    let clock_op_id = lookup("ClockOp")?;
    let wall_now_id = lookup("WallNow")?;
    let read_result_id = lookup("ReadResult")?;
    let chunk_id = lookup("Chunk")?;
    let eof_id = lookup("Eof")?;
    let itree_id = lookup("ITree")?;
    let ret_id = lookup("Ret")?;
    let vis_id = lookup("Vis")?;
    // `lookup` is last used above; NLL ends its borrow here.

    let (state_op_id, get_id, put_id, coproduct_id, inl_id, inr_id, resp_state_id, resp_coproduct_id, bind_id, run_state_id, get_fn_id, put_fn_id, inject_l_id, inject_r_id) = register_prelude_state(elab, unit_id, mkunit_id, itree_id, ret_id, vis_id)?;

    let (equal_id, and_id) = register_prelude_propositions(elab, &omega0, &type0)?;

    let (decimal_char_env, empty_id, issorted_id, perm_id) = register_prelude_decisions(elab, &omega0, &type0, unit_id, list_id, cons_id)?;

    let (byte_length_id, char_length_id, string_to_list_char_id, list_char_to_string_id, io_id, print_line_id) = register_prelude_text_and_ambient(elab, list_id, nil_id, cons_id)?;
    Ok(PreludeCoreIds {
        nat_id,
        zero_id,
        suc_id,
        list_id,
        nil_id,
        cons_id,
        option_id,
        none_id,
        some_id,
        result_id,
        err_id,
        ok_id,
        prod_id,
        mkprod_id,
        equal_id,
        empty_id,
        and_id,
        issorted_id,
        perm_id,
        byte_length_id,
        char_length_id,
        string_to_list_char_id,
        list_char_to_string_id,
        unit_id,
        mkunit_id,
        bool_id,
        true_id,
        false_id,
        stream_id,
        stdin_id,
        stdout_id,
        stderr_id,
        console_op_id,
        read_id,
        write_id,
        flush_id,
        is_terminal_id,
        instant_id,
        mkinstant_id,
        clock_op_id,
        wall_now_id,
        read_result_id,
        chunk_id,
        eof_id,
        itree_id,
        ret_id,
        vis_id,
        io_id,
        print_line_id,
        mkdecimalpair_id: decimal_char_env.mkdecimalpair_id,
        state_op_id,
        get_id,
        put_id,
        coproduct_id,
        inl_id,
        inr_id,
        resp_state_id,
        resp_coproduct_id,
        bind_id,
        run_state_id,
        get_fn_id,
        put_fn_id,
        inject_l_id,
        inject_r_id,
    })
}

#[inline(never)]
fn assemble_prelude_env(runtime_roles: Box<CanonicalRuntimeRoles>, core: PreludeCoreIds, fs_ids: PreludeResourceIds) -> PreludeEnv {
    PreludeEnv {
        runtime_roles,
        native_trusted_base: std::collections::BTreeSet::new(),
        pre_source_names: std::collections::BTreeMap::new(),
        pre_source_display_names: std::collections::BTreeMap::new(),
        nat_id: core.nat_id,
        zero_id: core.zero_id,
        suc_id: core.suc_id,
        list_id: core.list_id,
        nil_id: core.nil_id,
        cons_id: core.cons_id,
        option_id: core.option_id,
        none_id: core.none_id,
        some_id: core.some_id,
        result_id: core.result_id,
        err_id: core.err_id,
        ok_id: core.ok_id,
        prod_id: core.prod_id,
        mkprod_id: core.mkprod_id,
        equal_id: core.equal_id,
        empty_id: core.empty_id,
        and_id: core.and_id,
        issorted_id: core.issorted_id,
        perm_id: core.perm_id,
        byte_length_id: core.byte_length_id,
        char_length_id: core.char_length_id,
        string_to_list_char_id: core.string_to_list_char_id,
        list_char_to_string_id: core.list_char_to_string_id,
        unit_id: core.unit_id,
        mkunit_id: core.mkunit_id,
        bool_id: core.bool_id,
        true_id: core.true_id,
        false_id: core.false_id,
        stream_id: core.stream_id,
        stdin_id: core.stdin_id,
        stdout_id: core.stdout_id,
        stderr_id: core.stderr_id,
        console_op_id: core.console_op_id,
        read_id: core.read_id,
        write_id: core.write_id,
        flush_id: core.flush_id,
        is_terminal_id: core.is_terminal_id,
        instant_id: core.instant_id,
        mkinstant_id: core.mkinstant_id,
        clock_op_id: core.clock_op_id,
        wall_now_id: core.wall_now_id,
        read_result_id: core.read_result_id,
        chunk_id: core.chunk_id,
        eof_id: core.eof_id,
        itree_id: core.itree_id,
        ret_id: core.ret_id,
        vis_id: core.vis_id,
        io_id: core.io_id,
        print_line_id: core.print_line_id,
        mkdecimalpair_id: core.mkdecimalpair_id,
        state_op_id: core.state_op_id,
        get_id: core.get_id,
        put_id: core.put_id,
        coproduct_id: core.coproduct_id,
        inl_id: core.inl_id,
        inr_id: core.inr_id,
        resp_state_id: core.resp_state_id,
        resp_coproduct_id: core.resp_coproduct_id,
        bind_id: core.bind_id,
        run_state_id: core.run_state_id,
        get_fn_id: core.get_fn_id,
        put_fn_id: core.put_fn_id,
        inject_l_id: core.inject_l_id,
        inject_r_id: core.inject_r_id,
        private_fs_open_id: fs_ids.private_fs_open_id,
        private_fs_open_directory_id: fs_ids.private_fs_open_directory_id,
        private_fs_read_directory_batch_id: fs_ids.private_fs_read_directory_batch_id,
        private_fs_set_length_id: fs_ids.private_fs_set_length_id,
        private_fs_sync_id: fs_ids.private_fs_sync_id,
        private_fs_open_standard_stream_id: fs_ids.private_fs_open_standard_stream_id,
        private_fs_enter_directory_id: fs_ids.private_fs_enter_directory_id,
        private_directory_grant_id: fs_ids.private_directory_grant_id,
        private_fs_handle_metadata_id: fs_ids.private_fs_handle_metadata_id,
        private_buffer_allocate_id: fs_ids.private_buffer_allocate_id,
        private_fs_read_at_id: fs_ids.private_fs_read_at_id,
        private_fs_write_at_id: fs_ids.private_fs_write_at_id,
        private_fs_read_next_id: fs_ids.private_fs_read_next_id,
        private_fs_write_next_id: fs_ids.private_fs_write_next_id,
        private_buffer_freeze_id: fs_ids.private_buffer_freeze_id,
        private_buffer_thaw_id: fs_ids.private_buffer_thaw_id,
        private_mapping_allocate_id: fs_ids.private_mapping_allocate_id,
        private_mapping_read_view_id: fs_ids.private_mapping_read_view_id,
        private_mapping_write_view_id: fs_ids.private_mapping_write_view_id,
        private_mapping_acquire_file_id: fs_ids.private_mapping_acquire_file_id,
        px10_op_ids: fs_ids.px10_op_ids,
        px11_op_ids: fs_ids.px11_op_ids,
        resolve_op_id: fs_ids.resolve_op_id,
        system_op_ids: fs_ids.system_op_ids,
        px12_op_ids: fs_ids.px12_op_ids,
        px12_counter_op_ids: fs_ids.px12_counter_op_ids,
        px12_timer_op_ids: fs_ids.px12_timer_op_ids,
        px12_signal_op_ids: fs_ids.px12_signal_op_ids,
        px12_signal_ids: fs_ids.px12_signal_ids,
        px12_signal_type_id: fs_ids.px12_signal_type_id,
        px12_nonblocking_op_ids: fs_ids.px12_nonblocking_op_ids,
        px12_nonblocking_ids: fs_ids.px12_nonblocking_ids,
        px12_kind_ids: fs_ids.px12_kind_ids,
        px12_interest_ids: fs_ids.px12_interest_ids,
        px12_mode_ids: fs_ids.px12_mode_ids,
        px12_event_ids: fs_ids.px12_event_ids,
        px12_outcome_ids: fs_ids.px12_outcome_ids,
        px10_kind_ids: fs_ids.px10_kind_ids,
        px11_kind_ids: fs_ids.px11_kind_ids,
        px11_address_ids: fs_ids.px11_address_ids,
        px11_target_ids: fs_ids.px11_target_ids,
        px11_how_ids: fs_ids.px11_how_ids,
        px11_datagram_ids: fs_ids.px11_datagram_ids,
        px11_option_ids: fs_ids.px11_option_ids,
        px10_exit_ids: fs_ids.px10_exit_ids,
        private_buffer_handle_id: fs_ids.private_buffer_handle_id,
        buffer_handle_resource_id: fs_ids.buffer_handle_resource_id,
        buffer_handle_capacity_id: fs_ids.buffer_handle_capacity_id,
        private_buffer_span_id: fs_ids.private_buffer_span_id,
        private_transfer_count_id: fs_ids.private_transfer_count_id,
        private_resource_release_id: fs_ids.private_resource_release_id,
        private_bracket_release_id: fs_ids.private_bracket_release_id,
        private_resource_trace_identity_id: fs_ids.private_resource_trace_identity_id,
        fs_handle_id: fs_ids.fs_handle_id,
        resource_id: fs_ids.resource_id,
        resource_host_io_id: fs_ids.resource_host_io_id,
        closed_id: fs_ids.closed_id,
        malformed_resource_id: fs_ids.malformed_resource_id,
        right_not_held_id: fs_ids.right_not_held_id,
        release_failed_id: fs_ids.release_failed_id,
    }
}

/// Capture the compiler-owned effect signatures and capability identity.
#[inline(never)]
fn capture_effect_tree_ids(elab: &mut ElabEnv) -> Result<(), ElabError> {
    use crate::numbers::EffectTreeIds;
    // All names are still compiler-owned here. Source rebinding cannot change
    // any signature or inclusion selected by these checked identities.
    let id = |name| prelude_registered_id(elab, name);
    let ids = EffectTreeIds {
        cap: id("Cap")?,
        console_op: id("ConsoleOp")?, console_resp: id("console_resp")?,
        clock_op: id("ClockOp")?, clock_resp: id("clock_resp")?,
        entropy_op: id("EntropyOp")?, entropy_resp: id("entropy_resp")?,
        ambient_op: id("AmbientOp")?, ambient_resp: id("ambient_resp")?,
        fs_op: id("FSOp")?, fs_resp: id("fs_resp")?,
        coproduct: id("Coproduct")?, resp_coproduct: id("resp_coproduct")?,
        ambient_console: id("ambient_console")?, ambient_clock: id("ambient_clock")?,
        ambient_entropy: id("ambient_entropy")?,
        host_console: id("host_console")?, host_clock: id("host_clock")?,
        host_entropy: id("host_entropy")?, host_fs: id("host_fs")?,
    };
    elab.numeric_env.install_effect_tree_ids(ids);
    Ok(())
}

/// Register the L3 prelude in `elab` (called from `ElabEnv::empty`).
///
/// Every stage is outlined before it elaborates a declaration. The role roster
/// is captured only after all stages finish; the trusted-base roster is still
/// captured later by `ElabEnv::empty`. Inspect this entry's and the stage
/// frames in the debug binary before growing their locals: the depth path
/// also pays the recursive elaborator frames.
pub fn register_prelude(elab: &mut ElabEnv) -> Result<PreludeEnv, ElabError> {
    let core = register_prelude_core(elab)?;
    let type0 = Term::ty(Level::Zero);
    let fs_ids = register_prelude_resource_shapes(elab, &type0)?;

    register_prelude_resource_protocol(elab, &fs_ids.auth_t, fs_ids.cap_id)?;
    capture_effect_tree_ids(elab)?;

    // `RT-DYNAMIC-ARM-SCALAR-MERGE` `D1b-role-a`. Capture the canonical role
    // roster HERE — every prelude declaration is registered and no package
    // source has been elaborated, so each spelling still denotes the prelude's
    // own declaration. After this point the roster is closed: the ids it holds
    // survive any later shadowing declaration, which is the whole point.
    let runtime_roles = Box::new(CanonicalRuntimeRoles::capture(&elab.globals)?);

    // The entrypoint ABI and effect runtime use constructor IDs captured above.
    // Qualify the complete scoped families only after the prelude's own
    // declarations have been checked against their original bindings. The
    // effect/Clock constructors are registered before this capture as well.
    for name in [
        "ConsoleOp",
        "DirEntry",
        "DirectoryProgress",
        "FileKind",
        "FileMetadata",
        "FileOperation",
        "ReadResult",
        "StateOp",
        "ExitCode",
        "ProgramCaps",
        "Coproduct",
        "ITree",
        "Instant",
        "MonotonicInstant",
        "Deadline",
        "SystemNames",
        "SystemProcessors",
        "ProcessIdentity",
        "UserAccount",
        "GroupAccount",
        "IOError",
        "CreatePolicy",
        "FileTime",
        "ResourceError",
        "ReadProgress",
        "Nonblocking",
        "WriteProgress",
        "ResourceOpenMode",
        "ChildExit",
    ] {
        let parent_id = elab.globals[name];
        elab.module_state.scope_constructor_family(
            &elab.env,
            &mut elab.globals,
            parent_id,
            name,
        )?;
    }

    // `D1b-role-c1`. ⛔ The trusted-base roster is deliberately NOT captured
    // here, even though this is where the sibling role roster is captured.
    //
    // MEASURED: capturing at this line yields 98 targets while a clean package
    // emits 107 trust tuples -- `register_safe_bytes_ops` and `init_class_env`
    // run in `ElabEnv::empty()` AFTER this function returns, and they declare
    // `bytes_at`, `bytes_decode`, `bytes_list_roundtrip`, `RecordNil` and the
    // rest. Those are compiler-owned prelude stages, not package source, so
    // their postulates belong to the pre-source base; a roster captured here
    // would refuse every real package for entries the user never wrote.
    //
    // The capture therefore sits at the END of `ElabEnv::empty()` in `lib.rs`,
    // after every compiler-owned initializer has run and immediately before the
    // constructor returns an environment any package source could elaborate
    // into. That constructor phase transition is the authority boundary.
    //
    // ⛔ It is NOT `install_prelude_floor()`, even though the assignment sits
    // adjacent to that call. That method installs only the unshadowable source-
    // NAME floor; naming it as the boundary would attribute the guarantee to a
    // mechanism that does not provide it. See the comment at the capture site.
    Ok(assemble_prelude_env(runtime_roles, core, fs_ids))
}

/// Preserve the pre-hide order of the positioned I/O and writeAll definitions
/// without extending the prelude registration frame under the decimal-char
/// recursion. No source declaration or checked type changes at this boundary.
#[inline(never)]
fn register_post_bracket_io(elab: &mut ElabEnv) -> Result<(), ElabError> {
    elab.elaborate_decl(
        "proc mapBytes (a : Auth) (mapping : MappingHandle) (window : MappingWindow) \
           : HostIO a (Result ResourceError Bytes) visits [FS] = \
         Vis (Coproduct (FSOp a) AmbientOp) \
           (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
           (Result ResourceError Bytes) \
           (InL (FSOp a) AmbientOp (PrivateMappingReadView a \
             (mapping_handle_resource mapping) (mapping_window_start window) \
             (mapping_window_length window) (mapping_handle_resource mapping))) \
           (\\r. Ret (Coproduct (FSOp a) AmbientOp) \
             (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
             (Result ResourceError Bytes) r)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude mapBytes failed: {e}")))?;
    elab.elaborate_decl(
        "proc mapWrite (a : Auth) (mapping : MappingHandle) (offset : Int) \
           (bytes : Bytes) : HostIO a (Result ResourceError Unit) visits [FS] = \
         Vis (Coproduct (FSOp a) AmbientOp) \
           (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
           (Result ResourceError Unit) \
           (InL (FSOp a) AmbientOp (PrivateMappingWriteView a \
             (mapping_handle_resource mapping) offset bytes \
             (mapping_handle_resource mapping))) \
           (\\r. Ret (Coproduct (FSOp a) AmbientOp) \
             (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
             (Result ResourceError Unit) r)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude mapWrite failed: {e}")))?;

    elab.elaborate_decl(
        "proc readDirectoryBatch (a : Auth) (dir : DirectoryHandle) \
           : HostIO a (Result ResourceError DirectoryProgress) visits [FS] = \
         Vis (Coproduct (FSOp a) AmbientOp) \
           (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
           (Result ResourceError DirectoryProgress) \
           (InL (FSOp a) AmbientOp (PrivateFsReadDirectoryBatch a (directory_handle_resource dir))) \
           (\\r. Ret (Coproduct (FSOp a) AmbientOp) \
             (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
             (Result ResourceError DirectoryProgress) r)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude readDirectoryBatch failed: {e}")))?;

    elab.elaborate_decl(
        "proc setLength (a : Auth) (file : Resource ResourceKind.FsHandle) (length : Int) \
           : HostIO a (Result ResourceError Unit) visits [FS] = \
         match intToUInt64 length { \
           None |-> Ret (Coproduct (FSOp a) AmbientOp) \
             (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
             (Result ResourceError Unit) (Err ResourceError Unit InvalidOffset); \
           Some bounded_length |-> Vis (Coproduct (FSOp a) AmbientOp) \
             (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
             (Result ResourceError Unit) \
             (InL (FSOp a) AmbientOp (PrivateFsSetLength a file length)) \
             (\\r. Ret (Coproduct (FSOp a) AmbientOp) \
               (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
               (Result ResourceError Unit) r) \
         }",
    )
    .map_err(|e| ElabError::Internal(format!("prelude setLength failed: {e}")))?;
    elab.elaborate_decl(
        "proc sync (a : Auth) (file : Resource ResourceKind.FsHandle) \
           : HostIO a (Result ResourceError Unit) visits [FS] = \
         Vis (Coproduct (FSOp a) AmbientOp) \
           (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
           (Result ResourceError Unit) \
           (InL (FSOp a) AmbientOp (PrivateFsSync a file)) \
           (\\r. Ret (Coproduct (FSOp a) AmbientOp) \
             (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
             (Result ResourceError Unit) r)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude sync failed: {e}")))?;

    // Positioned buffer I/O. Public zero-length reads are discharged without a
    // host visit; positive transfers and freezes use the constructor-private
    // FS nodes. `writeAll` is transparent recursion on the span's private Nat
    // budget. Every successful count carries both its positive predecessor and
    // exact remainder, so the recursive call consumes one structural fuel step.
    elab.elaborate_decl(
        "proc private_read_at_positive (a : Auth) (file : Resource ResourceKind.FsHandle) \
           (file_offset : Int) (buffer : Resource ResourceKind.Buffer) (start : Int) \
           (effective : Int) \
           : HostIO a (Result ResourceError ReadProgress) visits [FS] = \
         Vis (Coproduct (FSOp a) AmbientOp) \
           (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
           (Result ResourceError ReadProgress) \
           (InL (FSOp a) AmbientOp (PrivateFsReadAt a file file_offset buffer \
             start effective)) \
           (\\r. Ret (Coproduct (FSOp a) AmbientOp) \
             (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
             (Result ResourceError ReadProgress) r)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude private_read_at_positive failed: {e}")))?;
    elab.elaborate_decl(
        "proc private_read_at_result (a : Auth) \
           (outcome : Result ResourceError ReadProgress) \
           : HostIO a (Result ResourceError ReadProgress) visits [FS] = \
         Ret (Coproduct (FSOp a) AmbientOp) \
           (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
           (Result ResourceError ReadProgress) outcome",
    )
    .map_err(|e| ElabError::Internal(format!("prelude private_read_at_result failed: {e}")))?;
    elab.elaborate_decl(
        "fn buffer_min_int (left : Int) (right : Int) : Int = \
         match leq_int left right { True |-> left; False |-> right }",
    )
    .map_err(|e| ElabError::Internal(format!("prelude buffer_min_int failed: {e}")))?;
    elab.elaborate_decl(
        "proc private_read_at_admit_window (a : Auth) (file : Resource ResourceKind.FsHandle) \
           (file_offset : Int) (buffer : BufferHandle) (window : BufferWindow) \
           : HostIO a (Result ResourceError ReadProgress) visits [FS] = \
         match leq_int (0 : Int) (buffer_window_start window) { \
           False |-> private_read_at_result a \
             (Err ResourceError ReadProgress InvalidBounds); \
           True |-> match leq_int (0 : Int) (buffer_window_length window) { \
             False |-> private_read_at_result a \
               (Err ResourceError ReadProgress InvalidBounds); \
             True |-> match leq_int (buffer_window_start window) \
               (buffer_handle_capacity buffer) { \
               False |-> private_read_at_result a \
                 (Err ResourceError ReadProgress InvalidBounds); \
               True |-> let effective = buffer_min_int \
                   (buffer_window_length window) \
                   (sub_int (buffer_handle_capacity buffer) \
                     (buffer_window_start window)) in \
                 match eq_int effective (0 : Int) { \
                   True |-> private_read_at_result a \
                     (Ok ResourceError ReadProgress ReadEof); \
                   False |-> match intToUInt64 \
                     (add_int file_offset effective) { \
                     None |-> private_read_at_result a \
                       (Err ResourceError ReadProgress InvalidOffset); \
                     Some bounded_offset |-> private_read_at_positive a file \
                       file_offset (buffer_handle_resource buffer) \
                       (buffer_window_start window) effective \
                   } \
                 } \
             } \
           } \
         }",
    )
    .map_err(|e| {
        ElabError::Internal(format!("prelude private_read_at_admit_window failed: {e}"))
    })?;
    elab.elaborate_decl(
        "proc readAt (a : Auth) (file : Resource ResourceKind.FsHandle) (file_offset : Int) \
           (buffer : BufferHandle) (window : BufferWindow) \
           : HostIO a (Result ResourceError ReadProgress) visits [FS] = \
         match intToUInt64 file_offset { \
           None |-> private_read_at_result a \
             (Err ResourceError ReadProgress InvalidOffset); \
           Some bounded_offset |-> \
             private_read_at_admit_window a file file_offset buffer window \
         }",
    )
    .map_err(|e| ElabError::Internal(format!("prelude readAt failed: {e}")))?;
    elab.elaborate_decl(
        "proc writeAt (a : Auth) (file : Resource ResourceKind.FsHandle) (file_offset : Int) \
           (buffer : BufferHandle) (span : BufferSpan) \
           : HostIO a (Result ResourceError WriteProgress) visits [FS] = \
         Vis (Coproduct (FSOp a) AmbientOp) \
           (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
           (Result ResourceError WriteProgress) \
           (InL (FSOp a) AmbientOp (PrivateFsWriteAt a file file_offset \
             (buffer_handle_resource buffer) \
             (buffer_span_start span) (buffer_span_length span) (buffer_span_origin span))) \
           (\\r. Ret (Coproduct (FSOp a) AmbientOp) \
             (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
             (Result ResourceError WriteProgress) r)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude writeAt failed: {e}")))?;
    // The same transfers at the file's own position. The window is admitted as by
    // `readAt`; there is no offset to admit.
    elab.elaborate_decl(
        "proc readNext (a : Auth) (file : Resource ResourceKind.FsHandle) \
           (buffer : BufferHandle) (window : BufferWindow) \
           : HostIO a (Result ResourceError ReadProgress) visits [FS] = \
         match leq_int (0 : Int) (buffer_window_start window) { \
           False |-> private_read_at_result a \
             (Err ResourceError ReadProgress InvalidBounds); \
           True |-> match leq_int (0 : Int) (buffer_window_length window) { \
             False |-> private_read_at_result a \
               (Err ResourceError ReadProgress InvalidBounds); \
             True |-> match leq_int (buffer_window_start window) \
               (buffer_handle_capacity buffer) { \
               False |-> private_read_at_result a \
                 (Err ResourceError ReadProgress InvalidBounds); \
               True |-> let effective = buffer_min_int \
                   (buffer_window_length window) \
                   (sub_int (buffer_handle_capacity buffer) \
                     (buffer_window_start window)) in \
                 match eq_int effective (0 : Int) { \
                   True |-> private_read_at_result a \
                     (Ok ResourceError ReadProgress ReadEof); \
                   False |-> Vis (Coproduct (FSOp a) AmbientOp) \
                     (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
                     (Result ResourceError ReadProgress) \
                     (InL (FSOp a) AmbientOp (PrivateFsReadNext a file \
                       (buffer_handle_resource buffer) \
                       (buffer_window_start window) effective)) \
                     (\\r. private_read_at_result a r) \
                 } \
             } \
           } \
         }",
    )
    .map_err(|e| ElabError::Internal(format!("prelude readNext failed: {e}")))?;
    elab.elaborate_decl(
        "proc writeNext (a : Auth) (file : Resource ResourceKind.FsHandle) \
           (buffer : BufferHandle) (span : BufferSpan) \
           : HostIO a (Result ResourceError WriteProgress) visits [FS] = \
         Vis (Coproduct (FSOp a) AmbientOp) \
           (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
           (Result ResourceError WriteProgress) \
           (InL (FSOp a) AmbientOp (PrivateFsWriteNext a file \
             (buffer_handle_resource buffer) \
             (buffer_span_start span) (buffer_span_length span) (buffer_span_origin span))) \
           (\\r. Ret (Coproduct (FSOp a) AmbientOp) \
             (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
             (Result ResourceError WriteProgress) r)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude writeNext failed: {e}")))?;
    elab.elaborate_decl(
        "proc spanBytes (a : Auth) (buffer : BufferHandle) (span : BufferSpan) \
           : HostIO a (Result ResourceError Bytes) visits [FS] = \
         Vis (Coproduct (FSOp a) AmbientOp) \
           (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
           (Result ResourceError Bytes) \
           (InL (FSOp a) AmbientOp (PrivateBufferFreeze a \
             (buffer_handle_resource buffer) \
             (buffer_span_start span) (buffer_span_length span) (buffer_span_origin span))) \
           (\\r. Ret (Coproduct (FSOp a) AmbientOp) \
             (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
             (Result ResourceError Bytes) r)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude spanBytes failed: {e}")))?;
    elab.elaborate_decl(
        "proc freeze (a : Auth) (buffer : BufferHandle) (span : BufferSpan) \
           : HostIO a (Result ResourceError Bytes) visits [FS] = spanBytes a buffer span",
    )
    .map_err(|e| ElabError::Internal(format!("prelude freeze failed: {e}")))?;
    // The public thaw registers after the safe Bytes views.
    elab.elaborate_decl(
        "fn private_thaw_refused (a : Auth) : HostIO a (Result ResourceError BufferSpan) = \
         Ret (Coproduct (FSOp a) AmbientOp) \
           (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
           (Result ResourceError BufferSpan) (Err ResourceError BufferSpan InvalidBounds)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude private_thaw_refused failed: {e}")))?;
    elab.elaborate_decl(
        "proc private_thaw_admitted (a : Auth) (buffer : BufferHandle) (start : Int) \
           (length : Int) (bytes : Bytes) \
           : HostIO a (Result ResourceError BufferSpan) visits [FS] = \
         match leq_int (0 : Int) start { \
           False |-> private_thaw_refused a; \
           True |-> match leq_int (1 : Int) length { \
             False |-> private_thaw_refused a; \
             True |-> match leq_int (add_int start length) (buffer_handle_capacity buffer) { \
               False |-> private_thaw_refused a; \
               True |-> Vis (Coproduct (FSOp a) AmbientOp) \
                 (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
                 (Result ResourceError BufferSpan) \
                 (InL (FSOp a) AmbientOp (PrivateBufferThaw a \
                   (buffer_handle_resource buffer) start bytes)) \
                 (\\r. Ret (Coproduct (FSOp a) AmbientOp) \
                   (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
                   (Result ResourceError BufferSpan) r) \
             } \
           } \
         }",
    )
    .map_err(|e| ElabError::Internal(format!("prelude private_thaw_admitted failed: {e}")))?;
    // One private transition serves both the real loop and its public
    // observer-only proposition. It is removed from the source name map below.
    elab.elaborate_decl(
        "fn write_all_advance_span (span : BufferSpan) (count : TransferCount) : BufferSpan = PrivateBufferSpan (buffer_span_origin span) (add_int (buffer_span_start span) (transfer_count_int count)) (transfer_count_remaining count)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude write_all_advance_span failed: {e}")))?;
    elab.elaborate_decl(
        "fn private_write_all_after_wrote (a : Auth) (file_offset : Int) (span : BufferSpan) \
           (next : Int -> BufferSpan -> HostIO a (Result ResourceError Unit)) \
           (count : TransferCount) (remaining : Nat) : HostIO a (Result ResourceError Unit) = \
         match remaining { \
           Zero |-> Ret (Coproduct (FSOp a) AmbientOp) \
             (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
             (Result ResourceError Unit) (Ok ResourceError Unit MkUnit); \
           Suc more |-> next (add_int file_offset (transfer_count_int count)) \
             (write_all_advance_span span count) \
         }",
    )
    .map_err(|e| {
        ElabError::Internal(format!("prelude private_write_all_after_wrote failed: {e}"))
    })?;
    elab.elaborate_decl(
        "fn private_write_all_step (a : Auth) (file_offset : Int) (span : BufferSpan) \
           (next : Int -> BufferSpan -> HostIO a (Result ResourceError Unit)) \
           (outcome : Result ResourceError WriteProgress) : HostIO a (Result ResourceError Unit) = \
         match outcome { \
           Err error |-> Ret (Coproduct (FSOp a) AmbientOp) \
             (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
             (Result ResourceError Unit) (Err ResourceError Unit error); \
           Ok progress |-> match progress { \
             Wrote count |-> private_write_all_after_wrote a file_offset span next \
               count (transfer_count_remaining count) \
           } \
         }",
    )
    .map_err(|e| ElabError::Internal(format!("prelude private_write_all_step failed: {e}")))?;
    elab.elaborate_decl(
        "proc private_write_all_fuel (a : Auth) (file : Resource ResourceKind.FsHandle) \
           (file_offset : Int) (buffer : BufferHandle) (span : BufferSpan) \
           (fuel : Nat) : HostIO a (Result ResourceError Unit) visits [FS] = \
         match fuel { \
           Zero |-> Ret (Coproduct (FSOp a) AmbientOp) \
             (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
             (Result ResourceError Unit) (Ok ResourceError Unit MkUnit); \
           Suc rest |-> bind (Coproduct (FSOp a) AmbientOp) \
             (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
             (Result ResourceError WriteProgress) (Result ResourceError Unit) \
             (writeAt a file file_offset buffer span) \
             (private_write_all_step a file_offset span \
               (\\next_offset next_span. private_write_all_fuel a file next_offset buffer next_span rest)) \
         }",
    )
    .map_err(|e| ElabError::Internal(format!("prelude private_write_all_fuel failed: {e}")))?;
    elab.elaborate_decl(
        "proc writeAll (a : Auth) (file : Resource ResourceKind.FsHandle) (file_offset : Int) \
           (buffer : BufferHandle) (span : BufferSpan) \
           : HostIO a (Result ResourceError Unit) visits [FS] = \
         private_write_all_fuel a file file_offset buffer span (buffer_span_budget span)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude writeAll failed: {e}")))?;

    // The named step is the actual loop continuation, not a second response
    // interpreter. Each law below is checked before its private terms are hidden.
    elab.elaborate_decl(
        "proc private_write_all_next (a : Auth) (file : Resource ResourceKind.FsHandle) \
           (buffer : BufferHandle) (rest : Nat) (file_offset : Int) (span : BufferSpan) \
           : HostIO a (Result ResourceError Unit) visits [FS] = \
         private_write_all_fuel a file file_offset buffer span rest",
    )
    .map_err(|e| ElabError::Internal(format!("prelude private_write_all_next failed: {e}")))?;
    elab.elaborate_decl("theorem write_all_refl (t : Type) (x : t) : Equal t x x = Refl")
        .map_err(|e| ElabError::Internal(format!("prelude write_all_refl failed: {e}")))?;
    elab.elaborate_decl(
        "theorem write_all_entry (a : Auth) (file : Resource ResourceKind.FsHandle) \
           (file_offset : Int) (buffer : BufferHandle) (span : BufferSpan) \
           : Equal (HostIO a (Result ResourceError Unit)) \
             (writeAll a file file_offset buffer span) \
             (private_write_all_fuel a file file_offset buffer span (buffer_span_budget span)) = Refl",
    )
    .map_err(|e| ElabError::Internal(format!("prelude write_all_entry failed: {e}")))?;
    elab.elaborate_decl(
        "theorem write_all_stop (a : Auth) (file : Resource ResourceKind.FsHandle) \
           (file_offset : Int) (buffer : BufferHandle) (span : BufferSpan) \
           : Equal (HostIO a (Result ResourceError Unit)) \
             (private_write_all_fuel a file file_offset buffer span Zero) \
             (Ret (Coproduct (FSOp a) AmbientOp) \
               (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
               (Result ResourceError Unit) (Ok ResourceError Unit MkUnit)) = \
         write_all_refl (HostIO a (Result ResourceError Unit)) \
           (private_write_all_fuel a file file_offset buffer span Zero)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude write_all_stop failed: {e}")))?;
    elab.elaborate_decl(
        "theorem write_all_request (a : Auth) (file : Resource ResourceKind.FsHandle) \
           (file_offset : Int) (buffer : BufferHandle) (span : BufferSpan) (rest : Nat) \
           : Equal (HostIO a (Result ResourceError Unit)) \
             (private_write_all_fuel a file file_offset buffer span (Suc rest)) \
             (bind (Coproduct (FSOp a) AmbientOp) \
               (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
               (Result ResourceError WriteProgress) (Result ResourceError Unit) \
               (writeAt a file file_offset buffer span) \
               (private_write_all_step a file_offset span \
                 (private_write_all_next a file buffer rest))) = \
         write_all_refl (HostIO a (Result ResourceError Unit)) \
           (private_write_all_fuel a file file_offset buffer span (Suc rest))",
    )
    .map_err(|e| ElabError::Internal(format!("prelude write_all_request failed: {e}")))?;
    elab.elaborate_decl(
        "theorem write_all_first_error_step (a : Auth) \
           (file : Resource ResourceKind.FsHandle) (file_offset : Int) \
           (buffer : BufferHandle) (span : BufferSpan) \
           (next : Int -> BufferSpan -> HostIO a (Result ResourceError Unit)) \
           (error : ResourceError) : Equal (HostIO a (Result ResourceError Unit)) \
             (private_write_all_step a file_offset span next \
               (Err ResourceError WriteProgress error)) \
             (Ret (Coproduct (FSOp a) AmbientOp) \
               (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
               (Result ResourceError Unit) (Err ResourceError Unit error)) = \
         write_all_refl (HostIO a (Result ResourceError Unit)) \
           (private_write_all_step a file_offset span next \
             (Err ResourceError WriteProgress error))",
    )
    .map_err(|e| ElabError::Internal(format!("prelude write_all_first_error_step failed: {e}")))?;
    elab.elaborate_decl(
        "theorem write_all_done (a : Auth) (file : Resource ResourceKind.FsHandle) \
           (file_offset : Int) (buffer : BufferHandle) (span : BufferSpan) \
           (next : Int -> BufferSpan -> HostIO a (Result ResourceError Unit)) \
           (count : TransferCount) (h : Equal Nat (transfer_count_remaining count) Zero) \
           : Equal (HostIO a (Result ResourceError Unit)) \
             (private_write_all_step a file_offset span next \
               (Ok ResourceError WriteProgress (Wrote count))) \
             (Ret (Coproduct (FSOp a) AmbientOp) \
               (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
               (Result ResourceError Unit) (Ok ResourceError Unit MkUnit)) = \
         J (\\n _. Equal (HostIO a (Result ResourceError Unit)) \
             (private_write_all_after_wrote a file_offset span next count n) \
             (Ret (Coproduct (FSOp a) AmbientOp) \
               (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
               (Result ResourceError Unit) (Ok ResourceError Unit MkUnit))) \
           (write_all_refl (HostIO a (Result ResourceError Unit)) \
             (Ret (Coproduct (FSOp a) AmbientOp) \
               (resp_coproduct (FSOp a) AmbientOp (fs_resp a) ambient_resp) \
               (Result ResourceError Unit) (Ok ResourceError Unit MkUnit))) \
           (J (\\z _. Equal Nat z (transfer_count_remaining count)) Refl h)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude write_all_done failed: {e}")))?;
    elab.elaborate_decl(
        "theorem write_all_continue (a : Auth) (file : Resource ResourceKind.FsHandle) \
           (file_offset : Int) (buffer : BufferHandle) (span : BufferSpan) \
           (next : Int -> BufferSpan -> HostIO a (Result ResourceError Unit)) \
           (count : TransferCount) (more : Nat) \
           (h : Equal Nat (transfer_count_remaining count) (Suc more)) \
           : Equal (HostIO a (Result ResourceError Unit)) \
             (private_write_all_step a file_offset span next \
               (Ok ResourceError WriteProgress (Wrote count))) \
             (next (add_int file_offset (transfer_count_int count)) \
               (write_all_advance_span span count)) = \
         J (\\n _. Equal (HostIO a (Result ResourceError Unit)) \
             (private_write_all_after_wrote a file_offset span next count n) \
             (next (add_int file_offset (transfer_count_int count)) \
               (write_all_advance_span span count))) \
           (write_all_refl (HostIO a (Result ResourceError Unit)) \
             (next (add_int file_offset (transfer_count_int count)) \
               (write_all_advance_span span count))) \
           (J (\\z _. Equal Nat z (transfer_count_remaining count)) Refl h)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude write_all_continue failed: {e}")))?;
    elab.elaborate_decl(
        "fn write_all_advance_start_prop (span : BufferSpan) (count : TransferCount) \
           : Prop = Equal Int (buffer_span_start (write_all_advance_span span count)) \
             (add_int (buffer_span_start span) (transfer_count_int count))",
    )
    .map_err(|e| {
        ElabError::Internal(format!("prelude write_all_advance_start_prop failed: {e}"))
    })?;
    elab.elaborate_decl(
        "theorem write_all_advance_start (span : BufferSpan) (count : TransferCount) \
           : write_all_advance_start_prop span count = Refl",
    )
    .map_err(|e| ElabError::Internal(format!("prelude write_all_advance_start failed: {e}")))?;

    // The older observer-only bookkeeping laws remain public for existing
    // clients. The loop laws above are ordinary checked proof bodies too.
    elab.elaborate_decl(
        "fn write_all_call_bound (fuel : Nat) : Nat = match fuel { Zero |-> Zero; Suc rest |-> Suc (write_all_call_bound rest) }",
    )
    .map_err(|e| ElabError::Internal(format!("prelude write_all_call_bound failed: {e}")))?;
    elab.elaborate_decl(
        "theorem buffer_suc_cong (x : Nat) (y : Nat) (p : Equal Nat x y) : Equal Nat (Suc x) (Suc y) = J (\\z _. Equal Nat (Suc x) (Suc z)) Refl p",
    )
    .map_err(|e| ElabError::Internal(format!("prelude buffer_suc_cong failed: {e}")))?;
    elab.elaborate_decl(
        "proof termination for write_all_call_bound (fuel : Nat) : Equal Nat (write_all_call_bound fuel) fuel = match fuel { Zero |-> Proved; Suc rest |-> buffer_suc_cong (write_all_call_bound rest) rest ((proof termination for write_all_call_bound) rest) }",
    )
    .map_err(|e| ElabError::Internal(format!("prelude writeAll termination proof failed: {e}")))?;
    elab.elaborate_decl(
        "fn write_all_exact_prefix_prop (span : BufferSpan) (count : TransferCount) : Prop = Equal Nat (buffer_span_budget (write_all_advance_span span count)) (transfer_count_remaining count)",
    )
    .map_err(|e| ElabError::Internal(format!("prelude write_all_exact_prefix_prop failed: {e}")))?;
    elab.elaborate_decl(
        "proof exact_prefix for write_all_exact_prefix_prop (span : BufferSpan) (count : TransferCount) : write_all_exact_prefix_prop span count = Refl",
    )
    .map_err(|e| ElabError::Internal(format!("prelude writeAll exact-prefix proof failed: {e}")))?;
    elab.elaborate_decl(
        "fn write_all_complete (remaining : Nat) : Bool = match remaining { Zero |-> True; Suc rest |-> False }",
    )
    .map_err(|e| ElabError::Internal(format!("prelude write_all_complete failed: {e}")))?;
    elab.elaborate_decl(
        "proof success_complete for write_all_complete : Equal Bool (write_all_complete Zero) True = Proved",
    )
    .map_err(|e| ElabError::Internal(format!("prelude writeAll completeness proof failed: {e}")))?;
    elab.elaborate_decl(
        "fn write_all_first_error (error : ResourceError) : Result ResourceError Unit = Err ResourceError Unit error",
    )
    .map_err(|e| ElabError::Internal(format!("prelude write_all_first_error failed: {e}")))?;
    elab.elaborate_decl(
        "proof first_error for write_all_first_error (error : ResourceError) : Equal (Result ResourceError Unit) (write_all_first_error error) (Err ResourceError Unit error) = Refl",
    )
    .map_err(|e| ElabError::Internal(format!("prelude writeAll first-error proof failed: {e}")))?;
    elab.elaborate_decl(
        "fn write_all_all_success (fuel : Nat) : Bool = match fuel { Zero |-> True; Suc rest |-> write_all_all_success rest }",
    )
    .map_err(|e| ElabError::Internal(format!("prelude write_all_all_success failed: {e}")))?;
    elab.elaborate_decl(
        "proof all_success for write_all_all_success (fuel : Nat) : Equal Bool (write_all_all_success fuel) True = match fuel { Zero |-> Proved; Suc rest |-> (proof all_success for write_all_all_success) rest }",
    )
    .map_err(|e| ElabError::Internal(format!("prelude writeAll all-success proof failed: {e}")))?;

    Ok(())
}
