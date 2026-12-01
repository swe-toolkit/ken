//! The injected name resolver of spec 38 §1.13.3 (PX11-INJECTED-RESOLVER).
//!
//! The only trust source is a hosts-shaped table that the runner reads once
//! when it mints the program's capability. The parsed table, or the load
//! failure, is fixed for the run and carried on the `Cap`. Resolution is a
//! pure lookup in that table: it creates no socket, opens no file and makes
//! no network request. No system resolver, NSS or name server enters here.

use std::io::Read;
use std::sync::Arc;

use crate::{EffectiveUidSnapshotV1, FsRootSpec, IoErrorIdentityV1, SocketAddressV1};

/// The largest table file the runner loads. A larger file is a load failure.
pub const RESOLVER_TABLE_MAX_BYTES_V1: usize = 65536;

/// The longest name the resolver accepts, in bytes.
pub const RESOLVER_NAME_MAX_BYTES_V1: usize = 253;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TableAddressV1 {
    Inet4([u8; 4]),
    Inet6([u8; 16]),
}

/// One table line: an address and the names it carries, kept lowercased
/// for the ASCII case-insensitive comparison.
#[derive(Clone, Debug, PartialEq, Eq)]
struct TableLineV1 {
    address: TableAddressV1,
    names: Vec<Vec<u8>>,
}

/// A parsed resolver table, in file order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolverTableV1 {
    lines: Vec<TableLineV1>,
}

/// The resolver grant fixed at grant time: the parsed table, or the error
/// that every resolution returns.
pub type ResolverGrantV1 = Arc<Result<ResolverTableV1, IoErrorIdentityV1>>;

/// The §1.13.3 name rule: 1 to 253 bytes of ASCII letters, digits, `.`, `-`
/// and `_`.
pub fn resolver_name_is_valid_v1(name: &[u8]) -> bool {
    (1..=RESOLVER_NAME_MAX_BYTES_V1).contains(&name.len())
        && name
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_'))
}

/// Four decimal octets 0 to 255, with no leading zeros.
fn parse_inet4(field: &[u8]) -> Option<[u8; 4]> {
    let mut octets = [0u8; 4];
    let mut parts = field.split(|byte| *byte == b'.');
    for octet in &mut octets {
        let part = parts.next()?;
        if part.is_empty() || part.len() > 3 || !part.iter().all(u8::is_ascii_digit) {
            return None;
        }
        if part.len() > 1 && part[0] == b'0' {
            return None;
        }
        let value = part.iter().fold(0u16, |value, digit| value * 10 + u16::from(digit - b'0'));
        *octet = u8::try_from(value).ok()?;
    }
    parts.next().is_none().then_some(octets)
}

/// RFC 4291 §2.2 text, with no zone index and no prefix length. The text
/// must contain a colon, so an IPv4 field never parses as IPv6.
fn parse_inet6(field: &[u8]) -> Option<[u8; 16]> {
    if !field.contains(&b':')
        || !field
            .iter()
            .all(|byte| byte.is_ascii_hexdigit() || matches!(byte, b':' | b'.'))
    {
        return None;
    }
    let text = std::str::from_utf8(field).ok()?;
    let address: std::net::Ipv6Addr = text.parse().ok()?;
    // An embedded IPv4 tail obeys the same no-leading-zero rule.
    if let Some(tail) = text.rsplit(':').next().filter(|tail| tail.contains('.')) {
        parse_inet4(tail.as_bytes())?;
    }
    Some(address.octets())
}

fn parse_address(field: &[u8]) -> Option<TableAddressV1> {
    parse_inet4(field)
        .map(TableAddressV1::Inet4)
        .or_else(|| parse_inet6(field).map(TableAddressV1::Inet6))
}

