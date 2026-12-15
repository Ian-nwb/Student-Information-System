import { createSignal, For } from 'solid-js'
import { NewPasswordFields, newPassword } from '../components/NewPassword'
import { createAction, Field, Message, PageHeader } from '../components/ui'
import { PrivacyLink } from '../components/PrivacyText'
import { api } from '../lib/api'
import { me } from '../lib/session'

/** The signed-in user's own account. */
export default function Account() {
  const { busy, error, run } = createAction()
  const [saved, setSaved] = createSignal(false)
  function submit(e) {
    e.preventDefault()
    const form = e.currentTarget
    setSaved(false)
    run(() => api('/auth/change-password', { method: 'POST', body: { current: new FormData(form).get('current'), password: newPassword(form) } })).then((ok) => {
      if (ok) form.reset()
      setSaved(ok)
    })
  }
  return (
    <div class="max-w-xl">
      <PageHeader title="My account" />
      <dl class="panel mb-6 divide-y divide-line text-sm">
        <For each={[['Name', me().full_name], ['Email', me().email ?? 'None'], ['Roles', me().role_names.join(', ')]]}>
          {([label, value]) => (
            <div class="grid grid-cols-[8rem_1fr] gap-3 px-4 py-2">
              <dt class="text-muted">{label}</dt>
              <dd class="break-words">{value}</dd>
            </div>
          )}
        </For>
      </dl>
      <form class="panel space-y-4 p-4" onSubmit={submit}>
        <h2 class="font-semibold">Change password</h2>
        <Field label="Current password">
          <input class="input" name="current" type="password" autocomplete="current-password" maxlength="72" required />
        </Field>
        <NewPasswordFields />
        <p class="text-sm text-muted">Your other devices are signed out. This one stays signed in.</p>
        <Message tone="danger">{error()}</Message>
        <Message tone="ok">{saved() && 'Your password is changed.'}</Message>
        <button class="btn btn-primary" disabled={busy()}>Change password</button>
      </form>
      <p class="mt-4 text-sm"><PrivacyLink /></p>
    </div>
  )
}
