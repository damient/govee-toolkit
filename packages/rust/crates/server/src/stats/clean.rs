//! What an event loses before it leaves the computer: the name of the user
//! in a path, the IP addresses, the MAC addresses and the UUIDs
//! (`docs/stats.md`).

const UUID_LEN: usize = 36;

const ROOTS: [&str; 3] = ["/Users/", "/home/", "\\Users\\"];

/// A path under `home`, the home folder of the server, becomes `~`.
pub(crate) fn scrub(text: &str, home: Option<&str>) -> String {
    let mut text = text.to_owned();
    if let Some(home) = home.filter(|home| home.len() > 1) {
        text = text
            .replace(home, "~")
            .replace(&home.replace('\\', "/"), "~");
    }
    addresses(&uuids(&users(&text)))
}

pub(crate) fn cut(text: &mut String, max: usize) {
    if text.len() <= max {
        return;
    }
    let mut end = max;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text.truncate(end);
}

/// `/Users/name/x` becomes `~/x`, and `C:\Users\name\x` becomes `~\x`.
fn users(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    loop {
        let found = ROOTS
            .iter()
            .filter_map(|root| rest.find(root).map(|at| (at, root.len())))
            .min();
        let Some((at, len)) = found else {
            out.push_str(rest);
            return out;
        };
        let (head, tail) = rest.split_at_checked(at).unwrap_or((rest, ""));
        out.push_str(drive(head));
        out.push('~');
        let tail = tail.get(len..).unwrap_or_default();
        let end = tail
            .find(|c: char| matches!(c, '/' | '\\' | '"' | '\'' | ')' | ':') || c.is_whitespace())
            .unwrap_or(tail.len());
        rest = tail.get(end..).unwrap_or_default();
    }
}

fn drive(head: &str) -> &str {
    let bytes = head.as_bytes();
    match bytes {
        [.., letter, b':'] if letter.is_ascii_alphabetic() => {
            head.get(..head.len() - 2).unwrap_or(head)
        }
        _ => head,
    }
}

/// Replaces each UUID with `<uuid>`: macOS names a Bluetooth light by one.
fn uuids(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    let mut previous: Option<char> = None;
    while let Some(c) = rest.chars().next() {
        if !previous.is_some_and(is_word)
            && let Some((head, tail)) = rest.split_at_checked(UUID_LEN)
            && is_uuid(head)
            && !tail.chars().next().is_some_and(is_word)
        {
            out.push_str("<uuid>");
            rest = tail;
            previous = Some('>');
            continue;
        }
        out.push(c);
        rest = rest.get(c.len_utf8()..).unwrap_or_default();
        previous = Some(c);
    }
    out
}

