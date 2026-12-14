import { A, useNavigate, useParams } from '@solidjs/router'
import { ChevronLeft, Download, Printer } from 'lucide-solid'
import { createResource, createSignal, For, Show } from 'solid-js'
import School from '../../components/School'
import { Badge, createAction, DataTable, Drawer, Field, Message, peso, toCentavos, when } from '../../components/ui'
import { api } from '../../lib/api'
import { isOwner, period, RUN_STATUSES, runTone, total } from '../../lib/payroll'
import Loading from '../../components/Loading'

/** The payroll register on paper, one row per employee. */
function Register(props) {
  const other = (s) => total(s, 'deduction') - ['sss', 'philhealth', 'pagibig', 'tax'].reduce((sum, code) => sum + total(s, 'deduction', code), 0)
  const benefits = (s) => total(s, 'earning', 'thirteenth') + total(s, 'earning', 'bonus')
  const extra = (s) => total(s, 'earning') - total(s, 'earning', 'basic')
  const columns = [
    ['Basic', (s) => total(s, 'earning', 'basic')],
    ['Absences, lates', (s) => total(s, 'time')],
    ['Allowances, other', (s) => extra(s) - benefits(s)],
    ['13th month, bonus', benefits],
    ['Gross', (s) => s.gross_centavos],
    ['SSS', (s) => total(s, 'deduction', 'sss')],
    ['PhilHealth', (s) => total(s, 'deduction', 'philhealth')],
    ['Pag-IBIG', (s) => total(s, 'deduction', 'pagibig')],
    ['Tax', (s) => total(s, 'deduction', 'tax')],
    ['Loans, other', other],
    ['Net', (s) => s.net_centavos],
  ]
  const amount = (c) => (c / 100).toLocaleString('en-PH', { minimumFractionDigits: 2 })
  return (
    <div class="hidden text-[8pt] print:block">
      <style>{'@page { size: A4 landscape; margin: 12mm }'}</style>
      <School />
      <p class="mt-2 mb-3 text-sm font-semibold">Payroll register, {period(props.run)} ({RUN_STATUSES[props.run.status]})</p>
      <table class="w-full">
        <thead><tr class="border-b border-line"><th class="py-1 pr-2 text-left font-medium">Employee</th><For each={columns}>{([label]) => <th class="py-1 pl-2 text-right font-medium">{label}</th>}</For></tr></thead>
        <tbody>
          <For each={props.slips}>
            {(s) => <tr class="break-inside-avoid border-b border-line"><td class="py-1 pr-2">{s.full_name}</td><For each={columns}>{([, of]) => <td class="py-1 pl-2 text-right">{amount(of(s))}</td>}</For></tr>}
          </For>
          <tr class="font-semibold"><td class="py-1 pr-2">Total</td><For each={columns}>{([, of]) => <td class="py-1 pl-2 text-right">{amount(props.slips.reduce((sum, s) => sum + of(s), 0))}</td>}</For></tr>
        </tbody>
      </table>
      <div class="mt-10 grid grid-cols-2 gap-10">
        <p class="border-t border-ink pt-1">Prepared by {props.run.prepared_by}</p>
        <p class="border-t border-ink pt-1">Approved by {props.run.approved_by ?? ''}</p>
      </div>
    </div>
  )
}

