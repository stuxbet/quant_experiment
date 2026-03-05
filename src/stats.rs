/// Compute rolling mean over a sliding window.
/// Returns a vector of the same length as `data`, with NaN for indices before the window is full.
pub fn rolling_mean(data: &[f64], window: usize) -> Vec<f64> {
    let mut result = vec![f64::NAN; data.len()];
    if window == 0 || data.len() < window {
        return result;
    }
    let mut sum: f64 = data[..window].iter().sum();
    result[window - 1] = sum / window as f64;
    for i in window..data.len() {
        sum += data[i] - data[i - window];
        result[i] = sum / window as f64;
    }
    result
}

/// Compute rolling standard deviation (population) over a sliding window.
pub fn rolling_std(data: &[f64], window: usize) -> Vec<f64> {
    let mut result = vec![f64::NAN; data.len()];
    if window == 0 || data.len() < window {
        return result;
    }
    for i in (window - 1)..data.len() {
        let slice = &data[i + 1 - window..=i];
        let mean: f64 = slice.iter().sum::<f64>() / window as f64;
        let variance = slice.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / window as f64;
        result[i] = variance.sqrt();
    }
    result
}

/// Compute rolling z-score: (value - rolling_mean) / rolling_std.
pub fn rolling_zscore(data: &[f64], window: usize) -> Vec<f64> {
    let means = rolling_mean(data, window);
    let stds = rolling_std(data, window);
    data.iter()
        .enumerate()
        .map(|(i, &val)| {
            if means[i].is_nan() || stds[i].is_nan() || stds[i] == 0.0 {
                f64::NAN
            } else {
                (val - means[i]) / stds[i]
            }
        })
        .collect()
}

/// Pearson correlation coefficient between two equal-length slices.
pub fn correlation(a: &[f64], b: &[f64]) -> f64 {
    assert_eq!(a.len(), b.len(), "slices must be equal length");
    let n = a.len() as f64;
    let mean_a = a.iter().sum::<f64>() / n;
    let mean_b = b.iter().sum::<f64>() / n;

    let mut cov = 0.0;
    let mut var_a = 0.0;
    let mut var_b = 0.0;
    for i in 0..a.len() {
        let da = a[i] - mean_a;
        let db = b[i] - mean_b;
        cov += da * db;
        var_a += da * da;
        var_b += db * db;
    }
    if var_a == 0.0 || var_b == 0.0 {
        return 0.0;
    }
    cov / (var_a.sqrt() * var_b.sqrt())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rolling_mean() {
        let data = vec![1.0, 2.0, 3.0, 4.0, 5.0];
        let result = rolling_mean(&data, 3);
        assert!(result[0].is_nan());
        assert!(result[1].is_nan());
        assert!((result[2] - 2.0).abs() < 1e-10);
        assert!((result[3] - 3.0).abs() < 1e-10);
        assert!((result[4] - 4.0).abs() < 1e-10);
    }

    #[test]
    fn test_correlation_perfect() {
        let a = vec![1.0, 2.0, 3.0, 4.0, 5.0];
        let b = vec![2.0, 4.0, 6.0, 8.0, 10.0];
        assert!((correlation(&a, &b) - 1.0).abs() < 1e-10);
    }
}
