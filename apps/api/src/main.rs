use actix_files::{Files, NamedFile};
use actix_web::{
    App as ActixApp, HttpServer,
    dev::{HttpServiceFactory, ServiceRequest, ServiceResponse, fn_service},
    middleware::{Compress, DefaultHeaders, Logger, from_fn},
    web,
};
use sqlx::{Connection, PgPool, postgres::PgPoolOptions};

mod config;
mod dto;
mod error;
mod handlers;
mod middleware;
mod models;
mod repositories;
mod seed;
mod services;
#[cfg(test)]
mod tests;

pub struct App {
    pub db: PgPool,
    pub config: config::Config,
    pub http: reqwest::Client,
    pub mailer: Option<services::email::Mailer>,
    pub limiter: services::limiter::Limiter,
    /// While a backup is being restored: the settings shown to everyone meanwhile.
    pub restoring: std::sync::Mutex<Option<serde_json::Value>>,
}

impl App {
    fn new(db: PgPool, config: config::Config) -> web::Data<App> {
        let http = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .expect("HTTP client");
        let mailer = config.smtp.as_ref().map(services::email::mailer);
        web::Data::new(App {
            db,
            config,
            http,
            mailer,
            limiter: Default::default(),
            restoring: Default::default(),
        })
    }
}

fn api(development: bool) -> impl HttpServiceFactory {
    web::scope("/api")
        .wrap(from_fn(middleware::maintenance))
        .configure(move |c| handlers::configure(c, development))
}

fn security_headers() -> DefaultHeaders {
    DefaultHeaders::new()
        .add(("X-Content-Type-Options", "nosniff"))
        .add(("X-Frame-Options", "DENY"))
        .add(("Referrer-Policy", "same-origin"))
}

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    dotenvy::dotenv().ok();
    env_logger::init_from_env(env_logger::Env::default().default_filter_or("info"));
    let mut config = config::Config::from_env();
    // `sis-api seed` fills an empty database with a sample school year, then exits.
    // `sis-api reset-demo <database>` empties a sample database first.
    // `sis-api seed-more` adds what a sample database from an earlier version does not have yet.
    let command = std::env::args().nth(1).unwrap_or_default();
    let resetting = command == "reset-demo";
    let adding = command == "seed-more";
    let seeding = command == "seed" || resetting || adding;
    if seeding {
        config.smtp = None;
        if config.development {
            // Sample files stay in the database, out of the school's Cloudinary account.
            config.cloudinary = None;
        }
    }

    let db = PgPoolOptions::new()
        .max_connections(8)
        // Checking a connection costs a round trip, so only those idle for a while are checked.
        .test_before_acquire(false)
        .before_acquire(|conn, meta| {
            Box::pin(async move {
                if meta.idle_for > std::time::Duration::from_secs(30) {
                    conn.ping().await?;
                }
                Ok(true)
            })
        })
        .connect(&config.database_url)
        .await
        .expect("could not connect to the database");
    let password = std::env::var("SEED_PASSWORD").unwrap_or_default();
    if resetting
        && let Err(reason) = seed::clear(&db, &config, std::env::args().nth(2), &password).await
    {
        eprintln!("{reason}");
        std::process::exit(1);
    }
    sqlx::migrate!().run(&db).await.expect("migrations failed");

    let (port, development, static_dir) =
        (config.port, config.development, config.static_dir.clone());
    // Development has an auth bypass, so it is never reachable from the network.
    let host = if development { "127.0.0.1" } else { "0.0.0.0" };
    let app = App::new(db, config);
    if seeding {
        let seeded = if adding {
            seed::add_more(&app).await
        } else {
            seed::run(&app, password).await
        };
        return seeded.map_err(|e| std::io::Error::other(format!("{e:?}")));
    }
    services::users::bootstrap(&app)
        .await
        .expect("could not create the initial accounts");
    // Drops overdue registrations, sends payment reminders and deletes expired photos and sign-in records, at startup and every 10 minutes.
    let job = app.clone();
    actix_web::rt::spawn(async move {
        let mut tick = actix_web::rt::time::interval(std::time::Duration::from_secs(600));
        loop {
            tick.tick().await;
            match services::enrollment::drop_overdue(&job).await {
                Ok(0) => {}
                Ok(n) => log::info!("dropped {n} overdue registrations"),
                Err(e) => log::error!("dropping overdue registrations failed: {e:?}"),
            }
            match services::billing::send_reminders(&job).await {
                Ok(0) => {}
                Ok(n) => log::info!("sent {n} payment reminders"),
                Err(e) => log::error!("sending payment reminders failed: {e:?}"),
            }
            if let Err(e) = services::evaluation::announce(&job).await {
                log::error!("announcing faculty evaluations failed: {e:?}");
            }
            if let Err(e) = repositories::audit::purge_sign_ins(&job.db).await {
                log::error!("deleting old sign-in records failed: {e:?}");
            }
            match services::hr::purge_photos(&job).await {
                Ok(0) => {}
                Ok(n) => log::info!("deleted {n} expired time record photos"),
                Err(e) => log::error!("deleting expired time record photos failed: {e:?}"),
            }
        }
    });
    log::info!(
        "listening on http://{host}:{port}{}",
        if development {
            " (development mode)"
        } else {
            ""
        }
    );

    HttpServer::new(move || {
        let index = format!("{static_dir}/index.html");
        ActixApp::new()
            .app_data(app.clone())
            .wrap(security_headers())
            .wrap(Compress::default())
            .wrap(Logger::default())
            .service(api(development))
            // Any other path is a client-side route, so serve the app shell.
            .service(
                Files::new("/", &static_dir)
                    .index_file("index.html")
                    .default_handler(fn_service(move |req: ServiceRequest| {
                        let index = index.clone();
                        async move {
                            let (req, _) = req.into_parts();
                            let response = NamedFile::open(index)?.into_response(&req);
                            Ok(ServiceResponse::new(req, response))
                        }
                    })),
            )
    })
    .bind((host, port))?
    .run()
    .await
}
