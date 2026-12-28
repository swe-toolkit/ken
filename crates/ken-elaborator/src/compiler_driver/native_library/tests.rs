use super::*;

fn shape_of(source: &str) -> Result<LibraryExportShape, String> {
    let mut env = ElabEnv::new().unwrap();
    let results = env.elaborate_file_v1(source).unwrap();
    let id = results
        .iter()
        .find(|result| result.name == "f")
        .unwrap()
        .def_id;
    let Some(Decl::Transparent { ty, .. }) = env.env.lookup(id) else {
        unreachable!()
    };
    export_shape(&env, ty)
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
        Err("the type of argument 2 depends on an earlier argument".to_string())
    );
    assert_eq!(
        of("fn f (b : Bool) : Either b = match b { True ↦ (1 : Int); False ↦ True }"),
        Err("its result type depends on an argument".to_string())
    );
    assert_eq!(
        of("fn f (b : Bool) (x : Same b) : Either True = x"),
        Ok(LibraryExportShape {
            arguments: vec![LibraryScalar::Bool, LibraryScalar::Int],
            result: LibraryScalar::Int,
        })
    );
}
