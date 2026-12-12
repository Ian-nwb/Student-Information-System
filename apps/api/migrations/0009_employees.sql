-- Employee records, kept by HR for staff accounts.
CREATE TABLE employees (
    id                 BIGSERIAL PRIMARY KEY,
    user_id            BIGINT NOT NULL UNIQUE REFERENCES users(id),
    employee_number    TEXT NOT NULL UNIQUE,
    position           TEXT NOT NULL,
    department         TEXT NOT NULL,
    employment_type    TEXT NOT NULL CHECK (employment_type IN ('full_time', 'part_time')),
    pay_basis          TEXT NOT NULL CHECK (pay_basis IN ('monthly', 'hourly')),
    rate_centavos      BIGINT NOT NULL CHECK (rate_centavos >= 0),
    allowance_centavos BIGINT NOT NULL DEFAULT 0 CHECK (allowance_centavos >= 0),
    sss_number         TEXT NOT NULL DEFAULT '',
    philhealth_number  TEXT NOT NULL DEFAULT '',
    pagibig_number     TEXT NOT NULL DEFAULT '',
    tin                TEXT NOT NULL DEFAULT '',
    bank_account       TEXT NOT NULL DEFAULT '',
    hired_on           DATE NOT NULL,
    separated_on       DATE CHECK (separated_on >= hired_on),
    -- Unpaid meal break, the same on every working day.
    break_starts_at    TIME,
    break_ends_at      TIME,
    CHECK ((break_starts_at IS NULL) = (break_ends_at IS NULL) AND (break_starts_at IS NULL OR break_ends_at > break_starts_at))
);

-- Working hours per weekday. A day without a row is a rest day.
CREATE TABLE employee_shifts (
    employee_id BIGINT NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
    day         SMALLINT NOT NULL CHECK (day BETWEEN 1 AND 7), -- Monday to Sunday
    starts_at   TIME NOT NULL,
    ends_at     TIME NOT NULL CHECK (ends_at > starts_at),
    PRIMARY KEY (employee_id, day)
);

-- One time in and time out, in Philippine time. A day can have several.
CREATE TABLE time_entries (
    id           BIGSERIAL PRIMARY KEY,
    employee_id  BIGINT NOT NULL REFERENCES employees(id),
    day          DATE NOT NULL,
    time_in      TIME NOT NULL,
    time_out     TIME CHECK (time_out > time_in),
    -- Emptied when the photo passes the retention period.
    in_photo_id  BIGINT REFERENCES files(id) ON DELETE SET NULL,
    out_photo_id BIGINT REFERENCES files(id) ON DELETE SET NULL,
    -- Set when HR added or changed the entry by hand. A void entry stays visible but does not count.
    void         BOOLEAN NOT NULL DEFAULT false,
    edited_by    BIGINT REFERENCES users(id),
    edited_at    TIMESTAMPTZ,
    edit_reason  TEXT NOT NULL DEFAULT '',
    CHECK ((edited_by IS NULL) = (edited_at IS NULL)),
    CHECK (NOT void OR edited_by IS NOT NULL)
);
CREATE INDEX ON time_entries (employee_id, day);
CREATE INDEX ON time_entries (day);
CREATE UNIQUE INDEX one_open_time_entry ON time_entries (employee_id, day) WHERE time_out IS NULL AND NOT void;

-- Days without work or classes: nobody is absent on them.
CREATE TABLE holidays (
    day  DATE PRIMARY KEY,
    name TEXT NOT NULL
);

-- How long time record photos are kept (Data Privacy Act).
ALTER TABLE settings ADD COLUMN time_photo_days INT NOT NULL DEFAULT 90 CHECK (time_photo_days BETWEEN 30 AND 365);

INSERT INTO permissions (key, description) VALUES
    ('hr.manage', 'Manage employee records, time records and holidays');
INSERT INTO role_permissions (role_id, permission_key)
SELECT id, 'hr.manage' FROM roles WHERE key IN ('hr', 'owner');
