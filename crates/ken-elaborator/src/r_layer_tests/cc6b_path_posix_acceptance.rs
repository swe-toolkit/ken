//! CC6b `Capability.Filesystem.Path.Posix` acceptance.

#[path = "../../tests/support/catalog_or.rs"]
mod catalog_or;

use std::collections::BTreeSet;
use std::ops::{Deref, DerefMut};

use ken_elaborator::{ElabEnv, NumericLitVal};
use ken_interp::eval::{apply, eval, EvalStore, EvalVal, ListCharIds};
use ken_kernel::{Decl, GlobalId};

include!("../../tests/support/catalog_private/cat_cc6b_path_posix_acceptance.rs");

#[test]
fn package_roots_loads_and_adds_zero_trust() {
    let mut env = ElabEnv::new().expect("prelude bootstrap");
    for provider in [
        "Core.Logic.Compare",
        "Core.Classes.LawfulClasses",
        "Data.Collections.Derived",
    ] {
        env.elaborate_module_from_roots(&[catalog_or::catalog_root()], provider)
            .unwrap_or_else(|error| panic!("Posix provider {provider} must roots-load: {error:?}"));
    }
    let before: BTreeSet<_> = env.env.trusted_base().into_iter().collect();
    let before_classes = env.class_env.class_entries().count();
    let before_instances = env.class_env.instances.len();
    env.elaborate_module_from_roots(&[catalog_or::catalog_root()], PATH_POSIX_MODULE)
        .expect("Path.Posix package must roots-load");
    let after: BTreeSet<_> = env.env.trusted_base().into_iter().collect();
    assert_eq!(
        before, after,
        "Path.Posix must add zero trusted declarations"
    );
    assert_eq!(
        env.class_env.class_entries().count(),
        before_classes,
        "Path.Posix must not mint a class"
    );
    assert_eq!(
        env.class_env.instances.len(),
        before_instances,
        "Path.Posix must not mint an instance"
    );
}
