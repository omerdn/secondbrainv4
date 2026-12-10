//! Template gallery (T7.3.3, ADR-0026): the reusable structure of tasks, routines, goals,
//! trackers and notebooks; system templates, one's own and friends' shared ones; making an
//! object from a template. No payment and no public publishing by people yet; `package` is a
//! placeholder for the release (T7.1.x).

pub mod http;
pub mod model;
pub mod service;
pub mod system;

pub use model::{
    CreateTemplateRequest, Template, TemplateBody, TemplateKind, TemplatePeriod, TemplateQuery,
    TemplateRoutine, TemplateSource, TemplateTask, TemplateTracker, TemplateVisibility,
    UpdateTemplateRequest, UseTemplateRequest, UsedTemplate,
};
pub use service::{ForgetTemplates, Modules, TemplatesService};
