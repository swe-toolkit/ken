//! What native code takes a constructor's number from.
//!
//! The number has to be the same in two objects that were compiled apart, so it is
//! made from names alone: the package that declares the type, and the constructor's
//! saved name (`spec/40-runtime/46-checked-core-package.md` section 1.3). A type of
//! the prelude is one type in every package, and so is one of a file module, which a
//! library can share with a program (`49-library-artifact-contract.md` section 3.2).
//! `ken-runtime` cuts the number out of
//! the digest and refuses two names with one number.

use ken_runtime::ConstructorDigests;
use sha2::{Digest, Sha256};

use super::*;
use crate::checked_core::CanonicalSink;
use crate::saved_export::{is_of_prelude, saved_symbols};

const KIND: &str = "KenConstructorIdentity";
const VERSION: u64 = 0;

/// The digests by the names that the constructors have in the runtime program, which
/// `symbols` gives them.
pub(super) fn constructor_digests(
    package_identity: &StableSymbol,
    env: &ElabEnv,
    symbols: &BTreeMap<GlobalId, StableSymbol>,
    libraries: &ImportedLibraries,
) -> Result<ConstructorDigests, CompilerDriverError> {
    let saved = saved_symbols(env)?;
    let mut digests = ConstructorDigests::new();
    for decl in env.env.decls() {
        let Decl::Inductive(family) = decl else {
            continue;
        };
        let origin = match env.module_state.declaring_module(family.id) {
            Some(_) => Origin::Module,
            None => Origin::Package(package_identity),
        };
        for constructor in &family.constructors {
            let missing = CompilerDriverError::MissingStableSymbol { id: constructor.id };
            let (Some(symbol), Some(saved)) =
                (symbols.get(&constructor.id), saved.get(&constructor.id))
            else {
                return Err(missing);
            };
            // A library's type has the number that the library's own code gives it.
            let digest = match libraries.constructor_digest(constructor.id) {
                Some(digest) => digest,
                None => constructor_digest(origin, saved),
            };
            digests.insert(symbol.to_string(), digest);
        }
    }
    Ok(digests)
}

/// Where a type is declared that is not the prelude's.
#[derive(Clone, Copy)]
pub(super) enum Origin<'a> {
    /// A file module. Its path stands in the constructor's saved name.
    Module,
    /// The source of a package, by the package's identity.
    Package(&'a StableSymbol),
}

pub(super) fn constructor_digest(origin: Origin<'_>, saved: &StableSymbol) -> [u8; 32] {
    let mut out = CanonicalSink::new();
    out.str(KIND);
    out.u64(VERSION);
    if is_of_prelude(saved) {
        out.str("prelude");
    } else {
        match origin {
            Origin::Module => out.str("module"),
            Origin::Package(identity) => {
                out.str("source");
                identity.encode(&mut out);
            }
        }
    }
    saved.encode(&mut out);
    Sha256::digest(out.finish()).into()
}
