//! What a game was launched with: the query of the page's URL in a browser,
//! `--name=value` arguments everywhere else.

/// The value `name` was launched with, if any: `?name=value` in the URL of the
/// page a browser opened the game on, or `--name=value` on the command line
/// elsewhere. A link can then carry what a game needs to start with, such as
/// the server to join.
pub fn launch_parameter(name: &str) -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    {
        let query: String = web_sys::window()?.location().search().ok()?;
        find_in_query(&query, name)
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        find_in_args(std::env::args().skip(1), name)
    }
}

/// The value of `name` in a URL query such as `?a=1&b=2`, percent-decoded.
#[cfg(any(target_arch = "wasm32", test))]
fn find_in_query(query: &str, name: &str) -> Option<String> {
    query
        .trim_start_matches('?')
        .split('&')
        .filter_map(|pair: &str| pair.split_once('='))
        .find(|(key, _): &(&str, &str)| decode(key) == name)
        .map(|(_, value): (&str, &str)| decode(value))
}

/// The value of `name` among arguments such as `--a=1 --b=2`.
#[cfg(any(not(target_arch = "wasm32"), test))]
fn find_in_args(args: impl Iterator<Item = String>, name: &str) -> Option<String> {
    let prefix: String = format!("--{name}=");
    args.filter_map(|arg: String| arg.strip_prefix(&prefix).map(str::to_owned))
        .next()
}

/// Undoes the percent-encoding of a URL query, with `+` for a space.
#[cfg(any(target_arch = "wasm32", test))]
fn decode(text: &str) -> String {
    let bytes: &[u8] = text.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i: usize = 0;
    while i < bytes.len() {
        let hex = |at: usize| -> Option<u8> {
            let digits: &str = text.get(at..at + 2)?;
            u8::from_str_radix(digits, 16).ok()
        };
        let escaped: Option<u8> = if bytes[i] == b'%' { hex(i + 1) } else { None };
        match (escaped, bytes[i]) {
            (Some(byte), _) => {
                out.push(byte);
                i += 3;
            }
            (None, b'+') => {
                out.push(b' ');
                i += 1;
            }
            (None, byte) => {
                out.push(byte);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_query_gives_the_value_asked_for_decoded() {
        let query: &str = "?play=voidstrike&join=192.168.0.12%3A5000&note=a+b";
        assert_eq!(find_in_query(query, "join").as_deref(), Some("192.168.0.12:5000"));
        assert_eq!(find_in_query(query, "play").as_deref(), Some("voidstrike"));
        assert_eq!(find_in_query(query, "note").as_deref(), Some("a b"));
        assert_eq!(find_in_query(query, "cert"), None);
        assert_eq!(find_in_query("", "join"), None);
    }

    #[test]
    fn a_broken_escape_is_kept_as_typed() {
        assert_eq!(find_in_query("?x=100%", "x").as_deref(), Some("100%"));
        assert_eq!(find_in_query("?x=%zz1", "x").as_deref(), Some("%zz1"));
    }

    #[test]
    fn arguments_give_the_value_asked_for() {
        let args: std::array::IntoIter<String, 3> = ["--join=10.0.0.2:5000", "--fast", "--cert=ab"]
            .map(String::from)
            .into_iter();
        assert_eq!(find_in_args(args.clone(), "join").as_deref(), Some("10.0.0.2:5000"));
        assert_eq!(find_in_args(args.clone(), "cert").as_deref(), Some("ab"));
        assert_eq!(find_in_args(args, "fast"), None);
    }
}
