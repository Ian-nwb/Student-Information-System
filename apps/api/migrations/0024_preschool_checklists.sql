-- Nursery and Kinder are reported on a checklist of skills instead of numeric grades.
CREATE TABLE checklist_items (
    id             BIGSERIAL PRIMARY KEY,
    grade_level_id INT NOT NULL REFERENCES grade_levels(id) CHECK (grade_level_id <= 0),
    area           TEXT NOT NULL,
    skill          TEXT NOT NULL,
    position       INT NOT NULL,
    -- A skill taken off the list stays on the report cards that already rate it.
    active         BOOLEAN NOT NULL DEFAULT true
);
CREATE INDEX ON checklist_items (grade_level_id, position);

-- One checklist per section and grading period. No row means nobody has started it.
CREATE TABLE checklists (
    section_id      BIGINT NOT NULL REFERENCES sections(id) ON DELETE CASCADE,
    period          SMALLINT NOT NULL CHECK (period BETWEEN 1 AND 4),
    status          TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'submitted', 'released')),
    returned_reason TEXT NOT NULL DEFAULT '',
    submitted_at    TIMESTAMPTZ,
    released_at     TIMESTAMPTZ,
    PRIMARY KEY (section_id, period)
);

-- Kept with the enrollment, so they follow a learner who moves to another section.
CREATE TABLE checklist_ratings (
    enrollment_id BIGINT NOT NULL REFERENCES enrollments(id) ON DELETE CASCADE,
    period        SMALLINT NOT NULL CHECK (period BETWEEN 1 AND 4),
    item_id       BIGINT NOT NULL REFERENCES checklist_items(id),
    rating        TEXT NOT NULL CHECK (rating IN ('B', 'D', 'C')),
    PRIMARY KEY (enrollment_id, period, item_id)
);
CREATE INDEX ON checklist_ratings (item_id);

CREATE TABLE checklist_remarks (
    enrollment_id BIGINT NOT NULL REFERENCES enrollments(id) ON DELETE CASCADE,
    period        SMALLINT NOT NULL CHECK (period BETWEEN 1 AND 4),
    remarks       TEXT NOT NULL,
    PRIMARY KEY (enrollment_id, period)
);

-- A starting list for each school to change.
INSERT INTO checklist_items (grade_level_id, area, skill, position)
SELECT grade_level_id, area, skill, row_number() OVER (PARTITION BY grade_level_id ORDER BY n)
FROM (VALUES
    (1, -2, 'Health and motor development', 'Washes and dries hands with help'),
    (2, -2, 'Health and motor development', 'Eats snacks without help'),
    (3, -2, 'Health and motor development', 'Runs, jumps and climbs safely'),
    (4, -2, 'Health and motor development', 'Holds a crayon and scribbles or draws lines'),
    (5, -2, 'Social and emotional development', 'Separates from parents calmly'),
    (6, -2, 'Social and emotional development', 'Plays beside and with other children'),
    (7, -2, 'Social and emotional development', 'Follows simple classroom rules'),
    (8, -2, 'Language and literacy', 'Says own name when asked'),
    (9, -2, 'Language and literacy', 'Follows one-step directions'),
    (10, -2, 'Language and literacy', 'Names familiar people, animals and objects'),
    (11, -2, 'Language and literacy', 'Joins in songs and rhymes'),
    (12, -2, 'Mathematics', 'Sorts objects by color'),
    (13, -2, 'Mathematics', 'Counts up to 5 objects'),
    (14, -2, 'Understanding the world', 'Points to the parts of the body'),
    (15, -2, 'Understanding the world', 'Shows interest in plants and animals'),
    (16, -1, 'Health and motor development', 'Washes hands and uses the toilet without help'),
    (17, -1, 'Health and motor development', 'Hops, balances and catches a ball'),
    (18, -1, 'Health and motor development', 'Cuts along a straight line'),
    (19, -1, 'Health and motor development', 'Traces and copies lines and shapes'),
    (20, -1, 'Social and emotional development', 'Says how he or she feels'),
    (21, -1, 'Social and emotional development', 'Shares and takes turns'),
    (22, -1, 'Social and emotional development', 'Uses polite words such as po, opo, please and thank you'),
    (23, -1, 'Language and literacy', 'Speaks in short sentences'),
    (24, -1, 'Language and literacy', 'Follows two-step directions'),
    (25, -1, 'Language and literacy', 'Names most letters of the alphabet'),
    (26, -1, 'Language and literacy', 'Retells a short story in own words'),
    (27, -1, 'Mathematics', 'Counts up to 10 objects'),
    (28, -1, 'Mathematics', 'Names basic shapes and colors'),
    (29, -1, 'Mathematics', 'Compares objects by size and length'),
    (30, -1, 'Understanding the world', 'Names members of the family and people in school'),
    (31, -1, 'Understanding the world', 'Describes the weather'),
    (32, 0, 'Health and motor development', 'Takes care of own needs, such as dressing and packing a bag'),
    (33, 0, 'Health and motor development', 'Joins games and exercises with control and balance'),
    (34, 0, 'Health and motor development', 'Cuts, pastes and colors neatly'),
    (35, 0, 'Health and motor development', 'Writes own name'),
    (36, 0, 'Social and emotional development', 'Works and plays well with others'),
    (37, 0, 'Social and emotional development', 'Finishes a task without being reminded'),
    (38, 0, 'Social and emotional development', 'Shows respect to classmates and elders'),
    (39, 0, 'Social and emotional development', 'Takes responsibility for own things'),
    (40, 0, 'Language and literacy', 'Tells about an experience in complete sentences'),
    (41, 0, 'Language and literacy', 'Names and writes upper and lower case letters'),
    (42, 0, 'Language and literacy', 'Gives the sound of each letter'),
    (43, 0, 'Language and literacy', 'Reads simple words'),
    (44, 0, 'Language and literacy', 'Answers questions about a story'),
    (45, 0, 'Mathematics', 'Counts, reads and writes numbers up to 20'),
    (46, 0, 'Mathematics', 'Adds and subtracts using up to 10 objects'),
    (47, 0, 'Mathematics', 'Continues a pattern'),
    (48, 0, 'Mathematics', 'Tells the days of the week and the time by the hour'),
    (49, 0, 'Understanding the world', 'Names the five senses and what they are for'),
    (50, 0, 'Understanding the world', 'Tells what plants and animals need'),
    (51, 0, 'Understanding the world', 'Describes places and helpers in the community')
) v (n, grade_level_id, area, skill);
