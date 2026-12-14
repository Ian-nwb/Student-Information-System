-- Printed records: who signs them, and how DepEd knows the school.
ALTER TABLE settings
    ADD COLUMN deped_school_id TEXT NOT NULL DEFAULT '',
    ADD COLUMN deped_region    TEXT NOT NULL DEFAULT '',
    ADD COLUMN deped_division  TEXT NOT NULL DEFAULT '',
    ADD COLUMN deped_district  TEXT NOT NULL DEFAULT '',
    ADD COLUMN head_name       TEXT NOT NULL DEFAULT '',
    ADD COLUMN head_title      TEXT NOT NULL DEFAULT 'School Principal',
    ADD COLUMN registrar_name  TEXT NOT NULL DEFAULT '';

-- Which page prints each document.
ALTER TABLE document_types ADD COLUMN key TEXT;
UPDATE document_types SET key = CASE name
    WHEN 'Form 137 (SF10)' THEN 'form137'
    WHEN 'Certified true copy of SF9' THEN 'sf9'
    WHEN 'Certificate of enrollment' THEN 'enrollment'
    WHEN 'Certificate of good moral character' THEN 'good_moral'
    WHEN 'Certificate of grades' THEN 'grades'
    WHEN 'Certificate of graduation' THEN 'graduation' END;
ALTER TABLE document_types ALTER COLUMN key SET NOT NULL, ADD UNIQUE (key);

-- How scores become grades. Each school year follows one set, so earlier years keep theirs.
CREATE TABLE grading_rules (
    id              SERIAL PRIMARY KEY,
    name            TEXT NOT NULL UNIQUE,
    -- Not yet compared with the official text.
    provisional     BOOLEAN NOT NULL DEFAULT true,
    -- The initial grade, in hundredths, that becomes a 75.
    passing_initial INT NOT NULL CHECK (passing_initial BETWEEN 5000 AND 7500)
);
CREATE TABLE grading_weights (
    rules_id      INT NOT NULL REFERENCES grading_rules(id),
    grading_group TEXT NOT NULL,
    ww            INT NOT NULL CHECK (ww >= 0),
    pt            INT NOT NULL CHECK (pt >= 0),
    qa            INT NOT NULL CHECK (qa >= 0),
    PRIMARY KEY (rules_id, grading_group),
    CHECK (ww + pt + qa = 100)
);
INSERT INTO grading_rules (name, provisional, passing_initial) VALUES
    ('DepEd Order 8, s. 2015', false, 6000),
    ('DepEd Order 15, s. 2026', true, 7000);
INSERT INTO grading_weights (rules_id, grading_group, ww, pt, qa) VALUES
    (1, 'languages', 30, 50, 20), (1, 'math_science', 40, 40, 20), (1, 'mapeh_tle', 20, 60, 20),
    (1, 'shs_core', 25, 50, 25), (1, 'shs_applied', 25, 45, 30), (1, 'shs_research', 35, 40, 25), (1, 'shs_tvl', 20, 60, 20),
    -- As reported by news and teacher sites, which disagree on some groups. To be checked against the order.
    (2, 'languages', 20, 50, 30), (2, 'math_science', 20, 50, 30), (2, 'mapeh_tle', 20, 60, 20),
    (2, 'shs_core', 20, 50, 30), (2, 'shs_applied', 20, 50, 30), (2, 'shs_research', 15, 70, 15), (2, 'shs_tvl', 20, 60, 20);
ALTER TABLE school_years ADD COLUMN grading_rules_id INT NOT NULL DEFAULT 1 REFERENCES grading_rules(id);
