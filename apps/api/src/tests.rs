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
            call!($srv, POST, "/api/auth/login", NONE, Some(json!({ "login": $email, "password": $password })));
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
            Some(json!({ "login": "owner@example.test", "password": PASSWORD }))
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
    let attempt = |p: &str| Some(json!({ "login": "root@example.test", "password": p }));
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

    // All of it is in the audit log, without what was typed for an unknown account.
    let typed = json!({ "login": "MyPassword123", "password": "x" });
    call!(srv, POST, "/api/auth/login", NONE, Some(typed));
    sqlx::query("UPDATE users SET locked_until = NULL")
        .execute(&app.db)
        .await
        .unwrap();
    let root = sign_in!(srv, "root@example.test", PASSWORD);
    let log = |query: &str| format!("/api/audit-logs?{query}");
    let (_, all, _) = call!(srv, GET, &log("area=sign_in"), root, None::<Value>);
    let actions: Vec<&str> = all["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["action"].as_str().unwrap())
        .collect();
    assert_eq!(all["total"], 8, "{actions:?}");
    assert_eq!(
        actions[..3],
        ["sign_in.ok", "sign_in.failed", "sign_in.locked"]
    );
    assert!(!all.to_string().contains("MyPassword123"));
    let count = async |query: &str| {
        call!(srv, GET, &log(query), root, None::<Value>).1["total"]
            .as_i64()
            .unwrap()
    };
    assert_eq!(count("area=changes&q=unknown").await, 0);
    assert_eq!(count("q=UNKNOWN%20account").await, 1);
    let today = services::billing::today();
    assert_eq!(
        count(&format!("area=sign_in&from={today}&to={today}")).await,
        8
    );
    assert_eq!(
        count(&format!("to={}", today - chrono::Days::new(1))).await,
        0
    );

    // Sign-ins are kept for a year, other records for good.
    sqlx::query("INSERT INTO audit_logs (action, detail) VALUES ('user.update', 'kept')")
        .execute(&app.db)
        .await
        .unwrap();
    sqlx::query("UPDATE audit_logs SET created_at = now() - interval '13 months'")
        .execute(&app.db)
        .await
        .unwrap();
    let purged = crate::repositories::audit::purge_sign_ins(&app.db).await;
    assert_eq!(purged.unwrap(), 8);
    assert!(count("q=kept").await == 1);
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
    // Each quarter after the first can be given its start day, in order and within the year.
    let path = format!("/api/setup/school-years/{sy}");
    let with = |starts: Value| {
        let mut y = json!({ "name": "2026-2027", "starts_on": "2026-06-08", "ends_on": "2027-04-02", "downpayment_centavos": 500000 });
        y["period_starts"] = starts;
        Some(y)
    };
    for starts in [
        json!(["2026-08-24", "2026-11-02"]),
        json!(["2026-11-02", "2026-08-24", "2027-01-25"]),
        json!(["2026-06-08", "2026-11-02", "2027-01-25"]),
        json!(["2026-08-24", "2026-11-02", "2027-05-01"]),
    ] {
        assert_eq!(
            call!(srv, PUT, &path, owner, with(starts.clone())).0,
            400,
            "{starts}"
        );
    }
    let starts = json!(["2026-08-24", "2026-11-02", "2027-01-25"]);
    assert_eq!(call!(srv, PUT, &path, owner, with(starts.clone())).0, 204);
    let lookups = call!(srv, GET, "/api/setup/lookups", owner, None::<Value>).1;
    assert_eq!(lookups["school_years"][0]["period_starts"], starts);
    assert_eq!(
        call!(srv, PUT, &path, owner, with(json!([]))).0,
        204,
        "back to equal parts"
    );

    let lookups = call!(srv, GET, "/api/setup/lookups", owner, None::<Value>).1;
    assert_eq!(
        lookups["school_years"][0]["is_current"], true,
        "the first school year becomes current"
    );
    assert_eq!(lookups["grade_levels"].as_array().unwrap().len(), 15);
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

/// A request with an extra header, for the public enrollment endpoints.
macro_rules! call_with {
    ($srv:expr, $method:ident, $uri:expr, $header:expr, $body:expr) => {{
        let mut req = test::TestRequest::default()
            .method(Method::$method)
            .uri($uri)
            .insert_header($header);
        if let Some(b) = Option::<Value>::from($body) {
            req = req.set_json(b);
        }
        let res = test::call_service(&$srv, req.to_request()).await;
        let status = res.status().as_u16();
        let body: Value =
            serde_json::from_slice(&test::read_body(res).await).unwrap_or(Value::Null);
        (status, body)
    }};
}

fn application(last_name: &str, grade: i32, guardian_email: &str) -> Value {
    json!({
        "last_name": last_name, "first_name": "Ana", "middle_name": "Reyes", "sex": "female",
        "birthdate": "2013-03-14", "lrn": "", "address": "12 Mabini St., Quezon City",
        "grade_level_id": grade, "strand": null, "kind": "new", "previous_school": "",
        "guardian_name": "Liza Cruz", "guardian_relationship": "Mother", "guardian_email": guardian_email,
        "guardian_phone": "0917 123 4567", "consent": true
    })
}

#[sqlx::test]
async fn change_own_password(db: PgPool) {
    let app = start(db, true).await;
    let srv = service!(app);
    let root = sign_in!(srv, "root@example.test", PASSWORD);
    let here = invite!(srv, root, "cashier@example.test", "cashier");
    let elsewhere = sign_in!(srv, "cashier@example.test", PASSWORD);
    let uri = "/api/auth/change-password";
    let body = |current: &str, new: &str| Some(json!({ "current": current, "password": new }));
    const NEW: &str = "a brand new password";

    assert_eq!(call!(srv, POST, uri, NONE, body(PASSWORD, NEW)).0, 401);
    for (current, new) in [
        ("not my password", NEW),
        ("", NEW),
        (PASSWORD, "short"),
        (PASSWORD, PASSWORD),
    ] {
        let (status, reply, _) = call!(srv, POST, uri, here, body(current, new));
        assert_eq!(status, 400, "{reply}");
    }
    let me = "/api/auth/me";
    assert_eq!(call!(srv, GET, me, here, None::<Value>).0, 200);

    let (status, _, fresh) = call!(srv, POST, uri, here, body(PASSWORD, NEW));
    assert_eq!(status, 204);
    assert_eq!(call!(srv, GET, me, fresh, None::<Value>).0, 200);
    for old in [&here, &elsewhere] {
        assert_eq!(call!(srv, GET, me, *old, None::<Value>).0, 401);
    }
    let login =
        |password: &str| Some(json!({ "login": "cashier@example.test", "password": password }));
    assert_eq!(
        call!(srv, POST, "/api/auth/login", NONE, login(PASSWORD)).0,
        401
    );
    assert_eq!(call!(srv, POST, "/api/auth/login", NONE, login(NEW)).0, 204);
    let notes = call!(srv, GET, "/api/notifications", fresh, None::<Value>).1;
    assert!(notes.to_string().contains("Password changed"), "{notes}");

    // Guessing the current password from an open session is cut off.
    let mut last = 0;
    for _ in 0..10 {
        last = call!(srv, POST, uri, fresh, body("guess", NEW)).0;
    }
    assert_eq!(last, 429);
}

#[sqlx::test]
async fn import_of_existing_students(db: PgPool) {
    let app = start(db.clone(), true).await;
    let srv = service!(app);
    let root = sign_in!(srv, "root@example.test", PASSWORD);
    let owner = invite!(srv, root, "owner@example.test", "owner");
    let registrar = invite!(srv, root, "registrar@example.test", "registrar");
    let cashier = invite!(srv, root, "cashier@example.test", "cashier");
    let teacher = invite!(srv, root, "teacher@example.test", "faculty");
    let year = json!({ "name": "2026-2027", "starts_on": "2026-06-08", "ends_on": "2027-04-02", "downpayment_centavos": 500000 });
    let sy = call!(srv, POST, "/api/setup/school-years", owner, Some(year)).1["id"].clone();
    let section = |name: &str, grade: i32, capacity: i32| {
        Some(
            json!({ "school_year_id": sy, "grade_level_id": grade, "name": name, "strand": null, "capacity": capacity, "adviser_id": null }),
        )
    };
    let rizal = call!(
        srv,
        POST,
        "/api/setup/sections",
        owner,
        section("Rizal", 7, 3)
    )
    .1["id"]
        .clone();
    call!(
        srv,
        POST,
        "/api/setup/sections",
        owner,
        section("Mabini", 8, 30)
    );
    let fee = json!({ "school_year_id": sy, "grade_level_id": 7, "name": "Tuition", "amount_centavos": 2000000 });
    assert_eq!(call!(srv, POST, "/api/setup/fees", owner, Some(fee)).0, 201);

    let row = |line: i32, last: &str, changes: Value| {
        let mut r = json!({
            "line": line, "student_number": "", "lrn": "", "last_name": last, "first_name": "Ana", "middle_name": "",
            "suffix": "", "sex": "F", "birthdate": "03/14/2013", "address": "12 Mabini St., Quezon City", "student_email": "",
            "grade_level": "Grade 7", "section": "rizal", "guardian_name": "Liza Cruz", "guardian_relationship": "Mother",
            "guardian_email": "liza@example.test", "guardian_phone": "9171234567", "paid": "0"
        });
        for (k, v) in changes.as_object().unwrap() {
            r[k] = v.clone();
        }
        r
    };
    let uri = "/api/enrollments/import";
    let body = |rows: &[Value], save: bool| {
        Some(json!({ "school_year_id": sy, "rows": rows, "save": save, "consent": true }))
    };
    let one = [row(2, "Cruz", json!({}))];
    assert_eq!(call!(srv, POST, uri, cashier, body(&one, false)).0, 403);
    assert_eq!(call!(srv, POST, uri, registrar, body(&[], false)).0, 400);
    let no_consent = Some(json!({ "school_year_id": sy, "rows": one, "save": true }));
    assert_eq!(call!(srv, POST, uri, registrar, no_consent).0, 400);

    // Every problem of every line, at once.
    let wrong = [
        (json!({ "last_name": "" }), "Last name is blank"),
        (json!({ "sex": "x" }), "Sex must be"),
        (json!({ "birthdate": "14/03/2013" }), "Birthdate must be"),
        (json!({ "lrn": "1.3654E+11" }), "LRN must have 12 digits"),
        (json!({ "guardian_email": "" }), "Guardian email is missing"),
        (
            json!({ "guardian_email": "root@example.test" }),
            "student or system account",
        ),
        (
            json!({ "student_email": "cashier@example.test" }),
            "already used by another person",
        ),
        (
            json!({ "guardian_phone": "12345" }),
            "Guardian mobile must be",
        ),
        (json!({ "section": "Luna" }), "no section Luna"),
        (
            json!({ "grade_level": "8" }),
            "Section Rizal is for Grade 7",
        ),
        (
            json!({ "section": "Mabini", "grade_level": "8" }),
            "Set the fees of Grade 8 first",
        ),
        (json!({ "paid": "" }), "Paid so far must be an amount"),
        (json!({ "paid": "20,000.01" }), "more than the"),
    ];
    let rows: Vec<Value> = wrong
        .iter()
        .enumerate()
        .map(|(i, (change, _))| row(i as i32 + 2, &format!("Wrong{i}"), change.clone()))
        .collect();
    let (status, reply, _) = call!(srv, POST, uri, registrar, body(&rows, true));
    assert_eq!(
        (status, &reply["ready"], &reply["saved"]),
        (200, &json!(0), &json!(false)),
        "{reply}"
    );
    for (i, (_, reason)) in wrong.iter().enumerate() {
        let problems = reply["problems"].as_array().unwrap();
        let found = problems
            .iter()
            .any(|p| p["line"] == i as i64 + 2 && p["reason"].as_str().unwrap().contains(reason));
        assert!(found, "line {} should say {reason}: {reply}", i + 2);
    }
    let count = |table: &'static str| {
        sqlx::query_scalar::<_, i64>(sqlx::AssertSqlSafe(format!("SELECT count(*) FROM {table}")))
            .fetch_one(&db)
    };
    assert_eq!(count("students").await.unwrap(), 0);

    // Two sisters, a teacher's child, a repeated line, and one more than the section holds.
    let rows = [
        row(
            2,
            "Cruz",
            json!({ "student_number": "S-0042", "lrn": "136540000001", "paid": "12,500" }),
        ),
        row(
            3,
            "Cruz",
            json!({ "first_name": "Bea", "birthdate": "2012-01-30" }),
        ),
        row(4, "Cruz", json!({ "lrn": "136540000001" })),
        row(
            5,
            "Santos",
            json!({ "guardian_email": "Teacher@example.test", "guardian_name": "Test Person", "student_email": "ana.santos@example.test" }),
        ),
        row(6, "Reyes", json!({})),
    ];
    let (_, checked, _) = call!(srv, POST, uri, registrar, body(&rows, false));
    assert_eq!(
        (&checked["ready"], &checked["saved"]),
        (&json!(3), &json!(false)),
        "{checked}"
    );
    assert_eq!(checked["sections"], json!([["Grade 7 Rizal", 3]]));
    let said = checked["problems"].to_string();
    assert!(
        said.contains("LRN is already used by line 2")
            && said.contains("already line 2")
            && said.contains("no more places"),
        "{said}"
    );
    assert_eq!(
        count("students").await.unwrap(),
        0,
        "checking saves nothing"
    );
    let (_, saved, _) = call!(srv, POST, uri, registrar, body(&rows, true));
    assert_eq!(
        (&saved["ready"], &saved["saved"]),
        (&json!(3), &json!(true)),
        "{saved}"
    );
    assert_eq!(count("students").await.unwrap(), 3);

    // Enrolled in the section, with a number, and both parents see their children.
    let list = call!(
        srv,
        GET,
        &format!("/api/sections/{rizal}/students"),
        registrar,
        None::<Value>
    )
    .1;
    let list = list.as_array().unwrap();
    assert!(
        list.iter()
            .all(|s| s["status"] == "enrolled" && s["student_number"].is_string()),
        "{list:?}"
    );
    let kids = call!(srv, GET, "/api/my/students", teacher, None::<Value>).1;
    assert_eq!(kids.as_array().unwrap().len(), 1, "{kids}");
    let liza: i64 = sqlx::query_scalar("SELECT count(*) FROM student_guardians g JOIN users u ON u.id = g.user_id WHERE u.email = 'liza@example.test'")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(liza, 2, "one account for both sisters");

    // What was paid before lowers the balance, without a receipt or a collection here.
    let id: i64 = sqlx::query_scalar("SELECT e.id FROM enrollments e JOIN students s ON s.id = e.student_id WHERE s.student_number = 'S-0042'")
        .fetch_one(&db)
        .await
        .unwrap();
    let soa = call!(
        srv,
        GET,
        &format!("/api/statements/{id}"),
        cashier,
        None::<Value>
    )
    .1;
    assert_eq!(
        (
            &soa["total_centavos"],
            &soa["paid_centavos"],
            &soa["balance_centavos"],
            &soa["paid_before_centavos"]
        ),
        (
            &json!(2000000),
            &json!(1250000),
            &json!(750000),
            &json!(1250000)
        ),
        "{soa}"
    );
    assert_eq!(soa["payments"], json!([]));
    let row = call!(
        srv,
        GET,
        &format!("/api/billing/statements?school_year_id={sy}&q=S-0042"),
        cashier,
        None::<Value>
    )
    .1;
    assert_eq!(row["rows"][0]["paid_centavos"], 1250000, "the list agrees");
    let cash = Some(json!({ "amount_centavos": 750000, "reference": "" }));
    assert_eq!(
        call!(
            srv,
            POST,
            &format!("/api/statements/{id}/onsite"),
            cashier,
            cash
        )
        .0,
        201
    );
    let soa = call!(
        srv,
        GET,
        &format!("/api/statements/{id}"),
        cashier,
        None::<Value>
    )
    .1;
    assert_eq!(soa["balance_centavos"], 0);

    // The same file again finds everyone already here.
    let (_, again, _) = call!(srv, POST, uri, registrar, body(&rows[..2], true));
    assert_eq!(again["ready"], 0, "{again}");
    assert!(
        again.to_string().contains("already student no. S-0042"),
        "{again}"
    );
    assert_eq!(count("students").await.unwrap(), 3);
}

#[sqlx::test]
async fn change_of_section(db: PgPool) {
    let app = start(db.clone(), true).await;
    crate::seed::run(&app, PASSWORD.into()).await.unwrap();
    let srv = service!(app);
    let registrar = sign_in!(srv, "liza.mendoza@example.com", PASSWORD);
    let admin = sign_in!(srv, "ramon.bautista@example.com", PASSWORD);
    let cashier = sign_in!(srv, "jocelyn.ramos@example.com", PASSWORD);
    let old_teacher = sign_in!(srv, "jose.morales@example.com", PASSWORD);
    let new_teacher = sign_in!(srv, "ana.javier@example.com", PASSWORD);

    let (rizal, year): (i64, i64) = sqlx::query_as(
        "SELECT sec.id, sec.school_year_id FROM sections sec JOIN school_years y ON y.id = sec.school_year_id \
         WHERE y.is_current AND sec.name = 'Rizal'",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    let learners: Vec<(i64, String)> = sqlx::query_as(
        "SELECT id, guardian_email FROM enrollments WHERE section_id = $1 AND status = 'enrolled' ORDER BY id",
    )
    .bind(rizal)
    .fetch_all(&db)
    .await
    .unwrap();
    let (learner, guardian) = learners[0].clone();
    let new_adviser: i64 =
        sqlx::query_scalar("SELECT id FROM users WHERE email = 'ana.javier@example.com'")
            .fetch_one(&db)
            .await
            .unwrap();
    let luna = json!({ "school_year_id": year, "grade_level_id": 7, "name": "Luna", "strand": null, "capacity": 1, "adviser_id": new_adviser });
    let luna = call!(srv, POST, "/api/setup/sections", admin, Some(luna)).1["id"]
        .as_i64()
        .unwrap();

    const MOVE: &str = "/api/enrollments/transfer";
    let to = |ids: &[i64], section: i64| {
        Some(
            json!({ "enrollment_ids": ids, "section_id": section, "reason": "Requested by the parent" }),
        )
    };
    assert_eq!(call!(srv, POST, MOVE, cashier, to(&[learner], luna)).0, 403);
    assert_eq!(
        call!(srv, POST, MOVE, registrar, to(&[learner], rizal)).0,
        400,
        "already there"
    );
    let no_reason = Some(json!({ "enrollment_ids": [learner], "section_id": luna, "reason": "" }));
    assert_eq!(call!(srv, POST, MOVE, registrar, no_reason).0, 400);
    let grade8: i64 = sqlx::query_scalar(
        "SELECT section_id FROM enrollments e JOIN sections s ON s.id = e.section_id \
         WHERE s.school_year_id = $1 AND s.grade_level_id = 8 LIMIT 1",
    )
    .bind(year)
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(
        call!(srv, POST, MOVE, registrar, to(&[learner], grade8)).0,
        400
    );
    let undecided: i64 =
        sqlx::query_scalar("SELECT id FROM enrollments WHERE status = 'submitted' LIMIT 1")
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(
        call!(srv, POST, MOVE, registrar, to(&[undecided], luna)).0,
        400
    );
    // Grades would be lost in a section without the subject.
    let (status, reply, _) = call!(srv, POST, MOVE, registrar, to(&[learner], luna));
    assert!(
        status == 400 && reply["error"].as_str().unwrap().contains("has no class in"),
        "{reply}"
    );

    sqlx::query(
        "INSERT INTO class_offerings (section_id, subject_id, semester, teacher_id) \
         SELECT $1, subject_id, semester, $3 FROM class_offerings WHERE section_id = $2",
    )
    .bind(luna)
    .bind(rizal)
    .bind(new_adviser)
    .execute(&db)
    .await
    .unwrap();
    let fil = |section: i64| {
        sqlx::query_scalar::<_, i64>(
            "SELECT o.id FROM class_offerings o JOIN subjects s ON s.id = o.subject_id \
             WHERE o.section_id = $1 AND s.code = 'FIL7'",
        )
        .bind(section)
        .fetch_one(&db)
    };
    let (old_class, new_class) = (fil(rizal).await.unwrap(), fil(luna).await.unwrap());

    // The report card, attendance and statement, as the family and the school see them.
    let parent = sign_in!(srv, guardian.as_str(), PASSWORD);
    macro_rules! records {
        () => {{
            let mut all = Vec::new();
            for who in [&parent, &registrar] {
                let card = call!(
                    srv,
                    GET,
                    &format!("/api/report-cards/{learner}"),
                    *who,
                    None::<Value>
                )
                .1;
                let mut subjects = card["subjects"].as_array().unwrap().clone();
                subjects.sort_by_key(|s| s["subject_code"].as_str().unwrap().to_owned());
                let days: Vec<_> = card["attendance"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|m| json!([m["month"], m["present"], m["absent"], m["late"]]))
                    .collect();
                all.push(json!([subjects, card["general_averages"], days]));
            }
            let statement = call!(
                srv,
                GET,
                &format!("/api/statements/{learner}"),
                parent,
                None::<Value>
            )
            .1;
            all.push(json!([
                statement["balance_centavos"],
                statement["installments"]
            ]));
            all
        }};
    }
    let before = records!();
    assert!(before[0][0][0]["quarters"][0].is_i64(), "{}", before[0]);
    let (status, reply, _) = call!(srv, POST, MOVE, registrar, to(&[learner], luna));
    assert_eq!(status, 204, "{reply}");
    assert_eq!(records!(), before);
    let card = call!(
        srv,
        GET,
        &format!("/api/report-cards/{learner}"),
        parent,
        None::<Value>
    )
    .1;
    assert_eq!(card["learner"]["section"], "Luna");

    // The former teacher no longer has the learner; the new one sees the grade and where it is from.
    let sheet = |class: i64, quarter: i16| format!("/api/grade-sheets/{class}/{quarter}");
    let row = |view: &Value| {
        let mut rows = view["rows"].as_array().unwrap().iter();
        rows.find(|r| r["enrollment_id"] == learner).cloned()
    };
    assert!(row(&call!(srv, GET, &sheet(old_class, 1), old_teacher, None::<Value>).1).is_none());
    let view = call!(srv, GET, &sheet(new_class, 1), new_teacher, None::<Value>).1;
    let carried = row(&view).unwrap();
    let fil7 = before[0][0]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["subject_code"] == "FIL7");
    assert_eq!(carried["carried_grade"], fil7.unwrap()["quarters"][0]);
    assert_eq!(
        (&carried["carried_from"], &carried["grade"]),
        (&json!("Rizal"), &Value::Null)
    );
    // So the new class record can be submitted without entering it again, and nothing changes.
    let blank = json!({ "ww_max": 10, "pt_max": 10, "qa_max": 10, "entries": [{ "enrollment_id": learner }] });
    assert_eq!(
        call!(
            srv,
            PUT,
            &sheet(new_class, 1),
            new_teacher,
            Some(blank.clone())
        )
        .0,
        200
    );
    let submit = format!("{}/submit", sheet(new_class, 1));
    assert_eq!(call!(srv, POST, &submit, new_teacher, None::<Value>).0, 204);
    assert_eq!(records!(), before);
    // A quarter without a submitted grade is the new teacher's to fill in.
    assert_eq!(
        call!(srv, PUT, &sheet(new_class, 4), new_teacher, Some(blank)).0,
        200
    );
    let submit = format!("{}/submit", sheet(new_class, 4));
    assert_eq!(call!(srv, POST, &submit, new_teacher, None::<Value>).0, 400);

    // No list counts more graded learners than there are.
    for quarter in 1..=3 {
        let uri = format!("/api/grades/sheets?school_year_id={year}&quarter={quarter}");
        let list = call!(srv, GET, &uri, registrar, None::<Value>).1;
        for s in list.as_array().unwrap() {
            assert!(s["graded"].as_i64() <= s["students"].as_i64(), "{s}");
        }
    }

    // Luna has one place, and it is taken. The family and both advisers were told.
    let (status, reply, _) = call!(srv, POST, MOVE, registrar, to(&[learners[1].0], luna));
    assert!(
        status == 400 && reply["error"].as_str().unwrap().contains("full"),
        "{reply}"
    );
    for who in [&parent, &old_teacher, &new_teacher] {
        let notes = call!(srv, GET, "/api/notifications", *who, None::<Value>).1;
        assert!(
            notes.to_string().contains("Grade 7 Rizal to Luna"),
            "{notes}"
        );
    }
    // Two at a time: none move when only one fits, or when one of them cannot.
    let pair = [learners[1].0, learners[2].0];
    let in_luna = || {
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM enrollments WHERE section_id = $1 AND status = 'enrolled'",
        )
        .bind(luna)
        .fetch_one(&db)
    };
    let room = |places: i32| {
        sqlx::query("UPDATE sections SET capacity = $2 WHERE id = $1")
            .bind(luna)
            .bind(places)
            .execute(&db)
    };
    room(2).await.unwrap();
    let (status, reply, _) = call!(srv, POST, MOVE, registrar, to(&pair, luna));
    assert!(
        status == 400
            && reply["error"]
                .as_str()
                .unwrap()
                .contains("only 1 free place"),
        "{reply}"
    );
    room(30).await.unwrap();
    assert_eq!(
        call!(srv, POST, MOVE, registrar, to(&[pair[0], undecided], luna)).0,
        400
    );
    assert_eq!(call!(srv, POST, MOVE, registrar, to(&[], luna)).0, 400);
    assert_eq!(in_luna().await.unwrap(), 1);
    assert_eq!(call!(srv, POST, MOVE, registrar, to(&pair, luna)).0, 204);
    assert_eq!(in_luna().await.unwrap(), 3);
    // And back again.
    assert_eq!(
        call!(srv, POST, MOVE, registrar, to(&[learner], rizal)).0,
        204
    );
    assert_eq!(records!(), before);
}

#[sqlx::test]
async fn corrected_staff_email(db: PgPool) {
    let app = start(db, true).await;
    let srv = service!(app);
    let root = sign_in!(srv, "root@example.test", PASSWORD);
    let owner = invite!(srv, root, "owner@example.test", "owner");
    let typo = invite!(srv, root, "typo@example.test", "cashier");
    let people = call!(srv, GET, "/api/users?q=example.test", root, None::<Value>).1;
    let id_of = |email: &str| {
        let rows = people["rows"].as_array().unwrap();
        rows.iter().find(|u| u["email"] == email).unwrap()["id"].clone()
    };
    let edit = |email: Value, role: &str| {
        Some(json!({ "full_name": "Test Person", "roles": [role], "active": true, "email": email }))
    };
    let uri = format!("/api/users/{}", id_of("typo@example.test"));
    let me = "/api/auth/me";

    // The same email changes nothing, and a taken or invalid one is refused.
    for same in [json!(null), json!("typo@example.test")] {
        let (status, reply, _) = call!(srv, PUT, &uri, owner, edit(same, "cashier"));
        assert_eq!((status, reply), (204, Value::Null));
    }
    assert_eq!(call!(srv, GET, me, typo, None::<Value>).0, 200);
    for bad in ["owner@example.test", "not an email"] {
        assert_eq!(
            call!(srv, PUT, &uri, owner, edit(json!(bad), "cashier")).0,
            400
        );
    }
    // Nobody changes their own, and only a Superadmin touches a Superadmin.
    let own = format!("/api/users/{}", id_of("owner@example.test"));
    assert_eq!(
        call!(
            srv,
            PUT,
            &own,
            owner,
            edit(json!("new@example.test"), "owner")
        )
        .0,
        403
    );
    let top = format!("/api/users/{}", id_of("root@example.test"));
    assert_eq!(
        call!(
            srv,
            PUT,
            &top,
            owner,
            edit(json!("new@example.test"), "superadmin")
        )
        .0,
        403
    );

    let (status, reply, _) = call!(
        srv,
        PUT,
        &uri,
        owner,
        edit(json!("Right@example.test"), "cashier")
    );
    assert_eq!(status, 200, "{reply}");
    assert_eq!(
        call!(srv, GET, me, typo, None::<Value>).0,
        401,
        "signed out"
    );
    let token = reply["link"].as_str().unwrap().split('#').nth(1).unwrap();
    let set = Some(json!({ "token": token, "password": PASSWORD }));
    assert_eq!(call!(srv, POST, "/api/auth/set-password", NONE, set).0, 204);
    sign_in!(srv, "right@example.test", PASSWORD);
    let old = Some(json!({ "login": "typo@example.test", "password": PASSWORD }));
    assert_eq!(call!(srv, POST, "/api/auth/login", NONE, old).0, 401);
}

#[sqlx::test]
async fn demo_reset_spares_real_data(db: PgPool) {
    let app = start(db.clone(), true).await;
    let name: String = sqlx::query_scalar("SELECT current_database()::text")
        .fetch_one(&db)
        .await
        .unwrap();
    let count = || sqlx::query_scalar::<_, i64>("SELECT count(*) FROM users").fetch_one(&db);
    let before = count().await.unwrap();
    let clear = |development: bool, named: Option<&str>| {
        let (db, named) = (db.clone(), named.map(str::to_owned));
        async move { crate::seed::clear(&db, &config(development), named, PASSWORD).await }
    };
    assert!(
        clear(false, Some(&name))
            .await
            .unwrap_err()
            .contains("development")
    );
    assert!(clear(true, None).await.unwrap_err().contains(&name));
    assert!(clear(true, Some("another")).await.is_err());
    sqlx::query(
        "INSERT INTO users (email, full_name) VALUES ('teacher@school.edu.ph', 'Real Teacher')",
    )
    .execute(&db)
    .await
    .unwrap();
    assert!(
        clear(true, Some(&name))
            .await
            .unwrap_err()
            .contains("do not belong")
    );
    assert_eq!(count().await.unwrap(), before + 1);

    sqlx::query("DELETE FROM users WHERE email = 'teacher@school.edu.ph'")
        .execute(&db)
        .await
        .unwrap();
    clear(true, Some(&name)).await.unwrap();
    assert!(count().await.is_err(), "the tables are gone");
    drop(app);
}

