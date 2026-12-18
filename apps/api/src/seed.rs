//! `sis-api seed`: fills an empty database with one realistic school year, for
//! demos and staff training. Everything goes through the same services the
//! screens use, so fees, statements, receipts and statuses follow the real rules.
//! Dates are moved back afterwards so the history reads like a real year.

use chrono::{DateTime, Datelike, Days, Months, NaiveDate, NaiveTime, TimeZone, Utc};

use crate::{
    App, dto,
    error::{AppError, Result},
    models::User,
    repositories::users,
    services::{
        academics, auth, billing, documents, enrollment, evaluation, hr, leave, payroll, setup,
        storage,
    },
};

mod more;
pub use more::add as add_more;

const RESEARCH: &[u8] = include_bytes!("../seed/sample-research.pdf");
const PROOF: &[u8] = include_bytes!("../seed/proof-of-payment.png");
const DOCUMENT: &[u8] = include_bytes!("../seed/document.pdf");
const QR: &[u8] = include_bytes!("../seed/payment-qr.png");

const SURNAMES: [&str; 48] = [
    "Santos",
    "Reyes",
    "Cruz",
    "Bautista",
    "Ocampo",
    "Garcia",
    "Mendoza",
    "Torres",
    "Tomas",
    "Andrada",
    "Castillo",
    "Flores",
    "Villanueva",
    "Ramos",
    "Castro",
    "Rivera",
    "Aquino",
    "Navarro",
    "Salazar",
    "Mercado",
    "Domingo",
    "Gonzales",
    "Lopez",
    "Fernandez",
    "Aguilar",
    "Manalo",
    "Pascual",
    "Soriano",
    "Valdez",
    "Gutierrez",
    "Ignacio",
    "Morales",
    "Javier",
    "Del Rosario",
    "De Guzman",
    "Panganiban",
    "Macaraeg",
    "Sison",
    "Lacson",
    "Dizon",
    "Tolentino",
    "Samonte",
    "Cabrera",
    "Evangelista",
    "Robles",
    "Lim",
    "Tan",
    "Yap",
];
const BOYS: [&str; 30] = [
    "Juan Carlo",
    "Miguel",
    "Gabriel",
    "Rafael",
    "Joshua",
    "Paolo",
    "Angelo",
    "Mark Anthony",
    "John Paul",
    "Christian",
    "Nathaniel",
    "Elijah",
    "Ezekiel",
    "Joaquin",
    "Lorenzo",
    "Matthew",
    "Andrei",
    "Kyle",
    "Adrian",
    "Jericho",
    "Vincent",
    "Daniel",
    "Luis",
    "Marco",
    "Sebastian",
    "Francis",
    "Ivan",
    "Bryan",
    "Carlos",
    "Dominic",
];
const GIRLS: [&str; 30] = [
    "Maria Clara",
    "Angela",
    "Sofia",
    "Isabella",
    "Andrea",
    "Patricia",
    "Nicole",
    "Bea",
    "Kristine",
    "Samantha",
    "Althea",
    "Bianca",
    "Danica",
    "Erika",
    "Francesca",
    "Gianna",
    "Hannah",
    "Janelle",
    "Katrina",
    "Lianne",
    "Mikaela",
    "Nina",
    "Princess",
    "Queenie",
    "Rhea",
    "Trisha",
    "Ysabel",
    "Zia",
    "Camille",
    "Denise",
];
const MOTHERS: [&str; 20] = [
    "Maricel",
    "Rowena",
    "Jocelyn",
    "Arlene",
    "Marites",
    "Lorna",
    "Rachelle",
    "Grace",
    "Imelda",
    "Cristina",
    "Jennifer",
    "Melanie",
    "Rosario",
    "Analyn",
    "Sheila",
    "Liezl",
    "Charmaine",
    "Divina",
    "Elena",
    "Gemma",
];
const FATHERS: [&str; 16] = [
    "Ronaldo",
    "Eduardo",
    "Rogelio",
    "Ferdinand",
    "Arnel",
    "Jun",
    "Romeo",
    "Danilo",
    "Edgardo",
    "Joel",
    "Noel",
    "Ricardo",
    "Alvin",
    "Benjie",
    "Cesar",
    "Dennis",
];
const STREETS: [&str; 10] = [
    "Concepcion Uno, Marikina City",
    "Sto. Nino, Marikina City",
    "Parang, Marikina City",
    "Malanday, Marikina City",
    "San Roque, Antipolo City",
    "Dela Paz, Antipolo City",
    "Cainta, Rizal",
    "Taytay, Rizal",
    "Batasan Hills, Quezon City",
    "Fairview, Quezon City",
];
const FLOWERS: [&str; 7] = [
    "Sampaguita",
    "Rosal",
    "Ilang-Ilang",
    "Camia",
    "Dama de Noche",
    "Waling-Waling",
    "Gumamela",
];
const HEROES: [&str; 4] = ["Rizal", "Bonifacio", "Mabini", "Del Pilar"];
// Class periods; recess after the second, lunch after the fourth.
const PERIODS: [(&str, &str); 8] = [
    ("07:30", "08:30"),
    ("08:30", "09:30"),
    ("09:45", "10:45"),
    ("10:45", "11:45"),
    ("12:45", "13:45"),
    ("13:45", "14:45"),
    ("14:45", "15:45"),
    ("15:45", "16:45"),
];

/// Deterministic, so every seeded demo has the same people and numbers.
struct Dice(u64);
impl Dice {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    fn pick<'a>(&mut self, items: &[&'a str]) -> &'a str {
        items[self.below(items.len())]
    }
    fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }
}

fn bad(message: impl Into<String>) -> AppError {
    AppError::BadRequest(message.into())
}

fn date(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).expect("valid date")
}

/// A Manila office-hours time on `day`.
fn at(day: NaiveDate, dice: &mut Dice) -> DateTime<Utc> {
    let time = NaiveTime::from_hms_opt(8 + dice.below(8) as u32, dice.below(60) as u32, 0).unwrap();
    (Utc.from_utc_datetime(&day.and_time(time)) - chrono::Duration::hours(8)).min(Utc::now())
}

fn email_of(name: &str) -> String {
    let plain: String = name.to_lowercase().replace([' ', '-'], "");
    format!("{plain}@example.com")
}

async fn account(app: &App, name: &str, roles: &[&str], hash: &str) -> Result<User> {
    let first = name.split(' ').next().unwrap_or(name);
    let last = name.rsplit(' ').next().unwrap_or(name);
    let address = email_of(&format!("{first}.{last}"));
    let mut tx = app.db.begin().await?;
    let id = users::insert(&mut tx, Some(&address), name, Some(hash), false).await?;
    let roles: Vec<String> = roles.iter().map(|r| r.to_string()).collect();
    users::set_roles(&mut tx, id, &roles).await?;
    tx.commit().await?;
    Ok(users::by_id(&app.db, id).await?.expect("just created"))
}

struct Child {
    first: &'static str,
    middle: &'static str,
    sex: &'static str,
    grade: i32,
}

struct Family {
    surname: &'static str,
    guardian: String,
    relationship: &'static str,
    email: String,
    phone: String,
    address: String,
    children: Vec<Child>,
}

/// What happens to an application, and how the family pays.
#[derive(Clone, Copy, PartialEq)]
enum Plan {
    Submitted,
    UnderReview,
    Rejected,
    /// Registered, downpayment not yet paid.
    Registered,
    /// Pays in full at enrollment.
    Full,
    /// Pays the downpayment and this many installments.
    Installments(usize),
    /// Withdrew before classes started, or in the first week.
    Withdrew,
}

/// Offering, section, semester, teacher and grading group of a class.
type ClassRow = (i64, i64, Option<i16>, Option<i64>, String);

/// Grade level, strand, name, capacity and adviser of a section.
type SectionRow = (i32, Option<String>, String, i32, Option<i64>);

struct Student {
    enrollment_id: i64,
    plan: Plan,
    registered_on: Option<NaiveDate>,
    guardian_email: String,
}

/// Accounts and applications that do not belong to the sample school, not counting the superadmin.
async fn not_sample(db: &sqlx::PgPool) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "SELECT (SELECT count(*) FROM users u WHERE email IS NOT NULL AND email !~ '@example\\.(com|test)$' \
         AND NOT EXISTS (SELECT 1 FROM user_roles ur JOIN roles r ON r.id = ur.role_id \
         WHERE ur.user_id = u.id AND r.key = 'superadmin')) \
         + (SELECT count(*) FROM enrollments WHERE guardian_email !~ '@example\\.(com|test)$')",
    )
    .fetch_one(db)
    .await
}

