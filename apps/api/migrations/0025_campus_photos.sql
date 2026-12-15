-- Several photos of the campus, shown in turn on the front page.
ALTER TABLE settings ADD COLUMN cover_urls TEXT[] NOT NULL DEFAULT '{}' CHECK (cardinality(cover_urls) <= 8);
UPDATE settings SET cover_urls = ARRAY[cover_url] WHERE cover_url IS NOT NULL;
ALTER TABLE settings DROP COLUMN cover_url;
