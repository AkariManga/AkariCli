use crate::{api, cli::OutputFormat, print};

/// Replace characters that are invalid in file/directory names on Windows or
/// Unix.  The input is trimmed of whitespace at both ends and any trailing
/// underscore inserted solely because the original last character was one of
/// the forbidden characters will be removed, avoiding silly names such as
/// `Foo_` when the actual title was `Foo?`.
///
/// This preserves real underscores the user intentionally included.
///
/// ```
/// use akari_cli::util::sanitize_name;
/// assert_eq!(sanitize_name("  Foo/Bar?  "), "Foo_Bar");
/// assert_eq!(sanitize_name("Chapter: 1"), "Chapter_ 1");
/// assert_eq!(sanitize_name("Volume*2"), "Volume_2");
/// assert_eq!(sanitize_name("Valid_Name"), "Valid_Name");
/// assert_eq!(sanitize_name("Trailing?"), "Trailing");
/// ```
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
///
/// ```
/// use akari_cli::util::parse_chapter_range;
///
/// assert_eq!(parse_chapter_range("5").unwrap(), (5.0, 5.0));
/// assert_eq!(parse_chapter_range("1-10").unwrap(), (1.0, 10.0));
/// assert_eq!(parse_chapter_range("5.5").unwrap(), (5.5, 5.5));
/// assert_eq!(parse_chapter_range("2.1-2.3").unwrap(), (2.1, 2.3));
/// assert!(parse_chapter_range("10-1").is_err());
/// assert!(parse_chapter_range("abc").is_err());
/// ```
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
    output_format: OutputFormat,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    match api::fetch_api(endpoint, params).await {
        Ok(json) => {
            let text = print::render_response(&json, output_format);
            println!("{}", text);
            Ok(())
        }
        Err(err_json) => {
            let text = print::render_response(&err_json, output_format);
            eprintln!("API error:\n{}", text);
            Err(text.into())
        }
    }
}

/// Format a date string from the API into a more human-readable form.
///
/// ```
/// use akari_cli::util::format_date;
///
/// assert_eq!(format_date("2024-01-01T12:34:56.789Z"), "2024-01-01 12:34:56");
/// assert_eq!(format_date("2024-01-01T12:34:56Z"), "2024-01-01 12:34:56");
/// assert_eq!(format_date("2024-01-01"), "2024-01-01");
/// ```
pub fn format_date(date_str: &str) -> String {
    let mut parts = date_str.split('T');
    let date_part = parts.next().unwrap_or("");
    let time_part = parts
        .next()
        .unwrap_or("")
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end_matches("Z");

    if !date_part.is_empty() && !time_part.is_empty() {
        format!("{} {}", date_part, time_part)
    } else {
        date_str.to_string()
    }
}
