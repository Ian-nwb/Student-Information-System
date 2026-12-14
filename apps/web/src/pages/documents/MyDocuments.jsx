import { A, useNavigate } from '@solidjs/router'
import { Plus } from 'lucide-solid'
import { createResource, createSignal, For, Show } from 'solid-js'
import { Async, Badge, createAction, Drawer, Field, Message, PageHeader, when } from '../../components/ui'
import { api } from '../../lib/api'
import { children, selectedChild } from '../../lib/children'
import { docRef, nextStep, offerText, REQUEST_STATUSES, requestTone } from '../../lib/documents'
import Loading from '../../components/Loading'

function RequestForm(props) {
  const navigate = useNavigate()
  const [types] = createResource(() => api('/public/documents'))
  const { busy, error, run } = createAction()
  function submit(e) {
    e.preventDefault()
    const f = Object.fromEntries(new FormData(e.currentTarget))
    const body = { document_type_id: Number(f.document_type_id), purpose: f.purpose }
    run(async () => {
      const { id } = await api(`/my/students/${props.student.id}/document-requests`, { method: 'POST', body })
      navigate(`/document-requests/${id}`)
    })
  }
  return (
    <Show when={!types.error} fallback={<Message tone="danger">{types.error.message}</Message>}>
      <Show when={types.latest} fallback={<Loading />}>
        <Show when={types.latest.length} fallback={<p class="text-sm text-muted">The Registrar has not opened online requests yet. Visit the Registrar's office.</p>}>
          <form class="space-y-4" onSubmit={submit}>
            <p class="text-sm text-muted">For {props.student.name}. You pay after the Registrar approves the request.</p>
            <Message tone="danger">{error()}</Message>
            <Field label="Document">
              <select class="input" name="document_type_id" required>
                <option value="">Choose</option>
                <For each={types.latest}>{(t) => <option value={t.id}>{offerText(t)}</option>}</For>
              </select>
            </Field>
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

/** Document requests for a student, or for the child a parent has picked. */
export default function MyDocuments() {
  const student = () => selectedChild()
  const [list, { refetch }] = createResource(() => student()?.id, (id) => api(`/my/students/${id}/document-requests`))
  const [asking, setAsking] = createSignal(false)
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
      <Drawer open={asking()} onClose={() => setAsking(false)} title="Request a document">
        <RequestForm student={student()} />
      </Drawer>
    </>
  )
}
