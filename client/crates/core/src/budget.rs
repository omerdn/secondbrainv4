//! The budget module (T8.7.5, PRD `M1`, `M2`, `K2`, ADR-0025): which extra modules the user may
//! use, this month's spending per category against its limit, and subscriptions whose fee is
//! written to a category on the day they renew. Amounts stay [`Decimal`]s from the wire to the
//! screen; they are never floats.

use chrono::NaiveDate;
use rust_decimal::Decimal;

use crate::contracts::finance::{BudgetOverview, Every, Subscription};
use crate::contracts::items::ModuleState;
use crate::i18n::{Key, Language};
use crate::key;
use crate::state::{Query, Topic};

#[cfg(test)]
mod tests;

/// The kind of a budget category: a tracker in TL that must stay under its monthly limit.
pub const CATEGORY_KIND: &str = "module:budget";
/// The kind of a subscription.
pub const SUBSCRIPTION_KIND: &str = "module:budget-subscription";
/// The most days before a renewal a reminder can be (`M2`).
pub const MOST_REMIND_DAYS: u8 = 30;
/// The longest name the server takes.
pub const LONGEST_NAME: usize = 500;

/// The modules and whether the user may use them (`M1`).
pub fn modules() -> Query<Vec<ModuleState>> {
    Query::new("/modules").about(Topic::Modules)
}

/// The keys of the modules the user may use now.
pub fn available(modules: &[ModuleState]) -> Vec<String> {
    modules
        .iter()
        .filter(|module| module.available)
        .map(|module| module.key.clone())
        .collect()
}

/// This month's categories and totals. A 404 means the module is off.
pub fn overview() -> Query<BudgetOverview> {
    Query::new("/budget")
        .about(Topic::kind(CATEGORY_KIND))
        .about(Topic::Modules)
}

/// The subscriptions, soonest renewal first.
pub fn subscriptions() -> Query<Vec<Subscription>> {
    Query::new("/budget/subscriptions")
        .about(Topic::kind(SUBSCRIPTION_KIND))
        .about(Topic::Modules)
}

/// What is wrong with a field of a form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wrong {
    Required,
    InvalidNumber,
    Positive,
    InvalidDay,
    Remind,
    Category,
}

impl Wrong {
    /// Its text for a new category.
    pub fn category_text(self) -> Key {
        match self {
            Self::Required => key!("budget.errors.required"),
            Self::Positive => key!("budget.errors.positive"),
            _ => key!("budget.errors.invalidNumber"),
        }
    }

    /// Its text for a new subscription.
    pub fn subscription_text(self) -> Key {
        match self {
            Self::Required => key!("budget.subscriptions.errors.required"),
            Self::InvalidNumber => key!("budget.subscriptions.errors.invalidNumber"),
            Self::Positive => key!("budget.subscriptions.errors.positive"),
            Self::InvalidDay => key!("budget.subscriptions.errors.invalidDay"),
            Self::Remind => key!("budget.subscriptions.errors.remind"),
            Self::Category => key!("budget.subscriptions.errors.category"),
        }
    }
}

/// An amount of money the user typed, above zero. In Turkish a dot groups thousands.
pub fn money(typed: &str, language: Language) -> Result<Decimal, Wrong> {
    let value: Decimal = language
        .parse_money(typed)
        .and_then(|text| text.parse().ok())
        .ok_or(Wrong::InvalidNumber)?;
    if value <= Decimal::ZERO {
        return Err(Wrong::Positive);
    }
    Ok(value)
}

/// A new category's name and monthly limit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Category {
    pub name: String,
    pub limit: Decimal,
}

/// Which field of a form is wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Name,
    Amount,
    FirstRenewal,
    RemindDays,
    Category,
}

/// The category typed, or the field that is wrong.
pub fn category(name: &str, limit: &str, language: Language) -> Result<Category, (Field, Wrong)> {
    let name = name.trim();
    if name.is_empty() {
        return Err((Field::Name, Wrong::Required));
    }
    let limit = money(limit, language).map_err(|wrong| (Field::Amount, wrong))?;
    Ok(Category {
        name: name.to_owned(),
        limit,
    })
}

/// A new subscription as typed.
#[derive(Debug, Clone, Default)]
pub struct Typed<'a> {
    pub name: &'a str,
    pub amount: &'a str,
    pub first_renewal: Option<NaiveDate>,
    /// Something is typed in the date field that is no day.
    pub unfinished_day: bool,
    pub remind_days: &'a str,
    pub category: Option<uuid::Uuid>,
}