/// Empties a database that holds nothing but the sample school, before seeding
/// it again. `named` is the database typed after the command, so the wrong
/// DATABASE_URL is caught before anything is deleted.
pub async fn clear(
    db: &sqlx::PgPool,
    config: &crate::config::Config,
    named: Option<String>,
    password: &str,
) -> std::result::Result<(), String> {
    let failed = |e: sqlx::Error| format!("The database was not changed: {e}");
    if !config.development {
        return Err("reset-demo runs only with APP_ENV=development".into());
    }
    if !(10..=72).contains(&password.len()) {
        return Err("Set SEED_PASSWORD (10 to 72 characters) first".into());
    }
    let (database, has_tables): (String, bool) = sqlx::query_as(
        "SELECT current_database()::text, to_regclass('public.students') IS NOT NULL",
    )
    .fetch_one(db)
    .await
    .map_err(failed)?;
    if named.as_deref() != Some(database.as_str()) {
        return Err(format!(
            "This deletes everything in the database \"{database}\". To go on, run: reset-demo {database}"
        ));
    }
    if has_tables {
        let real = not_sample(db).await.map_err(failed)?;
        if real > 0 {
            return Err(format!(
                "Not reset: {real} accounts or applications here do not belong to the sample school"
            ));
        }
    }
    let mut tx = db.begin().await.map_err(failed)?;
    for statement in ["DROP SCHEMA public CASCADE", "CREATE SCHEMA public"] {
        sqlx::query(statement)
            .execute(&mut *tx)
            .await
            .map_err(failed)?;
    }
    tx.commit().await.map_err(failed)?;
    log::info!("emptied {database}");
    Ok(())
}

