//! Subscriptions (PRD M2, T6.2.2): a fee that renews every month or every year. A subscription is
//! an item of kind `module:budget-subscription` with a detail row in `subscriptions`; its fee is
//! written to a budget category (K2) once on each renewal day, and its creator is reminded a few
//! days before.
//!
//! A sweep runs every quarter hour. For each live subscription it looks at its creator's calendar
//! day:
//! - **Charge:** each renewal day from [`CATCH_UP_DAYS`] ago to today (not before the subscription
//!   was created) is recorded in `subscription_renewals` and written to the category as a tracker
//!   entry in one transaction, so a fee is written exactly once even when sweeps overlap or the
//!   server was down for a day. The entry is written as the creator, so it needs their EDIT on the
//!   category; without it (category deleted, rights removed, module off) the charge is skipped.
//! - **Reminder:** from [`REMINDER_HOUR`] on the day `remind_days` before the next renewal, a
//!   [`SubscriptionRenewalDue`] event is published once per renewal, and only while the creator
//!   can still view the subscription (V9, M1); the notification center delivers it (BL3).
//!
//! The renewal days are a pure function of the first renewal: the n-th renewal is n months (or n
//! years) after it, moved to the month's last day when the month is shorter, so a subscription
//! renewing on the 31st renews on 28 February and again on 31 March.

use std::collections::HashMap;
use std::str::FromStr;

use access::{PermissionService, Perms};
use chrono::{DateTime, Datelike, Duration, Months, NaiveDate, NaiveTime, TimeZone, Timelike, Utc};
use chrono_tz::Tz;
use identity::{IdentityService, UserId};
use items::Validate as _;
use items::{
    CreateItemRequest, Item, ItemFilter, ItemsAccessContext, ItemsService, TeamPlacementRequest,
};
use kernel::event::DomainEvent;
use kernel::validation::{FieldError, FieldErrorCode, ValidationErrors};
use kernel::{AppError, PageParams, PageRequest, SharedClock};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use tracking::{CreateEntryRequest, TrackerEntries};
use ts_rs::TS;
use uuid::Uuid;

use crate::budget::BUDGET_KIND;

/// The subscription item kind; it belongs to the budget module (M1).
pub const SUBSCRIPTION_KIND: &str = "module:budget-subscription";
/// Every quarter hour (6-field cron, UTC).
pub const SWEEP_CRON: &str = "0 */15 * * * *";
/// Reminders go out from this local hour on.
pub const REMINDER_HOUR: u32 = 9;
/// How many days late a missed charge is still written (after an outage).
pub const CATCH_UP_DAYS: i64 = 2;
/// The most days ahead a reminder may be set.
pub const MAX_REMIND_DAYS: u8 = 30;
/// The most subscriptions one list returns.
pub const SUBSCRIPTION_LIMIT: u32 = kernel::pagination::MAX_LIMIT;

/// How often a subscription renews.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "SubscriptionEvery")]
pub enum Every {
    Month,
    Year,
}

impl Every {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Month => "month",
            Self::Year => "year",
        }
    }

    fn parse(value: &str) -> Option<Self> {
        match value {
            "month" => Some(Self::Month),
            "year" => Some(Self::Year),
            _ => None,
        }
    }

    const fn months(self) -> u32 {
        match self {
            Self::Month => 1,
            Self::Year => 12,
        }
    }
}

/// The `n`-th renewal after `first` (`n = 0` is `first`); `None` past the calendar's end.
#[must_use]
pub fn renewal(first: NaiveDate, every: Every, n: u32) -> Option<NaiveDate> {
    first.checked_add_months(Months::new(n.checked_mul(every.months())?))
}

/// Renewals before `date` are at most this many: the count to skip before looking.
fn renewals_before(first: NaiveDate, every: Every, date: NaiveDate) -> u32 {
    let index = |day: NaiveDate| i64::from(day.year()) * 12 + i64::from(day.month0());
    let whole = (index(date) - index(first)) / i64::from(every.months());
    u32::try_from(whole - 1).unwrap_or(0)
}

