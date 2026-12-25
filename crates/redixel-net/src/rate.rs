//! How fast a server takes in what one peer sends, kept apart from clocks and sockets so that it can be tested alone.

use std::time::{Duration, Instant};

/// A token bucket: `per_second` on average, and up to one second's worth at once.
pub(crate) struct RateLimit {
    per_second: f64,
    tokens:     f64,
    updated:    Instant,
}

impl RateLimit {
    pub(crate) fn new(per_second: usize, now: Instant) -> Self {
        let per_second: f64 = per_second as f64;
        Self {
            per_second,
            tokens: per_second,
            updated: now,
        }
    }

    /// Takes `cost` out of the bucket, or nothing and says how long until it can.
    ///
    /// A cost over a whole second's worth goes through once the bucket is full and
    /// leaves it owing the difference, instead of never fitting.
    pub(crate) fn take(&mut self, cost: usize, now: Instant) -> Result<(), Duration> {
        let elapsed: Duration = now.saturating_duration_since(self.updated);
        self.tokens = (self.tokens + elapsed.as_secs_f64() * self.per_second).min(self.per_second);
        self.updated = now;

        let cost: f64 = cost as f64;
        let missing: f64 = cost.min(self.per_second) - self.tokens;
        if missing > 0.0 {
            return Err(Duration::from_secs_f64(missing / self.per_second));
        }

        self.tokens -= cost;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECOND: Duration = Duration::from_secs(1);

    fn taken(limit: &mut RateLimit, cost: usize, now: Instant) -> usize {
        (0..1000).take_while(|_: &usize| limit.take(cost, now).is_ok()).count()
    }

    #[test]
    fn a_burst_is_one_seconds_worth_and_refills_with_time() {
        let start: Instant = Instant::now();
        let mut limit: RateLimit = RateLimit::new(10, start);

        assert_eq!(taken(&mut limit, 1, start), 10);
        assert_eq!(taken(&mut limit, 1, start + SECOND / 2), 5);
        assert_eq!(taken(&mut limit, 1, start + 60 * SECOND), 10, "an idle peer must not save up");
    }

    #[test]
    fn a_refusal_costs_nothing_and_says_when_to_come_back() {
        let start: Instant = Instant::now();
        let mut limit: RateLimit = RateLimit::new(8, start);
        assert_eq!(limit.take(6, start), Ok(()));

        assert_eq!(limit.take(4, start), Err(SECOND / 4));
        assert_eq!(limit.take(4, start), Err(SECOND / 4));
        assert_eq!(limit.take(4, start + SECOND / 4), Ok(()));
    }

    #[test]
    fn a_cost_over_the_whole_bucket_goes_through_and_is_paid_back() {
        let start: Instant = Instant::now();
        let mut limit: RateLimit = RateLimit::new(8, start);

        assert_eq!(limit.take(24, start), Ok(()));
        assert_eq!(limit.take(1, start + 2 * SECOND), Err(SECOND / 8));
        assert_eq!(limit.take(1, start + 2 * SECOND + SECOND / 8), Ok(()));
    }
}
