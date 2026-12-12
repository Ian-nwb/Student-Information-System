CREATE TABLE tickets (
    id          BIGSERIAL PRIMARY KEY,
    -- The same key as the role of the staff who handle it.
    department  TEXT NOT NULL CHECK (department IN ('maintenance', 'it')),
    category    TEXT NOT NULL,
    location    TEXT NOT NULL,
    priority    TEXT NOT NULL CHECK (priority IN ('low', 'normal', 'high', 'urgent')),
    description TEXT NOT NULL,
    file_id     BIGINT REFERENCES files(id),
    status      TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'assigned', 'in_progress', 'resolved', 'closed')),
    filed_by    BIGINT NOT NULL REFERENCES users(id),
    assigned_to BIGINT REFERENCES users(id),
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    resolved_at TIMESTAMPTZ,
    closed_at   TIMESTAMPTZ,
    CHECK (status NOT IN ('assigned', 'in_progress', 'resolved') OR assigned_to IS NOT NULL)
);
CREATE INDEX ON tickets (department, status, created_at);
CREATE INDEX ON tickets (filed_by);

CREATE TABLE ticket_comments (
    id         BIGSERIAL PRIMARY KEY,
    ticket_id  BIGINT NOT NULL REFERENCES tickets(id) ON DELETE CASCADE,
    author_id  BIGINT NOT NULL REFERENCES users(id),
    -- What the author did, such as 'Resolved'. Empty for a plain comment.
    event      TEXT NOT NULL DEFAULT '',
    body       TEXT NOT NULL DEFAULT '',
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK (event <> '' OR body <> '')
);
CREATE INDEX ON ticket_comments (ticket_id, id);

INSERT INTO permissions (key, description) VALUES
    ('tickets.file', 'File maintenance and IT tickets'),
    ('tickets.maintenance', 'Handle maintenance tickets'),
    ('tickets.it', 'Handle IT tickets');
INSERT INTO role_permissions (role_id, permission_key)
SELECT r.id, p.key FROM roles r JOIN (VALUES
    ('tickets.file', ARRAY['student', 'faculty', 'registrar', 'cashier', 'hr', 'maintenance', 'it', 'admin', 'owner']),
    ('tickets.maintenance', ARRAY['maintenance', 'owner']),
    ('tickets.it', ARRAY['it', 'owner'])
) AS p(key, roles) ON r.key = ANY(p.roles);
