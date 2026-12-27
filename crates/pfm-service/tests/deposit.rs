//! Service-level gate tests for the deposit-interest engine. The four gates pin
//! the core invariants:
//!
//!  1. Mid-year deposit: day-by-day interest accounts for the mid-period
//!     balance change and differs from a naive "opening balance for the whole
//!     period" calculation.
//!  2. Withholding: the 26 % withholding is rounded half-even; when the exact
//!     product is x.5 the even cent is chosen (banker's rounding).
//!  3. Consolidation: the net, and only the net, is credited on the linked
//!     current account; the deposit's own balance does not change.
//!  4. Idempotency: re-consolidating the same period refreshes the prior credit
//!     rather than stacking a second one.

use chrono::NaiveDate;
use pfm_domain::ShareLevel;
use pfm_repo::{SharesRepo, SqlxSharesRepo, Storage};
use pfm_service::{DepositError, DepositService};

const OWNER: &str = "u1";
const DEPOSIT: &str = "dep1";
const PRIMARY: &str = "cur1";

fn d(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
}

async fn setup() -> (DepositService, Storage) {
    sqlx::any::install_default_drivers();

    let storage = pfm_repo::testing::storage().await;

    let pool = storage.pool();

    // Seed owner.
    sqlx::query(
        "INSERT INTO users (id, username, email, password_hash, role, active, locale, default_currency, created_at)
         VALUES ('u1', 'owner', 'o@example.com', 'x', 'user', 1, 'en', 'USD', '2025-01-01T00:00:00Z')",
    )
    .execute(pool)
    .await
    .unwrap();

    // Primary (current) account — the backing account that receives net interest.
    sqlx::query(
        "INSERT INTO accounts (id, owner_id, name, kind, start_date, start_balance_cents, active, created_at)
         VALUES ('cur1', 'u1', 'corrente', 'current', '2023-01-01', 0, 1, '2025-01-01T00:00:00Z')",
    )
    .execute(pool)
    .await
    .unwrap();

    // Deposit account: 1 % annual rate (100 bps), linked to the current account.
    sqlx::query(
        "INSERT INTO accounts (id, owner_id, name, kind, start_date, start_balance_cents,
         primary_account_id, rate_pct_bps, active, created_at)
         VALUES ('dep1', 'u1', 'deposito', 'deposit', '2023-01-01', 0,
         'cur1', 100, 1, '2025-01-01T00:00:00Z')",
    )
    .execute(pool)
    .await
    .unwrap();

    let svc = DepositService::new(&storage);
    (svc, storage)
}

