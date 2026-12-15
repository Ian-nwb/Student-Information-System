import { A, useParams, useSearchParams } from '@solidjs/router'
import { ChevronLeft } from 'lucide-solid'
import { createResource, createSignal, For, Show } from 'solid-js'
import { createAction, Drawer, Field, formatDate, hhmm, manila, Message, PageHeader } from '../../components/ui'
import { api } from '../../lib/api'
import { cutoffOf, duration } from '../../lib/hr'
import { CutoffPicker, Days, EntryDetail, Totals } from './TimeRecord'
import Loading from '../../components/Loading'

/** Corrects an entry, or adds one when there is none. The reason is shown to the employee. */
function EntryForm(props) {
  const t = props.entry
  const { busy, error, run } = createAction()
  function save(form, remove) {
    if (!form.reportValidity()) return
    const f = Object.fromEntries(new FormData(form))
    const body = { time_in: f.time_in, time_out: f.time_out || null, reason: f.reason, void: remove }
    run(() =>
      t
        ? api(`/hr/time-entries/${t.id}`, { method: 'PUT', body })
        : api(`/hr/employees/${props.employeeId}/time-entries`, { method: 'POST', body: { ...body, day: props.day } }),
    ).then((ok) => ok && props.onSaved())
  }
  return (
    <form class="space-y-3" onSubmit={(e) => { e.preventDefault(); save(e.currentTarget, false) }}>
      <Message tone="danger">{error()}</Message>
      <div class="grid grid-cols-2 gap-3">
        <Field label="Time in"><input class="input" type="time" name="time_in" required value={t ? hhmm(t.time_in) : ''} /></Field>
        <Field label="Time out" hint="Earlier than the time in means the next morning."><input class="input" type="time" name="time_out" value={t?.time_out ? hhmm(t.time_out) : ''} /></Field>
      </div>
      <Field label="Reason" hint="Sent to the employee and kept in the audit log.">
        <input class="input" name="reason" required minlength="5" maxlength="300" />
      </Field>
      <div class="flex gap-2">
        <button class="btn btn-primary" disabled={busy()}>{t ? (t.void ? 'Restore entry' : 'Save correction') : 'Add entry'}</button>
        <Show when={t && !t.void}>
          <button type="button" class="btn btn-danger" disabled={busy()} onClick={(e) => save(e.currentTarget.form, true)}>Remove entry</button>
        </Show>
      </div>
    </form>
  )
}

/** Only approved minutes are paid. */
function OvertimeForm(props) {
  const { busy, error, run } = createAction()
  const save = (minutes) => run(() => api(`/hr/employees/${props.employeeId}/overtime`, { method: 'PUT', body: { day: props.day.day, minutes } })).then((ok) => ok && props.onSaved())
  function submit(e) {
    e.preventDefault()
    save(Number(new FormData(e.currentTarget).get('minutes')))
  }
  return (
    <form class="space-y-3 border-b border-line pb-6" onSubmit={submit}>
      <h3 class="font-semibold">Overtime, {duration(props.day.overtime)}</h3>
      <Field label="Minutes to pay" hint={props.day.overtime_approved == null ? 'Not decided yet, so none of it is paid.' : `${props.day.overtime_approved} minutes approved now.`}>
        <input class="input tabular-nums" name="minutes" type="number" min="0" max={props.day.overtime} required value={props.day.overtime_approved ?? props.day.overtime} />
      </Field>
      <Message tone="danger">{error()}</Message>
      <div class="flex gap-2">
        <button class="btn btn-primary" disabled={busy()}>Approve overtime</button>
        <button type="button" class="btn" disabled={busy()} onClick={() => save(0)}>Do not pay</button>
      </div>
    </form>
  )
}

/** HR: one employee's cutoff, with photos, corrections and missed entries. */
export default function EmployeeTimeRecord() {
  const params = useParams()
  const [search, setSearch] = useSearchParams()
  const cutoff = () => cutoffOf(search.from ?? manila())
  const [data, { refetch }] = createResource(() => ({ id: params.id, ...cutoff() }), (r) => api(`/hr/employees/${r.id}/time-record?from=${r.from}&to=${r.to}`))
  const [day, setDay] = createSignal(null)
  const saved = () => { setDay(null); refetch() }
  const r = () => data.latest
  return (
    <>
      <A href={`/hr/attendance?from=${cutoff().from}`} class="mb-2 inline-flex min-h-11 items-center gap-1 text-sm text-muted md:min-h-0">
        <ChevronLeft size={16} /> Employee attendance
      </A>
      <Show when={!data.error} fallback={<p class="panel p-4 text-danger" role="alert">{data.error.message}</p>}>
        <Show when={r()} fallback={<Loading />}>
          <PageHeader title={r().full_name} />
          <p class="mb-4 text-sm text-muted"><span class="font-mono">{r().employee_number}</span>, {r().position}, {r().department}</p>
          <Show when={!r().has_schedule}><div class="mb-4"><Message>No work schedule is set, so absences and lates are not counted. Set it in the employee record.</Message></div></Show>
          <CutoffPicker cutoff={cutoff()} onChange={(c) => setSearch({ from: c.from })} />
          <Totals totals={r().totals} />
          <Days days={r().days} onSelect={setDay} selectLabel="Review" />
        </Show>
      </Show>
      <Drawer open={!!day()} onClose={() => setDay(null)} title={day() ? formatDate(day().day) : ''}>
        <div class="space-y-6">
          <Show when={day().overtime}><OvertimeForm employeeId={params.id} day={day()} onSaved={saved} /></Show>
          <For each={day().entries}>
            {(t) => (
              <section class="space-y-4 border-b border-line pb-6">
                <EntryDetail entry={t} />
                <EntryForm entry={t} onSaved={saved} />
              </section>
            )}
          </For>
          <section>
            <h3 class="mb-3 font-semibold">Add an entry</h3>
            <EntryForm employeeId={params.id} day={day().day} onSaved={saved} />
          </section>
        </div>
      </Drawer>
    </>
  )
}