/** 13th month pay and a bonus for everyone in a draft. */
function Extras(props) {
  const { busy, error, run } = createAction()
  const r = props.run
  function submit(e) {
    e.preventDefault()
    const f = new FormData(e.currentTarget)
    const bonus_centavos = toCentavos(f.get('amount') || '0')
    run(async () => {
      if (Number.isNaN(bonus_centavos)) throw new Error('Enter a valid amount, for example 1,500.00')
      const body = { thirteenth: f.has('thirteenth'), bonus_label: f.get('label'), bonus_percent: Number(f.get('percent') || 0), bonus_centavos }
      await api(`/payroll/runs/${r.id}/extras`, { method: 'PUT', body })
    }).then((ok) => ok && props.onDone())
  }
  return (
    <form class="space-y-4" onSubmit={submit}>
      <label class="flex min-h-11 items-center gap-3 text-sm font-medium"><input type="checkbox" class="size-4 accent-accent" name="thirteenth" checked={r.thirteenth} /> Include 13th month pay</label>
      <p class="text-sm text-muted">A twelfth of the basic pay earned this year, less what was already paid. It counts only payrolls made here. For months paid before that, add a bonus on the payslip. Due by December 24.</p>
      <p class="text-sm text-muted">Include it in the December 1 to 15 payroll. Salaried staff are paid for all of December; include it again in the last payroll to settle staff paid by the hour.</p>
      <fieldset class="space-y-4 border-t border-line pt-4">
        <legend class="sr-only">Bonus</legend>
        <Field label="Bonus for everyone" hint="The name on the payslip. Leave blank for no bonus."><input class="input" name="label" maxlength="80" value={r.bonus_label} placeholder="Christmas bonus" /></Field>
        <div class="grid grid-cols-2 gap-3">
          <Field label="Percent of a month's pay"><input class="input tabular-nums" type="number" name="percent" min="0" max="500" step="any" inputmode="decimal" value={r.bonus_percent || ''} /></Field>
          <Field label="Fixed amount (PHP)"><input class="input tabular-nums" name="amount" inputmode="decimal" value={r.bonus_centavos ? (r.bonus_centavos / 100).toFixed(2) : ''} /></Field>
        </div>
      </fieldset>
      <Message tone="danger">{error()}</Message>
      <button class="btn btn-primary" disabled={busy()}>Save and compute</button>
    </form>
  )
}

