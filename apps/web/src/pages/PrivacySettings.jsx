import { createResource, createSignal, Show } from 'solid-js'
import Loading from '../components/Loading'
import PrivacyText from '../components/PrivacyText'
import { createAction, Field, formatDate, Message, PageHeader } from '../components/ui'
import { api } from '../lib/api'
import { draftNotice } from '../lib/privacy'
import { school } from '../lib/session'

function Editor(props) {
  const [text, setText] = createSignal(props.notice.notice || draftNotice(school()))
  const [saved, setSaved] = createSignal(false)
  const { busy, error, run } = createAction()
  const submit = (e) => {
    e.preventDefault()
    setSaved(false)
    run(() => api('/settings/privacy', { method: 'PUT', body: { notice: text() } })).then((ok) => {
      setSaved(ok)
      if (ok) props.onSaved()
    })
  }
  return (
    <div class="grid items-start gap-4 lg:grid-cols-2">
      <form class="panel space-y-4 p-4" onSubmit={submit}>
        <Field label="Text of the notice" hint="Start a heading with ## and a list item with a dash.">
          <textarea
            class="input min-h-[32rem] py-2 text-sm" required minlength="100" maxlength="20000" value={text()}
            onInput={(e) => { setText(e.currentTarget.value); setSaved(false) }}
          />
        </Field>
        <Message tone="danger">{error()}</Message>
        <Message tone="ok">{saved() && 'Approved. The public page shows this text now.'}</Message>
        <div class="flex flex-wrap gap-2">
          <button class="btn btn-primary" disabled={busy()}>Approve and publish</button>
          <button type="button" class="btn" disabled={busy()} onClick={() => { setText(draftNotice(school())); setSaved(false) }}>Start over from the draft</button>
        </div>
      </form>
      <section class="panel p-4" aria-label="Preview">
        <h2 class="text-sm text-muted">Preview</h2>
        <PrivacyText text={text()} />
      </section>
    </div>
  )
}

/** Admin and Owner: the notice families read before they agree to anything. */
export default function PrivacySettings() {
  const [notice, { refetch }] = createResource(() => api('/public/privacy'))
  return (
    <>
      <PageHeader title="Privacy notice" />
      <Show when={!notice.error} fallback={<p class="panel p-4 text-danger" role="alert">{notice.error.message}</p>}>
        <Show when={notice.latest} fallback={<div class="panel"><Loading /></div>}>
          <p class="mb-4 max-w-prose text-muted">
            {notice.latest.approved_on
              ? `Approved on ${formatDate(notice.latest.approved_on)}. Every form that asks for consent links to it.`
              : 'This is a draft, and the public page says so. Have the school’s Data Protection Officer or lawyer check it, correct it, then approve it.'}
          </p>
          <Editor notice={notice.latest} onSaved={refetch} />
        </Show>
      </Show>
    </>
  )
}
