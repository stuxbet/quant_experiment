mod backtest;
mod data;
mod stats;
mod strategy;

use anyhow::Result;
use strategy::PairsConfig;

#[tokio::main]
async fn main() -> Result<()> {
    let ticker_a: &str = "KO";
    let ticker_b = "PEP";
    let start = "2023-01-01";
    let end = "2025-01-01";

    println!("Pairs Trading Backtest: {} / {}", ticker_a, ticker_b);
    println!("Period: {} to {}\n", start, end);

    // Fetch data
    println!("Fetching {} data...", ticker_a);
    let bars_a = data::fetch_yahoo(ticker_a, start, end).await?;
    println!("  -> {} bars", bars_a.len());

    println!("Fetching {} data...", ticker_b);
    let bars_b = data::fetch_yahoo(ticker_b, start, end).await?;
    println!("  -> {} bars", bars_b.len());

    // Align by date: only keep dates present in both series
    let (prices_a, prices_b) = align_prices(&bars_a, &bars_b);
    println!("Aligned: {} common trading days\n", prices_a.len());

    if prices_a.is_empty() {
        anyhow::bail!("no overlapping data between {} and {}", ticker_a, ticker_b);
    }

    // Correlation
    let corr = stats::correlation(&prices_a, &prices_b);
    println!("Pearson Correlation: {:.4}", corr);

    // Generate signals
    let config = PairsConfig::default();
    println!(
        "Strategy: window={}, entry_z={}, exit_z={}",
        config.window, config.entry_z, config.exit_z
    );

    let signals = strategy::generate_signals(&prices_a, &prices_b, &config);

    // Run backtest
    let result = backtest::run_backtest(&signals, &prices_a, &prices_b);

    // Print results
    backtest::print_results(&result);
    backtest::print_equity_curve(&result.equity_curve, 60, 15);

    Ok(())
}

/// Align two bar series by date, returning only prices for dates present in both.
fn align_prices(bars_a: &[data::OhlcvBar], bars_b: &[data::OhlcvBar]) -> (Vec<f64>, Vec<f64>) {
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
