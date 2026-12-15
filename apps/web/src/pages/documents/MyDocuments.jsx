import { A, useNavigate } from '@solidjs/router'
import { Plus } from 'lucide-solid'
import { createResource, createSignal, For, Show } from 'solid-js'
import { Async, Badge, createAction, Drawer, Field, Message, PageHeader, peso, when } from '../../components/ui'
import PayForm from '../billing/PayForm'
import { api } from '../../lib/api'
import { children, selectedChild } from '../../lib/children'
import DocumentChoices, { chosenDocuments } from '../../components/DocumentChoices'
import { docRef, nextStep, REQUEST_STATUSES, requestTone } from '../../lib/documents'
import Loading from '../../components/Loading'

function RequestForm(props) {
  const navigate = useNavigate()
  const [types] = createResource(() => api('/public/documents'))
  const { busy, error, run } = createAction()
  function submit(e) {
    e.preventDefault()
    const data = new FormData(e.currentTarget)
    run(async () => {
      const body = { document_type_ids: chosenDocuments(data), purpose: data.get('purpose') }
      const { ids } = await api(`/my/students/${props.student.id}/document-requests`, { method: 'POST', body })
      if (ids.length === 1) navigate(`/document-requests/${ids[0]}`)
      else props.onSent()
    })
  }
  return (
    <Show when={!types.error} fallback={<Message tone="danger">{types.error.message}</Message>}>
      <Show when={types.latest} fallback={<Loading />}>
        <Show when={types.latest.length} fallback={<p class="text-sm text-muted">The Registrar has not opened online requests yet. Visit the Registrar's office.</p>}>
          <form class="space-y-4" onSubmit={submit}>
            <p class="text-sm text-muted">For {props.student.name}. You pay for each document after the Registrar approves it.</p>
            <Message tone="danger">{error()}</Message>
            <DocumentChoices types={types.latest} />
            <Field label="Purpose" hint="For example transfer to another school or scholarship.">
              <input class="input" name="purpose" required minlength="3" maxlength="200" />
            </Field>
            <button class="btn btn-primary" disabled={busy()}>Send request</button>
          </form>
        </Show>
      </Show>
    </Show>
  )
}

/** Ticks the approved requests to pay with one payment, then shows the usual way to pay. */
function PayTogether(props) {
  const [picked, setPicked] = createSignal(props.requests.map((r) => r.id))
  const chosen = () => props.requests.filter((r) => picked().includes(r.id))
  const total = () => chosen().reduce((n, r) => n + r.fee_centavos, 0)
  const toggle = (id, on) => setPicked(on ? [...picked(), id] : picked().filter((p) => p !== id))
  return (
    <div class="space-y-4">
      <fieldset>
        <legend class="mb-1 text-sm font-medium">Requests to pay</legend>
        <ul class="divide-y divide-line rounded-md border border-line text-sm">
          <For each={props.requests}>
            {(r) => (
              <li>
                <label class="flex min-h-11 items-center gap-3 px-3 py-2">
                  <input type="checkbox" class="size-4 shrink-0 accent-accent" checked={picked().includes(r.id)} onChange={(e) => toggle(r.id, e.currentTarget.checked)} />
                  <span class="flex-1">{r.document}<span class="block text-xs text-muted font-mono">{docRef(r.id)}</span></span>
                  <span class="tabular-nums">{peso(r.fee_centavos)}</span>
                </label>
              </li>
            )}
          </For>
        </ul>
      </fieldset>
      <Show when={chosen().length >= 2} fallback={<p class="text-sm text-muted">Tick two or more. To pay for one, open the request and choose Pay.</p>}>
        <PayForm
          url="/document-requests/payments"
          fields={{ requests: chosen().map((r) => r.id).join(',') }}
          due={total()}
          fixed
          intro={<>Total: <span class="font-semibold tabular-nums">{peso(total())}</span> for {chosen().length} documents. Pay the exact amount in one payment and send one receipt.</>}
          slip={
            <>
              <For each={chosen()}>{(r) => <p class="mt-1"><span class="font-mono">{docRef(r.id)}</span> {r.document}, {peso(r.fee_centavos)}</p>}</For>
              <p class="mt-1">Amount due: <span class="font-semibold tabular-nums">{peso(total())}</span></p>
            </>
          }
          onDone={props.onDone}
        />
      </Show>
    </div>
  )
}

/** Document requests for a student, or for the child a parent has picked. */
export default function MyDocuments() {
  const student = () => selectedChild()
  const [list, { refetch }] = createResource(() => student()?.id, (id) => api(`/my/students/${id}/document-requests`))
  const [asking, setAsking] = createSignal(false)
  const [paying, setPaying] = createSignal(false)
  // Approved requests with a fee and no payment waiting, which can be paid together.
  const unpaid = () => (list.latest ?? []).filter((r) => r.status === 'for_payment' && !r.paid && !r.payment_pending && r.fee_centavos > 0)
  return (
    <>
      <PageHeader title="Documents">
        <Show when={student()?.student_number}>
          <button class="btn btn-primary" onClick={() => setAsking(true)}><Plus size={16} /> Request a document</button>
        </Show>
      </PageHeader>
      <Show
        when={student()?.student_number}
        fallback={<p class="panel p-4 text-muted">{children.loading ? 'Loading' : 'Documents can be requested once the student is registered.'}</p>}
      >
        <Show when={unpaid().length >= 2}>
          <div class="panel mb-3 flex flex-wrap items-center justify-between gap-3 px-4 py-3 text-sm">
            <span>{unpaid().length} requests are waiting for payment, {peso(unpaid().reduce((n, r) => n + r.fee_centavos, 0))} in all.</span>
            <button class="btn btn-primary" onClick={() => setPaying(true)}>Pay together</button>
          </div>
        </Show>
        <Async resource={list} refetch={refetch} empty="No document requests yet.">
          {(rows) => (
            <ul class="panel divide-y divide-line text-sm">
              <For each={rows()}>
                {(r) => (
                  <li>
                    <A href={`/document-requests/${r.id}`} class="block px-4 py-3 hover:bg-canvas">
                      <span class="flex items-start justify-between gap-3">
                        <span class="font-medium">{r.document}</span>
                        <Badge tone={requestTone(r.status)}>{REQUEST_STATUSES[r.status]}</Badge>
                      </span>
                      <span class="block text-muted"><span class="font-mono">{docRef(r.id)}</span>, {when(r.requested_at)}</span>
                      <span class="mt-1 block">{nextStep(r)}</span>
                    </A>
                  </li>
                )}
              </For>
            </ul>
          )}
        </Async>
      </Show>
      <Drawer open={paying()} onClose={() => { setPaying(false); refetch() }} title="Pay together">
        <Show when={paying()}><PayTogether requests={unpaid()} onDone={() => {}} /></Show>
      </Drawer>
      <Drawer open={asking()} onClose={() => setAsking(false)} title="Request a document">
        <RequestForm student={student()} onSent={() => { refetch(); setAsking(false) }} />
      </Drawer>
    </>
  )
}
