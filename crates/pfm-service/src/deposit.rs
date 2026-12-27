//! Interest use-cases for deposits and interest-bearing current accounts:
//! preview the interest accrued over a period and consolidate (credit) it.
//!
//! Interest is booked as a single row, the net amount: on the backing account
//! for a deposit, on the account itself for a current account. The gross and
//! the withholding are recorded in the row's note.
//!
//! The pure engine ([`compute_interest`]) does the day-by-day arithmetic on
//! the effective balance series; this service builds that series from the
//! ledger, enforces access on both the deposit and its backing account, and
//! (on consolidation) persists the credit.

use chrono::{Duration, NaiveDate};
use pfm_domain::{
    can_see, can_write, compute_interest, is_period_too_long, Account, AccountKind, CategoryKind,
    DailyBalance, InterestResult, Role, Transaction,
};
use pfm_repo::{
    AccountsRepo, CategoriesRepo, RegisterFilters, SharesRepo, SqlxAccountsRepo, SqlxAuthRepo,
    SqlxCategoriesRepo, SqlxSharesRepo, SqlxTransactionsRepo, Storage, TransactionsRepo, UsersRepo,
};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum DepositError {
    #[error("account not found")]
    AccountNotFound,
    #[error("forbidden")]
    Forbidden,
    #[error("account does not bear interest")]
    NotADeposit,
    #[error("deposit has no backing account")]
    MissingBacking,
    #[error("account has no rate set")]
    MissingRate,
    #[error("validation error: {0}")]
    Validation(String),
    #[error("internal error: {0}")]
    Internal(String),
}

/// The outcome of a deposit-interest consolidation (credited or previewed).
#[derive(Debug, Clone)]
pub struct DepositInterestOutcome {
    /// Total gross interest accrued over the period, in cents.
    pub gross_cents: i64,
    /// The 26 % withholding, in cents.
    pub withholding_cents: i64,
    /// The net amount credited (to the linked current account for a deposit, to
    /// the account itself for a current account), in cents.
    pub net_cents: i64,
    /// The first day of the computed period.
    pub from: NaiveDate,
    /// The last day of the computed period.
    pub to: NaiveDate,
}

/// The account interest is computed on.
struct InterestTarget {
    account: Account,
    /// The backing account of a deposit; `None` for a current account.
    primary: Option<Account>,
    rate_bps: i64,
}

pub struct DepositService {
    transactions: SqlxTransactionsRepo,
    accounts: SqlxAccountsRepo,
    users: SqlxAuthRepo,
    shares: SqlxSharesRepo,
    categories: SqlxCategoriesRepo,
}

impl DepositService {
    pub fn new(storage: &Storage) -> Self {
        Self {
            transactions: SqlxTransactionsRepo::new(storage),
            accounts: SqlxAccountsRepo::new(storage),
            users: SqlxAuthRepo::new(storage),
            shares: SqlxSharesRepo::new(storage),
            categories: SqlxCategoriesRepo::new(storage),
        }
    }

    /// Whether `actor_id` may read (`write == false`) or write the account.
    async fn check_access(
        &self,
        actor_id: &str,
        account: &Account,
        write: bool,
    ) -> Result<bool, DepositError> {
        if account.owner_id == actor_id {
            return Ok(true);
        }

        let actor = self
            .users
            .get_by_id(actor_id)
            .await
            .map_err(|e| DepositError::Internal(e.to_string()))?
            .ok_or_else(|| DepositError::Internal("actor not found".into()))?;

        if actor.role == Role::Admin {
            return Ok(true);
        }

        let share = self
            .shares
            .get(&account.id, actor_id)
            .await
            .map_err(|e| DepositError::Internal(e.to_string()))?;

        if !write {
            Ok(can_see(
                actor.role,
                actor_id,
                &account.owner_id,
                share.is_some(),
            ))
        } else {
            Ok(can_write(
                actor.role,
                actor_id,
                &account.owner_id,
                share.map(|s| s.level),
            ))
        }
    }

    /// Load an account by id and enforce the actor's access.
    async fn load_checked(
        &self,
        actor_id: &str,
        account_id: &str,
        write: bool,
    ) -> Result<Account, DepositError> {
        let account = self
            .accounts
            .get_by_id(account_id)
            .await
            .map_err(|e| DepositError::Internal(e.to_string()))?
            .ok_or(DepositError::AccountNotFound)?;

        if !self.check_access(actor_id, &account, write).await? {
            return Err(DepositError::Forbidden);
        }
        Ok(account)
    }

