use reqwest::Client;
use serde_json::Value;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use anyhow::Result;
use futures::future::try_join_all;
use std::path::Path;
use tokio::{fs, sync::Semaphore, time::sleep};

const BASE_URL: &str = "https://api.akarimanga.dpdns.org/v2";
const MAX_RETRIES: usize = 5;
const INITIAL_DELAY: f64 = 1.0;

// Fixed-window rate limiter: 20 requests per 5-second window, queue of 10.
const PERMIT_LIMIT: usize = 20;
const QUEUE_LIMIT: usize = 10;
const WINDOW_SECS: u64 = 5;

struct FixedWindowLimiter {
    /// Permits available in the current window.
    window_sem: Arc<Semaphore>,
    /// Slots available in the overflow queue.
    queue_sem: Arc<Semaphore>,
}

impl FixedWindowLimiter {
    fn new() -> Self {
        let window_sem = Arc::new(Semaphore::new(PERMIT_LIMIT));
        let queue_sem = Arc::new(Semaphore::new(QUEUE_LIMIT));

        // Background task: refill the window every WINDOW_SECS seconds.
        let ws = window_sem.clone();
        tokio::spawn(async move {
            loop {
                sleep(Duration::from_secs(WINDOW_SECS)).await;
                let used = PERMIT_LIMIT - ws.available_permits();
                if used > 0 {
                    ws.add_permits(used);
                }
            }
        });

        Self {
            window_sem,
            queue_sem,
        }
    }

    async fn acquire(&self) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        // Fast path: a window slot is available right now.
        if let Ok(permit) = self.window_sem.try_acquire() {
            permit.forget();
            return Ok(());
        }

        // Slow path: window is full — try to join the queue.
        let _queue_permit = self
            .queue_sem
            .try_acquire()
            .map_err(|_| "rate limit queue full")?;

        // Block until the next window reset frees a slot.
        let permit = self
            .window_sem
            .acquire()
            .await
            .map_err(|_| "rate limiter closed")?;
        permit.forget();

        Ok(()) // _queue_permit drops here, freeing one queue slot
    }
}

static RATE_LIMITER: OnceLock<FixedWindowLimiter> = OnceLock::new();

fn get_rate_limiter() -> &'static FixedWindowLimiter {
    RATE_LIMITER.get_or_init(FixedWindowLimiter::new)
}

pub async fn fetch_api(endpoint: &str, params: &[(String, String)]) -> Result<Value, Value> {
    get_rate_limiter()
        .acquire()
        .await
        .map_err(|e| serde_json::json!({"error": e.to_string()}))?;

    // user agent includes the package version from Cargo.toml
    const USER_AGENT: &str = concat!("AkariCli/", env!("CARGO_PKG_VERSION"));
    let client = Client::builder()
        .default_headers({
            let mut headers = reqwest::header::HeaderMap::new();
            headers.insert(reqwest::header::USER_AGENT, USER_AGENT.parse().unwrap());
            headers
        })
        .build()
        .map_err(|e| serde_json::json!({"error": e.to_string()}))?;

    // Only retry when rate limited (429). Any other status returns the body as error JSON.
    let mut retry_count = 0;
    let mut delay = INITIAL_DELAY;
    // Build query string once, outside the retry loop.
    let query_string: String = params
        .iter()
        .enumerate()
        .map(|(i, (k, v))| {
            format!(
                "{}{}={}",
                if i == 0 { "?" } else { "&" },
                k,
                v
            )
        })
        .collect();

    loop {
        let url = format!("{}{}{}", BASE_URL, endpoint, query_string);
        let response = client
            .get(&url)
            .send()
            .await
            .map_err(|e| serde_json::json!({"error": e.to_string()}))?;
        let status = response.status();

        if status == 429 {
            if retry_count >= MAX_RETRIES {
                let err_json: Value = response
                    .json()
                    .await
                    .unwrap_or_else(|_| serde_json::json!({"error": "429 after retries"}));
                return Err(err_json);
            }
            retry_count += 1;
            let retry_after = response
                .headers()
                .get("retry-after")
                .and_then(|h| h.to_str().ok())
                .and_then(|s| s.parse::<f64>().ok())
                .unwrap_or(delay);
            sleep(Duration::from_secs_f64(retry_after)).await;
            delay *= 2.0;
            continue;
        }

        if !status.is_success() {
            let err_json: Value = response
                .json()
                .await
                .unwrap_or_else(|_| serde_json::json!({"error": format!("HTTP error {}", status)}));
            return Err(err_json);
        }

        let json: Value = response
            .json()
            .await
            .map_err(|e| serde_json::json!({"error": e.to_string()}))?;
        return Ok(json);
    }
}

/// Download a list of files concurrently in batches.
///
/// * `urls` - slice of strings containing the full URLs to fetch.
/// * `batch_size` - maximum number of simultaneous downloads.
/// * `destination` - directory path where files will be saved.  If it does not
///   exist it will be created.
///
/// The file name is derived from the last segment of the URL path; if that
/// segment is empty the file will be named "file".  Any errored download
/// causes the whole operation to fail, returning the first encountered error.
pub async fn download_files(urls: &[String], batch_size: usize, destination: &Path) -> Result<()> {
    if batch_size == 0 {
        return Err(anyhow::anyhow!("batch_size must be >= 1"));
    }

    // ensure output directory exists
    fs::create_dir_all(destination).await?;

    let client = Client::builder().build()?;
    let semaphore = Arc::new(Semaphore::new(batch_size));

    // build a vector of futures that are limited by the semaphore
    let tasks: Vec<_> = urls
        .iter()
        .map(|url| {
            let client = client.clone();
            let sem = semaphore.clone();
            let dest = destination.to_path_buf();
            let url = url.clone();

            async move {
                // acquire permit before starting the download
                let _permit = sem.acquire_owned().await;
                let response = client.get(&url).send().await?;
                let bytes = response.bytes().await?;
                let filename = url
                    .rsplit('/')
                    .next()
                    .filter(|s| !s.is_empty())
                    .unwrap_or("file");
                let path = dest.join(filename);
                fs::write(path, bytes).await?;
                Ok::<(), anyhow::Error>(())
            }
        })
        .collect();

    // execute all of them with join_all to wait for completion
    try_join_all(tasks).await?;
    Ok(())
}