impl ResolverTableV1 {
    /// Parse a whole table. Any line outside the §1.13.3 rules, or a file
    /// longer than [`RESOLVER_TABLE_MAX_BYTES_V1`], fails the whole table as
    /// `InvalidInput`; there is no partial table.
    pub fn parse_v1(bytes: &[u8]) -> Result<Self, IoErrorIdentityV1> {
        if bytes.len() > RESOLVER_TABLE_MAX_BYTES_V1 {
            return Err(IoErrorIdentityV1::InvalidInput);
        }
        let mut lines = Vec::new();
        for line in bytes.split(|byte| *byte == b'\n') {
            let content = match line.iter().position(|byte| *byte == b'#') {
                Some(comment) => &line[..comment],
                None => line,
            };
            let mut fields = content
                .split(|byte| matches!(byte, b' ' | b'\t'))
                .filter(|field| !field.is_empty());
            let Some(address) = fields.next() else { continue };
            let address = parse_address(address).ok_or(IoErrorIdentityV1::InvalidInput)?;
            let mut names = Vec::new();
            for name in fields {
                if !resolver_name_is_valid_v1(name) {
                    return Err(IoErrorIdentityV1::InvalidInput);
                }
                names.push(name.to_ascii_lowercase());
            }
            if names.is_empty() {
                return Err(IoErrorIdentityV1::InvalidInput);
            }
            lines.push(TableLineV1 { address, names });
        }
        Ok(Self { lines })
    }

    /// Every line carrying `name` in any name position, once per line, in
    /// file order, each with `port`. `None` when no line carries it.
    pub fn lookup_v1(&self, name: &[u8], port: u16) -> Option<Vec<SocketAddressV1>> {
        let wanted = name.to_ascii_lowercase();
        let answer = self
            .lines
            .iter()
            .filter(|line| line.names.contains(&wanted))
            .map(|line| match line.address {
                TableAddressV1::Inet4(octets) => SocketAddressV1::Inet4 { octets, port },
                TableAddressV1::Inet6(octets) => SocketAddressV1::Inet6 { octets, port },
            })
            .collect::<Vec<_>>();
        (!answer.is_empty()).then_some(answer)
    }
}

/// Resolution after capability admission: spec 38 §1.13.3 checks 3 to 6.
/// The caller has already refused a revoked grant and a Cap with no
/// resolver grant.
pub fn resolve_name_v1(
    grant: &Result<ResolverTableV1, IoErrorIdentityV1>,
    name: &[u8],
    port: u16,
) -> Result<Vec<SocketAddressV1>, IoErrorIdentityV1> {
    if !resolver_name_is_valid_v1(name) {
        return Err(IoErrorIdentityV1::InvalidInput);
    }
    let table = grant.as_ref().map_err(|error| *error)?;
    table.lookup_v1(name, port).ok_or(IoErrorIdentityV1::NotFound)
}

fn read_table(path: &std::path::Path) -> Result<ResolverTableV1, IoErrorIdentityV1> {
    let file = std::fs::File::open(path).map_err(|error| crate::io_error_identity_v1(&error))?;
    let mut bytes = Vec::new();
    file.take(RESOLVER_TABLE_MAX_BYTES_V1 as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| crate::io_error_identity_v1(&error))?;
    ResolverTableV1::parse_v1(&bytes)
}

/// Runner-only: read the declared table once at grant time. A relative
/// spelling resolves against the execution-start cwd, which is the process
/// cwd when the runner mints; `~/` resolves against the effective user's
/// account home, as the FS root does. The result, success or failure, is
/// the grant for the whole run.
pub fn load_resolver_table_v1(
    spec: &FsRootSpec,
    effective_uid: EffectiveUidSnapshotV1,
) -> ResolverGrantV1 {
    load_resolver_table_with_lookup_v1(
        spec,
        effective_uid,
        &crate::account_db_v1::LibcAccountHomeLookupV1,
    )
}