pub async fn run(app: &App, password: String) -> Result<()> {
    let existing: i64 = sqlx::query_scalar("SELECT count(*) FROM students")
        .fetch_one(&app.db)
        .await?;
    if existing > 0 {
        return Err(bad(
            "This database already has students. Seed only a new, empty database.",
        ));
    }
    if !(10..=72).contains(&password.len()) {
        return Err(bad(
            "Set SEED_PASSWORD (10 to 72 characters): every seeded account signs in with it",
        ));
    }
    let hash = auth::hash_password(password).await?;
    let mut dice = Dice(0x5eed_2026_0611);
    let today = billing::today();
    let y = if today.month() >= 6 {
        today.year()
    } else {
        today.year() - 1
    };

    log::info!("seeding staff accounts");
    let owner = account(app, "Teresita Lacson", &["owner"], &hash).await?;
    let admin = account(app, "Ramon Bautista", &["admin"], &hash).await?;
    let registrar = account(app, "Liza Mendoza", &["registrar"], &hash).await?;
    let cashier = account(app, "Jocelyn Ramos", &["cashier"], &hash).await?;
    let hr_staff = account(app, "Arnel Pascual", &["hr"], &hash).await?;
    account(app, "Rodel Santos", &["maintenance"], &hash).await?;
    account(app, "Kevin Lim", &["it"], &hash).await?;
    let mut teachers = Vec::new();
    for name in [
        // Kinder to Grade 6: one adviser teaches the class.
        "Corazon Aquino-Reyes",
        "Mila Fernandez",
        "Gloria Manalo",
        "Nenita Soriano",
        "Lourdes Valdez",
        "Perla Gutierrez",
        "Teodora Ignacio",
        // Junior High subject teachers.
        "Jose Morales",
        "Ana Javier",
        "Benjamin Del Rosario",
        "Carmela De Guzman",
        "Diosdado Panganiban",
        "Estela Macaraeg",
        "Federico Sison",
        "Herminia Dizon",
        // Senior High subject teachers.
        "Isidro Tolentino",
        "Josefina Samonte",
        "Leonardo Cabrera",
        "Marilou Evangelista",
        "Nestor Robles",
        "Ofelia Tan",
        "Patricio Yap",
    ] {
        teachers.push(account(app, name, &["faculty"], &hash).await?);
    }
    let (elementary, junior, senior) = (&teachers[0..7], &teachers[7..15], &teachers[15..22]);

    log::info!("seeding school setup");
    let previous = dto::setup::SchoolYear {
        name: format!("{}-{}", y - 1, y),
        starts_on: date(y - 1, 6, 16),
        ends_on: date(y, 3, 31),
        downpayment_centavos: 500_000,
        periods: 4,
        grading_rules_id: 1,
        period_starts: Vec::new(),
    };
    setup::create_school_year(app, &admin, previous).await?;
    let starts_on = date(y, 6, 15);
    let year = dto::setup::SchoolYear {
        name: format!("{}-{}", y, y + 1),
        starts_on,
        ends_on: date(y + 1, 3, 31),
        downpayment_centavos: 500_000,
        periods: 4,
        grading_rules_id: 1,
        period_starts: vec![date(y, 8, 24), date(y, 11, 2), date(y + 1, 1, 25)],
    };
    let sy = setup::create_school_year(app, &admin, year).await?;
    setup::set_current_school_year(app, &admin, sy).await?;
    let opens_on = date(y, 3, 2);
    // Open while the year's applications are entered; closed again further down.
    let closes_on = (today + Days::new(21)).max(date(y, 6, 30));
    enrollment::set_period(
        app,
        &registrar,
        sy,
        dto::enrollment::Period {
            opens_on: Some(opens_on),
            closes_on: Some(closes_on),
            document_mode: "both".into(),
        },
    )
    .await?;
    for due_on in [
        date(y, 8, 15),
        date(y, 10, 15),
        date(y, 12, 15),
        date(y + 1, 2, 15),
    ] {
        billing::add_due_date(
            app,
            &registrar,
            dto::billing::NewDueDate {
                school_year_id: sy,
                due_on,
            },
        )
        .await?;
    }
    billing::set_details(
        app,
        &admin,
        dto::billing::PaymentDetails {
            bank_name: "BDO Unibank".into(),
            bank_account_name: "Your School Name, Inc.".into(),
            bank_account_number: "0012 3456 7890".into(),
        },
    )
    .await?;
    billing::set_qr(app, &admin, Some(QR.to_vec())).await?;
    billing::set_receipt_settings(
        app,
        &admin,
        dto::billing::ReceiptSettings {
            receipt_title: "Official receipt".into(),
            receipt_tin: "123-456-789-000".into(),
            receipt_header:
                "Your School Name, Inc.\nAddress of the school\nBIR Permit No. 0000-000-00000"
                    .into(),
            receipt_footer: "This receipt is valid for five years from the date of the permit."
                .into(),
            next_receipt_number: 1001,
        },
    )
    .await?;

    // Rooms: a homeroom per class plus shared rooms.
    let mut rooms = Vec::new();
    for name in ["Kinder Room"]
        .into_iter()
        .map(String::from)
        .chain((1..=14).map(|n| format!("Room {}", 100 * (1 + (n - 1) / 5) + (n - 1) % 5 + 1)))
        .chain(
            [
                "Science Laboratory",
                "Computer Laboratory",
                "Library",
                "Covered Court",
            ]
            .map(String::from),
        )
    {
        rooms.push(setup::save_room(app, &admin, None, dto::setup::Room { name }).await?);
    }

    // Subjects, by grade level. Senior High lists both semesters and both strands.
    let mut subjects: Vec<(i32, Vec<(i64, &str)>)> = Vec::new();
    for grade in 0..=12 {
        let list: Vec<(&str, &str)> = match grade {
            0 => vec![
                ("KLL", "Language, Literacy and Communication"),
                ("KMATH", "Mathematics"),
                ("KENV", "Understanding the Physical and Natural Environment"),
                ("KSED", "Socio-Emotional Development"),
                ("KPHMD", "Physical Health and Motor Development"),
                ("KCAD", "Creative and Aesthetic Development"),
            ],
            1..=6 => {
                let mut l = vec![
                    ("FIL", "Filipino"),
                    ("ENG", "English"),
                    ("MATH", "Mathematics"),
                    ("AP", "Araling Panlipunan"),
                    ("GMRC", "Good Manners and Right Conduct"),
                    ("MAPEH", "Music, Arts, Physical Education and Health"),
                ];
                if grade >= 3 {
                    l.push(("SCI", "Science"));
                }
                if grade >= 4 {
                    l.push(("EPP", "Edukasyong Pantahanan at Pangkabuhayan"));
                }
                l
            }
            7..=10 => vec![
                ("FIL", "Filipino"),
                ("ENG", "English"),
                ("MATH", "Mathematics"),
                ("SCI", "Science"),
                ("AP", "Araling Panlipunan"),
                ("VE", "Values Education"),
                ("MAPEH", "Music, Arts, Physical Education and Health"),
                ("TLE", "Technology and Livelihood Education"),
            ],
            11 => vec![
                ("ORALCOM", "Oral Communication in Context"),
                (
                    "KPWKP",
                    "Komunikasyon at Pananaliksik sa Wika at Kulturang Pilipino",
                ),
                ("GENMATH", "General Mathematics"),
                ("ELS", "Earth and Life Science"),
                ("PERDEV", "Personal Development"),
                ("PEH1", "Physical Education and Health 1"),
                ("PRECAL", "Pre-Calculus"),
                ("BUSMATH", "Business Mathematics"),
                ("RWS", "Reading and Writing Skills"),
                (
                    "PPTTP",
                    "Pagbasa at Pagsusuri ng Iba't Ibang Teksto Tungo sa Pananaliksik",
                ),
                ("STATPROB", "Statistics and Probability"),
                ("PHYSCI", "Physical Science"),
                ("UCSP", "Understanding Culture, Society and Politics"),
                ("PEH2", "Physical Education and Health 2"),
                ("BASCAL", "Basic Calculus"),
                (
                    "FABM1",
                    "Fundamentals of Accountancy, Business and Management 1",
                ),
            ],
            _ => vec![
                ("EAPP", "English for Academic and Professional Purposes"),
                (
                    "21CLIT",
                    "21st Century Literature from the Philippines and the World",
                ),
                ("MIL", "Media and Information Literacy"),
                ("PR1", "Practical Research 1"),
                ("CPAR", "Contemporary Philippine Arts from the Regions"),
                ("PEH3", "Physical Education and Health 3"),
                ("GENBIO1", "General Biology 1"),
                ("BUSFIN", "Business Finance"),
                ("PR2", "Practical Research 2"),
                (
                    "PHILO",
                    "Introduction to the Philosophy of the Human Person",
                ),
                ("ENTREP", "Entrepreneurship"),
                ("III", "Inquiries, Investigations and Immersion"),
                ("EMPTECH", "Empowerment Technologies"),
                ("PEH4", "Physical Education and Health 4"),
                ("GENPHY1", "General Physics 1"),
                ("APPECO", "Applied Economics"),
            ],
        };
        let mut ids = Vec::new();
        for (code, name) in list {
            let code = if grade <= 10 && grade > 0 {
                format!("{code}{grade}")
            } else {
                code.to_owned()
            };
            let id = setup::save_subject(
                app,
                &admin,
                None,
                dto::setup::Subject {
                    grade_level_id: grade,
                    code: code.clone(),
                    name: name.into(),
                    grading_group: grading_group(grade, &code).into(),
                    part_of: None,
                },
            )
            .await?;
            ids.push((id, name));
        }
        subjects.push((grade, ids));
    }

    // Sections, their teaching loads and the weekly schedule.
    log::info!("seeding sections and schedules");
    let mut sections: Vec<(i64, i32, Option<&str>)> = Vec::new();
    let shs = [
        (11, "STEM", "Einstein"),
        (11, "ABM", "Pacioli"),
        (12, "STEM", "Newton"),
        (12, "ABM", "Smith"),
    ];
    for (index, room) in rooms.iter().take(15).enumerate() {
        let (grade, strand, name, adviser) = match index {
            0..=6 => (index as i32, None, FLOWERS[index], elementary[index].id),
            7..=10 => (index as i32, None, HEROES[index - 7], junior[index - 7].id),
            _ => {
                let (g, s, n) = shs[index - 11];
                (g, Some(s), n, senior[index - 11].id)
            }
        };
        let section = setup::create_section(
            app,
            &admin,
            dto::setup::NewSection {
                school_year_id: sy,
                grade_level_id: grade,
                details: dto::setup::SectionDetails {
                    name: name.into(),
                    strand: strand.map(Into::into),
                    capacity: if grade == 0 { 25 } else { 35 },
                    adviser_id: Some(adviser),
                },
            },
        )
        .await?;
        sections.push((section, grade, strand));
        let list = &subjects[grade as usize].1;
        // Each entry: subject, teacher, semester, period. Subject teachers move
        // one period per section, so no teacher is in two rooms at once.
        let mut load: Vec<(i64, i64, Option<i16>, usize)> = Vec::new();
        match grade {
            0..=6 => {
                for (p, (subject, _)) in list.iter().enumerate() {
                    load.push((*subject, adviser, None, p));
                }
            }
            7..=10 => {
                let shift = index - 7;
                for (j, (subject, _)) in list.iter().enumerate() {
                    load.push((*subject, junior[j].id, None, (j + shift) % 8));
                }
            }
            _ => {
                let shift = index - 11;
                let stem = strand == Some("STEM");
                for semester in [1i16, 2] {
                    let base = if semester == 1 { 0 } else { 8 };
                    // Six core subjects, then the strand subject.
                    let mut picks: Vec<usize> = (base..base + 6).collect();
                    picks.push(base + if stem { 6 } else { 7 });
                    for (j, pick) in picks.into_iter().enumerate() {
                        load.push((list[pick].0, senior[j].id, Some(semester), (j + shift) % 8));
                    }
                }
            }
        }
        for (subject, teacher, semester, period) in load {
            let offering = setup::create_offering(
                app,
                &admin,
                dto::setup::NewOffering {
                    section_id: section,
                    subject_id: subject,
                    details: dto::setup::OfferingDetails {
                        teacher_id: Some(teacher),
                        semester,
                    },
                },
            )
            .await?;
            for day in 1..=5 {
                let (starts_at, ends_at) = PERIODS[period];
                setup::add_slot(
                    app,
                    &admin,
                    offering,
                    dto::setup::Slot {
                        day,
                        starts_at: starts_at.into(),
                        ends_at: ends_at.into(),
                        room_id: Some(*room),
                    },
                )
                .await?;
            }
        }
    }

    add_fees(app, &admin, sy).await?;

    // Families. The Dela Cruz family has three children, for the child switcher.
    log::info!("seeding families and applications");
    let mut families = vec![Family {
        surname: "Dela Cruz",
        guardian: "Maricel Dela Cruz".into(),
        relationship: "Mother",
        email: "maricel.delacruz@example.com".into(),
        phone: "+639171234567".into(),
        address: "Blk 4 Lot 12, Concepcion Uno, Marikina City".into(),
        children: vec![
            Child {
                first: "Juan Miguel",
                middle: "Santos",
                sex: "male",
                grade: 8,
            },
            Child {
                first: "Sofia",
                middle: "Santos",
                sex: "female",
                grade: 5,
            },
            Child {
                first: "Gabriel",
                middle: "Santos",
                sex: "male",
                grade: 2,
            },
        ],
    }];
    let mut used = std::collections::HashSet::from(["Maricel Dela Cruz".to_owned()]);
    // About ten students a class, some of them siblings.
    let mut seats: Vec<i32> = (0..=12)
        .flat_map(|g| std::iter::repeat_n(g, if g >= 11 { 18 } else { 10 }))
        .collect();
    while !seats.is_empty() {
        let surname = dice.pick(&SURNAMES);
        let mother = dice.chance(75);
        let guardian = format!(
            "{} {surname}",
            if mother {
                dice.pick(&MOTHERS)
            } else {
                dice.pick(&FATHERS)
            }
        );
        if !used.insert(guardian.clone()) {
            continue;
        }
        let kids = match dice.below(10) {
            0 if dice.chance(50) => 3,
            1 => 2,
            _ => 1,
        }
        .min(seats.len());
        let mut children = Vec::new();
        for _ in 0..kids {
            let grade = seats.swap_remove(dice.below(seats.len()));
            let girl = dice.chance(50);
            children.push(Child {
                first: if girl {
                    dice.pick(&GIRLS)
                } else {
                    dice.pick(&BOYS)
                },
                middle: dice.pick(&SURNAMES),
                sex: if girl { "female" } else { "male" },
                grade,
            });
        }
        let first_name = guardian.split(' ').next().unwrap();
        families.push(Family {
            surname,
            email: email_of(&format!("{first_name}.{surname}")),
            relationship: if mother { "Mother" } else { "Father" },
            guardian,
            phone: format!("+63917{:07}", dice.next() % 10_000_000),
            address: format!(
                "{} {}, {}",
                dice.below(200) + 1,
                dice.pick(&[
                    "Rizal St.",
                    "Mabini St.",
                    "Sampaguita St.",
                    "Molave St.",
                    "Narra St."
                ]),
                dice.pick(&STREETS)
            ),
            children,
        });
    }

    let section_for = |grade: i32, strand: Option<&str>| {
        sections
            .iter()
            .find(|s| s.1 == grade && s.2 == strand)
            .map(|s| s.0)
            .expect("section exists")
    };
    let season_days = (date(y, 6, 10) - opens_on).num_days() as u64;
    let mut students: Vec<Student> = Vec::new();
    let mut lrn = 0;
    let mut later = Vec::new();
    for (f, family) in families.iter().enumerate() {
        for (c, child) in family.children.iter().enumerate() {
            let strand = (child.grade >= 11).then(|| if dice.chance(60) { "STEM" } else { "ABM" });
            let plan = if f == 0 {
                Plan::Installments(2)
            } else {
                match dice.below(100) {
                    0..=4 => Plan::Submitted,
                    5..=7 => Plan::UnderReview,
                    8..=9 => Plan::Rejected,
                    10..=13 => Plan::Registered,
                    14..=27 => Plan::Full,
                    28..=29 => Plan::Withdrew,
                    30..=41 => Plan::Installments(0),
                    42..=59 => Plan::Installments(1),
                    _ => Plan::Installments(2),
                }
            };
            if matches!(plan, Plan::Submitted | Plan::UnderReview) {
                later.push((f, c, strand, plan));
                continue;
            }
            let applied_on = opens_on + Days::new(dice.next() % season_days);
            let (id, _, kinds) =
                apply_child(app, family, child, strand, y, &mut lrn, &mut dice).await?;
            let mut registered_on = None;
            match plan {
                Plan::Rejected => {
                    enrollment::start_review(app, &registrar, id).await?;
                    for kind in kinds.iter().take(kinds.len() / 2 + 1) {
                        enrollment::complete_document(app, &registrar, id, kind, true).await?;
                    }
                    {
                        let reason = "The name on the PSA birth certificate does not match the application. \
                                      Please apply again with the name as written on the certificate.";
                        enrollment::reject(app, &registrar, id, reason).await?;
                    }
                }
                _ => {
                    enrollment::start_review(app, &registrar, id).await?;
                    for kind in &kinds {
                        enrollment::complete_document(app, &registrar, id, kind, true).await?;
                    }
                    enrollment::register(app, &registrar, id, section_for(child.grade, strand))
                        .await?;
                    registered_on =
                        Some((applied_on + Days::new(1 + dice.below(5) as u64)).min(today));
                }
            }
            let decided =
                registered_on.or((plan == Plan::Rejected).then(|| applied_on + Days::new(3)));
            sqlx::query("UPDATE enrollments SET submitted_at = $2, decided_at = CASE WHEN decided_at IS NULL THEN NULL ELSE $3 END WHERE id = $1")
                .bind(id)
                .bind(at(applied_on, &mut dice))
                .bind(at(decided.unwrap_or(applied_on), &mut dice))
                .execute(&app.db)
                .await?;
            students.push(Student {
                enrollment_id: id,
                plan,
                registered_on,
                guardian_email: family.email.clone(),
            });
        }
    }

    // Scholarships and discounts, granted before anything is paid.
    log::info!("seeding discounts and payments");
    let mut siblings_seen = std::collections::HashSet::new();
    let mut full_given = false;
    for (n, s) in students.iter().enumerate() {
        if s.registered_on.is_none() {
            continue;
        }
        let soa = billing::statement(app, s.enrollment_id).await?;
        let tuition = soa
            .fees
            .iter()
            .find(|f| f.name == "Tuition")
            .map_or(0, |f| f.amount_centavos);
        let discount = if !siblings_seen.insert(s.guardian_email.clone()) {
            Some(("Sibling discount (5% of Tuition)".to_owned(), tuition / 20))
        } else if n % 23 == 7 {
            Some((
                "Academic scholarship (50% of Tuition)".to_owned(),
                tuition / 2,
            ))
        } else if s.plan == Plan::Registered && !full_given {
            full_given = true;
            Some(("Full academic scholarship".to_owned(), soa.total_centavos))
        } else {
            None
        };
        if let Some((name, amount_centavos)) = discount {
            billing::add_discount(
                app,
                &admin,
                s.enrollment_id,
                dto::billing::NewDiscount {
                    name,
                    amount_centavos,
                },
            )
            .await?;
        }
    }

    // Payments, oldest first, so receipt numbers follow the dates.
    struct Planned {
        on: NaiveDate,
        enrollment_id: i64,
        amount: i64,
        method: &'static str,
        pending: bool,
    }
    let mut planned = Vec::new();
    for s in &students {
        let Some(registered_on) = s.registered_on else {
            continue;
        };
        let soa = billing::statement(app, s.enrollment_id).await?;
        if soa.total_centavos == 0 {
            continue;
        }
        let mut pay = |on: NaiveDate, amount: i64, dice: &mut Dice| {
            let method = match dice.below(10) {
                0..=4 => "onsite",
                5..=7 => "bank",
                _ => "qr",
            };
            if on < today {
                planned.push(Planned {
                    on,
                    enrollment_id: s.enrollment_id,
                    amount,
                    method,
                    pending: false,
                });
            }
        };
        let paid_on = registered_on + Days::new(dice.below(4) as u64);
        match s.plan {
            Plan::Full => pay(paid_on, soa.total_centavos, &mut dice),
            Plan::Withdrew => pay(paid_on, soa.total_centavos, &mut dice),
            Plan::Installments(k) => {
                for (i, installment) in soa.installments.iter().enumerate().take(k + 1) {
                    let on = match installment.due_on {
                        Some(due) if i > 0 => due - Days::new(dice.below(10) as u64),
                        _ => paid_on,
                    };
                    pay(on, installment.amount_centavos, &mut dice);
                }
                // A few families have just sent proof of the next installment.
                if let Some(next) = soa.installments.get(k + 1)
                    && k > 0
                    && dice.chance(12)
                {
                    planned.push(Planned {
                        on: today - Days::new(dice.below(3) as u64),
                        enrollment_id: s.enrollment_id,
                        amount: next.amount_centavos,
                        method: if dice.chance(50) { "bank" } else { "qr" },
                        pending: true,
                    });
                }
            }
            _ => {}
        }
    }
    planned.sort_by_key(|p| p.on);
    let mut rejected_one = false;
    for p in &planned {
        let when = at(p.on, &mut dice);
        let payment = if p.method == "onsite" {
            billing::record_onsite(
                app,
                &cashier,
                p.enrollment_id,
                dto::billing::Onsite {
                    amount_centavos: p.amount,
                    reference: String::new(),
                },
            )
            .await?
            .0
        } else {
            let soa = billing::statement(app, p.enrollment_id).await?;
            let parent = users::by_email(&app.db, &soa.guardian_email)
                .await?
                .expect("guardian account");
            let reference = format!(
                "{}-{}-{:04}",
                if p.method == "bank" { "BDO" } else { "GC" },
                p.on.format("%Y%m%d"),
                dice.below(10_000)
            );
            let upload = billing::Upload {
                method: p.method.into(),
                amount_centavos: p.amount,
                reference,
                file: Some(PROOF.to_vec()),
            };
            let id = billing::submit(app, &parent, p.enrollment_id, upload).await?;
            if !p.pending {
                billing::post(app, &cashier, id, None).await?;
            } else if !rejected_one {
                rejected_one = true;
                billing::reject(app, &cashier, id, "The reference number does not match our bank statement. Please check and send it again.").await?;
            }
            id
        };
        sqlx::query(
            "UPDATE payments SET submitted_at = $2, decided_at = CASE WHEN decided_at IS NULL THEN NULL ELSE $2 + interval '3 hours' END WHERE id = $1",
        )
        .bind(payment)
        .bind(when)
        .execute(&app.db)
        .await?;
    }

    // Withdrawals: before classes the whole payment comes back; in week one, 90% of the year is written off.
    log::info!("seeding withdrawals");
    let mut refunded_one = false;
    for s in &students {
        if s.plan != Plan::Withdrew {
            continue;
        }
        // The first family withdrew before classes, the others in the first week.
        let before_classes = !refunded_one;
        let withdrawn_on = if before_classes {
            starts_on - Days::new(5)
        } else {
            starts_on + Days::new(3)
        };
        let result = billing::withdraw(
            app,
            &registrar,
            s.enrollment_id,
            dto::billing::Withdraw {
                withdrawn_on: withdrawn_on.min(today),
                reason: "The family is moving to Cebu City for work.".into(),
            },
        )
        .await?;
        if !refunded_one && result.refundable_centavos > 0 {
            refunded_one = true;
            billing::refund(
                app,
                &cashier,
                s.enrollment_id,
                dto::billing::NewRefund {
                    amount_centavos: result.refundable_centavos,
                    reason: "Withdrawal per the refund policy, returned in cash.".into(),
                },
            )
            .await?;
        }
    }

    // Past July, this year's enrollment is closed and early enrollment for next
    // year is open, where the pending and returning applications go.
    let late = today > date(y, 7, 31);
    if late {
        log::info!("seeding early enrollment for next school year");
        enrollment::set_period(
            app,
            &registrar,
            sy,
            dto::enrollment::Period {
                opens_on: Some(opens_on),
                closes_on: Some(date(y, 7, 31)),
                document_mode: "both".into(),
            },
        )
        .await?;
        let next = setup::create_school_year(
            app,
            &admin,
            dto::setup::SchoolYear {
                name: format!("{}-{}", y + 1, y + 2),
                starts_on: date(y + 1, 6, 14),
                ends_on: date(y + 2, 3, 31),
                downpayment_centavos: 500_000,
                periods: 4,
                grading_rules_id: 1,
                period_starts: Vec::new(),
            },
        )
        .await?;
        enrollment::set_period(
            app,
            &registrar,
            next,
            dto::enrollment::Period {
                opens_on: Some(today - Days::new(30)),
                closes_on: Some(date(y + 1, 5, 29)),
                document_mode: "both".into(),
            },
        )
        .await?;
        add_fees(app, &admin, next).await?;
        let rows: Vec<SectionRow> = sqlx::query_as(
            "SELECT grade_level_id, strand, name, capacity, adviser_id FROM sections WHERE school_year_id = $1 ORDER BY id",
        )
        .bind(sy)
        .fetch_all(&app.db)
        .await?;
        for (grade_level_id, strand, name, capacity, adviser_id) in rows {
            setup::create_section(
                app,
                &admin,
                dto::setup::NewSection {
                    school_year_id: next,
                    grade_level_id,
                    details: dto::setup::SectionDetails {
                        name,
                        strand,
                        capacity,
                        adviser_id,
                    },
                },
            )
            .await?;
        }
        for due_on in [
            date(y + 1, 8, 16),
            date(y + 1, 10, 15),
            date(y + 1, 12, 15),
            date(y + 2, 2, 15),
        ] {
            billing::add_due_date(
                app,
                &registrar,
                dto::billing::NewDueDate {
                    school_year_id: next,
                    due_on,
                },
            )
            .await?;
        }
    }
    for (f, c, strand, plan) in later {
        let family = &families[f];
        let (id, token, kinds) = apply_child(
            app,
            family,
            &family.children[c],
            strand,
            if late { y + 1 } else { y },
            &mut lrn,
            &mut dice,
        )
        .await?;
        if plan == Plan::Submitted {
            // The family uploaded the first document online.
            if let (Some(token), Some(kind)) = (&token, kinds.first()) {
                enrollment::upload_document(app, token, kind, DOCUMENT.to_vec()).await?;
            }
        } else {
            enrollment::start_review(app, &registrar, id).await?;
            for kind in kinds.iter().take(kinds.len() / 2 + 1) {
                enrollment::complete_document(app, &registrar, id, kind, true).await?;
            }
        }
        sqlx::query("UPDATE enrollments SET submitted_at = $2 WHERE id = $1")
            .bind(id)
            .bind(at(today - Days::new(dice.below(10) as u64), &mut dice))
            .execute(&app.db)
            .await?;
    }
    if late {
        // The Dela Cruz family re-enrolls two of its children from the parent account.
        let parent = users::by_email(&app.db, "maricel.delacruz@example.com")
            .await?
            .expect("parent account");
        let children: Vec<i64> = sqlx::query_scalar(
            "SELECT student_id FROM student_guardians WHERE user_id = $1 ORDER BY student_id",
        )
        .bind(parent.id)
        .fetch_all(&app.db)
        .await?;
        for student in children.iter().take(2) {
            enrollment::reenroll(
                app,
                &parent,
                *student,
                dto::enrollment::Reenroll {
                    strand: None,
                    consent: true,
                },
            )
            .await?;
        }
    }

    grades_and_attendance(app, sy, y, today, registrar.id).await?;
    document_requests(app, &registrar, &cashier).await?;
    employees(app, &owner, &hr_staff, y, starts_on, today).await?;
    learning(app, &admin, &teachers, sy, y, today).await?;
    tickets(app, today).await?;

    // Every family account signs in with the seed password too.
    sqlx::query("UPDATE users SET password_hash = $1 WHERE password_hash IS NULL AND NOT is_demo")
        .bind(&hash)
        .execute(&app.db)
        .await?;
    more::add(app).await?;
    let counts: (i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM enrollments), (SELECT count(*) FROM payments), (SELECT count(*) FROM users)",
    )
    .fetch_one(&app.db)
    .await?;
    log::info!(
        "seeded {} applications, {} payments and {} accounts",
        counts.0,
        counts.1,
        counts.2
    );
    Ok(())
}

