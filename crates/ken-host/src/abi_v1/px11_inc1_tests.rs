use super::*;
use crate::{ResourceInputsV1, ResourceTokenV1, SocketAddressV1};

fn fact(name: &str) -> u64 {
    crate::HOST_EFFECT_ABI_V1_FACTS
        .iter()
        .find_map(|(key, value)| (*key == name).then_some(*value))
        .unwrap_or_else(|| panic!("missing C layout fact {name}"))
}

/// Promise class: normative compatibility vector. MEASURED: C-probed layout
/// agrees with each Rust record, including the nested address, and the two
/// stream record pairs have equal generated offsets, sizes and alignments.
/// CLAIMED: both ABIs can use the shared stream emitter in Inc2. THE GAP:
/// emitter lowering itself remains unavailable until Inc2's parity tests.
#[test]
fn px11_native_net_layout_matches_c_and_stream_offsets_pairwise() {
    macro_rules! record {
        ($ty:ident; $($field:ident),+ $(,)?) => {
            assert_eq!(fact(concat!("SIZE_", stringify!($ty))), std::mem::size_of::<$ty>() as u64);
            assert_eq!(fact(concat!("ALIGN_", stringify!($ty))), std::mem::align_of::<$ty>() as u64);
            $(assert_eq!(fact(concat!("OFFSET_", stringify!($ty), "_", stringify!($field))),
                std::mem::offset_of!($ty, $field) as u64);)+
        };
    }
    record!(SocketAddressRecordV1; family, bytes, port);
    record!(NetListenRequestV1; capability, address);
    record!(NetAcceptRequestV1; listener);
    record!(NetConnectRequestV1; capability, address);
    record!(NetReceiveRequestV1; stream, buffer, buffer_start, length);
    record!(NetSendRequestV1; stream, buffer, buffer_start, length, span_origin);
    record!(NetShutdownRequestV1; stream, how);
    record!(NetLocalAddressRequestV1; target);
    record!(NetDatagramBindRequestV1; capability, address);
    record!(NetDatagramSendToRequestV1; socket, buffer, buffer_start, length, span_origin, peer);
    record!(NetDatagramReceiveFromRequestV1; socket, buffer, buffer_start, length);
    record!(NetStreamOptionSetRequestV1; stream, option, enabled);
    record!(NetStreamOptionGetRequestV1; stream, option);
    record!(ResolveNameRequestV1; capability, name, port);
    record!(AccountRequestV1; by_name, number, name);
    record!(AccountNameRequestV1; name);
    record!(ProcessChangeNicenessRequestV1; capability, lowers, amount);
    record!(ReadinessRegisterRequestV1; set, member, member_kind, interest, mode, tag);
    record!(ReadinessDeregisterRequestV1; set, tag);
    record!(ReadinessWaitRequestV1; set, deadline, deadline_in_domain);
    for field in ["stream", "buffer", "buffer_start", "length"] {
        assert_eq!(
            fact(&format!("OFFSET_NetReceiveRequestV1_{field}")),
            fact(&format!("OFFSET_ResourceStreamReadRequestV1_{field}")),
            "read field {field}",
        );
        assert_eq!(
            fact(&format!("OFFSET_NetSendRequestV1_{field}")),
            fact(&format!("OFFSET_ResourceStreamWriteRequestV1_{field}")),
            "write field {field}",
        );
    }
    assert_eq!(
        fact("OFFSET_NetSendRequestV1_span_origin"),
        fact("OFFSET_ResourceStreamWriteRequestV1_span_origin"),
    );
    for (left, right) in [
        ("NetReceiveRequestV1", "ResourceStreamReadRequestV1"),
        ("NetSendRequestV1", "ResourceStreamWriteRequestV1"),
    ] {
        for prefix in ["SIZE", "ALIGN"] {
            assert_eq!(
                fact(&format!("{prefix}_{left}")),
                fact(&format!("{prefix}_{right}"))
            );
        }
    }
}

unsafe fn decode<T>(
    op: HostOpV1,
    record: &T,
) -> Result<
    (
        Option<CapabilityTokenV1>,
        ResourceInputsV1,
        CanonicalRequestV1,
    ),
    i64,
> {
    unsafe { decode_native_request_v1(op, (record as *const T).cast(), std::mem::size_of::<T>()) }
}

fn token(word: u64) -> ResourceTokenV1 {
    ResourceTokenV1::from_erased_identity(word)
}

/// Promise class: normative compatibility vector. MEASURED: each of seven
/// distinct C-shaped records yields the typed canonical request and exact
/// resource/capability operands, and malformed addresses fail with -1.
/// CLAIMED: Inc1's native decoder is complete and structural only. THE GAP:
/// these calls isolate request decoding from host dispatch;
/// operational native parity is an Inc2 acceptance criterion.
#[test]
fn px11_native_net_request_decode_known_answers_and_malformed_addresses() {
    let ipv4 = [127, 0, 0, 1];
    let ipv6 = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1];
    let unix = b"/tmp/px11-native";
    let address = |family, bytes: &[u8], port| SocketAddressRecordV1 {
        family,
        bytes: SliceV1 {
            data: bytes.as_ptr(),
            len: bytes.len(),
        },
        port,
    };
    let cap = 0x0000_0002_0000_0003;
    let listener = 0x0000_0004_0000_0005;
    let stream = 0x0000_0006_0000_0007;
    let buffer = 0x0000_0008_0000_0009;
    let span_origin = 0x0000_000a_0000_000b;
    let cases = [
        (
            unsafe {
                decode(
                    HostOpV1::NetListen,
                    &NetListenRequestV1 {
                        capability: cap,
                        address: address(0, &ipv4, 4242),
                    },
                )
            }
            .unwrap(),
            (
                Some(CapabilityTokenV1::from_erased_identity(cap)),
                ResourceInputsV1::None,
                CanonicalRequestV1::NetListen {
                    address: SocketAddressV1::Inet4 {
                        octets: ipv4,
                        port: 4242,
                    },
                },
            ),
        ),
        (
            unsafe { decode(HostOpV1::NetAccept, &NetAcceptRequestV1 { listener }) }.unwrap(),
            (
                None,
                ResourceInputsV1::Target(token(listener)),
                CanonicalRequestV1::NetAccept,
            ),
        ),
        (
            unsafe {
                decode(
                    HostOpV1::NetConnect,
                    &NetConnectRequestV1 {
                        capability: cap,
                        address: address(2, unix, 0),
                    },
                )
            }
            .unwrap(),
            (
                Some(CapabilityTokenV1::from_erased_identity(cap)),
                ResourceInputsV1::None,
                CanonicalRequestV1::NetConnect {
                    address: SocketAddressV1::Unix {
                        path: unix.to_vec(),
                    },
                },
            ),
        ),
        (
            unsafe {
                decode(
                    HostOpV1::NetReceive,
                    &NetReceiveRequestV1 {
                        stream,
                        buffer,
                        buffer_start: 21,
                        length: 34,
                    },
                )
            }
            .unwrap(),
            (
                None,
                ResourceInputsV1::FileBuffer {
                    file: token(stream),
                    buffer: token(buffer),
                },
                CanonicalRequestV1::NetReceive {
                    buffer_start: 21,
                    length: 34,
                },
            ),
        ),
        (
            unsafe {
                decode(
                    HostOpV1::NetSend,
                    &NetSendRequestV1 {
                        stream,
                        buffer,
                        buffer_start: 55,
                        length: 89,
                        span_origin,
                    },
                )
            }
            .unwrap(),
            (
                None,
                ResourceInputsV1::FileBufferSpan {
                    file: token(stream),
                    target_buffer: token(buffer),
                    span_origin: token(span_origin),
                },
                CanonicalRequestV1::NetSend {
                    buffer_start: 55,
                    length: 89,
                },
            ),
        ),
        (
            unsafe {
                decode(
                    HostOpV1::NetShutdown,
                    &NetShutdownRequestV1 { stream, how: 99 },
                )
            }
            .unwrap(),
            (
                None,
                ResourceInputsV1::Target(token(stream)),
                CanonicalRequestV1::NetShutdown { how: 99 },
            ),
        ),
        (
            unsafe {
                decode(
                    HostOpV1::NetLocalAddress,
                    &NetLocalAddressRequestV1 { target: listener },
                )
            }
            .unwrap(),
            (
                None,
                ResourceInputsV1::Target(token(listener)),
                CanonicalRequestV1::NetLocalAddress,
            ),
        ),
    ];
    for (actual, expected) in cases {
        assert_eq!(actual, expected);
    }
    assert_eq!(
        unsafe {
            decode(
                HostOpV1::NetConnect,
                &NetConnectRequestV1 {
                    capability: cap,
                    address: address(1, &ipv6, 65535),
                },
            )
        }
        .unwrap()
        .2,
        CanonicalRequestV1::NetConnect {
            address: SocketAddressV1::Inet6 {
                octets: ipv6,
                port: 65535
            }
        },
    );
    for (family, bytes, port) in [
        (3, &ipv4[..], 0),
        (0, &ipv4[..3], 0),
        (0, &ipv4[..], 65536),
        (1, &ipv6[..15], 0),
        (1, &ipv6[..], 65536),
        (2, &unix[..], 1),
    ] {
        assert_eq!(
            unsafe {
                decode(
                    HostOpV1::NetListen,
                    &NetListenRequestV1 {
                        capability: cap,
                        address: address(family, bytes, port),
                    },
                )
            }
            .err(),
            Some(-1),
            "listen family={family} len={} port={port}",
            bytes.len(),
        );
    }
    let null_bytes = SocketAddressRecordV1 {
        family: 0,
        bytes: SliceV1 {
            data: std::ptr::null(),
            len: 4,
        },
        port: 0,
    };
    assert_eq!(
        unsafe {
            decode(
                HostOpV1::NetConnect,
                &NetConnectRequestV1 {
                    capability: cap,
                    address: null_bytes,
                },
            )
        }
        .err(),
        Some(-1)
    );
    // The decoder deliberately does not validate a Unix path; the leaf owns it.
    assert_eq!(
        unsafe {
            decode(
                HostOpV1::NetListen,
                &NetListenRequestV1 {
                    capability: cap,
                    address: address(2, b"relative", 0),
                },
            )
        }
        .unwrap()
        .2,
        CanonicalRequestV1::NetListen {
            address: SocketAddressV1::Unix {
                path: b"relative".to_vec()
            }
        }
    );
    for op in [
        HostOpV1::NetListen,
        HostOpV1::NetAccept,
        HostOpV1::NetConnect,
        HostOpV1::NetReceive,
        HostOpV1::NetSend,
        HostOpV1::NetShutdown,
        HostOpV1::NetLocalAddress,
    ] {
        assert_eq!(
            op.availability(),
            crate::HostOpAvailabilityV1::NativeTested
        );
        assert!(
            require_native_operation_v1(op).is_ok(),
            "{op:?} is native tested"
        );
    }
}

