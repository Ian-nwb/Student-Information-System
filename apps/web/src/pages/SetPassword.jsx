import { A } from '@solidjs/router'
import { createSignal, Show } from 'solid-js'
import School from '../components/School'
import { Field, Message } from '../components/ui'
import { api } from '../lib/api'

export default function SetPassword() {
  const token = location.hash.slice(1)
  const [error, setError] = createSignal('')
  const [done, setDone] = createSignal(false)
  const [busy, setBusy] = createSignal(false)

  async function submit(e) {
    e.preventDefault()
    const form = new FormData(e.currentTarget)
    if (form.get('password') !== form.get('confirm')) return setError('The two passwords do not match')
    setBusy(true)
    setError('')
    try {
      await api('/auth/set-password', { method: 'POST', body: { token, password: form.get('password') } })
      setDone(true)
    } catch (err) {
      setError(err.message)
    } finally {
      setBusy(false)
    }
  }

  return (
    <main class="mx-auto flex min-h-dvh max-w-sm flex-col justify-center gap-4 p-4">
      <School />
      <Show
        when={!done()}
        fallback={
          <div class="panel space-y-3 p-4">
            <p>Your password is set.</p>
            <A href="/login" class="btn btn-primary w-full">Sign in</A>
          </div>
        }
      >
        <form class="panel space-y-4 p-4" onSubmit={submit}>
          <h1 class="text-lg font-semibold">Set your password</h1>
          <Message tone="danger">{error()}</Message>
          <Field label="New password" hint="10 characters or more.">
            <input class="input" name="password" type="password" autocomplete="new-password" minlength="10" maxlength="72" required />
          </Field>
          <Field label="Repeat password">
            <input class="input" name="confirm" type="password" autocomplete="new-password" required />
          </Field>
          <button class="btn btn-primary w-full" disabled={busy()}>Save password</button>
        </form>
      </Show>
    </main>
  )
}
