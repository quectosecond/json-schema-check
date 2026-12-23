//! JSON Pointer (RFC 6901): building pointers for error locations and
//! following them for `$ref` fragments. smalti-json has neither
//! (FINDINGS.md, "JSON Pointer").

use smalti_json::Value;

/// Appends `/` and the escaped `token` to `out`.
pub fn push_token(out: &mut String, token: &str) {
    out.push('/');
    for c in token.chars() {
        match c {
            '~' => out.push_str("~0"),
            '/' => out.push_str("~1"),
            c => out.push(c),
        }
    }
}

/// Splits a pointer into its unescaped tokens; `None` if it is not one
/// (non-empty and not starting with `/`, or a `~` not followed by 0 or 1).
pub fn parse(pointer: &str) -> Option<Vec<String>> {
    if pointer.is_empty() {
        return Some(Vec::new());
    }
    let rest = pointer.strip_prefix('/')?;
    rest.split('/')
        .map(|t| {
            let mut out = String::with_capacity(t.len());
            let mut chars = t.chars();
            while let Some(c) = chars.next() {
                if c == '~' {
                    match chars.next() {
                        Some('0') => out.push('~'),
                        Some('1') => out.push('/'),
                        _ => return None,
                    }
                } else {
                    out.push(c);
                }
            }
            Some(out)
        })
        .collect()
}

/// Follows unescaped `tokens` from `v`; a missing value if any step fails.
/// An array index must be digits without a leading zero (RFC 6901).
pub fn follow<'a>(mut v: Value<'a>, tokens: &[String]) -> Value<'a> {
    for t in tokens {
        v = if v.is_array() {
            let ok = !t.is_empty()
                && t.bytes().all(|b| b.is_ascii_digit())
                && (t == "0" || !t.starts_with('0'));
            match t.parse::<usize>() {
                Ok(i) if ok => v.at(i),
                _ => v.at(usize::MAX),
            }
        } else {
            // `get` on a non-object is missing, as wanted.
            v.get(t)
        };
    }
    v
}

/// Renders a list of tokens as a pointer.
pub fn render<S: AsRef<str>>(tokens: &[S]) -> String {
    let mut s = String::new();
    for t in tokens {
        push_token(&mut s, t.as_ref());
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let toks = parse("/a~1b/~0c/0").unwrap();
        assert_eq!(toks, ["a/b", "~c", "0"]);
        assert_eq!(render(&toks), "/a~1b/~0c/0");
        assert!(parse("a").is_none());
        assert!(parse("/~2").is_none());
    }

    #[test]
    fn follows() {
        let doc = smalti_json::parse_str(r#"{"a/b":[1,{"~":true}],"":2}"#).unwrap();
        let r = doc.root();
        assert_eq!(follow(r, &parse("/a~1b/0").unwrap()).as_u64(), Some(1));
        assert_eq!(
            follow(r, &parse("/a~1b/1/~0").unwrap()).as_bool(),
            Some(true)
        );
        assert_eq!(follow(r, &parse("/").unwrap()).as_u64(), Some(2));
        assert!(!follow(r, &parse("/a~1b/01").unwrap()).exists());
        assert!(!follow(r, &parse("/a~1b/-").unwrap()).exists());
    }
}