/// Insert a transaction directly into the ledger.
async fn seed_tx(pool: &sqlx::AnyPool, id: &str, account: &str, date: &str, cents: i64) {
    sqlx::query(
        "INSERT INTO transactions \
         (id, client_id, account_id, date, cents, description, created_by, created_at, updated_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(id)
    .bind(format!("seed-{id}"))
    .bind(account)
    .bind(date)
    .bind(cents)
    .bind("seed")
    .bind(OWNER)
    .bind("2023-01-01T00:00:00Z")
    .bind("2023-01-01T00:00:00Z")
    .execute(pool)
    .await
    .unwrap();
}

/// Sum of all credits (positive cents) on an account over a date range.
async fn sum_credits(pool: &sqlx::AnyPool, account: &str, from: &str, to: &str) -> i64 {
    let row: (i64,) = sqlx::query_as(
        "SELECT CAST(COALESCE(SUM(cents), 0) AS SIGNED) FROM transactions \
         WHERE account_id = ? AND date >= ? AND date <= ? AND cents > 0",
    )
    .bind(account)
    .bind(from)
    .bind(to)
    .fetch_one(pool)
    .await
    .unwrap();
    row.0
}

/// Gate 1: a mid-year deposit changes the balance, so the day-by-day
/// computation (which sees the higher balance in the second half) must yield a
/// larger gross than the naive calculation that applies the opening balance to
/// the entire period.
#[tokio::test]
async fn mid_year_deposit_differs_from_simple_annual() {
    let (svc, storage) = setup().await;
    let pool = storage.pool();

    // 125.00 deposited on Jan 1, another 125.00 on Jul 1.
    seed_tx(pool, "d1", DEPOSIT, "2023-01-01", 12_500).await;
    seed_tx(pool, "d2", DEPOSIT, "2023-07-01", 12_500).await;

    // Preview the full year.
    let result = svc
        .preview_interest(OWNER, DEPOSIT, d("2023-01-01"), d("2023-12-31"))
        .await
        .unwrap();

    // Day-by-day:
    //   182 days (Jan 1 – Jun 30) at 12,500 → 12,500 × 100 × 182 = 227,500,000
    //   183 days (Jul 1 – Dec 31) at 25,000 → 25,000 × 100 × 183 = 457,500,000
    //   total_num = 685,000,000
    //   gross = round(685,000,000 / 3,650,000) = round(187.6712…) = 188
    assert_eq!(result.gross_cents, 188, "day-by-day gross");

    // Naive "simple annual" using only the opening balance (12,500) for all 365 days:
    //   12,500 × 100 × 365 / 3,650,000 = 125
    let naive = 125;
    assert_ne!(
        result.gross_cents, naive,
        "engine must account for the mid-period deposit"
    );
}

/// Gate 2: when the exact withholding product is x.5, round-half-even picks the
/// even cent. A gross of 125 gives 125 × 26 / 100 = 32.5 → 32 (even).
#[tokio::test]
async fn withholding_rounds_half_even() {
    let (svc, storage) = setup().await;
    let pool = storage.pool();

    // Constant 125.00 balance for exactly 365 days at 1 % (100 bps):
    //   total_num = 12,500 × 100 × 365 = 456,250,000
    //   gross = 456,250,000 / 3,650,000 = 125 (exact)
    //   withholding = round(125 × 26 / 100) = round(32.5) = 32 (even)
    //   net = 125 − 32 = 93
    seed_tx(pool, "d1", DEPOSIT, "2023-01-01", 12_500).await;

    let result = svc
        .preview_interest(OWNER, DEPOSIT, d("2023-01-01"), d("2023-12-31"))
        .await
        .unwrap();

    assert_eq!(result.gross_cents, 125);
    assert_eq!(
        result.withholding_cents, 32,
        "half-even rounds 32.5 down to 32"
    );
    assert_eq!(result.net_cents, 93);
    // Identity: gross = withholding + net.
    assert_eq!(
        result.gross_cents,
        result.withholding_cents + result.net_cents
    );
}

/// Gate 3: the interest enters the books once, as the net credit on the linked
/// account. The gross used to be credited on the deposit as well, so 0.93 of
/// interest raised the total wealth by 2.18.
#[tokio::test]
async fn consolidation_credits_only_the_net_on_the_linked_account() {
    let (svc, storage) = setup().await;
    let pool = storage.pool();

    // 125.00 constant for 365 days at 1 % → gross 125, withholding 32, net 93.
    seed_tx(pool, "d1", DEPOSIT, "2023-01-01", 12_500).await;

    let outcome = svc
        .consolidate_interest(OWNER, DEPOSIT, d("2023-01-01"), d("2023-12-31"), false)
        .await
        .unwrap();

    assert_eq!(outcome.gross_cents, 125);
    assert_eq!(outcome.withholding_cents, 32);
    assert_eq!(outcome.net_cents, 93);

    let primary_credits = sum_credits(pool, PRIMARY, "2023-01-01", "2023-12-31").await;
    assert_eq!(primary_credits, 93, "net credit in primary account ledger");
    let deposit_credits = sum_credits(pool, DEPOSIT, "2023-01-01", "2023-12-31").await;
    assert_eq!(deposit_credits, 12_500, "the deposit balance is unchanged");

    // An ordinary income row, not half of a transfer.
    let (pair, note): (Option<String>, String) =
        sqlx::query_as("SELECT pair_id, note FROM transactions WHERE account_id = ?")
            .bind(PRIMARY)
            .fetch_one(pool)
            .await
            .unwrap();
    assert_eq!(pair, None);
    assert_eq!(note, "gross 1.25, withholding 0.32");
}

/// Gate 4: consolidating the same period twice leaves exactly one net credit.
#[tokio::test]
async fn re_consolidation_is_idempotent() {
    let (svc, storage) = setup().await;
    let pool = storage.pool();

    seed_tx(pool, "d1", DEPOSIT, "2023-01-01", 12_500).await;

    for _ in 0..2 {
        svc.consolidate_interest(OWNER, DEPOSIT, d("2023-01-01"), d("2023-12-31"), false)
            .await
            .unwrap();
    }

    let primary_credits = sum_credits(pool, PRIMARY, "2023-01-01", "2023-12-31").await;
    assert_eq!(
        primary_credits, 93,
        "re-consolidation must replace, not stack"
    );
    assert_eq!(count_rows(pool, PRIMARY).await, 1);
    assert_eq!(count_rows(pool, DEPOSIT).await, 1);
}

/// Insert one leg of the pair earlier versions booked for a deposit's interest.
async fn seed_legacy_leg(pool: &sqlx::AnyPool, id: &str, account: &str, cents: i64) {
    seed_tx(pool, id, account, "2023-12-31", cents).await;
    sqlx::query("UPDATE transactions SET pair_id = ? WHERE id = ?")
        .bind("dep:dep1:2023-01-01:2023-12-31")
        .bind(id)
        .execute(pool)
        .await
        .unwrap();
}

/// Consolidating again a period booked by an earlier version replaces the old
/// gross + net pair, without earning interest on the old gross credit.
#[tokio::test]
async fn re_consolidation_replaces_a_legacy_pair() {
    let (svc, storage) = setup().await;
    let pool = storage.pool();
    seed_tx(pool, "d1", DEPOSIT, "2023-01-01", 12_500).await;
    // Large enough to change the result if it were counted for its one day.
    seed_legacy_leg(pool, "old-gross", DEPOSIT, 1_000_000).await;
    seed_legacy_leg(pool, "old-net", PRIMARY, 740_000).await;

    let o = svc
        .consolidate_interest(OWNER, DEPOSIT, d("2023-01-01"), d("2023-12-31"), false)
        .await
        .unwrap();
    assert_eq!((o.gross_cents, o.net_cents), (125, 93));
    assert_eq!(count_rows(pool, DEPOSIT).await, 1);
    assert_eq!(count_rows(pool, PRIMARY).await, 1);
    let credits = sum_credits(pool, PRIMARY, "2023-01-01", "2023-12-31").await;
    assert_eq!(credits, 93);
}

/// An old pair with a leg on an account that is no longer the backing one is
/// left alone: the actor may have no access there.
#[tokio::test]
async fn legacy_pair_on_another_account_is_not_touched() {
    let (svc, storage) = setup().await;
    let pool = storage.pool();
    seed_tx(pool, "d1", DEPOSIT, "2023-01-01", 12_500).await;
    sqlx::query(
        "INSERT INTO accounts (id, owner_id, name, kind, start_date, start_balance_cents, active, created_at)
         VALUES ('elsewhere', 'u1', 'vecchio', 'current', '2023-01-01', 0, 1, '2025-01-01T00:00:00Z')",
    )
    .execute(pool)
    .await
    .unwrap();
    seed_legacy_leg(pool, "old-gross", DEPOSIT, 125).await;
    seed_legacy_leg(pool, "old-net", "elsewhere", 93).await;

    let e = svc
        .consolidate_interest(OWNER, DEPOSIT, d("2023-01-01"), d("2023-12-31"), false)
        .await;
    assert!(matches!(e, Err(DepositError::Validation(_))));
    assert_eq!(count_rows(pool, "elsewhere").await, 1);
    assert_eq!(count_rows(pool, DEPOSIT).await, 2);
    assert_eq!(count_rows(pool, PRIMARY).await, 0);
}

/// Dry-run consolidation computes the interest but writes nothing to the ledger.
#[tokio::test]
async fn dry_run_does_not_write() {
    let (svc, storage) = setup().await;
    let pool = storage.pool();

    seed_tx(pool, "d1", DEPOSIT, "2023-01-01", 12_500).await;

    let outcome = svc
        .consolidate_interest(OWNER, DEPOSIT, d("2023-01-01"), d("2023-12-31"), true)
        .await
        .unwrap();

    assert_eq!(outcome.gross_cents, 125);
    assert_eq!(outcome.net_cents, 93);

    // No interest rows in either account.
    let primary_credits = sum_credits(pool, PRIMARY, "2023-01-01", "2023-12-31").await;
    assert_eq!(primary_credits, 0, "dry-run must not credit the primary");
}

// ─── interest-bearing current accounts ────────────────────────────────────────

/// Set the gross annual rate of the current account.
async fn set_current_rate(pool: &sqlx::AnyPool, bps: i64) {
    sqlx::query("UPDATE accounts SET rate_pct_bps = ? WHERE id = 'cur1'")
        .bind(bps)
        .execute(pool)
        .await
        .unwrap();
}

async fn count_rows(pool: &sqlx::AnyPool, account: &str) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM transactions WHERE account_id = ?")
        .bind(account)
        .fetch_one(pool)
        .await
        .unwrap()
}

