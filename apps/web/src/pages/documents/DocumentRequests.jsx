import { A } from '@solidjs/router'
import { Settings2 } from 'lucide-solid'
import { createResource, createSignal, For, Show } from 'solid-js'
import { Async, Badge, createAction, DataTable, Drawer, Field, formatDate, Message, PageHeader, Pager, toCentavos, when } from '../../components/ui'
import { api } from '../../lib/api'
import { docRef, feeText, REQUEST_STATUSES, requestTone } from '../../lib/documents'
import { can } from '../../lib/session'

function TypeForm(props) {
  const t = props.type
  const { busy, error, run } = createAction()
  const [saved, setSaved] = createSignal(false)
  function submit(e) {
    e.preventDefault()
    setSaved(false)
    const f = Object.fromEntries(new FormData(e.currentTarget))
    const fee = f.fee.trim() === '' ? null : toCentavos(f.fee)
    if (Number.isNaN(fee)) return run(() => Promise.reject(new Error('Enter the fee as a number, for example 150 or 75.50')))
    run(() => api(`/document-types/${t.id}`, { method: 'PUT', body: { fee_centavos: fee, processing_days: Number(f.days) } })).then(setSaved)
  }
  return (
    <form class="space-y-2 py-4" onSubmit={submit}>
      <p class="font-medium">{t.name}</p>
      <Message tone="danger">{error()}</Message>
      <div class="flex items-end gap-3">
        <Field label="Fee (PHP)">
          <input class="input tabular-nums" name="fee" inputmode="decimal" placeholder="Not offered" value={t.fee_centavos == null ? '' : t.fee_centavos / 100} onInput={() => setSaved(false)} />
        </Field>
        <Field label="School days">
          <input class="input tabular-nums" name="days" type="number" min="0" max="60" required value={t.processing_days} onInput={() => setSaved(false)} />
        </Field>
        <button class="btn" disabled={busy()} aria-label={`Save ${t.name}`}>{saved() ? 'Saved' : 'Save'}</button>
      </div>
    </form>
  )
}

function TypesForm() {
  const [types, { refetch }] = createResource(() => api('/document-types'))
  return (
    <>
      <p class="text-sm text-muted">
        Leave the fee blank to stop offering a document, or enter 0 if it is free. Requests already sent keep their fee.
      </p>
      <Async resource={types} refetch={refetch} empty="No documents set up.">
        {(rows) => <div class="divide-y divide-line"><For each={rows()}>{(t) => <TypeForm type={t} />}</For></div>}
      </Async>
    </>
  )
}

export default function DocumentRequests() {
  const [filter, setFilter] = createSignal({ status: 'open', q: '', sort: '', page: 1 })
  const load = (f) => api(`/document-requests?status=${f.status}&q=${encodeURIComponent(f.q)}&sort=${f.sort}&page=${f.page}`)
  const [list, { refetch }] = createResource(filter, load)
  const [editing, setEditing] = createSignal(false)
  const set = (patch) => setFilter({ ...filter(), page: 1, ...patch })
  let timer
  const search = (q) => { clearTimeout(timer); timer = setTimeout(() => set({ q }), 250) }
  const name = (r) => r.student_name ?? r.requester
  const from = (r) => (r.portal ? 'Portal' : 'Graduate')

  return (
    <>
      <PageHeader title="Document requests">
        <Show when={can('documents.manage')}>
          <button class="btn" onClick={() => setEditing(true)}><Settings2 size={16} /> Documents and fees</button>
        </Show>
      </PageHeader>
      <div class="mb-3 grid gap-2 sm:grid-cols-2 lg:w-2/3">
        <select class="input" aria-label="Status" onChange={(e) => set({ status: e.currentTarget.value })}>
          <option value="open">Open requests</option>
          <For each={Object.entries(REQUEST_STATUSES)}>{([v, l]) => <option value={v}>{l}</option>}</For>
          <option value="">All requests</option>
        </select>
        <input class="input" type="search" placeholder="Name, reference or student number" aria-label="Search document requests" onInput={(e) => search(e.currentTarget.value)} />
      </div>
      <Async resource={list} refetch={refetch} rows={(l) => l.rows} empty={filter().q ? 'No requests match.' : 'No requests here.'}>
        {(rows) => (
          <>
            <DataTable
              csv="document-requests"
              load={(page) => load({ ...filter(), page })}
              sort={filter().sort}
              onSort={(sort) => set({ sort })}
              rows={rows()}
              columns={[
                { label: 'Ref.', sort: 'ref', cell: (r) => <A href={`/document-requests/${r.id}`} class="font-mono whitespace-nowrap underline-offset-2 hover:underline">{docRef(r.id)}</A> },
                { label: 'Student', sort: 'student', cell: (r) => <A href={`/document-requests/${r.id}`} class="font-medium underline-offset-2 hover:underline">{name(r)}</A> },
                { label: 'Document', sort: 'document', cell: (r) => r.document },
                { label: 'From', sort: 'from', cell: from },
                { label: 'Fee', sort: 'fee', cell: (r) => <>{feeText(r.fee_centavos)}<Show when={r.fee_centavos > 0}><span class="block text-xs text-muted">{r.paid ? 'Paid' : r.payment_pending ? 'To verify' : 'Unpaid'}</span></Show></> },
                { label: 'Status', sort: 'status', cell: (r) => <Badge tone={requestTone(r.status)}>{REQUEST_STATUSES[r.status]}</Badge> },
                { label: 'Expected', sort: 'expected', cell: (r) => (r.ready_on ? <span class="whitespace-nowrap">{formatDate(r.ready_on)}</span> : '') },
                { label: 'Requested', sort: 'requested', cell: (r) => when(r.requested_at) },
              ]}
              mobile={(r) => (
                <A href={`/document-requests/${r.id}`} class="block">
                  <span class="flex items-start justify-between gap-3">
                    <span class="font-medium">{name(r)}</span>
                    <Badge tone={requestTone(r.status)}>{REQUEST_STATUSES[r.status]}</Badge>
                  </span>
                  <span class="block text-sm text-muted">{r.document}, {from(r).toLowerCase()}</span>
                </A>
              )}
            />
            <Pager total={list.latest.total} size={list.latest.page_size} page={filter().page} onPage={(page) => setFilter({ ...filter(), page })} />
          </>
        )}
      </Async>
      <Drawer open={editing()} onClose={() => setEditing(false)} title="Documents and fees">
        <TypesForm />
      </Drawer>
    </>
  )
}
