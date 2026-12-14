-- Preschool levels before Grade 1, and which levels the school offers.
-- The ids keep the order, and the next level is always one more.
ALTER TABLE grade_levels ADD COLUMN offered BOOLEAN NOT NULL DEFAULT true;
UPDATE grade_levels SET name = 'Kinder 2 (Prep)' WHERE id = 0;
INSERT INTO grade_levels (id, name, stage) VALUES (-2, 'Nursery', 'kinder'), (-1, 'Kinder 1', 'kinder');
