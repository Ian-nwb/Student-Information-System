import '@fontsource/ibm-plex-mono/latin-400.css'
import '@fontsource/ibm-plex-sans/latin-400.css'
import '@fontsource/ibm-plex-sans/latin-500.css'
import '@fontsource/ibm-plex-sans/latin-600.css'
import './app.css'

import { A, Navigate, Route, Router, useLocation } from '@solidjs/router'
import { createResource, lazy, Show, Suspense } from 'solid-js'
import { render } from 'solid-js/web'
import Shell from './components/Shell'
import { boot, bootError, can, hasRole, me, school } from './lib/session'
import Home from './pages/Home'
import Landing from './pages/Landing'
import Login from './pages/Login'
import Maintenance from './pages/Maintenance'
import SetPassword from './pages/SetPassword'
import Attendance from './pages/academics/Attendance'
import ClassRecord from './pages/academics/ClassRecord'
import Grades from './pages/academics/Grades'
import MyClasses from './pages/academics/MyClasses'
import ReportCard from './pages/academics/ReportCard'
import Loading from './components/Loading'

// Staff screens load on demand to keep the phone bundle small.
const MyGrades = lazy(() => import('./pages/MyRecords').then((m) => ({ default: m.MyGrades })))
const MyBills = lazy(() => import('./pages/MyRecords').then((m) => ({ default: m.MyBills })))
const ForgotPassword = lazy(() => import('./pages/ForgotPassword'))
const Account = lazy(() => import('./pages/Account'))
const AuditLog = lazy(() => import('./pages/AuditLog'))
const SchoolSettings = lazy(() => import('./pages/SchoolSettings'))
const Branding = lazy(() => import('./pages/Branding'))
const MaintenanceMode = lazy(() => import('./pages/MaintenanceMode'))
const Notifications = lazy(() => import('./pages/Notifications'))
const Users = lazy(() => import('./pages/Users'))
const MySchedule = lazy(() => import('./pages/MySchedule'))
const SchoolYears = lazy(() => import('./pages/setup/SchoolYears'))
const Sections = lazy(() => import('./pages/setup/Sections'))
const SectionSchedule = lazy(() => import('./pages/setup/SectionSchedule'))
const Subjects = lazy(() => import('./pages/setup/Subjects'))
const Rooms = lazy(() => import('./pages/setup/Rooms'))
const Fees = lazy(() => import('./pages/setup/Fees'))
const Enrollments = lazy(() => import('./pages/enrollment/Enrollments'))
const PrintRecord = lazy(() => import('./pages/records/PrintRecord'))
const GradeLevels = lazy(() => import('./pages/setup/GradeLevels'))
const GradingRules = lazy(() => import('./pages/setup/GradingRules'))
const ImportStudents = lazy(() => import('./pages/enrollment/ImportStudents'))
const EnrollmentDetail = lazy(() => import('./pages/enrollment/EnrollmentDetail'))
const Payments = lazy(() => import('./pages/billing/Payments'))
const Statements = lazy(() => import('./pages/billing/Statements'))
const Statement = lazy(() => import('./pages/billing/Statement'))
const DueDates = lazy(() => import('./pages/billing/DueDates'))
const PaymentDetails = lazy(() => import('./pages/billing/PaymentDetails'))
const Receipt = lazy(() => import('./pages/billing/Receipt'))
const MyDocuments = lazy(() => import('./pages/documents/MyDocuments'))
const DocumentRequests = lazy(() => import('./pages/documents/DocumentRequests'))
const DocumentRequest = lazy(() => import('./pages/documents/DocumentRequest'))
const RequestDocument = lazy(() => import('./pages/documents/RequestDocument'))
const MyTimeRecord = lazy(() => import('./pages/hr/MyTimeRecord'))
const Employees = lazy(() => import('./pages/hr/Employees'))
const EmployeeAttendance = lazy(() => import('./pages/hr/EmployeeAttendance'))
const Holidays = lazy(() => import('./pages/setup/Holidays'))
const PayrollRuns = lazy(() => import('./pages/payroll/Runs'))
const PayrollRun = lazy(() => import('./pages/payroll/Run'))
const PayrollLoans = lazy(() => import('./pages/payroll/Loans'))
const PayrollRates = lazy(() => import('./pages/payroll/Rates'))
const Payslip = lazy(() => import('./pages/payroll/Payslip'))
const MyPayslips = lazy(() => import('./pages/payroll/MyPayslips'))
const YearEnd = lazy(() => import('./pages/payroll/YearEnd'))
const TaxCertificate = lazy(() => import('./pages/payroll/TaxCertificate'))
const Announcements = lazy(() => import('./pages/learning/Announcements'))
const Classes = lazy(() => import('./pages/learning/Classes'))
const ClassPage = lazy(() => import('./pages/learning/ClassPage'))
const Library = lazy(() => import('./pages/learning/Library'))
const LibraryEntry = lazy(() => import('./pages/learning/LibraryEntry'))
const Evaluations = lazy(() => import('./pages/learning/Evaluations'))
const Evaluation = lazy(() => import('./pages/learning/Evaluation'))
const EvaluationResult = lazy(() => import('./pages/learning/EvaluationResult'))
const MyResults = lazy(() => import('./pages/learning/MyResults'))
const RateTeachers = lazy(() => import('./pages/learning/RateTeachers'))
const MyTickets = lazy(() => import('./pages/tickets/MyTickets'))
const TicketQueue = lazy(() => import('./pages/tickets/Queue'))
const Ticket = lazy(() => import('./pages/tickets/Ticket'))
const EnrollmentSummary = lazy(() => import('./pages/reports/EnrollmentSummary'))
const Collections = lazy(() => import('./pages/reports/Collections'))
const TicketSummary = lazy(() => import('./pages/reports/TicketSummary'))
const ClassList = lazy(() => import('./pages/reports/ClassList'))
const MyLeave = lazy(() => import('./pages/hr/MyLeave'))
const Leave = lazy(() => import('./pages/hr/Leave'))
const EmployeeLeave = lazy(() => import('./pages/hr/EmployeeLeave'))
const EmployeeTimeRecord = lazy(() => import('./pages/hr/EmployeeTimeRecord'))
const Checklist = lazy(() => import('./pages/academics/Checklist'))
const Checklists = lazy(() => import('./pages/setup/Checklists'))
const Privacy = lazy(() => import('./pages/Privacy'))
const PrivacySettings = lazy(() => import('./pages/PrivacySettings'))
const Apply = lazy(() => import('./pages/Apply'))
const ApplyDocuments = lazy(() => import('./pages/ApplyDocuments'))
const Backup = lazy(() => import('./pages/Backup'))
const PublicPage = lazy(() => import('./pages/site/PublicPage'))
const News = lazy(() => import('./pages/site/News'))
const Site = lazy(() => import('./pages/site/Site'))
const SiteEditor = lazy(() => import('./pages/site/SiteEditor'))

