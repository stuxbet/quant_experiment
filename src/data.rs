use anyhow::{Context, Result};
use time::OffsetDateTime;
use yahoo_finance_api as yahoo;

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct OhlcvBar {
    pub date: String,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: u64,
}

/// Fetch daily historical OHLCV bars from Yahoo Finance.
/// `start` and `end` are date strings in "YYYY-MM-DD" format.
pub async fn fetch_yahoo(ticker: &str, start: &str, end: &str) -> Result<Vec<OhlcvBar>> {
    let provider = yahoo::YahooConnector::new()?;

    let start_dt = parse_date(start).context("invalid start date")?;
    let end_dt = parse_date(end).context("invalid end date")?;

    let resp = provider
        .get_quote_history(ticker, start_dt, end_dt)
        .await
        .with_context(|| format!("failed to fetch data for {ticker}"))?;

    let quotes = resp
        .quotes()
        .with_context(|| format!("no quotes returned for {ticker}"))?;

    let mut bars: Vec<OhlcvBar> = quotes
        .iter()
        .map(|q| {
            let dt = OffsetDateTime::from_unix_timestamp(q.timestamp as i64)
                .unwrap_or(OffsetDateTime::UNIX_EPOCH);
            let date_str = format!(
                "{:04}-{:02}-{:02}",
                dt.year(),
                dt.month() as u8,
                dt.day()
            );
            OhlcvBar {
                date: date_str,
                open: q.open,
                high: q.high,
                low: q.low,
                close: q.close,
                volume: q.volume,
            }
        })
        .collect();

    bars.sort_by(|a, b| a.date.cmp(&b.date));
    Ok(bars)
}

/// Align two bar series by date, returning only prices for dates present in both.
pub fn align_prices(bars_a: &[OhlcvBar], bars_b: &[OhlcvBar]) -> (Vec<f64>, Vec<f64>) {
    use std::collections::HashMap;

    let map_b: HashMap<&str, f64> = bars_b.iter().map(|b| (b.date.as_str(), b.close)).collect();

    let mut pa = Vec::new();
    let mut pb = Vec::new();

    for bar in bars_a {
        if let Some(&close_b) = map_b.get(bar.date.as_str()) {
            pa.push(bar.close);
            pb.push(close_b);
        }
    }

    (pa, pb)
}

fn parse_date(s: &str) -> Result<OffsetDateTime> {
    let parts: Vec<&str> = s.split('-').collect();
    anyhow::ensure!(parts.len() == 3, "date must be YYYY-MM-DD");
    let year: i32 = parts[0].parse()?;
    let month: u8 = parts[1].parse()?;
    let day: u8 = parts[2].parse()?;
    let month = time::Month::try_from(month)?;
    let date = time::Date::from_calendar_date(year, month, day)?;
    Ok(date.with_hms(0, 0, 0)?.assume_utc())
}