/// A new subscription, checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewSubscription {
    pub name: String,
    pub amount: Decimal,
    pub first_renewal: NaiveDate,
    /// No reminder when `None`.
    pub remind_days: Option<u8>,
    pub category: uuid::Uuid,
}

/// The subscription typed, or the first field that is wrong.
pub fn subscription(
    typed: &Typed<'_>,
    language: Language,
) -> Result<NewSubscription, (Field, Wrong)> {
    let name = typed.name.trim();
    if name.is_empty() {
        return Err((Field::Name, Wrong::Required));
    }
    let amount = money(typed.amount, language).map_err(|wrong| (Field::Amount, wrong))?;
    let first_renewal = match typed.first_renewal {
        Some(day) if !typed.unfinished_day => day,
        _ => return Err((Field::FirstRenewal, Wrong::InvalidDay)),
    };
    let remind = typed.remind_days.trim();
    let remind_days = if remind.is_empty() {
        None
    } else {
        let days = remind
            .bytes()
            .all(|byte| byte.is_ascii_digit())
            .then(|| remind.parse::<u8>().ok())
            .flatten()
            .filter(|days| *days <= MOST_REMIND_DAYS)
            .ok_or((Field::RemindDays, Wrong::Remind))?;
        Some(days)
    };
    let category = typed.category.ok_or((Field::Category, Wrong::Category))?;
    Ok(NewSubscription {
        name: name.to_owned(),
        amount,
        first_renewal,
        remind_days,
        category,
    })
}

/// The category a new subscription goes to: the one chosen, or the only one there is.
pub fn chosen_category(
    chosen: Option<uuid::Uuid>,
    categories: &[uuid::Uuid],
) -> Option<uuid::Uuid> {
    chosen
        .filter(|id| categories.contains(id))
        .or(match categories {
            [only] => Some(*only),
            _ => None,
        })
}

/// An amount in TL in the language's way of writing it: `1.250,5 TL`. Never rounded.
pub fn amount_text(value: Decimal, language: Language) -> String {
    let plain = value.normalize().to_string();
    let (sign, digits) = plain
        .strip_prefix('-')
        .map_or(("", plain.as_str()), |digits| ("-", digits));
    let (whole, decimals) = digits.split_once('.').unwrap_or((digits, ""));
    let (group, mark) = match language {
        Language::Turkish => ('.', ','),
        Language::English => (',', '.'),
    };
    let mut grouped = String::new();
    for (index, digit) in whole.chars().enumerate() {
        if index > 0 && (whole.len() - index) % 3 == 0 {
            grouped.push(group);
        }
        grouped.push(digit);
    }
    if decimals.is_empty() {
        format!("{sign}{grouped} TL")
    } else {
        format!("{sign}{grouped}{mark}{decimals} TL")
    }
}

/// How full a category's bar is, 0 to 1.
pub fn share(spent: Option<Decimal>, limit: Decimal) -> f32 {
    if limit <= Decimal::ZERO {
        return 0.0;
    }
    let spent = spent.unwrap_or_default().max(Decimal::ZERO);
    let share = (spent / limit).min(Decimal::ONE);
    // Only for drawing the bar: the amounts themselves stay decimals.
    share.to_string().parse().unwrap_or_default()
}

/// The fee and how often it is paid: `59,99 TL / ay`.
pub fn fee_text(subscription: &Subscription, language: Language) -> String {
    let amount = amount_text(subscription.amount, language);
    let key = match subscription.every {
        Every::Month => key!("budget.subscriptions.per.month"),
        Every::Year => key!("budget.subscriptions.per.year"),
    };
    language.fill(key, &[("amount", &amount)])
}

/// Where the fee goes and when the user is reminded: `Market kategorisine yazılır · 3 gün önce
/// hatırlatılır`. `category` is the name of its category, if the user sees it.
pub fn subscription_note(
    subscription: &Subscription,
    category: Option<&str>,
    language: Language,
) -> String {
    let mut parts = vec![match category {
        Some(name) => language.fill(key!("budget.subscriptions.into"), &[("name", name)]),
        None => language
            .text(key!("budget.subscriptions.noCategory"))
            .to_owned(),
    }];
    match subscription.remind_days {
        None => {}
        Some(0) => parts.push(
            language
                .text(key!("budget.subscriptions.remindSameDay"))
                .to_owned(),
        ),
        Some(days) => parts.push(language.count(
            key!("budget.subscriptions.remindBefore"),
            i64::from(days),
            &[],
        )),
    }
    parts.join(" · ")
}
