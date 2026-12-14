import { A, useNavigate } from '@solidjs/router'
import { createSignal, Show } from 'solid-js'
import School from '../components/School'
import { Field, Message } from '../components/ui'
import { api } from '../lib/api'
import { loadMe, school } from '../lib/session'

export default function Login() {
  const navigate = useNavigate()
  const [error, setError] = createSignal('')
  const [busy, setBusy] = createSignal(false)

  async function submit(e) {
    e.preventDefault()
    setBusy(true)
    setError('')
    try {
      await api('/auth/login', { method: 'POST', body: Object.fromEntries(new FormData(e.currentTarget)) })
      await loadMe()
      navigate('/', { replace: true })
    } catch (err) {
      setError(err.message)
    } finally {
      setBusy(false)
    }
  }

  return (
    <main class="mx-auto flex min-h-dvh max-w-sm flex-col justify-center gap-4 p-4">
      <School />
      <form class="panel space-y-4 p-4" onSubmit={submit}>
        <h1 class="text-lg font-semibold">Sign in</h1>
        <Message tone="danger">{error()}</Message>
        <Field label="Email or student number">
          <input class="input" name="login" autocomplete="username" autocapitalize="none" spellcheck="false" required />
        </Field>
        <Field label="Password" hint={school().can_email ? undefined : 'Forgot it? Ask the school to reset your password.'}>
          <input class="input" name="password" type="password" autocomplete="current-password" required />
        </Field>
        <button class="btn btn-primary w-full" disabled={busy()}>{busy() ? 'Signing in' : 'Sign in'}</button>
        <Show when={school().can_email}>
          <A href="/forgot-password" class="inline-flex min-h-11 items-center text-sm underline md:min-h-0">Forgot password?</A>
        </Show>
      </form>
      <A href="/" class="text-sm text-muted underline">Back</A>
    </main>
  )
}
