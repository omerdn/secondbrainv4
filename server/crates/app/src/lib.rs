//! `app`: configuration, router composition and server startup (T0.2.1, T0.2.3).
//!
//! The binary (`main.rs`) only reads the environment and calls [`run`]; everything here is
//! testable in-process.

use std::fmt;
use std::future::Future;
use std::io;

use tokio::net::TcpListener;

pub mod client_policy;
pub mod config;
pub mod exports;
pub mod forgotten;
pub mod http;
pub mod idempotency;
pub mod preview_labels;
pub mod server;
pub mod telemetry;
pub mod weekly;
pub mod wrapped;

pub use config::{Config, ConfigError};

/// Starts the application: connects to the database, applies migrations (unless disabled),
/// starts the realtime bridge, the outbox dispatcher, job worker and scheduler, then serves HTTP on `listener` until `shutdown` resolves.
pub async fn run<S>(config: Config, listener: TcpListener, shutdown: S) -> Result<(), RunError>
where
    S: Future<Output = ()> + Send + 'static,
{
    let pool = db::connect(&config.database)
        .await
        .map_err(RunError::Database)?;

    if config.migrate_on_start {
        db::migrate(&pool).await.map_err(RunError::Migrate)?;
        tracing::info!("database migrations applied");
    }

    // Domain modules publish "something changed" events with `realtime::Notifier` (Postgres
    // NOTIFY); the bridge delivers them, from every instance, to this instance's connections.
    let hub = realtime::Hub::new();
    let bridge = realtime::Bridge::start(&pool, realtime::DEFAULT_NOTIFY_CHANNEL, hub.clone())
        .await
        .map_err(RunError::Realtime)?;

    let clock: kernel::SharedClock = std::sync::Arc::new(kernel::SystemClock);
    // Access engine (T1.1.3, T1.1.4) with item facts from `items`; team policies are defaults
    // until `teams` provides them (T5.1.2).
    let access_engine = access::AccessEngine::new(items::ItemsAccessContext, config.access);

    // `Config` guarantees `resend` is set exactly when `EMAIL_DRIVER=resend`.
    let email_sender: kernel::SharedEmailSender = match &config.resend {
        Some(resend) => std::sync::Arc::new(kernel::email::ResendEmailSender::new(
            resend.api_key.clone(),
            resend.from.clone(),
        )),
        None => std::sync::Arc::new(kernel::email::LogEmailSender),
    };

    let mut identity = identity::IdentityService::new(
        pool.clone(),
        clock.clone(),
        identity::EmailSettings {
            sender: email_sender.clone(),
            web_url: config.public_web_url.clone(),
        },
    );
    if let Some(google) = &config.google {
        let google = identity::oauth::google::Google::new(identity::oauth::google::GoogleConfig {
            web_client_id: google.web_client_id.clone(),
            web_client_secret: google.web_client_secret.clone(),
            native_client_ids: google.native_client_ids.clone(),
            callback_url: format!("{}/auth/google/callback", config.public_api_url),
            web_url: config.public_web_url.clone(),
            auth_url: identity::oauth::google::AUTH_URL.to_owned(),
            token_url: identity::oauth::google::TOKEN_URL.to_owned(),
        })
        .map_err(|err| RunError::Google(setup_error(err)))?;
        identity = identity.with_google(google);
        tracing::info!("google sign-in enabled");
    }
    if let Some(apple) = &config.apple {
        let apple = identity::oauth::apple::Apple::new(identity::oauth::apple::AppleConfig {
            team_id: apple.team_id.clone(),
            key_id: apple.key_id.clone(),
            private_key_pem: apple.private_key_pem.clone(),
            services_id: apple.services_id.clone(),
            bundle_ids: apple.bundle_ids.clone(),
            callback_url: format!("{}/auth/apple/callback", config.public_api_url),
            web_url: config.public_web_url.clone(),
            auth_url: identity::oauth::apple::AUTH_URL.to_owned(),
            token_url: identity::oauth::apple::TOKEN_URL.to_owned(),
        })
        .map_err(|err| RunError::Apple(setup_error(err)))?;
        identity = identity.with_apple(apple);
        tracing::info!("sign in with apple enabled");
    }

    // Friends and teammates may share with each other (V1, T3.1.1, T5.1.1); invitations ask.
    let friendships = social::Friendships::new(pool.clone(), clock.clone(), identity.clone());
    let teams_service = teams::TeamsService::new(
        pool.clone(),
        clock.clone(),
        access_engine.clone(),
        identity.clone(),
    );
    let items = items::ItemsService::new(pool.clone(), clock.clone(), access_engine.clone())
        .with_sharing(std::sync::Arc::new(items::AnyOf(vec![
            std::sync::Arc::new(friendships.clone()),
            std::sync::Arc::new(teams_service.clone()),
        ])))
        // Team items ask the teams module who is in a team and what their role may do (T5.1.3).
        .with_teams(std::sync::Arc::new(teams_service.clone()))
        // A user's default notebook cannot be deleted or handed over (Y7).
        .with_protected(std::sync::Arc::new(notebooks::DefaultNotebooks::new(pool.clone())))
        // Add-on modules offered by this server (M1, ARCHITECTURE §13).
        .with_modules(
            items::ModuleRegistry::new(vec![finance::BUDGET, lifestyle::SERIES, lifestyle::BOOKS, lifestyle::CALORIES, lifestyle::BELONGINGS]).map_err(|err| {
                RunError::Modules(err.to_string())
            })?,
        );

    // Domain modules register their subscribers here as they are implemented.
    let mut dispatcher = db::outbox::Dispatcher::new(db::outbox::DispatchConfig::default());
    realtime::sessions::register(&mut dispatcher, pool.clone(), realtime::Notifier::default());
    realtime::access::register(&mut dispatcher, pool.clone(), realtime::Notifier::default());
    items::register_link_cleanup(&mut dispatcher, items.clone());
    let collab = notebooks::collab::Collab::new(pool.clone(), clock.clone());
    notebooks::collab::register_revocation(&mut dispatcher, collab.clone());

    // Background jobs: modules register handlers and schedules here as they are implemented.
    let mut worker = jobs::Worker::new(jobs::WorkerConfig::default());
    let mut scheduler = jobs::Scheduler::new(jobs::SchedulerConfig::default());
    {
        let pool = pool.clone();
        let clock = clock.clone();
        worker.register(move |_: idempotency::CleanupIdempotencyKeys, _| {
            let pool = pool.clone();
            let before = clock.now() - idempotency::RETENTION;
            async move {
                idempotency::delete_expired(&pool, before).await?;
                Ok(())
            }
        });
    }
    notebooks::snapshots::register(&mut worker, &mut scheduler, pool.clone(), clock.clone())
        .map_err(RunError::Schedule)?;
    // Process pages (T2.5.5): entry notes become lines of the item's process page (T3), and
    // entries read their notes back from there.
    let notebooks_service = notebooks::NotebooksService::new(
        pool.clone(),
        clock.clone(),
        access_engine.clone(),
        items.clone(),
    );
    let process_pages = notebooks::process::ProcessPages::new(
        pool.clone(),
        notebooks_service.clone(),
        (items.clone(), identity.clone()),
        collab.clone(),
        &access_engine,
    );
    let tracker_entries = tracking::TrackerEntries::new(
        pool.clone(),
        clock.clone(),
        access_engine.permissions(),
        items.clone(),
        identity.clone(),
    )
    .with_notes(std::sync::Arc::new(process_pages.clone()));
    // The notification center turns invitations and the like into notifications (T2.8.1).
    let mut notifications_service = notifications::Notifications::new(
        pool.clone(),
        clock.clone(),
        realtime::Notifier::default(),
    );
    // T4.2.4: Web Push when `VAPID_PRIVATE_KEY` is set; `Config` already checked the key.
    if let Some(web_push) = &config.web_push {
        let key = web_push
            .key()
            .map_err(|err| RunError::WebPush(err.to_string()))?;
        notifications_service = notifications_service.with_push_key(key.public_key());
        notifications::push::register_push(
            &mut worker,
            notifications_service.clone(),
            std::sync::Arc::new(notifications::push::WebPushSender::new(key)),
        );
    }
    notifications::register(
        &mut dispatcher,
        notifications_service.clone(),
        items.clone(),
        identity.clone(),
    );
    notifications::register_teams(
        &mut dispatcher,
        notifications_service.clone(),
        teams_service.clone(),
        identity.clone(),
    );
    let sessions_service = sessions::WorkSessions::new(
        pool.clone(),
        clock.clone(),
        access_engine.permissions(),
        realtime::Notifier::default(),
    )
    .with_sharing(std::sync::Arc::new(friendships.clone()));
    notifications::register_sessions(
        &mut dispatcher,
        notifications_service.clone(),
        sessions_service.clone(),
        identity.clone(),
    );
    tracking::register(&mut dispatcher, tracker_entries.clone());
    notebooks::process::register(
        &mut dispatcher,
        &mut worker,
        process_pages.clone(),
        tracker_entries.clone(),
    );
    let goals_service = goals::GoalsService::new(
        pool.clone(),
        clock.clone(),
        access_engine.permissions(),
        items.clone(),
    )
    .with_progress(
        "task",
        std::sync::Arc::new(tasks::TaskProgress::new(pool.clone())),
    )
    .with_progress(
        "routine",
        std::sync::Arc::new(
            routines::RoutineProgress::new(pool.clone()).with_members(items.clone()),
        ),
    )
    .with_progress(
        "tracker",
        std::sync::Arc::new(tracking::TrackerProgress::new(pool.clone())),
    );
    // D10 (T7.7.24): a new member of a goal asks the owners of linked items they cannot see.
    goals::register(&mut dispatcher, goals_service.clone());
    notifications::register_goals(
        &mut dispatcher,
        notifications_service.clone(),
        items.clone(),
        identity.clone(),
    );
    // Every subscriber is registered; start delivering.
    let (stop_dispatcher, dispatcher_stopped) = tokio::sync::oneshot::channel::<()>();
    let dispatcher_pool = pool.clone();
    let dispatcher_task = tokio::spawn(async move {
        dispatcher
            .run(&dispatcher_pool, async {
                let _ = dispatcher_stopped.await;
            })
            .await;
    });
    scheduler
        .add(
            "idempotency-cleanup",
            idempotency::CLEANUP_CRON,
            idempotency::CleanupIdempotencyKeys {},
        )
        .map_err(RunError::Schedule)?;
    // T3.7.1: invitation and friend request e-mails, retried by the worker.
    notifications::email::register_email(
        &mut worker,
        identity.clone(),
        email_sender.clone(),
        config.public_web_url.clone(),
    );
    // HS2 (T4.3.1): accounts whose 30 days are over go; each module hands over or removes
    // what it keeps about them first.
    identity::deletion::register(
        identity.clone(),
        vec![
            std::sync::Arc::new(items.clone()),
            std::sync::Arc::new(tasks::TasksService::new(
                pool.clone(),
                clock.clone(),
                access_engine.permissions(),
                items.clone(),
            )),
            std::sync::Arc::new(idempotency::ForgetUserKeys(pool.clone())),
            std::sync::Arc::new(templates::ForgetTemplates(pool.clone())),
        ],
        &mut worker,
        &mut scheduler,
    )
    .map_err(RunError::Schedule)?;
    identity::cleanup::register(identity.clone(), &mut worker, &mut scheduler)
        .map_err(RunError::Schedule)?;
    access_engine.register(&mut worker, pool.clone());
    // Subscription fees and reminders in each creator's time zone (T6.2.2).
    let subscriptions = finance::Subscriptions {
        pool: pool.clone(),
        clock: clock.clone(),
        permissions: access_engine.permissions(),
        items: items.clone(),
        trackers: tracker_entries.clone(),
        identity: identity.clone(),
    };
    finance::subscriptions::register((&mut worker, &mut scheduler), subscriptions.clone())
        .map_err(RunError::Schedule)?;
    // Routine reminders in each routine's time zone (T2.2.7); the notification center turns
    // them into notifications.
    routines::reminders::register(
        (&mut worker, &mut scheduler),
        routines::RoutinesService::new(
            pool.clone(),
            clock.clone(),
            access_engine.permissions(),
            items.clone(),
        ),
    )
    .map_err(RunError::Schedule)?;
    items::purge::register(items.clone(), clock.clone(), &mut worker, &mut scheduler)
        .map_err(RunError::Schedule)?;
    let routines_service = routines::RoutinesService::new(
        pool.clone(),
        clock.clone(),
        access_engine.permissions(),
        items.clone(),
    );
    let tasks_service = tasks::TasksService::new(
        pool.clone(),
        clock.clone(),
        access_engine.permissions(),
        items.clone(),
    );
    // The Today screen reads through the modules' services (T2.7.1, ADR-0007).
    let today_service = today::TodayService::new(
        pool.clone(),
        clock.clone(),
        items.clone(),
        tasks_service.clone(),
        routines_service.clone(),
        goals_service.clone(),
        process_pages.clone(),
        sessions_service.clone(),
    );
    // OZ1 (T4.3.5): the weekly summary on each user's Monday morning.
    let summaries = weekly::WeeklySummaries {
        pool: pool.clone(),
        clock: clock.clone(),
        identity: identity.clone(),
        items: items.clone(),
        routines: routines_service.clone(),
        sessions: sessions_service.clone(),
        today: today_service.clone(),
        notifications: notifications_service.clone(),
    };
    // OZ2 (T7.3.1): Wrapped reads and computes exactly like the weekly summary (OZ3).
    let wrapped_service = wrapped::WrappedService {
        summaries: summaries.clone(),
    };
    weekly::register(summaries, &mut worker, &mut scheduler).map_err(RunError::Schedule)?;
    // H4 (T4.3.9): the forgotten items reminder at each user's local morning.
    forgotten::register(
        forgotten::ForgottenReminders {
            pool: pool.clone(),
            clock: clock.clone(),
            identity: identity.clone(),
            today: today_service.clone(),
            notifications: notifications_service.clone(),
        },
        &mut worker,
        &mut scheduler,
    )
    .map_err(RunError::Schedule)?;
    // HS3 (T4.3.2): data exports, read through the modules' services as the user.
    let exports_service = exports::DataExports::new(
        pool.clone(),
        clock.clone(),
        exports::Sources {
            identity: identity.clone(),
            items: items.clone(),
            tasks: tasks_service.clone(),
            routines: routines_service.clone(),
            goals: goals_service.clone(),
            trackers: tracker_entries.clone(),
            notebooks: notebooks_service.clone(),
            sessions: sessions_service.clone(),
        },
    );
    exports::register(exports_service.clone(), &mut worker, &mut scheduler)
        .map_err(RunError::Schedule)?;
    let (stop_jobs, jobs_stopped) = tokio::sync::watch::channel(false);
    let jobs_task = {
        let pool = pool.clone();
        let mut stopped = jobs_stopped.clone();
        tokio::spawn(async move {
            worker
                .run(&pool, async move {
                    let _ = stopped.wait_for(|stop| *stop).await;
                })
                .await;
        })
    };
    let scheduler_task = {
        let pool = pool.clone();
        let mut stopped = jobs_stopped;
        tokio::spawn(async move {
            scheduler
                .run(&pool, &kernel::SystemClock, async move {
                    let _ = stopped.wait_for(|stop| *stop).await;
                })
                .await;
        })
    };

    if let Ok(addr) = listener.local_addr() {
        tracing::info!(%addr, "listening");
    }

    // `/auth/*` is exempt from idempotency keys (see `idempotency` module docs). Domain modules
    // add their routes inside `protect(..)` as they are implemented.
    let idempotency = idempotency::Idempotency::new(pool.clone(), identity.clone(), clock.clone());
    let limits = identity::rate_limit::RateLimits {
        trust_proxy_headers: config.trust_proxy_headers,
        ..identity::rate_limit::RateLimits::default()
    };
    let profile = identity::http::profile_router(identity.clone());
    let ws = realtime::router(realtime::RealtimeState {
        hub,
        identity: identity.clone(),
        items: realtime::ItemViewCheck::new(access_engine.permissions(), pool.clone()),
        clock: clock.clone(),
        config: realtime::RealtimeConfig::new(config.cors_origins.clone()),
    });
    // Search asks each module to search its own tables (T2.7.5, ADR-0007).
    let search_service = search::SearchService::new(
        items.clone(),
        vec![
            std::sync::Arc::new(items.clone()),
            std::sync::Arc::new(notebooks_service.clone()),
        ],
    );
    let mut modules = identity::http::rate_limited_router(identity.clone(), limits)
        .merge(idempotency::protect(
            profile
                .merge(items::http::router(items::http::ItemsHttpState {
                    items: items.clone(),
                    identity: identity.clone(),
                }))
                .merge(notebooks::http::router(
                    notebooks::http::NotebooksHttpState {
                        notebooks: notebooks_service.clone(),
                        identity: identity.clone(),
                        collab: collab.clone(),
                        process: process_pages.clone(),
                    },
                ))
                .merge(goals::http::router(goals::http::GoalsHttpState {
                    goals: goals_service.clone(),
                    identity: identity.clone(),
                }))
                .merge(routines::http::router(routines::http::RoutinesHttpState {
                    routines: routines_service.clone(),
                    identity: identity.clone(),
                }))
                .merge(tasks::http::router(tasks::http::TasksHttpState {
                    tasks: tasks_service.clone(),
                    identity: identity.clone(),
                }))
                .merge(sessions::http::router(sessions::http::SessionsHttpState {
                    sessions: sessions_service.clone(),
                    identity: identity.clone(),
                }))
                .merge(wrapped::http::router(wrapped::http::WrappedHttpState {
                    wrapped: wrapped_service,
                    identity: identity.clone(),
                }))
                .merge(exports::http::router(exports::http::ExportsHttpState {
                    exports: exports_service,
                    identity: identity.clone(),
                }))
                .merge(notifications::http::router(
                    notifications::http::NotificationsHttpState {
                        notifications: notifications_service,
                        identity: identity.clone(),
                    },
                ))
                .merge(teams::http::router(teams::http::TeamsHttpState {
                    teams: teams_service.clone(),
                    identity: identity.clone(),
                }))
                .merge(templates::http::router(templates::http::TemplatesHttpState {
                    templates: templates::TemplatesService {
                        pool: pool.clone(),
                        clock: clock.clone(),
                        permissions: access_engine.permissions(),
                        items: items.clone(),
                        friendships: friendships.clone(),
                        identity: identity.clone(),
                        modules: templates::Modules {
                            tasks: tasks_service.clone(),
                            routines: routines_service.clone(),
                            goals: goals_service.clone(),
                            trackers: tracker_entries.clone(),
                            notebooks: notebooks_service.clone(),
                        },
                    },
                    identity: identity.clone(),
                }))
                .merge(social::http::router(social::http::SocialHttpState {
                    friendships,
                    identity: identity.clone(),
                }))
                .merge(search::http::router(search::http::SearchHttpState {
                    search: search_service,
                    identity: identity.clone(),
                }))
                .merge(today::http::router(today::http::HomeHttpState {
                    today: today_service,
                    identity: identity.clone(),
                }))
                .merge(tracking::http::router(tracking::http::TrackingHttpState {
                    entries: tracker_entries.clone(),
                    identity: identity.clone(),
                }))
                // Add-on module routes answer 404 while the module is off (M1).
                .merge(
                    finance::http::router(
                        finance::Budget {
                            items: items.clone(),
                            trackers: tracker_entries.clone(),
                            identity: identity.clone(),
                        },
                        subscriptions,
                    )
                    .layer(axum::middleware::from_fn_with_state(
                        items::ModuleGate {
                            key: finance::BUDGET.key,
                            items: items.clone(),
                            identity: identity.clone(),
                        },
                        items::modules::gate,
                    )),
                )
                .merge(lifestyle_routes(
                    lifestyle::ProgressItems {
                        items: items.clone(),
                        trackers: tracker_entries,
                        identity: identity.clone(),
                    },
                    &items,
                    &identity,
                )),
            idempotency,
        ))
        .merge(ws)
        .merge(access::http::router(access::http::AccessHttpState {
            permissions: access_engine.permissions(),
            identity: identity.clone(),
            pool: pool.clone(),
            labels: std::sync::Arc::new(preview_labels::ItemsLabels(items.clone())),
        }));
    // Minimum supported client versions (T4.2.7): public, read before sign-in.
    modules = modules.merge(client_policy::router(config.client_policy.clone()));
    if let Some(dir) = &config.updates_dir {
        // Mobile OTA updates (T4.2.6, ADR-0023): files only, no auth (public JS bundles).
        modules = modules.merge(updates::router(updates::UpdatesConfig {
            dir: dir.clone(),
            public_url: config.public_api_url.clone(),
        }));
    }
    modules = modules.merge(notebooks::collab::router(notebooks::collab::CollabState {
        collab,
        identity,
        permissions: access_engine.permissions(),
        allowed_origins: config.cors_origins.clone(),
    }));
    let result = server::serve(
        listener,
        http::router_with(modules, &config.cors_origins),
        shutdown,
        config.shutdown_timeout,
    )
    .await
    .map_err(RunError::Serve);

    // Let background tasks finish their current batch before closing the pool.
    bridge.stop().await;
    let _ = stop_dispatcher.send(());
    let _ = stop_jobs.send(true);
    for (name, task) in [
        ("outbox dispatcher", dispatcher_task),
        ("job worker", jobs_task),
        ("job scheduler", scheduler_task),
    ] {
        if task.await.is_err() {
            tracing::error!(task = name, "background task panicked");
        }
    }
    pool.close().await;
    tracing::info!("shut down");
    result
}