/// The renewal days in `from..=to`, in order.
#[must_use]
pub fn renewals_between(
    first: NaiveDate,
    every: Every,
    from: NaiveDate,
    to: NaiveDate,
) -> Vec<NaiveDate> {
    let mut days = Vec::new();
    let mut n = renewals_before(first, every, from);
    while let Some(day) = renewal(first, every, n) {
        if day > to {
            break;
        }
        if day >= from {
            days.push(day);
        }
        n += 1;
    }
    days
}

/// The first renewal on or after `date`.
#[must_use]
pub fn next_renewal(first: NaiveDate, every: Every, date: NaiveDate) -> Option<NaiveDate> {
    let mut n = renewals_before(first, every, date);
    loop {
        let day = renewal(first, every, n)?;
        if day >= date {
            return Some(day);
        }
        n += 1;
    }
}

/// `POST /budget/subscriptions` body.
#[derive(Debug, Clone, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct CreateSubscriptionRequest {
    pub name: String,
    /// The fee, a decimal string in TL.
    #[serde(with = "rust_decimal::serde::str")]
    #[ts(type = "string")]
    pub amount: Decimal,
    pub every: Every,
    /// The first renewal day; later ones follow it (`YYYY-MM-DD`).
    #[ts(type = "string")]
    pub first_renewal: NaiveDate,
    /// The budget category the fee is written to.
    pub category_id: Uuid,
    /// Days before a renewal to remind (0–30, 0 is the day itself); no reminder when absent.
    #[serde(default)]
    #[ts(optional)]
    pub remind_days: Option<u8>,
    /// A team's subscription; personal when absent (V12).
    #[serde(default)]
    #[ts(optional)]
    pub team: Option<TeamPlacementRequest>,
}

/// A subscription with its next renewal, in the caller's calendar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct Subscription {
    pub item: Item,
    #[serde(with = "rust_decimal::serde::str")]
    #[ts(type = "string")]
    pub amount: Decimal,
    pub every: Every,
    #[ts(type = "string")]
    pub first_renewal: NaiveDate,
    #[ts(type = "string | null")]
    pub next_renewal: Option<NaiveDate>,
    pub category_id: Uuid,
    pub remind_days: Option<u8>,
}

/// A subscription's renewal is coming (published in the sweep's transaction).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubscriptionRenewalDue {
    pub subscription_id: Uuid,
    pub user_id: Uuid,
    pub title: String,
    #[serde(with = "rust_decimal::serde::str")]
    pub amount: Decimal,
    pub renewal_date: NaiveDate,
}

impl DomainEvent for SubscriptionRenewalDue {
    const EVENT_TYPE: &'static str = "finance.subscription_renewal_due";
}

/// What one sweep did.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct SweepReport {
    pub charged: u32,
    pub reminded: u32,
}

#[derive(sqlx::FromRow)]
struct SubscriptionRow {
    item_id: Uuid,
    category_id: Uuid,
    amount: Decimal,
    every: String,
    first_renewal: NaiveDate,
    remind_days: Option<i16>,
    charged_by: Uuid,
    created_at: DateTime<Utc>,
}

struct Plan {
    id: Uuid,
    category: Uuid,
    amount: Decimal,
    every: Every,
    first: NaiveDate,
    remind_days: Option<u8>,
    charged_by: Uuid,
    created_at: DateTime<Utc>,
}

impl TryFrom<SubscriptionRow> for Plan {
    type Error = AppError;

    fn try_from(row: SubscriptionRow) -> Result<Self, AppError> {
        let every = Every::parse(&row.every)
            .ok_or_else(|| AppError::Internal(format!("unknown renewal {}", row.every).into()))?;
        Ok(Self {
            id: row.item_id,
            category: row.category_id,
            amount: row.amount,
            every,
            first: row.first_renewal,
            remind_days: row.remind_days.and_then(|days| u8::try_from(days).ok()),
            charged_by: row.charged_by,
            created_at: row.created_at,
        })
    }
}

const COLUMNS: &str = "item_id, category_id, amount, every, first_renewal, remind_days, \
                       charged_by, created_at";

