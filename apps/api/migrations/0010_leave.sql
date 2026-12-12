-- Kinds of leave and the paid days each employee gets per calendar year. Days go by halves.
CREATE TABLE leave_types (
    key           TEXT PRIMARY KEY,
    name          TEXT NOT NULL,
    days_per_year FLOAT8 NOT NULL CHECK (days_per_year BETWEEN 0 AND 366 AND days_per_year * 2 = floor(days_per_year * 2)),
    -- The most unused days that move to the next year. 0 means none.
    carry_over    FLOAT8 NOT NULL DEFAULT 0 CHECK (carry_over BETWEEN 0 AND 366 AND carry_over * 2 = floor(carry_over * 2)),
    -- Counts rest days and holidays too, like maternity leave by law.
    every_day     BOOLEAN NOT NULL DEFAULT false,
    position      SMALLINT NOT NULL
);
-- Maternity, paternity and solo parent leave depend on the person, so HR grants them per employee.
INSERT INTO leave_types (key, name, days_per_year, every_day, position) VALUES
    ('vacation', 'Vacation', 5, false, 1),
    ('sick', 'Sick', 5, false, 2),
    ('emergency', 'Emergency', 0, false, 3),
    ('maternity', 'Maternity', 0, true, 4),
    ('paternity', 'Paternity', 0, false, 5),
    ('solo_parent', 'Solo parent', 0, false, 6);

-- An employee's own numbers for a year.
CREATE TABLE leave_credits (
    employee_id BIGINT NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
    leave_type  TEXT NOT NULL REFERENCES leave_types(key),
    year        INT NOT NULL,
    days        FLOAT8 CHECK (days BETWEEN 0 AND 366 AND days * 2 = floor(days * 2)), -- NULL is the usual number
    carried     FLOAT8 NOT NULL DEFAULT 0 CHECK (carried BETWEEN 0 AND 366 AND carried * 2 = floor(carried * 2)),
    PRIMARY KEY (employee_id, leave_type, year)
);

CREATE TABLE leave_requests (
    id          BIGSERIAL PRIMARY KEY,
    employee_id BIGINT NOT NULL REFERENCES employees(id),
    leave_type  TEXT NOT NULL REFERENCES leave_types(key),
    starts_on   DATE NOT NULL,
    ends_on     DATE NOT NULL CHECK (ends_on >= starts_on),
    half        TEXT CHECK (half IS NULL OR (half IN ('morning', 'afternoon') AND starts_on = ends_on)),
    reason      TEXT NOT NULL,
    -- A medical certificate or other proof.
    file_id     BIGINT REFERENCES files(id) ON DELETE SET NULL,
    status      TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'approved', 'rejected', 'cancelled')),
    filed_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    decided_by  BIGINT REFERENCES users(id),
    decided_at  TIMESTAMPTZ,
    note        TEXT NOT NULL DEFAULT ''
);
CREATE INDEX ON leave_requests (employee_id);
CREATE INDEX ON leave_requests (status);

-- The days a request covers. `paid` is set on approval, for as much of the day as there are credits.
CREATE TABLE leave_days (
    request_id BIGINT NOT NULL REFERENCES leave_requests(id) ON DELETE CASCADE,
    day        DATE NOT NULL,
    length     FLOAT8 NOT NULL CHECK (length IN (0.5, 1)),
    paid       FLOAT8 NOT NULL DEFAULT 0 CHECK (paid BETWEEN 0 AND length),
    PRIMARY KEY (request_id, day)
);
CREATE INDEX ON leave_days (day);

-- A holiday declared after filing gives the day back.
CREATE VIEW counted_leave_days AS
SELECT d.request_id, r.employee_id, r.leave_type, r.status, r.half, d.day, d.length, d.paid
FROM leave_days d
JOIN leave_requests r ON r.id = d.request_id
JOIN leave_types t ON t.key = r.leave_type
WHERE t.every_day OR NOT EXISTS (SELECT 1 FROM holidays h WHERE h.day = d.day);