/// Spec 38 §1.13.1. Normative compatibility vector: decode each native
/// request into its independently expected resource operands and values.
/// This checks the ABI adapter, not the datagram host leaves.
#[test]
fn px11_native_datagram_request_decode_known_answers() {
    let path = b"/tmp/px11-datagram";
    let address = || SocketAddressRecordV1 {
        family: 2, bytes: SliceV1 { data: path.as_ptr(), len: path.len() }, port: 0,
    };
    let unix = || SocketAddressV1::Unix { path: path.to_vec() };
    let socket = 0x0000_0004_0000_0005;
    let buffer = 0x0000_0008_0000_0009;
    let origin = 0x0000_000a_0000_000b;
    let token = ResourceTokenV1::from_erased_identity;
    assert_eq!(unsafe { decode(HostOpV1::NetDatagramBind,
        &NetDatagramBindRequestV1 { capability: 3, address: address() }) }.unwrap(), (
        Some(CapabilityTokenV1::from_erased_identity(3)), ResourceInputsV1::None,
        CanonicalRequestV1::NetDatagramBind { address: unix() },
    ));
    assert_eq!(unsafe { decode(HostOpV1::NetDatagramSendTo,
        &NetDatagramSendToRequestV1 { socket, buffer, buffer_start: 2, length: 7,
            span_origin: origin, peer: address() }) }.unwrap(), (
        None, ResourceInputsV1::FileBufferSpan { file: token(socket), target_buffer: token(buffer), span_origin: token(origin) },
        CanonicalRequestV1::NetDatagramSendTo { buffer_start: 2, length: 7, peer: unix() },
    ));
    assert_eq!(unsafe { decode(HostOpV1::NetDatagramReceiveFrom,
        &NetDatagramReceiveFromRequestV1 { socket, buffer, buffer_start: 4, length: 9 }) }.unwrap(), (
        None, ResourceInputsV1::FileBuffer { file: token(socket), buffer: token(buffer) },
        CanonicalRequestV1::NetDatagramReceiveFrom { buffer_start: 4, length: 9 },
    ));
    assert_eq!(unsafe { decode(HostOpV1::NetDatagramLocalAddress,
        &NetLocalAddressRequestV1 { target: socket }) }.unwrap(), (
        None, ResourceInputsV1::Target(token(socket)), CanonicalRequestV1::NetDatagramLocalAddress,
    ));
    let mut malformed = address();
    malformed.port = 1;
    assert_eq!(unsafe { decode(HostOpV1::NetDatagramSendTo,
        &NetDatagramSendToRequestV1 { socket, buffer, buffer_start: 2, length: 7,
            span_origin: origin, peer: malformed }) }.err(), Some(-1));
    for op in [HostOpV1::NetDatagramBind, HostOpV1::NetDatagramSendTo,
        HostOpV1::NetDatagramReceiveFrom, HostOpV1::NetDatagramLocalAddress] {
        assert!(require_native_operation_v1(op).is_ok(), "native admission {op:?}");
    }
}

