//! Structural checks on one command entry.

use crate::codec::catalog::{ArgRole, ArgSpec, Command, Mode, Role};
use crate::codec::chunk::{self, Layout};
use crate::codec::exchange::Exchanges;

pub(super) fn check_command(mode: Mode, name: &str, command: &Command) -> Vec<String> {
    let mut problems = Vec::new();

    problems.extend(check_arg_roles(command));
    problems.extend(check_reserved_args(command));
    problems.extend(check_defaults(command));
    problems.extend(check_declaration(command));
    problems.extend(super::cloud::check_cloud(mode, command));

    let exchanges = match Exchanges::parse(
        name,
        command.frame.as_deref(),
        command.reply.as_deref(),
        &command.frames,
    ) {
        Ok(exchanges) => exchanges,
        Err(e) => {
            problems.push(e.to_string());
            None
        }
    };
    let chunked = check_chunk(name, command, &mut problems);

    let sends = exchanges.iter().flat_map(Exchanges::sends);
    for layout in sends.chain(chunked.iter().flat_map(Layout::frames)) {
        for arg in layout.arg_names() {
            if !command.args.contains_key(arg) && !chunk::RESERVED.contains(&arg) {
                problems.push(format!(
                    "frame refers to `{arg}`, which `args:` does not declare"
                ));
            }
        }
    }
    let notice = notice(name, command, &mut problems);
    let captures = exchanges
        .iter()
        .flat_map(Exchanges::capture_names)
        .chain(chunked.iter().flat_map(Layout::capture_names))
        .chain(
            notice
                .iter()
                .flat_map(crate::codec::reply::Layout::capture_names),
        );
    for captured in captures {
        if !command.args.contains_key(captured) {
            problems.push(format!(
                "reply captures `{captured}`, which `args:` does not declare"
            ));
        }
    }

    if mode != Mode::Cloud
        && command.cmd.is_empty()
        && exchanges.is_none()
        && chunked.is_none()
        && notice.is_none()
    {
        problems
            .push("declares neither a `cmd:` nor a frame layout, so it sends nothing".to_owned());
    }

    let single_frame = command.frame.is_some() && command.frames.is_empty();
    let one_way = single_frame || (command.body.is_some() && command.frames.is_empty());
    problems.extend(check_payload(mode, command, single_frame, one_way));
    problems
}

/// A default outside its own range would fail every call that leaves it out.
fn check_defaults(command: &Command) -> Vec<String> {
    command
        .args
        .iter()
        .filter_map(|(name, spec)| {
            let ArgSpec::Int {
                range: Some(range),
                default: Some(value),
                ..
            } = spec
            else {
                return None;
            };
            let [min, max] = range.pair()?;
            (*value < min || *value > max)
                .then(|| format!("argument `{name}`: `default` {value} is outside [{min}, {max}]"))
        })
        .collect()
}

/// The layout of a report that the device sends unasked: a `reply:` with no
/// `frame:`, on the one role that the SDK listens for.
fn notice(
    name: &str,
    command: &Command,
    problems: &mut Vec<String>,
) -> Option<crate::codec::reply::Layout> {
    if command.role != Some(Role::WifiJoined) || command.frame.is_some() {
        return None;
    }
    match crate::codec::reply::Layout::parse(name, command.reply.as_deref()?) {
        Ok(layout) => Some(layout),
        Err(e) => {
            problems.push(e.to_string());
            None
        }
    }
}

/// A command sends one frame, a chunked body, or a list of exchanges. A file
/// that mixes the three says nothing about which wire the bytes go out on.
fn check_declaration(command: &Command) -> Vec<String> {
    let mut problems = Vec::new();
    if command.frame.is_some() && command.body.is_some() {
        problems.push(
            "declares both `frame:` and `body:`; a command sends one or the other".to_owned(),
        );
    }
    if !command.frames.is_empty() && (command.frame.is_some() || command.body.is_some()) {
        problems.push(
            "declares `frames:` beside `frame:` or `body:`; a command sends one or the other"
                .to_owned(),
        );
    }
    // A notification that the device sends unasked: the SDK only listens for
    // the one role that it waits on.
    let notice = command.role == Some(Role::WifiJoined) && command.frames.is_empty();
    if command.reply.is_some() && command.frame.is_none() && !notice {
        problems.push("declares a `reply:` but no `frame:` to ask for it".to_owned());
    }
    for (i, step) in command.frames.iter().enumerate() {
        if step.reply.trim().is_empty() {
            problems.push(format!(
                "`frames:` step {i} declares no `reply:`; a step nobody reads back \
                 would go out on a read and report nothing"
            ));
        }
    }
    problems
}

