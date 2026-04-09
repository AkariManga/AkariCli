pub mod table;

use std::collections::HashMap;

use serde::Deserialize;
use serde_json::{Map, Value};

use self::table::{Cell, Table, Trunc};
use crate::util::format_chapter_number;
use crate::{cli::OutputFormat, util::format_date};

#[derive(Debug, Deserialize)]
struct PagedMangaResponse {
    data: PagedMangaData,
}

#[allow(dead_code)]
#[derive(Debug, Deserialize)]
struct PagedMangaData {
    items: Vec<MangaItem>,
    #[serde(rename = "currentPage")]
    current_page: u32,
    #[serde(rename = "pageSize")]
    page_size: u32,
    #[serde(rename = "totalItems")]
    total_items: u32,
    #[serde(rename = "totalPages")]
    total_pages: u32,
}

#[derive(Debug, Deserialize)]
struct MangaResponse {
    data: MangaItem,
}

#[allow(dead_code)]
#[derive(Debug, Deserialize, Clone)]
struct MangaItem {
    #[serde(default)]
    id: Option<String>,
    title: String,
    #[serde(default)]
    status: Option<String>,
    #[serde(rename = "type", default)]
    kind: Option<String>,
    #[serde(default)]
    authors: Vec<String>,
    #[serde(default)]
    genres: Vec<String>,
    #[serde(default)]
    views: Option<u64>,
    #[serde(default)]
    rating: Option<RatingSummary>,
    #[serde(default)]
    description: Option<String>,
    #[serde(rename = "createdAt", default)]
    created_at: Option<String>,
    #[serde(rename = "updatedAt", default)]
    updated_at: Option<String>,
}

#[derive(Debug, Deserialize, Clone)]
struct RatingSummary {
    #[serde(default)]
    average: Option<f64>,
    #[serde(default)]
    total: Option<u64>,
}

#[derive(Debug, Deserialize)]
struct ChapterResponse {
    data: ChapterData,
}

#[derive(Debug, Deserialize)]
struct ChapterData {
    chapters: Vec<ChapterItem>,
    #[serde(default)]
    scanlators: Vec<Scanlator>,
}

