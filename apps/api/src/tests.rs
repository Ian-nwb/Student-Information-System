//! End-to-end checks of the security rules. Needs DATABASE_URL pointing at a
//! Postgres where temporary databases can be created.

use actix_web::{App as ActixApp, cookie::Cookie, http::Method, test, web};
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::{App, api, config::Config, services};

const PASSWORD: &str = "correct-horse-battery";

fn config(development: bool) -> Config {
    Config {
        development,
        database_url: String::new(),
        jwt_secret: "test-secret-that-is-at-least-32-characters".into(),
        app_url: "http://localhost".into(),
        port: 0,
        static_dir: String::new(),
        smtp: None,
        cloudinary: None,
        seed_superadmin: Some(("root@example.test".into(), PASSWORD.into())),
    }
}

async fn start(db: PgPool, development: bool) -> web::Data<App> {
    let app = App::new(db, config(development));
    services::users::bootstrap(&app).await.unwrap();
    app
}

macro_rules! service {
    ($app:expr) => {
        test::init_service(
            ActixApp::new()
                .app_data($app.clone())
                .service(api($app.config.development)),
        )
        .await
    };
}

macro_rules! call {
    ($srv:expr, $method:ident, $uri:expr, $cookie:expr, $body:expr) => {{
        let mut req = test::TestRequest::default()
            .method(Method::$method)
            .uri($uri);
        if let Some(c) = &$cookie {
            req = req.cookie(Cookie::clone(c));
        }
        if let Some(b) = Option::<Value>::from($body) {
            req = req.set_json(b);
        }
        let res = test::call_service(&$srv, req.to_request()).await;
        let status = res.status().as_u16();
        let cookie = res.response().cookies().next().map(|c| c.into_owned());
        let body: Value =
            serde_json::from_slice(&test::read_body(res).await).unwrap_or(Value::Null);
        (status, body, cookie)
    }};
}

const NONE: Option<Cookie<'static>> = None;

macro_rules! sign_in {
    ($srv:expr, $email:expr, $password:expr) => {{
        let (status, _, cookie) =
            call!($srv, POST, "/api/auth/login", NONE, Some(json!({ "email": $email, "password": $password })));
        assert_eq!(status, 204);
        cookie
    }};
}

/// Creates a user through the API and sets the password using the returned link.
macro_rules! invite {
    ($srv:expr, $admin:expr, $email:expr, $role:expr) => {{
        let (status, body, _) = call!($srv, POST, "/api/users", $admin,
            Some(json!({ "email": $email, "full_name": "Test Person", "roles": [$role] })));
        assert_eq!(status, 201, "{body}");
        let token = body["link"].as_str().unwrap().split('#').nth(1).unwrap().to_owned();
        let set = json!({ "token": token, "password": PASSWORD });
        assert_eq!(call!($srv, POST, "/api/auth/set-password", NONE, Some(set.clone())).0, 204);
        // The link works only once.
        assert_eq!(call!($srv, POST, "/api/auth/set-password", NONE, Some(set)).0, 400);
        sign_in!($srv, $email, PASSWORD)
    }};
}

#[sqlx::test]
async fn access_rules(db: PgPool) {
    let app = start(db, false).await;
    let srv = service!(app);

    assert_eq!(call!(srv, GET, "/api/auth/me", NONE, None::<Value>).0, 401);
    let root = sign_in!(srv, "ROOT@example.test", PASSWORD);
    let owner = invite!(srv, root, "owner@example.test", "owner");
    let student = invite!(srv, root, "student@example.test", "student");

    assert_eq!(call!(srv, GET, "/api/users", student, None::<Value>).0, 403);
    // The Owner manages users but cannot take over system control.
    let (status, _, _) = call!(
        srv,
        POST,
        "/api/users",
        owner,
        Some(json!({ "email": "x@example.test", "full_name": "X Y", "roles": ["superadmin"] }))
    );
    assert_eq!(status, 403);
    let root_id = call!(srv, GET, "/api/auth/me", root, None::<Value>).1["id"]
        .as_i64()
        .unwrap();
    assert_eq!(
        call!(
            srv,
            POST,
            &format!("/api/users/{root_id}/reset-password"),
            owner,
            None::<Value>
        )
        .0,
        403
    );
    assert_eq!(
        call!(
            srv,
            PUT,
            "/api/settings/maintenance",
            owner,
            Some(json!({ "on": true, "message": "" }))
        )
        .0,
        403
    );
    // Nobody can drop their own roles and lock the system out.
    let (status, _, _) = call!(
        srv,
        PUT,
        &format!("/api/users/{root_id}"),
        root,
        Some(json!({ "full_name": "Root", "roles": ["student"], "active": true }))
    );
    assert_eq!(status, 403);

    // The development bypass does not exist in production.
    assert_eq!(
        call!(
            srv,
            POST,
            "/api/dev/login-as",
            NONE,
            Some(json!({ "role": "owner" }))
        )
        .0,
        404
    );

    // Deactivation ends the session at once.
    let student_id = call!(srv, GET, "/api/auth/me", student, None::<Value>).1["id"]
        .as_i64()
        .unwrap();
    let (status, _, _) = call!(
        srv,
        PUT,
        &format!("/api/users/{student_id}"),
        root,
        Some(json!({ "full_name": "Test Person", "roles": ["student"], "active": false }))
    );
    assert_eq!(status, 204);
    assert_eq!(
        call!(srv, GET, "/api/auth/me", student, None::<Value>).0,
        401
    );

    // Maintenance mode: only the Superadmin gets through.
    assert_eq!(
        call!(
            srv,
            PUT,
            "/api/settings/maintenance",
            root,
            Some(json!({ "on": true, "message": "Back soon" }))
        )
        .0,
        204
    );
    assert_eq!(call!(srv, GET, "/api/auth/me", owner, None::<Value>).0, 503);
    assert_eq!(call!(srv, GET, "/api/auth/me", root, None::<Value>).0, 200);
    assert_eq!(
        call!(
            srv,
            POST,
            "/api/auth/login",
            NONE,
            Some(json!({ "email": "owner@example.test", "password": PASSWORD }))
        )
        .0,
        503
    );
    assert_eq!(
        call!(srv, GET, "/api/public/settings", NONE, None::<Value>).1["maintenance_message"],
        "Back soon"
    );

    let (_, audit, _) = call!(srv, GET, "/api/audit-logs", root, None::<Value>);
    assert!(audit["total"].as_i64().unwrap() >= 4);
}

#[sqlx::test]
async fn lockout_after_five_wrong_passwords(db: PgPool) {
    let app = start(db, false).await;
    let srv = service!(app);
    let attempt = |p: &str| Some(json!({ "email": "root@example.test", "password": p }));
    for _ in 0..5 {
        assert_eq!(
            call!(srv, POST, "/api/auth/login", NONE, attempt("wrong")).0,
            401
        );
    }
    assert_eq!(
        call!(srv, POST, "/api/auth/login", NONE, attempt(PASSWORD)).0,
        429
    );
}

#[sqlx::test]
async fn development_bypass_signs_in_demo_accounts_only(db: PgPool) {
    let app = start(db, true).await;
    let srv = service!(app);
    let (status, _, cookie) = call!(
        srv,
        POST,
        "/api/dev/login-as",
        NONE,
        Some(json!({ "role": "superadmin" }))
    );
    assert_eq!(status, 204);
    let me = call!(srv, GET, "/api/auth/me", cookie, None::<Value>).1;
    assert_eq!(me["email"], "demo.superadmin@example.test");
}
