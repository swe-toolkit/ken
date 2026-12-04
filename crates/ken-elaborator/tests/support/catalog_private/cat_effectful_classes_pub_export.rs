// Shared test helpers for the in-crate and integration rows.

const EFFECTFUL_CLASSES: &str = "Core.Classes.EffectfulClasses";

fn catalog_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("catalog/packages")
}

fn load_effectful_classes() -> (ElabEnv, BTreeSet<GlobalId>) {
    let mut env = ElabEnv::new().expect("base environment");
    let ids = env
        .elaborate_module_from_roots(&[catalog_root()], EFFECTFUL_CLASSES)
        .expect("EffectfulClasses must elaborate through the real roots loader")
        .into_iter()
        .collect();
    (env, ids)
}

fn term_mentions(term: &Term, target: GlobalId) -> bool {
    match term {
        Term::Const { id, .. } | Term::IndFormer { id, .. } | Term::Constructor { id, .. }
            if *id == target =>
        {
            true
        }
        Term::Elim { fam, .. } if *fam == target => true,
        _ => term
            .children()
            .into_iter()
            .any(|child| term_mentions(child, target)),
    }
}

fn provider_identity(env: &ElabEnv, surface: &str) -> GlobalId {
    if surface == "Applicative" {
        env.class_env
            .class_by_id(env.globals[&format!("{EFFECTFUL_CLASSES}.{surface}")])
            .expect("Applicative must remain a registered checked class")
            .projection
            .type_id
    } else {
        env.globals[&format!("{EFFECTFUL_CLASSES}.{surface}")]
    }
}
