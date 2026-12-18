//! The rest of the sample school: every ticket category and status, document
//! requests at each step, fuller classes, last school year's records, and so on.
//! It only adds, so `sis-api seed-more` can bring an older sample database up to date.

use super::*;
use crate::services::{import, setup as setup_service};

const PHOTO: &[u8] = include_bytes!("../../seed/sample-photo.jpg");

struct School {
    admin: User,
    owner: User,
    registrar: User,
    cashier: User,
    hr: User,
    /// The current school year and the calendar year it starts in.
    sy: i64,
    y: i32,
    today: NaiveDate,
}

pub async fn add(app: &App) -> Result<()> {
    if not_sample(&app.db).await? > 0 {
        return Err(bad(
            "Some accounts or applications here do not belong to the sample school, so nothing was added",
        ));
    }
    let staff = async |email: &str| {
        users::by_email(&app.db, &format!("{email}@example.com"))
            .await?
            .ok_or_else(|| bad("This is not the sample school. Run seed first."))
    };
    let (sy, starts_on): (i64, NaiveDate) =
        sqlx::query_as("SELECT id, starts_on FROM school_years WHERE is_current")
            .fetch_optional(&app.db)
            .await?
            .ok_or_else(|| bad("This is not the sample school. Run seed first."))?;
    let s = School {
        admin: staff("ramon.bautista").await?,
        owner: staff("teresita.lacson").await?,
        registrar: staff("liza.mendoza").await?,
        cashier: staff("jocelyn.ramos").await?,
        hr: staff("arnel.pascual").await?,
        sy,
        y: starts_on.year(),
        today: billing::today(),
    };
    // Each part is marked when done, so a run that was cut off goes on from there.
    for part in [
        "school",
        "students",
        "history",
        "tickets",
        "documents",
        "leave",
        "preschool",
        "checklists",
    ] {
        let done: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM audit_logs WHERE action = 'sample.added' AND detail = $1)",
        )
        .bind(part)
        .fetch_one(&app.db)
        .await?;
        if done {
            log::info!("{part}: already added");
            continue;
        }
        log::info!("adding {part}");
        match part {
            "school" => school(app, &s).await?,
            "students" => students(app, &s, 0..=12, 0).await?,
            "history" => history(app, &s).await?,
            "tickets" => tickets(app, &s).await?,
            "documents" => documents(app, &s).await?,
            "leave" => leaves(app, &s).await?,
            "preschool" => preschool(app, &s).await?,
            _ => checklists(app, &s).await?,
        }
        crate::repositories::audit::insert(&app.db, s.admin.id, "sample.added", part).await?;
    }
    Ok(())
}

