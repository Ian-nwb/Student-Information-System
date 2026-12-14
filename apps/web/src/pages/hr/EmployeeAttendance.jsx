import { A, useSearchParams } from '@solidjs/router'
import { Settings2 } from 'lucide-solid'
import { createResource, createSignal, Show } from 'solid-js'
import { Async, Badge, createAction, DataTable, Drawer, Field, manila, Message, PageHeader } from '../../components/ui'
import { api } from '../../lib/api'
import { cutoffOf, duration } from '../../lib/hr'
import { CutoffPicker } from './TimeRecord'
import Loading from '../../components/Loading'

/** How long time record photos are kept. */
function PhotoForm() {
  const [data] = createResource(() => api('/hr/photo-retention'))
  const { busy, error, run } = createAction()
  const [saved, setSaved] = createSignal(false)
  function submit(e) {
    e.preventDefault()
    const days = Number(new FormData(e.currentTarget).get('days'))
    run(() => api('/hr/photo-retention', { method: 'PUT', body: { days } })).then(setSaved)
  }
  return (
    <Show when={!data.error} fallback={<Message tone="danger">{data.error.message}</Message>}>
      <Show when={data.latest} fallback={<Loading />}>
        <form class="space-y-3" onSubmit={submit}>
          <Message tone="danger">{error()}</Message>
          <Field label="Delete photos after (days)" hint="30 to 365. The times stay; only the photos are deleted. Finish reviewing a cutoff before then.">
            <input class="input tabular-nums" type="number" name="days" min="30" max="365" required value={data.latest.days} onInput={() => setSaved(false)} />
          </Field>
          <button class="btn btn-primary" disabled={busy()}>{saved() ? 'Saved' : 'Save'}</button>
        </form>
      </Show>
    </Show>
  )
}

export default function EmployeeAttendance() {
  const [search, setSearch] = useSearchParams()
  const cutoff = () => cutoffOf(search.from ?? manila())
  const [data, { refetch }] = createResource(cutoff, (r) => api(`/hr/attendance?from=${r.from}&to=${r.to}`))
  const [q, setQ] = createSignal('')
  const [setup, setSetup] = createSignal(false)
  const matches = (r) => `${r.full_name} ${r.employee_number} ${r.department}`.toLowerCase().includes(q().trim().toLowerCase())
  const link = (r) => `/hr/attendance/${r.employee_id}?from=${cutoff().from}`
  const flags = (r) => (
    <span class="flex flex-wrap gap-1">
      <Show when={r.totals.incomplete}><Badge tone="warn">{r.totals.incomplete} no time out</Badge></Show>
      <Show when={!r.has_schedule}><Badge tone="warn">No schedule</Badge></Show>
    </span>
  )
  return (
    <>
      <PageHeader title="Employee attendance">
        <button class="btn" onClick={() => setSetup(true)}><Settings2 size={16} /> Photo retention</button>
      </PageHeader>
      <CutoffPicker cutoff={cutoff()} onChange={(c) => setSearch({ from: c.from })} />
      <input class="input mb-3 sm:max-w-sm" type="search" placeholder="Name, number or department" aria-label="Search employees" onInput={(e) => setQ(e.currentTarget.value)} />
      <Async resource={data} refetch={refetch} rows={(l) => l.filter(matches)} empty={q() ? 'No employees match.' : 'No employee records for this cutoff. Add them under Employees.'}>
        {(rows) => (
          <DataTable
            csv="employee-attendance"
            rows={rows()}
            columns={[
              { label: 'Employee', cell: (r) => <><A href={link(r)} class="font-medium underline-offset-2 hover:underline">{r.full_name}</A><span class="block text-xs text-muted">{r.position}, {r.department}</span></> },
              { label: 'Present', cell: (r) => r.totals.present },
              { label: 'Absent', cell: (r) => <span classList={{ 'text-danger': r.totals.absent > 0 }}>{r.totals.absent || ''}</span> },
              { label: 'Leave', cell: (r) => r.totals.leave + r.totals.unpaid_leave || '' },
              { label: 'Late', cell: (r) => duration(r.totals.late) },
              { label: 'Undertime', cell: (r) => duration(r.totals.undertime) },
              { label: 'Overtime', cell: (r) => duration(r.totals.overtime) },
              { label: 'To check', cell: flags },
            ]}
            mobile={(r) => (
              <A href={link(r)} class="block">
                <span class="flex items-start justify-between gap-3"><span class="font-medium">{r.full_name}</span>{flags(r)}</span>
                <span class="block text-sm text-muted">
                  {[`${r.totals.present} present`, r.totals.absent && `${r.totals.absent} absent`, r.totals.leave + r.totals.unpaid_leave > 0 && `${r.totals.leave + r.totals.unpaid_leave} on leave`, r.totals.late && `late ${duration(r.totals.late)}`].filter(Boolean).join(', ')}
                </span>
              </A>
            )}
          />
        )}
      </Async>
      <Drawer open={setup()} onClose={() => setSetup(false)} title="Photo retention">
        <PhotoForm />
      </Drawer>
    </>
  )
}
