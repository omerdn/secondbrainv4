//! Goal templates (T8.7.7, PRD `ŞB1`–`ŞB3`): the gallery in its sections, a template's structure
//! in one line, what using one will make and on which days, and with whom one's own is shared.

use chrono::{Days, NaiveDate};
use uuid::Uuid;

use crate::contracts::templates::{
    Template, TemplateBody, TemplatePeriod, TemplateSource, TemplateVisibility,
    UpdateTemplateRequest,
};
use crate::i18n::{Key, Language, Locale};
use crate::key;
use crate::state::{Query, Topic};

#[cfg(test)]
mod tests;

/// The gallery, found by `typed` when it is not empty. Only templates the user may see come back
/// (`V9`).
pub fn templates(typed: &str) -> Query<Vec<Template>> {
    let typed = typed.trim();
    let query = Query::new("/templates");
    let query = if typed.is_empty() {
        query
    } else {
        query.param("q", typed)
    };
    query.about(Topic::Templates)
}

/// Where a template shows in the gallery; one's own shared ones apart from the kept ones (`ŞB3`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    System,
    Mine,
    Shared,
    Friend,
}

impl Section {
    const ALL: [Self; 4] = [Self::System, Self::Mine, Self::Shared, Self::Friend];

    pub fn text(self) -> Key {
        match self {
            Self::System => key!("templates.sources.system"),
            Self::Mine => key!("templates.sources.mine"),
            Self::Shared => key!("templates.sources.shared"),
            Self::Friend => key!("templates.sources.friend"),
        }
    }
}

pub fn section_of(template: &Template) -> Section {
    match template.source {
        TemplateSource::System => Section::System,
        TemplateSource::Friend => Section::Friend,
        TemplateSource::Mine if template.visibility == TemplateVisibility::Private => Section::Mine,
        TemplateSource::Mine => Section::Shared,
    }
}

/// The templates by section, in the gallery's order, empty sections left out.
pub fn by_section(templates: &[Template]) -> Vec<(Section, Vec<&Template>)> {
    Section::ALL
        .into_iter()
        .map(|section| {
            let in_it: Vec<&Template> = templates
                .iter()
                .filter(|template| section_of(template) == section)
                .collect();
            (section, in_it)
        })
        .filter(|(_, in_it)| !in_it.is_empty())
        .collect()
}

/// A template's structure in one line: "30 günlük hedef · 3 görev · 1 rutin".
pub fn summary(body: &TemplateBody, language: Language) -> String {
    match body {
        TemplateBody::Task {
            subtasks,
            duration_days,
        } => {
            let n = subtasks.len().to_string();
            match duration_days {
                Some(days) => language.fill(
                    key!("templates.summary.taskDays"),
                    &[("n", &n), ("days", &days.to_string())],
                ),
                None => language.fill(key!("templates.summary.task"), &[("n", &n)]),
            }
        }
        TemplateBody::Routine { daily_target, .. } => language.fill(
            key!("templates.summary.routine"),
            &[("n", &daily_target.to_string())],
        ),
        TemplateBody::Goal {
            duration_days,
            tasks,
            routines,
            trackers,
            pages,
        } => {
            let days = (u32::from(*duration_days) + 1).to_string();
            let mut parts = vec![language.fill(key!("templates.summary.goal"), &[("days", &days)])];
            for (text, count) in [
                (key!("templates.summary.parts.tasks"), tasks.len()),
                (key!("templates.summary.parts.routines"), routines.len()),
                (key!("templates.summary.parts.trackers"), trackers.len()),
                (key!("templates.summary.parts.pages"), pages.len()),
            ] {
                if count > 0 {
                    parts.push(language.count(text, i64::try_from(count).unwrap_or(i64::MAX), &[]));
                }
            }
            parts.join(" · ")
        }
        TemplateBody::Notebook { pages } => language.fill(
            key!("templates.summary.notebook"),
            &[("n", &pages.len().to_string())],
        ),
        TemplateBody::Tracker {
            unit,
            target_value,
            period,
            ..
        } => {
            let target = target_value.normalize().to_string();
            let values: &[(&str, &str)] = &[("target", &target), ("unit", unit)];
            match period {
                TemplatePeriod::Day => language.fill(key!("templates.summary.tracker.day"), values),
                TemplatePeriod::Week => {
                    language.fill(key!("templates.summary.tracker.week"), values)
                }
                TemplatePeriod::Month => {
                    language.fill(key!("templates.summary.tracker.month"), values)
                }
                TemplatePeriod::Total => {
                    language.fill(key!("templates.summary.tracker.total"), values)
                }
                TemplatePeriod::Range { days } => language.fill(
                    key!("templates.summary.tracker.range"),
                    &[
                        ("target", &target),
                        ("unit", unit),
                        ("days", &(u32::from(*days) + 1).to_string()),
                    ],
                ),
            }
        }
    }
}

/// Something using a goal template makes, with its days counted from `start` (`ŞB2`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Planned {
    /// Its kind: `goal`, `task`, `routine`, `tracker` or `page`.
    pub kind: &'static str,
    pub title: String,
    pub start: Option<NaiveDate>,
    pub end: Option<NaiveDate>,
}