/// Who signs, more staff, a second Grade 7 section, the library, posts, and photos of time records.
async fn school(app: &App, s: &School) -> Result<()> {
    let photo = storage::put(app, PHOTO.to_vec(), &["image/jpeg"]).await?;
    let research = storage::put(app, RESEARCH.to_vec(), &["application/pdf"]).await?;
    let handout = storage::put(app, DOCUMENT.to_vec(), &["application/pdf"]).await?;
    let proof = storage::put(app, PROOF.to_vec(), &["image/png"]).await?;
    let days_ago = |n: u64| at_noon(s.today - Days::new(n));
    let mut tx = app.db.begin().await?;

    // Only what the school has not filled in.
    sqlx::query(
        "UPDATE settings SET address = coalesce(nullif(address, ''), '12 Sampaguita Street, Marikina City'), \
         contact_phone = coalesce(nullif(contact_phone, ''), '(02) 8555 0100'), \
         contact_email = coalesce(nullif(contact_email, ''), 'office@example.com'), \
         deped_school_id = coalesce(nullif(deped_school_id, ''), '400000'), \
         deped_region = coalesce(nullif(deped_region, ''), 'NCR'), \
         deped_division = coalesce(nullif(deped_division, ''), 'Marikina City'), \
         deped_district = coalesce(nullif(deped_district, ''), 'District I'), \
         head_name = coalesce(nullif(head_name, ''), 'Teresita Lacson'), \
         registrar_name = coalesce(nullif(registrar_name, ''), 'Liza Mendoza')",
    )
    .execute(&mut *tx)
    .await?;

    // Two more people for the ticket queues, one person with two roles, and one who has left.
    for (name, roles, active) in [
        ("Danilo Cordero", &["maintenance"][..], true),
        ("Grace Villamor", &["it"][..], true),
        ("Imelda Natividad", &["registrar", "cashier"][..], true),
        ("Victor Salonga", &["faculty"][..], false),
    ] {
        sqlx::query(
            "WITH u AS (INSERT INTO users (email, full_name, password_hash, active) \
             SELECT $1, $2, password_hash, $4 FROM users WHERE id = $5 RETURNING id) \
             INSERT INTO user_roles (user_id, role_id) SELECT u.id, r.id FROM u, roles r WHERE r.key = ANY($3)",
        )
        .bind(format!(
            "{}@example.com",
            name.to_lowercase().replace(' ', ".")
        ))
        .bind(name)
        .bind(roles)
        .bind(active)
        .bind(s.owner.id)
        .execute(&mut *tx)
        .await?;
    }

    // Grade 7 Narra: the subjects and teachers of the other section, in a room of its own.
    let (first, narra): (i64, i64) = sqlx::query_as(
        "INSERT INTO sections (school_year_id, grade_level_id, name, capacity, adviser_id) \
         SELECT s.school_year_id, 7, 'Narra', s.capacity, (SELECT id FROM users WHERE email = 'ana.javier@example.com') \
         FROM sections s WHERE s.school_year_id = $1 AND s.grade_level_id = 7 ORDER BY s.id LIMIT 1 \
         RETURNING (SELECT min(id) FROM sections WHERE school_year_id = $1 AND grade_level_id = 7), id",
    )
    .bind(s.sy)
    .fetch_one(&mut *tx)
    .await?;
    let room: i64 = sqlx::query_scalar("INSERT INTO rooms (name) VALUES ('Room 305') RETURNING id")
        .fetch_one(&mut *tx)
        .await?;
    let classes: Vec<(i64, Option<i64>)> = sqlx::query_as(
        "INSERT INTO class_offerings (section_id, subject_id, teacher_id, semester) \
         SELECT $2, subject_id, teacher_id, semester FROM class_offerings WHERE section_id = $1 ORDER BY id \
         RETURNING id, teacher_id",
    )
    .bind(first)
    .bind(narra)
    .fetch_all(&mut *tx)
    .await?;
    let mut busy: std::collections::HashSet<(i64, i16, NaiveTime)> = sqlx::query_as(
        "SELECT o.teacher_id, l.day, l.starts_at FROM schedule_slots l JOIN class_offerings o ON o.id = l.offering_id \
         JOIN sections s ON s.id = o.section_id WHERE s.school_year_id = $1 AND o.teacher_id IS NOT NULL",
    )
    .bind(s.sy)
    .fetch_all(&mut *tx)
    .await?
    .into_iter()
    .collect();
    let periods: Vec<(NaiveTime, NaiveTime)> = sqlx::query_as(
        "SELECT DISTINCT l.starts_at, l.ends_at FROM schedule_slots l JOIN class_offerings o ON o.id = l.offering_id \
         WHERE o.section_id = $1 ORDER BY 1",
    )
    .bind(first)
    .fetch_all(&mut *tx)
    .await?;
    // Up to four hours a week each, wherever the teacher and the section are both free.
    let mut taken = std::collections::HashSet::new();
    let mut slots: (Vec<i64>, Vec<i16>, Vec<NaiveTime>, Vec<NaiveTime>) = Default::default();
    for (n, (offering, teacher)) in classes.iter().enumerate() {
        let mut hours = 0;
        for turn in 0..5 * periods.len() {
            let day = ((turn + n) % 5) as i16 + 1;
            let (starts_at, ends_at) = periods[(turn / 5 + n) % periods.len()];
            let free = !taken.contains(&(day, starts_at))
                && teacher.is_none_or(|t| !busy.contains(&(t, day, starts_at)));
            if hours < 4 && free {
                taken.insert((day, starts_at));
                if let Some(t) = teacher {
                    busy.insert((*t, day, starts_at));
                }
                slots.0.push(*offering);
                slots.1.push(day);
                slots.2.push(starts_at);
                slots.3.push(ends_at);
                hours += 1;
            }
        }
    }
    sqlx::query(
        "INSERT INTO schedule_slots (offering_id, day, starts_at, ends_at, room_id) \
         SELECT x.*, $5 FROM unnest($1::bigint[], $2::smallint[], $3::time[], $4::time[]) AS x",
    )
    .bind(&slots.0)
    .bind(&slots.1)
    .bind(&slots.2)
    .bind(&slots.3)
    .bind(room)
    .execute(&mut *tx)
    .await?;
    // Its class records so far have the same highest scores as the other section's.
    sqlx::query(
        "INSERT INTO grade_sheets (offering_id, quarter, ww_max, pt_max, qa_max, status, submitted_at, submitted_by, \
         locked_at, locked_by, released_at, released_by) \
         SELECT n.id, g.quarter, g.ww_max, g.pt_max, g.qa_max, g.status, g.submitted_at, g.submitted_by, g.locked_at, \
         g.locked_by, g.released_at, g.released_by FROM grade_sheets g JOIN class_offerings o ON o.id = g.offering_id \
         JOIN class_offerings n ON n.section_id = $2 AND n.subject_id = o.subject_id AND n.semester IS NOT DISTINCT FROM o.semester \
         WHERE o.section_id = $1",
    )
    .bind(first)
    .bind(narra)
    .execute(&mut *tx)
    .await?;

    for (days, title, body, link, file, edited) in [
        (
            34,
            "School calendar and list of holidays",
            "The calendar for the rest of the school year is attached. Dates of the examinations may still change.",
            "",
            Some("School calendar.pdf"),
            true,
        ),
        (
            16,
            "Christmas program",
            "Each grade level presents one number. Rehearsals are after the last class, on the covered court.",
            "",
            None,
            false,
        ),
        (
            5,
            "Enrollment for next school year is open",
            "Families can enroll from the Enrollment page of their account. Balances of this year are settled first.",
            "",
            None,
            false,
        ),
        (
            0,
            "Library hours this week",
            "The library closes at 3:00 PM on Thursday for the inventory of books.",
            "",
            None,
            false,
        ),
    ] {
        sqlx::query(
            "INSERT INTO lms_posts (author_id, title, body, link, file_id, file_name, created_at, edited_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, CASE WHEN $8 THEN $7 + interval '1 day' END)",
        )
        .bind(s.admin.id)
        .bind(title)
        .bind(body)
        .bind(link)
        .bind(file.map(|_| handout))
        .bind(file.unwrap_or_default())
        .bind(days_ago(days).min(Utc::now()))
        .bind(edited)
        .execute(&mut *tx)
        .await?;
    }
    for (days, every, title, body, file) in [
        (
            9,
            2,
            "Handout for this week's lesson",
            "Bring a printed or handwritten copy. We answer the first page together.",
            Some("Handout.pdf"),
        ),
        (
            3,
            3,
            "Performance task",
            "Work in groups of four. The rubric is on the last page of the handout. Due in two weeks.",
            Some("Performance task.pdf"),
        ),
        (
            2,
            4,
            "Scores in the last quiz",
            "Your papers are back. See me after class if a score was not added correctly.",
            None,
        ),
    ] {
        sqlx::query(
            "INSERT INTO lms_posts (offering_id, author_id, title, body, file_id, file_name, created_at) \
             SELECT o.id, o.teacher_id, $2, $3, $4, $5, $6 FROM class_offerings o JOIN sections s ON s.id = o.section_id \
             WHERE s.school_year_id = $1 AND o.teacher_id IS NOT NULL AND o.id % $7 = 0",
        )
        .bind(s.sy)
        .bind(title)
        .bind(body)
        .bind(file.map(|_| handout))
        .bind(file.unwrap_or_default())
        .bind(days_ago(days))
        .bind(every)
        .execute(&mut *tx)
        .await?;
    }

    for (n, (title, authors, keywords, strand, years_ago, status, reason)) in [
        (
            "Rainwater collection for the school garden",
            "Vincent Aquino, Mae Torres",
            "rainwater, garden, conservation",
            "STEM",
            2,
            "published",
            "",
        ),
        (
            "A line-following robot from recycled parts",
            "Joaquin Reyes, Bea Salazar, Ken Uy",
            "robotics, recycling, electronics",
            "STEM",
            1,
            "published",
            "",
        ),
        (
            "Buying habits of learners at the school bazaar",
            "Camille Ocampo, Renz Garcia",
            "consumers, bazaar, spending",
            "ABM",
            1,
            "published",
            "",
        ),
        (
            "Record keeping of small eateries near the school",
            "Trina Mercado, Paulo Cruz",
            "bookkeeping, eatery, small business",
            "ABM",
            0,
            "submitted",
            "",
        ),
        (
            "Oral histories of the oldest residents of the barangay",
            "Ysabel Navarro, Migs Domingo",
            "oral history, community, elders",
            "HUMSS",
            2,
            "published",
            "",
        ),
        (
            "Why Grade 12 learners choose their college course",
            "Gian Flores, Patricia Lopez",
            "career choice, college, guidance",
            "GAS",
            1,
            "published",
            "",
        ),
        (
            "Waiting time at the school clinic",
            "Rhea Castillo, Dom Ramos",
            "clinic, waiting time, service",
            "GAS",
            0,
            "returned",
            "Two names in the list of references have no year. Please complete them.",
        ),
        (
            "Low-cost bread using squash flour",
            "Kyla Bautista, Jomar Santos",
            "baking, squash, food",
            "TVL",
            1,
            "published",
            "",
        ),
        (
            "Maintenance schedule of the school's sewing machines",
            "Aldrin Torres, Cherry Rivera",
            "sewing, maintenance, workshop",
            "TVL",
            0,
            "submitted",
            "",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let submitted = days_ago(40 - 4 * n as u64);
        let decided = (status != "submitted").then_some(s.admin.id);
        sqlx::query(
            "INSERT INTO library_entries (title, authors, abstract, keywords, strand, school_year, file_id, status, reason, \
             submitted_by, submitted_at, decided_by, decided_at) \
             SELECT $1, $2, $3, $4, $5, $6, $7, $8, $9, u.id, $10, $11, $12 FROM users u WHERE u.email = 'josefina.samonte@example.com'",
        )
        .bind(title)
        .bind(authors)
        .bind("The study used a survey, interviews and records of the school. It reports the main findings and lists what the school and the community can do with them.")
        .bind(keywords)
        .bind(strand)
        .bind(format!("{}-{}", s.y - years_ago, s.y - years_ago + 1))
        .bind(research)
        .bind(status)
        .bind(reason)
        .bind(submitted)
        .bind(decided)
        .bind(decided.map(|_| submitted + chrono::Duration::days(3)))
        .execute(&mut *tx)
        .await?;
    }

    // Photos for the last week, one record HR corrected, and one it set aside.
    sqlx::query(
        "UPDATE time_entries SET in_photo_id = $1, out_photo_id = CASE WHEN time_out IS NOT NULL THEN $1 END WHERE day >= $2",
    )
    .bind(photo)
    .bind(s.today - Days::new(7))
    .execute(&mut *tx)
    .await?;
    let cutoff = date(
        s.today.year(),
        s.today.month(),
        if s.today.day() > 15 { 16 } else { 1 },
    );
    sqlx::query(
        "UPDATE time_entries SET edited_by = $1, edited_at = now(), edit_reason = 'Forgot to time out. Confirmed by the guard on duty.', \
         time_out = coalesce(time_out, time '17:00') WHERE id = (SELECT id FROM time_entries WHERE day >= $2 AND NOT void \
         AND time_in < time '17:00' ORDER BY time_out IS NULL DESC, id LIMIT 1)",
    )
    .bind(s.hr.id)
    .bind(cutoff)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO time_entries (employee_id, day, time_in, time_out, void, edited_by, edited_at, edit_reason) \
         SELECT employee_id, day, time '18:30', time '18:31', true, $1, now(), 'Timed in twice by mistake' \
         FROM time_entries WHERE day >= $2 AND NOT void ORDER BY id DESC LIMIT 1",
    )
    .bind(s.hr.id)
    .bind(cutoff)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO employee_loans (employee_id, name, total_centavos, per_cutoff_centavos, stopped) \
         SELECT e.id, x.name, x.total, x.each, x.stopped FROM (VALUES ('jose.morales', 'SSS calamity loan', 1500000, 62500, false), \
         ('rodel.santos', 'Cooperative loan', 600000, 50000, true)) AS x(email, name, total, each, stopped) \
         JOIN users u ON u.email = x.email || '@example.com' JOIN employees e ON e.user_id = u.id",
    )
    .execute(&mut *tx)
    .await?;

    // A class record the Registrar locked but has not released, and one sent back to the teacher.
    sqlx::query(
        "UPDATE grade_sheets SET status = 'locked', locked_at = now(), locked_by = $1 WHERE id IN \
         (SELECT id FROM grade_sheets WHERE status = 'submitted' ORDER BY id LIMIT 4)",
    )
    .bind(s.registrar.id)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "UPDATE grade_sheets SET returned_reason = 'Two learners have no written work score. Please check.' \
         WHERE id = (SELECT min(id) FROM grade_sheets WHERE status = 'draft')",
    )
    .execute(&mut *tx)
    .await?;

    // Proofs of payment the Cashier could not accept.
    sqlx::query(
        "INSERT INTO payments (enrollment_id, method, amount_centavos, reference, receipt_file_id, status, rejection_reason, \
         submitted_by, submitted_at, decided_by, decided_at) \
         SELECT x.id, CASE WHEN x.n % 2 = 0 THEN 'qr' ELSE 'bank' END, 500000 + 100000 * x.n, 'REF-' || (88100 + x.n), $2, 'rejected', \
         (ARRAY['The reference number does not match our bank record', 'The screenshot is blurred. Please send a clearer one.', \
         'This receipt was already used for another payment'])[x.n], x.user_id, $3, $4, $3 + interval '1 day' \
         FROM (SELECT e.id, g.user_id, row_number() OVER (ORDER BY e.id)::int AS n FROM enrollments e \
         JOIN LATERAL (SELECT user_id FROM student_guardians WHERE student_id = e.student_id LIMIT 1) g ON true \
         WHERE e.school_year_id = $1 AND e.status = 'enrolled' AND e.id % 11 = 0) x WHERE x.n <= 3",
    )
    .bind(s.sy)
    .bind(proof)
    .bind(days_ago(12))
    .bind(s.cashier.id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    let open: Option<i64> = sqlx::query_scalar(
        "SELECT f.id FROM evaluation_forms f WHERE $1 BETWEEN f.opens_on AND f.closes_on \
         AND NOT EXISTS (SELECT 1 FROM evaluation_done d WHERE d.form_id = f.id) LIMIT 1",
    )
    .bind(s.today)
    .fetch_optional(&app.db)
    .await?;
    if let Some(form) = open {
        evaluation_answers(&app.db, form, s.sy, 4).await?;
    }
    Ok(())
}