export default function Run() {
  const params = useParams()
  const navigate = useNavigate()
  const [data, { refetch }] = createResource(() => params.id, (id) => api(`/payroll/runs/${id}`))
  const [back, setBack] = createSignal(false)
  const [extras, setExtras] = createSignal(false)
  const { busy, error, run } = createAction()
  const r = () => data.latest.run
  const call = (path, options) => run(() => api(`/payroll/runs/${params.id}${path}`, options)).then((ok) => (refetch(), ok))
  const step = (status, note = '') => call('/status', { method: 'POST', body: { status, note } })
  const ask = (text, status) => confirm(text) && step(status)
  const remove = () => confirm('Delete this draft and its adjustments?') && run(() => api(`/payroll/runs/${params.id}`, { method: 'DELETE' })).then((ok) => ok && navigate('/payroll'))
  function sendBack(e) {
    e.preventDefault()
    step('draft', new FormData(e.currentTarget).get('note')).then((ok) => ok && setBack(false))
  }
  const remark = (s) => <>{s.problem && <span class="block text-danger">{s.problem}</span>}{s.note && <span class="block text-muted">{s.note}</span>}</>
  return (
    <Show when={!data.error} fallback={<p class="panel p-4 text-danger" role="alert">{data.error.message}</p>}>
      <Show when={data.latest} fallback={<Loading />}>
        <div class="print:hidden">
          <A href="/payroll" class="mb-2 inline-flex min-h-11 items-center gap-1 text-sm text-muted md:min-h-0"><ChevronLeft size={16} /> Payroll</A>
          <div class="mb-4 flex flex-wrap items-center justify-between gap-3">
            <div class="flex flex-wrap items-center gap-3"><h1 class="text-xl font-semibold">{period(r())}</h1><Badge tone={runTone(r().status)}>{RUN_STATUSES[r().status]}</Badge></div>
            <div class="flex flex-wrap gap-2">
              <Show when={r().status === 'draft'}>
                <button class="btn btn-danger" disabled={busy()} onClick={remove}>Delete</button>
                <button class="btn" onClick={() => setExtras(true)}>13th month and bonus</button>
                <button class="btn" disabled={busy()} onClick={() => call('/compute', { method: 'POST' })}>Compute again</button>
                <button class="btn btn-primary" disabled={busy()} onClick={() => step('for_approval')}>Submit for approval</button>
              </Show>
              <Show when={r().status === 'for_approval' && isOwner()}>
                <button class="btn" disabled={busy()} onClick={() => setBack(true)}>Send back</button>
                <button class="btn btn-primary" disabled={busy()} onClick={() => ask(`Approve this payroll of ${peso(r().net_centavos)}?`, 'approved')}>Approve</button>
              </Show>
              <Show when={r().status === 'approved'}>
                <button class="btn btn-primary" disabled={busy()} onClick={() => ask('Release the payslips? Every employee in this payroll is notified.', 'released')}>Release payslips</button>
              </Show>
            </div>
          </div>
          <div class="mb-4 space-y-2">
            <Message tone="danger">{error()}</Message>
            <Show when={r().status === 'draft' && r().note}><Message tone="danger">Sent back by the Owner: {r().note}</Message></Show>
            <Show when={r().status === 'draft' && r().problems}><Message>{r().problems} {r().problems === 1 ? 'payslip has' : 'payslips have'} a problem to fix in the time record or employee record. Compute again after fixing.</Message></Show>
            <Show when={r().status === 'for_approval' && !isOwner()}><Message>Waiting for the Owner's approval. Time records in this cutoff can no longer change.</Message></Show>
          </div>
          <dl class="panel mb-4 grid grid-cols-2 text-sm lg:grid-cols-4 lg:divide-x lg:divide-line">
            <For each={[['Employees', r().employees], ['Gross pay', peso(r().gross_centavos)], ['Deductions', peso(r().deductions_centavos)], ['Net pay', peso(r().net_centavos)]]}>
              {([label, value]) => <div class="px-4 py-3"><dt class="text-muted">{label}</dt><dd class="font-semibold tabular-nums">{value}</dd></div>}
            </For>
          </dl>
          <div class="mb-3 flex flex-wrap items-center gap-2">
            <button class="btn" onClick={() => window.print()}><Printer size={16} /> Print register</button>
            <a class="btn" href={`/api/payroll/runs/${params.id}/register.csv`} download target="_self"><Download size={16} /> Register CSV</a>
            <Show when={['approved', 'released'].includes(r().status)}>
              <a class="btn" href={`/api/payroll/runs/${params.id}/bank.csv`} download target="_self"><Download size={16} /> Bank list CSV</a>
            </Show>
          </div>
          <Show when={data.latest.payslips.length} fallback={<p class="panel p-4 text-muted">No employees were active in this cutoff.</p>}>
            <DataTable
              rows={data.latest.payslips}
              onSelect={(s) => navigate(`/payslips/${s.id}`)}
              selectLabel="Open"
              columns={[
                { label: 'Employee', cell: (s) => <><span class="font-medium">{s.full_name}</span><span class="block font-mono text-xs text-muted">{s.employee_number}</span></> },
                { label: 'Position', cell: (s) => s.position },
                { label: 'Gross pay', cell: (s) => peso(s.gross_centavos) },
                { label: 'Deductions', cell: (s) => peso(s.deductions_centavos) },
                { label: 'Net pay', cell: (s) => <span class="font-medium">{peso(s.net_centavos)}</span> },
                { label: 'Remarks', cell: remark },
              ]}
              mobile={(s) => (
                <>
                  <span class="flex items-start justify-between gap-3"><span class="font-medium">{s.full_name}</span><span class="font-medium tabular-nums">{peso(s.net_centavos)}</span></span>
                  <span class="block text-sm">{remark(s)}</span>
                </>
              )}
            />
          </Show>
          <p class="mt-3 text-sm text-muted">
            <Show when={r().thirteenth}>Includes 13th month pay. </Show><Show when={r().bonus_label}>Includes {r().bonus_label}. </Show>
            Prepared by {r().prepared_by}.<Show when={r().approved_at}> Approved by {r().approved_by}, {when(r().approved_at)}.</Show><Show when={r().released_at}> Released {when(r().released_at)}.</Show>
          </p>
          <Drawer open={extras()} onClose={() => setExtras(false)} title="13th month and bonus">
            <Extras run={r()} onDone={() => { setExtras(false); refetch() }} />
          </Drawer>
          <Drawer open={back()} onClose={() => setBack(false)} title="Send back to HR">
            <form class="space-y-4" onSubmit={sendBack}>
              <Field label="What has to be changed"><textarea class="input" name="note" rows="4" required maxlength="300" /></Field>
              <Message tone="danger">{error()}</Message>
              <button class="btn btn-primary" disabled={busy()}>Send back</button>
            </form>
          </Drawer>
        </div>
        <Register run={r()} slips={data.latest.payslips} />
      </Show>
    </Show>
  )
}
