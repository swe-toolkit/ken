//! By-value checks for §95 and `conformance/stdlib/system/seed-error-text.md`.

use std::collections::BTreeSet;
use std::fmt::Write;
use std::path::PathBuf;

use ken_elaborator::{ElabEnv, NumericLitVal};
use ken_interp::eval::{eval_checked, EvalStore, EvalVal, ListCharIds};
use ken_kernel::{infer, subst::apply_args, Context, Decl, Term};

const MODULE: &str = "Capability.System.ErrorText";

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")
}

fn make_store(env: &ElabEnv) -> EvalStore {
    let mut store = EvalStore::for_prelude(&env.prelude_env);
    for (id, literal) in &env.num_values {
        let value = match literal {
            NumericLitVal::Int(n) => EvalVal::from(n.clone()),
            NumericLitVal::Float(f) => EvalVal::Float(*f),
            NumericLitVal::Float32(f) => EvalVal::Float32(*f),
            NumericLitVal::Decimal { coeff, exp } => {
                ken_interp::decimal_value(env.prelude_env.mkdecimalpair_id, coeff.clone(), *exp)
            }
            NumericLitVal::Str(s) => EvalVal::Str(s.clone()),
            NumericLitVal::Bytes(b) => EvalVal::Bytes(b.clone()),
        };
        store.num_values.insert(*id, value);
    }
    store.list_char_ids = Some(ListCharIds {
        nil_id: env.prelude_env.nil_id,
        cons_id: env.prelude_env.cons_id,
    });
    store
}

fn load(source: &str) -> (ElabEnv, EvalStore) {
    let mut env = ElabEnv::new().expect("prelude");
    env.elaborate_module_from_roots(&[root()], MODULE)
        .expect("ErrorText roots-loads");
    env.elaborate_file(source).expect("fixture elaborates");
    let store = make_store(&env);
    (env, store)
}

fn eval_decl(name: &str, env: &ElabEnv, store: &mut EvalStore) -> EvalVal {
    let Some(Decl::Transparent { body, ty, .. }) = env.env.lookup(env.globals[name]) else {
        panic!("{name} must be transparent");
    };
    eval_checked(body, ty, &env.env, store)
        .unwrap_or_else(|error| panic!("evaluate {name}: {error:?}"))
}

fn eval_bytes(name: &str, env: &ElabEnv, store: &mut EvalStore) -> Vec<u8> {
    let EvalVal::Bytes(got) = eval_decl(name, env, store) else {
        panic!("{name} must evaluate to Bytes");
    };
    got
}

