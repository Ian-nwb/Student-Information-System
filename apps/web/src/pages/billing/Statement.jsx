import { A, useParams } from '@solidjs/router'
import { ChevronLeft, Printer } from 'lucide-solid'
import { createResource, createSignal, For, Match, Show, Switch } from 'solid-js'
import { Badge, createAction, DataTable, Drawer, Field, formatDate, Message, PageHeader, peso, toCentavos, when } from '../../components/ui'
import { api } from '../../lib/api'
import { dueNow, METHODS, PAYMENT_STATUSES, paymentTone, soa } from '../../lib/billing'
import { STATUSES, statusTone } from '../../lib/enrollment'
import { can, school } from '../../lib/session'
import PaymentReview from './PaymentReview'

const MAX_BYTES = 10 * 1024 * 1024

function amountError(text) {
  const c = toCentavos(text)
  return Number.isNaN(c) || c <= 0 ? 'Enter the amount as a number, for example 5000 or 2500.50' : ''
}

/** Family: how to pay, and the form to send proof of a QR or bank payment. */
function PayForm(props) {
  const s = props.statement
  const [details] = createResource(() => api('/billing/payment-details'))
  const [method, setMethod] = createSignal('qr')
  const { busy, error, run } = createAction()
  const [sent, setSent] = createSignal(false)
  const owed = () => dueNow(s.installments)

  function submit(e) {
    e.preventDefault()
    const form = new FormData(e.currentTarget)
    const problem = amountError(form.get('amount'))
    const file = form.get('file')
    if (problem) return run(() => Promise.reject(new Error(problem)))
    if (file.size > MAX_BYTES) return run(() => Promise.reject(new Error('Files must be 10 MB or smaller')))
    form.set('amount_centavos', toCentavos(form.get('amount')))
    form.delete('amount')
    form.set('method', method())
    run(() => api(`/statements/${s.enrollment_id}/payments`, { method: 'POST', form })).then((ok) => ok && (setSent(true), props.onDone()))
  }

  return (
    <Show when={!sent()} fallback={<Message tone="ok">Sent. The Cashier will verify it, usually within one school day, and you will be notified.</Message>}>
      <div class="space-y-4">
        <Show when={owed()}>
          <p class="text-sm">
            Due now: <span class="font-semibold tabular-nums">{peso(owed().owed)}</span> for {owed().label.toLowerCase()}
            {owed().due_on ? `, due ${formatDate(owed().due_on)}` : ''}. You can pay more or less than this.
          </p>
        </Show>
        <fieldset>
          <legend class="mb-1 text-sm font-medium">How are you paying?</legend>
          <div class="grid gap-2">
            <For each={Object.entries(METHODS)}>
              {([value, label]) => (
                <label class="flex min-h-11 items-center gap-3 rounded-md border border-line px-3 text-sm">
                  <input type="radio" name="pick" value={value} checked={method() === value} onChange={() => setMethod(value)} class="accent-[var(--color-accent)]" />
                  {label}
                </label>
              )}
            </For>
          </div>
        </fieldset>

        <Show when={details.latest}>
          <Switch>
            <Match when={method() === 'qr'}>
              <Show when={details.latest.has_qr} fallback={<p class="text-sm text-muted">The school has not set up QR payments yet. Use bank transfer or pay at the Cashier.</p>}>
                <img src="/api/billing/qr" alt="School payment QR code" class="mx-auto w-56 rounded-md border border-line" />
                <p class="text-center text-sm text-muted">Scan with GCash, Maya or your bank app.</p>
              </Show>
            </Match>
            <Match when={method() === 'bank'}>
              <Show when={details.latest.bank_account_number} fallback={<p class="text-sm text-muted">The school has not set up bank transfers yet. Use QR or pay at the Cashier.</p>}>
                <dl class="divide-y divide-line rounded-md border border-line text-sm">
                  <For each={[['Bank', details.latest.bank_name], ['Account name', details.latest.bank_account_name], ['Account number', details.latest.bank_account_number]]}>
                    {([label, value]) => (
                      <div class="grid grid-cols-[8rem_1fr] gap-3 px-3 py-2"><dt class="text-muted">{label}</dt><dd class="font-mono">{value}</dd></div>
                    )}
                  </For>
                </dl>
              </Show>
            </Match>
            <Match when={method() === 'onsite'}>
              <div class="rounded-md border border-line p-3 text-sm">
                <p class="mb-2 font-medium">Payment slip</p>
                <p>Show this screen at the Cashier's window of {school().school_name}.</p>
                <p class="mt-2 font-mono">{soa(s.enrollment_id)}</p>
                <p>{s.student_name}, {s.grade_level}</p>
                <Show when={owed()}><p>Amount due now: <span class="font-semibold tabular-nums">{peso(owed().owed)}</span></p></Show>
              </div>
            </Match>
          </Switch>
        </Show>

        <Show when={method() !== 'onsite'}>
          <form class="space-y-4 border-t border-line pt-4" onSubmit={submit}>
            <p class="text-sm font-medium">After paying, send the receipt</p>
            <Message tone="danger">{error()}</Message>
            <Field label="Amount paid (PHP)">
              <input class="input tabular-nums" name="amount" inputmode="decimal" required value={owed() ? (owed().owed / 100).toFixed(2) : ''} />
            </Field>
            <Field label="Reference number" hint="From the app or deposit slip.">
              <input class="input font-mono" name="reference" required minlength="4" maxlength="60" autocapitalize="characters" />
            </Field>
            <Field label="Receipt" hint="Screenshot or photo, PDF, JPG or PNG, up to 10 MB.">
              <input class="input" name="file" type="file" accept="application/pdf,image/jpeg,image/png" required />
            </Field>
            <button class="btn btn-primary w-full" disabled={busy()}>{busy() ? 'Sending' : 'Send for verification'}</button>
          </form>
        </Show>
      </div>
    </Show>
  )
}