/// Startup message for a provider setup error: the cause, not the generic "internal error".
fn setup_error(err: kernel::AppError) -> String {
    match err {
        kernel::AppError::Internal(cause) => cause.to_string(),
        other => other.to_string(),
    }
}

/// Fatal errors while starting or running the server.
#[derive(Debug)]
pub enum RunError {
    /// Could not connect to the database.
    Database(db::DbError),
    /// A migration failed.
    Migrate(db::MigrateError),
    /// The Google sign-in client could not be built.
    Google(String),
    /// Sign in with Apple could not be set up (e.g. invalid private key).
    Apple(String),
    /// The realtime LISTEN/NOTIFY bridge could not start listening.
    Realtime(db::DbError),
    /// A built-in recurring job has an invalid schedule.
    Schedule(jobs::ScheduleError),
    /// Web Push could not be set up (e.g. an invalid VAPID key).
    WebPush(String),
    /// An add-on module's manifest is malformed (M1).
    Modules(String),
    /// The HTTP server failed or could not drain within the shutdown timeout.
    Serve(io::Error),
}

impl fmt::Display for RunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Database(err) => write!(f, "database connection failed: {err}"),
            Self::Migrate(err) => write!(f, "database migration failed: {err}"),
            Self::Google(err) => write!(f, "google sign-in setup failed: {err}"),
            Self::Apple(err) => write!(f, "sign in with apple setup failed: {err}"),
            Self::Realtime(err) => write!(f, "realtime bridge failed to start: {err}"),
            Self::Schedule(err) => write!(f, "invalid job schedule: {err}"),
            Self::WebPush(err) => write!(f, "web push setup failed: {err}"),
            Self::Modules(err) => write!(f, "module registry is invalid: {err}"),
            Self::Serve(err) => write!(f, "server error: {err}"),
        }
    }
}

