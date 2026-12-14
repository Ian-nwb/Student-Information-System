import { A } from '@solidjs/router'
import { Plus } from 'lucide-solid'
import { createResource, createSignal, For, Show } from 'solid-js'
import { Async, createAction, DataTable, Drawer, Field, Message, PageHeader, peso, toCentavos } from '../../components/ui'
import { api } from '../../lib/api'
import { can } from '../../lib/session'

function FeeForm(props) {
  const fee = props.fee
  const { busy, error, run } = createAction()
  const done = (ok) => ok && props.onSaved()

  function submit(e) {
    e.preventDefault()
    const form = Object.fromEntries(new FormData(e.currentTarget))
    const amount = toCentavos(form.amount)
    if (Number.isNaN(amount)) return run(() => Promise.reject(new Error('Enter the amount as a number, for example 12500.50')))
    const details = { name: form.name, amount_centavos: amount }
    run(() =>
      fee
        ? api(`/setup/fees/${fee.id}`, { method: 'PUT', body: details })
        : api('/setup/fees', { method: 'POST', body: { ...details, school_year_id: props.schoolYearId, grade_level_id: props.gradeLevelId } }),
    ).then(done)
  }

  const remove = () => confirm(`Delete ${fee.name}?`) && run(() => api(`/setup/fees/${fee.id}`, { method: 'DELETE' })).then(done)

  return (
    <form class="space-y-4" onSubmit={submit}>
      <Message tone="danger">{error()}</Message>
      <Field label="Fee" hint="For example Tuition, Miscellaneous, Laboratory.">
        <input class="input" name="name" value={fee?.name ?? ''} required maxlength="80" />
      </Field>
      <Field label="Amount (PHP)">
        <input class="input" name="amount" inputmode="decimal" value={fee ? fee.amount_centavos / 100 : ''} required />
      </Field>
      <div class="flex flex-wrap gap-2">
        <button class="btn btn-primary" disabled={busy()}>{fee ? 'Save changes' : 'Add fee'}</button>
        <Show when={fee}>
          <button type="button" class="btn btn-danger" disabled={busy()} onClick={remove}>Delete</button>
        </Show>
      </div>
    </form>
  )
}

export default function Fees() {
  const [lookups] = createResource(() => api('/setup/lookups'))
  const [picked, setPicked] = createSignal({ year: null, grade: null })
  const year = () => lookups.latest?.school_years.find((y) => (picked().year ? y.id === picked().year : y.is_current))
  const grade = () => picked().grade ?? lookups.latest?.grade_levels[0]?.id
  const [fees, { refetch }] = createResource(
    () => year() && { year: year().id, grade: grade() },
    (f) => api(`/setup/fees?school_year_id=${f.year}&grade_level_id=${f.grade}`),
  )
  const [editing, setEditing] = createSignal(null)
  const manage = can('setup.manage')
  const total = () => (fees.latest ?? []).reduce((sum, f) => sum + f.amount_centavos, 0)

  return (
    <>
      <PageHeader title="Fees">
        <Show when={manage && year()}>
          <button class="btn btn-primary" onClick={() => setEditing({})}><Plus size={16} /> New fee</button>
        </Show>
      </PageHeader>
      <Show
        when={!lookups.latest || lookups.latest.school_years.length}
        fallback={<p class="panel p-4">Create a school year first. <A href="/setup/school-years" class="underline">Go to school years</A></p>}
      >
        <div class="mb-3 grid gap-2 sm:grid-cols-2 lg:w-2/3">
          <select class="input" aria-label="School year" onChange={(e) => setPicked({ ...picked(), year: Number(e.currentTarget.value) })}>
            <For each={lookups.latest?.school_years}>{(y) => <option value={y.id} selected={y.id === year()?.id}>{y.name}{y.is_current ? ' (current)' : ''}</option>}</For>
          </select>
          <select class="input" aria-label="Grade level" onChange={(e) => setPicked({ ...picked(), grade: Number(e.currentTarget.value) })}>
            <For each={lookups.latest?.grade_levels}>{(g) => <option value={g.id} selected={g.id === grade()}>{g.name}</option>}</For>
          </select>
        </div>
        <Async resource={fees} refetch={refetch} empty="No fees for this grade level yet.">
          {(rows) => (
            <>
              <DataTable
                csv="fees"
                rows={rows()}
                onSelect={manage ? (fee) => setEditing({ fee }) : undefined}
                columns={[
                  { label: 'Fee', cell: (f) => f.name },
                  { label: 'Amount', cell: (f) => <span class="tabular-nums">{peso(f.amount_centavos)}</span> },
                ]}
                mobile={(f) => (
                  <span class="flex justify-between gap-3"><span>{f.name}</span><span class="tabular-nums">{peso(f.amount_centavos)}</span></span>
                )}
              />
              <dl class="panel mt-3 divide-y divide-line text-sm">
                <div class="flex justify-between px-4 py-2 font-semibold"><dt>Total</dt><dd class="tabular-nums">{peso(total())}</dd></div>
                <div class="flex justify-between px-4 py-2"><dt>Required downpayment</dt><dd class="tabular-nums">{peso(year().downpayment_centavos)}</dd></div>
              </dl>
            </>
          )}
        </Async>
      </Show>
      <Drawer open={!!editing()} onClose={() => setEditing(null)} title={editing()?.fee ? 'Edit fee' : 'New fee'}>
        <FeeForm fee={editing().fee} schoolYearId={year()?.id} gradeLevelId={grade()} onSaved={() => { refetch(); setEditing(null) }} />
      </Drawer>
    </>
  )
}