#[sqlx::test]
async fn forgotten_password(db: PgPool) {
    use services::{email::INBOX, users::forgot_password};
    let app = start(db.clone(), true).await;
    let srv = service!(app);
    let root = sign_in!(srv, "root@example.test", PASSWORD);
    // Links are handed back only when no email was sent, so accounts move to the test inbox after.
    macro_rules! with_inbox {
        ($name:expr, $role:expr) => {{
            let session = invite!(srv, root, concat!($name, "@example.test"), $role);
            sqlx::query(
                "UPDATE users SET email = $1 || '@inbox.local' WHERE email = $1 || '@example.test'",
            )
            .bind($name)
            .execute(&db)
            .await
            .unwrap();
            session
        }};
    }
    let open = with_inbox!("forgetful", "cashier");
    let mail = || -> Vec<(String, String)> {
        let inbox = INBOX.lock().unwrap();
        let ours = inbox
            .iter()
            .filter(|(_, text)| text.contains("asked to reset"));
        ours.cloned().collect()
    };
    let token = |text: &str| text.split('#').nth(1).unwrap()[..64].to_owned();
    let set = |token: &str, password: &str| Some(json!({ "token": token, "password": password }));
    const SET: &str = "/api/auth/set-password";

    // Without email there is nothing to offer, and the sign-in page is told so.
    let uri = "/api/auth/forgot-password";
    let ask = Some(json!({ "login": "forgetful@inbox.local" }));
    assert_eq!(call!(srv, POST, uri, NONE, ask).0, 400);
    let public = call!(srv, GET, "/api/public/settings", NONE, None::<Value>).1;
    assert_eq!(public["can_email"], false);
    assert!(public["school_name"].is_string());

    // Nothing is sent, and nothing is said, about an unknown account.
    forgot_password(&app, "nobody@inbox.local").await.unwrap();
    assert!(mail().is_empty());

    forgot_password(&app, " Forgetful@Inbox.local ")
        .await
        .unwrap();
    let (to, first) = mail().pop().unwrap();
    assert_eq!(to, "forgetful@inbox.local");
    // The account is untouched until the link is used.
    let me = "/api/auth/me";
    assert_eq!(call!(srv, GET, me, open, None::<Value>).0, 200);
    sign_in!(srv, "forgetful@inbox.local", PASSWORD);
    // A second link replaces the first.
    forgot_password(&app, "forgetful@inbox.local")
        .await
        .unwrap();
    let second = mail().pop().unwrap().1;
    assert_eq!(
        call!(
            srv,
            POST,
            SET,
            NONE,
            set(&token(&first), "a brand new password")
        )
        .0,
        400
    );
    assert_eq!(
        call!(
            srv,
            POST,
            SET,
            NONE,
            set(&token(&second), "a brand new password")
        )
        .0,
        204
    );
    assert_eq!(
        call!(srv, GET, me, open, None::<Value>).0,
        401,
        "signed out"
    );
    let open = sign_in!(srv, "forgetful@inbox.local", "a brand new password");

    // Changing the password voids a link sent before, and three an hour is the most.
    forgot_password(&app, "forgetful@inbox.local")
        .await
        .unwrap();
    let third = mail().pop().unwrap().1;
    let change = json!({ "current": "a brand new password", "password": PASSWORD });
    assert_eq!(
        call!(srv, POST, "/api/auth/change-password", open, Some(change)).0,
        204
    );
    assert_eq!(
        call!(
            srv,
            POST,
            SET,
            NONE,
            set(&token(&third), "yet another password")
        )
        .0,
        400
    );
    assert!(
        forgot_password(&app, "forgetful@inbox.local")
            .await
            .is_err()
    );
    assert_eq!(mail().len(), 3);

    // An expired link, and a deactivated account.
    with_inbox!("late", "faculty");
    forgot_password(&app, "late@inbox.local").await.unwrap();
    let late = mail().pop().unwrap().1;
    sqlx::query("UPDATE password_tokens SET expires_at = expires_at - interval '61 minutes'")
        .execute(&db)
        .await
        .unwrap();
    assert_eq!(
        call!(
            srv,
            POST,
            SET,
            NONE,
            set(&token(&late), "a brand new password")
        )
        .0,
        400
    );
    sqlx::query("UPDATE users SET active = false WHERE email = 'late@inbox.local'")
        .execute(&db)
        .await
        .unwrap();
    forgot_password(&app, "late@inbox.local").await.unwrap();
    assert_eq!(mail().len(), 4);

    // A student without an email gets the link through a parent.
    with_inbox!("parent", "parent");
    sqlx::query(
        "WITH u AS (INSERT INTO users (full_name) VALUES ('Ana Cruz') RETURNING id), \
         s AS (INSERT INTO students (user_id, student_number, last_name, first_name, sex, birthdate, address) \
         SELECT id, '2026-00001', 'Cruz', 'Ana', 'female', '2013-03-14', 'Quezon City' FROM u RETURNING id) \
         INSERT INTO student_guardians SELECT s.id, p.id, 'Mother' FROM s, users p WHERE p.email = 'parent@inbox.local'",
    )
    .execute(&db)
    .await
    .unwrap();
    forgot_password(&app, "2026-00001").await.unwrap();
    let (to, text) = mail().pop().unwrap();
    assert_eq!(to, "parent@inbox.local");
    assert!(text.contains("Ana Cruz"), "{text}");
    assert_eq!(
        call!(srv, POST, SET, NONE, set(&token(&text), PASSWORD)).0,
        204
    );
    sign_in!(srv, "2026-00001", PASSWORD);
}

#[sqlx::test]
async fn corrected_details(db: PgPool) {
    let app = start(db.clone(), true).await;
    let srv = service!(app);
    let root = sign_in!(srv, "root@example.test", PASSWORD);
    let owner = invite!(srv, root, "owner@example.test", "owner");
    let registrar = invite!(srv, root, "registrar@example.test", "registrar");
    let cashier = invite!(srv, root, "cashier@example.test", "cashier");
    let teacher = invite!(srv, root, "teacher@example.test", "faculty");

    let year = json!({ "name": "2026-2027", "starts_on": "2026-06-08", "ends_on": "2027-04-02", "downpayment_centavos": 500000 });
    let sy = call!(srv, POST, "/api/setup/school-years", owner, Some(year)).1["id"]
        .as_i64()
        .unwrap();
    let today = chrono::Utc::now().date_naive();
    let period = json!({ "opens_on": today, "closes_on": today + chrono::Days::new(10), "document_mode": "both" });
    let uri = format!("/api/enrollment/periods/{sy}");
    assert_eq!(call!(srv, PUT, &uri, registrar, Some(period)).0, 204);
    let fee = json!({ "school_year_id": sy, "grade_level_id": 7, "name": "Tuition", "amount_centavos": 2000000 });
    assert_eq!(call!(srv, POST, "/api/setup/fees", owner, Some(fee)).0, 201);
    let section = json!({ "school_year_id": sy, "grade_level_id": 7, "name": "Rizal", "strand": null, "capacity": 30, "adviser_id": null });
    let section = call!(srv, POST, "/api/setup/sections", owner, Some(section)).1["id"].clone();

    let mut ip = 0;
    // An application and its upload token.
    macro_rules! apply {
        ($last:expr, $email:expr) => {{
            ip += 1;
            let (status, body) = call_with!(
                srv,
                POST,
                "/api/public/applications",
                ("x-forwarded-for", format!("10.0.1.{ip}")),
                Some(application($last, 7, $email))
            );
            assert_eq!(status, 201, "{body}");
            let id: i64 = body["reference"].as_str().unwrap()[4..].parse().unwrap();
            (id, body["upload_token"].as_str().unwrap().to_owned())
        }};
    }
    macro_rules! register {
        ($id:expr) => {{
            let uri = format!("/api/enrollments/{}/register", $id);
            let (status, body, _) =
                call!(srv, POST, &uri, registrar, Some(json!({ "section_id": section })));
            assert_eq!(status, 200, "{body}");
            body
        }};
    }
    macro_rules! correct {
        ($id:expr, $who:expr, $changes:expr) => {{
            let uri = format!("/api/enrollments/{}", $id);
            let (_, now, _) = call!(srv, GET, &uri, registrar, None::<Value>);
            let mut body = json!({ "reason": "As on the PSA birth certificate" });
            for key in [
                "last_name", "first_name", "middle_name", "suffix", "sex", "birthdate", "lrn", "address",
                "student_email", "previous_school", "guardian_name", "guardian_relationship",
                "guardian_email", "guardian_phone",
            ] {
                body[key] = now[key].clone();
            }
            let changes: Value = $changes;
            for (key, value) in changes.as_object().unwrap() {
                body[key] = value.clone();
            }
            let (status, reply, _) = call!(srv, PUT, &format!("{uri}/details"), $who, Some(body));
            (status, reply)
        }};
    }
    let token_of = |reply: &Value, account: &str| -> String {
        let links = reply["links"].as_array().unwrap();
        let link = links
            .iter()
            .find(|l| l["account"].as_str().unwrap().starts_with(account))
            .unwrap_or_else(|| panic!("no {account} link in {reply}"));
        let link = link["link"].as_str().unwrap();
        link.split('#').nth(1).unwrap().to_owned()
    };
    macro_rules! set_password {
        ($token:expr) => {
            call!(
                srv,
                POST,
                "/api/auth/set-password",
                NONE,
                Some(json!({ "token": $token, "password": PASSWORD }))
            )
            .0
        };
    }

    // Before registration: a wrong email also means the wrong person holds the upload link.
    let (ana, upload) = apply!("Cruz", "wrong@example.test");
    assert_eq!(
        correct!(ana, cashier, json!({ "first_name": "Anna" })).0,
        403
    );
    assert_eq!(
        correct!(ana, teacher, json!({ "first_name": "Anna" })).0,
        403
    );
    assert_eq!(
        correct!(ana, registrar, json!({})).0,
        400,
        "nothing changed"
    );
    for bad in [
        json!({ "lrn": "123" }),
        json!({ "first_name": "  " }),
        json!({ "birthdate": "1950-01-01" }),
        json!({ "guardian_phone": "12345" }),
        json!({ "guardian_email": "nobody" }),
        json!({ "first_name": "Anna", "reason": "" }),
    ] {
        let (status, reply) = correct!(ana, registrar, bad.clone());
        assert_eq!(status, 400, "{bad} {reply}");
    }
    let (status, reply) = correct!(
        ana,
        registrar,
        json!({ "first_name": "Anna", "lrn": "136540000001", "guardian_email": "Typo@Example.test" })
    );
    assert_eq!(status, 200, "{reply}");
    let view = |token: String| ("x-upload-token", token);
    let page = "/api/public/application";
    assert_eq!(
        call_with!(srv, GET, page, view(upload), None::<Value>).0,
        401
    );
    let (status, seen) = call_with!(
        srv,
        GET,
        page,
        view(token_of(&reply, "Document upload")),
        None::<Value>
    );
    assert_eq!((status, &seen["student_name"]), (200, &json!("Anna Cruz")));

    // Registered: the parent account moves to the right email, for a sibling too.
    let registered = register!(ana);
    let number = registered["student_number"].as_str().unwrap().to_owned();
    assert_eq!(set_password!(token_of(&registered, "Parent")), 204);
    assert_eq!(set_password!(token_of(&registered, "Student")), 204);
    let (ben, _) = apply!("Cruz", "typo@example.test");
    register!(ben);
    let stranger = sign_in!(srv, "typo@example.test", PASSWORD);
    let (status, reply) = correct!(
        ana,
        registrar,
        json!({ "guardian_email": "liza@example.test", "guardian_name": "Liza R. Cruz" })
    );
    assert_eq!(status, 200, "{reply}");
    let me = "/api/auth/me";
    assert_eq!(
        call!(srv, GET, me, stranger, None::<Value>).0,
        401,
        "signed out"
    );
    let old = json!({ "login": "typo@example.test", "password": PASSWORD });
    assert_eq!(call!(srv, POST, "/api/auth/login", NONE, Some(old)).0, 401);
    assert_eq!(set_password!(token_of(&reply, "Parent")), 204);
    let parent = sign_in!(srv, "liza@example.test", PASSWORD);
    assert_eq!(
        call!(srv, GET, me, parent, None::<Value>).1["full_name"],
        "Liza R. Cruz"
    );
    let kids = call!(srv, GET, "/api/my/students", parent, None::<Value>).1;
    assert_eq!(kids.as_array().unwrap().len(), 2, "{kids}");
    let (_, sibling, _) = call!(
        srv,
        GET,
        &format!("/api/enrollments/{ben}"),
        registrar,
        None::<Value>
    );
    assert_eq!(sibling["guardian_email"], "liza@example.test");

    // A corrected name reaches the student's account, and the family is told.
    let student = sign_in!(srv, number.as_str(), PASSWORD);
    let (status, reply) = correct!(
        ana,
        registrar,
        json!({ "last_name": "Dela Cruz", "birthdate": "2013-03-15" })
    );
    assert_eq!((status, reply["links"].as_array().unwrap().len()), (200, 0));
    assert_eq!(
        call!(srv, GET, me, student, None::<Value>).1["full_name"],
        "Anna Dela Cruz"
    );
    let notes = call!(srv, GET, "/api/notifications", parent, None::<Value>).1;
    assert!(
        notes.to_string().contains("last name, birthdate"),
        "{notes}"
    );

    // Another student's LRN, and emails that belong to someone else.
    let (status, reply) = correct!(ben, registrar, json!({ "lrn": "136540000001" }));
    assert_eq!(status, 400);
    assert!(
        reply["error"].as_str().unwrap().contains(&number),
        "{reply}"
    );
    for bad in [
        json!({ "student_email": "cashier@example.test" }),
        json!({ "guardian_email": "root@example.test" }),
    ] {
        assert_eq!(correct!(ben, registrar, bad).0, 400);
    }

    // A guardian who already has an account gets the child there, with no new link.
    let (status, reply) = correct!(
        ben,
        registrar,
        json!({ "guardian_email": "teacher@example.test", "guardian_relationship": "Aunt" })
    );
    assert_eq!((status, reply["links"].as_array().unwrap().len()), (200, 0));
    let kids = call!(srv, GET, "/api/my/students", teacher, None::<Value>).1;
    assert_eq!(kids.as_array().unwrap().len(), 1, "{kids}");
    let kids = call!(srv, GET, "/api/my/students", parent, None::<Value>).1;
    assert_eq!(kids.as_array().unwrap().len(), 1, "{kids}");

    // A staff account is never renamed: a new parent account takes over instead.
    let (status, reply) = correct!(
        ben,
        registrar,
        json!({ "guardian_email": "aunt@example.test" })
    );
    assert_eq!(status, 200, "{reply}");
    assert_eq!(call!(srv, GET, me, teacher, None::<Value>).0, 200);
    let kids = call!(srv, GET, "/api/my/students", teacher, None::<Value>).1;
    assert_eq!(kids.as_array().unwrap().len(), 0, "{kids}");
    assert_eq!(set_password!(token_of(&reply, "Parent")), 204);
    let aunt = sign_in!(srv, "aunt@example.test", PASSWORD);
    let kids = call!(srv, GET, "/api/my/students", aunt, None::<Value>).1;
    assert_eq!(kids.as_array().unwrap().len(), 1, "{kids}");

    // Every correction is kept with the old and the new value.
    let log = call!(srv, GET, "/api/audit-logs", owner, None::<Value>).1;
    let log = log["rows"].as_array().unwrap();
    let entry = log
        .iter()
        .find(|r| {
            r["detail"]
                .as_str()
                .unwrap()
                .contains("birthdate 2013-03-14 to 2013-03-15")
        })
        .unwrap_or_else(|| panic!("{log:?}"));
    assert_eq!(entry["action"], "enrollment.correct");
    assert!(
        entry["detail"]
            .as_str()
            .unwrap()
            .ends_with("As on the PSA birth certificate")
    );
}

/// Builds a multipart body from text fields and an optional file.
fn multipart(fields: &[(&str, &str)], file: Option<&[u8]>) -> (String, Vec<u8>) {
    let boundary = "XBOUNDARYX";
    let mut body = Vec::new();
    for (name, value) in fields {
        body.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n"
            )
            .as_bytes(),
        );
    }
    if let Some(bytes) = file {
        body.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"f\"\r\nContent-Type: application/octet-stream\r\n\r\n"
            )
            .as_bytes(),
        );
        body.extend_from_slice(bytes);
        body.extend_from_slice(b"\r\n");
    }
    body.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
    (format!("multipart/form-data; boundary={boundary}"), body)
}

/// A file upload with the applicant's token. Returns the status code.
macro_rules! upload {
    ($srv:expr, $token:expr, $kind:expr, $bytes:expr) => {{
        let boundary = "XBOUNDARYX";
        let mut body = format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"f\"\r\nContent-Type: application/octet-stream\r\n\r\n"
        )
        .into_bytes();
        body.extend_from_slice($bytes);
        body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
        let req = test::TestRequest::post()
            .uri(&format!("/api/public/application/documents/{}", $kind))
            .insert_header(("x-upload-token", $token))
            .insert_header(("content-type", format!("multipart/form-data; boundary={boundary}")))
            .set_payload(body)
            .to_request();
        test::call_service(&$srv, req).await.status().as_u16()
    }};
}

#[sqlx::test]
async fn enrollment_flow(db: PgPool) {
    // Development mode keeps uploads in the database instead of Cloudinary.
    let app = start(db.clone(), true).await;
    let srv = service!(app);
    let root = sign_in!(srv, "root@example.test", PASSWORD);
    let owner = invite!(srv, root, "owner@example.test", "owner");
    let registrar = invite!(srv, root, "registrar@example.test", "registrar");
    let cashier = invite!(srv, root, "cashier@example.test", "cashier");
    let faculty = invite!(srv, root, "faculty@example.test", "faculty");
    let mut ip = 0;
    let mut apply = |body: Value| {
        ip += 1;
        (format!("10.0.0.{ip}"), body)
    };
    macro_rules! submit {
        ($body:expr) => {{
            let (addr, body) = apply($body);
            call_with!(
                srv,
                POST,
                "/api/public/applications",
                ("x-forwarded-for", addr),
                Some(body)
            )
        }};
    }

    let year = json!({ "name": "2026-2027", "starts_on": "2026-06-08", "ends_on": "2027-04-02", "downpayment_centavos": 500000 });
    let sy = call!(srv, POST, "/api/setup/school-years", owner, Some(year)).1["id"]
        .as_i64()
        .unwrap();
    assert_eq!(
        call!(srv, GET, "/api/public/enrollment", NONE, None::<Value>).1["open"],
        false
    );
    let (status, body) = submit!(application("Cruz", 7, "liza@example.test"));
    assert_eq!(status, 400, "{body}");

    let today = chrono::Utc::now().date_naive();
    let period = json!({ "opens_on": today - chrono::Days::new(1), "closes_on": today + chrono::Days::new(10), "document_mode": "both" });
    assert_eq!(
        call!(
            srv,
            PUT,
            &format!("/api/enrollment/periods/{sy}"),
            cashier,
            Some(period.clone())
        )
        .0,
        403
    );
    assert_eq!(
        call!(
            srv,
            PUT,
            &format!("/api/enrollment/periods/{sy}"),
            registrar,
            Some(period)
        )
        .0,
        204
    );
    assert_eq!(
        call!(srv, GET, "/api/public/enrollment", NONE, None::<Value>).1["open"],
        true
    );

    // Validation at the public boundary.
    let mut bad = application("Cruz", 7, "liza@example.test");
    bad["guardian_phone"] = json!("12345");
    assert_eq!(submit!(bad).0, 400);
    let mut bad = application("Cruz", 7, "liza@example.test");
    bad["consent"] = json!(false);
    assert_eq!(submit!(bad).0, 400);
    assert_eq!(
        submit!(application("Cruz", 11, "liza@example.test")).0,
        400,
        "Senior High needs a strand"
    );

    let (status, first) = submit!(application("Cruz", 7, "Liza@Example.test"));
    assert_eq!(status, 201, "{first}");
    let token = first["upload_token"].as_str().unwrap().to_owned();
    let (_, view) = call_with!(
        srv,
        GET,
        "/api/public/application",
        ("x-upload-token", token.as_str()),
        None::<Value>
    );
    assert_eq!(view["documents"].as_array().unwrap().len(), 4);
    assert_eq!(
        call_with!(
            srv,
            GET,
            "/api/public/application",
            ("x-upload-token", "0".repeat(64)),
            None::<Value>
        )
        .0,
        401
    );
    let pdf = b"%PDF-1.4 birth certificate";
    assert_eq!(upload!(srv, token.as_str(), "birth_certificate", pdf), 204);
    assert_eq!(
        upload!(
            srv,
            token.as_str(),
            "report_card",
            b"<html>not a document</html>"
        ),
        400
    );
    assert_eq!(
        upload!(srv, token.as_str(), "photo", pdf),
        400,
        "photos must be images"
    );
    assert_eq!(upload!(srv, token.as_str(), "nonsense", pdf), 404);
    let onsite = "/api/public/application/documents/good_moral/onsite";
    assert_eq!(
        call_with!(
            srv,
            POST,
            onsite,
            ("x-upload-token", token.as_str()),
            None::<Value>
        )
        .0,
        204
    );

    // Staff access.
    assert_eq!(
        call!(srv, GET, "/api/enrollments", faculty, None::<Value>).0,
        403
    );
    let (_, list, _) = call!(srv, GET, "/api/enrollments", cashier, None::<Value>);
    assert_eq!(list["total"], 1);
    let first_id = list["rows"][0]["id"].as_i64().unwrap();
    let (_, detail, _) = call!(
        srv,
        GET,
        &format!("/api/enrollments/{first_id}"),
        registrar,
        None::<Value>
    );
    assert_eq!(detail["guardian_email"], "liza@example.test");
    assert_eq!(detail["documents"][0]["uploaded"], true);
    assert_eq!(detail["documents"][2]["bring_onsite"], true);
    let file = test::call_service(
        &srv,
        test::TestRequest::get()
            .uri(&format!(
                "/api/enrollments/{first_id}/documents/birth_certificate/file"
            ))
            .cookie(registrar.clone().unwrap())
            .to_request(),
    )
    .await;
    assert_eq!(
        file.headers().get("content-type").unwrap(),
        "application/pdf"
    );
    assert_eq!(&test::read_body(file).await[..], pdf);
    let doc = format!("/api/enrollments/{first_id}/documents/birth_certificate");
    assert_eq!(
        call!(srv, PUT, &doc, cashier, Some(json!({ "complete": true }))).0,
        403
    );
    assert_eq!(
        call!(srv, PUT, &doc, registrar, Some(json!({ "complete": true }))).0,
        204
    );
    assert_eq!(
        upload!(srv, token.as_str(), "birth_certificate", pdf),
        400,
        "accepted documents are locked"
    );

    // Sections: one with a single slot.
    let section = |name: &str, capacity: i32| json!({ "school_year_id": sy, "grade_level_id": 7, "name": name, "strand": null, "capacity": capacity, "adviser_id": null });
    let small = call!(
        srv,
        POST,
        "/api/setup/sections",
        owner,
        Some(section("Rizal", 1))
    )
    .1["id"]
        .as_i64()
        .unwrap();
    let big = call!(
        srv,
        POST,
        "/api/setup/sections",
        owner,
        Some(section("Bonifacio", 30))
    )
    .1["id"]
        .as_i64()
        .unwrap();
    let (_, options, _) = call!(
        srv,
        GET,
        &format!("/api/enrollments/{first_id}/sections"),
        registrar,
        None::<Value>
    );
    assert_eq!(options.as_array().unwrap().len(), 2);

    assert_eq!(
        call!(
            srv,
            POST,
            &format!("/api/enrollments/{first_id}/review"),
            registrar,
            None::<Value>
        )
        .0,
        204
    );
    let register = |section: i64| Some(json!({ "section_id": section }));
    let (status, body, _) = call!(
        srv,
        POST,
        &format!("/api/enrollments/{first_id}/register"),
        registrar,
        register(small)
    );
    assert!(
        body["error"].as_str().unwrap().contains("fees"),
        "{status} {body}"
    );
    let fee = json!({ "school_year_id": sy, "grade_level_id": 7, "name": "Tuition", "amount_centavos": 2000000 });
    assert_eq!(call!(srv, POST, "/api/setup/fees", owner, Some(fee)).0, 201);
    assert_eq!(
        call!(
            srv,
            POST,
            &format!("/api/enrollments/{first_id}/register"),
            cashier,
            register(small)
        )
        .0,
        403
    );
    let (status, registered, _) = call!(
        srv,
        POST,
        &format!("/api/enrollments/{first_id}/register"),
        registrar,
        register(small)
    );
    assert_eq!(status, 200, "{registered}");
    let number = registered["student_number"].as_str().unwrap().to_owned();
    assert!(number.starts_with("2026-"), "{number}");
    assert_eq!(
        registered["links"].as_array().unwrap().len(),
        2,
        "no email configured, so both links come back"
    );
    assert_eq!(
        call!(
            srv,
            POST,
            &format!("/api/enrollments/{first_id}/register"),
            registrar,
            register(big)
        )
        .0,
        400,
        "already decided"
    );

    // A sibling with the same guardian: the small section is full.
    let (_, second) = submit!(application("Cruz-Two", 7, "liza@example.test"));
    let second_id = second["reference"].as_str().unwrap()[4..]
        .parse::<i64>()
        .unwrap();
    let (status, body, _) = call!(
        srv,
        POST,
        &format!("/api/enrollments/{second_id}/register"),
        registrar,
        register(small)
    );
    assert!(
        body["error"].as_str().unwrap().contains("full"),
        "{status} {body}"
    );
    let (_, registered2, _) = call!(
        srv,
        POST,
        &format!("/api/enrollments/{second_id}/register"),
        registrar,
        register(big)
    );
    let links = registered2["links"].as_array().unwrap();
    let link_for = |links: &[Value], prefix: &str| -> String {
        let link = links
            .iter()
            .find(|l| l["account"].as_str().unwrap().starts_with(prefix))
            .unwrap();
        link["link"]
            .as_str()
            .unwrap()
            .split('#')
            .nth(1)
            .unwrap()
            .to_owned()
    };
    let set = |token: String| Some(json!({ "token": token, "password": PASSWORD }));
    assert_eq!(
        call!(
            srv,
            POST,
            "/api/auth/set-password",
            NONE,
            set(link_for(links, "Parent"))
        )
        .0,
        204
    );
    let first_links = registered["links"].as_array().unwrap();
    assert_eq!(
        call!(
            srv,
            POST,
            "/api/auth/set-password",
            NONE,
            set(link_for(first_links, "Student"))
        )
        .0,
        204
    );

    // The parent sees both children; the student signs in with the student number and sees only themself.
    let parent = sign_in!(srv, "liza@example.test", PASSWORD);
    let (_, kids, _) = call!(srv, GET, "/api/my/students", parent, None::<Value>);
    assert_eq!(kids.as_array().unwrap().len(), 2, "{kids}");
    let student = sign_in!(srv, number.as_str(), PASSWORD);
    let (_, me, _) = call!(srv, GET, "/api/my/students", student, None::<Value>);
    assert_eq!(me.as_array().unwrap().len(), 1);
    assert_eq!(me[0]["enrollments"][0]["status"], "registered");
    assert_eq!(me[0]["enrollments"][0]["section"], "Rizal");
    let (_, class, _) = call!(
        srv,
        GET,
        &format!("/api/sections/{small}/students"),
        owner,
        None::<Value>
    );
    assert_eq!(class.as_array().unwrap().len(), 1);

    // A guardian email that belongs to a system account is refused.
    let (_, third) = submit!(application("Santos", 7, "root@example.test"));
    let third_id = third["reference"].as_str().unwrap()[4..]
        .parse::<i64>()
        .unwrap();
    let (status, _, _) = call!(
        srv,
        POST,
        &format!("/api/enrollments/{third_id}/register"),
        registrar,
        register(big)
    );
    assert_eq!(status, 400);
    let reject = Some(json!({ "reason": "Applied to the wrong school year." }));
    assert_eq!(
        call!(
            srv,
            POST,
            &format!("/api/enrollments/{third_id}/reject"),
            registrar,
            reject.clone()
        )
        .0,
        204
    );
    assert_eq!(
        call!(
            srv,
            POST,
            &format!("/api/enrollments/{third_id}/reject"),
            registrar,
            reject
        )
        .0,
        400
    );

    // Once the first child's downpayment is in (billing comes later), they can re-enroll for the next year.
    sqlx::query("UPDATE enrollments SET status = 'enrolled' WHERE id = $1")
        .bind(first_id)
        .execute(&db)
        .await
        .unwrap();
    let next = json!({ "name": "2027-2028", "starts_on": "2027-06-07", "ends_on": "2028-04-01", "downpayment_centavos": 500000 });
    let next_sy = call!(srv, POST, "/api/setup/school-years", owner, Some(next)).1["id"]
        .as_i64()
        .unwrap();
    let period = json!({ "opens_on": today, "closes_on": today + chrono::Days::new(30), "document_mode": "online" });
    assert_eq!(
        call!(
            srv,
            PUT,
            &format!("/api/enrollment/periods/{next_sy}"),
            registrar,
            Some(period)
        )
        .0,
        204
    );
    let (_, kids, _) = call!(srv, GET, "/api/my/students", parent, None::<Value>);
    let first_kid = kids
        .as_array()
        .unwrap()
        .iter()
        .find(|k| k["student_number"] == number)
        .unwrap();
    assert_eq!(first_kid["can_enroll"]["grade_level"], "Grade 8");
    let kid_id = first_kid["id"].as_i64().unwrap();
    let enroll = Some(json!({ "strand": null, "consent": true }));
    assert_eq!(
        call!(
            srv,
            POST,
            &format!("/api/my/students/{kid_id}/enroll"),
            faculty,
            enroll.clone()
        )
        .0,
        404,
        "not their child"
    );
    assert_eq!(
        call!(
            srv,
            POST,
            &format!("/api/my/students/{kid_id}/enroll"),
            parent,
            enroll.clone()
        )
        .0,
        201
    );
    assert_eq!(
        call!(
            srv,
            POST,
            &format!("/api/my/students/{kid_id}/enroll"),
            parent,
            enroll
        )
        .0,
        400
    );

    // The first year's period closes: the sibling who never paid is dropped and the slot is freed.
    sqlx::query(
        "UPDATE school_years SET enrollment_opens_on = $2, enrollment_closes_on = $2 WHERE id = $1",
    )
    .bind(sy)
    .bind(today - chrono::Days::new(2))
    .execute(&db)
    .await
    .unwrap();
    assert_eq!(services::enrollment::drop_overdue(&app).await.unwrap(), 1);
    let (_, class, _) = call!(
        srv,
        GET,
        &format!("/api/sections/{big}/students"),
        owner,
        None::<Value>
    );
    assert_eq!(class.as_array().unwrap().len(), 0);
    let (_, notes, _) = call!(srv, GET, "/api/notifications", parent, None::<Value>);
    assert!(
        notes
            .as_array()
            .unwrap()
            .iter()
            .any(|n| n["title"] == "Registration dropped")
    );

    // The public form is rate-limited per address.
    for _ in 0..5 {
        call_with!(
            srv,
            POST,
            "/api/public/applications",
            ("x-forwarded-for", "10.9.9.9"),
            Some(application("Lim", 7, "lim@example.test"))
        );
    }
    let (status, _) = call_with!(
        srv,
        POST,
        "/api/public/applications",
        ("x-forwarded-for", "10.9.9.9"),
        Some(application("Lim", 7, "lim@example.test"))
    );
    assert_eq!(status, 429);
}

