import { ExternalLink } from 'lucide-solid'
import { createResource, createSignal, For, Show } from 'solid-js'
import { createAction, Field, Message, peso, toCentavos, when } from '../../components/ui'
import { api } from '../../lib/api'
import { amountError, METHODS, paidFor, paymentTotal } from '../../lib/billing'
import { docRef } from '../../lib/documents'

/** The Cashier checks an uploaded receipt against the school's account, then posts or rejects it. */
export default function PaymentReview(props) {
  const p = props.payment
  const { busy, error, run } = createAction()
  // A payment for several requests: list them, since one receipt covers all.
  const [whole] = createResource(() => p.batch_size > 1 && p.id, (id) => api(`/payments/${id}`))
  const file = `/api/payments/${p.id}/file`
  // School fees can be posted for what was actually received; document fees are fixed.
  const adjustable = !!p.enrollment_id && p.batch_size <= 1
  const [received, setReceived] = createSignal((p.amount_centavos / 100).toFixed(2))
  const changed = () => adjustable && toCentavos(received()) !== p.amount_centavos
  function post() {
    const problem = adjustable ? amountError(received()) : ''
    if (problem) return run(() => Promise.reject(new Error(problem)))
    const body = adjustable ? { amount_centavos: toCentavos(received()) } : {}
    run(() => api(`/payments/${p.id}/post`, { method: 'POST', body })).then((ok) => ok && props.onDone())
  }
  function reject(e) {
    e.preventDefault()
    const reason = new FormData(e.currentTarget).get('reason')
    run(() => api(`/payments/${p.id}/reject`, { method: 'POST', body: { reason } })).then((ok) => ok && props.onDone())
  }
  return (
    <div class="space-y-4">
      <dl class="divide-y divide-line rounded-md border border-line text-sm">
        {[
          ['Student', `${p.student_name}${p.student_number ? ` (${p.student_number})` : ''}`],
          ['For', paidFor(p)],
          ['Method', METHODS[p.method]],
          [p.method === 'onsite' ? 'Says paid' : 'Amount', <span class="font-semibold tabular-nums">{peso(paymentTotal(p))}</span>],
          [p.method === 'onsite' ? 'Note' : 'Reference', p.reference ? <span class="font-mono">{p.reference}</span> : <span class="text-muted">None</span>],
          ['Sent', `${when(p.submitted_at)} by ${p.submitted_by ?? 'unknown'}`],
        ].map(([label, value]) => (
          <div class="grid grid-cols-[6rem_1fr] gap-3 px-3 py-2">
            <dt class="text-muted">{label}</dt>
            <dd class="break-words">{value}</dd>
          </div>
        ))}
      </dl>
      <Show when={whole.latest?.batch?.length}>
        <div>
          <p class="mb-1 text-sm font-medium">One payment for {whole.latest.batch.length} requests</p>
          <ul class="divide-y divide-line rounded-md border border-line text-sm">
            <For each={whole.latest.batch}>
              {(b) => (
                <li class="flex justify-between gap-3 px-3 py-2">
                  <span>{b.document}<span class="block text-xs text-muted"><span class="font-mono">{docRef(b.document_request_id)}</span>, {b.student_name}</span></span>
                  <span class="tabular-nums">{peso(b.amount_centavos)}</span>
                </li>
              )}
            </For>
          </ul>
          <p class="mt-1 text-sm text-muted">Posting or rejecting acts on all of them.</p>
        </div>
      </Show>
      <Show when={p.has_file}>
        <div>
          <img src={file} alt={`Receipt for reference ${p.reference}`} class="max-h-96 w-full rounded-md border border-line object-contain" onError={(e) => e.currentTarget.remove()} />
          <a href={file} target="_blank" rel="noopener" class="btn mt-2"><ExternalLink size={16} /> Open receipt</a>
        </div>
      </Show>
      <p class="text-sm text-muted">
        {p.method === 'onsite'
          ? "The family says this was paid in cash at the window. Check it against the cash received or the window's records."
          : "Check that the amount and reference number appear in the school's account before posting."}
      </p>
      <Show when={adjustable}>
        <Field label="Amount received (PHP)" hint="If more or less was received, enter what was received. That is what is deducted, and the family is told.">
          <input class="input tabular-nums" inputmode="decimal" value={received()} onInput={(e) => setReceived(e.currentTarget.value)} />
        </Field>
      </Show>
      <Message tone="danger">{error()}</Message>
      <button class="btn btn-primary w-full" disabled={busy()} onClick={post}>
        {changed() && !amountError(received()) ? `Post ${peso(toCentavos(received()))} and issue receipt` : 'Post payment and issue receipt'}
      </button>
      <form class="space-y-3 border-t border-line pt-4" onSubmit={reject}>
        <Field label="Reason for rejecting" hint="Sent to the family.">
          <textarea class="input min-h-20" name="reason" required minlength="5" maxlength="300" />
        </Field>
        <button class="btn btn-danger" disabled={busy()}>Reject payment</button>
      </form>
    </div>
  )
}
