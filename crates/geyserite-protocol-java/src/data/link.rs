//! Whether a text is a link for Java
//!
//! No Java counterpart: `new java.net.URI(text)` decides this there, which is part of the JDK and not of Geyser. This is
//! written from the documentation of that class (Javadoc of Java 25), RFC 2396 and RFC 2732, and no source of a JDK was
//! read for it. What these leave open is what Java 25 answered when it was asked: `bun run oracle links` in
//! `tools/java-oracle` compares both with chosen and random texts.
//!
//! ```text
//! [scheme:][//authority][path][?query][#fragment]
//! scheme:opaque[#fragment]
//! ```

/// If `new java.net.URI(text)` of Java accepts the text
pub(super) fn is_link(text: &str) -> bool {
    let (address, fragment) = split(text, '#');
    if !fragment.is_none_or(|it| is_legal(it, Brackets::Allowed)) {
        return false;
    }
    let hierarchical = match address.find([':', '/', '?']) {
        Some(end) if address[end..].starts_with(':') => {
            let rest = &address[end + 1..];
            if !is_scheme(&address[..end]) {
                return false;
            }
            if !rest.starts_with('/') {
                // Opaque: a question mark is nothing special in it
                return !rest.is_empty() && is_legal(rest, Brackets::Allowed);
            }
            rest
        }
        _ => address,
    };
    let (place, query) = split(hierarchical, '?');
    if !query.is_none_or(|it| is_legal(it, Brackets::Allowed)) {
        return false;
    }
    let Some(place) = place.strip_prefix("//") else { return is_legal(place, Brackets::Refused) };
    let (authority, path) = place.split_at(place.find('/').unwrap_or(place.len()));
    if authority.is_empty() {
        // Java allows to leave it out, but not at the end of the text
        return !(path.is_empty() && query.is_none() && fragment.is_none()) && is_legal(path, Brackets::Refused);
    }
    // Every other server is a legal name of a registry, too
    (is_legal(authority, Brackets::Refused) || is_ipv6_server(authority)) && is_legal(path, Brackets::Refused)
}

/// What is before the first separator, and what is after it if there is one
fn split(text: &str, separator: char) -> (&str, Option<&str>) {
    text.split_once(separator).map_or((text, None), |(before, after)| (before, Some(after)))
}

fn is_scheme(text: &str) -> bool {
    text.starts_with(|it: char| it.is_ascii_alphabetic())
        && text.bytes().all(|it| it.is_ascii_alphanumeric() || b"+-.".contains(&it))
}

/// `[` and `]` are only for IPv6 addresses, but RFC 2732 made them legal in what isn't parsed any further
#[derive(Clone, Copy, PartialEq)]
enum Brackets {
    Allowed,
    Refused,
}

/// If there are only legal characters and complete escapes in it. Its caller has split it at the separators already,
/// so those that are left stand for themselves.
fn is_legal(text: &str, brackets: Brackets) -> bool {
    let mut rest = text.chars();
    while let Some(next) = rest.next() {
        let legal = match next {
            '%' => (0..2).all(|_| rest.next().is_some_and(|it| it.is_ascii_hexdigit())),
            '[' | ']' => brackets == Brackets::Allowed,
            // The first separates the fragment, and another one isn't legal
            '#' => false,
            '"' | '<' | '>' | '\\' | '^' | '`' | '{' | '|' | '}' => false,
            // The rest of ASCII is legal, and so is what Java calls "other". Outside of ASCII, the space characters of
            // Java are the white space of Rust.
            _ => !next.is_control() && !next.is_whitespace(),
        };
        if !legal {
            return false;
        }
    }
    true
}

/// `[user@][address][:port]`, where the address is in brackets
fn is_ipv6_server(authority: &str) -> bool {
    let (user, server) = authority.split_once('@').unwrap_or(("", authority));
    let Some((address, port)) = server.strip_prefix('[').and_then(|it| it.split_once(']')) else { return false };
    let (address, scope) = split(address, '%');
    is_legal(user, Brackets::Refused)
        && is_ipv6(address)
        && scope.is_none_or(is_scope)
        && (port.is_empty() || port.strip_prefix(':').is_some_and(is_port))
}

/// The name or number of a network interface
fn is_scope(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|it| it.is_ascii_alphanumeric() || it == b'_' || it == b'.')
}

/// It may be empty, and may be more than a port can be, but Java keeps it as an `int`
fn is_port(text: &str) -> bool {
    text.is_empty() || is_number(text) && text.parse::<i32>().is_ok()
}

fn is_ipv6(address: &str) -> bool {
    match address.split_once("::") {
        // It stands for at least one group
        Some((before, after)) => {
            let before = if before.is_empty() { Some(0) } else { count_groups(before, false) };
            let after = if after.is_empty() { Some(0) } else { count_groups(after, true) };
            before.zip(after).is_some_and(|(before, after)| before + after < 8)
        }
        None => count_groups(address, true) == Some(8),
    }
}

/// How many groups of 16 bits these are. The last two can be an IPv4 address if nothing comes after them.
fn count_groups(text: &str, is_end: bool) -> Option<usize> {
    let (groups, last) = text.rsplit_once(':').map_or((None, text), |(groups, last)| (Some(groups), last));
    let last = match last {
        _ if is_group(last) => 1,
        _ if is_end && is_ipv4(last) => 2,
        _ => return None,
    };
    let Some(groups) = groups else { return Some(last) };
    groups.split(':').all(is_group).then(|| groups.split(':').count() + last)
}

fn is_group(text: &str) -> bool {
    (1..=4).contains(&text.len()) && text.bytes().all(|it| it.is_ascii_hexdigit())
}

/// Each number may have any number of leading zeros
fn is_ipv4(text: &str) -> bool {
    text.split('.').count() == 4 && text.split('.').all(|it| is_number(it) && it.parse::<u8>().is_ok())
}

fn is_number(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|it| it.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `tools/java-oracle` writes the file with the answers of Java 25: `+` or `-`, and the text as JSON. `JAVA_LINKS`
    /// names another file to check instead.
    #[test]
    fn a_link_is_what_java_accepts() {
        let path = std::env::var("JAVA_LINKS")
            .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/java_links.txt").into());
        let answers = std::fs::read_to_string(path).unwrap();
        let mut accepted = 0;
        let mut different = Vec::new();
        for line in answers.lines() {
            let (answer, text) = line.split_at(1);
            let text: String = serde_json::from_str(text).unwrap();
            assert!(answer == "+" || answer == "-", "{line}");
            accepted += usize::from(answer == "+");
            if is_link(&text) != (answer == "+") {
                different.push(line);
            }
        }
        let all = answers.lines().count();
        println!("{all} texts, Java accepts {accepted}, {} differ", different.len());
        assert!(accepted > 100 && all - accepted > 100, "{accepted} of {all}");
        assert!(
            different.is_empty(),
            "{} of {all} differ:\n{}",
            different.len(),
            different[..different.len().min(40)].join("\n")
        );
    }

    #[test]
    fn a_long_text_is_no_problem() {
        let long = |part: &str| part.repeat(1_000_000);
        assert!(is_link(&long("a")));
        assert!(is_link(&long("/")));
        assert!(is_link(&long("%41")));
        assert!(is_link(&format!("//[::1]:{}1", long("0"))));
        assert!(!is_link(&format!("//[::{}1]", long("1:"))));
        assert!(!is_link(&format!("{} ", long("a"))));
    }
}