#[sqlx::test]
async fn billing_flow(db: PgPool) {
    let app = start(db.clone(), true).await;
    let srv = service!(app);
    let root = sign_in!(srv, "root@example.test", PASSWORD);
    let owner = invite!(srv, root, "owner@example.test", "owner");
    let registrar = invite!(srv, root, "registrar@example.test", "registrar");
    let cashier = invite!(srv, root, "cashier@example.test", "cashier");
    let admin = invite!(srv, root, "admin@example.test", "admin");
    let faculty = invite!(srv, root, "faculty@example.test", "faculty");

    // Setup: a school year with fees of 25,000.50 and a section.
    let year = json!({ "name": "2026-2027", "starts_on": "2026-06-08", "ends_on": "2027-04-02", "downpayment_centavos": 500000 });
    let sy = call!(srv, POST, "/api/setup/school-years", owner, Some(year)).1["id"]
        .as_i64()
        .unwrap();
    for (name, amount) in [("Tuition", 2_000_000), ("Miscellaneous", 500_050)] {
        let fee = json!({ "school_year_id": sy, "grade_level_id": 7, "name": name, "amount_centavos": amount });
        assert_eq!(call!(srv, POST, "/api/setup/fees", owner, Some(fee)).0, 201);
    }
    let section = json!({ "school_year_id": sy, "grade_level_id": 7, "name": "Rizal", "strand": null, "capacity": 40, "adviser_id": null });
    let section = call!(srv, POST, "/api/setup/sections", owner, Some(section)).1["id"]
        .as_i64()
        .unwrap();
    let today = chrono::Utc::now().date_naive();
    let period = json!({ "opens_on": today - chrono::Days::new(1), "closes_on": today + chrono::Days::new(10), "document_mode": "onsite" });
    assert_eq!(
        call!(
            srv,
            PUT,
            &format!("/api/enrollment/periods/{sy}"),
            registrar,
            Some(period)
        )
        .0,
        204
    );

    // Due dates belong to the Registrar and must fall within the school year.
    let due = |date: &str| Some(json!({ "school_year_id": sy, "due_on": date }));
    assert_eq!(
        call!(
            srv,
            POST,
            "/api/billing/due-dates",
            cashier,
            due("2026-08-15")
        )
        .0,
        403
    );
    assert_eq!(
        call!(
            srv,
            POST,
            "/api/billing/due-dates",
            registrar,
            due("2027-05-01")
        )
        .0,
        400
    );
    for date in ["2026-08-15", "2026-10-15", "2026-12-15"] {
        assert_eq!(
            call!(srv, POST, "/api/billing/due-dates", registrar, due(date)).0,
            201
        );
    }

    // Two applications, both registered.
    let mut ids = Vec::new();
    for (i, name) in ["Cruz", "Reyes"].iter().enumerate() {
        let (status, body) = call_with!(
            srv,
            POST,
            "/api/public/applications",
            ("x-forwarded-for", format!("10.1.0.{i}")),
            Some(application(
                name,
                7,
                &format!("{}@example.test", name.to_lowercase())
            ))
        );
        assert_eq!(status, 201, "{body}");
        let id = body["reference"].as_str().unwrap()[4..]
            .parse::<i64>()
            .unwrap();
        let (_, reg, _) = call!(
            srv,
            POST,
            &format!("/api/enrollments/{id}/register"),
            registrar,
            Some(json!({ "section_id": section }))
        );
        let link = reg["links"]
            .as_array()
            .unwrap()
            .iter()
            .find(|l| l["account"].as_str().unwrap().starts_with("Parent"))
            .unwrap();
        let token = link["link"]
            .as_str()
            .unwrap()
            .split('#')
            .nth(1)
            .unwrap()
            .to_owned();
        assert_eq!(
            call!(
                srv,
                POST,
                "/api/auth/set-password",
                NONE,
                Some(json!({ "token": token, "password": PASSWORD }))
            )
            .0,
            204
        );
        ids.push(id);
    }
    let (cruz, reyes) = (ids[0], ids[1]);
    let parent = sign_in!(srv, "cruz@example.test", PASSWORD);
    let other_parent = sign_in!(srv, "reyes@example.test", PASSWORD);

    // Later fee changes do not touch issued statements.
    let fees = call!(
        srv,
        GET,
        &format!("/api/setup/fees?school_year_id={sy}&grade_level_id=7"),
        owner,
        None::<Value>
    )
    .1;
    let tuition = fees[0]["id"].as_i64().unwrap();
    let raise = Some(json!({ "name": "Tuition", "amount_centavos": 9_000_000 }));
    assert_eq!(
        call!(
            srv,
            PUT,
            &format!("/api/setup/fees/{tuition}"),
            owner,
            raise
        )
        .0,
        204
    );

    let statement = format!("/api/statements/{cruz}");
    let (_, soa, _) = call!(srv, GET, &statement, parent, None::<Value>);
    assert_eq!(soa["total_centavos"], 2_500_050);
    assert_eq!(soa["balance_centavos"], 2_500_050);
    let amounts: Vec<_> = soa["installments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["amount_centavos"].as_i64().unwrap())
        .collect();
    assert_eq!(amounts, [500_000, 666_683, 666_683, 666_684]);
    assert_eq!(
        call!(srv, GET, &statement, other_parent, None::<Value>).0,
        404
    );
    assert_eq!(call!(srv, GET, &statement, faculty, None::<Value>).0, 404);
    assert_eq!(call!(srv, GET, &statement, admin, None::<Value>).0, 200);

    // The parent uploads a bank receipt for the downpayment.
    macro_rules! pay {
        ($cookie:expr, $id:expr, $fields:expr, $file:expr) => {{
            let (content_type, body) = multipart($fields, $file);
            let req = test::TestRequest::post()
                .uri(&format!("/api/statements/{}/payments", $id))
                .cookie(Cookie::clone($cookie.as_ref().unwrap()))
                .insert_header(("content-type", content_type))
                .set_payload(body)
                .to_request();
            let res = test::call_service(&srv, req).await;
            let status = res.status().as_u16();
            let body: Value =
                serde_json::from_slice(&test::read_body(res).await).unwrap_or(Value::Null);
            (status, body)
        }};
    }
    let pdf: &[u8] = b"%PDF-1.4 deposit slip";
    let bank = |amount: &'static str| {
        [
            ("method", "bank"),
            ("amount_centavos", amount),
            ("reference", "BDO-778812"),
        ]
    };
    assert_eq!(
        pay!(other_parent, cruz, &bank("500000"), Some(pdf)).0,
        404,
        "not their child"
    );
    assert_eq!(
        pay!(parent, cruz, &bank("500000"), None).0,
        400,
        "receipt required"
    );
    assert_eq!(pay!(parent, cruz, &bank("500000"), Some(b"<html>")).0, 400);
    assert_eq!(
        pay!(parent, cruz, &bank("9999999999"), Some(pdf)).0,
        400,
        "over the balance"
    );
    let (status, first) = pay!(parent, cruz, &bank("500000"), Some(pdf));
    assert_eq!(status, 201, "{first}");
    let first = first["id"].as_i64().unwrap();
    assert_eq!(
        pay!(parent, cruz, &bank("2100000"), Some(pdf)).0,
        400,
        "pending amount counts against the balance"
    );

    // The Cashier sees it in the queue, views the receipt, and posts it.
    let (_, queue, _) = call!(
        srv,
        GET,
        "/api/billing/payments?status=pending",
        cashier,
        None::<Value>
    );
    assert_eq!(queue["total"], 1);
    let file = test::call_service(
        &srv,
        test::TestRequest::get()
            .uri(&format!("/api/payments/{first}/file"))
            .cookie(cashier.clone().unwrap())
            .to_request(),
    )
    .await;
    assert_eq!(&test::read_body(file).await[..], pdf);
    assert_eq!(
        call!(
            srv,
            POST,
            &format!("/api/payments/{first}/post"),
            admin,
            None::<Value>
        )
        .0,
        403,
        "admin only views"
    );
    let (status, posted, _) = call!(
        srv,
        POST,
        &format!("/api/payments/{first}/post"),
        cashier,
        None::<Value>
    );
    assert_eq!((status, posted["receipt_number"].as_i64()), (200, Some(1)));
    assert_eq!(
        call!(
            srv,
            POST,
            &format!("/api/payments/{first}/post"),
            cashier,
            None::<Value>
        )
        .0,
        400,
        "posted once"
    );
    let (_, detail, _) = call!(
        srv,
        GET,
        &format!("/api/enrollments/{cruz}"),
        registrar,
        None::<Value>
    );
    assert_eq!(detail["status"], "enrolled", "downpayment complete");

    // A wrong upload is rejected with a reason the family sees.
    let (_, second) = pay!(
        parent,
        cruz,
        &[
            ("method", "qr"),
            ("amount_centavos", "300000"),
            ("reference", "GCASH-1234")
        ],
        Some(pdf)
    );
    let second = second["id"].as_i64().unwrap();
    let reason = Some(json!({ "reason": "The reference number does not match our records." }));
    assert_eq!(
        call!(
            srv,
            POST,
            &format!("/api/payments/{second}/reject"),
            cashier,
            reason
        )
        .0,
        204
    );
    let (_, notes, _) = call!(srv, GET, "/api/notifications", parent, None::<Value>);
    assert!(
        notes
            .as_array()
            .unwrap()
            .iter()
            .any(|n| n["title"] == "Payment not accepted"),
        "{notes}"
    );

    // Cash at the window goes to the first installment, with the next receipt number.
    let onsite = |amount: i64| Some(json!({ "amount_centavos": amount, "reference": "" }));
    assert_eq!(
        call!(
            srv,
            POST,
            &format!("/api/statements/{cruz}/onsite"),
            parent,
            onsite(300000)
        )
        .0,
        403
    );
    assert_eq!(
        call!(
            srv,
            POST,
            &format!("/api/statements/{cruz}/onsite"),
            cashier,
            onsite(0)
        )
        .0,
        400
    );
    let (_, cash, _) = call!(
        srv,
        POST,
        &format!("/api/statements/{cruz}/onsite"),
        cashier,
        onsite(300000)
    );
    assert_eq!(cash["receipt_number"], 2);
    let (_, soa, _) = call!(srv, GET, &statement, parent, None::<Value>);
    assert_eq!(soa["paid_centavos"], 800_000);
    assert_eq!(soa["installments"][1]["paid_centavos"], 300_000);
    assert_eq!(soa["payments"].as_array().unwrap().len(), 3);
    let (_, receipt, _) = call!(
        srv,
        GET,
        &format!("/api/payments/{}", cash["id"]),
        parent,
        None::<Value>
    );
    assert_eq!(receipt["method"], "onsite");
    assert_eq!(
        call!(
            srv,
            GET,
            &format!("/api/payments/{}", cash["id"]),
            other_parent,
            None::<Value>
        )
        .0,
        404
    );

    // Moving a due date changes every statement.
    let (_, dates, _) = call!(
        srv,
        GET,
        &format!("/api/billing/due-dates?school_year_id={sy}"),
        registrar,
        None::<Value>
    );
    let last = dates[2]["id"].as_i64().unwrap();
    assert_eq!(
        call!(
            srv,
            DELETE,
            &format!("/api/billing/due-dates/{last}"),
            registrar,
            None::<Value>
        )
        .0,
        204
    );
    let (_, soa, _) = call!(srv, GET, &statement, parent, None::<Value>);
    assert_eq!(soa["installments"].as_array().unwrap().len(), 3);
    assert_eq!(soa["installments"][1]["amount_centavos"], 1_000_025);

    // The family home shows the balance.
    let (_, kids, _) = call!(srv, GET, "/api/my/students", parent, None::<Value>);
    assert_eq!(kids[0]["enrollments"][0]["balance_centavos"], 1_700_050);

    // Statements list for the Cashier.
    let (_, list, _) = call!(
        srv,
        GET,
        &format!("/api/billing/statements?school_year_id={sy}&unpaid=true"),
        cashier,
        None::<Value>
    );
    assert_eq!(list["total"], 2);

    // When the period closes, a pending upload holds the slot; without one, the student is dropped.
    let (status, _) = pay!(other_parent, reyes, &bank("500000"), Some(pdf));
    assert_eq!(status, 201);
    sqlx::query(
        "UPDATE school_years SET enrollment_opens_on = $2, enrollment_closes_on = $2 WHERE id = $1",
    )
    .bind(sy)
    .bind(today - chrono::Days::new(2))
    .execute(&db)
    .await
    .unwrap();
    assert_eq!(services::enrollment::drop_overdue(&app).await.unwrap(), 0);
    let (_, queue, _) = call!(
        srv,
        GET,
        "/api/billing/payments?status=pending",
        cashier,
        None::<Value>
    );
    let held = queue["rows"][0]["id"].as_i64().unwrap();
    let reason = Some(json!({ "reason": "No deposit with this reference." }));
    assert_eq!(
        call!(
            srv,
            POST,
            &format!("/api/payments/{held}/reject"),
            cashier,
            reason
        )
        .0,
        204
    );
    assert_eq!(services::enrollment::drop_overdue(&app).await.unwrap(), 1);
    assert_eq!(
        pay!(other_parent, reyes, &bank("500000"), Some(pdf)).0,
        400,
        "dropped"
    );

    // Payment details: Admin sets them, everyone signed in can read them.
    let details = Some(
        json!({ "bank_name": "BDO", "bank_account_name": "Your School Name Inc.", "bank_account_number": "0012-3456-7890" }),
    );
    assert_eq!(
        call!(
            srv,
            PUT,
            "/api/billing/payment-details",
            cashier,
            details.clone()
        )
        .0,
        403
    );
    assert_eq!(
        call!(srv, PUT, "/api/billing/payment-details", admin, details).0,
        204
    );
    let (_, read, _) = call!(
        srv,
        GET,
        "/api/billing/payment-details",
        parent,
        None::<Value>
    );
    assert_eq!(
        (read["bank_name"].as_str(), read["has_qr"].as_bool()),
        (Some("BDO"), Some(false))
    );

    // Receipt wording and numbering belong to the school's Admin. The series only moves forward.
    let receipt = |next: i64| {
        Some(json!({
            "receipt_title": "Official receipt", "receipt_tin": "123-456-789-000",
            "receipt_header": "Your School Name, Inc.\nBIR Permit No. 0000-000-00000", "receipt_footer": "Keep this receipt.",
            "next_receipt_number": next
        }))
    };
    assert_eq!(
        call!(
            srv,
            PUT,
            "/api/billing/receipt-settings",
            cashier,
            receipt(501)
        )
        .0,
        403
    );
    assert_eq!(
        call!(srv, PUT, "/api/billing/receipt-settings", admin, receipt(2)).0,
        400,
        "already issued"
    );
    assert_eq!(
        call!(
            srv,
            PUT,
            "/api/billing/receipt-settings",
            admin,
            receipt(501)
        )
        .0,
        204
    );
    let (_, cash, _) = call!(
        srv,
        POST,
        &format!("/api/statements/{cruz}/onsite"),
        cashier,
        onsite(100_000)
    );
    assert_eq!(cash["receipt_number"], 501);
    // Paid so far: 5,000 + 3,000 + 1,000 = 9,000 of 25,000.50.

    // Scholarships: Admin grants, the Cashier and Registrar cannot.
    let discount =
        |name: &str, amount: i64| Some(json!({ "name": name, "amount_centavos": amount }));
    let path = format!("/api/statements/{cruz}/discounts");
    assert_eq!(
        call!(
            srv,
            POST,
            &path,
            cashier,
            discount("Academic scholarship", 1_000_000)
        )
        .0,
        403
    );
    assert_eq!(
        call!(
            srv,
            POST,
            &path,
            registrar,
            discount("Academic scholarship", 1_000_000)
        )
        .0,
        403
    );
    assert_eq!(
        call!(
            srv,
            POST,
            &path,
            admin,
            discount("Academic scholarship", 1_000_000)
        )
        .0,
        204
    );
    let (_, soa, _) = call!(srv, GET, &statement, parent, None::<Value>);
    assert_eq!(
        (
            soa["fees_centavos"].as_i64(),
            soa["total_centavos"].as_i64()
        ),
        (Some(2_500_050), Some(1_500_050))
    );
    assert_eq!(soa["balance_centavos"], 600_050);
    assert_eq!(
        call!(srv, POST, &path, admin, discount("Too much", 9_000_000)).0,
        400
    );

    // Refunds return only money paid above the amount due.
    let refund = |amount: i64| {
        Some(json!({ "amount_centavos": amount, "reason": "Overpayment returned in cash." }))
    };
    let refunds = format!("/api/statements/{cruz}/refunds");
    assert_eq!(
        call!(srv, POST, &refunds, cashier, refund(100_000)).0,
        400,
        "nothing paid above the amount due"
    );
    // A sibling discount leaves 999.50 paid above the new amount due.
    assert_eq!(
        call!(
            srv,
            POST,
            &path,
            admin,
            discount("Sibling discount", 700_000)
        )
        .0,
        204
    );
    let (_, soa, _) = call!(srv, GET, &statement, parent, None::<Value>);
    assert_eq!(soa["balance_centavos"], -99_950);
    assert_eq!(call!(srv, POST, &refunds, admin, refund(99_950)).0, 403);
    assert_eq!(call!(srv, POST, &refunds, cashier, refund(100_000)).0, 400);
    assert_eq!(call!(srv, POST, &refunds, cashier, refund(99_950)).0, 204);
    let (_, soa, _) = call!(srv, GET, &statement, parent, None::<Value>);
    assert_eq!(
        (
            soa["paid_centavos"].as_i64(),
            soa["balance_centavos"].as_i64()
        ),
        (Some(800_050), Some(0))
    );
    let discount_id = soa["discounts"][0]["id"].as_i64().unwrap();
    assert_eq!(
        call!(
            srv,
            DELETE,
            &format!("/api/discounts/{discount_id}"),
            admin,
            None::<Value>
        )
        .0,
        204
    );
    let (_, soa, _) = call!(srv, GET, &statement, parent, None::<Value>);
    assert_eq!(soa["balance_centavos"], 1_000_000);

    // A full scholarship completes enrollment without a payment.
    sqlx::query("UPDATE school_years SET enrollment_closes_on = $2 WHERE id = $1")
        .bind(sy)
        .bind(today + chrono::Days::new(30))
        .execute(&db)
        .await
        .unwrap();
    let (_, body) = call_with!(
        srv,
        POST,
        "/api/public/applications",
        ("x-forwarded-for", "10.1.0.9"),
        Some(application("Santos", 7, "santos@example.test"))
    );
    let scholar = body["reference"].as_str().unwrap()[4..]
        .parse::<i64>()
        .unwrap();
    let (status, _, _) = call!(
        srv,
        POST,
        &format!("/api/enrollments/{scholar}/register"),
        registrar,
        Some(json!({ "section_id": section }))
    );
    assert_eq!(status, 200);
    let path = format!("/api/statements/{scholar}/discounts");
    // Tuition was raised above, so this student's fees are higher than the first two.
    let (_, fresh, _) = call!(
        srv,
        GET,
        &format!("/api/statements/{scholar}"),
        cashier,
        None::<Value>
    );
    let full = fresh["total_centavos"].as_i64().unwrap();
    assert_eq!(full, 9_500_050);
    assert_eq!(
        call!(srv, POST, &path, owner, discount("Full scholarship", full)).0,
        204
    );
    let (_, detail, _) = call!(
        srv,
        GET,
        &format!("/api/enrollments/{scholar}"),
        registrar,
        None::<Value>
    );
    assert_eq!(detail["status"], "enrolled");

    // Reminders: once, three days before an unpaid due date.
    sqlx::query("INSERT INTO due_dates (school_year_id, due_on) VALUES ($1, $2)")
        .bind(sy)
        .bind(services::billing::today() + chrono::Days::new(2))
        .execute(&db)
        .await
        .unwrap();
    assert_eq!(
        services::billing::send_reminders(&app).await.unwrap(),
        1,
        "only the Cruz account owes on that date"
    );
    assert_eq!(
        services::billing::send_reminders(&app).await.unwrap(),
        0,
        "not sent twice"
    );
    let (_, notes, _) = call!(srv, GET, "/api/notifications", parent, None::<Value>);
    assert!(
        notes
            .as_array()
            .unwrap()
            .iter()
            .any(|n| n["title"] == "Payment due soon"),
        "{notes}"
    );

    // Withdrawal after the second week of classes: the school keeps the full amount due.
    let withdraw = |on: chrono::NaiveDate| {
        Some(json!({ "withdrawn_on": on, "reason": "Family moved to Cebu." }))
    };
    let path = format!("/api/enrollments/{cruz}/withdraw");
    let now = services::billing::today();
    assert_eq!(call!(srv, POST, &path, cashier, withdraw(now)).0, 403);
    assert_eq!(
        call!(
            srv,
            POST,
            &path,
            registrar,
            withdraw(now + chrono::Days::new(1))
        )
        .0,
        400,
        "future date"
    );
    let (status, result, _) = call!(srv, POST, &path, registrar, withdraw(now));
    assert_eq!(
        (status, result["charge_pct"].as_i64()),
        (200, Some(100)),
        "{result}"
    );
    assert_eq!(
        result["refundable_centavos"], -1_000_000,
        "still owes the rest"
    );
    assert_eq!(
        call!(srv, POST, &path, registrar, withdraw(now)).0,
        400,
        "already withdrawn"
    );
    let (_, soa, _) = call!(srv, GET, &statement, parent, None::<Value>);
    assert_eq!(
        (soa["status"].as_str(), soa["balance_centavos"].as_i64()),
        (Some("withdrawn"), Some(1_000_000))
    );
    let (_, paid, _) = call!(
        srv,
        POST,
        &format!("/api/statements/{cruz}/onsite"),
        cashier,
        onsite(1_000_000)
    );
    assert!(
        paid["receipt_number"].is_i64(),
        "a withdrawn student can still pay what is owed: {paid}"
    );

    // Withdrawal in the first week of classes: 10% kept, the rest refunded.
    let (_, body) = call_with!(
        srv,
        POST,
        "/api/public/applications",
        ("x-forwarded-for", "10.1.0.10"),
        Some(application("Lim", 7, "lim@example.test"))
    );
    let lim = body["reference"].as_str().unwrap()[4..]
        .parse::<i64>()
        .unwrap();
    let (status, _, _) = call!(
        srv,
        POST,
        &format!("/api/enrollments/{lim}/register"),
        registrar,
        Some(json!({ "section_id": section }))
    );
    assert_eq!(status, 200);
    assert_eq!(
        call!(
            srv,
            POST,
            &format!("/api/statements/{lim}/onsite"),
            cashier,
            onsite(2_000_000)
        )
        .0,
        201
    );
    sqlx::query("UPDATE school_years SET starts_on = $2 WHERE id = $1")
        .bind(sy)
        .bind(now - chrono::Days::new(3))
        .execute(&db)
        .await
        .unwrap();
    let (_, result, _) = call!(
        srv,
        POST,
        &format!("/api/enrollments/{lim}/withdraw"),
        registrar,
        withdraw(now)
    );
    // Fees for this later student: 95,000.50; 10% is 9,500.05.
    assert_eq!(
        (
            result["charge_pct"].as_i64(),
            result["charge_centavos"].as_i64()
        ),
        (Some(10), Some(950_005))
    );
    assert_eq!(result["refundable_centavos"], 1_049_995);
    let refunds = format!("/api/statements/{lim}/refunds");
    assert_eq!(
        call!(srv, POST, &refunds, cashier, refund(1_049_995)).0,
        204
    );
    let (_, soa, _) = call!(
        srv,
        GET,
        &format!("/api/statements/{lim}"),
        cashier,
        None::<Value>
    );
    assert_eq!(soa["balance_centavos"], 0);
    let (_, class, _) = call!(
        srv,
        GET,
        &format!("/api/sections/{section}/students"),
        owner,
        None::<Value>
    );
    assert!(
        class
            .as_array()
            .unwrap()
            .iter()
            .all(|s| s["enrollment_id"] != lim),
        "slot released"
    );

    // The refund policy is the Admin's to change.
    let policy = Some(json!({ "before_pct": 5, "week1_pct": 15, "week2_pct": 25 }));
    assert_eq!(
        call!(
            srv,
            PUT,
            "/api/billing/refund-policy",
            cashier,
            policy.clone()
        )
        .0,
        403
    );
    assert_eq!(
        call!(srv, PUT, "/api/billing/refund-policy", admin, policy).0,
        204
    );
    let (_, read, _) = call!(
        srv,
        GET,
        "/api/billing/payment-details",
        admin,
        None::<Value>
    );
    assert_eq!(read["refund_charge_week1_pct"], 15);
}