// Expected bytes recorded from glibc 2.41, Linux x86-64, LC_ALL=C.
const ERRNOS: &[(i128, &[u8])] = &[
    (1, b"Operation not permitted"),
    (2, b"No such file or directory"),
    (3, b"No such process"),
    (4, b"Interrupted system call"),
    (5, b"Input/output error"),
    (6, b"No such device or address"),
    (7, b"Argument list too long"),
    (8, b"Exec format error"),
    (9, b"Bad file descriptor"),
    (10, b"No child processes"),
    (11, b"Resource temporarily unavailable"),
    (12, b"Cannot allocate memory"),
    (13, b"Permission denied"),
    (14, b"Bad address"),
    (15, b"Block device required"),
    (16, b"Device or resource busy"),
    (17, b"File exists"),
    (18, b"Invalid cross-device link"),
    (19, b"No such device"),
    (20, b"Not a directory"),
    (21, b"Is a directory"),
    (22, b"Invalid argument"),
    (23, b"Too many open files in system"),
    (24, b"Too many open files"),
    (25, b"Inappropriate ioctl for device"),
    (26, b"Text file busy"),
    (27, b"File too large"),
    (28, b"No space left on device"),
    (29, b"Illegal seek"),
    (30, b"Read-only file system"),
    (31, b"Too many links"),
    (32, b"Broken pipe"),
    (33, b"Numerical argument out of domain"),
    (34, b"Numerical result out of range"),
    (35, b"Resource deadlock avoided"),
    (36, b"File name too long"),
    (37, b"No locks available"),
    (38, b"Function not implemented"),
    (39, b"Directory not empty"),
    (40, b"Too many levels of symbolic links"),
    (42, b"No message of desired type"),
    (43, b"Identifier removed"),
    (44, b"Channel number out of range"),
    (45, b"Level 2 not synchronized"),
    (46, b"Level 3 halted"),
    (47, b"Level 3 reset"),
    (48, b"Link number out of range"),
    (49, b"Protocol driver not attached"),
    (50, b"No CSI structure available"),
    (51, b"Level 2 halted"),
    (52, b"Invalid exchange"),
    (53, b"Invalid request descriptor"),
    (54, b"Exchange full"),
    (55, b"No anode"),
    (56, b"Invalid request code"),
    (57, b"Invalid slot"),
    (59, b"Bad font file format"),
    (60, b"Device not a stream"),
    (61, b"No data available"),
    (62, b"Timer expired"),
    (63, b"Out of streams resources"),
    (64, b"Machine is not on the network"),
    (65, b"Package not installed"),
    (66, b"Object is remote"),
    (67, b"Link has been severed"),
    (68, b"Advertise error"),
    (69, b"Srmount error"),
    (70, b"Communication error on send"),
    (71, b"Protocol error"),
    (72, b"Multihop attempted"),
    (73, b"RFS specific error"),
    (74, b"Bad message"),
    (75, b"Value too large for defined data type"),
    (76, b"Name not unique on network"),
    (77, b"File descriptor in bad state"),
    (78, b"Remote address changed"),
    (79, b"Can not access a needed shared library"),
    (80, b"Accessing a corrupted shared library"),
    (81, b".lib section in a.out corrupted"),
    (82, b"Attempting to link in too many shared libraries"),
    (83, b"Cannot exec a shared library directly"),
    (84, b"Invalid or incomplete multibyte or wide character"),
    (85, b"Interrupted system call should be restarted"),
    (86, b"Streams pipe error"),
    (87, b"Too many users"),
    (88, b"Socket operation on non-socket"),
    (89, b"Destination address required"),
    (90, b"Message too long"),
    (91, b"Protocol wrong type for socket"),
    (92, b"Protocol not available"),
    (93, b"Protocol not supported"),
    (94, b"Socket type not supported"),
    (95, b"Operation not supported"),
    (96, b"Protocol family not supported"),
    (97, b"Address family not supported by protocol"),
    (98, b"Address already in use"),
    (99, b"Cannot assign requested address"),
    (100, b"Network is down"),
    (101, b"Network is unreachable"),
    (102, b"Network dropped connection on reset"),
    (103, b"Software caused connection abort"),
    (104, b"Connection reset by peer"),
    (105, b"No buffer space available"),
    (106, b"Transport endpoint is already connected"),
    (107, b"Transport endpoint is not connected"),
    (108, b"Cannot send after transport endpoint shutdown"),
    (109, b"Too many references: cannot splice"),
    (110, b"Connection timed out"),
    (111, b"Connection refused"),
    (112, b"Host is down"),
    (113, b"No route to host"),
    (114, b"Operation already in progress"),
    (115, b"Operation now in progress"),
    (116, b"Stale file handle"),
    (117, b"Structure needs cleaning"),
    (118, b"Not a XENIX named type file"),
    (119, b"No XENIX semaphores available"),
    (120, b"Is a named type file"),
    (121, b"Remote I/O error"),
    (122, b"Disk quota exceeded"),
    (123, b"No medium found"),
    (124, b"Wrong medium type"),
    (125, b"Operation canceled"),
    (126, b"Required key not available"),
    (127, b"Key has expired"),
    (128, b"Key has been revoked"),
    (129, b"Key was rejected by service"),
    (130, b"Owner died"),
    (131, b"State not recoverable"),
    (132, b"Operation not possible due to RF-kill"),
    (133, b"Memory page has hardware error"),
];

const UNLISTED: &[(i128, &[u8])] = &[
    (0, b"Unknown error 0"),
    (-1, b"Unknown error -1"),
    (41, b"Unknown error 41"),
    (58, b"Unknown error 58"),
    (134, b"Unknown error 134"),
    (-2147483648, b"Unknown error -2147483648"),
    (2147483647, b"Unknown error 2147483647"),
    (100000000000000000, b"Unknown error 100000000000000000"),
    (18446744073709551616, b"Unknown error 18446744073709551616"),
    (
        -18446744073709551616,
        b"Unknown error -18446744073709551616",
    ),
];

