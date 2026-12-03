-- Subscriptions (PRD M2, T6.2.2). `subscriptions` and `subscription_renewals` are owned by the
-- `finance` crate; the notification type check is widened for the `notifications` crate.
-- Additive only.
--
-- A subscription is an item of kind `module:budget-subscription`; this is its detail table, so it
-- follows the item's lifetime through the foreign key. `category_id` is the budget category (a
-- tracker item) its fee goes to: no foreign key, since the category may be deleted on its own;
-- the charge then finds no tracker and is skipped. `charged_by` (who created it) is who the
-- charges are written as and who is reminded; no foreign key to users (owned by another module).
--
-- `subscription_renewals` records, per renewal day, that the reminder went out and that the fee
-- was written to the budget, so each happens at most once.

CREATE TABLE subscriptions (
    item_id       uuid           PRIMARY KEY REFERENCES items (id) ON DELETE CASCADE,
    category_id   uuid           NOT NULL,
    amount        numeric(20, 4) NOT NULL CHECK (amount > 0),
    every         text           NOT NULL CHECK (every IN ('month', 'year')),
    first_renewal date           NOT NULL,
    remind_days   smallint       CHECK (remind_days BETWEEN 0 AND 30),
    charged_by    uuid           NOT NULL,
    created_at    timestamptz    NOT NULL,
    updated_at    timestamptz    NOT NULL
);

CREATE TABLE subscription_renewals (
    subscription_id uuid        NOT NULL REFERENCES subscriptions (item_id) ON DELETE CASCADE,
    renewal_date    date        NOT NULL,
    reminded_at     timestamptz,
    charged_at      timestamptz,
    entry_id        uuid,
    PRIMARY KEY (subscription_id, renewal_date)
);

ALTER TABLE notifications DROP CONSTRAINT notifications_type_check;
ALTER TABLE notifications ADD CONSTRAINT notifications_type_check CHECK (type IN (
    'invitation', 'assignment', 'routine_reminder', 'nudge', 'reaction', 'sharing_change',
    'forgotten_reminder', 'weekly_summary', 'subscription_reminder'));

ALTER TABLE notification_prefs DROP CONSTRAINT notification_prefs_type_check;
ALTER TABLE notification_prefs ADD CONSTRAINT notification_prefs_type_check CHECK (type IN (
    'invitation', 'assignment', 'routine_reminder', 'nudge', 'reaction', 'sharing_change',
    'forgotten_reminder', 'weekly_summary', 'subscription_reminder'));