#[sqlx::test]
async fn academics_flow(db: PgPool) {
    // Development mode keeps uploaded files in the database instead of Cloudinary.
    let app = start(db.clone(), true).await;
    crate::seed::run(&app, PASSWORD.into()).await.unwrap();
    let srv = service!(app);
    let teacher = sign_in!(srv, "jose.morales@example.com", PASSWORD);
    let other = sign_in!(srv, "ana.javier@example.com", PASSWORD);
    let registrar = sign_in!(srv, "liza.mendoza@example.com", PASSWORD);
    let cashier = sign_in!(srv, "jocelyn.ramos@example.com", PASSWORD);

    // The teacher's classes: Filipino in four Junior High sections, adviser of Grade 7 Rizal.
    let (status, mine, _) = call!(srv, GET, "/api/my/classes", teacher, None::<Value>);
    assert_eq!(status, 200);
    let fil7 = mine["classes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["subject_code"] == "FIL7" && c["section"] == "Rizal")
        .unwrap();
    let offering = fil7["offering_id"].as_i64().unwrap();
    let section = fil7["section_id"].as_i64().unwrap();
    assert_eq!(mine["advisory"][0]["section_id"], section);
    assert_eq!(fil7["sheets"][0], json!([1, "released"]));

    // Quarter 4 has not been started. Only the subject teacher enters grades.
    let path = format!("/api/grade-sheets/{offering}/4");
    let (_, view, _) = call!(srv, GET, &path, teacher, None::<Value>);
    assert_eq!(
        (view["can_edit"].as_bool(), view["weights"].clone()),
        (Some(true), json!([30, 50, 20]))
    );
    let rows: Vec<i64> = view["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["enrollment_id"].as_i64().unwrap())
        .collect();
    assert!(rows.len() >= 5);
    assert_eq!(call!(srv, GET, &path, other, None::<Value>).0, 404);
    assert_eq!(
        call!(
            srv,
            GET,
            &format!("/api/grade-sheets/{offering}/5"),
            teacher,
            None::<Value>
        )
        .0,
        400
    );
    let sheet = |scores: &dyn Fn(usize) -> Value| {
        Some(json!({
            "ww_max": 20, "pt_max": 50, "qa_max": 50,
            "entries": rows.iter().enumerate().map(|(i, id)| {
                let mut e = scores(i);
                e["enrollment_id"] = json!(id);
                e
            }).collect::<Vec<_>>()
        }))
    };
    assert_eq!(call!(srv, PUT, &path, other, sheet(&|_| json!({}))).0, 404);
    assert_eq!(
        call!(
            srv,
            PUT,
            &path,
            teacher,
            sheet(&|_| json!({ "ww": 21, "pt": 1, "qa": 1 }))
        )
        .0,
        400
    );
    // Only the first learner has all three scores so far.
    let partial = |i: usize| {
        if i == 0 {
            json!({ "ww": 18, "pt": 40, "qa": 40 })
        } else {
            json!({ "ww": 10 })
        }
    };
    let (status, view, _) = call!(srv, PUT, &path, teacher, sheet(&partial));
    assert_eq!(status, 200, "{view}");
    let ungraded = view["rows"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["grade"].is_null())
        .count();
    assert_eq!(ungraded, rows.len() - 1);
    let first = view["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["enrollment_id"] == rows[0])
        .unwrap();
    assert_eq!(
        (first["initial_grade"].as_i64(), first["grade"].as_i64()),
        (Some(8300), Some(89))
    );
    let submit = format!("{path}/submit");
    let (status, body, _) = call!(srv, POST, &submit, teacher, None::<Value>);
    assert!(
        status == 400 && body["error"].as_str().unwrap().contains("still"),
        "{body}"
    );
    call!(
        srv,
        PUT,
        &path,
        teacher,
        sheet(&|i| json!({ "ww": 18, "pt": 40, "qa": if i == 0 { 40 } else { 10 } }))
    );
    assert_eq!(call!(srv, POST, &submit, other, None::<Value>).0, 404);
    assert_eq!(call!(srv, POST, &submit, teacher, None::<Value>).0, 204);
    assert_eq!(
        call!(srv, PUT, &path, teacher, sheet(&partial)).0,
        400,
        "submitted records are read-only"
    );

    // The family sees nothing until the Registrar locks and releases the quarter.
    let learner = rows[0];
    let guardian: String =
        sqlx::query_scalar("SELECT guardian_email FROM enrollments WHERE id = $1")
            .bind(learner)
            .fetch_one(&db)
            .await
            .unwrap();
    let parent = sign_in!(srv, guardian.as_str(), PASSWORD);
    let card = format!("/api/report-cards/{learner}");
    let fil = |card: &Value| {
        card["subjects"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["subject_code"] == "FIL7")
            .unwrap()
            .clone()
    };
    let (status, rc, _) = call!(srv, GET, &card, parent, None::<Value>);
    assert_eq!(status, 200, "{rc}");
    assert_eq!(
        (
            fil(&rc)["quarters"][0].as_i64().is_some(),
            fil(&rc)["quarters"][3].is_null()
        ),
        (true, true)
    );
    assert_eq!(call!(srv, GET, &card, other, None::<Value>).0, 404);
    assert_eq!(
        call!(srv, GET, &card, teacher, None::<Value>).0,
        200,
        "the adviser sees the report card"
    );

    assert_eq!(
        call!(srv, POST, &format!("{path}/lock"), teacher, None::<Value>).0,
        403
    );
    assert_eq!(
        call!(
            srv,
            GET,
            "/api/grades/sheets?school_year_id=1&quarter=4",
            cashier,
            None::<Value>
        )
        .0,
        403
    );
    assert_eq!(
        call!(srv, POST, &format!("{path}/lock"), registrar, None::<Value>).0,
        204
    );
    let back = Some(json!({ "reason": "Check the Performance Task totals of row 3." }));
    assert_eq!(
        call!(srv, POST, &format!("{path}/return"), registrar, back).0,
        204
    );
    let (_, view, _) = call!(srv, GET, &path, teacher, None::<Value>);
    assert_eq!(
        (view["sheet"]["status"].as_str(), view["can_edit"].as_bool()),
        (Some("draft"), Some(true))
    );
    assert_eq!(call!(srv, POST, &submit, teacher, None::<Value>).0, 204);
    assert_eq!(
        call!(srv, POST, &format!("{path}/lock"), registrar, None::<Value>).0,
        204
    );
    let sy: i64 = sqlx::query_scalar("SELECT id FROM school_years WHERE is_current")
        .fetch_one(&db)
        .await
        .unwrap();
    sqlx::query(
        "UPDATE enrollments SET guardian_email = 'grades.family@inbox.local' WHERE id = $1",
    )
    .bind(learner)
    .execute(&db)
    .await
    .unwrap();
    let release = Some(json!({ "school_year_id": sy, "quarter": 4 }));
    let (status, body, _) = call!(srv, POST, "/api/grades/release", registrar, release.clone());
    assert_eq!((status, body["released"].as_i64()), (200, Some(1)));
    let mail = emailed("grades.family@inbox.local").await;
    assert!(
        mail.len() == 1
            && mail[0].contains("quarter 4 grades")
            && mail[0].contains(&format!("/report-cards/{learner}")),
        "{mail:?}"
    );
    assert_eq!(
        call!(srv, POST, "/api/grades/release", registrar, release).0,
        400,
        "nothing left to release"
    );
    let (_, rc, _) = call!(srv, GET, &card, parent, None::<Value>);
    assert_eq!(fil(&rc)["quarters"][3], 89);
    let (_, sheets, _) = call!(
        srv,
        GET,
        &format!("/api/grades/sheets?school_year_id={sy}&quarter=4&status=released"),
        registrar,
        None::<Value>
    );
    assert_eq!(sheets.as_array().unwrap().len(), 1);

    // Attendance: the adviser marks a day and imports a file; teachers outside the section cannot.
    let today = services::billing::today();
    let day = format!("/api/sections/{section}/attendance?day={today}");
    let (_, att, _) = call!(srv, GET, &day, teacher, None::<Value>);
    assert_eq!(att["can_edit"], true);
    let outsider: String = sqlx::query_scalar(
        "SELECT u.email FROM users u JOIN user_roles ur ON ur.user_id = u.id JOIN roles r ON r.id = ur.role_id AND r.key = 'faculty' \
         WHERE NOT EXISTS (SELECT 1 FROM class_offerings o WHERE o.section_id = $1 AND o.teacher_id = u.id) \
         AND NOT EXISTS (SELECT 1 FROM sections sec WHERE sec.id = $1 AND sec.adviser_id = u.id) \
         AND u.email LIKE '%@example.com' ORDER BY u.id LIMIT 1",
    )
    .bind(section)
    .fetch_one(&db)
    .await
    .unwrap();
    let outsider = sign_in!(srv, &outsider, PASSWORD);
    assert_eq!(call!(srv, GET, &day, outsider, None::<Value>).0, 404);
    let (_, att, _) = call!(srv, GET, &day, registrar, None::<Value>);
    assert_eq!(
        att["can_edit"], false,
        "the Registrar only views attendance"
    );
    let save = |on: chrono::NaiveDate| {
        Some(json!({ "day": on, "entries": [{ "enrollment_id": learner, "status": "absent" }] }))
    };
    let put = format!("/api/sections/{section}/attendance");
    assert_eq!(
        call!(srv, PUT, &put, teacher, save(today + chrono::Days::new(1))).0,
        400,
        "future date"
    );
    assert_eq!(call!(srv, PUT, &put, registrar, save(today)).0, 403);
    assert_eq!(call!(srv, PUT, &put, teacher, save(today)).0, 204);
    // Each subject teacher takes the attendance of their own class, apart from the daily record.
    let (class_id, email): (i64, String) = sqlx::query_as(
        "SELECT o.id, u.email FROM class_offerings o JOIN users u ON u.id = o.teacher_id \
         JOIN sections sec ON sec.id = o.section_id WHERE o.section_id = $1 AND o.teacher_id <> sec.adviser_id \
         ORDER BY o.id LIMIT 1",
    )
    .bind(section)
    .fetch_one(&db)
    .await
    .unwrap();
    let subject_teacher = sign_in!(srv, &email, PASSWORD);
    let class_put = format!("/api/classes/{class_id}/attendance");
    let class_day = format!("{class_put}?day={today}");
    let marked = |att: &Value| {
        let rows = att["rows"].as_array().unwrap();
        let row = rows.iter().find(|r| r["enrollment_id"] == learner).unwrap();
        row["status"].clone()
    };
    assert_eq!(
        call!(srv, PUT, &put, subject_teacher, save(today)).0,
        404,
        "the daily record is the adviser's"
    );
    let (_, att, _) = call!(srv, GET, &class_day, subject_teacher, None::<Value>);
    assert_eq!(att["can_edit"], true);
    assert_eq!(marked(&att), Value::Null, "not the adviser's mark");
    let late =
        Some(json!({ "day": today, "entries": [{ "enrollment_id": learner, "status": "late" }] }));
    assert_eq!(call!(srv, PUT, &class_put, outsider, late.clone()).0, 404);
    assert_eq!(
        call!(srv, PUT, &class_put, teacher, late.clone()).0,
        403,
        "the adviser only views other teachers' classes"
    );
    assert_eq!(call!(srv, PUT, &class_put, subject_teacher, late).0, 204);
    let (_, att, _) = call!(srv, GET, &class_day, teacher, None::<Value>);
    assert_eq!(
        (marked(&att), att["can_edit"].clone()),
        (json!("late"), json!(false))
    );
    let (_, att, _) = call!(srv, GET, &day, teacher, None::<Value>);
    assert_eq!(marked(&att), "absent", "the daily record did not change");
    assert_eq!(att["class_marks"][0]["offering_id"], class_id);
    assert_eq!(att["class_marks"][0]["status"], "late");
    let number: String = sqlx::query_scalar(
        "SELECT s.student_number FROM students s JOIN enrollments e ON e.student_id = s.id WHERE e.id = $1",
    )
    .bind(learner)
    .fetch_one(&db)
    .await
    .unwrap();
    let import = Some(json!({
        "mapping": { "student": "ID", "date": "Date", "status": "Remarks" },
        "rows": [
            { "line": 2, "student": number, "date": today.format("%m/%d/%Y").to_string(), "status": "L" },
            { "line": 3, "student": "2099-99999", "date": today.to_string(), "status": "P" },
            { "line": 4, "student": number, "date": today.to_string(), "status": "maybe" },
        ]
    }));
    let (status, result, _) = call!(srv, POST, &format!("{put}/import"), teacher, import);
    assert_eq!(
        (status, result["imported"].as_i64()),
        (200, Some(1)),
        "{result}"
    );
    let lines: Vec<i64> = result["problems"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["line"].as_i64().unwrap())
        .collect();
    assert_eq!(lines, [3, 4]);
    let into_class = Some(json!({
        "mapping": { "student": "ID", "date": "Date", "status": "Remarks" },
        "rows": [{ "line": 2, "student": number, "date": today.to_string(), "status": "E" }]
    }));
    let import_path = format!("{class_put}/import");
    let (status, _, _) = call!(srv, POST, &import_path, subject_teacher, into_class);
    assert_eq!(status, 200);
    let (_, att, _) = call!(srv, GET, &class_day, subject_teacher, None::<Value>);
    assert_eq!(marked(&att), "excused");
    let (_, mapping, _) = call!(srv, GET, "/api/attendance/mapping", teacher, None::<Value>);
    assert_eq!(mapping["mapping"]["status"], "Remarks");
    let (_, att, _) = call!(srv, GET, &day, teacher, None::<Value>);
    let mine = att["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["enrollment_id"] == learner)
        .unwrap()
        .clone();
    assert_eq!(mine["status"], "late");
    let (_, rc, _) = call!(srv, GET, &card, parent, None::<Value>);
    let month = rc["attendance"].as_array().unwrap().last().unwrap().clone();
    assert!(
        month["school_days"].as_i64().unwrap() >= month["present"].as_i64().unwrap()
            && month["late"].as_i64().unwrap() >= 1
    );
}

#[sqlx::test]
async fn document_request_flow(db: PgPool) {
    let app = start(db.clone(), true).await;
    crate::seed::run(&app, PASSWORD.into()).await.unwrap();
    let srv = service!(app);
    let registrar = sign_in!(srv, "liza.mendoza@example.com", PASSWORD);
    let cashier = sign_in!(srv, "jocelyn.ramos@example.com", PASSWORD);
    let teacher = sign_in!(srv, "jose.morales@example.com", PASSWORD);
    let parent = sign_in!(srv, "maricel.delacruz@example.com", PASSWORD);
    let other: String = sqlx::query_scalar(
        "SELECT u.email FROM users u JOIN student_guardians g ON g.user_id = u.id \
         WHERE u.email <> 'maricel.delacruz@example.com' ORDER BY u.id LIMIT 1",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    let other = sign_in!(srv, other, PASSWORD);
    macro_rules! post {
        ($cookie:expr, $path:expr, $body:expr) => {{
            let (status, body, _) = call!(srv, POST, &$path, $cookie, Some($body));
            (status, body)
        }};
    }
    macro_rules! request {
        ($id:expr) => {
            call!(
                srv,
                GET,
                &format!("/api/document-requests/{}", $id),
                registrar,
                None::<Value>
            )
            .1
        };
    }

    // Fees: only the Registrar sets them, and one without a fee is not offered.
    let types = call!(srv, GET, "/api/document-types", registrar, None::<Value>).1;
    let kind = |i: usize| types[i]["id"].as_i64().unwrap();
    let path = format!("/api/document-types/{}", kind(4));
    let off = json!({ "fee_centavos": null, "processing_days": 5 });
    assert_eq!(call!(srv, PUT, &path, cashier, Some(off.clone())).0, 403);
    assert_eq!(call!(srv, PUT, &path, registrar, Some(off)).0, 204);
    let free = json!({ "fee_centavos": 0, "processing_days": 1 });
    let path = format!("/api/document-types/{}", kind(1));
    assert_eq!(call!(srv, PUT, &path, registrar, Some(free)).0, 204);
    let offered = call!(srv, GET, "/api/public/documents", NONE, None::<Value>).1;
    assert_eq!(offered.as_array().unwrap().len(), 5);

    // A family asks for a paid document for its own child only.
    let child = call!(srv, GET, "/api/my/students", parent, None::<Value>).1[0]["id"]
        .as_i64()
        .unwrap();
    let mine = format!("/api/my/students/{child}/document-requests");
    let ask = |i: usize| json!({ "document_type_ids": [kind(i)], "purpose": "Visa application" });
    assert_eq!(post!(other, mine, ask(0)).0, 404);
    assert_eq!(post!(parent, mine, ask(4)).0, 400, "not offered");
    let none = json!({ "document_type_ids": [], "purpose": "Visa application" });
    assert_eq!(post!(parent, mine, none).0, 400);
    let (status, body) = post!(parent, mine, ask(0));
    assert_eq!(status, 201, "{body}");
    let id = body["ids"][0].as_i64().unwrap();
    let path = format!("/api/document-requests/{id}");
    assert_eq!(call!(srv, GET, &path, parent, None::<Value>).0, 200);
    assert_eq!(call!(srv, GET, &path, other, None::<Value>).0, 404);
    assert_eq!(call!(srv, GET, &path, teacher, None::<Value>).0, 404);
    let list = "/api/document-requests?status=open";
    assert_eq!(call!(srv, GET, list, teacher, None::<Value>).0, 403);

    // Nothing can be paid before approval, and a later fee change does not apply.
    let onsite = format!("{path}/onsite");
    assert_eq!(post!(cashier, onsite, json!({})).0, 400);
    let approve = format!("{path}/approve");
    assert_eq!(post!(cashier, approve, json!({})).0, 403);
    assert_eq!(post!(registrar, approve, json!({})).0, 204);
    assert_eq!(post!(registrar, approve, json!({})).0, 400, "only once");
    let raise = json!({ "fee_centavos": 99_900, "processing_days": 10 });
    let type_path = format!("/api/document-types/{}", kind(0));
    assert_eq!(call!(srv, PUT, &type_path, registrar, Some(raise)).0, 204);
    let r = request!(id);
    assert_eq!(
        (&r["status"], &r["fee_centavos"]),
        (&json!("for_payment"), &json!(15_000))
    );

    // Proof of payment: by the family, for the exact fee, one at a time.
    macro_rules! pay {
        ($cookie:expr, $amount:expr) => {{
            let fields = [
                ("method", "qr"),
                ("amount_centavos", $amount),
                ("reference", "GC-9911"),
            ];
            let (content_type, body) = multipart(&fields, Some(b"%PDF-1.4 receipt"));
            let req = test::TestRequest::post()
                .uri(&format!("{path}/payments"))
                .cookie(Cookie::clone($cookie.as_ref().unwrap()))
                .insert_header(("content-type", content_type))
                .set_payload(body)
                .to_request();
            let res = test::call_service(&srv, req).await;
            let status = res.status().as_u16();
            let body: Value = serde_json::from_slice(&test::read_body(res).await).unwrap();
            (status, body)
        }};
    }
    assert_eq!(pay!(other, "15000").0, 404);
    assert_eq!(pay!(parent, "14999").0, 400);
    let (status, payment) = pay!(parent, "15000");
    assert_eq!(status, 201, "{payment}");
    assert_eq!(pay!(parent, "15000").0, 400, "one is already waiting");
    let why = json!({ "reason": "The record is incomplete" });
    assert_eq!(
        post!(registrar, format!("{path}/reject"), why.clone()).0,
        400
    );

    // The Cashier rejects one, then posts the next. The receipt is the family's to see.
    let first = payment["id"].as_i64().unwrap();
    assert_eq!(
        post!(
            cashier,
            format!("/api/payments/{first}/reject"),
            why.clone()
        )
        .0,
        204
    );
    let second = pay!(parent, "15000").1["id"].as_i64().unwrap();
    let pending = call!(
        srv,
        GET,
        "/api/billing/payments?status=pending",
        cashier,
        None::<Value>
    )
    .1;
    assert!(
        pending["rows"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["id"] == second
                && p["document_request_id"] == id
                && p["document"] == "Form 137 (SF10)")
    );
    let (status, posted) = post!(cashier, format!("/api/payments/{second}/post"), json!({}));
    assert_eq!(status, 200, "{posted}");
    assert_eq!(post!(cashier, onsite, json!({})).0, 400, "already paid");
    for path in [
        format!("/api/payments/{second}"),
        format!("/api/payments/{second}/file"),
    ] {
        assert_eq!(call!(srv, GET, &path, parent, None::<Value>).0, 200);
        assert_eq!(call!(srv, GET, &path, other, None::<Value>).0, 404);
    }
    let r = request!(id);
    assert_eq!(
        (&r["status"], &r["paid"]),
        (&json!("processing"), &json!(true))
    );
    assert!(r["ready_on"].is_string());

    // Steps cannot be skipped, and a paid request cannot be rejected.
    let step = format!("{path}/status");
    assert_eq!(
        post!(registrar, step, json!({ "status": "released" })).0,
        400
    );
    assert_eq!(
        post!(registrar, format!("{path}/reject"), why.clone()).0,
        400
    );
    assert_eq!(post!(registrar, step, json!({ "status": "ready" })).0, 204);
    let news = call!(srv, GET, "/api/notifications", parent, None::<Value>).1;
    assert!(news.to_string().contains("Document ready for release"));
    assert_eq!(
        post!(registrar, step, json!({ "status": "released" })).0,
        204
    );
    assert!(request!(id)["released_at"].is_string());

    // A free document skips payment.
    let free = post!(parent, mine, ask(1)).1["ids"][0].as_i64().unwrap();
    let approve = format!("/api/document-requests/{free}/approve");
    assert_eq!(post!(registrar, approve, json!({})).0, 204);
    assert_eq!(request!(free)["status"], "processing");

    // A graduate, from the public form.
    let (student, number, born): (i64, String, chrono::NaiveDate) = sqlx::query_as(
        "SELECT id, student_number, birthdate FROM students WHERE student_number IS NOT NULL ORDER BY birthdate, id LIMIT 1",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    let form = |consent: bool| {
        json!({ "document_type_ids": [kind(5), kind(0), kind(5)], "purpose": "Employment", "full_name": "Paolo Villanueva",
            "student_number": number, "birthdate": born, "email": "paolo@example.com",
            "phone": "0917 555 0199", "consent": consent })
    };
    let public = "/api/public/document-requests".to_owned();
    assert_eq!(post!(NONE, public, form(false)).0, 400);
    let (status, body) = post!(NONE, public, form(true));
    assert_eq!(status, 201, "{body}");
    // One request for each document, and the one asked for twice counts once.
    let references = body["references"].as_array().unwrap();
    assert_eq!(references.len(), 2, "{body}");
    let reference = references[1].as_str().unwrap().to_owned();
    let found = call!(
        srv,
        GET,
        &format!("/api/document-requests?q={reference}"),
        registrar,
        None::<Value>
    )
    .1;
    assert_eq!(found["total"], 1);
    let id = found["rows"][0]["id"].as_i64().unwrap();
    let path = format!("/api/document-requests/{id}");
    assert_eq!(request!(id)["candidates"][0]["id"], student);
    // The Cashier takes the payment but does not match records.
    assert_eq!(
        call!(srv, GET, &path, cashier, None::<Value>).1["candidates"],
        json!([])
    );
    let approve = format!("{path}/approve");
    assert_eq!(post!(registrar, approve, json!({})).0, 400, "needs a match");
    assert_eq!(
        post!(registrar, approve, json!({ "student_id": child })).0,
        400,
        "only a matching record"
    );
    assert_eq!(
        post!(registrar, approve, json!({ "student_id": student })).0,
        204
    );
    let step = format!("{path}/status");
    for status in ["processing", "ready"] {
        assert_eq!(post!(registrar, step, json!({ "status": status })).0, 204);
    }
    // Paid when claimed: no release before the fee.
    assert_eq!(
        post!(registrar, step, json!({ "status": "released" })).0,
        400
    );
    let onsite = format!("{path}/onsite");
    assert_eq!(post!(registrar, onsite, json!({})).0, 403);
    let (status, receipt) = post!(cashier, onsite, json!({}));
    assert_eq!(status, 201, "{receipt}");
    assert_eq!(
        receipt["receipt_number"].as_i64().unwrap(),
        posted["receipt_number"].as_i64().unwrap() + 1,
        "one receipt series"
    );
    assert_eq!(
        post!(registrar, step, json!({ "status": "released" })).0,
        204
    );

    // It never appears in the student's own account.
    let family = sqlx::query_scalar::<_, String>(
        "SELECT u.email FROM users u JOIN student_guardians g ON g.user_id = u.id WHERE g.student_id = $1",
    )
    .bind(student)
    .fetch_one(&db)
    .await
    .unwrap();
    let family = sign_in!(srv, family, PASSWORD);
    assert_eq!(call!(srv, GET, &path, family, None::<Value>).0, 404);
    let payment = format!("/api/payments/{}", receipt["id"]);
    assert_eq!(call!(srv, GET, &payment, family, None::<Value>).0, 404);

    // The public form is limited per address: two used above, three left.
    for _ in 0..3 {
        post!(NONE, public, form(false));
    }
    assert_eq!(post!(NONE, public, form(true)).0, 429);
}

/// Two cashiers record the same fee at once: one receipt, not two.
#[sqlx::test]
async fn document_fee_is_paid_once(db: PgPool) {
    let app = start(db.clone(), true).await;
    crate::seed::run(&app, PASSWORD.into()).await.unwrap();
    let id: i64 =
        sqlx::query_scalar("SELECT id FROM document_requests WHERE status = 'for_payment'")
            .fetch_one(&db)
            .await
            .unwrap();
    let cashier = crate::repositories::users::by_email(&db, "jocelyn.ramos@example.com")
        .await
        .unwrap()
        .unwrap();
    let pay = || services::documents::record_cash(&app, &cashier, id, "");
    let (a, b) = futures_util::join!(pay(), pay());
    assert!(a.is_ok() != b.is_ok(), "{a:?} {b:?}");
}

/// The school can let the Registrar edit subjects, rooms and schedules, and nothing else of setup.
#[sqlx::test]
async fn registrar_can_be_given_schedules(db: PgPool) {
    let app = start(db, true).await;
    let srv = service!(app);
    let root = sign_in!(srv, "root@example.test", PASSWORD);
    let owner = invite!(srv, root, "owner@example.test", "owner");
    let registrar = invite!(srv, root, "registrar@example.test", "registrar");
    let room = |name: &str| Some(json!({ "name": name }));
    let subject = Some(json!({ "grade_level_id": 7, "code": "SCI7", "name": "Science 7" }));
    let year = Some(
        json!({ "name": "2031-2032", "starts_on": "2031-06-01", "ends_on": "2032-03-31", "downpayment_centavos": 0 }),
    );
    let switch = |on: bool| Some(json!({ "on": on }));
    assert_eq!(
        call!(srv, POST, "/api/setup/rooms", registrar, room("Room 1")).0,
        403
    );
    assert_eq!(
        call!(
            srv,
            PUT,
            "/api/settings/registrar-schedules",
            registrar,
            switch(true)
        )
        .0,
        403
    );
    assert_eq!(
        call!(
            srv,
            PUT,
            "/api/settings/registrar-schedules",
            owner,
            switch(true)
        )
        .0,
        204
    );
    assert_eq!(
        call!(srv, GET, "/api/settings/status", owner, None::<Value>).1["registrar_schedules"],
        true
    );
    let (status, made, _) = call!(srv, POST, "/api/setup/rooms", registrar, room("Room 1"));
    assert_eq!(status, 201, "{made}");
    assert_eq!(
        call!(srv, POST, "/api/setup/subjects", registrar, subject).0,
        201
    );
    let gone = format!("/api/setup/rooms/{}", made["id"]);
    assert_eq!(call!(srv, DELETE, &gone, registrar, None::<Value>).0, 204);
    assert_eq!(
        call!(srv, POST, "/api/setup/school-years", registrar, year).0,
        403,
        "the rest of setup stays with Admin"
    );
    assert_eq!(
        call!(
            srv,
            PUT,
            "/api/settings/registrar-schedules",
            owner,
            switch(false)
        )
        .0,
        204
    );
    assert_eq!(
        call!(srv, POST, "/api/setup/rooms", registrar, room("Room 2")).0,
        403
    );
}

/// Without Cloudinary, even in production, private files are kept in the database.
#[sqlx::test]
async fn files_without_cloudinary(db: PgPool) {
    let app = start(db, false).await;
    let pdf = b"%PDF-1.4\n1 0 obj\n<<>>\nendobj\n%%EOF\n".to_vec();
    let id = crate::services::storage::put(&app, pdf.clone(), &["application/pdf"])
        .await
        .unwrap();
    let file = crate::services::storage::get(&app, id).await.unwrap();
    assert_eq!(file.content_type, "application/pdf");
    assert_eq!(file.bytes, pdf);
}

/// Without Cloudinary, even in production, the logo and campus photos are kept in the
/// database; the owner orders and removes the photos.
#[sqlx::test]
async fn campus_photos_without_cloudinary(db: PgPool) {
    let app = start(db.clone(), false).await;
    let srv = service!(app);
    let root = sign_in!(srv, "root@example.test", PASSWORD);
    let owner = invite!(srv, root, "owner@example.test", "owner");
    let registrar = invite!(srv, root, "registrar@example.test", "registrar");
    let png = |n: u8| {
        [
            &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A][..],
            &[n; 32],
        ]
        .concat()
    };
    macro_rules! send {
        ($who:expr, $kind:expr, $bytes:expr) => {{
            let boundary = "XBOUNDARYX";
            let mut body = format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"f\"\r\nContent-Type: image/png\r\n\r\n"
            )
            .into_bytes();
            body.extend_from_slice($bytes);
            body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
            let mut req = test::TestRequest::post()
                .uri(&format!("/api/settings/{}", $kind))
                .insert_header(("content-type", format!("multipart/form-data; boundary={boundary}")))
                .set_payload(body);
            if let Some(c) = &$who {
                req = req.cookie(Cookie::clone(c));
            }
            let res = test::call_service(&srv, req.to_request()).await;
            let status = res.status().as_u16();
            let body: Value = serde_json::from_slice(&test::read_body(res).await).unwrap_or(Value::Null);
            (status, body)
        }};
    }
    assert_eq!(send!(registrar, "cover", &png(9)).0, 403);
    let mut urls = Vec::new();
    for n in 1..=3 {
        let (status, body) = send!(owner, "cover", &png(n));
        assert_eq!(status, 200, "{body}");
        urls.push(body["url"].as_str().unwrap().to_string());
    }
    assert!(urls[0].starts_with("/api/public/images/"));
    // Anyone may see them, as on the front page.
    let res = test::call_service(&srv, test::TestRequest::get().uri(&urls[1]).to_request()).await;
    assert_eq!(res.status().as_u16(), 200);
    assert_eq!(res.headers().get("content-type").unwrap(), "image/png");
    assert_eq!(test::read_body(res).await.to_vec(), png(2));
    let (_, public, _) = call!(srv, GET, "/api/public/settings", NONE, None::<Value>);
    assert_eq!(public["cover_urls"], json!(urls));

    let order = json!({ "urls": [&urls[2], &urls[0], &urls[1]] });
    assert_eq!(
        call!(
            srv,
            PUT,
            "/api/settings/cover/order",
            registrar,
            Some(order.clone())
        )
        .0,
        403
    );
    assert_eq!(
        call!(
            srv,
            PUT,
            "/api/settings/cover/order",
            owner,
            Some(order.clone())
        )
        .0,
        204
    );
    let (_, public, _) = call!(srv, GET, "/api/public/settings", NONE, None::<Value>);
    assert_eq!(public["cover_urls"], order["urls"]);
    // Only the photos there are, each once.
    let wrong = json!({ "urls": [&urls[0], &urls[0], &urls[1]] });
    assert_eq!(
        call!(srv, PUT, "/api/settings/cover/order", owner, Some(wrong)).0,
        400
    );
    let short = json!({ "urls": [&urls[0], &urls[1]] });
    assert_eq!(
        call!(srv, PUT, "/api/settings/cover/order", owner, Some(short)).0,
        400
    );

    // A removed photo is deleted from the database.
    let remove = format!("/api/settings/cover?url={}", urls[0].replace('/', "%2F"));
    assert_eq!(call!(srv, DELETE, &remove, owner, None::<Value>).0, 204);
    let gone = test::call_service(&srv, test::TestRequest::get().uri(&urls[0]).to_request()).await;
    assert_eq!(gone.status().as_u16(), 404);

    // A new logo replaces the old one, which is deleted.
    let (status, first) = send!(owner, "logo", &png(7));
    assert_eq!(status, 200, "{first}");
    assert_eq!(send!(owner, "logo", &png(8)).0, 200);
    let old = first["logo_url"].as_str().unwrap();
    let gone = test::call_service(&srv, test::TestRequest::get().uri(old).to_request()).await;
    assert_eq!(gone.status().as_u16(), 404);
    let kept: i64 = sqlx::query_scalar("SELECT count(*) FROM public_images")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(kept, 3);
}

/// A new work schedule starts on a date; the days before keep the old one.
#[sqlx::test]
async fn schedule_history(db: PgPool) {
    let app = start(db.clone(), true).await;
    crate::seed::run(&app, PASSWORD.into()).await.unwrap();
    let srv = service!(app);
    let hr = sign_in!(srv, "arnel.pascual@example.com", PASSWORD);
    let (_, list, _) = call!(srv, GET, "/api/hr/employees", hr, None::<Value>);
    let e = list["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["email"] == "jose.morales@example.com")
        .unwrap()
        .clone();
    let id = e["id"].as_i64().unwrap();
    let old_start = e["shifts"][0]["starts_at"].as_str().unwrap().to_string();
    assert_ne!(old_start, "10:00:00");
    let today = crate::services::billing::today();
    let from = today - chrono::Duration::days(10);
    let body = |from: chrono::NaiveDate, start: &str| {
        let mut b =
            json!({ "schedule_from": from, "break_starts_at": null, "break_ends_at": null });
        for k in [
            "employee_number",
            "position",
            "department",
            "employment_type",
            "pay_basis",
            "rate_centavos",
            "allowance_centavos",
            "rice_centavos",
            "clothing_centavos",
            "laundry_centavos",
            "medical_centavos",
            "sss_number",
            "philhealth_number",
            "pagibig_number",
            "tin",
            "bank_account",
            "hired_on",
            "separated_on",
        ] {
            b[k] = e[k].clone();
        }
        b["shifts"] = json!(
            (1..=7)
                .map(|day| json!({ "day": day, "starts_at": start, "ends_at": "19:00" }))
                .collect::<Vec<_>>()
        );
        Some(b)
    };
    let url = format!("/api/hr/employees/{id}");
    let (status, err, _) = call!(srv, PUT, &url, hr, body(from, "10:00"));
    assert_eq!(status, 204, "{err}");
    let range = format!(
        "/api/hr/employees/{id}/time-record?from={}&to={}",
        today - chrono::Duration::days(24),
        today - chrono::Duration::days(1)
    );
    let (_, record, _) = call!(srv, GET, &range, hr, None::<Value>);
    let starts: Vec<(String, String)> = record["days"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|d| !d["starts_at"].is_null())
        .map(|d| {
            (
                d["day"].as_str().unwrap().to_string(),
                d["starts_at"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    let (before, after): (Vec<_>, Vec<_>) = starts
        .iter()
        .partition(|(day, _)| day.as_str() < from.to_string().as_str());
    assert!(!before.is_empty() && !after.is_empty(), "{starts:?}");
    assert!(before.iter().all(|(_, s)| *s == old_start), "{before:?}");
    assert!(after.iter().all(|(_, s)| s == "10:00:00"), "{after:?}");
    let (_, list, _) = call!(srv, GET, "/api/hr/employees", hr, None::<Value>);
    let saved = list["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == id)
        .unwrap()
        .clone();
    assert_eq!(saved["schedules"].as_array().unwrap().len(), 2);
    // Correcting from the hiring date replaces every schedule.
    let hired: chrono::NaiveDate = serde_json::from_value(e["hired_on"].clone()).unwrap();
    assert_eq!(call!(srv, PUT, &url, hr, body(hired, "09:00")).0, 204);
    let (_, list, _) = call!(srv, GET, "/api/hr/employees", hr, None::<Value>);
    let saved = list["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == id)
        .unwrap()
        .clone();
    assert_eq!(saved["schedules"].as_array().unwrap().len(), 1);
    assert_eq!(saved["shifts"][0]["starts_at"], "09:00:00");
}

/// Year-end figures for Form 2316 and the alphalist, from approved payrolls only.
#[sqlx::test]
async fn year_end_tax(db: PgPool) {
    let app = start(db.clone(), true).await;
    crate::seed::run(&app, PASSWORD.into()).await.unwrap();
    crate::seed::add_more(&app).await.unwrap();
    let srv = service!(app);
    let hr = sign_in!(srv, "arnel.pascual@example.com", PASSWORD);
    let teacher = sign_in!(srv, "jose.morales@example.com", PASSWORD);
    let year: i32 = sqlx::query_scalar(
        "SELECT extract(year FROM max(ends_on))::int FROM payroll_runs WHERE status IN ('approved', 'released')",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    let paid: i64 = sqlx::query_scalar(
        "SELECT count(DISTINCT p.employee_id) FROM payslips p JOIN payroll_runs r ON r.id = p.run_id \
         WHERE r.status IN ('approved', 'released') AND extract(year FROM r.ends_on) = $1",
    )
    .bind(year)
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(
        call!(
            srv,
            GET,
            &format!("/api/payroll/year-end?year={year}"),
            teacher,
            None::<Value>
        )
        .0,
        403
    );
    let (status, data, _) = call!(
        srv,
        GET,
        &format!("/api/payroll/year-end?year={year}"),
        hr,
        None::<Value>
    );
    assert_eq!(status, 200, "{data}");
    let rows = data["rows"].as_array().unwrap();
    assert!(
        paid > 0 && rows.len() as i64 == paid,
        "{paid} {}",
        rows.len()
    );
    for r in rows {
        let n = |k: &str| r[k].as_i64().unwrap();
        assert_eq!(
            n("non_taxable"),
            n("benefits_exempt") + n("allowances") + n("contributions")
        );
        assert_eq!(n("taxable"), (n("gross") - n("non_taxable")).max(0));
        assert_eq!(
            n("tax_due"),
            crate::services::year_end::annual_tax(n("taxable"))
        );
        assert_eq!(n("difference"), n("tax_due") - n("withheld"));
    }
    // The employee sees their own figures, and nobody else's.
    let own: i64 = sqlx::query_scalar("SELECT e.id FROM employees e JOIN users u ON u.id = e.user_id WHERE u.email = 'jose.morales@example.com'")
        .fetch_one(&db)
        .await
        .unwrap();
    let other = rows
        .iter()
        .map(|r| r["employee_id"].as_i64().unwrap())
        .find(|id| *id != own)
        .unwrap();
    let (status, mine, _) = call!(
        srv,
        GET,
        &format!("/api/payroll/year-end/{own}?year={year}"),
        teacher,
        None::<Value>
    );
    assert_eq!(
        (status, mine["rows"].as_array().unwrap().len()),
        (200, 1),
        "{mine}"
    );
    assert_eq!(
        call!(
            srv,
            GET,
            &format!("/api/payroll/year-end/{other}?year={year}"),
            teacher,
            None::<Value>
        )
        .0,
        404
    );
    assert_eq!(
        call!(
            srv,
            GET,
            &format!("/api/payroll/year-end/alphalist.csv?year={year}"),
            hr,
            None::<Value>
        )
        .0,
        200
    );
    assert_eq!(
        call!(
            srv,
            GET,
            &format!("/api/payroll/year-end/alphalist.csv?year={year}"),
            teacher,
            None::<Value>
        )
        .0,
        403
    );
    assert_eq!(
        call!(
            srv,
            GET,
            "/api/payroll/year-end?year=1999",
            hr,
            None::<Value>
        )
        .0,
        400
    );
}

/// A class record kept one column per activity: the server adds up the totals itself.
#[sqlx::test]
async fn class_record_by_activity(db: PgPool) {
    let app = start(db.clone(), true).await;
    crate::seed::run(&app, PASSWORD.into()).await.unwrap();
    let srv = service!(app);
    let teacher = sign_in!(srv, "jose.morales@example.com", PASSWORD);
    let offering: i64 = sqlx::query_scalar(
        "SELECT o.id FROM class_offerings o JOIN subjects s ON s.id = o.subject_id JOIN sections c ON c.id = o.section_id \
         JOIN school_years y ON y.id = c.school_year_id JOIN users u ON u.id = o.teacher_id \
         WHERE y.is_current AND s.code = 'FIL7' AND u.email = 'jose.morales@example.com' ORDER BY o.id LIMIT 1",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    let sheet = format!("/api/grade-sheets/{offering}/4");
    let (_, view, _) = call!(srv, GET, &sheet, teacher, None::<Value>);
    let (a, b) = (
        view["rows"][0]["enrollment_id"].clone(),
        view["rows"][1]["enrollment_id"].clone(),
    );
    let body = |quiz: i64, component: &str| {
        Some(json!({
            // The totals sent are ignored where there are activities.
            "ww_max": 1, "pt_max": 1, "qa_max": 50,
            "entries": [{ "enrollment_id": a, "ww": 1, "pt": 1, "qa": 40 }, { "enrollment_id": b, "ww": null, "pt": null, "qa": null }],
            "activities": [
                { "component": "ww", "title": "Quiz 1", "max_score": 20, "scores": [{ "enrollment_id": a, "score": quiz }] },
                { "component": "ww", "title": "Quiz 2", "max_score": 30, "scores": [{ "enrollment_id": a, "score": 25 }, { "enrollment_id": b, "score": 12 }] },
                { "component": component, "title": "Task 1", "max_score": 50, "scores": [{ "enrollment_id": a, "score": 44 }] },
            ],
        }))
    };
    let (status, err, _) = call!(srv, PUT, &sheet, teacher, body(21, "pt"));
    assert!(
        status == 400 && err["error"].as_str().unwrap().contains("Quiz 1"),
        "{status} {err}"
    );
    assert_eq!(call!(srv, PUT, &sheet, teacher, body(18, "qa")).0, 400);
    let (status, view, _) = call!(srv, PUT, &sheet, teacher, body(18, "pt"));
    assert_eq!(status, 200, "{view}");
    assert_eq!(
        (&view["sheet"]["ww_max"], &view["sheet"]["pt_max"]),
        (&json!(50), &json!(50))
    );
    let row = |id: &Value| {
        view["rows"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["enrollment_id"] == *id)
            .unwrap()
            .clone()
    };
    // 43 of 50, 44 of 50 and 40 of 50 at 30, 50 and 20 percent is 85.80, a 91.
    let first = row(&a);
    assert_eq!(
        (&first["ww"], &first["pt"], &first["grade"]),
        (&json!(43), &json!(44), &json!(91))
    );
    // The second learner has a quiz but no task yet: a written works total, nothing else.
    let second = row(&b);
    assert_eq!(
        (&second["ww"], &second["pt"], &second["grade"]),
        (&json!(12), &Value::Null, &Value::Null)
    );
    let titles: Vec<&str> = view["activities"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["title"].as_str().unwrap())
        .collect();
    assert_eq!(titles, ["Quiz 1", "Quiz 2", "Task 1"]);
}

/// Lists split into pages sort on the server, by named columns only.
#[sqlx::test]
async fn paged_lists_sort_by_heading(db: PgPool) {
    let app = start(db.clone(), true).await;
    crate::seed::run(&app, PASSWORD.into()).await.unwrap();
    let srv = service!(app);
    let admin = sign_in!(srv, "teresita.lacson@example.com", PASSWORD);
    let names = |v: &Value| -> Vec<String> {
        v["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|u| u["full_name"].as_str().unwrap().to_lowercase())
            .collect()
    };
    let up = names(&call!(srv, GET, "/api/users?sort=name", admin, None::<Value>).1);
    let down = names(&call!(srv, GET, "/api/users?sort=-name", admin, None::<Value>).1);
    assert!(up.len() > 3 && up.is_sorted(), "{up:?}");
    assert!(down.iter().rev().is_sorted(), "{down:?}");
    assert!(down[0] > up[0]);
    // Anything else is the usual order, never part of the query.
    let (status, odd, _) = call!(
        srv,
        GET,
        "/api/users?sort=-name%3B%20DROP%20TABLE%20users",
        admin,
        None::<Value>
    );
    assert_eq!((status, names(&odd)), (200, up.clone()));
    for path in [
        "/api/enrollments?sort=-student",
        "/api/billing/statements?sort=-balance",
        "/api/billing/payments?sort=amount",
        "/api/document-requests?sort=-student",
        "/api/audit-logs?area=changes&sort=who",
        "/api/hr/leave?sort=length",
        "/api/tickets?sort=-priority",
        "/api/library?sort=title",
    ] {
        assert_eq!(call!(srv, GET, path, admin, None::<Value>).0, 200, "{path}");
    }
}

/// The Registrar types in school years from before the system; they come with Form 137.
#[sqlx::test]
async fn earlier_school_years_on_form_137(db: PgPool) {
    let app = start(db.clone(), true).await;
    crate::seed::run(&app, PASSWORD.into()).await.unwrap();
    let srv = service!(app);
    let registrar = sign_in!(srv, "liza.mendoza@example.com", PASSWORD);
    let cashier = sign_in!(srv, "jocelyn.ramos@example.com", PASSWORD);
    let student: i64 = sqlx::query_scalar(
        "SELECT e.student_id FROM enrollments e JOIN school_years y ON y.id = e.school_year_id AND y.is_current \
         WHERE e.status = 'enrolled' AND e.grade_level_id = 7 ORDER BY e.id LIMIT 1",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    let path = format!("/api/students/{student}/prior-records");
    let record = |average: f64, grade: f64| {
        Some(json!({
            "school_name": "Malanday Elementary School", "deped_school_id": "100123", "school_year": "2025-2026",
            "grade_level_id": 6, "general_average": average, "remarks": "Promoted",
            "subjects": [{ "subject_name": "Filipino", "final_grade": grade }, { "subject_name": "English", "final_grade": 88 }],
        }))
    };
    assert_eq!(call!(srv, POST, &path, cashier, record(90.0, 91.0)).0, 403);
    assert_eq!(
        call!(srv, POST, &path, registrar, record(90.0, 101.0)).0,
        400
    );
    assert_eq!(
        call!(
            srv,
            POST,
            "/api/students/999999/prior-records",
            registrar,
            record(90.0, 91.0)
        )
        .0,
        404
    );
    let (status, made, _) = call!(srv, POST, &path, registrar, record(90.0, 91.0));
    assert_eq!(status, 201, "{made}");
    let one = format!("/api/prior-records/{}", made["id"]);
    assert_eq!(call!(srv, PUT, &one, registrar, record(89.5, 92.0)).0, 204);
    let records = call!(
        srv,
        GET,
        &format!("/api/students/{student}/records"),
        registrar,
        None::<Value>
    )
    .1;
    let prior = &records["prior"][0];
    assert_eq!(
        (&prior["grade_level"], &prior["general_average"]),
        (&json!("Grade 6"), &json!(89.5))
    );
    assert_eq!(
        prior["subjects"],
        json!([{ "subject_name": "Filipino", "final_grade": 92.0 }, { "subject_name": "English", "final_grade": 88.0 }])
    );
    assert_eq!(call!(srv, DELETE, &one, registrar, None::<Value>).0, 204);
    assert_eq!(
        call!(srv, GET, &path, registrar, None::<Value>).1,
        json!([])
    );
}

/// Two cashiers take the full balance at once: one receipt, not two.
#[sqlx::test]
async fn balance_is_paid_once(db: PgPool) {
    let app = start(db.clone(), true).await;
    crate::seed::run(&app, PASSWORD.into()).await.unwrap();
    let cashier = crate::repositories::users::by_email(&db, "jocelyn.ramos@example.com")
        .await
        .unwrap()
        .unwrap();
    // The balances on the family home page are loaded together, and have to match each statement.
    let students: Vec<i64> = sqlx::query_scalar("SELECT id FROM students")
        .fetch_all(&db)
        .await
        .unwrap();
    let balances = services::billing::balances(&app, &students).await.unwrap();
    assert!(balances.len() > 100, "{}", balances.len());
    for (id, (balance, past_due)) in balances {
        let s = services::billing::statement(&app, id).await.unwrap();
        assert_eq!(
            (balance, past_due),
            (s.balance_centavos, s.past_due_centavos),
            "enrollment {id}"
        );
    }

    let ids: Vec<i64> =
        sqlx::query_scalar("SELECT id FROM enrollments WHERE status = 'enrolled' ORDER BY id")
            .fetch_all(&db)
            .await
            .unwrap();
    let mut tried = 0;
    for id in ids {
        let balance = services::billing::statement(&app, id)
            .await
            .unwrap()
            .balance_centavos;
        if balance <= 0 {
            continue;
        }
        let pay = || {
            let cash = crate::dto::billing::Onsite {
                amount_centavos: balance,
                reference: String::new(),
            };
            services::billing::record_onsite(&app, &cashier, id, cash)
        };
        let (a, b) = futures_util::join!(pay(), pay());
        assert!(a.is_ok() != b.is_ok(), "{a:?} {b:?}");
        tried += 1;
        if tried == 10 {
            break;
        }
    }
    assert_eq!(tried, 10);
}

#[sqlx::test]
async fn time_record_flow(db: PgPool) {
    // Development mode keeps photos in the database instead of Cloudinary.
    let app = start(db.clone(), true).await;
    let srv = service!(app);
    let root = sign_in!(srv, "root@example.test", PASSWORD);
    let owner = invite!(srv, root, "owner@example.test", "owner");
    let hr = invite!(srv, root, "hr@example.test", "hr");
    let admin = invite!(srv, root, "admin@example.test", "admin");
    let teacher = invite!(srv, root, "teacher@example.test", "faculty");
    let other = invite!(srv, root, "other@example.test", "faculty");
    let student = invite!(srv, root, "student@example.test", "student");
    let none = || None::<Value>;
    macro_rules! user_id {
        ($cookie:expr) => {
            call!(srv, GET, "/api/auth/me", $cookie, none()).1["id"]
                .as_i64()
                .unwrap()
        };
    }
    macro_rules! clock {
        ($cookie:expr, $action:expr, $photo:expr) => {{
            let (content_type, body) = multipart(&[("action", $action)], $photo);
            let req = test::TestRequest::post()
                .uri("/api/my/time-clock")
                .cookie(Cookie::clone($cookie.as_ref().unwrap()))
                .insert_header(("content-type", content_type))
                .set_payload(body)
                .to_request();
            test::call_service(&srv, req).await.status().as_u16()
        }};
    }
    const PHOTO: Option<&[u8]> = Some(&[0xFF, 0xD8, 0xFF, 0xE0, 1, 2]);

    // Pay details are for HR and the Owner only, and nobody handles their own.
    let today = services::billing::today();
    let week = |d: u64| today - chrono::Days::new(d);
    let employee = |user: i64, number: &str| {
        json!({ "user_id": user, "employee_number": number, "position": "Teacher", "department": "Academics",
            "employment_type": "full_time", "pay_basis": "monthly", "rate_centavos": 2_900_000,
            "allowance_centavos": 0, "sss_number": "", "philhealth_number": "", "pagibig_number": "", "tin": "",
            "bank_account": "", "hired_on": week(60), "separated_on": null, "break_starts_at": "12:00",
            "break_ends_at": "13:00", "shifts": (1..=7).map(|day| json!({ "day": day, "starts_at": "08:00",
            "ends_at": "17:00" })).collect::<Vec<_>>() })
    };
    let employees = "/api/hr/employees";
    assert_eq!(call!(srv, GET, employees, admin, none()).0, 403);
    assert_eq!(call!(srv, GET, employees, teacher, none()).0, 403);
    assert_eq!(call!(srv, GET, employees, root, none()).0, 403);
    assert_eq!(clock!(teacher, "in", PHOTO), 400, "no employee record yet");
    let (status, body, _) = call!(
        srv,
        POST,
        employees,
        hr,
        Some(employee(user_id!(teacher), "EMP-1"))
    );
    assert_eq!(status, 201, "{body}");
    let id = body["id"].as_i64().unwrap();
    for (who, number, status) in [
        (user_id!(teacher), "EMP-2", 400),
        (user_id!(student), "EMP-2", 400),
        (user_id!(other), "EMP-1", 409),
        (user_id!(hr), "EMP-2", 403),
    ] {
        let body = Some(employee(who, number));
        assert_eq!(
            call!(srv, POST, employees, hr, body).0,
            status,
            "{who} {number}"
        );
    }
    let hr_record = call!(
        srv,
        POST,
        employees,
        owner,
        Some(employee(user_id!(hr), "EMP-2"))
    )
    .1;
    let hr_record = hr_record["id"].as_i64().unwrap();
    let path = format!("/api/hr/employees/{hr_record}");
    let raise = employee(0, "EMP-2");
    assert_eq!(
        call!(srv, PUT, &path, hr, Some(raise.clone())).0,
        403,
        "own pay"
    );
    let mut bad = raise;
    bad["break_ends_at"] = Value::Null;
    assert_eq!(call!(srv, PUT, &path, owner, Some(bad)).0, 400);

    // Clocking needs a photo and goes in, then out.
    assert_eq!(clock!(teacher, "out", PHOTO), 400);
    assert_eq!(clock!(teacher, "in", None), 400);
    assert_eq!(clock!(teacher, "in", Some(b"%PDF-1.4")), 400);
    assert_eq!(clock!(teacher, "in", PHOTO), 204);
    assert_eq!(clock!(teacher, "in", PHOTO), 400);
    // A second must pass between the two, so move the time in back.
    sqlx::query("UPDATE time_entries SET time_in = '00:00'")
        .execute(&db)
        .await
        .unwrap();
    assert_eq!(clock!(teacher, "out", PHOTO), 204);
    let mine = format!("/api/my/time-record?from={}&to={today}", week(10));
    let (_, record, _) = call!(srv, GET, &mine, teacher, none());
    let record = &record["record"];
    assert_eq!(
        (&record["totals"]["present"], &record["totals"]["absent"]),
        (&json!(1), &json!(10.0))
    );
    assert!(record.get("rate_centavos").is_none());
    let entry = &record["days"][10]["entries"][0];
    assert_eq!(
        (&entry["has_in_photo"], &entry["has_out_photo"]),
        (&json!(true), &json!(true))
    );
    let entry = entry["id"].as_i64().unwrap();
    let photo = format!("/api/time-entries/{entry}/photo/in");
    for (who, status) in [(&teacher, 200), (&hr, 200), (&other, 404), (&admin, 404)] {
        assert_eq!(call!(srv, GET, &photo, *who, none()).0, status);
    }

    // HR adds a missed day with a reason. The employee is told.
    let add = format!("/api/hr/employees/{id}/time-entries");
    let hours = |day: chrono::NaiveDate, time_in: &str, time_out: &str| {
        Some(
            json!({ "day": day, "time_in": time_in, "time_out": time_out, "reason": "Phone camera was broken" }),
        )
    };
    assert_eq!(
        call!(srv, POST, &add, teacher, hours(week(3), "08:15", "16:00")).0,
        403
    );
    assert_eq!(
        call!(srv, POST, &add, hr, hours(week(3), "08:15", "16:00")).0,
        204
    );
    assert_eq!(
        call!(srv, POST, &add, hr, hours(week(3), "15:00", "18:00")).0,
        400,
        "overlap"
    );
    assert_eq!(
        call!(srv, POST, &add, hr, hours(week(3), "17:00", "16:30")).0,
        400
    );
    assert_eq!(
        call!(
            srv,
            POST,
            &add,
            hr,
            hours(today + chrono::Days::new(1), "08:00", "09:00")
        )
        .0,
        400
    );
    assert_eq!(
        call!(srv, POST, &add, hr, hours(week(61), "08:00", "09:00")).0,
        400,
        "before hiring"
    );
    let own = format!("/api/hr/employees/{hr_record}/time-entries");
    assert_eq!(
        call!(srv, POST, &own, hr, hours(week(3), "08:00", "17:00")).0,
        403,
        "own hours"
    );
    let news = call!(srv, GET, "/api/notifications", teacher, none()).1;
    assert!(news.to_string().contains("Phone camera was broken"));
    let all = format!("/api/hr/attendance?from={}&to={}", week(5), week(1));
    let totals = |rows: &Value| {
        rows.as_array()
            .unwrap()
            .iter()
            .find(|r| r["employee_id"] == id)
            .unwrap()["totals"]
            .clone()
    };
    assert_eq!(
        totals(&call!(srv, GET, &all, hr, none()).1),
        json!({ "present": 1, "absent": 4.0, "leave": 0.0, "unpaid_leave": 0.0, "incomplete": 0, "late": 15, "undertime": 60, "overtime": 0, "overtime_approved": 0 })
    );

    // A holiday excuses everyone, and a voided entry no longer counts.
    let holiday = Some(json!({ "day": week(4), "name": "Founders Day" }));
    assert_eq!(call!(srv, POST, "/api/holidays", hr, holiday).0, 204);
    let record = format!(
        "/api/hr/employees/{id}/time-record?from={}&to={}",
        week(3),
        week(3)
    );
    let record = call!(srv, GET, &record, hr, none()).1;
    let manual = record["days"][0]["entries"][0]["id"].as_i64().unwrap();
    let path = format!("/api/hr/time-entries/{manual}");
    let fix = |void: bool, reason: &str| {
        Some(json!({ "time_in": "08:00", "time_out": "17:00", "void": void, "reason": reason }))
    };
    assert_eq!(
        call!(srv, PUT, &path, hr, fix(false, "")).0,
        400,
        "reason needed"
    );
    assert_eq!(
        call!(srv, PUT, &path, hr, fix(false, "Guard logbook says 8:00")).0,
        204
    );
    assert_eq!(totals(&call!(srv, GET, &all, hr, none()).1)["late"], 0);
    assert_eq!(
        call!(
            srv,
            PUT,
            &path,
            hr,
            fix(true, "Recorded for the wrong person")
        )
        .0,
        204
    );
    // Removing works even when the form's rounded times would not be valid.
    let same_minute =
        json!({ "time_in": "08:00", "time_out": "08:00", "void": true, "reason": "Still wrong" });
    assert_eq!(call!(srv, PUT, &path, hr, Some(same_minute)).0, 204);
    let after = totals(&call!(srv, GET, &all, hr, none()).1);
    assert_eq!(
        (&after["present"], &after["absent"]),
        (&json!(0), &json!(4.0))
    );

    // Photos go after the retention period; the entry stays.
    assert_eq!(services::hr::purge_photos(&app).await.unwrap(), 0);
    sqlx::query("UPDATE time_entries SET day = day - 91 WHERE id = $1")
        .bind(entry)
        .execute(&db)
        .await
        .unwrap();
    assert_eq!(services::hr::purge_photos(&app).await.unwrap(), 2);
    assert_eq!(call!(srv, GET, &photo, teacher, none()).0, 404);
    let left: (i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM files), (SELECT count(*) FROM time_entries WHERE id = $1)",
    )
    .bind(entry)
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(left, (0, 1));
    // A night guard's entry runs past midnight; the next day's entries cannot overlap it.
    assert_eq!(
        call!(srv, POST, &add, hr, hours(week(2), "22:00", "06:00")).0,
        204
    );
    assert_eq!(
        call!(
            srv,
            POST,
            &add,
            hr,
            hours(week(2) + chrono::Days::new(1), "05:00", "07:00")
        )
        .0,
        400,
        "overlaps the night before"
    );
}

/// A double tap on time in stores one entry and one photo.
#[sqlx::test]
async fn double_tap_times_in_once(db: PgPool) {
    let app = start(db.clone(), true).await;
    crate::seed::run(&app, PASSWORD.into()).await.unwrap();
    let cashier = crate::repositories::users::by_email(&db, "jocelyn.ramos@example.com")
        .await
        .unwrap()
        .unwrap();
    let files = || sqlx::query_scalar::<_, i64>("SELECT count(*) FROM files").fetch_one(&db);
    let before = files().await.unwrap();
    let tap = || services::hr::clock(&app, &cashier, true, vec![0xFF, 0xD8, 0xFF, 0xE0]);
    let (a, b) = futures_util::join!(tap(), tap());
    assert!(a.is_ok() != b.is_ok(), "{a:?} {b:?}");
    assert_eq!(files().await.unwrap(), before + 1);
}

#[sqlx::test]
async fn leave_flow(db: PgPool) {
    let app = start(db.clone(), true).await;
    let srv = service!(app);
    let root = sign_in!(srv, "root@example.test", PASSWORD);
    let owner = invite!(srv, root, "owner@example.test", "owner");
    let hr = invite!(srv, root, "hr@example.test", "hr");
    let admin = invite!(srv, root, "admin@example.test", "admin");
    let teacher = invite!(srv, root, "teacher@example.test", "faculty");
    let other = invite!(srv, root, "other@example.test", "faculty");
    let none = || None::<Value>;
    // Works every day, so the dates do not depend on when the test runs.
    let today = services::billing::today();
    let day = |n: i64| today + chrono::Duration::days(n);
    macro_rules! employee {
        ($cookie:expr, $by:expr, $number:expr) => {{
            let user = call!(srv, GET, "/api/auth/me", $cookie, none()).1["id"].clone();
            let shifts: Vec<_> = (1..=7)
                .map(|d| json!({ "day": d, "starts_at": "08:00", "ends_at": "17:00" }))
                .collect();
            let body = json!({ "user_id": user, "employee_number": $number, "position": "Teacher",
                "department": "Academics", "employment_type": "full_time", "pay_basis": "monthly",
                "rate_centavos": 2_900_000, "allowance_centavos": 0, "sss_number": "", "philhealth_number": "",
                "pagibig_number": "", "tin": "", "bank_account": "", "hired_on": day(-400), "separated_on": null,
                "break_starts_at": null, "break_ends_at": null, "shifts": shifts });
            let (status, body, _) = call!(srv, POST, "/api/hr/employees", $by, Some(body));
            assert_eq!(status, 201, "{body}");
            body["id"].as_i64().unwrap()
        }};
    }
    let leave = |kind: &str, from: i64, to: i64| {
        Some(
            json!({ "leave_type": kind, "starts_on": day(from), "ends_on": day(to), "half": null, "reason": "Family matter" }),
        )
    };
    macro_rules! file {
        ($cookie:expr, $kind:expr, $from:expr, $to:expr) => {
            call!(
                srv,
                POST,
                "/api/my/leave",
                $cookie,
                leave($kind, $from, $to)
            )
            .0
        };
    }
    macro_rules! decide {
        ($cookie:expr, $id:expr, $status:expr, $note:expr) => {
            call!(srv, POST, &format!("/api/hr/leave/{}/decision", $id), $cookie,
                Some(json!({ "status": $status, "note": $note }))).0
        };
    }
    macro_rules! latest {
        () => {
            sqlx::query_scalar::<_, i64>("SELECT max(id) FROM leave_requests")
                .fetch_one(&db)
                .await
                .unwrap()
        };
    }
    // Paid and covered days of a request. Summed over years, so a run near New Year still holds.
    macro_rules! counted {
        ($id:expr) => {{
            let rows = call!(srv, GET, "/api/hr/leave", hr, none()).1;
            let rows = rows["rows"].as_array().unwrap().clone();
            let row = rows.iter().find(|r| r["id"] == $id).unwrap();
            (
                row["paid_days"].as_f64().unwrap(),
                row["days"].as_f64().unwrap(),
            )
        }};
    }

    assert_eq!(file!(teacher, "sick", 1, 2), 400, "no employee record yet");
    let id = employee!(teacher, hr, "EMP-1");
    employee!(other, hr, "EMP-2");
    let hr_id = employee!(hr, owner, "EMP-3");

    // Filing checks the dates.
    assert_eq!(file!(teacher, "sick", -70, -69), 400, "too long ago");
    assert_eq!(file!(teacher, "sick", 3, 2), 400);
    assert_eq!(file!(teacher, "holiday", 2, 3), 400);
    assert_eq!(file!(teacher, "sick", -9, -3), 201);
    let sick = latest!();
    assert_eq!(
        file!(teacher, "vacation", -3, 1),
        400,
        "overlaps the first request"
    );
    assert_eq!(
        file!(other, "sick", -3, 1),
        201,
        "someone else's dates do not matter"
    );

    // Only HR and the Owner see and decide requests.
    assert_eq!(call!(srv, GET, "/api/hr/leave", admin, none()).0, 403);
    assert_eq!(call!(srv, GET, "/api/hr/leave", teacher, none()).0, 403);
    assert_eq!(decide!(teacher, sick, "approved", ""), 403);
    assert_eq!(
        decide!(hr, sick, "rejected", ""),
        400,
        "a rejection needs a reason"
    );
    assert_eq!(
        decide!(hr, sick, "cancelled", "Mistake"),
        409,
        "not approved yet"
    );

    // Three credits each year: the rest of the seven days is without pay.
    let year = chrono::Datelike::year(&day(-6));
    for y in [year - 1, year, year + 1] {
        let body = Some(json!({ "year": y, "days": 3, "carried": 0 }));
        let path = format!("/api/hr/employees/{id}/leave-credits/sick");
        assert_eq!(call!(srv, PUT, &path, hr, body).0, 204);
    }
    let path = format!("/api/hr/employees/{hr_id}/leave-credits/sick");
    let own = Some(json!({ "year": year, "days": 90, "carried": 0 }));
    assert_eq!(call!(srv, PUT, &path, hr, own).0, 403, "own credits");
    let holiday = Some(json!({ "day": day(-9), "name": "Founders Day" }));
    assert_eq!(call!(srv, POST, "/api/holidays", hr, holiday).0, 204);
    assert_eq!(counted!(sick), (0.0, 6.0), "a holiday gives the day back");
    assert_eq!(decide!(hr, sick, "approved", ""), 204);
    assert_eq!(decide!(hr, sick, "approved", ""), 409);
    let (paid, days) = counted!(sick);
    // Six days that cross New Year can draw on two years.
    let one_year = chrono::Datelike::year(&day(-8)) == chrono::Datelike::year(&day(-3));
    assert!(
        days == 6.0
            && if one_year {
                paid == 3.0
            } else {
                (3.0..=6.0).contains(&paid)
            }
    );
    let news = call!(srv, GET, "/api/notifications", teacher, none())
        .1
        .to_string();
    assert!(
        news.contains("Leave approved") && (paid == 6.0 || news.contains("Without pay")),
        "{news}"
    );

    // The time record shows the leave instead of absences.
    let record = format!(
        "/api/hr/employees/{id}/time-record?from={}&to={}",
        day(-10),
        day(-2)
    );
    let totals = call!(srv, GET, &record, hr, none()).1["totals"].clone();
    assert_eq!(
        (&totals["absent"], &totals["leave"], &totals["unpaid_leave"]),
        (&json!(2.0), &json!(paid), &json!(6.0 - paid))
    );

    // Started leave is cancelled by HR only, and its credits come back.
    let cancel = |id: i64| format!("/api/my/leave/{id}/cancel");
    assert_eq!(call!(srv, POST, &cancel(sick), other, none()).0, 404);
    assert_eq!(call!(srv, POST, &cancel(sick), teacher, none()).0, 400);
    assert_eq!(decide!(hr, sick, "cancelled", "Reported for work"), 204);
    assert_eq!(
        call!(srv, GET, &record, hr, none()).1["totals"]["absent"],
        8.0
    );
    let path = format!("/api/hr/employees/{id}/leave?year={year}");
    let credits = call!(srv, GET, &path, hr, none()).1["credits"][1].clone();
    assert_eq!(
        (&credits["key"], &credits["used"]),
        (&json!("sick"), &json!(0.0))
    );
    assert_eq!(credits["custom"], true);

    // A pending request can be taken back, and its dates filed again.
    assert_eq!(file!(teacher, "maternity", 5, 9), 201);
    assert_eq!(call!(srv, POST, &cancel(latest!()), teacher, none()).0, 204);
    assert_eq!(file!(teacher, "maternity", 5, 9), 201);
    let unpaid = latest!();
    assert_eq!(decide!(hr, unpaid, "approved", ""), 204);
    assert_eq!(
        counted!(unpaid),
        (0.0, 5.0),
        "no maternity credits were given"
    );

    // Leave is not for days with a time record.
    let add = format!("/api/hr/employees/{id}/time-entries");
    let entry = json!({ "day": day(-2), "time_in": "08:00", "time_out": "17:00", "reason": "Guard logbook" });
    assert_eq!(file!(teacher, "vacation", -2, -2), 201);
    let worked = latest!();
    assert_eq!(call!(srv, POST, &add, hr, Some(entry)).0, 204);
    assert_eq!(decide!(hr, worked, "approved", ""), 400);
    assert_eq!(decide!(hr, worked, "rejected", "Present that day"), 204);
    assert_eq!(file!(teacher, "vacation", -3, -1), 400);

    // HR's own leave goes to the Owner, even when another HR user asks.
    assert_eq!(file!(hr, "vacation", 3, 4), 201);
    let own = latest!();
    let second = invite!(srv, root, "hr2@example.test", "hr");
    assert_eq!(decide!(hr, own, "approved", ""), 403);
    assert_eq!(decide!(second, own, "approved", ""), 403);
    assert_eq!(decide!(owner, own, "approved", ""), 204);
    let news = call!(srv, GET, "/api/notifications", owner, none())
        .1
        .to_string();
    assert_eq!(
        news.matches("Leave request to review").count(),
        1,
        "only HR's request"
    );
}

/// Two approvals at the same moment do not spend the same credits.
#[sqlx::test]
async fn leave_credits_are_spent_once(db: PgPool) {
    let app = start(db.clone(), true).await;
    crate::seed::run(&app, PASSWORD.into()).await.unwrap();
    let user = async |name: &str| {
        crate::repositories::users::by_email(&db, &format!("{name}@example.com"))
            .await
            .unwrap()
            .unwrap()
    };
    let (hr, teacher) = (user("arnel.pascual").await, user("jose.morales").await);
    // Two separate working weeks in the same year, five credits.
    let year = chrono::Datelike::year(&services::billing::today());
    let mut ids = Vec::new();
    for week in [1, 2] {
        ids.push(
            sqlx::query_scalar::<_, i64>(
                "WITH r AS (INSERT INTO leave_requests (employee_id, leave_type, starts_on, ends_on, reason) \
                 SELECT id, 'vacation', make_date($2, 3, 1) + $3 * 7, make_date($2, 3, 1) + $3 * 7 + 3, 'Trip' \
                 FROM employees WHERE user_id = $1 RETURNING id, starts_on), \
                 d AS (INSERT INTO leave_days (request_id, day, length) SELECT id, starts_on + n, 1 FROM r, generate_series(0, 3) n) \
                 SELECT id FROM r",
            )
            .bind(teacher.id)
            .bind(year)
            .bind(week)
            .fetch_one(&db)
            .await
            .unwrap(),
        );
    }
    sqlx::query("DELETE FROM time_entries")
        .execute(&db)
        .await
        .unwrap();
    let approve = |id: i64| {
        let decision = crate::dto::leave::Decision {
            status: "approved".into(),
            note: String::new(),
        };
        services::leave::decide(&app, &hr, id, decision)
    };
    let (a, b) = futures_util::join!(approve(ids[0]), approve(ids[1]));
    assert!(a.is_ok() && b.is_ok(), "{a:?} {b:?}");
    let paid: f64 =
        sqlx::query_scalar("SELECT sum(paid) FROM leave_days WHERE request_id = ANY($1)")
            .bind(&ids)
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(paid, 5.0);
}

#[sqlx::test]
async fn half_days_proof_and_carry_over(db: PgPool) {
    let app = start(db.clone(), true).await;
    crate::seed::run(&app, PASSWORD.into()).await.unwrap();
    for table in [
        "leave_requests",
        "time_entries",
        "holidays",
        "leave_credits",
    ] {
        let sql = format!("DELETE FROM {table}");
        sqlx::query(sqlx::AssertSqlSafe(sql))
            .execute(&db)
            .await
            .unwrap();
    }
    // Works every day, so the dates do not depend on when the test runs.
    sqlx::query(
        "INSERT INTO employee_shifts (employee_id, starts_on, day, starts_at, ends_at) \
         SELECT e.id, s.starts_on, d, '07:00', '16:00' FROM employees e JOIN employee_schedules s ON s.employee_id = e.id, \
         generate_series(1, 7) d ON CONFLICT DO NOTHING",
    )
    .execute(&db)
    .await
    .unwrap();
    let srv = service!(app);
    let teacher = sign_in!(srv, "jose.morales@example.com", PASSWORD);
    let other = sign_in!(srv, "ana.javier@example.com", PASSWORD);
    let hr = sign_in!(srv, "arnel.pascual@example.com", PASSWORD);
    let none = || None::<Value>;
    let today = services::billing::today();
    let year = chrono::Datelike::year(&today);
    let day = |n: i64| today + chrono::Duration::days(n);
    let id: i64 = sqlx::query_scalar(
        "SELECT e.id FROM employees e JOIN users u ON u.id = e.user_id WHERE u.full_name = 'Jose Morales'",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    let half = |kind: &str, from: i64, to: i64, half: &str| {
        Some(
            json!({ "leave_type": kind, "starts_on": day(from), "ends_on": day(to), "half": half, "reason": "Checkup" }),
        )
    };
    let mine = "/api/my/leave";

    // Half days: one date, morning or afternoon, and not maternity leave.
    for (body, status) in [
        (half("sick", -3, -2, "morning"), 400),
        (half("sick", -3, -3, "evening"), 400),
        (half("maternity", -3, -3, "morning"), 400),
        (half("sick", -3, -3, "morning"), 201),
        (half("sick", -2, -2, "afternoon"), 201),
    ] {
        assert_eq!(call!(srv, POST, mine, teacher, body).0, status);
    }
    let ids: Vec<i64> = sqlx::query_scalar("SELECT id FROM leave_requests ORDER BY id")
        .fetch_all(&db)
        .await
        .unwrap();
    // They came in for the afternoon, ten minutes late, so the request can still be approved.
    let entry = json!({ "day": day(-3), "time_in": "13:10", "time_out": "16:00", "reason": "Guard logbook" });
    let add = format!("/api/hr/employees/{id}/time-entries");
    assert_eq!(call!(srv, POST, &add, hr, Some(entry)).0, 204);
    for id in &ids {
        let path = format!("/api/hr/leave/{id}/decision");
        let approve = Some(json!({ "status": "approved", "note": "" }));
        assert_eq!(call!(srv, POST, &path, hr, approve).0, 204);
    }
    let path = format!(
        "/api/hr/employees/{id}/time-record?from={}&to={}",
        day(-3),
        day(-2)
    );
    let totals = call!(srv, GET, &path, hr, none()).1["totals"].clone();
    assert_eq!(
        totals,
        json!({ "present": 1, "absent": 0.5, "leave": 1.0, "unpaid_leave": 0.0, "incomplete": 0,
            "late": 10, "undertime": 0, "overtime": 0, "overtime_approved": 0 })
    );

    // A certificate is for the employee and HR only. A new one replaces the old.
    macro_rules! attach {
        ($cookie:expr, $id:expr, $file:expr) => {{
            let (content_type, body) = multipart(&[], Some($file));
            let req = test::TestRequest::post()
                .uri(&format!("/api/my/leave/{}/proof", $id))
                .cookie(Cookie::clone($cookie.as_ref().unwrap()))
                .insert_header(("content-type", content_type))
                .set_payload(body)
                .to_request();
            test::call_service(&srv, req).await.status().as_u16()
        }};
    }
    let files = || sqlx::query_scalar::<_, i64>("SELECT count(*) FROM files").fetch_one(&db);
    let before = files().await.unwrap();
    let proof = format!("/api/leave/{}/proof", ids[0]);
    assert_eq!(
        call!(srv, GET, &proof, teacher, none()).0,
        404,
        "nothing attached"
    );
    assert_eq!(attach!(teacher, ids[0], b"plain text"), 400);
    assert_eq!(attach!(other, ids[0], b"%PDF-1.4 x"), 404);
    assert_eq!(attach!(teacher, ids[0], b"%PDF-1.4 first"), 204);
    assert_eq!(attach!(teacher, ids[0], b"%PDF-1.4 second"), 204);
    assert_eq!(files().await.unwrap(), before + 1);
    for (who, status) in [(&teacher, 200), (&hr, 200), (&other, 404)] {
        assert_eq!(call!(srv, GET, &proof, *who, none()).0, status);
    }

    // Carry-over: last year's unused days up to the limit, once.
    let credit = |y: i32, days: f64| Some(json!({ "year": y, "days": days, "carried": 0 }));
    let path = format!("/api/hr/employees/{id}/leave-credits/vacation");
    assert_eq!(
        call!(srv, PUT, &path, hr, credit(year - 1, 2.3)).0,
        400,
        "halves only"
    );
    assert_eq!(call!(srv, PUT, &path, hr, credit(year - 1, 4.5)).0, 204);
    sqlx::query(
        "WITH r AS (INSERT INTO leave_requests (employee_id, leave_type, starts_on, ends_on, reason, status) \
         VALUES ($1, 'vacation', $2, $2, 'Trip', 'approved') RETURNING id) \
         INSERT INTO leave_days (request_id, day, length, paid) SELECT id, $2, 1, 1 FROM r",
    )
    .bind(id)
    .bind(chrono::NaiveDate::from_ymd_opt(year - 1, 3, 4).unwrap())
    .execute(&db)
    .await
    .unwrap();
    let limit = Some(json!({ "days": 5, "carry_over": 3 }));
    assert_eq!(
        call!(srv, PUT, "/api/hr/leave-types/vacation", hr, limit).0,
        204
    );
    let over = "/api/hr/leave-carry-over";
    assert_eq!(call!(srv, GET, over, teacher, none()).0, 403);
    let rows = call!(srv, GET, over, hr, none()).1["rows"].clone();
    let rows = rows.as_array().unwrap();
    let row = rows.iter().find(|r| r["employee_id"] == id).unwrap();
    assert_eq!(
        (&row["unused"], &row["carried"]),
        (&json!(3.5), &json!(3.0))
    );
    assert!(
        rows.iter().all(|r| r["leave_type"] == "vacation"),
        "others have no limit set"
    );
    assert_eq!(call!(srv, POST, over, hr, none()).0, 204);
    let left = call!(srv, GET, over, hr, none()).1;
    assert!(left["rows"].as_array().unwrap().is_empty());
    let path = format!("{mine}?year={year}");
    let credits = call!(srv, GET, &path, teacher, none()).1["credits"][0].clone();
    assert_eq!(
        (&credits["days"], &credits["carried"]),
        (&json!(5.0), &json!(3.0))
    );
    assert_eq!(credits["custom"], false);

    // Holidays picked from the public calendar are added together.
    let import = "/api/holidays/import";
    let list = json!({ "holidays": [{ "day": day(40), "name": "Eid al-Fitr" }, { "day": day(41), "name": "Rizal Day" }] });
    assert_eq!(call!(srv, POST, import, teacher, Some(list.clone())).0, 403);
    // The Admin sets holidays too, without seeing HR records.
    let admin = sign_in!(srv, "ramon.bautista@example.com", PASSWORD);
    let own = Some(json!({ "day": day(45), "name": "Foundation Day" }));
    assert_eq!(call!(srv, POST, "/api/holidays", admin, own).0, 204);
    let path = format!("/api/holidays/{}", day(45));
    assert_eq!(call!(srv, DELETE, &path, teacher, none()).0, 403);
    assert_eq!(call!(srv, DELETE, &path, admin, none()).0, 204);
    for path in [
        "/api/hr/photo-retention",
        "/api/hr/leave",
        "/api/hr/employees",
    ] {
        assert_eq!(call!(srv, GET, path, admin, none()).0, 403, "{path}");
    }
    let empty = Some(json!({ "holidays": [] }));
    assert_eq!(call!(srv, POST, import, hr, empty).0, 400);
    assert_eq!(call!(srv, POST, import, hr, Some(list)).0, 204);
    let path = format!("/api/holidays?from={}&to={}", day(40), day(41));
    let saved = call!(srv, GET, &path, hr, none()).1;
    assert_eq!(saved.as_array().unwrap().len(), 2);
}

/// From time records to a released payslip.
#[sqlx::test]
async fn payroll_flow(db: PgPool) {
    let app = start(db, false).await;
    let srv = service!(app);
    let root = sign_in!(srv, "root@example.test", PASSWORD);
    let owner = invite!(srv, root, "owner@example.test", "owner");
    let hr = invite!(srv, root, "hr@example.test", "hr");
    let admin = invite!(srv, root, "admin@example.test", "admin");
    let teacher = invite!(srv, root, "teacher@example.test", "faculty");
    let none = || None::<Value>;
    let shifts: Vec<Value> = (1..=5)
        .map(|day| json!({ "day": day, "starts_at": "08:00", "ends_at": "17:00" }))
        .collect();
    let mut ids = Vec::new();
    for (who, by, number) in [(&teacher, &hr, "EMP-1"), (&hr, &owner, "EMP-2")] {
        let user = call!(srv, GET, "/api/auth/me", who, none()).1["id"].clone();
        let body = json!({ "user_id": user, "employee_number": number, "position": "Teacher", "department": "Academics",
            "employment_type": "full_time", "pay_basis": "monthly", "rate_centavos": 2_610_000, "allowance_centavos": 100_000,
            "sss_number": "34-1", "philhealth_number": "", "pagibig_number": "", "tin": "", "bank_account": "=1+1",
            "hired_on": "2020-01-06", "break_starts_at": "12:00", "break_ends_at": "13:00", "shifts": shifts });
        let (status, body, _) = call!(srv, POST, "/api/hr/employees", by, Some(body));
        assert_eq!(status, 201, "{body}");
        ids.push(body["id"].as_i64().unwrap());
    }
    // Weekdays of November 2026, 8 to 5. EMP-1 misses the 3rd, stays an hour on the 5th
    // and forgets to time out on the 6th.
    sqlx::query(
        "INSERT INTO time_entries (employee_id, day, time_in, time_out) SELECT e.id, d::date, '08:00', \
         CASE WHEN e.id = $1 AND d = '2026-11-06' THEN NULL WHEN e.id = $1 AND d = '2026-11-05' THEN time '18:00' ELSE time '17:00' END \
         FROM employees e, generate_series(timestamp '2026-11-01', '2026-11-30', '1 day') d \
         WHERE extract(isodow FROM d) < 6 AND NOT (e.id = $1 AND d = '2026-11-03')",
    )
    .bind(ids[0])
    .execute(&app.db)
    .await
    .unwrap();

    let runs = "/api/payroll/runs";
    let new = |day: &str| Some(json!({ "starts_on": day }));
    assert_eq!(call!(srv, POST, runs, admin, new("2026-11-01")).0, 403);
    assert_eq!(call!(srv, GET, runs, teacher, none()).0, 403);
    assert_eq!(call!(srv, POST, runs, hr, new("2026-11-02")).0, 400);
    assert_eq!(
        call!(srv, POST, runs, hr, new("2099-11-01")).0,
        400,
        "not ended"
    );
    let (status, body, _) = call!(srv, POST, runs, hr, new("2026-11-01"));
    assert_eq!(status, 201, "{body}");
    let run = format!("{runs}/{}", body["id"]);
    assert_eq!(call!(srv, POST, runs, hr, new("2026-11-01")).0, 409);
    let next = call!(srv, POST, runs, hr, new("2026-11-16"));
    assert_eq!(
        next.0, 400,
        "the first half of the month has to be approved"
    );

    macro_rules! slip {
        ($run:expr, $employee:expr) => {{
            let (status, body, _) = call!(srv, GET, &$run, hr, none());
            assert_eq!(status, 200, "{body}");
            let slips = body["payslips"].as_array().unwrap();
            slips
                .iter()
                .find(|s| s["employee_id"] == $employee)
                .unwrap()
                .clone()
        }};
    }
    let amount = |slip: &Value, code: &str| -> i64 {
        let lines = slip["lines"].as_array().unwrap().iter();
        lines
            .filter(|l| l["code"] == code)
            .map(|l| l["amount_centavos"].as_i64().unwrap())
            .sum()
    };
    let s = slip!(run, ids[0]);
    assert_eq!(s["problem"], "1 without a time out");
    assert_eq!(s["note"], "1 hr of overtime not approved");
    assert_eq!(
        (
            amount(&s, "basic"),
            amount(&s, "absent"),
            amount(&s, "overtime")
        ),
        (1_305_000, 120_000, 0)
    );

    // Overtime is paid once approved, never above what was worked, and not by oneself.
    let overtime = |id: i64| format!("/api/hr/employees/{id}/overtime");
    let minutes = |m: i32| Some(json!({ "day": "2026-11-05", "minutes": m }));
    assert_eq!(call!(srv, PUT, &overtime(ids[0]), hr, minutes(61)).0, 400);
    assert_eq!(call!(srv, PUT, &overtime(ids[0]), hr, minutes(60)).0, 204);
    assert_eq!(call!(srv, PUT, &overtime(ids[1]), hr, minutes(0)).0, 403);

    // A forgotten time out stops the submission.
    let status = format!("{run}/status");
    let step = |s: &str| Some(json!({ "status": s, "note": "" }));
    assert_eq!(call!(srv, POST, &status, hr, step("for_approval")).0, 400);
    sqlx::query("UPDATE time_entries SET time_out = '17:00' WHERE time_out IS NULL")
        .execute(&app.db)
        .await
        .unwrap();

    // Adjustments and a loan, but nobody adds to their own pay.
    let adjust = |slip: &Value| format!("/api/payroll/payslips/{}/adjustments", slip["id"]);
    let refund = Some(
        json!({ "earning": true, "label": "Uniform refund", "amount_centavos": 50_000, "taxable": false }),
    );
    assert_eq!(call!(srv, POST, &adjust(&s), hr, refund.clone()).0, 204);
    assert_eq!(
        call!(srv, POST, &adjust(&slip!(run, ids[1])), hr, refund.clone()).0,
        403
    );
    let loan = |id: i64| {
        Some(
            json!({ "employee_id": id, "name": "SSS loan", "total_centavos": 150_000, "per_cutoff_centavos": 100_000 }),
        )
    };
    assert_eq!(
        call!(srv, POST, "/api/payroll/loans", hr, loan(ids[1])).0,
        403
    );
    assert_eq!(
        call!(srv, POST, "/api/payroll/loans", hr, loan(ids[0])).0,
        204
    );

    let (code, body, _) = call!(srv, POST, &status, hr, step("for_approval"));
    assert_eq!(code, 204, "{body}");
    let s = slip!(run, ids[0]);
    assert_eq!(
        (
            amount(&s, "overtime"),
            amount(&s, "adjustment"),
            amount(&s, "loan")
        ),
        (18_750, 50_000, 100_000)
    );
    assert_eq!(
        s["gross_centavos"],
        1_305_000 - 120_000 + 18_750 + 50_000 + 50_000
    );
    assert_eq!(
        s["net_centavos"].as_i64().unwrap(),
        s["gross_centavos"].as_i64().unwrap() - s["deductions_centavos"].as_i64().unwrap()
    );

    // Submitted: the numbers and the time records behind them stay as they are.
    assert_eq!(
        call!(srv, POST, &format!("{run}/compute"), hr, none()).0,
        400
    );
    assert_eq!(call!(srv, DELETE, &run, hr, none()).0, 400);
    assert_eq!(call!(srv, POST, &adjust(&s), hr, refund).0, 400);
    assert_eq!(call!(srv, PUT, &overtime(ids[0]), hr, minutes(0)).0, 400);
    let entry = Some(
        json!({ "day": "2026-11-03", "time_in": "08:00", "time_out": "17:00", "reason": "Forgot" }),
    );
    assert_eq!(
        call!(
            srv,
            POST,
            &format!("/api/hr/employees/{}/time-entries", ids[0]),
            hr,
            entry
        )
        .0,
        400
    );

    // Only the Owner approves. Sending back needs a reason.
    assert_eq!(call!(srv, POST, &status, hr, step("approved")).0, 403);
    assert_eq!(call!(srv, POST, &status, owner, step("draft")).0, 400);
    let back = Some(json!({ "status": "draft", "note": "Check the refund" }));
    assert_eq!(call!(srv, POST, &status, owner, back).0, 204);
    assert_eq!(call!(srv, POST, &status, owner, step("released")).0, 409);
    assert_eq!(call!(srv, POST, &status, hr, step("for_approval")).0, 204);
    assert_eq!(
        amount(&slip!(run, ids[0]), "adjustment"),
        50_000,
        "adjustments survive a new computation"
    );
    assert_eq!(call!(srv, POST, &status, owner, step("approved")).0, 204);

    // The employee sees the payslip only after release, and only their own.
    let mine = format!("/api/payslips/{}", s["id"]);
    assert_eq!(call!(srv, GET, &mine, teacher, none()).0, 404);
    assert_eq!(
        call!(srv, GET, "/api/my/payslips", teacher, none()).1,
        json!([])
    );
    assert_eq!(call!(srv, POST, &status, hr, step("released")).0, 204);
    assert_eq!(call!(srv, GET, &mine, teacher, none()).0, 200);
    assert_eq!(call!(srv, GET, &mine, admin, none()).0, 404);
    assert_eq!(
        call!(srv, GET, "/api/my/payslips", teacher, none())
            .1
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let notice = call!(srv, GET, "/api/notifications", teacher, none())
        .1
        .to_string();
    assert!(notice.contains("Payslip released"), "{notice}");

    // The second half settles the month's contributions and takes the rest of the loan.
    let (code, body, _) = call!(srv, POST, runs, hr, new("2026-11-16"));
    assert_eq!(code, 201, "{body}");
    let second = format!("{runs}/{}", body["id"]);
    let last = slip!(second, ids[0]);
    assert_eq!(amount(&last, "loan"), 50_000);
    assert_eq!(amount(&s, "sss") + amount(&last, "sss"), 130_000);
    assert_eq!(
        amount(&s, "philhealth") + amount(&last, "philhealth"),
        65_250
    );
    assert_eq!(amount(&s, "pagibig") + amount(&last, "pagibig"), 20_000);

    // 13th month pay is a twelfth of the basic pay of both halves, less the day missed.
    let extras = |thirteenth: bool, label: &str, percent: f64| {
        Some(
            json!({ "thirteenth": thirteenth, "bonus_label": label, "bonus_percent": percent, "bonus_centavos": 0 }),
        )
    };
    let path = format!("{second}/extras");
    assert_eq!(call!(srv, PUT, &path, admin, extras(true, "", 0.0)).0, 403);
    assert_eq!(call!(srv, PUT, &path, hr, extras(true, "", 50.0)).0, 400);
    let both = extras(true, "Christmas bonus", 10.0);
    assert_eq!(call!(srv, PUT, &path, hr, both.clone()).0, 204);
    let paid = slip!(second, ids[0]);
    assert_eq!(
        (amount(&paid, "thirteenth"), amount(&paid, "bonus")),
        (207_500, 261_000)
    );
    assert_eq!(amount(&paid, "tax"), amount(&last, "tax"));
    assert_eq!(call!(srv, PUT, &path, hr, extras(false, "", 0.0)).0, 204);
    assert_eq!(slip!(second, ids[0])["net_centavos"], last["net_centavos"]);
    let path = format!("{run}/extras");
    assert_eq!(call!(srv, PUT, &path, hr, both).0, 400, "released");

    // Files for the bank and the agencies.
    macro_rules! csv {
        ($uri:expr, $who:expr) => {{
            let req = test::TestRequest::get()
                .uri($uri)
                .cookie($who.clone().unwrap());
            let res = test::call_service(&srv, req.to_request()).await;
            (
                res.status().as_u16(),
                String::from_utf8(test::read_body(res).await.to_vec()).unwrap(),
            )
        }};
    }
    assert_eq!(
        csv!(&format!("{second}/bank.csv"), hr).0,
        400,
        "not approved yet"
    );
    let (code, bank) = csv!(&format!("{run}/bank.csv"), hr);
    assert_eq!(code, 200);
    assert!(bank.contains("'=1+1,Test Person,"), "{bank}");
    assert_eq!(csv!(&format!("{run}/register.csv"), admin).0, 403);
    assert_eq!(
        csv!(&format!("{run}/register.csv"), hr).1.lines().count(),
        3
    );
    let sss = csv!(
        "/api/payroll/remittance.csv?month=2026-11-01&agency=sss",
        hr
    )
    .1;
    assert!(
        sss.contains("34-1,Test Person,650.00,1300.00,15.00,1965.00"),
        "{sss}"
    );
    assert_eq!(
        csv!("/api/payroll/remittance.csv?month=2026-11-01&agency=x", hr).0,
        400
    );

    // The tables are HR's to change, and keep a sane order.
    let (_, tables, _) = call!(srv, GET, "/api/payroll/rates", hr, none());
    let mut rates = tables["rates"].clone();
    rates["brackets"] = tables["brackets"].clone();
    rates["sss_employee"] = json!(6.0);
    assert_eq!(
        call!(srv, PUT, "/api/payroll/rates", admin, Some(rates.clone())).0,
        403
    );
    assert_eq!(
        call!(srv, PUT, "/api/payroll/rates", hr, Some(rates.clone())).0,
        204
    );
    rates["brackets"].as_array_mut().unwrap().reverse();
    assert_eq!(
        call!(srv, PUT, "/api/payroll/rates", hr, Some(rates.clone())).0,
        400
    );
    rates["brackets"] = tables["brackets"].clone();
    rates["sss_employee"] = json!(600.0);
    assert_eq!(
        call!(srv, PUT, "/api/payroll/rates", hr, Some(rates)).0,
        400
    );
}

/// Sends a multipart form. Returns the status and body.
macro_rules! send_form {
    ($srv:expr, $method:ident, $uri:expr, $cookie:expr, $fields:expr, $file:expr) => {{
        let (content_type, body) = multipart($fields, $file);
        let req = test::TestRequest::default()
            .method(Method::$method)
            .uri($uri)
            .cookie(Cookie::clone($cookie.as_ref().unwrap()))
            .insert_header(("content-type", content_type))
            .set_payload(body)
            .to_request();
        let res = test::call_service(&$srv, req).await;
        let status = res.status().as_u16();
        let body: Value =
            serde_json::from_slice(&test::read_body(res).await).unwrap_or(Value::Null);
        (status, body)
    }};
}

/// A family pays several approved requests with one payment; the Cashier posts one receipt.
#[sqlx::test]
async fn several_documents_are_paid_at_once(db: PgPool) {
    let app = start(db.clone(), true).await;
    crate::seed::run(&app, PASSWORD.into()).await.unwrap();
    let srv = service!(app);
    let registrar = sign_in!(srv, "liza.mendoza@example.com", PASSWORD);
    let cashier = sign_in!(srv, "jocelyn.ramos@example.com", PASSWORD);
    let parent = sign_in!(srv, "maricel.delacruz@example.com", PASSWORD);
    let other: String = sqlx::query_scalar(
        "SELECT u.email FROM users u JOIN student_guardians g ON g.user_id = u.id \
         WHERE u.email <> 'maricel.delacruz@example.com' ORDER BY u.id LIMIT 1",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    let other = sign_in!(srv, other, PASSWORD);
    let child = call!(srv, GET, "/api/my/students", parent, None::<Value>).1[0]["id"]
        .as_i64()
        .unwrap();
    let offered = call!(srv, GET, "/api/public/documents", NONE, None::<Value>).1;
    let paid: Vec<i64> = offered
        .as_array()
        .unwrap()
        .iter()
        .filter(|t| t["fee_centavos"].as_i64() > Some(0))
        .map(|t| t["id"].as_i64().unwrap())
        .take(2)
        .collect();
    let ask = json!({ "document_type_ids": paid, "purpose": "Transfer to another school" });
    let mine = format!("/api/my/students/{child}/document-requests");
    let (status, sent, _) = call!(srv, POST, &mine, parent, Some(ask));
    assert_eq!(status, 201, "{sent}");
    let ids: Vec<i64> = sent["ids"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i.as_i64().unwrap())
        .collect();
    let mut total = 0;
    for id in &ids {
        let path = format!("/api/document-requests/{id}");
        assert_eq!(
            call!(
                srv,
                POST,
                &format!("{path}/approve"),
                registrar,
                Some(json!({}))
            )
            .0,
            204
        );
        total += call!(srv, GET, &path, registrar, None::<Value>).1["fee_centavos"]
            .as_i64()
            .unwrap();
    }
    let both = format!("{},{}", ids[0], ids[1]);
    let pay = |requests: &str, amount: i64| {
        [
            ("method", "bank".to_owned()),
            ("amount_centavos", amount.to_string()),
            ("reference", "BDO-77120".to_owned()),
            ("requests", requests.to_owned()),
        ]
        .map(|(k, v)| (k, &*v.leak()))
    };
    let proof: Option<&[u8]> = Some(b"%PDF-1.4 receipt");
    for (who, fields, status) in [
        (&parent, pay(&both, total - 100), 400),
        (&parent, pay(&ids[0].to_string(), total), 400),
        (&other, pay(&both, total), 404),
    ] {
        assert_eq!(
            send_form!(
                srv,
                POST,
                "/api/document-requests/payments",
                who,
                &fields,
                proof
            )
            .0,
            status
        );
    }
    let (status, body) = send_form!(
        srv,
        POST,
        "/api/document-requests/payments",
        parent,
        &pay(&both, total),
        proof
    );
    assert_eq!(status, 201, "{body}");
    let first = body["id"].as_i64().unwrap();
    assert_eq!(
        send_form!(
            srv,
            POST,
            "/api/document-requests/payments",
            parent,
            &pay(&both, total),
            proof
        )
        .0,
        400,
        "already waiting for verification"
    );

    // The Cashier sees one payment for the total, and rejects or posts it as one.
    let queue = call!(
        srv,
        GET,
        "/api/billing/payments?status=pending",
        cashier,
        None::<Value>
    )
    .1;
    let rows: Vec<&Value> = queue["rows"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| p["reference"] == "BDO-77120")
        .collect();
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(
        (
            &rows[0]["batch_size"],
            rows[0]["batch_total_centavos"].as_i64()
        ),
        (&json!(2), Some(total))
    );
    let why = json!({ "reason": "The amount is not in the account yet." });
    assert_eq!(
        call!(
            srv,
            POST,
            &format!("/api/payments/{first}/reject"),
            cashier,
            Some(why)
        )
        .0,
        204
    );
    let r = call!(
        srv,
        GET,
        &format!("/api/document-requests/{}", ids[1]),
        registrar,
        None::<Value>
    )
    .1;
    assert_eq!(
        (r["payment_pending"].as_bool(), r["status"].as_str()),
        (Some(false), Some("for_payment"))
    );
    let again = send_form!(
        srv,
        POST,
        "/api/document-requests/payments",
        parent,
        &pay(&both, total),
        proof
    )
    .1["id"]
        .as_i64()
        .unwrap();
    let (status, posted, _) = call!(
        srv,
        POST,
        &format!("/api/payments/{again}/post"),
        cashier,
        Some(json!({}))
    );
    assert_eq!(status, 200, "{posted}");
    let numbers: Vec<Option<i64>> =
        sqlx::query_scalar("SELECT receipt_number FROM payments WHERE batch_id = $1")
            .bind(again)
            .fetch_all(&db)
            .await
            .unwrap();
    assert!(
        numbers.len() == 2 && numbers[0].is_some() && numbers[0] == numbers[1],
        "{numbers:?}"
    );
    for id in &ids {
        let r = call!(
            srv,
            GET,
            &format!("/api/document-requests/{id}"),
            registrar,
            None::<Value>
        )
        .1;
        assert_eq!(
            (r["paid"].as_bool(), r["status"].as_str()),
            (Some(true), Some("processing"))
        );
    }
    let receipt = call!(
        srv,
        GET,
        &format!("/api/payments/{again}"),
        parent,
        None::<Value>
    )
    .1;
    assert_eq!(receipt["batch"].as_array().unwrap().len(), 2, "{receipt}");
    // No other payment can take that receipt number.
    let taken = sqlx::query("UPDATE payments SET receipt_number = $1 WHERE id = (SELECT min(id) FROM payments WHERE status = 'posted' AND batch_id IS NULL)")
        .bind(numbers[0])
        .execute(&db)
        .await;
    assert!(taken.is_err());

    // At the window, the Cashier takes cash for several requests of one student under one receipt.
    let ask = json!({ "document_type_ids": paid, "purpose": "Scholarship application" });
    let more: Vec<i64> = call!(srv, POST, &mine, parent, Some(ask)).1["ids"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i.as_i64().unwrap())
        .collect();
    for id in &more {
        let path = format!("/api/document-requests/{id}/approve");
        assert_eq!(call!(srv, POST, &path, registrar, Some(json!({}))).0, 204);
    }
    let first = format!("/api/document-requests/{}", more[0]);
    let offered = call!(srv, GET, &first, cashier, None::<Value>).1["payable_with"].clone();
    assert_eq!(offered.as_array().unwrap().len(), 1, "{offered}");
    assert_eq!(offered[0]["id"], more[1]);
    let paid_one = json!({ "reference": "", "with": [ids[0]] });
    assert_eq!(
        call!(
            srv,
            POST,
            &format!("{first}/onsite"),
            cashier,
            Some(paid_one)
        )
        .0,
        400,
        "already paid"
    );
    let cash = json!({ "reference": "Cash", "with": [more[1]] });
    let (status, body, _) = call!(srv, POST, &format!("{first}/onsite"), cashier, Some(cash));
    assert_eq!(status, 201, "{body}");
    let receipt = call!(
        srv,
        GET,
        &format!("/api/payments/{}", body["id"]),
        cashier,
        None::<Value>
    )
    .1;
    assert_eq!(
        (
            receipt["batch"].as_array().unwrap().len(),
            &receipt["receipt_number"]
        ),
        (2, &body["receipt_number"])
    );
    for id in &more {
        let r = call!(
            srv,
            GET,
            &format!("/api/document-requests/{id}"),
            registrar,
            None::<Value>
        )
        .1;
        assert_eq!(r["paid"], true);
    }
}

/// What was emailed to an "@inbox.local" address, waiting a little for emails sent after the response.
async fn emailed(to: &str) -> Vec<String> {
    for _ in 0..100 {
        let got: Vec<String> = crate::services::email::INBOX
            .lock()
            .unwrap()
            .iter()
            .filter(|(t, _)| t == to)
            .map(|(_, body)| body.clone())
            .collect();
        if !got.is_empty() {
            return got;
        }
        actix_web::rt::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    Vec::new()
}

/// Class pages, announcements, the e-library and faculty evaluation, on the sample school.
#[sqlx::test]
async fn learning_flow(db: PgPool) {
    let app = start(db.clone(), true).await;
    crate::seed::run(&app, PASSWORD.into()).await.unwrap();
    let srv = service!(app);
    let none = || None::<Value>;
    let teacher = sign_in!(srv, "jose.morales@example.com", PASSWORD);
    let other = sign_in!(srv, "ana.javier@example.com", PASSWORD);
    let admin = sign_in!(srv, "ramon.bautista@example.com", PASSWORD);
    let root = sign_in!(srv, "root@example.test", PASSWORD);
    // A class of the teacher, a learner in it, one from another section, and a parent.
    let (offering, inside, outside): (i64, String, String) = sqlx::query_as(
        "SELECT o.id, (SELECT s.student_number FROM enrollments e JOIN students s ON s.id = e.student_id \
         WHERE e.section_id = o.section_id AND e.status = 'enrolled' ORDER BY e.id LIMIT 1), \
         (SELECT s.student_number FROM enrollments e JOIN students s ON s.id = e.student_id \
         WHERE e.section_id <> o.section_id AND e.status = 'enrolled' AND e.grade_level_id = 1 ORDER BY e.id LIMIT 1) \
         FROM class_offerings o JOIN users t ON t.id = o.teacher_id JOIN subjects sub ON sub.id = o.subject_id \
         WHERE t.email = 'jose.morales@example.com' AND sub.code = 'FIL7' LIMIT 1",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    let student = sign_in!(srv, inside, PASSWORD);
    let stranger = sign_in!(srv, outside, PASSWORD);

    // Only the teacher (and Admin) posts. Only the class reads.
    let class = format!("/api/lms/classes/{offering}");
    let posts = format!("{class}/posts");
    let fields = [
        ("title", "Module 3"),
        ("body", "Read before Monday"),
        ("link", "https://example.com/x"),
        ("file_name", "../Module 3.pdf"),
    ];
    const MODULE: &[u8] = b"%PDF-1.7 module";
    let pdf = Some(MODULE);
    assert_eq!(send_form!(srv, POST, &posts, teacher, &fields, pdf).0, 201);
    assert_eq!(send_form!(srv, POST, &posts, student, &fields, pdf).0, 403);
    assert_eq!(send_form!(srv, POST, &posts, other, &fields, pdf).0, 404);
    assert_eq!(
        send_form!(
            srv,
            POST,
            &posts,
            teacher,
            &[("title", "Bad link"), ("link", "javascript:alert(1)")],
            None
        )
        .0,
        400
    );
    assert_eq!(
        send_form!(
            srv,
            POST,
            &posts,
            teacher,
            &[("title", "Program")],
            Some(b"MZ program")
        )
        .0,
        400
    );
    for who in [&stranger, &other, &root] {
        assert_eq!(call!(srv, GET, &class, who, none()).0, 404);
    }
    let (status, view, _) = call!(srv, GET, &class, student, none());
    assert_eq!((status, view["can_post"].clone()), (200, json!(false)));
    let post = view["posts"][0].clone();
    assert_eq!(
        (post["title"].clone(), post["file_name"].clone()),
        (json!("Module 3"), json!("Module 3.pdf"))
    );
    assert!(
        call!(srv, GET, "/api/notifications", student, none())
            .1
            .to_string()
            .contains("Module 3")
    );
    assert!(
        !call!(srv, GET, "/api/notifications", stranger, none())
            .1
            .to_string()
            .contains("Module 3")
    );
    let file = format!("/api/lms/posts/{}/file", post["id"]);
    assert_eq!(call!(srv, GET, &file, student, none()).0, 200);
    assert_eq!(call!(srv, GET, &file, stranger, none()).0, 404);
    let path = format!("/api/lms/posts/{}", post["id"]);
    let edit = || Some(json!({ "title": "Module 3, corrected" }));
    assert_eq!(call!(srv, PUT, &path, student, edit()).0, 403);
    assert_eq!(call!(srv, PUT, &path, teacher, edit()).0, 204);
    assert_eq!(call!(srv, DELETE, &path, other, none()).0, 404);
    assert_eq!(call!(srv, DELETE, &path, admin, none()).0, 204);
    let kept: i64 = sqlx::query_scalar("SELECT count(*) FROM files WHERE data = $1")
        .bind(MODULE)
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(kept, 0, "the file goes with its post");

    // School announcements reach everyone.
    let notice = [("title", "No classes on Friday")];
    assert_eq!(
        send_form!(srv, POST, "/api/announcements", teacher, &notice, None).0,
        403
    );
    assert_eq!(
        send_form!(srv, POST, "/api/announcements", admin, &notice, None).0,
        201
    );
    assert_eq!(
        call!(srv, GET, "/api/announcements", stranger, none()).1[0]["title"],
        "No classes on Friday"
    );

    // Admin can also email it to families, students or staff, by grade level.
    let (enrollment, grade): (i64, i32) = sqlx::query_as(
        "SELECT e.id, e.grade_level_id FROM enrollments e JOIN students s ON s.id = e.student_id \
         JOIN school_years y ON y.id = e.school_year_id AND y.is_current \
         WHERE s.student_number = $1 AND e.status = 'enrolled'",
    )
    .bind(&inside)
    .fetch_one(&db)
    .await
    .unwrap();
    sqlx::query(
        "UPDATE enrollments SET guardian_email = 'learning.family@inbox.local' WHERE id = $1",
    )
    .bind(enrollment)
    .execute(&db)
    .await
    .unwrap();
    let grade = grade.to_string();
    let mailed = |to: &'static str, grades: &str| {
        [
            ("title", "Family day on Saturday"),
            ("body", "Gates open at 7:00 AM."),
            ("email_to", to),
            ("email_grades", grades),
        ]
        .map(|(k, v)| (k, v.to_owned()))
    };
    let form = |f: &[(&'static str, String); 4]| f.clone().map(|(k, v)| (k, v.leak() as &str));
    for (fields, status) in [
        (mailed("parents", ""), 400),
        (mailed("families", "seven"), 400),
    ] {
        assert_eq!(
            send_form!(srv, POST, "/api/announcements", admin, &form(&fields), None).0,
            status
        );
    }
    let in_class = form(&mailed("families", ""));
    assert_eq!(
        send_form!(srv, POST, &posts, teacher, &in_class, None).0,
        400,
        "class posts are not emailed"
    );
    let other_grade = if grade == "1" { "2" } else { "1" };
    for (grades, reached) in [(other_grade, false), (grade.as_str(), true)] {
        let fields = form(&mailed("families,staff", grades));
        assert_eq!(
            send_form!(srv, POST, "/api/announcements", admin, &fields, None).0,
            201
        );
        let mut post = Value::Null;
        for _ in 0..100 {
            post = call!(srv, GET, "/api/announcements", stranger, none()).1[0].clone();
            if post["email_done"] == true {
                break;
            }
            actix_web::rt::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        assert_eq!(post["email_done"], true, "{post}");
        assert_eq!(post["email_to"], json!(["families", "staff"]));
        assert!(post["email_total"].as_i64().unwrap() > 20, "{post}");
        let got = crate::services::email::INBOX
            .lock()
            .unwrap()
            .iter()
            .filter(|(to, body)| to == "learning.family@inbox.local" && body.contains("Gates open"))
            .count();
        assert_eq!(got, usize::from(reached), "grade {grades}");
    }
    let (_, body) = crate::services::email::INBOX
        .lock()
        .unwrap()
        .iter()
        .find(|(to, _)| to == "learning.family@inbox.local")
        .cloned()
        .unwrap();
    assert!(
        body.contains("Gates open at 7:00 AM.") && body.contains("/announcements"),
        "{body}"
    );

    // E-library: faculty submit, Admin decides, readers see only what is published.
    let long =
        "A study of reading habits of learners, with the method, results and recommendations.";
    let paper = |title| {
        [
            ("title", title),
            ("authors", "A. Cruz, B. Reyes"),
            ("abstract", long),
            ("keywords", "reading"),
            ("strand", "HUMSS"),
            ("school_year", "2025-2026"),
        ]
    };
    let library = "/api/library";
    assert_eq!(
        send_form!(srv, POST, library, student, &paper("Reading habits"), pdf).0,
        403
    );
    assert_eq!(
        send_form!(srv, POST, library, teacher, &paper("Reading habits"), None).0,
        400
    );
    assert_eq!(
        send_form!(
            srv,
            POST,
            library,
            teacher,
            &paper("Reading habits"),
            Some(&[0xFF, 0xD8, 0xFF])
        )
        .0,
        400
    );
    let (status, body) = send_form!(srv, POST, library, teacher, &paper("Reading habits"), pdf);
    assert_eq!(status, 201, "{body}");
    let entry = format!("{library}/{}", body["id"]);
    let search = "/api/library?q=reading%20habits";
    assert_eq!(call!(srv, GET, &entry, student, none()).0, 404);
    assert_eq!(
        call!(srv, GET, &format!("{entry}/file"), other, none()).0,
        404
    );
    assert_eq!(
        call!(
            srv,
            GET,
            "/api/library?q=reading%20habits&status=submitted",
            student,
            none()
        )
        .1["total"],
        0
    );
    let move_to = |s: &str, reason: &str| Some(json!({ "status": s, "reason": reason }));
    let status_path = format!("{entry}/status");
    assert_eq!(
        call!(srv, POST, &status_path, teacher, move_to("published", "")).0,
        403
    );
    assert_eq!(
        call!(srv, POST, &status_path, admin, move_to("returned", "")).0,
        400
    );
    assert_eq!(
        send_form!(srv, PUT, &entry, teacher, &paper("Too early"), None).0,
        403
    );
    assert_eq!(
        call!(
            srv,
            POST,
            &status_path,
            admin,
            move_to("returned", "Add the results")
        )
        .0,
        204
    );
    assert_eq!(
        call!(srv, GET, &entry, teacher, none()).1["reason"],
        "Add the results"
    );
    assert_eq!(
        send_form!(srv, PUT, &entry, other, &paper("Not mine"), None).0,
        404
    );
    assert_eq!(
        send_form!(
            srv,
            PUT,
            &entry,
            teacher,
            &paper("Reading habits, revised"),
            pdf
        )
        .0,
        204
    );
    assert_eq!(
        call!(srv, GET, &entry, teacher, none()).1["status"],
        "submitted"
    );
    assert_eq!(
        call!(srv, POST, &status_path, admin, move_to("published", "")).0,
        204
    );
    assert_eq!(call!(srv, GET, search, student, none()).1["total"], 1);
    assert_eq!(
        call!(srv, GET, &format!("{entry}/file"), student, none()).0,
        200
    );
    assert_eq!(call!(srv, GET, library, root, none()).0, 403);
    assert_eq!(
        send_form!(
            srv,
            PUT,
            &entry,
            admin,
            &paper("Reading habits of learners"),
            None
        )
        .0,
        204
    );
    assert_eq!(
        call!(srv, GET, &entry, student, none()).1["title"],
        "Reading habits of learners"
    );
    assert_eq!(
        call!(
            srv,
            POST,
            &status_path,
            admin,
            move_to("unpublished", "Asked by the authors")
        )
        .0,
        204
    );
    assert_eq!(call!(srv, GET, &entry, student, none()).0, 404);
    assert_eq!(call!(srv, DELETE, &entry, teacher, none()).0, 403);
    assert_eq!(call!(srv, DELETE, &entry, admin, none()).0, 204);

    // Evaluation: one answer per teacher, for one's own teachers only. Starts without the sample answers.
    for table in [
        "evaluation_answers",
        "evaluation_responses",
        "evaluation_done",
    ] {
        let open = "SELECT id FROM evaluation_forms WHERE closes_on >= current_date";
        let which = if table == "evaluation_answers" {
            format!(
                "response_id IN (SELECT id FROM evaluation_responses WHERE form_id IN ({open}))"
            )
        } else {
            format!("form_id IN ({open})")
        };
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "DELETE FROM {table} WHERE {which}"
        )))
        .execute(&db)
        .await
        .unwrap();
    }
    let (_, open, _) = call!(srv, GET, "/api/my/evaluations", student, none());
    let form = open[0].clone();
    let form_id = form["id"].as_i64().unwrap();
    let me = call!(srv, GET, "/api/auth/me", teacher, none()).1["id"]
        .as_i64()
        .unwrap();
    assert!(
        form["teachers"]
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t["teacher_id"] == me)
    );
    let answers = |score: i64| {
        let list = form["questions"].as_array().unwrap().iter();
        json!({ "answers": list.map(|q| json!({ "question_id": q["id"], "score": score })).collect::<Vec<_>>(), "comment": "Clear" })
    };
    let rate = format!("/api/my/evaluations/{form_id}/{me}");
    assert_eq!(call!(srv, POST, &rate, student, Some(answers(6))).0, 400);
    assert_eq!(
        call!(srv, POST, &rate, student, Some(json!({ "answers": [] }))).0,
        400
    );
    assert_eq!(call!(srv, POST, &rate, stranger, Some(answers(4))).0, 404);
    assert_eq!(call!(srv, POST, &rate, student, Some(answers(4))).0, 204);
    assert_eq!(call!(srv, POST, &rate, student, Some(answers(1))).0, 409);

    // The teacher waits for it to close, and sees nobody else's results.
    let result = |form: i64, teacher: i64| format!("/api/evaluations/{form}/teachers/{teacher}");
    let (_, forms, _) = call!(srv, GET, "/api/evaluations", admin, none());
    let closed = forms
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["id"] != form_id)
        .unwrap()["id"]
        .as_i64()
        .unwrap();
    assert_eq!(
        call!(srv, GET, &result(form_id, me), teacher, none()).0,
        404
    );
    let (status, own, _) = call!(srv, GET, &result(closed, me), teacher, none());
    assert_eq!(status, 200, "{own}");
    assert_eq!(call!(srv, GET, &result(closed, me), other, none()).0, 404);
    assert_eq!(call!(srv, GET, &result(closed, me), student, none()).0, 404);
    let (_, all, _) = call!(srv, GET, &result(form_id, me), admin, none());
    assert_eq!(
        (
            all["summary"]["responses"].clone(),
            all["summary"]["average"].clone()
        ),
        (json!(1), json!(4.0))
    );
    assert_eq!(all["questions"][0]["counts"], json!([0, 0, 0, 1, 0]));
    assert_eq!(call!(srv, GET, "/api/evaluations", teacher, none()).0, 403);

    // One answer alone is hidden from the teacher once the evaluation closes.
    sqlx::query("UPDATE evaluation_forms SET opens_on = opens_on - 30, closes_on = opens_on - 1 WHERE id = $1")
        .bind(form_id)
        .execute(&db)
        .await
        .unwrap();
    assert_eq!(
        call!(srv, GET, &result(form_id, me), teacher, none()).0,
        403
    );
    let (_, mine, _) = call!(srv, GET, "/api/my/evaluation-results", teacher, none());
    let last = mine
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["form"]["id"] == form_id)
        .unwrap();
    assert_eq!(
        (last["enough"].clone(), last["summary"]["average"].clone()),
        (json!(false), json!(null))
    );
    let one = format!("/api/evaluations/{form_id}");
    assert_eq!(
        call!(srv, DELETE, &one, admin, none()).0,
        400,
        "answers are kept"
    );
    let today = services::billing::today();
    let changed = json!({ "title": "Evaluation", "semester": 1, "opens_on": today, "closes_on": today, "questions": ["A new statement"] });
    assert_eq!(call!(srv, PUT, &one, admin, Some(changed)).0, 400);
}

/// Who sees a ticket, and who can move it.
#[sqlx::test]
async fn ticket_flow(db: PgPool) {
    let app = start(db, true).await;
    let srv = service!(app);
    let none = || None::<Value>;
    let root = sign_in!(srv, "root@example.test", PASSWORD);
    let owner = invite!(srv, root, "owner@example.test", "owner");
    let teacher = invite!(srv, root, "teacher@example.test", "faculty");
    let parent = invite!(srv, root, "parent@example.test", "parent");
    let fixer = invite!(srv, root, "fixer@example.test", "maintenance");
    let it = invite!(srv, root, "it@example.test", "it");
    let id_of = |v: Value| v["id"].as_i64().unwrap();
    let fixer_id = id_of(call!(srv, GET, "/api/auth/me", fixer, none()).1);
    let it_id = id_of(call!(srv, GET, "/api/auth/me", it, none()).1);

    let fields = |category| {
        [
            ("department", "maintenance"),
            ("category", category),
            ("location", "Room 101"),
            ("priority", "high"),
            ("body", "The light is broken"),
        ]
    };
    const PHOTO: Option<&[u8]> = Some(&[0xFF, 0xD8, 0xFF, 1]);
    assert_eq!(
        send_form!(
            srv,
            POST,
            "/api/tickets",
            parent,
            &fields("Electrical"),
            None
        )
        .0,
        403
    );
    assert_eq!(
        send_form!(srv, POST, "/api/tickets", teacher, &fields("Printer"), None).0,
        400,
        "an IT category"
    );
    assert_eq!(
        send_form!(
            srv,
            POST,
            "/api/tickets",
            teacher,
            &fields("Electrical"),
            Some(b"%PDF-1.7")
        )
        .0,
        400
    );
    let (status, body) = send_form!(
        srv,
        POST,
        "/api/tickets",
        teacher,
        &fields("Electrical"),
        PHOTO
    );
    assert_eq!(status, 201, "{body}");
    let path = format!("/api/tickets/{}", body["id"]);

    // The filer, the department and the Owner see it. Each department sees only its own queue.
    for (who, code) in [
        (&teacher, 200),
        (&fixer, 200),
        (&owner, 200),
        (&it, 404),
        (&root, 404),
        (&parent, 404),
    ] {
        assert_eq!(call!(srv, GET, &path, who, none()).0, code);
        assert_eq!(
            call!(srv, GET, &format!("{path}/photo"), who, none()).0,
            code
        );
    }
    let queue = "/api/tickets?status=active";
    assert_eq!(call!(srv, GET, queue, fixer, none()).1["total"], 1);
    assert_eq!(call!(srv, GET, queue, owner, none()).1["total"], 1);
    assert_eq!(call!(srv, GET, queue, it, none()).1["total"], 0);
    assert_eq!(
        call!(srv, GET, "/api/tickets?department=maintenance", it, none()).0,
        403
    );
    assert_eq!(call!(srv, GET, queue, teacher, none()).0, 403);
    assert!(
        call!(srv, GET, "/api/notifications", fixer, none())
            .1
            .to_string()
            .contains("New ticket")
    );

    let step = |s: &str, note: &str| Some(json!({ "status": s, "note": note }));
    let (assign, status) = (format!("{path}/assign"), format!("{path}/status"));
    let to = |id: i64| Some(json!({ "user_id": id, "priority": "urgent" }));
    assert_eq!(
        call!(srv, POST, &status, fixer, step("in_progress", "")).0,
        409,
        "not assigned yet"
    );
    assert_eq!(call!(srv, POST, &assign, teacher, to(fixer_id)).0, 403);
    assert_eq!(
        call!(srv, POST, &assign, fixer, to(it_id)).0,
        400,
        "not in the department"
    );
    assert_eq!(call!(srv, POST, &assign, fixer, to(fixer_id)).0, 204);
    assert_eq!(
        call!(srv, POST, &status, teacher, step("in_progress", "")).0,
        403
    );
    assert_eq!(
        call!(srv, POST, &status, fixer, step("in_progress", "")).0,
        204
    );
    let comment = format!("{path}/comments");
    let body = || Some(json!({ "body": "It also buzzes" }));
    assert_eq!(call!(srv, POST, &comment, it, body()).0, 404);
    assert_eq!(call!(srv, POST, &comment, teacher, body()).0, 204);
    assert!(
        call!(srv, GET, "/api/notifications", fixer, none())
            .1
            .to_string()
            .contains("It also buzzes")
    );
    assert_eq!(
        call!(srv, POST, &status, fixer, step("resolved", "New tube")).0,
        204
    );
    // Not fixed after all, then fixed and closed by the one who filed it.
    assert_eq!(
        call!(srv, POST, &status, teacher, step("in_progress", "")).0,
        400,
        "needs a reason"
    );
    assert_eq!(
        call!(
            srv,
            POST,
            &status,
            teacher,
            step("in_progress", "Still dark")
        )
        .0,
        204
    );
    assert_eq!(
        call!(srv, POST, &status, fixer, step("resolved", "")).0,
        204
    );
    assert_eq!(
        call!(srv, POST, &status, teacher, step("closed", "")).0,
        204
    );
    assert_eq!(call!(srv, POST, &comment, teacher, body()).0, 400);
    let view = call!(srv, GET, &path, teacher, none()).1;
    assert_eq!(
        (
            view["ticket"]["status"].clone(),
            view["ticket"]["priority"].clone()
        ),
        (json!("closed"), json!("urgent"))
    );
    assert_eq!(view["comments"].as_array().unwrap().len(), 7);
    assert_eq!(
        view["staff"],
        json!([]),
        "the staff list is for the department"
    );
    assert_eq!(
        call!(srv, GET, "/api/my/tickets", teacher, none())
            .1
            .as_array()
            .unwrap()
            .len(),
        1
    );

    // Each step is in the audit log, under the person who took it. Comments are noted, not copied.
    let log = "/api/audit-logs?area=tickets";
    assert_eq!(call!(srv, GET, log, teacher, none()).0, 403);
    let rows = call!(srv, GET, log, owner, none()).1["rows"].clone();
    let rows = rows.as_array().unwrap();
    for action in ["file", "assign", "step", "comment"] {
        let action = format!("tickets.{action}");
        let row = rows.iter().find(|r| r["action"] == action.as_str());
        assert!(
            row.is_some_and(|r| r["detail"].as_str().unwrap().starts_with("TKT-")),
            "{action} in {rows:?}"
        );
    }
}

/// Report totals agree with the pages they summarize.
#[sqlx::test]
async fn reports_add_up(db: PgPool) {
    let app = start(db.clone(), true).await;
    crate::seed::run(&app, PASSWORD.into()).await.unwrap();
    let srv = service!(app);
    let none = || None::<Value>;
    let owner = sign_in!(srv, "teresita.lacson@example.com", PASSWORD);
    let cashier = sign_in!(srv, "jocelyn.ramos@example.com", PASSWORD);
    let registrar = sign_in!(srv, "liza.mendoza@example.com", PASSWORD);
    let it = sign_in!(srv, "kevin.lim@example.com", PASSWORD);
    let sum = |rows: &Value, key: &str| -> i64 {
        rows.as_array()
            .unwrap()
            .iter()
            .map(|r| r[key].as_i64().unwrap())
            .sum()
    };
    assert_eq!(call!(srv, GET, "/api/dashboard", registrar, none()).0, 403);
    let (status, board, _) = call!(srv, GET, "/api/dashboard", owner, none());
    assert_eq!(status, 200, "{board}");

    // Enrollment, against the enrollment list.
    let year: i64 = sqlx::query_scalar("SELECT id FROM school_years WHERE is_current")
        .fetch_one(&db)
        .await
        .unwrap();
    let path = format!("/api/reports/enrollment?school_year_id={year}");
    let (_, grades, _) = call!(srv, GET, &path, registrar, none());
    assert_eq!(grades, board["enrollment"]);
    for (status, key) in [
        ("enrolled", "enrolled"),
        ("dropped", "dropped"),
        ("registered", "registered"),
    ] {
        let path = format!("/api/enrollments?school_year_id={year}&status={status}&q=");
        let listed = call!(srv, GET, &path, registrar, none()).1["total"].clone();
        assert_eq!(json!(sum(&grades, key)), listed, "{status}");
    }
    assert_eq!(
        sum(&grades, "male") + sum(&grades, "female"),
        sum(&grades, "enrolled")
    );

    // Receivables, against every statement of account.
    let (mut billed, mut paid, mut page) = (0, 0, 1);
    loop {
        let path =
            format!("/api/billing/statements?school_year_id={year}&q=&unpaid=false&page={page}");
        let rows = call!(srv, GET, &path, cashier, none()).1["rows"].clone();
        if rows.as_array().unwrap().is_empty() {
            break;
        }
        billed += sum(&rows, "total_centavos");
        paid += sum(&rows, "paid_centavos");
        page += 1;
    }
    assert!(billed > paid && paid > 0);
    assert_eq!(board["receivables"]["billed_centavos"], billed);
    assert_eq!(board["receivables"]["collected_centavos"], paid);

    // Collections: late evening in Manila belongs to that day, not to the next or previous one.
    sqlx::query("UPDATE payments SET decided_at = '2031-03-09 23:30+08' WHERE id = (SELECT min(id) FROM payments WHERE status = 'posted')")
        .execute(&db)
        .await
        .unwrap();
    let day = |d: &str| format!("/api/reports/collections?from={d}&to={d}");
    let (_, rows, _) = call!(srv, GET, &day("2031-03-09"), cashier, none());
    assert_eq!(rows.as_array().unwrap().len(), 1);
    assert_eq!(rows[0]["day"], "2031-03-09");
    assert_eq!(
        call!(srv, GET, &day("2031-03-10"), cashier, none()).1,
        json!([])
    );
    assert_eq!(
        call!(srv, GET, &day("2031-03-09"), registrar, none()).0,
        403
    );
    let long = "/api/reports/collections?from=2020-01-01&to=2026-01-01";
    assert_eq!(call!(srv, GET, long, cashier, none()).0, 400);

    // Each department reports on its own tickets.
    let today = services::billing::today();
    let path = format!(
        "/api/reports/tickets?from={}&to={today}",
        today - chrono::Days::new(60)
    );
    let (_, own, _) = call!(srv, GET, &path, it, none());
    let filed: i64 = sqlx::query_scalar("SELECT count(*) FROM tickets WHERE department = 'it'")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(sum(&own, "filed"), filed);
    assert!(
        own.as_array()
            .unwrap()
            .iter()
            .all(|r| r["department"] == "it")
    );
    let all: i64 = sqlx::query_scalar("SELECT count(*) FROM tickets")
        .fetch_one(&db)
        .await
        .unwrap();
    assert!(all > filed);
    assert_eq!(sum(&call!(srv, GET, &path, owner, none()).1, "filed"), all);
    assert_eq!(call!(srv, GET, &path, cashier, none()).0, 403);
}

#[sqlx::test]
async fn school_settings_list_what_is_missing(db: PgPool) {
    let app = start(db.clone(), true).await;
    let path = "/api/settings/status";
    // A new installation has a name to change and no school year.
    let new = crate::repositories::settings::status(&db).await.unwrap();
    assert!(!new.school_name && !new.payment_channel && !new.sections && !new.grading_rules);
    assert!(new.school_year.is_none() && new.tax_tables_saved_at.is_none());

    crate::seed::run(&app, PASSWORD.into()).await.unwrap();
    let srv = service!(app);
    let admin = sign_in!(srv, "ramon.bautista@example.com", PASSWORD);
    let registrar = sign_in!(srv, "liza.mendoza@example.com", PASSWORD);
    assert_eq!(call!(srv, GET, path, NONE, None::<Value>).0, 401);
    assert_eq!(call!(srv, GET, path, registrar, None::<Value>).0, 403);
    let (status, s, _) = call!(srv, GET, path, admin, None::<Value>);
    assert_eq!(status, 200, "{s}");
    for key in [
        "sections",
        "due_dates",
        "enrollment_period",
        "holidays",
        "grading_rules",
    ] {
        assert_eq!(s[key], true, "{key}: {s}");
    }
    assert_eq!(s["grades_without_fees"], json!([]));

    // Fees and rules are those of the current school year.
    sqlx::raw_sql(
        "DELETE FROM fee_items WHERE grade_level_id = (SELECT id FROM grade_levels WHERE name = 'Grade 7') \
           AND school_year_id = (SELECT id FROM school_years WHERE is_current); \
         UPDATE school_years SET grading_rules_id = 2 WHERE is_current",
    )
    .execute(&db)
    .await
    .unwrap();
    let (_, s, _) = call!(srv, GET, path, admin, None::<Value>);
    assert_eq!(s["grades_without_fees"], json!(["Grade 7"]));
    assert_eq!(s["grading_rules"], false);

    // Photos of the campus are removed one at a time.
    sqlx::query(
        "UPDATE settings SET cover_urls = '{https://example.com/a.jpg,https://example.com/b.jpg}'",
    )
    .execute(&db)
    .await
    .unwrap();
    let cover = "/api/settings/cover?url=https://example.com/a.jpg";
    assert_eq!(call!(srv, DELETE, cover, registrar, None::<Value>).0, 403);
    assert_eq!(call!(srv, DELETE, cover, admin, None::<Value>).0, 204);
    assert_eq!(call!(srv, DELETE, cover, admin, None::<Value>).0, 404);
    let school = call!(srv, GET, "/api/public/settings", NONE, None::<Value>).1;
    assert_eq!(school["cover_urls"], json!(["https://example.com/b.jpg"]));

    // The public sees a draft of the privacy notice until the school approves one.
    let public = "/api/public/privacy";
    let private = "/api/settings/privacy";
    let notice = |text: String| Some(json!({ "notice": text }));
    assert_eq!(s["privacy_notice"], false);
    let (status, body, _) = call!(srv, GET, public, NONE, None::<Value>);
    assert_eq!((status, &body["approved_on"]), (200, &Value::Null));
    let text = "What the school keeps. ".repeat(10);
    assert_eq!(
        call!(srv, PUT, private, registrar, notice(text.clone())).0,
        403
    );
    assert_eq!(
        call!(srv, PUT, private, admin, notice(" ".repeat(200))).0,
        400
    );
    assert_eq!(call!(srv, PUT, private, admin, notice(text.clone())).0, 204);
    let (_, body, _) = call!(srv, GET, public, NONE, None::<Value>);
    assert_eq!(body["notice"], text.trim());
    assert!(body["approved_on"].is_string());
    assert_eq!(
        call!(srv, GET, path, admin, None::<Value>).1["privacy_notice"],
        true
    );
}

#[sqlx::test]
async fn schools_choose_their_grade_levels(db: PgPool) {
    let app = start(db.clone(), true).await;
    // Levels that are off and were never used are not offered to staff either.
    use crate::repositories::setup;
    setup::set_offered(&db, &[7], None).await.unwrap();
    assert_eq!(setup::known_grade_levels(&db).await.unwrap().len(), 1);
    setup::set_offered(&db, &(-2..=12).collect::<Vec<_>>(), None)
        .await
        .unwrap();
    crate::seed::run(&app, PASSWORD.into()).await.unwrap();
    let srv = service!(app);
    let admin = sign_in!(srv, "ramon.bautista@example.com", PASSWORD);
    let registrar = sign_in!(srv, "liza.mendoza@example.com", PASSWORD);
    let path = "/api/setup/grade-levels";
    let offer = |ids: Vec<i32>| Some(json!({ "offered": ids }));

    let (status, levels, _) = call!(srv, GET, path, registrar, None::<Value>);
    assert_eq!(status, 200);
    let names: Vec<_> = levels
        .as_array()
        .unwrap()
        .iter()
        .map(|g| g["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names[..4],
        ["Nursery", "Kinder 1", "Kinder 2 (Prep)", "Grade 1"]
    );
    assert!(levels[2]["students"].as_i64().unwrap() > 0);
    assert_eq!(call!(srv, PUT, path, registrar, offer(vec![7])).0, 403);
    assert_eq!(call!(srv, PUT, path, admin, offer(vec![])).0, 400);
    assert_eq!(call!(srv, PUT, path, admin, offer(vec![99])).0, 400);

    // A Junior High School only.
    assert_eq!(
        call!(srv, PUT, path, admin, offer((7..=10).collect())).0,
        204
    );
    let public = call!(srv, GET, "/api/public/enrollment", NONE, None::<Value>).1;
    assert_eq!(public["grade_levels"].as_array().unwrap().len(), 4);
    let apply = |grade: i32| {
        json!({
            "last_name": "Reyes", "first_name": "Ana", "middle_name": "", "suffix": "", "sex": "female",
            "birthdate": "2013-05-05", "lrn": "", "student_email": null, "address": "12 Mabini St., Marikina City",
            "grade_level_id": grade, "strand": null, "kind": "new", "previous_school": "",
            "guardian_name": "Lorna Reyes", "guardian_relationship": "Mother", "guardian_email": "lorna.reyes@example.com",
            "guardian_phone": "0917 123 4567", "consent": true
        })
    };
    let (status, body, _) = call!(srv, POST, "/api/public/applications", NONE, Some(apply(0)));
    assert_eq!(status, 400);
    assert_eq!(body["error"], "The school does not offer this grade level");
    assert_eq!(
        call!(srv, POST, "/api/public/applications", NONE, Some(apply(8))).0,
        201
    );

    let year: i64 = sqlx::query_scalar("SELECT id FROM school_years WHERE is_current")
        .fetch_one(&db)
        .await
        .unwrap();
    let section = |grade: i32| {
        Some(
            json!({ "school_year_id": year, "grade_level_id": grade, "name": format!("New {grade}"),
        "strand": null, "capacity": 30, "adviser_id": null }),
        )
    };
    assert_eq!(
        call!(srv, POST, "/api/setup/sections", admin, section(1)).0,
        400
    );
    assert_eq!(
        call!(srv, POST, "/api/setup/sections", admin, section(7)).0,
        201
    );

    // Staff still find the levels that have records.
    let lookups = call!(srv, GET, "/api/setup/lookups", registrar, None::<Value>).1;
    let ids: Vec<_> = lookups["grade_levels"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| g["id"].as_i64().unwrap())
        .collect();
    assert_eq!(ids, (-2..=12).collect::<Vec<i64>>());

    // Nobody in Grade 10 is asked to re-enroll into a Grade 11 the school does not have.
    let parents: Vec<(String, i64)> = sqlx::query_as(
        "SELECT u.email, e.grade_level_id::bigint FROM enrollments e JOIN student_guardians g ON g.student_id = e.student_id \
         JOIN users u ON u.id = g.user_id WHERE e.status = 'enrolled' AND e.school_year_id = $1 AND e.grade_level_id = 10 LIMIT 1",
    )
    .bind(year)
    .fetch_all(&db)
    .await
    .unwrap();
    let parent = sign_in!(srv, &parents[0].0, PASSWORD);
    let mine = call!(srv, GET, "/api/my/students", parent, None::<Value>).1;
    assert!(
        mine.as_array()
            .unwrap()
            .iter()
            .all(|s| s["can_enroll"]["grade_level"] != "Grade 11"),
        "{mine}"
    );

    // The strands work the same way.
    let strands = |list: &[&str]| {
        Some(json!({ "offered": (-2..=12).collect::<Vec<i32>>(), "strands": list }))
    };
    assert_eq!(call!(srv, PUT, path, admin, strands(&[])).0, 400);
    assert_eq!(call!(srv, PUT, path, admin, strands(&["ARTS"])).0, 400);
    assert_eq!(
        call!(srv, PUT, path, admin, strands(&["ABM", "STEM"])).0,
        204
    );
    let school = call!(srv, GET, "/api/public/settings", NONE, None::<Value>).1;
    assert_eq!(school["strands"], json!(["STEM", "ABM"]));
    let mut senior = apply(11);
    senior["lrn"] = json!("");
    senior["strand"] = json!("HUMSS");
    let (status, body, _) = call!(
        srv,
        POST,
        "/api/public/applications",
        NONE,
        Some(senior.clone())
    );
    assert_eq!(status, 400);
    assert_eq!(body["error"], "The school does not offer this strand");
    senior["strand"] = json!("ABM");
    assert_eq!(
        call!(srv, POST, "/api/public/applications", NONE, Some(senior)).0,
        201
    );

    // The sample school has a full class in each preschool level, and they can be turned on again.
    assert_eq!(
        call!(srv, PUT, path, admin, offer((-2..=12).collect())).0,
        204
    );
    let levels = call!(srv, GET, path, admin, None::<Value>).1;
    for n in [0, 1] {
        assert_eq!(levels[n]["sections"], 1, "{levels}");
        assert_eq!(levels[n]["students"], 18, "{levels}");
        assert_eq!(levels[n]["offered"], true);
    }
}

#[sqlx::test]
async fn printed_records_and_grading_rules(db: PgPool) {
    let app = start(db.clone(), true).await;
    crate::seed::run(&app, PASSWORD.into()).await.unwrap();
    let srv = service!(app);
    let admin = sign_in!(srv, "ramon.bautista@example.com", PASSWORD);
    let registrar = sign_in!(srv, "liza.mendoza@example.com", PASSWORD);
    let teacher = sign_in!(srv, "jose.morales@example.com", PASSWORD);

    // Form 137 lists every school year, the earliest first, with who signs it.
    let student: i64 = sqlx::query_scalar(
        "SELECT student_id FROM enrollments WHERE status = 'enrolled' AND grade_level_id > 7 \
         GROUP BY student_id HAVING count(*) = 2 ORDER BY 1 LIMIT 1",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    let path = format!("/api/students/{student}/records");
    assert_eq!(call!(srv, GET, &path, NONE, None::<Value>).0, 401);
    assert_eq!(call!(srv, GET, &path, teacher, None::<Value>).0, 403);
    assert_eq!(
        call!(
            srv,
            GET,
            "/api/students/999999/records",
            registrar,
            None::<Value>
        )
        .0,
        404
    );
    let signs = json!({
        "deped_school_id": "401234", "deped_region": "NCR", "deped_division": "Pasig City", "deped_district": "",
        "head_name": "Amelia Santos", "head_title": "School Principal", "registrar_name": "Liza Mendoza"
    });
    let settings = "/api/settings/records";
    assert_eq!(
        call!(srv, PUT, settings, registrar, Some(signs.clone())).0,
        403
    );
    assert_eq!(call!(srv, PUT, settings, admin, Some(signs)).0, 204);
    let (status, records, _) = call!(srv, GET, &path, registrar, None::<Value>);
    assert_eq!(status, 200, "{records}");
    assert_eq!(records["school"]["head_name"], "Amelia Santos");
    let years = records["years"].as_array().unwrap();
    assert_eq!(years.len(), 2);
    let (before, now) = (&years[0]["learner"], &years[1]["learner"]);
    assert!(before["school_year"].as_str() < now["school_year"].as_str());
    assert_eq!(
        before["grade_level_id"].as_i64().unwrap() + 1,
        now["grade_level_id"].as_i64().unwrap()
    );
    assert!(
        years[0]["subjects"]
            .as_array()
            .unwrap()
            .iter()
            .all(|s| s["final_grade"].as_i64().is_some()),
        "last year's grades are complete"
    );

    // The rules of 2015 are fixed. The newer set is provisional until someone confirms it.
    let (_, lookups, _) = call!(srv, GET, "/api/setup/lookups", admin, None::<Value>);
    let rules = lookups["grading_rules"].as_array().unwrap();
    assert_eq!(
        (
            rules[0]["provisional"].as_bool(),
            rules[1]["provisional"].as_bool()
        ),
        (Some(false), Some(true))
    );
    let body = |ww: i32| {
        Some(json!({
            "passing_initial": 7500, "confirmed": true,
            "weights": [{ "grading_group": "languages", "ww": ww, "pt": 50, "qa": 25 }]
        }))
    };
    let put = |id: i32| format!("/api/setup/grading-rules/{id}");
    assert_eq!(call!(srv, PUT, &put(2), teacher, body(25)).0, 403);
    assert_eq!(call!(srv, PUT, &put(1), admin, body(25)).0, 400);
    assert_eq!(
        call!(srv, PUT, &put(2), admin, body(30)).0,
        400,
        "adds up to 105"
    );
    assert_eq!(call!(srv, PUT, &put(2), admin, body(25)).0, 204);

    // A year with class records keeps its rules.
    let year = lookups["school_years"]
        .as_array()
        .unwrap()
        .iter()
        .find(|y| y["is_current"] == true)
        .unwrap();
    let mut changed = year.clone();
    changed["grading_rules_id"] = json!(2);
    let url = format!("/api/setup/school-years/{}", year["id"]);
    let (status, body, _) = call!(srv, PUT, &url, admin, Some(changed));
    assert!(
        status == 400 && body["error"].as_str().unwrap().contains("grading rules"),
        "{status} {body}"
    );
    // Under the other set, the class record shows its weights and its passing mark.
    sqlx::query("UPDATE school_years SET grading_rules_id = 2 WHERE is_current")
        .execute(&db)
        .await
        .unwrap();
    let offering: i64 = sqlx::query_scalar(
        "SELECT o.id FROM class_offerings o JOIN subjects s ON s.id = o.subject_id JOIN sections c ON c.id = o.section_id \
         JOIN school_years y ON y.id = c.school_year_id WHERE y.is_current AND s.code = 'FIL7' ORDER BY o.id LIMIT 1",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    let sheet = format!("/api/grade-sheets/{offering}/4");
    let (_, view, _) = call!(srv, GET, &sheet, teacher, None::<Value>);
    assert_eq!(view["weights"], json!([25, 50, 25]));
    let id = view["rows"][0]["enrollment_id"].clone();
    let scores = json!({
        "ww_max": 20, "pt_max": 50, "qa_max": 50,
        "entries": [{ "enrollment_id": id, "ww": 16, "pt": 40, "qa": 42 }]
    });
    let (status, view, _) = call!(srv, PUT, &sheet, teacher, Some(scores));
    assert_eq!(status, 200, "{view}");
    let row = view["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["enrollment_id"] == id)
        .unwrap();
    // 80% of 25, 80% of 50 and 84% of 25 is 81.00, and with a passing mark of 75 it stays an 81.
    assert_eq!(
        (row["initial_grade"].as_i64(), row["grade"].as_i64()),
        (Some(8100), Some(81))
    );

    // The additions to the sample school go in once.
    let tickets = || sqlx::query_scalar::<_, i64>("SELECT count(*) FROM tickets").fetch_one(&db);
    let before = tickets().await.unwrap();
    crate::seed::add_more(&app).await.unwrap();
    assert_eq!(tickets().await.unwrap(), before);
    sqlx::query(
        "INSERT INTO users (email, full_name) VALUES ('teacher@school.edu.ph', 'Real Teacher')",
    )
    .execute(&db)
    .await
    .unwrap();
    assert!(crate::seed::add_more(&app).await.is_err());
}

#[sqlx::test]
async fn preschool_is_reported_on_a_checklist(db: PgPool) {
    let app = start(db.clone(), true).await;
    crate::seed::run(&app, PASSWORD.into()).await.unwrap();
    let srv = service!(app);
    let adviser = sign_in!(srv, "luzviminda.marquez@example.com", PASSWORD);
    let other = sign_in!(srv, "rosario.abad@example.com", PASSWORD);
    let registrar = sign_in!(srv, "liza.mendoza@example.com", PASSWORD);
    let admin = sign_in!(srv, "ramon.bautista@example.com", PASSWORD);
    let none = || None::<Value>;
    let section: i64 = sqlx::query_scalar(
        "SELECT s.id FROM sections s JOIN school_years y ON y.id = s.school_year_id WHERE y.is_current AND s.grade_level_id = -1",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    // Start from a clean quarter, whatever day the sample was made.
    sqlx::raw_sql(
        "DELETE FROM checklists; DELETE FROM checklist_ratings; DELETE FROM checklist_remarks",
    )
    .execute(&db)
    .await
    .unwrap();
    let path = format!("/api/sections/{section}/checklist/1");
    assert_eq!(call!(srv, GET, &path, other, none()).0, 404);
    assert_eq!(
        call!(
            srv,
            GET,
            &format!("/api/sections/{section}/checklist/5"),
            adviser,
            none()
        )
        .0,
        400
    );
    let (status, v, _) = call!(srv, GET, &path, adviser, none());
    assert_eq!(status, 200, "{v}");
    assert_eq!(
        (&v["status"], &v["can_edit"]),
        (&json!("not_started"), &json!(true))
    );
    let items: Vec<String> = v["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["id"].to_string())
        .collect();
    let learners: Vec<i64> = v["learners"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["enrollment_id"].as_i64().unwrap())
        .collect();
    assert!(items.len() > 10 && learners.len() > 10);

    let all = |r: &str| {
        items
            .iter()
            .map(|i| (i.clone(), json!(r)))
            .collect::<serde_json::Map<_, _>>()
    };
    let body = |ratings: serde_json::Map<String, Value>| {
        Some(json!({ "ratings": ratings, "remarks": "Reads well." }))
    };
    let one = |id: i64| format!("{path}/learners/{id}");
    assert_eq!(
        call!(srv, PUT, &one(learners[0]), registrar, body(all("C"))).0,
        403
    );
    assert_eq!(
        call!(srv, PUT, &one(learners[0]), adviser, body(all("A"))).0,
        400
    );
    assert_eq!(call!(srv, PUT, &one(0), adviser, body(all("C"))).0, 400);
    let mut partly = all("D");
    partly.remove(&items[0]);
    assert_eq!(
        call!(srv, PUT, &one(learners[0]), adviser, body(partly)).0,
        204
    );
    for id in &learners[1..] {
        assert_eq!(call!(srv, PUT, &one(*id), adviser, body(all("C"))).0, 204);
    }
    let submit = format!("{path}/submit");
    let (status, e, _) = call!(srv, POST, &submit, adviser, none());
    assert_eq!(
        (status, &e["error"]),
        (400, &json!("1 learner has skills that are not rated yet"))
    );
    assert_eq!(
        call!(srv, PUT, &one(learners[0]), adviser, body(all("D"))).0,
        204
    );
    assert_eq!(call!(srv, POST, &submit, adviser, none()).0, 204);
    assert_eq!(
        call!(srv, PUT, &one(learners[0]), adviser, body(all("C"))).0,
        400
    );

    // Families see it only after the Registrar releases it.
    let card = format!("/api/report-cards/{}", learners[0]);
    let parent = crate::repositories::billing::family_user_ids(&db, learners[0])
        .await
        .unwrap()[0];
    let email: String = sqlx::query_scalar("SELECT coalesce(email, (SELECT student_number FROM students WHERE user_id = users.id)) FROM users WHERE id = $1")
        .bind(parent)
        .fetch_one(&db)
        .await
        .unwrap();
    sqlx::query("UPDATE users SET password_hash = (SELECT password_hash FROM users WHERE email = 'ramon.bautista@example.com') WHERE id = $1")
        .bind(parent)
        .execute(&db)
        .await
        .unwrap();
    let family = sign_in!(srv, &email, PASSWORD);
    assert_eq!(
        call!(srv, GET, &card, family, none()).1["checklist"]["skills"],
        json!([])
    );
    assert_eq!(
        call!(srv, POST, &format!("{path}/release"), adviser, none()).0,
        403
    );
    sqlx::query(
        "UPDATE enrollments SET guardian_email = 'checklist.family@inbox.local' WHERE id = $1",
    )
    .bind(learners[0])
    .execute(&db)
    .await
    .unwrap();
    assert_eq!(
        call!(srv, POST, &format!("{path}/release"), registrar, none()).0,
        204
    );
    let mail = emailed("checklist.family@inbox.local").await;
    assert!(
        mail.len() == 1 && mail[0].contains("progress of"),
        "{mail:?}"
    );
    let (_, c, _) = call!(srv, GET, &card, family, none());
    assert_eq!(
        c["checklist"]["skills"].as_array().unwrap().len(),
        items.len()
    );
    assert_eq!(
        c["checklist"]["skills"][0]["ratings"],
        json!(["D", null, null, null])
    );
    assert_eq!(c["checklist"]["remarks"], json!([[1, "Reads well."]]));
    let year: i64 = sqlx::query_scalar("SELECT id FROM school_years WHERE is_current")
        .fetch_one(&db)
        .await
        .unwrap();
    let (_, list, _) = call!(
        srv,
        GET,
        &format!("/api/grades/checklists?school_year_id={year}&quarter=1"),
        registrar,
        none()
    );
    let row = list
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["section_id"] == section)
        .unwrap();
    assert_eq!(
        (&row["status"], &row["rated"]),
        (&json!("released"), &json!(learners.len()))
    );

    // A skill taken off the list stays where it was rated; returning hides the quarter again.
    let keep: Vec<Value> = v["items"].as_array().unwrap()[1..]
        .iter()
        .map(|i| json!({ "id": i["id"], "area": i["area"], "skill": i["skill"] }))
        .chain([json!({ "area": "Mathematics", "skill": "Counts to 12" })])
        .collect();
    let list = "/api/setup/checklists/-1";
    assert_eq!(
        call!(srv, PUT, list, registrar, Some(json!({ "items": keep }))).0,
        403
    );
    assert_eq!(
        call!(
            srv,
            PUT,
            "/api/setup/checklists/7",
            admin,
            Some(json!({ "items": keep }))
        )
        .0,
        400
    );
    assert_eq!(
        call!(srv, PUT, list, admin, Some(json!({ "items": keep }))).0,
        204
    );
    let (_, c, _) = call!(srv, GET, &card, family, none());
    assert_eq!(
        c["checklist"]["skills"].as_array().unwrap().len(),
        items.len() + 1
    );
    let back = Some(json!({ "reason": "Check the first skill" }));
    assert_eq!(
        call!(srv, POST, &format!("{path}/return"), registrar, back).0,
        204
    );
    assert_eq!(
        call!(srv, GET, &card, family, none()).1["checklist"]["skills"],
        json!([])
    );
    assert_eq!(call!(srv, GET, &path, adviser, none()).1["can_edit"], true);
}

/// The public website: pages, news and the front page, edited by the Owner and Admins.
#[sqlx::test]
async fn public_website(db: PgPool) {
    let app = start(db.clone(), false).await;
    let srv = service!(app);
    let root = sign_in!(srv, "root@example.test", PASSWORD);
    let owner = invite!(srv, root, "owner@example.test", "owner");
    let admin = invite!(srv, root, "admin@example.test", "admin");
    let registrar = invite!(srv, root, "registrar@example.test", "registrar");

    let (status, front, _) = call!(srv, GET, "/api/public/site", NONE, None::<Value>);
    assert_eq!(status, 200);
    assert_eq!(
        front,
        json!({ "menu": [], "home": null, "news": [], "featured": [] })
    );
    assert_eq!(
        call!(srv, GET, "/api/site/pages", registrar, None::<Value>).0,
        403
    );
    assert_eq!(
        call!(srv, GET, "/api/site/pages", NONE, None::<Value>).0,
        401
    );

    let png = [
        &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A][..],
        &[5; 32],
    ]
    .concat();
    let (content_type, body) = multipart(&[], Some(&png));
    let res = test::call_service(
        &srv,
        test::TestRequest::post()
            .uri("/api/site/images")
            .cookie(Cookie::clone(owner.as_ref().unwrap()))
            .insert_header(("content-type", content_type))
            .set_payload(body)
            .to_request(),
    )
    .await;
    assert_eq!(res.status().as_u16(), 200);
    let uploaded: Value = serde_json::from_slice(&test::read_body(res).await).unwrap();
    let photo = uploaded["url"].as_str().unwrap().to_owned();

    let facilities = json!({
        "kind": "page", "title": " Our Facilities ", "summary": "Labs, library and the covered court.",
        "blocks": [
            { "type": "text", "text": "## Science laboratory\r\nOpened in June." },
            { "type": "text", "text": "   " },
            { "type": "image", "url": photo, "caption": "The laboratory" }
        ],
        "published": true, "in_menu": true, "on_front": true
    });
    let (status, made, _) = call!(
        srv,
        POST,
        "/api/site/pages",
        owner,
        Some(facilities.clone())
    );
    assert_eq!(status, 201, "{made}");
    assert_eq!(made["slug"], "our-facilities");
    let facilities_id = made["id"].as_i64().unwrap();
    // The same title gets its own address. Admins edit too.
    let draft =
        json!({ "kind": "page", "title": "Our Facilities", "blocks": [], "published": false });
    let (status, second, _) = call!(srv, POST, "/api/site/pages", admin, Some(draft));
    assert_eq!(status, 201);
    assert_eq!(second["slug"], "our-facilities-2");
    // Only images uploaded here, and no second front page.
    let outside = json!({ "kind": "page", "title": "Elsewhere", "published": true,
        "blocks": [{ "type": "image", "url": "https://example.test/a.png" }] });
    assert_eq!(
        call!(srv, POST, "/api/site/pages", owner, Some(outside)).0,
        400
    );
    let home = json!({ "kind": "home", "title": "Another", "blocks": [], "published": true });
    assert_eq!(
        call!(srv, POST, "/api/site/pages", owner, Some(home)).0,
        400
    );
    assert_eq!(
        call!(srv, POST, "/api/site/pages", registrar, Some(facilities)).0,
        403
    );

    let (status, page, _) = call!(
        srv,
        GET,
        "/api/public/pages/our-facilities",
        NONE,
        None::<Value>
    );
    assert_eq!(status, 200);
    assert_eq!(page["title"], "Our Facilities");
    assert_eq!(
        page["blocks"].as_array().unwrap().len(),
        2,
        "empty text is dropped"
    );
    assert_eq!(
        page["blocks"][0]["text"],
        "## Science laboratory\nOpened in June."
    );
    assert_eq!(
        call!(
            srv,
            GET,
            "/api/public/pages/our-facilities-2",
            NONE,
            None::<Value>
        )
        .0,
        404
    );
    assert_eq!(
        call!(srv, GET, "/api/public/pages/home", NONE, None::<Value>).0,
        404
    );

    let news = json!({ "kind": "news", "title": "Enrollment for 2027-2028 opens", "blocks": [], "published": true, "in_menu": true });
    let (status, post, _) = call!(srv, POST, "/api/site/pages", owner, Some(news));
    assert_eq!(status, 201);
    let (_, front, _) = call!(srv, GET, "/api/public/site", NONE, None::<Value>);
    assert_eq!(
        front["menu"],
        json!([{ "slug": "our-facilities", "title": "Our Facilities" }])
    );
    assert_eq!(front["featured"][0]["image"], json!(photo));
    assert_eq!(front["news"][0]["slug"], post["slug"]);
    assert!(front["news"][0]["published_on"].is_string());
    assert_eq!(front["news"][0]["in_menu"], false);
    assert_eq!(front["home"], Value::Null);

    // The front page's own section shows once it has text and is published.
    let (_, all, _) = call!(srv, GET, "/api/site/pages", owner, None::<Value>);
    assert_eq!(all.as_array().unwrap().len(), 4);
    assert_eq!(all[0]["kind"], "home");
    let home_id = all[0]["id"].as_i64().unwrap();
    let words = json!({ "title": "About the school", "published": true,
        "blocks": [{ "type": "text", "text": "Founded in 1968." }] });
    assert_eq!(
        call!(
            srv,
            PUT,
            &format!("/api/site/pages/{home_id}"),
            owner,
            Some(words)
        )
        .0,
        204
    );
    let (_, front, _) = call!(srv, GET, "/api/public/site", NONE, None::<Value>);
    assert_eq!(front["home"]["blocks"][0]["text"], "Founded in 1968.");
    assert_eq!(
        call!(
            srv,
            DELETE,
            &format!("/api/site/pages/{home_id}"),
            owner,
            None::<Value>
        )
        .0,
        404
    );

    // A photo taken out of the page is deleted.
    let fewer = json!({ "title": "Our Facilities", "published": true, "in_menu": true,
        "blocks": [{ "type": "text", "text": "Labs." }] });
    assert_eq!(
        call!(
            srv,
            PUT,
            &format!("/api/site/pages/{facilities_id}"),
            owner,
            Some(fewer)
        )
        .0,
        204
    );
    let gone = test::call_service(&srv, test::TestRequest::get().uri(&photo).to_request()).await;
    assert_eq!(gone.status().as_u16(), 404);

    // Pages are put in order, all of them at once.
    let second_id = second["id"].as_i64().unwrap();
    let path = "/api/site/order";
    assert_eq!(
        call!(srv, PUT, path, owner, Some(json!({ "ids": [second_id] }))).0,
        400
    );
    assert_eq!(
        call!(
            srv,
            PUT,
            path,
            owner,
            Some(json!({ "ids": [second_id, facilities_id] }))
        )
        .0,
        204
    );
    let (_, all, _) = call!(srv, GET, "/api/site/pages", owner, None::<Value>);
    assert_eq!(all[1]["id"], second_id);

    assert_eq!(
        call!(
            srv,
            DELETE,
            &format!("/api/site/pages/{second_id}"),
            admin,
            None::<Value>
        )
        .0,
        204
    );
    assert_eq!(
        call!(
            srv,
            GET,
            &format!("/api/site/pages/{second_id}"),
            owner,
            None::<Value>
        )
        .0,
        404
    );
    let logged: i64 =
        sqlx::query_scalar("SELECT count(*) FROM audit_logs WHERE action LIKE 'site.%'")
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(logged, 7);
}

/// The Superadmin saves the whole database to a file and puts it back.
#[sqlx::test]
async fn database_backup_and_restore(db: PgPool) {
    let app = start(db.clone(), false).await;
    let srv = service!(app);
    let root = sign_in!(srv, "root@example.test", PASSWORD);
    let owner = invite!(srv, root, "owner@example.test", "owner");
    let branding = |name: &str| {
        json!({ "school_name": name, "address": "", "contact_email": "", "contact_phone": "",
                "accent_color": "#1f5c43", "second_color": "#f2b632" })
    };
    assert_eq!(
        call!(
            srv,
            PUT,
            "/api/settings/branding",
            owner,
            Some(branding("Before School"))
        )
        .0,
        204
    );

    let get = |who: &Option<Cookie<'static>>| {
        let mut req = test::TestRequest::get().uri("/api/database/export");
        if let Some(c) = who {
            req = req.cookie(Cookie::clone(c));
        }
        req.to_request()
    };
    assert_eq!(
        test::call_service(&srv, get(&owner))
            .await
            .status()
            .as_u16(),
        403
    );
    let res = test::call_service(&srv, get(&root)).await;
    assert_eq!(res.status().as_u16(), 200);
    assert!(
        res.headers()
            .get("content-disposition")
            .unwrap()
            .to_str()
            .unwrap()
            .contains("sis-backup-")
    );
    let backup = test::read_body(res).await.to_vec();

    // Changes made after the backup.
    assert_eq!(
        call!(
            srv,
            PUT,
            "/api/settings/branding",
            owner,
            Some(branding("After School"))
        )
        .0,
        204
    );
    let _later = invite!(srv, root, "later@example.test", "registrar");
    let users = || async {
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM users")
            .fetch_one(&db)
            .await
            .unwrap()
    };
    let before = users().await;

    let put = |who: &Option<Cookie<'static>>, bytes: Vec<u8>| {
        let mut req = test::TestRequest::post()
            .uri("/api/database/restore")
            .insert_header(("content-type", "application/octet-stream"))
            .set_payload(bytes);
        if let Some(c) = who {
            req = req.cookie(Cookie::clone(c));
        }
        req.to_request()
    };
    assert_eq!(
        test::call_service(&srv, put(&owner, backup.clone()))
            .await
            .status()
            .as_u16(),
        403
    );
    // A damaged or cut-off file changes nothing.
    for bad in [
        b"not a backup".to_vec(),
        backup[..backup.len() / 2].to_vec(),
    ] {
        let res = test::call_service(&srv, put(&root, bad)).await;
        assert_eq!(res.status().as_u16(), 400);
    }
    assert_eq!(users().await, before);
    // Nor does one from another version of the database.
    let other = {
        use std::io::{Read, Write};
        let mut text = String::new();
        flate2::read::MultiGzDecoder::new(&backup[..])
            .read_to_string(&mut text)
            .unwrap();
        let text = text.replacen("{\"migration\":", "{\"migration\":1", 1);
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        gz.write_all(text.as_bytes()).unwrap();
        gz.finish().unwrap()
    };
    let res = test::call_service(&srv, put(&root, other)).await;
    assert_eq!(res.status().as_u16(), 400);
    let body: Value = serde_json::from_slice(&test::read_body(res).await).unwrap();
    assert!(
        body["error"]
            .as_str()
            .unwrap()
            .contains("different version"),
        "{body}"
    );

    let res = test::call_service(&srv, put(&root, backup)).await;
    let status = res.status().as_u16();
    let body: Value = serde_json::from_slice(&test::read_body(res).await).unwrap();
    assert_eq!(status, 200, "{body}");
    assert_eq!(users().await, before - 1);
    let (_, public, _) = call!(srv, GET, "/api/public/settings", NONE, None::<Value>);
    assert_eq!(public["school_name"], "Before School");
    // Maintenance stays on until the Superadmin has checked.
    assert_eq!(public["maintenance_on"], true);
    assert_eq!(call!(srv, GET, "/api/auth/me", owner, None::<Value>).0, 503);
    let off = json!({ "on": false, "message": "" });
    assert_eq!(
        call!(srv, PUT, "/api/settings/maintenance", root, Some(off)).0,
        204
    );
    // New records carry on after the restored ones.
    let _again = invite!(srv, root, "later@example.test", "registrar");
    let restored: i64 =
        sqlx::query_scalar("SELECT count(*) FROM audit_logs WHERE action = 'database.restore'")
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(restored, 1);
}

/// Cash paid at the window that the Cashier has not recorded yet: the family says so,
/// with no receipt needed, and the Cashier posts what was actually counted.
#[sqlx::test]
async fn cash_paid_at_the_window(db: PgPool) {
    let app = start(db.clone(), true).await;
    crate::seed::run(&app, PASSWORD.into()).await.unwrap();
    let srv = service!(app);
    let parent = sign_in!(srv, "maricel.delacruz@example.com", PASSWORD);
    let cashier = sign_in!(srv, "jocelyn.ramos@example.com", PASSWORD);
    let parent_id: i64 =
        sqlx::query_scalar("SELECT id FROM users WHERE email = 'maricel.delacruz@example.com'")
            .fetch_one(&db)
            .await
            .unwrap();
    let mut account = None;
    let ids: Vec<i64> = sqlx::query_scalar(
        "SELECT e.id FROM enrollments e JOIN student_guardians g ON g.student_id = e.student_id \
         WHERE g.user_id = $1 AND e.status IN ('registered', 'enrolled') ORDER BY e.id",
    )
    .bind(parent_id)
    .fetch_all(&db)
    .await
    .unwrap();
    for id in ids {
        let (_, soa, _) = call!(
            srv,
            GET,
            &format!("/api/statements/{id}"),
            parent,
            None::<Value>
        );
        let open =
            soa["balance_centavos"].as_i64().unwrap() - soa["pending_centavos"].as_i64().unwrap();
        if open > 200_000 {
            account = Some((id, soa["balance_centavos"].as_i64().unwrap()));
            break;
        }
    }
    let (id, balance) = account.expect("a sample child with a balance");
    let statement = format!("/api/statements/{id}");

    let told = [
        ("method", "onsite"),
        ("amount_centavos", "200000"),
        ("reference", "OR 4521"),
    ];
    let (content_type, body) = multipart(&told, None);
    let res = test::call_service(
        &srv,
        test::TestRequest::post()
            .uri(&format!("{statement}/payments"))
            .cookie(Cookie::clone(parent.as_ref().unwrap()))
            .insert_header(("content-type", content_type))
            .set_payload(body)
            .to_request(),
    )
    .await;
    assert_eq!(res.status().as_u16(), 201);
    let claim: Value = serde_json::from_slice(&test::read_body(res).await).unwrap();
    let post = format!("/api/payments/{}/post", claim["id"]);
    // Bank and QR payments still need their receipt.
    let bank = [
        ("method", "bank"),
        ("amount_centavos", "1000"),
        ("reference", "BDO-1234"),
    ];
    let (content_type, body) = multipart(&bank, None);
    let res = test::call_service(
        &srv,
        test::TestRequest::post()
            .uri(&format!("{statement}/payments"))
            .cookie(Cookie::clone(parent.as_ref().unwrap()))
            .insert_header(("content-type", content_type))
            .set_payload(body)
            .to_request(),
    )
    .await;
    assert_eq!(res.status().as_u16(), 400);

    assert_eq!(
        call!(
            srv,
            POST,
            &post,
            parent,
            Some(json!({ "amount_centavos": 1 }))
        )
        .0,
        403
    );
    assert_eq!(
        call!(
            srv,
            POST,
            &post,
            cashier,
            Some(json!({ "amount_centavos": balance + 1 }))
        )
        .0,
        400,
        "not more than the balance"
    );
    assert_eq!(
        call!(
            srv,
            POST,
            &post,
            cashier,
            Some(json!({ "amount_centavos": "1500.50" }))
        )
        .0,
        400,
        "an unreadable amount is not posted as reported"
    );
    let (status, posted, _) = call!(
        srv,
        POST,
        &post,
        cashier,
        Some(json!({ "amount_centavos": 150_000 }))
    );
    assert_eq!(status, 200, "{posted}");
    let (_, after, _) = call!(srv, GET, &statement, parent, None::<Value>);
    assert_eq!(
        after["balance_centavos"].as_i64().unwrap(),
        balance - 150_000
    );
    let (_, notes, _) = call!(srv, GET, "/api/notifications", parent, None::<Value>);
    assert!(notes.to_string().contains("the Cashier counted"), "{notes}");
}
