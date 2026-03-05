use crate::strategy::Signal;

#[derive(Debug, Clone)]
pub struct BacktestConfig {
    pub commission_per_trade: f64,
    pub slippage_bps: f64,
    pub initial_capital: f64,
}

impl Default for BacktestConfig {
    fn default() -> Self {
        Self {
            commission_per_trade: 1.0,
            slippage_bps: 5.0,
            initial_capital: 100_000.0,
        }
    }
}

#[derive(Debug)]
pub struct BacktestResult {
    pub total_return: f64,
    pub num_trades: usize,
    pub win_rate: f64,
    pub max_drawdown: f64,
    pub sharpe_ratio: f64,
    pub total_costs: f64,
    pub equity_curve: Vec<f64>,
}

/// Run a simple backtest on the generated signals.
///
/// The strategy trades the spread: when Long, we buy A and short B;
/// when Short, we short A and buy B. P&L is computed from spread changes.
pub fn run_backtest(
    signals: &[Signal],
    prices_a: &[f64],
    prices_b: &[f64],
    config: &BacktestConfig,
) -> BacktestResult {
    let n = signals.len();
    assert_eq!(n, prices_a.len());
    assert_eq!(n, prices_b.len());

    let mut equity = 1.0_f64;
    let mut equity_curve = Vec::with_capacity(n);
    let mut daily_returns: Vec<f64> = Vec::new();
    let mut total_costs = 0.0_f64;

    // Cost per round-trip (4 legs: open A, open B, close A, close B)
    let slippage_per_rt = config.slippage_bps / 10_000.0 * 4.0;
    let commission_per_rt = config.commission_per_trade * 4.0 / config.initial_capital;

    let mut position = 0i8; // 1=long spread, -1=short spread, 0=flat
    let mut entry_a = 0.0;
    let mut entry_b = 0.0;
    let mut num_trades = 0usize;
    let mut wins = 0usize;

    for i in 0..n {
        match signals[i] {
            Signal::Long => {
                position = 1;
                entry_a = prices_a[i];
                entry_b = prices_b[i];
            }
            Signal::Short => {
                position = -1;
                entry_a = prices_a[i];
                entry_b = prices_b[i];
            }
            Signal::Exit if position != 0 => {
                let ret_a = prices_a[i] / entry_a - 1.0;
                let ret_b = prices_b[i] / entry_b - 1.0;
                let trade_pnl = if position == 1 {
                    ret_a - ret_b
                } else {
                    ret_b - ret_a
                };

                let cost = slippage_per_rt + commission_per_rt;
                let net_pnl = trade_pnl - cost;
                total_costs += cost;

                equity *= 1.0 + net_pnl;
                num_trades += 1;
                if net_pnl > 0.0 {
                    wins += 1;
                }
                daily_returns.push(net_pnl);
                position = 0;
            }
            _ => {}
        }
        equity_curve.push(equity);
    }

    let win_rate = if num_trades > 0 {
        wins as f64 / num_trades as f64
    } else {
        0.0
    };

    let max_drawdown = compute_max_drawdown(&equity_curve);
    let sharpe_ratio = compute_sharpe(&daily_returns);

    BacktestResult {
        total_return: equity - 1.0,
        num_trades,
        win_rate,
        max_drawdown,
        sharpe_ratio,
        total_costs,
        equity_curve,
    }
}

fn compute_max_drawdown(equity: &[f64]) -> f64 {
    let mut peak = f64::NEG_INFINITY;
    let mut max_dd = 0.0_f64;
    for &val in equity {
        if val > peak {
            peak = val;
        }
        let dd = (peak - val) / peak;
        if dd > max_dd {
            max_dd = dd;
        }
    }
    max_dd
}

fn compute_sharpe(returns: &[f64]) -> f64 {
    if returns.len() < 2 {
        return 0.0;
    }
    let n = returns.len() as f64;
    let mean = returns.iter().sum::<f64>() / n;
    let variance = returns.iter().map(|r| (r - mean).powi(2)).sum::<f64>() / (n - 1.0);
    let std = variance.sqrt();
    if std == 0.0 {
        return 0.0;
    }
    // Annualize: assume ~252 trading days, but these are per-trade returns
    // so we just report the ratio without annualization
    mean / std
}

/// Print a formatted results summary to stdout.
pub fn print_results(result: &BacktestResult) {
    println!("\n{}", "=".repeat(50));
    println!("  BACKTEST RESULTS");
    println!("{}", "=".repeat(50));
    println!("  Total Return:    {:>8.2}%", result.total_return * 100.0);
    println!("  Num Trades:      {:>8}", result.num_trades);
    println!("  Win Rate:        {:>8.1}%", result.win_rate * 100.0);
    println!("  Max Drawdown:    {:>8.2}%", result.max_drawdown * 100.0);
    println!("  Sharpe Ratio:    {:>8.3}", result.sharpe_ratio);
    println!("  Total Costs:     {:>8.2}%", result.total_costs * 100.0);
    println!("{}", "=".repeat(50));
}

/// Print a simple ASCII equity curve to stdout.
pub fn print_equity_curve(equity: &[f64], width: usize, height: usize) {
    if equity.is_empty() {
        return;
    }

    let min_val = equity.iter().cloned().fold(f64::INFINITY, f64::min);
    let max_val = equity.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    let range = max_val - min_val;

    if range == 0.0 {
        println!("\nEquity curve is flat at {:.4}", min_val);
        return;
    }

    // Downsample equity to fit width
    let step = (equity.len() as f64 / width as f64).max(1.0);
    let sampled: Vec<f64> = (0..width)
        .map(|i| {
            let idx = ((i as f64) * step) as usize;
            equity[idx.min(equity.len() - 1)]
        })
        .collect();

    println!("\n  EQUITY CURVE");
    println!("  {:.4} |", max_val);

    for row in 0..height {
        let threshold = max_val - (row as f64 + 0.5) * range / height as f64;
        let mut line = String::with_capacity(width);
        for &val in &sampled {
            if val >= threshold {
                line.push('#');
            } else {
                line.push(' ');
            }
        }
        if row == height / 2 {
            print!("         |");
        } else {
            print!("         |");
        }
        println!("{line}|");
    }

    println!("  {:.4} |{}|", min_val, "-".repeat(width));
}