/// SOURCE: spec/30-surface/38-ffi-io.md §1.13.2.
/// Promise class: normative compatibility vector. MEASURED: each of the
/// three option-family operations is NativeTested and
/// `require_native_operation_v1` admits it; NetListenReusable decodes a
/// NetListenRequestV1 to its capability and address, NetStreamOptionSet and
/// NetStreamOptionGet decode to the stream target with the option code passed
/// through unchanged (including an out-of-range code 7), `enabled` 0 and 1
/// decode to false and true, and `enabled` 2 and a malformed address fail
/// with -1; the catalog rows are `native` with request records
/// NetListenRequestV1, NetStreamOptionSetRequestV1 and
/// NetStreamOptionGetRequestV1, and the `stream_option` tags are 0 for
/// no-delay and 1 for keep-alive, agreeing with the host's own code mapping.
/// CLAIMED: the native decode is structural only, so the shared executor's
/// option-code check is the only check on the code, and the option code is
/// one contract across the catalog and the executor. THE GAP: these calls
/// isolate request decoding from dispatch; native parity is measured by the
/// CLI option rows.
#[test]
fn px11_native_option_family_request_decode_known_answers() {
    let ip = [127, 0, 0, 1];
    let address = SocketAddressRecordV1 {
        family: 0,
        bytes: SliceV1 { data: ip.as_ptr(), len: ip.len() },
        port: 4242,
    };
    let bad_address = SocketAddressRecordV1 {
        family: 0,
        bytes: SliceV1 { data: ip.as_ptr(), len: 3 },
        port: 4242,
    };
    let cap = 0x0000_0002_0000_0003;
    let stream = 0x0000_0004_0000_0005;
    assert_eq!(
        unsafe { decode(HostOpV1::NetListenReusable, &NetListenRequestV1 { capability: cap, address }) }
            .unwrap(),
        (
            Some(CapabilityTokenV1::from_erased_identity(cap)),
            ResourceInputsV1::None,
            CanonicalRequestV1::NetListenReusable {
                address: SocketAddressV1::Inet4 { octets: ip, port: 4242 },
            },
        )
    );
    assert_eq!(
        unsafe {
            decode(HostOpV1::NetListenReusable, &NetListenRequestV1 { capability: cap, address: bad_address })
        }
        .err(),
        Some(-1)
    );
    for (option, wire_enabled, enabled) in [(0, 1, true), (1, 0, false), (7, 1, true)] {
        assert_eq!(
            unsafe {
                decode(HostOpV1::NetStreamOptionSet, &NetStreamOptionSetRequestV1 {
                    stream, option, enabled: wire_enabled,
                })
            }
            .unwrap(),
            (
                None,
                ResourceInputsV1::Target(token(stream)),
                CanonicalRequestV1::NetStreamOptionSet { option, enabled },
            )
        );
    }
    assert_eq!(
        unsafe {
            decode(HostOpV1::NetStreamOptionSet, &NetStreamOptionSetRequestV1 { stream, option: 0, enabled: 2 })
        }
        .err(),
        Some(-1)
    );
    for option in [0, 1, 7] {
        assert_eq!(
            unsafe { decode(HostOpV1::NetStreamOptionGet, &NetStreamOptionGetRequestV1 { stream, option }) }
                .unwrap(),
            (
                None,
                ResourceInputsV1::Target(token(stream)),
                CanonicalRequestV1::NetStreamOptionGet { option },
            )
        );
    }
    for (op, name, record) in [
        (HostOpV1::NetListenReusable, "NetListenReusable", "NetListenRequestV1"),
        (HostOpV1::NetStreamOptionSet, "NetStreamOptionSet", "NetStreamOptionSetRequestV1"),
        (HostOpV1::NetStreamOptionGet, "NetStreamOptionGet", "NetStreamOptionGetRequestV1"),
    ] {
        assert_eq!(op.availability(), crate::HostOpAvailabilityV1::NativeTested);
        assert!(require_native_operation_v1(op).is_ok(), "{op:?} is native tested");
        let row = crate::HOST_EFFECT_ABI_V1_CATALOG
            .iter()
            .find(|row| row.1 == op as u16)
            .unwrap_or_else(|| panic!("{op:?} has a catalog row"));
        assert_eq!((row.0, row.2, row.3), (name, "native", record));
    }
    let binding = |name: &str| {
        crate::HOST_EFFECT_ABI_V1_BINDINGS
            .iter()
            .find_map(|(kind, binding, value)| (*kind == "tag" && *binding == name).then_some(*value))
    };
    for (option, name) in [
        (crate::StreamOptionV1::NoDelay, "stream_option.no_delay"),
        (crate::StreamOptionV1::KeepAlive, "stream_option.keep_alive"),
    ] {
        assert_eq!(binding(name), Some(option.code()), "{name}");
        assert_eq!(crate::StreamOptionV1::from_code(option.code()), Some(option));
    }
    assert_eq!(crate::StreamOptionV1::from_code(2), None);
}

/// SOURCE: spec/30-surface/38-ffi-io.md §1.13.3 (Native refusal).
/// Promise class: normative compatibility vector. MEASURED: a valid request
/// decodes canonically and the native reply carries two ordered IP addresses.
/// CLAIMED: the request and response match the ruled native wire format.
/// THE GAP: the CLI rows exercise consumption of the generated bytes.
#[test]
fn px11_native_resolver_request_and_reply_known_answers() {
    let name = *b"svc";
    let request = ResolveNameRequestV1 {
        capability: 3,
        name: SliceV1 { data: name.as_ptr(), len: name.len() },
        port: 80,
    };
    assert_eq!(unsafe { decode(HostOpV1::ResolveName, &request) }.unwrap(), (
        Some(CapabilityTokenV1::from_erased_identity(3)),
        ResourceInputsV1::None,
        CanonicalRequestV1::ResolveName { name: name.to_vec(), port: 80 },
    ));
    let invalid = ResolveNameRequestV1 { port: 65536, ..request };
    assert_eq!(unsafe { decode(HostOpV1::ResolveName, &invalid) }.err(), Some(-1));
    assert_eq!(HostOpV1::ResolveName as u16, 0x0801);
    assert_eq!(
        HostOpV1::ResolveName.availability(),
        crate::HostOpAvailabilityV1::NativeTested
    );
    assert!(require_native_operation_v1(HostOpV1::ResolveName).is_ok());
    let row = crate::HOST_EFFECT_ABI_V1_CATALOG
        .iter()
        .find(|row| row.1 == HostOpV1::ResolveName as u16)
        .expect("ResolveName has a catalog row");
    assert_eq!((row.0, row.2, row.3), ("ResolveName", "native", "ResolveNameRequestV1"));
    let mut context = initialize_process_context(
        RootPath::new(std::env::current_dir().unwrap()).unwrap(),
        FsRootSpec::default(),
        SymlinkPolicy::NoFollow,
        AUTH_FULL_ACCESS,
        47,
        false,
        crate::NetScopeV1::default(),
        None,
        &[],
        establish_process_posture_v1(Ok(EffectiveUidSnapshotV1::scripted(1000)), true),
        Some(EffectiveUidSnapshotV1::scripted(1000)),
    )
    .unwrap();
    let mut reply = HostReplyV1 {
        tag: 0,
        detail: 0,
        bytes: SliceV1 { data: std::ptr::null(), len: 0 },
        resource_error: ResourceErrorReplyV1::default(),
        effective_request: 0,
        metadata: FileMetadataReplyV1::default(),
        datagram: DatagramReceiptReplyV1::default(),
    };
    set_reply(
        &mut reply,
        CanonicalOutcomeV1::Success(CanonicalReplyV1::SocketAddresses(vec![
            SocketAddressV1::Inet4 { octets: [127, 0, 0, 3], port: 0x0102 },
            SocketAddressV1::Inet6 { octets: std::net::Ipv6Addr::LOCALHOST.octets(), port: 0x0102 },
        ])),
        &mut context,
    );
    assert_eq!(reply.tag, 12);
    assert_eq!(reply.detail, 0);
    assert_eq!(unsafe { borrowed_slice(&reply.bytes) }.unwrap(), &[
        2, 0, 0, 0, 0, 0, 0, 0,
        0, 2, 1, 127, 0, 0, 3,
        1, 2, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1,
    ]);
}

/// SOURCE: spec/30-surface/38-ffi-io.md §1.17.
/// Promise class: normative compatibility vector. MEASURED: the account requests
/// by number and by name decode canonically; a flag beyond 1, a name beside a
/// number and a number beside a name are refused; and the octets of each answer,
/// with an account and without one. CLAIMED: requests and answers have the ruled
/// native form, and no account differs from an account with an empty name. THE GAP:
/// the CLI rows exercise the generated code that writes and reads these octets.
#[test]
fn native_account_requests_and_answers_known_answers() {
    use crate::{AccountKeyV1, GroupAccountV1, UserAccountV1};
    let slice = |name: &'static [u8]| SliceV1 { data: name.as_ptr(), len: name.len() };
    let request = |by_name, number, name| AccountRequestV1 { by_name, number, name: slice(name) };
    let ambient = |request| Ok((None, ResourceInputsV1::None, request));
    for (wire, account) in [
        (request(0, u64::MAX, b""), AccountKeyV1::Number(u64::MAX)),
        (request(1, 0, b"a\0b"), AccountKeyV1::Name(b"a\0b".to_vec())),
        (request(1, 0, b""), AccountKeyV1::Name(Vec::new())),
    ] {
        assert_eq!(
            unsafe { decode(HostOpV1::SystemUser, &wire) },
            ambient(CanonicalRequestV1::SystemUser { account: account.clone() })
        );
        assert_eq!(
            unsafe { decode(HostOpV1::SystemGroup, &wire) },
            ambient(CanonicalRequestV1::SystemGroup { account })
        );
    }
    for malformed in [request(2, 0, b"a"), request(0, 5, b"a"), request(1, 5, b"a")] {
        for operation in [HostOpV1::SystemUser, HostOpV1::SystemGroup] {
            assert_eq!(unsafe { decode(operation, &malformed) }.err(), Some(-1));
        }
    }
    let wire = AccountNameRequestV1 { name: slice(b"ann") };
    assert_eq!(
        unsafe { decode(HostOpV1::SystemUserGroups, &wire) },
        ambient(CanonicalRequestV1::SystemUserGroups { name: b"ann".to_vec() })
    );

    let mut context = initialize_process_context(
        RootPath::new(std::env::current_dir().unwrap()).unwrap(),
        FsRootSpec::default(),
        SymlinkPolicy::NoFollow,
        AUTH_FULL_ACCESS,
        47,
        false,
        crate::NetScopeV1::default(),
        None,
        &[],
        establish_process_posture_v1(Ok(EffectiveUidSnapshotV1::scripted(1000)), true),
        Some(EffectiveUidSnapshotV1::scripted(1000)),
    )
    .unwrap();
    let words = |words: &[u64], name: &[u8]| {
        let mut octets: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
        octets.extend(name);
        octets
    };
    let user = UserAccountV1 { name: b"\xffa".to_vec(), user: u32::MAX, group: 7 };
    let nameless = GroupAccountV1 { name: Vec::new(), group: 7 };
    for (answer, tag, octets) in [
        (
            CanonicalReplyV1::UserAccount(Some(user)),
            20,
            words(&[1, u32::MAX.into(), 7], b"\xffa"),
        ),
        (CanonicalReplyV1::UserAccount(None), 20, words(&[0], b"")),
        (CanonicalReplyV1::GroupAccount(Some(nameless)), 21, words(&[1, 7], b"")),
        (CanonicalReplyV1::GroupAccount(None), 21, words(&[0], b"")),
        (CanonicalReplyV1::UserGroups(Some(vec![9, 8, 9])), 22, words(&[1, 9, 8, 9], b"")),
        (CanonicalReplyV1::UserGroups(None), 22, words(&[0], b"")),
    ] {
        let mut reply = HostReplyV1 {
            tag: 0,
            detail: 0,
            bytes: SliceV1 { data: std::ptr::null(), len: 0 },
            resource_error: ResourceErrorReplyV1::default(),
            effective_request: 0,
            metadata: FileMetadataReplyV1::default(),
            datagram: DatagramReceiptReplyV1::default(),
        };
        set_reply(&mut reply, CanonicalOutcomeV1::Success(answer), &mut context);
        assert_eq!((reply.tag, reply.detail), (tag, 0));
        assert_eq!(unsafe { borrowed_slice(&reply.bytes) }.unwrap(), octets);
    }
}