fn internal(err: impl std::error::Error + Send + Sync + 'static) -> AppError {
    AppError::Internal(Box::new(err))
}

fn check(request: &CreateSubscriptionRequest) -> Result<(), AppError> {
    let mut errors = ValidationErrors::new();
    if request.amount <= Decimal::ZERO || request.amount >= Decimal::from(10_i64.pow(15)) {
        errors.push(FieldError::new(
            "amount",
            FieldErrorCode::OutOfRange,
            "must be positive and below 10^15",
        ));
    }
    if request.amount.normalize().scale() > 4 {
        errors.push(FieldError::new(
            "amount",
            FieldErrorCode::Invalid,
            "at most 4 decimal places",
        ));
    }
    if request
        .remind_days
        .is_some_and(|days| days > MAX_REMIND_DAYS)
    {
        errors.push(FieldError::new(
            "remind_days",
            FieldErrorCode::OutOfRange,
            format!("at most {MAX_REMIND_DAYS}"),
        ));
    }
    errors.into_result()
}

/// The subscription service. Cheap to clone.
#[derive(Clone)]
pub struct Subscriptions {
    pub pool: PgPool,
    pub clock: SharedClock,
    pub permissions: PermissionService<ItemsAccessContext>,
    pub items: ItemsService,
    pub trackers: TrackerEntries,
    pub identity: IdentityService,
}

impl Subscriptions {
    async fn timezone(&self, user: Uuid) -> Result<Tz, AppError> {
        let user = self.identity.current_user(UserId::from_uuid(user)).await?;
        Tz::from_str(&user.timezone).map_err(|err| AppError::Internal(err.to_string().into()))
    }

    async fn today(&self, user: Uuid) -> Result<NaiveDate, AppError> {
        Ok(recurrence::local_date(
            self.clock.now(),
            self.timezone(user).await?,
        ))
    }