impl Planned {
    /// When it is: "05.01.2027 – 03.02.2027", "05.01.2027 başlar", "Son gün …" or "Tarihsiz".
    pub fn when(&self, locale: Locale) -> String {
        let language = locale.language;
        match (self.start, self.end) {
            (Some(start), Some(end)) => language.fill(
                key!("templates.when.span"),
                &[("start", &locale.day(start)), ("end", &locale.day(end))],
            ),
            (Some(start), None) => {
                language.fill(key!("templates.when.from"), &[("date", &locale.day(start))])
            }
            (None, Some(end)) => {
                language.fill(key!("templates.when.due"), &[("date", &locale.day(end))])
            }
            (None, None) => language.text(key!("templates.when.none")).to_owned(),
        }
    }
}

fn after(start: NaiveDate, days: u16) -> Option<NaiveDate> {
    start.checked_add_days(Days::new(u64::from(days)))
}

/// What using `template` on `start` makes, its days worked out before it is made. Only goal
/// templates carry dates; others make the one object they are of.
pub fn plan(template: &Template, title: &str, start: NaiveDate) -> Vec<Planned> {
    let TemplateBody::Goal {
        duration_days,
        tasks,
        routines,
        trackers,
        pages,
    } = &template.body
    else {
        return vec![Planned {
            kind: template.kind.as_str(),
            title: title.to_owned(),
            start: None,
            end: None,
        }];
    };
    let mut planned = vec![Planned {
        kind: "goal",
        title: title.to_owned(),
        start: Some(start),
        end: after(start, *duration_days),
    }];
    planned.extend(tasks.iter().map(|task| Planned {
        kind: "task",
        title: task.title.clone(),
        start: task.start_day.and_then(|day| after(start, day)),
        end: task.due_day.and_then(|day| after(start, day)),
    }));
    planned.extend(routines.iter().map(|routine| Planned {
        kind: "routine",
        title: routine.title.clone(),
        start: after(start, routine.start_day),
        end: None,
    }));
    planned.extend(trackers.iter().map(|tracker| Planned {
        kind: "tracker",
        title: tracker.title.clone(),
        start: after(start, tracker.start_day),
        end: None,
    }));
    planned.extend(pages.iter().map(|page| Planned {
        kind: "page",
        title: page.clone(),
        start: None,
        end: None,
    }));
    planned
}

/// What is wrong with using a template.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UseWrong {
    Title,
    Start,
}

impl UseWrong {
    pub fn text(self) -> Key {
        match self {
            Self::Title => key!("templates.errors.title"),
            Self::Start => key!("templates.errors.start"),
        }
    }
}

/// The title and the start day to use a template with; a goal needs its start.
pub fn to_use(
    title: &str,
    start: Option<NaiveDate>,
    dated: bool,
) -> Result<(String, Option<NaiveDate>), UseWrong> {
    let title = title.trim();
    if title.is_empty() {
        return Err(UseWrong::Title);
    }
    if dated && start.is_none() {
        return Err(UseWrong::Start);
    }
    Ok((title.to_owned(), start.filter(|_| dated)))
}

/// Who sees one's template, as its owner picks it (`ŞB3`, `V1`). The public catalog is not open to
/// people yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Audience {
    #[default]
    Private,
    Friends,
    Selected,
}

impl Audience {
    pub const ALL: [Self; 3] = [Self::Private, Self::Friends, Self::Selected];

    pub fn of(visibility: TemplateVisibility) -> Self {
        match visibility {
            TemplateVisibility::Friends => Self::Friends,
            TemplateVisibility::Selected => Self::Selected,
            TemplateVisibility::Private | TemplateVisibility::Public => Self::Private,
        }
    }

    pub fn text(self) -> Key {
        match self {
            Self::Private => key!("templates.share.private"),
            Self::Friends => key!("templates.share.friends"),
            Self::Selected => key!("templates.share.selected"),
        }
    }
}

/// What to send to share a template; `None` when chosen friends are asked for and none is chosen.
pub fn sharing(audience: Audience, chosen: &[Uuid]) -> Option<UpdateTemplateRequest> {
    let (visibility, shared_with) = match audience {
        Audience::Private => (TemplateVisibility::Private, None),
        Audience::Friends => (TemplateVisibility::Friends, None),
        Audience::Selected if chosen.is_empty() => return None,
        Audience::Selected => (TemplateVisibility::Selected, Some(chosen.to_vec())),
    };
    Some(UpdateTemplateRequest {
        title: None,
        description: None,
        visibility: Some(visibility),
        shared_with,
    })
}

/// Who a template is by, and with whom one's own is shared: "mert paylaştı", "Yalnız sen".
pub fn audience_text(template: &Template, language: Language) -> String {
    let by = template
        .author
        .as_deref()
        .map(|name| language.fill(key!("templates.by"), &[("name", name)]));
    let shared = (template.source == TemplateSource::Mine).then(|| match template.visibility {
        TemplateVisibility::Friends => language
            .text(key!("templates.sharedWithFriends"))
            .to_owned(),
        TemplateVisibility::Selected => language.count(
            key!("templates.sharedWithSome"),
            i64::try_from(template.shared_with.len()).unwrap_or(i64::MAX),
            &[],
        ),
        TemplateVisibility::Private | TemplateVisibility::Public => {
            language.text(key!("templates.private")).to_owned()
        }
    });
    by.into_iter().chain(shared).collect::<Vec<_>>().join(" · ")
}
