import { A, useParams } from '@solidjs/router'
import { ChevronLeft, Printer } from 'lucide-solid'
import { createResource, For, Show } from 'solid-js'
import School from '../../components/School'
import { peso, when } from '../../components/ui'
import { api } from '../../lib/api'
import { accountPath, METHODS, orNumber, paidFor, paymentTotal, soa } from '../../lib/billing'
import { docRef } from '../../lib/documents'
import { school } from '../../lib/session'
import Loading from '../../components/Loading'

/** A printable official receipt. "Save as PDF" in the print dialog makes the PDF copy. */
export default function Receipt() {
  const params = useParams()
  const [p] = createResource(() => params.id, (id) => api(`/payments/${id}`))
  const [r] = createResource(() => api('/billing/payment-details'))
  return (
    <Show when={!p.error} fallback={<p class="panel p-4 text-danger" role="alert">{p.error.message}</p>}>
      <Show when={p.latest} fallback={<Loading />}>
        <div class="mb-3 flex items-center justify-between gap-3 print:hidden">
          <A href={accountPath(p.latest)} class="inline-flex min-h-11 items-center gap-1 text-sm text-muted md:min-h-0">
            <ChevronLeft size={16} /> {p.latest.document ? 'Document request' : 'Statement of account'}
          </A>
          <button class="btn" onClick={() => window.print()} disabled={!p.latest.receipt_number}><Printer size={16} /> Print or save as PDF</button>
        </div>
        <Show when={p.latest.receipt_number} fallback={<p class="panel p-4">This payment has no official receipt because it is not posted.</p>}>
          <article class="panel mx-auto max-w-xl p-6 print:border-0 print:p-0">
            <header class="mb-6 flex flex-wrap items-start justify-between gap-4 border-b border-line pb-4">
              <div>
                <School />
                <Show when={r.latest?.receipt_header} fallback={<Show when={school().address}><p class="mt-1 text-sm text-muted">{school().address}</p></Show>}>
                  <p class="mt-1 text-sm whitespace-pre-line text-muted">{r.latest.receipt_header}</p>
                </Show>
                <Show when={r.latest?.receipt_tin}><p class="text-sm text-muted">TIN {r.latest.receipt_tin}</p></Show>
              </div>
              <div class="text-right">
                <p class="text-sm font-semibold tracking-wide uppercase">{r.latest?.receipt_title ?? 'Official receipt'}</p>
                <p class="font-mono text-lg tabular-nums">No. {orNumber(p.latest.receipt_number)}</p>
                <p class="text-sm text-muted">{when(p.latest.decided_at)}</p>
              </div>
            </header>
            <dl class="space-y-2 text-sm">
              <For
                each={[
                  ['Received for', p.latest.batch.length ? [...new Set(p.latest.batch.map((b) => b.student_name))].join(', ') : `${p.latest.student_name}${p.latest.student_number ? `, ${p.latest.student_number}` : ''}`],
                  ...(p.latest.batch.length
                    ? []
                    : [
                        ['Account', p.latest.document ? docRef(p.latest.document_request_id) : `${soa(p.latest.enrollment_id)}, ${p.latest.grade_level}, ${p.latest.school_year}`],
                        ['Payment for', paidFor(p.latest)],
                      ]),
                  ['Method', METHODS[p.latest.method]],
                  ['Reference', p.latest.reference || 'None'],
                ]}
              >
                {([label, value]) => (
                  <div class="grid grid-cols-[8rem_1fr] gap-3">
                    <dt class="text-muted">{label}</dt>
                    <dd>{value}</dd>
                  </div>
                )}
              </For>
            </dl>
            <Show when={p.latest.batch.length}>
              <table class="mt-4 w-full text-sm">
                <thead><tr class="border-b border-line text-left text-muted"><th class="py-1 font-normal">Payment for</th><th class="py-1 text-right font-normal">Amount</th></tr></thead>
                <tbody>
                  <For each={p.latest.batch}>
                    {(b) => (
                      <tr class="border-b border-line">
                        <td class="py-1.5">{b.document}<span class="block text-xs text-muted"><span class="font-mono">{docRef(b.document_request_id)}</span>, {b.student_name}</span></td>
                        <td class="py-1.5 text-right tabular-nums">{peso(b.amount_centavos)}</td>
                      </tr>
                    )}
                  </For>
                </tbody>
              </table>
            </Show>
            <div class="mt-6 flex items-baseline justify-between border-t border-line pt-4">
              <span class="text-sm text-muted">Amount received</span>
              <span class="text-2xl font-semibold tabular-nums">{peso(paymentTotal(p.latest))}</span>
            </div>
            <p class="mt-8 text-sm">Received by {p.latest.decided_by}, Cashier</p>
            <Show when={r.latest?.receipt_footer}><p class="mt-6 border-t border-line pt-3 text-xs whitespace-pre-line text-muted">{r.latest.receipt_footer}</p></Show>
          </article>
        </Show>
      </Show>
    </Show>
  )
}
