//! I-4 §D: anonymous boundary-header parser and independent reader seams.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use ken_elaborator::lexer::{Lexer, Token};
use ken_elaborator::{
    BoundaryHeader, BoundaryKind, CapabilityDecl, Decl, ElabEnv, ElabError, parser,
};

static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

struct FixtureRoot(PathBuf);

impl FixtureRoot {
    fn new(label: &str) -> Self {
        let serial = NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed);
        let label = format!("ken-i4d-{label}-{}-{serial}", std::process::id());
        let path = std::env::temp_dir().join(label);
        fs::create_dir_all(&path).expect("create I-4 §D fixture root");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }

    fn write(&self, relative: &str, source: &str) {
        let path = self.0.join(relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("create fixture parent");
        }
        fs::write(path, source).expect("write fixture");
    }
}

impl Drop for FixtureRoot {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn parsed_header(source: &str) -> BoundaryHeader {
    let decls = parser::parse_decls(source).expect("boundary source parses");
    match decls.as_slice() {
        [
            Decl::BoundaryDecl {
                kind,
                admits,
                capabilities,
                allow_root_execution,
                ..
            },
        ] => BoundaryHeader {
            kind: *kind,
            admits: admits.clone(),
            capabilities: capabilities.clone(),
            allow_root_execution: *allow_root_execution,
        },
        other => panic!("expected one boundary AST node, got {other:?}"),
    }
}

fn fs(authority: &str) -> Vec<CapabilityDecl> {
    vec![CapabilityDecl {
        family: "FS".to_string(),
        authority: authority.to_string(),
        classes: Vec::new(),
        root: None,
        follow_within_scope: false,
    }]
}

/// Promise class: durable invariant (spec 33 §3.2.1).
///
/// MEASURED: the parsed policy of FS declarations with and without the word,
/// and the error for any other word there. CLAIMED: only `FollowWithinScope`,
/// only after an FS declaration's authority and root, asks to follow links;
/// the default has no spelling. THE GAP: what the policy does is measured by
/// the runtime rows.
#[test]
fn only_an_fs_declaration_asks_to_follow_links() {
    let follows = |source: &str| {
        let declarations = parsed_header(source).capabilities.unwrap();
        declarations
            .iter()
            .map(|declaration| (declaration.family.clone(), declaration.follow_within_scope))
            .collect::<Vec<_>>()
    };
    let fs = |asks| ("FS".to_string(), asks);
    let process = ("Process".to_string(), false);
    assert_eq!(follows("program capabilities FS FullAccess"), [fs(false)]);
    assert_eq!(follows("program capabilities FS FullAccess FollowWithinScope"), [fs(true)]);
    assert_eq!(
        follows(r#"program capabilities FS FullAccess "./data" FollowWithinScope, Process"#),
        [fs(true), process]
    );
    for (source, word) in [
        ("program capabilities FS FullAccess NoFollow", "'NoFollow'"),
        ("program capabilities FS FullAccess Follow", "'Follow'"),
        (
            "program capabilities FS FullAccess, Net Loopback FollowWithinScope",
            "FollowWithinScope",
        ),
    ] {
        let error = parser::parse_decls(source).expect_err(source);
        assert!(format!("{error:?}").contains(word), "{source}: {error:?}");
    }
    let misplaced = r#"program capabilities FS FullAccess FollowWithinScope "./data""#;
    assert!(parser::parse_decls(misplaced).is_err());
    let process = "program capabilities FS FullAccess, Process FollowWithinScope";
    assert!(parser::parse_decls(process).is_err());
}

#[test]
fn filesystem_root_is_checked_boundary_metadata() {
    let header = parsed_header(r#"program capabilities FS FullAccess "./data""#);
    let declaration = &header.capabilities.unwrap()[0];
    assert_eq!(declaration.root.as_deref(), Some(&b"./data"[..]));
    let home = parsed_header(r#"program capabilities FS FullAccess "~/data""#);
    assert_eq!(
        home.capabilities.unwrap()[0].root.as_deref(),
        Some(&b"~/data"[..])
    );
    assert!(matches!(
        parser::parse_decls(r#"program capabilities FS FullAccess "data""#),
        Err(ElabError::ParseError { msg, .. }) if msg.contains("absolute or begin with './' or '~/'")
    ));
    assert!(matches!(
        parser::parse_decls(r#"program capabilities FS FullAccess "~""#),
        Err(ElabError::ParseError { msg, .. }) if msg.contains("begin with './' or '~/'")
    ));
}

#[test]
fn boundary_keywords_are_reserved_and_four_program_shapes_are_independent() {
    let tokens = Lexer::lex("program package admits capabilities")
        .expect("boundary keywords lex")
        .into_iter()
        .map(|(token, _)| token)
        .collect::<Vec<_>>();
    assert_eq!(
        tokens,
        vec![
            Token::KwProgram,
            Token::KwPackage,
            Token::KwAdmits,
            Token::KwCapabilities,
            Token::Eof,
        ]
    );

    assert_eq!(
        parsed_header("program"),
        BoundaryHeader {
            kind: BoundaryKind::Program,
            admits: None,
            capabilities: None,
            allow_root_execution: false,
        }
    );
    assert_eq!(
        parsed_header("program admits Core.Laws, Data.Map"),
        BoundaryHeader {
            kind: BoundaryKind::Program,
            admits: Some(vec!["Core.Laws".to_string(), "Data.Map".to_string()]),
            capabilities: None,
            allow_root_execution: false,
        }
    );
    assert_eq!(
        parsed_header("program capabilities FS ReadOnly"),
        BoundaryHeader {
            kind: BoundaryKind::Program,
            admits: None,
            capabilities: Some(fs("ReadOnly")),
            allow_root_execution: false,
        }
    );
    assert_eq!(
        parsed_header("program admits P capabilities FS FullAccess"),
        BoundaryHeader {
            kind: BoundaryKind::Program,
            admits: Some(vec!["P".to_string()]),
            capabilities: Some(fs("FullAccess")),
            allow_root_execution: false,
        }
    );
}

#[test]
fn root_execution_marker_is_checked_header_metadata() {
    assert_eq!(
        parsed_header("program capabilities FS FullAccess, RootExecution Allow"),
        BoundaryHeader {
            kind: BoundaryKind::Program,
            admits: None,
            capabilities: Some(fs("FullAccess")),
            allow_root_execution: true,
        }
    );
    assert!(matches!(
        parser::parse_decls("program capabilities FS FullAccess, RootExecution Deny"),
        Err(ElabError::ParseError { msg, .. }) if msg.contains("expected 'Allow'")
    ));
}

#[test]
fn boundary_header_is_accepted_before_imports_and_rejected_after_them() {
    let decls =
        parser::parse_decls("program\nimport P").expect("unit-head boundary precedes imports");
    assert!(matches!(decls.first(), Some(Decl::BoundaryDecl { .. })));
    assert!(matches!(decls.get(1), Some(Decl::ImportDecl { .. })));

    assert!(matches!(
        parser::parse_decls("import P\nprogram"),
        Err(ElabError::ParseError { msg, .. })
            if msg.contains("must be the first unit header")
    ));
    assert!(matches!(
        parser::parse_decls("fn keep (x : Int) : Int = x\npackage"),
        Err(ElabError::ParseError { msg, .. })
            if msg.contains("must be the first unit header")
    ));
}

#[test]
fn package_boundary_has_admission_only_and_capabilities_fail_closed() {
    assert_eq!(
        parsed_header("package"),
        BoundaryHeader {
            kind: BoundaryKind::Package,
            admits: None,
            capabilities: None,
            allow_root_execution: false,
        }
    );
    assert_eq!(
        parsed_header("package admits Core.Laws"),
        BoundaryHeader {
            kind: BoundaryKind::Package,
            admits: Some(vec!["Core.Laws".to_string()]),
            capabilities: None,
            allow_root_execution: false,
        }
    );
    assert!(matches!(
        parser::parse_decls("package capabilities FS FullAccess"),
        Err(ElabError::PackageCapabilitiesNotAllowed { .. })
    ));
    assert!(matches!(
        parser::parse_decls("package admits P capabilities FS FullAccess"),
        Err(ElabError::PackageCapabilitiesNotAllowed { .. })
    ));
}

#[test]
fn every_boundary_surface_failure_has_its_named_diagnostic() {
    assert!(matches!(
        parser::parse_decls("program App"),
        Err(ElabError::NamedBoundaryHeader { name, .. }) if name == "App"
    ));
    assert!(matches!(
        parser::parse_decls("program capabilities Net FullAccess"),
        Err(ElabError::InvalidCapabilityAuthority { family, authority, .. })
            if family == "Net" && authority == "FullAccess"
    ));
    assert!(matches!(
        parser::parse_decls("program capabilities FS ARoot"),
        Err(ElabError::InvalidCapabilityAuthority {
            family,
            authority,
            ..
        }) if family == "FS" && authority == "ARoot"
    ));
    assert!(matches!(
        parser::parse_decls("program capabilities FS ReadOnly, FS FullAccess"),
        Err(ElabError::DuplicateCapabilityFamily { family, .. })
            if family == "FS"
    ));

    // The invalid family is behind a valid admission clause: this cannot pass
    // merely because the parser stopped after its first recognised clause.
    assert!(matches!(
        parser::parse_decls("program admits P capabilities Net FullAccess"),
        Err(ElabError::InvalidCapabilityAuthority { family, authority, .. })
            if family == "Net" && authority == "FullAccess"
    ));
}

/// LANG-AUTHORITY-LEVELS-SAY-WHAT-THEY-ALLOW, AC-3. Promise class: normative compatibility
/// vector. MEASURED: the refusal of a level that does not exist, in the form that `ken` prints
/// and in the written one. CLAIMED: a name that a level had before is no second spelling, and
/// the message says which levels there are. THE GAP: that of `FS`; `Net` and `Resolve` get their
/// words in the same way.
#[test]
fn a_former_level_is_refused_and_the_message_names_the_levels() {
    for former in ["None", "Partial", "Full"].map(|end| format!("A{end}")) {
        let refused = parser::parse_decls(&format!("program capabilities FS {former}"));
        let error = refused.expect_err("a level that does not exist");
        for text in [format!("{error:?}"), error.to_string()] {
            for word in [&former[..], "NoAccess", "ReadOnly", "FullAccess"] {
                assert!(text.contains(word), "{word} is missing: {text}");
            }
        }
    }
}

#[test]
fn px11_net_header_admits_exactly_closed_classes() {
    let header = parsed_header("program capabilities FS FullAccess, Net Loopback Inet Unix");
    let net = header.capabilities.unwrap().into_iter().find(|cap| cap.family == "Net").unwrap();
    assert_eq!(net.classes, ["Loopback", "Inet", "Unix"]);
    for source in ["program capabilities Net", "program capabilities Net FullAccess",
                   "program capabilities Net Loopback Unknown", "program capabilities Net Loopback Loopback"] {
        assert!(parser::parse_decls(source).is_err(), "malformed Net classes accepted: {source}");
    }
    assert_eq!(parsed_header("program capabilities Net Unix").capabilities.unwrap()[0].classes, ["Unix"]);
}

fn write_provider(root: &FixtureRoot) {
    root.write(
        "P.ken",
        "pub class Mark a { tag : Bool }\n\
         instance Mark Int { tag = True }\n",
    );
}

fn write_entry(root: &FixtureRoot, admits: bool) {
    let admits_clause = if admits { "admits P\n" } else { "" };
    root.write(
        "Entry.ken",
        &format!(
            "program\n\
             {admits_clause}\
             capabilities FS FullAccess\n\
             import P (Mark)\n\
             fn useP (x : Int) : Int where Mark Int = x\n"
        ),
    );
}

#[test]
fn loader_projects_both_readers_and_admits_clause_changes_real_dispatch() {
    let accepted = FixtureRoot::new("admitted");
    write_provider(&accepted);
    write_entry(&accepted, true);
    let mut accepted_env = ElabEnv::new().expect("base environment");
    accepted_env
        .elaborate_module_from_roots(&[accepted.path().to_path_buf()], "Entry")
        .expect("parsed admits reaches real instance dispatch");
    assert_eq!(
        accepted_env.boundary_header(),
        Some(&BoundaryHeader {
            kind: BoundaryKind::Program,
            admits: Some(vec!["P".to_string()]),
            capabilities: Some(fs("FullAccess")),
            allow_root_execution: false,
        })
    );
    assert_eq!(
        accepted_env
            .resolution_provenance
            .last()
            .expect("real dictionary search records provenance")
            .defining_package,
        "P"
    );

    let rejected = FixtureRoot::new("unadmitted");
    write_provider(&rejected);
    write_entry(&rejected, false);
    let mut rejected_env = ElabEnv::new().expect("base environment");
    assert!(matches!(
        rejected_env.elaborate_module_from_roots(
            &[rejected.path().to_path_buf()],
            "Entry"
        ),
        Err(ElabError::UnadmittedInstance {
            defining_package,
            class,
            head_type,
            ..
        }) if defining_package == "P" && class == "P.Mark" && head_type == "Int"
    ));
}

#[test]
fn direct_file_reader_preserves_manifest_without_minting_or_trust_growth() {
    let mut env = ElabEnv::new().expect("base environment");
    let before: BTreeSet<_> = env.env.trusted_base().into_iter().collect();
    env.elaborate_file(
        "program capabilities FS NoAccess\n\
         fn keep (x : Int) : Int = x\n",
    )
    .expect("direct source file elaborates");
    assert_eq!(
        env.boundary_header(),
        Some(&BoundaryHeader {
            kind: BoundaryKind::Program,
            admits: None,
            capabilities: Some(fs("NoAccess")),
            allow_root_execution: false,
        })
    );
    let after: BTreeSet<_> = env.env.trusted_base().into_iter().collect();
    assert_eq!(before, after, "surface header adds no trusted declaration");
}