    /// Load the interest-bearing account and enforce the actor's access.
    ///
    /// A deposit always requires write access on both itself and its backing
    /// account. A current account requires write access only to book the
    /// interest (`write`): previewing it reveals nothing beyond its register.
    async fn load_target(
        &self,
        actor_id: &str,
        account_id: &str,
        write: bool,
    ) -> Result<InterestTarget, DepositError> {
        let account = self.load_checked(actor_id, account_id, false).await?;
        if account.kind == AccountKind::Current {
            if write && !self.check_access(actor_id, &account, true).await? {
                return Err(DepositError::Forbidden);
            }
            // A zero rate is how an account stops bearing interest.
            let rate_bps = account
                .rate_pct_bps
                .filter(|r| *r > 0)
                .ok_or(DepositError::MissingRate)?;
            return Ok(InterestTarget {
                account,
                primary: None,
                rate_bps,
            });
        }

        let deposit = account;
        if !self.check_access(actor_id, &deposit, true).await? {
            return Err(DepositError::Forbidden);
        }
        if deposit.kind != AccountKind::Deposit {
            return Err(DepositError::NotADeposit);
        }
        let Some(primary_id) = deposit.primary_account_id.clone() else {
            return Err(DepositError::MissingBacking);
        };
        let rate = deposit.rate_pct_bps.ok_or(DepositError::MissingRate)?;

        let primary = self.load_checked(actor_id, &primary_id, true).await?;

        Ok(InterestTarget {
            account: deposit,
            primary: Some(primary),
            rate_bps: rate,
        })
    }

    /// Build the per-day closing-balance series for `account` over `[from, to]`.
    ///
    /// The opening balance is the account's `start_balance_cents` plus the sum
    /// of all transactions dated strictly before `from`. Each day's closing
    /// balance is the running total after applying that day's transactions.
    fn daily_balances(
        from: NaiveDate,
        to: NaiveDate,
        rows: &[Transaction],
        opening: i64,
    ) -> Vec<DailyBalance> {
        let mut result = Vec::with_capacity((to - from).num_days() as usize + 1);
        let mut balance = opening;
        let mut tx_idx = 0usize;
        let mut day = from;

        while day <= to {
            while tx_idx < rows.len() && rows[tx_idx].date == day {
                balance += rows[tx_idx].cents;
                tx_idx += 1;
            }
            result.push(DailyBalance {
                date: day,
                balance_cents: balance,
            });
            day += Duration::days(1);
        }

        result
    }

    /// Idempotency key (`client_id`) of the row booking an account's interest
    /// for a period. Fits the 64-character column with a UUID id.
    fn interest_key(account_id: &str, from: NaiveDate, to: NaiveDate) -> String {
        format!(
            "int:{account_id}:{}:{}",
            from.format("%Y-%m-%d"),
            to.format("%Y-%m-%d")
        )
    }

    /// Pair id under which earlier versions booked a deposit's interest: the
    /// gross on the deposit plus the net on its backing account, which counted
    /// the same interest twice.
    fn legacy_pair_id(account_id: &str, from: NaiveDate, to: NaiveDate) -> String {
        format!(
            "dep:{account_id}:{}:{}",
            from.format("%Y-%m-%d"),
            to.format("%Y-%m-%d")
        )
    }

    /// Compute the interest over `[from, to]` for the given account.
    ///
    /// On a current account the bank balance counts: money set aside in piggy
    /// banks still earns and overdrawn days earn nothing. Whatever was already
    /// booked for this same period is ignored, so a re-run is stable.
    async fn compute(
        &self,
        target: &InterestTarget,
        from: NaiveDate,
        to: NaiveDate,
    ) -> Result<InterestResult, DepositError> {
        let account = &target.account;
        let effective_from = from.max(account.start_date);
        let effective_to = to.max(effective_from);
        if is_period_too_long(effective_from, effective_to) {
            return Err(DepositError::Validation("period too long".into()));
        }

        let is_current = account.kind == AccountKind::Current;
        let filters = RegisterFilters {
            vacct_included: is_current.then(Vec::new),
            ..Default::default()
        };

        let pre_sum = self
            .transactions
            .sum_cents_before_filtered(
                &account.id,
                effective_from,
                filters.vacct_included.as_deref(),
            )
            .await
            .map_err(|e| DepositError::Internal(e.to_string()))?;
        let opening = account.start_balance_cents + pre_sum;

        let mut rows = self
            .transactions
            .list_for_register(&account.id, effective_from, effective_to, &filters)
            .await
            .map_err(|e| DepositError::Internal(e.to_string()))?;
        let own_key = Self::interest_key(&account.id, from, effective_to);
        let legacy_pair = Self::legacy_pair_id(&account.id, from, effective_to);
        rows.retain(|t| t.client_id != own_key && t.pair_id.as_ref() != Some(&legacy_pair));

        let mut balances = Self::daily_balances(effective_from, effective_to, &rows, opening);
        if is_current {
            for day in &mut balances {
                day.balance_cents = day.balance_cents.max(0);
            }
        }
        Ok(compute_interest(&balances, target.rate_bps))
    }