function Layout(props) {
  const location = useLocation()
  const open = () =>
    ['/login', '/forgot-password', '/set-password', '/apply', '/apply/documents', '/request-document', '/privacy', '/front-page', '/news'].includes(location.pathname) ||
    /^\/(pages|news)\//.test(location.pathname)
  const locked = () => school().maintenance_on && !hasRole('superadmin') && location.pathname !== '/login'
  return (
    <Show when={!locked()} fallback={<Maintenance />}>
      <Show when={me() && !open()} fallback={<Suspense>{props.children}</Suspense>}>
        <Shell>
          <Suspense fallback={<Loading />}>{props.children}</Suspense>
        </Shell>
      </Show>
    </Show>
  )
}

/** Hides a page from users without the permission, or any of a list. The API enforces it too. */
const guard = (Page, permission) => () => (
  <Show when={me()} fallback={<Navigate href="/login" />}>
    <Show when={!permission || [permission].flat().some(can)} fallback={<p class="panel p-4">You do not have access to this page.</p>}>
      <Page />
    </Show>
  </Show>
)

function NotFound() {
  return (
    <div class="p-4">
      <p class="mb-2">That page does not exist.</p>
      <A href="/" class="underline">Go to the start page</A>
    </div>
  )
}

function App() {
  const [ready, { refetch }] = createResource(async () => {
    await boot()
    return true
  })
  return (
    <Show
      when={ready() && !bootError()}
      fallback={
        <div class="p-6">
          <Show when={bootError()} fallback={<Loading />}>
            <p class="mb-3 text-danger" role="alert">{bootError()}</p>
            <button class="btn" onClick={refetch}>Try again</button>
          </Show>
        </div>
      }
    >
      <Router root={Layout}>
        <Route path="/" component={() => <Show when={me()} fallback={<Landing />}><Home /></Show>} />
        <Route path="/login" component={() => <Show when={!me()} fallback={<Navigate href="/" />}><Login /></Show>} />
        <Route path="/forgot-password" component={ForgotPassword} />
        <Route path="/set-password" component={SetPassword} />
        <Route path="/apply" component={Apply} />
        <Route path="/apply/documents" component={ApplyDocuments} />
        <Route path="/request-document" component={RequestDocument} />
        <Route path="/privacy" component={Privacy} />
        <Route path="/front-page" component={Landing} />
        <Route path="/pages/:slug" component={PublicPage} />
        <Route path="/news" component={News} />
        <Route path="/news/:slug" component={PublicPage} />
        <Route path="/site" component={guard(Site, 'settings.manage')} />
        <Route path="/site/new/:kind" component={guard(SiteEditor, 'settings.manage')} />
        <Route path="/site/:id" component={guard(SiteEditor, 'settings.manage')} />
        <Route path="/my/grades" component={guard(MyGrades)} />
        <Route path="/my/bills" component={guard(MyBills)} />
        <Route path="/my/documents" component={guard(MyDocuments)} />
        <Route path="/document-requests" component={guard(DocumentRequests, 'documents.view')} />
        <Route path="/document-requests/:id" component={guard(DocumentRequest)} />
        <Route path="/my/time-record" component={guard(MyTimeRecord)} />
        <Route path="/setup/holidays" component={guard(Holidays, 'holidays.manage')} />
        <Route path="/my/leave" component={guard(MyLeave)} />
        <Route path="/reports/enrollment" component={guard(EnrollmentSummary, 'enrollment.view')} />
        <Route path="/reports/collections" component={guard(Collections, 'billing.view')} />
        <Route path="/reports/tickets" component={guard(TicketSummary, ['tickets.maintenance', 'tickets.it'])} />
        <Route path="/sections/:id/class-list" component={guard(ClassList, 'setup.view')} />
        <Route path="/my/tickets" component={guard(MyTickets, 'tickets.file')} />
        <Route path="/tickets" component={guard(TicketQueue, ['tickets.maintenance', 'tickets.it'])} />
        <Route path="/tickets/:id" component={guard(Ticket)} />
        <Route path="/announcements" component={guard(Announcements)} />
        <Route path="/classes" component={guard(Classes)} />
        <Route path="/classes/:id" component={guard(ClassPage)} />
        <Route path="/classes/:id/attendance" component={guard(() => <Attendance of="classes" />)} />
        <Route path="/library" component={guard(Library, 'library.view')} />
        <Route path="/library/:id" component={guard(LibraryEntry, 'library.view')} />
        <Route path="/evaluations" component={guard(Evaluations, 'evaluation.manage')} />
        <Route path="/evaluations/:id" component={guard(Evaluation, 'evaluation.manage')} />
        <Route path="/evaluations/:id/teachers/:teacher" component={guard(EvaluationResult)} />
        <Route path="/my/evaluation-results" component={guard(MyResults)} />
        <Route path="/my/evaluations" component={guard(RateTeachers)} />
        <Route path="/my/payslips" component={guard(MyPayslips)} />
        <Route path="/payslips/:id" component={guard(Payslip)} />
        <Route path="/payroll" component={guard(PayrollRuns, 'hr.manage')} />
        <Route path="/payroll/loans" component={guard(PayrollLoans, 'hr.manage')} />
        <Route path="/payroll/rates" component={guard(PayrollRates, 'hr.manage')} />
        <Route path="/payroll/year-end" component={guard(YearEnd, 'hr.manage')} />
        <Route path="/payroll/year-end/:employee/:year" component={guard(TaxCertificate)} />
        <Route path="/payroll/:id" component={guard(PayrollRun, 'hr.manage')} />
        <Route path="/hr/leave" component={guard(Leave, 'hr.manage')} />
        <Route path="/hr/employees/:id/leave" component={guard(EmployeeLeave, 'hr.manage')} />
        <Route path="/hr/employees" component={guard(Employees, 'hr.manage')} />
        <Route path="/hr/attendance" component={guard(EmployeeAttendance, 'hr.manage')} />
        <Route path="/hr/attendance/:id" component={guard(EmployeeTimeRecord, 'hr.manage')} />
        <Route path="/enrollment" component={guard(Enrollments, 'enrollment.view')} />
        <Route path="/enrollment/import" component={guard(ImportStudents, 'enrollment.manage')} />
        <Route path="/enrollment/:id" component={guard(EnrollmentDetail, 'enrollment.view')} />
        <Route path="/account" component={guard(Account)} />
        <Route path="/notifications" component={guard(Notifications)} />
        <Route path="/users" component={guard(Users, 'users.manage')} />
        <Route path="/school-settings" component={guard(SchoolSettings, 'settings.manage')} />
        <Route path="/school-settings/privacy" component={guard(PrivacySettings, 'settings.manage')} />
        <Route path="/branding" component={guard(Branding, 'settings.manage')} />
        <Route path="/audit-log" component={guard(AuditLog, 'audit.view')} />
        <Route path="/maintenance" component={guard(MaintenanceMode, 'maintenance.manage')} />
        <Route path="/backup" component={guard(Backup, 'database.manage')} />
        <Route path="/my/schedule" component={guard(MySchedule)} />
        <Route path="/my/classes" component={guard(MyClasses)} />
        <Route path="/class-records/:offering/:quarter" component={guard(ClassRecord)} />
        <Route path="/sections/:id/attendance" component={guard(Attendance)} />
        <Route path="/sections/:id/checklist/:period" component={guard(Checklist)} />
        <Route path="/grades" component={guard(Grades, 'grades.view')} />
        <Route path="/report-cards/:id" component={guard(ReportCard)} />
        <Route path="/setup/school-years" component={guard(SchoolYears, 'setup.view')} />
        <Route path="/setup/grade-levels" component={guard(GradeLevels, 'setup.view')} />
        <Route path="/setup/checklists" component={guard(Checklists, 'setup.view')} />
        <Route path="/setup/sections" component={guard(Sections, 'setup.view')} />
        <Route path="/setup/sections/:id" component={guard(SectionSchedule, 'setup.view')} />
        <Route path="/setup/subjects" component={guard(Subjects, 'setup.view')} />
        <Route path="/records/:student/:kind" component={guard(PrintRecord, 'documents.manage')} />
        <Route path="/setup/grading-rules" component={guard(GradingRules, 'setup.view')} />
        <Route path="/setup/rooms" component={guard(Rooms, 'setup.view')} />
        <Route path="/setup/fees" component={guard(Fees, 'setup.view')} />
        <Route path="/billing/payments" component={guard(Payments, 'billing.view')} />
        <Route path="/billing/statements" component={guard(Statements, 'billing.view')} />
        <Route path="/billing/due-dates" component={guard(DueDates, 'billing.schedule')} />
        <Route path="/billing/payment-details" component={guard(PaymentDetails, 'settings.manage')} />
        <Route path="/statements/:id" component={guard(Statement)} />
        <Route path="/receipts/:id" component={guard(Receipt)} />
        <Route path="*" component={NotFound} />
      </Router>
    </Show>
  )
}

render(() => <App />, document.getElementById('root'))
