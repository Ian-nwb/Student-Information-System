import { A, useLocation } from '@solidjs/router'
import { Banknote, Percent, BookOpenText, CircleUserRound, ChartNoAxesColumn, DatabaseBackup, HandCoins, ListChecks, Inbox, Library, LifeBuoy, Megaphone, MessageSquareText, CalendarCheck, CalendarFold, CalendarOff, Clock, ContactRound, FileText, UserCheck, GraduationCap, NotebookPen, CalendarDays, ClipboardList, Landmark, ReceiptText, Wallet, Bell, BookOpen, CalendarClock, CalendarRange, DoorOpen, Ellipsis, Globe, House, Layers, LayoutGrid, LogOut, Menu, Palette, ScrollText, Settings, Users, Wrench } from 'lucide-solid'
import { createEffect, createSignal, For, Show } from 'solid-js'
import { can, hasRole, me, signOut, STAFF } from '../lib/session'
import ChildSwitcher from './ChildSwitcher'
import DevSwitcher from './DevSwitcher'
import School from './School'
import { Drawer } from './ui'
import { clearYear, otherYear } from '../lib/year'

const NAV = [
  { group: 'General', href: '/', label: 'Home', icon: House, tab: true },
  { group: 'General', href: '/my/grades', label: 'Grades', icon: GraduationCap, role: ['student', 'parent'], tab: true },
  { group: 'General', href: '/my/bills', label: 'Bills', icon: Wallet, role: ['student', 'parent'], tab: true },
  { group: 'General', href: '/classes', label: 'Classes', icon: BookOpenText, role: 'student', end: false, tab: true },
  // The bar has room for four and More; students have Classes there instead.
  { group: 'General', href: '/notifications', label: 'Notifications', icon: Bell, tab: () => !hasRole('student') },
  { group: 'General', href: '/announcements', label: 'Announcements', icon: Megaphone },
  { group: 'General', href: '/my/time-record', label: 'My time record', icon: Clock, role: STAFF },
  { group: 'General', href: '/my/leave', label: 'My leave', icon: CalendarOff, role: STAFF },
  { group: 'General', href: '/my/payslips', label: 'My payslips', icon: ReceiptText, role: STAFF, end: false },
  { group: 'General', href: '/my/documents', label: 'Documents', icon: FileText, role: ['student', 'parent'] },
  { group: 'General', href: '/my/schedule', label: 'My schedule', icon: CalendarClock, role: 'faculty' },
  { group: 'General', href: '/my/classes', label: 'My classes', icon: NotebookPen, role: 'faculty' },
  { group: 'General', href: '/library', label: 'E-library', icon: Library, permission: 'library.view', end: false },
  { group: 'General', href: '/my/evaluations', label: 'Rate your teachers', icon: MessageSquareText, role: 'student' },
  { group: 'General', href: '/my/evaluation-results', label: 'My evaluation results', icon: MessageSquareText, role: 'faculty' },
  { group: 'General', href: '/my/tickets', label: 'My tickets', icon: LifeBuoy, permission: 'tickets.file' },
  { group: 'General', href: '/account', label: 'My account', icon: CircleUserRound },
  { group: 'Registrar', href: '/enrollment', label: 'Enrollment', icon: ClipboardList, permission: 'enrollment.view', end: false },
  { group: 'Registrar', href: '/grades', label: 'Grades', icon: GraduationCap, permission: 'grades.view' },
  { group: 'Registrar', href: '/document-requests', label: 'Document requests', icon: FileText, permission: 'documents.view', end: false },
  { group: 'Registrar', href: '/billing/due-dates', label: 'Payment due dates', icon: CalendarDays, permission: 'billing.schedule' },
  { group: 'Cashier', href: '/billing/payments', label: 'Payments', icon: Wallet, permission: 'billing.view' },
  { group: 'Cashier', href: '/billing/statements', label: 'Statements of account', icon: ReceiptText, permission: 'billing.view' },
  { group: 'Human resources', href: '/hr/employees', label: 'Employees', icon: ContactRound, permission: 'hr.manage' },
  { group: 'Human resources', href: '/hr/attendance', label: 'Employee attendance', icon: UserCheck, permission: 'hr.manage', end: false },
  { group: 'Human resources', href: '/hr/leave', label: 'Leave', icon: CalendarCheck, permission: 'hr.manage' },
  { group: 'Human resources', href: '/payroll', label: 'Payroll', icon: Banknote, permission: 'hr.manage', end: false },
  { group: 'Facilities and IT', href: '/tickets', label: 'Ticket queue', icon: Inbox, permission: ['tickets.maintenance', 'tickets.it'], end: false },
  { group: 'Reports', href: '/reports/enrollment', label: 'Enrollment summary', icon: ChartNoAxesColumn, permission: 'enrollment.view' },
  { group: 'Reports', href: '/reports/collections', label: 'Collection report', icon: HandCoins, permission: 'billing.view' },
  { group: 'Reports', href: '/reports/tickets', label: 'Ticket summary', icon: ListChecks, permission: ['tickets.maintenance', 'tickets.it'] },
  { group: 'School setup', href: '/setup/school-years', label: 'School years', icon: CalendarRange, permission: 'setup.view' },
  { group: 'School setup', href: '/setup/grade-levels', label: 'Grade levels', icon: Layers, permission: 'setup.view' },
  { group: 'School setup', href: '/setup/sections', label: 'Sections and schedules', icon: LayoutGrid, permission: 'setup.view', end: false },
  { group: 'School setup', href: '/setup/subjects', label: 'Subjects', icon: BookOpen, permission: 'setup.view' },
  { group: 'School setup', href: '/setup/grading-rules', label: 'Grading rules', icon: Percent, permission: 'setup.view' },
  { group: 'School setup', href: '/setup/rooms', label: 'Rooms', icon: DoorOpen, permission: 'setup.view' },
  { group: 'School setup', href: '/setup/fees', label: 'Fees', icon: Banknote, permission: 'setup.view' },
  { group: 'School setup', href: '/setup/holidays', label: 'Holidays', icon: CalendarFold, permission: 'holidays.manage' },
  { group: 'Administration', href: '/school-settings', label: 'School settings', icon: Settings, permission: 'settings.manage' },
  { group: 'Administration', href: '/classes', label: 'Class pages', icon: BookOpenText, permission: 'lms.manage', end: false },
  { group: 'Administration', href: '/evaluations', label: 'Faculty evaluation', icon: MessageSquareText, permission: 'evaluation.manage', end: false },
  { group: 'Administration', href: '/users', label: 'Users', icon: Users, permission: 'users.manage' },
  { group: 'Administration', href: '/billing/payment-details', label: 'Payments and refunds setup', icon: Landmark, permission: 'settings.manage' },
  { group: 'Administration', href: '/branding', label: 'School branding', icon: Palette, permission: 'settings.manage' },
  { group: 'Administration', href: '/site', label: 'Public website', icon: Globe, permission: 'settings.manage', end: false },
  { group: 'System', href: '/audit-log', label: 'Audit log', icon: ScrollText, permission: 'audit.view' },
  { group: 'System', href: '/maintenance', label: 'Maintenance mode', icon: Wrench, permission: 'maintenance.manage' },
  { group: 'System', href: '/backup', label: 'Backup and restore', icon: DatabaseBackup, permission: 'database.manage' },
]