/// A Nursery and a Kinder 1 class, with the subjects, fees and timetable of Kinder 2.
async fn preschool(app: &App, s: &School) -> Result<()> {
    let mut tx = app.db.begin().await?;
    for (grade, code, section, teacher) in [
        (-2, "N", "Santan", "Rosario Abad"),
        (-1, "K1", "Adelfa", "Luzviminda Marquez"),
    ] {
        sqlx::query("UPDATE grade_levels SET offered = true WHERE id = $1")
            .bind(grade)
            .execute(&mut *tx)
            .await?;
        let adviser: i64 = sqlx::query_scalar(
            "WITH u AS (INSERT INTO users (email, full_name, password_hash) \
             SELECT $1, $2, password_hash FROM users WHERE id = $3 RETURNING id), \
             r AS (INSERT INTO user_roles (user_id, role_id) SELECT u.id, r.id FROM u, roles r WHERE r.key = 'faculty') \
             SELECT id FROM u",
        )
        .bind(email_of(&teacher.replace(' ', ".")))
        .bind(teacher)
        .bind(s.owner.id)
        .fetch_one(&mut *tx)
        .await?;
        // The subject codes of Kinder 2 start with K.
        sqlx::query(
            "INSERT INTO subjects (grade_level_id, code, name, grading_group) \
             SELECT $1, $2 || substr(code, 2), name, grading_group FROM subjects WHERE grade_level_id = 0",
        )
        .bind(grade)
        .bind(code)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "INSERT INTO fee_items (school_year_id, grade_level_id, name, amount_centavos) \
             SELECT school_year_id, $1, name, amount_centavos FROM fee_items WHERE grade_level_id = 0 ORDER BY id",
        )
        .bind(grade)
        .execute(&mut *tx)
        .await?;
        let id: i64 = sqlx::query_scalar(
            "INSERT INTO sections (school_year_id, grade_level_id, name, capacity, adviser_id) VALUES ($1, $2, $3, 20, $4) RETURNING id",
        )
        .bind(s.sy)
        .bind(grade)
        .bind(section)
        .bind(adviser)
        .fetch_one(&mut *tx)
        .await?;
        sqlx::query(
            "WITH room AS (INSERT INTO rooms (name) VALUES ($1) RETURNING id), \
             o AS (INSERT INTO class_offerings (section_id, subject_id, teacher_id) \
             SELECT $2, id, $3 FROM subjects WHERE grade_level_id = $4 RETURNING id, subject_id) \
             INSERT INTO schedule_slots (offering_id, day, starts_at, ends_at, room_id) \
             SELECT o.id, l.day, l.starts_at, l.ends_at, room.id FROM room, o JOIN subjects n ON n.id = o.subject_id \
             JOIN subjects k ON k.grade_level_id = 0 AND k.name = n.name \
             JOIN class_offerings c ON c.subject_id = k.id JOIN sections t ON t.id = c.section_id AND t.school_year_id = $5 \
             JOIN schedule_slots l ON l.offering_id = c.id",
        )
        .bind(format!("{} Room", if grade == -2 { "Nursery" } else { "Kinder 1" }))
        .bind(id)
        .bind(adviser)
        .bind(grade)
        .bind(s.sy)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    students(app, s, -2..=-1, 500).await
}