/// A role the SDK fills is found by that role, so at most one argument may
/// claim it, and only at the type the role is defined at.
fn check_arg_roles(command: &Command) -> Vec<String> {
    let mut problems = Vec::new();
    for arg_role in ArgRole::ALL {
        let claimants: Vec<&str> = command
            .args
            .iter()
            .filter(|(_, spec)| spec.role() == Some(arg_role))
            .map(|(arg, _)| arg.as_str())
            .collect();
        if claimants.len() > 1 {
            problems.push(format!(
                "`role: {arg_role}` is claimed by {}; at most one argument may claim a role",
                claimants.join(", ")
            ));
        }
        for arg in claimants {
            let Some(spec) = command.args.get(arg) else {
                continue;
            };
            if spec.type_name() != arg_role.type_name() {
                problems.push(format!(
                    "`{arg}` is marked `role: {arg_role}`, which has to be {}, not {}",
                    arg_role.type_name(),
                    spec.type_name()
                ));
            }
        }
    }
    problems
}

/// The codec supplies these three itself, so an argument of the same name would
/// be silently written over.
fn check_reserved_args(command: &Command) -> Vec<String> {
    command
        .args
        .keys()
        .filter(|arg| chunk::RESERVED.contains(&arg.as_str()))
        .map(|arg| format!("`{arg}` is a name the codec fills in; `args:` may not declare it"))
        .collect()
}

/// `body:` and `chunk:` are one declaration in two halves: neither means
/// anything alone.
fn check_chunk(name: &str, command: &Command, problems: &mut Vec<String>) -> Option<Layout> {
    match (command.body.as_deref(), command.chunk.as_ref()) {
        (None, None) => None,
        (Some(_), None) => {
            problems.push("declares `body:` but no `chunk:` to split it with".to_owned());
            None
        }
        (None, Some(_)) => {
            problems.push("declares `chunk:` but no `body:` to split".to_owned());
            None
        }
        (Some(body), Some(chunk)) => {
            for (field, layout) in [
                ("header", &chunk.header),
                ("data", &chunk.data),
                ("footer", &chunk.footer),
            ] {
                if layout.trim().is_empty() {
                    problems.push(format!("`chunk:` declares no `{field}:` layout"));
                }
            }
            match Layout::parse(name, body, chunk) {
                Ok(layout) => Some(layout),
                Err(e) => {
                    problems.push(e.to_string());
                    None
                }
            }
        }
    }
}

/// `one_way`: a `frame:` or a chunked `body:`, and no list of exchanges.
fn check_payload(mode: Mode, command: &Command, has_frame: bool, one_way: bool) -> Vec<String> {
    let mut problems = Vec::new();
    let mut placeholders = Vec::new();
    collect_placeholders(&command.payload, &mut placeholders);

    for name in &placeholders {
        if name == "frame" {
            if !has_frame {
                problems.push("payload uses `${frame}` but no `frame:` is declared".to_owned());
            }
        } else if name == "frames" {
            if !one_way {
                problems.push(
                    "payload uses `${frames}` but declares neither a `frame:` nor a `body:`"
                        .to_owned(),
                );
            }
        } else if !command.args.contains_key(name) {
            problems.push(format!(
                "payload refers to `{name}`, which `args:` does not declare"
            ));
        }
    }
    // A command that declares an envelope (a `cmd:`, a `payload:`, or both)
    // has somewhere to name the frame, so it must. Only `ble` may declare
    // neither: its wire carries the frame on its own.
    let wrapped =
        !matches!(mode, Mode::Ble) || !command.cmd.is_empty() || !command.payload.is_null();
    let carries = |name: &str| placeholders.iter().any(|p| p == name);
    if has_frame && wrapped && !carries("frame") && !carries("frames") {
        problems.push("declares a `frame:` the payload never carries with `${frame}`".to_owned());
    }
    let chunked = command.body.is_some() && command.chunk.is_some() && command.frame.is_none();
    if chunked && wrapped && !carries("frames") {
        problems.push("declares a `body:` the payload never carries with `${frames}`".to_owned());
    }
    // A cloud payload is the capability's value, and the `capability:` carries
    // it.
    if mode != Mode::Cloud && command.cmd.is_empty() && !command.payload.is_null() {
        problems.push("declares a `payload:` but no `cmd:` to carry it".to_owned());
    }
    problems
}

fn collect_placeholders(value: &serde_json::Value, out: &mut Vec<String>) {
    match value {
        serde_json::Value::String(s) => {
            if let Some(inner) = crate::codec::command::placeholder(s) {
                match crate::codec::command::packed_rgb(inner) {
                    Some(channels) => out.extend(channels.iter().map(|c| (*c).to_owned())),
                    None => out.push(
                        crate::codec::command::packed_rgb_list(inner)
                            .unwrap_or(inner)
                            .to_owned(),
                    ),
                }
            }
        }
        serde_json::Value::Object(map) => {
            for v in map.values() {
                collect_placeholders(v, out);
            }
        }
        serde_json::Value::Array(items) => {
            for v in items {
                collect_placeholders(v, out);
            }
        }
        _ => {}
    }
}
