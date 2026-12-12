INSERT INTO permissions (key, description) VALUES
    ('dashboard.view', 'See the school dashboard');
INSERT INTO role_permissions (role_id, permission_key)
SELECT id, 'dashboard.view' FROM roles WHERE key = 'owner';

CREATE INDEX ON payments (decided_at) WHERE status = 'posted';
