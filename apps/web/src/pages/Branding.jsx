import { ArrowLeft, ArrowRight } from 'lucide-solid'
import { createResource, createSignal, For, Show } from 'solid-js'
import Loading from '../components/Loading'
import School from '../components/School'
import { createAction, Field, Message, PageHeader } from '../components/ui'
import { api } from '../lib/api'
import { loadSchool, school } from '../lib/session'

/** A photo no wider than 1920 pixels, as a JPG, so the page loads quickly. Smaller files go as they are. */
async function shrink(file) {
  const WIDTH = 1920
  try {
    const bitmap = await createImageBitmap(file)
    if (bitmap.width <= WIDTH && file.size <= 1024 * 1024) return file
    const scale = Math.min(1, WIDTH / bitmap.width)
    const canvas = document.createElement('canvas')
    canvas.width = Math.round(bitmap.width * scale)
    canvas.height = Math.round(bitmap.height * scale)
    canvas.getContext('2d').drawImage(bitmap, 0, 0, canvas.width, canvas.height)
    const blob = await new Promise((done) => canvas.toBlob(done, 'image/jpeg', 0.85))
    return blob && blob.size < file.size ? new File([blob], 'photo.jpg', { type: 'image/jpeg' }) : file
  } catch {
    return file
  }
}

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
    const file = input.files[0]
    run(async () => {
      const form = new FormData()
      form.append('file', kind === 'cover' ? await shrink(file) : file)
      await api(`/settings/${kind}`, { method: 'POST', form })
    }, success).then(() => (input.value = ''))
  }

  /** Swaps a photo with the one before or after it. */
  const move = (i, by) => {
    const urls = [...school().cover_urls]
    ;[urls[i], urls[i + by]] = [urls[i + by], urls[i]]
    run(() => api('/settings/cover/order', { method: 'PUT', body: { urls } }), 'Order saved.')
  }
  const place = (i) => (i === 0 ? 'Shown first' : i === 1 ? 'Also beside the sign-in form' : `Shown ${ordinal(i + 1)}`)
  const ordinal = (n) => `${n}${n === 2 ? 'nd' : n === 3 ? 'rd' : 'th'}`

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
                    <img src={url} alt={`Photo ${i() + 1}`} class="h-32 w-full rounded-md border border-line object-cover" />
                    <p class="mt-1 text-sm text-muted">{place(i())}</p>
                    <div class="mt-2 flex flex-wrap gap-2">
                      <button type="button" class="btn" disabled={busy() || i() === 0} aria-label={`Move photo ${i() + 1} earlier`} onClick={() => move(i(), -1)}><ArrowLeft size={16} aria-hidden="true" />Earlier</button>
                      <button type="button" class="btn" disabled={busy() || i() === school().cover_urls.length - 1} aria-label={`Move photo ${i() + 1} later`} onClick={() => move(i(), 1)}>Later<ArrowRight size={16} aria-hidden="true" /></button>
                      <button type="button" class="btn" disabled={busy()} aria-label={`Remove photo ${i() + 1}`} onClick={() => run(() => api(`/settings/cover?url=${encodeURIComponent(url)}`, { method: 'DELETE' }), 'Photo removed.')}>Remove</button>
                    </div>
                  </li>
                )}
              </For>
            </ul>
          </Show>
          <Field label="Add a photo" hint="Wide photos, up to 8 MB each and 8 in all. Large photos are made smaller before they are sent. The front page shows them in turn, in the order above.">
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
