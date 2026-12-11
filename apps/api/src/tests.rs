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

#[sqlx::test]
async fn school_setup_rules(db: PgPool) {
    let app = start(db, false).await;
    let srv = service!(app);
    let root = sign_in!(srv, "root@example.test", PASSWORD);
    let owner = invite!(srv, root, "owner@example.test", "owner");
    let registrar = invite!(srv, root, "registrar@example.test", "registrar");
    let t1 = invite!(srv, root, "t1@example.test", "faculty");
    let t2 = invite!(srv, root, "t2@example.test", "faculty");
    let id_of = |v: &Value| v["id"].as_i64().unwrap();

    // Registrar can look, not change. Superadmin has no access to school records.
    assert_eq!(
        call!(srv, GET, "/api/setup/lookups", registrar, None::<Value>).0,
        200
    );
    assert_eq!(
        call!(srv, GET, "/api/setup/lookups", root, None::<Value>).0,
        403
    );
    let year = json!({ "name": "2026-2027", "starts_on": "2026-06-08", "ends_on": "2027-04-02", "downpayment_centavos": 500000 });
    assert_eq!(
        call!(
            srv,
            POST,
            "/api/setup/school-years",
            registrar,
            Some(year.clone())
        )
        .0,
        403
    );
    let (status, body, _) = call!(srv, POST, "/api/setup/school-years", owner, Some(year));
    assert_eq!(status, 201, "{body}");
    let sy = id_of(&body);
    let bad_dates = json!({ "name": "2027-2028", "starts_on": "2027-06-01", "ends_on": "2027-05-01", "downpayment_centavos": 0 });
    assert_eq!(
        call!(srv, POST, "/api/setup/school-years", owner, Some(bad_dates)).0,
        400
    );

    let lookups = call!(srv, GET, "/api/setup/lookups", owner, None::<Value>).1;
    assert_eq!(
        lookups["school_years"][0]["is_current"], true,
        "the first school year becomes current"
    );
    assert_eq!(lookups["grade_levels"].as_array().unwrap().len(), 13);
    let faculty: Vec<i64> = lookups["faculty"]
        .as_array()
        .unwrap()
        .iter()
        .map(id_of)
        .collect();
    assert_eq!(faculty.len(), 2);
    let t1_id = call!(srv, GET, "/api/auth/me", t1, None::<Value>).1["id"]
        .as_i64()
        .unwrap();
    let t2_id = call!(srv, GET, "/api/auth/me", t2, None::<Value>).1["id"]
        .as_i64()
        .unwrap();

    macro_rules! create {
        ($path:expr, $body:expr) => {{
            let (status, body, _) = call!(srv, POST, $path, owner, Some($body));
            assert_eq!(status, 201, "{} {}", $path, body);
            id_of(&body)
        }};
    }
    macro_rules! rejected {
        ($method:ident, $path:expr, $body:expr, $text:expr) => {{
            let (status, body, _) = call!(srv, $method, $path, owner, Some($body));
            assert!(status >= 400, "{} should fail", $path);
            let message = body["error"].as_str().unwrap_or_default().to_owned();
            assert!(message.contains($text), "{message}");
        }};
    }

    let room = create!("/api/setup/rooms", json!({ "name": "Room 101" }));
    let math7 = create!(
        "/api/setup/subjects",
        json!({ "grade_level_id": 7, "code": "math7", "name": "Mathematics 7" })
    );
    let eng7 = create!(
        "/api/setup/subjects",
        json!({ "grade_level_id": 7, "code": "ENG7", "name": "English 7" })
    );
    let gmath = create!(
        "/api/setup/subjects",
        json!({ "grade_level_id": 11, "code": "GENMATH", "name": "General Mathematics" })
    );
    let stat = create!(
        "/api/setup/subjects",
        json!({ "grade_level_id": 11, "code": "STAT", "name": "Statistics and Probability" })
    );

    let section = |name: &str, grade: i32, strand: Value| json!({ "school_year_id": sy, "grade_level_id": grade, "name": name, "strand": strand, "capacity": 40, "adviser_id": null });
    let a = create!("/api/setup/sections", section("Rizal", 7, Value::Null));
    let b = create!("/api/setup/sections", section("Bonifacio", 7, Value::Null));
    rejected!(
        POST,
        "/api/setup/sections",
        section("Mabini", 11, Value::Null),
        "strand"
    );
    rejected!(
        POST,
        "/api/setup/sections",
        section("Luna", 7, json!("STEM")),
        "Only Senior High"
    );
    let stem = create!("/api/setup/sections", section("STEM A", 11, json!("STEM")));

    let offering = |section: i64, subject: i64, teacher: i64, semester: Value| json!({ "section_id": section, "subject_id": subject, "teacher_id": teacher, "semester": semester });
    rejected!(
        POST,
        "/api/setup/offerings",
        offering(a, gmath, t1_id, Value::Null),
        "different grade level"
    );
    rejected!(
        POST,
        "/api/setup/offerings",
        offering(stem, gmath, t1_id, Value::Null),
        "semester"
    );
    let a_math = create!(
        "/api/setup/offerings",
        offering(a, math7, t1_id, Value::Null)
    );
    let a_eng = create!(
        "/api/setup/offerings",
        offering(a, eng7, t2_id, Value::Null)
    );
    let b_eng = create!(
        "/api/setup/offerings",
        offering(b, eng7, t1_id, Value::Null)
    );
    let b_math = create!(
        "/api/setup/offerings",
        offering(b, math7, t2_id, Value::Null)
    );
    rejected!(
        POST,
        "/api/setup/offerings",
        offering(a, math7, t2_id, Value::Null),
        "already has"
    );
    let s_gmath = create!(
        "/api/setup/offerings",
        offering(stem, gmath, t1_id, json!(1))
    );
    let s_stat = create!(
        "/api/setup/offerings",
        offering(stem, stat, t1_id, json!(2))
    );

    let slot = |day: i16, from: &str, to: &str, room: Value| json!({ "day": day, "starts_at": from, "ends_at": to, "room_id": room });
    let slots = |o: i64| format!("/api/setup/offerings/{o}/slots");
    create!(&slots(a_math), slot(1, "08:00", "09:00", json!(room)));
    rejected!(
        POST,
        &slots(b_eng),
        slot(1, "08:30", "09:30", Value::Null),
        "the same teacher"
    );
    rejected!(
        POST,
        &slots(a_eng),
        slot(1, "08:15", "08:45", Value::Null),
        "the same section"
    );
    rejected!(
        POST,
        &slots(b_math),
        slot(1, "08:59", "10:00", json!(room)),
        "the same room"
    );
    rejected!(
        POST,
        &slots(b_math),
        slot(1, "10:00", "09:00", Value::Null),
        "after the start"
    );
    create!(&slots(b_eng), slot(1, "09:00", "10:00", json!(room))); // touching, not overlapping
    create!(&slots(b_math), slot(1, "08:00", "09:00", Value::Null));

    // Semester subjects only clash within their semester; whole-year ones clash with both.
    create!(&slots(s_gmath), slot(2, "08:00", "09:00", Value::Null));
    create!(&slots(s_stat), slot(2, "08:00", "09:00", Value::Null));
    rejected!(
        POST,
        &slots(a_math),
        slot(2, "08:30", "09:00", Value::Null),
        "the same teacher"
    );

    // Reassigning a teacher re-checks the offering's slots.
    rejected!(
        PUT,
        &format!("/api/setup/offerings/{b_math}"),
        json!({ "teacher_id": t1_id, "semester": null }),
        "the same teacher"
    );
    assert_eq!(
        call!(
            srv,
            PUT,
            &format!("/api/setup/offerings/{b_math}"),
            owner,
            Some(json!({ "teacher_id": t2_id, "semester": null }))
        )
        .0,
        204
    );

    let (_, mine, _) = call!(srv, GET, "/api/my/schedule", t1, None::<Value>);
    assert_eq!(mine["rows"].as_array().unwrap().len(), 4, "{mine}");

    let fee = create!(
        "/api/setup/fees",
        json!({ "school_year_id": sy, "grade_level_id": 7, "name": "Tuition", "amount_centavos": 2_500_000 })
    );
    assert_eq!(
        call!(
            srv,
            PUT,
            &format!("/api/setup/fees/{fee}"),
            owner,
            Some(json!({ "name": "Tuition", "amount_centavos": 2_600_000 }))
        )
        .0,
        204
    );
    let (_, fees, _) = call!(
        srv,
        GET,
        "/api/setup/fees?grade_level_id=7",
        registrar,
        None::<Value>
    );
    assert_eq!(fees[0]["amount_centavos"], 2_600_000);

    // Things in use cannot be deleted; unused ones can.
    assert_eq!(
        call!(
            srv,
            DELETE,
            &format!("/api/setup/subjects/{math7}"),
            owner,
            None::<Value>
        )
        .0,
        409
    );
    assert_eq!(
        call!(
            srv,
            DELETE,
            &format!("/api/setup/rooms/{room}"),
            owner,
            None::<Value>
        )
        .0,
        409
    );
    assert_eq!(
        call!(
            srv,
            DELETE,
            &format!("/api/setup/sections/{a}"),
            owner,
            None::<Value>
        )
        .0,
        204
    );
    assert_eq!(
        call!(
            srv,
            DELETE,
            &format!("/api/setup/nonsense/{a}"),
            owner,
            None::<Value>
        )
        .0,
        404
    );
}