/** Cashier: cash received at the window. */
function OnsiteForm(props) {
  const { busy, error, run } = createAction()
  const [done, setDone] = createSignal(null)
  function submit(e) {
    e.preventDefault()
    const f = Object.fromEntries(new FormData(e.currentTarget))
    const problem = amountError(f.amount)
    if (problem) return run(() => Promise.reject(new Error(problem)))
    run(async () => setDone(await api(`/statements/${props.id}/onsite`, { method: 'POST', body: { amount_centavos: toCentavos(f.amount), reference: f.reference } }))).then(
      (ok) => ok && props.onDone(),
    )
  }
  return (
    <Show
      when={!done()}
      fallback={
        <div class="space-y-3">
          <Message tone="ok">Posted. Official receipt no. {String(done().receipt_number).padStart(6, '0')}.</Message>
          <A href={`/receipts/${done().id}`} class="btn btn-primary"><Printer size={16} /> Print receipt</A>
        </div>
      }
    >
      <form class="space-y-4" onSubmit={submit}>
        <Message tone="danger">{error()}</Message>
        <Field label="Amount received (PHP)">
          <input class="input tabular-nums" name="amount" inputmode="decimal" required />
        </Field>
        <Field label="Note" hint="Optional, for example check number.">
          <input class="input" name="reference" maxlength="60" />
        </Field>
        <button class="btn btn-primary" disabled={busy()}>Post payment</button>
      </form>
    </Show>
  )
}

/** Admin: a scholarship or discount, as an amount or a percentage of one fee. */
function DiscountForm(props) {
  const { busy, error, run } = createAction()
  const [mode, setMode] = createSignal('percent')
  const [percent, setPercent] = createSignal('')
  const [fee, setFee] = createSignal(0)
  const fromPercent = () => {
    const p = Number(percent())
    return p > 0 && p <= 100 ? Math.round((props.fees[fee()]?.amount_centavos ?? 0) * p / 100) : NaN
  }
  function submit(e) {
    e.preventDefault()
    const f = Object.fromEntries(new FormData(e.currentTarget))
    const amount = mode() === 'percent' ? fromPercent() : toCentavos(f.amount)
    if (Number.isNaN(amount) || amount <= 0) return run(() => Promise.reject(new Error(mode() === 'percent' ? 'Enter a percentage from 1 to 100' : 'Enter the amount as a number')))
    const name = mode() === 'percent' ? `${f.name} (${percent()}% of ${props.fees[fee()].name})` : f.name
    run(() => api(`/statements/${props.id}/discounts`, { method: 'POST', body: { name, amount_centavos: amount } })).then((ok) => ok && props.onDone())
  }
  return (
    <form class="space-y-4" onSubmit={submit}>
      <Message tone="danger">{error()}</Message>
      <Field label="Name" hint="For example Academic scholarship, Sibling discount, Employee dependent.">
        <input class="input" name="name" required minlength="2" maxlength="80" />
      </Field>
      <fieldset class="flex gap-4 text-sm">
        <legend class="mb-1 font-medium">Discount by</legend>
        <label class="flex min-h-11 items-center gap-2"><input type="radio" checked={mode() === 'percent'} onChange={() => setMode('percent')} class="accent-[var(--color-accent)]" /> Percentage of a fee</label>
        <label class="flex min-h-11 items-center gap-2"><input type="radio" checked={mode() === 'amount'} onChange={() => setMode('amount')} class="accent-[var(--color-accent)]" /> Fixed amount</label>
      </fieldset>
      <Show
        when={mode() === 'percent'}
        fallback={<Field label="Amount (PHP)"><input class="input tabular-nums" name="amount" inputmode="decimal" required /></Field>}
      >
        <div class="grid grid-cols-[6rem_1fr] gap-3">
          <Field label="Percent"><input class="input tabular-nums" inputmode="decimal" required value={percent()} onInput={(e) => setPercent(e.currentTarget.value)} /></Field>
          <Field label="Of">
            <select class="input" onChange={(e) => setFee(Number(e.currentTarget.value))}>
              <For each={props.fees}>{(f, i) => <option value={i()}>{f.name}, {peso(f.amount_centavos)}</option>}</For>
            </select>
          </Field>
        </div>
        <Show when={!Number.isNaN(fromPercent())}><p class="text-sm">Discount: <span class="font-semibold tabular-nums">{peso(fromPercent())}</span></p></Show>
      </Show>
      <button class="btn btn-primary" disabled={busy()}>Apply discount</button>
    </form>
  )
}

