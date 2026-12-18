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
| Document requests | Several documents in one form, each tracked as its own request with its fee and release date; several approved requests paid with one payment and one official receipt, online or in cash at the window |
| Email to families | School announcements emailed to families, students or staff, by grade level, with a count of addresses reached; an email to families when grades or a preschool checklist are released |
| Grading periods | Four quarters, three terms or two semesters, chosen for each school year, with the date each one starts; Grades page filtered by grade level, section, subject or teacher |
| Grading rules | Component weights and transmutation chosen per school year; the 2015 order built in, the 2026 order provisional until confirmed |
| Printed records | Form 137 (SF10), certified copy of SF9 and the certificates of enrollment, good moral character, grades and graduation, filled in from the records; signatories and DepEd details under School branding |
| School settings | One page that lists what the school still has to fill in, with a link to each page that sets it |
| Schedule history | Each work schedule kept with the day it starts, so a change does not recount earlier days |
| Screen tests | Browser tests for sign-in, sorting, the school year bar, the class record, the report card and phone widths, signed in as six roles (`npm run test:screens`) |
| Year-end tax | Each employee's year from the approved payrolls, the tax due on the annual table and the amount to collect or refund; alphalist CSV and the figures of BIR Form 2316, also for the employee |
| Class record by activity | Written works and performance tasks listed one column per quiz or project, with the totals and highest scores added up from them |
| MAPEH by part | A subject can be graded by its parts, as MAPEH is by Music, Arts, PE and Health: each part has a class record, the report card and Form 137 list them under the subject, and its grade is their average |
| Earlier school years | Final grades from before this system, often from another school, typed in by the Registrar and printed on Form 137 ahead of the years kept here |
| Imports | Excel (.xlsx) files as well as CSV for the attendance import and the student import |
| Night shifts | Shifts and time entries that run past midnight, with night differential and overtime counted into the next morning |
| Schedules | A switch under School settings that lets the Registrar edit subjects, rooms and class schedules |
| Audit log | Tickets and sign-ins added, with filters by area, person and date |
| Look and phones | Front page with sign-in, live enrollment dates; document fees in the request form; campus photos in a carousel that the Owner or Admin orders, kept in the database when there is no Cloudinary, seal and two school colors; a public website of pages and news that the Owner or Admin writes; whole-database backup and restore for the Superadmin; staff start page with the work waiting; Grades and Bills in the phone bar; sortable tables, including lists split into pages; one school year kept across pages until sign-out; every page checked at 360px |

## Needs the school or an account

| # | Item | Size | Scope | Waiting for |
|---|------|------|-------|-------------|
| 11 | Confirm the 2026 grading rules | S | Compare the provisional weights and transmutation with the official text of the order, then choose them for a school year | The official text |
| 13 | Trial deployment on Render | S | Deploy with real keys, then test email and file upload | A Render account |
| | Each school's details | S | Name, logo, payment details, the privacy notice approved, and tax tables checked by an accountant; School settings lists what is left | The school |

## Nice to have

Every item on the earlier list is built. New requests from the school go here.
