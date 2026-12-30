use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, PartialEq, Eq)]
struct ProducerInventory {
    abi_layouts: BTreeSet<String>,
    o_flags: BTreeSet<String>,
    at_flags: BTreeSet<String>,
    modes: BTreeSet<String>,
    host_syscalls: BTreeSet<String>,
    std_fs: BTreeSet<String>,
    errno_kinds: BTreeSet<String>,
}

pub(crate) fn verify_inventory_closure(
    build_source: &str,
    host_source: &str,
    consumer_source: &str,
    probe_source: &str,
    facts: &[(&str, u64)],
) -> Result<(), String> {
    let producer = derive_producer_inventory(build_source, host_source, consumer_source)?;
    let registry = registry_inventory(facts)?;

    compare_category("ABI layout", &producer.abi_layouts, &registry.abi_layouts)?;
    compare_category("OFlags", &producer.o_flags, &registry.o_flags)?;
    compare_category("AtFlags", &producer.at_flags, &registry.at_flags)?;
    compare_category("Mode", &producer.modes, &registry.modes)?;
    compare_category(
        "host syscall",
        &producer.host_syscalls,
        &registry.host_syscalls,
    )?;
    compare_category("std fs", &producer.std_fs, &registry.std_fs)?;
    compare_category("errno", &producer.errno_kinds, &registry.errno_kinds)?;

    let registered = facts
        .iter()
        .map(|(name, _)| (*name).to_owned())
        .collect::<BTreeSet<_>>();
    let observed = extract_probe_labels(probe_source)?;
    for name in observed.difference(&registered) {
        return Err(format!("unregistered system-header observer fact: {name}"));
    }
    for name in registered.difference(&observed) {
        return Err(format!("manifested ABI fact lacks observer query: {name}"));
    }
    Ok(())
}

fn derive_producer_inventory(
    build_source: &str,
    host_source: &str,
    consumer_source: &str,
) -> Result<ProducerInventory, String> {
    let production = host_source
        .split_once("#[cfg(test)]")
        .map(|(source, _)| source)
        .unwrap_or(host_source);
    let posix_consumer = consumer_source
        .split_once("impl HostHandler for PosixHost")
        .and_then(|(_, rest)| rest.split_once("/// Deterministic in-memory Console provider"))
        .map(|(source, _)| source)
        .ok_or_else(|| "cannot isolate the PosixHost consumer".to_owned())?;

    let mut host_syscalls = call_identifiers_after(production, "fs::", Some("std::"));
    // rustix leaves out the `f` of the first two system calls, and gives `fcntl` one
    // function for each of its commands.
    for (spelled, name) in [
        ("chmodat", "fchmodat"),
        ("chownat", "fchownat"),
        ("fcntl_getfl", "fcntl"),
        ("fcntl_setfl", "fcntl"),
    ] {
        if host_syscalls.remove(spelled) {
            host_syscalls.insert(name.to_owned());
        }
    }
    for (call, name) in [
        ("libc::mmap(", "mmap"),
        ("libc::munmap(", "munmap"),
        ("RawDir::new(", "getdents64"),
    ] {
        if production.contains(call) {
            host_syscalls.insert(name.to_owned());
        }
    }

    Ok(ProducerInventory {
        abi_layouts: string_arguments(build_source, "layout_fact(")?,
        o_flags: identifiers_after(production, "OFlags::", None),
        at_flags: identifiers_after(production, "AtFlags::", None),
        modes: call_arguments(production, "Mode::from_raw_mode(")?,
        host_syscalls,
        std_fs: std_fs_inventory(production)?,
        errno_kinds: compared_error_kinds(posix_consumer),
    })
}

/// Keep filesystem functions visible to the producer census. This is a
/// source-form restriction on the scanned producer, not Rust name resolution.
/// In particular, do not import the `std` or `std::fs` namespace as a unit:
/// an alias or grouped root import could otherwise hide a filesystem call.
fn std_fs_inventory(source: &str) -> Result<BTreeSet<String>, String> {
    fn ident_byte(byte: u8) -> bool {
        byte.is_ascii_alphanumeric() || byte == b'_'
    }

    let mut calls = BTreeSet::new();
    for (start, _) in source.match_indices("std") {
        let prefix = &source[..start];
        let rest = &source[start + "std".len()..];
        if prefix.bytes().next_back().is_some_and(ident_byte)
            || rest.bytes().next().is_some_and(ident_byte)
        {
            continue;
        }
        let member = rest
            .trim_start()
            .strip_prefix("::")
            .map(str::trim_start)
            .unwrap_or_default();
        let count = member.bytes().take_while(|b| ident_byte(*b)).count();
        if count == 0 {
            return Err("host producer must name a qualified std member, not import the std namespace".into());
        }
        if &member[..count] != "fs" && !member.starts_with("r#fs") {
            continue;
        }
        if prefix.trim_end().ends_with("use") && rest.starts_with("::fs::File;") {
            // The existing descriptor wrapper type is not an ABI call.
            continue;
        }
        let path = rest.strip_prefix("::fs::").unwrap_or_default();
        let count = path.bytes().take_while(|b| ident_byte(*b)).count();
        if count == 0 || !path[count..].trim_start().starts_with('(') {
            return Err("host producer must call std::fs functions by qualified path, not import or alias them".into());
        }
        calls.insert(path[..count].to_owned());
    }
    Ok(calls)
}

