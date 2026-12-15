import { Plus } from 'lucide-solid'
import { createResource, createSignal, For, Show } from 'solid-js'
import { Async, Badge, createAction, DataTable, Drawer, Field, formatDate, Message, PageHeader, peso, toCentavos } from '../../components/ui'
import { api } from '../../lib/api'
import { periodName, PERIODS } from '../../lib/academics'
import { can } from '../../lib/session'

function YearForm(props) {
  const year = props.year
  const { busy, error, run } = createAction()
  const [periods, setPeriods] = createSignal(year?.periods ?? 4)

  function submit(e) {
    e.preventDefault()
    const form = Object.fromEntries(new FormData(e.currentTarget))
    const downpayment = toCentavos(form.downpayment)
    if (Number.isNaN(downpayment)) return run(() => Promise.reject(new Error('Enter the downpayment as an amount, for example 5000')))
    const starts = Array.from({ length: periods() - 1 }, (_, i) => form[`period_${i + 2}`])
    if (starts.some(Boolean) && !starts.every(Boolean)) return run(() => Promise.reject(new Error('Enter the start of every grading period after the first, or leave them all blank')))
    const body = { name: form.name, starts_on: form.starts_on, ends_on: form.ends_on, downpayment_centavos: downpayment, periods: periods(), grading_rules_id: Number(form.grading_rules_id), period_starts: starts.every(Boolean) ? starts : [] }
    run(() => (year ? api(`/setup/school-years/${year.id}`, { method: 'PUT', body }) : api('/setup/school-years', { method: 'POST', body }))).then(
      (ok) => ok && props.onSaved(),
    )
  }

  const makeCurrent = () =>
    run(() => api(`/setup/school-years/${year.id}/current`, { method: 'POST' })).then((ok) => ok && props.onSaved())

  return (
    <form class="space-y-4" onSubmit={submit}>
      <Message tone="danger">{error()}</Message>
      <Field label="Name" hint="For example 2026-2027.">
        <input class="input" name="name" value={year?.name ?? ''} required maxlength="20" />
      </Field>
      <div class="grid grid-cols-2 gap-3">
        <Field label="Start date">
          <input class="input" name="starts_on" type="date" value={year?.starts_on ?? ''} required />
        </Field>
        <Field label="End date">
          <input class="input" name="ends_on" type="date" value={year?.ends_on ?? ''} required />
        </Field>
      </div>
      <Field label="Grading periods" hint="How many times a year grades are given. DepEd schools moved to three terms in 2026-2027; a private school can keep its own. It can no longer change once there are grades or Senior High subjects.">
        <select class="input" name="periods" onChange={(e) => setPeriods(Number(e.currentTarget.value))}>
          <For each={[4, 3, 2]}>{(n) => <option value={n} selected={n === (year?.periods ?? 4)}>{PERIODS[n]}</option>}</For>
        </select>
      </Field>
      <fieldset>
        <legend class="text-sm font-medium">Start of each grading period (optional)</legend>
        <p class="mb-2 text-sm text-muted">{periodName(periods(), 1)} starts with the school year. Pages open on the period of the day; left blank, the year is split into equal parts.</p>
        <div class="grid grid-cols-2 gap-3 sm:grid-cols-3">
          <For each={Array.from({ length: periods() - 1 }, (_, i) => i + 2)}>
            {(n) => (
              <Field label={periodName(periods(), n)}>
                <input class="input" name={`period_${n}`} type="date" value={(year?.periods === periods() && year?.period_starts?.[n - 2]) || ''} />
              </Field>
            )}
          </For>
        </div>
      </fieldset>
      <Field label="Grading rules" hint="The weights and transmutation, listed under Grading rules. They can no longer change once there are class records.">
        <select class="input" name="grading_rules_id">
          <For each={props.rules}>{(r) => <option value={r.id} selected={r.id === (year?.grading_rules_id ?? 1)}>{r.name}{r.provisional ? ' (provisional)' : ''}</option>}</For>
        </select>
      </Field>
      <Field label="Required downpayment (PHP)" hint="Students stay Registered until this is paid.">
        <input class="input" name="downpayment" inputmode="decimal" value={year ? year.downpayment_centavos / 100 : 5000} required />
      </Field>
      <div class="flex flex-wrap gap-2">
        <button class="btn btn-primary" disabled={busy()}>{year ? 'Save changes' : 'Create school year'}</button>
        <Show when={year && !year.is_current}>
          <button type="button" class="btn" disabled={busy()} onClick={makeCurrent}>Make current</button>
        </Show>
      </div>
    </form>
  )
}

export default function SchoolYears() {
  const [data, { refetch }] = createResource(() => api('/setup/lookups'))
  const [editing, setEditing] = createSignal(null)
  const manage = can('setup.manage')
  const status = (y) => (y.is_current ? <Badge tone="ok">Current</Badge> : null)
  const dates = (y) => `${formatDate(y.starts_on)} to ${formatDate(y.ends_on)}`

  return (
    <>
      <PageHeader title="School years">
        <Show when={manage}>
          <button class="btn btn-primary" onClick={() => setEditing({})}><Plus size={16} /> New school year</button>
        </Show>
      </PageHeader>
      <Async resource={data} refetch={refetch} rows={(d) => d.school_years} empty="No school years yet. Create the first one to start setting up sections and fees.">
        {(rows) => (
          <DataTable
            csv="school-years"
            rows={rows()}
            onSelect={manage ? (year) => setEditing({ year }) : undefined}
            columns={[
              { label: 'Name', cell: (y) => <span class="font-medium">{y.name}</span> },
              { label: 'Dates', cell: dates },
              { label: 'Grading', cell: (y) => PERIODS[y.periods] },
              { label: 'Downpayment', cell: (y) => peso(y.downpayment_centavos) },
              { label: 'Status', cell: status },
            ]}
            mobile={(y) => (
              <>
                <span class="flex items-center justify-between gap-2"><span class="font-medium">{y.name}</span>{status(y)}</span>
                <span class="block text-sm text-muted">{dates(y)}</span>
                <span class="block text-sm">Downpayment {peso(y.downpayment_centavos)}</span>
              </>
            )}
          />
        )}
      </Async>
      <Drawer open={!!editing()} onClose={() => setEditing(null)} title={editing()?.year ? 'Edit school year' : 'New school year'}>
        <YearForm year={editing().year} rules={data.latest?.grading_rules ?? []} onSaved={() => { refetch(); setEditing(null) }} />
      </Drawer>
    </>
  )
}
