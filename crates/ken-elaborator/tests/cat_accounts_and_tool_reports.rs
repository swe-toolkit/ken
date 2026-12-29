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
/// a report that is passed on gives exit code 1 after a message or a lost line, whatever is
/// written later. THE GAP: a tool that goes on with `no_report` instead of the report it got
/// loses the failure, and no law prevents that. That `--` has the shape `TwoDashes`, and that
/// the tools use these functions, is shown by their rows.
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
           (Report, failure, report_code, report_message, report_write)\n\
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
         theorem failed_stays (r : Report) (w : Result IOError Unit)\n\
             : Equal ExitCode (report_code (report_write w (report_message r))) failure =\n\
           report_code::write_keeps_failure w (report_message r) (report_code::message_fails r)\n\
         theorem lost_stays (r : Report) (c : IOError) (w : Result IOError Unit)\n\
             : Equal ExitCode\n\
                 (report_code (report_write w (report_write (Err IOError Unit c) r))) failure =\n\
           report_code::write_keeps_failure w (report_write (Err IOError Unit c) r)\n\
             (report_code::lost_line_fails c r)",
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