    /// Credit the net interest earned by the target for `[from, to]`.
    /// Re-running the same period refreshes the amount of the existing row
    /// (keeping any category or description the user changed) and replaces the
    /// pair an earlier version may have booked.
    async fn book_interest(
        &self,
        actor_id: &str,
        target: &InterestTarget,
        from: NaiveDate,
        to: NaiveDate,
        result: &InterestResult,
    ) -> Result<(), DepositError> {
        fn internal(e: impl std::fmt::Display) -> DepositError {
            DepositError::Internal(e.to_string())
        }
        let account = &target.account;
        let credited = target.primary.as_ref().unwrap_or(account);

        let legacy_pair = Self::legacy_pair_id(&account.id, from, to);
        let legacy = self
            .transactions
            .get_transfer_legs(&legacy_pair)
            .await
            .map_err(internal)?;
        // Never touch rows on an account the actor was not authorised on.
        if legacy
            .iter()
            .any(|t| t.account_id != account.id && t.account_id != credited.id)
        {
            return Err(DepositError::Validation(
                "the interest of this period was booked on another account".into(),
            ));
        }

        let italian = self
            .users
            .get_by_id(actor_id)
            .await
            .map_err(internal)?
            .is_some_and(|u| u.locale.starts_with("it"));
        let amount = |cents: i64| {
            let sep = if italian { ',' } else { '.' };
            format!("{}{sep}{:02}", cents / 100, cents % 100)
        };
        let (gross, tax) = (amount(result.gross_cents), amount(result.withholding_cents));
        let title = match (italian, target.primary.is_some()) {
            (true, true) => "Interessi deposito",
            (true, false) => "Interessi",
            (false, true) => "Deposit interest",
            (false, false) => "Interest",
        };
        let note = if italian {
            format!("lordo {gross}, ritenuta {tax}")
        } else {
            format!("gross {gross}, withholding {tax}")
        };

        let key = Self::interest_key(&account.id, from, to);
        if let Some(mut row) = self
            .transactions
            .find_by_client_id(&key)
            .await
            .map_err(internal)?
        {
            // The row may have been moved since: never write to an account the
            // actor was not authorised on.
            if row.account_id != credited.id {
                return Err(DepositError::Validation(
                    "the interest of this period was moved to another account".into(),
                ));
            }
            row.cents = result.net_cents;
            row.note = Some(note);
            self.transactions.update(&row).await.map_err(internal)?;
            return self.drop_legacy_pair(&legacy_pair, &legacy).await;
        }

        let category_id = self
            .categories
            .list()
            .await
            .map_err(internal)?
            .into_iter()
            .find(|c| c.is_fallback && c.kind == CategoryKind::In)
            .map(|c| c.id);
        self.transactions
            .create(&Transaction {
                id: String::new(),
                client_id: key,
                account_id: credited.id.clone(),
                date: to,
                cents: result.net_cents,
                description: Some(format!(
                    "{title} {} - {}",
                    from.format("%Y-%m-%d"),
                    to.format("%Y-%m-%d")
                )),
                category_id,
                note: Some(note),
                pair_id: None,
                rec_id: None,
                rule_id: None,
                override_: None,
                computed: None,
                vacct_id: None,
                import_hash: None,
                created_by: actor_id.to_string(),
                created_at: String::new(),
                updated_at: String::new(),
            })
            .await
            .map_err(internal)?;
        self.drop_legacy_pair(&legacy_pair, &legacy).await
    }

    /// Delete the superseded pair, after the row replacing it was written: if
    /// this step fails, running the period again completes it.
    async fn drop_legacy_pair(
        &self,
        pair_id: &str,
        legs: &[Transaction],
    ) -> Result<(), DepositError> {
        if legs.is_empty() {
            return Ok(());
        }
        self.transactions
            .delete_transfer_pair(pair_id)
            .await
            .map_err(|e| DepositError::Internal(e.to_string()))
    }

    /// Preview the interest accrued over `[from, to]` without writing anything.
    pub async fn preview_interest(
        &self,
        actor_id: &str,
        account_id: &str,
        from: NaiveDate,
        to: NaiveDate,
    ) -> Result<InterestResult, DepositError> {
        let target = self.load_target(actor_id, account_id, false).await?;
        if from > to {
            return Err(DepositError::Validation("from must be <= to".into()));
        }
        self.compute(&target, from, to).await
    }

    /// Compute the interest over `[from, to]` and, when `dry_run` is false and
    /// the net is positive, credit the net (after the 26 % withholding): on the
    /// backing account for a deposit, whose own balance does not change, or on
    /// the account itself for a current account.
    pub async fn consolidate_interest(
        &self,
        actor_id: &str,
        account_id: &str,
        from: NaiveDate,
        to: NaiveDate,
        dry_run: bool,
    ) -> Result<DepositInterestOutcome, DepositError> {
        let target = self.load_target(actor_id, account_id, true).await?;
        if from > to {
            return Err(DepositError::Validation("from must be <= to".into()));
        }

        let result = self.compute(&target, from, to).await?;
        if !dry_run && result.net_cents > 0 {
            let effective_to = to.max(from.max(target.account.start_date));
            self.book_interest(actor_id, &target, from, effective_to, &result)
                .await?;
        }

        Ok(DepositInterestOutcome {
            gross_cents: result.gross_cents,
            withholding_cents: result.withholding_cents,
            net_cents: result.net_cents,
            from,
            to,
        })
    }
}