/// A current account with a rate is credited with its own net interest, as one
/// row; re-running the period refreshes that row without compounding on it.
#[tokio::test]
async fn current_account_credits_net_interest_once() {
    let (svc, storage) = setup().await;
    let pool = storage.pool();
    // 100 % rate: compounding on the booked row would visibly change the result.
    set_current_rate(pool, 10_000).await;
    seed_tx(pool, "c1", PRIMARY, "2023-01-01", 12_500).await;

    for _ in 0..2 {
        let o = svc
            .consolidate_interest(OWNER, PRIMARY, d("2023-01-01"), d("2023-12-31"), false)
            .await
            .unwrap();
        assert_eq!(
            (o.gross_cents, o.withholding_cents, o.net_cents),
            (12_500, 3_250, 9_250)
        );
        assert_eq!(count_rows(pool, PRIMARY).await, 2);
        assert_eq!(
            sum_credits(pool, PRIMARY, "2023-12-31", "2023-12-31").await,
            9_250
        );
    }

    // A later deposit in the same period updates the existing row.
    seed_tx(pool, "c2", PRIMARY, "2023-01-01", 12_500).await;
    svc.consolidate_interest(OWNER, PRIMARY, d("2023-01-01"), d("2023-12-31"), false)
        .await
        .unwrap();
    assert_eq!(count_rows(pool, PRIMARY).await, 3);
    assert_eq!(
        sum_credits(pool, PRIMARY, "2023-12-31", "2023-12-31").await,
        18_500
    );
}