/// Promise class: normative compatibility vector. MEASURED: reply tag,
/// family and port detail, and arena-owned bytes on all three address forms.
/// CLAIMED: the Inc1 native reply can carry a SocketAddress without silently
/// encoding an IOError.NotFound. THE GAP: Inc2 owns the generated reply decoder.
#[test]
fn px11_native_socket_address_reply_known_answers() {
    let mut context = initialize_process_context(
        RootPath::new(std::env::current_dir().unwrap()).unwrap(),
        FsRootSpec::default(),
        SymlinkPolicy::NoFollow,
        AUTH_FULL_ACCESS,
        47,
        false,
        crate::NetScopeV1::default(),
        None,
        &[],
        establish_process_posture_v1(Ok(EffectiveUidSnapshotV1::scripted(1000)), true),
        Some(EffectiveUidSnapshotV1::scripted(1000)),
    )
    .unwrap();
    let cases = [
        (
            SocketAddressV1::Inet4 {
                octets: [127, 0, 0, 1],
                port: 4242,
            },
            0 | (4242 << 8),
            vec![127, 0, 0, 1],
        ),
        (
            SocketAddressV1::Inet6 {
                octets: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1],
                port: 65535,
            },
            1 | (65535 << 8),
            vec![0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1],
        ),
        (
            SocketAddressV1::Unix {
                path: b"/tmp/px11-native".to_vec(),
            },
            2,
            b"/tmp/px11-native".to_vec(),
        ),
    ];
    let binding = crate::HOST_EFFECT_ABI_V1_BINDINGS
        .iter()
        .find_map(|(kind, name, value)| {
            (*kind == "tag" && *name == "reply.socket_address").then_some(*value)
        })
        .expect("socket address reply tag in generated catalog bindings");
    assert_eq!(binding, 10);
    for (address, detail, expected_bytes) in cases {
        let mut reply = HostReplyV1 {
            tag: 0,
            detail: 0,
            bytes: SliceV1 {
                data: std::ptr::null(),
                len: 0,
            },
            resource_error: ResourceErrorReplyV1::default(),
            effective_request: 0,
            metadata: FileMetadataReplyV1::default(),
            datagram: DatagramReceiptReplyV1::default(),
        };
        set_reply(
            &mut reply,
            CanonicalOutcomeV1::Success(CanonicalReplyV1::SocketAddress(address)),
            &mut context,
        );
        assert_eq!(reply.tag, binding);
        assert_eq!(reply.detail, detail);
        assert_eq!(reply.effective_request, 0);
        assert_eq!(reply.resource_error, ResourceErrorReplyV1::default());
        assert_eq!(
            unsafe { std::slice::from_raw_parts(reply.bytes.data, reply.bytes.len) },
            expected_bytes
        );
        assert_eq!(
            context.response_arena.last().unwrap(),
            expected_bytes
        );
    }
    drop(context);
}

/// Promise class: durable invariant. MEASURED: the real init rejects the
/// out-of-range and Unix/non-Full inputs before minting, and its sole root
/// grant transports scopes 0, 1 and 4 with distinct admission results.
/// CLAIMED: native init neither invents nor drops a checked Net grant.
/// THE GAP: native Net dispatch is still gated until Inc2.
#[test]
fn px11_native_init_scope_validation_and_root_grant() {
    let cwd = b".";
    let ipv4 = SocketAddressV1::Inet4 {
        octets: [127, 0, 0, 1],
        port: 7,
    };
    let unix = SocketAddressV1::Unix {
        path: b"/tmp/px11-native".to_vec(),
    };
    for (scope, authority, expected_status) in
        [(8, 2, -1), (4, 1, -1), (4, 2, 0), (1, 2, 0), (0, 2, 0)]
    {
        let mut result = HostInitResultV1 {
            context: std::ptr::null_mut(),
            capability: 0,
            plan_hash: 0,
        };
        let status = with_scripted_effective_uid_v1(1000, || unsafe {
            ken_host_invocation_v1_init(
                cwd.as_ptr(),
                cwd.len(),
                1,
                std::ptr::null(),
                0,
                0,
                authority,
                47,
                0,
                0,
                scope,
                0,
                0,
                std::ptr::null(),
                0,
                1,
                crate::TARGET_ABI_MANIFEST_HASH.as_ptr(),
                crate::HOST_EFFECT_ABI_V1_HASH.as_ptr(),
                std::ptr::null(),
                0,
                &mut result,
            )
        });
        assert_eq!(
            status, expected_status,
            "scope={scope} authority={authority}"
        );
        if status != 0 {
            assert!(result.context.is_null());
            assert_eq!(result.capability, 0);
            assert_eq!(result.plan_hash, 0);
            continue;
        }
        let context = unsafe { &*result.context.cast::<ProcessContext>() };
        assert_eq!(
            result.capability,
            1_u64 << 32,
            "the sole root token has slot zero"
        );
        assert!(
            context
                .capabilities
                .resolve(CapabilityTokenV1::from_erased_identity((1_u64 << 32) | 1))
                .is_err(),
            "no second capability slot was minted"
        );
        let grant = context.capabilities.resolve(context.capability).unwrap();
        assert_eq!(result.capability, context.capability.erased_identity());
        assert_eq!(grant.capability.net_scope().bits(), scope as u8);
        assert_eq!(grant.capability.net_scope().admits(&ipv4), scope == 1);
        assert_eq!(grant.capability.net_scope().admits(&unix), scope == 4);
        unsafe { ken_host_invocation_v1_destroy(result.context) };
    }
    assert_eq!(crate::NetScopeV1::from_bits_v1(7).unwrap().bits(), 7);
    assert_eq!(crate::NetScopeV1::from_bits_v1(8), None);
}