/// Nursery and Kinder progress: last year and the past quarters are released. In the
/// current quarter Nursery is submitted and Kinder 1 is half done.
async fn checklists(app: &App, s: &School) -> Result<()> {
    let mut tx = app.db.begin().await?;
    sqlx::query(
        "INSERT INTO checklists (section_id, period, status, submitted_at, released_at) \
         SELECT sec.id, p, CASE WHEN q.ends < $1 THEN 'released' WHEN sec.grade_level_id = -2 THEN 'submitted' ELSE 'draft' END, \
         CASE WHEN q.ends < $1 THEN q.ends + 3 WHEN sec.grade_level_id = -2 THEN now() END, CASE WHEN q.ends < $1 THEN q.ends + 9 END \
         FROM sections sec JOIN school_years y ON y.id = sec.school_year_id CROSS JOIN generate_series(1, 4) p \
         CROSS JOIN LATERAL (SELECT y.starts_on + (y.ends_on - y.starts_on) * p / 4 AS ends, \
           y.starts_on + (y.ends_on - y.starts_on) * (p - 1) / 4 AS starts) q \
         WHERE sec.grade_level_id <= 0 AND y.periods = 4 \
         AND (q.ends < $1 OR (q.starts <= $1 AND sec.grade_level_id < 0)) ON CONFLICT DO NOTHING",
    )
    .bind(s.today)
    .execute(&mut *tx)
    .await?;
    // Learners do better with each quarter. Every other one is left for the teacher in a draft.
    sqlx::query(
        "INSERT INTO checklist_ratings (enrollment_id, period, item_id, rating) \
         SELECT e.id, c.period, i.id, CASE WHEN n.roll < 25 + c.period * 15 THEN 'C' WHEN n.roll < 80 + c.period * 4 THEN 'D' ELSE 'B' END \
         FROM checklists c JOIN sections sec ON sec.id = c.section_id \
         JOIN enrollments e ON e.section_id = sec.id AND e.status = 'enrolled' \
         JOIN checklist_items i ON i.grade_level_id = sec.grade_level_id AND i.active \
         CROSS JOIN LATERAL (SELECT abs(hashtext(e.id || '-' || i.id)) % 100 AS roll) n \
         WHERE c.status <> 'draft' OR e.id % 2 = 0 ON CONFLICT DO NOTHING",
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO checklist_remarks (enrollment_id, period, remarks) \
         SELECT e.id, c.period, (ARRAY['Enjoys story time and answers questions about the characters.', \
           'Plays well with classmates. Practice holding a pencil at home.', 'Is more confident speaking in class this quarter.', \
           'Needs reminders to finish a task. Short activities at home will help.', 'Counts with ease and helps classmates.']) \
           [1 + abs(hashtext(e.id || 'r' || c.period)) % 5] \
         FROM checklists c JOIN enrollments e ON e.section_id = c.section_id AND e.status = 'enrolled' \
         WHERE c.status <> 'draft' OR e.id % 2 = 0 ON CONFLICT DO NOTHING",
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

/// Students brought in from the school's old list, so the classes are fuller.
/// `first` keeps their contact details apart from those of an earlier run.
async fn students(
    app: &App,
    s: &School,
    grades: std::ops::RangeInclusive<i32>,
    first: usize,
) -> Result<()> {
    let sections: Vec<(String, i32, String, i64)> = sqlx::query_as(
        "SELECT s.name, s.grade_level_id, g.name, 18 - (SELECT count(*) FROM enrollments e WHERE e.section_id = s.id \
         AND e.status IN ('registered', 'enrolled')) FROM sections s JOIN grade_levels g ON g.id = s.grade_level_id \
         WHERE s.school_year_id = $1 AND s.grade_level_id BETWEEN $2 AND $3 ORDER BY s.id",
    )
    .bind(s.sy)
    .bind(grades.start())
    .bind(grades.end())
    .fetch_all(&app.db)
    .await?;
    let mut dice = Dice(0x11_2026_0704 + first as u64);
    let mut rows = Vec::new();
    for (section, grade, grade_level, missing) in sections {
        for _ in 0..missing.max(0) {
            let n = first + rows.len();
            let surname = dice.pick(&SURNAMES);
            let girl = dice.chance(50);
            let father = dice.chance(35);
            let guardian = format!(
                "{} {surname}",
                if father {
                    dice.pick(&FATHERS)
                } else {
                    dice.pick(&MOTHERS)
                }
            );
            rows.push(dto::import::Row {
                line: rows.len() as i32 + 2,
                student_number: String::new(),
                lrn: if grade > 0 {
                    format!("136541{:06}", n + 1)
                } else {
                    String::new()
                },
                last_name: surname.into(),
                first_name: if girl {
                    dice.pick(&GIRLS)
                } else {
                    dice.pick(&BOYS)
                }
                .into(),
                middle_name: dice.pick(&SURNAMES).into(),
                suffix: String::new(),
                sex: if girl { "Female" } else { "Male" }.into(),
                birthdate: date(
                    s.y - 5 - grade,
                    1 + dice.below(12) as u32,
                    1 + dice.below(28) as u32,
                )
                .to_string(),
                address: format!(
                    "{} {}, Marikina City",
                    10 + dice.below(180),
                    dice.pick(&STREETS)
                ),
                student_email: String::new(),
                grade_level: grade_level.clone(),
                section: section.clone(),
                guardian_email: email_of(&format!("{guardian}{}", n + 1)),
                guardian_name: guardian,
                guardian_relationship: if father { "Father" } else { "Mother" }.into(),
                guardian_phone: format!("0918 555 {:04}", n + 1),
                paid: (5_000 * (2 + dice.below(6))).to_string(),
            });
        }
    }
    let import = dto::import::Import {
        school_year_id: s.sy,
        rows,
        save: true,
        consent: true,
    };
    let result = import::students(app, &s.registrar, import).await?;
    log::info!(
        "{} students imported, {} lines left out",
        result.ready,
        result.problems.len()
    );
    // They sign in with the password of the other sample accounts.
    sqlx::query(
        "UPDATE users SET password_hash = (SELECT password_hash FROM users WHERE id = $1) WHERE password_hash IS NULL AND NOT is_demo",
    )
    .bind(s.owner.id)
    .execute(&app.db)
    .await?;
    // Each has the scores of one learner of the same subject, whichever that is.
    sqlx::query(
        "INSERT INTO grade_entries (sheet_id, enrollment_id, ww, pt, qa, initial_grade, grade) \
         SELECT g.id, e.id, m.ww, m.pt, m.qa, m.initial_grade, m.grade FROM enrollments e \
         JOIN class_offerings o ON o.section_id = e.section_id JOIN grade_sheets g ON g.offering_id = o.id \
         CROSS JOIN LATERAL (SELECT x.* FROM grade_entries x JOIN grade_sheets gx ON gx.id = x.sheet_id \
         JOIN class_offerings ox ON ox.id = gx.offering_id JOIN sections sx ON sx.id = ox.section_id \
         WHERE ox.subject_id = o.subject_id AND gx.quarter = g.quarter AND gx.status = g.status AND gx.ww_max = g.ww_max \
         AND sx.school_year_id = $1 ORDER BY hashtext(e.id || 'm' || x.enrollment_id || 's' || x.sheet_id) LIMIT 1) m \
         WHERE e.school_year_id = $1 AND e.status = 'enrolled' \
         AND NOT EXISTS (SELECT 1 FROM grade_entries d JOIN grade_sheets gd ON gd.id = d.sheet_id \
         WHERE d.enrollment_id = e.id) ON CONFLICT DO NOTHING",
    )
    .bind(s.sy)
    .execute(&app.db)
    .await?;
    attendance(&app.db, s.sy, s.y, s.today).await?;

    // Two learners of the first Grade 7 section move, and their grades come along.
    let narra: i64 = sqlx::query_scalar(
        "SELECT id FROM sections WHERE school_year_id = $1 AND name = 'Narra' AND grade_level_id = 7",
    )
    .bind(s.sy)
    .fetch_one(&app.db)
    .await?;
    let moving: Vec<i64> = sqlx::query_scalar(
        "SELECT e.id FROM enrollments e WHERE e.school_year_id = $1 AND e.grade_level_id = 7 AND e.status = 'enrolled' \
         AND e.section_id <> $2 ORDER BY e.id DESC LIMIT 2",
    )
    .bind(s.sy)
    .bind(narra)
    .fetch_all(&app.db)
    .await?;
    let transfer = dto::enrollment::Transfer {
        section_id: narra,
        reason: "Requested by the family, to ride with a sibling".into(),
    };
    enrollment::transfer(app, &s.registrar, &moving, transfer).await
}

/// Last school year for about two thirds of the learners, so Form 137 has an earlier year to show.
async fn history(app: &App, s: &School) -> Result<()> {
    let name = format!("{}-{}", s.y - 1, s.y);
    let last: Option<i64> = sqlx::query_scalar("SELECT id FROM school_years WHERE name = $1")
        .bind(&name)
        .fetch_optional(&app.db)
        .await?;
    let last = match last {
        Some(id) => id,
        None => {
            let year = dto::setup::SchoolYear {
                name,
                starts_on: date(s.y - 1, 6, 16),
                ends_on: date(s.y, 3, 31),
                downpayment_centavos: 500_000,
                periods: 4,
                grading_rules_id: 1,
                period_starts: Vec::new(),
            };
            setup_service::create_school_year(app, &s.admin, year).await?
        }
    };
    let ends_on = at_noon(date(s.y, 3, 31));
    let mut tx = app.db.begin().await?;
    sqlx::query(
        "INSERT INTO sections (school_year_id, grade_level_id, name, strand, capacity, adviser_id) \
         SELECT $2, grade_level_id, name, strand, capacity, adviser_id FROM sections \
         WHERE school_year_id = $1 AND grade_level_id < 12 AND name <> 'Narra' ON CONFLICT DO NOTHING",
    )
    .bind(s.sy)
    .bind(last)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO class_offerings (section_id, subject_id, teacher_id, semester) \
         SELECT n.id, o.subject_id, o.teacher_id, o.semester FROM class_offerings o JOIN sections c ON c.id = o.section_id \
         JOIN sections n ON n.school_year_id = $2 AND n.name = c.name WHERE c.school_year_id = $1 ON CONFLICT DO NOTHING",
    )
    .bind(s.sy)
    .bind(last)
    .execute(&mut *tx)
    .await?;
    // Everything of that year was paid before this system was used.
    sqlx::query(
        "INSERT INTO enrollments (school_year_id, student_id, grade_level_id, strand, kind, status, section_id, previous_school, \
         guardian_name, guardian_relationship, guardian_email, guardian_phone, consent_at, submitted_at, decided_at, decided_by, \
         downpayment_centavos, paid_before_centavos) \
         SELECT $2, e.student_id, e.grade_level_id - 1, n.strand, 'new', 'enrolled', n.id, e.previous_school, e.guardian_name, \
         e.guardian_relationship, e.guardian_email, e.guardian_phone, y.starts_on - 45, y.starts_on - 45, y.starts_on - 40, $3, 0, \
         (SELECT coalesce(sum(f.amount_centavos), 0) FROM fee_items f WHERE f.school_year_id = $1 AND f.grade_level_id = e.grade_level_id - 1) \
         FROM enrollments e JOIN school_years y ON y.id = $2 JOIN sections n ON n.school_year_id = $2 \
         AND n.grade_level_id = e.grade_level_id - 1 AND (n.strand IS NULL OR n.strand = e.strand) \
         WHERE e.school_year_id = $1 AND e.status = 'enrolled' AND e.kind <> 'transferee' AND e.grade_level_id > 0 \
         AND abs(hashtext('h' || e.student_id)) % 3 < 2 \
         AND NOT EXISTS (SELECT 1 FROM enrollments p WHERE p.school_year_id = $2 AND p.student_id = e.student_id)",
    )
    .bind(s.sy)
    .bind(last)
    .bind(s.registrar.id)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO enrollment_fees (enrollment_id, name, amount_centavos) SELECT e.id, f.name, f.amount_centavos \
         FROM enrollments e JOIN fee_items f ON f.school_year_id = $1 AND f.grade_level_id = e.grade_level_id \
         WHERE e.school_year_id = $2 ORDER BY e.id, f.id",
    )
    .bind(s.sy)
    .bind(last)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "UPDATE enrollments e SET kind = 'returning', previous_school = '' WHERE e.school_year_id = $1 AND e.kind = 'new' \
         AND EXISTS (SELECT 1 FROM enrollments p WHERE p.school_year_id = $2 AND p.student_id = e.student_id)",
    )
    .bind(s.sy)
    .bind(last)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO grade_sheets (offering_id, quarter, ww_max, pt_max, qa_max, status, submitted_at, submitted_by, \
         locked_at, locked_by, released_at, released_by) \
         SELECT o.id, q, 50, 100, 50, 'released', $2, o.teacher_id, $2, $3, $2, $3 FROM class_offerings o \
         JOIN sections c ON c.id = o.section_id CROSS JOIN generate_series(1, 4) q \
         WHERE c.school_year_id = $1 AND c.grade_level_id > 0 AND (o.semester IS NULL OR (q + 1) / 2 = o.semester) \
         ON CONFLICT DO NOTHING",
    )
    .bind(last)
    .bind(ends_on)
    .bind(s.registrar.id)
    .execute(&mut *tx)
    .await?;
    // The same computation as a class record: each part rounded to two decimals, then transmuted.
    sqlx::query(
        "INSERT INTO grade_entries (sheet_id, enrollment_id, ww, pt, qa, initial_grade, grade) \
         SELECT x.sheet, x.enrollment, x.ww, x.pt, x.qa, i.ig, \
         CASE WHEN i.ig >= r.passing_initial THEN 75 + (i.ig - r.passing_initial) * 25 / (10000 - r.passing_initial) \
         ELSE 60 + i.ig * 15 / r.passing_initial END \
         FROM (SELECT g.id AS sheet, e.id AS enrollment, w.rules_id, w.ww AS a, w.pt AS b, w.qa AS c, \
         (l.v + abs(hashtext(g.id || 'w' || e.id)) % 13) / 2 AS ww, l.v + abs(hashtext(g.id || 'p' || e.id)) % 13 AS pt, \
         (l.v + abs(hashtext(g.id || 'q' || e.id)) % 13) / 2 AS qa \
         FROM enrollments e CROSS JOIN LATERAL (SELECT 64 + abs(hashtext('level' || e.student_id)) % 24 AS v) l \
         JOIN class_offerings o ON o.section_id = e.section_id JOIN grade_sheets g ON g.offering_id = o.id \
         JOIN subjects sub ON sub.id = o.subject_id JOIN school_years y ON y.id = e.school_year_id \
         JOIN grading_weights w ON w.rules_id = y.grading_rules_id AND w.grading_group = sub.grading_group \
         WHERE e.school_year_id = $1) x JOIN grading_rules r ON r.id = x.rules_id \
         CROSS JOIN LATERAL (SELECT (x.ww * 200 * x.a + 50) / 100 + (x.pt * 100 * x.b + 50) / 100 + (x.qa * 200 * x.c + 50) / 100 AS ig) i \
         ON CONFLICT DO NOTHING",
    )
    .bind(last)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    attendance(&app.db, last, s.y - 1, s.today).await
}