fn is_uuid(text: &str) -> bool {
    text.split('-').map(str::len).eq([8, 4, 4, 4, 12])
        && text.bytes().all(|b| b == b'-' || b.is_ascii_hexdigit())
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn is_part(c: char) -> bool {
    c.is_ascii_hexdigit() || c == ':' || c == '.'
}

/// Replaces each IP address with `<ip>` and each MAC address with `<mac>`.
fn addresses(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut previous: Option<char> = None;
    let mut chars = text.char_indices().peekable();
    while let Some((start, c)) = chars.next() {
        if !is_part(c) {
            out.push(c);
            previous = Some(c);
            continue;
        }
        let mut end = start + c.len_utf8();
        while let Some(&(at, next)) = chars.peek() {
            if !is_part(next) {
                break;
            }
            end = at + next.len_utf8();
            chars.next();
        }
        let run = text.get(start..end).unwrap_or_default();
        let after = chars.peek().map(|&(_, c)| c);
        let bounded = !previous.is_some_and(is_word) && !after.is_some_and(is_word);
        if bounded {
            out.push_str(&replace(run));
        } else {
            out.push_str(run);
        }
        previous = run.chars().last();
    }
    out
}

fn replace(run: &str) -> String {
    let core = run.trim_end_matches(['.', ':']);
    let trail = run.get(core.len()..).unwrap_or_default();
    let swapped = if is_mac(core) {
        "<mac>".to_owned()
    } else if is_ipv4(core) || is_ipv6(core) {
        "<ip>".to_owned()
    } else if let Some((host, port)) = core.rsplit_once(':')
        && is_ipv4(host)
        && port.bytes().all(|b| b.is_ascii_digit())
    {
        format!("<ip>:{port}")
    } else {
        return run.to_owned();
    };
    swapped + trail
}

/// 6 or 8 groups of 2 hex digits: the 8 groups are the ID of a light.
fn is_mac(text: &str) -> bool {
    let parts: Vec<&str> = text.split(':').collect();
    matches!(parts.len(), 6 | 8)
        && parts
            .iter()
            .all(|part| part.len() == 2 && part.bytes().all(|b| b.is_ascii_hexdigit()))
}

fn is_ipv4(text: &str) -> bool {
    let parts: Vec<&str> = text.split('.').collect();
    parts.len() == 4
        && parts.iter().all(|part| {
            (1..=3).contains(&part.len())
                && part.bytes().all(|b| b.is_ascii_digit())
                && part.parse::<u16>().is_ok_and(|n| n <= 255)
        })
}

/// `12:30:45` is a time, not an address: a short form needs `::`.
fn is_ipv6(text: &str) -> bool {
    let parts: Vec<&str> = text.split(':').collect();
    let groups = |part: &&str| {
        (part.len() <= 4 && part.bytes().all(|b| b.is_ascii_hexdigit()))
            || (part.contains('.') && is_ipv4(part))
    };
    (3..=8).contains(&parts.len())
        && (text.contains("::") || parts.len() == 8)
        && parts.iter().any(|part| !part.is_empty())
        && parts.iter().all(groups)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clean(text: &str) -> String {
        scrub(text, Some("/Users/ana"))
    }

    #[test]
    fn the_home_folder_becomes_a_tilde() {
        assert_eq!(clean("open /Users/ana/Music/a.mp3"), "open ~/Music/a.mp3");
        assert_eq!(clean("open /home/bob/x"), "open ~/x");
        assert_eq!(clean(r"open C:\Users\bob\x"), r"open ~\x");
        assert_eq!(
            scrub(r"C:\Users\eve\x and C:/Users/eve/y", Some(r"C:\Users\eve")),
            r"~\x and ~/y"
        );
    }

    #[test]
    fn addresses_become_tokens() {
        assert_eq!(
            clean("no answer from 192.168.1.20."),
            "no answer from <ip>."
        );
        assert_eq!(clean("bind 0.0.0.0:4003 failed"), "bind <ip>:4003 failed");
        assert_eq!(
            clean("light 1C:8B:C4:A2:C0:46:64:6E off"),
            "light <mac> off"
        );
        assert_eq!(clean("ble aa:bb:cc:dd:ee:ff"), "ble <mac>");
        assert_eq!(clean("host fe80::1c8b:c4ff:fea2"), "host <ip>");
        assert_eq!(clean("[2001:db8::1]:80"), "[<ip>]:80");
    }

    #[test]
    fn a_uuid_becomes_a_token() {
        assert_eq!(
            clean("c4d5f145-df3c-0bd7-6a68-0123456789ab: opening"),
            "<uuid>: opening"
        );
        assert_eq!(
            clean("é (C4D5F145-DF3C-0BD7-6A68-0123456789AB)"),
            "é (<uuid>)"
        );
    }

    #[test]
    fn code_paths_times_and_versions_stay() {
        for text in [
            "player/engine.rs:120",
            "crate::fade::run",
            "at 12:30:45",
            "version 1.21.0",
            "deadbeef",
            "x192.168.1.2",
            "c4d5f145-df3c-0bd7-6a68-0123456789abc",
            "c4d5f145-df3c-0bd7-6a68",
        ] {
            assert_eq!(clean(text), text);
        }
    }

    #[test]
    fn a_cut_keeps_whole_characters() {
        let mut text = "aé".repeat(4);
        cut(&mut text, 5);
        assert_eq!(text, "aéa");
        let mut short = "abc".to_owned();
        cut(&mut short, 10);
        assert_eq!(short, "abc");
    }
}
