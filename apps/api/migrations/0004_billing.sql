-- Where families send payments, and the official receipt counter.
ALTER TABLE settings
    ADD COLUMN bank_name           TEXT NOT NULL DEFAULT '',
    ADD COLUMN bank_account_name   TEXT NOT NULL DEFAULT '',
    ADD COLUMN bank_account_number TEXT NOT NULL DEFAULT '',
    ADD COLUMN payment_qr_file_id  BIGINT REFERENCES files(id),
    ADD COLUMN last_receipt_number BIGINT NOT NULL DEFAULT 0;

-- School-wide installment due dates. Statements read them live, so a change
-- applies to every student at once.
CREATE TABLE due_dates (
    id             BIGSERIAL PRIMARY KEY,
    school_year_id BIGINT NOT NULL REFERENCES school_years(id) ON DELETE CASCADE,
    due_on         DATE NOT NULL,
    UNIQUE (school_year_id, due_on)
);

-- Fees are copied onto the statement at registration, so later changes to the
-- fee schedule do not change bills already issued.
ALTER TABLE enrollments ADD COLUMN downpayment_centavos BIGINT CHECK (downpayment_centavos >= 0);
CREATE TABLE enrollment_fees (
    id              BIGSERIAL PRIMARY KEY,
    enrollment_id   BIGINT NOT NULL REFERENCES enrollments(id) ON DELETE CASCADE,
    name            TEXT NOT NULL,
    amount_centavos BIGINT NOT NULL CHECK (amount_centavos >= 0)
);
CREATE INDEX ON enrollment_fees (enrollment_id);

INSERT INTO enrollment_fees (enrollment_id, name, amount_centavos)
SELECT e.id, f.name, f.amount_centavos FROM enrollments e
JOIN fee_items f ON f.school_year_id = e.school_year_id AND f.grade_level_id = e.grade_level_id
WHERE e.status IN ('registered', 'enrolled');
UPDATE enrollments e SET downpayment_centavos = y.downpayment_centavos
FROM school_years y WHERE y.id = e.school_year_id AND e.status IN ('registered', 'enrolled');

CREATE TABLE payments (
    id               BIGSERIAL PRIMARY KEY,
    enrollment_id    BIGINT NOT NULL REFERENCES enrollments(id),
    method           TEXT NOT NULL CHECK (method IN ('qr', 'bank', 'onsite')),
    amount_centavos  BIGINT NOT NULL CHECK (amount_centavos > 0),
    reference        TEXT NOT NULL DEFAULT '',
    receipt_file_id  BIGINT REFERENCES files(id),
    status           TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'posted', 'rejected')),
    rejection_reason TEXT NOT NULL DEFAULT '',
    submitted_by     BIGINT REFERENCES users(id),
    submitted_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    decided_by       BIGINT REFERENCES users(id),
    decided_at       TIMESTAMPTZ,
    receipt_number   BIGINT UNIQUE,
    CHECK ((status = 'posted') = (receipt_number IS NOT NULL)),
    CHECK (method = 'onsite' OR receipt_file_id IS NOT NULL)
);
CREATE INDEX ON payments (enrollment_id);
CREATE INDEX ON payments (submitted_at) WHERE status = 'pending';

INSERT INTO permissions (key, description) VALUES
    ('billing.view', 'View statements of account and payments'),
    ('billing.manage', 'Record, verify and reject payments'),
    ('billing.schedule', 'Set the school-wide payment due dates');

INSERT INTO role_permissions (role_id, permission_key)
SELECT r.id, p.key FROM roles r JOIN permissions p ON
    (r.key IN ('cashier', 'admin', 'owner') AND p.key = 'billing.view') OR
    (r.key IN ('cashier', 'owner') AND p.key = 'billing.manage') OR
    (r.key IN ('registrar', 'owner') AND p.key = 'billing.schedule');
