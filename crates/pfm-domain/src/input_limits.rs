//! Bounds on client-supplied amounts and texts, shared by the HTTP layer and
//! the CSV import.
//!
//! Balances and statistics add amounts up in `i64`: without a ceiling a single
//! absurd value makes every total of its account overflow.

/// Absolute ceiling on a single amount, in cents (1 billion in major units).
pub const MAX_CENTS_ABS: i64 = 100_000_000_000;

/// Longest description of a movement, in characters.
pub const MAX_DESCRIPTION_LEN: usize = 512;

/// Whether `cents` is within ±[`MAX_CENTS_ABS`].
pub fn is_supported_amount(cents: i64) -> bool {
    // Not `cents.abs()`: that overflows on `i64::MIN`.
    (-MAX_CENTS_ABS..=MAX_CENTS_ABS).contains(&cents)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amount_bounds() {
        for ok in [0, MAX_CENTS_ABS, -MAX_CENTS_ABS] {
            assert!(is_supported_amount(ok));
        }
        for ko in [MAX_CENTS_ABS + 1, -MAX_CENTS_ABS - 1, i64::MAX, i64::MIN] {
            assert!(!is_supported_amount(ko));
        }
    }
}
