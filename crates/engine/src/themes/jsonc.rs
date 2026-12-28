//! JSON as people write it by hand, with comments and a comma after the
//! last thing.

/// The parts of such a text: what is in quotes, comments, and the rest one
/// byte at a time.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Text,
    Comment,
    Other(u8),
}

/// Where the part that begins at `at` ends.
fn part(text: &[u8], at: usize) -> (Part, usize) {
    let rest = &text[at..];
    if rest[0] == b'"' {
        let mut end = 1;
        while end < rest.len() && rest[end] != b'"' {
            end += if rest[end] == b'\\' { 2 } else { 1 };
        }
        return (Part::Text, at + (end + 1).min(rest.len()));
    }
    if rest.starts_with(b"//") {
        let end = rest.iter().position(|&b| b == b'\n');
        return (Part::Comment, at + end.unwrap_or(rest.len()));
    }
    if rest.starts_with(b"/*") {
        let end = rest[2..].windows(2).position(|two| two == b"*/");
        return (Part::Comment, at + end.map_or(rest.len(), |end| end + 4));
    }
    (Part::Other(rest[0]), at + 1)
}

/// Spaces where a comment or a comma too many was, so that every line stays
/// where it is.
pub fn plain(text: &str) -> String {
    let mut out = text.as_bytes().to_vec();
    let mut comma = None;
    let mut at = 0;
    while at < text.len() {
        let (what, end) = part(text.as_bytes(), at);
        match what {
            Part::Comment => {
                for byte in &mut out[at..end] {
                    if *byte != b'\n' {
                        *byte = b' ';
                    }
                }
            }
            // Two in a row are a mistake, to be named where it is.
            Part::Other(b',') => comma = comma.is_none().then_some(at),
            Part::Other(b'}' | b']') => {
                if let Some(comma) = comma.take() {
                    out[comma] = b' ';
                }
            }
            Part::Other(byte) if byte.is_ascii_whitespace() => {}
            _ => comma = None,
        }
        at = end;
    }
    String::from_utf8(out).expect("whole letters became spaces")
}

/// `text`, an object, with its `"name"` another one, or with one if it has
/// none. `None` if there is no telling where it goes.
pub fn with_name(text: &str, name: &str) -> Option<String> {
    let name = serde_json::to_string(name).ok()?;
    let bytes = text.as_bytes();
    let (mut depth, mut at) = (0_usize, 0);
    let mut start = None;
    // The last text in quotes at the top, and whether a colon followed.
    let (mut key, mut colon) = (None, false);
    while at < bytes.len() {
        let (what, end) = part(bytes, at);
        match what {
            Part::Text if depth == 1 => {
                if colon {
                    if key == Some("\"name\"") {
                        return Some(format!("{}{name}{}", &text[..at], &text[end..]));
                    }
                    (key, colon) = (None, false);
                } else {
                    key = text.get(at..end);
                }
            }
            Part::Other(b'{' | b'[') => {
                if depth == 0 {
                    start = Some(end);
                }
                depth += 1;
                (key, colon) = (None, false);
            }
            Part::Other(b'}' | b']') => depth = depth.saturating_sub(1),
            Part::Other(b':') if depth == 1 => colon = true,
            Part::Other(b',') if depth == 1 => (key, colon) = (None, false),
            _ => {}
        }
        at = end;
    }
    let start = start?;
    Some(format!(
        "{}\n\t\"name\": {name},{}",
        &text[..start],
        &text[start..]
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comments_and_commas_too_many_are_gone_and_lines_stay() {
        let text =
            "{ // ünder\n\t\"a\": \"// no, \\\" /* no */,}\", /* a\n b */\n\t\"b\": [1, 2,],\n}";
        let out = plain(text);
        assert_eq!(out.lines().count(), text.lines().count());
        let value: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(value["a"], "// no, \" /* no */,}");
        assert_eq!(value["b"], serde_json::json!([1, 2]));
    }

    #[test]
    fn a_text_that_ends_anywhere_is_read_to_its_end() {
        let text = "{ \"a\\\\\": \"b\\\"\", /* c */ // d\n , ] é";
        for end in (0..=text.len()).filter(|&end| text.is_char_boundary(end)) {
            let _ = plain(&text[..end]);
            let _ = with_name(&text[..end], "x");
        }
    }

    #[test]
    fn only_the_name_changes() {
        let text = "{\n // mine\n \"dark\": { \"name\": \"no\" },\n \"name\" : \"Old\", // here\n}";
        assert_eq!(
            with_name(text, "N\"ew").unwrap(),
            text.replace("\"Old\"", "\"N\\\"ew\"")
        );
        assert_eq!(
            with_name("{ \"dark\": {} }", "New").unwrap(),
            "{\n\t\"name\": \"New\", \"dark\": {} }"
        );
        assert_eq!(with_name("nothing", "New"), None);
    }
}
