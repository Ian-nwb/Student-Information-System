-- Receipt wording each school sets to match its BIR registration.
ALTER TABLE settings
    ADD COLUMN receipt_title  TEXT NOT NULL DEFAULT 'Official receipt',
    ADD COLUMN receipt_tin    TEXT NOT NULL DEFAULT '',
    ADD COLUMN receipt_header TEXT NOT NULL DEFAULT '',
    ADD COLUMN receipt_footer TEXT NOT NULL DEFAULT '';

-- Scholarships and discounts reduce what a student owes. Stored as an amount;
-- a percentage is worked out when it is granted.
CREATE TABLE enrollment_discounts (
    id              BIGSERIAL PRIMARY KEY,
    enrollment_id   BIGINT NOT NULL REFERENCES enrollments(id) ON DELETE CASCADE,
    name            TEXT NOT NULL,
    amount_centavos BIGINT NOT NULL CHECK (amount_centavos > 0),
    granted_by      BIGINT REFERENCES users(id),
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX ON enrollment_discounts (enrollment_id);

CREATE TABLE refunds (
    id              BIGSERIAL PRIMARY KEY,
    enrollment_id   BIGINT NOT NULL REFERENCES enrollments(id),
    amount_centavos BIGINT NOT NULL CHECK (amount_centavos > 0),
    reason          TEXT NOT NULL,
    created_by      BIGINT REFERENCES users(id),
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX ON refunds (enrollment_id);

-- One row per reminder sent, so each goes out once.
CREATE TABLE billing_reminders (
    enrollment_id BIGINT NOT NULL REFERENCES enrollments(id) ON DELETE CASCADE,
    due_on        DATE NOT NULL,
    kind          TEXT NOT NULL CHECK (kind IN ('upcoming', 'past_due')),
    sent_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (enrollment_id, due_on, kind)
);

INSERT INTO permissions (key, description) VALUES
    ('billing.discount', 'Grant and remove scholarships and discounts');
INSERT INTO role_permissions (role_id, permission_key)
SELECT id, 'billing.discount' FROM roles WHERE key IN ('admin', 'owner');
