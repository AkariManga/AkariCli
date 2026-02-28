use std::path::PathBuf;

use clap::{Parser, Subcommand};
use futures::future::try_join_all;

use crate::{api, cli, util};

#[derive(Parser)]
pub struct ChaptersArgs {
    #[command(flatten)]
    pub pagination: cli::PaginationArgs,

    #[command(subcommand)]
    pub action: Option<ChaptersAction>,
}

#[derive(Subcommand)]
pub enum ChaptersAction {
    /// Download one or more chapters (e.g. `download 5` or `download 1-10`)
    Download(DownloadArgs),
}

#[derive(Parser)]
pub struct DownloadArgs {
    /// Chapter number or range (e.g. `5`, `5.1`, or `1-10`, `2.5-3.0`)
    ///
    /// Decimal values are supported and preserved when constructing API
    /// endpoints (so `5.0` becomes `5` while `5.1` is requested as `5.1`).
    pub number: String,
}

pub async fn download_chapters(
    manga_id: &str,
    number_str: &str,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let (start, end) = util::parse_chapter_range(number_str)?;
    let is_range = end > start;

    // Collect chapter numbers to download as strings formatted for use in URLs.
    let chapter_numbers: Vec<String> = if is_range {
        // Fetch chapter listing to find which numbers actually exist in the range.
        let endpoint = format!("/manga/{}/chapters", manga_id);
        let data = api::fetch_api(&endpoint, &[])
            .await
            .map_err(|e| serde_json::to_string_pretty(&e).unwrap_or_else(|_| e.to_string()))?;

        let chapters = data["data"]
            .as_array()
            .ok_or("chapters response missing `data` array")?;

        chapters
            .iter()
            .filter_map(|c| c["number"].as_f64())
            .filter(|&n| n >= start && n <= end)
            .map(util::format_chapter_number)
            .collect()
    } else {
        vec![util::format_chapter_number(start)]
    };

    if chapter_numbers.is_empty() {
        eprintln!("No chapters found in the given range.");
        return Ok(());
    }

    // Fetch each chapter concurrently and collect image URLs.
    let manga_id_owned = manga_id.to_string();
    let chapter_futures: Vec<_> = chapter_numbers
        .iter()
        .cloned()
        .map(|n| {
            let mid = manga_id_owned.clone();
            async move {
                let endpoint = format!("/manga/{}/{}", mid, n);
                let data = api::fetch_api(&endpoint, &[]).await.map_err(|e| {
                    serde_json::to_string_pretty(&e).unwrap_or_else(|_| e.to_string())
                })?;
                let chapter_data = &data["data"];

                let manga_title = chapter_data["mangaTitle"]
                    .as_str()
                    .unwrap_or("Unknown")
                    .to_string();
                let chapter_title = chapter_data["title"]
                    .as_str()
                    .map(|t| t.to_string())
                    .unwrap_or_else(|| format!("Chapter {}", n));
                let images: Vec<String> = chapter_data["images"]
                    .as_array()
                    .ok_or("chapter response missing `images` array")?
                    .iter()
                    .filter_map(|v| v.as_str().map(|s| s.to_string()))
                    .collect();

                Ok::<(String, String, Vec<String>), Box<dyn std::error::Error + Send + Sync>>((
                    manga_title,
                    chapter_title,
                    images,
                ))
            }
        })
        .collect();

    let chapter_results = try_join_all(chapter_futures).await?;

    // Download each chapter's images into {cwd}/{manga_title}/{chapter_title}/
    let cwd = std::env::current_dir()?;
    for (manga_title, chapter_title, images) in chapter_results {
        let dest: PathBuf = cwd
            .join(util::sanitize_name(&manga_title))
            .join(util::sanitize_name(&chapter_title));

        println!(
            "Downloading {} image(s) -> {}",
            images.len(),
            dest.display()
        );
        api::download_files(&images, 10, &dest).await?;
        println!("Done: {}", dest.display());
    }

    Ok(())
}
