-- What visitors read without signing in: the front page, pages such as Facilities
-- or About us, and news. Each is a list of text and image blocks.
CREATE TABLE site_pages (
    id           BIGSERIAL PRIMARY KEY,
    kind         TEXT NOT NULL CHECK (kind IN ('home', 'page', 'news')),
    slug         TEXT NOT NULL UNIQUE,
    title        TEXT NOT NULL,
    summary      TEXT NOT NULL DEFAULT '',
    blocks       JSONB NOT NULL DEFAULT '[]',
    published    BOOLEAN NOT NULL DEFAULT false,
    -- Pages only: a link in the bar at the top, and a place on the front page.
    in_menu      BOOLEAN NOT NULL DEFAULT false,
    on_front     BOOLEAN NOT NULL DEFAULT false,
    position     INT NOT NULL DEFAULT 0,
    published_on DATE,
    updated_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- The front page has exactly one, which cannot be deleted.
CREATE UNIQUE INDEX site_pages_one_home ON site_pages (kind) WHERE kind = 'home';
INSERT INTO site_pages (kind, slug, title) VALUES ('home', 'home', 'About the school');
