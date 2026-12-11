CREATE TABLE users (
    id            BIGSERIAL PRIMARY KEY,
    email         TEXT NOT NULL UNIQUE CHECK (email = lower(email)),
    full_name     TEXT NOT NULL,
    password_hash TEXT,
    active        BOOLEAN NOT NULL DEFAULT true,
    is_demo       BOOLEAN NOT NULL DEFAULT false,
    token_version INT NOT NULL DEFAULT 0,
    failed_logins INT NOT NULL DEFAULT 0,
    locked_until  TIMESTAMPTZ,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE roles (
    id   SERIAL PRIMARY KEY,
    key  TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL
);

CREATE TABLE permissions (
    key         TEXT PRIMARY KEY,
    description TEXT NOT NULL
);

CREATE TABLE role_permissions (
    role_id        INT NOT NULL REFERENCES roles(id) ON DELETE CASCADE,
    permission_key TEXT NOT NULL REFERENCES permissions(key) ON DELETE CASCADE,
    PRIMARY KEY (role_id, permission_key)
);

CREATE TABLE user_roles (
    user_id BIGINT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    role_id INT NOT NULL REFERENCES roles(id) ON DELETE CASCADE,
    PRIMARY KEY (user_id, role_id)
);

CREATE TABLE password_tokens (
    token_hash TEXT PRIMARY KEY,
    user_id    BIGINT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    expires_at TIMESTAMPTZ NOT NULL
);

CREATE TABLE settings (
    id                  BOOLEAN PRIMARY KEY DEFAULT true CHECK (id),
    school_name         TEXT NOT NULL DEFAULT 'Your School Name',
    address             TEXT NOT NULL DEFAULT '',
    contact_email       TEXT NOT NULL DEFAULT '',
    contact_phone       TEXT NOT NULL DEFAULT '',
    accent_color        TEXT NOT NULL DEFAULT '#1f5c43',
    logo_url            TEXT,
    maintenance_on      BOOLEAN NOT NULL DEFAULT false,
    maintenance_message TEXT NOT NULL DEFAULT ''
);
INSERT INTO settings DEFAULT VALUES;

CREATE TABLE audit_logs (
    id         BIGSERIAL PRIMARY KEY,
    actor_id   BIGINT REFERENCES users(id) ON DELETE SET NULL,
    action     TEXT NOT NULL,
    detail     TEXT NOT NULL DEFAULT '',
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE notifications (
    id         BIGSERIAL PRIMARY KEY,
    user_id    BIGINT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    title      TEXT NOT NULL,
    body       TEXT NOT NULL DEFAULT '',
    read_at    TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX ON notifications (user_id, created_at DESC);

INSERT INTO roles (key, name) VALUES
    ('student', 'Student'),
    ('parent', 'Parent / Guardian'),
    ('faculty', 'Faculty'),
    ('registrar', 'Registrar'),
    ('cashier', 'Cashier'),
    ('hr', 'HR / Payroll'),
    ('maintenance', 'Maintenance Staff'),
    ('it', 'IT Staff'),
    ('admin', 'Admin'),
    ('owner', 'Owner'),
    ('superadmin', 'Superadmin');

INSERT INTO permissions (key, description) VALUES
    ('users.manage', 'Create, deactivate, reset users and assign roles'),
    ('settings.manage', 'Edit school branding and setup'),
    ('maintenance.manage', 'Turn maintenance mode on or off'),
    ('audit.view', 'View the audit log');

INSERT INTO role_permissions (role_id, permission_key)
SELECT r.id, p.key FROM roles r JOIN permissions p ON
    (r.key = 'superadmin' AND p.key IN ('users.manage', 'maintenance.manage', 'audit.view')) OR
    (r.key = 'owner' AND p.key IN ('users.manage', 'settings.manage', 'audit.view')) OR
    (r.key = 'admin' AND p.key = 'settings.manage');
