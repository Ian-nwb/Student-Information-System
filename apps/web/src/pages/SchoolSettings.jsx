import { A } from '@solidjs/router'
import { ChevronRight } from 'lucide-solid'
import { createResource, For, Show } from 'solid-js'
import Loading from '../components/Loading'
import { Badge, createAction, formatDate, manila, Message, PageHeader } from '../components/ui'
import { api } from '../lib/api'
import { can } from '../lib/session'

const DONE = ['ok', 'Done']
const MISSING = ['danger', 'Missing']
const CHECK = ['warn', 'To check']
const OPTIONAL = [undefined, 'Optional']
const done = (ok, otherwise = MISSING) => (ok ? DONE : otherwise)

/** Each line: what it is, its state, what it is for, and the page that sets it. */
const groups = (s) => [
  ['School profile', [
    ['School name', done(s.school_name), 'On every page, receipt and printed record.', '/branding'],
    ['Address', done(s.address), 'On receipts, certificates and the first page.', '/branding'],
    ['Contact email and number', done(s.contact), 'How families reach the school.', '/branding'],
    ['Logo', done(s.logo), 'In the menu and on printed records.', '/branding'],
    ['Photos of the campus', done(s.cover, OPTIONAL), 'Shown in turn on the first page. Stock photos are shown without any.', '/branding'],
    ['School head and Registrar', done(s.signatories), 'They sign Form 137 and the certificates.', '/branding'],
    ['Privacy notice', done(s.privacy_notice, CHECK), s.privacy_notice ? 'Linked from every form that asks for consent.' : 'Families see a draft. Check it, correct it, then approve it.', '/school-settings/privacy'],
    ['DepEd School ID', done(s.deped_school_id), 'On Form 137.', '/branding'],
  ]],
  ['Payments', [
    ['Bank account or QR code', done(s.payment_channel), 'Where families send online payments.', '/billing/payment-details'],
    ['Receipt TIN and header', done(s.receipt), 'Match them with the BIR registration of the school.', '/billing/payment-details'],
  ]],
  ['Grade levels', [
    ['Levels the school offers', DONE, 'Turn off the ones the school does not have, such as Nursery or Senior High.', '/setup/grade-levels'],
  ]],
  [s.school_year ? `School year ${s.school_year}` : 'School year', s.school_year ? [
    ['Sections', done(s.sections && !s.grades_without_sections.length), s.sections && s.grades_without_sections.length ? `No section yet for ${s.grades_without_sections.join(', ')}.` : 'Students are registered into a section.', '/setup/sections'],
    ['Fees', s.sections ? done(!s.grades_without_fees.length) : MISSING, s.grades_without_fees.length ? `No fees yet for ${s.grades_without_fees.join(', ')}.` : 'Copied to the statement when a student is registered.', '/setup/fees'],
    ['Payment due dates', done(s.due_dates), 'The balance is split across these dates.', '/billing/due-dates', 'billing.schedule', 'Set by the Registrar.'],
    ['Enrollment period', done(s.enrollment_period), 'Families can apply online between these dates.', '/enrollment', 'enrollment.manage', 'Set by the Registrar.'],
    ['Holidays', done(s.holidays), 'Nobody is marked absent on these days.', '/setup/holidays', 'holidays.manage'],
    ['Grading rules', done(s.grading_rules, CHECK), s.grading_rules ? 'The weights used in class records.' : 'This year follows provisional rules. Compare them with the official DepEd order.', '/setup/grading-rules'],
  ] : [['Current school year', MISSING, 'Create one, then choose Make current.', '/setup/school-years']]],
  ['Payroll', [
    ['Contribution and tax tables', done(s.tax_tables_saved_at, CHECK), s.tax_tables_saved_at ? `Last saved ${formatDate(manila(s.tax_tables_saved_at))}. Have an accountant check them every January.` : 'Nobody has saved them yet. Have an accountant check them before the first payroll.', '/payroll/rates', 'hr.manage', 'Set by HR.'],
  ]],
  ['Connected services', [
    ['Email', done(s.email), s.email ? 'The SMTP settings are filled in. To test them, ask for a new password with your own email.' : 'Password links and notices are not sent. IT adds the SMTP settings on the server.'],
    ['File storage', done(s.file_storage, OPTIONAL), s.file_storage ? 'The Cloudinary keys are filled in. To test them, upload the logo.' : 'Uploads are kept in the database, which then grows with every document and photo. IT can add the Cloudinary keys on the server to keep new files there instead.'],
  ]],
]

/** Who does what, beyond the roles themselves. */
function Duties(props) {
  const { busy, error, run } = createAction()
  const set = (on) => run(() => api('/settings/registrar-schedules', { method: 'PUT', body: { on } })).then((ok) => (ok ? props.onChange() : undefined))
  return (
    <section class="panel">
      <h2 class="border-b border-line px-4 py-3 font-semibold">Duties</h2>
      <label class="flex items-start gap-3 px-4 py-3">
        <input type="checkbox" class="mt-1 size-4 shrink-0 accent-accent" checked={props.on} disabled={busy()} onChange={(e) => set(e.currentTarget.checked)} />
        <span>
          <span class="block font-medium">The Registrar edits subjects, rooms, teaching loads and class schedules</span>
          <span class="block text-sm text-muted">For schools where the Registrar or an academic coordinator makes the schedule. School years, sections, fees and grading rules stay with the Admin and Owner.</span>
        </span>
      </label>
      <div class="px-4 pb-3 empty:hidden"><Message tone="danger">{error()}</Message></div>
    </section>
  )
}

/** Admin and Owner: everything a school fills in, what is still missing, and where to set it. */
export default function SchoolSettings() {
  const [status, { refetch }] = createResource(() => api('/settings/status'))
  const left = () => groups(status.latest).flatMap(([, lines]) => lines).filter(([, state]) => state === MISSING || state === CHECK).length
  return (
    <div class="max-w-3xl">
      <PageHeader title="School settings" />
      <Show when={!status.error} fallback={<p class="panel p-4 text-danger" role="alert">{status.error.message}</p>}>
        <Show when={status.latest} fallback={<div class="panel"><Loading /></div>}>
          <p class="mb-4 text-muted">
            {left() ? `${left()} ${left() === 1 ? 'item' : 'items'} left before the school is ready to use the system.` : 'Everything needed is filled in.'}
          </p>
          <div class="space-y-4">
            <For each={groups(status.latest)}>
              {([title, lines]) => (
                <section class="panel">
                  <h2 class="border-b border-line px-4 py-3 font-semibold">{title}</h2>
                  <ul class="divide-y divide-line">
                    <For each={lines}>
                      {([label, [tone, state], text, href, permission, by]) => {
                        const open = href && (!permission || can(permission))
                        const line = (
                          <>
                            <span class="min-w-0 flex-1">
                              <span class="block font-medium">{label}</span>
                              <span class="block text-sm text-muted">{text}{!open && by ? ` ${by}` : ''}</span>
                            </span>
                            <Badge tone={tone}>{state}</Badge>
                            <span class="w-4 shrink-0 text-muted">{open && <ChevronRight size={16} />}</span>
                          </>
                        )
                        return (
                          <li>
                            {open
                              ? <A href={href} class="flex items-center gap-3 px-4 py-3 hover:bg-ink/5">{line}</A>
                              : <div class="flex items-center gap-3 px-4 py-3">{line}</div>}
                          </li>
                        )
                      }}
                    </For>
                  </ul>
                </section>
              )}
            </For>
            <Duties on={status.latest.registrar_schedules} onChange={refetch} />
          </div>
        </Show>
      </Show>
    </div>
  )
}