#[derive(Debug, Deserialize)]
struct ChapterItem {
    title: String,
    number: f64,
    #[serde(default)]
    pages: Option<u64>,
    #[serde(rename = "scanlatorId", default)]
    scanlator_id: Option<u64>,
    #[serde(rename = "createdAt", default)]
    created_at: Option<String>,
    #[serde(rename = "updatedAt", default)]
    updated_at: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Scanlator {
    id: u64,
    name: String,
}

pub fn render_response(value: &Value, output_format: OutputFormat) -> String {
    match output_format {
        OutputFormat::Json => {
            serde_json::to_string_pretty(value).unwrap_or_else(|_| value.to_string())
        }
        OutputFormat::Table => render_compact_table(value),
    }
}

fn render_compact_table(value: &Value) -> String {
    if let Some(rendered) = render_error_table(value) {
        return rendered;
    }

    if let Some(rendered) = render_paged_manga_list_table(value) {
        return rendered;
    }

    if let Some(rendered) = render_manga_detail_table(value) {
        return rendered;
    }

    if let Some(rendered) = render_chapter_list_table(value) {
        return rendered;
    }

    render_generic_compact_table(value)
}

fn render_error_table(value: &Value) -> Option<String> {
    let object = value.as_object()?;
    if !object.contains_key("error") && !object.contains_key("errors") {
        return None;
    }

    let mut rows = Vec::new();

    for (key, label) in [
        ("title", "Title"),
        ("status", "Status"),
        ("error", "Error"),
        ("message", "Message"),
        ("errors", "Errors"),
    ] {
        if let Some(field_value) = object.get(key) {
            rows.push(vec![
                Cell::new(label),
                Cell::new(format_json_value(field_value)),
            ]);
        }
    }

    if rows.is_empty() {
        return None;
    }

    let mut table = Table::new();
    table.set_headers(vec![Cell::new("Field"), Cell::new("Value")]);
    table.set_column_max_width(0, 18);
    table.set_column_max_width(1, 80);
    for row in rows {
        table.add_row(row);
    }
    Some(table.render())
}

fn render_paged_manga_list_table(value: &Value) -> Option<String> {
    let response: PagedMangaResponse = serde_json::from_value(value.clone()).ok()?;
    let mut table = Table::new();
    table.set_headers(vec![
        Cell::new("Title"),
        Cell::new("Status"),
        Cell::new("Type"),
        Cell::new("Authors"),
        Cell::new("Genres"),
        Cell::new("Views"),
        Cell::new("Updated"),
    ]);
    table.set_column_max_width(0, 40);
    table.set_column_max_width(1, 12);
    table.set_column_max_width(2, 10);
    table.set_column_max_width(3, 24);
    table.set_column_max_width(4, 28);
    table.set_column_max_width(5, 8);
    table.set_column_max_width(6, 19);

    if response.data.items.is_empty() {
        return Some(render_message_table("No results found"));
    }

    for item in response.data.items {
        table.add_separator();
        table.add_row(vec![
            Cell::new(item.title).truncate(Trunc::NewLine),
            Cell::new(item.status.unwrap_or_default()),
            Cell::new(item.kind.unwrap_or_default()),
            Cell::new(join_values(&item.authors)).truncate(Trunc::NewLine),
            Cell::new(join_values(&item.genres)).truncate(Trunc::NewLine),
            Cell::new(
                item.views
                    .map(|value| value.to_string())
                    .unwrap_or_default(),
            ),
            Cell::new(format_date(&item.updated_at.unwrap_or_default())),
        ]);
    }

    Some(table.render())
}

fn render_manga_detail_table(value: &Value) -> Option<String> {
    let response: MangaResponse = serde_json::from_value(value.clone()).ok()?;
    let item = response.data;
    let mut table = Table::new();
    table.set_headers(vec![Cell::new("Field"), Cell::new("Value")]);
    table.set_column_max_width(0, 18);
    table.set_column_max_width(1, 80);

    let rows = vec![
        vec![
            Cell::new("Title"),
            Cell::new(item.title).truncate(Trunc::NewLine),
        ],
        vec![
            Cell::new("Status"),
            Cell::new(item.status.unwrap_or_default()),
        ],
        vec![Cell::new("Type"), Cell::new(item.kind.unwrap_or_default())],
        vec![
            Cell::new("Authors"),
            Cell::new(join_values(&item.authors)).truncate(Trunc::NewLine),
        ],
        vec![
            Cell::new("Genres"),
            Cell::new(join_values(&item.genres)).truncate(Trunc::NewLine),
        ],
        vec![
            Cell::new("Views"),
            Cell::new(
                item.views
                    .map(|value| value.to_string())
                    .unwrap_or_default(),
            ),
        ],
        vec![
            Cell::new("Rating"),
            Cell::new(format_rating(item.rating.as_ref())),
        ],
        vec![
            Cell::new("Updated"),
            Cell::new(format_date(&item.updated_at.unwrap_or_default())),
        ],
    ];

    for row in rows {
        table.add_row(row);
    }

    Some(table.render())
}

fn render_chapter_list_table(value: &Value) -> Option<String> {
    let response: ChapterResponse = serde_json::from_value(value.clone()).ok()?;
    let scanlators: HashMap<u64, String> = response
        .data
        .scanlators
        .into_iter()
        .map(|scanlator| (scanlator.id, scanlator.name))
        .collect();

    let mut table = Table::new();
    table.set_headers(vec![
        Cell::new("Number"),
        Cell::new("Title"),
        Cell::new("Pages"),
        Cell::new("Scanlator"),
        Cell::new("Updated"),
    ]);
    table.set_column_max_width(0, 8);
    table.set_column_max_width(1, 28);
    table.set_column_max_width(2, 6);
    table.set_column_max_width(3, 20);
    table.set_column_max_width(4, 19);

    if response.data.chapters.is_empty() {
        return Some(render_message_table("No chapters found"));
    }

    for chapter in response.data.chapters {
        let scanlator = chapter
            .scanlator_id
            .and_then(|id| scanlators.get(&id).cloned())
            .unwrap_or_default();

        table.add_row(vec![
            Cell::new(format_chapter_number(chapter.number)),
            Cell::new(chapter.title),
            Cell::new(
                chapter
                    .pages
                    .map(|value| value.to_string())
                    .unwrap_or_default(),
            ),
            Cell::new(scanlator),
            Cell::new(format_date(
                &chapter
                    .updated_at
                    .or(chapter.created_at)
                    .unwrap_or_default(),
            )),
        ]);
    }

    Some(table.render())
}

fn render_generic_compact_table(value: &Value) -> String {
    match primary_payload(value) {
        Value::Array(items) => render_array_table(items),
        Value::Object(object) => render_object_table(object),
        other => render_scalar_table(other),
    }
}

fn primary_payload(value: &Value) -> &Value {
    if let Some(data) = value.get("data") {
        if let Value::Object(object) = data {
            if let Some(chapters) = object.get("chapters") {
                if chapters.is_array() {
                    return chapters;
                }
            }
        }

        return data;
    }

    if let Value::Object(object) = value {
        if let Some(chapters) = object.get("chapters") {
            if chapters.is_array() {
                return chapters;
            }
        }
    }

    value
}

fn render_array_table(items: &[Value]) -> String {
    if items.is_empty() {
        return render_message_table("No results found");
    }

    if !items.iter().all(Value::is_object) {
        return render_scalar_list_table(items);
    }

    let first_object = items[0].as_object().expect("checked above");
    let columns = select_list_columns(first_object);

    let mut table = Table::new();
    table.set_headers(
        columns
            .iter()
            .map(|column| Cell::new(humanize_key(column)))
            .collect(),
    );
    apply_list_widths(&mut table, &columns);

    for item in items {
        let object = item.as_object().expect("checked above");
        let row = columns
            .iter()
            .map(|column| Cell::new(format_value(column, object.get(column))))
            .collect();
        table.add_row(row);
    }

    table.render()
}

fn render_object_table(object: &Map<String, Value>) -> String {
    let fields = select_object_fields(object);

    let mut table = Table::new();
    table.set_headers(vec![Cell::new("Field"), Cell::new("Value")]);
    table.set_column_max_width(0, 24);
    table.set_column_max_width(1, 80);

    for field in fields {
        if let Some(value) = object.get(&field) {
            table.add_row(vec![
                Cell::new(humanize_key(&field)),
                Cell::new(format_value(&field, Some(value))),
            ]);
        }
    }

    table.render()
}

fn render_scalar_list_table(items: &[Value]) -> String {
    let mut table = Table::new();
    table.set_headers(vec![Cell::new("Value")]);
    table.set_column_max_width(0, 72);

    for item in items {
        table.add_row(vec![Cell::new(format_scalar(item))]);
    }

    table.render()
}

fn render_scalar_table(value: &Value) -> String {
    let mut table = Table::new();
    table.set_headers(vec![Cell::new("Value")]);
    table.set_column_max_width(0, 72);
    table.add_row(vec![Cell::new(format_scalar(value))]);
    table.render()
}

fn render_message_table(message: &str) -> String {
    let mut table = Table::new();
    table.set_headers(vec![Cell::new("Message")]);
    table.set_column_max_width(0, 72);
    table.add_row(vec![Cell::new(message.to_string())]);
    table.render()
}

fn join_values(values: &[String]) -> String {
    values.join(", ")
}

fn format_rating(rating: Option<&RatingSummary>) -> String {
    let Some(rating) = rating else {
        return String::new();
    };

    let average = rating
        .average
        .map(|value| format!("{value:.1}"))
        .unwrap_or_default();
    let total = rating
        .total
        .map(|value| value.to_string())
        .unwrap_or_default();

    match (average.is_empty(), total.is_empty()) {
        (true, true) => String::new(),
        (false, true) => average,
        (true, false) => total,
        (false, false) => format!("{} / {} | {}", average, 10, total),
    }
}

fn format_json_value(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::Bool(boolean) => boolean.to_string(),
        Value::Number(number) => number.to_string(),
        Value::String(text) => text.clone(),
        _ => serde_json::to_string_pretty(value).unwrap_or_else(|_| value.to_string()),
    }
}

