import { createResource, createSignal, For, Show } from 'solid-js'
import { Async, createAction, Field, formatDate, manila, Message, PageHeader } from '../../components/ui'
import { api } from '../../lib/api'

/** The two kinds are paid differently when someone works on them. */
const kind = (h) => (h.regular ? 'regular holiday' : 'special non-working day')

/** Philippine public holidays to pick from. Days that need checking start unticked. */
function ImportHolidays(props) {
  const thisYear = Number(manila().slice(0, 4))
  const [year, setYear] = createSignal(null)
  const [found, { refetch }] = createResource(year, (y) => api(`/holidays/philippines?year=${y}`))
  const { busy, error, run } = createAction()
  function submit(e) {
    e.preventDefault()
    const days = new FormData(e.currentTarget).getAll('day')
    const holidays = found.latest.filter((h) => days.includes(h.day)).map(({ day, name, regular }) => ({ day, name, regular }))
    run(() => api('/holidays/import', { method: 'POST', body: { holidays } })).then((ok) => ok && (setYear(null), props.onAdded()))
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
                        <span class="flex-1">{h.name}<span class="block text-xs text-muted">{formatDate(h.day)}, {kind(h)}</span></span>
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

/** Days without classes or work, for this year and the next. */
export default function Holidays() {
  const year = Number(manila().slice(0, 4))
  const [data, { refetch }] = createResource(() => api(`/holidays?from=${year}-01-01&to=${year + 1}-12-31`))
  const { busy, error, run } = createAction()
  const weekday = (h) => new Date(`${h.day}T00:00:00`).toLocaleDateString('en-PH', { weekday: 'long' })
  const holiday = (form) => { const f = Object.fromEntries(new FormData(form)); return { ...f, regular: f.regular === 'yes' } }
  function add(e) {
    e.preventDefault()
    const form = e.currentTarget
    run(() => api('/holidays', { method: 'POST', body: holiday(form) })).then((ok) => { if (ok) { form.reset(); refetch() } })
  }
  const remove = (h) => confirm(`Remove ${h.name}?`) && run(() => api(`/holidays/${h.day}`, { method: 'DELETE' })).then((ok) => ok && refetch())
  return (
    <div class="max-w-2xl">
      <PageHeader title="Holidays" />
      <p class="mb-4 text-sm text-muted">No employee is marked absent on these days. Leave (except maternity) and document release dates skip them. Work on a regular holiday is paid more than on a special non-working day. To change a holiday, add it again.</p>
      <div class="space-y-4">
        <ImportHolidays onAdded={refetch} />
        <form class="flex flex-wrap items-end gap-3" onSubmit={add}>
          <Field label="Date"><input class="input" type="date" name="day" required /></Field>
          <div class="min-w-40 flex-1"><Field label="Name"><input class="input" name="name" required minlength="2" maxlength="80" placeholder="Foundation Day" /></Field></div>
          <Field label="Kind">
            <select class="input" name="regular"><option value="no">Special non-working day</option><option value="yes">Regular holiday</option></select>
          </Field>
          <button class="btn btn-primary" disabled={busy()}>Add</button>
        </form>
        <Message tone="danger">{error()}</Message>
        <Async resource={data} refetch={refetch} empty="No holidays added yet.">
          {(rows) => (
            <ul class="panel divide-y divide-line text-sm">
              <For each={rows()}>
                {(h) => (
                  <li class="flex items-center justify-between gap-3 py-1 pr-1 pl-4">
                    <span class="font-medium">{h.name}<span class="block text-xs font-normal text-muted">{weekday(h)}, {formatDate(h.day)}, {kind(h)}</span></span>
                    <button class="btn btn-danger border-0" aria-label={`Remove ${h.name}`} disabled={busy()} onClick={() => remove(h)}>Remove</button>
                  </li>
                )}
              </For>
            </ul>
          )}
        </Async>
      </div>
    </div>
  )
}
