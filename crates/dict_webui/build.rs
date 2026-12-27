use std::env;
use std::fs;
use std::path::Path;

fn main() {
    let config = if env::var("PROFILE").as_deref() == Ok("release") {
        "config.toml"
    } else {
        "config.example.toml"
    };
    println!("cargo:rerun-if-changed={config}");
    println!("cargo:rerun-if-env-changed=DICT_API_BASE_URL");

    let api_base_url = if let Ok(from_env) = env::var("DICT_API_BASE_URL") {
        from_env
    } else if Path::new(config)
        .try_exists()
        .expect("cannot check API config")
    {
        read_api_base_url(config)
    } else {
        String::new()
    };

    if api_base_url.contains('\n') || api_base_url.contains('\r') {
        panic!("api_base_url must not contain newlines");
    }

    println!("cargo:rustc-env=DICT_API_BASE_URL={}", api_base_url.trim());
}

fn read_api_base_url(path: &str) -> String {
    let content = fs::read_to_string(path).unwrap_or_else(|e| panic!("failed to read {path}: {e}"));

    for (line_no, raw_line) in content.lines().enumerate() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, rest)) = line.split_once('=') else {
            continue;
        };
        if key.trim() != "api_base_url" {
            continue;
        }
        let val = strip_inline_comment(rest.trim());
        if let Some(unquoted) = val
            .strip_prefix('"')
            .and_then(|s| s.strip_suffix('"'))
            .or_else(|| val.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')))
        {
            return unquoted.trim().to_string();
        }
        panic!(
            "{path}:{}: api_base_url must be a quoted TOML string (got: {val})",
            line_no + 1
        );
    }

    panic!("{path}: missing required key `api_base_url`");
}

fn strip_inline_comment(s: &str) -> &str {
    let mut quote: Option<char> = None;
    for (i, ch) in s.char_indices() {
        match (quote, ch) {
            (None, '"' | '\'') => quote = Some(ch),
            (Some(q), c) if c == q => quote = None,
            (None, '#') => return s[..i].trim(),
            _ => {}
        }
    }
    s.trim()
}