fn registry_inventory(facts: &[(&str, u64)]) -> Result<ProducerInventory, String> {
    let mut inventory = ProducerInventory {
        abi_layouts: BTreeSet::new(),
        o_flags: BTreeSet::new(),
        at_flags: BTreeSet::from(["empty".to_owned()]),
        modes: BTreeSet::new(),
        host_syscalls: BTreeSet::new(),
        std_fs: BTreeSet::from(["remove_dir_all".to_owned()]),
        errno_kinds: BTreeSet::new(),
    };
    for (name, _) in facts {
        if name.ends_with("_WIDTH") || name.ends_with("_ALIGNMENT") {
            inventory.abi_layouts.insert((*name).to_owned());
        } else if let Some(flag) = name.strip_prefix("O_") {
            inventory.o_flags.insert(match flag {
                "CREAT" => "CREATE".to_owned(),
                other => other.to_owned(),
            });
        } else if let Some(flag) = name.strip_prefix("AT_") {
            inventory.at_flags.insert(flag.to_owned());
        } else if *name == "MODE_FILE_CREATE" {
            inventory.modes.insert("0o666".to_owned());
        } else if *name == "MODE_DIRECTORY_CREATE" {
            inventory.modes.insert("0o777".to_owned());
        } else if *name == "MODE_PRIVATE_FILE_CREATE" {
            inventory.modes.insert("0o600".to_owned());
        } else if *name == "MODE_PRIVATE_DIRECTORY_CREATE" {
            inventory.modes.insert("0o700".to_owned());
        } else if let Some(operation) = name.strip_prefix("SYS_") {
            inventory
                .host_syscalls
                .insert(operation.to_ascii_lowercase());
        } else if *name == "ERRNO_ENOENT" {
            inventory.errno_kinds.insert("NotFound".to_owned());
        } else if *name == "ERRNO_EEXIST" {
            inventory.errno_kinds.insert("AlreadyExists".to_owned());
        } else if *name == "ERRNO_ENOTDIR" {
            inventory.errno_kinds.insert("NotADirectory".to_owned());
        } else {
            return Err(format!("unclassified manifest ABI fact: {name}"));
        }
    }
    Ok(inventory)
}

fn string_arguments(source: &str, prefix: &str) -> Result<BTreeSet<String>, String> {
    let mut found = BTreeSet::new();
    let mut offset = 0;
    while let Some(relative) = source[offset..].find(prefix) {
        let start = offset + relative + prefix.len();
        let whitespace = source[start..]
            .bytes()
            .take_while(u8::is_ascii_whitespace)
            .count();
        let quote = start + whitespace;
        if !source[quote..].starts_with('"') {
            offset = quote;
            continue;
        }
        let rest = &source[quote + 1..];
        let end = rest
            .find('"')
            .ok_or_else(|| format!("unterminated producer string after {prefix}"))?;
        let name = &rest[..end];
        if name.is_empty()
            || !name
                .bytes()
                .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_')
        {
            return Err(format!("invalid producer ABI fact label {name:?}"));
        }
        if !found.insert(name.to_owned()) {
            return Err(format!("duplicate producer ABI fact label {name}"));
        }
        offset = quote + end + 2;
    }
    Ok(found)
}

fn compare_category(
    category: &str,
    producer: &BTreeSet<String>,
    registry: &BTreeSet<String>,
) -> Result<(), String> {
    if let Some(member) = producer.difference(registry).next() {
        return Err(format!(
            "unmanifested producer ABI fact: {category}::{member}"
        ));
    }
    if let Some(member) = registry.difference(producer).next() {
        return Err(format!(
            "manifested ABI fact lacks producer: {category}::{member}"
        ));
    }
    Ok(())
}

fn identifiers_after(
    source: &str,
    prefix: &str,
    excluded_before: Option<&str>,
) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut offset = 0;
    while let Some(relative) = source[offset..].find(prefix) {
        let start = offset + relative;
        offset = start + prefix.len();
        if excluded_before.is_some_and(|excluded| source[..start].ends_with(excluded)) {
            continue;
        }
        let length = source[offset..]
            .bytes()
            .take_while(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
            .count();
        if length > 0 {
            found.insert(source[offset..offset + length].to_owned());
        }
    }
    found
}

