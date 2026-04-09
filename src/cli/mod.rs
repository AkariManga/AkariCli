pub mod chapters;

use clap::{Args, ValueEnum};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, ValueEnum)]
pub enum OutputFormat {
    #[default]
    Table,
    Json,
}

/// Pagination arguments shared across all paginated API commands.
#[derive(Args, Default)]
pub struct PaginationArgs {
    /// Page number (1-based)
    #[arg(short = 'p', long)]
    pub page: Option<u32>,

    /// Number of items per page
    #[arg(short = 's', long)]
    pub page_size: Option<u32>,
}

impl PaginationArgs {
    /// Convert to a list of query parameter key-value pairs ready for use with
    /// `fetch_api`. Only parameters that were explicitly provided are included.
    pub fn to_query_params(&self) -> Vec<(String, String)> {
        let mut params = Vec::new();
        if let Some(p) = self.page {
            params.push(("page".to_string(), p.to_string()));
        }
        if let Some(s) = self.page_size {
            params.push(("pageSize".to_string(), s.to_string()));
        }
        params
    }
}