/// Promise class: durable invariant. MEASURED: native init's root grant
/// denies the sibling path with no inode, and admits the path under jail
/// through native decode and real host dispatch. CLAIMED: native scope
/// transport preserves the declared FS root rather than using the cwd.
/// THE GAP: inode absence does not count syscalls; pre-syscall ordering
/// is shared with the interpreter and rests on the shared Unix leaf.
#[test]
fn px11_native_init_dispatch_confines_unix_listen_to_declared_root() {
    use std::os::unix::fs::{DirBuilderExt, FileTypeExt};
    use std::path::{Path, PathBuf};

    struct TestDir(PathBuf);
    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let dir = std::env::temp_dir().join(format!("ken-inc1-root-{}", std::process::id()));
    std::fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let dir = TestDir(dir);
    let cwd = std::fs::canonicalize(&dir.0).unwrap();
    let jail = cwd.join("jail");
    std::fs::create_dir(&jail).unwrap();
    let uid = EffectiveUidSnapshotV1::scripted(1000);
    let mut context = initialize_process_context_with_lookup(
        RootPath::new(&cwd).unwrap(),
        FsRootSpec::ExecutionStartCwd(b"jail".to_vec()),
        SymlinkPolicy::NoFollow,
        AUTH_FULL_ACCESS,
        1,
        false,
        crate::NetScopeV1::from_bits_v1(4).unwrap(),
        None,
        &[],
        establish_process_posture_v1(Ok(uid), false),
        Some(uid),
        &crate::account_db_v1::LibcAccountHomeLookupV1,
    )
    .unwrap_or_else(|_| panic!("native init should bind the declared rooted Net scope"));
    let mut listen = |path: &Path| {
        let bytes = path.as_os_str().as_encoded_bytes();
        let record = NetListenRequestV1 {
            capability: context.capability.erased_identity(),
            address: SocketAddressRecordV1 {
                family: 2,
                bytes: SliceV1 {
                    data: bytes.as_ptr(),
                    len: bytes.len(),
                },
                port: 0,
            },
        };
        let op = HostOpV1::NetListen;
        // Evidence steps below the still-closed native availability gate;
        // the context, decoder, dispatcher and socket backend are production.
        let (capability, resource, request) = unsafe { decode(op, &record) }.unwrap();
        dispatch_host_op_v1(
            &mut context.host,
            &context.capabilities,
            &context.revocation,
            &mut context.resources,
            op,
            capability,
            resource,
            &request,
        )
        .unwrap()
    };
    let outside = cwd.join("outside.sock");
    let outside_reply = listen(&outside);
    assert_eq!(
        outside_reply.outcome,
        CanonicalOutcomeV1::Error(crate::SemanticErrorV1::Io(
            IoErrorIdentityV1::CapabilityDenied
        )),
        "native Unix listen outside the declared root must return CapabilityDenied",
    );
    assert!(outside_reply.resource_token.is_none());
    assert_eq!(
        std::fs::symlink_metadata(&outside).unwrap_err().kind(),
        std::io::ErrorKind::NotFound,
    );

    let inside = jail.join("inside.sock");
    let inside_reply = listen(&inside);
    assert!(
        matches!(
            inside_reply.outcome,
            CanonicalOutcomeV1::Success(CanonicalReplyV1::ResourceAcquired {
                resource_kind: crate::ResourceKindV1::SocketListener,
                ..
            })
        ),
        "in-root Unix listen did not acquire a listener: {:?}",
        inside_reply.outcome
    );
    assert!(inside_reply.resource_token.is_some());
    assert!(
        std::fs::symlink_metadata(&inside)
            .unwrap()
            .file_type()
            .is_socket()
    );
}

/// Normative compatibility vector (Spec 38 §1.16.4). The shared record
/// preserves the target and exact tag while selecting distinct requests.
#[test]
fn rearm_and_deregister_decode_the_same_record_by_operation() {
    let wire = ReadinessDeregisterRequestV1 { set: 1, tag: 7 };
    for (op, expected) in [
        (HostOpV1::ReadinessRearm, CanonicalRequestV1::ReadinessRearm { tag: 7 }),
        (HostOpV1::ReadinessDeregister, CanonicalRequestV1::ReadinessDeregister { tag: 7 }),
    ] {
        assert_eq!(require_native_operation_v1(op), Ok(()));
        let (capability, resource, request) = unsafe { decode(op, &wire) }.unwrap();
        assert!(capability.is_none());
        assert!(matches!(resource, ResourceInputsV1::Target(token) if token.erased_identity() == wire.set));
        assert_eq!(request, expected);
    }
}

/// Normative compatibility vector: operation codes, decoder operands, and
/// the C reply discriminator for a count whose high bit is set.
#[test]
fn counter_native_request_and_reply_known_answers() {
    use HostOpV1 as Op;
    for (op, code, expected_offsets) in [
        (Op::EventCounterOpen, 0x0906, vec![]),
        (Op::EventCounterAdd, 0x0907, vec![
            std::mem::offset_of!(EventCounterAddRequestV1, counter) as u32,
            std::mem::offset_of!(EventCounterAddRequestV1, amount) as u32,
        ]),
        (Op::EventCounterTake, 0x0908, vec![
            std::mem::offset_of!(EventCounterTakeRequestV1, counter) as u32,
        ]),
    ] {
        assert_eq!(op as u16, code);
        assert_eq!(require_native_operation_v1(op), Ok(()));
        let layout = crate::host_effect_wire_layout_v1(op).unwrap();
        assert_eq!(layout.request_offsets, expected_offsets);
        assert_eq!(layout.reply_event_count_tag, fact("REPLY_EVENT_COUNT"));
        assert_eq!(layout.reply_system_names_tag, fact("REPLY_SYSTEM_NAMES"));
        assert_eq!(layout.reply_system_processors_tag, fact("REPLY_SYSTEM_PROCESSORS"));
        assert_eq!(layout.reply_process_identity_tag, fact("REPLY_PROCESS_IDENTITY"));
        assert_eq!(layout.reply_user_account_tag, fact("REPLY_USER_ACCOUNT"));
        assert_eq!(layout.reply_group_account_tag, fact("REPLY_GROUP_ACCOUNT"));
        assert_eq!(layout.reply_user_groups_tag, fact("REPLY_USER_GROUPS"));
        assert_eq!(layout.reply_niceness_tag, fact("REPLY_NICENESS"));
    }
    assert_eq!(
        unsafe { decode(Op::EventCounterOpen, &UnitRequestV1 { reserved: 0 }) },
        Ok((None, ResourceInputsV1::None, CanonicalRequestV1::EventCounterOpen)),
    );
    for amount in [0, u64::MAX - 1, u64::MAX] {
        assert_eq!(
            unsafe { decode(Op::EventCounterAdd, &EventCounterAddRequestV1 { counter: 19, amount }) },
            Ok((None, ResourceInputsV1::Target(token(19)), CanonicalRequestV1::EventCounterAdd { amount })),
        );
    }
    let take = EventCounterTakeRequestV1 { counter: 21 };
    assert_eq!(
        unsafe { decode(Op::EventCounterTake, &take) },
        Ok((None, ResourceInputsV1::Target(token(21)), CanonicalRequestV1::EventCounterTake)),
    );
    assert!(unsafe { decode(Op::EventCounterAdd, &take) }.is_err());

    let cwd = std::env::current_dir().unwrap().canonicalize().unwrap();
    let uid = EffectiveUidSnapshotV1::scripted(1000);
    let mut context = initialize_process_context_with_lookup(
        RootPath::new(&cwd).unwrap(), FsRootSpec::ExecutionStartCwd(Vec::new()),
        SymlinkPolicy::NoFollow,
        AUTH_FULL_ACCESS, 1, false, crate::NetScopeV1::from_bits_v1(4).unwrap(), None, &[],
        establish_process_posture_v1(Ok(uid), false), Some(uid),
        &crate::account_db_v1::LibcAccountHomeLookupV1,
    ).unwrap_or_else(|_| panic!("init"));
    let mut reply: HostReplyV1 = unsafe { std::mem::zeroed() };
    set_reply(&mut reply, CanonicalOutcomeV1::Success(CanonicalReplyV1::EventCount(u64::MAX - 1)), &mut context);
    assert_eq!((reply.tag, reply.detail, reply.bytes.len), (16, u64::MAX - 1, 0));
    set_reply(&mut reply, CanonicalOutcomeV1::Success(CanonicalReplyV1::WouldBlock), &mut context);
    assert_eq!((reply.tag, reply.detail, reply.bytes.len), (14, 0, 0));
}

