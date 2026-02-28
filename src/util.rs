use serde_json;

use crate::api;

/// Replace characters that are invalid in file/directory names on Windows or
/// Unix.  The input is trimmed of whitespace at both ends and any trailing
/// underscore inserted solely because the original last character was one of
/// the forbidden characters will be removed, avoiding silly names such as
/// `Foo_` when the actual title was `Foo?`.
///
/// This preserves real underscores the user intentionally included.
pub fn sanitize_name(name: &str) -> String {
    // trim whitespace first so we don't end up with leading/trailing spaces or
    // underscores derived from them.
    let trimmed = name.trim();

    let mut s: String = trimmed
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c => c,
        })
        .collect();

    // If the original last character was invalid we replaced it with `_`.
    // Drop those trailing underscores so "Title?" becomes "Title".
    if let Some(last) = trimmed.chars().last() {
        if "/\\:*?\"<>|".contains(last) {
            while s.ends_with('_') {
                s.pop();
            }
        }
    }

    s
}

/// Parse a chapter specification string into a numeric start/end pair.
///
/// Supports plain numbers and ranges, with optional decimal components:
///
/// * `"5"` -> `(5.0, 5.0)`
/// * `"1-10"` -> `(1.0, 10.0)`
/// * `"5.5"` -> `(5.5, 5.5)`
/// * `"2.1-2.3"` -> `(2.1, 2.3)`
///
/// The returned values are `f64` so that chapters like `5.1` or `25.5` are
/// preserved. An error is returned if parsing fails or the end is less than
/// the start.
pub fn parse_chapter_range(
    s: &str,
) -> Result<(f64, f64), Box<dyn std::error::Error + Send + Sync>> {
    if let Some((a, b)) = s.split_once('-') {
        let start: f64 = a.trim().parse()?;
        let end: f64 = b.trim().parse()?;
        if end < start {
            return Err(format!("Invalid range: end ({end}) is less than start ({start})").into());
        }
        Ok((start, end))
    } else {
        let n: f64 = s.trim().parse()?;
        Ok((n, n))
    }
}

/// Format a chapter number into a string suitable for API endpoints.
///
/// Trailing ".0" is removed, so `5.0` becomes "5" while `5.5` stays "5.5".
pub fn format_chapter_number(n: f64) -> String {
    if n.fract() == 0.0 {
        format!("{}", n as i64)
    } else {
        // Use the default formatter which should preserve necessary precision.
        format!("{}", n)
    }
}


/// Fetch an API endpoint and pretty-print the JSON response to stdout.
///
/// `params` is a list of query parameter key-value pairs appended to the
/// request URL.  Pass an empty slice when no query parameters are needed.
pub async fn fetch_and_print(
    endpoint: &str,
    params: &[(String, String)],
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    match api::fetch_api(endpoint, params).await {
        Ok(json) => {
            let text = serde_json::to_string_pretty(&json)?;
            println!("{}", text);
            Ok(())
        }
        Err(err_json) => {
            let text = serde_json::to_string_pretty(&err_json)?;
            eprintln!("API error:\n{}", text);
            Err(text.into())
        }
    }
}
