import { A, useParams } from '@solidjs/router'
import { ChevronLeft, Printer } from 'lucide-solid'
import { createResource, createSignal, For, Show } from 'solid-js'
import School from '../../components/School'
import { createAction, Drawer, Field, Message, peso, toCentavos } from '../../components/ui'
import { api } from '../../lib/api'
import { period, total } from '../../lib/payroll'
import { can, school } from '../../lib/session'
import Loading from '../../components/Loading'

function AdjustForm(props) {
  const { busy, error, run } = createAction()
  const [type, setType] = createSignal('taxable')
  function submit(e) {
    e.preventDefault()
    const f = new FormData(e.currentTarget)
    const amount_centavos = toCentavos(f.get('amount'))
    run(async () => {
      if (!(amount_centavos > 0)) throw new Error('Enter a valid amount, for example 1,500.00')
      await api(`/payroll/payslips/${props.id}/adjustments`, { method: 'POST', body: { earning: type() !== 'less', label: f.get('label'), amount_centavos, taxable: type() === 'taxable', bonus: type() === 'bonus' } })
    }).then((ok) => ok && props.onDone())
  }
  return (
    <form class="space-y-4" onSubmit={submit}>
      <Field label="Type">
        <select class="input" onChange={(e) => setType(e.currentTarget.value)}>
          <option value="taxable">Add to the pay, taxable</option>
          <option value="bonus">Add a bonus or other benefit</option>
          <option value="free">Add to the pay, not taxable</option>
          <option value="less">Deduct from the pay</option>
        </select>
      </Field>
      <Show when={type() === 'bonus'}><p class="text-sm text-muted">Tax-free while the year's 13th month pay and other benefits stay within the limit.</p></Show>
      <Field label="What it is for" hint="The employee sees this on the payslip."><input class="input" name="label" required minlength="3" maxlength="80" placeholder="Honorarium, correction for October" /></Field>
      <Field label="Amount"><input class="input tabular-nums" name="amount" required inputmode="decimal" placeholder="0.00" /></Field>
      <Message tone="danger">{error()}</Message>
      <button class="btn btn-primary" disabled={busy()}>Add to payslip</button>
    </form>
  )
}

/** A payslip to read or print. HR also adds adjustments here while the payroll is a draft. */
export default function Payslip() {
  const params = useParams()
  const [slip, { refetch }] = createResource(() => params.id, (id) => api(`/payslips/${id}`))
  const [adding, setAdding] = createSignal(false)
  const { busy, error, run } = createAction()
  const s = () => slip.latest
  const editable = () => can('hr.manage') && s().status === 'draft'
  const lines = (kinds) => s().lines.filter((l) => kinds.includes(l.kind))
  const remove = (l) => confirm(`Remove ${l.label}?`) && run(() => api(`/payroll/adjustments/${l.id}`, { method: 'DELETE' })).then(refetch)
  const Section = (props) => (
    <section class="mb-5">
      <h2 class="border-b border-line pb-1 text-sm font-semibold">{props.title}</h2>
      <For each={props.lines}>
        {(l) => (
          <div class="flex items-baseline justify-between gap-3 border-b border-line py-1.5 text-sm">
            <span>{l.label}<Show when={l.detail}><span class="text-muted">, {l.detail}</span></Show>
              <Show when={l.manual && editable()}><button class="ml-2 min-h-11 text-danger underline md:min-h-0 print:hidden" disabled={busy()} onClick={() => remove(l)}>Remove</button></Show>
            </span>
            <span class="whitespace-nowrap tabular-nums">{l.kind === 'time' ? `-${peso(l.amount_centavos)}` : peso(l.amount_centavos)}</span>
          </div>
        )}
      </For>
      <Show when={props.total != null}><div class="flex justify-between py-1.5 text-sm font-semibold"><span>{props.totalLabel}</span><span class="tabular-nums">{peso(props.total)}</span></div></Show>
    </section>
  )
  return (
    <Show when={!slip.error} fallback={<p class="panel p-4 text-danger" role="alert">{slip.error.message}</p>}>
      <Show when={s()} fallback={<Loading />}>
        <div class="mb-3 flex flex-wrap items-center justify-between gap-3 print:hidden">
          <A href={can('hr.manage') ? `/payroll/${s().run_id}` : '/my/payslips'} class="inline-flex min-h-11 items-center gap-1 text-sm text-muted md:min-h-0"><ChevronLeft size={16} /> {can('hr.manage') ? 'Payroll' : 'My payslips'}</A>
          <div class="flex gap-2">
            <Show when={editable()}><button class="btn" onClick={() => setAdding(true)}>Add adjustment</button></Show>
            <button class="btn" onClick={() => window.print()}><Printer size={16} /> Print or save as PDF</button>
          </div>
        </div>
        <div class="mx-auto mb-3 max-w-xl space-y-2 print:hidden">
          <Message tone="danger">{error()}</Message>
          <Show when={can('hr.manage') && (s().problem || s().note)}>
            <Message>{[s().problem, s().note].filter(Boolean).join('. ')}. <A class="underline" href={`/hr/attendance/${s().employee_id}?from=${s().starts_on}`}>Open time record</A></Message>
          </Show>
        </div>
        <article class="panel mx-auto max-w-xl p-6 max-sm:p-4 print:border-0 print:p-0">
          <header class="mb-5 flex flex-wrap items-start justify-between gap-4 border-b border-line pb-4">
            <div><School /><Show when={school().address}><p class="mt-1 text-sm text-muted">{school().address}</p></Show></div>
            <div class="text-sm sm:text-right print:text-right"><p class="font-semibold">Payslip</p><p class="text-muted">{period(s())}</p><Show when={s().status !== 'released'}><p class="text-muted">Not released yet</p></Show></div>
          </header>
          <dl class="mb-5 grid grid-cols-[7rem_1fr] gap-x-3 gap-y-1 text-sm">
            <For each={[['Employee', s().full_name], ['Employee no.', s().employee_number], ['Position', `${s().position}, ${s().department}`], ['Rate', `${peso(s().rate_centavos)} ${s().pay_basis === 'monthly' ? 'a month' : 'an hour'}`]]}>
              {([label, value]) => <><dt class="text-muted">{label}</dt><dd>{value}</dd></>}
            </For>
          </dl>
          <Section title="Earnings" lines={lines(['earning', 'time'])} total={s().gross_centavos} totalLabel="Gross pay" />
          <Section title="Deductions" lines={lines(['deduction'])} total={s().deductions_centavos} totalLabel="Total deductions" />
          <div class="mb-6 flex items-baseline justify-between border-y border-ink py-3"><span class="font-semibold">Net pay</span><span class="text-2xl font-semibold tabular-nums">{peso(s().net_centavos)}</span></div>
          <Show when={total(s(), 'employer')}><Section title="Paid by the school, not deducted" lines={lines(['employer'])} /></Show>
        </article>
        <Drawer open={adding()} onClose={() => setAdding(false)} title="Add adjustment">
          <AdjustForm id={params.id} onDone={() => { setAdding(false); refetch() }} />
        </Drawer>
      </Show>
    </Show>
  )
}
