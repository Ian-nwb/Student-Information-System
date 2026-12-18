import { A } from '@solidjs/router'
import { createResource, createSignal, For, Show } from 'solid-js'
import { Async, Badge, DataTable, Drawer, PageHeader, Pager, peso, when } from '../../components/ui'
import { api } from '../../lib/api'
import { accountPath, METHODS, paidFor, PAYMENT_STATUSES, paymentTone, paymentTotal } from '../../lib/billing'
import { can } from '../../lib/session'
import PaymentReview from './PaymentReview'

const TABS = [['pending', 'To verify'], ['posted', 'Posted'], ['rejected', 'Rejected'], ['', 'All']]

export default function Payments() {
  const [filter, setFilter] = createSignal({ status: 'pending', sort: '', page: 1 })
  const load = (f) => api(`/billing/payments?status=${f.status}&sort=${f.sort}&page=${f.page}`)
  const [list, { refetch }] = createResource(filter, load)
  const [reviewing, setReviewing] = createSignal(null)
  const manage = can('billing.manage')

  return (
    <>
      <PageHeader title="Payments">
        <Show when={manage}>
          <A href="/billing/statements" class="btn btn-primary">Record cash payment</A>
        </Show>
      </PageHeader>
      <Show when={manage}>
        <p class="mb-3 max-w-2xl text-sm text-muted">
          For cash at the window, open the student's statement and choose Record cash payment. Families who paid but do not see it deducted can tell you here, under To verify.
        </p>
      </Show>
      <div class="mb-3 flex gap-1 overflow-x-auto border-b border-line" role="tablist">
        <For each={TABS}>
          {([value, label]) => (
            <button
              role="tab"
              aria-selected={filter().status === value}
              class="min-h-11 shrink-0 border-b-2 px-3 text-sm md:min-h-9"
              classList={{ 'border-accent font-medium text-accent': filter().status === value, 'border-transparent text-muted': filter().status !== value }}
              onClick={() => setFilter({ status: value, page: 1 })}
            >
              {label}
            </button>
          )}
        </For>
      </div>
      <Async
        resource={list}
        refetch={refetch}
        rows={(l) => l.rows}
        empty={filter().status === 'pending' ? 'Nothing to verify. Uploaded receipts and notices of cash already paid appear here.' : 'No payments here yet.'}
      >
        {(rows) => (
          <>
            <DataTable
              csv="payments"
              load={(page) => load({ ...filter(), page })}
              sort={filter().sort}
              onSort={(sort) => setFilter({ ...filter(), sort, page: 1 })}
              rows={rows()}
              onSelect={manage && filter().status === 'pending' ? setReviewing : undefined}
              selectLabel="Review"
              columns={[
                { label: 'Sent', sort: 'sent', cell: (p) => <span class="tabular-nums">{when(p.submitted_at)}</span> },
                { label: 'Student', sort: 'student', cell: (p) => <><A href={accountPath(p)} class="underline-offset-2 hover:underline">{p.student_name}</A><span class="block text-xs text-muted">{paidFor(p)}</span></> },
                { label: 'Method', sort: 'method', cell: (p) => METHODS[p.method] },
                { label: 'Reference', sort: 'reference', cell: (p) => <span class="font-mono">{p.reference}</span> },
                { label: 'Amount', sort: 'amount', cell: (p) => <span class="tabular-nums">{peso(paymentTotal(p))}</span> },
                { label: 'Status', sort: 'status', cell: (p) => <Badge tone={paymentTone(p.status)}>{PAYMENT_STATUSES[p.status]}</Badge> },
                {
                  label: 'OR no.',
                  sort: 'receipt',
                  cell: (p) => (p.receipt_number ? <A href={`/receipts/${p.id}`} class="font-mono underline-offset-2 hover:underline">{String(p.receipt_number).padStart(6, '0')}</A> : ''),
                },
              ]}
              mobile={(p) => (
                <span class="block">
                  <span class="flex items-start justify-between gap-3">
                    <span class="font-medium">{p.student_name}</span>
                    <span class="tabular-nums">{peso(paymentTotal(p))}</span>
                  </span>
                  <span class="flex items-center justify-between gap-3 text-sm text-muted">
                    <span>{paidFor(p)}, {METHODS[p.method]}, {p.reference || 'no reference'}</span>
                    <Badge tone={paymentTone(p.status)}>{PAYMENT_STATUSES[p.status]}</Badge>
                  </span>
                </span>
              )}
            />
            <Pager total={list.latest.total} size={list.latest.page_size} page={filter().page} onPage={(page) => setFilter({ ...filter(), page })} />
          </>
        )}
      </Async>
      <Drawer open={!!reviewing()} onClose={() => setReviewing(null)} title="Review payment">
        <Show when={reviewing()}>
          <PaymentReview payment={reviewing()} onDone={() => { refetch(); setReviewing(null) }} />
        </Show>
      </Drawer>
    </>
  )
}
