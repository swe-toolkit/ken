// Shared test helpers for the in-crate and integration rows.

const MODULE: &str = "Data.Collections.PriorityQueue";

const LAWFUL: &str = "Core.Classes.LawfulClasses";

fn catalog_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("catalog/packages")
}

fn load_module() -> (ElabEnv, Vec<GlobalId>) {
    let mut env = ElabEnv::new().expect("base environment");
    let ids = env
        .elaborate_module_from_roots(&[catalog_root()], MODULE)
        .expect("PriorityQueue must elaborate through its declared provider import");
    (env, ids)
}

struct Api {
    carrier: GlobalId,
    empty: GlobalId,
    insert: GlobalId,
    find_min: GlobalId,
    pop_min: GlobalId,
    merge: GlobalId,
    empty_ctor: GlobalId,
    node_ctor: GlobalId,
    rank: GlobalId,
    make_node: GlobalId,
    meld: GlobalId,
}

impl Api {
    fn from_env(env: &ElabEnv) -> Self {
        let id = |name: &str| env.globals[&format!("{MODULE}.{name}")];
        Self {
            carrier: id("PriorityQueue"),
            empty: id("empty"),
            insert: id("insert"),
            find_min: id("find_min"),
            pop_min: id("pop_min"),
            merge: id("merge"),
            empty_ctor: id("Empty"),
            node_ctor: id("Node"),
            rank: id("rank"),
            make_node: id("make_node"),
            meld: id("meld"),
        }
    }
}
