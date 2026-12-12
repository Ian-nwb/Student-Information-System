import { A } from '@solidjs/router'
import { ChevronLeft } from 'lucide-solid'
import { createResource, createSignal, For } from 'solid-js'
import { Async, Badge, createAction, DataTable, Drawer, Field, Message, PageHeader, peso, toCentavos } from '../../components/ui'
import { api } from '../../lib/api'

function LoanForm(props) {
  const [staff] = createResource(() => api('/hr/employees'))
  const { busy, error, run } = createAction()
  function submit(e) {
    e.preventDefault()
    const f = new FormData(e.currentTarget)
    const [total_centavos, per_cutoff_centavos] = [toCentavos(f.get('total')), toCentavos(f.get('each'))]
    run(async () => {
      if (!(total_centavos > 0 && per_cutoff_centavos > 0)) throw new Error('Enter valid amounts, for example 12,000.00')
      await api('/payroll/loans', { method: 'POST', body: { employee_id: Number(f.get('employee_id')), name: f.get('name'), total_centavos, per_cutoff_centavos } })
    }).then((ok) => ok && props.onDone())
  }
  return (
    <form class="space-y-4" onSubmit={submit}>
      <Field label="Employee">
        <select class="input" name="employee_id" required>
          <option value="">{staff.error ? 'Could not load employees' : staff.latest ? 'Choose' : 'Loading'}</option>
          <For each={staff.error ? [] : staff.latest?.rows}>{(e) => <option value={e.id}>{e.full_name}</option>}</For>
        </select>
      </Field>
      <Field label="Name"><input class="input" name="name" required minlength="3" maxlength="80" placeholder="SSS salary loan" /></Field>
      <div class="grid grid-cols-2 gap-3">
        <Field label="Total to collect"><input class="input tabular-nums" name="total" required inputmode="decimal" placeholder="0.00" /></Field>
        <Field label="Per payroll"><input class="input tabular-nums" name="each" required inputmode="decimal" placeholder="0.00" /></Field>
      </div>
      <p class="text-sm text-muted">Taken from each payroll until the total is paid, never more than the pay that is left after contributions and tax.</p>
      <Message tone="danger">{error()}</Message>
      <button class="btn btn-primary" disabled={busy()}>Add</button>
    </form>
  )
}

export default function Loans() {
  const [loans, { refetch }] = createResource(() => api('/payroll/loans'))
  const [adding, setAdding] = createSignal(false)
  const { busy, error, run } = createAction()
  const left = (l) => l.total_centavos - l.paid_centavos
  const status = (l) => (left(l) <= 0 ? <Badge tone="ok">Paid</Badge> : l.stopped ? <Badge>Stopped</Badge> : <Badge tone="warn">Collecting</Badge>)
  const toggle = (l) => run(() => api(`/payroll/loans/${l.id}/${l.stopped ? 'resume' : 'stop'}`, { method: 'POST' })).then((ok) => ok && refetch())
  const button = (l) => left(l) > 0 && <button class="btn" disabled={busy()} onClick={() => toggle(l)}>{l.stopped ? 'Resume' : 'Stop'}</button>
  return (
    <>
      <A href="/payroll" class="mb-2 inline-flex min-h-11 items-center gap-1 text-sm text-muted md:min-h-0"><ChevronLeft size={16} /> Payroll</A>
      <PageHeader title="Loans and deductions"><button class="btn btn-primary" onClick={() => setAdding(true)}>Add</button></PageHeader>
      <div class="mb-3"><Message tone="danger">{error()}</Message></div>
      <Async resource={loans} refetch={refetch} empty="No loans or recurring deductions.">
        {(rows) => (
          <DataTable
            csv="loans"
            rows={rows()}
            columns={[
              { label: 'Employee', cell: (l) => <span class="font-medium">{l.full_name}</span> },
              { label: 'Name', cell: (l) => l.name },
              { label: 'Total', cell: (l) => peso(l.total_centavos) },
              { label: 'Per payroll', cell: (l) => peso(l.per_cutoff_centavos) },
              { label: 'Left', cell: (l) => peso(left(l)) },
              { label: 'Status', cell: status },
              { label: <span class="sr-only">Actions</span>, cell: button },
            ]}
            mobile={(l) => (
              <div class="flex items-center justify-between gap-3">
                <div><span class="font-medium">{l.full_name}</span><span class="block text-sm">{l.name}</span><span class="block text-sm text-muted tabular-nums">{peso(left(l))} left, {peso(l.per_cutoff_centavos)} per payroll</span></div>
                <div class="flex flex-col items-end gap-2">{status(l)}{button(l)}</div>
              </div>
            )}
          />
        )}
      </Async>
      <Drawer open={adding()} onClose={() => setAdding(false)} title="Add loan or deduction"><LoanForm onDone={() => { setAdding(false); refetch() }} /></Drawer>
    </>
  )
}