fn select_list_columns(object: &Map<String, Value>) -> Vec<String> {
    if object.contains_key("number") && object.contains_key("pages") {
        return vec!["number", "title", "pages", "createdAt"]
            .into_iter()
            .filter(|field| object.contains_key(*field))
            .map(String::from)
            .collect();
    }

    if object.contains_key("cover")
        || object.contains_key("authors")
        || object.contains_key("genres")
    {
        return vec![
            "title",
            "status",
            "type",
            "authors",
            "genres",
            "views",
            "updatedAt",
        ]
        .into_iter()
        .filter(|field| object.contains_key(*field))
        .map(String::from)
        .collect();
    }

    object
        .iter()
        .filter(|(_, value)| matches!(value, Value::String(_) | Value::Number(_) | Value::Bool(_)))
        .map(|(key, _)| key.clone())
        .take(6)
        .collect()
}

fn select_object_fields(object: &Map<String, Value>) -> Vec<String> {
    if looks_like_manga_detail(object) {
        return vec![
            "id",
            "title",
            "status",
            "type",
            "authors",
            "genres",
            "views",
            "rating",
            "malId",
            "aniId",
            "preferredScanlatorId",
            "createdAt",
            "updatedAt",
        ]
        .into_iter()
        .filter(|field| object.contains_key(*field))
        .map(String::from)
        .collect();
    }

    if looks_like_chapter_detail(object) {
        return vec![
            "mangaTitle",
            "title",
            "number",
            "pages",
            "scanlatorId",
            "createdAt",
            "updatedAt",
        ]
        .into_iter()
        .filter(|field| object.contains_key(*field))
        .map(String::from)
        .collect();
    }

    let mut fields: Vec<String> = vec!["title", "status", "type", "views", "rating"]
        .into_iter()
        .filter(|field| object.contains_key(*field))
        .map(String::from)
        .collect();

    for (key, value) in object {
        if fields.len() >= 8 {
            break;
        }

        if fields.iter().any(|existing| existing == key) {
            continue;
        }

        if matches!(
            value,
            Value::String(_) | Value::Number(_) | Value::Bool(_) | Value::Null
        ) || key == "errors"
        {
            fields.push(key.clone());
        }
    }

    if fields.is_empty() {
        fields.extend(object.keys().cloned().take(8));
    }

    fields
}

