import { A, useParams } from '@solidjs/router'
import { ChevronLeft, Printer } from 'lucide-solid'
import { createResource, createSignal, For, Match, Show, Switch } from 'solid-js'
import { Badge, createAction, Drawer, Field, formatDate, Message, PageHeader, peso, when } from '../../components/ui'
import { api } from '../../lib/api'
import { METHODS, orNumber, PAYMENT_STATUSES, paymentTone } from '../../lib/billing'
import { docRef, feeText, nextStep, REQUEST_STATUSES, requestTone } from '../../lib/documents'
import { can } from '../../lib/session'
import PayForm from '../billing/PayForm'
import PaymentReview from '../billing/PaymentReview'
import Loading from '../../components/Loading'

const ADVANCE = {
  verified: ['processing', 'Start processing'],
  processing: ['ready', 'Mark ready for release'],
  ready: ['released', 'Release document'],
}

/** Registrar: a graduate's request has to point at a student record before it goes on. */
function MatchForm(props) {
  const r = props.request
  const { busy, error, run } = createAction()
  function submit(e) {
    e.preventDefault()
    const student_id = Number(new FormData(e.currentTarget).get('student'))
    run(() => api(`/document-requests/${r.id}/approve`, { method: 'POST', body: { student_id } })).then((ok) => ok && props.onDone())
  }
  return (
    <section class="panel mb-4 p-4">
      <h2 class="mb-1 font-semibold">Match to a student record</h2>
      <Show
        when={r.candidates.length}
        fallback={<p class="text-sm text-muted">No student has this number, LRN or birthdate. Reject the request and say what to correct.</p>}
      >
        <p class="mb-3 text-sm text-muted">These records have the same student number, LRN or birthdate. Check the name before verifying.</p>
        <form class="space-y-3" onSubmit={submit}>
          <Message tone="danger">{error()}</Message>
          <For each={r.candidates}>
            {(c) => (
              <label class="flex min-h-11 items-center gap-3 rounded-md border border-line px-3 py-2 text-sm">
                <input type="radio" name="student" value={c.id} required class="accent-[var(--color-accent)]" />
                <span>
                  <span class="block font-medium">{c.name}</span>
                  <span class="text-muted">
                    <span class="font-mono">{c.student_number}</span>, born {formatDate(c.birthdate)}
                    {c.last_enrolled ? `, ${c.last_enrolled}` : ''}
                  </span>
                </span>
              </label>
            )}
          </For>
          <button class="btn btn-primary" disabled={busy()}>Verify request</button>
        </form>
      </Show>
    </section>
  )
}

function RejectForm(props) {
  const { busy, error, run } = createAction()
  function submit(e) {
    e.preventDefault()
    const reason = new FormData(e.currentTarget).get('reason')
    run(() => api(`/document-requests/${props.id}/reject`, { method: 'POST', body: { reason } })).then((ok) => ok && props.onDone())
  }
  return (
    <form class="space-y-4" onSubmit={submit}>
      <Message tone="danger">{error()}</Message>
      <Field label="Reason for rejecting" hint="Sent to the requester.">
        <textarea class="input min-h-20" name="reason" required minlength="5" maxlength="300" />
      </Field>
      <button class="btn btn-danger" disabled={busy()}>Reject request</button>
    </form>
  )
}