/// One ticket for each category not yet used, at every step.
async fn tickets(app: &App, s: &School) -> Result<()> {
    // Days ago, department, category, location, priority, description, course, who filed it, with a photo.
    let rows = [
        (
            41,
            "maintenance",
            "Cleaning",
            "Covered court",
            "normal",
            "The court needs sweeping and mopping before the intramurals.",
            "closed",
            "Jose Morales",
            false,
        ),
        (
            38,
            "it",
            "Computer",
            "Computer Laboratory, unit 12",
            "high",
            "The computer restarts by itself in the middle of class.",
            "closed",
            "Isidro Tolentino",
            true,
        ),
        (
            33,
            "maintenance",
            "Grounds and building",
            "Front gate",
            "high",
            "The hinge of the small gate is loose and the gate drags on the ground.",
            "closed",
            "Liza Mendoza",
            true,
        ),
        (
            29,
            "it",
            "Software",
            "Cashier's office",
            "normal",
            "The spreadsheet program asks for a license every time it opens.",
            "closed",
            "Jocelyn Ramos",
            false,
        ),
        (
            27,
            "maintenance",
            "Other",
            "Faculty room",
            "low",
            "Please copy the key of cabinet 3. Only one is left.",
            "withdrawn",
            "Ana Javier",
            false,
        ),
        (
            22,
            "it",
            "Other",
            "Audio-visual room",
            "low",
            "Two extension cords to borrow for the book fair.",
            "withdrawn",
            "Josefina Samonte",
            false,
        ),
        (
            20,
            "maintenance",
            "Electrical",
            "Library",
            "urgent",
            "One outlet sparks when the lamp is plugged in. We covered it with tape.",
            "closed",
            "Josefina Samonte",
            true,
        ),
        (
            15,
            "it",
            "Projector and sound",
            "Covered court",
            "high",
            "The left speaker has no sound.",
            "reopened",
            "Benjamin Del Rosario",
            false,
        ),
        (
            13,
            "maintenance",
            "Plumbing",
            "Canteen sink",
            "high",
            "Water drains slowly and smells.",
            "resolved",
            "Teodora Ignacio",
            true,
        ),
        (
            12,
            "it",
            "Internet",
            "Room 202",
            "normal",
            "The connection drops every few minutes during online videos.",
            "resolved",
            "Estela Macaraeg",
            false,
        ),
        (
            10,
            "maintenance",
            "Air conditioning",
            "Registrar's office",
            "normal",
            "The unit runs but the air is not cold.",
            "in_progress",
            "Liza Mendoza",
            false,
        ),
        (
            8,
            "it",
            "Printer",
            "Faculty room",
            "normal",
            "Paper jams on every two-sided print.",
            "in_progress",
            "Diosdado Panganiban",
            false,
        ),
        (
            7,
            "maintenance",
            "Grounds and building",
            "Stairs to the second floor",
            "urgent",
            "The rubber edge of the fifth step came off. Someone may slip.",
            "in_progress",
            "Lourdes Valdez",
            true,
        ),
        (
            5,
            "maintenance",
            "Cleaning",
            "Science Laboratory",
            "low",
            "The fume hood and the cabinets need a general cleaning.",
            "assigned",
            "Carmela De Guzman",
            false,
        ),
        (
            5,
            "it",
            "Software",
            "Computer Laboratory",
            "normal",
            "Please install the geometry program on all units for Grade 9.",
            "assigned",
            "Federico Sison",
            false,
        ),
        (
            3,
            "it",
            "Computer",
            "HR office",
            "normal",
            "The keyboard has three keys that do not work.",
            "assigned",
            "Arnel Pascual",
            false,
        ),
        (
            2,
            "maintenance",
            "Furniture and carpentry",
            "Room 104",
            "normal",
            "The door of the bookshelf fell off its hinge.",
            "open",
            "Gloria Manalo",
            true,
        ),
        (
            1,
            "maintenance",
            "Electrical",
            "Room 203",
            "high",
            "The ceiling fan makes a loud noise and shakes.",
            "open",
            "Herminia Dizon",
            false,
        ),
        (
            1,
            "it",
            "Account and sign-in",
            "Grade 6",
            "normal",
            "A learner cannot open the student account after three tries.",
            "open",
            "Teodora Ignacio",
            false,
        ),
        (
            0,
            "maintenance",
            "Other",
            "Parking area",
            "low",
            "The lines of the parking spaces have faded.",
            "open",
            "Marilou Evangelista",
            false,
        ),
    ];
    let photo = storage::put(app, PHOTO.to_vec(), &["image/jpeg"]).await?;
    let mut tx = app.db.begin().await?;
    for (n, (days, department, category, location, priority, text, course, by, with_photo)) in
        rows.into_iter().enumerate()
    {
        let staff = match (department, n % 2) {
            ("it", 0) => "Kevin Lim",
            ("it", _) => "Grace Villamor",
            (_, 0) => "Rodel Santos",
            _ => "Danilo Cordero",
        };
        // Who did what, how many hours after it was filed, and what they wrote.
        let assigned = (
            staff,
            format!("Assigned to {staff}, {priority} priority"),
            "",
            1,
        );
        let mut events = match course {
            "open" => vec![],
            "withdrawn" => vec![(
                by,
                "Closed without work".to_string(),
                "Already settled, thank you.",
                4,
            )],
            _ => vec![assigned],
        };
        if ["in_progress", "resolved", "closed", "reopened"].contains(&course) {
            events.push((staff, "Started work".into(), "", 5));
            events.push((
                staff,
                String::new(),
                "Checked on site. I need one part, which arrives tomorrow.",
                6,
            ));
            events.push((
                by,
                String::new(),
                "Noted. The room is free after 3:00 in the afternoon.",
                7,
            ));
        }
        if ["resolved", "closed", "reopened"].contains(&course) {
            events.push((
                staff,
                "Resolved".into(),
                "Replaced the part and tested it.",
                30,
            ));
        }
        if course == "closed" {
            events.push((by, "Closed".into(), "It works again.", 34));
        }
        if course == "reopened" {
            events.push((
                by,
                "Reopened".into(),
                "The same thing happened this morning.",
                54,
            ));
        }
        let status = match course {
            "withdrawn" => "closed",
            "reopened" => "in_progress",
            other => other,
        };
        let filed = at_noon(s.today - Days::new(days)).min(Utc::now());
        let hours = |h: i64| filed + chrono::Duration::hours(h);
        let resolved = ["resolved", "closed"].contains(&course).then(|| hours(30));
        let closed = match course {
            "closed" => Some(hours(34)),
            "withdrawn" => Some(hours(4)),
            _ => None,
        };
        let id: i64 = sqlx::query_scalar(
            "INSERT INTO tickets (department, category, location, priority, description, file_id, status, filed_by, assigned_to, \
             created_at, resolved_at, closed_at) SELECT $1, $2, $3, $4, $5, $6, $7, f.id, CASE WHEN $10 THEN a.id END, $11, $12, $13 \
             FROM users f, users a WHERE f.full_name = $8 AND a.full_name = $9 LIMIT 1 RETURNING id",
        )
        .bind(department)
        .bind(category)
        .bind(location)
        .bind(priority)
        .bind(text)
        .bind(with_photo.then_some(photo))
        .bind(status)
        .bind(by)
        .bind(staff)
        .bind(!["open", "withdrawn"].contains(&course))
        .bind(filed)
        .bind(resolved)
        .bind(closed)
        .fetch_one(&mut *tx)
        .await?;
        for (who, event, body, after) in events {
            sqlx::query(
                "INSERT INTO ticket_comments (ticket_id, author_id, event, body, created_at) \
                 SELECT $1, id, $3, $4, $5 FROM users WHERE full_name = $2 ORDER BY id LIMIT 1",
            )
            .bind(id)
            .bind(who)
            .bind(event)
            .bind(body)
            .bind(hours(after))
            .execute(&mut *tx)
            .await?;
        }
        if course == "open" {
            sqlx::query(
                "INSERT INTO notifications (user_id, title, body, created_at) SELECT u.id, $1, $2, $3 FROM users u \
                 JOIN user_roles ur ON ur.user_id = u.id JOIN roles r ON r.id = ur.role_id WHERE r.key = $4 AND u.active",
            )
            .bind(format!("New ticket {}", crate::services::tickets::reference(id)))
            .bind(format!("{category} at {location}, {priority} priority"))
            .bind(filed)
            .bind(department)
            .execute(&mut *tx)
            .await?;
        }
    }
    tx.commit().await?;
    Ok(())
}

