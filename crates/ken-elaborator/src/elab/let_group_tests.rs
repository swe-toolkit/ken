use super::stack_probe;
use crate::ElabEnv;

const BINDINGS: usize = 16;

/// Promise class: durable invariant, constant native stack per `let` binding.
/// MEASURED: the 16 values of one group are elaborated at one native stack
/// position, checked and inferred.
/// CLAIMED: the elaborator's stack use does not grow with a group's length.
/// THE GAP: performed `let`s are outside it; each still elaborates its body
/// from inside its bind. The depth rows in `lang_let_group_depth` cannot see
/// this property: a recursive walk with frames this small also passes them.
#[test]
fn a_group_elaborates_every_value_at_one_stack_position() {
    let group = (0..BINDINGS)
        .map(|i| match i {
            0 => "v0 : Nat = x".to_owned(),
            _ => format!("v{i} : Nat = v{}", i - 1),
        })
        .collect::<Vec<_>>()
        .join("; ");
    let last = BINDINGS - 1;
    for (mode, source) in [
        ("checked", format!("fn deep (x : Nat) : Nat = let {group} in v{last}")),
        (
            "inferred",
            format!(
                "fn same (n : Nat) : Nat = n\n\
                 fn deep (x : Nat) : Nat = (let {group} in same) x"
            ),
        ),
    ] {
        let mut env = ElabEnv::new().expect("prelude");
        let positions = stack_probe::record(|| {
            env.elaborate_file(&source).expect("the group elaborates");
        });
        assert_eq!(positions.len(), BINDINGS, "{mode}: one visit per value");
        assert!(
            positions.iter().all(|position| *position == positions[0]),
            "{mode}: the stack position moved between bindings: {positions:x?}"
        );
    }
}
