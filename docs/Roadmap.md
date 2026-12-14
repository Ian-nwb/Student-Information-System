# Roadmap

Status of the build plan in the README, the order of the remaining work, and the backlog. Size is relative effort: S is about half of a typical phase, M is one phase, L is about two.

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
| Records and accounts | Correcting student and guardian details with a reason; moving one or several students to another section with their grades; account page with a password change; forgotten passwords by email; correcting the email of an account |
| Grading periods | Four quarters, three terms or two semesters, chosen for each school year; Grades page filtered by grade level, section, subject or teacher |
| Look and phones | Front page with sign-in, live enrollment dates and document fees; campus photo, seal and two school colors; staff start page with the work waiting; Grades and Bills in the phone bar; sortable tables; every page checked at 360px |

## Remaining, in order

| # | Phase | Size | Scope | Depends on |
|---|-------|------|-------|------------|
| 11 | Current DepEd grading rules | S | Component weights, transmutation and passing grade of the 2026 assessment order, chosen per school year so earlier years keep theirs. Needs the official text of the order | Academics |
| 12 | Import of existing students | S | A CSV of students with their guardians and sections, checked line by line before anything is saved, for a school that moves to this system in the middle of a year | Enrollment |
| 13 | Printed records | M | Form 137 (SF10) and the certificates filled in from the records, to print and sign; today the system tracks the requests only | Academics, document requests |
| 14 | Hardening | S | Audit log review (tickets and sign-ins are not in it yet), end-to-end tests, user guide screenshots of the new look, Render deploy check with real keys | All modules |

Remaining effort is about two and a half phases.

## Backlog

- Payroll: work shifts that run past midnight, and the BIR year-end forms (2316 and alphalist).
- Option for the Registrar (or an academic coordinator role) to edit subjects and class schedules.
- Excel (.xlsx) upload for the attendance import; today it takes CSV.
- Class record with one column per activity, next to the current summary of totals.
- MAPEH graded by component (Music, Arts, PE, Health) on the SF9.
- Kindergarten checklist report in place of numeric grades.
- Dates for each grading period; today the Grades page opens on the current one by dividing the school year into equal parts.
- School year switcher in the top bar, in place of one on each page.
- Email to families when grades are released; today it is an in-app notification.
- Sorting by heading in lists that are split into pages.
- Email and file storage keys (SMTP, Cloudinary) for each school's deployment.