const items = () => NAV.filter((i) => (!i.permission || [i.permission].flat().some(can)) && (!i.role || [i.role].flat().some(hasRole)))

function Nav(props) {
  const groups = () => [...new Set(items().map((i) => i.group))]
  return (
    <nav aria-label="Main">
      <For each={groups()}>
        {(group) => (
          <div class="mb-4">
            <p class="px-3 pb-1 text-xs font-medium text-surface/75">{group}</p>
            <For each={items().filter((i) => i.group === group)}>
              {(item) => (
                <A
                  href={item.href}
                  end={item.end ?? true}
                  class="flex min-h-11 items-center gap-3 rounded-md px-3 text-sm md:min-h-9"
                  activeClass="bg-second font-semibold text-ink"
                  inactiveClass="hover:bg-surface/10"
                  onClick={() => props.onNavigate?.()}
                >
                  <item.icon size={18} /> {item.label}
                </A>
              )}
            </For>
          </div>
        )}
      </For>
    </nav>
  )
}

export default function Shell(props) {
  const [menu, setMenu] = createSignal(false)
  const location = useLocation()
  // Students and parents mostly use phones, so they get a bottom bar.
  const tabs = () => hasRole('student') || hasRole('parent')
  createEffect(() => {
    location.pathname
    setMenu(false)
  })

  return (
    <div class="min-h-dvh lg:grid lg:grid-cols-[15rem_1fr] print:block">
      <aside class="hidden print:hidden on-color bg-deep p-3 text-surface lg:sticky lg:top-0 lg:block lg:h-dvh lg:overflow-y-auto">
        <div class="mb-5 px-1"><School /></div>
        <Nav />
      </aside>

      <div class="min-w-0">
        <header class="sticky top-0 z-10 flex print:hidden min-h-14 items-center gap-2 bg-deep px-2 text-surface lg:border-b lg:border-line lg:bg-surface lg:px-6 lg:text-ink">
          <button class="inline-flex size-11 shrink-0 items-center justify-center rounded-md hover:bg-surface/10 lg:hidden" aria-label="Open menu" onClick={() => setMenu(true)}>
            <Menu size={20} />
          </button>
          <div class="min-w-0 flex-1 lg:hidden"><School /></div>
          <div class="ml-auto flex items-center gap-2">
            <DevSwitcher />
            <A href="/account" class="hidden text-sm whitespace-nowrap hover:underline md:block lg:text-muted">{me().full_name}</A>
            <button class="btn hidden lg:inline-flex" onClick={signOut}>
              <LogOut size={16} /> Sign out
            </button>
          </div>
        </header>
        <ChildSwitcher />
        <Show when={otherYear()}>
          <div class="flex flex-wrap items-center gap-x-3 gap-y-1 border-b border-line bg-warn/10 px-4 py-2 text-sm lg:px-6 print:hidden" role="status">
            <span>Showing school year <span class="font-medium">{otherYear().name}</span> on every page that lists school years.</span>
            <button class="underline underline-offset-2" onClick={clearYear}>Back to the current year</button>
          </div>
        </Show>
        <main class="mx-auto max-w-5xl p-4 lg:p-6" classList={{ 'pb-24 lg:pb-6': tabs() }}>
          {props.children}
        </main>
      </div>

      <Show when={tabs()}>
        <nav
          aria-label="Quick"
          class="fixed inset-x-0 bottom-0 grid auto-cols-fr grid-flow-col print:hidden border-t border-line bg-surface pb-[env(safe-area-inset-bottom)] lg:hidden"
        >
          <For each={items().filter((i) => (typeof i.tab === 'function' ? i.tab() : i.tab))}>
            {(item) => (
              <A href={item.href} end class="flex min-h-14 flex-col items-center justify-center gap-0.5 border-t-3 text-xs" activeClass="border-accent font-semibold text-accent" inactiveClass="border-transparent text-muted">
                <item.icon size={20} /> {item.label}
              </A>
            )}
          </For>
          <button class="flex min-h-14 flex-col items-center justify-center gap-0.5 border-t-3 border-transparent text-xs text-muted" onClick={() => setMenu(true)}>
            <Ellipsis size={20} /> More
          </button>
        </nav>
      </Show>

      <Drawer open={menu()} onClose={() => setMenu(false)} title="Menu" left>
        <Nav onNavigate={() => setMenu(false)} />
        <button class="btn w-full text-ink" onClick={signOut}>
          <LogOut size={16} /> Sign out
        </button>
      </Drawer>
    </div>
  )
}
