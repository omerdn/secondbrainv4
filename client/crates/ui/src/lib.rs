//! Design system and all `.slint` files (E8.3).
//!
//! Every `.slint` file is compiled here, in one unit: Slint's multi-crate builds are experimental and
//! give each crate its own copy of shared globals such as `Theme` (T8.2.1). Generated types stay
//! private and are handed out per owner: a feature uses the module with its own name, only `app` uses
//! [`shell`].

// The compiler's output, not ours: its lints and its `unsafe` are not under our control.
#[allow(
    unsafe_code,
    unreachable_pub,
    rust_2018_idioms,
    clippy::all,
    clippy::todo,
    clippy::unwrap_used
)]
mod generated {
    slint::include_modules!();
}

pub mod rows;
pub mod toasts;

/// The window that holds the whole application.
pub mod shell {
    pub use crate::generated::{
        AppWindow, Appearance, Look, Navigation, PinnedView, TextValue, Texts,
    };
    /// What the pickers ask `client-core` for (`slint/values.slint`).
    pub mod values {
        pub use crate::generated::{
            Choice, Choices, Colors, Dates, Day, MaskedDay, Swatch, TimeOfDay, Times, TypedHour,
        };
    }
}

/// Every component in every state (T8.3.8); only in debug builds, like `slint/dev.slint`.
#[cfg(debug_assertions)]
pub mod gallery {
    pub use crate::generated::{
        Bar, ChartMark, EditorTrial, Gallery, HeatCell, HeatLevel, StripDay, StripState, ToastTone,
        Touch,
    };
}

/// View model of the tasks feature (`slint/features/tasks`).
/// Whether the app can be used: the connection and the version (T8.4.4).
pub mod status {
    pub use crate::generated::{LinkState, Status};
}

/// Settings and the account (`slint/features/settings`).
pub mod detail {
    pub use crate::generated::{Detail, DetailNote};
}

pub mod sharing {
    pub use crate::generated::{
        ActivityRow, Choice, LinkRow, MemberRow, PendingRow, ReasonRow, Sharing, SharingNote,
        WarnedObject, Warning,
    };
}

pub mod settings {
    pub use crate::generated::{
        Choice, ExportState, ModuleRow, Settings, SettingsNote, SettingsProblem, SharedRow,
    };
}

/// Signing up and in (`slint/features/account`).
pub mod account {
    pub use crate::generated::{Account, AccountNotice, AccountPage, AccountProblem, LegalText};
}

pub mod search {
    pub use crate::generated::{CommandRow, FoundRow, Search, SearchState, TagChoice};
}

pub mod tags {
    pub use crate::generated::{TagNote, TagProblem, TagRow, Tags};
}

/// The Arkadaşlar screen (`slint/features/friends`).
pub mod notifications {
    pub use crate::generated::{
        ChannelChip, NotificationCenter, NotificationRow, PreferenceRow, SummaryPartRow,
    };
}

pub mod lifestyle {
    pub use crate::generated::{
        AlongLine, CalorieLine, LifestylePage, MealLine, PlaceGroup, ProgressLine, TabItem,
        ThingLine,
    };
}

pub mod collections {
    pub use crate::generated::{FilterRow, ItemLine, PickChip, ShelfPage, ViewsPage};
}

pub mod templates {
    pub use crate::generated::{
        Day, FriendChoice, PlannedLine, TabItem, TemplateGroup, TemplateLine, TemplatesPage,
    };
}

pub mod budget {
    pub use crate::generated::{
        BudgetChoice, BudgetLine, BudgetPage, Day, SubscriptionLine, TabItem,
    };
}

pub mod teams {
    pub use crate::generated::{
        ActivityLine, BoardLine, FilterChip, MatrixLine, MemberLine, PermissionCell,
        TeamInvitationLine, TeamLine, TeamNote, TeamNotebookLine, TeamTagLine, TeamsPage,
    };
}

pub mod toggles {
    pub use crate::generated::TabItem;
}

pub mod friends {
    pub use crate::generated::{
        FriendActivityRow, FriendRow, Friends, NudgeNote, ReactionChip, RequestRow, SendNote,
    };
}

/// The Rutinler screen and a routine's detail (`slint/features/routines`).
pub mod routines {
    pub use crate::generated::{
        AmountRow, ChartMark, Choice, Day, GoalWarned, HeatCell, HeatLevel, PeopleDayRow,
        RoutineAmounts, RoutineCardRow, RoutineDetail, RoutineForm, Routines, StripDay, StripState,
        TimeOfDay,
    };
}

/// The Hedefler screen and a goal's detail (`slint/features/goals`).
/// The editor's page body (`slint/editor`), filled by `client-editor`.
pub mod editor {
    pub use crate::generated::{
        EditorBackdrop, EditorBlock, EditorBox, EditorCard, EditorEnds, EditorFormat, EditorLine,
        EditorLineKind, EditorMarker, EditorPeer, EditorPeerBox, EditorPiece, EditorSlash,
        EditorSlashEntry, PageEditor,
    };
}

pub mod today {
    pub use crate::generated::{
        TodayPage, TodayRoutineRow, TodayRow, WrappedCard, WrappedCards, WrappedStat,
    };
}

pub mod calendar {
    pub use crate::generated::{CalendarDayRow, CalendarEntryRow, CalendarPage, TabItem};
}

pub mod sessions {
    pub use crate::generated::{
        Bar, Choice, SessionInviteRow, SessionItemRow, SessionLogRow, SessionOpenRow, SessionPage,
        SessionPastRow, SessionPickRow, SessionPresetRow, TabItem,
    };
}

pub mod trackers {
    pub use crate::generated::{
        Bar, Choice, Day, NewTracker, TrackerCardRow, TrackerDetail, TrackerEntryRow,
        TrackerPersonRow, TrackerPreset, Trackers,
    };
}

pub mod notes {
    pub use crate::generated::{
        MenuEntry, NotebookRow, Notes, PageChip, PagePerson, PageRow, VersionRow,
    };
}

pub mod goals {
    pub use crate::generated::{
        Choice, Day, GoalCandidateRow, GoalCardRow, GoalDetail, GoalLinkRow, GoalPace, GoalPicked,
        GoalShareRow, GoalTab, GoalWaiter, GoalWarned, Goals, NewGoal,
    };
}

pub mod tasks {
    pub use crate::generated::{
        Board, BoardCardRow, BoardColumnRow, BoardMetrics, Choice, Day, GoalWarned, NewTask,
        TaskDetail, TaskStepRow,
    };
}
