use anyhow::Result;
use clap::{Parser, Subcommand};

mod api;
mod cli;
mod print;
mod util;

fn get_styles() -> clap::builder::Styles {
    clap::builder::Styles::styled()
        .usage(anstyle::Style::new().bold().underline())
        .header(anstyle::Style::new().bold().underline())
        .literal(
            anstyle::Style::new()
                .fg_color(Some(anstyle::Color::Ansi(anstyle::AnsiColor::BrightGreen))),
        )
        .invalid(
            anstyle::Style::new()
                .bold()
                .fg_color(Some(anstyle::Color::Ansi(anstyle::AnsiColor::Red))),
        )
        .error(
            anstyle::Style::new()
                .bold()
                .fg_color(Some(anstyle::Color::Ansi(anstyle::AnsiColor::Red))),
        )
        .valid(
            anstyle::Style::new()
                .bold()
                .underline()
                .fg_color(Some(anstyle::Color::Ansi(anstyle::AnsiColor::Green))),
        )
        .placeholder(
            anstyle::Style::new().fg_color(Some(anstyle::Color::Ansi(anstyle::AnsiColor::White))),
        )
}

#[derive(Parser)]
#[command(name = "akari", about = "Communicate with Akari API", styles = get_styles())]
struct Cli {
    /// Output format for fetched data.
    #[arg(short = 'o', long = "output-format", value_enum, default_value_t = cli::OutputFormat::Table)]
    output_format: cli::OutputFormat,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Operations on manga collection
    Manga(MangaArgs),
}

/// Arguments for the `manga` command. We support either a positional ID or the
/// `list` subcommand, but the two cannot be combined.
#[derive(Parser)]
struct MangaArgs {
    /// ID of the manga to fetch. When specified, the `list` subcommand is not
    /// allowed.
    #[arg(value_name = "ID")]
    id: Option<String>,

    #[command(subcommand)]
    action: Option<MangaAction>,
}

#[derive(clap::Args)]
struct ListArgs {
    #[command(flatten)]
    pagination: cli::PaginationArgs,
}

#[derive(clap::Args)]
struct SearchArgs {
    /// Search query string
    query: String,

    #[command(flatten)]
    pagination: cli::PaginationArgs,
}

#[derive(Subcommand)]
enum MangaAction {
    /// List all manga
    List(ListArgs),
    /// Search manga by title
    Search(SearchArgs),
    /// Operations on chapters
    Chapters(cli::chapters::ChaptersArgs),
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let cli = Cli::parse();

    match &cli.command {
        Commands::Manga(args) => match (&args.action, args.id.as_deref()) {
            (Some(MangaAction::List(list_args)), _) => {
                let params = list_args.pagination.to_query_params();
                util::fetch_and_print("/manga/list", &params, cli.output_format).await?;
            }
            (Some(MangaAction::Search(search_args)), _) => {
                let mut params = search_args.pagination.to_query_params();
                params.push(("query".to_string(), search_args.query.clone()));
                params.push(("sortBy".to_string(), "search".to_string()));
                util::fetch_and_print("/manga/list", &params, cli.output_format).await?;
            }
            (Some(MangaAction::Chapters(ch_args)), Some(id)) => match &ch_args.action {
                Some(cli::chapters::ChaptersAction::Download(dl_args)) => {
                    cli::chapters::download_chapters(id, &dl_args.number).await?;
                }
                None => {
                    let endpoint = format!("/manga/{}/chapters", id);
                    util::fetch_and_print(&endpoint, &[], cli.output_format).await?;
                }
            },
            (Some(MangaAction::Chapters(_)), None) => {
                eprintln!("Error: a manga ID is required before 'chapters'");
                std::process::exit(1);
            }
            (None, Some(id)) => {
                let endpoint = format!("/manga/{}", id);
                util::fetch_and_print(&endpoint, &[], cli.output_format).await?;
            }
            (None, None) => {
                eprintln!("Error: either an ID or the 'list' subcommand must be provided");
                std::process::exit(1);
            }
        },
    }

    Ok(())
}