pub(crate) fn load_resolver_table_with_lookup_v1(
    spec: &FsRootSpec,
    effective_uid: EffectiveUidSnapshotV1,
    home_lookup: &impl crate::account_db_v1::AccountHomeLookupV1,
) -> ResolverGrantV1 {
    use std::os::unix::ffi::OsStringExt;
    let path = |bytes: Vec<u8>| std::path::PathBuf::from(std::ffi::OsString::from_vec(bytes));
    let loaded = match spec {
        FsRootSpec::Absolute(bytes) => read_table(&path(bytes.clone())),
        FsRootSpec::ExecutionStartCwd(suffix) if suffix.is_empty() => {
            read_table(std::path::Path::new("."))
        }
        FsRootSpec::ExecutionStartCwd(suffix) => read_table(&path(suffix.clone())),
        FsRootSpec::EffectiveUserHome(suffix) => {
            match home_lookup.resolve_effective_user_home(effective_uid) {
                Ok(home) => read_table(&path(home).join(path(suffix.clone()))),
                Err(crate::HomeRootResolutionFailureV1::AccountLookup(error)) => Err(error),
                Err(crate::HomeRootResolutionFailureV1::NoAccountRecord) => {
                    Err(IoErrorIdentityV1::NotFound)
                }
                Err(_) => Err(IoErrorIdentityV1::InvalidInput),
            }
        }
    };
    Arc::new(loaded)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v4(octets: [u8; 4], port: u16) -> SocketAddressV1 {
        SocketAddressV1::Inet4 { octets, port }
    }

    /// SOURCE: spec/30-surface/38-ffi-io.md §1.13.3 (Resolution).
    /// Promise class: durable invariant. MEASURED: for the ruled AC-1 table
    /// `127.0.0.3 svc`, `::1 other`, `127.0.0.2 svc alias`, the name `SVC`
    /// answers exactly [127.0.0.3:p, 127.0.0.2:p] (file order, not sorted;
    /// case-insensitive; second name position); `other` answers ::1 with
    /// the port; a duplicated line answers twice; an absent name is
    /// NotFound. CLAIMED: lookup reads only the grant's table, in file
    /// order. THE GAP: the table is supplied in memory here; the grant-time
    /// file read is covered by the load row below and the CLI rows.
    #[test]
    fn table_lookup_answers_every_carrying_line_in_file_order_with_the_port() {
        let table = ResolverTableV1::parse_v1(
            b"127.0.0.3 svc\n::1 other\n127.0.0.2\tsvc  alias # trailing\n",
        )
        .expect("ruled table parses");
        let grant = Ok(table);
        assert_eq!(
            resolve_name_v1(&grant, b"SVC", 4242),
            Ok(vec![v4([127, 0, 0, 3], 4242), v4([127, 0, 0, 2], 4242)])
        );
        assert_eq!(
            resolve_name_v1(&grant, b"alias", 7),
            Ok(vec![v4([127, 0, 0, 2], 7)])
        );
        let mut loopback6 = [0u8; 16];
        loopback6[15] = 1;
        assert_eq!(
            resolve_name_v1(&grant, b"Other", 9),
            Ok(vec![SocketAddressV1::Inet6 { octets: loopback6, port: 9 }])
        );
        assert_eq!(resolve_name_v1(&grant, b"nosuch", 1), Err(IoErrorIdentityV1::NotFound));
        // No trailing-dot normalisation.
        assert_eq!(resolve_name_v1(&grant, b"svc.", 1), Err(IoErrorIdentityV1::NotFound));
        let duplicated = Ok(ResolverTableV1::parse_v1(b"10.0.0.1 a\n10.0.0.1 a\n").unwrap());
        assert_eq!(
            resolve_name_v1(&duplicated, b"a", 1),
            Ok(vec![v4([10, 0, 0, 1], 1), v4([10, 0, 0, 1], 1)])
        );
    }

    /// SOURCE: spec/30-surface/38-ffi-io.md §1.13.3 (Table format).
    /// Promise class: durable invariant. MEASURED: blank, comment-only and
    /// separator-only lines are skipped; each malformed shape (leading-zero
    /// octet, octet above 255, three octets, IPv6 zone, IPv6 prefix, an
    /// address with no name, a name with a disallowed byte, a 254-byte name,
    /// a CR before LF) fails the whole table as InvalidInput even after a
    /// good line; a 253-byte name and an embedded-IPv4 IPv6 form parse; a
    /// 65536-byte file parses and a 65537-byte file fails. CLAIMED: the
    /// table either loads whole or fails closed. THE GAP: the RFC 4291 text
    /// grammar beyond these shapes is delegated to the standard parser.
    #[test]
    fn table_parse_is_whole_or_fails_closed_at_each_boundary() {
        let empty = ResolverTableV1::parse_v1(b"\n# only a comment\n \t \n").unwrap();
        assert_eq!(empty.lookup_v1(b"a", 1), None);
        let good = "10.0.0.1 good\n";
        for bad in [
            "10.0.0.01 a",
            "10.0.0.256 a",
            "10.0.1 a",
            "fe80::1%eth0 a",
            "::1/128 a",
            "10.0.0.1",
            "10.0.0.1 a/b",
            "10.0.0.1 a\r",
            "::ffff:10.0.0.01 a",
        ] {
            let text = format!("{good}{bad}\n");
            assert_eq!(
                ResolverTableV1::parse_v1(text.as_bytes()),
                Err(IoErrorIdentityV1::InvalidInput),
                "{bad:?}"
            );
        }
        let long = "n".repeat(RESOLVER_NAME_MAX_BYTES_V1);
        let table = ResolverTableV1::parse_v1(format!("::ffff:10.0.0.1 {long}\n").as_bytes())
            .expect("253-byte name parses");
        assert!(table.lookup_v1(long.as_bytes(), 1).is_some());
        let too_long = format!("10.0.0.1 {long}n\n");
        assert_eq!(
            ResolverTableV1::parse_v1(too_long.as_bytes()),
            Err(IoErrorIdentityV1::InvalidInput)
        );
        let mut at_limit = b"10.0.0.1 a\n".to_vec();
        at_limit.resize(RESOLVER_TABLE_MAX_BYTES_V1, b'\n');
        assert!(ResolverTableV1::parse_v1(&at_limit).is_ok());
        at_limit.push(b'\n');
        assert_eq!(ResolverTableV1::parse_v1(&at_limit), Err(IoErrorIdentityV1::InvalidInput));
    }

    /// SOURCE: spec/30-surface/38-ffi-io.md §1.13.3 (checks 3 to 5).
    /// Promise class: durable invariant. MEASURED: an invalid name is
    /// InvalidInput before the load failure is consulted; a malformed
    /// table's fixed failure answers InvalidInput for every valid name; a
    /// missing file's fixed failure answers NotFound; a file over the bound
    /// is InvalidInput; the table is read once, so rewriting the file after
    /// the load changes no answer. CLAIMED: the load failure is fixed at
    /// grant time. THE GAP: the `~/` path is exercised only through the
    /// account-home lookup the FS root already uses.
    #[test]
    fn load_failures_are_fixed_at_grant_time_and_checked_after_the_name() {
        let dir = std::env::temp_dir().join(format!(
            "ken-px11-resolver-load-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let spec = |leaf: &str| {
            use std::os::unix::ffi::OsStrExt;
            FsRootSpec::parse_declared(dir.join(leaf).as_os_str().as_bytes()).unwrap()
        };
        let uid = crate::observe_effective_uid_v1().expect("effective uid");
        std::fs::write(dir.join("bad.hosts"), b"10.0.0.1 a\n10.0.0.01 b\n").unwrap();
        let malformed = load_resolver_table_v1(&spec("bad.hosts"), uid);
        assert_eq!(resolve_name_v1(&malformed, b"a", 1), Err(IoErrorIdentityV1::InvalidInput));
        assert_eq!(resolve_name_v1(&malformed, b"", 1), Err(IoErrorIdentityV1::InvalidInput));
        let missing = load_resolver_table_v1(&spec("missing.hosts"), uid);
        assert_eq!(resolve_name_v1(&missing, b"a", 1), Err(IoErrorIdentityV1::NotFound));
        assert_eq!(resolve_name_v1(&missing, b"a b", 1), Err(IoErrorIdentityV1::InvalidInput));
        let mut oversized = b"10.0.0.1 a\n".to_vec();
        oversized.resize(RESOLVER_TABLE_MAX_BYTES_V1 + 1, b'\n');
        std::fs::write(dir.join("big.hosts"), &oversized).unwrap();
        let big = load_resolver_table_v1(&spec("big.hosts"), uid);
        assert_eq!(resolve_name_v1(&big, b"a", 1), Err(IoErrorIdentityV1::InvalidInput));
        std::fs::write(dir.join("good.hosts"), b"10.0.0.9 a\n").unwrap();
        let good = load_resolver_table_v1(&spec("good.hosts"), uid);
        std::fs::write(dir.join("good.hosts"), b"10.0.0.8 a\n").unwrap();
        assert_eq!(resolve_name_v1(&good, b"a", 5), Ok(vec![v4([10, 0, 0, 9], 5)]));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
