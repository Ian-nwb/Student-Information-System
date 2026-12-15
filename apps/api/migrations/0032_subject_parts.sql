-- A subject graded by its parts, as MAPEH is by Music, Arts, Physical Education and Health:
-- each part has its own class record, and the subject's grade is the average of the parts.
ALTER TABLE subjects ADD COLUMN part_of BIGINT REFERENCES subjects(id),
    ADD CHECK (part_of <> id);
CREATE INDEX ON subjects (part_of);
