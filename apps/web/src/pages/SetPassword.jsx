import { A } from '@solidjs/router'
import { createSignal, Show } from 'solid-js'
import { NewPasswordFields, newPassword } from '../components/NewPassword'
import School from '../components/School'
import { createAction, Message } from '../components/ui'
import { api } from '../lib/api'

export default function SetPassword() {
  const token = location.hash.slice(1)
  const [done, setDone] = createSignal(false)
  const { busy, error, run } = createAction()

  function submit(e) {
    e.preventDefault()
    const form = e.currentTarget
    run(() => api('/auth/set-password', { method: 'POST', body: { token, password: newPassword(form) } })).then(setDone)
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
          <NewPasswordFields />
          <button class="btn btn-primary w-full" disabled={busy()}>Save password</button>
        </form>
      </Show>
    </main>
  )
}