const CAUSES: &[(&str, &[u8])] = &[
    ("NotFound", b"No such file or directory"),
    ("PermissionDenied", b"Permission denied"),
    ("BrokenPipe", b"Broken pipe"),
    ("Interrupted", b"Interrupted system call"),
    ("AlreadyExists", b"File exists"),
    ("InvalidInput", b"Invalid argument"),
    ("IsDirectory", b"Is a directory"),
    ("NotDirectory", b"Not a directory"),
    ("NotEmpty", b"Directory not empty"),
    ("Unsupported", b"Operation not supported"),
    ("CapabilityDenied", b"Capability denied"),
    ("Revoked", b"Capability revoked"),
];

fn int_expr(n: i128) -> String {
    if n < 0 {
        format!("(sub_int (0 : Int) ({} : Int))", n.unsigned_abs())
    } else {
        format!("({n} : Int)")
    }
}

#[test]
fn error_text_matches_exact_vectors() {
    let mut source = "import Capability.System.ErrorText (io_error_text, errno_text)\n".to_owned();
    let mut cases = Vec::new();
    for &(cause, expected) in CAUSES {
        cases.push((format!("io_error_text IOError.{cause}"), expected));
    }
    for &(n, expected) in ERRNOS.iter().chain(UNLISTED) {
        let n = int_expr(n);
        cases.push((format!("errno_text {n}"), expected));
        cases.push((format!("io_error_text (IOError.Other {n})"), expected));
    }
    for (i, (expr, _)) in cases.iter().enumerate() {
        writeln!(source, "const row_{i} : Bytes = {expr}").expect("write fixture row");
    }
    let (env, mut store) = load(&source);
    let mut mismatches = Vec::new();
    for (i, (expr, expected)) in cases.iter().enumerate() {
        let got = eval_bytes(&format!("row_{i}"), &env, &mut store);
        if got.as_slice() != *expected {
            mismatches.push(format!(
                "{expr}: got {:?}, want {:?}",
                String::from_utf8_lossy(&got),
                String::from_utf8_lossy(expected)
            ));
        }
    }
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
}

fn eval_release_row(name: &str, env: &ElabEnv, store: &mut EvalStore) -> EvalVal {
    let p = &env.prelude_env;
    // The trace identity is private even as a type name in surface source.
    // Supply the test datum in core and check the entire row application.
    let trace = apply_args(
        Term::constructor(p.private_resource_trace_identity_id, vec![]),
        &[Term::IntLit(1.into()), Term::IntLit(2.into())],
    );
    let failure = apply_args(
        Term::constructor(p.release_failed_id, vec![]),
        &[
            Term::constructor(p.fs_handle_id, vec![]),
            trace,
            Term::const_(env.globals["release_cause"], vec![]),
        ],
    );
    let call = Term::app(Term::const_(env.globals[name], vec![]), failure);
    let ty = infer(&env.env, &Context::new(), &call).expect("release fixture is well typed");
    eval_checked(&call, &ty, &env.env, store).expect("evaluate release row")
}

#[test]
fn resource_io_error_matches_each_constructor() {
    const RELEASE: &str = "ReleaseFailed ResourceKind.FsHandle trace (IOError.Other 28)";
    let cases = [
        (
            "ResourceHostIO (IOError.Other 5)",
            "Some IOError (IOError.Other 5)",
        ),
        ("Closed", "None IOError"),
        ("MalformedResource", "None IOError"),
        ("RightNotHeld (1 : Int) (2 : Int)", "None IOError"),
        (RELEASE, "Some IOError (IOError.Other 28)"),
        (
            "ResourceKindMismatch ResourceKind.FsHandle ResourceKind.Buffer",
            "None IOError",
        ),
        ("BufferLimit", "None IOError"),
        ("AllocationFailed", "None IOError"),
        ("InvalidOffset", "None IOError"),
        ("InvalidBounds", "None IOError"),
        ("NoProgress", "None IOError"),
        ("MappingLimit", "None IOError"),
    ];
    let mut source = "import Capability.System.ErrorText (resource_io_error)\n\
                      const release_cause : IOError = IOError.Other 28\n"
        .to_owned();
    for (i, &(input, expected)) in cases.iter().enumerate() {
        if input == RELEASE {
            writeln!(
                source,
                "fn row_{i} (failure : ResourceError) : Option IOError = resource_io_error failure"
            )
        } else {
            writeln!(
                source,
                "const row_{i} : Option IOError = resource_io_error (ResourceError.{input})"
            )
        }
        .expect("write fixture row");
        writeln!(source, "const expected_{i} : Option IOError = {expected}")
            .expect("write expected result");
    }
    let (env, mut store) = load(&source);
    for (i, &(input, expected)) in cases.iter().enumerate() {
        let name = format!("row_{i}");
        let got = if input == RELEASE {
            eval_release_row(&name, &env, &mut store)
        } else {
            eval_decl(&name, &env, &mut store)
        };
        let want = eval_decl(&format!("expected_{i}"), &env, &mut store);
        assert_eq!(got, want, "ResourceError.{input}: expected {expected}");
    }
}