/// Normative compatibility vector: one C Arm record and its domain encoding.
#[test]
fn timer_native_request_records_match_c_and_decode_exactly() {
    use HostOpV1 as Op;
    for (op, code) in [(Op::MonotonicTimerOpen, 0x0909), (Op::MonotonicTimerArm, 0x090A),
        (Op::MonotonicTimerDisarm, 0x090B), (Op::MonotonicTimerTake, 0x090C)] {
        assert_eq!(Op::try_from(code), Ok(op));
        assert_eq!(require_native_operation_v1(op), Ok(()));
    }
    let layout = crate::host_effect_wire_layout_v1(Op::MonotonicTimerArm).unwrap();
    assert_eq!(u64::from(layout.request_size), fact("SIZE_MonotonicTimerArmRequestV1"));
    assert_eq!(layout.request_size as usize, std::mem::size_of::<MonotonicTimerArmRequestV1>());
    assert_eq!(1u64 << layout.request_align_shift, fact("ALIGN_MonotonicTimerArmRequestV1"));
    assert_eq!(1usize << layout.request_align_shift, std::mem::align_of::<MonotonicTimerArmRequestV1>());
    macro_rules! offset {
        ($field:ident) => {{
            let rust = std::mem::offset_of!(MonotonicTimerArmRequestV1, $field);
            assert_eq!(rust as u64, fact(concat!("OFFSET_MonotonicTimerArmRequestV1_", stringify!($field))));
            rust as u32
        }};
    }
    assert_eq!(layout.request_offsets, [offset!(timer), offset!(first), offset!(first_in_domain),
        offset!(period), offset!(period_kind)]);
    assert_eq!(unsafe { decode(Op::MonotonicTimerOpen, &UnitRequestV1 { reserved: 0 }) },
        Ok((None, ResourceInputsV1::None, CanonicalRequestV1::MonotonicTimerOpen)));
    for (op, expected) in [(Op::MonotonicTimerDisarm, CanonicalRequestV1::MonotonicTimerDisarm),
        (Op::MonotonicTimerTake, CanonicalRequestV1::MonotonicTimerTake)] {
        assert_eq!(unsafe { decode(op, &MonotonicTimerRequestV1 { timer: 17 }) },
            Ok((None, ResourceInputsV1::Target(token(17)), expected)));
    }
    for (first, first_in_domain, period, period_kind, expected_first, expected_period) in [
        (0, 0, 0, 0, None, None),
        (u64::MAX, 1, 0, 1, Some(u64::MAX), Some(None)),
        (0, 1, 0, 2, Some(0), Some(Some(0))),
        (100, 1, u64::MAX, 2, Some(100), Some(Some(u64::MAX))),
    ] {
        let record = MonotonicTimerArmRequestV1 { timer: 17, first, first_in_domain, period, period_kind };
        assert_eq!(unsafe { decode(Op::MonotonicTimerArm, &record) },
            Ok((None, ResourceInputsV1::Target(token(17)), CanonicalRequestV1::MonotonicTimerArm {
                first: expected_first, period: expected_period,
            })));
    }
    for (first, first_in_domain, period, period_kind) in [
        (0, 2, 0, 0), (1, 0, 0, 0), (0, 1, 0, 3), (0, 1, 1, 0), (0, 1, 1, 1),
    ] {
        let record = MonotonicTimerArmRequestV1 { timer: 17, first, first_in_domain, period, period_kind };
        assert_eq!(unsafe { decode(Op::MonotonicTimerArm, &record) }, Err(-1));
    }
    assert_eq!(unsafe { decode(Op::MonotonicTimerArm, &[17u64, 100, 0]) }, Err(-1));
}

/// Normative compatibility vector: pin signal request records and reply
/// tag/detail values without depending on the timing of Linux delivery.
#[test]
fn signal_claim_native_request_and_reply_known_answers() {
    use HostOpV1 as Op;
    use crate::SignalV1;

    for (op, code, offset) in [
        (Op::SignalClaimOpen, 0x090D, std::mem::offset_of!(SignalClaimOpenRequestV1, signals)),
        (Op::SignalClaimTake, 0x090E, std::mem::offset_of!(SignalClaimRequestV1, claim)),
    ] {
        assert_eq!(Op::try_from(code), Ok(op));
        assert_eq!(require_native_operation_v1(op), Ok(()));
        let layout = crate::host_effect_wire_layout_v1(op).unwrap();
        assert_eq!(layout.request_offsets, [offset as u32]);
        assert_eq!((layout.reply_would_block_tag, layout.reply_signal_tag), (14, 15));
    }
    assert_eq!(
        unsafe { decode(Op::SignalClaimOpen, &SignalClaimOpenRequestV1 { signals: 20 }) },
        Ok((None, ResourceInputsV1::None, CanonicalRequestV1::SignalClaimOpen { signals: 20 }))
    );
    assert_eq!(
        unsafe { decode(Op::SignalClaimOpen, &SignalClaimOpenRequestV1 { signals: 256 }) },
        Err(-1)
    );
    assert_eq!(
        unsafe { decode(Op::SignalClaimTake, &SignalClaimRequestV1 { claim: 19 }) },
        Ok((None, ResourceInputsV1::Target(token(19)), CanonicalRequestV1::SignalClaimTake))
    );

    let cwd = std::env::current_dir().unwrap().canonicalize().unwrap();
    let uid = EffectiveUidSnapshotV1::scripted(1000);
    let mut context = initialize_process_context_with_lookup(
        RootPath::new(&cwd).unwrap(),
        FsRootSpec::ExecutionStartCwd(Vec::new()),
        SymlinkPolicy::NoFollow,
        AUTH_FULL_ACCESS,
        1,
        false,
        crate::NetScopeV1::from_bits_v1(4).unwrap(),
        None,
        &[],
        establish_process_posture_v1(Ok(uid), false),
        Some(uid),
        &crate::account_db_v1::LibcAccountHomeLookupV1,
    ).unwrap_or_else(|_| panic!("init"));
    let mut reply: HostReplyV1 = unsafe { std::mem::zeroed() };
    for (signal, index) in [
        (SignalV1::Hangup, 0),
        (SignalV1::Interrupt, 1),
        (SignalV1::User1, 2),
        (SignalV1::User2, 3),
        (SignalV1::Terminate, 4),
    ] {
        set_reply(&mut reply, CanonicalOutcomeV1::Success(CanonicalReplyV1::SignalReceived(signal)), &mut context);
        assert_eq!((reply.tag, reply.detail, reply.bytes.len), (15, index, 0));
    }
    set_reply(&mut reply, CanonicalOutcomeV1::Success(CanonicalReplyV1::WouldBlock), &mut context);
    assert_eq!((reply.tag, reply.detail, reply.bytes.len), (14, 0, 0));
}

/// Normative compatibility vector: the native wire decodes Target, start,
/// and owned bytes. This measures decode, not host execution.
#[test]
fn buffer_thaw_native_request_decodes_target_start_and_owned_bytes() {
    let op = HostOpV1::BufferThaw;
    let mut backing = *b"?hello!";
    let request = BufferThawRequestV1 {
        resource: 17,
        start: 2,
        bytes: SliceV1 {
            data: backing[1..].as_ptr(),
            len: 5,
        },
    };
    assert_eq!(HostOpV1::try_from(0x040A), Ok(op));
    assert!(HostOpV1::ALL.windows(2).any(|pair| pair == [HostOpV1::SignalClaimTake, op]));
    let row = crate::HOST_EFFECT_ABI_V1_CATALOG.iter().find(|r| r.1 == 0x040A);
    assert_eq!(
        row,
        Some(&("BufferThaw", 0x040A, "native", "BufferThawRequestV1", 3, "HostReplyV1", 1))
    );
    assert_eq!(
        crate::host_effect_wire_layout_v1(op).unwrap().request_offsets,
        [0, 8, 16, 24]
    );
    assert_eq!(require_native_operation_v1(op), Ok(()));
    let (capability, resources, request) = unsafe { decode(op, &request) }.unwrap();
    backing.fill(b'X');
    assert_eq!(capability, None);
    assert_eq!(resources, ResourceInputsV1::Target(token(17)));
    assert_eq!(request, CanonicalRequestV1::BufferThaw { start: 2, bytes: b"hello".to_vec() });
}

