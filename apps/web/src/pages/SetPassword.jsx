import { A } from '@solidjs/router'
import { createSignal, Show } from 'solid-js'
import { FrontFrame } from '../components/Front'
import { NewPasswordFields, newPassword } from '../components/NewPassword'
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
    <FrontFrame>
      <Show
        when={!done()}
        fallback={
          <div class="space-y-3">
            <p>Your password is set.</p>
            <A href="/login" class="btn btn-primary w-full">Sign in</A>
          </div>
        }
      >
        <form class="space-y-4" onSubmit={submit}>
          <h1 class="text-lg font-semibold">Set your password</h1>
          <Message tone="danger">{error()}</Message>
          <NewPasswordFields />
          <button class="btn btn-primary w-full" disabled={busy()}>Save password</button>
        </form>
      </Show>
    </FrontFrame>
  )
}
