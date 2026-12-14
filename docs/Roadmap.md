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
| Records and accounts | Correcting student and guardian details with a reason; moving one or several students to another section with their grades; importing the students a school already has, with what they have paid; account page with a password change; forgotten passwords by email; correcting the email of an account |
| Grade levels | Nursery, Kinder 1 and Kinder 2 (Prep) before Grade 1; each school ticks the levels it offers, and the rest leave the forms |
| Document requests | Several documents in one form, each tracked as its own request with its fee and release date |
| Grading periods | Four quarters, three terms or two semesters, chosen for each school year; Grades page filtered by grade level, section, subject or teacher |
| Grading rules | Component weights and transmutation chosen per school year; the 2015 order built in, the 2026 order provisional until confirmed |
| Printed records | Form 137 (SF10), certified copy of SF9 and the certificates of enrollment, good moral character, grades and graduation, filled in from the records; signatories and DepEd details under School branding |
| School settings | One page that lists what the school still has to fill in, with a link to each page that sets it |
| Audit log | Tickets and sign-ins added, with filters by area, person and date |
| Look and phones | Front page with sign-in, live enrollment dates; document fees in the request form; campus photo, seal and two school colors; staff start page with the work waiting; Grades and Bills in the phone bar; sortable tables; every page checked at 360px |

## Remaining, in order

| # | Phase | Size | Scope | Depends on |
|---|-------|------|-------|------------|
| 11 | Confirm the 2026 grading rules | S | Compare the provisional weights and transmutation with the official text of the order, then choose them for a school year | The official text |
| 13 | Hardening | S | Tests for the screens, Render deploy check with real keys | All modules |

Remaining effort is about one phase.

## Backlog

The smaller items are listed once, in the README under What is still missing.
