import { createSignal } from 'solid-js'
import School from '../components/School'
import { Field, Message, PageHeader } from '../components/ui'
import { api } from '../lib/api'
import { loadSchool, school } from '../lib/session'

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

  const upload = (e) => {
    const input = e.currentTarget
    if (!input.files.length) return
    const form = new FormData()
    form.append('file', input.files[0])
    run(() => api('/settings/logo', { method: 'POST', form }), 'Logo updated.').then(() => (input.value = ''))
  }

  return (
    <>
      <PageHeader title="School branding" />
      <div class="max-w-xl space-y-4">
        <Message tone={result().tone}>{result().text}</Message>
        <div class="panel space-y-3 p-4">
          <School />
          <Field label="Logo" hint="PNG, JPG or WebP, up to 2 MB.">
            <input class="block w-full text-sm" type="file" accept="image/png,image/jpeg,image/webp" disabled={busy()} onChange={upload} />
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
          <Field label="Accent color" hint="Dark colors only, so white button text stays readable.">
            <input class="input w-24" name="accent_color" type="color" value={school().accent_color} />
          </Field>
          <button class="btn btn-primary" disabled={busy()}>Save</button>
        </form>
      </div>
    </>
  )
}