/// Fees per grade level, in centavos.
async fn add_fees(app: &App, admin: &User, sy: i64) -> Result<()> {
    for grade in 0..=12 {
        let fees: Vec<(&str, i64)> = match grade {
            0 => vec![
                ("Tuition", 2_800_000),
                ("Miscellaneous", 650_000),
                ("Books and learning materials", 350_000),
            ],
            1..=3 => vec![
                ("Tuition", 3_200_000),
                ("Miscellaneous", 750_000),
                ("Books and learning materials", 450_000),
            ],
            4..=6 => vec![
                ("Tuition", 3_400_000),
                ("Miscellaneous", 750_000),
                ("Books and learning materials", 500_000),
                ("Computer", 200_000),
            ],
            7..=10 => vec![
                ("Tuition", 3_800_000),
                ("Miscellaneous", 850_000),
                ("Books and learning materials", 550_000),
                ("Science laboratory", 250_000),
                ("Computer", 250_000),
            ],
            _ => vec![
                ("Tuition", 4_200_000),
                ("Miscellaneous", 900_000),
                ("Laboratory", 300_000),
                ("Computer", 250_000),
            ],
        };
        for (name, amount_centavos) in fees {
            setup::create_fee(
                app,
                admin,
                dto::setup::NewFee {
                    school_year_id: sy,
                    grade_level_id: grade,
                    details: dto::setup::FeeDetails {
                        name: name.into(),
                        amount_centavos,
                    },
                },
            )
            .await?;
        }
    }
    Ok(())
}

