use std::env;

pub struct Smtp {
    pub host: String,
    pub port: u16,
    pub user: String,
    pub pass: String,
    pub from: String,
}

pub struct Cloudinary {
    pub cloud_name: String,
    pub api_key: String,
    pub api_secret: String,
}

pub struct Config {
    pub development: bool,
    pub database_url: String,
    pub jwt_secret: String,
    pub app_url: String,
    pub port: u16,
    pub static_dir: String,
    pub smtp: Option<Smtp>,
    pub cloudinary: Option<Cloudinary>,
    pub seed_superadmin: Option<(String, String)>,
}

fn var(key: &str) -> Option<String> {
    env::var(key).ok().filter(|v| !v.trim().is_empty())
}

impl Config {
    pub fn from_env() -> Self {
        let jwt_secret = var("JWT_SECRET").expect("JWT_SECRET is required");
        assert!(
            jwt_secret.len() >= 32,
            "JWT_SECRET must be at least 32 characters"
        );
        Config {
            // Anything other than an explicit "development" is treated as production.
            development: var("APP_ENV").as_deref() == Some("development"),
            database_url: var("DATABASE_URL").expect("DATABASE_URL is required"),
            jwt_secret,
            app_url: var("APP_URL")
                .or_else(|| var("RENDER_EXTERNAL_URL"))
                .unwrap_or_else(|| "http://localhost:5173".into())
                .trim_end_matches('/')
                .into(),
            port: var("PORT").and_then(|p| p.parse().ok()).unwrap_or(8080),
            static_dir: var("STATIC_DIR").unwrap_or_else(|| "../web/dist".into()),
            smtp: var("SMTP_USER")
                .zip(var("SMTP_PASS"))
                .map(|(user, pass)| Smtp {
                    host: var("SMTP_HOST").unwrap_or_else(|| "smtp.gmail.com".into()),
                    port: var("SMTP_PORT").and_then(|p| p.parse().ok()).unwrap_or(587),
                    from: var("SMTP_FROM").unwrap_or_else(|| user.clone()),
                    user,
                    pass,
                }),
            cloudinary: match (
                var("CLOUDINARY_CLOUD_NAME"),
                var("CLOUDINARY_API_KEY"),
                var("CLOUDINARY_API_SECRET"),
            ) {
                (Some(cloud_name), Some(api_key), Some(api_secret)) => Some(Cloudinary {
                    cloud_name,
                    api_key,
                    api_secret,
                }),
                _ => None,
            },
            seed_superadmin: var("SEED_SUPERADMIN_EMAIL").zip(var("SEED_SUPERADMIN_PASSWORD")),
        }
    }
}