/// Money set aside in a piggy bank still earns; overdrawn days earn nothing
/// (and do not eat into the interest of the other days).
#[tokio::test]
async fn current_account_uses_positive_bank_balance() {
    let (svc, storage) = setup().await;
    let pool = storage.pool();
    set_current_rate(pool, 100).await;
    seed_tx(pool, "c1", PRIMARY, "2023-01-01", 12_500).await;
    seed_tx(pool, "p1", PRIMARY, "2023-01-01", -10_000).await;
    sqlx::query("UPDATE transactions SET vacct_id = 'piggy' WHERE id = 'p1'")
        .execute(pool)
        .await
        .unwrap();
    // Overdrawn throughout the following year.
    seed_tx(pool, "c2", PRIMARY, "2024-01-01", -50_000).await;

    let r = svc
        .preview_interest(OWNER, PRIMARY, d("2023-01-01"), d("2024-12-31"))
        .await
        .unwrap();
    assert_eq!(r.gross_cents, 125);
}

#[tokio::test]
async fn current_account_without_rate_bears_no_interest() {
    let (svc, storage) = setup().await;
    for zero in [false, true] {
        if zero {
            set_current_rate(storage.pool(), 0).await;
        }
        let e = svc
            .preview_interest(OWNER, PRIMARY, d("2023-01-01"), d("2023-12-31"))
            .await
            .unwrap_err();
        assert!(matches!(e, DepositError::MissingRate), "{e}");
    }
}

/// A read-only share may see the interest but not book it; a stranger neither.
#[tokio::test]
async fn current_account_interest_respects_permissions() {
    let (svc, storage) = setup().await;
    let pool = storage.pool();
    set_current_rate(pool, 100).await;
    seed_tx(pool, "c1", PRIMARY, "2023-01-01", 12_500).await;
    sqlx::query(
        "INSERT INTO users (id, username, email, password_hash, role, active, locale, default_currency, created_at)
         VALUES ('u2', 'reader', 'r@example.com', 'x', 'user', 1, 'en', 'USD', '2025-01-01T00:00:00Z')",
    )
    .execute(pool)
    .await
    .unwrap();
    let (from, to) = (d("2023-01-01"), d("2023-12-31"));

    let e = svc.preview_interest("u2", PRIMARY, from, to).await;
    assert!(matches!(e, Err(DepositError::Forbidden)));

    SqlxSharesRepo::new(&storage)
        .upsert(PRIMARY, "u2", ShareLevel::Read)
        .await
        .unwrap();
    assert!(svc.preview_interest("u2", PRIMARY, from, to).await.is_ok());
    let e = svc
        .consolidate_interest("u2", PRIMARY, from, to, false)
        .await;
    assert!(matches!(e, Err(DepositError::Forbidden)));
    assert_eq!(count_rows(pool, PRIMARY).await, 1);
}

/// The engine walks the period day by day: an absurd range is refused up front.
#[tokio::test]
async fn oversized_period_is_refused() {
    let (svc, _storage) = setup().await;
    let e = svc
        .preview_interest(OWNER, DEPOSIT, d("2023-01-01"), d("9999-12-31"))
        .await;
    assert!(matches!(e, Err(DepositError::Validation(_))));
}
