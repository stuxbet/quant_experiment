mod backtest;
mod data;
mod live;
mod stats;
mod strategy;

use anyhow::Result;
use backtest::BacktestConfig;
use strategy::PairsConfig;

const PAIRS: [(&str, &str); 4] = [
    ("KO", "PEP"),
    ("XOM", "CVX"),
    ("JPM", "GS"),
    ("MSFT", "GOOGL"),
];

#[tokio::main]
async fn main() -> Result<()> {
    let mode = std::env::args().nth(1).unwrap_or_else(|| "backtest".into());

    match mode.as_str() {
        "backtest" => run_backtest_mode().await,
        "live" => live::run_live().await,
        other => {
            eprintln!("Unknown mode: {other}");
            eprintln!("Usage: cargo run -- [backtest|live]");
            std::process::exit(1);
        }
    }
}

async fn run_backtest_mode() -> Result<()> {
    let start = "2023-01-01";
    let end = "2025-01-01";
    let bt_config = BacktestConfig::default();
    let pairs_config = PairsConfig::default();

    println!("Multi-Pair Backtest: {} pairs", PAIRS.len());
    println!("Period: {start} to {end}");
    println!(
        "Strategy: window={}, entry_z={}, exit_z={}",
        pairs_config.window, pairs_config.entry_z, pairs_config.exit_z
    );
    println!(
        "Costs: ${:.0}/trade commission, {:.0} bps slippage\n",
        bt_config.commission_per_trade, bt_config.slippage_bps
    );

    let mut results: Vec<(&str, &str, backtest::BacktestResult, f64)> = Vec::new();

    for &(ticker_a, ticker_b) in &PAIRS {
        match run_single_backtest(ticker_a, ticker_b, start, end, &bt_config, &pairs_config).await
        {
            Ok((result, corr)) => {
                results.push((ticker_a, ticker_b, result, corr));
            }
            Err(e) => {
                eprintln!("  {ticker_a}/{ticker_b}: FAILED - {e}");
            }
        }
    }

    // Print comparison table
    println!("\n{}", "=".repeat(90));
    println!("  MULTI-PAIR COMPARISON");
    println!("{}", "=".repeat(90));
    println!(
        "  {:>10}  {:>8}  {:>6}  {:>8}  {:>8}  {:>7}  {:>6}  {:>8}",
        "Pair", "Return", "Trades", "WinRate", "MaxDD", "Sharpe", "Corr", "Costs"
    );
    println!("{}", "-".repeat(90));

    let mut best_idx = 0;
    let mut best_sharpe = f64::NEG_INFINITY;

    for (i, (ta, tb, r, corr)) in results.iter().enumerate() {
        println!(
            "  {:>4}/{:<4}  {:>7.2}%  {:>6}  {:>7.1}%  {:>7.2}%  {:>7.3}  {:>5.3}  {:>7.2}%",
            ta,
            tb,
            r.total_return * 100.0,
            r.num_trades,
            r.win_rate * 100.0,
            r.max_drawdown * 100.0,
            r.sharpe_ratio,
            corr,
            r.total_costs * 100.0,
        );
        if r.sharpe_ratio > best_sharpe {
            best_sharpe = r.sharpe_ratio;
            best_idx = i;
        }
    }

    println!("{}", "=".repeat(90));

    if !results.is_empty() {
        let (ta, tb, _, _) = &results[best_idx];
        println!(
            "  Best pair by Sharpe: {ta}/{tb} ({:.3})\n",
            best_sharpe
        );

        // Print detailed results + equity curve for best pair
        println!("--- Best Pair Detail: {ta}/{tb} ---");
        backtest::print_results(&results[best_idx].2);
        backtest::print_equity_curve(&results[best_idx].2.equity_curve, 60, 15);
    }

    Ok(())
}

async fn run_single_backtest(
    ticker_a: &str,
    ticker_b: &str,
    start: &str,
    end: &str,
    bt_config: &BacktestConfig,
    pairs_config: &PairsConfig,
) -> Result<(backtest::BacktestResult, f64)> {
    print!("  {ticker_a}/{ticker_b}: fetching...");

    let bars_a = data::fetch_yahoo(ticker_a, start, end).await?;
    let bars_b = data::fetch_yahoo(ticker_b, start, end).await?;
    let (prices_a, prices_b) = data::align_prices(&bars_a, &bars_b);

    if prices_a.is_empty() {
        anyhow::bail!("no overlapping data");
    }

    let corr = stats::correlation(&prices_a, &prices_b);
    let signals = strategy::generate_signals(&prices_a, &prices_b, pairs_config);
    let result = backtest::run_backtest(&signals, &prices_a, &prices_b, bt_config);

    println!(
        " {} days, {} trades, {:.2}% return",
        prices_a.len(),
        result.num_trades,
        result.total_return * 100.0
    );

    Ok((result, corr))
}
