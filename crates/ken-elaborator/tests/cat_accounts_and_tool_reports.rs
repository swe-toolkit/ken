//! APP-COREUTILS-WHOAMI-GROUPS: the packages that `id`, `whoami` and `groups` share, their
//! laws, and what they trust. What the tools print is in `ken-cli`'s tests
//! `cat_coreutils_id` and `cat_coreutils_whoami_groups`.

#[path = "support/catalog_or.rs"]
mod catalog_or;

use std::collections::BTreeSet;

use ken_elaborator::ElabEnv;

const MODULES: [&str; 4] = [
    "Capability.Process.Options",
    "Capability.Process.Report",
    "Capability.System.Groups",
    "Capability.System.Accounts",
];

fn load(env: &mut ElabEnv, module: &str) {
    env.elaborate_module_from_roots(&[catalog_or::catalog_root()], module)
        .unwrap_or_else(|error| panic!("{module} loads: {error:?}"));
}

/// AC-2, "with its laws". Promise class: durable invariant.
///
/// MEASURED: the trusted base before and after the four modules load, after the modules that
/// they import, and that their examples check. CLAIMED: none of them declares an axiom. THE
/// GAP: what the imported modules trust is not looked at here.
#[test]
fn the_shared_packages_add_no_trust() {
    let mut env = ElabEnv::new().expect("prelude");
    for provider in [
        "Capability.Console.Text",
        "Capability.Process.Environment",
        "Capability.Process.Exit",
        "Capability.System.ErrorText",
        "Capability.System.Host",
        "Data.Binary.BytesJoin",
        "Data.Collections.Derived",
        "Data.Sums.Combinators",
        "Data.Text.OperandQuote",
    ] {
        load(&mut env, provider);
    }
    let trusted = |env: &ElabEnv| -> BTreeSet<_> { env.env.trusted_base().into_iter().collect() };
    let before = trusted(&env);
    for module in MODULES {
        load(&mut env, module);
        env.execute_loaded_entry_checked_fences(module)
            .unwrap_or_else(|error| panic!("the fences of {module} check: {error:?}"));
        assert_eq!(trusted(&env), before, "{module} adds no trust");
    }
}

