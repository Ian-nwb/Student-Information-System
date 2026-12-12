-- Holidays affect the whole school, so the Admin sets them too, without access to HR records.
INSERT INTO permissions (key, description) VALUES
    ('holidays.manage', 'Set school holidays');
INSERT INTO role_permissions (role_id, permission_key)
SELECT id, 'holidays.manage' FROM roles WHERE key IN ('admin', 'hr', 'owner');
