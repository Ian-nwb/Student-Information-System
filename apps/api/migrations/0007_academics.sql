-- Grades (DepEd Order 8, s. 2015) and daily student attendance.

-- The subject group decides the weights of Written Works, Performance Tasks
-- and Quarterly Assessment.
ALTER TABLE subjects ADD COLUMN grading_group TEXT NOT NULL DEFAULT 'languages'
    CHECK (grading_group IN ('languages', 'math_science', 'mapeh_tle', 'shs_core', 'shs_applied', 'shs_research', 'shs_tvl'));
UPDATE subjects SET grading_group = 'shs_applied' WHERE grade_level_id >= 11;
UPDATE subjects SET grading_group = 'math_science'
    WHERE grade_level_id BETWEEN 1 AND 10 AND (name ILIKE '%mathematic%' OR name ILIKE '%science%');
UPDATE subjects SET grading_group = 'mapeh_tle'
    WHERE grade_level_id BETWEEN 1 AND 10
    AND (name ILIKE '%music%' OR name ILIKE '%livelihood%' OR name ILIKE '%pangkabuhayan%');

-- One quarter of one class. Teachers enter each learner's raw score totals per
-- component against the highest possible score; the grades are computed.
CREATE TABLE grade_sheets (
    id              BIGSERIAL PRIMARY KEY,
    offering_id     BIGINT NOT NULL REFERENCES class_offerings(id) ON DELETE CASCADE,
    quarter         SMALLINT NOT NULL CHECK (quarter BETWEEN 1 AND 4),
    ww_max          INT NOT NULL DEFAULT 0 CHECK (ww_max BETWEEN 0 AND 10000),
    pt_max          INT NOT NULL DEFAULT 0 CHECK (pt_max BETWEEN 0 AND 10000),
    qa_max          INT NOT NULL DEFAULT 0 CHECK (qa_max BETWEEN 0 AND 10000),
    status          TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'submitted', 'locked', 'released')),
    returned_reason TEXT NOT NULL DEFAULT '',
    submitted_at    TIMESTAMPTZ,
    submitted_by    BIGINT REFERENCES users(id),
    locked_at       TIMESTAMPTZ,
    locked_by       BIGINT REFERENCES users(id),
    released_at     TIMESTAMPTZ,
    released_by     BIGINT REFERENCES users(id),
    UNIQUE (offering_id, quarter)
);
CREATE INDEX ON grade_sheets (quarter, status);

CREATE TABLE grade_entries (
    sheet_id      BIGINT NOT NULL REFERENCES grade_sheets(id) ON DELETE CASCADE,
    enrollment_id BIGINT NOT NULL REFERENCES enrollments(id) ON DELETE CASCADE,
    ww            INT CHECK (ww >= 0),
    pt            INT CHECK (pt >= 0),
    qa            INT CHECK (qa >= 0),
    -- Initial grade in hundredths, and the transmuted quarterly grade.
    initial_grade INT,
    grade         SMALLINT CHECK (grade BETWEEN 60 AND 100),
    PRIMARY KEY (sheet_id, enrollment_id)
);
CREATE INDEX ON grade_entries (enrollment_id);

CREATE TABLE student_attendance (
    enrollment_id BIGINT NOT NULL REFERENCES enrollments(id) ON DELETE CASCADE,
    day           DATE NOT NULL,
    status        TEXT NOT NULL CHECK (status IN ('present', 'absent', 'late', 'excused')),
    recorded_by   BIGINT REFERENCES users(id),
    recorded_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (enrollment_id, day)
);

-- Column choices remembered per import source.
CREATE TABLE csv_mappings (
    source     TEXT PRIMARY KEY,
    mapping    JSONB NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

INSERT INTO permissions (key, description) VALUES
    ('grades.view', 'See every class record, grade and report card'),
    ('grades.manage', 'Lock, return and release grades'),
    ('attendance.view', 'See student attendance for every section'),
    ('attendance.manage', 'Record student attendance for any section');
INSERT INTO role_permissions (role_id, permission_key)
SELECT r.id, p.key FROM roles r, (VALUES
    ('registrar', 'grades.view'), ('registrar', 'grades.manage'), ('registrar', 'attendance.view'),
    ('admin', 'grades.view'), ('admin', 'attendance.view'),
    ('owner', 'grades.view'), ('owner', 'grades.manage'), ('owner', 'attendance.view'), ('owner', 'attendance.manage')
) AS p(role, key) WHERE r.key = p.role;
