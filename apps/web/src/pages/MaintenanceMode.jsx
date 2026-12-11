import { createSignal } from 'solid-js'
import { Badge, Field, Message, PageHeader } from '../components/ui'
import { api } from '../lib/api'
import { loadSchool, school } from '../lib/session'

export default function MaintenanceMode() {
  const [message, setMessage] = createSignal(school().maintenance_message)
  const [error, setError] = createSignal('')
  const [busy, setBusy] = createSignal(false)

  async function submit(e) {
    e.preventDefault()
    const on = !school().maintenance_on
    if (on && !confirm('Turn on maintenance mode? Everyone except Superadmins will be locked out.')) return
    setBusy(true)
    setError('')
    try {
      await api('/settings/maintenance', { method: 'PUT', body: { on, message: message() } })
      await loadSchool()
    } catch (err) {
      setError(err.message)
    } finally {
      setBusy(false)
    }
  }

  return (
    <>
      <PageHeader title="Maintenance mode">
        <Badge tone={school().maintenance_on ? 'danger' : 'ok'}>{school().maintenance_on ? 'On' : 'Off'}</Badge>
      </PageHeader>
      <form class="panel max-w-xl space-y-4 p-4" onSubmit={submit}>
        <Message tone="danger">{error()}</Message>
        <Field label="Message shown to users">
          <textarea class="input py-2" rows="3" maxlength="300" value={message()} onInput={(e) => setMessage(e.currentTarget.value)} />
        </Field>
        <button class="btn" classList={{ 'btn-primary': school().maintenance_on, 'btn-danger': !school().maintenance_on }} disabled={busy()}>
          {school().maintenance_on ? 'Turn off maintenance mode' : 'Turn on maintenance mode'}
        </button>
      </form>
    </>
  )
}
