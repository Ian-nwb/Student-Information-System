-- A school year is graded in four quarters, three terms or two semesters.
ALTER TABLE school_years ADD COLUMN periods SMALLINT NOT NULL DEFAULT 4 CHECK (periods IN (2, 3, 4));

-- With terms, a Senior High subject can run in the third one.
ALTER TABLE class_offerings DROP CONSTRAINT class_offerings_semester_check,
    ADD CHECK (semester BETWEEN 1 AND 3);
ALTER TABLE evaluation_forms DROP CONSTRAINT evaluation_forms_semester_check,
    ADD CHECK (semester BETWEEN 1 AND 3);
