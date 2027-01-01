//! PX11-INJECTED-RESOLVER: the shared dispatcher over the resolver grant.
//! Spec 38 §1.13.3.
//!
//! The backend answers every call it receives with `Unsupported` and counts
//! them, so a resolution that reached any backend leaf is visible.

use super::*;
use crate::{RevocationDomain, SocketAddressV1};

#[derive(Default)]
struct RefusingBackend {
    calls: usize,
}

impl HostEffectBackendV1 for RefusingBackend {
    fn console_write(&mut self, _: ConsoleStreamV1, _: &[u8]) -> Result<(), IoErrorIdentityV1> {
        self.calls += 1;
        Err(IoErrorIdentityV1::Unsupported)
    }
    fn console_flush(&mut self, _: ConsoleStreamV1) -> Result<(), IoErrorIdentityV1> {
        self.calls += 1;
        Err(IoErrorIdentityV1::Unsupported)
    }
    fn console_is_terminal(&mut self, _: ConsoleStreamV1) -> bool {
        self.calls += 1;
        false
    }
    fn fs_read_file(&mut self, _: &CapabilityGrantV1, _: &[u8]) -> Result<Vec<u8>, FileErrorCauseV1> {
        self.calls += 1;
        Err(FileErrorCauseV1::Io(IoErrorIdentityV1::Unsupported))
    }
    fn fs_write_file(&mut self, _: &CapabilityGrantV1, _: &[u8], _: CreatePolicyV1, _: &[u8])
        -> Result<(), FileErrorCauseV1> {
        self.calls += 1;
        Err(FileErrorCauseV1::Io(IoErrorIdentityV1::Unsupported))
    }
}

fn io(cause: IoErrorIdentityV1) -> CanonicalOutcomeV1 {
    CanonicalOutcomeV1::Error(SemanticErrorV1::Io(cause))
}

fn table(text: &[u8]) -> crate::ResolverGrantV1 {
    std::sync::Arc::new(crate::ResolverTableV1::parse_v1(text))
}

struct Resolver {
    backend: RefusingBackend,
    revocation: RevocationDomain,
    capabilities: CapabilityTableV1,
    resources: ResourceTableV1,
}

impl Resolver {
    fn new() -> Self {
        Self {
            backend: RefusingBackend::default(),
            revocation: RevocationDomain::default(),
            capabilities: CapabilityTableV1::default(),
            resources: ResourceTableV1::default(),
        }
    }

    fn grant(&mut self, resolver: Option<crate::ResolverGrantV1>) -> CapabilityTokenV1 {
        let cap = crate::Cap::mint(crate::AUTH_FULL_ACCESS, "FS")
            .with_declared_net_grant(&[crate::NetClassV1::Loopback]);
        let cap = match resolver {
            Some(grant) => cap.with_declared_resolver(grant),
            None => cap,
        };
        self.capabilities.insert(CapabilityGrantV1::mint_root(
            CapabilityTraceIdentity("resolve:test".into()),
            cap,
            &mut self.revocation,
        ))
    }

    fn revoke(&mut self, token: CapabilityTokenV1) {
        let grant = self.capabilities.resolve(token).expect("live token").clone();
        assert!(grant.revoke(&mut self.revocation));
    }

    fn resolve(&mut self, capability: Option<CapabilityTokenV1>, name: &[u8], port: u16)
        -> HostDispatchReplyV1 {
        dispatch_host_op_v1(
            &mut self.backend,
            &self.capabilities,
            &self.revocation,
            &mut self.resources,
            HostOpV1::ResolveName,
            capability,
            ResourceInputsV1::None,
            &CanonicalRequestV1::ResolveName { name: name.to_vec(), port },
        )
        .expect("well-shaped resolver request")
    }

    /// The resource table's slot count and acquisition counter.
    fn resource_state(&self) -> (usize, u64) {
        (self.resources.slots.len(), self.resources.next_acquisition_identity)
    }
}

fn v4(octets: [u8; 4], port: u16) -> SocketAddressV1 {
    SocketAddressV1::Inet4 { octets, port }
}