fn looks_like_manga_detail(object: &Map<String, Value>) -> bool {
    object.contains_key("description")
        && object.contains_key("authors")
        && object.contains_key("genres")
}

fn looks_like_chapter_detail(object: &Map<String, Value>) -> bool {
    object.contains_key("mangaTitle") && object.contains_key("images")
}

fn apply_list_widths(table: &mut Table, columns: &[String]) {
    for (index, column) in columns.iter().enumerate() {
        let width = match column.as_str() {
            "title" => 40,
            "status" => 12,
            "type" => 10,
            "authors" => 24,
            "genres" => 28,
            "views" => 8,
            "number" => 8,
            "pages" => 6,
            "createdAt" | "updatedAt" => 19,
            _ => 24,
        };

        table.set_column_max_width(index, width);
        table.set_column_truncation(index, Trunc::End);
    }
}

fn format_value(field: &str, value: Option<&Value>) -> String {
    let Some(value) = value else {
        return String::new();
    };

    match value {
        Value::Null => String::new(),
        Value::Bool(boolean) => boolean.to_string(),
        Value::Number(number) => number.to_string(),
        Value::String(text) => text.clone(),
        Value::Array(items) => {
            if items.is_empty() {
                return String::new();
            }

            if items
                .iter()
                .all(|item| matches!(item, Value::String(_) | Value::Number(_) | Value::Bool(_)))
            {
                items
                    .iter()
                    .map(format_scalar)
                    .collect::<Vec<_>>()
                    .join(", ")
            } else {
                format!("{} item(s)", items.len())
            }
        }
        Value::Object(object) => format_object_value(field, object),
    }
}

fn format_object_value(field: &str, object: &Map<String, Value>) -> String {
    if field == "rating" {
        let average = object
            .get("average")
            .map(format_scalar)
            .unwrap_or_else(|| "n/a".to_string());
        let total = object
            .get("total")
            .map(format_scalar)
            .unwrap_or_else(|| "n/a".to_string());
        return format!("{} / {}", average, total);
    }

    let mut parts = Vec::new();
    for (key, value) in object {
        if key == "distribution" {
            continue;
        }

        parts.push(format!("{}: {}", humanize_key(key), format_scalar(value)));
    }

    if parts.is_empty() {
        format!("{} field(s)", object.len())
    } else {
        parts.join(", ")
    }
}