/** Cashier: money returned to the family. */
function RefundForm(props) {
  const { busy, error, run } = createAction()
  function submit(e) {
    e.preventDefault()
    const f = Object.fromEntries(new FormData(e.currentTarget))
    const problem = amountError(f.amount)
    if (problem) return run(() => Promise.reject(new Error(problem)))
    run(() => api(`/statements/${props.id}/refunds`, { method: 'POST', body: { amount_centavos: toCentavos(f.amount), reason: f.reason } })).then((ok) => ok && props.onDone())
  }
  return (
    <form class="space-y-4" onSubmit={submit}>
      <p class="text-sm text-muted">Record money returned to the family. Only what was paid above the amount due can be refunded.</p>
      <Message tone="danger">{error()}</Message>
      <p class="text-sm">Refundable: <span class="font-semibold tabular-nums">{peso(props.credit)}</span></p>
      <Field label="Amount refunded (PHP)"><input class="input tabular-nums" name="amount" inputmode="decimal" required value={(props.credit / 100).toFixed(2)} /></Field>
      <Field label="Reason" hint="For example Withdrawal before classes started, per school refund policy.">
        <textarea class="input min-h-20" name="reason" required minlength="5" maxlength="300" />
      </Field>
      <button class="btn btn-danger" disabled={busy()}>Record refund</button>
    </form>
  )
}

