use anyhow::{Context, Result};
use apca::api::v2::asset;
use apca::api::v2::order::{Amount, CreateReqInit, Side, TimeInForce, Type};
use apca::api::v2::{account, order, position, positions};
use apca::{ApiInfo, Client};

use crate::strategy::{PairsConfig, Signal};
use crate::{data, stats, strategy};

const SHARES_PER_LEG: u64 = 10;
const TICKER_A: &str = "KO";
const TICKER_B: &str = "PEP";

pub async fn run_live() -> Result<()> {
    println!("=== Alpaca Paper Trading: {TICKER_A}/{TICKER_B} ===\n");

    let api_info = ApiInfo::from_env().context(
        "Set APCA_API_KEY_ID, APCA_API_SECRET_KEY, and APCA_API_BASE_URL env vars",
    )?;
    let client = Client::new(api_info);

    // Show account info
    let acct = client
        .issue::<account::Get>(&())
        .await
        .context("failed to get account info")?;
    println!("Account:");
    println!("  Cash:         {}", acct.cash);
    println!("  Buying Power: {}", acct.buying_power);
    println!("  Equity:       {}", acct.equity);
    println!();

    // Fetch recent prices (90 days) for signal generation
    let end = time::OffsetDateTime::now_utc();
    let start = end - time::Duration::days(90);
    let start_str = format!(
        "{:04}-{:02}-{:02}",
        start.year(),
        start.month() as u8,
        start.day()
    );
    let end_str = format!(
        "{:04}-{:02}-{:02}",
        end.year(),
        end.month() as u8,
        end.day()
    );

    println!("Fetching {TICKER_A} data ({start_str} to {end_str})...");
    let bars_a = data::fetch_yahoo(TICKER_A, &start_str, &end_str).await?;
    println!("  -> {} bars", bars_a.len());

    println!("Fetching {TICKER_B} data...");
    let bars_b = data::fetch_yahoo(TICKER_B, &start_str, &end_str).await?;
    println!("  -> {} bars", bars_b.len());

    let (prices_a, prices_b) = data::align_prices(&bars_a, &bars_b);
    println!("Aligned: {} common trading days", prices_a.len());

    if prices_a.is_empty() {
        anyhow::bail!("no overlapping data");
    }

    let corr = stats::correlation(&prices_a, &prices_b);
    println!("Correlation: {corr:.4}\n");

    // Generate signals
    let config = PairsConfig::default();
    let signals = strategy::generate_signals(&prices_a, &prices_b, &config);

    let latest = signals.last().copied().unwrap_or(Signal::Hold);
    println!("Latest signal: {latest:?}");

    // Execute the latest signal
    execute_signal(&client, latest, TICKER_A, TICKER_B).await?;

    // Show current positions
    println!("\nCurrent positions:");
    let all_pos = client
        .issue::<positions::List>(&())
        .await
        .context("failed to list positions")?;

    if all_pos.is_empty() {
        println!("  (none)");
    } else {
        for p in &all_pos {
            println!(
                "  {} {:?} {} shares, P&L: {}",
                p.symbol, p.side, p.quantity, p.unrealized_gain_total.as_ref().map(|v| format!("{v}")).unwrap_or_else(|| "N/A".into())
            );
        }
    }

    Ok(())
}

async fn execute_signal(
    client: &Client,
    signal: Signal,
    ticker_a: &str,
    ticker_b: &str,
) -> Result<()> {
    match signal {
        Signal::Long => {
            // Buy A, sell B
            println!("  -> Opening LONG spread: buy {ticker_a}, sell {ticker_b}");
            submit_market_order(client, ticker_a, Side::Buy, SHARES_PER_LEG).await?;
            submit_market_order(client, ticker_b, Side::Sell, SHARES_PER_LEG).await?;
        }
        Signal::Short => {
            // Sell A, buy B
            println!("  -> Opening SHORT spread: sell {ticker_a}, buy {ticker_b}");
            submit_market_order(client, ticker_a, Side::Sell, SHARES_PER_LEG).await?;
            submit_market_order(client, ticker_b, Side::Buy, SHARES_PER_LEG).await?;
        }
        Signal::Exit => {
            println!("  -> Closing positions");
            close_position(client, ticker_a).await?;
            close_position(client, ticker_b).await?;
        }
        Signal::Hold => {
            println!("  -> Holding (no action)");
        }
    }
    Ok(())
}

async fn submit_market_order(
    client: &Client,
    symbol: &str,
    side: Side,
    qty: u64,
) -> Result<()> {
    let req = CreateReqInit {
        type_: Type::Market,
        time_in_force: TimeInForce::Day,
        ..Default::default()
    }
    .init(symbol, side, Amount::quantity(qty));

    let order = client
        .issue::<order::Create>(&req)
        .await
        .with_context(|| format!("failed to submit {side:?} order for {symbol}"))?;
    println!("    Order submitted: {symbol} {side:?} {qty} shares (id: {:?})", order.id);
    Ok(())
}

async fn close_position(client: &Client, symbol: &str) -> Result<()> {
    match client
        .issue::<position::Delete>(&asset::Symbol::Sym(symbol.to_string()))
        .await
    {
        Ok(order) => {
            println!("    Closed {symbol} (order id: {:?})", order.id);
        }
        Err(e) => {
            println!("    No position to close for {symbol}: {e}");
        }
    }
    Ok(())
}
