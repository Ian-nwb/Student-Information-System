import { A, useNavigate } from '@solidjs/router'
import { Download } from 'lucide-solid'
import { createResource, createSignal, For } from 'solid-js'
import { Async, Badge, createAction, DataTable, Drawer, Field, manila, Message, PageHeader, peso } from '../../components/ui'
import { api } from '../../lib/api'
import { cutoffOf, cutoffText, moveCutoff } from '../../lib/hr'
import { period, RUN_STATUSES, runTone } from '../../lib/payroll'

function NewRun(props) {
  const navigate = useNavigate()
  const { busy, error, run } = createAction()
  // The last four cutoffs that have ended.
  const choices = [moveCutoff(cutoffOf(manila()), -1)]
  while (choices.length < 4) choices.push(moveCutoff(choices.at(-1), -1))
  const open = choices.filter((c) => !props.runs.some((r) => r.starts_on === c.from))
  function submit(e) {
    e.preventDefault()
    const starts_on = new FormData(e.currentTarget).get('starts_on')
    let id
    run(async () => ({ id } = await api('/payroll/runs', { method: 'POST', body: { starts_on } }))).then((ok) => ok && navigate(`/payroll/${id}`))
  }
  return (
    <form class="space-y-4" onSubmit={submit}>
      <p class="text-sm text-muted">Pay is computed from the employee records, time records, approved overtime, leave and loans. Nothing is final until the Owner approves it.</p>
      <Field label="Cutoff" hint="Prepare cutoffs in order. The second one of a month settles the month's contributions.">
        <select class="input" name="starts_on" required>
          <For each={open} fallback={<option value="">Every recent cutoff has a payroll</option>}>{(c) => <option value={c.from}>{cutoffText(c)}</option>}</For>
        </select>
      </Field>
      <Message tone="danger">{error()}</Message>
      <button class="btn btn-primary" disabled={busy() || !open.length}>Prepare payroll</button>
    </form>
  )
}

const AGENCIES = { sss: 'SSS', philhealth: 'PhilHealth', pagibig: 'Pag-IBIG' }
function Remittances() {
  const [month, setMonth] = createSignal(manila().slice(0, 7))
  return (
    <div class="space-y-4">
      <p class="text-sm text-muted">Employee and employer shares for a month, from its approved payrolls.</p>
      <Field label="Month"><input class="input" type="month" value={month()} max={manila().slice(0, 7)} onInput={(e) => setMonth(e.currentTarget.value)} /></Field>
      <div class="flex flex-wrap gap-2">
        <For each={Object.entries(AGENCIES)}>
          {([key, label]) => <a class="btn" classList={{ 'pointer-events-none opacity-50': !month() }} href={`/api/payroll/remittance.csv?month=${month()}-01&agency=${key}`} download target="_self"><Download size={16} /> {label}</a>}
        </For>
      </div>
    </div>
  )
}

export default function Runs() {
  const navigate = useNavigate()
  const [runs, { refetch }] = createResource(() => api('/payroll/runs'))
  const [drawer, setDrawer] = createSignal(null) // 'new' | 'remit'
  return (
    <>
      <PageHeader title="Payroll">
        <button class="btn" onClick={() => setDrawer('remit')}>Remittances</button>
        <button class="btn btn-primary" disabled={!runs.latest} onClick={() => setDrawer('new')}>New payroll</button>
      </PageHeader>
      <div class="mb-3 flex flex-wrap gap-2">
        <A class="btn" href="/payroll/loans">Loans and deductions</A>
        <A class="btn" href="/payroll/rates">Contribution and tax tables</A>
        <A class="btn" href="/payroll/year-end">Year-end tax</A>
      </div>
      <Async resource={runs} refetch={refetch} empty="No payroll prepared yet.">
        {(rows) => (
          <DataTable
            csv="payroll-runs"
            rows={rows()}
            onSelect={(r) => navigate(`/payroll/${r.id}`)}
            selectLabel="Open"
            columns={[
              { label: 'Cutoff', cell: (r) => <span class="font-medium whitespace-nowrap">{period(r)}</span> },
              { label: 'Employees', cell: (r) => r.employees },
              { label: 'Gross pay', cell: (r) => peso(r.gross_centavos) },
              { label: 'Deductions', cell: (r) => peso(r.deductions_centavos) },
              { label: 'Net pay', cell: (r) => peso(r.net_centavos) },
              { label: 'Status', cell: (r) => <Badge tone={runTone(r.status)}>{RUN_STATUSES[r.status]}</Badge> },
            ]}
            mobile={(r) => (
              <>
                <span class="flex items-start justify-between gap-3"><span class="font-medium">{period(r)}</span><Badge tone={runTone(r.status)}>{RUN_STATUSES[r.status]}</Badge></span>
                <span class="block text-sm text-muted tabular-nums">{r.employees} employees, net {peso(r.net_centavos)}</span>
              </>
            )}
          />
        )}
      </Async>
      <Drawer open={!!drawer()} onClose={() => setDrawer(null)} title={drawer() === 'new' ? 'New payroll' : 'Remittances'}>
        {drawer() === 'new' ? <NewRun runs={runs.latest} /> : <Remittances />}
      </Drawer>
    </>
  )
}