    /// Creates a subscription whose fee goes to `category_id`, a budget category the caller may
    /// edit (M2).
    ///
    /// # Errors
    /// [`AppError::Validation`] for a bad name, fee or reminder, a category that is not a budget
    /// category, or while the module is off; [`AppError::NotFound`] for a category the caller
    /// cannot see, [`AppError::Forbidden`] for one they cannot edit; team placement errors as for
    /// any team item; [`AppError::Internal`].
    pub async fn create(
        &self,
        actor: Uuid,
        request: CreateSubscriptionRequest,
    ) -> Result<Subscription, AppError> {
        check(&request)?;
        let category = self.items.get(actor, request.category_id).await?;
        if category.kind != BUDGET_KIND {
            let mut errors = ValidationErrors::new();
            errors.push(FieldError::new(
                "category_id",
                FieldErrorCode::Invalid,
                "not a budget category",
            ));
            return Err(errors.into());
        }
        self.permissions
            .require(&self.pool, actor, category.id, Perms::EDIT)
            .await?;
        let new_item = CreateItemRequest {
            kind: SUBSCRIPTION_KIND.into(),
            title: request.name,
            description: None,
        }
        .validate()?;
        let now = self.clock.now();
        let mut tx = self.pool.begin().await.map_err(internal)?;
        let item = self
            .items
            .create_placed_in(&mut tx, actor, new_item, request.team)
            .await?;
        sqlx::query(
            "INSERT INTO subscriptions (item_id, category_id, amount, every, first_renewal,
                                        remind_days, charged_by, created_at, updated_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $8)",
        )
        .bind(item.id)
        .bind(category.id)
        .bind(request.amount)
        .bind(request.every.as_str())
        .bind(request.first_renewal)
        .bind(request.remind_days.map(i16::from))
        .bind(actor)
        .bind(now)
        .execute(&mut *tx)
        .await
        .map_err(internal)?;
        tx.commit().await.map_err(internal)?;
        let today = self.today(actor).await?;
        Ok(Subscription {
            next_renewal: next_renewal(request.first_renewal, request.every, today),
            item,
            amount: request.amount.normalize(),
            every: request.every,
            first_renewal: request.first_renewal,
            category_id: category.id,
            remind_days: request.remind_days,
        })
    }

    /// The subscriptions the caller can see, soonest renewal first.
    ///
    /// # Errors
    /// [`AppError::Internal`].
    pub async fn list(&self, actor: Uuid) -> Result<Vec<Subscription>, AppError> {
        let page = PageRequest::from_params(PageParams {
            limit: Some(SUBSCRIPTION_LIMIT),
            cursor: None,
        })?;
        let filter = ItemFilter {
            kinds: Some(vec![SUBSCRIPTION_KIND.into()]),
            ..ItemFilter::default()
        };
        let found = self.items.filter_items(actor, &filter, &page).await?.items;
        let ids: Vec<Uuid> = found.iter().map(|item| item.id).collect();
        let rows = sqlx::query_as::<_, SubscriptionRow>(sqlx::AssertSqlSafe(format!(
            "SELECT {COLUMNS} FROM subscriptions WHERE item_id = ANY($1)"
        )))
        .bind(&ids)
        .fetch_all(&self.pool)
        .await
        .map_err(internal)?;
        let mut plans: HashMap<Uuid, Plan> = HashMap::new();
        for row in rows {
            let plan = Plan::try_from(row)?;
            plans.insert(plan.id, plan);
        }
        let today = self.today(actor).await?;
        let mut list: Vec<Subscription> = found
            .into_iter()
            .filter_map(|item| {
                let plan = plans.remove(&item.id)?;
                Some(Subscription {
                    next_renewal: next_renewal(plan.first, plan.every, today),
                    item,
                    amount: plan.amount.normalize(),
                    every: plan.every,
                    first_renewal: plan.first,
                    category_id: plan.category,
                    remind_days: plan.remind_days,
                })
            })
            .collect();
        list.sort_by_cached_key(|s| {
            (
                s.next_renewal.unwrap_or(NaiveDate::MAX),
                s.item.title.to_lowercase(),
                s.item.id,
            )
        });
        Ok(list)
    }

    /// Writes the fees and sends the reminders that came due (see the module docs).
    ///
    /// # Errors
    /// [`AppError::Internal`] on database errors; a subscription that cannot be charged or
    /// reminded is skipped.
    pub async fn sweep(&self) -> Result<SweepReport, AppError> {
        let rows = sqlx::query_as::<_, SubscriptionRow>(sqlx::AssertSqlSafe(format!(
            "SELECT {COLUMNS} FROM subscriptions ORDER BY item_id"
        )))
        .fetch_all(&self.pool)
        .await
        .map_err(internal)?;
        let ids: Vec<Uuid> = rows.iter().map(|row| row.item_id).collect();
        // Archived and trashed subscriptions are cancelled: nothing is charged or reminded.
        let live: HashMap<Uuid, Item> = self
            .items
            .active_items_for_jobs(&ids)
            .await?
            .into_iter()
            .map(|item| (item.id, item))
            .collect();
        let now = self.clock.now();
        let mut zones: HashMap<Uuid, Tz> = HashMap::new();
        let mut report = SweepReport::default();
        for row in rows {
            let plan = Plan::try_from(row)?;
            let Some(item) = live.get(&plan.id) else {
                continue;
            };
            let zone = match zones.get(&plan.charged_by) {
                Some(zone) => *zone,
                None => match self.timezone(plan.charged_by).await {
                    Ok(zone) => *zones.entry(plan.charged_by).or_insert(zone),
                    // A deleted account: nobody to charge or remind.
                    Err(AppError::NotFound) => continue,
                    Err(err) => return Err(err),
                },
            };
            let today = recurrence::local_date(now, zone);
            let created = recurrence::local_date(plan.created_at, zone);
            let from = created.max(today - Duration::days(CATCH_UP_DAYS));
            for day in renewals_between(plan.first, plan.every, from, today) {
                if self.charge(&plan, day, today, zone).await? {
                    report.charged += 1;
                }
            }
            if self.remind(&plan, item, now, zone).await? {
                report.reminded += 1;
            }
        }
        Ok(report)
    }

    /// Writes the fee of the renewal on `day` once; whether it was written now.
    async fn charge(
        &self,
        plan: &Plan,
        day: NaiveDate,
        today: NaiveDate,
        zone: Tz,
    ) -> Result<bool, AppError> {
        let now = self.clock.now();
        let mut tx = self.pool.begin().await.map_err(internal)?;
        sqlx::query(
            "INSERT INTO subscription_renewals (subscription_id, renewal_date)
             VALUES ($1, $2) ON CONFLICT DO NOTHING",
        )
        .bind(plan.id)
        .bind(day)
        .execute(&mut *tx)
        .await
        .map_err(internal)?;
        let charged: Option<DateTime<Utc>> = sqlx::query_scalar(
            "SELECT charged_at FROM subscription_renewals
             WHERE subscription_id = $1 AND renewal_date = $2 FOR UPDATE",
        )
        .bind(plan.id)
        .bind(day)
        .fetch_one(&mut *tx)
        .await
        .map_err(internal)?;
        if charged.is_some() {
            return Ok(false);
        }
        // A missed day's fee is dated on that day, at noon.
        let occurred_at = if day == today {
            now
        } else {
            zone.from_local_datetime(&day.and_time(NaiveTime::MIN + Duration::hours(12)))
                .earliest()
                .map_or(now, |at| at.with_timezone(&Utc))
        };
        let entry = self
            .trackers
            .add_in(
                &mut tx,
                plan.charged_by,
                plan.category,
                CreateEntryRequest {
                    value: plan.amount,
                    occurred_at: Some(occurred_at),
                    note: None,
                },
            )
            .await;
        let entry = match entry {
            Ok(entry) => entry,
            Err(AppError::Internal(err)) => return Err(AppError::Internal(err)),
            // The category is gone, in the trash, or no longer the creator's to edit.
            Err(_) => {
                tracing::info!(subscription = %plan.id, "subscription charge skipped");
                return Ok(false);
            }
        };
        sqlx::query(
            "UPDATE subscription_renewals SET charged_at = $3, entry_id = $4
             WHERE subscription_id = $1 AND renewal_date = $2",
        )
        .bind(plan.id)
        .bind(day)
        .bind(now)
        .bind(entry.id)
        .execute(&mut *tx)
        .await
        .map_err(internal)?;
        tx.commit().await.map_err(internal)?;
        Ok(true)
    }

    /// Announces the next renewal once, from [`REMINDER_HOUR`] on its reminder day; whether it
    /// was announced now.
    async fn remind(
        &self,
        plan: &Plan,
        item: &Item,
        now: DateTime<Utc>,
        zone: Tz,
    ) -> Result<bool, AppError> {
        let Some(days) = plan.remind_days else {
            return Ok(false);
        };
        let local = now.with_timezone(&zone);
        let today = local.date_naive();
        let created = recurrence::local_date(plan.created_at, zone);
        let Some(renewal_date) = next_renewal(plan.first, plan.every, today) else {
            return Ok(false);
        };
        let remind_on = renewal_date - Duration::days(i64::from(days));
        if today < remind_on || local.hour() < REMINDER_HOUR || remind_on < created {
            return Ok(false);
        }
        // V9, M1: only while the creator can still see it (the module is on for its owner).
        match self.items.get(plan.charged_by, plan.id).await {
            Ok(_) => {}
            Err(AppError::NotFound) => return Ok(false),
            Err(err) => return Err(err),
        }
        let mut tx = self.pool.begin().await.map_err(internal)?;
        let fresh = sqlx::query(
            "INSERT INTO subscription_renewals (subscription_id, renewal_date, reminded_at)
             VALUES ($1, $2, $3)
             ON CONFLICT (subscription_id, renewal_date) DO UPDATE
                 SET reminded_at = EXCLUDED.reminded_at
                 WHERE subscription_renewals.reminded_at IS NULL",
        )
        .bind(plan.id)
        .bind(renewal_date)
        .bind(now)
        .execute(&mut *tx)
        .await
        .map_err(internal)?
        .rows_affected()
            > 0;
        if !fresh {
            return Ok(false);
        }
        let event = SubscriptionRenewalDue {
            subscription_id: plan.id,
            user_id: plan.charged_by,
            title: item.title.clone(),
            amount: plan.amount.normalize(),
            renewal_date,
        };
        db::outbox::publish(&mut tx, &event)
            .await
            .map_err(internal)?;
        tx.commit().await.map_err(internal)?;
        Ok(true)
    }
}

