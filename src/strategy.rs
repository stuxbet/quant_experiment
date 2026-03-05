use crate::stats;

#[derive(Debug, Clone)]
pub struct PairsConfig {
    pub window: usize,
    pub entry_z: f64,
    pub exit_z: f64,
}

impl Default for PairsConfig {
    fn default() -> Self {
        Self {
            window: 20,
            entry_z: 2.0,
            exit_z: 0.5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Signal {
    Long,  // buy A, short B (spread is cheap)
    Short, // short A, buy B (spread is rich)
    Exit,  // close position
    Hold,  // do nothing
}

/// Generate pairs trading signals from two price series.
/// Uses log(price_a / price_b) as the spread, then computes rolling z-score.
pub fn generate_signals(prices_a: &[f64], prices_b: &[f64], config: &PairsConfig) -> Vec<Signal> {
    assert_eq!(prices_a.len(), prices_b.len());
    let n = prices_a.len();

    // Compute log spread
    let spread: Vec<f64> = prices_a
        .iter()
        .zip(prices_b.iter())
        .map(|(a, b)| (a / b).ln())
        .collect();

    let zscores = stats::rolling_zscore(&spread, config.window);

    let mut signals = vec![Signal::Hold; n];
    let mut position = 0i8; // -1 = short spread, 0 = flat, 1 = long spread

    for i in 0..n {
        if zscores[i].is_nan() {
            continue;
        }
        let z = zscores[i];

        match position {
            0 => {
                if z < -config.entry_z {
                    signals[i] = Signal::Long;
                    position = 1;
                } else if z > config.entry_z {
                    signals[i] = Signal::Short;
                    position = -1;
                }
            }
            1 => {
                // Long spread: exit when z crosses above -exit_z (mean reversion)
                if z > -config.exit_z {
                    signals[i] = Signal::Exit;
                    position = 0;
                }
            }
            -1 => {
                // Short spread: exit when z crosses below +exit_z
                if z < config.exit_z {
                    signals[i] = Signal::Exit;
                    position = 0;
                }
            }
            _ => unreachable!(),
        }
    }

    signals
}