/** Cashier: the fee paid in cash, always in full, with any other unpaid requests of the student ticked. */
function CashForm(props) {
  const { busy, error, run } = createAction()
  const [with_, setWith] = createSignal([])
  const others = () => props.request.payable_with ?? []
  const total = () => props.request.fee_centavos + others().filter((o) => with_().includes(o.id)).reduce((n, o) => n + o.fee_centavos, 0)
  const toggle = (id, on) => setWith(on ? [...with_(), id] : with_().filter((w) => w !== id))
  function submit(e) {
    e.preventDefault()
    const reference = new FormData(e.currentTarget).get('reference')
    run(() => api(`/document-requests/${props.request.id}/onsite`, { method: 'POST', body: { reference, with: with_() } })).then((ok) => ok && props.onDone())
  }
  return (
    <form class="space-y-4" onSubmit={submit}>
      <p class="text-sm">{props.request.document}: <span class="tabular-nums">{peso(props.request.fee_centavos)}</span></p>
      <Show when={others().length}>
        <fieldset>
          <legend class="mb-1 text-sm font-medium">Other unpaid requests of {props.request.student_name} (optional)</legend>
          <ul class="divide-y divide-line rounded-md border border-line text-sm">
            <For each={others()}>
              {(o) => (
                <li>
                  <label class="flex min-h-11 items-center gap-3 px-3 py-2">
                    <input type="checkbox" class="size-4 shrink-0 accent-accent" onChange={(e) => toggle(o.id, e.currentTarget.checked)} />
                    <span class="flex-1">{o.document}<span class="block font-mono text-xs text-muted">{docRef(o.id)}</span></span>
                    <span class="tabular-nums">{peso(o.fee_centavos)}</span>
                  </label>
                </li>
              )}
            </For>
          </ul>
          <p class="mt-1 text-sm text-muted">Ticked requests are paid with this one, under one official receipt.</p>
        </fieldset>
      </Show>
      <p class="text-sm">Collect <span class="font-semibold tabular-nums">{peso(total())}</span>. An official receipt is issued at once.</p>
      <Message tone="danger">{error()}</Message>
      <Field label="Note" hint="Optional."><input class="input" name="reference" maxlength="60" /></Field>
      <button class="btn btn-primary" disabled={busy()}>Post payment</button>
    </form>
  )
}

