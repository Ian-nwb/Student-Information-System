import { createResource, createSignal, For, Show } from 'solid-js'
import Loading from '../components/Loading'
import School from '../components/School'
import { createAction, Field, Message, PageHeader } from '../components/ui'
import { api } from '../lib/api'
import { loadSchool, school } from '../lib/session'

/** Who signs Form 137 and the certificates, and how DepEd knows the school. */
function PrintedRecords() {
  const [data] = createResource(() => api('/settings/records'))
  const { busy, error, run } = createAction()
  const [saved, setSaved] = createSignal(false)
  const FIELDS = [
    ['head_name', 'School head', 120, 'Signs Form 137 and the certificates.'],
    ['head_title', 'Title of the school head', 80],
    ['registrar_name', 'Registrar', 120],
    ['deped_school_id', 'DepEd School ID', 20],
    ['deped_district', 'District', 80],
    ['deped_division', 'Schools division', 80],
    ['deped_region', 'Region', 60],
  ]
  const submit = (e) => {
    e.preventDefault()
    setSaved(false)
    run(() => api('/settings/records', { method: 'PUT', body: Object.fromEntries(new FormData(e.currentTarget)) })).then(setSaved)
  }
  return (
    <Show when={!data.error} fallback={<p class="panel p-4 text-danger" role="alert">{data.error.message}</p>}>
      <Show when={data.latest} fallback={<div class="panel"><Loading small /></div>}>
        <form class="panel space-y-4 p-4" onSubmit={submit} onInput={() => setSaved(false)}>
          <h2 class="font-semibold">Printed records</h2>
          <div class="grid gap-4 sm:grid-cols-2">
            <For each={FIELDS}>{([key, label, max, hint]) => <Field label={label} hint={hint}><input class="input" name={key} maxlength={max} value={data.latest[key]} /></Field>}</For>
          </div>
          <Message tone="danger">{error()}</Message>
          <Message tone="ok">{saved() && 'Saved.'}</Message>
          <button class="btn btn-primary" disabled={busy()}>Save</button>
        </form>
      </Show>
    </Show>
  )
}

export default function Branding() {
  const [result, setResult] = createSignal({})
  const [busy, setBusy] = createSignal(false)

  async function run(action, success) {
    setBusy(true)
    setResult({})
    try {
      await action()
      await loadSchool()
      setResult({ tone: 'ok', text: success })
    } catch (e) {
      setResult({ tone: 'danger', text: e.message })
    } finally {
      setBusy(false)
    }
  }

  const save = (e) => {
    e.preventDefault()
    const body = Object.fromEntries(new FormData(e.currentTarget))
    run(() => api('/settings/branding', { method: 'PUT', body }), 'Branding saved.')
  }

  const upload = (e, kind, success) => {
    const input = e.currentTarget
    if (!input.files.length) return
    const form = new FormData()
    form.append('file', input.files[0])
    run(() => api(`/settings/${kind}`, { method: 'POST', form }), success).then(() => (input.value = ''))
  }

  return (
    <>
      <PageHeader title="School branding" />
      <div class="max-w-xl space-y-4">
        <Message tone={result().tone}>{result().text}</Message>
        <div class="panel space-y-3 p-4">
          <School />
          <Field label="Logo" hint="PNG, JPG or WebP, up to 2 MB.">
            <input class="input" type="file" accept="image/png,image/jpeg,image/webp" disabled={busy()} onChange={(e) => upload(e, 'logo', 'Logo updated.')} />
          </Field>
        </div>
        <div class="panel space-y-3 p-4">
          <h2 class="font-semibold">Photos of the campus</h2>
          <Show when={school().cover_urls.length} fallback={<p class="text-sm text-muted">None yet, so stock photos of a school are shown.</p>}>
            <ul class="grid gap-3 sm:grid-cols-2">
              <For each={school().cover_urls}>
                {(url, i) => (
                  <li>
                    <img src={url} alt={`Photo ${i() + 1}`} class="h-32 w-full rounded-md object-cover" />
                    <button type="button" class="btn mt-2" disabled={busy()} aria-label={`Remove photo ${i() + 1}`} onClick={() => run(() => api(`/settings/cover?url=${encodeURIComponent(url)}`, { method: 'DELETE' }), 'Photo removed.')}>Remove</button>
                  </li>
                )}
              </For>
            </ul>
          </Show>
          <Field label="Add a photo" hint="Wide photos, up to 8 MB each and 8 in all. The front page shows them in turn, and the second one is beside the sign-in form.">
            <input class="input" type="file" accept="image/png,image/jpeg,image/webp" disabled={busy() || school().cover_urls.length >= 8} onChange={(e) => upload(e, 'cover', 'Photo added.')} />
          </Field>
        </div>
        <form class="panel space-y-4 p-4" onSubmit={save}>
          <Field label="School name">
            <input class="input" name="school_name" value={school().school_name} minlength="2" maxlength="120" required />
          </Field>
          <Field label="Address">
            <input class="input" name="address" value={school().address} maxlength="200" />
          </Field>
          <Field label="Contact email">
            <input class="input" name="contact_email" type="email" value={school().contact_email} />
          </Field>
          <Field label="Contact number">
            <input class="input" name="contact_phone" type="tel" value={school().contact_phone} maxlength="40" />
          </Field>
          <div class="grid gap-4 sm:grid-cols-2">
            <Field label="Main color" hint="A dark color. White text sits on it.">
              <input class="input w-24 p-1" name="accent_color" type="color" value={school().accent_color} />
            </Field>
            <Field label="Second color" hint="A light or bright color. Dark text sits on it.">
              <input class="input w-24 p-1" name="second_color" type="color" value={school().second_color} />
            </Field>
          </div>
          <button class="btn btn-primary" disabled={busy()}>Save</button>
        </form>
        <PrintedRecords />
      </div>
    </>
  )
}