/// Promise class: normative compatibility vector. The rows are the seed's
/// `lost-output-state-machine` table: the events in order, the final state, and
/// what to report.
#[test]
fn lost_output_follows_the_order_of_events() {
    const MESSAGE: &str = "after_message";
    const GOOD: &str = "after_write (Ok IOError Unit MkUnit)";
    const FULL: &str = "after_write (Err IOError Unit (IOError.Other 28))";
    const BROKEN: &str = "after_write (Err IOError Unit (IOError.Other 5))";
    const NONE: (&str, &str) = ("NoneLost", "None Bytes");
    const FULL_REASON: (&str, &str) = (
        "LostWithReason (IOError.Other 28)",
        "Some Bytes b\"write error: No space left on device\"",
    );
    const BROKEN_REASON: (&str, &str) = (
        "LostWithReason (IOError.Other 5)",
        "Some Bytes b\"write error: Input/output error\"",
    );
    const NO_REASON: (&str, &str) = ("LostWithoutReason", "Some Bytes b\"write error\"");
    let cases: &[(&[&str], (&str, &str))] = &[
        (&[], NONE),
        (&[MESSAGE], NONE),
        (&[GOOD], NONE),
        (&[FULL], FULL_REASON),
        (&[FULL, MESSAGE], NO_REASON),
        (&[FULL, MESSAGE, MESSAGE], NO_REASON),
        (&[FULL, BROKEN], BROKEN_REASON),
        (&[FULL, MESSAGE, BROKEN], BROKEN_REASON),
        (&[FULL, GOOD], FULL_REASON),
        (&[FULL, MESSAGE, GOOD], NO_REASON),
    ];
    let mut source = "import Capability.System.ErrorText (LostOutput, NoneLost, LostWithReason, \
                      LostWithoutReason, after_write, after_message, write_error_text)\n"
        .to_owned();
    for (i, (events, (state, text))) in cases.iter().enumerate() {
        let reached = events.iter().fold("NoneLost".to_owned(), |state, event| {
            format!("{event} ({state})")
        });
        writeln!(
            source,
            "const state_{i} : LostOutput = {reached}\n\
             const expected_state_{i} : LostOutput = {state}\n\
             const text_{i} : Option Bytes = write_error_text state_{i}\n\
             const expected_text_{i} : Option Bytes = {text}"
        )
        .expect("write fixture row");
    }
    let (env, mut store) = load(&source);
    for (i, (events, _)) in cases.iter().enumerate() {
        for what in ["state", "text"] {
            let got = eval_decl(&format!("{what}_{i}"), &env, &mut store);
            let want = eval_decl(&format!("expected_{what}_{i}"), &env, &mut store);
            assert_eq!(got, want, "{what} after {events:?}");
        }
    }
}

#[test]
fn error_text_adds_no_trusted_identity() {
    let mut env = ElabEnv::new().expect("prelude");
    let roots = [root()];
    for provider in [
        "Capability.Parsing.Numeric",
        "Core.Classes.LawfulClasses",
        "Core.Logic.Transport",
        "Data.Numeric.FixedWidth",
        "Data.Text.Lines",
    ] {
        env.elaborate_module_from_roots(&roots, provider)
            .unwrap_or_else(|error| panic!("load {provider}: {error:?}"));
    }
    let before: BTreeSet<_> = env.env.trusted_base().into_iter().collect();
    env.elaborate_module_from_roots(&roots, MODULE)
        .expect("ErrorText roots-loads");
    let after: BTreeSet<_> = env.env.trusted_base().into_iter().collect();
    assert_eq!(after, before);
}