/** One request, for the Registrar, the Cashier, and the family that sent it. */
export default function DocumentRequest() {
  const params = useParams()
  const staff = can('documents.view')
  const manage = can('documents.manage')
  const cashier = can('billing.manage')
  const [res, { refetch }] = createResource(() => params.id, (id) => api(`/document-requests/${id}`))
  const [drawer, setDrawer] = createSignal(null) // 'pay' | 'cash' | 'reject' | payment
  const { busy, error, run } = createAction()
  const r = () => res.latest
  const is = (...statuses) => statuses.includes(r().status)
  const done = () => { refetch(); setDrawer(null) }
  const post = (path, body) => run(() => api(`/document-requests/${r().id}/${path}`, { method: 'POST', body })).then((ok) => ok && refetch())
  const unpaidRelease = () => r().status === 'ready' && !r().paid

  return (
    <>
      <A href={staff ? '/document-requests' : '/my/documents'} class="mb-2 inline-flex min-h-11 items-center gap-1 text-sm text-muted md:min-h-0">
        <ChevronLeft size={16} /> {staff ? 'Document requests' : 'Documents'}
      </A>
      <Show when={!res.error} fallback={<p class="panel p-4 text-danger" role="alert">{res.error.message}</p>}>
        <Show when={r()} fallback={<Loading />}>
          <PageHeader title={r().document}>
            <Show when={manage && is('requested', 'for_payment', 'verified') && !r().payments.some((p) => p.status !== 'rejected')}>
              <button class="btn btn-danger" onClick={() => setDrawer('reject')}>Reject</button>
            </Show>
            <Show when={manage && is('requested') && r().portal}>
              <button class="btn btn-primary" disabled={busy()} onClick={() => post('approve', {})}>Approve</button>
            </Show>
            <Show when={manage && r().student_id && is('verified', 'processing', 'ready', 'released')}>
              <A class="btn" href={`/records/${r().student_id}/${r().document_key}?request=${r().id}`}><Printer size={16} /> Print document</A>
            </Show>
            <Show when={cashier && !r().paid && is('for_payment', 'verified', 'processing', 'ready')}>
              <button class="btn" onClick={() => setDrawer('cash')}>Record cash payment</button>
            </Show>
            <Show when={manage && ADVANCE[r().status]}>
              <button class="btn btn-primary" disabled={busy() || unpaidRelease()} onClick={() => post('status', { status: ADVANCE[r().status][0] })}>
                {ADVANCE[r().status][1]}
              </button>
            </Show>
            <Show when={!staff && is('for_payment') && !r().payment_pending}>
              <button class="btn btn-primary" onClick={() => setDrawer('pay')}>Pay</button>
            </Show>
          </PageHeader>
          <div class="mb-4 flex flex-wrap items-center gap-2 text-sm text-muted">
            <Badge tone={requestTone(r().status)}>{REQUEST_STATUSES[r().status]}</Badge>
            <span class="font-mono">{docRef(r().id)}</span>
            <span>{staff && unpaidRelease() ? `The fee of ${peso(r().fee_centavos)} must be paid at the Cashier before release.` : nextStep(r())}</span>
          </div>
          <div class="mb-4 empty:hidden"><Message tone="danger">{error()}</Message></div>

          <Show when={manage && is('requested') && !r().portal}>
            <MatchForm request={r()} onDone={done} />
          </Show>

          <dl class="panel divide-y divide-line text-sm">
            <For
              each={[
                ['Student', r().student_name && `${r().student_name}, ${r().student_number}`],
                ['Requested by', `${r().requester}${r().portal ? '' : ' (graduate, public form)'}`],
                ['Number given', r().graduate_number],
                ['Birthdate', r().graduate_birthdate && formatDate(r().graduate_birthdate)],
                ['Email', staff && r().contact_email],
                ['Mobile', r().graduate_phone],
                ['Purpose', r().purpose],
                ['Fee', r().fee_centavos ? `${peso(r().fee_centavos)}, ${r().paid ? 'paid' : 'unpaid'}` : feeText(0)],
                ['Requested', when(r().requested_at)],
                ['Expected', r().ready_on && formatDate(r().ready_on)],
                ['Released', r().released_at && `${when(r().released_at)} by ${r().released_by}`],
              ].filter(([, value]) => value)}
            >
              {([label, value]) => (
                <div class="grid grid-cols-[7rem_1fr] gap-3 px-4 py-2">
                  <dt class="text-muted">{label}</dt>
                  <dd class="break-words">{value}</dd>
                </div>
              )}
            </For>
          </dl>

          <Show when={r().payments.length}>
            <h2 class="mt-6 mb-2 font-semibold">Payments</h2>
            <ul class="panel divide-y divide-line text-sm">
              <For each={r().payments}>
                {(p) => (
                  <li class="flex flex-wrap items-center justify-between gap-3 px-4 py-3">
                    <span>
                      <span class="block font-medium tabular-nums">{peso(p.amount_centavos)}</span>
                      <span class="text-muted">
                        {METHODS[p.method]}, {when(p.submitted_at)}{p.reference ? `, ref. ${p.reference}` : ''}
                        {p.receipt_number ? `, OR ${orNumber(p.receipt_number)}` : ''}
                      </span>
                      <Show when={p.batch_size > 1}><span class="block text-muted">Paid together with {p.batch_size - 1} other {p.batch_size > 2 ? 'requests' : 'request'}, {peso(p.batch_total_centavos)} in all</span></Show>
                      <Show when={p.rejection_reason}><span class="block text-danger">{p.rejection_reason}</span></Show>
                    </span>
                    <span class="flex items-center gap-2">
                      <Badge tone={paymentTone(p.status)}>{PAYMENT_STATUSES[p.status]}</Badge>
                      {/* The Registrar sees that it is paid, but receipts belong to billing and the family. */}
                      <Show when={p.status === 'posted' && (!staff || can('billing.view'))}>
                        <A href={`/receipts/${p.id}`} class="btn">Receipt</A>
                      </Show>
                      <Show when={p.status === 'pending' && cashier}>
                        <button class="btn" onClick={() => setDrawer(p)}>Review</button>
                      </Show>
                    </span>
                  </li>
                )}
              </For>
            </ul>
          </Show>

          <Drawer
            open={!!drawer()}
            onClose={() => setDrawer(null)}
            title={{ pay: 'Pay', cash: 'Record cash payment', reject: 'Reject request' }[drawer()] ?? 'Review payment'}
          >
            <Switch>
              <Match when={drawer() === 'pay'}>
                <PayForm
                  url={`/document-requests/${r().id}/payments`}
                  due={r().fee_centavos}
                  fixed
                  intro={<>Fee: <span class="font-semibold tabular-nums">{peso(r().fee_centavos)}</span> for {r().document}. Pay the exact amount.</>}
                  slip={
                    <>
                      <p class="mt-2 font-mono">{docRef(r().id)}</p>
                      <p>{r().document}, {r().student_name}</p>
                      <p>Amount due: <span class="font-semibold tabular-nums">{peso(r().fee_centavos)}</span></p>
                    </>
                  }
                  onDone={refetch}
                />
              </Match>
              <Match when={drawer() === 'cash'}><CashForm request={r()} onDone={done} /></Match>
              <Match when={drawer() === 'reject'}><RejectForm id={r().id} onDone={done} /></Match>
              <Match when={drawer() && typeof drawer() === 'object'}><PaymentReview payment={drawer()} onDone={done} /></Match>
            </Switch>
          </Drawer>
        </Show>
      </Show>
    </>
  )
}
