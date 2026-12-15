import { createResource, createSignal, Show } from 'solid-js'
import { FormPage } from '../../components/Front'
import { createAction, Field, Message } from '../../components/ui'
import { api } from '../../lib/api'
import DocumentChoices, { chosenDocuments } from '../../components/DocumentChoices'
import { PrivacyLink } from '../../components/PrivacyText'
import { school } from '../../lib/session'
import Loading from '../../components/Loading'

/** Public request form for graduates, who have no account. */
export default function RequestDocument() {
  const [types] = createResource(() => api('/public/documents'))
  const [done, setDone] = createSignal(null)
  const { busy, error, run } = createAction()

  function submit(e) {
    e.preventDefault()
    const data = new FormData(e.currentTarget)
    const f = Object.fromEntries(data)
    run(async () => {
      const body = { ...f, document_type_ids: chosenDocuments(data), consent: f.consent === 'on' }
      setDone((await api('/public/document-requests', { method: 'POST', body })).references)
    })
  }

  return (
    <FormPage title="Request a document">
      <p class="mb-4 text-sm text-muted">
        For graduates. Current students and parents request documents from their account instead.
      </p>
      <Show when={types.error}><Message tone="danger">{types.error.message}</Message></Show>
      <Show when={!types.error && !types.latest}><Loading /></Show>
      <Show when={!types.error && types.latest}>
        <Show
          when={types.latest.length}
          fallback={<p class="panel p-4">Online requests are not open yet. Contact the Registrar's office.</p>}
        >
          <Show
            when={!done()}
            fallback={
              <div class="panel space-y-2 p-4">
                <p class="font-medium">
                  Request received. Reference {done().length === 1 ? 'number' : 'numbers'} <span class="font-mono">{done().join(', ')}</span>.
                </p>
                <p class="text-sm">
                  The Registrar checks {done().length === 1 ? 'it' : 'each one'} against the school's records, then emails you the fee and
                  release date. Keep the reference {done().length === 1 ? 'number' : 'numbers'}. You pay at the Cashier when you claim
                  the {done().length === 1 ? 'document' : 'documents'}.
                </p>
              </div>
            }
          >
            <form class="space-y-4" onSubmit={submit}>
              <fieldset class="panel space-y-4 p-4">
                <legend class="sr-only">Documents</legend>
                <DocumentChoices types={types.latest} />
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
                  records and process this request, in line with the Data Privacy Act of 2012. <PrivacyLink />
                </span>
              </label>
              <Message tone="danger">{error()}</Message>
              <button class="btn btn-primary w-full sm:w-auto" disabled={busy()}>{busy() ? 'Sending' : 'Send request'}</button>
            </form>
          </Show>
        </Show>
      </Show>
    </FormPage>
  )
}