/// School days without classes or work, in the school year starting in `y`, and whether each is a regular holiday.
fn holidays(y: i32) -> [(NaiveDate, &'static str, bool); 10] {
    [
        (date(y, 8, 21), "Ninoy Aquino Day", false),
        (date(y, 8, 31), "National Heroes Day", true),
        (date(y, 11, 1), "All Saints' Day", false),
        (date(y, 11, 2), "All Souls' Day", false),
        (date(y, 11, 30), "Bonifacio Day", true),
        (date(y, 12, 8), "Feast of the Immaculate Conception", false),
        (date(y, 12, 25), "Christmas Day", true),
        (date(y, 12, 30), "Rizal Day", true),
        (date(y, 12, 31), "Last day of the year", false),
        (date(y + 1, 1, 1), "New Year's Day", true),
    ]
}

/// Employee records, and time records since the first day of classes. The
/// entries have no photos; those start with the first real time in.
async fn employees(
    app: &App,
    owner: &User,
    hr_staff: &User,
    y: i32,
    starts_on: NaiveDate,
    today: NaiveDate,
) -> Result<()> {
    log::info!("seeding employee and time records");
    for (day, name, regular) in holidays(y) {
        let holiday = dto::hr::Holiday {
            day,
            name: name.into(),
            regular,
        };
        hr::set_holiday(app, hr_staff, holiday).await?;
    }
    let staff = crate::repositories::hr::candidates(&app.db).await?;
    let staff = staff.iter().filter(|s| {
        s.user_id != owner.id
            && s.email
                .as_ref()
                .is_some_and(|e| e.ends_with("@example.com"))
    });
    for (n, s) in staff.enumerate() {
        let part_time = ["Ofelia Tan", "Patricio Yap"].contains(&s.full_name.as_str());
        let (position, department, rate, start, end) = match s.roles.as_str() {
            _ if part_time => (
                "Subject Teacher",
                "Senior High School",
                35_000,
                "08:00",
                "12:00",
            ),
            "Admin" => (
                "School Administrator",
                "Administration",
                4_200_000,
                "08:00",
                "17:00",
            ),
            "Registrar" => ("Registrar", "Administration", 3_000_000, "08:00", "17:00"),
            "Cashier" => ("Cashier", "Finance", 2_600_000, "08:00", "17:00"),
            "HR / Payroll" => ("HR Officer", "Administration", 3_200_000, "08:00", "17:00"),
            "Maintenance Staff" => (
                "Maintenance Staff",
                "Facilities",
                1_700_000,
                "07:00",
                "16:00",
            ),
            "IT Staff" => (
                "IT Support Specialist",
                "Administration",
                2_800_000,
                "08:00",
                "17:00",
            ),
            _ => ("Teacher", "Academics", 2_900_000, "07:00", "16:00"),
        };
        let days: &[i16] = match position {
            "Maintenance Staff" => &[1, 2, 3, 4, 5, 6],
            _ if part_time => &[1, 3, 5],
            _ => &[1, 2, 3, 4, 5],
        };
        let digits = |len: usize| format!("{:0len$}", 10_000_019 * (n as u64 + 7) % 10_u64.pow(8));
        let details = dto::hr::EmployeeDetails {
            employee_number: format!("EMP-{:03}", n + 1),
            position: position.into(),
            department: department.into(),
            employment_type: if part_time { "part_time" } else { "full_time" }.into(),
            pay_basis: if part_time { "hourly" } else { "monthly" }.into(),
            rate_centavos: rate,
            allowance_centavos: if part_time { 0 } else { 50_000 },
            rice_centavos: if part_time { 0 } else { 200_000 },
            clothing_centavos: 0,
            laundry_centavos: 0,
            medical_centavos: 0,
            sss_number: digits(10),
            philhealth_number: digits(12),
            pagibig_number: digits(12),
            tin: digits(9),
            bank_account: digits(10),
            hired_on: date(y - 1 - (n % 6) as i32, 6, 1),
            separated_on: None,
            break_starts_at: (!part_time).then(|| "12:00".into()),
            break_ends_at: (!part_time).then(|| "13:00".into()),
            shifts: days
                .iter()
                .map(|&day| dto::hr::Shift {
                    day,
                    starts_at: start.into(),
                    ends_at: end.into(),
                })
                .collect(),
            schedule_from: None,
        };
        let employee = dto::hr::NewEmployee {
            user_id: s.user_id,
            details,
        };
        hr::create_employee(app, owner, employee).await?;
    }
    // Leave taken, waiting for a decision, and rejected. Whole weeks, so a run of holidays cannot empty one.
    let vacation = dto::leave::TypeDays {
        days: 5.0,
        carry_over: 5.0,
    };
    leave::set_type_days(app, hr_staff, "vacation", vacation).await?;
    let monday = today - Days::new(today.weekday().num_days_from_monday().into());
    for (name, kind, weeks, last_day, reason, status) in [
        (
            "Gloria Manalo",
            "sick",
            -2,
            3,
            "Flu, with a medical certificate",
            "approved",
        ),
        (
            "Isidro Tolentino",
            "vacation",
            -1,
            4,
            "Family trip to Iloilo",
            "approved",
        ),
        (
            "Nestor Robles",
            "vacation",
            1,
            4,
            "Home repairs",
            "rejected",
        ),
        (
            "Marilou Evangelista",
            "emergency",
            1,
            3,
            "Parent is having surgery",
            "",
        ),
        ("Ana Javier", "vacation", 2, 4, "Family reunion", ""),
        ("Arnel Pascual", "vacation", 3, 4, "Family trip", ""),
    ] {
        let email = format!("{}@example.com", name.to_lowercase().replace(' ', "."));
        let user = users::by_email(&app.db, &email)
            .await?
            .ok_or(AppError::NotFound)?;
        let starts_on = monday + chrono::Duration::weeks(weeks);
        let request = dto::leave::NewLeave {
            leave_type: kind.into(),
            starts_on,
            ends_on: starts_on + Days::new(last_day),
            half: None,
            reason: reason.into(),
        };
        leave::file(app, &user, request).await?;
        if !status.is_empty() {
            let id: i64 = sqlx::query_scalar("SELECT max(id) FROM leave_requests")
                .fetch_one(&app.db)
                .await?;
            let note = if status == "rejected" {
                "Quarterly assessments are that week"
            } else {
                ""
            };
            let decision = dto::leave::Decision {
                status: status.into(),
                note: note.into(),
            };
            leave::decide(app, hr_staff, id, decision).await?;
        }
    }
    let this_cutoff = date(
        today.year(),
        today.month(),
        if today.day() > 15 { 16 } else { 1 },
    );
    // Mostly on time, some late or early out, a few absences, and forgotten time outs HR has yet to fix.
    sqlx::query(
        "INSERT INTO time_entries (employee_id, day, time_in, time_out) \
         SELECT e.id, d.day, s.starts_at + make_interval(mins => CASE WHEN a < 880 THEN -(a % 20) ELSE a % 25 END), \
         CASE WHEN b < 4 AND d.day >= $3 THEN NULL WHEN b < 950 THEN s.ends_at + make_interval(mins => b % 25) \
         ELSE s.ends_at - make_interval(mins => b % 45) END \
         FROM employees e JOIN employee_shifts s ON s.employee_id = e.id \
         CROSS JOIN LATERAL (SELECT g::date AS day FROM generate_series($1::date, $2::date - 1, interval '1 day') g) d \
         CROSS JOIN LATERAL (SELECT abs(hashtext(e.employee_number || d.day::text)) % 1000 AS a, \
         abs(hashtext(d.day::text || e.employee_number)) % 1000 AS b) x \
         WHERE extract(isodow FROM d.day) = s.day AND a < 980 AND NOT EXISTS (SELECT 1 FROM holidays h WHERE h.day = d.day) \
         AND NOT EXISTS (SELECT 1 FROM counted_leave_days l WHERE l.employee_id = e.id AND l.day = d.day AND l.status = 'approved')",
    )
    .bind(starts_on)
    .bind(today)
    .bind(this_cutoff)
    .execute(&app.db)
    .await?;

    // Loans, then the last four ended payrolls: all released but the newest, which waits for the Owner.
    let people = crate::repositories::hr::employees(&app.db, None).await?;
    for (n, name, total_centavos, per_cutoff_centavos) in [
        (9, "SSS salary loan", 2_400_000, 100_000),
        (14, "Pag-IBIG multi-purpose loan", 1_800_000, 75_000),
        (20, "Cash advance", 500_000, 100_000),
    ] {
        let loan = dto::payroll::NewLoan {
            employee_id: people[n].id,
            name: name.into(),
            total_centavos,
            per_cutoff_centavos,
        };
        payroll::add_loan(app, owner, loan).await?;
    }
    let mut cutoffs: Vec<NaiveDate> = (0..3)
        .flat_map(|n| {
            let month = date(today.year(), today.month(), 1) - Months::new(n);
            [month, month + Days::new(15)]
        })
        .filter(|c| *c < this_cutoff && *c > starts_on)
        .collect();
    cutoffs.sort();
    let skip = cutoffs.len().saturating_sub(4);
    for (n, &cutoff) in cutoffs.iter().enumerate().skip(skip) {
        let range = dto::hr::Range {
            from: cutoff,
            to: cutoff + Days::new(14),
        };
        for r in hr::time_records(app, &range, None).await? {
            for d in r.days.iter().filter(|d| d.overtime >= 20) {
                let overtime = dto::payroll::Overtime {
                    day: d.day,
                    minutes: d.overtime,
                };
                payroll::approve_overtime(app, owner, r.employee_id, overtime).await?;
            }
        }
        let run = payroll::create(app, hr_staff, cutoff).await?;
        let steps: &[&str] = if n + 1 == cutoffs.len() {
            &["for_approval"]
        } else {
            &["for_approval", "approved", "released"]
        };
        for status in steps {
            let step = dto::payroll::Step {
                status: (*status).into(),
                note: String::new(),
            };
            payroll::step(app, owner, true, run, step).await?;
        }
    }
    Ok(())
}

/// Announcements, class posts, research papers, and two faculty evaluations.
async fn learning(
    app: &App,
    admin: &User,
    teachers: &[User],
    sy: i64,
    y: i32,
    today: NaiveDate,
) -> Result<()> {
    log::info!("seeding class posts, e-library and evaluations");
    let days_ago = |n: u64| at_noon(today - Days::new(n));
    for (days, title, body, link) in [
        (
            21,
            "Intramurals on the covered court",
            "Classes end at 12:00 on the opening day. Learners wear their house shirts.",
            "",
        ),
        (
            9,
            "Parent-teacher conference",
            "Advisers meet families in the homerooms from 8:00 to 11:30 in the morning. Please bring the learner's report card.",
            "",
        ),
        (
            2,
            "Recitation schedule for the quarter",
            "The schedule per grade level is posted. Ask your adviser about conflicts.",
            "https://example.com/schedule",
        ),
    ] {
        sqlx::query("INSERT INTO lms_posts (author_id, title, body, link, created_at) VALUES ($1, $2, $3, $4, $5)")
            .bind(admin.id)
            .bind(title)
            .bind(body)
            .bind(link)
            .bind(days_ago(days))
            .execute(&app.db)
            .await?;
    }
    // The same three posts in every class, so any teacher or student has something to open.
    for (days, title, body, link) in [
        (
            12,
            "Class rules and grading",
            "Written work 30%, performance tasks 50%, quarterly assessment 20% for most subjects. Late work is accepted for two school days.",
            "",
        ),
        (
            6,
            "Reading for next week",
            "Read the first two sections before class and write three questions in your notebook.",
            "https://example.com/reading",
        ),
        (
            1,
            "Review session on Friday",
            "Online review at 4:00 PM. Join with your full name so attendance can be checked.",
            "https://meet.google.com/",
        ),
    ] {
        sqlx::query(
            "INSERT INTO lms_posts (offering_id, author_id, title, body, link, created_at) \
             SELECT o.id, o.teacher_id, $2, $3, $4, $5 FROM class_offerings o JOIN sections s ON s.id = o.section_id \
             WHERE s.school_year_id = $1 AND o.teacher_id IS NOT NULL",
        )
        .bind(sy)
        .bind(title)
        .bind(body)
        .bind(link)
        .bind(days_ago(days))
        .execute(&app.db)
        .await?;
    }

    for (n, (title, authors, keywords, strand, year, status, reason)) in [
        (
            "Sleep habits and quarterly grades of Grade 12 learners",
            "Angela Ramirez, Paolo Villanueva, Kristine Abad",
            "sleep, grades, survey",
            "STEM",
            y - 1,
            "published",
            "",
        ),
        (
            "Coconut husk as a low-cost water filter",
            "Miguel Santiago, Trisha Navarro",
            "water, filter, coconut",
            "STEM",
            y - 1,
            "published",
            "",
        ),
        (
            "Sari-sari store owners and digital payments in the barangay",
            "Jasmine Cortez, Rico Magno, Elaine Uy",
            "e-wallet, small business, payments",
            "ABM",
            y - 1,
            "published",
            "",
        ),
        (
            "Pricing of school canteen meals and student budgets",
            "Bianca Flores, Noel Aguilar",
            "canteen, budget, pricing",
            "ABM",
            y - 2,
            "published",
            "",
        ),
        (
            "Code-switching in Grade 7 English classes",
            "Hannah Lopez, Marco Dela Rosa",
            "language, code-switching, classroom",
            "HUMSS",
            y - 2,
            "published",
            "",
        ),
        (
            "Kabataan at pakikilahok sa barangay",
            "Carlo Mercado, Sofia Reyes",
            "youth, barangay, participation",
            "HUMSS",
            y - 1,
            "unpublished",
            "The group asked to correct the list of respondents",
        ),
        (
            "Solar drying of malunggay leaves",
            "Andrea Pineda, Luis Castro",
            "solar, drying, malunggay",
            "STEM",
            y,
            "submitted",
            "",
        ),
        (
            "Reading corners and library visits",
            "Nicole Bautista, Adrian Tan",
            "reading, library",
            "HUMSS",
            y,
            "returned",
            "The abstract does not state the results. Add one or two sentences on the findings.",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let file = storage::put(app, RESEARCH.to_vec(), &["application/pdf"]).await?;
        let submitted = days_ago(60 - 5 * n as u64);
        sqlx::query(
            "INSERT INTO library_entries (title, authors, abstract, keywords, strand, school_year, file_id, status, reason, \
             submitted_by, submitted_at, decided_by, decided_at) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)",
        )
        .bind(title)
        .bind(authors)
        .bind("This study surveyed learners of the school and nearby residents, compared the answers of each group, and describes the patterns found. Its recommendations are for teachers, families and the barangay.")
        .bind(keywords)
        .bind(strand)
        .bind(format!("{year}-{}", year + 1))
        .bind(file)
        .bind(status)
        .bind(reason)
        .bind(teachers[15 + n % 3].id)
        .bind(submitted)
        .bind((status != "submitted").then_some(admin.id))
        .bind((status != "submitted").then_some(submitted + chrono::Duration::days(2)))
        .execute(&app.db)
        .await?;
    }

    // One evaluation that has closed, with answers, and one that is open.
    let questions: Vec<String> = [
        "Explains lessons clearly",
        "Comes to class prepared and on time",
        "Treats learners with respect",
        "Returns work with useful comments",
        "Encourages questions and participation",
    ]
    .map(String::from)
    .into();
    let form = |title: &str, opens: u64, closes: NaiveDate| dto::evaluation::Form {
        title: title.into(),
        semester: Some(1),
        opens_on: today - Days::new(opens),
        closes_on: closes,
        questions: questions.clone(),
    };
    let past = form(
        "First quarter faculty evaluation",
        60,
        today - Days::new(46),
    );
    let past = evaluation::save(app, admin, None, past).await?;
    evaluation_answers(&app.db, past, sy, 8).await?;
    let open = form(
        "Second quarter faculty evaluation",
        1,
        today + Days::new(13),
    );
    evaluation::save(app, admin, None, open).await?;
    Ok(())
}

/// Tickets at each step, filed by staff.
async fn tickets(app: &App, today: NaiveDate) -> Result<()> {
    log::info!("seeding tickets");
    for (days, department, category, location, priority, description, status, by) in [
        (
            24,
            "maintenance",
            "Plumbing",
            "Comfort room, second floor",
            "high",
            "The faucet does not close and the floor is wet.",
            "closed",
            "Corazon Aquino-Reyes",
        ),
        (
            16,
            "it",
            "Printer",
            "Registrar's office",
            "normal",
            "The printer prints blank pages after the toner was changed.",
            "closed",
            "Liza Mendoza",
        ),
        (
            9,
            "maintenance",
            "Electrical",
            "Room 103",
            "normal",
            "Two lights at the back of the room flicker.",
            "resolved",
            "Gloria Manalo",
        ),
        (
            6,
            "it",
            "Projector and sound",
            "Science Laboratory",
            "high",
            "The projector turns off after ten minutes.",
            "in_progress",
            "Carmela De Guzman",
        ),
        (
            4,
            "maintenance",
            "Furniture and carpentry",
            "Room 201",
            "low",
            "Three armchairs have loose armrests.",
            "assigned",
            "Jose Morales",
        ),
        (
            2,
            "maintenance",
            "Air conditioning",
            "Computer Laboratory",
            "urgent",
            "The air conditioner drips near the computers.",
            "open",
            "Isidro Tolentino",
        ),
        (
            1,
            "it",
            "Internet",
            "Library",
            "normal",
            "Wi-Fi does not reach the reading area.",
            "open",
            "Josefina Samonte",
        ),
        (
            1,
            "it",
            "Account and sign-in",
            "Faculty room",
            "low",
            "I need access to the shared drive for exam papers.",
            "open",
            "Ana Javier",
        ),
    ] {
        let staff = if department == "it" {
            "Kevin Lim"
        } else {
            "Rodel Santos"
        };
        let reached = ["open", "assigned", "in_progress", "resolved", "closed"]
            .iter()
            .position(|s| *s == status)
            .unwrap_or(0);
        let filed = at_noon(today - Days::new(days));
        let hours = |h: i64| filed + chrono::Duration::hours(h);
        let id: i64 = sqlx::query_scalar(
            "INSERT INTO tickets (department, category, location, priority, description, status, filed_by, assigned_to, created_at, \
             resolved_at, closed_at) SELECT $1, $2, $3, $4, $5, $6, f.id, CASE WHEN $9 > 0 THEN s.id END, $10, \
             CASE WHEN $9 > 2 THEN $11 END, CASE WHEN $9 > 3 THEN $12 END FROM users f, users s \
             WHERE f.full_name = $7 AND s.full_name = $8 RETURNING id",
        )
        .bind(department)
        .bind(category)
        .bind(location)
        .bind(priority)
        .bind(description)
        .bind(status)
        .bind(by)
        .bind(staff)
        .bind(reached as i32)
        .bind(filed)
        .bind(hours(20))
        .bind(hours(22))
        .fetch_one(&app.db)
        .await?;
        let events = [
            (
                staff,
                format!("Assigned to {staff}, {priority} priority"),
                "",
                1,
            ),
            (staff, "Started work".into(), "", 3),
            (staff, "Resolved".into(), "Fixed and tested.", 20),
            (by, "Closed".into(), "Working again, thank you.", 22),
        ];
        for (author, event, body, after) in events.into_iter().take(reached) {
            sqlx::query(
                "INSERT INTO ticket_comments (ticket_id, author_id, event, body, created_at) SELECT $1, id, $3, $4, $5 FROM users WHERE full_name = $2",
            )
            .bind(id)
            .bind(author)
            .bind(event)
            .bind(body)
            .bind(hours(after))
            .execute(&app.db)
            .await?;
        }
    }
    Ok(())
}

/// Document fees, and one request at each of the main steps.
async fn document_requests(app: &App, registrar: &User, cashier: &User) -> Result<()> {
    log::info!("seeding document requests");
    // In the order the migration lists them.
    let fees = [
        (15_000, 10),
        (10_000, 5),
        (5_000, 3),
        (5_000, 3),
        (5_000, 5),
        (10_000, 5),
    ];
    let mut types = Vec::new();
    for (t, (fee, processing_days)) in crate::repositories::documents::types(&app.db)
        .await?
        .iter()
        .zip(fees)
    {
        let details = dto::documents::DocumentType {
            fee_centavos: Some(fee),
            processing_days,
        };
        documents::set_type(app, registrar, t.id, details).await?;
        types.push(t.id);
    }

    let parent = users::by_email(&app.db, "maricel.delacruz@example.com")
        .await?
        .expect("parent account");
    let children: Vec<i64> = sqlx::query_scalar(
        "SELECT student_id FROM student_guardians WHERE user_id = $1 ORDER BY student_id",
    )
    .bind(parent.id)
    .fetch_all(&app.db)
    .await?;
    let ask = |child: usize, kind: usize, purpose: &str| {
        let request = dto::documents::NewRequest {
            document_type_ids: vec![types[kind]],
            purpose: purpose.into(),
        };
        documents::request(app, &parent, children[child], request)
    };
    let released = ask(0, 2, "Barangay scholarship application").await?[0];
    documents::approve(app, registrar, released, None).await?;
    documents::record_cash(app, cashier, released, "").await?;
    documents::advance(app, registrar, released, "ready").await?;
    documents::advance(app, registrar, released, "released").await?;
    let to_verify = ask(1, 3, "Math contest requirement").await?[0];
    documents::approve(app, registrar, to_verify, None).await?;
    let proof = billing::Upload {
        method: "qr".into(),
        amount_centavos: fees[3].0,
        reference: "GC-DOC-4471".into(),
        file: Some(PROOF.to_vec()),
    };
    documents::submit_payment(app, &parent, to_verify, proof).await?;
    ask(2, 1, "Copy for the family's records").await?;

    // Two requests from the public form, for records the Registrar can match.
    let graduates: Vec<(String, String, NaiveDate)> = sqlx::query_as(
        "SELECT s.first_name || ' ' || s.last_name, s.student_number, s.birthdate FROM students s \
         JOIN enrollments e ON e.student_id = s.id WHERE e.grade_level_id = 12 AND e.status = 'enrolled' \
         ORDER BY s.id LIMIT 2",
    )
    .fetch_all(&app.db)
    .await?;
    for (n, (full_name, student_number, birthdate)) in graduates.into_iter().enumerate() {
        documents::request_as_graduate(
            app,
            dto::documents::GraduateRequest {
                document_type_ids: vec![types[if n == 0 { 0 } else { 5 }]],
                purpose: "College admission".into(),
                email: email_of(&full_name),
                full_name,
                student_number,
                birthdate,
                phone: "0917 555 0142".into(),
                consent: true,
            },
        )
        .await?;
    }
    Ok(())
}

/// Sends the public application form for one child; returns the enrollment id,
/// the document upload token and the documents asked for.
async fn apply_child(
    app: &App,
    family: &Family,
    child: &Child,
    strand: Option<&str>,
    y: i32,
    lrn: &mut usize,
    dice: &mut Dice,
) -> Result<(i64, Option<String>, Vec<String>)> {
    let born = date(
        y - 5 - child.grade,
        1 + dice.below(12) as u32,
        1 + dice.below(28) as u32,
    );
    *lrn += 1;
    let applied = enrollment::apply(
        app,
        dto::enrollment::Apply {
            last_name: family.surname.into(),
            first_name: child.first.into(),
            middle_name: child.middle.into(),
            suffix: String::new(),
            sex: child.sex.into(),
            birthdate: born,
            lrn: (child.grade > 0).then(|| format!("136540{:06}", lrn)),
            address: family.address.clone(),
            student_email: None,
            grade_level_id: child.grade,
            strand: strand.map(Into::into),
            kind: if dice.chance(85) {
                "new".into()
            } else {
                "transferee".into()
            },
            previous_school: "Marikina Elementary School".into(),
            guardian_name: family.guardian.clone(),
            guardian_relationship: family.relationship.into(),
            guardian_email: family.email.clone(),
            guardian_phone: family.phone.clone(),
            consent: true,
        },
    )
    .await?;
    let id: i64 = applied.reference[4..].parse().expect("reference number");
    let kinds =
        sqlx::query_scalar("SELECT kind FROM enrollment_documents WHERE enrollment_id = $1")
            .bind(id)
            .fetch_all(&app.db)
            .await?;
    Ok((id, applied.upload_token, kinds))
}

/// The DepEd subject group, which sets the grade component weights.
fn grading_group(grade: i32, code: &str) -> &'static str {
    let starts = |prefixes: &[&str]| prefixes.iter().any(|p| code.starts_with(p));
    match grade {
        11 | 12 if starts(&["PR1", "PR2", "III"]) => "shs_research",
        11 | 12
            if starts(&[
                "PRECAL", "BASCAL", "GENBIO", "GENPHY", "BUSMATH", "FABM", "BUSFIN", "APPECO",
                "EAPP", "ENTREP", "EMPTECH",
            ]) =>
        {
            "shs_applied"
        }
        11 | 12 => "shs_core",
        1..=10 if starts(&["MATH", "SCI"]) => "math_science",
        1..=10 if starts(&["MAPEH", "EPP", "TLE"]) => "mapeh_tle",
        _ => "languages",
    }
}

/// A number from 0 to 999 that is the same for the same inputs.
fn hash(parts: &[i64]) -> i64 {
    let h = parts.iter().fold(1_469_598_103_934_665_603_u64, |h, p| {
        (h ^ *p as u64).wrapping_mul(1_099_511_628_211)
    });
    (h % 1000) as i64
}

/// Released grades for the quarters that have ended, class records in progress
/// for the current one, and daily attendance since the first day of classes.
async fn grades_and_attendance(
    app: &App,
    sy: i64,
    y: i32,
    today: NaiveDate,
    registrar: i64,
) -> Result<()> {
    log::info!("seeding grades and attendance");
    let quarter_ends = [
        date(y, 8, 22),
        date(y, 10, 31),
        date(y + 1, 1, 23),
        date(y + 1, 3, 31),
    ];
    let classes: Vec<ClassRow> = sqlx::query_as(
        "SELECT o.id, o.section_id, o.semester, o.teacher_id, sub.grading_group FROM class_offerings o \
         JOIN sections sec ON sec.id = o.section_id JOIN subjects sub ON sub.id = o.subject_id \
         WHERE sec.school_year_id = $1 AND sec.grade_level_id > 0 ORDER BY o.id",
    )
    .bind(sy)
    .fetch_all(&app.db)
    .await?;
    for (offering, section, semester, teacher, group) in classes {
        let students: Vec<i64> = sqlx::query_scalar(
            "SELECT id FROM enrollments WHERE section_id = $1 AND status = 'enrolled'",
        )
        .bind(section)
        .fetch_all(&app.db)
        .await?;
        let weights = weights_of_2015(&group);
        for quarter in academics::quarters(semester, 4) {
            let ends = quarter_ends[(quarter - 1) as usize];
            let started = quarter == 1 || quarter_ends[(quarter - 2) as usize] < today;
            // Past quarters are released; in the current one some teachers are still entering scores.
            let (status, complete) = if ends < today {
                ("released", true)
            } else if started && offering % 5 == 0 {
                ("submitted", true)
            } else if started && offering % 2 == 0 {
                ("draft", false)
            } else {
                continue;
            };
            let max = [
                40 + 10 * (hash(&[offering, quarter.into()]) % 5) as i32,
                100,
                50,
            ];
            let stamp = |days: u64| at_noon(ends + Days::new(days));
            let id: i64 = sqlx::query_scalar(
                "INSERT INTO grade_sheets (offering_id, quarter, ww_max, pt_max, qa_max, status, \
                 submitted_at, submitted_by, locked_at, locked_by, released_at, released_by) \
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $10) RETURNING id",
            )
            .bind(offering)
            .bind(quarter)
            .bind(max[0])
            .bind(max[1])
            .bind(max[2])
            .bind(status)
            .bind((status != "draft").then(|| stamp(3).min(Utc::now())))
            .bind((status != "draft").then_some(teacher).flatten())
            .bind((status == "released").then(|| stamp(6)))
            .bind((status == "released").then_some(registrar))
            .bind((status == "released").then(|| stamp(9)))
            .fetch_one(&app.db)
            .await?;
            for &student in &students {
                // Each learner has a steady level, give or take a few points per component.
                let level = 62 + hash(&[student]) % 37;
                let score = |i: usize| {
                    let pct = (level + hash(&[student, offering, quarter.into(), i as i64]) % 17
                        - 8)
                    .clamp(40, 100);
                    (i64::from(max[i]) * pct + 50) / 100
                };
                let scores = [score(0), score(1), score(2)];
                let (scores, computed) = if complete {
                    let ig = academics::initial_grade(scores, max.map(i64::from), weights);
                    (
                        scores.map(Some),
                        Some((ig as i32, academics::transmute(ig, 6000))),
                    )
                } else {
                    ([Some(scores[0]), Some(scores[1]), None], None)
                };
                sqlx::query(
                    "INSERT INTO grade_entries (sheet_id, enrollment_id, ww, pt, qa, initial_grade, grade) \
                     VALUES ($1, $2, $3, $4, $5, $6, $7)",
                )
                .bind(id)
                .bind(student)
                .bind(scores[0].map(|s| s as i32))
                .bind(scores[1].map(|s| s as i32))
                .bind(scores[2].map(|s| s as i32))
                .bind(computed.map(|c| c.0))
                .bind(computed.map(|c| c.1))
                .execute(&app.db)
                .await?;
            }
        }
    }

    attendance(&app.db, sy, y, today).await?;
    Ok(())
}

/// Attendance for whoever has none yet: weekdays from the first day of classes,
/// less the holidays without classes.
async fn attendance(db: &sqlx::PgPool, sy: i64, y: i32, today: NaiveDate) -> Result<()> {
    let holidays = holidays(y).map(|(day, ..)| day);
    sqlx::query(
        "INSERT INTO student_attendance (enrollment_id, day, status, recorded_by, recorded_at) \
         SELECT e.id, d.day, CASE WHEN r < 940 THEN 'present' WHEN r < 970 THEN 'late' \
         WHEN r < 990 THEN 'absent' ELSE 'excused' END, sec.adviser_id, d.day + time '07:45' - interval '8 hours' \
         FROM enrollments e JOIN sections sec ON sec.id = e.section_id JOIN school_years y ON y.id = sec.school_year_id \
         CROSS JOIN LATERAL (SELECT g::date AS day FROM generate_series(y.starts_on, least($2, y.ends_on), interval '1 day') g) d \
         CROSS JOIN LATERAL (SELECT abs(hashtext(e.id::text || d.day::text)) % 1000 AS r) x \
         WHERE sec.school_year_id = $1 AND e.status = 'enrolled' \
         AND extract(isodow FROM d.day) < 6 AND NOT d.day = ANY($3) \
         AND NOT EXISTS (SELECT 1 FROM student_attendance a WHERE a.enrollment_id = e.id)",
    )
    .bind(sy)
    .bind(today)
    .bind(&holidays[..])
    .execute(db)
    .await?;
    Ok(())
}

fn at_noon(day: NaiveDate) -> DateTime<Utc> {
    Utc.from_utc_datetime(&day.and_hms_opt(4, 0, 0).unwrap())
}

/// The weights of DepEd Order 8, s. 2015, which the sample school years follow.
fn weights_of_2015(group: &str) -> [i64; 3] {
    match group {
        "math_science" => [40, 40, 20],
        "shs_core" => [25, 50, 25],
        "shs_applied" => [25, 45, 30],
        "shs_research" => [35, 40, 25],
        "languages" => [30, 50, 20],
        _ => [20, 60, 20],
    }
}

/// Answers for `share` in ten of the student and teacher pairs.
async fn evaluation_answers(db: &sqlx::PgPool, form: i64, sy: i64, share: i32) -> Result<()> {
    sqlx::query(
        "WITH pair AS (SELECT DISTINCT e.student_id, o.teacher_id FROM class_offerings o JOIN sections s ON s.id = o.section_id \
         JOIN enrollments e ON e.section_id = s.id AND e.status = 'enrolled' WHERE s.school_year_id = $2 AND o.teacher_id IS NOT NULL \
         AND o.semester IS DISTINCT FROM 2 AND abs(hashtext(e.student_id || 'r' || o.teacher_id)) % 10 < $3), \
         done AS (INSERT INTO evaluation_done SELECT $1, student_id, teacher_id FROM pair), \
         r AS (INSERT INTO evaluation_responses (form_id, teacher_id, comment) SELECT $1, teacher_id, \
         CASE abs(hashtext(student_id || 'c' || teacher_id)) % 12 WHEN 0 THEN 'The examples make the lesson easier.' \
         WHEN 1 THEN 'Please give more time for seatwork.' WHEN 2 THEN 'Patient when we ask questions.' ELSE '' END \
         FROM pair RETURNING id, teacher_id) \
         INSERT INTO evaluation_answers (response_id, question_id, score) SELECT r.id, q.id, \
         greatest(1, 5 - abs(hashtext(r.id::text || q.id)) % 3 - abs(hashtext(r.teacher_id || 'q' || q.id)) % 2) \
         FROM r CROSS JOIN evaluation_questions q WHERE q.form_id = $1",
    )
    .bind(form)
    .bind(sy)
    .bind(share)
    .execute(db)
    .await?;
    Ok(())
}
