-- Subjects, rooms, teaching loads and class schedules can be handed to the Registrar
-- (or an academic coordinator) without the rest of school setup. Admin and Owner keep them.
INSERT INTO permissions (key, description) VALUES
    ('setup.schedule', 'Edit subjects, rooms, teaching loads and class schedules');

INSERT INTO role_permissions (role_id, permission_key)
SELECT id, 'setup.schedule' FROM roles WHERE key IN ('admin', 'owner');