export default function Statement() {
  const params = useParams()
  const staff = can('billing.view')
  const manage = can('billing.manage')
  const discount = can('billing.discount')
  const { error: removeError, run: runRemove } = createAction()
  const removeDiscount = (d) => confirm(`Remove ${d.name}? The balance goes up by ${peso(d.amount_centavos)}.`) && runRemove(() => api(`/discounts/${d.id}`, { method: 'DELETE' })).then((ok) => ok && refetch())
  const [s, { refetch }] = createResource(() => params.id, (id) => api(`/statements/${id}`))
  const [drawer, setDrawer] = createSignal(null) // 'pay' | 'onsite' | payment
  const active = () => ['registered', 'enrolled'].includes(s.latest?.status)
  // A withdrawn student may still owe the withdrawal charge.
  const payable = () => active() || s.latest?.status === 'withdrawn'
  // Paid above what is owed; a dropped registration owes nothing.
  const credit = () => s.latest.paid_centavos - (s.latest.status === 'dropped' ? 0 : s.latest.total_centavos)
  const installmentState = (i) =>
    i.paid_centavos >= i.amount_centavos ? ['Paid', 'ok'] : i.past_due ? ['Past due', 'danger'] : i.paid_centavos ? ['Partly paid'] : ['Unpaid']

  return (
    <>
      <A href={staff ? '/billing/statements' : '/'} class="mb-2 inline-flex min-h-11 items-center gap-1 text-sm text-muted md:min-h-0 print:hidden">
        <ChevronLeft size={16} /> {staff ? 'Statements of account' : 'Home'}
      </A>
      <Show when={!s.error} fallback={<p class="panel p-4 text-danger" role="alert">{s.error.message}</p>}>
        <Show when={s.latest} fallback={<p class="text-muted" role="status">Loading</p>}>
          <PageHeader title={s.latest.student_name}>
            <Show when={payable() && !staff && s.latest.balance_centavos > 0}>
              <button class="btn btn-primary" onClick={() => setDrawer('pay')}>Pay</button>
            </Show>
            <Show when={discount && active()}>
              <button class="btn" onClick={() => setDrawer('discount')}>Add discount</button>
            </Show>
            <Show when={manage && credit() > 0}>
              <button class="btn" onClick={() => setDrawer('refund')}>Record refund</button>
            </Show>
            <Show when={payable() && manage && s.latest.balance_centavos > 0}>
              <button class="btn btn-primary" onClick={() => setDrawer('onsite')}>Record cash payment</button>
            </Show>
          </PageHeader>
          <div class="mb-4 flex flex-wrap items-center gap-2 text-sm text-muted">
            <Badge tone={statusTone(s.latest.status)}>{STATUSES[s.latest.status]}</Badge>
            <span class="font-mono">{soa(s.latest.enrollment_id)}</span>
            <span>
              {s.latest.school_year}, {s.latest.grade_level}{s.latest.strand ? ` ${s.latest.strand}` : ''}{s.latest.section ? `, ${s.latest.section}` : ''}
              {s.latest.student_number ? `, ${s.latest.student_number}` : ''}
            </span>
          </div>

          <dl class="panel mb-4 grid grid-cols-2 divide-line text-sm sm:grid-cols-4 sm:divide-x">
            <For
              each={[
                ['Amount due', s.latest.total_centavos],
                ['Paid', s.latest.paid_centavos],
                s.latest.balance_centavos < 0 ? ['Refund due', -s.latest.balance_centavos] : ['Balance', s.latest.balance_centavos],
                ['Past due', s.latest.past_due_centavos],
              ]}
            >
              {([label, value]) => (
                <div class="px-4 py-3">
                  <dt class="text-muted">{label}</dt>
                  <dd class="text-lg font-semibold tabular-nums" classList={{ 'text-danger': label === 'Past due' && value > 0 }}>{peso(value)}</dd>
                </div>
              )}
            </For>
          </dl>
          <Message tone="danger">{removeError()}</Message>
          <Show when={s.latest.withdrawn_on}>
            <p class="panel mb-4 p-4 text-sm">
              Withdrawn on {formatDate(s.latest.withdrawn_on)}. Reason: {s.latest.withdrawal_reason}
              <Show when={credit() > 0}> A refund of <span class="font-semibold tabular-nums">{peso(credit())}</span> is due.</Show>
            </p>
          </Show>
          <Show when={s.latest.pending_centavos > 0}>
            <p class="mb-4 text-sm text-muted">{peso(s.latest.pending_centavos)} is waiting for the Cashier to verify.</p>
          </Show>

          <h2 class="mb-2 font-semibold">Payment schedule</h2>
          <DataTable
            rows={s.latest.installments}
            columns={[
              { label: 'Installment', cell: (i) => i.label },
              { label: 'Due', cell: (i) => (i.due_on ? formatDate(i.due_on) : <span class="text-muted">Not set</span>) },
              { label: 'Amount', cell: (i) => <span class="tabular-nums">{peso(i.amount_centavos)}</span> },
              { label: 'Paid', cell: (i) => <span class="tabular-nums">{peso(i.paid_centavos)}</span> },
              { label: 'Status', cell: (i) => <Badge tone={installmentState(i)[1]}>{installmentState(i)[0]}</Badge> },
            ]}
            mobile={(i) => (
              <span class="flex items-start justify-between gap-3">
                <span>
                  <span class="block font-medium">{i.label}</span>
                  <span class="text-sm text-muted">{i.due_on ? `Due ${formatDate(i.due_on)}` : 'Due date not set'}, paid {peso(i.paid_centavos)}</span>
                </span>
                <span class="text-right">
                  <span class="block tabular-nums">{peso(i.amount_centavos)}</span>
                  <Badge tone={installmentState(i)[1]}>{installmentState(i)[0]}</Badge>
                </span>
              </span>
            )}
          />

          <h2 class="mt-6 mb-2 font-semibold">Payments</h2>
          <Show when={s.latest.payments.length} fallback={<p class="panel p-4 text-sm text-muted">No payments yet.</p>}>
            <ul class="panel divide-y divide-line text-sm">
              <For each={s.latest.payments}>
                {(p) => (
                  <li class="flex flex-wrap items-center justify-between gap-3 px-4 py-3">
                    <span>
                      <span class="block font-medium tabular-nums">{peso(p.amount_centavos)}</span>
                      <span class="text-muted">
                        {METHODS[p.method]}, {when(p.submitted_at)}{p.reference ? `, ref. ${p.reference}` : ''}
                        {p.receipt_number ? `, OR ${String(p.receipt_number).padStart(6, '0')}` : ''}
                      </span>
                      <Show when={p.rejection_reason}><span class="block text-danger">{p.rejection_reason}</span></Show>
                    </span>
                    <span class="flex items-center gap-2">
                      <Badge tone={paymentTone(p.status)}>{PAYMENT_STATUSES[p.status]}</Badge>
                      <Show when={p.status === 'posted'}>
                        <A href={`/receipts/${p.id}`} class="btn">Receipt</A>
                      </Show>
                      <Show when={p.status === 'pending' && manage}>
                        <button class="btn" onClick={() => setDrawer(p)}>Review</button>
                      </Show>
                    </span>
                  </li>
                )}
              </For>
            </ul>
          </Show>

          <Show when={s.latest.refunds.length}>
            <h2 class="mt-6 mb-2 font-semibold">Refunds</h2>
            <ul class="panel divide-y divide-line text-sm">
              <For each={s.latest.refunds}>
                {(r) => (
                  <li class="px-4 py-3">
                    <span class="block font-medium tabular-nums">{peso(r.amount_centavos)}</span>
                    <span class="text-muted">{when(r.created_at)} by {r.created_by ?? 'unknown'}. {r.reason}</span>
                  </li>
                )}
              </For>
            </ul>
          </Show>

          <h2 class="mt-6 mb-2 font-semibold">Assessed fees</h2>
          <dl class="panel divide-y divide-line text-sm">
            <For each={s.latest.fees}>
              {(f) => (
                <div class="flex justify-between gap-3 px-4 py-2"><dt>{f.name}</dt><dd class="tabular-nums">{peso(f.amount_centavos)}</dd></div>
              )}
            </For>
            <Show when={s.latest.discounts.length}>
              <div class="flex justify-between gap-3 px-4 py-2"><dt>Total fees</dt><dd class="tabular-nums">{peso(s.latest.fees_centavos)}</dd></div>
              <For each={s.latest.discounts}>
                {(d) => (
                  <div class="flex items-center justify-between gap-3 px-4 py-2">
                    <dt>
                      {d.name}
                      <span class="block text-xs text-muted">Granted by {d.granted_by ?? 'unknown'}, {when(d.created_at)}</span>
                    </dt>
                    <dd class="flex items-center gap-2 whitespace-nowrap tabular-nums">
                      -{peso(d.amount_centavos)}
                      <Show when={discount}>
                        <button class="btn btn-danger border-0" aria-label={`Remove ${d.name}`} onClick={() => removeDiscount(d)}>Remove</button>
                      </Show>
                    </dd>
                  </div>
                )}
              </For>
            </Show>
            <div class="flex justify-between gap-3 px-4 py-2 font-semibold"><dt>Amount due</dt><dd class="tabular-nums">{peso(s.latest.total_centavos)}</dd></div>
            <div class="flex justify-between gap-3 px-4 py-2 text-muted">
              <dt>Downpayment{s.latest.enrollment_closes_on ? `, due by ${formatDate(s.latest.enrollment_closes_on)}` : ''}</dt>
              <dd class="tabular-nums">{peso(Math.min(s.latest.downpayment_centavos, s.latest.total_centavos))}</dd>
            </div>
          </dl>

          <Drawer
            open={!!drawer()}
            onClose={() => setDrawer(null)}
            title={{ pay: 'Pay', onsite: 'Record cash payment', discount: 'Add scholarship or discount', refund: 'Record refund' }[drawer()] ?? 'Review payment'}
          >
            <Switch>
              <Match when={drawer() === 'pay'}><PayForm statement={s.latest} onDone={refetch} /></Match>
              <Match when={drawer() === 'onsite'}><OnsiteForm id={s.latest.enrollment_id} onDone={refetch} /></Match>
              <Match when={drawer() === 'discount'}><DiscountForm id={s.latest.enrollment_id} fees={s.latest.fees} onDone={() => { refetch(); setDrawer(null) }} /></Match>
              <Match when={drawer() === 'refund'}><RefundForm id={s.latest.enrollment_id} credit={credit()} onDone={() => { refetch(); setDrawer(null) }} /></Match>
              <Match when={drawer() && typeof drawer() === 'object'}><PaymentReview payment={drawer()} onDone={() => { refetch(); setDrawer(null) }} /></Match>
            </Switch>
          </Drawer>
        </Show>
      </Show>
    </>
  )
}