fn call_identifiers_after(
    source: &str,
    prefix: &str,
    excluded_before: Option<&str>,
) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut offset = 0;
    while let Some(relative) = source[offset..].find(prefix) {
        let start = offset + relative;
        offset = start + prefix.len();
        if excluded_before.is_some_and(|excluded| source[..start].ends_with(excluded)) {
            continue;
        }
        let length = source[offset..]
            .bytes()
            .take_while(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
            .count();
        if length == 0 {
            continue;
        }
        let after = source[offset + length..].trim_start();
        if after.starts_with('(') {
            found.insert(source[offset..offset + length].to_owned());
        }
    }
    found
}

fn call_arguments(source: &str, prefix: &str) -> Result<BTreeSet<String>, String> {
    let mut found = BTreeSet::new();
    let mut offset = 0;
    while let Some(relative) = source[offset..].find(prefix) {
        let start = offset + relative + prefix.len();
        let mut depth = 1usize;
        let mut end = None;
        for (index, byte) in source[start..].bytes().enumerate() {
            match byte {
                b'(' => depth += 1,
                b')' => {
                    depth -= 1;
                    if depth == 0 {
                        end = Some(start + index);
                        break;
                    }
                }
                _ => {}
            }
        }
        let end = end.ok_or_else(|| format!("unterminated producer call {prefix}"))?;
        let normalized = source[start..end]
            .chars()
            .filter(|character| !character.is_whitespace())
            .collect::<String>();
        found.insert(normalized);
        offset = end + 1;
    }
    Ok(found)
}

fn compared_error_kinds(source: &str) -> BTreeSet<String> {
    let prefix = "io::ErrorKind::";
    let mut found = BTreeSet::new();
    let mut offset = 0;
    while let Some(relative) = source[offset..].find(".kind()") {
        let mut cursor = offset + relative + ".kind()".len();
        cursor += source[cursor..]
            .bytes()
            .take_while(u8::is_ascii_whitespace)
            .count();
        if !source[cursor..].starts_with("==") {
            offset = cursor;
            continue;
        }
        cursor += 2;
        cursor += source[cursor..]
            .bytes()
            .take_while(u8::is_ascii_whitespace)
            .count();
        if !source[cursor..].starts_with(prefix) {
            offset = cursor;
            continue;
        }
        cursor += prefix.len();
        let length = source[cursor..]
            .bytes()
            .take_while(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
            .count();
        if length > 0 {
            found.insert(source[cursor..cursor + length].to_owned());
        }
        offset = cursor + length;
    }
    found
}

fn extract_probe_labels(source: &str) -> Result<BTreeSet<String>, String> {
    let prefix = "printf(\"";
    let mut labels = BTreeSet::new();
    let mut offset = 0;
    while let Some(relative) = source[offset..].find(prefix) {
        let start = offset + relative + prefix.len();
        let rest = &source[start..];
        let end = rest
            .find("=%lld\\n\"")
            .ok_or_else(|| "observer printf must use fixed FACT=INTEGER protocol".to_owned())?;
        let label = &rest[..end];
        if label.is_empty()
            || !label
                .bytes()
                .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_')
        {
            return Err(format!("invalid observer fact label {label:?}"));
        }
        if !labels.insert(label.to_owned()) {
            return Err(format!("duplicate observer fact label {label}"));
        }
        offset = start + end + 1;
    }
    Ok(labels)
}

pub(crate) fn parse_probe(output: &str) -> Result<BTreeMap<String, u64>, String> {
    let mut facts = BTreeMap::new();
    for line in output.lines() {
        let (name, value) = line
            .split_once('=')
            .ok_or_else(|| format!("invalid probe line {line:?}"))?;
        if name.is_empty()
            || !name
                .bytes()
                .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_')
        {
            return Err(format!("invalid probe fact name {name:?}"));
        }
        let value = value
            .parse::<u64>()
            .map_err(|_| format!("invalid numeric probe value in {line:?}"))?;
        if facts.insert(name.to_owned(), value).is_some() {
            return Err(format!("duplicate probe fact {name}"));
        }
    }
    Ok(facts)
}

pub(crate) fn verify_probe(
    expected: &[(&str, u64)],
    observed: &BTreeMap<String, u64>,
) -> Result<(), String> {
    if observed.len() != expected.len() {
        return Err(format!(
            "probe emitted {} facts; expected the closed inventory of {}",
            observed.len(),
            expected.len()
        ));
    }
    for (name, expected_value) in expected {
        let observed_value = observed
            .get(*name)
            .ok_or_else(|| format!("probe omitted {name}"))?;
        if observed_value != expected_value {
            return Err(format!(
                "target ABI mismatch for {name}: linux-raw-sys={expected_value}, headers={observed_value}"
            ));
        }
    }
    Ok(())
}