/// AC-2, "with its laws". Promise class: durable invariant.
///
/// MEASURED: a client that states the laws for all their arguments, with public names only.
/// CLAIMED: no group is lost or added on the way from the system to the pieces of a line; a
/// user is missing only if the system said so; `--` makes operands of all that follows; and
/// a report that is passed on gives the tool's failure code after a message or lost output,
/// whatever is written later; and the end of the run says nothing about a reader that has gone.
/// THE GAP: a tool that goes on with `no_report` instead of the report it got loses the failure,
/// and no law prevents that. That `--` has the shape `TwoDashes`, and that the tools use these
/// functions, is shown by their rows.
#[test]
fn a_client_gets_the_laws() {
    let mut env = ElabEnv::new().expect("prelude");
    for module in MODULES {
        load(&mut env, module);
    }
    env.elaborate_file(
        "import Core.Logic.Transport (cong, trans)\n\
         import Capability.Process.Options (Ending, Shape, TwoDashes, read_operands, shape_of)\n\
         import Capability.Process.Report\n\
           (PieceRule, Report, failure, report_code_with, report_message,\n\
             report_piece, report_problem, report_write)\n\
         import Capability.System.Accounts\n\
           (Piece, Style, numbers_of, separated, user_or_problem)\n\
         import Capability.System.Groups (own_groups_first, process_groups)\n\
         import Core.Classes.LawfulClasses (DecEq_instance_Int)\n\
         import Data.Collections.Derived (contains)\n\
         theorem printed (n : Int) (r : Int) (e : Int) (gs : List Int) (b : Bytes) (s : Style)\n\
             : Equal Bool\n\
                 (contains Int DecEq_instance_Int n (numbers_of (separated b s (own_groups_first r e gs))))\n\
                 (contains Int DecEq_instance_Int n (Cons Int r (Cons Int e gs))) =\n\
           trans Bool\n\
             (contains Int DecEq_instance_Int n (numbers_of (separated b s (own_groups_first r e gs))))\n\
             (contains Int DecEq_instance_Int n (own_groups_first r e gs))\n\
             (contains Int DecEq_instance_Int n (Cons Int r (Cons Int e gs)))\n\
             (cong (List Int) Bool (numbers_of (separated b s (own_groups_first r e gs)))\n\
               (own_groups_first r e gs) (contains Int DecEq_instance_Int n)\n\
               (separated::keeps_numbers b s (own_groups_first r e gs)))\n\
             (own_groups_first::are_all n r e gs)\n\
         theorem of_the_process (n : Int) (e : Int) (gs : List Int)\n\
             : Equal Bool (contains Int DecEq_instance_Int n (process_groups e gs)) (contains Int DecEq_instance_Int n (Cons Int e gs)) =\n\
           process_groups::are_all n e gs\n\
         theorem missing (o : Bytes) (a : Result IOError (Option UserAccount))\n\
             (none : Equal (Result Bytes (Option UserAccount)) (user_or_problem o a)\n\
               (Ok Bytes (Option UserAccount) (None UserAccount)))\n\
             : Equal (Result IOError (Option UserAccount)) a\n\
                 (Ok IOError (Option UserAccount) (None UserAccount)) =\n\
           user_or_problem::missing_is_answered o a none\n\
         theorem behind_dashes (t : Bytes) (h : Bytes) (v : Bytes) (p : Bool) (d : Bytes)\n\
             (rest : List Bytes) (dashes : Equal Shape (shape_of d) TwoDashes)\n\
             : Equal (Result Ending (List Bytes)) (read_operands t h v p (Cons Bytes d rest))\n\
                 (Ok Ending (List Bytes) rest) =\n\
           read_operands::after_two_dashes t h v p d rest dashes\n\
         theorem failed_stays (n : UInt8) (o : ExitCode) (r : Report) (w : Result IOError Unit)\n\
             : Equal ExitCode (report_code_with n o (report_write w (report_message r)))\n\
                 (ExitCode.Failure n) =\n\
           report_code_with::write_keeps_failure n o w (report_message r)\n\
             (report_code_with::message_fails n o r)\n\
         theorem lost_stays (n : UInt8) (o : ExitCode) (r : Report) (c : IOError)\n\
             (w : Result IOError Unit)\n\
             : Equal ExitCode\n\
                 (report_code_with n o (report_write w (report_write (Err IOError Unit c) r)))\n\
                 (ExitCode.Failure n) =\n\
           report_code_with::write_keeps_failure n o w (report_write (Err IOError Unit c) r)\n\
             (report_code_with::lost_line_fails n o c r)\n\
         theorem lost_piece_stays (n : UInt8) (o : ExitCode) (r : Report) (c : IOError)\n\
             (p : PieceRule) (before : Int) (after : Int) (w : Result IOError Unit)\n\
             : Equal ExitCode\n\
                 (report_code_with n o\n\
                   (report_piece p after w (report_piece p before (Err IOError Unit c) r)))\n\
                 (ExitCode.Failure n) =\n\
           report_code_with::piece_keeps_failure n o p after w\n\
             (report_piece p before (Err IOError Unit c) r)\n\
             (report_code_with::lost_piece_fails n o p before c r)\n\
         fn plain_code (r : Report) : ExitCode = report_code_with 1 ExitCode.Success r\n\
         theorem one_is_the_plain_failure (r : Report)\n\
             : Equal ExitCode (plain_code (report_message r)) failure =\n\
           report_code_with::message_fails 1 ExitCode.Success r\n\
         theorem nothing_about_a_gone_reader (r : Report)\n\
             : Equal (Option Bytes)\n\
                 (report_problem (report_write (Err IOError Unit IOError.BrokenPipe) r))\n\
                 (None Bytes) =\n\
           report_problem::gone_reader_is_not_reported IOError.BrokenPipe r Proved\n\
         theorem nor_about_one_of_a_piece (r : Report) (p : PieceRule) (n : Int)\n\
             : Equal (Option Bytes)\n\
                 (report_problem (report_piece p n (Err IOError Unit IOError.BrokenPipe) r))\n\
                 (None Bytes) =\n\
           report_problem::gone_reader_of_a_piece_is_not_reported p n IOError.BrokenPipe r Proved",
    )
    .expect("a client gets the laws");
}

/// Promise class: durable invariant.
///
/// MEASURED: a client with `no_report` and one with the constructor of a report. CLAIMED: a
/// tool gets a report only from `no_report` and from the steps, which keep a failure of the
/// report that they are given. THE GAP: a tool can begin again with `no_report`, and then the
/// failure is lost. Neither the type nor this test prevents that.
#[test]
fn a_report_comes_only_from_no_report_and_the_steps() {
    let client = |name: &str| {
        let mut env = ElabEnv::new().expect("prelude");
        load(&mut env, "Capability.Process.Report");
        let text = format!("import Capability.Process.Report ({name})\nconst client : Int = 0");
        env.elaborate_file(&text).map(|_| ())
    };
    client("no_report").expect("a public name");
    client("MkReport").expect_err("a private constructor");
}
