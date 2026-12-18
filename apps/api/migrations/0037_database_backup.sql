-- The Superadmin saves the whole database to a file, or replaces it with one.
INSERT INTO permissions (key, description) VALUES
    ('database.manage', 'Download a backup of the whole database, or restore one');
INSERT INTO role_permissions (role_id, permission_key)
SELECT id, 'database.manage' FROM roles WHERE key = 'superadmin';
