# Student Information System

[![Deploy to Render](https://render.com/images/deploy-to-render-button.svg)](https://render.com/deploy?repo=https://github.com/Ian-nwb/Student-Information-System)

An all-in-one school management system for a small private school, from Nursery to Grade 12 or any part of it (DepEd K-12 curriculum, no college). It covers enrollment, academics, attendance, billing, registrar services, HR and payroll, a light LMS, an e-library, facilities and IT ticketing, and role-based administration in one application.

> Status: Phases 1 to 10 are built. Phase 1 covers sign-in, roles and permissions, user management, audit log, notifications, branding, maintenance mode, and the landing page. Phase 2 covers school years, sections with capacity and advisers, subjects, rooms, class schedules with clash checks, teaching loads, fees, and the faculty timetable. Phase 3 covers the public application with consent, document uploads, Registrar review and registration into sections, parent and student accounts, the enrollment period with auto-drop, re-enrollment from the portal, and class lists. Phase 4 covers payment due dates, statements of account, QR / bank / onsite payments with receipt verification, official receipts, and moving students to Enrolled once the downpayment is posted, plus scholarships and discounts, withdrawals with a refund policy, refunds, due-date reminders, and receipt wording each school sets. Phase 5 covers class records with the DepEd computation, the Draft / Submitted / Locked / Released grade flow, adviser attendance and attendance per subject with CSV import and a downloadable template, and the SF9 report card for families and staff. Phase 6 covers document requests from the portal and from graduates on the public page, fees paid through the same Cashier queue and receipts, and tracking up to release. Phase 7 covers employee records, time in and out with a camera photo, HR review and corrections, holidays, leave credits, filing and approval, and semi-monthly payroll with Owner approval, payslips, overtime and night differential, 13th month pay and bonuses, tax-free allowances, loans, editable contribution and tax tables, and bank and remittance files. Phase 8 covers class pages with announcements, files and links, school announcements, the e-library with Admin review, and anonymous faculty evaluation. Phase 9 covers maintenance and IT tickets with a queue per department, assignment, comments and notifications. Phase 10 covers CSV download on the data tables, the printable class list, enrollment summary, collection report and ticket summary, and the Owner dashboard. Parents with several children switch between them from the top bar. Built after those phases: correcting student and guardian details, moving students between sections, importing the students a school already has, the account page with a password change, forgotten passwords by email, correcting the email of an account, sortable tables, the demo reset, and the two school colors with a campus photo, grade levels and strands chosen by the school, the preschool checklist, the privacy notice, announcements by email, an email to families when grades are released, one payment for several document requests online or at the window, dates for each grading period, school years from before the system on Form 137, Excel files for the imports, night shifts past midnight, a switch that lets the Registrar edit schedules, sorting in lists split into pages, and one school year kept across pages, MAPEH graded by its parts, class records kept one column per activity, the year-end tax figures for BIR Form 2316 and the alphalist, browser tests for the main screens, work schedules kept with the date each one starts, a backup of the whole database that the Superadmin downloads or restores from System, Backup and restore, and a public website the Owner or Admin writes: the front page's own section, pages such as Facilities or About us, and news. The user guide for every role is in `docs/User-Guide.pdf`. What is left is listed next.

## What is still missing

**Before a real school uses it**

- [ ] **Confirm DepEd's 2026 grading rules.** The numbers entered for DepEd Order 15, s. 2026 come from news and teacher sites, which disagree on some subject groups, so they are marked provisional and no school year uses them yet. Compare them with the official text under School setup, Grading rules, then choose them for the school year before classes start.
- [ ] **A trial deployment on Render**, with the database in the same region as the app.
- [ ] **A real test of email and file upload** with the school's own keys.
- [ ] **An approved privacy notice.** The system comes with a draft. The school's Data Protection Officer or lawyer corrects it, then the Admin approves it under School settings.
- [ ] **A daily backup**, set up and restored once as a test, following `docs/Setup-and-Backup.md`.
- [ ] **Each school's own settings.** Administration, School settings lists what is still missing and links to each page: name, logo, campus photos, colors and contact details under School branding; payment details and receipt wording; `SMTP_FROM`, SMTP and Cloudinary keys; contribution and tax tables confirmed by an accountant.

The nice-to-have items for later are in `docs/Roadmap.md`.

## Running locally

Needs Rust, Node 22, and PostgreSQL (Docker, or a hosted database such as Neon or Aiven).

```sh
docker compose -f infra/docker/compose.yml up -d   # skip if DATABASE_URL points at a hosted database

cd apps/api
cp .env.example .env      # fill in JWT_SECRET and the SEED_SUPERADMIN values
cargo run                 # API on http://127.0.0.1:8080
```

Then, in a second terminal:

```sh
cd apps/web
npm install
npm run dev               # http://localhost:5173, real sign-in
npm run preview           # http://localhost:4173, sign-in skipped, role switcher in the top bar
```

Use a separate database for local work: development mode adds passwordless demo accounts to whatever database it points at.

Sample data for demos and training, into an empty database only (every sample account signs in with `SEED_PASSWORD`; the accounts are listed in chapter 15 of the user guide):

```sh
cd apps/api
SEED_PASSWORD='choose-a-password' cargo run -- seed
```

To add what a sample database from an earlier version does not have yet (more tickets, document requests, leave, fuller classes, last school year's records), without erasing anything:

```sh
cargo run -- seed-more
```

It adds each part once, and refuses a database with accounts or applications from outside the sample school.

On Render, run `SEED_PASSWORD='...' sis-api seed` once from the service shell. The command refuses a database that already has students.

To start over before a presentation, stop the app, then empty and refill the sample database. Type the database name after the command. It runs only in development, and refuses a database with accounts or applications from outside the sample school:

```sh
SEED_PASSWORD='choose-a-password' cargo run -- reset-demo sis
```

Tests, from `apps/api`. They create temporary databases on the server in `DATABASE_URL`, so point them at the local one when `.env` uses a hosted database:

```sh
DATABASE_URL=postgres://sis:sis@127.0.0.1:5433/sis cargo test
```

Screen tests, from `apps/web`, run in a browser against a running copy of the sample school (seeded with `SEED_PASSWORD`). They sign in as the Owner, Registrar, Cashier, HR, a teacher and a parent, and check sign-in, sorting, the school year bar, the class record, the report card, and that the main pages fit a 360px phone. They change nothing in the database. Each role signs in once per run, since the server allows 20 sign-ins per 10 minutes from one address.

```sh
npx playwright install chromium   # once
E2E_URL=http://localhost:8080 SAMPLE_PASSWORD='the-seed-password' npm run test:screens
```

Set `CHROME_PATH` to use a Chrome or Chromium already on the machine instead of downloading one.

---

## Roles

Access is permission-based, not hard-coded per role. Each role is a named set of permissions, and a user can hold more than one role (for example, a teacher who is also a section adviser). New roles can be added later without code changes.

| Role | Purpose |
|------|---------|
| Student | Views own schedule, grades, attendance, bills, and class materials. Re-enrolls for the next school year. Requests documents, reads the e-library, answers faculty evaluations, files tickets. |
| Parent / Guardian | Account created and emailed when the child is registered. Views linked children's enrollment status, attendance, grades, and balance. Pays bills and requests documents. |
| Faculty | Encodes grades and attendance for assigned classes, posts announcements and materials, submits research to the e-library for Admin approval, views own evaluation results. Advisers also manage their advisory section. |
| Registrar | Reviews enrollment applications and documents, sets the document submission mode and enrollment period, sets the school-wide payment due dates, locks and releases grades, processes document requests. Edits subjects, rooms and class schedules when the Owner or Admin turns that on under School settings. |
| Cashier | Verifies uploaded payment receipts, records onsite payments, issues official receipts, manages statements of account. |
| HR / Payroll | Manages employee records, employee attendance per cutoff, leave credits and approvals, and payroll runs and payslips. |
| Maintenance Staff | Handles facilities tickets (rooms, electrical, plumbing, furniture). |
| IT Staff | Handles IT tickets (accounts, devices, network, lab equipment). |
| Admin | Runs school operations: school year, grade levels, sections and their capacity, class schedules, teaching loads, fees, evaluation forms, school-wide announcements, branding. Manages the e-library: reviews faculty submissions, publishes, edits, and removes entries. |
| Owner | Full access to every module and report. Approves payroll runs. |
| Superadmin | System management only: user accounts, role assignment, password resets, audit log, and the maintenance mode switch. No access to academic, financial, or payroll records. |

Every employee (Faculty, Registrar, Cashier, HR, Maintenance, IT, Admin) also has self-service access to their own payslips, leave, and attendance record.

### Access matrix

`Full` = create, edit, approve. `Own` = only records tied to the user. `View` = read only. `File` = can submit.

| Module | Student | Parent | Faculty | Registrar | Cashier | HR | Maint. | IT | Admin | Owner | Superadmin |
|--------|---------|--------|---------|-----------|---------|----|--------|----|-------|-------|------------|
| Enrollment | Own | Own | View | Full | View | | | | View | Full | |
| School setup (sections, capacity, schedules) | Own schedule | Own child | Own schedule | View | | | | | Full | Full | |
| Holidays | | | | | | Full | | | Full | Full | |
| Grades | Own | Own | Own classes | Full | | | | | View | Full | |
| Student attendance | Own | Own | Own classes | View | | | | | View | Full | |
| Billing and payments | Own | Own | | Due dates | Full | | | | View, discounts | Full | |
| Document requests | File | File | | Full | Payments | | | | View | Full | |
| LMS | Own classes | | Own classes | | | | | | Full | Full | |
| E-library | View | | File | View | View | View | View | View | Full | Full | |
| Faculty evaluation | File | | Own results | | | | | | Full | Full | |
| Maintenance tickets | File | | File | File | File | File | Full | File | File | Full | |
| IT tickets | File | | File | File | File | File | File | Full | File | Full | |
| Employee attendance | | | Own | Own | Own | Full | Own | Own | Own | Full | |
| Leave | | | Own | Own | Own | Full | Own | Own | Own | Full | |
| Payroll and payslips | | | Own | Own | Own | Full | Own | Own | Own | Full | |
| Reports and exports | Own | Own | Own classes | Full | Full | Full | Own | Own | Full | Full | |
| Users and roles | | | | | | | | | | Full | Full |
| Maintenance mode | | | | | | | | | | | Full |
| Audit log | | | | | | | | | | View | Full |

---

## Modules

### Public pages (no login)
- **Landing page:** the school's name beside photos of the campus that fade into each other, the latest three news posts, a band while enrollment is open with its closing date, a strip of photos that drifts sideways, what each service needs, and the school's contact details. Sections rise into place as they are scrolled to. One button stops the moving photos, and everything is still for people who ask their device for less motion. What the school writes itself under Administration, Public website, appears here too: a section of its own text and photos, the news, and the pages it puts on the front page.
- **Public website:** the Owner and Admins write pages (Facilities, About us, Admissions) and news as text and photos, keep them as drafts or publish them, and choose which pages appear in the menu at the top of every public page and on the front page, in the order they set. Pages are at `/pages/{name}`, news at `/news`. Text takes blank lines between paragraphs, `## ` for headings and `- ` for lists; web addresses become links. Photos are stored like the campus photos and deleted when taken out of a page. Signed in, `/front-page` shows the front page as visitors see it.
  - Until the school uploads them, a seal drawn from its name stands in for the logo, and public-domain photos of a school for the campus (sources in `apps/web/src/assets/CREDITS.md`).
- **Apply for enrollment:** the application form for new students and transferees.
- **Graduate document request:** see Document requests.
- Public forms are rate-limited and validated on the server.

### 1. Enrollment
- Online application for new students and transferees (from the landing page) and returning students (from their portal), with a data privacy consent (RA 10173) the guardian must accept.
- Requirements: PSA birth certificate, previous report card (SF9), good moral certificate, 2x2 photo. Nursery and Kinder applicants submit only the birth certificate and photo.
- The Registrar picks how requirements are submitted for the enrollment period:
  - **Onsite only:** applicants see the list of documents to bring; the Registrar ticks each one as received.
  - **Online only:** applicants upload each document; the Registrar verifies each upload.
  - **Online or onsite:** applicants choose per document.
- Registrar workflow: `Submitted` → `Under Review` → `Registered` → `Enrolled`. Rejections carry a reason the applicant can see.
  - **Registered:** application approved, fees assessed, and a slot reserved in a section. The downpayment is not yet posted, so the student shows on the class list as Registered but is not yet in grading or attendance.
  - **Enrolled:** downpayment posted. The student is fully in the section's class list, grades, and attendance.
  - **Dropped:** the Registrar sets an enrollment period per school year. When it closes, students still in Registered are dropped from the class list and their slots are released.
- A section cannot take more students than its capacity.
- Returning students re-enroll from their own portal; their records carry over. A parent with more than one child picks the child from a switcher at the top of every page.
- Import of existing students (Registrar): a school that moves to this system loads the students it already has from a CSV or Excel (.xlsx) file, up to 1,000 at a time, with their sections, guardians and what each family has paid so far.
  - Every line is checked before anything is saved: the rules of the application form, the section and its free places, and students or LRNs that are repeated or already here. The correct lines are then saved together or not at all.
  - Students come in as Enrolled with the fees of their grade level. What was paid before lowers the balance without using a receipt number, and is left out of the collection report. A school's own student numbers are kept.
  - Good to know:
    - No sign-in emails are sent. Families choose "First time here, or forgot your password?" on the sign-in page and get a link by email.
    - Payment reminders do go out to imported families, as to everyone else.
    - Every student needs a guardian email, because it becomes the parent's account. Brothers and sisters with the same one share an account.
    - Grades and attendance from before are not imported.
    - Lines with problems are left out. The corrected file can be imported again; nobody is added twice.
- Corrections (Registrar): the student's name, birthdate, sex, LRN, address and email, the previous school, and the guardian's contact can be corrected at any time, with a reason. The audit log keeps the old and new values, and a registered student's family is notified.
  - A new guardian email moves the parent account there: the old password and sessions stop working and a new set-password link is sent. If the new email already has an account, the student is linked to it instead. A staff account is never renamed this way.
  - Before registration, the document upload link is sent again to the new email and the old link stops working.
- Change of section (Registrar): one or several registered or enrolled students can move together, from the section's class list or the enrollment page, to another section of the same grade level and strand with enough free slots, with a reason. Either all of them move or none. The family and the teachers of both sections are notified.
  - Attendance and the statement belong to the enrollment, so they do not change. Submitted grades stay in the former section's class records and keep counting on the report card, matched by subject; the new teacher sees them as carried over. Scores not submitted yet are entered again.
  - The move is refused when the new section has no class in a subject the student already has a grade in.
- Withdrawal (Registrar): after registration, the student can be withdrawn with the date of the written request and a reason. The slot is released and charges follow the refund policy (see Billing).
- On registration, the system creates the student and parent/guardian accounts and emails the guardian a one-time link to set a password (no plain-text passwords in email).
- Student record keeps the 12-digit LRN (Learner Reference Number) alongside the school's own student number (`2026-00001`). Students sign in with their student number or email.

### 2. Academics and grades
- Grade levels: Nursery, Kinder 1, Kinder 2 (Prep), Grades 1–6, Grades 7–10 (Junior High) and Grades 11–12 (Senior High). Senior High has strands (STEM, ABM, HUMSS, GAS, TVL).
  - Each school ticks the levels it offers under School setup, Grade levels. The others do not show on the application form, in re-enrollment or in new sections; a school with Junior High only turns the rest off. The Senior High strands are chosen the same way. Records already in a level stay.
- Each school year is graded in four quarters, three terms (the DepEd calendar from 2026-2027) or two semesters. The class records, the Grades page and the report card follow the choice.
  - The Admin can enter the date each period starts. Pages open on the period in progress; without dates, the school year is split into equal parts.
  - With quarters, Senior High runs two semesters of two quarters each, with an average for each semester. With terms, a Senior High subject runs for one term or the whole year.
  - The choice is fixed once the year has grades or Senior High subjects.
  - Each school year also follows one set of grading rules: the component weights and the initial grade that becomes a 75. DepEd Order 8, s. 2015 is built in and is the default. The set for DepEd Order 15, s. 2026 is provisional, and the Admin can correct it until a grade is submitted under it.
  - The rules of a school year are fixed once it has class records, so earlier years keep the rules they were graded with.
- Admin creates sections with a capacity and adviser, builds the class schedule (subject, teacher, room, day, time), and assigns teaching loads. The system blocks schedule conflicts for the same teacher, room, or section.
- DepEd K-12 grading: Written Works, Performance Tasks, and Quarterly Assessment, weighted per subject group, converted using the DepEd transmutation table. Passing grade is 75.
- Grade flow: faculty `Draft` → `Submitted` → Registrar `Locked` → `Released`. Students and parents only see a quarter's grades after release. Changes after locking go through the Registrar and are logged. On release, families are notified in the system and by email, with a link to the report card.
- Each subject has a grading group, which the rules of the school year give its weights. Nursery and Kinder are not given numeric grades.
- **Subjects graded by part:** a subject can be marked as part of another of the same grade level, as Music, Arts, PE and Health are of MAPEH. Each part is scheduled and has its own class record. The report card and Form 137 list the parts under the subject, whose grade for a period is the average of the parts once all of them have one; the general average counts the subject, not the parts. A section that has classes for the parts does not use the subject's own class record.
- **Preschool checklist:** the adviser rates each Nursery and Kinder learner on a list of skills every quarter as Beginning, Developing or Consistent, with remarks for the family. It goes adviser `Draft` → `Submitted` → Registrar `Released`, and prints on the report card in place of grades. The Admin edits the skills of each level; a skill taken off the list stays on the cards that already rate it.
- Report card (SF9) printed or saved as PDF from the browser; families see released quarters only, staff also see locked ones.
- The class record is the DepEd summary: raw totals per component against the highest possible score. A teacher can also list each quiz, seatwork or project under written works and performance tasks, with its highest score, and enter the scores in one column per activity. The component's total and highest score are then the sums, added up again by the server when saved. A blank counts as zero once the learner has any score in that component.

### 3. Attendance management
- **Students:** daily attendance per section (present, absent, late, excused), taken by the adviser, and a separate attendance for each subject, taken by its teacher. Either is marked in the app or imported from a CSV or Excel (.xlsx) file. The adviser sees what each subject teacher marked that day. The report card and the monthly summary for the student and parents use the adviser's daily record.
- **Employees (daily time record):** every employee (everyone except students) clocks in and out in the app, on their phone or on a shared tablet at the entrance. The browser camera takes a photo at each time in and time out. The time comes from the server (Manila time), not the device clock.
  - No facial recognition and no biometric device. The photo is only a record HR can look at to discourage buddy punching.
  - Photos are stored as private files, like payment receipts. Only HR and the employee can open them, and they are deleted after a retention period HR sets (Data Privacy Act).
  - If the camera is blocked or the phone has no camera, the employee cannot clock in. HR adds the entry by hand with a reason, which is logged.
  - The system computes absences, late minutes, undertime, and overtime against each employee's schedule. HR reviews each cutoff, with the photos beside each entry, and can correct, add or remove entries with a reason the employee sees. Nobody in HR can change their own time record or employee record; another HR user or the Owner does. Approved leave fills in automatically. Employees see their own record.
  - The Admin, HR or the Owner keeps the list of holidays under School setup. Nobody is absent on them, and work on a holiday or rest day counts as overtime.
  - The list can be filled from Google's public calendar of Philippine holidays (no key needed), with a tick for each one to add. Tentative dates, days for Muslim areas only, and special working days start unticked, so compare the list with the Malacañang proclamation for the year.
  - Each holiday is a regular holiday or a special non-working day, which sets the pay for working on it. The import fills this in.
  - Shifts and time entries can run past midnight, such as 10:00 PM to 6:00 AM for a guard. The time out is then on the next day, and night differential and overtime count into the next morning. One entry is at most 16 hours.
  - Each work schedule applies from a date. When HR changes it, they choose the day the new one takes effect, today unless changed; earlier days keep the old schedule, so their lates, undertime and absences stay as they were. Choosing the hiring date corrects the schedule from the start. The unpaid break is one setting for all schedules.
- **Student CSV import with column mapping:** attendance devices and files use different layouts, so the import screen asks which column holds the student number or LRN, the date, and the status. The adviser can download a template with the section's learners already listed. The mapping is saved and reused next time. Rows that do not match a learner are listed for review instead of being dropped.

### 4. Billing and payments
- Admin sets the fee schedule per grade level per school year (tuition, miscellaneous, laboratory, and other fees) and the required downpayment (default ₱5,000 for all grade levels; Admin can change it).
- Registrar sets the payment schedule: fixed due dates for the school year that apply to every student. Changing a due date updates all statements at once.
- Each registered student gets a statement of account (SOA). The fees are copied onto it at registration, so later changes to the fee schedule do not change bills already issued. The downpayment is due when the enrollment period closes; the balance after it is split evenly across the due dates.
- Scholarships and discounts (Admin or Owner) lower the amount due, as a fixed amount or a percentage of one fee. A full scholarship enrolls the student without a payment. The Cashier records refunds, which can only return money paid above the amount due.
- Refund policy (Admin): the share of the year's amount due the school keeps on withdrawal, by date: before classes, first week, second week (defaults 0%, 10%, 20%, per the DepEd Manual of Regulations for Private Schools), and 100% after that. The rest is written off; anything paid above the charge shows as a refund due.
- Families get an email and an in-app reminder 3 days before each unpaid due date, and a notice the day after it passes.
- Partial payments are allowed and are applied to the earliest unpaid installment. Past-due installments are flagged on the SOA and on the student and parent dashboards.
- Three ways to pay, with no payment gateway:

| Method | What the payer sees | What happens next |
|--------|---------------------|-------------------|
| Pay via QR | The school's QR code (GCash / Maya / InstaPay), uploaded by Admin. | Payer uploads the receipt screenshot and reference number. Cashier verifies, then the payment is posted. |
| Pay via bank transfer | The school's bank name, account name, and account number. | Payer uploads the deposit slip or transfer receipt and reference number. Cashier verifies, then the payment is posted. |
| Pay onsite | Nothing to open: the payer gives the student's name at the window. Document fees still show a payment slip. | Cashier records the payment at the window and issues an official receipt. If it is not deducted yet, the family sends an "I already paid" notice with the amount, and the Cashier posts what was actually received. |

- Uploaded payments go through `Pending Verification` → `Posted` or `Rejected` (with a reason shown to the payer). A payment still waiting for verification when the enrollment period closes keeps the student's slot until the Cashier decides.
- Official receipts are numbered in sequence with no gaps. Each receipt has a print view; the browser's "Save as PDF" makes the PDF copy. The Admin sets the receipt title, TIN, header lines (registered name, address, BIR permit), footer, and the next receipt number to match the school's BIR registration.

### 5. Document requests
- Documents: Form 137 (SF10), certified true copy of SF9, certificate of enrollment, certificate of good moral character, certificate of grades, certificate of graduation.
- Registrar sets the fee and processing days per document type. A document is offered once its fee is set; 0 means free, and blank stops offering it. A request keeps the fee it was sent with.
- Several documents can be ticked in one form. Each becomes its own request with its own reference number, since fees and release dates differ.
- Once approved, two or more can be paid with one QR or bank payment and one uploaded receipt. The Cashier verifies it once, and one official receipt lists each document. At the window, the Cashier ticks the student's other unpaid requests when recording cash, for one official receipt as well.
- **Current students and parents** request from the portal. Flow: `Requested` → `For Payment` → `Processing` → `Ready for Release` → `Released`. Payment uses the same three methods as billing and is verified by the Cashier.
- **Graduates** have no account. They use the public request form on the landing page: old student number, full name, birthdate, email, contact number, document, and purpose.
  - The Registrar matches the request to the student record. Requests that do not match are rejected with an email.
  - The system emails the reference number, fee, and release date. The graduate pays at the Cashier when claiming the document.
  - Flow: `Requested` → `Verified` → `Processing` → `Ready for Release` → `Released`. An unpaid document cannot be released.
- The Registrar prints each document from the request, or from the student's enrollment page, and signs it. Form 137 lists every school year in the system with its grades, after the school years from before the system that the Registrar types in from the old Form 137 or report cards (school, school year, grade level, final grades and general average); the certificates are filled in and their wording can be changed before printing.
  - Who signs, and the DepEd School ID, district, division and region, are under School branding, Printed records.
  - The page warns, without printing it, when the records do not support a document: a graduation with grades missing, or a good moral certificate, since the system keeps no record of conduct.
  - The layout follows the parts of SF10 but is not DepEd's own file. Compare it with the current form before sending one to another school.
- The Registrar can reject a request with a reason until a payment is sent.
- The expected date skips weekends and the school's holidays.
- Documents are released onsite; the requester is emailed when ready.

### 6. HR and payroll
- **Employee records:** employee number, position, department, employment type (full-time or part-time), pay basis (monthly, or hourly for part-time faculty), basic rate, allowances (rice, clothing, laundry and medical are tax-free up to a limit), SSS, PhilHealth, Pag-IBIG, and TIN numbers, bank account.
- **Leave management:** HR sets yearly leave credits per type (vacation, sick, emergency, maternity, paternity, solo parent). Employees file leave with dates and reason; HR approves or rejects (HR's own leave goes to the Owner). Approved leave with credits is paid; leave without credits becomes unpaid and is deducted in payroll.
  - Credits are per calendar year. HR sets the usual days per type (default 5 vacation and 5 sick) and can give one employee a different number. Maternity, paternity and solo parent leave start at 0, because they are given only to the employees entitled to them.
  - Rest days and holidays are not counted, except for maternity leave, which is counted in calendar days.
  - When a request is longer than the credits left, its first days are paid and the rest are without pay.
  - An employee can cancel a pending request, or approved leave that has not started. HR cancels leave that has started, with a reason, and the credits come back.
  - Leave can be a half day, morning or afternoon, split at the employee's break. The other half is worked or counts as a half-day absence.
  - The employee can attach a medical certificate or other proof (PDF, JPG or PNG), when filing or later. Only they and whoever manages HR records can open it.
  - Carry-over: HR sets the most unused days that move to the next year for each type (default none), reviews the list, and applies it once the new year starts. HR can change one employee's number.
- **Payroll runs:** semi-monthly cutoffs (1st–15th, 16th–end of month).
  - The run pulls basic pay, allowances, overtime, and employee attendance for the cutoff.
  - Deductions: absences, lates and undertime, SSS, PhilHealth, Pag-IBIG, withholding tax (BIR graduated table), loans and other deductions.
  - Contribution and tax tables are editable by HR, since the rates change by law.
  - Flow: HR `Draft` → `For Approval` → Owner `Approved` → `Released`. Payslips are visible to employees only after release.
  - Monthly pay is halved per cutoff, less absences at the daily rate (monthly rate x 12 / working days in a year, 261 for a five-day week). Hourly pay covers scheduled hours worked and paid leave.
  - Only overtime HR approves on the time record is paid: 125% on a working day, 130% on a rest day or special day, 200% on a regular holiday, more past eight hours or when they fall together. The salary already covers the first 100% of a holiday on a working day.
  - The first cutoff takes half of the estimated monthly contributions; the second settles the month on what was earned. Cutoffs are prepared in order.
  - A missing time out, a missing schedule, or a negative net pay blocks submission. Once submitted, the time records of the cutoff are locked; later corrections go in as adjustments.
  - Nobody adjusts their own payslip, overtime or loans.
  - The tables start with the 2026 rates (SSS 15%, PhilHealth 5%, Pag-IBIG 2% + 2%, BIR table from January 2023). HR or an accountant has to confirm them before the first payroll.
  - Night differential: 10% on top of the rate of the hour for paid time from 10 PM to 6 AM. Overtime at night counts once approved.
  - 13th month pay: HR includes it in a run. It is a twelfth of the basic pay earned in the year, less absences and what was already paid. The December 1 to 15 run pays salaried staff for all of December, since it is due by December 24. Whoever leaves gets their share with the last pay.
  - Bonus for everyone in a run: a percent of a month's pay, a fixed amount, or both. HR can also add one to a single payslip.
  - 13th month pay, bonuses, and allowances over their limit are tax-free together up to ₱90,000 a year. Only the excess is taxed. HR can change every limit.
  - Shortcut: the taxed excess is added to that cutoff's pay. Spread it over the year if large bonuses are common.
- **Exports:** payslip (PDF), payroll register (PDF and CSV), bank payroll list (CSV), and monthly remittance summaries for SSS, PhilHealth, and Pag-IBIG (CSV).
- **Year-end tax:** each employee's approved payrolls of a calendar year, with gross pay, the tax-free part (13th month pay and bonuses up to the limit, tax-free allowances, and the employee's SSS, PhilHealth and Pag-IBIG), taxable pay, the tax due on the annual TRAIN table, the tax withheld, and the amount to collect or refund. HR downloads the alphalist as CSV and prints each employee's Form 2316 figures; employees open their own from My payslips. The figures are copied onto BIR's official forms, which the system does not produce.

### 7. LMS
- Faculty post announcements and learning materials (files and links) per class.
- Students in that class can view and download them.
- School-wide announcements are posted by Admin and shown to everyone who signs in, on the home page too. Admin and Owner can also email one to families, students or staff, for every grade level or the ones they tick; the post shows how many addresses the email reached.
- A post can have one file (PDF, JPG, PNG, Word, PowerPoint or Excel, up to 10 MB) and one link. The class is notified in the app.
- Admin and the Owner can open every class page.
- Online classes use Google Meet or Zoom outside the system; the faculty member posts the meeting link as a class announcement. There is no video conferencing integration.
- Out of scope: assignment submissions, quizzes, online grading.

### 8. E-library
- A repository of student research: Senior High research papers and capstone projects.
- Only faculty can submit. A faculty member (usually the research adviser) submits a request with the PDF, title, student authors, abstract, keywords, strand, and school year.
- Admin reviews each request: `Submitted` → `Published` or `Returned` (with a reason the faculty member sees). Admin can also edit, unpublish, or remove published entries.
- Students and staff can view only. There is no student upload.
- Logged-in users can search by title, author, keyword, strand, and year, and read the PDF in the browser.

### 9. Faculty evaluation
- Admin creates an evaluation form (rating scale plus comments) and opens it for a date range.
- Students rate each of their teachers once per evaluation period. Responses are anonymous to the faculty member.
- Faculty see their own summarized results; Admin and Owner see all.
- Students rate the teachers of their own section. Who has answered is stored apart from the answers, with nothing that links the two, so not even the database shows who wrote what.
- Faculty see results only after the evaluation closes, and only when at least 5 students answered.
- The statements cannot change once a student has answered.

### 10. Ticketing (Maintenance and IT)
- One ticketing module with two departments: Maintenance (facilities) and IT.
- Any logged-in staff or student can file a ticket with a category, location (building and room), priority, description, and photo.
- Flow: `Open` → `Assigned` → `In Progress` → `Resolved` → `Closed`, with comments on each ticket.
- Each department only sees its own queue. Owner sees both.
- The department assigns the ticket to one of its staff and can correct the priority. The queue lists the most urgent first.
- Whoever filed a ticket can withdraw it while it is open, and close it or send it back once it is resolved. Closing without work needs a reason.

### 11. Administration
- **School setup (Admin):** school years, grade levels, sections, subjects, schedules, teaching loads, fee schedules, payment details (QR image and bank account), branding (school name, logo, up to 8 campus photos in the order the Owner or Admin sets, address, and two colors: a dark main one under white text and a light second one under dark text).
- **Users (Superadmin):** create, deactivate, and reset users; correct a name or email; assign roles; view the audit log. A new email ends the old password and sessions and sends a new link.
- **Forgotten passwords:** the sign-in page emails a link that works once and expires in an hour, when email is set up. For a student without an email it goes to the guardian. The current password works until the link is used, and the page answers the same whether or not the account exists.
- **My account (everyone):** see the name, email and roles on the account, and change the password with the current one. Other devices are signed out, and the user is notified.
- **Maintenance mode (Superadmin):** one switch with an optional message. While it is on, every user except Superadmin sees a maintenance page and API calls return `503`.

### 12. Reports and export
- Every data table can be exported to **CSV** with its current filters. A click on a column heading sorts the table. Lists split into pages are sorted by the server, so the order runs across every page. A school year picked on one page stays picked on the others until sign-out, with a bar at the top to go back to the current year.
- Documents are exported to **PDF**: report card (SF9), class list, statement of account, official receipt, payslip, payroll register, enrollment summary, collection report, and ticket summary.
- Owner dashboard: enrollment count per grade level, collections against receivables, outstanding balances, payroll totals, and open tickets per department.
- Collections count a payment on the day the Cashier posted it, less the refunds given that day. A report covers up to one year at a time.
- PDFs come from the browser's print dialog (Print or save as PDF).

### Across all modules
- **Email:** nothing is sent to addresses reserved for examples, such as `example.com`, so the sample school never sends mail. Links that would have been emailed are shown on screen instead.
- **Notifications:** in-app notifications plus email for key events: registration approved, payment posted or rejected, due date reminders, document ready for release, leave decided, payslip released. Released grades and tickets are in-app only.
- **Data privacy:** consent at enrollment, a privacy notice the school edits and approves (public at `/privacy`, marked as a draft until then), private files served through short-lived links, access checked on every request, and an audit log.
- **Audit log:** changes to grades, payments, payroll, records, setup and user accounts, every step of a ticket, and every sign-in, also the ones that failed. It can be filtered by area, person and date, and downloaded as CSV.
  - Sign-ins record the network address they came from and are deleted after one year. What was typed for an account that does not exist is not kept, as it can be a password.
  - Faculty evaluation answers are left out, because they are anonymous.
- **Demo data:** a sample school year with students, faculty, bills, payroll, and tickets, with a reset before a presentation.

---

## Design direction

The interface should read like a mature business tool, not a template.

**Mobile first.** Most students and parents will use the system on their phones, so every screen is designed at 360px width first and then expanded for tablet and desktop. This applies to staff screens too.
- **Navigation on phones:** bottom tab bar for students and parents (Home, Grades, Bills, Classes, More). Staff get the sidebar as a menu drawer.
- **Tables on phones:** each row becomes a compact list item showing the key fields; tap to open the detail. Full tables appear from tablet width up.
- **Touch:** targets at least 44px, inputs at 16px text so phones do not zoom, numeric keyboards for amounts and ID numbers.
- **Uploads:** receipts and documents can be taken straight from the phone camera.
- **Speed on mobile data:** small bundle, routes loaded on demand, images resized by Cloudinary.

**Desktop and shared rules:**
- **Layout:** fixed left sidebar in the school's main color, grouped by module, with the open page marked in the second color. The start page of staff lists the work waiting for them.
- **Type:** IBM Plex Sans, self-hosted, with tabular figures in tables. IBM Plex Mono for IDs, LRNs, and receipt numbers.
- **Color:** neutral gray base and the school's two colors (default deep green and gold). The main color carries the menu, headers and main buttons; the second marks one thing at a time. Status colors are used only for statuses.
- **Surfaces:** flat, 1px borders, 6px radius, no gradients. Shadows only on menus and dialogs.
- **Icons:** Lucide at one stroke width. No emoji anywhere.
- **Content:** dense tables with filters and pagination, sorted by heading; labels above inputs; side drawers for create and edit. Every list has empty, loading, and error states.
- **Motion:** 150ms or less, only for menus, drawers, and state changes.

---

## Technology stack

| Layer | Technology |
|-------|------------|
| Frontend | SolidJS (Vite, JavaScript), @solidjs/router, Tailwind CSS with design tokens, Lucide icons |
| Backend | Rust, Actix Web, SQLx (PostgreSQL driver and migrations), `validator` for request DTOs |
| Database | PostgreSQL 16 or later: local in Docker, or hosted on Neon or Aiven |
| Auth | JWT in an HttpOnly cookie, bcrypt password hashing, permission checks in middleware |
| Email | Gmail SMTP with an app password, sent through `lettre` |
| Export | CSV made in the browser from the tables and on the server for payroll files; PDF through the browser's print dialog |
| File storage | Cloudinary, or the database when its keys are not set. Uploads pass through the backend for validation (type and 10 MB size limit). Private files (enrollment documents, payment receipts, payslips) are stored as private assets; the backend checks access, fetches them with a signed request, and streams them back without caching. |
| Hosting | Render: one Docker web service (API plus built frontend). Hosted PostgreSQL, best in the same region as the app. One deployment per school. |
| Local dev | Docker Compose (PostgreSQL), `cargo run`, `npm run dev` |

### Architecture

The Actix server serves both the JSON API under `/api` and the built SolidJS app, so the whole system deploys as one Render service.

```mermaid
flowchart LR
  Browser["Browser (SolidJS app)"] -->|HTTPS| Actix["Actix Web server"]
  Actix --> Handlers --> Services --> Repositories --> DB[("PostgreSQL")]
  Services --> SMTP["Gmail SMTP"]
  Services --> Cloudinary["Cloudinary (files)"]
  Actix -->|static files| Browser
```

Backend layers follow Controller-Service-Repository:
- **Handlers:** parse and validate the request DTO, call a service, return the response.
- **Services:** business rules (enrollment flow, grade computation, payment posting, payroll computation). No HTTP code.
- **Repositories:** SQL only.

### Development mode

For local testing, `npm run preview` builds the frontend in development mode and skips the login screen.
- The app opens signed in as a seeded demo user. A role switcher in the top bar changes the view to any role (Student, Parent, Faculty, Registrar, Cashier, HR, Maintenance, IT, Admin, Owner, Superadmin).
- It works through a backend endpoint, `POST /api/dev/login-as`, that exists only when `APP_ENV=development`. In any other environment the endpoint returns `404`.
- The production build (`npm run build`) does not contain the bypass code; it is removed at build time.

### Repository layout

```
apps/
  api/                    # Rust, Actix Web (Cargo.toml, .env.example)
    migrations/
    src/
      handlers/  services/  repositories/  models/  dto/  middleware/
  web/                    # SolidJS (package.json)
    src/
      pages/  components/  lib/
render.yaml               # Render Blueprint, used by the Deploy to Render button
infra/
  docker/                 # Dockerfile, local compose.yml
  backup.sh               # Saves a copy of a database and checks it
docs/
  Information-System-Template.md
  Roadmap.md              # What is done, what comes next
  Setup-and-Backup.md     # Setting up a school, backup, restore, updates
  User-Guide.pdf
```

---

## Core data model

```mermaid
erDiagram
  users ||--o{ user_roles : has
  roles ||--o{ user_roles : assigned
  roles ||--o{ role_permissions : grants
  permissions ||--o{ role_permissions : included
  users ||--o| students : profile
  users ||--o| employees : profile
  users ||--o| guardians : profile
  students ||--o{ student_guardians : linked
  guardians ||--o{ student_guardians : linked
  school_years ||--o{ terms : divided
  school_years ||--o{ sections : offers
  grade_levels ||--o{ sections : groups
  students ||--o{ enrollments : applies
  sections ||--o{ enrollments : contains
  enrollments ||--o{ enrollment_documents : requires
  sections ||--o{ class_offerings : schedules
  subjects ||--o{ class_offerings : taught
  employees ||--o{ class_offerings : teaches
  enrollments ||--o{ grades : earns
  class_offerings ||--o{ grades : records
  grade_levels ||--o{ checklist_items : lists
  enrollments ||--o{ checklist_ratings : earns
  checklist_items ||--o{ checklist_ratings : rated
  enrollments ||--o{ attendance : logs
  class_offerings ||--o{ lms_posts : publishes
  enrollments ||--|| statements_of_account : billed
  statements_of_account ||--o{ payments : settles
  students ||--o{ document_requests : requests
  document_requests ||--o{ payments : settles
  employees ||--o{ employee_attendance : logs
  employees ||--o{ leave_requests : files
  employees ||--o{ leave_credits : holds
  payroll_runs ||--o{ payslips : contains
  employees ||--o{ payslips : receives
  users ||--o{ library_entries : uploads
  users ||--o{ tickets : files
  tickets ||--o{ ticket_comments : thread
  evaluation_forms ||--o{ evaluation_responses : collects
  users ||--o{ notifications : receives
  users ||--o{ audit_logs : acts
```

`settings` (school name, logo, accent color, payment details, maintenance mode) and `files` (uploads, or their Cloudinary references) stand alone.

---

## Deployment

The steps for a new school, and how to back up, restore and update one, are in `docs/Setup-and-Backup.md`.

- **App:** Render web service built from `infra/docker/Dockerfile`, in Singapore. Choose **Deploy to Render** at the top of this page, or create a Blueprint from this repository in Render; both read `render.yaml`. Render then asks for the variables below that it cannot fill in. `JWT_SECRET` is made for you.
- On Render's free plan the app sleeps after about 15 minutes without visits and takes up to a minute to wake. Render may also block outgoing email on free services; if password and notice emails do not arrive, move to a paid plan.
- **Database:** hosted PostgreSQL such as Neon or Aiven (connection string with `sslmode=require`).
- **Files:** Cloudinary when its keys are set. Without them every upload is kept in the database instead: the logo and campus photos are served at `/api/public/images/{id}`, and photos are made smaller in the browser first, to 1920 pixels wide. Enrollment documents, receipts and other private files go in the `files` table and are opened through the same access checks. The database then grows with each upload, so watch its size on a small plan. Files already in Cloudinary still need its keys to be opened.
- **Email:** Gmail SMTP using an app password.
- Migrations run on startup, and the first Superadmin is created from the `SEED_SUPERADMIN_*` variables if none exists.
- Environment variables (see `apps/api/.env.example`):

| Variable | Purpose |
|----------|---------|
| `DATABASE_URL` | PostgreSQL connection string |
| `JWT_SECRET` | Signing key for session tokens |
| `APP_ENV` | `development` or `production`. Development enables the auth bypass; Render uses `production`. |
| `APP_URL` | Public URL, used in email links |
| `SMTP_HOST`, `SMTP_PORT` | `smtp.gmail.com`, `587` or `465` |
| `SMTP_USER`, `SMTP_PASS` | Gmail address and app password |
| `SMTP_FROM` | Sender name and address on outgoing email |
| `CLOUDINARY_CLOUD_NAME`, `CLOUDINARY_API_KEY`, `CLOUDINARY_API_SECRET` | Cloudinary credentials |
| `SEED_SUPERADMIN_EMAIL`, `SEED_SUPERADMIN_PASSWORD` | First Superadmin account, created on startup |

---

## Build plan

Status, order and size of the remaining work are in `docs/Roadmap.md`.

| Phase | Scope |
|-------|-------|
| 1. Foundation | Repository setup, Actix and SolidJS skeleton, auth, roles and permissions, Superadmin user management, maintenance mode, branding settings, notifications, mobile-first app shell, landing page, development mode, Render deploy |
| 2. School setup | School years, grade levels, sections and capacity, subjects, schedules with conflict checks, teaching loads, fee schedules |
| 3. Enrollment | Application and consent, document submission modes, Registrar review, slots, enrollment period and auto-drop, guardian account emails |
| 4. Billing | Payment schedule and due dates, downpayment rule, statement of account, QR / bank / onsite payments, receipt verification, official receipts |
| 5. Academics | Grade encoding with DepEd computation, grade locking and release, student attendance with CSV import, SF9 report card |
| 6. Registrar services | Document requests from the portal and the public graduate form, fees, release tracking |
| 7. HR and payroll | Employee records, camera daily time record (time in and out with a photo, no facial recognition), leave management, payroll runs, payslips, remittance exports |
| 8. LMS, e-library, evaluation | Class announcements and materials, research repository with faculty submissions and Admin approval, faculty evaluation |
| 9. Ticketing | Maintenance and IT tickets, queues, comments |
| 10. Reports | CSV export on all tables, PDF documents, Owner dashboard |
| 11. Grading rules | Component weights and transmutation per school year, with the 2026 order marked provisional |
| 12. Printed records | Form 137 (SF10) and certificates filled in from the records |
| 13. Trial deployment | Render deploy with real keys, then a test of email and file upload |
| 14. Strands per school | The school ticks the Senior High strands it offers |
| 15. Privacy notice | A public page with the full notice, linked from every consent box |
| 16. Backup and new-school setup | Tested steps to back up, restore, and set up a new school |
| 17. Nursery and Kinder report card | A checklist of skills in place of numeric grades |

What a school needs before it starts is under [What is still missing](#what-is-still-missing). The nice-to-have items are in `docs/Roadmap.md`.