/// SOURCE: spec/30-surface/38-ffi-io.md §1.13.3 (Resolution).
/// Promise class: durable invariant. MEASURED: through the executor entry,
/// a Cap carrying the ruled AC-1 table (`127.0.0.3 svc`, `::1 other`,
/// `127.0.0.2 svc alias`) answers `SVC` with exactly
/// [127.0.0.3:p, 127.0.0.2:p] and `nosuch` with ResourceHostIO NotFound;
/// neither mints a resource token, the resource table's slots and
/// acquisition counter are unchanged, and no backend leaf is called.
/// CLAIMED: resolution answers from the grant's table and creates no
/// socket. THE GAP: the interpreter's list reification is measured by the
/// CLI rows.
#[test]
fn resolution_answers_from_the_grant_table_and_acquires_nothing() {
    let mut host = Resolver::new();
    let token = host.grant(Some(table(b"127.0.0.3 svc\n::1 other\n127.0.0.2 svc alias\n")));
    let before = host.resource_state();
    let found = host.resolve(Some(token), b"SVC", 4321);
    assert_eq!(
        found.outcome,
        CanonicalOutcomeV1::Success(CanonicalReplyV1::SocketAddresses(vec![
            v4([127, 0, 0, 3], 4321),
            v4([127, 0, 0, 2], 4321),
        ]))
    );
    assert_eq!(found.resource_token, None);
    let absent = host.resolve(Some(token), b"nosuch", 4321);
    assert_eq!(absent.outcome, io(IoErrorIdentityV1::NotFound));
    assert_eq!(absent.resource_token, None);
    assert_eq!(host.resource_state(), before, "resolution acquires no resource");
    assert_eq!(host.backend.calls, 0, "resolution reaches no backend leaf");
}

/// SOURCE: spec/30-surface/38-ffi-io.md §1.13.3 (checks 1 to 5).
/// Promise class: durable invariant. MEASURED: a revoked grant is Revoked
/// even when it also lacks a resolver grant (check 1 before 2); a Cap with
/// no resolver grant, a missing token and an unknown token are each
/// CapabilityDenied; an invalid name is InvalidInput even when the table
/// failed to load (check 3 before 4); a malformed table's fixed failure is
/// InvalidInput for a valid name; a missing file's fixed failure is
/// NotFound. No case reaches a backend leaf. CLAIMED: the ruled order of
/// checks, failing closed at each. THE GAP: the load-failure identities
/// are fixed by `load_resolver_table_v1`, measured in its own module.
#[test]
fn resolution_checks_revocation_grant_name_and_load_in_ruled_order() {
    let mut host = Resolver::new();
    let revoked = host.grant(Some(table(b"10.0.0.1 a\n")));
    host.revoke(revoked);
    assert_eq!(host.resolve(Some(revoked), b"a", 1).outcome, io(IoErrorIdentityV1::Revoked));
    let revoked_bare = host.grant(None);
    host.revoke(revoked_bare);
    assert_eq!(host.resolve(Some(revoked_bare), b"a", 1).outcome, io(IoErrorIdentityV1::Revoked));
    let bare = host.grant(None);
    assert_eq!(host.resolve(Some(bare), b"a", 1).outcome, io(IoErrorIdentityV1::CapabilityDenied));
    assert_eq!(host.resolve(None, b"a", 1).outcome, io(IoErrorIdentityV1::CapabilityDenied));
    let unknown = CapabilityTokenV1::from_erased_identity(0xffff_0000_ffff);
    assert_eq!(host.resolve(Some(unknown), b"a", 1).outcome, io(IoErrorIdentityV1::CapabilityDenied));
    let malformed = host.grant(Some(table(b"10.0.0.1 a\n10.0.0.01 b\n")));
    assert_eq!(host.resolve(Some(malformed), b"a", 1).outcome, io(IoErrorIdentityV1::InvalidInput));
    let missing = host.grant(Some(std::sync::Arc::new(Err(IoErrorIdentityV1::NotFound))));
    assert_eq!(host.resolve(Some(missing), b"a", 1).outcome, io(IoErrorIdentityV1::NotFound));
    for name in [&b""[..], b"a b", b"a/b"] {
        assert_eq!(
            host.resolve(Some(missing), name, 1).outcome,
            io(IoErrorIdentityV1::InvalidInput),
            "{name:?}"
        );
    }
    assert_eq!(host.backend.calls, 0);
}
