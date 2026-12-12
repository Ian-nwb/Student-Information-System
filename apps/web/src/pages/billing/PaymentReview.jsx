import { ExternalLink } from 'lucide-solid'
import { createAction, Field, Message, peso, when } from '../../components/ui'
import { api } from '../../lib/api'
import { METHODS, paidFor } from '../../lib/billing'

/** The Cashier checks an uploaded receipt against the school's account, then posts or rejects it. */
export default function PaymentReview(props) {
  const p = props.payment
  const { busy, error, run } = createAction()
  const file = `/api/payments/${p.id}/file`
  const post = () => run(() => api(`/payments/${p.id}/post`, { method: 'POST' })).then((ok) => ok && props.onDone())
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
          ['Amount', <span class="font-semibold tabular-nums">{peso(p.amount_centavos)}</span>],
          ['Reference', <span class="font-mono">{p.reference}</span>],
          ['Sent', `${when(p.submitted_at)} by ${p.submitted_by ?? 'unknown'}`],
        ].map(([label, value]) => (
          <div class="grid grid-cols-[6rem_1fr] gap-3 px-3 py-2">
            <dt class="text-muted">{label}</dt>
            <dd class="break-words">{value}</dd>
          </div>
        ))}
      </dl>
      <div>
        <img src={file} alt={`Receipt for reference ${p.reference}`} class="max-h-96 w-full rounded-md border border-line object-contain" onError={(e) => e.currentTarget.remove()} />
        <a href={file} target="_blank" rel="noopener" class="btn mt-2"><ExternalLink size={16} /> Open receipt</a>
      </div>
      <p class="text-sm text-muted">Check that the amount and reference number appear in the school's account before posting.</p>
      <Message tone="danger">{error()}</Message>
      <button class="btn btn-primary w-full" disabled={busy()} onClick={post}>Post payment and issue receipt</button>
      <form class="space-y-3 border-t border-line pt-4" onSubmit={reject}>
        <Field label="Reason for rejecting" hint="Sent to the family.">
          <textarea class="input min-h-20" name="reason" required minlength="5" maxlength="300" />
        </Field>
        <button class="btn btn-danger" disabled={busy()}>Reject payment</button>
      </form>
    </div>
  )
}
