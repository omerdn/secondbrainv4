//! `items`: the shared base of every object (ARCHITECTURE §5.3, PRD N1–N4): ownership, archive,
//! trash, add-on modules (M1) and the access facts `compute_access` needs about items.

mod activity;
mod changes;
mod context;
pub mod deletion;
mod filters;
pub mod http;
mod invitations;
mod links;
mod members;
mod model;
pub mod modules;
pub mod purge;
mod reactions;
mod search;
mod service;
mod synced;
mod tag_order;
mod tags;
mod team_items;
mod touch;
mod touched;
mod views;

pub use activity::{ACTIVITY_FILTER_MAX_VALUES, Activity, ActivityFilter, ActivityKind};
pub use changes::{CHANGED_EVENT, announces};
pub use context::ItemsAccessContext;
pub use deletion::{OwnedSharedItem, OwnershipTransferred, TransferOwnershipRequest};
pub use filters::{
    DateField, DateFilter, FILTER_MAX_LAST_DAYS, FILTER_MAX_PEOPLE, FILTER_MAX_VALUES, ItemFilter,
};
pub use invitations::{
    AnyOf, CreateInvitationRequest, INVITE_LIMIT, INVITE_WINDOW, Invitation, InvitationAnswered,
    InvitationCreated, InvitationRole, InvitationStatus, NoSharing, NothingProtected,
    ProtectedItems, SharingFuture, SharingPolicy, role_allowed,
};
pub use links::{ItemLink, LinkDirection, link_allowed, register_link_cleanup};
pub use members::{ItemMember, ItemMembers, MemberRemoved, MemberRole, PendingMember};
pub use model::{
    CreateItemRequest, DESCRIPTION_MAX_CHARS, Item, ItemChanges, ListQuery, ListState, NewItem,
    Owner, TITLE_MAX_CHARS, UpdateItemRequest, valid_kind,
};
pub use modules::{
    ModuleGate, ModuleManifest, ModuleRegistry, ModuleState, RegistryError, SetModuleRequest,
    module_key_of,
};
pub use reactions::{REACTIONS, ReactRequest, ReactionAdded, ReactionCount, tally};
pub use service::{ItemsService, LIST_LIMIT, TRASH_RETENTION};
pub use synced::SyncedItem;
pub use tag_order::{SetTagOrderRequest, TagOrder, TagOrderMode};
pub use tags::{
    CreateTagRequest, NewTag, TAG_LIST_LIMIT, TAG_NAME_MAX_CHARS, TAGGED_IDS_LIMIT,
    TAGGED_IDS_MAX_TAGS, Tag, TagChanges, TaggedItemIds, UpdateTagRequest,
};
pub use team_items::{
    AddTeamMemberRequest, CreateTeamItemRequest, NewTeamItem, NoTeams, SetTeamVisibilityRequest,
    TEAM_ITEM_MAX_PEOPLE, TeamAction, TeamDirectory, TeamFuture, TeamMemberAdded,
    TeamPlacementRequest, TeamVisibilityMode, TeamsFuture, unique_people,
};
pub use touch::{TouchAction, touched_at};
pub use touched::Touched;
pub use views::{
    CreateSavedViewRequest, SavedView, UpdateSavedViewRequest, VIEW_LIMIT, VIEW_NAME_MAX_CHARS,
};
