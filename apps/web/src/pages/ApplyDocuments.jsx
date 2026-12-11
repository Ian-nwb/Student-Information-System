import { A, useLocation } from '@solidjs/router'
import { Check, FileUp } from 'lucide-solid'
import { createResource, createSignal, For, Show } from 'solid-js'
import School from '../components/School'
import { Badge, Message } from '../components/ui'
import { api } from '../lib/api'
import { DOCUMENTS, STATUSES } from '../lib/enrollment'

const MAX_BYTES = 10 * 1024 * 1024

/** Where applicants upload their documents, from the link in the confirmation email. */
export default function ApplyDocuments() {
  const location = useLocation()
  const token = (location.hash || window.location.hash).slice(1)
  const headers = { 'X-Upload-Token': token }
  const [app, { refetch }] = createResource(() => api('/public/application', { headers }))
  const [busy, setBusy] = createSignal('')
  const [error, setError] = createSignal('')
  const open = () => ['submitted', 'under_review'].includes(app.latest?.status)

  async function act(kind, request) {
    setBusy(kind)
    setError('')
    try {
      await request()
      await refetch()
    } catch (e) {
      setError(e.message)
    } finally {
      setBusy('')
    }
  }

  function upload(kind, input) {
    const file = input.files[0]
    input.value = ''
    if (!file) return
    if (file.size > MAX_BYTES) return setError('Files must be 10 MB or smaller')
    const form = new FormData()
    form.append('file', file)
    act(kind, () => api(`/public/application/documents/${kind}`, { method: 'POST', form, headers }))
  }

  const state = (d) =>
    d.completed_at ? ['Accepted', 'ok'] : d.uploaded ? ['Uploaded, waiting for review'] : d.bring_onsite ? ['Bringing to the Registrar'] : ['Needed', 'danger']

  return (
    <main class="mx-auto max-w-2xl p-4">
      <div class="mb-4"><School /></div>
      <h1 class="mb-3 text-xl font-semibold">Enrollment documents</h1>
      <Show when={location.state?.reference}>
        <Message tone="ok">Application received. Reference number {location.state.reference}. We also sent this page's link to your email.</Message>
      </Show>
      <Show
        when={!app.error}
        fallback={<p class="panel p-4 text-danger" role="alert">{app.error.message}</p>}
      >
        <Show when={app.latest} fallback={<p class="text-muted" role="status">Loading</p>}>
          <dl class="panel mt-3 mb-4 divide-y divide-line text-sm">
            <div class="grid grid-cols-[7rem_1fr] gap-3 px-4 py-2"><dt class="text-muted">Student</dt><dd>{app.latest.student_name}</dd></div>
            <div class="grid grid-cols-[7rem_1fr] gap-3 px-4 py-2"><dt class="text-muted">Applying for</dt><dd>{app.latest.grade_level}, {app.latest.school_year}</dd></div>
            <div class="grid grid-cols-[7rem_1fr] gap-3 px-4 py-2"><dt class="text-muted">Status</dt><dd>{STATUSES[app.latest.status]}</dd></div>
          </dl>
          <p class="mb-3 text-sm text-muted">
            Upload a clear photo or scan of each document as PDF, JPG or PNG, up to 10 MB.
            <Show when={app.latest.document_mode === 'both'}> You can also bring the original to the Registrar's office.</Show>
          </p>
          <Message tone="danger">{error()}</Message>
          <ul class="panel mt-3 divide-y divide-line">
            <For each={app.latest.documents}>
              {(d) => (
                <li class="flex flex-wrap items-center justify-between gap-3 px-4 py-3">
                  <div>
                    <p class="font-medium">{DOCUMENTS[d.kind]}</p>
                    <Badge tone={state(d)[1]}>{state(d)[0]}</Badge>
                  </div>
                  <Show when={open() && !d.completed_at}>
                    <div class="flex flex-wrap gap-2">
                      <label class="btn" classList={{ 'pointer-events-none opacity-60': !!busy() }}>
                        <FileUp size={16} /> {busy() === d.kind ? 'Uploading' : d.uploaded ? 'Replace' : 'Upload'}
                        <input
                          type="file"
                          class="sr-only"
                          accept={d.kind === 'photo' ? 'image/jpeg,image/png' : 'application/pdf,image/jpeg,image/png'}
                          disabled={!!busy()}
                          onChange={(e) => upload(d.kind, e.currentTarget)}
                        />
                      </label>
                      <Show when={app.latest.document_mode === 'both' && !d.uploaded && !d.bring_onsite}>
                        <button
                          class="btn"
                          disabled={!!busy()}
                          onClick={() => act(d.kind, () => api(`/public/application/documents/${d.kind}/onsite`, { method: 'POST', headers }))}
                        >
                          <Check size={16} /> I will bring it
                        </button>
                      </Show>
                    </div>
                  </Show>
                </li>
              )}
            </For>
          </ul>
          <p class="mt-4 text-sm text-muted">You can close this page and come back with the link in your email. The link works for 7 days.</p>
        </Show>
      </Show>
      <A href="/" class="mt-4 inline-block text-sm text-muted underline">Back to the start page</A>
    </main>
  )
}