/// Requests for every kind of document, at every step.
async fn documents(app: &App, s: &School) -> Result<()> {
    let types: Vec<(i64, i64)> = sqlx::query_as(
        "SELECT id, fee_centavos FROM document_types WHERE fee_centavos IS NOT NULL ORDER BY id",
    )
    .fetch_all(&app.db)
    .await?;
    // Graduating learners first, so certificates of graduation are asked by the right families.
    let families: Vec<(i64, String)> = sqlx::query_as(
        "SELECT e.student_id, min(u.email) FROM enrollments e JOIN student_guardians g ON g.student_id = e.student_id \
         JOIN users u ON u.id = g.user_id WHERE e.school_year_id = $1 AND e.status = 'enrolled' \
         AND u.email <> 'maricel.delacruz@example.com' GROUP BY e.student_id, e.grade_level_id \
         ORDER BY e.grade_level_id DESC, e.student_id LIMIT 12",
    )
    .bind(s.sy)
    .fetch_all(&app.db)
    .await?;
    for (n, (kind, purpose, reach)) in [
        (0, "Transfer to another school", "released"),
        (5, "College application", "rejected"),
        (4, "Scholarship renewal", "released"),
        (0, "College application", "processing"),
        (3, "Student exchange program", "ready"),
        (2, "Passport application", "verified"),
        (1, "Lost the original report card", "ready"),
        (4, "Health card of the family", "for_payment"),
        (3, "Varsity tryout", "refused_proof"),
        (2, "Travel with a relative", "rejected"),
        (1, "Scholarship requirement", "processing"),
        (0, "Records for the family", "requested"),
    ]
    .into_iter()
    .enumerate()
    {
        let (Some((student, email)), Some((kind, fee))) = (families.get(n), types.get(kind)) else {
            continue;
        };
        let parent = users::by_email(&app.db, email)
            .await?
            .ok_or(AppError::NotFound)?;
        if reach == "verified" {
            // From the public form, matched to the student's record by the Registrar.
            let (full_name, student_number, birthdate) = sqlx::query_as(
                "SELECT first_name || ' ' || last_name, student_number, birthdate FROM students WHERE id = $1",
            )
            .bind(student)
            .fetch_one(&app.db)
            .await?;
            let request = dto::documents::GraduateRequest {
                document_type_ids: vec![*kind],
                purpose: purpose.into(),
                full_name,
                student_number,
                birthdate,
                email: email.clone(),
                phone: "0917 555 0177".into(),
                consent: true,
            };
            super::documents::request_as_graduate(app, request).await?;
            let id: i64 = sqlx::query_scalar("SELECT max(id) FROM document_requests")
                .fetch_one(&app.db)
                .await?;
            super::documents::approve(app, &s.registrar, id, Some(*student)).await?;
            continue;
        }
        let request = dto::documents::NewRequest {
            document_type_ids: vec![*kind],
            purpose: purpose.into(),
        };
        let id = super::documents::request(app, &parent, *student, request).await?[0];
        if reach == "rejected" {
            let reason = if purpose == "College application" {
                "The learner has not finished Grade 12 yet. Please ask again after the end of classes."
            } else {
                "A certificate for the same purpose was released last week."
            };
            super::documents::reject(app, &s.registrar, id, reason).await?;
        }
        if ["requested", "rejected"].contains(&reach) {
            continue;
        }
        super::documents::approve(app, &s.registrar, id, None).await?;
        if reach == "refused_proof" {
            let proof = billing::Upload {
                method: "qr".into(),
                amount_centavos: *fee,
                reference: "GC-DOC-5120".into(),
                file: Some(PROOF.to_vec()),
            };
            let payment = super::documents::submit_payment(app, &parent, id, proof).await?;
            let reason = "The screenshot shows a different amount";
            billing::reject(app, &s.cashier, payment, reason).await?;
        }
        if ["for_payment", "refused_proof"].contains(&reach) {
            continue;
        }
        if *fee > 0 {
            super::documents::record_cash(app, &s.cashier, id, "").await?;
        }
        // The payment itself moved the request to processing.
        for step in ["ready", "released"] {
            if reach == "processing" {
                break;
            }
            super::documents::advance(app, &s.registrar, id, step).await?;
            if step == reach {
                break;
            }
        }
        // Filed on different days, the oldest first.
        sqlx::query(
            "UPDATE document_requests SET requested_at = now() - make_interval(days => $2) WHERE id = $1",
        )
        .bind(id)
        .bind(14 - n as i32)
        .execute(&app.db)
        .await?;
    }
    Ok(())
}