impl std::error::Error for RunError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Database(err) => Some(err),
            Self::Migrate(err) => Some(err),
            Self::Google(_) | Self::Apple(_) | Self::WebPush(_) | Self::Modules(_) => None,
            Self::Realtime(err) => Some(err),
            Self::Schedule(err) => Some(err),
            Self::Serve(err) => Some(err),
        }
    }
}

/// The lifestyle modules' routes (M3), each behind its own module gate (M1).
fn lifestyle_routes(
    progress: lifestyle::ProgressItems,
    items: &items::ItemsService,
    identity: &identity::IdentityService,
) -> axum::Router {
    let gate = |key: &'static str| {
        axum::middleware::from_fn_with_state(
            items::ModuleGate {
                key,
                items: items.clone(),
                identity: identity.clone(),
            },
            items::modules::gate,
        )
    };
    let belongings = lifestyle::Belongings {
        items: progress.items.clone(),
        identity: progress.identity.clone(),
    };
    let calories = lifestyle::Calories {
        items: progress.items.clone(),
        trackers: progress.trackers.clone(),
        identity: progress.identity.clone(),
    };
    lifestyle::http::series_router(lifestyle::Series(progress.clone()))
        .layer(gate(lifestyle::SERIES.key))
        .merge(
            lifestyle::http::books_router(lifestyle::Books(progress))
                .layer(gate(lifestyle::BOOKS.key)),
        )
        .merge(lifestyle::http::calories_router(calories).layer(gate(lifestyle::CALORIES.key)))
        .merge(
            lifestyle::http::belongings_router(belongings).layer(gate(lifestyle::BELONGINGS.key)),
        )
}