/// The scheduled sweep.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SweepSubscriptions {}

impl jobs::Job for SweepSubscriptions {
    const KIND: &'static str = "finance.sweep_subscriptions";
    const MAX_ATTEMPTS: u32 = 1;
}

/// Schedules the subscription sweep (call from `app::run`).
///
/// # Errors
/// [`jobs::ScheduleError`] for a bad schedule.
pub fn register(
    (worker, scheduler): (&mut jobs::Worker, &mut jobs::Scheduler),
    subscriptions: Subscriptions,
) -> Result<(), jobs::ScheduleError> {
    worker.register(move |_: SweepSubscriptions, _| {
        let subscriptions = subscriptions.clone();
        async move {
            subscriptions
                .sweep()
                .await
                .map_err(|err| jobs::HandlerError::from(Box::new(err) as Box<_>))?;
            Ok(())
        }
    });
    scheduler.add(
        "finance-sweep-subscriptions",
        SWEEP_CRON,
        SweepSubscriptions {},
    )?;
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    #[test]
    fn a_monthly_renewal_keeps_its_day_and_falls_back_in_short_months() {
        let first = d(2026, 1, 31);
        assert_eq!(
            renewals_between(first, Every::Month, d(2026, 1, 1), d(2026, 4, 30)),
            [
                d(2026, 1, 31),
                d(2026, 2, 28),
                d(2026, 3, 31),
                d(2026, 4, 30)
            ]
        );
        assert_eq!(
            next_renewal(first, Every::Month, d(2026, 3, 1)),
            Some(d(2026, 3, 31))
        );
        assert_eq!(
            next_renewal(first, Every::Month, d(2026, 3, 31)),
            Some(d(2026, 3, 31))
        );
    }

    #[test]
    fn a_yearly_renewal_on_29_february_falls_back_to_the_28th() {
        let first = d(2028, 2, 29);
        assert_eq!(
            renewals_between(first, Every::Year, d(2028, 1, 1), d(2032, 12, 31)),
            [
                d(2028, 2, 29),
                d(2029, 2, 28),
                d(2030, 2, 28),
                d(2031, 2, 28),
                d(2032, 2, 29)
            ]
        );
    }

    #[test]
    fn nothing_renews_before_the_first_renewal() {
        let first = d(2026, 12, 15);
        assert!(renewals_between(first, Every::Month, d(2026, 12, 1), d(2026, 12, 14)).is_empty());
        assert_eq!(
            next_renewal(first, Every::Month, d(2026, 1, 1)),
            Some(first)
        );
    }

    proptest! {
        /// The days between two dates are exactly the renewals there, and the next renewal is the
        /// first of them (brute force over every renewal).
        #[test]
        fn renewals_match_a_brute_force_walk(
            first_offset in 0_i64..3000,
            from_offset in -400_i64..3000,
            span in 0_i64..800,
            yearly in any::<bool>(),
        ) {
            let base = d(2024, 1, 1);
            let first = base + Duration::days(first_offset);
            let from = base + Duration::days(from_offset);
            let to = from + Duration::days(span);
            let every = if yearly { Every::Year } else { Every::Month };
            let all: Vec<NaiveDate> =
                (0..200).filter_map(|n| renewal(first, every, n)).collect();
            let expected: Vec<NaiveDate> =
                all.iter().copied().filter(|day| *day >= from && *day <= to).collect();
            prop_assert_eq!(renewals_between(first, every, from, to), expected);
            prop_assert_eq!(
                next_renewal(first, every, from),
                all.iter().copied().find(|day| *day >= from)
            );
            for pair in all.windows(2) {
                prop_assert!(pair[0] < pair[1]);
            }
        }
    }
}
