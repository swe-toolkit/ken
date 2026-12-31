use ken_runtime::{LibraryCarrier, LibraryType};

use super::*;

fn shape_of(source: &str) -> Result<LibraryExportShape, String> {
    let mut env = ElabEnv::new().unwrap();
    let results = env.elaborate_file_v1(source).unwrap();
    let id = results
        .iter()
        .find(|result| result.name == "f")
        .unwrap()
        .def_id;
    let Some(Decl::Transparent { ty, body, .. }) = env.env.lookup(id) else {
        unreachable!()
    };
    export_type(&env, &DeclaredNames::of(&env).unwrap(), ty, body).map(|ty| ty.shape)
}

fn ty(name: &str, carrier: LibraryCarrier) -> LibraryType {
    LibraryType {
        name: name.to_string(),
        carrier,
    }
}

/// Promise class: durable invariant. MEASURED: a type that names an earlier
/// argument is refused as such, in an argument and in the result, and a family that
/// ignores its index is the type that it always is. CLAIMED: no dependent type
/// crosses the boundary of a library.
#[test]
fn a_dependent_type_has_no_shape() {
    let family = "fn Either (b : Bool) : Type = match b { True ↦ Int; False ↦ Bool }\nfn Same (b : Bool) : Type = Int\n";
    let of = |declaration: &str| shape_of(&format!("{family}{declaration}"));
    assert_eq!(
        of("fn f (b : Bool) (x : Either b) : Bool = b"),
        Err("argument 2 has a type that depends on an earlier argument".to_string())
    );
    assert_eq!(
        of("fn f (b : Bool) : Either b = match b { True ↦ (1 : Int); False ↦ True }"),
        Err("its result has a type that depends on an earlier argument".to_string())
    );
    assert_eq!(
        of("fn f (b : Bool) (x : Same b) : Either True = x"),
        Ok(LibraryExportShape {
            arguments: vec![
                ty("Bool", LibraryCarrier::Bool),
                ty("Int", LibraryCarrier::Int),
            ],
            result: ty("Int", LibraryCarrier::Int),
        })
    );
}

/// Promise class: durable invariant. MEASURED: the file names of an identifier, of
/// operators and of names that differ in one character. CLAIMED: a file of an export
/// stands in the folder of the library, and no two exports share one.
#[test]
fn an_export_has_a_file_of_its_own_in_the_folder() {
    let name = |export: &str| saved_export_file_name("Some.Counting", export);
    assert_eq!(name("step_2'"), "Some.Counting.step_2'.kenexport");
    let names = ["/", "</>", "<%2f>", "..", "\\", "%2f"].map(name);
    for name in &names {
        assert_eq!(Path::new(name).components().count(), 1, "{name}");
    }
    assert_eq!(names.iter().collect::<BTreeSet<_>>().len(), names.len());
}

/// Promise class: durable invariant. MEASURED: what stands in a folder when one of
/// three files cannot be opened, because a folder has its name. CLAIMED: a build
/// that fails leaves no part of a library, and removes nothing that it did not write.
#[test]
fn a_failed_write_leaves_no_part_of_a_library() {
    let directory = tempfile::tempdir().unwrap();
    let path = |name: &str| directory.path().join(name);
    std::fs::create_dir(path("second")).unwrap();
    std::fs::write(path("other"), "kept").unwrap();
    let files = ["first", "second", "third"].map(|name| (path(name), name.into()));
    assert!(write_all_or_none(directory.path(), &files).is_err());
    let mut left = std::fs::read_dir(directory.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect::<Vec<_>>();
    left.sort();
    assert_eq!(left, ["other", "second"]);

    std::fs::remove_dir(path("second")).unwrap();
    write_all_or_none(directory.path(), &files).unwrap();
    for (path, octets) in &files {
        assert_eq!(&std::fs::read(path).unwrap(), octets);
    }
}
