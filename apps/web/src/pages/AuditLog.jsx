import { createResource, createSignal, For } from 'solid-js'
import { Async, DataTable, Field, PageHeader, Pager, when } from '../components/ui'
import { api } from '../lib/api'

const AREAS = [
  ['changes', 'All changes'],
  ['sign_in', 'Sign-ins'],
  ['user', 'User accounts'],
  ['enrollment', 'Enrollment'],
  ['billing', 'Billing and payments'],
  ['grades', 'Grades'],
  ['attendance', 'Attendance'],
  ['documents', 'Document requests'],
  ['tickets', 'Tickets'],
  ['hr', 'Employees, time and leave'],
  ['payroll', 'Payroll'],
  ['lms', 'Class posts'],
  ['announcement', 'Announcements'],
  ['library', 'E-library'],
  ['evaluation', 'Faculty evaluation'],
  ['setup', 'School setup'],
  ['settings', 'School branding'],
  ['site', 'Public website'],
  ['maintenance', 'Maintenance mode'],
  ['database', 'Backups'],
  ['', 'Everything'],
]

/** Who did what and when. Sign-ins are apart, because there are many of them. */
export default function AuditLog() {
  const [filter, setFilter] = createSignal({ area: 'changes', q: '', from: '', to: '', sort: '' })
  const [page, setPage] = createSignal(1)
  const load = (p) => api(`/audit-logs?${new URLSearchParams(Object.entries({ ...filter(), page: p }).filter(([k, v]) => v || k === 'area'))}`)
  const [log, { refetch }] = createResource(() => [page(), filter()], ([p]) => load(p))
  const change = (key) => (e) => {
    setPage(1)
    setFilter({ ...filter(), [key]: e.currentTarget.value.trim() })
  }
  return (
    <>
      <PageHeader title="Audit log" />
      <div class="mb-3 grid gap-3 sm:grid-cols-2 lg:grid-cols-[14rem_1fr_10rem_10rem]">
        <Field label="Show">
          <select class="input" onChange={change('area')}>
            <For each={AREAS}>{([value, label]) => <option value={value} selected={value === filter().area}>{label}</option>}</For>
          </select>
        </Field>
        <Field label="Search"><input class="input" type="search" placeholder="Person, action or detail" onChange={change('q')} /></Field>
        <Field label="From"><input class="input" type="date" onChange={change('from')} /></Field>
        <Field label="To"><input class="input" type="date" onChange={change('to')} /></Field>
      </div>
      <Async resource={log} refetch={refetch} rows={(d) => d.rows} empty="Nothing matches. Choose another area or other dates.">
        {(rows) => (
          <>
            <DataTable
              csv="audit-log"
              load={load}
              sort={filter().sort}
              onSort={(sort) => { setPage(1); setFilter({ ...filter(), sort }) }}
              rows={rows()}
              columns={[
                { label: 'When', sort: 'when', cell: (r) => <span class="whitespace-nowrap">{when(r.created_at)}</span> },
                { label: 'Who', sort: 'who', cell: (r) => r.actor ?? 'System' },
                { label: 'Action', sort: 'action', cell: (r) => <span class="font-mono">{r.action}</span> },
                { label: 'Detail', cell: (r) => <span class="wrap-anywhere">{r.detail}</span> },
              ]}
              mobile={(r) => (
                <>
                  <span class="block font-mono text-sm">{r.action}</span>
                  <span class="block text-sm wrap-anywhere">{r.detail}</span>
                  <span class="block text-xs text-muted">{r.actor ?? 'System'}, {when(r.created_at)}</span>
                </>
              )}
            />
            <Pager page={page()} total={log.latest.total} size={log.latest.page_size} onPage={setPage} />
          </>
        )}
      </Async>
      <p class="mt-4 text-sm text-muted">Sign-ins show the network address they came from and are deleted after one year. Everything else stays. Faculty evaluation answers are never listed, because they are anonymous.</p>
    </>
  )
}
