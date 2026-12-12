import { A } from '@solidjs/router'
import { ChevronLeft } from 'lucide-solid'
import { createResource, createSignal, For, Show } from 'solid-js'
import School from '../../components/School'
import { createAction, Field, Message } from '../../components/ui'
import { api } from '../../lib/api'
import { offerText } from '../../lib/documents'
import { school } from '../../lib/session'

/** Public request form for graduates, who have no account. */
export default function RequestDocument() {
  const [types] = createResource(() => api('/public/documents'))
  const [done, setDone] = createSignal('')
  const { busy, error, run } = createAction()

  function submit(e) {
    e.preventDefault()
    const f = Object.fromEntries(new FormData(e.currentTarget))
    const body = { ...f, document_type_id: Number(f.document_type_id), consent: f.consent === 'on' }
    run(async () => setDone((await api('/public/document-requests', { method: 'POST', body })).reference))
  }

  return (
    <main class="mx-auto max-w-2xl p-4">
      <A href="/" class="mb-3 inline-flex min-h-11 items-center gap-1 text-sm text-muted"><ChevronLeft size={16} /> Back</A>
      <div class="mb-4"><School /></div>
      <h1 class="mb-1 text-xl font-semibold">Request a document</h1>
      <p class="mb-4 text-sm text-muted">
        For graduates. Current students and parents request documents from their account instead.
      </p>
      <Show when={types.error}><Message tone="danger">{types.error.message}</Message></Show>
      <Show when={!types.error && !types.latest}><p class="text-muted" role="status">Loading</p></Show>
      <Show when={!types.error && types.latest}>
        <Show
          when={types.latest.length}
          fallback={<p class="panel p-4">Online requests are not open yet. Contact the Registrar's office.</p>}
        >
          <Show
            when={!done()}
            fallback={
              <div class="panel space-y-2 p-4">
                <p class="font-medium">Request received. Reference number <span class="font-mono">{done()}</span>.</p>
                <p class="text-sm">
                  The Registrar checks it against the school's records, then emails you the fee and release date. Keep the
                  reference number. You pay at the Cashier when you claim the document.
                </p>
              </div>
            }
          >
            <form class="space-y-4" onSubmit={submit}>
              <fieldset class="panel space-y-4 p-4">
                <legend class="sr-only">Document</legend>
                <h2 class="font-semibold" aria-hidden="true">Document</h2>
                <Field label="Document">
                  <select class="input" name="document_type_id" required>
                    <option value="">Choose</option>
                    <For each={types.latest}>{(t) => <option value={t.id}>{offerText(t)}</option>}</For>
                  </select>
                </Field>
                <Field label="Purpose" hint="For example college admission or employment.">
                  <input class="input" name="purpose" required minlength="3" maxlength="200" />
                </Field>
              </fieldset>
              <fieldset class="panel space-y-4 p-4">
                <legend class="sr-only">Your details</legend>
                <h2 class="font-semibold" aria-hidden="true">Your details</h2>
                <div class="grid gap-4 sm:grid-cols-2">
                  <Field label="Full name" hint="As it appears in school records.">
                    <input class="input" name="full_name" required minlength="2" maxlength="120" autocomplete="name" />
                  </Field>
                  <Field label="Student number or LRN" hint="From an old ID or report card.">
                    <input class="input font-mono" name="student_number" required maxlength="30" />
                  </Field>
                  <Field label="Birthdate"><input class="input" name="birthdate" type="date" required autocomplete="bday" /></Field>
                  <Field label="Mobile number" hint="For example 0917 123 4567">
                    <input class="input" name="phone" type="tel" required autocomplete="tel" />
                  </Field>
                  <Field label="Email" hint="Updates about the request go here.">
                    <input class="input" name="email" type="email" required maxlength="254" autocomplete="email" />
                  </Field>
                </div>
              </fieldset>
              <label class="panel flex gap-3 p-4 text-sm">
                <input type="checkbox" name="consent" required class="mt-1 size-4 shrink-0 accent-[var(--color-accent)]" />
                <span>
                  I am the person named above. I agree that {school().school_name} uses this information to find my school
                  records and process this request, in line with the Data Privacy Act of 2012.
                </span>
              </label>
              <Message tone="danger">{error()}</Message>
              <button class="btn btn-primary w-full sm:w-auto" disabled={busy()}>{busy() ? 'Sending' : 'Send request'}</button>
            </form>
          </Show>
        </Show>
      </Show>
    </main>
  )
}
