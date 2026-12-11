CREATE TABLE school_years (
    id                   BIGSERIAL PRIMARY KEY,
    name                 TEXT NOT NULL UNIQUE,
    starts_on            DATE NOT NULL,
    ends_on              DATE NOT NULL CHECK (ends_on > starts_on),
    is_current           BOOLEAN NOT NULL DEFAULT false,
    downpayment_centavos BIGINT NOT NULL DEFAULT 500000 CHECK (downpayment_centavos >= 0)
);
CREATE UNIQUE INDEX one_current_school_year ON school_years (is_current) WHERE is_current;

-- The id is the grade number; Kinder is 0. Fixed by DepEd, so not editable.
CREATE TABLE grade_levels (
    id    INT PRIMARY KEY,
    name  TEXT NOT NULL,
    stage TEXT NOT NULL CHECK (stage IN ('kinder', 'elementary', 'junior_high', 'senior_high'))
);
INSERT INTO grade_levels (id, name, stage) VALUES
    (0, 'Kinder', 'kinder'),
    (1, 'Grade 1', 'elementary'), (2, 'Grade 2', 'elementary'), (3, 'Grade 3', 'elementary'),
    (4, 'Grade 4', 'elementary'), (5, 'Grade 5', 'elementary'), (6, 'Grade 6', 'elementary'),
    (7, 'Grade 7', 'junior_high'), (8, 'Grade 8', 'junior_high'),
    (9, 'Grade 9', 'junior_high'), (10, 'Grade 10', 'junior_high'),
    (11, 'Grade 11', 'senior_high'), (12, 'Grade 12', 'senior_high');

CREATE TABLE subjects (
    id             BIGSERIAL PRIMARY KEY,
    grade_level_id INT NOT NULL REFERENCES grade_levels(id),
    code           TEXT NOT NULL UNIQUE,
    name           TEXT NOT NULL
);

CREATE TABLE rooms (
    id   BIGSERIAL PRIMARY KEY,
    name TEXT NOT NULL UNIQUE
);

CREATE TABLE sections (
    id             BIGSERIAL PRIMARY KEY,
    school_year_id BIGINT NOT NULL REFERENCES school_years(id),
    grade_level_id INT NOT NULL REFERENCES grade_levels(id),
    name           TEXT NOT NULL,
    -- Senior High only.
    strand         TEXT CHECK (strand IN ('STEM', 'ABM', 'HUMSS', 'GAS', 'TVL')),
    capacity       INT NOT NULL CHECK (capacity BETWEEN 1 AND 100),
    adviser_id     BIGINT REFERENCES users(id),
    UNIQUE (school_year_id, name),
    CHECK ((grade_level_id >= 11) = (strand IS NOT NULL))
);

-- A subject taught to a section by a teacher: the teaching load.
CREATE TABLE class_offerings (
    id         BIGSERIAL PRIMARY KEY,
    section_id BIGINT NOT NULL REFERENCES sections(id) ON DELETE CASCADE,
    subject_id BIGINT NOT NULL REFERENCES subjects(id),
    teacher_id BIGINT REFERENCES users(id),
    -- Senior High subjects run for one semester; NULL means the whole year.
    semester   SMALLINT CHECK (semester IN (1, 2)),
    UNIQUE NULLS NOT DISTINCT (section_id, subject_id, semester)
);

CREATE TABLE schedule_slots (
    id          BIGSERIAL PRIMARY KEY,
    offering_id BIGINT NOT NULL REFERENCES class_offerings(id) ON DELETE CASCADE,
    day         SMALLINT NOT NULL CHECK (day BETWEEN 1 AND 6), -- Monday to Saturday
    starts_at   TIME NOT NULL,
    ends_at     TIME NOT NULL CHECK (ends_at > starts_at),
    room_id     BIGINT REFERENCES rooms(id)
);
CREATE INDEX ON schedule_slots (offering_id);

CREATE TABLE fee_items (
    id             BIGSERIAL PRIMARY KEY,
    school_year_id BIGINT NOT NULL REFERENCES school_years(id),
    grade_level_id INT NOT NULL REFERENCES grade_levels(id),
    name           TEXT NOT NULL,
    amount_centavos BIGINT NOT NULL CHECK (amount_centavos BETWEEN 0 AND 100000000000),
    UNIQUE (school_year_id, grade_level_id, name)
);

INSERT INTO permissions (key, description) VALUES
    ('setup.view', 'View school years, sections, subjects, schedules and fees'),
    ('setup.manage', 'Edit school years, sections, subjects, schedules and fees');

INSERT INTO role_permissions (role_id, permission_key)
SELECT r.id, p.key FROM roles r JOIN permissions p ON
    (r.key IN ('admin', 'owner') AND p.key IN ('setup.view', 'setup.manage')) OR
    (r.key = 'registrar' AND p.key = 'setup.view');
