# Rust Quant Dev

Pairs trading (statistical arbitrage) project with Yahoo Finance data and backtesting.

## Build & Run

```
cargo build
cargo run
```

## Project Structure

- `src/main.rs` — CLI entry point, orchestrates fetch → signals → backtest → report
- `src/data.rs` — Yahoo Finance OHLCV fetching (uses `yahoo_finance_api` v2 + `time` crate, not `chrono`)
- `src/strategy.rs` — Pairs trading signal generation (log spread → rolling z-score → thresholds)
- `src/backtest.rs` — Backtesting engine, performance metrics, ASCII equity curve
- `src/stats.rs` — Rolling mean, std, z-score, Pearson correlation (pure functions)

## Key Details

- Default pair: KO / PEP (hardcoded in main.rs)
- Strategy params: window=20, entry_z=2.0, exit_z=0.5
- No transaction costs in backtester
- Yahoo API requires async (tokio runtime)
- Date handling uses `time` crate (required by yahoo_finance_api), not `chrono`