/// Leave of every kind, with half days, a cancelled one, and days HR set for one person.
async fn leaves(app: &App, s: &School) -> Result<()> {
    // Mondays from next month on, where nobody has a time record yet.
    let monday = s.today
        + Days::new(u64::from(7 - s.today.weekday().num_days_from_monday()))
        + chrono::Duration::weeks(4);
    for (name, kind, weeks, length, half, reason, status) in [
        (
            "estela.macaraeg",
            "maternity",
            3,
            104,
            None,
            "Expected delivery in the middle of the leave",
            "approved",
        ),
        (
            "federico.sison",
            "paternity",
            1,
            6,
            None,
            "Birth of our second child",
            "approved",
        ),
        (
            "perla.gutierrez",
            "solo_parent",
            0,
            0,
            None,
            "Meeting at my child's school",
            "approved",
        ),
        (
            "mila.fernandez",
            "solo_parent",
            2,
            1,
            None,
            "Medical checkup of my child",
            "",
        ),
        (
            "jose.morales",
            "sick",
            0,
            0,
            Some("morning"),
            "Dental appointment",
            "approved",
        ),
        (
            "kevin.lim",
            "vacation",
            1,
            0,
            Some("afternoon"),
            "Renewal of driver's license",
            "",
        ),
        (
            "benjamin.rosario",
            "vacation",
            5,
            2,
            None,
            "Out of town with the family",
            "cancelled",
        ),
        (
            "ofelia.tan",
            "sick",
            2,
            1,
            None,
            "Minor eye operation, certificate attached",
            "proof",
        ),
        (
            "patricio.yap",
            "emergency",
            0,
            1,
            None,
            "Repairs after the roof leaked",
            "rejected",
        ),
        (
            "liza.mendoza",
            "vacation",
            6,
            4,
            None,
            "Visit to my parents in Bohol",
            "approved",
        ),
    ] {
        let user = users::by_email(&app.db, &format!("{name}@example.com"))
            .await?
            .ok_or_else(|| bad(format!("There is no sample account {name}")))?;
        let starts_on = monday + chrono::Duration::weeks(weeks);
        let days = match kind {
            "maternity" => Some(105.0),
            "paternity" | "solo_parent" => Some(7.0),
            _ => None,
        };
        if let Some(days) = days {
            let employee: i64 = sqlx::query_scalar("SELECT id FROM employees WHERE user_id = $1")
                .bind(user.id)
                .fetch_one(&app.db)
                .await?;
            let credit = dto::leave::CreditDays {
                year: starts_on.year(),
                days: Some(days),
                carried: 0.0,
            };
            leave::set_credit(app, &s.hr, employee, kind, credit).await?;
        }
        let request = dto::leave::NewLeave {
            leave_type: kind.into(),
            starts_on,
            ends_on: starts_on + Days::new(length),
            half: half.map(Into::into),
            reason: reason.into(),
        };
        let id = leave::file(app, &user, request).await?;
        if status == "proof" {
            let file = storage::put(app, DOCUMENT.to_vec(), &["application/pdf"]).await?;
            sqlx::query("UPDATE leave_requests SET file_id = $2 WHERE id = $1")
                .bind(id)
                .bind(file)
                .execute(&app.db)
                .await?;
        } else if status == "cancelled" {
            leave::cancel_own(app, &user, id).await?;
        } else if !status.is_empty() {
            let note = if status == "rejected" {
                "Only one teacher of the strand can be away that week"
            } else {
                ""
            };
            let decision = dto::leave::Decision {
                status: status.into(),
                note: note.into(),
            };
            leave::decide(app, &s.hr, id, decision).await?;
        }
    }
    Ok(())
}
