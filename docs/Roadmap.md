# Roadmap

Status of the build plan in the README, what waits for the school, and the nice-to-have items. Size is relative effort: S is about half of a typical phase, M is one phase, L is about two.

## Done

| Phase | What shipped |
|-------|--------------|
| 1. Foundation | Sign-in, roles and permissions, user management, audit log, notifications, branding, maintenance mode, landing page, development mode |
| 2. School setup | School years, sections with capacity and advisers, subjects, rooms, class schedules with clash checks, teaching loads, fees |
| 3. Enrollment | Public application with consent, document uploads, Registrar review, registration into sections, family accounts, enrollment period with auto-drop, re-enrollment, class lists |
| 4. Billing | Due dates, statements of account, QR / bank / cash payments with verification, official receipts, scholarships and discounts, withdrawals with refund policy, refunds, reminders, receipt wording per school |
| 5. Academics | DepEd class records (DO 8, s. 2015), grade locking and release, adviser attendance with CSV import and template, SF9 report card |
| 6. Registrar services | Document requests from the portal and the public graduate form, fees and processing days per document, matching graduates to student records, fees paid through billing with official receipts, release tracking |
| 7. HR and payroll | Employee records with schedule and pay details (HR and Owner only), time in and out with a camera photo, lates / undertime / overtime / absences per cutoff, HR corrections with a reason, holidays, photo retention; leave credits per year, filing (whole or half days, with a medical certificate), approval (the Owner decides HR's), carry-over of unused days, Philippine holidays from a public calendar, leave shown on the time record; semi-monthly payroll with approved overtime, night differential, holiday pay, 13th month pay, bonuses, tax-free allowances, SSS, PhilHealth, Pag-IBIG and BIR tables HR can edit, loans, adjustments, Owner approval, payslips, payroll register, bank list and remittance files |
| 8. LMS, e-library, evaluation | Class pages with announcements, files and links; school announcements; research repository with faculty submission and Admin review; anonymous faculty evaluation with results per teacher |
| 9. Ticketing | Maintenance and IT tickets with a photo, queue per department, assignment and priority, comments and history, notifications |
| 10. Reports | CSV download on the data tables with their current filters; class list, enrollment summary, collection report and ticket summary to print or save as PDF; Owner dashboard with enrollment per grade level, collections, balances, payroll and open tickets |
| Extras | Child switcher for parents, sample school seeder and demo reset, user guide (`docs/User-Guide.pdf`) |
| Records and accounts | Correcting student and guardian details with a reason; moving one or several students to another section with their grades; importing the students a school already has, with what they have paid; account page with a password change; forgotten passwords by email; correcting the email of an account |
| Grade levels | Nursery, Kinder 1 and Kinder 2 (Prep) before Grade 1; each school ticks the levels it offers, and the rest leave the forms |
| Strands | The school ticks the Senior High strands it offers, as it does with grade levels |
| Preschool checklist | Nursery and Kinder rated on skills each quarter in place of grades, with remarks; submitted by the adviser, released by the Registrar, printed on the report card; the school edits the skills |
| Privacy notice | A public page linked from every consent box; a draft the school corrects and approves |
| Backup and new schools | `docs/Setup-and-Backup.md` and `infra/backup.sh`, with backup and restore tried on the sample school |
| Document requests | Several documents in one form, each tracked as its own request with its fee and release date; several approved requests paid with one payment and one official receipt |
| Email to families | School announcements emailed to families, students or staff, by grade level, with a count of addresses reached; an email to families when grades or a preschool checklist are released |
| Grading periods | Four quarters, three terms or two semesters, chosen for each school year; Grades page filtered by grade level, section, subject or teacher |
| Grading rules | Component weights and transmutation chosen per school year; the 2015 order built in, the 2026 order provisional until confirmed |
| Printed records | Form 137 (SF10), certified copy of SF9 and the certificates of enrollment, good moral character, grades and graduation, filled in from the records; signatories and DepEd details under School branding |
| School settings | One page that lists what the school still has to fill in, with a link to each page that sets it |
| Audit log | Tickets and sign-ins added, with filters by area, person and date |
| Look and phones | Front page with sign-in, live enrollment dates; document fees in the request form; campus photos in a carousel, seal and two school colors; staff start page with the work waiting; Grades and Bills in the phone bar; sortable tables; every page checked at 360px |

## Needs the school or an account

| # | Item | Size | Scope | Waiting for |
|---|------|------|-------|-------------|
| 11 | Confirm the 2026 grading rules | S | Compare the provisional weights and transmutation with the official text of the order, then choose them for a school year | The official text |
| 13 | Trial deployment on Render | S | Deploy with real keys, then test email and file upload | A Render account |
| | Each school's details | S | Name, logo, payment details, the privacy notice approved, and tax tables checked by an accountant; School settings lists what is left | The school |

## Nice to have

**For families**

- Cash for several document requests at the Cashier's window under one receipt. Families can already pay several online with one payment.

**Grades and classes**

- Dates for each quarter, term or semester. The current one is found by dividing the school year into equal parts.
- MAPEH graded by component (Music, Arts, PE, Health) on the SF9.
- Class record with one column per activity, next to the summary of totals.
- Excel (.xlsx) upload for the attendance import. It takes CSV today.
- School years from before this system on Form 137. They are attached on paper today.

**Staff and payroll**

- BIR year-end forms (2316 and alphalist).
- Payroll for shifts that run past midnight.
- An option for the Registrar, or an academic coordinator role, to edit subjects and class schedules.

**Across the system**

- Tests for the screens. The automated tests cover the API only.
- One school year switcher for every page, in place of one on each.
- Sorting by heading in lists that are split into pages.