/// Normative compatibility vector (Spec 38 §1.13.4). Each nonblocking code
/// reuses its counterpart's record and decodes to its own request. Decoding to
/// the counterpart's request would block instead of answering WouldBlock.
#[test]
fn nonblocking_records_reuse_pairwise_layouts_and_decode_to_their_own_requests() {
    use CanonicalRequestV1 as Request;
    use HostOpV1 as Op;
    fn pair<T>(blocking: Op, nonblocking: Op, code: u16, request: &T,
        resources: ResourceInputsV1, expected: Request) {
        let row = |op| crate::HOST_EFFECT_ABI_V1_CATALOG.iter().find(|r| r.1 == op as u16).unwrap();
        let (_, _, _, record, fields, reply, reply_fields) = *row(blocking);
        assert_eq!((nonblocking as u16, row(nonblocking).2, row(nonblocking).3,
            row(nonblocking).4, row(nonblocking).5, row(nonblocking).6),
            (code, "native", record, fields, reply, reply_fields));
        assert_eq!(require_native_operation_v1(nonblocking), Ok(()));
        let decoded = unsafe { decode(nonblocking, request) }.unwrap();
        assert_eq!(decoded, (None, resources, expected), "{nonblocking:?}");
    }
    let transfer = || ResourceInputsV1::FileBuffer { file: token(1), buffer: token(2) };
    let span = || ResourceInputsV1::FileBufferSpan {
        file: token(1), target_buffer: token(2), span_origin: token(5),
    };
    pair(Op::NetAccept, Op::NetAcceptNonblocking, 0x070F, &NetAcceptRequestV1 { listener: 1 },
        ResourceInputsV1::Target(token(1)), Request::NetAcceptNonblocking);
    pair(Op::NetReceive, Op::NetReceiveNonblocking, 0x0710, &NetReceiveRequestV1 {
        stream: 1, buffer: 2, buffer_start: 3, length: 4,
    }, transfer(), Request::NetReceiveNonblocking { buffer_start: 3, length: 4 });
    pair(Op::NetSend, Op::NetSendNonblocking, 0x0711, &NetSendRequestV1 {
        stream: 1, buffer: 2, buffer_start: 3, length: 4, span_origin: 5,
    }, span(), Request::NetSendNonblocking { buffer_start: 3, length: 4 });
    let octets = [127u8, 0, 0, 1];
    pair(Op::NetDatagramSendTo, Op::NetDatagramSendToNonblocking, 0x0712,
        &NetDatagramSendToRequestV1 {
            socket: 1, buffer: 2, buffer_start: 3, length: 4, span_origin: 5,
            peer: SocketAddressRecordV1 {
                family: 0, bytes: SliceV1 { data: octets.as_ptr(), len: octets.len() }, port: 9,
            },
        }, span(), Request::NetDatagramSendToNonblocking {
            buffer_start: 3, length: 4, peer: crate::SocketAddressV1::Inet4 { octets, port: 9 },
        });
    pair(Op::NetDatagramReceiveFrom, Op::NetDatagramReceiveFromNonblocking, 0x0713,
        &NetDatagramReceiveFromRequestV1 { socket: 1, buffer: 2, buffer_start: 3, length: 4 },
        transfer(), Request::NetDatagramReceiveFromNonblocking { buffer_start: 3, length: 4 });
}

/// Normative compatibility vector: native readiness request and reply fields,
/// with set admission before deadline-domain rejection.
#[test]
fn readiness_native_records_dispatch_and_reply_known_answers() {
    use std::os::unix::fs::DirBuilderExt;
    use std::path::PathBuf;
    struct TestDir(PathBuf);
    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let dir = std::env::temp_dir().join(format!("ken-arch-d0-rdy-{}", std::process::id()));
    std::fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let dir = TestDir(dir);
    let cwd = std::fs::canonicalize(&dir.0).unwrap();
    let uid = EffectiveUidSnapshotV1::scripted(1000);
    let mut context = initialize_process_context_with_lookup(
        RootPath::new(&cwd).unwrap(),
        FsRootSpec::ExecutionStartCwd(Vec::new()),
        SymlinkPolicy::NoFollow,
        AUTH_FULL_ACCESS,
        1,
        false,
        crate::NetScopeV1::from_bits_v1(4).unwrap(),
        None,
        &[],
        establish_process_posture_v1(Ok(uid), false),
        Some(uid),
        &crate::account_db_v1::LibcAccountHomeLookupV1,
    )
    .unwrap_or_else(|_| panic!("init"));
    macro_rules! run {
        ($op:expr, $record:expr) => {{
            assert!(require_native_operation_v1($op).is_ok());
            let (capability, resource, request) = unsafe { decode($op, $record) }.unwrap();
            let result = dispatch_host_op_v1(
                &mut context.host, &context.capabilities, &context.revocation,
                &mut context.resources, $op, capability, resource, &request,
            ).unwrap();
            let mut reply: HostReplyV1 = unsafe { std::mem::zeroed() };
            set_reply(&mut reply, result.outcome.clone(), &mut context);
            let bytes = if reply.bytes.len == 0 { Vec::new() } else {
                unsafe { std::slice::from_raw_parts(reply.bytes.data, reply.bytes.len) }.to_vec()
            };
            (result, reply.tag, reply.detail, bytes)
        }};
    }
    let cap = context.capability.erased_identity();
    let mut listen = |name: &str| -> (u64, PathBuf) {
        let path = cwd.join(name);
        let bytes = path.as_os_str().as_encoded_bytes().to_vec();
        let record = NetListenRequestV1 {
            capability: cap,
            address: SocketAddressRecordV1 { family: 2, bytes: SliceV1 { data: bytes.as_ptr(), len: bytes.len() }, port: 0 },
        };
        let (result, tag, _, _) = run!(HostOpV1::NetListen, &record);
        assert_eq!(tag, REPLY_RESOURCE, "{:?}", result.outcome);
        (result.resource_token.unwrap().erased_identity(), path)
    };
    let (quiet, _) = listen("quiet.sock");
    let (busy, busy_path) = listen("busy.sock");
    let (open, tag, _, _) = run!(HostOpV1::ReadinessOpen, &UnitRequestV1 { reserved: 0 });
    assert_eq!(tag, REPLY_RESOURCE);
    assert!(matches!(open.outcome, CanonicalOutcomeV1::Success(CanonicalReplyV1::ResourceAcquired { resource_kind: crate::ResourceKindV1::ReadinessSet, .. })));
    let set = open.resource_token.unwrap().erased_identity();
    let listener_kind = 7; // resource_kind.SocketListener
    for (member, member_tag) in [(quiet, 1u64), (busy, 2u64)] {
        let (r, tag, _, _) = run!(HostOpV1::ReadinessRegister, &ReadinessRegisterRequestV1 {
            set, member, member_kind: listener_kind, interest: 0, mode: 0, tag: member_tag });
        assert_eq!(tag, REPLY_UNIT, "{:?}", r.outcome);
    }
    let _client = std::os::unix::net::UnixStream::connect(&busy_path).unwrap();
    // Only the second-registered member is ready.
    let (_, tag, _, bytes) = run!(HostOpV1::ReadinessWait, &ReadinessWaitRequestV1 { set, deadline: 0, deadline_in_domain: 1 });
    assert_eq!(tag, REPLY_READINESS);
    assert_eq!(bytes, [1, 0, 0, 0, 0, 0, 0, 0, /* MemberReady */ 0, /* Readable */ 0, 2, 0]);
    // Deregister the ready tag: the next wait expires with count 0.
    let (r, tag, _, _) = run!(HostOpV1::ReadinessDeregister, &ReadinessDeregisterRequestV1 { set, tag: 2 });
    assert_eq!(tag, REPLY_UNIT, "{:?}", r.outcome);
    let (_, tag, _, bytes) = run!(HostOpV1::ReadinessWait, &ReadinessWaitRequestV1 { set, deadline: 0, deadline_in_domain: 1 });
    assert_eq!((tag, bytes), (REPLY_READINESS, vec![0u8; 8]));
    // Out-of-domain deadline on a live set: InvalidInput, after admission.
    let (r, tag, detail, _) = run!(HostOpV1::ReadinessWait, &ReadinessWaitRequestV1 { set, deadline: 0, deadline_in_domain: 0 });
    assert_eq!(r.outcome, CanonicalOutcomeV1::Error(crate::SemanticErrorV1::Io(crate::IoErrorIdentityV1::InvalidInput)));
    assert_eq!((tag, detail), (REPLY_ERROR, io_error_tag(crate::IoErrorIdentityV1::InvalidInput)));
    // Release the quiet listener: the next wait reports MemberReleased 1.
    let (_, _, _, _) = run!(HostOpV1::ResourceRelease, &ResourceRequestV1 { resource: quiet });
    let (_, tag, _, bytes) = run!(HostOpV1::ReadinessWait, &ReadinessWaitRequestV1 { set, deadline: 0, deadline_in_domain: 1 });
    assert_eq!((tag, bytes), (REPLY_READINESS, vec![1, 0, 0, 0, 0, 0, 0, 0, 1, 0, 1, 0]));
    // Release the set itself; an out-of-domain wait now reports Closed, not InvalidInput.
    let (_, _, _, _) = run!(HostOpV1::ResourceRelease, &ResourceRequestV1 { resource: set });
    let (r, tag, detail, _) = run!(HostOpV1::ReadinessWait, &ReadinessWaitRequestV1 { set, deadline: 0, deadline_in_domain: 0 });
    assert_eq!(r.outcome, CanonicalOutcomeV1::Error(crate::SemanticErrorV1::Resource(crate::ResourceErrorV1::Closed)));
    assert_eq!((tag, detail), (REPLY_RESOURCE_ERROR, 0));
    // Malformed domain flag is refused by the decoder.
    assert_eq!(unsafe { decode(HostOpV1::ReadinessWait, &ReadinessWaitRequestV1 { set, deadline: 0, deadline_in_domain: 2 }) }.err(), Some(-1));
}

