//! APP-COREUTILS-NICE: `Capability.Process.Command`, which `env`, `timeout` and `nice` share.
//! What the search finds and how the tools end is in `ken-cli`'s tests of these tools.

#[path = "support/catalog_or.rs"]
mod catalog_or;

use std::collections::BTreeSet;

use ken_elaborator::ElabEnv;

const MODULE: &str = "Capability.Process.Command";

fn load(env: &mut ElabEnv, module: &str) {
    env.elaborate_module_from_roots(&[catalog_or::catalog_root()], module)
        .unwrap_or_else(|error| panic!("{module} loads: {error:?}"));
}

/// Promise class: durable invariant.
///
/// MEASURED: the trusted base before and after the module loads, after the modules that it
/// imports, and that its example checks. CLAIMED: it declares no axiom. THE GAP: what the
/// imported modules trust is not looked at here.
#[test]
fn the_shared_package_adds_no_trust() {
    let mut env = ElabEnv::new().expect("prelude");
    for provider in [
        "Capability.Filesystem.Path.Posix",
        "Capability.Process.Child",
        "Capability.Process.Environment",
        "Capability.Process.Exit",
        "Capability.System.ErrorText",
        "Capability.System.IO",
        "Capability.System.Readiness",
        "Capability.System.Resource",
        "Capability.Time.Monotonic",
        "Core.Classes.LawfulClasses",
        "Core.Logic.Transport",
        "Data.Collections.Derived",
        "Data.Numeric.FixedWidth",
        "Data.Text.Lines",
    ] {
        load(&mut env, provider);
    }
    let trusted = |env: &ElabEnv| -> BTreeSet<_> { env.env.trusted_base().into_iter().collect() };
    let before = trusted(&env);
    load(&mut env, MODULE);
    env.execute_loaded_entry_checked_fences(MODULE)
        .unwrap_or_else(|error| panic!("the fences of {MODULE} check: {error:?}"));
    assert_eq!(trusted(&env), before);
}

/// Promise class: durable invariant.
///
/// MEASURED: a client that states the laws for all their arguments, with public names only.
/// CLAIMED: a tool that uses `command_exit_code` reports success only for a command that has
/// ended by itself with 0, `run_command` answers a signal with that signal alone and sets no
/// time, and a name with a slash is never looked for in `PATH`. THE GAP: that the tools use it,
/// and what the system does with the paths and the signals, is shown by their rows.
#[test]
fn a_client_gets_the_laws() {
    let mut env = ElabEnv::new().expect("prelude");
    load(&mut env, MODULE);
    env.elaborate_file(
        "import Capability.Filesystem.Path.Posix (path_slash_byte)\n\
         import Capability.Process.Command\n\
           (CommandReply, MkCommandReply, SignalCame, command_exit_code, command_paths,\n\
             hand_on, is_zero)\n\
         import Capability.Process.Child (ChildSignal)\n\
         import Core.Classes.LawfulClasses (DecEq_instance_UInt8)\n\
         import Data.Collections.Derived (contains)\n\
         theorem only_zero (c : UInt8)\n\
             : Equal ExitCode (command_exit_code (ChildExit.Exited c)) ExitCode.Success\n\
               → Equal Bool (is_zero c) True =\n\
           command_exit_code::success_is_zero c\n\
         theorem no_signal (s : UInt8)\n\
             : Equal ExitCode (command_exit_code (ChildExit.Signaled s)) ExitCode.Success\n\
               → Bottom =\n\
           command_exit_code::signal_is_failure s\n\
         theorem that_signal (u : Unit) (s : ChildSignal)\n\
             : Equal (CommandReply Unit) (hand_on u (SignalCame s))\n\
               (MkCommandReply Unit u (Cons ChildSignal s (Nil ChildSignal)) (None Int)) =\n\
           hand_on::same_signal u s\n\
         theorem one_path (n : Bytes) (e : List (Prod Bytes Bytes))\n\
             (slash : Equal Bool\n\
               (contains UInt8 DecEq_instance_UInt8 path_slash_byte (bytes_to_list n)) True)\n\
             : Equal (List Bytes) (command_paths n e) (Cons Bytes n (Nil Bytes)) =\n\
           command_paths::path_is_itself n e slash",
    )
    .expect("a client gets the laws");
}