fn format_scalar(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::Bool(boolean) => boolean.to_string(),
        Value::Number(number) => number.to_string(),
        Value::String(text) => text.clone(),
        Value::Array(items) => format!("{} item(s)", items.len()),
        Value::Object(object) => format!("{} field(s)", object.len()),
    }
}

fn humanize_key(key: &str) -> String {
    let mut humanized = String::new();

    for (index, character) in key.chars().enumerate() {
        if character == '_' || character == '-' {
            humanized.push(' ');
            continue;
        }

        if character.is_uppercase() && index > 0 && !humanized.ends_with(' ') {
            humanized.push(' ');
        }

        humanized.push(character);
    }

    humanized
        .split_whitespace()
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str().to_lowercase()),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_compact_manga_list_table() {
        let payload = serde_json::json!({
            "data": {
                "items": [
                    {
                        "id": "fb780299-932f-46b4-a661-2469dea9970b",
                        "title": "The Rising of the Commoner-Origin Officer: Beat up All the Incompetent Noble Superiors!",
                        "cover": "https://example.invalid/cover.webp",
                        "status": "ongoing",
                        "type": "Manga",
                        "authors": ["Hanane Kosaka", "Obuchi Shun"],
                        "genres": ["Adventure", "Seinen", "Fantasy"],
                        "views": 0,
                        "updatedAt": "2026-04-09T14:25:44.82987+02:00"
                    }
                ],
                "currentPage": 1,
                "pageSize": 20,
                "totalItems": 3534,
                "totalPages": 177
            },
            "result": "Success",
            "status": 200
        });

        let rendered = strip_ansi(&render_response(&payload, OutputFormat::Table));

        assert!(rendered.contains("Title"));
        assert!(rendered.contains("Status"));
        assert!(rendered.contains("Authors"));
        assert!(rendered.contains("Commoner-Origin"));
        assert!(!rendered.contains("Current Page"));
    }

    #[test]
    fn renders_nested_chapter_list_table() {
        let payload = serde_json::json!({
            "data": {
                "scanlators": [{ "id": 1, "name": "Alpha" }],
                "chapters": [
                    {
                        "id": "45ec3bf8-010e-4ecb-afc1-6da9da8baa10",
                        "title": "Chapter 24",
                        "number": 24,
                        "pages": 28,
                        "scanlatorId": 1,
                        "createdAt": "2026-04-09T14:25:44.82987+02:00"
                    }
                ],
                "preferredScanlatorId": null
            },
            "result": "Success",
            "status": 200
        });

        let rendered = strip_ansi(&render_response(&payload, OutputFormat::Table));

        assert!(rendered.contains("Number"));
        assert!(rendered.contains("Pages"));
        assert!(rendered.contains("Chapter 24"));
        assert!(!rendered.contains("scanlators"));
    }

    #[test]
    fn renders_manga_detail_as_key_value_table() {
        let payload = serde_json::json!({
            "data": {
                "id": "fb780299-932f-46b4-a661-2469dea9970b",
                "title": "The Rising of the Commoner-Origin Officer: Beat up All the Incompetent Noble Superiors!",
                "description": "Long description that should not be shown in the compact table.",
                "status": "ongoing",
                "type": "Manga",
                "authors": ["Hanane Kosaka", "Obuchi Shun"],
                "genres": ["Adventure", "Seinen"],
                "views": 0,
                "rating": { "average": 0.0, "total": 0, "distribution": { "1": 0 } },
                "createdAt": "2025-10-23T06:40:33.355547+02:00"
            },
            "result": "Success",
            "status": 200
        });

        let rendered = strip_ansi(&render_response(&payload, OutputFormat::Table));

        assert!(rendered.contains("Title"));
        assert!(rendered.contains("Rating"));
        assert!(!rendered.contains("Description"));
        assert!(!rendered.contains("Long description"));
    }

    fn strip_ansi(input: &str) -> String {
        let mut plain = String::new();
        let mut chars = input.chars();

        while let Some(ch) = chars.next() {
            if ch == '\u{1b}' {
                for next in chars.by_ref() {
                    if next == 'm' {
                        break;
                    }
                }
                continue;
            }

            plain.push(ch);
        }

        plain
    }
}
