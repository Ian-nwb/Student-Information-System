import { A, useSearchParams } from '@solidjs/router'
import { CalendarDays } from 'lucide-solid'
import { createResource, createSignal, For, Show } from 'solid-js'
import { Async, Badge, createAction, DataTable, Drawer, Field, formatDate, manila, Message, PageHeader } from '../../components/ui'
import { api } from '../../lib/api'
import { cutoffOf, duration } from '../../lib/hr'
import { CutoffPicker } from './TimeRecord'

/** Philippine public holidays to pick from. Days that need checking start unticked. */
function ImportHolidays(props) {
  const thisYear = Number(manila().slice(0, 4))
  const [year, setYear] = createSignal(null)
  const [found, { refetch }] = createResource(year, (y) => api(`/hr/holidays/philippines?year=${y}`))
  const { busy, error, run } = createAction()
  function submit(e) {
    e.preventDefault()
    const days = new FormData(e.currentTarget).getAll('day')
    const holidays = found.latest.filter((h) => days.includes(h.day)).map(({ day, name }) => ({ day, name }))
    run(() => api('/hr/holidays/import', { method: 'POST', body: { holidays } })).then((ok) => ok && (setYear(null), props.onAdded()))
  }
  return (
    <div class="space-y-3">
      <div class="flex flex-wrap gap-2">
        <For each={[thisYear, thisYear + 1]}>
          {(y) => <button type="button" class="btn" disabled={found.loading} onClick={() => setYear(y)}>Get {y} Philippine holidays</button>}
        </For>
      </div>
      <Show when={year()}>
        <Show when={!found.loading} fallback={<p class="text-sm text-muted" role="status">Reading the holiday calendar</p>}>
          <Async resource={found} refetch={refetch} empty="The calendar has no holidays for this year yet.">
            {(rows) => (
              <form class="space-y-3" onSubmit={submit}>
                <p class="text-sm text-muted">From Google's public holiday calendar. Compare it with the Malacañang proclamation for {year()} before adding.</p>
                <div class="panel divide-y divide-line text-sm">
                  <For each={rows()}>
                    {(h) => (
                      <label class="flex min-h-11 items-center gap-3 px-3 py-1">
                        <input type="checkbox" class="size-4 accent-accent" name="day" value={h.day} checked={h.added || !h.note} disabled={h.added} />
                        <span class="flex-1">{h.name}<span class="block text-xs text-muted">{formatDate(h.day)}</span></span>
                        <span class="text-xs text-muted">{h.added ? 'Added' : h.note}</span>
                      </label>
                    )}
                  </For>
                </div>
                <Message tone="danger">{error()}</Message>
                <div class="flex gap-2">
                  <button class="btn btn-primary" disabled={busy()}>Add ticked holidays</button>
                  <button type="button" class="btn" onClick={() => setYear(null)}>Close list</button>
                </div>
              </form>
            )}
          </Async>
        </Show>
      </Show>
    </div>
  )
}

/** Holidays from the start of this year, and how long photos are kept. */
function CalendarForm(props) {
  const year = Number(manila().slice(0, 4))
  const [data, { refetch }] = createResource(() => api(`/hr/calendar?from=${year}-01-01&to=${year + 1}-12-31`))
  const holiday = createAction()
  const photos = createAction()
  const [saved, setSaved] = createSignal(false)
  const changed = (ok) => ok && (refetch(), props.onChanged())
  function add(e) {
    e.preventDefault()
    const form = e.currentTarget
    holiday.run(() => api('/hr/holidays', { method: 'POST', body: Object.fromEntries(new FormData(form)) })).then((ok) => { if (ok) form.reset(); changed(ok) })
  }
  const remove = (h) => confirm(`Remove ${h.name}?`) && holiday.run(() => api(`/hr/holidays/${h.day}`, { method: 'DELETE' })).then(changed)
  function keep(e) {
    e.preventDefault()
    const days = Number(new FormData(e.currentTarget).get('days'))
    photos.run(() => api('/hr/photo-retention', { method: 'PUT', body: { days } })).then(setSaved)
  }
  return (
    <div class="space-y-6">
      <section class="space-y-3">
        <h3 class="font-semibold">Holidays</h3>
        <p class="text-sm text-muted">Nobody is marked absent on these days, and document release dates skip them.</p>
        <Message tone="danger">{holiday.error()}</Message>
        <ImportHolidays onAdded={() => changed(true)} />
        <form class="flex flex-wrap items-end gap-3" onSubmit={add}>
          <Field label="Date"><input class="input" type="date" name="day" required /></Field>
          <div class="min-w-40 flex-1"><Field label="Name"><input class="input" name="name" required minlength="2" maxlength="80" /></Field></div>
          <button class="btn" disabled={holiday.busy()}>Add</button>
        </form>
        <Async resource={data} refetch={refetch} rows={(d) => d.holidays} empty="No holidays added yet.">
          {(rows) => (
            <ul class="panel divide-y divide-line text-sm">
              <For each={rows()}>
                {(h) => (
                  <li class="flex items-center justify-between gap-3 py-1 pr-1 pl-3">
                    <span>{h.name}<span class="block text-xs text-muted">{formatDate(h.day)}</span></span>
                    <button class="btn btn-danger border-0" aria-label={`Remove ${h.name}`} disabled={holiday.busy()} onClick={() => remove(h)}>Remove</button>
                  </li>
                )}
              </For>
            </ul>
          )}
        </Async>
      </section>
      <Show when={data.latest}>
        <form class="space-y-3 border-t border-line pt-4" onSubmit={keep}>
          <h3 class="font-semibold">Photos</h3>
          <Message tone="danger">{photos.error()}</Message>
          <Field label="Delete photos after (days)" hint="30 to 365. The times stay; only the photos are deleted. Finish reviewing a cutoff before then.">
            <input class="input tabular-nums" type="number" name="days" min="30" max="365" required value={data.latest.photo_days} onInput={() => setSaved(false)} />
          </Field>
          <button class="btn" disabled={photos.busy()}>{saved() ? 'Saved' : 'Save'}</button>
        </form>
      </Show>
    </div>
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
        <button class="btn" onClick={() => setSetup(true)}><CalendarDays size={16} /> Holidays and photos</button>
      </PageHeader>
      <CutoffPicker cutoff={cutoff()} onChange={(c) => setSearch({ from: c.from })} />
      <input class="input mb-3 sm:max-w-sm" type="search" placeholder="Name, number or department" aria-label="Search employees" onInput={(e) => setQ(e.currentTarget.value)} />
      <Async resource={data} refetch={refetch} rows={(l) => l.filter(matches)} empty={q() ? 'No employees match.' : 'No employee records for this cutoff. Add them under Employees.'}>
        {(rows) => (
          <DataTable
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
      <Drawer open={setup()} onClose={() => setSetup(false)} title="Holidays and photos">
        <CalendarForm onChanged={refetch} />
      </Drawer>
    </>
  )
}
