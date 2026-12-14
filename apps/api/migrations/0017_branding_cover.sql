-- Schools go by two colors, and show their campus on the public pages.
ALTER TABLE settings
    ADD COLUMN second_color TEXT NOT NULL DEFAULT '#f2b632',
    ADD COLUMN cover_url    TEXT;