/// Promise class: normative compatibility vector (spec 38 §1.11.5 and §1.17).
///
/// MEASURED: the request words of a change of the niceness, well-formed and not, the request
/// for the niceness, and the reply word of a negative one. CLAIMED: native code can ask for no
/// change that Ken does not send, and the answer keeps its sign. THE GAP: that native code
/// reads the sign is seen in `cat_host_niceness`.
#[test]
fn native_niceness_requests_and_answer_known_answers() {
    use crate::{NicenessChangeV1, NicenessV1};
    let request = |lowers, amount| ProcessChangeNicenessRequestV1 { capability: 7, lowers, amount };
    for (lowers, amount) in [(0, 0), (0, 39), (1, 1), (1, 39)] {
        let change = NicenessChangeV1::of(lowers == 1, amount).unwrap();
        assert_eq!(
            unsafe { decode(HostOpV1::ProcessChangeNiceness, &request(lowers, amount)) },
            Ok((
                Some(CapabilityTokenV1::from_erased_identity(7)),
                ResourceInputsV1::None,
                CanonicalRequestV1::ProcessChangeNiceness { change },
            ))
        );
    }
    for (lowers, amount) in [(1, 0), (0, 40), (1, u64::MAX), (2, 1)] {
        let malformed = request(lowers, amount);
        let decoded = unsafe { decode(HostOpV1::ProcessChangeNiceness, &malformed) };
        assert_eq!(decoded.err(), Some(-1), "{lowers} {amount}");
    }
    assert_eq!(
        unsafe { decode(HostOpV1::SystemNiceness, &UnitRequestV1 { reserved: 0 }) },
        Ok((None, ResourceInputsV1::None, CanonicalRequestV1::SystemNiceness)),
    );

    let mut context = initialize_process_context(
        RootPath::new(std::env::current_dir().unwrap()).unwrap(),
        FsRootSpec::default(),
        SymlinkPolicy::NoFollow,
        AUTH_FULL_ACCESS,
        47,
        false,
        crate::NetScopeV1::default(),
        None,
        &[],
        establish_process_posture_v1(Ok(EffectiveUidSnapshotV1::scripted(1000)), true),
        Some(EffectiveUidSnapshotV1::scripted(1000)),
    )
    .unwrap();
    for (niceness, word) in [(-20, u64::MAX - 19), (-1, u64::MAX), (0, 0), (19, 19)] {
        let mut reply = HostReplyV1 {
            tag: 0,
            detail: 0,
            bytes: SliceV1 { data: std::ptr::null(), len: 0 },
            resource_error: ResourceErrorReplyV1::default(),
            effective_request: 0,
            metadata: FileMetadataReplyV1::default(),
            datagram: DatagramReceiptReplyV1::default(),
        };
        let answer = CanonicalReplyV1::Niceness(NicenessV1::new(niceness).unwrap());
        set_reply(&mut reply, CanonicalOutcomeV1::Success(answer), &mut context);
        assert_eq!((reply.tag, reply.detail), (23, word), "{niceness}");
    }
}

/// Promise class: durable authority invariant (spec 38 §1.11.5).
///
/// MEASURED: the reply of the entry that native code calls to a change of the niceness by 1, and
/// the niceness of this thread around it: for a program that declares no Process grant, for one
/// that does, and for that one after its grant was revoked. CLAIMED: a refused change is a plain
/// host error and changes nothing. THE GAP: checked source can neither lack the right nor revoke
/// a grant; that native code gives a host error to the program is seen in `cat_host_niceness`.
#[test]
fn a_native_change_of_the_niceness_without_the_right_changes_nothing() {
    let start = |process_declared| {
        initialize_process_context(
            RootPath::new(std::env::current_dir().unwrap()).unwrap(),
            FsRootSpec::default(),
            SymlinkPolicy::NoFollow,
            AUTH_FULL_ACCESS,
            47,
            process_declared,
            crate::NetScopeV1::default(),
            None,
            &[],
            establish_process_posture_v1(Ok(EffectiveUidSnapshotV1::scripted(1000)), true),
            Some(EffectiveUidSnapshotV1::scripted(1000)),
        )
        .unwrap()
    };
    let change = |context: &mut ProcessContext| {
        let request = ProcessChangeNicenessRequestV1 {
            capability: context.capability.erased_identity(),
            lowers: 0,
            amount: 1,
        };
        let mut reply = HostReplyV1 {
            tag: 0,
            detail: 0,
            bytes: SliceV1 { data: std::ptr::null(), len: 0 },
            resource_error: ResourceErrorReplyV1::default(),
            effective_request: 0,
            metadata: FileMetadataReplyV1::default(),
            datagram: DatagramReceiptReplyV1::default(),
        };
        let status = unsafe {
            ken_host_dispatch_v1(
                std::ptr::from_mut(context).cast(),
                u64::from(HostOpV1::ProcessChangeNiceness as u16),
                std::ptr::from_ref(&request).cast(),
                std::mem::size_of_val(&request),
                std::ptr::from_mut(&mut reply).cast(),
            )
        };
        assert_eq!(status, 0);
        (reply.tag, reply.detail, crate::niceness_v1().unwrap().get())
    };
    // The change stays with the thread that makes it.
    let row = move || {
        let before = crate::niceness_v1().unwrap().get();
        let denied = io_error_tag(crate::IoErrorIdentityV1::CapabilityDenied);
        assert_eq!(change(&mut start(false)), (REPLY_ERROR, denied, before));
        let mut declared = start(true);
        let raised = (before + 1).min(19);
        assert_eq!(change(&mut declared), (REPLY_UNIT, 0, raised));
        let context = &mut *declared;
        let grant = context.capabilities.resolve(context.capability).unwrap();
        assert!(grant.revoke(&mut context.revocation));
        let revoked = io_error_tag(crate::IoErrorIdentityV1::Revoked);
        assert_eq!(change(&mut declared), (REPLY_ERROR, revoked, raised));
    };
    std::thread::spawn(row).join().unwrap();
}
